//! Guests' answers: invitations the host makes and sign-ups through group links, one
//! row each in `rsvp`.
//!
//! - `mod.rs`: the `Rsvp` row and the queries that make, find, change and delete one.
//! - `names`: cleaning up names and e-mail addresses, and how a name shows on the guest
//!   list (`NameDisplay`).
//! - `guest_list`: the guest list and the headcount of an event, or of them all.
//! - `note`: the hosts' notes on their guests, kept out of `Rsvp`.

mod guest_list;
mod names;
mod note;

pub use guest_list::{Headcount, guest_list, headcount, headcounts};
pub use names::{NameDisplay, NameKind, normalize_email, normalize_name};
pub use note::{MAX_NOTE, normalize_note, note, notes, set_note};

use jiff::Timestamp;
use serde::Serialize;
use sqlx::{PgExecutor, PgPool};
use uuid::Uuid;

use sqlx::types::Json;

use super::{
    board::BoardState,
    event::{self, Event},
    group::Group,
};
use crate::{
    i18n::{Lang, Texts},
    link::{LinkKey, Purpose},
    style::{Look, PageStyle, Style, ascii::Lettering},
    theme::Theme,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "rsvp_response", rename_all = "lowercase")]
pub enum Response {
    Pending,
    Attending,
    Declined,
}

impl Response {
    pub const ALL: [Self; 3] = [Self::Pending, Self::Attending, Self::Declined];

    /// Its name in the database, in the admin's `?show=`, and as the CSS class for its
    /// colour.
    pub fn code(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Attending => "attending",
            Self::Declined => "declined",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "email_status", rename_all = "lowercase")]
pub enum EmailStatus {
    None,
    Unconfirmed,
    Confirmed,
}

/// One invitation, or one sign-up through a group link: a guest or a household, and
/// their answer.
#[derive(Debug, Clone, Serialize)]
pub struct Rsvp {
    pub id: Uuid,
    pub event_id: Uuid,
    pub name: String,
    pub response: Response,
    pub party_size: i32,
    pub max_party_size: i32,
    pub link_nonce: i32,
    pub lang: Lang,
    pub email: Option<String>,
    pub email_status: EmailStatus,
    pub email_consent_at: Option<Timestamp>,
    pub privacy_version: Option<String>,
    pub responded_at: Option<Timestamp>,
    pub created_at: Timestamp,
    /// The group whose link the guest signed up through.
    pub group_id: Option<Uuid>,
    /// The guest's choice for the guest list, if they've made one.
    pub name_display: Option<NameDisplay>,
    /// Their pick among the event's choices, by its place in the list.
    pub choice: Option<i16>,
    /// Their answers to the event's open questions, in its questions' order: empty for
    /// one left blank, and none at all if they answered none.
    pub answers: Vec<String>,
}

/// A row as the query macros read it: the times that may be missing come as jiff-sqlx's
/// wrapper, which they can't turn into an `Option` of jiff's, so `Rsvp` is made from it.
pub(super) struct Row {
    id: Uuid,
    event_id: Uuid,
    name: String,
    response: Response,
    party_size: i32,
    max_party_size: i32,
    link_nonce: i32,
    lang: Lang,
    email: Option<String>,
    email_status: EmailStatus,
    email_consent_at: Option<jiff_sqlx::Timestamp>,
    privacy_version: Option<String>,
    responded_at: Option<jiff_sqlx::Timestamp>,
    created_at: Timestamp,
    group_id: Option<Uuid>,
    name_display: Option<NameDisplay>,
    choice: Option<i16>,
    answers: Vec<String>,
}

impl From<Row> for Rsvp {
    fn from(row: Row) -> Self {
        Self {
            id: row.id,
            event_id: row.event_id,
            name: row.name,
            response: row.response,
            party_size: row.party_size,
            max_party_size: row.max_party_size,
            link_nonce: row.link_nonce,
            lang: row.lang,
            email: row.email,
            email_status: row.email_status,
            email_consent_at: row.email_consent_at.map(jiff_sqlx::Timestamp::to_jiff),
            privacy_version: row.privacy_version,
            responded_at: row.responded_at.map(jiff_sqlx::Timestamp::to_jiff),
            created_at: row.created_at,
            group_id: row.group_id,
            name_display: row.name_display,
            choice: row.choice,
            answers: row.answers,
        }
    }
}

impl Rsvp {
    /// Whether the host invited them, rather than their signing up through a group link.
    pub fn is_invitation(&self) -> bool {
        self.group_id.is_none()
    }

    /// How the guest's name shows in the guest list right now.
    pub fn listed(&self) -> NameDisplay {
        NameDisplay::listed(self.response, self.name_display)
    }

    /// The guest's link as it is now, the `{link}` of their pages: having it is what
    /// lets someone in.
    pub fn link(&self, key: &LinkKey) -> String {
        key.link(Purpose::Rsvp, self.id, self.link_nonce)
    }

    /// Their pick for the host's question, as a place among the event's choices.
    pub fn pick(&self) -> Option<usize> {
        self.choice.and_then(|pick| usize::try_from(pick).ok())
    }

    /// Their answer to the open question at `place`: empty if they gave none.
    pub fn answer(&self, place: usize) -> &str {
        self.answers.get(place).map_or("", String::as_str)
    }
}

/// `query_as!` for whole `Rsvp` rows, read as a `Row`. The query macros only take string
/// literals (or literals joined by `+`), so this splices in the column list, with type
/// overrides for the enum columns:
///
/// - `query_rsvp!(select "from rsvp where …", args…)`
/// - `query_rsvp!("update rsvp set … where …" returning, args…)`
macro_rules! query_rsvp {
    (select $tail:tt $(, $arg:expr)* $(,)?) => {
        query_rsvp!(@ ["select"] [$tail] $(, $arg)*)
    };
    ($head:tt returning $(, $arg:expr)* $(,)?) => {
        query_rsvp!(@ [$head " returning"] [] $(, $arg)*)
    };
    (@ [$($head:tt)*] [$($tail:tt)*] $(, $arg:expr)*) => {
        sqlx::query_as!(
            Row,
            $($head +)*
            r#" id, event_id, name, response as "response: Response",
                party_size, max_party_size, link_nonce, lang as "lang: Lang", email,
                email_status as "email_status: EmailStatus", email_consent_at,
                privacy_version, responded_at, created_at, group_id,
                name_display as "name_display: NameDisplay", choice, answers "#
            $(+ $tail)*
            $(, $arg)*
        )
        .map(Rsvp::from)
    };
}

/// Creates an invitation to the event that the guest answers later through their link.
pub async fn create_invite(
    db: impl PgExecutor<'_>,
    event_id: Uuid,
    name: &str,
    max_party_size: i32,
) -> sqlx::Result<Rsvp> {
    query_rsvp!(
        // The guest's language is their event's until they answer in their own.
        "insert into rsvp (event_id, name, max_party_size, lang) \
         values ($1, $2, $3, (select lang from event where id = $1))" returning,
        event_id,
        name,
        max_party_size,
    )
    .fetch_one(db)
    .await
}

/// What someone gives when they sign up through a group's link: who they are, and no
/// more. How many are coming and the rest they give later, as `Details`.
pub struct SignUp<'a> {
    pub group: &'a Group,
    pub name: &'a str,
    pub name_display: NameDisplay,
    pub lang: Lang,
    /// The sign-up form's token: sent again, it finds this sign-up, not another.
    pub token: Option<&'a str>,
}

/// Creates an RSVP through a group link, which is "attending" from the start, for one
/// person until they say otherwise. A form whose token made one already gets that one
/// instead, with `false`: its first answer was lost on the way, or the guest pressed
/// twice.
pub async fn create_open(
    db: &PgPool,
    sign_up: &SignUp<'_>,
    privacy_version: &str,
) -> sqlx::Result<(Rsvp, bool)> {
    if let Some(made) = find_signed_up(db, sign_up).await? {
        return Ok((made, false));
    }
    let made = query_rsvp!(
        "insert into rsvp (event_id, group_id, name, response, max_party_size, \
            name_display, lang, privacy_version, responded_at, sign_up_token) \
         values ($7, $1, $2, 'attending', $3, $4, $5, $6, now(), $8) \
         on conflict (group_id, sign_up_token) where sign_up_token is not null \
         do nothing" returning,
        sign_up.group.id,
        sign_up.name,
        sign_up.group.max_party_size,
        sign_up.name_display as NameDisplay,
        sign_up.lang as Lang,
        privacy_version,
        sign_up.group.event_id,
        sign_up.token,
    )
    .fetch_optional(db)
    .await?;
    match made {
        Some(made) => Ok((made, true)),
        // The same form, sent twice at once: the other made it.
        None => find_signed_up(db, sign_up)
            .await?
            .map(|made| (made, false))
            .ok_or(sqlx::Error::RowNotFound),
    }
}

/// The sign-up this form's token made already, if any.
async fn find_signed_up(db: &PgPool, sign_up: &SignUp<'_>) -> sqlx::Result<Option<Rsvp>> {
    let Some(token) = sign_up.token else {
        return Ok(None);
    };
    query_rsvp!(
        select "from rsvp where group_id = $1 and sign_up_token = $2",
        sign_up.group.id,
        token,
    )
    .fetch_optional(db)
    .await
}

pub async fn find(db: impl PgExecutor<'_>, id: Uuid) -> sqlx::Result<Option<Rsvp>> {
    query_rsvp!(select "from rsvp where id = $1", id)
        .fetch_optional(db)
        .await
}

/// RSVPs by id, each with its event and the games it offers, in one query: what a link
/// leads to, before its signature is checked. The front page asks for all its remembered
/// links at once, so made-up ones cost a single round trip however many there are.
/// A guest with their event, as `find_with_events` finds them.
pub struct WithEvent {
    pub rsvp: Rsvp,
    pub event: Event,
    /// The games the event offers, by id.
    pub games: Vec<String>,
    /// What the event's message board is.
    pub board: BoardState,
    /// How the event's pages look.
    pub style: PageStyle,
}

pub async fn find_with_events(
    db: impl PgExecutor<'_>,
    ids: &[Uuid],
) -> sqlx::Result<Vec<WithEvent>> {
    let rows = sqlx::query!(
        r#"
        select r.id, r.event_id, r.name, r.response as "response: Response", r.party_size,
            r.max_party_size, r.link_nonce, r.lang as "lang: Lang", r.email,
            r.email_status as "email_status: EmailStatus", r.email_consent_at,
            r.privacy_version, r.responded_at, r.created_at, r.group_id,
            r.name_display as "name_display: NameDisplay",
            e.lang as "event_lang: Lang",
            e.title as "title: Json<Texts>", e.description as "description: Json<Texts>",
            e.location, e.starts_at, e.time_zone, e.rsvp_deadline, e.ends_at, e.changed_at,
            e.question as "question: Json<Texts>", e.choices as "choices: Json<Texts>",
            e.open_questions as "open_questions: Json<Texts>",
            e.langs, r.choice, r.answers,
            array(select g.game from event_game g where g.event_id = e.id order by g.game)
                as "games!",
            e.board as "board: BoardState",
            e.look, e.color_scheme as "color_scheme: Theme", e.ascii_art, e.title_emoji,
            e.ascii_title, e.css_version
        from rsvp r join event e on e.id = r.event_id
        where r.id = any($1)
        "#,
        ids,
    )
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| {
            let style = Style {
                look: Look::stored(&row.look),
                color_scheme: row.color_scheme,
                ascii_art: row.ascii_art,
                title_emoji: row.title_emoji,
                ascii_title: Lettering::stored(row.ascii_title.as_deref()),
                css: String::new(),
            };
            let version = row.css_version.as_deref();
            let style = PageStyle::of_event(row.event_id, style, version);
            let event = Event::from(event::Row {
                id: row.event_id,
                lang: row.event_lang,
                title: row.title,
                description: row.description,
                location: row.location,
                starts_at: row.starts_at.into(),
                time_zone: row.time_zone,
                rsvp_deadline: row.rsvp_deadline,
                ends_at: row.ends_at,
                changed_at: row.changed_at,
                question: row.question,
                choices: row.choices,
                open_questions: row.open_questions,
                langs: row.langs,
            });
            let rsvp = Rsvp::from(Row {
                id: row.id,
                event_id: row.event_id,
                name: row.name,
                response: row.response,
                party_size: row.party_size,
                max_party_size: row.max_party_size,
                link_nonce: row.link_nonce,
                lang: row.lang,
                email: row.email,
                email_status: row.email_status,
                email_consent_at: row.email_consent_at,
                privacy_version: row.privacy_version,
                responded_at: row.responded_at,
                created_at: row.created_at.into(),
                group_id: row.group_id,
                name_display: row.name_display,
                choice: row.choice,
                answers: row.answers,
            });
            WithEvent {
                rsvp,
                event,
                games: row.games,
                board: row.board,
                style,
            }
        })
        .collect())
}

/// The RSVP to this event that has confirmed the address. Others may hold it
/// unconfirmed.
pub async fn find_by_confirmed_email(
    db: impl PgExecutor<'_>,
    event_id: Uuid,
    email: &str,
) -> sqlx::Result<Option<Rsvp>> {
    query_rsvp!(
        select "from rsvp where event_id = $1 and email = $2 and email_status = 'confirmed'",
        event_id,
        email,
    )
    .fetch_optional(db)
    .await
}

/// Every RSVP that has confirmed the address, one per event at most.
pub async fn all_with_confirmed_email(
    db: impl PgExecutor<'_>,
    email: &str,
) -> sqlx::Result<Vec<Rsvp>> {
    query_rsvp!(select "from rsvp where email = $1 and email_status = 'confirmed' order by id", email)
        .fetch_all(db)
        .await
}

/// The event's RSVPs, oldest first (the ids are UUIDv7, so they sort by creation time).
pub async fn list(db: impl PgExecutor<'_>, event_id: Uuid) -> sqlx::Result<Vec<Rsvp>> {
    query_rsvp!(select "from rsvp where event_id = $1 order by id", event_id)
        .fetch_all(db)
        .await
}

/// Records the guest's answer: coming or not. Everything else they tell the host is in
/// `Details`, which they change apart from it.
pub async fn respond(
    db: impl PgExecutor<'_>,
    id: Uuid,
    response: Response,
    lang: Lang,
    privacy_version: &str,
) -> sqlx::Result<Option<Rsvp>> {
    query_rsvp!(
        "update rsvp \
         set response = $2, lang = $3, privacy_version = $4, responded_at = now() \
         where id = $1" returning,
        id,
        response as Response,
        lang as Lang,
        privacy_version,
    )
    .fetch_optional(db)
    .await
}

/// Takes the guest's answer back: they're as one who hasn't answered, and what they told
/// the host with it goes too, as it was said with an answer that no longer stands. How
/// their name shows stays, as that's about the guest list rather than the answer.
pub async fn withdraw(db: impl PgExecutor<'_>, id: Uuid) -> sqlx::Result<Option<Rsvp>> {
    query_rsvp!(
        "update rsvp \
         set response = 'pending', responded_at = null, party_size = 1, choice = null, \
            answers = '{}' \
         where id = $1" returning,
        id,
    )
    .fetch_optional(db)
    .await
}

/// What a guest tells the host besides whether they're coming, as their answer's form
/// sends it with the answer. A party size outside `1..=max_party_size` violates a check constraint, so
/// callers validate it first.
pub struct Details {
    pub party_size: i32,
    /// How their name shows on the guest list; none keeps what they chose before.
    pub name_display: Option<NameDisplay>,
    /// Their pick for the host's question, if the event asks one.
    pub choice: Option<i16>,
    /// Their answers to the open questions; see `Rsvp::answers`.
    pub answers: Vec<String>,
}

/// Records the guest's details, leaving their answer and when they gave it as they are:
/// how many are coming changes nothing about whether they are.
pub async fn set_details(
    db: impl PgExecutor<'_>,
    id: Uuid,
    details: &Details,
    lang: Lang,
    privacy_version: &str,
) -> sqlx::Result<Option<Rsvp>> {
    query_rsvp!(
        "update rsvp \
         set party_size = $2, name_display = coalesce($3, name_display), lang = $4, \
            privacy_version = $5, choice = $6, answers = $7 \
         where id = $1" returning,
        id,
        details.party_size,
        details.name_display as Option<NameDisplay>,
        lang as Lang,
        privacy_version,
        details.choice,
        &details.answers,
    )
    .fetch_optional(db)
    .await
}

/// Clears every pick for the event, when the host changes its choices: a pick is a
/// place in the list, which may now mean something else.
pub async fn clear_choices(db: impl PgExecutor<'_>, event_id: Uuid) -> sqlx::Result<u64> {
    let result = sqlx::query!(
        "update rsvp set choice = null where event_id = $1 and choice is not null",
        event_id
    )
    .execute(db)
    .await?;
    Ok(result.rows_affected())
}

/// Moves every guest's answers to where their questions now are, when the host changes
/// the event's open questions: `from[i]` is the place the `i`th question had, or `None`
/// for a new or reworded one, whose answers are those to another question. A guest left
/// with no answer keeps none at all.
pub async fn move_answers(
    db: impl PgExecutor<'_>,
    event_id: Uuid,
    from: &[Option<usize>],
) -> sqlx::Result<u64> {
    // Postgres's arrays count from 1, and an index of 0 reads as null.
    let from: Vec<i32> = from
        .iter()
        .map(|place| place.map_or(0, |place| i32::try_from(place).map_or(0, |i| i + 1)))
        .collect();
    let result = sqlx::query!(
        r#"
        update rsvp set answers = case
            when moved.answers = array_fill(''::text, array[cardinality(moved.answers)])
                then '{}'
            else moved.answers
        end
        from (
            select r.id, array(
                select coalesce(r.answers[place], '')
                from unnest($2::int[]) with ordinality as question(place, n)
                order by n
            ) as answers
            from rsvp r
            where r.event_id = $1 and r.answers <> '{}'
        ) moved
        where rsvp.id = moved.id
        "#,
        event_id,
        &from,
    )
    .execute(db)
    .await?;
    Ok(result.rows_affected())
}

pub async fn set_name_display(
    db: impl PgExecutor<'_>,
    id: Uuid,
    name_display: NameDisplay,
) -> sqlx::Result<bool> {
    let result = sqlx::query!(
        "update rsvp set name_display = $2 where id = $1",
        id,
        name_display as NameDisplay,
    )
    .execute(db)
    .await?;
    Ok(result.rows_affected() == 1)
}

pub const MAX_PARTY_SIZE: i32 = 20;

pub async fn rename(db: impl PgExecutor<'_>, id: Uuid, name: &str) -> sqlx::Result<bool> {
    let result = sqlx::query!("update rsvp set name = $2 where id = $1", id, name)
        .execute(db)
        .await?;
    Ok(result.rows_affected() == 1)
}

/// Records the version of the privacy notice the guest has seen. False if they're gone.
pub async fn see_notice(
    db: impl PgExecutor<'_>,
    id: Uuid,
    privacy_version: &str,
) -> sqlx::Result<bool> {
    let result = sqlx::query!(
        "update rsvp set privacy_version = $2 where id = $1",
        id,
        privacy_version,
    )
    .execute(db)
    .await?;
    Ok(result.rows_affected() == 1)
}

/// Stores a new, unconfirmed address with the guest's consent.
pub async fn set_email(
    db: impl PgExecutor<'_>,
    id: Uuid,
    email: &str,
    lang: Lang,
    privacy_version: &str,
) -> sqlx::Result<bool> {
    let result = sqlx::query!(
        r#"
        update rsvp
        set email = $2, email_status = 'unconfirmed', email_consent_at = now(), lang = $3,
            privacy_version = $4
        where id = $1
        "#,
        id,
        email,
        lang as Lang,
        privacy_version,
    )
    .execute(db)
    .await?;
    Ok(result.rows_affected() == 1)
}

/// Confirms the address, as long as it's still the one the confirmation was sent to and
/// no other RSVP to the same event has confirmed it first.
pub async fn confirm_email(db: impl PgExecutor<'_>, id: Uuid, email: &str) -> sqlx::Result<bool> {
    let result = sqlx::query!(
        r#"
        update rsvp set email_status = 'confirmed'
        where id = $1 and email = $2 and email_status = 'unconfirmed'
            and not exists (
                select from rsvp other
                where other.event_id = rsvp.event_id and other.email = $2
                    and other.email_status = 'confirmed'
            )
        "#,
        id,
        email,
    )
    .execute(db)
    .await?;
    Ok(result.rows_affected() == 1)
}

/// Forgets the address and the consent that came with it. The RSVP itself stays.
pub async fn remove_email(db: impl PgExecutor<'_>, id: Uuid) -> sqlx::Result<bool> {
    let result = sqlx::query!(
        r#"
        update rsvp set email = null, email_status = 'none', email_consent_at = null
        where id = $1 and email is not null
        "#,
        id,
    )
    .execute(db)
    .await?;
    Ok(result.rows_affected() == 1)
}

/// Changes an invitation's label and size. A party already larger than the new maximum
/// shrinks to fit.
pub async fn update_invite(
    db: impl PgExecutor<'_>,
    id: Uuid,
    name: &str,
    max_party_size: i32,
) -> sqlx::Result<bool> {
    let result = sqlx::query!(
        "update rsvp set name = $2, max_party_size = $3, party_size = least(party_size, $3) \
         where id = $1",
        id,
        name,
        max_party_size,
    )
    .execute(db)
    .await?;
    Ok(result.rows_affected() == 1)
}

/// Invalidates the guest's link by bumping its nonce. Returns the new nonce.
pub async fn revoke_link(db: impl PgExecutor<'_>, id: Uuid) -> sqlx::Result<Option<i32>> {
    sqlx::query_scalar!(
        "update rsvp set link_nonce = link_nonce + 1 where id = $1 returning link_nonce",
        id,
    )
    .fetch_optional(db)
    .await
}

/// Deletes the RSVP and, through `on delete cascade`, its pending mail.
pub async fn delete(db: impl PgExecutor<'_>, id: Uuid) -> sqlx::Result<bool> {
    let result = sqlx::query!("delete from rsvp where id = $1", id)
        .execute(db)
        .await?;
    Ok(result.rows_affected() == 1)
}

#[cfg(test)]
pub(crate) mod tests;
