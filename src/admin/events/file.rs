//! An event as a file: its details, its group links, and how its pages and QR codes
//! look, in TOML, to keep, copy or share, and to import as a new event. Never its guests:
//! their names stay in Innby, and go when the event does.
//!
//! ```toml
//! apiVersion = "innby/v1"
//! kind = "Event"
//! starts = "2026-12-12T19:00"
//! ends = "2026-12-13T01:00"
//! time_zone = "Europe/Oslo"
//! location = "Storgata 1, Oslo"
//!
//! [title]
//! nb = "Julebord"
//! en = "Christmas party"
//!
//! [qr]
//! shape = "dots"
//! color = "#b71c1c"
//! icon = "star"
//!
//! [style]
//! look = "christmas"
//! color_scheme = "dark"
//! ascii_art = true
//! title_emoji = true
//! ascii_title = "christmas-card"
//! css = ".title { letter-spacing: 0.05em }"
//!
//! [[groups]]
//! name = "Climbing club"
//! max_party_size = 2
//! ```
//!
//! Like a Kubernetes manifest, a file names its format, `apiVersion`, and what it holds,
//! `kind`. These are read first, so a file from a later format, or of another kind, is
//! refused by name rather than misread. Once Innby is live, a change to the format gets a
//! new version, read alongside the old one; until then, `innby/v1` changes in place.
//!
//! Reading a file only fills in the form for a new event, which checks it as it checks
//! a host's typing; nothing is made until the host creates it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::form::{EventForm, LOCAL_TIME};
use crate::{
    admin::{lang, qr as admin_qr, style as admin_style},
    db::{
        event::Details,
        group::Group,
        qr::{self, Icon, Shape},
    },
    i18n::{Lang, LangSet, Texts, fill, filled},
    style::{Look, Style, ascii::Lettering},
    theme::Theme,
};

/// The largest event file read, far more than any event needs.
pub const MAX_BYTES: usize = 256 * 1024;
/// The format this Innby writes and reads.
pub const API_VERSION: &str = "innby/v1";
pub const KIND: &str = "Event";

/// What every file says first: its format and what it holds.
#[derive(Deserialize)]
struct TypeMeta {
    #[serde(rename = "apiVersion")]
    api_version: Option<String>,
    kind: Option<String>,
}

/// What an event file says, as written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventFile {
    #[serde(rename = "apiVersion")]
    pub api_version: String,
    pub kind: String,
    /// Local time in `time_zone`, as `2026-12-12T19:00`.
    pub starts: String,
    /// The same, after `starts`; none for an event with no set end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ends: Option<String>,
    pub time_zone: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer_by: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub location: String,
    /// The language code the event is written in, which its title must have and the
    /// others fall back to; English if the file doesn't say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// The language codes its pages are offered in, of those the site offers; none
    /// for all of them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub offered_in: Vec<String>,
    /// By language code, as `nb`, `en` and `zh-hans`: a file in `locales/` each.
    #[serde(serialize_with = "in_language_order")]
    pub title: BTreeMap<String, String>,
    #[serde(
        default,
        skip_serializing_if = "BTreeMap::is_empty",
        serialize_with = "in_language_order"
    )]
    pub description: BTreeMap<String, String>,
    /// The host's question to guests, by language like the title, and its choices.
    #[serde(
        default,
        skip_serializing_if = "BTreeMap::is_empty",
        serialize_with = "in_language_order"
    )]
    pub question: BTreeMap<String, String>,
    #[serde(
        default,
        skip_serializing_if = "BTreeMap::is_empty",
        serialize_with = "in_language_order"
    )]
    pub choices: BTreeMap<String, Vec<String>>,
    /// Questions guests answer in their own words, a list by language.
    #[serde(
        default,
        skip_serializing_if = "BTreeMap::is_empty",
        serialize_with = "in_language_order"
    )]
    pub open_questions: BTreeMap<String, Vec<String>>,
    /// The style of the event's QR codes, for the new event's codes to look the same.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub qr: Option<QrEntry>,
    /// How the event's pages look, for the new event's to look the same.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<StyleEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<GroupEntry>,
}

/// A QR code style, as on the event's QR codes tab.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QrEntry {
    pub shape: Shape,
    /// `#rrggbb`, dark enough to scan on white.
    pub color: String,
    #[serde(default)]
    pub icon: Icon,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub emoji: String,
}

/// How the event's pages look, as on its Style tab.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StyleEntry {
    #[serde(default)]
    pub look: Look,
    /// Light, dark or as the guest's device is; left out for what suits the look.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_scheme: Option<Theme>,
    /// Whether the look's pictures are around the page.
    #[serde(default = "with_ascii_art")]
    pub ascii_art: bool,
    /// Whether the look's emoji stand beside the title.
    #[serde(default = "with_emoji")]
    pub title_emoji: bool,
    /// The letters the title is drawn in as ASCII art; left out for plain text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ascii_title: Option<Lettering>,
    /// The host's own CSS, which may load nothing.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub css: String,
}

/// As every look with pictures did before there was a choice, unless the file says otherwise.
fn with_ascii_art() -> bool {
    Style::default().ascii_art
}

/// As every title is, unless the file says otherwise.
fn with_emoji() -> bool {
    Style::default().title_emoji
}

/// How an event looks, as a new one takes it over from a file or another event: the QR
/// codes, and the pages. Neither for an event typed in, which starts plain.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Looks {
    pub qr: Option<qr::Style>,
    pub pages: Option<Style>,
}

impl Looks {
    /// The same, checked as their own tabs check them, or what's wrong.
    pub fn check(self) -> Result<Self, String> {
        Ok(Self {
            qr: self.qr.map(admin_qr::check).transpose()?,
            pages: self.pages.map(admin_style::check).transpose()?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GroupEntry {
    pub name: String,
    #[serde(default = "default_party_size")]
    pub max_party_size: i32,
}

fn default_party_size() -> i32 {
    2
}

/// Texts in the language menu's order, rather than their codes'.
fn in_language_order<S: serde::Serializer, T: Serialize>(
    texts: &BTreeMap<String, T>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    let order = |code: &str| Lang::all().iter().position(|lang| lang.code() == code);
    let mut entries: Vec<_> = texts.iter().collect();
    entries.sort_by_key(|(code, _)| order(code));
    serializer.collect_map(entries)
}

/// What's wrong with a file, for the host.
#[derive(Debug, PartialEq, Eq)]
pub enum FileError {
    /// Not TOML, or not an event: the parser's message, with the line.
    Syntax(String),
    /// A text under a key that isn't a language code.
    Language { field: &'static str, code: String },
    /// No `apiVersion` and `kind`, so not an Innby file.
    Unversioned,
    /// A format this Innby doesn't read, such as a later one.
    Version(String),
    /// Something other than an event.
    Kind(String),
}

impl FileError {
    /// What's wrong, in the admin page's language.
    pub fn message(&self) -> String {
        let text = lang::text();
        match self {
            Self::Syntax(error) => filled(&text.error_event_file, "error", error),
            Self::Unversioned => fill(
                &text.error_file_unversioned,
                &[("api", &API_VERSION), ("kind", &KIND)],
            ),
            Self::Version(found) => fill(
                &text.error_file_version,
                &[("found", found), ("api", &API_VERSION)],
            ),
            Self::Kind(found) => filled(&text.error_file_kind, "found", found),
            Self::Language { field, code } => {
                let codes: Vec<&str> = Lang::all().iter().map(|lang| lang.code()).collect();
                fill(
                    &text.error_file_language,
                    &[
                        ("field", field),
                        ("code", code),
                        ("codes", &codes.join(", ")),
                    ],
                )
            }
        }
    }
}

const HEADER: &str = "\
# An Innby event: its details and group links, but none of its guests. Import it on the
# admin's New event tab, or with `innby event import`, to make a new event from it.
#
# apiVersion and kind say what this file is; leave them as they are. starts, ends and
# answer_by are local times in time_zone, as 2026-12-12T19:00. The title and description
# are by language code, as nb, en or zh-hans; language is the one the event is written
# in, which needs a title and which the others fall back to. offered_in lists the
# languages its pages are offered in, of those the site offers; without it, all of them. A
# group's max_party_size is how many each sign-up may cover. question is the host's own
# question to guests, by language, and choices its choices, a list by language;
# open_questions are those guests answer in their own words, a list by language. qr is
# the style of the QR codes: shape (square, rounded, dots), color, and icon (none, heart,
# star, emoji). style is how the pages look to guests: look (innby, party, housewarming,
# elegant, summer, garden, christmas, halloween, neon, board-games, dnd,
# twilight-imperium), color_scheme, what they start in: light, dark, or auto for what the
# guest's device prefers; without it, what suits the look, which is dark for party and
# twilight-imperium and auto for the others. ascii_art is whether the look's
# pictures are around the page, and title_emoji whether its emoji stand beside the title.
# ascii_title is the letters the title is drawn in as ASCII art (elegant, calligraphy,
# engraved, poster, pearls, typewriter, scary, christmas-card, blackletter, grimoire,
# modern, slanted, fine-line, shadow, light-bulbs, dollar-signs, arcade, tiles,
# hyperspace); without it, it's in plain text. css is the host's own, which may not load anything.

";

impl EventFile {
    /// The file of an event, its group links, and how its QR codes and pages look.
    pub fn new(details: &Details, groups: &[Group], qr: &qr::Style, style: &Style) -> Self {
        let texts = |texts: &Texts| -> BTreeMap<String, String> {
            Lang::all()
                .iter()
                .copied()
                .map(|lang| (lang, texts.own(lang)))
                .filter(|(_, text)| !text.is_empty())
                .map(|(lang, text)| (lang.code().to_owned(), text.to_owned()))
                .collect()
        };
        let lists = |by_lang: &Texts| {
            texts(by_lang)
                .into_iter()
                .map(|(code, lines): (String, String)| {
                    (code, lines.lines().map(str::to_owned).collect())
                })
                .collect()
        };
        Self {
            api_version: API_VERSION.into(),
            kind: KIND.into(),
            starts: details.starts_at.strftime(LOCAL_TIME).to_string(),
            ends: details
                .ends_at
                .as_ref()
                .map(|at| at.strftime(LOCAL_TIME).to_string()),
            time_zone: details.time_zone().to_owned(),
            answer_by: details
                .rsvp_deadline
                .as_ref()
                .map(|at| at.strftime(LOCAL_TIME).to_string()),
            location: details.location.clone(),
            language: Some(details.lang.code().to_owned()),
            offered_in: details.offered.codes(),
            title: texts(&details.title),
            description: texts(&details.description),
            question: texts(&details.question),
            choices: lists(&details.choices),
            open_questions: lists(&details.open_questions),
            qr: Some(QrEntry {
                shape: qr.shape,
                color: qr.color.clone(),
                icon: qr.icon,
                emoji: qr.emoji.clone(),
            }),
            style: Some(StyleEntry {
                look: style.look,
                color_scheme: style.color_scheme,
                ascii_art: style.ascii_art,
                title_emoji: style.title_emoji,
                ascii_title: style.ascii_title,
                css: style.css.clone(),
            }),
            groups: groups
                .iter()
                .map(|group| GroupEntry {
                    name: group.name.clone(),
                    max_party_size: group.max_party_size,
                })
                .collect(),
        }
    }

    /// The file, with a header saying what it is and how to edit it.
    pub fn to_toml(&self) -> String {
        let body = toml::to_string_pretty(self).expect("an event file is valid TOML");
        format!("{HEADER}{body}")
    }

    pub fn parse(text: &str) -> Result<Self, FileError> {
        let meta: TypeMeta = toml::from_str(text).map_err(|err| syntax(text, &err))?;
        match (meta.api_version, meta.kind) {
            (None, _) | (_, None) => return Err(FileError::Unversioned),
            (Some(version), _) if version != API_VERSION => {
                return Err(FileError::Version(version));
            }
            (_, Some(kind)) if kind != KIND => return Err(FileError::Kind(kind)),
            _ => {}
        }
        toml::from_str(text).map_err(|err| syntax(text, &err))
    }

    /// The form for a new event, filled in from the file, its group links as lines for
    /// the form's box (`Climbing club, 2`), and how it looks, not yet checked.
    pub fn into_form(self) -> Result<(EventForm, String, Looks), FileError> {
        let texts = |field: &'static str, by_code: BTreeMap<String, String>| {
            let mut texts = Texts::default();
            for (code, text) in by_code {
                let lang = Lang::by_code(&code).ok_or(FileError::Language { field, code })?;
                texts.set(lang, &text);
            }
            Ok(texts)
        };
        let lang = match self.language {
            None => Lang::base(),
            Some(code) => Lang::by_code(&code).ok_or(FileError::Language {
                field: "language",
                code,
            })?,
        };
        let mut offered = LangSet::default();
        for code in self.offered_in {
            let field = "offered_in";
            offered.insert(Lang::by_code(&code).ok_or(FileError::Language { field, code })?);
        }
        let question = texts("question", self.question)?;
        let lines = |by_code: BTreeMap<String, Vec<String>>| {
            by_code
                .into_iter()
                .map(|(code, lines)| (code, lines.join("\n")))
                .collect()
        };
        let choices = lines(self.choices);
        let open_questions = lines(self.open_questions);
        let form = EventForm::from_parts(
            texts("title", self.title)?,
            texts("description", self.description)?,
            self.location,
            self.starts,
            self.ends.unwrap_or_default(),
            self.time_zone,
            self.answer_by.unwrap_or_default(),
        )
        .in_language(lang)
        .offered_in(offered)
        .with_question(question, texts("choices", choices)?)
        .with_open_questions(texts("open_questions", open_questions)?);
        let groups = self
            .groups
            .iter()
            .map(|group| format!("{}, {}", group.name, group.max_party_size))
            .collect::<Vec<_>>()
            .join("\n");
        let looks = Looks {
            qr: self.qr.map(|qr| qr::Style {
                shape: qr.shape,
                color: qr.color,
                icon: qr.icon,
                emoji: qr.emoji,
            }),
            pages: self.style.map(|style| Style {
                look: style.look,
                color_scheme: style.color_scheme,
                ascii_art: style.ascii_art,
                title_emoji: style.title_emoji,
                ascii_title: style.ascii_title,
                css: style.css,
            }),
        };
        Ok((form, groups, looks))
    }
}

/// The parser's complaint, with the line it's about.
fn syntax(text: &str, err: &toml::de::Error) -> FileError {
    let line = err
        .span()
        .map(|span| text[..span.start.min(text.len())].matches('\n').count() + 1);
    let message = err.message().trim().to_owned();
    FileError::Syntax(match line {
        Some(line) => format!("line {line}: {message}"),
        None => message,
    })
}

/// A short, safe name for an event's file: its Bokmål title in lower-case ASCII, and the
/// year, as `julebord-2026.toml`.
pub fn file_name(details: &Details) -> String {
    let mut name = String::new();
    for c in details
        .title
        .own(details.lang)
        .chars()
        .flat_map(char::to_lowercase)
    {
        let c = match c {
            'æ' => "ae".into(),
            'ø' => "o".into(),
            'å' => "a".into(),
            c if c.is_ascii_alphanumeric() => c.to_string(),
            _ => "-".into(),
        };
        if !(c == "-" && (name.is_empty() || name.ends_with('-'))) {
            name.push_str(&c);
        }
    }
    let name = name.trim_end_matches('-');
    let name = if name.is_empty() { "event" } else { name };
    format!("{name}-{}.toml", details.starts_at.year())
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::db::event::tests::details_with_deadline;

    fn group(name: &str, max_party_size: i32) -> Group {
        Group {
            id: uuid::Uuid::nil(),
            event_id: uuid::Uuid::nil(),
            name: name.into(),
            max_party_size,
            link_nonce: 0,
            created_at: jiff::Timestamp::now(),
        }
    }

    #[test]
    fn an_event_goes_into_a_file_and_back() {
        let mut details = details_with_deadline();
        details.ends_at = Some(crate::testing::oslo(2054, 12, 13, 1, 0));
        details
            .description
            .set(Lang::EN_US, "Come one,\ncome all \"friends\"!");
        details.question.set(Lang::NB, "Hva tar du med?");
        details.question.set(Lang::EN, "What will you bring?");
        details.choices.set(Lang::NB, "Salat\nDessert");
        details.choices.set(Lang::EN, "Salad\nDessert");
        details
            .open_questions
            .set(Lang::NB, "Hvem kjører?\nNoe å hilse med?");
        details.offered = [Lang::NB, Lang::EN].into_iter().collect();
        let groups = [group("Climbing club", 2), group("Naboer", 4)];
        let qr = qr::Style {
            shape: Shape::Dots,
            color: "#b71c1c".into(),
            icon: Icon::Emoji,
            emoji: "🥂".into(),
        };
        let style = Style {
            look: Look::Christmas,
            color_scheme: Some(Theme::Dark),
            ascii_art: false,
            title_emoji: false,
            ascii_title: Some(Lettering::FineLine),
            css: ".title {\n  content: \"\\2014 ''' \";\n}".into(),
        };
        let file = EventFile::new(&details, &groups, &qr, &style);
        let toml = file.to_toml();
        assert!(toml.starts_with("# An Innby event"), "{toml}");
        assert!(
            toml.contains("apiVersion = \"innby/v1\"\nkind = \"Event\"\n"),
            "{toml}"
        );
        assert!(
            toml.contains("[title]\nnb = \"Julebord\"\nen = \"Christmas party\""),
            "{toml}"
        );
        assert!(toml.contains("\nlanguage = \"nb\"\n"), "{toml}");
        assert!(
            toml.contains("offered_in = [\n    \"nb\",\n    \"en\",\n]"),
            "{toml}"
        );
        assert!(
            toml.contains("starts = \"2054-12-12T19:00\"\nends = \"2054-12-13T01:00\"\n"),
            "{toml}"
        );
        assert!(
            toml.contains("[choices]\nnb = [\n    \"Salat\",\n    \"Dessert\",\n]"),
            "{toml}"
        );
        assert!(
            toml.contains(
                "[open_questions]\nnb = [\n    \"Hvem kjører?\",\n    \"Noe å hilse med?\",\n]"
            ),
            "{toml}"
        );
        assert!(
            toml.contains("[[groups]]\nname = \"Climbing club\""),
            "{toml}"
        );
        assert!(
            toml.contains("[qr]\nshape = \"dots\"\ncolor = \"#b71c1c\"\nicon = \"emoji\""),
            "{toml}"
        );
        assert!(
            toml.contains(
                "[style]\nlook = \"christmas\"\ncolor_scheme = \"dark\"\n\
                 ascii_art = false\ntitle_emoji = false\nascii_title = \"fine-line\"\ncss = "
            ),
            "{toml}"
        );
        assert_eq!(EventFile::parse(&toml).unwrap(), file);
        // A file that says nothing of the pictures or the emoji has them, one that says nothing of light or
        // dark has what suits the look, and one that names no letters has a plain title.
        let silent = toml
            .replace("ascii_art = false\n", "")
            .replace("title_emoji = false\n", "")
            .replace("color_scheme = \"dark\"\n", "")
            .replace("ascii_title = \"fine-line\"\n", "");
        let read = EventFile::parse(&silent).unwrap();
        let style_read = read.style.as_ref().unwrap();
        assert!(style_read.ascii_art && style_read.title_emoji);
        assert_eq!(style_read.color_scheme, None);
        assert_eq!(style_read.ascii_title, None);
        for unset in ["color_scheme =", "ascii_title ="] {
            assert!(!read.to_toml().contains(unset), "{unset}");
        }
        // Its comment names every look and kind of letters there is.
        let comment = toml.replace("\n# ", " ");
        let looks = Look::ALL.map(Look::code).join(", ");
        let letterings: Vec<_> = Lettering::all().map(Lettering::code).collect();
        for codes in [looks, letterings.join(", ")] {
            assert!(comment.contains(&format!("({codes})")), "{codes}");
        }

        let (form, lines, looks) = EventFile::parse(&toml).unwrap().into_form().unwrap();
        assert_eq!(lines, "Climbing club, 2\nNaboer, 4");
        let carried = Looks {
            qr: Some(qr),
            pages: Some(style),
        };
        assert_eq!(looks, carried);
        assert_eq!(form.details(jiff::Timestamp::now()).unwrap(), details);
    }

    #[test]
    fn a_file_needs_little() {
        let file = EventFile::parse(
            "apiVersion = \"innby/v1\"\nkind = \"Event\"\n\
             starts = \"2055-06-20T15:00\"\ntime_zone = \"Europe/Oslo\"\n\
             language = \"nb\"\ntitle = { nb = \"Sommerfest\" }\n[[groups]]\nname = \"Naboer\"",
        )
        .unwrap();
        assert_eq!(file.groups[0].max_party_size, 2);
        let (form, lines, looks) = file.into_form().unwrap();
        assert_eq!(looks, Looks::default());
        assert_eq!(
            form.details(jiff::Timestamp::now())
                .unwrap()
                .title
                .own(Lang::NB),
            "Sommerfest"
        );
        assert_eq!(lines, "Naboer, 2");
    }

    #[test]
    fn says_what_is_wrong_and_where() {
        let err = |text: &str| EventFile::parse(text).unwrap_err();
        let head = "apiVersion = \"innby/v1\"\nkind = \"Event\"\n";
        let FileError::Syntax(message) = err(&format!("{head}starts = \"x\"\ntitel = {{}}")) else {
            panic!()
        };
        assert!(
            message.starts_with("line 4:") && message.contains("titel"),
            "{message}"
        );
        assert!(matches!(err("not toml at all"), FileError::Syntax(_)));
        let wrong_language = EventFile::parse(&format!(
            "{head}starts = \"x\"\ntime_zone = \"y\"\ntitle = {{ nb = \"Fest\", de = \"Party\" }}"
        ))
        .unwrap()
        .into_form()
        .unwrap_err();
        assert_eq!(
            wrong_language,
            FileError::Language {
                field: "title",
                code: "de".into()
            }
        );
    }

    #[test]
    fn reads_only_the_format_and_kind_it_knows() {
        let file = |head: &str| {
            EventFile::parse(&format!(
                "{head}starts = \"2055-06-20T15:00\"\ntime_zone = \"Europe/Oslo\"\n\
                 title = {{ nb = \"Sommerfest\" }}"
            ))
        };
        assert!(file("apiVersion = \"innby/v1\"\nkind = \"Event\"\n").is_ok());
        assert_eq!(file("").unwrap_err(), FileError::Unversioned);
        assert_eq!(
            file("kind = \"Event\"\n").unwrap_err(),
            FileError::Unversioned
        );
        assert_eq!(
            file("apiVersion = \"innby/v2\"\nkind = \"Event\"\nnewThing = 1\n").unwrap_err(),
            FileError::Version("innby/v2".into())
        );
        assert_eq!(
            file("apiVersion = \"innby/v1\"\nkind = \"Guest\"\n").unwrap_err(),
            FileError::Kind("Guest".into())
        );
    }

    #[test]
    fn names_files_after_the_title_and_year() {
        let mut details = details_with_deadline();
        assert_eq!(file_name(&details), "julebord-2054.toml");
        details.title.set(Lang::NB, "  Sommerfest på Bygdøy! ");
        assert_eq!(file_name(&details), "sommerfest-pa-bygdoy-2054.toml");
        details.title.set(Lang::NB, "圣诞");
        assert_eq!(file_name(&details), "event-2054.toml");
    }
}
