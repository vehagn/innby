//! Logging in to the admin UI through an OpenID Connect provider, and what each role
//! may do there.

use axum::http::StatusCode;
use serde_json::json;
use sqlx::PgPool;

use super::{ADMIN, World, admin};
use crate::i18n::filled;

#[sqlx::test]
async fn a_host_logs_in_through_the_provider_with_their_role(db: PgPool) {
    const USER: &str = "oidc-host-private@example.com";

    let world = World::with_sso(db, false).await;
    world.event().await;
    world.provider().log_in(USER, json!(["editor"]));
    let a = admin();
    let logs = crate::testing::logs::Capture::new();

    logs.run(async {
        // With no password login, the admin UI sends the host straight to the provider,
        // where the host is logged in already, and back.
        let mut kari = world.browser();
        kari.open(ADMIN)
            .await
            .expect(&a.events)
            .expect("Christmas party");
        let mut private_cookies = kari.cookie_values();
        // An editor runs events, styling their QR codes too, but doesn't make them.
        kari.page().expect_not(&a.new_event);
        kari.click("Christmas party")
            .await
            .expect(&a.section_invitations);
        kari.click(&a.section_invitations).await;
        kari.click(&a.invitation_links)
            .await
            .expect(&a.create_invitations)
            .expect(&a.qr_heading);

        // Logging out of Innby doesn't log in again by itself.
        kari.press(&a.log_out).await.expect(&a.logged_out);
        let button = filled(&a.log_in_with, "name", "Authelia");
        kari.page().expect(&button).expect_not(&a.password);
        kari.open(ADMIN).await.expect(&a.events);
        private_cookies.extend(kari.cookie_values());
        assert_eq!(world.provider().calls("authorize"), 2);
        let logs = logs.text();
        assert!(logs.contains("host logged out"), "{logs}");
        assert!(
            logs.lines().any(|line| {
                line.contains("INFO")
                    && line.contains("::admin::auth::oidc")
                    && line.contains("logged in")
            }),
            "missing successful OpenID Connect event: {logs}"
        );
        assert!(!logs.contains(USER), "{logs}");
        assert!(!logs.contains("oidc-host-private"), "{logs}");
        assert!(!private_cookies.is_empty());
        for value in private_cookies {
            assert!(!value.is_empty());
            assert!(
                !logs.contains(&value),
                "session cookie appears in logs: {logs}"
            );
        }
    })
    .await;
}

#[sqlx::test]
async fn a_viewer_sees_whos_coming_but_not_their_links(db: PgPool) {
    let world = World::with_sso(db, false).await;
    world.invite("Ola Nordmann", 2).await;
    let a = admin();
    let note = "Comes straight from the airport.";

    // An organiser leaves a note on Ola for the other hosts.
    world.provider().log_in("kari", json!(["organiser"]));
    let mut kari = world.browser();
    kari.open(ADMIN).await.expect(&a.events);
    kari.click("Christmas party").await;
    kari.click("Ola Nordmann").await.expect_not(&a.guest_link);
    kari.fill(&a.note_label, note);
    kari.press(&a.save_note).await.expect(&a.saved);

    world.provider().log_in("per", json!(["viewer"]));

    let mut per = world.browser();
    per.open(ADMIN).await.expect(&a.events);
    per.click("Christmas party")
        .await
        .expect(note)
        .expect_not(&a.section_invitations)
        .expect_not(&a.download_csv)
        .expect_not(&a.send_reminders);
    let invitations = format!("{}/invitations", per.page().url);
    per.click("Ola Nordmann")
        .await
        .expect(note)
        .expect_not(&a.save_note)
        .expect_not(&a.guest_link)
        .expect_not(&a.edit);

    // Typing the address of a page for editors doesn't help.
    let page = per.open(&invitations).await;
    assert_eq!(page.status, StatusCode::FORBIDDEN);
    page.expect(&a.forbidden);
}

#[sqlx::test]
async fn someone_without_an_innby_role_is_turned_away(db: PgPool) {
    const USER: &str = "oidc-refused-private@example.com";
    const GROUP: &str = "private-unrelated-provider-group";
    const CODE: &str = "stolen-code-private-001";
    const STATE: &str = "guessed-state-private-002";

    let world = World::with_sso(db, false).await;
    world.provider().log_in(USER, json!([GROUP]));
    let a = admin();
    let logs = crate::testing::logs::Capture::new();

    logs.run(async {
        let mut nils = world.browser();
        let page = nils.open(ADMIN).await;
        assert_eq!(page.status, StatusCode::FORBIDDEN);
        let refused = crate::i18n::fill(&a.no_role, &[("name", &"Authelia"), ("user", &USER)]);
        page.expect(&refused).expect_not(&a.events);

        // Saying no at the provider.
        world.provider().with(|fake| fake.user = None);
        let page = nils.open(ADMIN).await;
        assert_eq!(page.status, StatusCode::UNAUTHORIZED);
        page.expect(&a.login_cancelled);

        // A callback that no login in this browser started.
        let page = nils
            .open(&format!(
                "{ADMIN}/login/oidc/callback?code={CODE}&state={STATE}"
            ))
            .await;
        assert_eq!(page.status, StatusCode::BAD_REQUEST);
        page.expect(&a.login_expired);
        let logs = logs.text();
        assert!(
            logs.lines().any(|line| {
                line.contains("WARN")
                    && line.contains("::admin::auth::oidc")
                    && line.contains("role")
            }),
            "missing rejected OpenID Connect event: {logs}"
        );
        for private in [USER, "oidc-refused-private", GROUP, CODE, STATE] {
            assert!(!logs.contains(private), "{private} appears in logs: {logs}");
        }
    })
    .await;
}

#[sqlx::test]
async fn a_login_that_fails_is_logged_by_what_failed(db: PgPool) {
    const USER: &str = "oidc-failed-private@example.com";

    let world = World::with_sso(db, false).await;
    world.provider().log_in(USER, json!(["admin"]));
    // The provider vouches for another login than the one this browser started.
    world
        .provider()
        .with(|fake| fake.id_claims.insert("nonce".into(), json!("another")));
    let logs = crate::testing::logs::Capture::new();

    logs.run(async {
        let mut kari = world.browser();
        let page = kari.open(ADMIN).await;
        assert_eq!(page.status, StatusCode::BAD_GATEWAY);
        page.expect_not(&admin().events);
    })
    .await;
    // Whoever keeps the site running can tell why, without learning who it was.
    let logs = logs.text();
    assert!(
        logs.lines().any(|line| {
            line.contains("ERROR") && line.contains("OIDC login failed") && line.contains("nonce")
        }),
        "{logs}"
    );
    assert!(!logs.contains("oidc-failed-private"), "{logs}");
}

#[sqlx::test]
async fn a_host_given_one_event_sees_it_alone(db: PgPool) {
    let world = World::with_sso(db, true).await;
    world.summer_party().await;
    world.provider().log_in("nils", json!([]));
    let a = admin();
    let sign_on = filled(&a.log_in_with, "name", "Authelia");

    // With no role at the provider, Nils is turned away, told the ID the provider
    // knows them by, its sub, which they can pass on.
    let mut nils = world.browser();
    nils.open(ADMIN).await;
    let page = nils.click(&sign_on).await;
    assert_eq!(page.status, StatusCode::FORBIDDEN);
    page.expect("sub-nils");

    // Until an admin makes them an editor of the Christmas party, by that ID: the page
    // says so.
    let mut host = world.admin().await;
    host.click("Christmas party").await;
    host.click(&a.section_settings).await;
    host.click(&a.access)
        .await
        .expect(&a.no_access)
        .expect(&filled(&a.access_hint_sso, "name", "Authelia"));
    host.fill(&a.user_name, "sub-nils").check(&a.role_editor);
    host.press(&a.give_access)
        .await
        .expect(&a.saved)
        .expect("sub-nils")
        .expect(&a.role_editor);

    // Then they see that event alone, and run it, but don't give others access.
    nils.open(ADMIN).await;
    nils.click(&sign_on)
        .await
        .expect("Christmas party")
        .expect_not("Summer party")
        .expect_not(&a.new_event);
    nils.click("Christmas party").await;
    let tabs: Vec<_> = nils
        .page()
        .doc
        .links
        .iter()
        .map(|link| &link.text)
        .collect();
    assert!(tabs.contains(&&a.section_invitations), "{tabs:?}");
    assert!(!tabs.contains(&&a.access), "{tabs:?}");

    // Taken away, it's gone at once.
    host.press(&a.remove_access).await.expect(&a.no_access);
    let page = nils.click(&a.section_invitations).await;
    assert_eq!(page.status, StatusCode::FORBIDDEN);
}

#[sqlx::test]
async fn the_built_in_user_and_the_provider_can_both_log_in(db: PgPool) {
    let world = World::with_sso(db, true).await;
    let a = admin();

    // The login page offers both.
    let mut host = world.browser();
    host.open(ADMIN)
        .await
        .expect(&filled(&a.log_in_with, "name", "Authelia"))
        .expect(&a.log_in_or);
    host.click(&filled(&a.log_in_with, "name", "Authelia"))
        .await
        .expect(&a.events);

    // The built-in user is an admin.
    let host = world.admin().await;
    host.page().expect(&a.new_event);
}

#[sqlx::test]
async fn a_name_at_the_provider_takes_no_password_users_place(db: PgPool) {
    let world = World::with_sso(db, true).await;
    world.summer_party().await;
    let a = admin();
    let sign_on = filled(&a.log_in_with, "name", "Authelia");

    // Someone at the provider who calls themselves the built-in admin is still only
    // themselves, by their sub: with no role, turned away.
    world.provider().log_in("nils", json!([]));
    world.provider().with(|fake| {
        fake.id_claims
            .insert("preferred_username".into(), json!("admin"));
    });
    let mut nils = world.browser();
    nils.open(ADMIN).await;
    let page = nils.click(&sign_on).await;
    assert_eq!(page.status, StatusCode::FORBIDDEN);
    page.expect("sub-nils");

    // And a sub that is a password user's name is turned away whatever role it has.
    world.provider().log_in("mallory", json!(["viewer"]));
    world.provider().with(|fake| {
        fake.id_claims.insert("sub".into(), json!("admin"));
        fake.userinfo_sub = Some("admin".into());
    });
    let mut mallory = world.browser();
    mallory.open(ADMIN).await;
    let page = mallory.click(&sign_on).await;
    assert_eq!(page.status, StatusCode::BAD_GATEWAY);
    page.expect_not(&a.new_event);
}

#[sqlx::test]
async fn a_host_from_the_provider_signs_with_the_name_it_gives(db: PgPool) {
    let world = World::with_sso(db, false).await;
    let event = world.event().await;
    crate::db::board::set_state(&world.db, event.id, crate::db::board::BoardState::Open)
        .await
        .unwrap();
    let (t, a) = (super::en(), admin());
    let sign_on = filled(&a.log_in_with, "name", "Authelia");
    world.provider().log_in("kari", json!(["editor"]));

    // With only a user name there, that's what she signs with.
    let mut kari = world.browser();
    kari.open(ADMIN).await.expect(&a.events);
    let board = format!("{ADMIN}/events/{}/board", event.id);
    kari.open(&board).await;
    kari.fill(&a.board_new_host, "Welcome, all");
    kari.press(&t.board_send).await.expect("kari (Editor)");

    // Her first and last name count from her next login, on what she wrote before too.
    world.provider().with(|fake| {
        fake.userinfo_claims
            .insert("name".into(), json!("Kari Nordmann"));
    });
    kari.press(&a.log_out).await;
    kari.click(&sign_on).await.expect(&a.events);
    kari.open(&board)
        .await
        .expect("Kari Nordmann (Editor)")
        .expect_not("kari (Editor)");
}
