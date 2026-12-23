//! `innby mailer`: sends the mail jobs in the outbox, to guests and to hosts made in the
//! admin UI. The only workload with SMTP credentials and a way out to the internet.

pub mod compose;

pub use compose::Mail;

use std::time::Duration;

use anyhow::{Context, Result};
use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
    message::{Attachment, Mailbox, MultiPart, SinglePart, header::ContentType},
    transport::smtp::authentication::Credentials,
};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    cause::Cause,
    config::{Config, MailConfig},
    db::{admin_user, event, outbox, rsvp},
    metrics::MAILS,
};

const POLL_INTERVAL: Duration = Duration::from_secs(5);
/// How long one mail may take to send, before it counts as failed. Well under
/// `outbox::CLAIMED_FOR`, or another mailer could take the job meanwhile, and under the
/// time the chart gives the mailer to stop (`terminationGracePeriodSeconds`).
const SEND_WITHIN: Duration = Duration::from_secs(60);

/// Something that delivers a mail: SMTP in production, a list in tests.
pub trait Sender: Send + Sync {
    fn send(&self, from: &Mailbox, mail: Mail) -> impl Future<Output = Result<()>> + Send;
}

fn message(from: &Mailbox, mail: Mail) -> Result<Message> {
    let builder = Message::builder()
        .from(from.clone())
        .to(mail.to.parse()?)
        .subject(mail.subject);
    let Some(calendar) = mail.calendar else {
        return Ok(builder.header(ContentType::TEXT_PLAIN).body(mail.body)?);
    };
    // The text, and the event for the guest's calendar beside it.
    let file = Attachment::new("event.ics".into())
        .body(calendar, ContentType::parse(crate::calendar::CONTENT_TYPE)?);
    Ok(builder.multipart(
        MultiPart::mixed()
            .singlepart(SinglePart::plain(mail.body))
            .singlepart(file),
    )?)
}

struct Smtp {
    transport: AsyncSmtpTransport<Tokio1Executor>,
    within: Duration,
}

impl Smtp {
    fn new(mail: &MailConfig) -> Result<Self> {
        let mut builder = AsyncSmtpTransport::<Tokio1Executor>::from_url(&mail.smtp_url)
            .context("INNBY_SMTP_URL")?;
        if let (Some(user), Some(password)) = (&mail.smtp_user, &mail.smtp_password) {
            builder = builder.credentials(Credentials::new(user.clone(), password.clone()));
        }
        Ok(Self {
            transport: builder.build(),
            within: SEND_WITHIN,
        })
    }
}

impl Sender for Smtp {
    async fn send(&self, from: &Mailbox, mail: Mail) -> Result<()> {
        // lettre's own timeout is for connecting alone, so a server that takes the
        // connection and then says nothing would keep the mailer waiting for good.
        let send = self.transport.send(message(from, mail)?);
        tokio::time::timeout(self.within, send)
            .await
            .context("the mail server took too long to answer")??;
        Ok(())
    }
}

/// Sends due mail every few seconds until SIGTERM or Ctrl-C.
pub async fn run(config: Config, mail: MailConfig, db: PgPool) -> Result<()> {
    let smtp = Smtp::new(&mail)?;
    let mut interval = tokio::time::interval(POLL_INTERVAL);
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let shutdown = crate::http::shutdown_signal();
    tokio::pin!(shutdown);
    tracing::info!("mailer started");
    loop {
        tokio::select! {
            biased;
            () = &mut shutdown => return Ok(()),
            _ = interval.tick() => {}
        }
        // Keep going while there's mail; errors wait for the next tick.
        loop {
            match send_next(&config, &mail.from, mail.admin_url.as_deref(), &db, &smtp).await {
                Ok(true) => {}
                Ok(false) => break,
                Err(err) => {
                    tracing::warn!(error = %Cause::from(&err), "mailer failed");
                    break;
                }
            }
            // Told to stop, it does so between two mails: one that's been sent is always
            // recorded as sent, or the next mailer would send it again.
            tokio::select! {
                biased;
                () = &mut shutdown => return Ok(()),
                () = std::future::ready(()) => {}
            }
        }
    }
}

/// Sends the next mail that's due, and returns whether there was one. A mail that can't
/// be sent is its job's to record, so this fails only as the database does.
/// `admin_url` is where hosts' links to set their password lead (`MailConfig`).
///
/// No transaction is open while the mail server has the mail, since it may take its time:
/// a lock on the job would keep its guest from deleting their answer or their address.
pub async fn send_next(
    config: &Config,
    from: &Mailbox,
    admin_url: Option<&str>,
    db: &PgPool,
    sender: &impl Sender,
) -> sqlx::Result<bool> {
    let Some(job) = outbox::claim_next(db).await? else {
        return Ok(false);
    };
    if let (Some(user), Some(lang)) = (&job.admin_user, job.lang) {
        // Their address goes in no log, as a guest's doesn't. A host deleted meanwhile
        // took the job along, and so did a guest or an event below.
        if let Some(host) = admin_user::find(db, user).await? {
            let mail =
                compose::compose_for_host(config, admin_url, job.kind, &host, lang, job.created_at);
            deliver(db, from, sender, &job, mail, None).await?;
        }
    } else if let Some(rsvp_id) = job.rsvp_id
        && let Some(guest) = rsvp::find(db, rsvp_id).await?
        && let Some(event) = event::find(db, guest.event_id).await?
    {
        let mail = compose::compose(config, job.kind, &guest, &event);
        deliver(db, from, sender, &job, mail, Some(guest.id)).await?;
    }
    Ok(true)
}

/// Sends a composed message and records its outcome. Identity fields and provider errors
/// stay out of logs; delivery details remain in the outbox.
/// `rsvp` is the guest's id, which a host's mail has none of.
async fn deliver(
    db: &PgPool,
    from: &Mailbox,
    sender: &impl Sender,
    job: &outbox::Job,
    composed: std::result::Result<Mail, &'static str>,
    rsvp: Option<Uuid>,
) -> sqlx::Result<()> {
    let rsvp = rsvp.map(tracing::field::display);
    let mail = match composed {
        Ok(mail) => mail,
        Err(reason) => {
            // Why it's dropped is in the composer's own words, as "address removed".
            tracing::info!(job = job.id, rsvp, kind = ?job.kind, reason, "mail dropped");
            MAILS.inc(&[("outcome", "dropped".into())]);
            outbox::mark_done(db, job.id, Some(reason)).await?;
            return Ok(());
        }
    };
    match sender.send(from, mail).await {
        Ok(()) => {
            tracing::info!(job = job.id, rsvp, kind = ?job.kind, "mail sent");
            MAILS.inc(&[("outcome", "sent".into())]);
            outbox::mark_done(db, job.id, None).await?;
        }
        Err(err) => {
            tracing::warn!(job = job.id, rsvp, kind = ?job.kind, attempt = job.attempts + 1, "mail failed, see outbox.last_error");
            MAILS.inc(&[("outcome", "failed".into())]);
            outbox::mark_failed(db, job.id, &format!("{err:#}")).await?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
