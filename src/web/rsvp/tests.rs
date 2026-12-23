use sqlx::PgPool;

use super::*;
use axum::http::header;

use crate::web::testing::{Site, body, en, escape, form_post, location};

#[sqlx::test]
async fn guest_answers_through_their_link(db: PgPool) {
    let site = Site::new(db);
    let (invite, link) = site.invite("Kari & Ola", 3).await;

    let response = site.get(&format!("/r/{link}")).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    assert_eq!(response.headers()["x-robots-tag"], "noindex, nofollow");
    let html = body(response).await;
    assert!(html.contains("Hei, Kari &#38; Ola!"), "{html}");
    assert!(html.contains("Du er invitert!"));
    // On a phone, the way to the form is up by when and where. The form says they haven't
    // answered, so nothing else does.
    let to_answer = r##"href="#answer-heading""##;
    assert!(html.contains(to_answer), "{html}");
    assert!(!html.contains("Ikke svart ennå"), "{html}");
    // How many and how the name shows come before the buttons, which give them too. The
    // device's box, which the host has no need of, is after them.
    let party = html.find(r#"name="party_size""#).expect("how many");
    let name = html.find(r#"name="name_display""#).expect("the name");
    let buttons = html.find(r#"name="response""#).expect("the answer");
    let remember = html.find(r#"name="remember""#).expect("the device");
    assert!(party < buttons && name < buttons, "{html}");
    assert!(buttons < remember, "{html}");
    // Neither button is their answer yet.
    assert!(!html.contains("aria-pressed"), "{html}");

    let response = site
        .post(
            &format!("/r/{link}?lang=en"),
            "response=attending&party_size=2",
        )
        .await;
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    assert_eq!(
        response.headers()[header::LOCATION],
        format!("/r/{link}?lang=en&notice=saved").as_str()
    );

    let answered = site.find(&invite).await.unwrap();
    assert_eq!(answered.response, rsvp::Response::Attending);
    assert_eq!((answered.party_size, answered.lang), (2, Lang::EN));
    assert_eq!(answered.privacy_version.as_deref(), Some(PRIVACY_VERSION));

    let html = body(site.get(&format!("/r/{link}?lang=en&notice=saved")).await).await;
    assert!(html.contains(&escape(&en().saved)));
    assert!(html.contains(&escape(&en().answer(rsvp::Response::Attending, 2, 3))));
    assert!(!html.contains("You're invited!") && !html.contains(to_answer));
    // The button that's their answer says so, on Update answer, where it's changed now.
    let html = body(site.get(&format!("/r/{link}/you?lang=en")).await).await;
    assert!(
        html.contains(r#"value="attending" aria-pressed="true""#),
        "{html}"
    );
    assert_eq!(html.matches("aria-pressed").count(), 1, "{html}");

    site.post(&format!("/r/{link}"), "response=declined").await;
    let declined = site.find(&invite).await.unwrap();
    assert_eq!(declined.response, rsvp::Response::Declined);
}

/// Whether the Event tab shows the answer's form, or the line leading to it on Update
/// answer instead.
fn shows_the_form(html: &str, link: &str) -> bool {
    let line = format!(
        r#"<a href="/r/{link}/you?lang=en#answer">{}</a>"#,
        escape(&en().change_answer)
    );
    let form = html.contains(r#"name="response""#);
    assert_ne!(form, html.contains(&line), "one or the other: {html}");
    form
}

#[sqlx::test]
async fn the_answer_gives_way_to_a_line_once_given(db: PgPool) {
    let site = Site::new(db);
    let (_, link) = site.invite("Kari", 1).await;
    let page = format!("/r/{link}?lang=en");
    let t = en();

    // Until they answer, the form is all there is.
    let html = body(site.get(&page).await).await;
    assert!(shows_the_form(&html, &link), "{html}");

    // Once they have, straight after as well, the card is their answer and a line to
    // change it on Update answer.
    site.post(&page, "response=declined").await;
    for shown in [format!("{page}&notice=saved"), page.clone()] {
        let html = body(site.get(&shown).await).await;
        assert!(
            html.contains(&escape(&t.answer(rsvp::Response::Declined, 1, 1))),
            "{html}"
        );
        assert!(!shows_the_form(&html, &link), "{html}");
        assert!(!html.contains(&escape(&t.keep_link)), "{html}");
    }

    // Once answers close, there's nothing to change: the answer, and that they've closed.
    site.close_answers().await;
    let html = body(site.get(&page).await).await;
    assert!(
        html.contains(&escape(&t.answer(rsvp::Response::Declined, 1, 1))),
        "{html}"
    );
    assert!(html.contains(&escape(&t.answers_closed)), "{html}");
    assert!(
        !html.contains(r#"name="response""#) && !html.contains(&escape(&t.change_answer)),
        "{html}"
    );
}

#[sqlx::test]
async fn a_new_time_or_place_shows_the_form_until_answered_again(db: PgPool) {
    let site = Site::new(db);
    let (_, link) = site.invite("Kari", 1).await;
    let page = format!("/r/{link}?lang=en");
    let changed = escape(&en().changed_notice);
    site.post(&page, "response=attending").await;

    // The host moves the party: her page asks her to check, with the form below.
    let event = site.event().await;
    let mut details = event.details;
    details.location = "Bygdøy".to_owned();
    crate::db::event::update(&site.db, event.id, &details)
        .await
        .unwrap();
    let html = body(site.get(&page).await).await;
    assert!(html.contains(&changed), "{html}");
    assert!(shows_the_form(&html, &link), "{html}");

    // Answering again says she has: the notice goes, and the line comes back.
    site.post(&page, "response=attending").await;
    let html = body(site.get(&page).await).await;
    assert!(!html.contains(&changed), "{html}");
    assert!(!shows_the_form(&html, &link), "{html}");
}

/// A guest who answered under an earlier privacy notice is told it changed, until they
/// say they've seen it or answer again; one who hasn't answered gets the first visit's.
#[sqlx::test]
async fn a_changed_privacy_notice_is_said_until_seen(db: PgPool) {
    let site = Site::new(db);
    let (kari, link) = site.invite("Kari", 1).await;
    let page = format!("/r/{link}?lang=en");
    let changed = escape(&en().notice_changed);
    let says_so = async || body(site.get(&page).await).await.contains(&changed);
    let saw = async |version: &str| {
        let seen = rsvp::see_notice(&site.db, kari.id, version).await;
        assert!(seen.unwrap());
    };
    let answer = async || {
        let form = "response=attending&party_size=1&name_display=full";
        let response = site.post(&page, form).await;
        assert_eq!(response.status(), StatusCode::SEE_OTHER);
    };
    assert!(!says_so().await);
    answer().await;
    assert!(!says_so().await);

    saw("2026-01-01").await;
    assert!(says_so().await);
    let response = site.post(&format!("/r/{link}/notice?lang=en"), "").await;
    assert_eq!(location(&response), page);
    assert!(!says_so().await);

    saw("2026-01-01").await;
    answer().await;
    assert!(!says_so().await);
}

#[sqlx::test]
async fn bad_links_all_look_the_same(db: PgPool) {
    let site = Site::new(db);
    let (invite, link) = site.invite("Kari", 1).await;
    let (_, other) = site.invite("Ola", 1).await;
    let forged = format!("{}{}", &link[..23], &other[23..]);
    rsvp::revoke_link(&site.db, invite.id).await.unwrap();

    for bad in [link.as_str(), &forged, "garbage", "a.b"] {
        let response = site.get(&format!("/r/{bad}")).await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND, "{bad}");
        let html = body(response).await;
        assert!(html.contains("Denne lenken virker ikke"));
        // A guest who added their address can have their link sent again from there.
        assert!(html.contains(r#"href="/lost?lang=nb""#), "{html}");
    }
    let response = site.post(&format!("/r/{link}"), "response=attending").await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    assert_eq!(
        site.find(&invite).await.unwrap().response,
        rsvp::Response::Pending
    );

    let fresh = site.config.link_key.link(Purpose::Rsvp, invite.id, 1);
    assert_eq!(
        site.get(&format!("/r/{fresh}")).await.status(),
        StatusCode::OK
    );
}

#[sqlx::test]
async fn refused_answers_keep_navigation_and_device_state(db: PgPool) {
    let site = Site::new(db);
    let (invite, link) = site.invite("Kari", 2).await;
    let page = format!("/r/{link}?lang=en");
    let cookie = format!("__Host-innby-{}={link}", invite.id.simple());
    site.close_answers().await;

    for remembered in [false, true] {
        let mut request = form_post(&page, "response=attending", "same-origin");
        if remembered {
            request
                .headers_mut()
                .insert(header::COOKIE, cookie.parse().unwrap());
        }
        let response = site.send(request).await;
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        assert!(!response.headers().contains_key(header::SET_COOKIE));
        let html = body(response).await;
        assert!(html.contains(&escape(&en().answers_closed)), "{html}");
        for path in ["guests", "you"] {
            assert!(
                html.contains(&format!(r#"href="/r/{link}/{path}?lang=en""#)),
                "{html}"
            );
        }
        assert!(html.contains(r#"aria-current="page""#), "{html}");
    }
}

#[sqlx::test]
async fn cross_site_posts_are_rejected(db: PgPool) {
    let site = Site::new(db);
    let (invite, link) = site.invite("Kari", 1).await;
    let response = site
        .send(form_post(
            &format!("/r/{link}/delete"),
            "confirm=yes",
            "cross-site",
        ))
        .await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert!(site.find(&invite).await.is_some());
}

#[sqlx::test]
async fn answers_close_at_the_deadline(db: PgPool) {
    let site = Site::new(db);
    let (invite, link) = site.invite("Kari", 1).await;
    site.close_answers().await;

    let html = body(site.get(&format!("/r/{link}")).await).await;
    assert!(html.contains("Svarfristen har gått ut."));
    assert!(html.contains("Ikke svart ennå"), "{html}");
    assert!(!html.contains(r#"value="attending""#));
    // Nor is there an answer left to keep the link for changing.
    assert!(!html.contains(&escape(&Lang::NB.messages().keep_link)));

    let response = site.post(&format!("/r/{link}"), "response=attending").await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert_eq!(
        site.find(&invite).await.unwrap().response,
        rsvp::Response::Pending
    );
}

#[sqlx::test]
async fn guest_list_shows_names_as_each_guest_chose(db: PgPool) {
    let site = Site::new(db);
    let (_, kari) = site.invite("Kari Nordmann", 1).await;
    let (_, ola) = site.invite("Ola Hansen", 1).await;
    let (_, per) = site.invite("Per Berg", 1).await;
    site.invite("Anne Lie", 1).await;
    let guests = |link: &str| format!("/r/{link}/guests?lang=en");

    // Coming defaults to the full name.
    let html = body(site.get(&format!("/r/{kari}/you?lang=en")).await).await;
    assert!(html.contains(&format!(
        r#"<option value="full" selected>{} (Kari Nordmann)</option>"#,
        en().display_full
    )));
    // The page a link opens has no other guest's name: link previews fetch it.
    let html = body(site.get(&format!("/r/{kari}?lang=en")).await).await;
    assert!(!html.contains("Ola") && !html.contains("Anne"), "{html}");
    assert!(html.contains(&format!(r#"<a href="/r/{kari}/guests?lang=en">"#)));
    assert!(
        body(site.get(&guests(&kari)).await)
            .await
            .contains("<li>Ola H.</li>")
    );
    for (link, answer, display) in [
        (&kari, "attending", "full"),
        (&ola, "attending", "hidden"),
        (&per, "declined", "full"),
    ] {
        let form = format!("response={answer}&name_display={display}");
        site.post(&format!("/r/{link}"), &form).await;
    }

    let response = site.get(&guests(&kari)).await;
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    let html = body(response).await;
    let t = en();
    assert!(html.contains(&format!(
        r#"<li>Kari Nordmann <span class="muted">{}</span></li>"#,
        t.you
    )));
    assert!(html.contains("<li>Anne L.</li>"));
    // Ola is coming but hidden, and Per declined.
    assert!(html.contains(&format!(r#"<li class="muted">{}</li>"#, t.more_guests(1))));
    assert!(!html.contains("Ola H") && !html.contains("Per B"));
    assert!(html.contains(&format!(r#"<a href="/r/{kari}?lang=en">"#)));

    let response = site
        .post(
            &format!("/r/{kari}/listing?lang=en"),
            "name_display=partial",
        )
        .await;
    let back = location(&response).to_owned();
    assert_eq!(back, format!("/r/{kari}/you?lang=en&notice=saved"));
    assert!(
        body(site.get(&back).await)
            .await
            .contains(&escape(&t.saved))
    );
    let html = body(site.get(&guests(&ola)).await).await;
    assert!(html.contains("<li>Kari N.</li>"));
    // The list is only to read: how a name shows is chosen on Update answer.
    assert!(!html.contains(r#"name="name_display""#), "{html}");
    // The form shows the choice made.
    let html = body(site.get(&format!("/r/{ola}/you?lang=en")).await).await;
    assert!(html.contains(r#"<option value="hidden" selected>"#));

    let response = site.get("/r/garbage/guests").await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn guest_list_shows_how_many_come_under_a_name(db: PgPool) {
    let site = Site::new(db);
    let (_, kari) = site.invite("Kari Nordmann", 3).await;
    // Two by name, so two in all rather than one more.
    let (_, ola) = site.invite("Kari & Ola Hansen", 2).await;
    let (_, per) = site.invite("Per Berg", 3).await;
    for (link, party_size) in [(&kari, 3), (&ola, 2), (&per, 1)] {
        let form = format!("response=attending&party_size={party_size}&name_display=full");
        site.post(&format!("/r/{link}"), &form).await;
    }
    site.invite("Anne Lie", 3).await;

    let html = body(site.get(&format!("/r/{kari}/guests?lang=en")).await).await;
    assert!(html.contains(&format!(
        r#"<li>Kari Nordmann <span class="party">· 3 people</span> <span class="muted">{}</span></li>"#,
        en().you
    )));
    assert!(
        html.contains(r#"<li>Kari &#38; Ola Hansen <span class="party">· 2 people</span></li>"#)
    );
    // Coming alone, or not answered yet: no one to count.
    assert!(html.contains("<li>Per Berg</li>"));
    assert!(html.contains("<li>Anne L.</li>"));
    // The totals count hidden guests too.
    site.invite("Liv Moe", 1).await;
    site.post(&format!("/r/{ola}/listing?lang=en"), "name_display=hidden")
        .await;
    let html = body(site.get(&format!("/r/{kari}/guests?lang=en")).await).await;
    let t = en();
    assert!(html.contains(&format!(
        r#"<h3 class="overline">{} · {}</h3>"#,
        t.guest_list_coming,
        t.people_count(6)
    )));
    assert!(html.contains(&format!(
        r#"<h3 class="overline">{} · {}</h3>"#,
        t.guest_list_pending,
        t.invitation_count(2)
    )));
    // The Hansens are hidden now, both of them.
    assert!(html.contains(&format!(r#"<li class="muted">{}</li>"#, t.more_guests(2))));
}

#[sqlx::test]
async fn chinese_pages_and_names(db: PgPool) {
    let site = Site::new(db);
    let (_, link) = site.invite("王小明", 1).await;
    let html = body(site.get(&format!("/r/{link}?lang=zh-hans")).await).await;
    assert!(html.contains(r#"<html lang="zh-Hans" "#));
    assert!(html.contains("王小明，你好！"));
    // Before answering, other guests see only the family name.
    let html = body(site.get(&format!("/r/{link}/you?lang=zh-hans")).await).await;
    assert!(html.contains("你的回复：<strong>尚未回复</strong>"));
    assert!(html.contains(r#"<option value="partial">部分姓名（王**）</option>"#));
    let html = body(site.get(&format!("/r/{link}/guests?lang=zh-hant")).await).await;
    assert!(html.contains("<li>王** <span"));
}

#[sqlx::test]
async fn an_invitation_for_two_has_a_button_for_each(db: PgPool) {
    let site = Site::new(db);
    let (invite, link) = site.invite("Kari", 2).await;
    let page = format!("/r/{link}?lang=en");
    let t = en();

    // One coming, two coming, or none: three buttons and no list.
    let html = body(site.get(&page).await).await;
    assert!(!html.contains(r#"name="party_size""#), "{html}");
    assert!(html.contains(&escape(&t.attend_two)), "{html}");
    site.post(&page, "response=attending_plus_one").await;
    let coming = site.find(&invite).await.unwrap();
    assert_eq!(
        (coming.response, coming.party_size),
        (rsvp::Response::Attending, 2)
    );
    // The button that's theirs says so.
    let html = body(site.get(&format!("/r/{link}/you?lang=en")).await).await;
    assert!(
        html.contains(r#"value="attending_plus_one" aria-pressed="true""#),
        "{html}"
    );
    assert_eq!(html.matches("aria-pressed").count(), 1, "{html}");
    site.post(&page, "response=attending").await;
    assert_eq!(site.find(&invite).await.unwrap().party_size, 1);

    // One more where only one may come is refused.
    let (alone, link) = site.invite("Ola", 1).await;
    let html = body(site.get(&format!("/r/{link}?lang=en")).await).await;
    assert!(!html.contains(&escape(&t.attend_two)), "{html}");
    let response = site
        .post(&format!("/r/{link}?lang=en"), "response=attending_plus_one")
        .await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let alone = site.find(&alone).await.unwrap();
    assert_eq!(alone.response, rsvp::Response::Pending);
}
