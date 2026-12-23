use axum::{
    body::Body,
    http::{Request, StatusCode, header},
    response::Response,
};
use jiff::{SignedDuration, Timestamp};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::{
    db::{
        games,
        rsvp::{self, NameDisplay},
    },
    web::testing::{Site, body, en},
};

const GAMES: &[(&str, &str)] = &[
    ("INNBY_GAMES_URL", "https://games.example.com"),
    (
        "INNBY_GAMES",
        "quiz:time:Quick quiz; pinball:points:Pinball",
    ),
];

const SCORES: &str = "/api/games/quiz/scores?lang=en";

/// A call from a game on the games' origin, with this token.
fn call(method: &str, uri: &str, token: &str, score: Option<i64>) -> Request<Body> {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::ORIGIN, "https://games.example.com")
        .header("sec-fetch-site", "same-site")
        .header(header::AUTHORIZATION, format!("Bearer {token}"));
    match score {
        Some(score) => request
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(json!({ "score": score }).to_string())),
        None => request.body(Body::empty()),
    }
    .unwrap()
}

async fn json(response: Response) -> Value {
    serde_json::from_str(&body(response).await).unwrap()
}

#[sqlx::test]
async fn a_game_keeps_a_guests_best_with_their_token(db: PgPool) {
    let site = Site::with(db, GAMES);
    let (kari, _) = site.invite("Kari Nordmann", 1).await;
    let (ola, _) = site.invite("Ola Nordmann", 1).await;
    let party = site.event().await;
    games::offer(&site.db, party.id, &["quiz".into()])
        .await
        .unwrap();
    let token = |rsvp: &rsvp::Rsvp, game: &str| {
        site.config
            .link_key
            .score_token(rsvp.id, rsvp.link_nonce, game)
    };
    let kari_quiz = token(&kari, "quiz");

    // Kari's 12.3 s, then a slower round that isn't kept.
    let response = site
        .send(call("POST", SCORES, &kari_quiz, Some(12_300)))
        .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers()[header::ACCESS_CONTROL_ALLOW_ORIGIN],
        "https://games.example.com"
    );
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    site.send(call("POST", SCORES, &kari_quiz, Some(15_000)))
        .await;
    site.send(call("POST", SCORES, &token(&ola, "quiz"), Some(9_000)))
        .await;

    // Names as on the guest list: Ola hasn't answered, so "Ola N.".
    let table = json(site.send(call("GET", SCORES, &kari_quiz, None)).await).await;
    assert_eq!(
        table,
        json!({
            "game": "quiz",
            "kind": "time",
            "scores": [
                { "name": "Ola N.", "score": 9000, "shown": "9.00 s", "you": false, "host": false },
                { "name": "Kari N.", "score": 12300, "shown": "12.30 s", "you": true, "host": false },
            ],
            "yours": 12300,
        })
    );
    // Hidden from the guest list, a guest is "A guest" here too.
    rsvp::set_name_display(&site.db, ola.id, rsvp::NameDisplay::Hidden)
        .await
        .unwrap();
    let table = json(site.send(call("GET", SCORES, &kari_quiz, None)).await).await;
    assert_eq!(table["scores"][0]["name"], en().a_guest.as_str());
}

#[sqlx::test]
async fn a_host_plays_with_a_token_of_their_own(db: PgPool) {
    let site = Site::with(db, GAMES);
    let (kari, link) = site.invite("Kari", 1).await;
    let party = site.event().await;
    games::offer(&site.db, party.id, &["quiz".into()])
        .await
        .unwrap();
    let hagen = games::join(&site.db, party.id, "hagen@example.com", None)
        .await
        .unwrap();
    let key = &site.config.link_key;
    let soon = Timestamp::now() + SignedDuration::from_hours(1);
    let token = |role: &str, game: &str, expires| key.host_score_token(hagen, role, game, expires);
    let host_quiz = token("editor", "quiz", soon);
    let kari_quiz = key.score_token(kari.id, kari.link_nonce, "quiz");
    site.send(call("POST", SCORES, &kari_quiz, Some(9_000)))
        .await;

    // Ranked with the guests, by their name up to the `@` and their role.
    let response = site
        .send(call("POST", SCORES, &host_quiz, Some(8_000)))
        .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        json(response).await,
        json!({
            "game": "quiz",
            "kind": "time",
            "scores": [
                { "name": "hagen (Editor)", "score": 8000, "shown": "8.00 s", "you": true, "host": true },
                { "name": "Kari", "score": 9000, "shown": "9.00 s", "you": false, "host": false },
            ],
            "yours": 8000,
        })
    );
    let table = json(site.send(call("GET", SCORES, &kari_quiz, None)).await).await;
    assert_eq!(table["scores"][0]["you"], false);
    assert_eq!(table["yours"], 9000);
    // And on the guest's Games tab, in their language.
    let html = body(site.get(&format!("/r/{link}/games?lang=nb")).await).await;
    assert!(html.contains("<td>hagen (Redaktør)</td>"), "{html}");

    // A token past its time, for another game, or with a role written in, is refused.
    let past = Timestamp::now() - SignedDuration::from_secs(1);
    let forged = host_quiz.replace(".editor.", ".admin.");
    for token in [
        token("editor", "quiz", past),
        token("editor", "pinball", soon),
        forged,
    ] {
        let response = site.send(call("POST", SCORES, &token, Some(1))).await;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "{token}");
    }
    // A host who stops playing loses their scores, and their tokens stop.
    games::leave(&site.db, party.id, "hagen@example.com")
        .await
        .unwrap();
    let response = site.send(call("GET", SCORES, &host_quiz, None)).await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    let table = json(site.send(call("GET", SCORES, &kari_quiz, None)).await).await;
    assert_eq!(table["scores"].as_array().unwrap().len(), 1);
}

#[sqlx::test]
async fn only_a_valid_token_for_an_offered_game_counts(db: PgPool) {
    let site = Site::with(db, GAMES);
    let (kari, _) = site.invite("Kari", 1).await;
    let party = site.event().await;
    games::offer(&site.db, party.id, &["quiz".into()])
        .await
        .unwrap();
    let key = &site.config.link_key;
    let quiz = key.score_token(kari.id, kari.link_nonce, "quiz");
    let status = |request| async { site.send(request).await.status() };

    // No token, someone else's game's, a forged one, or one past a new link.
    for token in [
        "",
        "nonsense",
        &key.score_token(kari.id, kari.link_nonce, "pinball"),
    ] {
        let pinball = token.contains('.');
        let uri = if pinball {
            "/api/games/quiz/scores"
        } else {
            SCORES
        };
        assert_eq!(
            status(call("POST", uri, token, Some(1))).await,
            StatusCode::UNAUTHORIZED
        );
    }
    rsvp::revoke_link(&site.db, kari.id).await.unwrap();
    assert_eq!(
        status(call("GET", SCORES, &quiz, None)).await,
        StatusCode::UNAUTHORIZED
    );

    let kari = site.find(&kari).await.unwrap();
    let quiz = key.score_token(kari.id, kari.link_nonce, "quiz");
    let pinball = key.score_token(kari.id, kari.link_nonce, "pinball");
    // A game in the config the event doesn't offer, and one nowhere.
    let uri = "/api/games/pinball/scores";
    assert_eq!(
        status(call("POST", uri, &pinball, Some(1))).await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        status(call("GET", uri, &pinball, None)).await,
        StatusCode::NOT_FOUND
    );
    let uri = "/api/games/chess/scores";
    assert_eq!(
        status(call("GET", uri, &quiz, None)).await,
        StatusCode::NOT_FOUND
    );
    // Scores out of range.
    for score in [-1, games::MAX_SCORE + 1] {
        let response = site.send(call("POST", SCORES, &quiz, Some(score))).await;
        assert_eq!(
            response.status(),
            StatusCode::UNPROCESSABLE_ENTITY,
            "{score}"
        );
    }
}

#[sqlx::test]
async fn only_the_games_origins_may_call(db: PgPool) {
    let own = ("INNBY_GAME_URL_QUIZ", "https://quiz.example.org/play");
    let site = Site::with(db, &[GAMES, &[own]].concat());
    let preflight = |origin: &str| {
        Request::builder()
            .method("OPTIONS")
            .uri(SCORES)
            .header(header::ORIGIN, origin)
            .header(header::ACCESS_CONTROL_REQUEST_METHOD, "POST")
            .header(
                header::ACCESS_CONTROL_REQUEST_HEADERS,
                "authorization, content-type",
            )
            .body(Body::empty())
            .unwrap()
    };
    for origin in ["https://games.example.com", "https://quiz.example.org"] {
        let response = site.send(preflight(origin)).await;
        assert_eq!(
            response.headers()[header::ACCESS_CONTROL_ALLOW_ORIGIN],
            origin
        );
    }
    // Another is told of none it may call from, so its browser doesn't let it.
    let response = site.send(preflight("https://evil.example.org")).await;
    assert!(
        !response
            .headers()
            .contains_key(header::ACCESS_CONTROL_ALLOW_ORIGIN)
    );

    // Without games, there's no API.
    let plain = Site::new(site.db.clone());
    let response = plain.send(call("GET", SCORES, "x.y", None)).await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn an_unmatched_api_path_gets_no_csrf_exemption(db: PgPool) {
    let site = Site::with(db, GAMES);
    let request = Request::builder()
        .method("POST")
        .uri("/api/unknown")
        .header(header::ORIGIN, "https://games.example.com")
        .header("sec-fetch-site", "same-site")
        .body(Body::empty())
        .unwrap();
    assert_eq!(site.send(request).await.status(), StatusCode::FORBIDDEN);
}

#[sqlx::test]
async fn the_guests_page_links_each_game_with_its_token(db: PgPool) {
    let site = Site::with(db, GAMES);
    let (kari, link) = site.invite("Kari", 1).await;
    let party = site.event().await;
    let page = format!("/r/{link}?lang=en");
    // No games offered, no section.
    let html = body(site.get(&page).await).await;
    assert!(!html.contains(&en().games_heading));

    games::offer(&site.db, party.id, &["quiz".into()])
        .await
        .unwrap();
    games::record(&site.db, kari.id, "quiz", 4_560, false)
        .await
        .unwrap();
    // The Event tab has a Games tab beside it, which lists them.
    let games_tab = format!("/r/{link}/games?lang=en");
    let html = body(site.get(&page).await).await;
    assert!(
        html.contains(&format!(r#"<a href="{games_tab}">"#)),
        "{html}"
    );
    let html = body(site.get(&games_tab).await).await;
    let token = site
        .config
        .link_key
        .score_token(kari.id, kari.link_nonce, "quiz");
    let url = format!(
        "https://games.example.com/quiz/#innby=https://fest.example.com&#38;token={token}&#38;lang=en"
    );
    assert!(html.contains(&url), "{html}");
    assert!(
        html.contains("Play Quick quiz") && html.contains("4.56 s"),
        "{html}"
    );
    assert!(!html.contains("Pinball"));

    // The guest's export has their scores.
    let export = json(site.get(&format!("/r/{link}/export")).await).await;
    assert_eq!(export["name"], "Kari");
    assert_eq!(export["scores"][0]["game"], "quiz");
    assert_eq!(export["scores"][0]["score"], 4560);
}

#[sqlx::test]
async fn a_game_with_a_server_takes_scores_only_from_it(db: PgPool) {
    let site = Site::with(
        db,
        &[
            ("INNBY_GAMES_URL", "https://games.example.com"),
            (
                "INNBY_GAMES",
                "snake:points:server:Snake; quiz:time:Quick quiz",
            ),
        ],
    );
    let (kari, _) = site.invite("Kari Nordmann", 1).await;
    let party = site.event().await;
    games::offer(&site.db, party.id, &["snake".into(), "quiz".into()])
        .await
        .unwrap();
    let key = &site.config.link_key;
    let token = key.score_token(kari.id, kari.link_nonce, "snake");
    let uri = "/api/games/snake/scores";

    // The guest's browser can read the table, but not send a score.
    let response = site.send(call("POST", uri, &token, Some(500))).await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    let table = json(site.send(call("GET", uri, &token, None)).await).await;
    assert_eq!(table["scores"], json!([]));

    // The game's server, with the game's key and the guest's token.
    let internal = |game: &str, game_key: &str, score: Option<i64>| {
        let request = Request::builder()
            .method(if score.is_some() { "POST" } else { "GET" })
            .uri(format!("/internal/games/{game}/scores?lang=en"))
            .header(header::AUTHORIZATION, format!("Bearer {game_key}"))
            .header("innby-token", token.as_str())
            .header(header::CONTENT_TYPE, "application/json");
        let body = score.map_or_else(Body::empty, |score| {
            Body::from(json!({ "score": score }).to_string())
        });
        site.send_internal(request.body(body).unwrap())
    };
    let snake_key = key.game_key("snake");
    let response = internal("snake", &snake_key, Some(500)).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(json(response).await["yours"], 500);
    let table = json(internal("snake", &snake_key, None).await).await;
    assert_eq!(table["scores"][0]["name"], "Kari N.");
    // A host's token, which their game's server passes on the same way.
    let hagen = games::join(&site.db, party.id, "hagen", None)
        .await
        .unwrap();
    let expires = Timestamp::now() + SignedDuration::from_hours(1);
    let host_token = key.host_score_token(hagen, "viewer", "snake", expires);
    let response = site
        .send_internal(
            Request::post("/internal/games/snake/scores?lang=en")
                .header(header::AUTHORIZATION, format!("Bearer {snake_key}"))
                .header("innby-token", host_token.as_str())
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({ "score": 700 }).to_string()))
                .unwrap(),
        )
        .await;
    assert_eq!(json(response).await["scores"][0]["name"], "hagen (Viewer)");

    // Without the key, or with another game's, nothing.
    for wrong in ["", "nonsense", &key.game_key("quiz")] {
        let response = internal("snake", wrong, Some(900)).await;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "{wrong}");
    }
    // A game the browser scores has no server to speak for it.
    let response = internal("quiz", &key.game_key("quiz"), Some(900)).await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    // And the internal API isn't on the site.
    let response = site
        .send(call(
            "GET",
            "/internal/games/snake/scores",
            &snake_key,
            None,
        ))
        .await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    assert_eq!(
        games::of_guest(&site.db, kari.id).await.unwrap()[0].score,
        500
    );
}

#[sqlx::test]
async fn a_games_server_learns_who_may_play_together(db: PgPool) {
    let site = Site::with(
        db,
        &[
            ("INNBY_GAMES_URL", "https://games.example.com"),
            ("INNBY_GAMES", "arena:points:server:Arena"),
        ],
    );
    let (kari, _) = site.invite("Kari Nordmann", 1).await;
    let (ola, _) = site.invite("Ola Nordmann", 1).await;
    let party = site.event().await;
    let key = &site.config.link_key;
    let arena_key = key.game_key("arena");
    let call = |token: String, game_key: &str, named: &str| {
        let request = Request::get(format!("/internal/games/arena/player?lang=en{named}"))
            .header(header::AUTHORIZATION, format!("Bearer {game_key}"))
            .header("innby-token", token);
        site.send_internal(request.body(Body::empty()).unwrap())
    };
    let ask = |token: String, game_key: &str| call(token, game_key, "&name=true");
    let token = |rsvp: &rsvp::Rsvp| key.score_token(rsvp.id, rsvp.link_nonce, "arena");

    // Nobody, until their event offers the game.
    let response = ask(token(&kari), &arena_key).await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    games::offer(&site.db, party.id, &["arena".into()])
        .await
        .unwrap();

    // Guests of one event have it in common, and are called what the guest list has them as.
    let who = |guest: &rsvp::Rsvp, name: &str| json!({ "player": guest.id, "event": party.id, "name": name });
    for (guest, name) in [(&kari, "Kari N."), (&ola, "Ola N.")] {
        let answer = json(ask(token(guest), &arena_key).await).await;
        assert_eq!(answer, who(guest, name));
    }
    // Which is only for a server that asks, as for one who plays with others.
    let answer = json(call(token(&kari), &arena_key, "").await).await;
    assert_eq!(answer, json!({ "player": kari.id, "event": party.id }));
    rsvp::set_name_display(&site.db, kari.id, NameDisplay::Hidden)
        .await
        .unwrap();
    let answer = json(ask(token(&kari), &arena_key).await).await;
    assert_eq!(answer, who(&kari, "A guest"));
    // A host is the same player with each token the admin UI makes them.
    let hagen = games::join(&site.db, party.id, "hagen", None)
        .await
        .unwrap();
    for (role, signed, hours) in [("viewer", "Viewer", 1), ("editor", "Editor", 2)] {
        let expires = Timestamp::now() + SignedDuration::from_hours(hours);
        let token = key.host_score_token(hagen, role, "arena", expires);
        let answer = json(ask(token, &arena_key).await).await;
        let name = format!("hagen ({signed})");
        assert_eq!(
            answer,
            json!({ "player": hagen, "event": party.id, "name": name })
        );
    }

    // A forged token, or a server without the game's key, learns nothing.
    let forged = key.score_token(kari.id, kari.link_nonce, "snake");
    let response = ask(forged, &arena_key).await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    let response = ask(token(&kari), &key.game_key("snake")).await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}
