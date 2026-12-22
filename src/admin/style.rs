//! An event's Style tab (`admin/style.html`): the look its pages have for guests, with its
//! pictures or without, light or dark to start with, the letters its title is drawn in as
//! ASCII art, if any, its host's own CSS on top, and one of those pages with a made-up
//! guest to see it on. The CSS reaches that page alone, never the admin UI's own.

use askama::Template;
use axum::{
    Form,
    extract::{Path, Query, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use uuid::Uuid;

use super::{
    forms::SavedQuery,
    lang,
    page::{AdminState, PageError, load_event, saved},
};
use crate::{
    db::{self, event::Event},
    http::render_form,
    i18n::{fill, filled},
    paths::{self, EventLinks},
    style::{
        Look, PageStyle, Style,
        ascii::Lettering,
        css::{self, AT_RULES, MAX_CHARS, Problem},
    },
    theme::Theme,
};

#[derive(Template)]
#[template(path = "admin/style.html")]
struct StylePage {
    event: Event,
    links: EventLinks,
    /// As saved, or as sent when there's something to fix.
    style: Style,
    /// The look and colour scheme the letters are shown in: the saved ones.
    shown_in: (Look, Theme),
    /// The letters its title can be drawn in, with serifs and without.
    letterings: [Vec<Sample>; 2],
    max_css: usize,
    saved: bool,
    error: Option<String>,
}

/// A kind of letters, with the event's title drawn in them, if it can be.
struct Sample {
    lettering: Lettering,
    art: Option<String>,
}

impl StylePage {
    fn new(event: Event, shown_in: (Look, Theme), style: Style) -> Self {
        let title = event.details.title(lang::current());
        let sample = |lettering: Lettering| Sample {
            lettering,
            art: lettering.draw(title),
        };
        Self {
            links: EventLinks::new(event.id),
            letterings: [
                Lettering::SERIF.map(sample).into(),
                Lettering::SANS.map(sample).into(),
            ],
            shown_in,
            event,
            style,
            max_css: MAX_CHARS,
            saved: false,
            error: None,
        }
    }

    /// Whether the title can be drawn at all.
    fn drawable(&self) -> bool {
        let mut samples = self.letterings.iter().flatten();
        samples.any(|sample| sample.art.is_some())
    }
}

/// The event's style.
pub(super) async fn show(
    State(state): State<AdminState>,
    Path(id): Path<Uuid>,
    Query(query): Query<SavedQuery>,
) -> Result<Response, PageError> {
    let event = load_event(&state, id).await?;
    let style = db::style::find(&state.db, id).await?;
    let page = StylePage {
        saved: query.saved.is_some(),
        ..StylePage::new(event, (style.look, style.theme()), style)
    };
    Ok(render_form(page, false))
}

#[derive(Deserialize)]
pub(super) struct StyleForm {
    look: Look,
    /// Empty for what suits the look.
    #[serde(default)]
    color_scheme: String,
    /// Ticked boxes.
    ascii_art: Option<String>,
    title_emoji: Option<String>,
    /// Empty for a title in plain text.
    #[serde(default)]
    ascii_title: String,
    #[serde(default)]
    css: String,
}

/// Saves the style, which the event's pages have from their next visit on.
pub(super) async fn edit(
    State(state): State<AdminState>,
    Path(id): Path<Uuid>,
    Form(form): Form<StyleForm>,
) -> Result<Response, PageError> {
    let event = load_event(&state, id).await?;
    let sent = Style {
        look: form.look,
        color_scheme: Theme::from_code(&form.color_scheme),
        ascii_art: form.ascii_art.is_some(),
        title_emoji: form.title_emoji.is_some(),
        ascii_title: Lettering::from_code(&form.ascii_title),
        // As `css::check` counts its lines, so the one it names is the one shown.
        css: form.css.trim().to_owned(),
    };
    let style = match check(sent.clone()) {
        Ok(style) => style,
        Err(error) => {
            let saved = db::style::find(&state.db, id).await?;
            let page = StylePage {
                error: Some(error),
                ..StylePage::new(event, (saved.look, saved.theme()), sent)
            };
            return Ok(render_form(page, true));
        }
    };
    if !db::style::save(&state.db, id, &style).await? {
        return Err(PageError::Missing);
    }
    let (look, theme, own_css) = (
        style.look.code(),
        style.theme().code(),
        !style.css.is_empty(),
    );
    let (ascii_art, title_emoji) = (style.ascii_art, style.title_emoji);
    let ascii_title = style.ascii_title.map(Lettering::code);
    tracing::info!(
        event = %id, look, theme, ascii_art, title_emoji, ascii_title, own_css,
        "event style saved"
    );
    Ok(saved(paths::EVENT_STYLE, id))
}

#[derive(Deserialize)]
pub(super) struct PreviewQuery {
    /// The colour scheme picked on the page itself; `theme` is the admin UI's.
    guest_theme: Option<String>,
}

/// The event's page in its saved style, as a guest who hasn't answered would see it.
pub(super) async fn preview(
    State(state): State<AdminState>,
    Path(id): Path<Uuid>,
    Query(query): Query<PreviewQuery>,
) -> Result<Response, PageError> {
    let event = load_event(&state, id).await?;
    let style = db::style::find(&state.db, id).await?;
    let own_css = || paths::admin(&paths::path(paths::EVENT_STYLE_CSS, id));
    let picked = query.guest_theme.as_deref().and_then(Theme::from_code);
    let style = PageStyle {
        theme: picked.unwrap_or_else(|| style.theme()),
        css: (!style.css.is_empty()).then(own_css),
        preview: Some(EventLinks::new(id).style),
        ..style.into()
    };
    Ok(style.within(|| crate::web::preview(&event, lang::current())))
}

/// The host's own CSS as a stylesheet, for the preview: the admin UI may be on a
/// hostname of its own, where the site's isn't.
pub(super) async fn css(
    State(state): State<AdminState>,
    Path(id): Path<Uuid>,
) -> Result<Response, PageError> {
    let Some((css, _)) = db::style::css(&state.db, id).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let headers = [(header::CONTENT_TYPE, "text/css; charset=utf-8")];
    Ok((headers, css).into_response())
}

/// A style with its CSS checked, or what's wrong with it, in the page's language. For a
/// host's typing and an event file alike.
pub(super) fn check(style: Style) -> Result<Style, String> {
    css::check(&style.css)
        .map(|css| Style { css, ..style })
        .map_err(|problem| message(&problem))
}

fn message(problem: &Problem) -> String {
    let text = lang::text();
    match problem {
        Problem::TooLong => filled(&text.error_css_long, "max", MAX_CHARS),
        Problem::Character { line } => filled(&text.error_css_character, "line", line),
        Problem::Loads { line, function } => fill(
            &text.error_css_loads,
            &[("line", line), ("function", function)],
        ),
        Problem::AtRule { line, rule } => fill(
            &text.error_css_rule,
            &[
                ("line", line),
                ("rule", rule),
                ("allowed", &AT_RULES.join(", ")),
            ],
        ),
        Problem::Backslash { line } => filled(&text.error_css_backslash, "line", line),
        Problem::Unclosed { line, mark } => {
            fill(&text.error_css_unclosed, &[("line", line), ("mark", mark)])
        }
        Problem::Unopened { line, mark } => {
            fill(&text.error_css_unopened, &[("line", line), ("mark", mark)])
        }
    }
}

#[cfg(test)]
mod tests;
