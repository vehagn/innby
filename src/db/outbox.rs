//! Mail jobs, to guests and to hosts made in the admin UI. Whatever causes a mail writes
//! its job in the same transaction, and `innby mailer` sends them.

use jiff::{SignedDuration, Timestamp};
use sqlx::PgExecutor;
use uuid::Uuid;

use crate::i18n::Lang;

/// After this many failed sends a job is left alone; `last_error` says why.
pub const MAX_ATTEMPTS: i32 = 10;

/// How long a job is the mailer's that claimed it. One that stops before it says how the
/// mail went leaves the job to be tried again after this.
pub const CLAIMED_FOR: SignedDuration = SignedDuration::from_mins(5);

#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "outbox_kind", rename_all = "snake_case")]
pub enum Kind {
    /// The double opt-in link for a newly added address.
    ConfirmEmail,
    /// Tells an address's owner that someone tried to add it to another RSVP.
    EmailInUse,
    /// The guest's own RSVP link.
    RsvpLink,
    Reminder,
    /// The event's start, end or place changed.
    EventChanged,
    /// To a host made in the admin UI: a link to set a new password, which they asked
    /// for on the login page.
    PasswordReset,
    /// The same, for a first password, which an admin asked for when making them.
    PasswordSet,
}

#[derive(Debug, Clone)]
pub struct Job {
    pub id: i64,
    /// The guest it's for, or else the host made in the admin UI, in `lang`.
    pub rsvp_id: Option<Uuid>,
    pub admin_user: Option<String>,
    pub lang: Option<Lang>,
    pub kind: Kind,
    pub attempts: i32,
    pub created_at: Timestamp,
}

pub async fn enqueue(db: impl PgExecutor<'_>, rsvp_id: Uuid, kind: Kind) -> sqlx::Result<()> {
    sqlx::query!(
        "insert into outbox (rsvp_id, kind) values ($1, $2)",
        rsvp_id,
        kind as Kind,
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Like `enqueue`, but does nothing while the same mail is still waiting to go out, so
/// repeated clicks don't turn into repeated mails.
pub async fn enqueue_once(
    db: impl PgExecutor<'_>,
    rsvp_id: Uuid,
    kind: Kind,
) -> sqlx::Result<bool> {
    let result = sqlx::query!(
        r#"
        insert into outbox (rsvp_id, kind)
        select $1, $2
        where not exists (
            select from outbox
            where rsvp_id = $1 and kind = $2 and sent_at is null and attempts < $3
        )
        "#,
        rsvp_id,
        kind as Kind,
        MAX_ATTEMPTS,
    )
    .execute(db)
    .await?;
    Ok(result.rows_affected() == 1)
}

/// Queues a mail about a host's password, in `lang`, unless the same is still waiting to
/// go out. Returns whether it queued one.
pub async fn enqueue_for_host(
    db: impl PgExecutor<'_>,
    user: &str,
    kind: Kind,
    lang: Lang,
) -> sqlx::Result<bool> {
    let result = sqlx::query!(
        r#"
        insert into outbox (admin_user, lang, kind)
        select $1, $3, $2
        where not exists (
            select from outbox
            where admin_user = $1 and kind = $2 and sent_at is null and attempts < $4
        )
        "#,
        user,
        kind as Kind,
        lang as Lang,
        MAX_ATTEMPTS,
    )
    .execute(db)
    .await?;
    Ok(result.rows_affected() == 1)
}

/// Drops the guest's unsent mail, e.g. when they remove their address.
pub async fn cancel_unsent(db: impl PgExecutor<'_>, rsvp_id: Uuid) -> sqlx::Result<u64> {
    let result = sqlx::query!(
        "delete from outbox where rsvp_id = $1 and sent_at is null",
        rsvp_id,
    )
    .execute(db)
    .await?;
    Ok(result.rows_affected())
}

/// The next job that's due, if any, which is then the caller's for `CLAIMED_FOR`: it isn't
/// due again until then, so other mailers leave it alone, with no lock held on it.
pub async fn claim_next(db: impl PgExecutor<'_>) -> sqlx::Result<Option<Job>> {
    sqlx::query_as!(
        Job,
        r#"
        update outbox set next_try_at = now() + make_interval(secs => $2)
        where id = (
            select id from outbox
            where sent_at is null and next_try_at <= now() and attempts < $1
            order by id
            limit 1
            for update skip locked
        )
        returning id, rsvp_id, admin_user, lang as "lang: Lang", kind as "kind: Kind", attempts,
            created_at
        "#,
        MAX_ATTEMPTS,
        CLAIMED_FOR.as_secs_f64(),
    )
    .fetch_optional(db)
    .await
}

/// How many jobs aren't sent, for the metrics: those still to be tried, and those given
/// up on after `MAX_ATTEMPTS`.
pub async fn unsent(db: impl PgExecutor<'_>) -> sqlx::Result<(i64, i64)> {
    let row = sqlx::query!(
        r#"
        select
            count(*) filter (where attempts < $1) as "waiting!",
            count(*) filter (where attempts >= $1) as "given_up!"
        from outbox
        where sent_at is null
        "#,
        MAX_ATTEMPTS,
    )
    .fetch_one(db)
    .await?;
    Ok((row.waiting, row.given_up))
}

/// Marks a job done. `note` records why a job was dropped without sending.
pub async fn mark_done(db: impl PgExecutor<'_>, id: i64, note: Option<&str>) -> sqlx::Result<()> {
    sqlx::query!(
        "update outbox set sent_at = now(), last_error = $2 where id = $1",
        id,
        note,
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Records a failed send and retries with exponential backoff: 1, 2, 4… minutes, at
/// most 6 hours apart.
pub async fn mark_failed(db: impl PgExecutor<'_>, id: i64, error: &str) -> sqlx::Result<()> {
    sqlx::query!(
        r#"
        update outbox
        set attempts = attempts + 1,
            last_error = $2,
            next_try_at = now() + least(interval '1 minute' * power(2, attempts), interval '6 hours')
        where id = $1
        "#,
        id,
        error,
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Queues a reminder for every guest with a confirmed address who hasn't declined and
/// hasn't had one lately: as long as the janitor keeps a record of mail that was sent
/// (`janitor::KEEP_SENT_MAIL`), which is also as long as anyone can know. Returns how many
/// were queued.
pub async fn queue_reminders(db: impl PgExecutor<'_>, event_id: Uuid) -> sqlx::Result<u64> {
    let result = sqlx::query!(
        r#"
        insert into outbox (rsvp_id, kind)
        select id, 'reminder'
        from rsvp
        where event_id = $1 and email_status = 'confirmed' and response <> 'declined'
            and not exists (select from outbox where rsvp_id = rsvp.id and kind = 'reminder')
        "#,
        event_id,
    )
    .execute(db)
    .await?;
    Ok(result.rows_affected())
}

/// Tells every guest with a confirmed address that the event's start, end or place
/// changed, whatever their answer: a new date may suit one who declined. A guest whose
/// notice is still waiting isn't queued another; it says what the event is when it goes.
/// Returns how many were queued.
pub async fn queue_change_notices(db: impl PgExecutor<'_>, event_id: Uuid) -> sqlx::Result<u64> {
    let result = sqlx::query!(
        r#"
        insert into outbox (rsvp_id, kind)
        select id, 'event_changed'
        from rsvp
        where event_id = $1 and email_status = 'confirmed'
            and not exists (
                select from outbox
                where rsvp_id = rsvp.id and kind = 'event_changed' and sent_at is null
                    and attempts < $2
            )
        "#,
        event_id,
        MAX_ATTEMPTS,
    )
    .execute(db)
    .await?;
    Ok(result.rows_affected())
}

#[cfg(test)]
mod tests {
    use sqlx::PgPool;

    use super::*;
    use crate::{
        db::rsvp::{self, Response},
        i18n::Lang,
        web::PRIVACY_VERSION,
    };

    async fn kinds(pool: &PgPool) -> Vec<(Kind, bool)> {
        sqlx::query!(
            r#"select kind as "kind: Kind", sent_at is not null as "sent!" from outbox order by id"#
        )
        .fetch_all(pool)
        .await
        .unwrap()
        .into_iter()
        .map(|row| (row.kind, row.sent))
        .collect()
    }

    #[sqlx::test]
    async fn enqueue_once_skips_duplicates_while_unsent(pool: PgPool) -> sqlx::Result<()> {
        let guest = rsvp::create_invite(
            &pool,
            crate::db::event::tests::event(&pool).await.id,
            "Kari",
            1,
        )
        .await?;
        assert!(enqueue_once(&pool, guest.id, Kind::RsvpLink).await?);
        assert!(!enqueue_once(&pool, guest.id, Kind::RsvpLink).await?);
        assert!(enqueue_once(&pool, guest.id, Kind::Reminder).await?);

        let job = claim_next(&pool).await?.unwrap();
        assert!(
            !enqueue_once(&pool, guest.id, Kind::RsvpLink).await?,
            "it's on its way"
        );
        mark_done(&pool, job.id, None).await?;
        assert!(enqueue_once(&pool, guest.id, Kind::RsvpLink).await?);
        Ok(())
    }

    #[sqlx::test]
    async fn claimed_jobs_are_skipped_by_others(pool: PgPool) -> sqlx::Result<()> {
        let guest = rsvp::create_invite(
            &pool,
            crate::db::event::tests::event(&pool).await.id,
            "Kari",
            1,
        )
        .await?;
        enqueue(&pool, guest.id, Kind::RsvpLink).await?;
        enqueue(&pool, guest.id, Kind::Reminder).await?;

        assert_eq!(claim_next(&pool).await?.unwrap().kind, Kind::RsvpLink);
        assert_eq!(claim_next(&pool).await?.unwrap().kind, Kind::Reminder);
        assert!(claim_next(&pool).await?.is_none());

        // Whoever claimed the first has stopped without a word, so it's tried again.
        sqlx::query!(
            "update outbox set next_try_at = next_try_at - make_interval(secs => $1)
             where kind = 'rsvp_link'",
            CLAIMED_FOR.as_secs_f64(),
        )
        .execute(&pool)
        .await?;
        let again = claim_next(&pool).await?.unwrap();
        assert_eq!((again.kind, again.attempts), (Kind::RsvpLink, 0));
        assert!(claim_next(&pool).await?.is_none());
        Ok(())
    }

    #[sqlx::test]
    async fn failures_back_off_and_give_up(pool: PgPool) -> sqlx::Result<()> {
        let guest = rsvp::create_invite(
            &pool,
            crate::db::event::tests::event(&pool).await.id,
            "Kari",
            1,
        )
        .await?;
        enqueue(&pool, guest.id, Kind::RsvpLink).await?;
        let job = claim_next(&pool).await?.unwrap();
        mark_failed(&pool, job.id, "connection refused").await?;
        assert!(claim_next(&pool).await?.is_none(), "not due yet");
        sqlx::query!(
            "update outbox set next_try_at = now(), attempts = $1",
            MAX_ATTEMPTS
        )
        .execute(&pool)
        .await?;
        assert!(claim_next(&pool).await?.is_none(), "given up");
        Ok(())
    }

    #[sqlx::test]
    async fn reminders_go_to_confirmed_guests_once(pool: PgPool) -> sqlx::Result<()> {
        let mut confirmed = Vec::new();
        for (name, email) in [("Kari", "kari@example.com"), ("Ola", "ola@example.com")] {
            let guest = rsvp::create_invite(
                &pool,
                crate::db::event::tests::event(&pool).await.id,
                name,
                1,
            )
            .await?;
            rsvp::set_email(&pool, guest.id, email, Lang::NB, PRIVACY_VERSION).await?;
            rsvp::confirm_email(&pool, guest.id, email).await?;
            confirmed.push(guest);
        }
        rsvp::respond(
            &pool,
            confirmed[1].id,
            Response::Declined,
            Lang::NB,
            PRIVACY_VERSION,
        )
        .await?;
        let unconfirmed = rsvp::create_invite(
            &pool,
            crate::db::event::tests::event(&pool).await.id,
            "Per",
            1,
        )
        .await?;
        rsvp::set_email(
            &pool,
            unconfirmed.id,
            "per@example.com",
            Lang::NB,
            PRIVACY_VERSION,
        )
        .await?;

        assert_eq!(
            queue_reminders(&pool, crate::db::event::tests::event(&pool).await.id).await?,
            1
        );
        assert_eq!(
            queue_reminders(&pool, crate::db::event::tests::event(&pool).await.id).await?,
            0
        );
        assert_eq!(kinds(&pool).await, [(Kind::Reminder, false)]);

        cancel_unsent(&pool, confirmed[0].id).await?;
        assert!(kinds(&pool).await.is_empty());
        Ok(())
    }
}
