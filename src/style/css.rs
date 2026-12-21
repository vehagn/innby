//! Checking a host's own CSS before it's kept. An event's page must load nothing from
//! elsewhere, or its guests' addresses, and when they looked, would reach whoever runs
//! that place. The Content Security Policy already stops a browser from doing so; this
//! says so to the host while they can still mend it, and stands behind the policy should
//! a browser get it wrong. It also refuses what would run on past the host's CSS or
//! change how Innby's own is read.
//!
//! It's a scan rather than a parser: CSS can only load through a few functions and
//! at-rules, so it's enough to find those reliably, which takes knowing where strings and
//! comments are and nothing about properties or selectors. Where a browser might read
//! something another way, it's refused: a backslash can spell `url` without its letters,
//! so outside quotes there are none.

/// The longest CSS an event may have, in characters: many times what one page needs, and
/// little to send with every first visit. The database checks it too.
pub const MAX_CHARS: usize = 20_000;

/// The at-rules allowed. The others load something (`@import`, `@font-face`), name
/// things for the whole page, or put rules in Innby's own layer (`@layer`), which would
/// let them outrank what an event may not change.
pub const AT_RULES: [&str; 4] = ["@media", "@supports", "@container", "@keyframes"];

/// Functions that fetch what they're given. Some take a plain string for an address, so
/// they're refused by name whatever is in them. Without the hyphens a name starts with:
/// `<!--url(` is a `url(` after an old comment's mark, which CSS skips.
const LOADERS: [&str; 5] = ["url", "src", "image", "image-set", "webkit-image-set"];

/// What's wrong with a host's CSS, and on which line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// Longer than `MAX_CHARS`.
    TooLong,
    /// A control character, which nobody types.
    Character { line: usize },
    /// A function that loads something, as `url()`.
    Loads { line: usize, function: String },
    /// An at-rule other than `AT_RULES`.
    AtRule { line: usize, rule: String },
    /// A backslash outside quotes.
    Backslash { line: usize },
    /// A bracket, quote or comment that isn't closed.
    Unclosed { line: usize, mark: String },
    /// A closing bracket that closes nothing, or not what's open.
    Unopened { line: usize, mark: char },
}

/// The host's CSS as it's kept, with a browser's line ends made plain and no space around
/// it, or what's wrong with it.
pub fn check(css: &str) -> Result<String, Problem> {
    let css = css.replace("\r\n", "\n").replace('\r', "\n");
    let css = css.trim();
    if css.chars().count() > MAX_CHARS {
        return Err(Problem::TooLong);
    }
    Scan::new(css).run()?;
    Ok(css.to_owned())
}

/// A character that can be in a name. Beyond ASCII, browsers differ on which can, so
/// none are taken to be: `×url(` is then read as a `url(`, as the strictest would.
fn in_name(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-' || c == '_'
}

struct Scan<'a> {
    rest: std::iter::Peekable<std::str::Chars<'a>>,
    line: usize,
    /// The brackets open now: what closes each, what opened it, and its line.
    open: Vec<(char, char, usize)>,
}

impl<'a> Scan<'a> {
    fn new(css: &'a str) -> Self {
        Self {
            rest: css.chars().peekable(),
            line: 1,
            open: Vec::new(),
        }
    }

    fn next(&mut self) -> Result<Option<char>, Problem> {
        let next = self.rest.next();
        match next {
            Some('\n') => self.line += 1,
            Some(c) if c.is_control() && c != '\t' => {
                return Err(Problem::Character { line: self.line });
            }
            _ => {}
        }
        Ok(next)
    }

    /// The rest of a name, lower-cased, since CSS takes either case.
    fn name(&mut self) -> String {
        let mut name = String::new();
        while let Some(c) = self.rest.next_if(|c| in_name(*c)) {
            name.push(c.to_ascii_lowercase());
        }
        name
    }

    fn run(mut self) -> Result<(), Problem> {
        while let Some(c) = self.next()? {
            let line = self.line;
            match c {
                '/' if self.rest.peek() == Some(&'*') => self.comment()?,
                '"' | '\'' => self.string(c)?,
                '\\' => return Err(Problem::Backslash { line }),
                '@' => {
                    let rule = format!("@{}", self.name());
                    if self.rest.peek() == Some(&'\\') {
                        return Err(Problem::Backslash { line });
                    }
                    if !AT_RULES.contains(&rule.as_str()) {
                        return Err(Problem::AtRule { line, rule });
                    }
                }
                '(' => self.open.push((')', c, line)),
                '[' => self.open.push((']', c, line)),
                '{' => self.open.push(('}', c, line)),
                ')' | ']' | '}' => match self.open.pop() {
                    Some((closes, ..)) if closes == c => {}
                    _ => return Err(Problem::Unopened { line, mark: c }),
                },
                c if in_name(c) => {
                    let name = format!("{}{}", c.to_ascii_lowercase(), self.name());
                    let loads = LOADERS.contains(&name.trim_start_matches('-'));
                    if loads && self.rest.peek() == Some(&'(') {
                        let function = format!("{name}()");
                        return Err(Problem::Loads { line, function });
                    }
                }
                _ => {}
            }
        }
        match self.open.pop() {
            Some((_, mark, line)) => Err(Problem::Unclosed {
                line,
                mark: mark.into(),
            }),
            None => Ok(()),
        }
    }

    /// Past a comment, whose `/` is read already.
    fn comment(&mut self) -> Result<(), Problem> {
        let unclosed = Problem::Unclosed {
            line: self.line,
            mark: "/*".into(),
        };
        self.next()?;
        let mut last = ' ';
        while let Some(c) = self.next()? {
            if last == '*' && c == '/' {
                return Ok(());
            }
            last = c;
        }
        Err(unclosed)
    }

    /// Past a string, whose opening quote is read already. It must end on its line, as a
    /// browser ends it there whether it's closed or not. A backslash is fine in here, as
    /// in `content: "\2014"`: what it spells stays text.
    fn string(&mut self, quote: char) -> Result<(), Problem> {
        let unclosed = Problem::Unclosed {
            line: self.line,
            mark: quote.into(),
        };
        loop {
            match self.next()? {
                Some(c) if c == quote => return Ok(()),
                Some('\\') => {
                    self.next()?;
                }
                None | Some('\n') => return Err(unclosed),
                Some(_) => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refused(css: &str) -> Problem {
        check(css).expect_err(css)
    }

    #[test]
    fn takes_css_that_loads_nothing() {
        for css in [
            "",
            ":root { --accent: #b71c1c; --bg: light-dark(#fffaf0, #1b1410) }",
            "/* The bar's colours */\n.card::before { content: \"it's \\2014 { url(\"; }",
            "@media (width < 30rem) { .hero { background: linear-gradient(red, blue) } }",
            "@supports (display: grid) { .names { display: grid } }",
            "@keyframes drift { to { transform: translate(calc(1rem * 2), 0) } }",
            "a[href^=\"/r/\"] { color: var(--accent-text) } .title-emoji { content: '🎄' }",
            // Not the function, only something named alike.
            ".url { color: red } .my-url(x) {} .url (a) {}",
        ] {
            assert_eq!(check(css).as_deref(), Ok(css));
        }
        // As a form sends it.
        assert_eq!(
            check("\r\na {\r\n}\r\n  ").as_deref(),
            Ok("a {\n}"),
            "line ends"
        );
    }

    #[test]
    fn refuses_what_would_load_something() {
        let loads = |line, function: &str| Problem::Loads {
            line,
            function: function.into(),
        };
        assert_eq!(
            refused("a {\n  background: url(https://evil.example/x.png) }"),
            loads(2, "url()")
        );
        for css in [
            "a { background: url(\"/r/x\") }",
            "a { background: URL( 'x' ) }",
            "a{background:red,url(x)}",
            "a { --x: url(x) }",
            // A browser may read these characters as part of a name, or not.
            "a { background: 5%url(x) }",
            "a { background: \u{d7}url(x) }",
            "a { background: 1e+url(x) }",
            "a { background: /**/url(x) }",
            "a { background: \"\"url(x) }",
            "@supports (background: url(x)) {}",
            "@media screen { a { background: url(x) } }",
        ] {
            assert_eq!(refused(css), loads(1, "url()"), "{css}");
        }
        for (css, function) in [
            ("a { background: image-set(\"x.png\" 1x) }", "image-set()"),
            (
                "a { background: -webkit-image-set(\"x\" 1x) }",
                "-webkit-image-set()",
            ),
            ("a { background: image(\"x.png\") }", "image()"),
            ("a { background: src(\"x.png\") }", "src()"),
            ("a { cursor: src(var(--x)) }", "src()"),
            // An old comment's mark, which a browser skips, and then the function.
            ("<!--url(x) {}", "--url()"),
        ] {
            assert_eq!(refused(css), loads(1, function), "{css}");
        }
    }

    #[test]
    fn refuses_other_at_rules() {
        for (css, rule) in [
            ("@import \"https://evil.example/x.css\";", "@import"),
            ("@IMPORT 'x';", "@import"),
            ("a {}\n@font-face { src: local(x) }", "@font-face"),
            ("@layer site { footer { display: none } }", "@layer"),
            ("@namespace \"x\";", "@namespace"),
            ("@charset \"utf-7\";", "@charset"),
            ("@property --light { inherits: false }", "@property"),
            ("@ media {}", "@"),
        ] {
            let Problem::AtRule { rule: found, .. } = refused(css) else {
                panic!("{css}");
            };
            assert_eq!(found, rule, "{css}");
        }
    }

    #[test]
    fn refuses_a_backslash_that_could_spell_either() {
        for css in [
            "a { background: \\75 rl(x) }",
            "a { background: u\\72l(x) }",
            "@\\69mport 'x';",
        ] {
            assert_eq!(refused(css), Problem::Backslash { line: 1 }, "{css}");
        }
    }

    #[test]
    fn refuses_what_does_not_end() {
        let unclosed = |line, mark: &str| Problem::Unclosed {
            line,
            mark: mark.into(),
        };
        assert_eq!(refused("a {\n  color: red;"), unclosed(1, "{"));
        // The bracket that closes the wrong one is where the host will look.
        assert_eq!(
            refused("a {}\nb { color: rgb(1 2 3 }"),
            Problem::Unopened { line: 2, mark: '}' }
        );
        assert_eq!(refused("a {}\n/* and so on"), unclosed(2, "/*"));
        assert_eq!(refused("/*/ a {}"), unclosed(1, "/*"));
        assert_eq!(
            refused("a { content: \"x }\n b { background: url(x) }"),
            unclosed(1, "\"")
        );
        assert_eq!(refused("a { content: 'x\\"), unclosed(1, "'"));
        assert_eq!(refused("a {}\n}"), Problem::Unopened { line: 2, mark: '}' });
        assert_eq!(refused("a[b) {}"), Problem::Unopened { line: 1, mark: ')' });
    }

    #[test]
    fn refuses_control_characters_and_too_much() {
        assert_eq!(refused("a {}\n\0"), Problem::Character { line: 2 });
        assert_eq!(refused("a {}\u{c}b {}"), Problem::Character { line: 1 });
        assert!(check(&"é".repeat(MAX_CHARS)).is_ok());
        assert_eq!(refused(&"é".repeat(MAX_CHARS + 1)), Problem::TooLong);
    }
}
