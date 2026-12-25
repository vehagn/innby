use axum::http::{StatusCode, header};
use sqlx::PgPool;

use crate::{
    db::rsvp,
    i18n::Lang,
    web::testing::{Site, body, en, escape},
};

#[sqlx::test]
async fn a_guest_who_may_come_can_add_the_event_to_their_calendar(db: PgPool) {
    let site = Site::new(db);
    let (invite, link) = site.invite("Kari Nordmann", 2).await;
    let t = en();
    let page = format!("/r/{link}?lang=en");
    let calendar = format!("/r/{link}/event.ics?lang=en");

    // Before they answer, beside the time, and with the link below the answer's form,
    // where they're told who could use it.
    let html = body(site.get(&page).await).await;
    assert!(html.contains(&format!(r#"href="{calendar}""#)), "{html}");
    let with_link = format!("{calendar}&link=yes");
    assert!(html.contains(&escape(&with_link)), "{html}");
    assert!(html.contains(&escape(&t.calendar_keep_link)), "{html}");

    // Not once they've said they can't come.
    rsvp::respond(
        &site.db,
        invite.id,
        rsvp::Response::Declined,
        Lang::EN,
        crate::web::PRIVACY_VERSION,
    )
    .await
    .unwrap();
    let html = body(site.get(&page).await).await;
    assert!(!html.contains(&escape(&t.add_to_calendar)), "{html}");
    let you = body(site.get(&format!("/r/{link}/you?lang=en")).await).await;
    assert!(!you.contains(&escape(&with_link)), "{you}");

    rsvp::respond(
        &site.db,
        invite.id,
        rsvp::Response::Attending,
        Lang::EN,
        crate::web::PRIVACY_VERSION,
    )
    .await
    .unwrap();
    let html = body(site.get(&page).await).await;
    assert!(html.contains(&escape(&t.add_to_calendar)), "{html}");
    assert!(html.contains(&format!(r#"href="{calendar}""#)), "{html}");

    let response = site.get(&calendar).await;
    assert_eq!(response.status(), StatusCode::OK);
    let headers = response.headers().clone();
    assert_eq!(
        headers[header::CONTENT_TYPE],
        "text/calendar; charset=utf-8"
    );
    assert_eq!(headers[header::CACHE_CONTROL], "no-store");
    let file = body(response).await;
    assert!(file.contains("\r\nSUMMARY:Christmas party\r\n"), "{file}");
    // Nothing of the guest's.
    assert!(!file.contains("Kari") && !file.contains(&link), "{file}");

    // Unless they ask for the way back to their page, as Update answer offers it.
    let you = body(site.get(&format!("/r/{link}/you?lang=en")).await).await;
    assert!(you.contains(&escape(&with_link)), "{you}");
    let file = body(site.get(&with_link).await).await;
    let unfolded = file.replace("\r\n ", "");
    assert!(
        unfolded.contains(&format!("/r/{link}?lang=en\r\nURL:")),
        "{unfolded}"
    );
    assert!(!file.contains("Kari"), "{file}");

    // A link that doesn't work gets nothing.
    let response = site.get("/r/wrong-code/event.ics").await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}
