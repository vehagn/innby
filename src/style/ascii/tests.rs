//! That every kind of letters has what titles need, that a phone can show them, and that
//! what's set is what's drawn.

use std::collections::{BTreeSet, HashSet};
use std::fs;

use super::set::{GAP, MARKS};
use super::*;

#[test]
fn sets_a_title_in_letters_of_blocks() {
    let text = |lettering: Lettering, title| {
        let lines = lettering.design().lines(title).unwrap();
        let line = lines.concat().into_iter().map(String::from_iter);
        let rows: Vec<String> = line.map(|row: String| row.trim_end().to_owned()).collect();
        format!("\n{}", rows.join("\n").trim_end())
    };
    let elegant = "
                                 ▄▀▀▄
                                 ▀▄▄▀
    ▀███▀▀▀█▄   ▀███▀             ███             ▀███▀ ▀███▀     ▀█▀ ▀███▀
     ███   ███   ███             █▀███             ███   ███       █   ███
     ███   ███   ███            ▄▀ ███             ███   ███       █   ███
     ███  ▄█▀    ███            █   ███            ███   ███       █   ███
     ███▀▀▀▀██▄  ███           █    ███            ███   ███       █   ███
     ███    ███  ███      ▄   ▄█▀▀▀▀▀███           ███   ███       █   ███      ▄
     ███    ███  ███      █   █      ███       ██  ███   ▀██▄     ▄▀   ███      █
    ▄███▄▄▄██▀  ▄███▄▄▄▄▄▄█ ▄▄█▄    ▄████▄     ▀█▄▄█▀      ▀█▄▄▄▄▀    ▄███▄▄▄▄▄▄█";
    assert_eq!(text(Lettering::Elegant, "Blå jul"), elegant);
    let scary = "
                       ▄▀▀▄               ▄
 ▄         ▄           ▀▄▄▀             ▄▄█ ▄     ▄   ▄
 ███▀▀██▄  ███        ▄██▀▀███          ███ ███   ███ ███
 ███   ██▓ ███       ▄██▓  ███          ███ ███   ███ ███
 ██▓  ▄█▀  ██▓       ███   ██▓          ██▓ ██▓   ██▓ ██▓
 ██▓█▀██▄  ██▓      ▄██▓▄█▀██▓          ██▓ ██▓   ██▓ ██▓
 ██▒   ██▓ ██▒    ▄ ███▀▀  ██▒     ▄    ██▒ ██▒   ██▒ ██▒    ▄
 █▓░  ▄██▀ █▓▄▄▄▄██ ██▓    █▓░     ██▄▄▄█▓░ ▀██▄▄▄██▒ █▓▄▄▄▄██
 ▓█▀▀▀▀▀   ▀▀▀▀▀▓▀▀ █▒     ▓▒       ▀▀██▀     ▀▀▀▀█▓░ ▀▀▀▀▀▓▀▀
 ░     ░        ▒   ░      ▒          ░           ▒        ▒
                ░          ░                      ░        ░";
    assert_eq!(text(Lettering::Scary, "Blå jul"), scary);
    // The same with the ring as a character of its own, and emoji around it.
    assert_eq!(text(Lettering::Scary, "🎄 Bla\u{30a} jul ❤️"), scary);
    // An accent takes the place of what's over an i.
    let rows = |lettering, title| -> Vec<String> {
        let text = text(lettering, title);
        text.lines().map(|row| row.trim().to_owned()).collect()
    };
    for (lettering, dot) in [
        (Lettering::ChristmasCard, ["▄▄▄█▄▄▄", "▄█▀█▄"]),
        (Lettering::Blackletter, ["", "██"]),
    ] {
        let (dotted, accented) = (rows(lettering, "i"), rows(lettering, "í"));
        assert_eq!(dotted[1..3], dot);
        assert_eq!(accented[1..3], ["▄█", "▀▀"]);
        assert_eq!(dotted[3..], accented[3..]);
    }
}

/// Letters small enough for what's drawn of them to be followed by hand.
const SMALL: &str = "
A   B    °
··· ···· ██
··· ···· ··
██▄ ╭─▓░ ··
█▀· ╰╴▓· ··
··· ··▓· ··
";

#[test]
fn draws_what_is_set() {
    static LETTERS: LazyLock<Letters> = LazyLock::new(|| Letters::read(SMALL));
    let drawn = |title, fill| {
        let design = Design {
            letters: &LETTERS,
            columns: 1..=4,
            height: 4,
            gap: 1,
            space: 2,
            tuck: 0,
            leading: 1,
            clear: 0,
            fill,
            stroke: ".2",
        };
        let svg = svg::draw(&design.lines(title).unwrap(), &design, "small");
        // All but the ink itself.
        match (svg.split_once("<linear"), svg.split_once("Gradient><g")) {
            (Some((before, _)), Some((_, after))) => format!("{before}<g{after}"),
            _ => svg,
        }
    };
    assert_eq!(
        drawn("a", Fill::Solid),
        concat!(
            r#"<svg viewBox="0 0 3 4" aria-hidden="true"><g transform="translate(0 -4)">"#,
            r#"<path fill="url(#ink-small)" d="m0 4h2v3h-2m2 -2h1v1h-1m-2 1h1v1h-1"/>"#,
            "</g></svg>"
        )
    );
    assert_eq!(
        drawn("a", Fill::Shaded),
        concat!(
            r#"<svg viewBox="0 0 4 4" aria-hidden="true"><g transform="translate(0 -4)">"#,
            r#"<path stroke="url(#ink-small)" stroke-dasharray=".13 .37" d="m2.5 6v2"/>"#,
            r#"<path fill="url(#ink-small)" d="m0 4h2v3h-2m2 -2h1v1h-1m-2 1h1v1h-1"/>"#,
            "</g></svg>"
        )
    );
    assert_eq!(
        drawn("a", Fill::Dots),
        format!(
            concat!(
                r#"<svg viewBox="0 0 3 4" aria-hidden="true"><g transform="translate(0 -4)">"#,
                r#"<path stroke="url(#ink-small)" {} d="m.5 4.5v3.5m1 -3.5v2.5m1 -1.5v.5"/>"#,
                "</g></svg>"
            ),
            svg::DOTS
        )
    );
    // In four colours, of which one falls between the rows here, and one below them.
    assert_eq!(
        drawn("a", Fill::Characters(['8', '"', 'o'])),
        concat!(
            r#"<svg viewBox="0 0 3 4" aria-hidden="true"><g transform="translate(0 -4)">"#,
            r#"<g class="art-text" font-size="16.6" stroke-width=".7" transform="scale(.1)">"#,
            r#"<g><text x="0" y="55" textLength="30">88o</text></g><g></g>"#,
            r#"<g><text x="0" y="75" textLength="20">8"</text></g><g></g>"#,
            "</g></g></svg>"
        )
    );
    // The ring of the one line is clear of what drips from the other.
    assert_eq!(
        drawn("b å", Fill::Solid),
        concat!(
            r#"<svg viewBox="0 0 4 14" aria-hidden="true"><g transform="translate(0 -4)">"#,
            r#"<path stroke="url(#ink-small)" stroke-dasharray=".35 .15" d="m2.5 4v6"/>"#,
            r#"<path stroke="url(#ink-small)" stroke-dasharray=".13 .37" d="m3.5 4v2"/>"#,
            r#"<path stroke="url(#ink-small)" stroke-width=".2" stroke-linecap="square" fill="none" "#,
            r#"d="m.5 5.5q0 -.5 .5 -.5m-.5 1.5q0 .5 .5 .5m-.5 -1.5v1m.5 .5h.5m-.5 -2h1"/>"#,
            r#"</g><g transform="translate(0 6)">"#,
            r#"<path fill="url(#ink-small)" d="m0 0h2v2h-2m0 2h2v3h-2m2 -2h1v1h-1m-2 1h1v1h-1"/>"#,
            "</g></svg>"
        )
    );
}

/// Every letters file has the same characters, each once, and only what can be drawn.
#[test]
fn has_the_same_letters_in_every_file() {
    let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/src/style/ascii/letters");
    let mut first: Option<BTreeSet<char>> = None;
    for file in fs::read_dir(directory).unwrap() {
        let path = file.unwrap().path();
        let (file, letters) = (path.display(), fs::read_to_string(&path).unwrap());
        let (mut names, mut heights) = (BTreeSet::new(), HashSet::new());
        for band in letters.trim().split("\n\n") {
            let mut lines = band.lines().map(|line| line.split_whitespace());
            let found: Vec<&str> = lines.next().unwrap().collect();
            for name in found.iter().flat_map(|names| names.chars()) {
                assert!(names.insert(name), "{file} has two of {name}");
            }
            let rows: Vec<Vec<&str>> = lines.map(Iterator::collect).collect();
            heights.insert(rows.len());
            for row in &rows {
                assert_eq!(row.len(), found.len(), "{file}: {found:?}");
                for ((row, first), name) in row.iter().zip(&rows[0]).zip(&found) {
                    let width = first.chars().count();
                    assert_eq!(row.chars().count(), width, "{file}: {name}: {row}");
                    let known = |c: char| c == GAP || svg::can_draw(c);
                    assert!(row.chars().all(known), "{file}: {name}: {row}");
                }
            }
        }
        assert_eq!(heights.len(), 1, "{file}'s letters are {heights:?} rows");
        for mark in &MARKS {
            assert!(names.contains(&mark.sign), "{file} has no {}", mark.sign);
        }
        let first = first.get_or_insert_with(|| names.clone());
        assert_eq!(*first, names, "{file}");
    }
}

#[test]
fn has_the_letters_a_title_needs() {
    for mark in &MARKS {
        assert_eq!(mark.with.chars().count(), mark.without.chars().count());
    }
    // Norway's letters and its neighbours', and what else titles have.
    for text in [
        "a b c d e f g h i j k l m n o p q r s t u v w x y z æ ø å",
        "Sámi álbmotbeaivi čáhci đ ŋ š ŧ ž",
        "Þorrablót í Eyjafjörður",
        "Ääkköset größe",
        "Fête à Noël œuvre café señor",
        "0 1 2 3 4 5 6 7 8 9",
        "«Fest!» – 'jul' & (50 + 50) %, #1: ja; nei? 1/2 · a|b * c = d @ e…",
    ] {
        for (word, lettering) in text
            .split(' ')
            .flat_map(|word| Lettering::all().map(move |l| (word, l)))
        {
            assert!(lettering.draw(word).is_some(), "{lettering:?}: {word}");
        }
    }
}

#[test]
fn draws_titles_a_phone_can_show() {
    for lettering in Lettering::all() {
        let Design {
            columns, height, ..
        } = lettering.design();
        // Its capitals are at least as high as a page's text where a phone is 300 pixels
        // wide, and don't fill a wide page.
        assert!(300 * height / columns.end() >= 13, "{lettering:?}");
        assert!(576 * height / columns.start() <= 110, "{lettering:?}");
        for (title, most) in [
            ("Fest!", 1),
            ("Blå jul", 2),
            ("Christmas party", 2),
            ("Sommerfest på Huk", 2),
            ("Nyttårsaften hos Åse & Bjørn", 3),
            (
                "Kari og Olas store sommerfest på hytta i Hallingdal 2026",
                3,
            ),
        ] {
            let lines = lettering.design().lines(title).unwrap();
            assert!(lines.len() <= most, "{lettering:?}: {title}");
            for row in lines.iter().flatten() {
                assert!(columns.contains(&row.len()), "{lettering:?}: {title}");
                assert_eq!(row.len(), lines[0][0].len(), "{lettering:?}: {title}");
            }
            // Pages with a guest's link aren't compressed, so it can't weigh them down.
            let size = lettering.draw(title).unwrap().len();
            assert!(size < 16_000, "{lettering:?}: {title}: {size}");
        }
    }
}

#[test]
fn leaves_a_title_it_cannot_draw() {
    for title in [
        "",
        "🎉🎉",
        "圣诞晚会",
        "Новый год",
        "Fest for 100 €",
        "Garçonfest",
        // A word wider than a phone shows, and more words than go on three lines.
        "Menneskerettighetsorganisasjonsfest",
        "Kom på fest hos oss i den nye leiligheten når den endelig er ferdig pusset opp og alle endelig har fått sove",
    ] {
        for lettering in Lettering::all() {
            assert_eq!(lettering.draw(title), None, "{lettering:?}: {title}");
        }
    }
}

#[test]
fn knows_each_kind_by_its_code() {
    let codes: HashSet<&str> = Lettering::all().map(Lettering::code).collect();
    assert_eq!(codes.len(), Lettering::all().count());
    for lettering in Lettering::all() {
        let code = lettering.code();
        assert_eq!(Lettering::stored(Some(code)), Some(lettering));
        assert_eq!(serde_json::to_value(lettering).unwrap(), code);
    }
    assert_eq!(Lettering::stored(Some("copperplate")), None);
    assert_eq!(Lettering::stored(None), None);
}
