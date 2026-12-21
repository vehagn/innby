//! An event's style on its guests' pages, and nowhere else.

use axum::http::StatusCode;
use sqlx::PgPool;

use super::*;
use crate::{
    db::group,
    link::Purpose,
    paths,
    style::{Look, Style, ascii::Lettering},
    theme::Theme,
    web::testing::{Site, body},
};

async fn style(site: &Site, look: Look, css: &str) -> Uuid {
    let style = Style {
        look,
        css: css.to_owned(),
        ..Style::default()
    };
    let event = site.event().await.id;
    db::style::save(&site.db, event, &style).await.unwrap();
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

/// Whether a page is light, dark or as the device is, which its switch has to agree with.
fn theme(html: &str) -> &str {
    let (_, theme) = html.split_once(r#" data-theme=""#).unwrap();
    let (theme, _) = theme.split_once('"').unwrap();
    let (_, switch) = html.split_once(r#"<nav class="theme-switch""#).unwrap();
    let (switch, _) = switch.split_once("</nav>").unwrap();
    let marked: Vec<&str> = switch
        .split("<a ")
        .filter(|link| link.contains("aria-current"))
        .collect();
    assert_eq!(marked.len(), 1, "{switch}");
    assert!(marked[0].contains(&format!("theme={theme}\"")), "{switch}");
    theme
}

#[sqlx::test]
async fn an_events_pages_start_light_or_dark_until_the_guest_picks(db: PgPool) {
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
    for (look, color_scheme, starts) in [
        (Look::Innby, None, "auto"),
        (Look::Garden, Some(Theme::Dark), "dark"),
        // The evening of the party or the day, as the guest's device is.
        (Look::Housewarming, None, "auto"),
        (Look::Party, None, "dark"),
        (Look::Party, Some(Theme::Light), "light"),
        (Look::Party, Some(Theme::Auto), "auto"),
    ] {
        let style = Style {
            look,
            color_scheme,
            ..Style::default()
        };
        db::style::save(&site.db, event, &style).await.unwrap();
        for page in [format!("/r/{link}"), format!("/join/{join}")] {
            let html = body(site.get(&page).await).await;
            assert_eq!(theme(&html), starts, "{look:?} {color_scheme:?}: {page}");
            // Links leave out what nobody picked, so the event's can still change.
            let privacy = html.split_once(r#"href="/privacy?"#).unwrap().1;
            assert!(!privacy.split('"').next().unwrap().contains("theme"));

            for picked in Theme::ALL {
                let picked = picked.code();
                let html = body(site.get(&format!("{page}?theme={picked}")).await).await;
                assert_eq!(theme(&html), picked, "{look:?} {color_scheme:?}: {page}");
                let privacy = html.split_once(r#"href="/privacy?"#).unwrap().1;
                let query = privacy.split('"').next().unwrap();
                assert!(query.ends_with(&format!(";theme={picked}")), "{query}");
            }
        }
    }
}

#[sqlx::test]
async fn an_events_look_has_its_pictures(db: PgPool) {
    let site = Site::new(db);
    let (_, link) = site.invite("Kari", 2).await;
    let party = ["jellyfish", "galaxy", "balloons"].as_slice();
    let housewarming = ["flats", "lamp", "boxes", "lights"].as_slice();
    let others = ["standing", "overhead", "beneath"].as_slice();
    for look in Look::ALL {
        style(&site, look, "").await;
        let html = body(site.get(&format!("/r/{link}")).await).await;
        // Nobody who has the page read out to them hears of it.
        let scenery = r#"<div class="scenery" aria-hidden="true">"#;
        assert!(html.contains(scenery), "{}: {html}", look.code());
        let its_own = match look {
            Look::Party => party,
            Look::Housewarming => housewarming,
            _ => others,
        };
        for picture in [party, housewarming, others].concat() {
            assert_eq!(
                html.contains(&format!(r#"class="{picture}""#)),
                its_own.contains(&picture),
                "{}: {picture}",
                look.code()
            );
        }
        // Party's go in a narrow window, and the others' stand below the page.
        let below = html.contains(r#"<body class="pictured">"#);
        assert_eq!(below, look != Look::Party, "{}", look.code());
    }
    // The pages that are no event's look like Innby, without the pictures of its look.
    for page in ["/", "/privacy"] {
        let html = body(site.get(page).await).await;
        assert!(html.contains(r#"data-look="innby""#), "{page}: {html}");
        assert!(
            !html.contains("scenery") && html.contains("<body>"),
            "{page}"
        );
    }
}

#[sqlx::test]
async fn a_look_can_do_without_its_pictures(db: PgPool) {
    let site = Site::new(db);
    let (_, link) = site.invite("Kari", 2).await;
    let event = site.event().await.id;
    for look in Look::ALL {
        let style = Style {
            look,
            ascii_art: false,
            ..Style::default()
        };
        db::style::save(&site.db, event, &style).await.unwrap();
        let html = body(site.get(&format!("/r/{link}")).await).await;
        assert!(html.contains(&format!(r#"data-look="{}""#, look.code())));
        for part in ["scenery", "lights", "pictured"] {
            assert!(!html.contains(part), "{}: {html}", look.code());
        }
    }
}

#[sqlx::test]
async fn an_events_title_can_be_ascii_art(db: PgPool) {
    let site = Site::new(db);
    let (_, link) = site.invite("Kari", 2).await;
    let page = format!("/r/{link}");
    let title = "Julebord";
    let html = body(site.get(&page).await).await;
    assert!(html.contains("title-emoji") && !html.contains("title-art"));

    let event = site.event().await.id;
    for lettering in Lettering::all() {
        let style = Style {
            ascii_title: Some(lettering),
            title_emoji: false,
            ..Style::default()
        };
        db::style::save(&site.db, event, &style).await.unwrap();
        let html = body(site.get(&page).await).await;
        // In words too, for a screen reader, and as it is in the browser's tab.
        let art = lettering.draw(title).unwrap();
        let heading = format!(
            r#"<h1 class="title-art"><span class="visually-hidden">{title}</span>{art}</h1>"#
        );
        assert!(html.contains(&heading), "{html}");
        assert!(html.contains(&format!("<title>{title}</title>")), "{html}");
    }

    // One there's no drawing of stays as it is.
    sqlx::query("update event set title = jsonb_build_object(lang, '圣诞晚会')")
        .execute(&site.db)
        .await
        .unwrap();
    let html = body(site.get(&page).await).await;
    assert!(html.contains("<span>圣诞晚会</span>"), "{html}");
    assert!(!html.contains("title-art"), "{html}");
}

#[sqlx::test]
async fn the_emoji_beside_the_title_are_a_choice_of_their_own(db: PgPool) {
    let site = Site::new(db);
    let (_, link) = site.invite("Kari", 2).await;
    let event = site.event().await.id;
    for ascii_title in [None, Some(Lettering::Pearls)] {
        for title_emoji in [false, true] {
            let style = Style {
                title_emoji,
                ascii_title,
                ..Style::default()
            };
            db::style::save(&site.db, event, &style).await.unwrap();
            let html = body(site.get(&format!("/r/{link}")).await).await;
            let drawn = html.contains("title-art");
            assert_eq!(drawn, ascii_title.is_some(), "{html}");
            let (_, title) = html.split_once("<h1").unwrap();
            let (title, _) = title.split_once("</h1>").unwrap();
            let emoji = title.matches("title-emoji").count();
            assert_eq!(emoji, if title_emoji { 2 } else { 0 }, "{title}");
        }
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
