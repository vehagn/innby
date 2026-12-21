//! The Style tab: picking a look, writing CSS, and looking at the page.

use sqlx::PgPool;

use super::*;
use crate::{
    admin::testing::Admin,
    testing::{body, escape, location},
};

fn form(look: &str, css: &str) -> String {
    let encode = |text: &str| -> String {
        text.bytes()
            .map(|byte| match byte.is_ascii_alphanumeric() {
                true => char::from(byte).to_string(),
                false => format!("%{byte:02X}"),
            })
            .collect()
    };
    format!("look={}&title_emoji=yes&css={}", encode(look), encode(css))
}

#[sqlx::test]
async fn picks_a_look_and_writes_css(db: PgPool) {
    let admin = Admin::new(db);
    let page = format!("{}/style", admin.event().await);
    let html = body(admin.get(&page).await).await;
    for look in Look::ALL {
        let tile = format!(r#"data-look="{0}""#, look.code());
        assert!(html.contains(&tile), "{html}");
    }
    assert!(html.contains(r#"value="innby" checked"#), "{html}");
    assert!(html.contains("<details>\n"), "folded: {html}");

    let css = ".title > span {\r\n  color: red;\r\n}\r\n</textarea><script>";
    let response = admin.post(&page, &form("neon", css)).await;
    assert_eq!(location(&response), format!("{page}?saved"));
    let html = body(admin.get(&format!("{page}?saved")).await).await;
    assert!(html.contains("Style saved."), "{html}");
    assert!(html.contains(r#"value="neon" checked"#), "{html}");
    assert!(html.contains("<details open>"), "{html}");
    let kept = css.replace("\r\n", "\n");
    assert!(html.contains(&escape(&kept)), "{html}");
    // The page a host works on keeps Innby's own look, whatever the event's.
    assert!(!html.contains("event.css"), "{html}");
    let root = html.split_once("<html").unwrap().1.split('>').next();
    assert!(!root.unwrap().contains("neon"), "{html}");

    // No CSS again, and a look there isn't.
    let response = admin.post(&page, &form("summer", "")).await;
    assert_eq!(location(&response), format!("{page}?saved"));
    let response = admin.post(&page, &form("midsummer", "")).await;
    assert!(response.status().is_client_error());
    let style = db::style::find(&admin.db, admin.event_id().await).await;
    let summer = Style {
        look: Look::Summer,
        ..Style::default()
    };
    assert_eq!(style.unwrap(), summer);
}

#[sqlx::test]
async fn takes_the_emoji_off_the_title(db: PgPool) {
    let admin = Admin::new(db);
    let page = format!("{}/style", admin.event().await);
    let ticked = r#"name="title_emoji" value="yes" checked"#;
    let html = body(admin.get(&page).await).await;
    assert!(html.contains(ticked), "{html}");
    let preview = format!("{page}/preview");
    let html = body(admin.get(&preview).await).await;
    assert!(html.contains("title-emoji"), "{html}");

    // A box that isn't ticked sends nothing.
    let without = form("neon", "").replace("&title_emoji=yes", "");
    let response = admin.post(&page, &without).await;
    assert_eq!(location(&response), format!("{page}?saved"));
    let html = body(admin.get(&page).await).await;
    assert!(!html.contains(ticked), "{html}");
    let html = body(admin.get(&preview).await).await;
    assert!(!html.contains("title-emoji"), "{html}");
}

#[sqlx::test]
async fn draws_the_title_as_ascii_art(db: PgPool) {
    let admin = Admin::new(db);
    let page = format!("{}/style", admin.event().await);
    let ticked = r#"name="ascii_title" value="yes" aria-describedby="ascii-hint" checked"#;
    // The title is there to look at before the box is ticked.
    let html = body(admin.get(&page).await).await;
    assert!(html.contains(r#"<div class="title-art"><svg "#), "{html}");
    assert!(!html.contains(ticked), "{html}");

    let with_art = |css| format!("{}&ascii_title=yes", form("neon", css));
    let response = admin.post(&page, &with_art("")).await;
    assert_eq!(location(&response), format!("{page}?saved"));
    let html = body(admin.get(&page).await).await;
    assert!(html.contains(ticked), "{html}");
    let html = body(admin.get(&format!("{page}/preview")).await).await;
    assert!(html.contains(r#"<h1 class="title-art">"#), "{html}");

    // Kept while there's something to mend.
    let response = admin.post(&page, &with_art("a {")).await;
    assert!(body(response).await.contains(ticked));

    // A title there's no drawing of, said rather than left to wonder about.
    sqlx::query("update event set title = jsonb_build_object(lang, 'Новый год')")
        .execute(&admin.db)
        .await
        .unwrap();
    let html = body(admin.get(&page).await).await;
    assert!(!html.contains("title-art"), "{html}");
    assert!(html.contains(&escape("title can't be drawn")), "{html}");
}

#[sqlx::test]
async fn says_what_is_wrong_with_the_css(db: PgPool) {
    let admin = Admin::new(db);
    let page = format!("{}/style", admin.event().await);
    for (css, error) in [
        (
            "a {}\nb { background: URL(//evil.example) }",
            "Line 2 of the CSS uses url()",
        ),
        (
            "@import 'https://evil.example';",
            "uses @import, which an event can't have. It can have @media, @supports, @container, @keyframes.",
        ),
        ("a { b\\c: d }", "Line 1 of the CSS has a backslash"),
        ("\n\na {}\n\nb {", "Line 3 of the CSS opens with {"),
        ("a {}}", "Line 1 of the CSS closes with }"),
        ("a {}\u{7}", "Line 1 of the CSS has a character"),
        (&"a".repeat(MAX_CHARS + 1), "up to 20000 characters"),
    ] {
        let response = admin.post(&page, &form("neon", css)).await;
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let html = body(response).await;
        assert!(html.contains(&escape(error)), "{error}: {html}");
        // As it was sent, to mend rather than write again, its first line first.
        assert!(html.contains(r#"value="neon" checked"#), "{html}");
        let field = format!(">{}</textarea>", escape(css.trim()));
        assert!(html.contains(&field), "{html}");
    }
    let style = db::style::find(&admin.db, admin.event_id().await).await;
    assert_eq!(style.unwrap(), Style::default());
}

#[sqlx::test]
async fn shows_the_event_in_its_style_with_a_guest_made_up(db: PgPool) {
    let admin = Admin::new(db);
    let e = admin.event().await;
    let page = format!("{e}/style");
    let css = format!("{page}/event.css");
    assert_eq!(admin.get(&css).await.status(), StatusCode::NOT_FOUND);
    let html = body(admin.get(&format!("{page}/preview")).await).await;
    assert!(!html.contains(&css), "{html}");

    admin
        .post(&page, &form("garden", ".title { color: red }"))
        .await;
    let html = body(admin.get(&format!("{page}/preview")).await).await;
    assert!(html.contains(r#"data-look="garden""#), "{html}");
    assert!(html.contains(&format!(r#"href="{css}""#)), "{html}");
    assert!(html.contains("🌿"), "{html}");
    assert!(html.contains(&format!(r#"href="{page}""#)), "{html}");
    assert!(html.contains("<main inert>"), "{html}");
    assert!(html.contains("Kari Nordmann"), "{html}");
    assert!(admin.guests().await.is_empty());

    let response = admin.get(&css).await;
    assert_eq!(
        response.headers()[header::CONTENT_TYPE],
        "text/css; charset=utf-8"
    );
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    assert_eq!(body(response).await, ".title { color: red }");
}
