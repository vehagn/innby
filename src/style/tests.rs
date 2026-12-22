//! The looks as the stylesheet has them, and which style a page gets.

use std::collections::HashMap;

use super::*;

const STYLESHEET: &str = include_str!("../../static/style.css");

/// The declarations of the block this selector opens, each token's value by its name.
fn block(selector: &str) -> HashMap<String, String> {
    let (_, block) = STYLESHEET
        .split_once(&format!("\n{selector} {{\n"))
        .unwrap_or_else(|| panic!("static/style.css has no {selector}"));
    let block = block.split("\n}\n").next().unwrap();
    // Without the comments, which have colons and semicolons of their own.
    block
        .split("/*")
        .map(|part| part.split_once("*/").map_or(part, |(_, after)| after))
        .collect::<String>()
        .split(';')
        .filter_map(|declaration| {
            let (before, value) = declaration.split_once(':')?;
            let name = before.split_whitespace().last()?;
            let value = value.split_whitespace().collect::<Vec<_>>().join(" ");
            name.starts_with("--").then(|| (name.to_owned(), value))
        })
        .collect()
}

/// A look's tokens: Innby's own, with the look's over them.
fn tokens(look: Look) -> HashMap<String, String> {
    let mut tokens = block(":root,\n[data-look]");
    if look != Look::Innby {
        tokens.extend(block(&format!("[data-look=\"{}\"]", look.code())));
    }
    tokens
}

/// The colour in a value, light or dark: `#rrggbb` alone, or the two that a `color-mix()`
/// by `--light` picks between.
fn color(value: &str, light: bool) -> [f64; 3] {
    let colors: Vec<&str> = value
        .match_indices('#')
        .map(|(at, _)| &value[at + 1..at + 7])
        .collect();
    let hex = match (colors.as_slice(), light) {
        ([only], _) => only,
        ([light, _], true) => light,
        ([_, dark], false) => dark,
        _ => panic!("not a colour: {value}"),
    };
    [0, 2, 4].map(|at| f64::from(u8::from_str_radix(&hex[at..at + 2], 16).unwrap()) / 255.0)
}

/// How much two colours contrast, from 1 to 21, as WCAG 2 counts it.
fn contrast(a: [f64; 3], b: [f64; 3]) -> f64 {
    let luminance = |color: [f64; 3]| {
        let [r, g, b] = color.map(|part| match part <= 0.04045 {
            true => part / 12.92,
            false => ((part + 0.055) / 1.055).powf(2.4),
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[test]
fn every_look_can_be_read_in_light_and_dark() {
    let mut poor = Vec::new();
    for look in Look::ALL {
        let tokens = tokens(look);
        for light in [true, false] {
            let color = |token: &str| color(&tokens[token], light);
            let mut check = |on: &str, token: &str, least: f64| {
                let contrast = contrast(color(on), color(token));
                if contrast < least {
                    let code = look.code();
                    poor.push(format!(
                        "{code} (light: {light}): {token} on {on} is {contrast:.2}, under {least}"
                    ));
                }
            };
            let mut behind = vec!["--bg", "--surface"];
            // The title, when and where, and their links are on it.
            if tokens["--backdrop"] != "none" {
                behind.push("--backdrop");
            }
            for on in behind {
                for text in ["--text", "--text-muted", "--accent-text"] {
                    check(on, text, 4.5);
                }
            }
            for on in ["--bg", "--surface"] {
                check(on, "--danger", 4.5);
                check(on, "--border-field", 3.0);
            }
            check("--accent", "--on-accent", 4.5);
        }
    }
    assert!(poor.is_empty(), "{poor:#?}");
}

#[test]
fn a_look_only_sets_tokens_there_are() {
    let known = tokens(Look::Innby);
    for look in &Look::ALL[1..] {
        for token in block(&format!("[data-look=\"{}\"]", look.code())).keys() {
            assert!(known.contains_key(token), "{} sets {token}", look.code());
        }
    }
}

#[test]
fn all_of_the_stylesheet_is_in_one_layer() {
    // What's outside it would win over an event's own CSS, or tie with it.
    let (before, layer) = STYLESHEET.split_once("\n@layer site {\n").unwrap();
    assert!(before.starts_with("/*") && before.trim_end().ends_with("*/"));
    assert_eq!(before.matches("*/").count(), 1);
    // The bracket that opens the layer closes on the last line and not before.
    let inside = layer.strip_suffix("\n}\n").unwrap();
    let mut open = 0_usize;
    for (number, line) in inside.lines().enumerate() {
        open += line.matches('{').count();
        open = open
            .checked_sub(line.matches('}').count())
            .unwrap_or_else(|| panic!("the layer ends {number} lines in: {line}"));
    }
    assert_eq!(open, 0);
}

#[test]
fn a_page_has_the_style_of_its_event_and_no_other() {
    let event = Uuid::nil();
    assert_eq!(PageStyle::current(), PageStyle::default());

    let neon = Style {
        look: Look::stored("neon"),
        color_scheme: Some(Theme::Dark),
        ascii_art: false,
        title_emoji: false,
        ascii_title: Some(Lettering::Elegant),
        css: String::new(),
    };
    let style = PageStyle::of_event(event, neon, Some("abc123"));
    assert_eq!((style.look, style.theme), (Look::Neon, Theme::Dark));
    assert_eq!(style.emoji(), None);
    assert!(!style.ascii_art);
    assert!(style.title_art("Fest").is_some());
    let path = paths::path(paths::EVENT_STYLESHEET, event);
    assert_eq!(style.css, Some(format!("{path}?v=abc123")));
    assert_eq!(style.preview, None);

    PageStyle::default().within(|| {
        style.clone().install();
        assert_eq!(PageStyle::current(), style);
    });
    assert_eq!(PageStyle::current(), PageStyle::default());

    let plain = PageStyle::of_event(event, Style::default(), None);
    assert_eq!(plain, Style::default().into());
    // The front page and the privacy notice are plainer still.
    assert!(plain.ascii_art && !PageStyle::default().ascii_art);
    assert_eq!(plain.emoji(), Some(Look::stored("no-such-look").emoji()));
    assert_eq!(plain.title_art("Fest"), None);
}

#[test]
fn an_event_starts_in_what_suits_its_look_unless_its_host_says() {
    for look in Look::ALL {
        let starts = |color_scheme| {
            let style = Style {
                look,
                color_scheme,
                ..Style::default()
            };
            PageStyle::from(style).theme
        };
        let suits = match look {
            Look::Party | Look::TwilightImperium => Theme::Dark,
            _ => Theme::Auto,
        };
        assert_eq!(starts(None), suits, "{}", look.code());
        for theme in Theme::ALL {
            assert_eq!(starts(Some(theme)), theme, "{}", look.code());
        }
    }
}

#[test]
fn a_look_has_one_code() {
    for look in Look::ALL {
        assert_eq!(Look::from_code(look.code()), Some(look));
        // As an event file writes it.
        let toml = toml::Value::try_from(look).unwrap();
        assert_eq!(toml.as_str(), Some(look.code()));
    }
    assert_eq!(Look::from_code("Neon"), None);
}
