//! The Style tab: picking a look, writing CSS, and looking at the page.

use sqlx::PgPool;

use super::*;
use crate::{
    admin::testing::Admin,
    i18n::Lang,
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
    format!(
        "look={}&ascii_art=yes&title_emoji=yes&css={}",
        encode(look),
        encode(css)
    )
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
async fn sets_light_or_dark_for_guests_to_start_with(db: PgPool) {
    let admin = Admin::new(db);
    let page = format!("{}/style", admin.event().await);
    let html = body(admin.get(&page).await).await;
    // What suits the look, the first choice, until the host says.
    assert!(!html.contains(" selected>"), "{html}");
    // The looks made for the dark are drawn in it, whatever the page is in.
    for look in ["party", "twilight-imperium"] {
        let tile = format!(r#"data-look="{look}" data-theme="dark""#);
        assert!(html.contains(&tile), "{html}");
    }
    assert_eq!(html.matches(r#"data-theme="dark""#).count(), 2, "{html}");

    let id = admin.event_id().await;
    for (sent, kept, starts) in [
        ("", None, "dark"),
        ("auto", Some(Theme::Auto), "auto"),
        ("light", Some(Theme::Light), "light"),
        ("dark", Some(Theme::Dark), "dark"),
        ("dusk", None, "dark"),
    ] {
        let form = format!("{}&color_scheme={sent}", form("party", ""));
        let response = admin.post(&page, &form).await;
        assert_eq!(location(&response), format!("{page}?saved"));
        let style = db::style::find(&admin.db, id).await.unwrap();
        assert_eq!(style.color_scheme, kept, "{sent}");
        let html = body(admin.get(&page).await).await;
        let selected = format!(r#"<option value="{sent}" selected>"#);
        assert_eq!(html.contains(&selected), kept.is_some(), "{html}");
        let html = body(admin.get(&format!("{page}/preview")).await).await;
        assert!(
            html.contains(&format!(r#" data-theme="{starts}""#)),
            "{html}"
        );
    }

    // Kept while there's something to mend.
    let form = format!("{}&color_scheme=light", form("party", "a {"));
    let html = body(admin.post(&page, &form).await).await;
    assert!(
        html.contains(r#"<option value="light" selected>"#),
        "{html}"
    );
}

/// What a host picks for the admin UI isn't what a guest starts in, nor is what they try
/// on the guest's page what they get the admin UI in.
#[sqlx::test]
async fn the_page_to_see_it_on_has_a_guests_colour_scheme(db: PgPool) {
    let admin = Admin::new(db);
    let page = format!("{}/style", admin.event().await);
    admin.post(&page, &form("party", "")).await;
    let html = body(admin.get(&format!("{page}?theme=light")).await).await;
    let preview = format!("{page}/preview?theme=light");
    assert!(html.contains(&format!(r#"href="{preview}""#)), "{html}");

    let back = format!(r#"href="{page}?theme=light""#);
    for (query, shown) in [("", "dark"), ("&guest_theme=light", "light")] {
        let html = body(admin.get(&format!("{preview}{query}")).await).await;
        assert!(
            html.contains(&format!(r#" data-theme="{shown}""#)),
            "{html}"
        );
        assert!(html.contains(&back), "{html}");
        for theme in Theme::ALL {
            let current = match theme.code() == shown {
                true => r#" aria-current="true""#,
                false => "",
            };
            let choice = format!(
                r#"href="?lang=en&#38;theme=light&#38;guest_theme={}" title="{}"{current}>"#,
                theme.code(),
                theme.label(Lang::EN.messages()),
            );
            assert!(html.contains(&choice), "{choice}: {html}");
        }
    }
}

#[sqlx::test]
async fn leaves_out_the_looks_pictures(db: PgPool) {
    let admin = Admin::new(db);
    let page = format!("{}/style", admin.event().await);
    let preview = format!("{page}/preview");
    let ticked = r#"name="ascii_art" value="yes" aria-describedby="art-hint" checked"#;
    for (sent, shown) in [
        (form("party", ""), true),
        (form("party", "").replace("&ascii_art=yes", ""), false),
    ] {
        let response = admin.post(&page, &sent).await;
        assert_eq!(location(&response), format!("{page}?saved"));
        let html = body(admin.get(&page).await).await;
        assert_eq!(html.contains(ticked), shown, "{html}");
        let html = body(admin.get(&preview).await).await;
        assert_eq!(html.contains("jellyfish"), shown, "{html}");
        // The rest of the look stays.
        assert!(html.contains(r#"data-look="party""#), "{html}");
    }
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

/// The letters picked for the title on the Style tab, by their code.
fn picked(html: &str) -> &str {
    let mut choices = html.split(r#"name="ascii_title" value=""#).skip(1);
    let choice = choices.find(|choice| choice.split('>').next().unwrap().contains(" checked"));
    choice.expect("a choice").split('"').next().unwrap()
}

#[sqlx::test]
async fn draws_the_title_in_the_letters_picked(db: PgPool) {
    let admin = Admin::new(db);
    let e = admin.event().await;
    let page = format!("{e}/style");
    let id = admin.event_id().await;
    let title = db::event::find(&admin.db, id).await.unwrap().unwrap();
    let title = title.details.title(Lang::EN).to_owned();
    // Every kind there is, on the event's own title, and none until the host picks one.
    let html = body(admin.get(&page).await).await;
    for lettering in Lettering::all() {
        let art = lettering.draw(&title).unwrap();
        assert!(html.contains(&art), "{}: {html}", lettering.code());
    }
    assert_eq!(picked(&html), "");

    let preview = format!("{page}/preview");
    let with_art = |code: &str, css| format!("{}&ascii_title={code}", form("neon", css));
    for (sent, kept) in [
        ("scary", Some(Lettering::Scary)),
        ("fine-line", Some(Lettering::FineLine)),
        ("", None),
        ("runes", None),
        ("calligraphy", Some(Lettering::Calligraphy)),
    ] {
        let response = admin.post(&page, &with_art(sent, "")).await;
        assert_eq!(location(&response), format!("{page}?saved"));
        let style = db::style::find(&admin.db, id).await.unwrap();
        assert_eq!(style.ascii_title, kept, "{sent}");
        let html = body(admin.get(&page).await).await;
        assert_eq!(picked(&html), kept.map_or("", Lettering::code), "{sent}");
        let html = body(admin.get(&preview).await).await;
        let art = html.contains(r#"<h1 class="title-art">"#);
        assert_eq!(art, kept.is_some(), "{sent}: {html}");
    }

    // Kept while there's something to mend, among letters in the saved look's colours.
    let response = admin.post(&page, &with_art("modern", "a {")).await;
    let html = body(response).await;
    assert_eq!(picked(&html), "modern");
    let shown = r#"<div class="letterings" data-look="neon">"#;
    assert!(html.contains(shown), "{html}");
}

#[sqlx::test]
async fn says_which_letters_a_title_cannot_have(db: PgPool) {
    let admin = Admin::new(db);
    let page = format!("{}/style", admin.event().await);
    let retitle = async |title: &str| {
        sqlx::query("update event set title = jsonb_build_object(lang, $1::text)")
            .bind(title)
            .execute(&admin.db)
            .await
            .unwrap();
        body(admin.get(&page).await).await
    };
    let unfit = escape("title can't be drawn");
    let long = "The title is too long for these.";

    // Some letters are wider than others.
    let html = retitle("Sommeravslutningsfest").await;
    let drawn = html.matches(r#"<span class="lettering"><svg "#).count();
    let missing = html.matches(long).count();
    assert!(drawn > 0 && missing > 0, "{html}");
    assert_eq!(drawn + missing, Lettering::all().count());
    assert!(!html.contains(&unfit), "{html}");

    // A title there's no drawing of at all is said once, and the choice still there, for the
    // event's other languages.
    let html = retitle("Новый год").await;
    assert_eq!(html.matches(&unfit).count(), 1, "{html}");
    assert!(!html.contains(long), "{html}");
    assert!(html.contains(r#"value="elegant""#), "{html}");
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
