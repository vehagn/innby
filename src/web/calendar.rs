//! The event as a calendar file, `/r/{link}/event.ics`, for a guest to add to their own
//! calendar from their page, and with `?link=yes`, as their Update answer tab offers it,
//! with the link to their page in it; `crate::calendar` writes it.

use axum::{
    extract::{Query, State},
    http::header,
    response::{IntoResponse, Response},
};

use super::{AppState, rsvp::Guest};
use serde::Deserialize;

use crate::{calendar, paths};

#[derive(Deserialize)]
pub struct CalendarQuery {
    /// "yes" for the link to the guest's page in the file.
    link: Option<String>,
}

/// The guest's event, in their language, and the way back to their page if they asked.
pub async fn show(
    State(state): State<AppState>,
    guest: Guest,
    Query(query): Query<CalendarQuery>,
) -> Response {
    let lang = guest.lang;
    let page = (query.link.as_deref() == Some("yes")).then(|| {
        let page = paths::localized(&paths::path(paths::RSVP, &guest.link), lang);
        state.config.url(&page)
    });
    let file = calendar::file(&guest.event, lang, &state.config.base_url, page.as_deref());
    (
        [
            (header::CONTENT_TYPE, calendar::CONTENT_TYPE),
            // Inline, so a phone offers to add it to the calendar rather than save it.
            (
                header::CONTENT_DISPOSITION,
                r#"inline; filename="event.ics""#,
            ),
        ],
        file,
    )
        .into_response()
}

#[cfg(test)]
mod tests;
