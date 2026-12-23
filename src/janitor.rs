//! `innby janitor`: enforces the retention promised in the privacy notice. Runs once and
//! exits; a Kubernetes CronJob runs it every hour.

use jiff::{SignedDuration, Timestamp};
use sqlx::PgPool;

use crate::{
    cause::Cause,
    db::{event, retention},
    mailer::compose::CONFIRM_WITHIN,
};

/// How long a sent mail's record is kept, for troubleshooting delivery.
pub const KEEP_SENT_MAIL: SignedDuration = SignedDuration::from_hours(7 * 24);
/// Each event, and every guest's data with it, is deleted this long after it starts.
pub const KEEP_AFTER_EVENT: SignedDuration = SignedDuration::from_hours(30 * 24);

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub emails_cleared: u64,
    pub mails_deleted: u64,
    pub rsvps_deleted: u64,
    /// Expired refresh tokens, logged-out JWTs and form tokens.
    pub tokens_deleted: u64,
}

/// Applies every rule, whatever becomes of the others, so one that can't doesn't keep the
/// rest of the data past its time. Fails, for the Job to show it, if any did.
pub async fn run(db: &PgPool, now: Timestamp) -> anyhow::Result<Report> {
    let mut failed = 0;
    let mut deleted = |rule: &'static str, done: sqlx::Result<u64>| {
        done.unwrap_or_else(|err| {
            tracing::error!(rule, error = %Cause::from(&err), "a retention rule failed");
            failed += 1;
            0
        })
    };
    // Events first: what most depends on being gone in time.
    let events = event::delete_started_by(db, now - KEEP_AFTER_EVENT).await;
    let rsvps_deleted = deleted("events", events);
    let emails = retention::clear_unconfirmed_emails(db, now - CONFIRM_WITHIN).await;
    let emails_cleared = deleted("unconfirmed addresses", emails);
    let mails = retention::delete_old_mail(db, now - KEEP_SENT_MAIL).await;
    let mails_deleted = deleted("mail", mails);
    let tokens = retention::delete_expired_tokens(db, now).await;
    let tokens_deleted = deleted("tokens", tokens);
    let report = Report {
        emails_cleared,
        mails_deleted,
        rsvps_deleted,
        tokens_deleted,
    };
    tracing::info!(
        emails_cleared,
        mails_deleted,
        rsvps_deleted,
        tokens_deleted,
        failed,
        "janitor done"
    );
    anyhow::ensure!(failed == 0, "{failed} of the retention rules failed");
    Ok(report)
}

/// How long the guests' data that's most overdue should have been gone by now, a kind at
/// a time: nothing in all while the janitor does its work, but for up to an hour between
/// two runs. For the metrics, since the janitor is gone before anyone could ask it.
pub async fn overdue(db: &PgPool, now: Timestamp) -> sqlx::Result<retention::Overdue> {
    retention::overdue(
        db,
        now - KEEP_AFTER_EVENT,
        now - CONFIRM_WITHIN,
        now - KEEP_SENT_MAIL,
    )
    .await
}

#[cfg(test)]
mod tests;
