//! How an event's pages look to its guests: one of the looks the stylesheet has
//! (`Look`), with or without its pictures, light or dark to start with, the title as ASCII
//! art if the host picks letters for it (`ascii`), and the host's own CSS on top, if they
//! write any, which `css` checks.
//!
//! An event's pages find out whose they are from the link in their address, so its style
//! is installed for the request then (`PageStyle`), as its languages are, and the base
//! template reads it. Every other page keeps Innby's own look, the admin UI's too: an
//! event's CSS never reaches a page a host works on.

pub mod ascii;
pub mod css;

use std::cell::RefCell;

use axum::{extract::Request, middleware::Next, response::Response};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{paths, theme::Theme};
use ascii::Lettering;

/// A ready-made look: the stylesheet has the colours, type and corners of each, under
/// `[data-look="…"]`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Look {
    /// Innby's own, which every page has unless its event picks another. An event's pages
    /// have a door ajar in it, a paper plane and a letterbox, and no other page does.
    #[default]
    Innby,
    /// Dark, with pictures in characters at the sides of the page, and stars.
    Party,
    /// A block of flats on one side and a room in it on the other, by night in the dark and
    /// by day in light, under a string of lights.
    Housewarming,
    Elegant,
    Summer,
    Garden,
    Christmas,
    Halloween,
    Neon,
    /// A night around the table: a tower of game boxes, dice in the air, and a board.
    #[serde(rename = "board-games")]
    BoardGames,
    /// A night of role-playing: a dragon on a tower, a twenty-sided die and a chest of
    /// treasure, by torchlight in the dark and on parchment in light.
    Dnd,
    /// For a game of Twilight Imperium: a galaxy of hexagons with Mecatol Rex at its heart,
    /// a fleet and Mecatol Rex at dawn, made for the dark as Party is. Drawn for Innby: the ships go by
    /// the shapes of the game's pieces, but nothing is traced from its art.
    #[serde(rename = "twilight-imperium")]
    TwilightImperium,
}

impl Look {
    pub const ALL: [Self; 12] = [
        Self::Innby,
        Self::Party,
        Self::Housewarming,
        Self::Elegant,
        Self::Summer,
        Self::Garden,
        Self::Christmas,
        Self::Halloween,
        Self::Neon,
        Self::BoardGames,
        Self::Dnd,
        Self::TwilightImperium,
    ];

    /// The form value, what the database keeps, and `<html data-look>`.
    pub fn code(self) -> &'static str {
        match self {
            Self::Innby => "innby",
            Self::Party => "party",
            Self::Housewarming => "housewarming",
            Self::Elegant => "elegant",
            Self::Summer => "summer",
            Self::Garden => "garden",
            Self::Christmas => "christmas",
            Self::Halloween => "halloween",
            Self::Neon => "neon",
            Self::BoardGames => "board-games",
            Self::Dnd => "dnd",
            Self::TwilightImperium => "twilight-imperium",
        }
    }

    /// The one with this code.
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|look| look.code() == code)
    }

    /// The one the database keeps, or Innby's own for one this version doesn't have, as
    /// while a newer one is rolling out.
    pub fn stored(code: &str) -> Self {
        Self::from_code(code).unwrap_or_default()
    }

    /// The colour scheme that suits it. Each can be read in light and in dark, so for most
    /// it's the one the guest's device is in.
    pub fn theme(self) -> Theme {
        match self {
            Self::Party | Self::TwilightImperium => Theme::Dark,
            _ => Theme::Auto,
        }
    }

    /// What stands on either side of the event's title.
    pub fn emoji(self) -> (&'static str, &'static str) {
        match self {
            Self::Innby => ("🎉", "🥂"),
            Self::Party => ("🎈", "✨"),
            Self::Housewarming => ("🛋️", "🔑"),
            Self::Elegant => ("✦", "✦"),
            Self::Summer => ("☀️", "🍉"),
            Self::Garden => ("🌿", "🌼"),
            Self::Christmas => ("🎄", "✨"),
            Self::Halloween => ("🎃", "🦇"),
            Self::Neon => ("🪩", "⚡"),
            Self::BoardGames => ("🎲", "♟️"),
            Self::Dnd => ("🐉", "⚔️"),
            Self::TwilightImperium => ("🪐", "🚀"),
        }
    }
}

/// An event's style, as its host sets it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Style {
    pub look: Look,
    /// Whether the pages start light, dark or as the guest's device is; none for what
    /// suits the look. A guest who picks another with the switch has that instead.
    pub color_scheme: Option<Theme>,
    /// Whether the look's pictures, in ASCII art, are around the page.
    pub ascii_art: bool,
    /// Whether the look's emoji stand beside the event's title.
    pub title_emoji: bool,
    /// The letters the event's title is drawn in as ASCII art, where it can be; none for
    /// plain text.
    pub ascii_title: Option<Lettering>,
    /// The host's own CSS, checked by `css::check`; empty for none.
    pub css: String,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            look: Look::default(),
            color_scheme: None,
            ascii_art: true,
            title_emoji: true,
            ascii_title: None,
            css: String::new(),
        }
    }
}

impl Style {
    /// The colour scheme the event's pages start in.
    pub fn theme(&self) -> Theme {
        self.color_scheme.unwrap_or_else(|| self.look.theme())
    }
}

/// What the page being made needs of its event's style.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageStyle {
    pub look: Look,
    /// The colour scheme it's in unless the guest picks another (`Theme::current`).
    pub theme: Theme,
    pub ascii_art: bool,
    pub title_emoji: bool,
    pub ascii_title: Option<Lettering>,
    /// The address of the event's own CSS, if it has any. A stylesheet of its own rather
    /// than a `<style>`, since the Content Security Policy allows no inline styles.
    pub css: Option<String>,
    /// For a host looking at the page with a made-up guest: the way back to the Style
    /// tab. Nothing on such a page works.
    pub preview: Option<String>,
}

impl Default for PageStyle {
    /// For the pages that are no event's: plain, without any pictures.
    fn default() -> Self {
        Self {
            ascii_art: false,
            ..Style::default().into()
        }
    }
}

impl From<Style> for PageStyle {
    /// Without the host's own CSS, whose address depends on who's looking.
    fn from(style: Style) -> Self {
        Self {
            look: style.look,
            theme: style.theme(),
            ascii_art: style.ascii_art,
            title_emoji: style.title_emoji,
            ascii_title: style.ascii_title,
            css: None,
            preview: None,
        }
    }
}

tokio::task_local! {
    static PAGE: RefCell<PageStyle>;
}

impl PageStyle {
    /// The style of an event's pages for its guests, with its CSS by the version the
    /// database keeps of it.
    pub fn of_event(event: Uuid, style: Style, css_version: Option<&str>) -> Self {
        Self {
            css: css_version.map(|version| {
                let path = paths::path(paths::EVENT_STYLESHEET, event);
                format!("{path}?v={version}")
            }),
            ..style.into()
        }
    }

    /// Gives the rest of the request this style, once its event is known.
    pub fn install(self) {
        // Outside a request, as in some tests, there's no page to style.
        let _ = PAGE.try_with(|page| page.replace(self));
    }

    /// The style of the page being made: Innby's own until an event's is installed.
    pub fn current() -> Self {
        PAGE.try_with(|page| page.borrow().clone())
            .unwrap_or_default()
    }

    /// The emoji on either side of the event's title, unless its host does without.
    pub fn emoji(&self) -> Option<(&'static str, &'static str)> {
        self.title_emoji.then(|| self.look.emoji())
    }

    /// Whether the pictures stand below the page where there's no room beside it, and a small
    /// one is above when and where. Party has none there, and only its stars in such a window.
    pub fn pictured(&self) -> bool {
        self.ascii_art && self.look != Look::Party
    }

    /// The event's title as ASCII art, if its host wants it so and it can be drawn.
    pub fn title_art(&self, title: &str) -> Option<String> {
        self.ascii_title?.draw(title)
    }

    /// Runs `make` with this style, for a page made outside `scope`.
    pub fn within<T>(self, make: impl FnOnce() -> T) -> T {
        PAGE.sync_scope(RefCell::new(self), make)
    }
}

/// Middleware: each request starts with Innby's own look.
pub async fn scope(request: Request, next: Next) -> Response {
    PAGE.scope(RefCell::default(), next.run(request)).await
}

#[cfg(test)]
mod tests;
