//! How each event's pages look to its guests, which the host sets on the event's Style
//! tab: the look, with its pictures or without, whether it starts light or dark, how the
//! title is shown, and their own CSS. It holds no guest data.

use sqlx::PgExecutor;
use uuid::Uuid;

use crate::{
    style::{Look, PageStyle, Style, ascii::Lettering},
    theme::Theme,
};

/// The event's style, to change or to copy.
pub async fn find(db: impl PgExecutor<'_>, event_id: Uuid) -> sqlx::Result<Style> {
    let row = sqlx::query!(
        r#"select look, color_scheme as "color_scheme: Theme", ascii_art,
               title_emoji, ascii_title, css
           from event where id = $1"#,
        event_id
    )
    .fetch_one(db)
    .await?;
    Ok(Style {
        look: Look::stored(&row.look),
        color_scheme: row.color_scheme,
        ascii_art: row.ascii_art,
        title_emoji: row.title_emoji,
        ascii_title: Lettering::stored(row.ascii_title.as_deref()),
        css: row.css,
    })
}

/// What the event's pages need of its style: a guest's page finds it with the guest
/// (`rsvp::find_with_events`), a group's with this.
pub async fn page(db: impl PgExecutor<'_>, event_id: Uuid) -> sqlx::Result<PageStyle> {
    let row = sqlx::query!(
        r#"select look, color_scheme as "color_scheme: Theme", ascii_art,
               title_emoji, ascii_title, css_version
           from event where id = $1"#,
        event_id
    )
    .fetch_one(db)
    .await?;
    let style = Style {
        look: Look::stored(&row.look),
        color_scheme: row.color_scheme,
        ascii_art: row.ascii_art,
        title_emoji: row.title_emoji,
        ascii_title: Lettering::stored(row.ascii_title.as_deref()),
        css: String::new(),
    };
    let version = row.css_version.as_deref();
    Ok(PageStyle::of_event(event_id, style, version))
}

/// The event's own CSS, with its version, if it has any.
pub async fn css(
    db: impl PgExecutor<'_>,
    event_id: Uuid,
) -> sqlx::Result<Option<(String, String)>> {
    let row = sqlx::query!(
        r#"select css, css_version as "version!" from event
           where id = $1 and css_version is not null"#,
        event_id
    )
    .fetch_optional(db)
    .await?;
    Ok(row.map(|row| (row.css, row.version)))
}

/// Gives the event this style; false if there's no such event.
pub async fn save(db: impl PgExecutor<'_>, event_id: Uuid, style: &Style) -> sqlx::Result<bool> {
    let result = sqlx::query!(
        "update event set look = $2, color_scheme = $3, ascii_art = $4, title_emoji = $5,
             ascii_title = $6, css = $7
         where id = $1",
        event_id,
        style.look.code(),
        style.color_scheme as Option<Theme>,
        style.ascii_art,
        style.title_emoji,
        style.ascii_title.map(Lettering::code),
        style.css,
    )
    .execute(db)
    .await?;
    Ok(result.rows_affected() == 1)
}

#[cfg(test)]
mod tests {
    use sqlx::PgPool;

    use super::*;
    use crate::db::event::tests::event;

    #[sqlx::test]
    async fn keeps_a_style_with_a_version_for_its_css(db: PgPool) {
        let event = event(&db).await.id;
        assert_eq!(find(&db, event).await.unwrap(), Style::default());
        assert_eq!(page(&db, event).await.unwrap(), Style::default().into());
        assert_eq!(css(&db, event).await.unwrap(), None);

        let mut style = Style {
            look: Look::Garden,
            color_scheme: Some(Theme::Light),
            ascii_art: false,
            title_emoji: false,
            ascii_title: Some(Lettering::Calligraphy),
            css: "a { color: red }".into(),
        };
        assert!(save(&db, event, &style).await.unwrap());
        assert_eq!(find(&db, event).await.unwrap(), style);
        let (kept, first) = css(&db, event).await.unwrap().unwrap();
        assert_eq!(kept, style.css);
        let shown = page(&db, event).await.unwrap();
        assert_eq!((shown.look, shown.theme), (Look::Garden, Theme::Light));
        assert_eq!(shown.ascii_title, Some(Lettering::Calligraphy));
        assert!(!shown.ascii_art && !shown.title_emoji);
        assert_eq!(shown.css, Some(format!("/styles/{event}?v={first}")));

        // Other CSS is at another address, so a browser that kept the first fetches it.
        style.css.push('\n');
        save(&db, event, &style).await.unwrap();
        assert_ne!(css(&db, event).await.unwrap().unwrap().1, first);
        assert!(!save(&db, Uuid::nil(), &style).await.unwrap());
    }

    #[sqlx::test]
    async fn an_unknown_look_shows_as_innbys_own(db: PgPool) {
        let event = event(&db).await.id;
        // From a newer version, say; the database takes any that looks like a code.
        sqlx::query("update event set look = 'midsummer', ascii_title = 'runes'")
            .execute(&db)
            .await
            .unwrap();
        assert_eq!(page(&db, event).await.unwrap(), Style::default().into());
        for wrong in [
            "look = 'No look'",
            "look = ''",
            "ascii_title = 'No letters'",
            "ascii_title = ''",
            "css = repeat('x', 20001)",
            r"css = E'a {}\x07'",
        ] {
            let update = format!("update event set {wrong}");
            let result = sqlx::query(sqlx::AssertSqlSafe(update)).execute(&db).await;
            assert!(result.is_err(), "{wrong}");
        }
    }
}
