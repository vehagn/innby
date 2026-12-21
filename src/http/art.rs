//! The pictures of the Party look, drawn in characters: a jellyfish, a galaxy and
//! balloons, and the small stars behind them (`static/art/`). Only the stylesheet names
//! them, by paths beside its own, so both sites answer there, and only a page in that look
//! asks.
//!
//! They're text in an SVG, a line of it to each row, which takes a few kilobytes gzipped
//! and is sharp on any screen. Unlike the blocks of an ASCII title (`style::ascii`), every
//! device has these characters, all as wide as each other. The rows are a mask, and their
//! colours a shape behind it.

use std::sync::LazyLock;

use axum::{
    extract::Path,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};

use super::compress;

static PICTURES: [(&str, &str); 4] = [
    (
        "jellyfish.svg",
        include_str!("../../static/art/jellyfish.svg"),
    ),
    ("galaxy.svg", include_str!("../../static/art/galaxy.svg")),
    (
        "balloons.svg",
        include_str!("../../static/art/balloons.svg"),
    ),
    ("stars.svg", include_str!("../../static/art/stars.svg")),
];

/// Each picture, gzipped once.
static GZIPPED: LazyLock<[Vec<u8>; PICTURES.len()]> =
    LazyLock::new(|| PICTURES.map(|(_, svg)| compress::gzip(svg.as_bytes())));

pub async fn show(Path(name): Path<String>, headers: HeaderMap) -> Response {
    let Some(place) = PICTURES.iter().position(|(file, _)| *file == name) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let (svg, gzipped) = (PICTURES[place].1, &GZIPPED[place]);
    let response = compress::maybe_gzip(&headers, "image/svg+xml", svg, Some(gzipped));
    // A day, as for the icon: its URL stays the same when it changes.
    ([(header::CACHE_CONTROL, "public, max-age=86400")], response).into_response()
}

#[cfg(test)]
mod tests {
    use super::PICTURES;

    /// Chrome and Safari heed `xml:space` on the text itself, not on what's around it.
    /// Without it they fold each gap into one space, and the row no longer fits the others.
    #[test]
    fn every_row_keeps_its_gaps() {
        for (name, svg) in PICTURES {
            let rows = svg.matches("<text ").count();
            let kept = svg.matches(r#"<text xml:space="preserve" "#).count();
            assert_eq!(kept, rows, "{name}");
        }
    }

    /// Safari makes a mask of its own for each text that a gradient fills. With one to a
    /// row, a page stood still for seconds while it drew them.
    #[test]
    fn no_text_is_filled_with_a_gradient() {
        for (name, svg) in PICTURES {
            let drawn = svg.split("<g ").skip(1).chain(svg.split("<text ").skip(1));
            for element in drawn {
                let attributes = element.split('>').next().unwrap_or_default();
                assert!(!attributes.contains("url("), "{name}: {attributes}");
            }
        }
    }
}
