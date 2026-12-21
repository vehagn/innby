//! An event's style on its guests' pages, and nowhere else.

use axum::http::StatusCode;
use sqlx::PgPool;

use super::*;
use crate::{
    db::group,
    link::Purpose,
    paths,
    style::{Look, Style},
    web::testing::{Site, body},
};

async fn style(site: &Site, look: Look, css: &str) -> Uuid {
    let event = site.event().await.id;
    let css = css.to_owned();
    db::style::save(&site.db, event, &Style { look, css })
        .await
        .unwrap();
    event
}

/// The address of the event's own CSS, as the page links it after Innby's.
fn linked(html: &str) -> Option<&str> {
    let (_, after) = html.split_once(paths::STYLESHEET)?;
    let (_, link) = after.split_once(r#"<link rel="stylesheet" href=""#)?;
    link.split('"').next()
}

#[sqlx::test]
async fn every_page_of_the_event_has_its_style(db: PgPool) {
    let site = Site::new(db);
    let (_, link) = site.invite("Kari", 2).await;
    let event = site.event().await.id;
    let group = group::create(&site.db, event, "Klatreklubben", 2)
        .await
        .unwrap();
    let join = site
        .config
        .link_key
        .link(Purpose::Group, group.id, group.link_nonce);
    let pages = [
        format!("/r/{link}"),
        format!("/r/{link}/guests"),
        format!("/r/{link}/you"),
        format!("/join/{join}"),
    ];

    for page in &pages {
        let html = body(site.get(page).await).await;
        assert!(html.contains(r#"data-look="innby""#), "{page}: {html}");
        assert_eq!(linked(&html), None, "{page}");
    }
    let html = body(site.get(&pages[0]).await).await;
    assert!(html.contains("🥂"), "{html}");

    style(&site, Look::Christmas, ".title { color: red }").await;
    for page in &pages {
        let html = body(site.get(page).await).await;
        assert!(html.contains(r#"data-look="christmas""#), "{page}: {html}");
        let css = linked(&html).unwrap_or_else(|| panic!("{page}: {html}"));
        assert!(css.starts_with(&format!("/styles/{event}?v=")), "{css}");
        assert_eq!(body(site.get(css).await).await, ".title { color: red }");
    }
    let html = body(site.get(&pages[0]).await).await;
    assert!(html.contains("🎄") && !html.contains("🥂"), "{html}");

    // Innby's own pages, and those of a link that's no good, belong to no event.
    for page in ["/", "/privacy", "/r/nonsense"] {
        let html = body(site.get(page).await).await;
        assert!(html.contains(r#"data-look="innby""#), "{page}: {html}");
        assert_eq!(linked(&html), None, "{page}");
    }
}

#[sqlx::test]
async fn serves_the_events_own_css_for_browsers_to_keep(db: PgPool) {
    let site = Site::new(db);
    let event = style(&site, Look::Innby, "a { color: red }").await;
    let (_, link) = site.invite("Kari", 2).await;
    let html = body(site.get(&format!("/r/{link}")).await).await;
    let first = linked(&html).unwrap().to_owned();

    let response = site.get(&first).await;
    assert_eq!(response.status(), StatusCode::OK);
    let headers = response.headers();
    assert_eq!(headers[header::CONTENT_TYPE], "text/css; charset=utf-8");
    assert_eq!(headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    assert_eq!(
        headers[header::CACHE_CONTROL],
        "private, max-age=31536000, immutable"
    );

    // Changed since the page was made: the browser gets the new CSS, but doesn't keep it
    // as what the old address has.
    style(&site, Look::Innby, "a { color: blue }").await;
    let response = site.get(&first).await;
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    assert_eq!(body(response).await, "a { color: blue }");
    let html = body(site.get(&format!("/r/{link}")).await).await;
    assert_ne!(linked(&html), Some(first.as_str()));

    // None, whether the event has no CSS or there's no such event.
    style(&site, Look::Neon, "").await;
    for event in [event, Uuid::nil()] {
        let path = paths::path(paths::EVENT_STYLESHEET, event);
        assert_eq!(site.get(&path).await.status(), StatusCode::NOT_FOUND);
    }
}

/// CSS that got past the check, by a mistake in it or straight into the database, still
/// can't load anything: the browser is told so with every page it's on.
#[sqlx::test]
async fn the_page_lets_no_css_load_anything_from_elsewhere(db: PgPool) {
    let site = Site::new(db);
    style(
        &site,
        Look::Innby,
        "a { background: url(https://evil.example) }",
    )
    .await;
    let (_, link) = site.invite("Kari", 2).await;
    let response = site.get(&format!("/r/{link}")).await;
    let policy = response.headers()[header::CONTENT_SECURITY_POLICY]
        .to_str()
        .unwrap();
    let policy: Vec<&str> = policy.split(';').map(str::trim).collect();
    for rule in ["default-src 'none'", "style-src 'self'", "img-src 'self'"] {
        assert!(policy.contains(&rule), "{policy:?}");
    }
    // Fonts, and all else CSS can load, fall under the first.
    assert!(!policy.iter().any(|rule| rule.starts_with("font-src")));
}
