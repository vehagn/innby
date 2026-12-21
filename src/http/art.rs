//! The pictures behind the pages of some looks, drawn in characters (`static/art/`): a
//! jellyfish, a galaxy, balloons and small stars for Party, and for Housewarming a block of
//! flats, its guests and its lift, a lamp, moving boxes and a cat, and a string of lights.
//! Only the stylesheet names them, by paths beside its own, so both sites answer there, and
//! only a page in one of those looks asks.
//!
//! They're text in an SVG, a line of it to each row, which takes a few kilobytes gzipped
//! and is sharp on any screen. Unlike the blocks of an ASCII title (`style::ascii`), every
//! device has these characters, all as wide as each other. In Party's the rows are a mask,
//! and their colours a shape behind it. Housewarming's have a colour to each group of
//! rows, and are there twice in the file, by night and by day: the same rows (`<use>`) in
//! other colours, of which the stylesheet shows the ones for the dark or for light.

use std::sync::LazyLock;

use axum::{
    extract::Path,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};

use super::compress;

static PICTURES: [(&str, &str); 14] = [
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
    ("flats.svg", include_str!("../../static/art/flats.svg")),
    ("guests.svg", include_str!("../../static/art/guests.svg")),
    ("lift.svg", include_str!("../../static/art/lift.svg")),
    ("lamp.svg", include_str!("../../static/art/lamp.svg")),
    ("boxes.svg", include_str!("../../static/art/boxes.svg")),
    ("blink.svg", include_str!("../../static/art/blink.svg")),
    ("nap.svg", include_str!("../../static/art/nap.svg")),
    ("tail.svg", include_str!("../../static/art/tail.svg")),
    ("lights.svg", include_str!("../../static/art/lights.svg")),
    ("glow.svg", include_str!("../../static/art/glow.svg")),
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
            for tag in ["<g ", "<text ", "<use "] {
                for element in svg.split(tag).skip(1) {
                    let attributes = element.split('>').next().unwrap_or_default();
                    assert!(!attributes.contains("url("), "{name}: {attributes}");
                }
            }
        }
    }

    /// The stylesheet shows one half of such a picture, so the other has to have all of it
    /// as well, or something is gone when a guest switches to light.
    #[test]
    fn what_is_there_by_night_is_there_by_day() {
        let mut both = 0;
        for (name, svg) in PICTURES {
            let Some((_, drawn)) = svg.split_once("</defs>") else {
                continue;
            };
            let Some((night, day)) = drawn.split_once(r#"<g transform="translate("#) else {
                continue;
            };
            let rows = |half: &str| {
                let used = half.split(r##"<use href="#"##).skip(1);
                used.map(|rest| rest.split('"').next().unwrap().to_owned())
                    .collect::<Vec<_>>()
            };
            assert!(!rows(night).is_empty(), "{name}");
            // The lamp is off by day, so its light is gone, and only that.
            if name != "lamp.svg" {
                assert_eq!(rows(night), rows(day), "{name}");
            }
            both += 1;
        }
        assert_eq!(both, 9);
    }
}
