//! The pictures around the pages of each look, drawn in characters (`static/art/`): for
//! most a tall one, one that hangs or shines, one beneath that and a small one that sits
//! above when and where, and a few more for Party, Housewarming and Twilight Imperium. Only
//! the stylesheet names them, by paths beside its own, so both sites answer there, and only
//! a page in one of those looks asks.
//!
//! They're text in an SVG, a line of it to each row, which takes a few kilobytes gzipped
//! and is sharp on any screen. Unlike the blocks of an ASCII title (`style::ascii`), every
//! device has these characters, all as wide as each other. In Party's the rows are a mask,
//! and their colours a shape behind it. The others' have a colour to each group of rows,
//! and are there twice in the file, by night and by day: the same rows (`<use>`) in other
//! colours, of which the stylesheet shows the ones for the dark or for light.

use std::sync::LazyLock;

use axum::{
    extract::Path,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};

use super::compress;

/// Each by its file's name, with what's in it.
macro_rules! pictures {
    ($($name:literal)*) => {
        [$((
            concat!($name, ".svg"),
            include_str!(concat!("../../static/art/", $name, ".svg")),
        )),*]
    };
}

/// Look by look.
static PICTURES: [(&str, &str); 55] = pictures![
    "jellyfish" "galaxy" "balloons" "stars"
    "flats" "guests" "lift" "lamp" "boxes" "blink" "nap" "tail" "lights" "glow"
    "door" "plane" "letterbox" "letter"
    "coupes" "chandelier" "candelabra" "rose"
    "palms" "sun" "beach" "crab"
    "flowers" "lanterns" "tea" "hedgehog"
    "tree" "baubles" "hearth" "robin"
    "haunted" "moon" "pumpkins" "crow"
    "speakers" "mirrorball" "boombox" "cassette"
    "games" "dice" "board" "meeple"
    "dragon" "d20" "chest" "mimic"
    "hexes" "fleet" "mecatol" "ship" "deep"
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
            // Beside or below the one by night, or each half in a group of its own.
            let halves = drawn
                .split_once(r#"<g transform="translate("#)
                .or_else(|| drawn.split_once("</g>\n<g>"));
            let Some((night, day)) = halves else {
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
        assert_eq!(both, 49);
    }
}
