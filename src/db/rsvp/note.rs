//! The hosts' notes on their guests, one each. A note is read here on its own and isn't
//! part of an `Rsvp`, which the guest's pages and the download of their data are made
//! from: what hosts write to each other can't end up there by being in the row.

use std::collections::HashMap;

use sqlx::PgExecutor;
use uuid::Uuid;

/// The longest note, as long as a guest's answer to an open question.
pub const MAX_NOTE: usize = 500;

/// A note as it's kept: trimmed, with a browser's `\r\n` as `\n`, and empty for none.
/// `None` for one too long, or with control characters other than line breaks and tabs,
/// which only a crafted request sends.
pub fn normalize_note(sent: &str) -> Option<String> {
    let note = sent.replace("\r\n", "\n").trim().to_owned();
    let fits = note.chars().count() <= MAX_NOTE
        && !note
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\t'));
    fits.then_some(note)
}

/// The hosts' note on the guest: empty if they've written none.
pub async fn note(db: impl PgExecutor<'_>, id: Uuid) -> sqlx::Result<String> {
    let note = sqlx::query_scalar!("select host_note from rsvp where id = $1", id)
        .fetch_optional(db)
        .await?;
    Ok(note.flatten().unwrap_or_default())
}

/// The hosts' notes on the event's guests, by the guest, for those that have one.
pub async fn notes(db: impl PgExecutor<'_>, event_id: Uuid) -> sqlx::Result<HashMap<Uuid, String>> {
    let notes = sqlx::query!(
        r#"select id, host_note as "note!" from rsvp
        where event_id = $1 and host_note is not null"#,
        event_id,
    )
    .fetch_all(db)
    .await?;
    Ok(notes.into_iter().map(|row| (row.id, row.note)).collect())
}

/// Keeps the note, which `normalize_note` made, in place of any before it; an empty one
/// takes it away. False if there's no such guest.
pub async fn set_note(db: impl PgExecutor<'_>, id: Uuid, note: &str) -> sqlx::Result<bool> {
    let result = sqlx::query!(
        "update rsvp set host_note = nullif($2, '') where id = $1",
        id,
        note,
    )
    .execute(db)
    .await?;
    Ok(result.rows_affected() == 1)
}
