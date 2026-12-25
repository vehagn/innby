//! The Update answer tab of a guest's pages, `/r/{link}/you`: their answer, with how
//! many are coming, how their name shows on the guest list and the host's questions,
//! their name if they signed up through a group's link, their e-mail address, whether
//! this device remembers them, their posts while the message board isn't shown, and their
//! data to download or delete. The Event tab asks for the answer until it's given, and
//! then leads here to change it. The answer is posted to `rsvp::answer`, the forms for the
//! address and the device to `email` and `remember`, and a post is deleted by
//! `board::delete`; all come back here.

use askama::Template;
use axum::{
    Form, Json,
    extract::{Query, State},
    http::{HeaderMap, StatusCode, header},
    response::IntoResponse,
};
use jiff::Timestamp;
use serde::Deserialize;

use super::{
    AppState,
    board::post_link,
    pages::{MessagePage, Page, PageError},
    remember,
    rsvp::{Guest, Notice, ShowQuery},
    views::{DisplayChoice, FormPage, GuestTab, OpenQuestion, PartySize, Question},
};
use crate::{
    db::{
        board,
        rsvp::{self, EmailStatus, NameDisplay, Response as Answer, Rsvp},
    },
    http::{cookie, render},
    i18n::{Lang, Messages},
    icons::TabLink,
    paths::{self, GuestLinks},
};

/// What the answer's form on this tab sends as `on`, to be shown here again to fix.
pub(super) const ON: &str = "you";

#[derive(Template)]
#[template(path = "you.html")]
pub(super) struct YouPage<'a> {
    lang: Lang,
    t: &'static Messages,
    title: &'a str,
    tabs: Vec<TabLink>,
    links: GuestLinks,
    rsvp: &'a Rsvp,
    /// Whether the answer may still change: not after the event's answers close.
    accepts_answers: bool,
    /// The guest's current answer, e.g. "I'm coming · 3 people".
    status: String,
    /// Whether they're coming, or have said they aren't: the answer's button shows
    /// which is theirs.
    attending: bool,
    declined: bool,
    /// Sent with the answer, so a mistake is shown here to fix.
    answer_on: Option<&'static str>,
    party_sizes: Vec<PartySize>,
    /// The guest's choice, or their full name if they haven't made one, since that's
    /// the default once they're coming; once answers have closed, as the list shows them.
    display_choices: Vec<DisplayChoice>,
    /// The host's question, with the guest's pick, if the event asks one.
    question: Option<Question>,
    /// The open questions, with the guest's answers, or as sent when shown to fix.
    pub(super) open_questions: Vec<OpenQuestion>,
    email_confirmed: bool,
    /// Whether this device remembers the guest.
    remembered: bool,
    /// What the guest has written on the message board, to delete, while the board isn't
    /// shown to guests: otherwise it's there, on the Event tab.
    posts: Vec<PutAway>,
    /// A one-off confirmation after a change, e.g. "Saved!".
    flash: Option<&'static str>,
    error: Option<&'static str>,
}

/// A post of the guest's that isn't shown to them on the board.
struct PutAway {
    when: String,
    /// As HTML, from its Markdown.
    body: String,
    delete: String,
}

impl<'a> YouPage<'a> {
    /// The page for `guest`, as the device the request came from sees it.
    pub(super) fn new(state: &AppState, lang: Lang, guest: &'a Guest, headers: &HeaderMap) -> Self {
        let t = lang.messages();
        let links = GuestLinks::new(&guest.link, lang);
        let (rsvp, event) = (&guest.rsvp, &guest.event.details);
        let accepts_answers = event.accepts_answers(Timestamp::now());
        // Without an answer to give with it, the choice starts as the list shows them.
        let chosen = match accepts_answers {
            true => rsvp.name_display.unwrap_or(NameDisplay::Full),
            false => rsvp.listed(),
        };
        Self {
            lang,
            t,
            title: event.title(lang),
            tabs: guest.tabs(state, &links, GuestTab::You),
            links,
            rsvp,
            accepts_answers,
            status: t.answer(rsvp.response, rsvp.party_size, rsvp.max_party_size),
            attending: rsvp.response == Answer::Attending,
            declined: rsvp.response == Answer::Declined,
            answer_on: Some(ON),
            party_sizes: PartySize::choices(t, rsvp.max_party_size, rsvp.party_size),
            display_choices: DisplayChoice::choices(t, &rsvp.name, chosen),
            question: Question::new(event, lang, rsvp.choice),
            open_questions: OpenQuestion::all(event, lang, &rsvp.answers),
            email_confirmed: guest.rsvp.email_status == EmailStatus::Confirmed,
            remembered: remember::remembers(headers, state.config.is_https(), guest),
            posts: Vec::new(),
            flash: None,
            error: None,
        }
    }

    /// Whether they're offered the event for their calendar: unless they've said they
    /// can't come, or answers have closed without their saying they will.
    fn offers_calendar(&self) -> bool {
        self.attending || (self.accepts_answers && !self.declined)
    }
}

impl FormPage for YouPage<'_> {
    fn error_slot(&mut self) -> (&'static Messages, &mut Option<&'static str>) {
        (self.t, &mut self.error)
    }
}

pub async fn show(
    State(state): State<AppState>,
    guest: Guest,
    headers: HeaderMap,
    Query(query): Query<ShowQuery>,
) -> Page {
    let lang = guest.lang;
    let mut page = YouPage::new(&state, lang, &guest, &headers);
    page.flash = Notice::flash(query.notice.as_deref(), page.t);
    if !guest.board.for_guests() {
        let tz = guest.event.details.starts_at.time_zone();
        let written = board::written_by(&state.db, guest.rsvp.id).await?;
        page.posts = written
            .into_iter()
            .map(|post| PutAway {
                when: lang.format_date(&post.created_at.to_zoned_datetime(tz.clone())),
                body: crate::markdown::to_html(&post.body),
                delete: post_link(&guest, paths::RSVP_BOARD_DELETE, post.id),
            })
            .collect();
    }
    Ok(render(page))
}

#[derive(Deserialize)]
pub struct NameForm {
    name: String,
}

/// Changes the name of a guest who signed up through a group's link, where they typed it
/// themselves. A personal invitation's name is the host's, who knows it by that name, so
/// its guest's page has no form for this and one sent anyway is refused.
pub async fn rename(
    State(state): State<AppState>,
    guest: Guest,
    headers: HeaderMap,
    Form(form): Form<NameForm>,
) -> Page {
    let lang = guest.lang;
    if guest.rsvp.is_invitation() {
        return Ok(StatusCode::FORBIDDEN.into_response());
    }
    let Some(name) = rsvp::normalize_name(&form.name, rsvp::NameKind::Person) else {
        return Ok(YouPage::new(&state, lang, &guest, &headers)
            .render_error(StatusCode::UNPROCESSABLE_ENTITY, |t| &t.invalid_name));
    };
    // The same name again changes nothing, so it isn't counted.
    if name != guest.rsvp.name && !state.name_limiter.check_guest(guest.rsvp.id) {
        return Ok(YouPage::new(&state, lang, &guest, &headers)
            .render_error(StatusCode::TOO_MANY_REQUESTS, |t| &t.name_error_busy));
    }
    if !rsvp::rename(&state.db, guest.rsvp.id, &name).await? {
        return Err(PageError::Gone(lang));
    }
    tracing::info!(rsvp = %guest.rsvp.id, "rsvp renamed");
    Ok(Notice::Saved.redirect(paths::RSVP_YOU, &guest.link, lang))
}

/// Everything kept about the guest (GDPR Art. 15 and 20): their reply, and their best
/// score in each game.
#[derive(serde::Serialize)]
struct Export<'a> {
    #[serde(flatten)]
    rsvp: &'a Rsvp,
    /// The host's question and the guest's pick, in their words rather than its place.
    #[serde(skip_serializing_if = "Option::is_none")]
    question: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    picked: Option<&'a str>,
    /// The open questions they answered, each with its answer, in their words too.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    open_answers: Vec<OpenAnswer<'a>>,
    scores: Vec<crate::db::games::Best>,
    /// What they wrote on the event's board, and how they voted there.
    posts: Vec<board::Written>,
    votes: Vec<board::Voted>,
}

#[derive(serde::Serialize)]
struct OpenAnswer<'a> {
    question: &'a str,
    answer: &'a str,
}

pub async fn export(State(state): State<AppState>, guest: Guest) -> Page {
    let scores = crate::db::games::of_guest(&state.db, guest.rsvp.id).await?;
    let posts = board::written_by(&state.db, guest.rsvp.id).await?;
    let votes = board::votes_by(&state.db, guest.rsvp.id).await?;
    let question = guest.event.details.question(guest.rsvp.lang);
    let picked = guest.rsvp.pick().and_then(|pick| {
        let choices = &question.as_ref()?.1;
        choices.get(pick).copied()
    });
    let open_answers = guest
        .event
        .details
        .open_questions(guest.rsvp.lang)
        .into_iter()
        .enumerate()
        .map(|(i, question)| OpenAnswer {
            question,
            answer: guest.rsvp.answer(i),
        })
        .filter(|open| !open.answer.is_empty())
        .collect();
    let export = Export {
        rsvp: &guest.rsvp,
        question: question.as_ref().map(|(question, _)| *question),
        picked,
        open_answers,
        scores,
        posts,
        votes,
    };
    let disposition = (
        header::CONTENT_DISPOSITION,
        r#"attachment; filename="rsvp.json""#,
    );
    Ok(([disposition], Json(export)).into_response())
}

#[derive(Deserialize)]
pub struct DeleteForm {
    confirm: Option<String>,
}

/// Deletes the RSVP for good (GDPR Art. 17).
pub async fn delete(
    State(state): State<AppState>,
    guest: Guest,
    headers: HeaderMap,
    Form(form): Form<DeleteForm>,
) -> Page {
    let lang = guest.lang;
    if form.confirm.is_none() {
        return Ok(YouPage::new(&state, lang, &guest, &headers)
            .render_error(StatusCode::UNPROCESSABLE_ENTITY, |t| &t.confirm_delete));
    }
    rsvp::delete(&state.db, guest.rsvp.id).await?;
    tracing::info!(rsvp = %guest.rsvp.id, "rsvp deleted by guest");
    let deleted = render(MessagePage::new(lang, |t| {
        (&t.deleted_title, &t.deleted_text)
    }));
    // A device that remembers the guest forgets them too.
    let https = state.config.is_https();
    Ok(match remember::remembers(&headers, https, &guest) {
        true => cookie::with(deleted, remember::forget_cookie(https, guest.rsvp.id)),
        false => deleted,
    })
}

#[cfg(test)]
mod tests;
