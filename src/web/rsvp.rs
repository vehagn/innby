//! A guest's personal pages under `/r/{link}`, their tabs: Event (the event, the
//! calendar, their answer, and the message board below, from `board`) and the guest list here, the games in `games`, and
//! their details in `you`. `Guest` finds the guest behind a link for all of them.

use askama::Template;
use axum::{
    Form,
    extract::{FromRequestParts, Path, Query, State},
    http::{HeaderMap, StatusCode, request::Parts},
    response::{IntoResponse, Redirect, Response},
};
use jiff::Timestamp;
use serde::Deserialize;

use super::{
    AppState, PRIVACY_VERSION, board, games,
    maps::Maps,
    pages::{Page, PageError},
    remember,
    views::{
        DisplayChoice, EventView, FormPage, GuestList, GuestTab, GuestsPage, OpenQuestion,
        PartySize, Question, SentAnswers, guest_tabs,
    },
    you,
};
use crate::{
    db::{
        board::BoardState,
        event::Event,
        rsvp::{self, NameDisplay, Rsvp},
    },
    http::{cookie, render},
    i18n::{Asked, Lang, Messages, Offer},
    icons::TabLink,
    link::{IdLink, Purpose},
    paths::{self, GuestLinks},
    style::PageStyle,
};

/// The guest behind the `{link}` in the path. Malformed, forged, revoked and deleted
/// links are all turned away with the same page.
pub(super) struct Guest {
    pub link: String,
    /// The language to answer them in. On their pages it's what the request asks for
    /// of the languages their event is offered in, which may be fewer than the site's,
    /// so handlers go by this rather than asking for a `Lang` of their own. For a guest
    /// found another way, it's the one they last used.
    pub lang: Lang,
    pub rsvp: Rsvp,
    /// The event the guest is invited to.
    pub event: Event,
    /// The games the event offers, by id, which the config may no longer have.
    pub games: Vec<String>,
    /// What the event's message board is.
    pub board: BoardState,
    /// How the event's pages look, which the request is given once it's on one of them.
    pub style: PageStyle,
}

#[derive(Deserialize)]
struct LinkPath {
    link: String,
}

impl FromRequestParts<AppState> for Guest {
    type Rejection = PageError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, PageError> {
        let asked = Asked::from_parts(parts);
        // A link that doesn't work has no event: its page is in a language of the site's.
        let gone = || PageError::Gone(asked.among(Offer::current()));
        // By name: a path may hold more than the link, as a post's id.
        let Ok(Path(params)) = Path::<LinkPath>::from_request_parts(parts, state).await else {
            return Err(gone());
        };
        let link = params.link;
        let mut guest = Self::find(state, &link).await?.ok_or_else(gone)?;
        // From here on the request is offered the event's languages, the menu too.
        let offer = guest.event.details.offer(Offer::current());
        offer.install();
        guest.lang = asked.among(offer);
        guest.style.clone().install();
        Ok(guest)
    }
}

impl Guest {
    /// The guest a link leads to, if it's well-formed, genuine and current.
    pub(super) async fn find(state: &AppState, link: &str) -> sqlx::Result<Option<Self>> {
        let Ok(parsed) = link.parse::<IdLink>() else {
            return Ok(None);
        };
        let found = rsvp::find_with_events(&state.db, &[parsed.id]).await?;
        Ok(found
            .into_iter()
            .next()
            .and_then(|found| Self::checked(state, link, &parsed, found)))
    }

    /// The guest, if the link's signature is the one their RSVP has now: not forged, and
    /// not replaced by a new one.
    pub(super) fn checked(
        state: &AppState,
        link: &str,
        parsed: &IdLink,
        found: rsvp::WithEvent,
    ) -> Option<Self> {
        let rsvp::WithEvent {
            rsvp,
            event,
            games,
            board,
            style,
        } = found;
        let genuine = state
            .config
            .link_key
            .verify(Purpose::Rsvp, parsed, rsvp.link_nonce);
        genuine.then(|| Self {
            link: link.to_owned(),
            lang: rsvp.lang,
            rsvp,
            event,
            games,
            board,
            style,
        })
    }

    /// The guest's tabs, with Games only when the event offers any.
    pub(super) fn tabs(
        &self,
        state: &AppState,
        links: &GuestLinks,
        current: GuestTab,
    ) -> Vec<TabLink> {
        let games = games::offers_any(state, self);
        guest_tabs(self.lang.messages(), links, games, current)
    }
}

#[derive(Template)]
#[template(path = "rsvp.html")]
pub(super) struct RsvpPage<'a> {
    lang: Lang,
    t: &'static Messages,
    event: EventView<'a>,
    links: GuestLinks,
    rsvp: &'a Rsvp,
    /// The guest's current answer, e.g. "I'm coming · 3 people".
    status: String,
    /// Whether they're coming: the answer's button shows which is theirs.
    attending: bool,
    /// Whether they've said they aren't: the answer's button shows which is theirs.
    declined: bool,
    /// The answer's form has no `on`: it's this tab's (`_answer_form.html`).
    answer_on: Option<&'static str>,
    party_sizes: Vec<PartySize>,
    /// The guest's choice, or their full name if they haven't made one, since that's
    /// the default once they're coming.
    display_choices: Vec<DisplayChoice>,
    /// The host's question, with the guest's pick, if the event asks one.
    question: Option<Question>,
    /// The open questions, with the guest's answers.
    open_questions: Vec<OpenQuestion>,
    first_visit: bool,
    /// Whether the privacy notice has changed since the version they last saw.
    notice_changed: bool,
    /// Whether the event's time or place changed after they answered.
    changed: bool,
    accepts_answers: bool,
    /// A one-off confirmation after a change, e.g. "Saved!".
    flash: Option<&'static str>,
    /// Confetti, right after the guest says they're coming.
    celebrate: bool,
    /// The full link, shown right after a group sign-up so the guest can keep it.
    new_link: Option<String>,
    /// Whether this device remembers the guest, for the front page.
    remembered: bool,
    tabs: Vec<TabLink>,
    error: Option<&'static str>,
    /// The event's message board, below the answer, when it's for guests.
    pub(super) board: Option<board::Section>,
}

impl<'a> RsvpPage<'a> {
    pub(super) fn new(state: &AppState, guest: &'a Guest, headers: &HeaderMap) -> Self {
        let lang = guest.lang;
        let t = lang.messages();
        let rsvp = &guest.rsvp;
        let links = GuestLinks::new(&guest.link, lang);
        let tabs = guest.tabs(state, &links, GuestTab::Event);
        let event = &guest.event.details;
        let chosen = rsvp.name_display.unwrap_or(NameDisplay::Full);
        Self {
            lang,
            t,
            event: EventView::new(event, lang, Maps::of(headers)),
            links,
            rsvp,
            status: t.answer(rsvp.response, rsvp.party_size, rsvp.max_party_size),
            attending: rsvp.response == rsvp::Response::Attending,
            declined: rsvp.response == rsvp::Response::Declined,
            answer_on: None,
            party_sizes: PartySize::choices(t, rsvp.max_party_size, rsvp.party_size),
            display_choices: DisplayChoice::choices(t, &rsvp.name, chosen),
            question: Question::new(event, lang, rsvp.choice),
            open_questions: OpenQuestion::all(event, lang, &rsvp.answers),
            first_visit: rsvp.privacy_version.is_none(),
            // Versions are dates, so they sort as text.
            notice_changed: (rsvp.privacy_version.as_deref())
                .is_some_and(|seen| seen < PRIVACY_VERSION),
            changed: matches!(
                (guest.event.changed_at, rsvp.responded_at),
                (Some(changed), Some(answered)) if changed > answered
            ),
            accepts_answers: event.accepts_answers(Timestamp::now()),
            flash: None,
            celebrate: false,
            new_link: None,
            remembered: remember::remembers(headers, state.config.is_https(), guest),
            tabs,
            error: None,
            board: None,
        }
    }

    /// Whether the guest has answered, coming or not.
    fn answered(&self) -> bool {
        self.attending || self.declined
    }

    /// Whether they're offered the event for their calendar: unless they've said they
    /// can't come, or answers have closed without their saying they will.
    fn offers_calendar(&self) -> bool {
        self.attending || (self.accepts_answers && !self.declined)
    }

    /// Whether the answer's form gives way to a link to it on Update answer. Once the
    /// guest has answered, straight after as well, the card is their answer and no more:
    /// "Saved." and the answer itself say what was saved, and a slip is one tap away.
    /// The form stays while the time or place has changed since they answered, as the
    /// page then asks them to check it, and right after a group sign-up, which asks for a
    /// name alone, so the new guest says how many are coming and answers the host. Before
    /// they answer, on a first visit or a later one, the form is all there is, and so it
    /// is when it's shown again to fix.
    fn folded(&self) -> bool {
        self.answered() && !self.changed && self.new_link.is_none() && self.error.is_none()
    }
}

impl FormPage for RsvpPage<'_> {
    fn error_slot(&mut self) -> (&'static Messages, &mut Option<&'static str>) {
        (self.t, &mut self.error)
    }
}

/// What a guest's page confirms after a change, passed as `?notice=`.
#[derive(Clone, Copy)]
pub(super) enum Notice {
    Saved,
    Withdrawn,
    EmailSent,
    EmailRemoved,
    EmailConfirmed,
    Remembered,
    Forgotten,
    Posted,
    PostDeleted,
}

impl Notice {
    const ALL: [Self; 9] = [
        Self::Saved,
        Self::Withdrawn,
        Self::EmailSent,
        Self::EmailRemoved,
        Self::EmailConfirmed,
        Self::Remembered,
        Self::Forgotten,
        Self::Posted,
        Self::PostDeleted,
    ];

    pub(super) fn code(self) -> &'static str {
        match self {
            Self::Saved => "saved",
            Self::Withdrawn => "withdrawn",
            Self::EmailSent => "email_sent",
            Self::EmailRemoved => "email_removed",
            Self::EmailConfirmed => "email_confirmed",
            Self::Remembered => "remembered",
            Self::Forgotten => "forgotten",
            Self::Posted => "posted",
            Self::PostDeleted => "post_deleted",
        }
    }

    fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|notice| notice.code() == code)
    }

    fn text(self, t: &'static Messages) -> &'static str {
        match self {
            Self::Saved => &t.saved,
            Self::Withdrawn => &t.withdrawn_notice,
            Self::EmailSent => &t.email_sent_notice,
            Self::EmailRemoved => &t.email_removed_notice,
            Self::EmailConfirmed => &t.email_confirmed_notice,
            Self::Remembered => &t.remembered_notice,
            Self::Forgotten => &t.forgotten_notice,
            Self::Posted => &t.board_posted,
            Self::PostDeleted => &t.board_deleted_notice,
        }
    }

    /// What `?notice=` says to confirm, if it names a notice.
    pub(super) fn flash(notice: Option<&str>, t: &'static Messages) -> Option<&'static str> {
        notice
            .and_then(Self::from_code)
            .map(|notice| notice.text(t))
    }

    /// Back to one of the guest's pages after a change, to confirm it there
    /// (post/redirect/get): `pattern` is the page's, as `paths::RSVP_YOU`.
    pub(super) fn redirect(self, pattern: &str, link: &str, lang: Lang) -> Response {
        let page = paths::localized(&paths::path(pattern, link), lang);
        Redirect::to(&format!("{page}&notice={}", self.code())).into_response()
    }
}

/// The Event tab as a guest who hasn't answered yet sees it, for a host to look at the
/// event's style on: the event is theirs, the guest made up, and nothing on it works
/// (`PageStyle::preview`), its links leading nowhere.
pub(crate) fn preview(event: &Event, lang: Lang) -> Response {
    let t = lang.messages();
    let details = &event.details;
    let name = "Kari Nordmann";
    let guest = Rsvp {
        id: uuid::Uuid::nil(),
        event_id: event.id,
        name: name.into(),
        response: rsvp::Response::Pending,
        party_size: 1,
        max_party_size: 2,
        link_nonce: 0,
        lang,
        email: None,
        email_status: rsvp::EmailStatus::None,
        email_consent_at: None,
        privacy_version: None,
        responded_at: None,
        created_at: Timestamp::now(),
        group_id: None,
        name_display: None,
        choice: None,
        answers: Vec::new(),
    };
    let links = GuestLinks::new("preview", lang);
    let tabs = guest_tabs(t, &links, false, GuestTab::Event);
    render(RsvpPage {
        lang,
        t,
        event: EventView::new(details, lang, Maps::OpenStreetMap),
        links,
        rsvp: &guest,
        status: t.answer(guest.response, guest.party_size, guest.max_party_size),
        attending: false,
        declined: false,
        answer_on: None,
        party_sizes: PartySize::choices(t, guest.max_party_size, guest.party_size),
        display_choices: DisplayChoice::choices(t, name, NameDisplay::Full),
        question: Question::new(details, lang, None),
        open_questions: OpenQuestion::all(details, lang, &[]),
        first_visit: true,
        notice_changed: false,
        changed: false,
        accepts_answers: true,
        flash: None,
        // Its confetti is part of a look.
        celebrate: true,
        new_link: None,
        remembered: false,
        tabs,
        error: None,
        board: None,
    })
}

#[derive(Deserialize)]
pub struct ShowQuery {
    pub(super) notice: Option<String>,
    /// Set right after a group sign-up.
    new: Option<String>,
    /// The board's page, from 1.
    page: Option<usize>,
}

pub async fn show(
    State(state): State<AppState>,
    guest: Guest,
    headers: HeaderMap,
    Query(query): Query<ShowQuery>,
) -> Page {
    let mut page = RsvpPage::new(&state, &guest, &headers);
    let number = crate::board::page_number(query.page);
    page.board = board::section(&state, &guest, number, None).await?;
    let notice = query.notice.as_deref().and_then(Notice::from_code);
    let flash = notice.map(|notice| notice.text(page.t));
    // What a post did is said on the board, where the guest is.
    match (notice, &mut page.board) {
        (Some(Notice::Posted | Notice::PostDeleted), Some(board)) => board.flash = flash,
        _ => page.flash = flash,
    }
    page.celebrate = guest.rsvp.response == rsvp::Response::Attending
        && (matches!(notice, Some(Notice::Saved)) || query.new.is_some());
    page.new_link = query
        .new
        .map(|_| state.config.url(&paths::path(paths::RSVP, &guest.link)));
    Ok(render(page))
}

/// The guest list, with the guest marked in it.
pub async fn guests(State(state): State<AppState>, guest: Guest, headers: HeaderMap) -> Page {
    let lang = guest.lang;
    let guests = GuestList::load(&state.db, guest.event.id, Some(guest.rsvp.id)).await?;
    let t = lang.messages();
    let links = GuestLinks::new(&guest.link, lang);
    Ok(render(GuestsPage {
        lang,
        t,
        event: EventView::new(&guest.event.details, lang, Maps::of(&headers)),
        guests,
        tabs: guest.tabs(&state, &links, GuestTab::Guests),
        back: None,
    }))
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    Attending,
    /// Coming with one more, a button of its own where an invitation is for two.
    AttendingPlusOne,
    Declined,
}

/// The answer, as the Event tab sends it: coming or not, with how many, how the name
/// shows and the host's questions filled in first, so it's all given at once.
#[derive(Deserialize)]
pub struct AnswerForm {
    response: Answer,
    /// One unless the form says more: its list is left out when one is all there can be.
    #[serde(default = "one")]
    party_size: i32,
    name_display: Option<NameDisplay>,
    /// Ticked to have this device remember the guest; see `remember`.
    remember: Option<String>,
    /// Their pick for the host's question: empty for none.
    choice: Option<String>,
    /// Their answers to the open questions, a field each; see `OpenQuestion::parse`.
    #[serde(default)]
    answer_0: String,
    #[serde(default)]
    answer_1: String,
    #[serde(default)]
    answer_2: String,
    #[serde(default)]
    answer_3: String,
    #[serde(default)]
    answer_4: String,
    /// The tab the form was on, if not the Event tab: `you` for Update answer.
    on: Option<String>,
}

fn one() -> i32 {
    1
}

impl AnswerForm {
    fn answers(&self) -> SentAnswers<'_> {
        [
            &self.answer_0,
            &self.answer_1,
            &self.answer_2,
            &self.answer_3,
            &self.answer_4,
        ]
    }
}

/// Records the answer with the rest of the form, the same for "can't come": a word to
/// the host may come with it, and a guest who changes their mind finds the rest as they
/// left it. None of the rest is needed: a guest who picks and answers nothing is one
/// person, with nothing picked or answered.
pub async fn answer(
    State(state): State<AppState>,
    guest: Guest,
    headers: HeaderMap,
    Form(form): Form<AnswerForm>,
) -> Page {
    let lang = guest.lang;
    let https = state.config.is_https();
    let event = &guest.event.details;
    // Shown again to fix on the tab it came from, as sent, so nothing typed is lost.
    let refuse = async |status, pick: fn(&'static Messages) -> &'static str| -> Page {
        let sent: Vec<String> = form.answers().iter().map(|&a| a.to_owned()).collect();
        let open_questions = OpenQuestion::all(event, lang, &sent);
        if form.on.as_deref() == Some(you::ON) {
            let mut page = you::YouPage::new(&state, lang, &guest, &headers);
            page.open_questions = open_questions;
            return Ok(page.render_error(status, pick));
        }
        let mut page = RsvpPage::new(&state, &guest, &headers);
        page.open_questions = open_questions;
        page.board = board::section(&state, &guest, 0, None).await?;
        Ok(page.render_error(status, pick))
    };
    if !event.accepts_answers(Timestamp::now()) {
        return refuse(StatusCode::FORBIDDEN, |t| &t.answers_closed).await;
    }
    let party_size = match form.response {
        Answer::AttendingPlusOne => 2,
        _ => form.party_size,
    };
    if !(1..=guest.rsvp.max_party_size).contains(&party_size) {
        return refuse(StatusCode::UNPROCESSABLE_ENTITY, |t| &t.invalid_party_size).await;
    }
    let Ok(choice) = Question::parse(event, form.choice.as_deref()) else {
        return refuse(StatusCode::UNPROCESSABLE_ENTITY, |t| &t.invalid_choice).await;
    };
    let Ok(answers) = OpenQuestion::parse(event, form.answers()) else {
        return refuse(StatusCode::UNPROCESSABLE_ENTITY, |t| &t.invalid_answer).await;
    };
    let response = match form.response {
        Answer::Attending | Answer::AttendingPlusOne => rsvp::Response::Attending,
        Answer::Declined => rsvp::Response::Declined,
    };
    let id = guest.rsvp.id;
    // The form preselects the full name for a guest who hasn't chosen, as that's what
    // coming shows. Left so by a guest who can't come, the choice stays unmade, and
    // they're no one on the guest list either way.
    let name_display = match (guest.rsvp.name_display, form.name_display, response) {
        (None, Some(NameDisplay::Full), rsvp::Response::Declined) => None,
        (_, sent, _) => sent,
    };
    let details = rsvp::Details {
        party_size,
        name_display,
        choice,
        answers,
    };
    // Both or neither. None if they were deleted in the meantime.
    let mut tx = state.db.begin().await?;
    rsvp::respond(&mut *tx, id, response, lang, PRIVACY_VERSION)
        .await?
        .ok_or(PageError::Gone(lang))?;
    rsvp::set_details(&mut *tx, id, &details, lang, PRIVACY_VERSION)
        .await?
        .ok_or(PageError::Gone(lang))?;
    tx.commit().await?;
    tracing::info!(rsvp = %id, ?response, "rsvp answered");
    let saved = Notice::Saved.redirect(paths::RSVP, &guest.link, lang);
    Ok(
        match remember::as_answered(https, &headers, &guest, form.remember.is_some()) {
            Some(cookie) => cookie::with(saved, cookie),
            None => saved,
        },
    )
}

/// Takes the guest's answer back, to not answered yet (`rsvp::withdraw`), and shows
/// them the Event tab, where they're asked again.
pub async fn withdraw(State(state): State<AppState>, guest: Guest, headers: HeaderMap) -> Page {
    let lang = guest.lang;
    if !guest.event.details.accepts_answers(Timestamp::now()) {
        return Ok(you::YouPage::new(&state, lang, &guest, &headers)
            .render_error(StatusCode::FORBIDDEN, |t| &t.answers_closed));
    }
    rsvp::withdraw(&state.db, guest.rsvp.id)
        .await?
        .ok_or(PageError::Gone(lang))?;
    tracing::info!(rsvp = %guest.rsvp.id, "rsvp withdrawn");
    Ok(Notice::Withdrawn.redirect(paths::RSVP, &guest.link, lang))
}

/// The guest has seen that the privacy notice changed, so the Event tab stops saying it.
pub async fn notice_seen(State(state): State<AppState>, guest: Guest) -> Page {
    if !rsvp::see_notice(&state.db, guest.rsvp.id, PRIVACY_VERSION).await? {
        return Err(PageError::Gone(guest.lang));
    }
    let page = GuestLinks::new(&guest.link, guest.lang).page;
    Ok(Redirect::to(&page).into_response())
}

#[derive(Deserialize)]
pub struct ListingForm {
    name_display: NameDisplay,
}

/// Changes how the guest's name shows in the guest list, and nothing else: the answer's
/// form gives it too, but guests may change it at any time, and that form goes when
/// answers close.
pub async fn listing(
    State(state): State<AppState>,
    guest: Guest,
    Form(form): Form<ListingForm>,
) -> Page {
    let lang = guest.lang;
    if !rsvp::set_name_display(&state.db, guest.rsvp.id, form.name_display).await? {
        return Err(PageError::Gone(lang));
    }
    Ok(Notice::Saved.redirect(paths::RSVP_YOU, &guest.link, lang))
}

#[cfg(test)]
mod tests;
