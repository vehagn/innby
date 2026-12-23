//! The minigames: the Games tab of a guest's pages, `/r/{link}/games`, with each game's
//! best scores and a way to play it, and the scores API the games call.
//!
//! A game is JavaScript on an origin other than the site's (`INNBY_GAMES_URL`, see
//! docs/games.md), so it can't read Innby's pages, and the guest's link with them. The
//! guest's page links to it with a score token in the URL's fragment, which browsers never
//! send to a server. The token saves and reads only that guest's scores in that game, and
//! stops working with their link. A game opened any other way plays without saving.
//!
//! A host plays too, from the admin UI's Games tab (`admin::games`), with a token of
//! their own (`LinkKey::host_score_token`): it names their row of `game_host`, and their
//! role for the event, which their scores are signed with, as "Hagen (Editor)". Their
//! scores are ranked with the guests', and guests see their name up to any `@`.
//!
//! The public API, which the game's page calls from the guest's browser:
//!
//! - `GET /api/games/{game}/scores`: the event's high score table and the guest's best.
//! - `POST /api/games/{game}/scores` with `{"score": 1234}`: keeps it if it's their
//!   best, and answers with the table. Not for a game whose server sends its scores.
//!
//! Both take the token as `Authorization: Bearer {token}`, and only the games' origin
//! may call them (CORS). The token is what authorises a call, so only this registered
//! route is exempt from the site's same-origin CSRF check; every other route keeps it.
//!
//! A score from the guest's browser is whatever the browser says. A game with a server
//! of its own (`server:` in `INNBY_GAMES`) can work the score out there instead, say by
//! replaying the guest's moves, and send it on the internal API, on a port of its own
//! that only the games' servers can reach (`INNBY_INTERNAL_LISTEN`):
//!
//! - `GET /internal/games/{game}/scores` and `POST` with `{"score": 1234}`, as above,
//!   with the game's key as `Authorization: Bearer {key}` and the guest's score token
//!   as `Innby-Token: {token}`. The key (`innby game-key {game}`) proves which game is
//!   speaking, and the token which guest it's for.
//! - `GET /internal/games/{game}/player`, with the same headers: ids of the player and
//!   their event, for a game whose server has guests play each other, to put only those of
//!   one event together. With `?name=true`, the player's name too, as in the table, to show
//!   the others: for a player who's been told so, and chose to play with them.

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    response::{IntoResponse, Redirect, Response},
    routing::get,
};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tower_http::cors::CorsLayer;

use super::{AppState, pages::Page, rsvp::Guest, views::GuestTab};
use crate::{
    admin::role::Role,
    config::{Game, ScoreKind},
    db::{
        games::{self, Entry, MAX_SCORE, Name},
        rsvp::{self, NameDisplay},
    },
    http::{ClientIp, render, server_error},
    i18n::{Lang, Messages},
    icons::TabLink,
    link::{HostScoreToken, IdLink},
    paths::{self, GuestLinks},
};

/// The lines of a high score table on the guest's page; a game asks for more.
const ON_PAGE: i64 = 5;
const IN_GAME: i64 = 10;

/// One line of a high score table.
#[derive(Debug, Serialize)]
pub struct Line {
    /// As on the guest list, or "A guest" for those who aren't listed; a host as
    /// "Hagen (Editor)".
    pub name: String,
    pub score: i64,
    /// The score as the page shows it: points, or seconds.
    pub shown: String,
    /// Whether it's the player's own.
    pub you: bool,
    /// Whether a host set it.
    pub host: bool,
}

/// A game as the guest's page shows it: where to play it, and its best scores.
pub struct GameView {
    pub name: String,
    pub url: String,
    pub lines: Vec<Line>,
}

#[derive(askama::Template)]
#[template(path = "games.html")]
struct GamesPage {
    lang: Lang,
    t: &'static Messages,
    title: String,
    tabs: Vec<TabLink>,
    games: Vec<GameView>,
}

/// The Games tab: each game the event offers, with its best scores. An event with none
/// has no such tab, so this leads back to the guest's Event tab.
pub async fn list(State(state): State<AppState>, guest: Guest) -> Page {
    let lang = guest.lang;
    let games = for_page(&state, lang, &guest).await?;
    let links = GuestLinks::new(&guest.link, lang);
    if games.is_empty() {
        return Ok(Redirect::to(&links.page).into_response());
    }
    let t = lang.messages();
    Ok(render(GamesPage {
        lang,
        t,
        title: guest.event.details.title(lang).to_owned(),
        tabs: guest.tabs(&state, &links, GuestTab::Games),
        games,
    }))
}

/// Whether the guest's event offers any game the config still has, for their tabs.
pub(super) fn offers_any(state: &AppState, guest: &Guest) -> bool {
    let games = &state.config.games;
    guest.games.iter().any(|id| games.find(id).is_some())
}

/// The event's games, for the Games tab: those it offers that the config still has.
async fn for_page(state: &AppState, lang: Lang, guest: &Guest) -> sqlx::Result<Vec<GameView>> {
    let (event, rsvp) = (&guest.event, &guest.rsvp);
    let games = &state.config.games;
    if games.list.is_empty() {
        return Ok(Vec::new());
    }
    let mut views = Vec::new();
    for id in &guest.games {
        let Some(game) = games.find(id) else {
            continue;
        };
        let entries = games::table(
            &state.db,
            event.id,
            &game.id,
            game.kind.higher_wins(),
            ON_PAGE,
        )
        .await?;
        let token = state
            .config
            .link_key
            .score_token(rsvp.id, rsvp.link_nonce, &game.id);
        views.push(GameView {
            name: game.name.clone(),
            url: game.play_url(&state.config.base_url, &token, lang.code()),
            lines: lines(
                lang.messages(),
                game.kind,
                games::Player::Guest(rsvp.id),
                entries,
            ),
        });
    }
    Ok(views)
}

fn lines(t: &Messages, kind: ScoreKind, you: games::Player, entries: Vec<Entry>) -> Vec<Line> {
    entries
        .into_iter()
        .map(|entry| Line {
            host: matches!(entry.name, Name::Host { .. }),
            name: shown(t, entry.name),
            shown: kind.show(entry.score, t),
            score: entry.score,
            you: entry.player == you,
        })
        .collect()
}

/// A player's name as other guests see it: a guest's as on the guest list.
fn shown(t: &Messages, name: Name) -> String {
    match name {
        Name::Guest {
            name,
            response,
            name_display,
        } => NameDisplay::listed(response, name_display)
            .apply(&name)
            .unwrap_or_else(|| t.a_guest.clone()),
        Name::Host { name, role } => Role::signature(t, &name, &role, false),
    }
}

/// The scores API, for the games' origins alone, when there are games.
pub(super) fn router(state: &AppState) -> Option<Router<AppState>> {
    let origins: Vec<HeaderValue> = state
        .config
        .games
        .origins()
        .iter()
        .filter_map(|origin| HeaderValue::from_str(origin).ok())
        .collect();
    if origins.is_empty() {
        return None;
    }
    let cors = CorsLayer::new()
        .allow_origin(origins)
        .allow_methods([Method::GET, Method::POST])
        .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE])
        .max_age(Duration::from_secs(60 * 60));
    Some(
        Router::new()
            .route(paths::GAME_SCORES, get(table).post(record))
            .layer(cors),
    )
}

/// The internal API, for the games' servers, when a game has one.
pub(super) fn internal_router(state: &AppState) -> Option<Router<AppState>> {
    state
        .config
        .games
        .list
        .iter()
        .any(|game| game.server)
        .then(|| {
            Router::new()
                .route(
                    paths::INTERNAL_GAME_SCORES,
                    get(internal_table).post(internal_record),
                )
                .route(paths::INTERNAL_GAME_PLAYER, get(internal_player))
        })
}

/// The header a game's server sends the guest's score token in.
const TOKEN_HEADER: &str = "innby-token";

/// What the API answers with.
#[derive(Serialize)]
pub struct Table {
    game: String,
    kind: ScoreKind,
    /// The best first.
    scores: Vec<Line>,
    /// The player's best, whether or not it's in the table.
    yours: Option<i64>,
}

/// The guest or host a score token is for, and the game it's for, once both check out.
struct Player {
    who: games::Player,
    /// With a host's role for the event, which their scores are signed with.
    name: Name,
    event_id: uuid::Uuid,
    game: Game,
}

/// Why a call was turned away. The same answer for a token that's malformed, forged,
/// revoked or for a deleted guest, so a caller can't tell them apart.
enum Refusal {
    NoGame,
    Unauthorised,
    /// A game's server without the game's key.
    NotTheGame,
    /// A score from a browser for a game whose server sends them.
    FromServer,
    BadScore,
    TooMany,
    Database(sqlx::Error),
}

impl IntoResponse for Refusal {
    fn into_response(self) -> Response {
        match self {
            Self::NoGame => (StatusCode::NOT_FOUND, "no such game").into_response(),
            Self::Unauthorised => {
                (StatusCode::UNAUTHORIZED, "a valid score token is needed").into_response()
            }
            Self::NotTheGame => {
                (StatusCode::UNAUTHORIZED, "the game's key is needed").into_response()
            }
            Self::FromServer => {
                (StatusCode::FORBIDDEN, "this game's server sends its scores").into_response()
            }
            Self::BadScore => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "a score is a whole number from 0",
            )
                .into_response(),
            Self::TooMany => (StatusCode::TOO_MANY_REQUESTS, "too many scores").into_response(),
            Self::Database(err) => server_error(err),
        }
    }
}

impl From<sqlx::Error> for Refusal {
    fn from(err: sqlx::Error) -> Self {
        Self::Database(err)
    }
}

fn game(state: &AppState, id: &str) -> Result<Game, Refusal> {
    state.config.games.find(id).cloned().ok_or(Refusal::NoGame)
}

fn header<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name).and_then(|value| value.to_str().ok())
}

fn bearer(headers: &HeaderMap) -> Option<&str> {
    header(headers, header::AUTHORIZATION.as_str())?.strip_prefix("Bearer ")
}

/// The guest or host whose score token this is, for this game.
async fn player(state: &AppState, game: Game, token: Option<&str>) -> Result<Player, Refusal> {
    let token = token.map(str::trim).ok_or(Refusal::Unauthorised)?;
    let key = &state.config.link_key;
    if let Ok(token) = token.parse::<IdLink>() {
        let rsvp = rsvp::find(&state.db, token.id)
            .await?
            .filter(|rsvp| key.verify_score(&token, rsvp.link_nonce, &game.id))
            .ok_or(Refusal::Unauthorised)?;
        return Ok(Player {
            who: games::Player::Guest(rsvp.id),
            event_id: rsvp.event_id,
            name: Name::Guest {
                name: rsvp.name,
                response: rsvp.response,
                name_display: rsvp.name_display,
            },
            game,
        });
    }
    let token: HostScoreToken = token.parse().map_err(|()| Refusal::Unauthorised)?;
    if !key.verify_host_score(&token, &game.id) || token.expires <= jiff::Timestamp::now() {
        return Err(Refusal::Unauthorised);
    }
    // Gone once they stop playing.
    let host = games::host(&state.db, token.id)
        .await?
        .ok_or(Refusal::Unauthorised)?;
    Ok(Player {
        who: games::Player::Host(host.id),
        event_id: host.event_id,
        name: Name::Host {
            name: host.name,
            role: token.role,
        },
        game,
    })
}

/// A game's server, with the game's key, and the guest it's sending for.
async fn server_player(state: &AppState, id: &str, headers: &HeaderMap) -> Result<Player, Refusal> {
    let game = game(state, id)
        .ok()
        .filter(|game| game.server)
        .ok_or(Refusal::NoGame)?;
    let key = bearer(headers).ok_or(Refusal::NotTheGame)?;
    if !state.config.link_key.verify_game_key(&game.id, key) {
        return Err(Refusal::NotTheGame);
    }
    player(state, game, header(headers, TOKEN_HEADER)).await
}

async fn answer(state: &AppState, lang: Lang, player: Player) -> Result<Json<Table>, Refusal> {
    let Player {
        who,
        event_id,
        game,
        ..
    } = player;
    let higher_wins = game.kind.higher_wins();
    let (entries, yours) = tokio::try_join!(
        games::table(&state.db, event_id, &game.id, higher_wins, IN_GAME),
        games::best(&state.db, who, &game.id),
    )?;
    Ok(Json(Table {
        scores: lines(lang.messages(), game.kind, who, entries),
        yours,
        game: game.id,
        kind: game.kind,
    }))
}

/// Refuses a player whose event doesn't offer the game.
async fn offered(state: &AppState, player: &Player) -> Result<(), Refusal> {
    let offered = games::offered(&state.db, player.event_id).await?;
    if offered.contains(&player.game.id) {
        Ok(())
    } else {
        Err(Refusal::NoGame)
    }
}

/// The table, if the player's event offers the game.
async fn show(state: &AppState, lang: Lang, player: Player) -> Result<Json<Table>, Refusal> {
    offered(state, &player).await?;
    answer(state, lang, player).await
}

/// Keeps the score if it's the player's best, and answers with the table.
async fn keep(
    state: &AppState,
    lang: Lang,
    player: Player,
    score: i64,
) -> Result<Json<Table>, Refusal> {
    if !(0..=MAX_SCORE).contains(&score) {
        return Err(Refusal::BadScore);
    }
    let (game, higher_wins) = (&player.game.id, player.game.kind.higher_wins());
    let offered = match player.who {
        games::Player::Guest(rsvp) => {
            games::record(&state.db, rsvp, game, score, higher_wins).await?
        }
        games::Player::Host(host) => {
            let role = match &player.name {
                Name::Host { role, .. } => role,
                Name::Guest { .. } => "",
            };
            games::record_host(&state.db, host, role, game, score, higher_wins).await?
        }
    };
    if !offered {
        return Err(Refusal::NoGame);
    }
    match player.who {
        games::Player::Guest(rsvp) => tracing::info!(rsvp = %rsvp, game, "score sent"),
        games::Player::Host(host) => tracing::info!(game_host = %host, game, "host's score sent"),
    }
    answer(state, lang, player).await
}

#[derive(Deserialize)]
struct ScoreForm {
    score: i64,
}

/// The event's high score table for the game, for the guest's browser.
async fn table(
    State(state): State<AppState>,
    lang: Lang,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Result<Json<Table>, Refusal> {
    let player = player(&state, game(&state, &id)?, bearer(&headers)).await?;
    show(&state, lang, player).await
}

/// A score from the guest's browser.
async fn record(
    State(state): State<AppState>,
    lang: Lang,
    client: ClientIp,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(form): Json<ScoreForm>,
) -> Result<Json<Table>, Refusal> {
    if !state.score_limiter.check(client) {
        return Err(Refusal::TooMany);
    }
    let game = game(&state, &id)?;
    if game.server {
        return Err(Refusal::FromServer);
    }
    let player = player(&state, game, bearer(&headers)).await?;
    keep(&state, lang, player, form.score).await
}

/// The table, for a game's server.
async fn internal_table(
    State(state): State<AppState>,
    lang: Lang,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Result<Json<Table>, Refusal> {
    let player = server_player(&state, &id, &headers).await?;
    show(&state, lang, player).await
}

/// Whether a game's server asks for the player's name, which it needn't have to keep their
/// score: the privacy notice says that games get only a key for that.
#[derive(Deserialize)]
struct Named {
    #[serde(default)]
    name: bool,
}

/// Who a token is for, as far as a game's server needs to know: the same id whichever of
/// their tokens it is, one that everyone at the event has in common, and, if it asks, what
/// the others there may see them called.
#[derive(Serialize)]
struct Who {
    player: uuid::Uuid,
    event: uuid::Uuid,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
}

/// The player, for a game's server, if their event offers the game.
async fn internal_player(
    State(state): State<AppState>,
    lang: Lang,
    Path(id): Path<String>,
    Query(named): Query<Named>,
    headers: HeaderMap,
) -> Result<Json<Who>, Refusal> {
    let player = server_player(&state, &id, &headers).await?;
    offered(&state, &player).await?;
    let (games::Player::Guest(id) | games::Player::Host(id)) = player.who;
    Ok(Json(Who {
        player: id,
        event: player.event_id,
        name: named.name.then(|| shown(lang.messages(), player.name)),
    }))
}

/// A score the game's server worked out.
async fn internal_record(
    State(state): State<AppState>,
    lang: Lang,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(form): Json<ScoreForm>,
) -> Result<Json<Table>, Refusal> {
    let player = server_player(&state, &id, &headers).await?;
    keep(&state, lang, player, form.score).await
}

#[cfg(test)]
mod tests;
