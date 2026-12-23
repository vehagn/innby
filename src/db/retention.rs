//! Deleting what we no longer need. `innby janitor` runs these every hour.
//! A guest's RSVP, with its pick and answers to the host's questions and the hosts' note
//! on them, goes with its event (`event::delete_started_by`), or sooner when the guest
//! deletes it.
//! A stored host account's UUID is kept only with its account row and has no separate
//! retention period.
//! A host's name and role on a board post, and their votes on posts, go with the post
//! or its event (`board::delete`, `event::delete_started_by`).
//! A host who plays an event's games, by name, and their scores, go when they stop
//! playing, or with the event (`games::leave`, `event::delete_started_by`).

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use sqlx::{PgExecutor, PgPool};

use super::outbox::MAX_ATTEMPTS;

/// Clears addresses that were never confirmed since before `cutoff`, along with their
/// unsent mail. Returns how many were cleared.
pub async fn clear_unconfirmed_emails(db: &PgPool, cutoff: Timestamp) -> sqlx::Result<u64> {
    let mut tx = db.begin().await?;
    let cleared = sqlx::query_scalar!(
        r#"
        update rsvp set email = null, email_status = 'none', email_consent_at = null
        where email_status = 'unconfirmed' and email_consent_at < $1
        returning id
        "#,
        cutoff.to_sqlx(),
    )
    .fetch_all(&mut *tx)
    .await?;
    sqlx::query!(
        "delete from outbox where rsvp_id = any($1) and sent_at is null",
        &cleared,
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(cleared.len() as u64)
}

/// Deletes what the logins and the admin's forms leave behind once it's no use: refresh
/// tokens and logged-out JWTs that have expired, and form tokens from more than a day
/// ago. A login, a logout or a form sweeps its own table as it writes; this does when
/// nobody has come by. Returns how many rows went.
pub async fn delete_expired_tokens(db: &PgPool, now: Timestamp) -> sqlx::Result<u64> {
    let deleted = sqlx::query_scalar!(
        r#"
        with tokens as (delete from admin_refresh_token where expires_at <= $1 returning 1),
            jwts as (delete from admin_revoked_jwt where expires_at <= $1 returning 1),
            forms as (
                delete from admin_form_sent where sent_at <= $1 - interval '1 day' returning 1
            )
        select (select count(*) from tokens) + (select count(*) from jwts)
            + (select count(*) from forms) as "deleted!"
        "#,
        now.to_sqlx(),
    )
    .fetch_one(db)
    .await?;
    Ok(deleted as u64)
}

/// Deletes mail jobs that were sent, or given up on, before `cutoff`.
pub async fn delete_old_mail(db: impl PgExecutor<'_>, cutoff: Timestamp) -> sqlx::Result<u64> {
    let result = sqlx::query!(
        r#"
        delete from outbox
        where sent_at < $1 or (sent_at is null and attempts >= $2 and created_at < $1)
        "#,
        cutoff.to_sqlx(),
        MAX_ATTEMPTS,
    )
    .execute(db)
    .await?;
    Ok(result.rows_affected())
}

/// How many seconds past its time the oldest of each kind of guests' data is; 0 for none.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Overdue {
    /// Events, and everything in them.
    pub events: f64,
    /// Addresses nobody confirmed.
    pub addresses: f64,
    /// Records of sent mail.
    pub mail: f64,
}

/// What the rules above should have deleted and haven't, going by the same cutoffs.
pub async fn overdue(
    db: impl PgExecutor<'_>,
    events: Timestamp,
    addresses: Timestamp,
    mail: Timestamp,
) -> sqlx::Result<Overdue> {
    sqlx::query_as!(
        Overdue,
        r#"
        select
            coalesce((
                select extract(epoch from $1 - min(starts_at)) from event where starts_at <= $1
            ), 0)::float8 as "events!",
            coalesce((
                select extract(epoch from $2 - min(email_consent_at)) from rsvp
                where email_status = 'unconfirmed' and email_consent_at < $2
            ), 0)::float8 as "addresses!",
            coalesce((
                select extract(epoch from $3 - min(coalesce(sent_at, created_at))) from outbox
                where sent_at < $3 or (sent_at is null and attempts >= $4 and created_at < $3)
            ), 0)::float8 as "mail!"
        "#,
        events.to_sqlx(),
        addresses.to_sqlx(),
        mail.to_sqlx(),
        MAX_ATTEMPTS,
    )
    .fetch_one(db)
    .await
}
