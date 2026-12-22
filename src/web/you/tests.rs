use axum::http::{StatusCode, header};
use sqlx::PgPool;

use crate::{
    db::rsvp,
    i18n::Lang,
    web::testing::{Site, body, en, escape, location},
};

#[sqlx::test]
async fn an_invited_guest_keeps_the_name_the_host_gave(db: PgPool) {
    let site = Site::new(db);
    let (invite, link) = site.invite("Kari", 1).await;
    let html = body(site.get(&format!("/r/{link}/you?lang=en")).await).await;
    assert!(!html.contains(&escape(&en().change_name)), "{html}");
    let response = site
        .post(&format!("/r/{link}/name"), "name=Kari+Nordmann")
        .await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert_eq!(site.find(&invite).await.unwrap().name, "Kari");
}

#[sqlx::test]
async fn a_guest_who_signed_up_can_rename(db: PgPool) {
    let site = Site::new(db);
    let (invite, link) = site.sign_up("Kari").await;

    let response = site
        .post(&format!("/r/{link}/name"), "name=++Kari++Nordmann+")
        .await;
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    assert_eq!(site.find(&invite).await.unwrap().name, "Kari Nordmann");

    let response = site.post(&format!("/r/{link}/name"), "name=+++").await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(site.find(&invite).await.unwrap().name, "Kari Nordmann");
}

#[sqlx::test]
async fn a_guest_changes_their_name_once_an_hour(db: PgPool) {
    let site = Site::new(db);
    let (invite, link) = site.sign_up("Kari").await;
    let (other, other_link) = site.sign_up("Ola").await;
    let site = &site;
    let rename = |link: &str, name: &str| {
        let (link, form) = (format!("/r/{link}/name?lang=en"), format!("name={name}"));
        async move { site.post(&link, &form).await }
    };

    let html = body(site.get(&format!("/r/{link}/you?lang=en")).await).await;
    assert!(html.contains(&escape(&en().name_once_an_hour)), "{html}");
    let response = rename(&link, "Kari+Nordmann").await;
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    // The same name again changes nothing, so it's no change.
    let response = rename(&link, "Kari+Nordmann").await;
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    // Another within the hour is refused, and the name stays.
    let response = rename(&link, "Kari+Hansen").await;
    assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    let html = body(response).await;
    assert!(html.contains(&escape(&en().name_error_busy)), "{html}");
    assert_eq!(site.find(&invite).await.unwrap().name, "Kari Nordmann");

    // Each guest has an hour of their own.
    let response = rename(&other_link, "Ola+Hansen").await;
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    assert_eq!(site.find(&other).await.unwrap().name, "Ola Hansen");
}

#[sqlx::test]
async fn guest_can_export_their_data(db: PgPool) {
    let site = Site::new(db);
    let (invite, link) = site.invite("Kari", 1).await;

    let response = site.get(&format!("/r/{link}/export")).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    assert!(
        response.headers()[header::CONTENT_DISPOSITION]
            .to_str()
            .unwrap()
            .starts_with("attachment")
    );
    let json: serde_json::Value = serde_json::from_str(&body(response).await).unwrap();
    assert_eq!(json["id"], invite.id.to_string());
    assert_eq!(json["name"], "Kari");
    assert_eq!(json["response"], "pending");
    assert_eq!(json["email"], serde_json::Value::Null);
    assert_eq!(json["name_display"], serde_json::Value::Null);
}

/// What the hosts write about a guest is for each other: it's on none of the guest's
/// pages, and in none of the files they can download.
#[sqlx::test]
async fn the_hosts_note_never_reaches_the_guest(db: PgPool) {
    let site = Site::new(db);
    let (invite, link) = site.invite("Kari", 1).await;
    rsvp::respond(
        &site.db,
        invite.id,
        rsvp::Response::Attending,
        Lang::EN,
        crate::web::PRIVACY_VERSION,
    )
    .await
    .unwrap();
    let note = "Zebra-by-the-door";
    assert!(rsvp::set_note(&site.db, invite.id, note).await.unwrap());
    for page in [
        "",
        "/you",
        "/guests",
        "/export",
        "/event.ics",
        "/event.ics?link=yes",
    ] {
        let response = site.get(&format!("/r/{link}{page}")).await;
        assert_eq!(response.status(), StatusCode::OK, "{page}");
        let shown = body(response).await;
        assert!(
            !shown.contains(note) && !shown.contains("host_note"),
            "{page}: {shown}"
        );
    }
    // The page that offers the download says so.
    let html = body(site.get(&format!("/r/{link}/you?lang=en")).await).await;
    assert!(
        html.contains("except any note the hosts have made"),
        "{html}"
    );
}

#[sqlx::test]
async fn guest_can_delete_everything(db: PgPool) {
    let site = Site::new(db);
    let (invite, link) = site.invite("Kari", 1).await;

    let response = site.post(&format!("/r/{link}/delete"), "").await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert!(site.find(&invite).await.is_some());

    let response = site
        .post(&format!("/r/{link}/delete?lang=en"), "confirm=yes")
        .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert!(body(response).await.contains(&escape(&en().deleted_title)));
    assert!(site.find(&invite).await.is_none());
    assert_eq!(
        site.get(&format!("/r/{link}")).await.status(),
        StatusCode::NOT_FOUND
    );
}

#[sqlx::test]
async fn a_guest_changes_their_whole_answer_here(db: PgPool) {
    let site = Site::new(db);
    let (invite, link) = site.invite("Kari & Ola", 3).await;
    let event = site.event().await;
    let mut details = event.details;
    details.question.set(Lang::NB, "Hva tar du med?");
    details.choices.set(Lang::NB, "Salat\nDessert");
    details.open_questions.set(Lang::NB, "Hvem kjører?");
    crate::db::event::update(&site.db, event.id, &details)
        .await
        .unwrap();
    let page = format!("/r/{link}/you?lang=en");
    let html = body(site.get(&page).await).await;
    assert!(html.contains(r#"id="answer""#), "{html}");
    assert!(html.contains(&escape(&en().details_heading)), "{html}");
    assert!(
        html.contains(r#"<option value="2">2 people</option>"#),
        "{html}"
    );
    assert!(html.contains("Hva tar du med?"), "{html}");
    assert!(html.contains(r#"name="answer_0""#), "{html}");
    // The same form as the Event tab's, saying where it is.
    assert!(html.contains(&format!(r#"action="/r/{link}?lang=en""#)));
    assert!(html.contains(r#"<input type="hidden" name="on" value="you">"#));
    // Nothing to take back yet.
    assert!(!html.contains("/withdraw?"), "{html}");

    let form = "on=you&response=attending&party_size=2&name_display=partial&choice=1\
        &answer_0=Vi+kj%C3%B8rer";
    let response = site.post(&format!("/r/{link}?lang=en"), form).await;
    assert_eq!(
        location(&response),
        format!("/r/{link}?lang=en&notice=saved")
    );
    let saved = site.find(&invite).await.unwrap();
    assert_eq!(saved.response, rsvp::Response::Attending);
    assert_eq!(saved.party_size, 2);
    assert_eq!(saved.name_display, Some(rsvp::NameDisplay::Partial));
    assert_eq!(saved.choice, Some(1));
    assert_eq!(saved.answers, ["Vi kjører"]);
    let html = body(site.get(&page).await).await;
    assert!(html.contains("Vi kjører</textarea>"), "{html}");
    assert!(html.contains(&escape(&en().answer(rsvp::Response::Attending, 2, 3))));
}

#[sqlx::test]
async fn a_guest_takes_their_answer_back(db: PgPool) {
    let site = Site::new(db);
    let (invite, link) = site.invite("Kari", 2).await;
    let event = site.event().await;
    let mut details = event.details;
    details.open_questions.set(Lang::NB, "Hvem kjører?");
    crate::db::event::update(&site.db, event.id, &details)
        .await
        .unwrap();
    let form = "response=attending&party_size=2&name_display=hidden&answer_0=Vi";
    site.post(&format!("/r/{link}"), form).await;
    let html = body(site.get(&format!("/r/{link}/you?lang=en")).await).await;
    assert!(html.contains(&format!(r#"action="/r/{link}/withdraw?lang=en""#)));

    let response = site.post(&format!("/r/{link}/withdraw?lang=en"), "").await;
    let back = location(&response).to_owned();
    assert_eq!(back, format!("/r/{link}?lang=en&notice=withdrawn"));
    let taken = site.find(&invite).await.unwrap();
    assert_eq!(taken.response, rsvp::Response::Pending);
    assert!(taken.responded_at.is_none());
    // What was said with it goes too; how the name shows stays.
    assert_eq!((taken.party_size, taken.choice), (1, None));
    assert!(taken.answers.is_empty());
    assert_eq!(taken.name_display, Some(rsvp::NameDisplay::Hidden));
    // The Event tab says so, and asks again.
    let html = body(site.get(&back).await).await;
    assert!(html.contains(&escape(&en().withdrawn_notice)), "{html}");
    assert!(html.contains(r#"name="response""#), "{html}");

    // Not once answers have closed.
    site.post(&format!("/r/{link}"), "response=declined").await;
    site.close_answers().await;
    let response = site.post(&format!("/r/{link}/withdraw?lang=en"), "").await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    let kept = site.find(&invite).await.unwrap();
    assert_eq!(kept.response, rsvp::Response::Declined);
}

#[sqlx::test]
async fn the_full_name_left_as_preselected_is_no_choice_for_one_who_cannot_come(db: PgPool) {
    let site = Site::new(db);
    let (invite, link) = site.invite("Kari Nordmann", 1).await;
    let page = format!("/r/{link}?lang=en");
    // Can't come, with the full name left as the form preselects it: no choice made.
    site.post(&page, "response=declined&name_display=full")
        .await;
    let saved = site.find(&invite).await.unwrap();
    assert_eq!(saved.name_display, None);
    // Coming, it's hers, as coming shows it anyway.
    site.post(&page, "response=attending&name_display=full")
        .await;
    let saved = site.find(&invite).await.unwrap();
    assert_eq!(saved.name_display, Some(rsvp::NameDisplay::Full));
}

#[sqlx::test]
async fn refused_answers_are_shown_again_to_fix(db: PgPool) {
    let site = Site::new(db);
    let (invite, link) = site.invite("Kari", 2).await;
    let event = site.event().await;
    let mut details = event.details;
    details.question.set(Lang::NB, "Hva tar du med?");
    details.choices.set(Lang::NB, "Salat\nDessert");
    details.open_questions.set(Lang::NB, "Hvem kjører?");
    crate::db::event::update(&site.db, event.id, &details)
        .await
        .unwrap();
    let post = format!("/r/{link}?lang=en");
    let long = "x".repeat(crate::web::views::MAX_ANSWER + 1);
    for (form, message) in [
        (
            "party_size=3&answer_0=Kept".to_owned(),
            &en().invalid_party_size,
        ),
        (
            "party_size=0&answer_0=Kept".to_owned(),
            &en().invalid_party_size,
        ),
        (
            "party_size=1&choice=2&answer_0=Kept".to_owned(),
            &en().invalid_choice,
        ),
        (
            "party_size=1&choice=salad&answer_0=Kept".to_owned(),
            &en().invalid_choice,
        ),
        (
            format!("party_size=1&answer_0=Kept{long}"),
            &en().invalid_answer,
        ),
    ] {
        // On either tab, shown again there, with what was typed.
        for (on, current) in [("", "Event"), ("&on=you", "Update answer")] {
            let sent = format!("response=attending&{form}{on}");
            let response = site.post(&post, &sent).await;
            assert_eq!(
                response.status(),
                StatusCode::UNPROCESSABLE_ENTITY,
                "{sent}"
            );
            let html = body(response).await;
            assert!(html.contains(&escape(message)), "{sent}: {html}");
            let tab = r#"aria-current="page">"#;
            let at = html.find(tab).expect("a current tab") + tab.len();
            assert!(html[at..].contains(current), "{sent}: {html}");
            assert!(html.contains("Kept"), "{sent}: {html}");
            assert!(html.contains(r#"name="response""#), "{sent}: {html}");
        }
    }
    let unchanged = site.find(&invite).await.unwrap();
    assert_eq!(unchanged.response, rsvp::Response::Pending);
    assert_eq!((unchanged.party_size, unchanged.choice), (1, None));
    assert!(unchanged.answers.is_empty());

    // After the deadline, nothing changes.
    site.close_answers().await;
    let html = body(site.get(&format!("/r/{link}/you?lang=en")).await).await;
    assert!(html.contains(&escape(&en().answers_closed)), "{html}");
    assert!(!html.contains(r#"name="party_size""#), "{html}");
    let response = site
        .post(&post, "response=attending&party_size=2&on=you")
        .await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert_eq!(site.find(&invite).await.unwrap().party_size, 1);
}

#[sqlx::test]
async fn how_the_name_shows_may_change_after_answers_close(db: PgPool) {
    let site = Site::new(db);
    let (kari, kari_link) = site.invite("Kari Nordmann", 1).await;
    let (_, per_link) = site.invite("Per Berg", 1).await;
    site.post(&format!("/r/{per_link}"), "response=declined")
        .await;
    site.close_answers().await;

    // Starting as the list shows a guest who never answered, so saving it unchanged
    // doesn't put the full name there.
    let page = format!("/r/{kari_link}/you?lang=en");
    let html = body(site.get(&page).await).await;
    let listing = format!("/r/{kari_link}/listing?lang=en");
    assert!(html.contains(&format!(r#"action="{listing}""#)), "{html}");
    assert!(
        html.contains(r#"<option value="partial" selected>"#),
        "{html}"
    );
    assert!(!html.contains(r#"name="response""#), "{html}");
    let response = site.post(&listing, "name_display=hidden").await;
    assert_eq!(location(&response), format!("{page}&notice=saved"));
    let hidden = site.find(&kari).await.unwrap();
    assert_eq!(hidden.name_display, Some(rsvp::NameDisplay::Hidden));

    // One who isn't coming isn't on the list, so has nothing to choose.
    let html = body(site.get(&format!("/r/{per_link}/you?lang=en")).await).await;
    assert!(!html.contains(r#"name="name_display""#), "{html}");
}
