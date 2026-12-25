use axum::{
    body::Body,
    http::{Method, Request, StatusCode, header},
    response::Response,
};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

use super::*;
use crate::{
    admin::{
        role::Role,
        testing::{Admin, set_cookies},
    },
    db::{group, rsvp},
    testing::{body, escape, location, set_cookies as http_set_cookies},
};

#[sqlx::test]
async fn admin_csrf_is_strict_at_the_root_and_under_api(db: PgPool) {
    let config = crate::config::tests::config();
    let mut admin_config = auth::tests::admin_config();
    for (prefix, path) in [("", "/login"), ("/api/admin", "/api/admin/login")] {
        admin_config.path = prefix.to_owned();
        let request = Request::builder()
            .method(Method::POST)
            .uri(path)
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .header("sec-fetch-site", "same-site")
            .header(header::ORIGIN, "https://sibling.example.com")
            .body(Body::empty())
            .unwrap();
        let response = router(config.clone(), &admin_config, db.clone())
            .oneshot(request)
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN, "{path}");
    }
}

#[sqlx::test]
async fn each_role_reaches_only_its_pages(db: PgPool) {
    let event = crate::db::event::tests::event(&db).await;
    let invite = rsvp::create_invite(&db, event.id, "Kari", 2).await.unwrap();
    let group = group::create(&db, event.id, "Climbing club", 2)
        .await
        .unwrap();
    let on = |pattern: &str, id: Uuid| paths::path(pattern, id);
    let (e, i, g) = (event.id, invite.id, group.id);
    // Every page behind the login, and the role it needs. Forms are sent empty, so
    // the ones a role may use turn the request down for lack of a confirmation or
    // a name, rather than change anything worth checking here.
    let pages = [
        (Method::GET, paths::HOME.to_owned(), Role::Viewer),
        (Method::GET, on(paths::EVENT, e), Role::Viewer),
        (Method::GET, on(paths::EVENT_RESPONSES, e), Role::Viewer),
        (Method::GET, on(paths::EVENT_INVITATIONS, e), Role::Editor),
        (Method::POST, on(paths::EVENT_INVITATIONS, e), Role::Editor),
        (Method::GET, on(paths::EVENT_GROUPS, e), Role::Editor),
        (Method::POST, on(paths::EVENT_GROUPS, e), Role::Editor),
        (Method::GET, on(paths::EVENT_DETAILS, e), Role::Editor),
        (Method::POST, on(paths::EVENT_DETAILS, e), Role::Editor),
        (Method::GET, on(paths::EVENT_CSV, e), Role::Organiser),
        (Method::POST, on(paths::EVENT_REMINDERS, e), Role::Organiser),
        (Method::GET, on(paths::EVENT_BOARD, e), Role::Organiser),
        (Method::POST, on(paths::EVENT_BOARD, e), Role::Organiser),
        (
            Method::POST,
            on(paths::EVENT_BOARD_POSTS, e),
            Role::Organiser,
        ),
        (Method::GET, on(paths::GUEST, i), Role::Viewer),
        (Method::POST, on(paths::GUEST, i), Role::Editor),
        (Method::POST, on(paths::GUEST_NOTE, i), Role::Organiser),
        (Method::GET, on(paths::GUEST_QR, i), Role::Editor),
        (Method::POST, on(paths::GUEST_DELETE, i), Role::Editor),
        (Method::GET, on(paths::GROUP, g), Role::Editor),
        (Method::POST, on(paths::GROUP, g), Role::Editor),
        (Method::GET, on(paths::GROUP_QR, g), Role::Editor),
        (Method::POST, on(paths::GROUP_DELETE, g), Role::Editor),
        (Method::GET, paths::EVENTS_NEW.to_owned(), Role::Creator),
        (Method::POST, paths::EVENTS_NEW.to_owned(), Role::Creator),
        (Method::POST, on(paths::EVENT_DELETE, e), Role::Admin),
        (Method::GET, on(paths::EVENT_EXPORT, e), Role::Editor),
        (Method::POST, paths::EVENTS_IMPORT.to_owned(), Role::Creator),
        (Method::GET, paths::USERS.to_owned(), Role::Admin),
        (Method::GET, paths::LANGUAGES.to_owned(), Role::Admin),
        (Method::GET, on(paths::EVENT_QR, e), Role::Editor),
        (Method::POST, on(paths::EVENT_QR, e), Role::Editor),
        (Method::GET, on(paths::EVENT_STYLE, e), Role::Editor),
        (Method::POST, on(paths::EVENT_STYLE, e), Role::Editor),
        (Method::GET, on(paths::EVENT_STYLE_PREVIEW, e), Role::Editor),
        (Method::GET, on(paths::EVENT_STYLE_CSS, e), Role::Editor),
        (Method::GET, on(paths::EVENT_GAMES, e), Role::Viewer),
        (Method::POST, on(paths::EVENT_GAMES_OFFER, e), Role::Editor),
        (
            Method::POST,
            on(paths::EVENT_GAMES_PLAYERS, e),
            Role::Viewer,
        ),
        (Method::POST, on(paths::EVENT_GAMES_LEAVE, e), Role::Viewer),
        (
            Method::POST,
            on(paths::EVENT_GAMES_SCORE_DELETE, e),
            Role::Admin,
        ),
        (Method::GET, on(paths::EVENT_ACCESS, e), Role::Admin),
        (Method::POST, on(paths::EVENT_ACCESS, e), Role::Admin),
        (Method::POST, on(paths::EVENT_ACCESS_REMOVE, e), Role::Admin),
    ];
    for role in Role::ALL {
        let host = Admin::as_role(db.clone(), role);
        for (method, path, needs) in &pages {
            let request = Request::builder().method(method.clone()).uri(path);
            let response = host.send(host.logged_in(request), "").await;
            let forbidden = response.status() == StatusCode::FORBIDDEN;
            assert_eq!(forbidden, role < *needs, "{role:?} {method} {path}");
        }
    }
    // The revoking forms change something even when empty, so they're tried last.
    for (pattern, id) in [(paths::GUEST_REVOKE, i), (paths::GROUP_REVOKE, g)] {
        let path = on(pattern, id);
        let viewer = Admin::as_role(db.clone(), Role::Viewer);
        assert_eq!(viewer.post(&path, "").await.status(), StatusCode::FORBIDDEN);
        let editor = Admin::as_role(db.clone(), Role::Editor);
        assert_ne!(editor.post(&path, "").await.status(), StatusCode::FORBIDDEN);
    }

    // Pages show only what the role may use.
    let viewer = Admin::as_role(db.clone(), Role::Viewer);
    let html = body(viewer.get(&on(paths::EVENT, e)).await).await;
    assert!(html.contains("Kari") && html.contains(&on(paths::GUEST, i)));
    assert!(!html.contains("<th>E-mail</th>"));
    for hidden in [
        "guests.csv",
        "/reminders\"",
        "/invitations\"",
        "/details\"",
        "/qr-style\"",
        "/style\"",
        "/access\"",
    ] {
        assert!(!html.contains(hidden), "{hidden}");
    }
    let html = body(viewer.get(paths::HOME).await).await;
    assert!(!html.contains(r#"href="/events/new""#));
    // With one tab each, there's no tab bar to repeat the heading.
    assert!(!html.contains(r#"class="tabs""#));
    let html = body(viewer.get(&on(paths::EVENT, e)).await).await;
    assert!(!html.contains(r#"class="tabs""#));

    let editor = Admin::as_role(db.clone(), Role::Editor);
    let html = body(editor.get(&on(paths::EVENT, e)).await).await;
    assert!(html.contains(&on(paths::GUEST, i)) && html.contains("guests.csv"));
    let copy = format!(r#"href="/events/new?copy={e}#new-event""#);
    assert!(html.contains("<th>E-mail</th>"));
    // Its pages are in sections: Invitations leads to the invitation links, whose page
    // has the section's others, the QR codes among them, as sub-tabs.
    assert!(html.contains(&on(paths::EVENT_INVITATIONS, e)));
    assert!(!html.contains(&on(paths::EVENT_QR, e)));
    let html = body(editor.get(&on(paths::EVENT_INVITATIONS, e)).await).await;
    assert!(html.contains(r#"class="subtabs""#) && html.contains(&on(paths::EVENT_QR, e)));
    let html = body(editor.get(&on(paths::EVENT_DETAILS, e)).await).await;
    assert!(!html.contains("/delete") && !html.contains("/access\""));
    assert!(!html.contains(&copy), "{html}");
    let html = body(editor.get(paths::HOME).await).await;
    assert!(!html.contains(r#"href="/events/new""#));

    // A creator makes events, and copies them, but neither deletes them nor sees the
    // admin's tabs.
    let creator = Admin::as_role(db.clone(), Role::Creator);
    let html = body(creator.get(&on(paths::EVENT_DETAILS, e)).await).await;
    assert!(html.contains(&copy), "{html}");
    assert!(!html.contains("/delete") && !html.contains("/access\""));
    let html = body(creator.get(paths::HOME).await).await;
    assert!(html.contains(r#"href="/events/new""#), "{html}");
    assert!(!html.contains(r#"href="/users""#) && !html.contains(r#"href="/languages""#));

    let admin = Admin::new(db);
    let html = body(admin.get(&on(paths::EVENT_DETAILS, e)).await).await;
    assert!(html.contains("/delete") && html.contains("/access\""));
    let html = body(admin.get(paths::HOME).await).await;
    assert!(html.contains(r#"href="/events/new""#) && html.contains(r#"class="tabs""#));
}

#[sqlx::test]
async fn the_host_picks_an_events_games_and_sees_their_scores(db: PgPool) {
    let mut admin = Admin::new(db.clone());
    let event = admin.event_id().await;
    let games_tab = paths::path(paths::EVENT_GAMES, event);
    let offer = paths::path(paths::EVENT_GAMES_OFFER, event);
    // Without games in the config, there's no tab.
    let html = body(admin.get(&admin.event().await).await).await;
    assert!(!html.contains(&format!(r#"href="{games_tab}""#)));

    admin.config = crate::config::tests::parse(&[
        ("INNBY_GAMES_URL", "https://games.example.com"),
        (
            "INNBY_GAMES",
            "quiz:time:Quick quiz; pinball:points:Pinball",
        ),
    ])
    .unwrap();
    let html = body(admin.get(&admin.event().await).await).await;
    assert!(html.contains(&format!(r#"href="{games_tab}""#)), "{html}");

    // Ticking the quiz, and a game the config doesn't have, offers only the quiz.
    let response = admin.post(&offer, "game=quiz&game=chess").await;
    assert_eq!(location(&response), format!("{games_tab}?saved"));
    assert_eq!(
        crate::db::games::offered(&db, event).await.unwrap(),
        ["quiz"]
    );
    let kari = admin.invite("Kari Nordmann", 1).await;
    crate::db::games::record(&db, kari.id, "quiz", 61_500, false)
        .await
        .unwrap();
    let html = body(admin.get(&games_tab).await).await;
    // The full name, which hosts see.
    assert!(
        html.contains("<td>Kari Nordmann</td><td>61.50 s</td>"),
        "{html}"
    );
    assert!(html.contains(r#"value="quiz" checked"#) && html.contains(r#"value="pinball">"#));

    // Unticked, the quiz goes with its scores.
    admin.post(&offer, "").await;
    assert!(
        crate::db::games::offered(&db, event)
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        crate::db::games::of_guest(&db, kari.id)
            .await
            .unwrap()
            .is_empty()
    );
}

#[sqlx::test]
async fn every_host_of_an_event_plays_its_games(db: PgPool) {
    let mut viewer = Admin::as_user(db.clone(), "hagen@example.com", Some(Role::Viewer));
    viewer.config = crate::config::tests::parse(&[
        ("INNBY_GAMES_URL", "https://games.example.com"),
        ("INNBY_GAMES", "quiz:time:Quick quiz"),
    ])
    .unwrap();
    let event = viewer.event_id().await;
    let games_tab = paths::path(paths::EVENT_GAMES, event);
    let players = paths::path(paths::EVENT_GAMES_PLAYERS, event);
    let leave = paths::path(paths::EVENT_GAMES_LEAVE, event);
    // A viewer has the tab, but may not choose the games; with none offered, nothing to
    // play.
    let html = body(viewer.get(&viewer.event().await).await).await;
    assert!(html.contains(&format!(r#"href="{games_tab}""#)), "{html}");
    let html = body(viewer.get(&games_tab).await).await;
    assert!(
        !html.contains("/games/offer") && !html.contains(&players),
        "{html}"
    );

    crate::db::games::offer(&db, event, &["quiz".into()])
        .await
        .unwrap();
    let html = body(viewer.get(&games_tab).await).await;
    // Before they choose to play, no links to play with, but what guests would see.
    assert!(
        html.contains(&players) && !html.contains("games.example.com"),
        "{html}"
    );
    assert!(html.contains("signed hagen (Viewer)"), "{html}");
    let response = viewer.post(&players, "").await;
    assert_eq!(location(&response), games_tab);
    let hagen = crate::db::games::playing(&db, event, "hagen@example.com")
        .await
        .unwrap()
        .unwrap();

    // Then a link to each game, with a token of theirs, signed with their role.
    let html = body(viewer.get(&games_tab).await).await;
    let start = html.find("token=").expect(&html) + "token=".len();
    let token: crate::link::HostScoreToken = html[start..]
        .split("&#38;")
        .next()
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!((token.id, token.role.as_str()), (hagen, "viewer"));
    assert!(viewer.config.link_key.verify_host_score(&token, "quiz"));
    assert!(token.expires > jiff::Timestamp::now() + jiff::SignedDuration::from_hours(11));
    assert!(
        html.contains("Play Quick quiz") && html.contains(&leave),
        "{html}"
    );
    // Hosts see each other's names whole.
    crate::db::games::record_host(&db, hagen, "viewer", "quiz", 5_000, false)
        .await
        .unwrap();
    let mut admin = Admin::new(db.clone());
    admin.config = viewer.config.clone();
    let html = body(admin.get(&games_tab).await).await;
    assert!(
        html.contains("<td>hagen@example.com (Viewer)</td><td>5.00 s</td>"),
        "{html}"
    );

    // Deleting their scores takes them off the table.
    let response = viewer.post(&leave, "").await;
    assert_eq!(location(&response), games_tab);
    assert!(
        crate::db::games::table(&db, event, "quiz", false, 10)
            .await
            .unwrap()
            .is_empty()
    );
}

#[sqlx::test]
async fn an_admin_deletes_any_players_score(db: PgPool) {
    let mut admin = Admin::new(db.clone());
    admin.config = crate::config::tests::parse(&[
        ("INNBY_GAMES_URL", "https://games.example.com"),
        ("INNBY_GAMES", "quiz:time:Quick quiz"),
    ])
    .unwrap();
    let event = admin.event_id().await;
    let games_tab = paths::path(paths::EVENT_GAMES, event);
    let delete = paths::path(paths::EVENT_GAMES_SCORE_DELETE, event);
    crate::db::games::offer(&db, event, &["quiz".into()])
        .await
        .unwrap();
    let kari = admin.invite("Kari Nordmann", 1).await.id;
    let hagen = crate::db::games::join(&db, event, "hagen", None)
        .await
        .unwrap();
    crate::db::games::record(&db, kari, "quiz", 1, false)
        .await
        .unwrap();
    crate::db::games::record_host(&db, hagen, "editor", "quiz", 5_000, false)
        .await
        .unwrap();

    // Each line has a button that says whose score it deletes; only for admins.
    let html = body(admin.get(&games_tab).await).await;
    for (field, player, name) in [
        ("guest", kari, "Kari Nordmann"),
        ("host", hagen, "hagen (Editor)"),
    ] {
        assert!(
            html.contains(&format!(r#"name="{field}" value="{player}""#)),
            "{html}"
        );
        assert!(
            html.contains(&format!(r#"aria-label="Delete the score of {name}""#)),
            "{html}"
        );
    }
    let mut creator = Admin::as_role(db.clone(), Role::Creator);
    creator.config = admin.config.clone();
    let html = body(creator.get(&games_tab).await).await;
    assert!(
        html.contains("Kari Nordmann") && !html.contains(&delete),
        "{html}"
    );

    // A form that doesn't say whose, or says two, deletes nothing.
    for form in [
        "game=quiz".to_owned(),
        format!("game=quiz&guest={kari}&host={hagen}"),
    ] {
        let response = admin.post(&delete, &form).await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST, "{form}");
    }
    let left = async || {
        let table = crate::db::games::table(&db, event, "quiz", false, 10).await;
        table.unwrap().into_iter().map(|entry| entry.score)
    };
    assert_eq!(left().await.collect::<Vec<_>>(), [1, 5_000]);

    // The same form twice is as good as once.
    for _ in 0..2 {
        let response = admin
            .post(&delete, &format!("game=quiz&guest={kari}"))
            .await;
        assert_eq!(location(&response), format!("{games_tab}?saved"));
        assert_eq!(left().await.collect::<Vec<_>>(), [5_000]);
    }
    admin
        .post(&delete, &format!("game=quiz&host={hagen}"))
        .await;
    assert_eq!(left().await.count(), 0);
}

#[sqlx::test]
async fn an_admin_makes_password_users_and_their_changes_count_at_once(db: PgPool) {
    let admin = Admin::new(db.clone());
    let app = router(admin.config.clone(), &admin.admin, db.clone());
    let logs = crate::testing::logs::Capture::new();
    logs.run(async {
        let mut private_cookies = vec![admin.token.clone()];
        let send = |method: &str, uri: &str, cookie: &str, form: &str| {
            let request = Request::builder()
                .method(method)
                .uri(uri)
                .header(header::COOKIE, cookie)
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::ACCEPT_LANGUAGE, "en-GB")
                .header("sec-fetch-site", "same-origin")
                .body(Body::from(form.to_owned()))
                .unwrap();
            let app = app.clone();
            async move { app.oneshot(request).await.unwrap() }
        };
        let log_in = |user: &str, password: &str| {
            let form = format!("user={user}&password={password}");
            async move {
                let response = send("POST", "/login", "", &form).await;
                let cookies: Vec<_> = set_cookies(&response).into_iter().map(|(c, _)| c).collect();
                let to = response.headers().get(header::LOCATION).map_or_else(
                    || response.status().to_string(),
                    |to| to.to_str().unwrap().to_owned(),
                );
                (to, cookies.join("; "))
            }
        };
        let event = crate::db::event::tests::event(&db).await;
        let invitations = paths::path(paths::EVENT_INVITATIONS, event.id);

        // Only admins see users, and the config's are there, to read.
        let editor = Admin::as_role(db.clone(), Role::Editor);
        private_cookies.push(editor.token.clone());
        assert_eq!(
            editor.get(paths::USERS).await.status(),
            StatusCode::FORBIDDEN
        );
        let html = body(admin.get(paths::USERS).await).await;
        assert!(html.contains("<td>ola.n</td>") && html.contains("No users made here yet."));
        let editor_page = body(editor.get(paths::HOME).await).await;
        assert!(!editor_page.contains(r#"href="/users""#));

        // A short password, a config user's name, or a name that can't be typed, refused.
        for form in [
            "name=kari&role=editor&password=tiny-007",
            "name=ola.n&role=editor&password=long-enough-1",
            "name=k%C3%A5re&role=editor&password=long-enough-1",
            "name=kari&role=owner&password=long-enough-1",
            "name=kari&role=editor&password=long-enough-1&full_name=Kari+%3Cb%3E",
        ] {
            let response = admin.post(paths::USERS, form).await;
            assert_eq!(
                response.status(),
                StatusCode::UNPROCESSABLE_ENTITY,
                "{form}"
            );
        }
        let response = admin
            .post(paths::USERS, "name=kari&role=editor&password=long-enough-1")
            .await;
        assert_eq!(
            response.status(),
            StatusCode::SEE_OTHER,
            "{}",
            body(response).await
        );
        let response = admin.get("/users/kari?saved").await;
        assert!(body(response).await.contains("Saved."));

        let response = admin
            .post("/users/kari", "email=kari.private@example.com")
            .await;
        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        let response = admin.post("/users/kari", "send_link=yes").await;
        assert_eq!(response.status(), StatusCode::OK);

        // Kari logs in, and runs the event.
        let (home, kari) = log_in("kari", "long-enough-1").await;
        private_cookies.push(kari.clone());
        assert_eq!(home, "/");
        assert_eq!(
            send("GET", &invitations, &kari, "").await.status(),
            StatusCode::OK
        );

        // A new role counts on her next request, without logging in again.
        admin.post("/users/kari", "role=viewer").await;
        assert_eq!(
            send("GET", &invitations, &kari, "").await.status(),
            StatusCode::FORBIDDEN
        );
        let guests = paths::path(paths::EVENT, event.id);
        assert_eq!(
            send("GET", &guests, &kari, "").await.status(),
            StatusCode::OK
        );

        // A new password logs her out everywhere, refresh token and all.
        admin.post("/users/kari", "password=another-one-2").await;
        assert_eq!(location(&send("GET", &guests, &kari, "").await), "/login");
        let (refused, _) = log_in("kari", "long-enough-1").await;
        assert_ne!(refused, "/");
        let (home, kari) = log_in("kari", "another-one-2").await;
        private_cookies.push(kari.clone());
        assert_eq!(home, "/");

        // Deleting her ends that too, and takes the roles events gave her.
        crate::db::access::give(&db, event.id, "kari", crate::db::access::EventRole::Editor)
            .await
            .unwrap();
        let response = admin.post("/users/kari/delete", "").await;
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
        admin.post("/users/kari/delete", "confirm=yes").await;
        assert_eq!(location(&send("GET", &guests, &kari, "").await), "/login");
        assert!(!crate::db::access::has_any(&db, "kari").await.unwrap());

        // An admin can't change or delete themselves here, but for their name.
        admin
            .post(paths::USERS, "name=boss&role=admin&password=long-enough-1")
            .await;
        let (_, boss) = log_in("boss", "long-enough-1").await;
        private_cookies.push(boss.clone());
        let response = send("POST", "/users/boss", &boss, "role=none").await;
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let response = send("POST", "/users/boss/delete", &boss, "confirm=yes").await;
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let html = body(send("GET", "/users/boss", &boss, "").await).await;
        assert!(html.contains(r#"name="full_name""#), "{html}");
        assert!(!html.contains(r#"name="role""#) && !html.contains(r#"name="password""#));
        let response = send("POST", "/users/boss", &boss, "full_name=Bodil+Berg").await;
        assert_eq!(location(&response), "/users/boss?saved");
        let html = body(send("GET", paths::USERS, &boss, "").await).await;
        assert!(html.contains(r#"<a href="/users/boss">boss</a>"#), "{html}");
        assert!(html.contains("<td>Bodil Berg</td>"), "{html}");
        // Nor can anyone who isn't an admin, themselves or others.
        let response = editor.post("/users/boss", "full_name=Someone+Else").await;
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        // Nobody by that name to give one, and one that can't be a name.
        let response = admin.post("/users/per", "full_name=Per+Persen").await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        let response = admin.post("/users/boss", "full_name=Bodil+007").await;
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);

        let logs = logs.text();
        for (event, count) in [
            ("admin user created", 2),
            ("admin user changed", 2),
            ("admin user's address changed", 1),
            ("admin user's name changed", 1),
            ("password link sent for an admin user", 1),
            ("admin user deleted", 1),
        ] {
            assert_eq!(logs.matches(event).count(), count, "{logs}");
        }
        for private in [
            "kari",
            "boss",
            "Bodil",
            "ola.n",
            "kåre",
            "k%C3%A5re",
            "long-enough-1",
            "another-one-2",
            "tiny-007",
        ] {
            assert!(!logs.contains(private), "{private} appears in logs: {logs}");
        }
        for cookies in private_cookies {
            for cookie in cookies.split("; ") {
                let (_, value) = cookie.split_once('=').unwrap();
                assert!(!value.is_empty());
                assert!(
                    !logs.contains(value),
                    "session cookie appears in logs: {logs}"
                );
            }
        }
    })
    .await;
}

async fn status(host: &Admin, path: String) -> StatusCode {
    host.get(&path).await.status()
}

#[sqlx::test]
async fn an_event_gives_a_host_a_role_for_it_alone(db: PgPool) {
    let admin = Admin::new(db.clone());
    let ours = crate::db::event::tests::event(&db).await;
    let mut other = crate::db::event::tests::details();
    other.title = crate::i18n::Texts::from([(crate::i18n::Lang::NB, "Sommerfest")]);
    let other = crate::db::event::create(&db, &other).await.unwrap();
    let guest = rsvp::create_invite(&db, ours.id, "Kari", 2).await.unwrap();
    let club = group::create(&db, ours.id, "Climbing club", 2)
        .await
        .unwrap();
    let elsewhere = rsvp::create_invite(&db, other.id, "Per", 1).await.unwrap();
    let on = |pattern: &str, id: Uuid| paths::path(pattern, id);
    let access = on(paths::EVENT_ACCESS, ours.id);

    // Nils has no role of their own, so sees no event at first.
    let nils = Admin::as_user(db.clone(), "nils", None);
    let html = body(nils.get(paths::HOME).await).await;
    assert!(
        html.contains(&escape("You don't have access to any events yet.")),
        "{html}"
    );
    assert_eq!(
        status(&nils, on(paths::EVENT, ours.id)).await,
        StatusCode::FORBIDDEN
    );

    // An admin makes them a viewer of the Christmas party.
    let response = admin.post(&access, "user=+nils+&role=viewer").await;
    assert_eq!(location(&response), format!("{access}?saved"));
    let html = body(admin.get(&format!("{access}?saved")).await).await;
    assert!(
        html.contains("<td>nils</td>") && html.contains("<td>Viewer</td>"),
        "{html}"
    );
    let html = body(nils.get(paths::HOME).await).await;
    assert!(
        html.contains("Christmas party") && !html.contains("Sommerfest"),
        "{html}"
    );
    assert_eq!(
        status(&nils, on(paths::EVENT, ours.id)).await,
        StatusCode::OK
    );
    assert_eq!(
        status(&nils, on(paths::GUEST, guest.id)).await,
        StatusCode::OK
    );
    for path in [
        on(paths::EVENT_INVITATIONS, ours.id),
        on(paths::GUEST_QR, guest.id),
        on(paths::GUEST, elsewhere.id),
        on(paths::EVENT, other.id),
    ] {
        assert_eq!(
            status(&nils, path.clone()).await,
            StatusCode::FORBIDDEN,
            "{path}"
        );
    }

    // As an organiser of it, they write notes on its guests, and on nobody else's.
    let write = async |id: Uuid| {
        let response = nils.post(&on(paths::GUEST_NOTE, id), "note=Late").await;
        response.status()
    };
    assert_eq!(write(guest.id).await, StatusCode::FORBIDDEN);
    admin.post(&access, "user=nils&role=organiser").await;
    assert_eq!(write(guest.id).await, StatusCode::SEE_OTHER);
    assert_eq!(rsvp::note(&db, guest.id).await.unwrap(), "Late");
    assert_eq!(write(elsewhere.id).await, StatusCode::FORBIDDEN);
    assert_eq!(rsvp::note(&db, elsewhere.id).await.unwrap(), "");

    // Then an editor of it, in place of an organiser: the event's guests and groups too,
    // but not another event's, nor an admin's pages.
    admin.post(&access, "user=nils&role=editor").await;
    for path in [
        on(paths::EVENT_INVITATIONS, ours.id),
        on(paths::EVENT_DETAILS, ours.id),
        on(paths::GUEST, guest.id),
        on(paths::GROUP_QR, club.id),
    ] {
        assert_eq!(status(&nils, path.clone()).await, StatusCode::OK, "{path}");
    }
    for path in [
        on(paths::GUEST, elsewhere.id),
        on(paths::EVENT_INVITATIONS, other.id),
        access.clone(),
    ] {
        assert_eq!(
            status(&nils, path.clone()).await,
            StatusCode::FORBIDDEN,
            "{path}"
        );
    }
    let response = nils
        .post(&on(paths::EVENT_DELETE, ours.id), "confirm=on")
        .await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    let html = body(nils.get(&on(paths::EVENT_DETAILS, ours.id)).await).await;
    assert!(!html.contains("/delete") && !html.contains("/access\""));

    // A viewer of every event gets an editor's role for this one alone.
    let per = Admin::as_user(db.clone(), "per", Some(Role::Viewer));
    admin.post(&access, "user=per&role=editor").await;
    assert_eq!(
        status(&per, on(paths::GUEST_QR, guest.id)).await,
        StatusCode::OK
    );
    assert_eq!(
        status(&per, on(paths::GUEST_QR, elsewhere.id)).await,
        StatusCode::FORBIDDEN
    );
    let html = body(per.get(paths::HOME).await).await;
    assert!(html.contains("Sommerfest"));

    // Names are refused with a reason, and taken away again.
    let response = admin.post(&access, "user=%07&role=editor").await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert!(body(response).await.contains("on one line"));
    admin
        .post(&on(paths::EVENT_ACCESS_REMOVE, ours.id), "user=nils")
        .await;
    assert_eq!(
        status(&nils, on(paths::EVENT, ours.id)).await,
        StatusCode::FORBIDDEN
    );
}

#[sqlx::test]
async fn serves_under_a_path_with_the_probes_at_the_root(db: PgPool) {
    let mut admin = Admin::new(db);
    admin.admin.path = "/admin".into();
    let status = |response: Response| response.status();
    for probe in [paths::HEALTH, paths::READY] {
        assert_eq!(
            status(admin.send(Request::get(probe), "").await),
            StatusCode::OK
        );
    }
    let response = admin.send(Request::get("/admin"), "").await;
    assert_eq!(location(&response), "/admin/login");
    let response = admin.send(Request::get("/admin/"), "").await;
    assert_eq!(location(&response), "/admin");
    let html = body(admin.send(Request::get("/admin/login"), "").await).await;
    assert!(html.contains(r#"href="/admin/static/style.css"#), "{html}");
    assert!(html.contains(r#"action="/admin/login""#));
    let css = admin.send(
        Request::get(paths::STYLESHEET).uri("/admin/static/style.css"),
        "",
    );
    assert_eq!(status(css.await), StatusCode::OK);
    assert!(
        html.contains(r#"href="/admin/static/favicon.svg""#),
        "{html}"
    );
    let icon = admin.send(Request::get("/admin/static/favicon.svg"), "");
    assert_eq!(status(icon.await), StatusCode::OK);
    // The preview of an event's page has the pictures of its look.
    let picture = admin.send(Request::get("/admin/static/art/galaxy.svg"), "");
    assert_eq!(status(picture.await), StatusCode::OK);
    // Nothing of the admin's outside its path.
    assert_eq!(status(admin.get("/events").await), StatusCode::NOT_FOUND);

    let response = admin.get("/admin").await;
    assert_eq!(response.status(), StatusCode::OK);
    let html = body(response).await;
    assert!(
        html.contains(r#"<a class="brand" href="/admin">"#),
        "{html}"
    );
    assert!(html.contains(r#"href="/admin/events/new""#), "{html}");
    let html = body(admin.get("/admin/events/new").await).await;
    assert!(
        html.contains(r#"action="/admin/events/new#new-event""#),
        "{html}"
    );
}

#[sqlx::test]
async fn requires_login_except_for_probes(db: PgPool) {
    let admin = Admin::new(db);
    for cookie in ["", "token=garbage", "refresh_token=garbage"] {
        let response = admin
            .send(Request::get("/").header(header::COOKIE, cookie), "")
            .await;
        assert_eq!(location(&response), "/login", "{cookie}");
    }
    // A form posted without a login doesn't run either.
    let response = admin.send(Request::post("/events/new"), "title=Fest").await;
    assert_eq!(location(&response), "/login");
    assert!(admin.guests().await.is_empty());

    let response = admin.send(Request::get("/healthz"), "").await;
    assert_eq!(response.status(), StatusCode::OK);
    let response = admin.send(Request::get("/login"), "").await;
    assert_eq!(response.status(), StatusCode::OK);
    let html = body(response).await;
    assert!(html.contains(r#"type="password""#));
    // Anyone who reaches it can find what runs it.
    assert!(html.contains(r#"<a class="pill" href="https://github.com/vehagn/innby""#));
    assert!(html.contains(r#"<a href="https://github.com/vehagn/innby">Innby</a>"#));

    let response = admin.get("/").await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
}

#[sqlx::test]
async fn logs_in_refreshes_and_logs_out(db: PgPool) {
    let admin = Admin::new(db);
    let app = router(admin.config.clone(), &admin.admin, admin.db.clone());
    let send = |method: &str, uri: &str, cookie: &str, form: &str| {
        let request = Request::builder()
            .method(method)
            .uri(uri)
            .header(header::COOKIE, cookie)
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .header(header::ACCEPT_LANGUAGE, "en-GB")
            .header("sec-fetch-site", "same-origin")
            .body(Body::from(form.to_owned()))
            .unwrap();
        let app = app.clone();
        async move { app.oneshot(request).await.unwrap() }
    };

    let response = send("POST", "/login", "", "user=admin&password=wrong").await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert!(set_cookies(&response).is_empty());
    let html = body(response).await;
    assert!(html.contains("Wrong user name or password."), "{html}");
    assert!(html.contains(r#"value="admin""#), "{html}");

    let response = send("POST", "/login", "", "user=admin&password=secret").await;
    assert_eq!(location(&response), "/");
    let cookies = set_cookies(&response);
    let [(token, token_header), (refresh, refresh_header)] = &cookies[..] else {
        panic!("{cookies:?}");
    };
    assert!(token.starts_with("token=ey"), "{token}");
    assert!(token_header.ends_with("; HttpOnly; SameSite=Lax; Secure"));
    assert!(refresh.starts_with("refresh_token="), "{refresh}");
    assert!(refresh_header.contains("; Max-Age=2592000;"));
    let both = format!("{token}; {refresh}");

    let response = send("GET", "/", &both, "").await;
    assert_eq!(response.status(), StatusCode::OK);
    assert!(set_cookies(&response).is_empty());
    // Without a JWT, as once it expires, the refresh token gets a new one.
    let response = send("GET", "/", refresh, "").await;
    assert_eq!(response.status(), StatusCode::OK);
    let renewed = set_cookies(&response);
    assert!(renewed[0].0.starts_with("token=ey"), "{renewed:?}");
    assert_ne!(&renewed[0].0, token);

    let response = send("POST", "/logout", &both, "").await;
    assert_eq!(location(&response), "/login?logged_out");
    let cleared = set_cookies(&response);
    assert_eq!(
        cleared
            .iter()
            .map(|(cookie, _)| cookie.as_str())
            .collect::<Vec<_>>(),
        ["token=", "refresh_token="]
    );
    assert!(cleared[0].1.contains("; Max-Age=0;"));
    let html = body(send("GET", "/login?logged_out", "", "").await).await;
    assert!(html.contains(&escape("You're logged out.")), "{html}");

    // Copies of the cookies stop working too.
    for cookie in [both.as_str(), token, refresh] {
        let response = send("GET", "/", cookie, "").await;
        assert_eq!(location(&response), "/login", "{cookie}");
    }
    // Another login still works.
    let response = send("POST", "/login", "", "user=admin&password=secret").await;
    assert_eq!(location(&response), "/");

    // Another user has the role the config gives them, and keeps it when the refresh
    // token renews their JWT. Their refresh token is no one else's.
    let response = send("POST", "/login", "", "user=ola.n&password=ola").await;
    let cookies = set_cookies(&response);
    let [(token, _), (refresh, _)] = &cookies[..] else {
        panic!("{cookies:?}");
    };
    assert!(
        refresh.starts_with("refresh_token=v1.b2xhLm4.configured."),
        "{refresh}"
    );
    let delete = paths::path(paths::EVENT_DELETE, Uuid::nil());
    for cookie in [token, refresh] {
        let details = paths::path(paths::EVENT_DETAILS, Uuid::nil());
        assert_eq!(
            send("GET", &details, cookie, "").await.status(),
            StatusCode::NOT_FOUND
        );
        let response = send("POST", &delete, cookie, "").await;
        assert_eq!(response.status(), StatusCode::FORBIDDEN, "{cookie}");
    }
    let as_admin = refresh.replace("b2xhLm4", "YWRtaW4");
    assert_eq!(location(&send("GET", "/", &as_admin, "").await), "/login");
}

#[sqlx::test]
async fn password_login_account_change_and_reset_logs_omit_identity(db: PgPool) {
    const USER: &str = "host-private@example.com";
    const EMAIL: &str = "host-address-private@example.com";
    const NEW_EMAIL: &str = "host-new-address-private@example.com";
    const PASSWORD: &str = "password-secret-001";
    const NEW_PASSWORD: &str = "new-password-secret-002";
    const WRONG_PASSWORD: &str = "rejected-password-secret-003";
    const UNKNOWN_USER: &str = "unknown-host-private@example.com";
    const BEARER: &str = "bearer-secret-private-004";

    crate::db::admin_user::create(
        &db,
        USER,
        Some("editor"),
        Some(&auth::tests::cheap_hash(PASSWORD)),
        Some(EMAIL),
    )
    .await
    .unwrap()
    .unwrap();
    let config = crate::config::tests::config();
    let admin_config = auth::tests::admin_config();
    let app = router(config, &admin_config, db.clone());
    let logs = crate::testing::logs::Capture::new();

    logs.run(async {
        for user in [USER, UNKNOWN_USER] {
            let response = app
                .clone()
                .oneshot(crate::testing::form_post(
                    "/login",
                    &format!("user={user}&password={WRONG_PASSWORD}"),
                    "same-origin",
                ))
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
            assert!(http_set_cookies(&response).is_empty());
        }

        let response = app
            .clone()
            .oneshot(crate::testing::form_post(
                "/login",
                &format!("user={USER}&password={PASSWORD}"),
                "same-origin",
            ))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        let cookies: Vec<_> = http_set_cookies(&response)
            .into_iter()
            .map(|cookie| cookie.split(';').next().unwrap().to_owned())
            .collect();
        assert_eq!(cookies.len(), 2);
        let mut private_cookies = cookies.clone();
        let cookie = cookies.join("; ");

        let response = app
            .clone()
            .oneshot(
                Request::post("/account")
                    .header(header::COOKIE, &cookie)
                    .header(header::AUTHORIZATION, format!("Bearer {BEARER}"))
                    .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .header("sec-fetch-site", "same-origin")
                    .body(Body::from(format!("email={NEW_EMAIL}")))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        assert_eq!(
            crate::db::admin_user::find(&db, USER)
                .await
                .unwrap()
                .unwrap()
                .email
                .as_deref(),
            Some(NEW_EMAIL)
        );

        let response = app
            .clone()
            .oneshot(
                Request::post("/account/password")
                    .header(header::COOKIE, &cookie)
                    .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .header("sec-fetch-site", "same-origin")
                    .body(Body::from(format!(
                        "current={WRONG_PASSWORD}&password={NEW_PASSWORD}"
                    )))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert!(http_set_cookies(&response).is_empty());

        let response = app
            .clone()
            .oneshot(
                Request::post("/account/password")
                    .header(header::COOKIE, cookie)
                    .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .header("sec-fetch-site", "same-origin")
                    .body(Body::from(format!(
                        "current={PASSWORD}&password={NEW_PASSWORD}"
                    )))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        let renewed = http_set_cookies(&response);
        assert_eq!(renewed.len(), 2);
        private_cookies.extend(
            renewed
                .into_iter()
                .map(|cookie| cookie.split(';').next().unwrap().to_owned()),
        );

        for user in [UNKNOWN_USER, USER, NEW_EMAIL] {
            let response = app
                .clone()
                .oneshot(crate::testing::form_post(
                    "/login/forgot",
                    &format!("user={user}"),
                    "same-origin",
                ))
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::OK);
        }

        let logs = logs.text();
        for (event, count) in [
            ("host logged in", 1),
            ("own password changed", 1),
            ("password link asked for", 2),
        ] {
            assert_eq!(logs.matches(event).count(), count, "{logs}");
        }
        for private in [
            USER,
            EMAIL,
            NEW_EMAIL,
            "host-private",
            "host-address-private",
            "host-new-address-private",
            PASSWORD,
            NEW_PASSWORD,
            WRONG_PASSWORD,
            UNKNOWN_USER,
            BEARER,
        ] {
            assert!(!logs.contains(private), "{private} appears in logs: {logs}");
        }
        for cookie in private_cookies {
            let (_, value) = cookie.split_once('=').unwrap();
            assert!(!value.is_empty());
            assert!(
                !logs.contains(value),
                "session cookie appears in logs: {logs}"
            );
        }
    })
    .await;
}

#[sqlx::test]
async fn a_change_to_an_account_that_changed_meanwhile_ends_at_the_login(db: PgPool) {
    const PASSWORD: &str = "a long first password";
    let hash = auth::tests::cheap_hash(PASSWORD);
    crate::db::admin_user::create(&db, "kari", Some("editor"), Some(&hash), None)
        .await
        .unwrap()
        .unwrap();
    let app = router(
        crate::config::tests::config(),
        &auth::tests::admin_config(),
        db.clone(),
    );
    let log_in = crate::testing::form_post(
        "/login",
        &format!("user=kari&password={PASSWORD}"),
        "same-origin",
    );
    let response = app.clone().oneshot(log_in).await.unwrap();
    let cookie = http_set_cookies(&response)
        .iter()
        .map(|cookie| cookie.split(';').next().unwrap())
        .collect::<Vec<_>>()
        .join("; ");
    let post = async |path: &str, form: String| {
        let mut request = crate::testing::form_post(path, &form, "same-origin");
        let cookie = cookie.parse().unwrap();
        request.headers_mut().insert(header::COOKIE, cookie);
        app.clone().oneshot(request).await.unwrap()
    };
    // She's logged in: a change that the write goes through with is saved.
    let response = post("/account", "email=".to_owned()).await;
    assert_eq!(location(&response), "/account?saved");

    // As if her password were changed elsewhere, or she were deleted, after the request
    // was let in and before it wrote: the write finds nothing of what it was to change.
    sqlx::raw_sql(
        "create function meanwhile() returns trigger language plpgsql
             as 'begin return null; end';
         create trigger meanwhile before update on admin_user
             for each row execute function meanwhile();",
    )
    .execute(&db)
    .await
    .unwrap();
    let new_password = format!("current={PASSWORD}&password=a long second password");
    for (path, form) in [
        ("/account", "email=kari@example.com".to_owned()),
        ("/account/password", new_password),
    ] {
        // Her login is over by then, so she logs in again, and gets no new session.
        let response = post(path, form).await;
        assert_eq!(location(&response), "/login", "{path}");
        assert!(http_set_cookies(&response).is_empty(), "{path}");
    }
    let kari = crate::db::admin_user::find(&db, "kari")
        .await
        .unwrap()
        .unwrap();
    assert_eq!((kari.email, kari.version), (None, 0));
    assert_eq!(kari.password_hash, Some(hash));
}

#[sqlx::test]
async fn speaks_the_browsers_language_or_the_one_picked(db: PgPool) {
    let admin = Admin::new(db);
    let e = admin.event().await;
    let request = admin
        .logged_in(Request::get(format!("{e}/invitations")))
        .header(header::ACCEPT_LANGUAGE, "nn-NO")
        .body(Body::empty())
        .unwrap();
    let app = router(admin.config.clone(), &admin.admin, admin.db.clone());
    let html = body(app.oneshot(request).await.unwrap()).await;
    assert!(html.contains(r#"<html lang="nn""#), "{html}");
    assert!(html.contains("Nye invitasjonar"), "{html}");
    // The browser's language needs no carrying.
    assert!(
        html.contains(&format!(r#"action="{e}/invitations""#)),
        "{html}"
    );

    // A picked one is carried, through forms and redirects too.
    let html = body(
        admin
            .get(&format!("{e}/invitations?lang=zh-hant&theme=dark"))
            .await,
    )
    .await;
    assert!(html.contains("新邀請"), "{html}");
    assert!(
        html.contains(&format!(
            r#"action="{e}/invitations?lang=zh-hant&#38;theme=dark""#
        )),
        "{html}"
    );
    let response = admin
        .post(
            &format!("{e}/groups?lang=zh-hant"),
            "names=%E9%84%B0%E5%B1%85&max_party_size=1",
        )
        .await;
    assert_eq!(
        location(&response),
        format!("{e}/groups?created=1&lang=zh-hant")
    );
    let html = body(admin.get(location(&response)).await).await;
    assert!(html.contains("已建立 1 個群組。"), "{html}");
    // A form with a mistake says so in the picked language.
    let response = admin
        .post(
            &format!("{e}/invitations?lang=nb"),
            "names=Kari%2C+0&max_party_size=1",
        )
        .await;
    let html = body(response).await;
    assert!(
        html.contains("Linje 1: Antall personer må være mellom 1 og 20."),
        "{html}"
    );
}

#[sqlx::test]
async fn links_carry_the_colour_scheme(db: PgPool) {
    let admin = Admin::new(db);
    let e = admin.event().await;
    let html = body(admin.get(&format!("{e}?theme=dark")).await).await;
    assert!(html.contains(r#"data-theme="dark""#), "{html}");
    assert!(
        html.contains(&format!(r#"href="{e}/invitations?theme=dark""#)),
        "{html}"
    );
    let html = body(admin.get(&format!("{e}/invitations?theme=dark")).await).await;
    assert!(
        html.contains(&format!(r#"action="{e}/invitations?theme=dark""#)),
        "{html}"
    );
    assert!(html.contains(r#"action="/logout?theme=dark""#), "{html}");

    let response = admin
        .post(
            &format!("{e}/invitations?theme=dark"),
            "names=Eva&max_party_size=1",
        )
        .await;
    assert!(
        location(&response).ends_with("&theme=dark"),
        "{}",
        location(&response)
    );
    let response = admin
        .post(
            &format!("{e}/groups?theme=light"),
            "names=Climbers&max_party_size=1",
        )
        .await;
    assert_eq!(
        location(&response),
        format!("{e}/groups?created=1&theme=light")
    );

    // The login page has its style before anyone logs in.
    let response = admin.send(Request::get("/static/style.css"), "").await;
    assert_eq!(response.status(), StatusCode::OK);
}

#[sqlx::test]
async fn each_page_says_where_it_is(db: PgPool) {
    let admin = Admin::new(db);
    let e = admin.event().await;
    let invite = admin.invite("Kari", 1).await;
    let club = group::create(&admin.db, admin.event_id().await, "Climbing club", 2)
        .await
        .unwrap();
    // The trail's steps, as the page shows them: a link above, the page's own level last.
    let trail = |html: &str| {
        let nav = html
            .split(r#"<nav class="crumb""#)
            .nth(1)
            .and_then(|rest| rest.split("</nav>").next())
            .unwrap_or_default()
            .to_owned();
        nav.split("<li>")
            .skip(1)
            .map(|step| {
                let label = step.split('>').nth(1).unwrap().split('<').next().unwrap();
                match step.split(r#"href=""#).nth(1) {
                    Some(href) => format!("{label} @ {}", href.split('"').next().unwrap()),
                    None => label.to_owned(),
                }
            })
            .collect::<Vec<_>>()
    };
    let events = "Events @ /".to_owned();
    let party = format!("Christmas party @ {e}");

    let html = body(admin.get(&format!("{e}/details")).await).await;
    assert_eq!(trail(&html), [events.as_str(), "Christmas party"]);
    let html = body(admin.get(&format!("/guests/{}", invite.id)).await).await;
    assert_eq!(trail(&html), [events.as_str(), party.as_str(), "Kari"]);
    let html = body(admin.get(&format!("/groups/{}", club.id)).await).await;
    assert_eq!(
        trail(&html),
        [
            events.as_str(),
            party.as_str(),
            &format!("Group links @ {e}/groups"),
            "Climbing club"
        ]
    );
    assert!(html.contains(r#"<span aria-current="page">Climbing club</span>"#));
    // The events themselves are the top: no trail.
    assert!(trail(&body(admin.get("/").await).await).is_empty());
}

#[sqlx::test]
async fn a_creator_manages_the_events_they_made_and_no_others(db: PgPool) {
    let kari = Admin::as_user(db.clone(), "kari", Some(Role::Creator));
    let ola = Admin::as_user(db.clone(), "ola", Some(Role::Creator));
    // An event made from the command line, by nobody; then Kari makes one.
    let theirs = paths::path(paths::EVENT, crate::db::event::tests::event(&db).await.id);
    let response = kari
        .post(
            paths::EVENTS_NEW,
            "lang=en&title=Kari%27s+party&starts_at_date=2054-06-20&starts_at_time=19%3A00\
             &time_zone=Europe%2FOslo",
        )
        .await;
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    let hers = location(&response).split('?').next().unwrap().to_owned();
    for (host, event, may) in [
        (&kari, &hers, true),
        (&kari, &theirs, false),
        (&ola, &hers, false),
    ] {
        let access = host.get(&format!("{event}/access")).await;
        assert_eq!(access.status() == StatusCode::OK, may, "{event}");
        let details = body(host.get(&format!("{event}/details")).await).await;
        assert_eq!(details.contains("/delete"), may, "{event}");
        assert_eq!(
            details.contains(&format!(r#"href="{event}/access""#)),
            may,
            "{event}"
        );
        // An empty form: refused for want of a tick, by one who may; forbidden otherwise.
        let delete = host.post(&format!("{event}/delete"), "").await;
        assert_eq!(delete.status() != StatusCode::FORBIDDEN, may, "{event}");
    }

    // Kari gives a helper the event, and deletes it.
    let given = kari
        .post(&format!("{hers}/access"), "user=helper&role=viewer")
        .await;
    assert_eq!(given.status(), StatusCode::SEE_OTHER);
    assert!(crate::db::access::has_any(&db, "helper").await.unwrap());
    let deleted = kari.post(&format!("{hers}/delete"), "confirm=yes").await;
    assert_eq!(deleted.status(), StatusCode::SEE_OTHER);
    assert_eq!(kari.get(&hers).await.status(), StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn a_deleted_user_leaves_no_claim_on_the_events_they_made(db: PgPool) {
    let event = crate::db::event::tests::event(&db).await;
    crate::db::access::set_maker(&db, event.id, "kari")
        .await
        .unwrap();
    assert!(
        crate::db::access::made(&db, event.id, "kari")
            .await
            .unwrap()
    );
    let hash = crate::admin::auth::tests::cheap_hash("a-long-password");
    crate::db::admin_user::create(&db, "kari", Some("creator"), Some(&hash), None)
        .await
        .unwrap()
        .unwrap();
    crate::db::admin_user::delete(&db, "kari").await.unwrap();
    // A new login by that name mustn't inherit it.
    assert!(
        !crate::db::access::made(&db, event.id, "kari")
            .await
            .unwrap()
    );
}

/// An organiser's guest list has no links or addresses, which would let them act as a
/// guest; an editor's has both.
#[sqlx::test]
async fn an_organisers_guest_list_keeps_guests_to_themselves(db: PgPool) {
    let editor = Admin::as_role(db.clone(), Role::Editor);
    let invite = editor.invite("Kari", 2).await;
    let csv_path = paths::path(paths::EVENT_CSV, invite.event_id);
    let csv = body(editor.get(&csv_path).await).await;
    assert!(csv.contains("/r/"), "{csv}");
    let organiser = Admin::as_role(db, Role::Organiser);
    let csv = body(organiser.get(&csv_path).await).await;
    assert!(csv.contains("Kari"), "{csv}");
    assert!(!csv.contains("/r/") && !csv.contains("E-mail"), "{csv}");
}
