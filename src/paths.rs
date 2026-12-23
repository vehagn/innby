//! Every path the two sites serve. The routers register these patterns and links are
//! built from the same ones, so a path changes in one place.

use std::{borrow::Borrow, fmt::Display};

use uuid::Uuid;

use crate::{
    i18n::Lang,
    style::PageStyle,
    theme::{self, Theme},
};

// The public site. A `{link}` is a signed link from `crate::link`.
pub const HOME: &str = "/";
pub const PRIVACY: &str = "/privacy";
pub const LOST: &str = "/lost";
pub const STYLESHEET: &str = "/static/style.css";
/// The looks' pictures, which the stylesheet asks for.
pub const ART: &str = "/static/art/{picture}";
/// An event's own CSS, which its guests' pages link after the stylesheet.
pub const EVENT_STYLESHEET: &str = "/styles/{event}";
pub const ROBOTS: &str = "/robots.txt";
pub const FAVICON: &str = "/static/favicon.svg";
/// Where browsers look for an icon unasked, so the old format's is at the root.
pub const FAVICON_ICO: &str = "/favicon.ico";
pub const APPLE_TOUCH_ICON: &str = "/apple-touch-icon.png";
pub const HEALTH: &str = "/healthz";
pub const READY: &str = "/readyz";
pub const RSVP: &str = "/r/{link}";
pub const RSVP_NAME: &str = "/r/{link}/name";
pub const RSVP_GUESTS: &str = "/r/{link}/guests";
pub const RSVP_GAMES: &str = "/r/{link}/games";
/// Posting on the event's message board, which the guest's Event tab shows.
pub const RSVP_BOARD: &str = "/r/{link}/board";
pub const RSVP_BOARD_VOTE: &str = "/r/{link}/board/{post}/vote";
pub const RSVP_BOARD_DELETE: &str = "/r/{link}/board/{post}/delete";
/// Saying they've seen that the privacy notice changed.
pub const RSVP_NOTICE_SEEN: &str = "/r/{link}/notice";
/// The guest's details: their name, e-mail, this device, their data.
pub const RSVP_YOU: &str = "/r/{link}/you";
/// Taking the answer back, to not answered yet.
pub const RSVP_WITHDRAW: &str = "/r/{link}/withdraw";
pub const RSVP_LISTING: &str = "/r/{link}/listing";
pub const RSVP_EXPORT: &str = "/r/{link}/export";
pub const RSVP_CALENDAR: &str = "/r/{link}/event.ics";
pub const RSVP_DELETE: &str = "/r/{link}/delete";
pub const RSVP_REMEMBER: &str = "/r/{link}/remember";
pub const RSVP_FORGET: &str = "/r/{link}/forget";
pub const FORGET: &str = "/forget";
pub const RSVP_EMAIL: &str = "/r/{link}/email";
pub const RSVP_EMAIL_REMOVE: &str = "/r/{link}/email/remove";
pub const JOIN: &str = "/join/{link}";
pub const JOIN_GUESTS: &str = "/join/{link}/guests";
pub const CONFIRM_EMAIL: &str = "/e/{link}";
/// What the minigames call from their own origin, authorised by a score token rather
/// than the page they're on; see `web::games`.
pub const GAME_SCORES: &str = "/api/games/{game}/scores";
/// The same for a game's own server, on the internal port (`INNBY_INTERNAL_LISTEN`).
pub const INTERNAL_GAME_SCORES: &str = "/internal/games/{game}/scores";
pub const INTERNAL_GAME_PLAYER: &str = "/internal/games/{game}/player";
/// On the metrics' own port (`crate::metrics`), not the sites'.
pub const METRICS: &str = "/metrics";

// The admin site. `HOME` lists the events; each event's pages are under `EVENT`, and its
// guests and groups have pages of their own. Each parameter is named for what it is,
// which `admin::role::for_event` reads to find the event a page is about.
/// The New event tab: its form, and creating the event.
pub const EVENTS_NEW: &str = "/events/new";
pub const EVENT: &str = "/events/{event}";
pub const EVENT_RESPONSES: &str = "/events/{event}/responses";
pub const EVENT_INVITATIONS: &str = "/events/{event}/invitations";
pub const EVENT_GROUPS: &str = "/events/{event}/groups";
pub const EVENT_DETAILS: &str = "/events/{event}/details";
pub const EVENT_DELETE: &str = "/events/{event}/delete";
pub const EVENT_CSV: &str = "/events/{event}/guests.csv";
pub const EVENT_EXPORT: &str = "/events/{event}/event.toml";
pub const EVENTS_IMPORT: &str = "/events/import";
pub const EVENT_REMINDERS: &str = "/events/{event}/reminders";
pub const EVENT_QR: &str = "/events/{event}/qr-style";
/// How the event's pages look, the page as a guest would see it, and the host's own CSS
/// for that page.
pub const EVENT_STYLE: &str = "/events/{event}/style";
pub const EVENT_STYLE_PREVIEW: &str = "/events/{event}/style/preview";
pub const EVENT_STYLE_CSS: &str = "/events/{event}/style/event.css";
pub const EVENT_GAMES: &str = "/events/{event}/games";
pub const EVENT_GAMES_OFFER: &str = "/events/{event}/games/offer";
pub const EVENT_GAMES_PLAYERS: &str = "/events/{event}/games/players";
pub const EVENT_GAMES_LEAVE: &str = "/events/{event}/games/players/delete";
pub const EVENT_GAMES_SCORE_DELETE: &str = "/events/{event}/games/scores/delete";
pub const EVENT_BOARD: &str = "/events/{event}/board";
pub const EVENT_BOARD_POSTS: &str = "/events/{event}/board/posts";
pub const EVENT_BOARD_DELETE: &str = "/events/{event}/board/{post}/delete";
pub const EVENT_BOARD_VOTE: &str = "/events/{event}/board/{post}/vote";
pub const EVENT_ACCESS: &str = "/events/{event}/access";
pub const EVENT_ACCESS_REMOVE: &str = "/events/{event}/access/remove";
pub const GUEST: &str = "/guests/{guest}";
/// The hosts' note on the guest.
pub const GUEST_NOTE: &str = "/guests/{guest}/note";
pub const GUEST_REVOKE: &str = "/guests/{guest}/revoke";
pub const GUEST_DELETE: &str = "/guests/{guest}/delete";
pub const GUEST_QR: &str = "/guests/{guest}/qr.svg";
pub const GROUP: &str = "/groups/{group}";
pub const GROUP_REVOKE: &str = "/groups/{group}/revoke";
pub const GROUP_DELETE: &str = "/groups/{group}/delete";
pub const GROUP_QR: &str = "/groups/{group}/qr.svg";
/// The password users an admin makes, by name.
pub const USERS: &str = "/users";
pub const USER: &str = "/users/{user}";
pub const USER_DELETE: &str = "/users/{user}/delete";
/// The languages the site offers guests, for admins.
pub const LANGUAGES: &str = "/languages";
pub const LOGIN: &str = "/login";
/// Logging in through the OpenID Connect provider, and coming back from it.
pub const LOGIN_OIDC: &str = "/login/oidc";
pub const LOGIN_OIDC_CALLBACK: &str = crate::config::OIDC_CALLBACK;
pub const LOGOUT: &str = "/logout";
/// Asking for a link to set a new password, and the link, under the user's name.
pub const LOGIN_FORGOT: &str = "/login/forgot";
pub const PASSWORD: &str = "/password/{user}/{token}";
/// A password user's own page: their address and password.
pub const ACCOUNT: &str = "/account";
pub const ACCOUNT_PASSWORD: &str = "/account/password";

/// A pattern with its one parameter filled in: `path(RSVP, link)` is `/r/{link}`.
pub fn path(pattern: &str, value: impl Display) -> String {
    let (head, rest) = pattern
        .split_once('{')
        .expect("the pattern has a parameter");
    let (_, tail) = rest.split_once('}').expect("the parameter is closed");
    format!("{head}{value}{tail}")
}

/// The path in a language, and in the colour scheme the guest picked, if they did. Links
/// carry both, since the site sets no cookies.
pub fn localized(path: &str, lang: Lang) -> String {
    format!("{path}{}", themed(lang, Theme::picked()))
}

/// The query for this page in a language, and in a colour scheme if one's picked, for the
/// switches. Takes a reference too, as templates pass one.
pub fn themed(lang: impl Borrow<Lang>, picked: Option<Theme>) -> String {
    let lang = lang.borrow().code();
    match picked {
        Some(theme) => format!("?lang={lang}&theme={}", theme.code()),
        None => format!("?lang={lang}"),
    }
}

/// The colour scheme switch on a public page in this language.
pub fn theme_choices(lang: impl Borrow<Lang>) -> Vec<theme::Choice> {
    let lang = *lang.borrow();
    if PageStyle::current().preview.is_some() {
        // What a host tries here is the guest's, and leaves the admin UI's as it is.
        let page = themed(lang, Theme::picked());
        return Theme::choices(|theme| format!("{page}&guest_theme={}", theme.code()));
    }
    Theme::choices(|theme| themed(lang, Some(theme)))
}

/// An admin path under the admin UI's prefix: `/` under `/admin` is `/admin`, and
/// `/events` is `/admin/events`.
pub fn admin_under(prefix: &str, path: &str) -> String {
    if prefix.is_empty() {
        return path.to_owned();
    }
    match path.strip_prefix('/') {
        Some(rest) if rest.is_empty() || rest.starts_with(['?', '#']) => format!("{prefix}{rest}"),
        _ => format!("{prefix}{path}"),
    }
}

/// An admin path, under the admin UI's prefix, in the language and colour scheme the
/// host picked, if they did.
pub fn admin(path: &str) -> String {
    let path = admin_under(&crate::admin::prefix(), path);
    let (path, fragment) = path.split_at(path.find('#').unwrap_or(path.len()));
    let mut url = path.to_owned();
    let lang = crate::admin::lang::picked().map(|lang| format!("lang={}", lang.code()));
    let theme = Theme::picked().map(|theme| format!("theme={}", theme.code()));
    for param in [lang, theme].into_iter().flatten() {
        url.push(if url.contains('?') { '&' } else { '?' });
        url.push_str(&param);
    }
    url + fragment
}

/// The colour scheme switch on an admin page, which keeps a picked language.
pub fn admin_theme_choices() -> Vec<theme::Choice> {
    Theme::choices(|theme| match crate::admin::lang::picked() {
        Some(lang) => format!("?lang={}&theme={}", lang.code(), theme.code()),
        None => format!("?theme={}", theme.code()),
    })
}

/// The pages every public page can link to, in this language.
impl Lang {
    pub fn home(self) -> String {
        localized(HOME, self)
    }

    pub fn privacy(self) -> String {
        localized(PRIVACY, self)
    }

    pub fn lost(self) -> String {
        localized(LOST, self)
    }

    pub fn forget(self) -> String {
        localized(FORGET, self)
    }
}

/// A guest's page and what its forms post to, in the page's language.
pub struct GuestLinks {
    pub page: String,
    pub guests: String,
    pub name: String,
    pub listing: String,
    pub email: String,
    pub email_remove: String,
    pub delete: String,
    pub export: String,
    pub games: String,
    /// Where a post on the board goes.
    pub board: String,
    pub you: String,
    pub withdraw: String,
    pub notice_seen: String,
    /// The event as a calendar file, in the guest's language.
    pub calendar: String,
    /// The same with the link to the guest's page in it.
    pub calendar_with_link: String,
    pub remember: String,
    pub forget: String,
}

impl GuestLinks {
    pub fn new(link: &str, lang: Lang) -> Self {
        let at = |pattern| localized(&path(pattern, link), lang);
        Self {
            page: at(RSVP),
            guests: at(RSVP_GUESTS),
            name: at(RSVP_NAME),
            listing: at(RSVP_LISTING),
            email: at(RSVP_EMAIL),
            email_remove: at(RSVP_EMAIL_REMOVE),
            delete: at(RSVP_DELETE),
            export: path(RSVP_EXPORT, link),
            games: at(RSVP_GAMES),
            board: at(RSVP_BOARD),
            you: at(RSVP_YOU),
            withdraw: at(RSVP_WITHDRAW),
            notice_seen: at(RSVP_NOTICE_SEEN),
            calendar: at(RSVP_CALENDAR),
            calendar_with_link: format!("{}&link=yes", at(RSVP_CALENDAR)),
            remember: at(RSVP_REMEMBER),
            forget: at(RSVP_FORGET),
        }
    }
}

/// An admin page for one guest or group, and the actions on it.
pub struct AdminLinks {
    pub page: String,
    pub revoke: String,
    pub delete: String,
    /// The QR code as a file.
    pub qr: String,
}

impl AdminLinks {
    pub fn guest(id: Uuid) -> Self {
        Self {
            page: admin(&path(GUEST, id)),
            revoke: admin(&path(GUEST_REVOKE, id)),
            delete: admin(&path(GUEST_DELETE, id)),
            qr: admin(&path(GUEST_QR, id)),
        }
    }

    pub fn group(id: Uuid) -> Self {
        Self {
            page: admin(&path(GROUP, id)),
            revoke: admin(&path(GROUP_REVOKE, id)),
            delete: admin(&path(GROUP_DELETE, id)),
            qr: admin(&path(GROUP_QR, id)),
        }
    }
}

/// The admin pages of one event, carrying the language and colour scheme.
pub struct EventLinks {
    pub guests: String,
    pub responses: String,
    pub invitations: String,
    pub groups: String,
    pub details: String,
    /// The QR code style.
    pub qr_style: String,
    /// How the event's pages look, and one of them as a guest would see it.
    pub style: String,
    pub style_preview: String,
    /// The minigames the event offers, which to offer, hosts' joining and leaving them,
    /// and deleting a score.
    pub games: String,
    pub games_offer: String,
    pub games_players: String,
    pub games_leave: String,
    pub games_score_delete: String,
    /// The message board, and where hosts post on it.
    pub board: String,
    pub board_posts: String,
    /// Who else may see or run the event.
    pub access: String,
    pub access_remove: String,
    pub delete: String,
    pub csv: String,
    pub reminders: String,
    /// The event as a file.
    pub export: String,
    /// The New event tab, with the new event's form filled in from this one.
    pub copy: String,
}

impl EventLinks {
    pub fn new(id: Uuid) -> Self {
        let at = |pattern| admin(&path(pattern, id));
        Self {
            guests: at(EVENT),
            responses: at(EVENT_RESPONSES),
            invitations: at(EVENT_INVITATIONS),
            groups: at(EVENT_GROUPS),
            details: at(EVENT_DETAILS),
            qr_style: at(EVENT_QR),
            style: at(EVENT_STYLE),
            style_preview: at(EVENT_STYLE_PREVIEW),
            games: at(EVENT_GAMES),
            games_offer: at(EVENT_GAMES_OFFER),
            games_players: at(EVENT_GAMES_PLAYERS),
            games_leave: at(EVENT_GAMES_LEAVE),
            games_score_delete: at(EVENT_GAMES_SCORE_DELETE),
            board: at(EVENT_BOARD),
            board_posts: at(EVENT_BOARD_POSTS),
            access: at(EVENT_ACCESS),
            access_remove: at(EVENT_ACCESS_REMOVE),
            delete: at(EVENT_DELETE),
            csv: at(EVENT_CSV),
            reminders: at(EVENT_REMINDERS),
            export: at(EVENT_EXPORT),
            copy: admin(&format!("{EVENTS_NEW}?copy={id}#new-event")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_in_the_parameter() {
        assert_eq!(
            path(RSVP_EMAIL_REMOVE, "abc.def"),
            "/r/abc.def/email/remove"
        );
        assert_eq!(localized(&path(JOIN, "x.y"), Lang::EN), "/join/x.y?lang=en");
        assert_eq!(Lang::NB.privacy(), "/privacy?lang=nb");
        let id = Uuid::nil();
        assert_eq!(AdminLinks::group(id).revoke, format!("/groups/{id}/revoke"));
    }
}
