//! The colour scheme: the one a guest picks with `?theme=`, or else the one their event's
//! pages start in (`style::Style::theme`), or else the device's own. Links carry a pick,
//! as they do the language, since the site sets no cookies.

use axum::{extract::Request, middleware::Next, response::Response};
use serde::{Deserialize, Serialize};

use crate::{i18n::Messages, style::PageStyle};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "color_scheme", rename_all = "lowercase")]
pub enum Theme {
    /// Follows the device's light or dark setting.
    Auto,
    Light,
    Dark,
}

tokio::task_local! {
    /// What the request being handled asks for.
    static PICKED: Option<Theme>;
}

impl Theme {
    pub const ALL: [Theme; 3] = [Theme::Auto, Theme::Light, Theme::Dark];

    /// The `?theme=` value, `<html data-theme>`, and what the database keeps.
    pub fn code(self) -> &'static str {
        match self {
            Theme::Auto => "auto",
            Theme::Light => "light",
            Theme::Dark => "dark",
        }
    }

    /// The one with this code.
    pub fn from_code(code: &str) -> Option<Self> {
        Theme::ALL.into_iter().find(|theme| theme.code() == code)
    }

    fn from_query(query: &str) -> Option<Self> {
        query
            .split('&')
            .find_map(|pair| pair.strip_prefix("theme="))
            .and_then(Theme::from_code)
    }

    /// The theme picked with the switch, for links to carry: `Auto` too, as the device's
    /// own is a pick where an event has another. Outside a request, such as in mails,
    /// there is none.
    pub fn picked() -> Option<Self> {
        PICKED.try_with(|theme| *theme).ok().flatten()
    }

    /// The theme of the page being made: the one picked, or else its event's.
    pub fn current() -> Self {
        let page = PageStyle::current();
        match Theme::picked() {
            // Where a host looks at a guest's page, it's the admin UI they picked it for.
            Some(picked) if page.preview.is_none() => picked,
            _ => page.theme,
        }
    }

    pub fn label(self, t: &Messages) -> &str {
        match self {
            Theme::Auto => &t.theme_auto,
            Theme::Light => &t.theme_light,
            Theme::Dark => &t.theme_dark,
        }
    }

    /// The icon on the theme switch: half a circle, a sun or a moon.
    pub fn icon(self) -> &'static str {
        match self {
            Theme::Auto => {
                r#"<svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="8"/><path d="M12 4a8 8 0 0 1 0 16z" fill="currentColor"/></svg>"#
            }
            Theme::Light => {
                r#"<svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="4"/><path d="M12 2v2.5M12 19.5V22M4.9 4.9l1.8 1.8M17.3 17.3l1.8 1.8M2 12h2.5M19.5 12H22M4.9 19.1l1.8-1.8M17.3 6.7l1.8-1.8"/></svg>"#
            }
            Theme::Dark => {
                r#"<svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M20 14.5A8.5 8.5 0 1 1 9.5 4a7 7 0 0 0 10.5 10.5z"/></svg>"#
            }
        }
    }
}

/// One choice on the colour scheme switch: a scheme, and this page in it.
pub struct Choice {
    pub theme: Theme,
    pub href: String,
    pub current: bool,
}

impl Theme {
    /// The switch's choices, with `href` giving this page in each scheme.
    pub fn choices(href: impl Fn(Theme) -> String) -> Vec<Choice> {
        let current = Theme::current();
        Theme::ALL
            .into_iter()
            .map(|theme| Choice {
                theme,
                href: href(theme),
                current: theme == current,
            })
            .collect()
    }
}

/// Middleware: handles the request with the theme its `?theme=` asks for.
pub async fn scope(request: Request, next: Next) -> Response {
    let picked = request.uri().query().and_then(Theme::from_query);
    PICKED.scope(picked, next.run(request)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_query() {
        assert_eq!(Theme::from_query("lang=nb&theme=dark"), Some(Theme::Dark));
        assert_eq!(Theme::from_query("theme=light"), Some(Theme::Light));
        assert_eq!(Theme::from_query("theme=auto"), Some(Theme::Auto));
        assert_eq!(Theme::from_query("theme=purple"), None);
        assert_eq!(Theme::from_query("lang=nb"), None);
    }

    #[test]
    fn the_page_has_the_one_picked_or_its_events() {
        assert_eq!(Theme::picked(), None);
        assert_eq!(Theme::current(), Theme::Auto);
        let dark = PageStyle {
            theme: Theme::Dark,
            ..PageStyle::default()
        };
        let current = |picked, page: &PageStyle| {
            PICKED.sync_scope(picked, || page.clone().within(Theme::current))
        };
        assert_eq!(current(None, &dark), Theme::Dark);
        assert_eq!(current(Some(Theme::Light), &dark), Theme::Light);
        assert_eq!(current(Some(Theme::Auto), &dark), Theme::Auto);

        // A host's pick is for the admin UI, not for the guest they look at the page as.
        let preview = PageStyle {
            preview: Some("/events".into()),
            ..dark
        };
        assert_eq!(current(Some(Theme::Light), &preview), Theme::Dark);
    }
}
