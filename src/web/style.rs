//! An event's own CSS, as the stylesheet its guests' pages link after Innby's own
//! (`style::PageStyle`). It's at an address of its own rather than under the guest's
//! link: it holds nothing of the guest's, so browsers may keep it, which they may not a
//! page whose address is a key. The address has the event's id, as the cookie that
//! remembers a guest does: it opens nothing, and can't be guessed.

use axum::{
    extract::{Path, RawQuery, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use uuid::Uuid;

use super::AppState;
use crate::{db, http::server_error};

pub async fn show(
    State(state): State<AppState>,
    Path(event): Path<Uuid>,
    RawQuery(query): RawQuery,
) -> Response {
    match db::style::css(&state.db, event).await {
        Ok(Some((css, version))) => {
            // Each version is kept for good by the browser that asked for it, and by no
            // proxy on the way. One asked for by another version is what a page made just
            // before a change links, so it's not what that address should keep.
            let cache = if query.as_deref() == Some(&format!("v={version}")) {
                "private, max-age=31536000, immutable"
            } else {
                "no-store"
            };
            (
                [
                    (header::CONTENT_TYPE, "text/css; charset=utf-8"),
                    (header::CACHE_CONTROL, cache),
                ],
                css,
            )
                .into_response()
        }
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(err) => server_error(err),
    }
}

#[cfg(test)]
mod tests;
