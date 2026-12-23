//! The public site: the front page, guests' personal and group link pages, e-mail, the
//! event as a calendar file, the message board, the privacy notice. `router` lists every route; the shared
//! plumbing is in `crate::http`. Every page is in one of the languages the site offers
//! (`languages`), an event's in one of the event's, and in the event's style, whose own
//! CSS `style` serves.

mod board;
mod calendar;
mod email;
mod games;
mod join;
mod languages;
mod maps;
mod pages;
mod remember;
mod rsvp;
mod style;
#[cfg(test)]
pub(crate) mod testing;
mod views;
mod you;

pub(crate) use rsvp::preview;

use std::{sync::Arc, time::Duration};

use axum::{
    Router,
    extract::{FromRef, FromRequestParts},
    middleware,
    routing::{get, post},
};
use sqlx::PgPool;

use crate::{
    config::Config,
    http::{self, ClientIp, RateLimiter},
    paths,
};

/// Version of the privacy notice, recorded with each answer.
/// Bump it whenever the notice in `templates/privacy/` changes in substance: it's the
/// date of the change, and guests who saw an earlier one are told on their page.
pub const PRIVACY_VERSION: &str = "2026-12-22";

const HOUR: Duration = Duration::from_secs(60 * 60);
/// How many posts and replies a guest may make on a message board in an hour.
pub(crate) const BOARD_POSTS_AN_HOUR: u32 = 30;
/// How often a guest may change their name: a post shows their name as it is now, so
/// changing it often would sign the board with a different name each time.
pub(crate) const NAME_CHANGES_AN_HOUR: u32 = 1;
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Clone)]
struct AppState {
    config: Arc<Config>,
    db: PgPool,
    join_limiter: Arc<RateLimiter>,
    /// Requests that send mail to an address someone typed in, per client and for all
    /// clients together.
    mail_limiter: Arc<RateLimiter>,
    mail_limiter_all: Arc<RateLimiter>,
    /// Scores from the minigames, per client: a game sends one a round.
    score_limiter: Arc<RateLimiter>,
    /// Posts on a message board, per guest.
    board_limiter: Arc<RateLimiter<uuid::Uuid>>,
    /// A guest's new name, per guest.
    name_limiter: Arc<RateLimiter<uuid::Uuid>>,
    /// The languages the site offers guests, as its admin picked them.
    languages: Arc<languages::SiteLanguages>,
}

impl AppState {
    /// Counts a request that mails an address someone typed in, and says whether it's
    /// within the limits. The shared one is for attackers with many client addresses:
    /// it caps how much mail the site sends for them.
    fn may_send_mail(&self, client: ClientIp) -> bool {
        self.mail_limiter.check(client) && self.mail_limiter_all.check_all()
    }
}

impl FromRef<AppState> for PgPool {
    fn from_ref(state: &AppState) -> Self {
        state.db.clone()
    }
}

/// The client, behind the gateway if the config trusts it, for the rate limits.
impl FromRequestParts<AppState> for ClientIp {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(
        parts: &mut axum::http::request::Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        Ok(Self::from_parts(parts, state.config.trust_forwarded))
    }
}

/// Serves the site, and the internal API for games' servers on a port of its own when a
/// game has a server.
pub async fn serve(config: Config, db: PgPool) -> anyhow::Result<()> {
    let (address, internal_address) = (config.listen, config.internal_listen);
    match routers(config, db) {
        (site, None) => http::listen(address, site).await,
        (site, Some(internal)) => tokio::try_join!(
            http::listen(address, site),
            http::listen(internal_address, internal)
        )
        .map(drop),
    }
}

/// The site alone, for tests that don't need the internal API.
#[cfg(test)]
pub(crate) fn router(config: Config, db: PgPool) -> Router {
    routers(config, db).0
}

/// The site, and the internal API when a game has a server of its own.
pub(crate) fn routers(config: Config, db: PgPool) -> (Router, Option<Router>) {
    let https = config.is_https();
    let state = AppState {
        config: Arc::new(config),
        languages: Arc::new(languages::SiteLanguages::new(db.clone())),
        db,
        // Generous enough for a household sharing one address.
        join_limiter: Arc::new(RateLimiter::new(10, HOUR)),
        mail_limiter: Arc::new(RateLimiter::new(5, HOUR)),
        // About one per guest, so a day's worth of everyone adding an address.
        mail_limiter_all: Arc::new(RateLimiter::new(100, DAY)),
        // A round every six seconds for an hour, for a household on one address.
        score_limiter: Arc::new(RateLimiter::new(600, HOUR)),
        // A lively evening's worth, a post every two minutes.
        board_limiter: Arc::new(RateLimiter::new(BOARD_POSTS_AN_HOUR, HOUR)),
        name_limiter: Arc::new(RateLimiter::new(NAME_CHANGES_AN_HOUR, HOUR)),
    };
    let api = games::router(&state);
    // Not on any route: only the games' servers reach it, inside the cluster.
    let internal = games::internal_router(&state).map(|internal| {
        http::harden(
            internal.with_state(state.clone()),
            false,
            http::CsrfPolicy::SameOrigin,
        )
    });
    let links = Router::new()
        .route(paths::JOIN, get(join::show).post(join::join))
        .route(paths::JOIN_GUESTS, get(join::guests))
        .route(paths::RSVP, get(rsvp::show).post(rsvp::answer))
        .route(paths::RSVP_GUESTS, get(rsvp::guests))
        .route(paths::RSVP_GAMES, get(games::list))
        .route(paths::RSVP_YOU, get(you::show))
        .route(paths::RSVP_WITHDRAW, post(rsvp::withdraw))
        .route(paths::RSVP_NOTICE_SEEN, post(rsvp::notice_seen))
        .route(paths::RSVP_BOARD, post(board::create))
        .route(paths::RSVP_BOARD_VOTE, post(board::vote))
        .route(paths::RSVP_BOARD_DELETE, post(board::delete))
        .route(paths::RSVP_NAME, post(you::rename))
        .route(paths::RSVP_LISTING, post(rsvp::listing))
        .route(paths::RSVP_EXPORT, get(you::export))
        .route(paths::RSVP_CALENDAR, get(calendar::show))
        .route(paths::RSVP_DELETE, post(you::delete))
        .route(paths::RSVP_REMEMBER, post(remember::remember))
        .route(paths::RSVP_FORGET, post(remember::forget_here))
        .route(paths::FORGET, post(remember::forget))
        // Greets a guest this device remembers, so no cache may keep it.
        .route(paths::HOME, get(pages::index))
        .route(paths::RSVP_EMAIL, post(email::add))
        .route(paths::RSVP_EMAIL_REMOVE, post(email::remove))
        .route(
            paths::CONFIRM_EMAIL,
            get(email::confirm_page).post(email::confirm),
        )
        .route(paths::LOST, get(email::lost_page).post(email::lost));
    let router = Router::new()
        .route(paths::PRIVACY, get(pages::privacy))
        .merge(http::no_store(links))
        .merge(http::no_store(api.unwrap_or_default()))
        .fallback(pages::not_found)
        // The pages above are in one of the languages the site offers. What follows
        // has no language, and the probes must answer without the database.
        .layer(middleware::from_fn_with_state(
            Arc::clone(&state.languages),
            languages::scope,
        ))
        .route(paths::STYLESHEET, get(http::stylesheet))
        .route(paths::ART, get(http::art::show))
        .route(paths::EVENT_STYLESHEET, get(style::show))
        .route(paths::FAVICON, get(http::icon::svg))
        .route(paths::FAVICON_ICO, get(http::icon::ico))
        .route(paths::APPLE_TOUCH_ICON, get(http::icon::apple_touch))
        .route(paths::ROBOTS, get(pages::robots))
        .route(paths::HEALTH, get(|| async { "ok" }))
        .route(paths::READY, get(http::ready))
        .layer(middleware::from_fn(crate::theme::scope))
        .layer(middleware::from_fn(crate::style::scope))
        .with_state(state);
    (
        http::harden(
            router,
            https,
            http::CsrfPolicy::ExemptMatchedPath(paths::GAME_SCORES),
        ),
        internal,
    )
}

#[cfg(test)]
mod tests;
