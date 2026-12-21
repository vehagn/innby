//! An event's title as ASCII art, of the kind called high ASCII: heavy, jagged letters of
//! blocks, with spikes, that drip and fade out, as on the bulletin boards of the 1990s.
//! `art` sets the title in such characters, and `svg` draws them. They're not sent as text,
//! since some phones' fonts lack them, or make them wider or narrower than each other, and
//! the letters fall apart.

use std::{collections::HashMap, fmt::Write, ops::RangeInclusive, sync::LazyLock};

/// How wide the art is, in characters: at least so many that a short title isn't huge,
/// and at most what still reads on a phone.
const COLUMNS: RangeInclusive<usize> = 64..=210;
const MAX_LINES: usize = 3;

/// How many rows a letter has: two for its spikes, six for its body, and three for what
/// drips from it.
const LETTER: usize = 11;

/// How many of them a line shares with the next one, whose spikes stand among its drips.
const SHARED: usize = 2;

/// Between words, besides the empty column each letter ends with.
const SPACE: &str = "....";

/// The letters, side by side, `.` being a gap. Characters that look alike share one.
const ALPHABET: &str = r##"
A          B         C         D         E        F        G
........▄. ......... .......▄. ......... .......▄ .......▄ .......▄.
.......▄█. ▄........ .......██ ▄........ ▄......█ ▄......█ .......██
..▄██▀▀███ ███▀▀██▄. .▄███▀▀▀█ ███▀██▄.. ███▀▀▀▀▀ ███▀▀▀▀▀ .▄███▀▀▀█
.▄██▓..███ ███...██▓ ▄██▓....▀ ███..▀██▄ ███..... ███..... ▄██▓....▀
.███...██▓ ██▓..▄█▀. ███...... ██▓...██▓ ██▓..▄.. ██▓..▄.. ███......
▄██▓▄█▀██▓ ██▓█▀██▄. ██▓...... ██▓...██▓ ██▓██▀.. ██▓██▀.. ██▓..▀███
███▀▀..██▒ ██▒...██▓ ██▒.....▄ ██▒...██▒ ██▒▀...▄ ██▒▀.... ██▒...██▓
██▓....█▓░ █▓░..▄██▀ ▀██▄▄▄▄██ █▓░..▄█▓░ █▓▄▄▄▄██ █▓░..... ▀██▄▄▄██▒
█▒.....▓▒. ▓█▀▀▀▀▀.. ..▀▀▀█▓▀. ▓█▄██▀▀.. ▓▀▀▀▀▓▀. █▒...... ..▀▀▀▀█▓░
░......▒.. ░.....░.. .....▒... ░.▀...... ▒....░.. ▓....... ......▓..
.......░.. ......... .....░... ......... ░....... ░....... ......░..

H         I   J        K          L        M            N
▄........ .▄. .......▄ ........▄. ........ ▄........... .........▄
█▄.....▄. ▄█. .....▄▄█ ▄.....▄█▀. ▄....... █▄.......▄▄. ▄......▄▄█
███...███ ███ .....███ ███..██▀.. ███..... ████▄..▄████ ████▄..███
███...███ ███ .....███ ███▄██▀... ███..... ███▀█▄▄█▀███ ███▀█▄.███
██▓..▄██▓ ██▓ .....██▓ █████▄.... ██▓..... ██▓.▀██▀.██▓ ██▓.▀█▄██▓
██▓██▀██▓ ██▓ .....██▓ ██▓▀██▄... ██▓..... ██▓..▀▀..██▓ ██▓..▀███▓
██▒▀..██▒ ██▒ ▄....██▒ ██▒..██▄.. ██▒....▄ ██▒......██▒ ██▒...▀██▒
█▓░...█▓░ █▓░ ██▄▄▄█▓░ █▓░...██▓. █▓▄▄▄▄██ █▓░......█▓░ █▓░....█▓░
█▒....▓▒. █▒. .▀▀██▀.. █▒.....██▄ ▀▀▀▀▀▓▀▀ █▒.......▓▒. █▒.....▓▒.
▓.....▒.. ▓.. ...░.... ▓.......▀▓ .....▒.. ▓........▒.. ▓......▒..
░........ ░.. ........ ░........░ .....░.. ░........... ░.........

O         P         Q         R          S         T         U
......... ......... ......... .......... .......▄. ........▄ .........
......... ▄........ ......... ▄......... .......██ ▄.......█ ▄.....▄..
.▄███▀█▄. ███▀▀██▄. .▄███▀█▄. ███▀▀██▄.. .▄██▀▀▀▀█ ██▀▀███▀▀ ███...███
▄██▓..██▓ ███...██▓ ▄██▓..██▓ ███...██▓. ▄██▓....▀ ▀...███.. ███...███
███...██▓ ██▓...██▓ ███...██▓ ██▓..▄██▀. ▀███▄▄... ....██▓.. ██▓...██▓
██▓...██▓ ██▓▄▄██▀. ██▓...██▓ ██▓▄██▀... ..▀▀███▄. ....██▓.. ██▓...██▓
██▒...██▒ ██▒▀▀▀... ██▒.▄.██▒ ██▒▀██▄... ▄....▀██▓ ....██▒.. ██▒...██▒
▀██▄.▄█▓░ █▓░...... ▀██▄▀██▓░ █▓░..██▓.. ██▄▄▄▄██▒ ....█▓░.. ▀██▄▄▄██▒
..▀███▀.. █▒....... ..▀██▀██▄ ▓▒....██▄. .▀██▓▀▀▒. ....█▒... ..▀▀▀▀█▓░
....▓.... ▓........ .......▀▓ ▒......▀█▓ ...▒░.... ....▓.... ......▒..
....░.... ░........ ........░ ░.......░. ...░..... ....░.... ......░..

V         W            X         Y         Z         Æ              Ø
......... ...........▄ ........▄ .......▄. ▄........ .............▄ .........▄.
▄.....▄.. ▄........▄▄█ ▄.....▄█▀ ▄......█▄ █.......▄ .......▄.....█ ........▄▀.
███...███ ███......███ ██▄..██▀. ██▄...▄██ ▀▀▀▀▀▀███ ..▄██▀▀███▀▀▀▀ .▄███▀███..
███...███ ███......███ .▀██▄█▀.. ▀██▄..██▓ .....▄██▀ .▄██▓..███.... ▄██▓..▄▀██▓
██▓...██▓ ██▓..▄▄..██▓ ...███... .▀██▄██▀. ...▄██▀.. .███...██▓..▄. ███..▄▀.██▓
▀██▄..██▓ ██▓.▄██▄.██▓ .▄███▄... ...███▀.. .▄██▀.... ▄██▓▄█▀██▓██▀. ██▓.▄▀..██▓
.▀██..██▒ ██▒▄█▀▀█▄██▒ ▄██▀██▄.. ...██▒... ▄██▀....▄ ███▀▀..██▒▀..▄ ██▒▄▀...██▒
..▀██▄█▓░ ████▀..▀██▓░ ██▒..██▓. ...█▓░... ███▄▄▄▄██ ██▓....█▓▄▄▄██ ▀██▀..▄██▓░
....██▒.. ██▀.....█▒.. █▒....██▄ ...█▒.... ▀▀▀▀▓▀▀▀▀ █▒.....▓▀▀▓▀▀. ▄▀▀███▀▀...
....▓.... ▓.......▓... ▓......▀▓ ...▓..... ....▒.... ░......▒..░... ▀...▓......
....░.... ░........... ░.......░ ...░..... ....░.... .......░...... ....░......

Œ              Þ         ĐÐ         Ŋ          Ŧ         Ł         0        1
.............▄ ▄........ .......... .........▄ ........▄ ......... ........ ...▄.
.............█ █▄....... .▄........ ▄......▄▄█ ▄.......█ .▄....... ........ ..▄█.
.▄███▀▀███▀▀▀▀ ███...... .███▀██▄.. ████▄..███ ██▀▀███▀▀ .███..... .▄██▀█▄. ▄▀███
▄██▓...███.... ███▀▀██▄. .███..▀██▄ ███▀█▄.███ ▀...███.. .███.▄... ▄██..██▓ ..███
███....██▓..▄. ██▓...██▓ ▄███▄▄.██▓ ██▓.▀█▄██▓ ..▄▄██▓▄. .███▀▀... ███..██▓ ..██▓
██▓....██▓██▀. ██▓...██▓ ▀██▓▀..██▓ ██▓..▀███▓ .▀▀▀██▓▀. ▄██▓..... ██▓..██▓ ..██▓
██▒....██▒▀..▄ ██▒▄▄██▀. .██▒...██▒ ██▒...▀██▒ ....██▒.. ▀██▒....▄ ██▒..██▒ ..██▒
▀██▄.▄▄█▓▄▄▄██ █▓░▀▀▀... .█▓░..▄█▓░ █▓░....█▓▒ ....█▓░.. .█▓▄▄▄▄██ ▀██▄▄█▓░ ..█▓░
..▀██▀▀▀▀▀▓▀▀. █▒....... .▓█▄██▀▀.. █▒...▄▄█▓. ....█▒... .▀▀▀▀▀▓▀▀ ..▀██▀.. ..█▒.
....▓.....▒... ▓........ .░.▀...... ▓....▀██▀. ....▓.... ......▒.. ....▓... ..▓..
....░.....░... ░........ .......... ░......░.. ....░.... ......░.. ....░... ..░..

2         3         4         5        6         7         8         9
......... ......... .......▄. .......▄ .......▄. ▄........ ......... .........
......... ......... ▄.....▄█. ▄......█ .......█. █.......▄ ......... .........
▄██▀▀██▄. ▄██▀▀██▄. ███...███ ███▀▀▀▀▀ .▄███▀▀▀. ▀▀▀▀▀▀███ .▄███▀█▄. .▄███▀█▄.
▀....▀██▓ ▀.....██▓ ███...███ ███..... ▄██▓..... .....▄██▀ ███...██▓ ███...██▓
.....▄██▓ ...▄▄██▀. ██▓...██▓ ▀▀███▄▄. ███▄▄▄▄.. ....▄██▀. ▀██▄.▄██▀ ██▓...██▓
...▄██▀.. ...▀▀██▄. ▀██▄▄▄██▓ .....██▓ ██▓▀▀▀██▄ ...▄██▓.. .▄█████▄. ▀██▄▄▄██▓
.▄██▀...▄ ▄.....██▓ ..▀▀▀▀██▒ ▄....██▒ ██▒...██▓ ...██▓... ██▓...██▒ ..▀▀▀▀██▒
███▄▄▄▄██ ██▄▄▄▄██▒ ......█▓░ ██▄▄▄█▓░ ▀██▄.▄█▓░ ...█▓░... ▀██▄.▄█▓░ ......█▓░
▀▀▀▀▓▀▀▀▀ .▀██▓▀▀▒. ......█▒. .▀▀██▀.. ..▀███▀.. ...█▒.... ..▀███▀.. ......█▒.
....▒.... ...▒░.... ......▓.. ...▓.... ....▓.... ...▓..... ....▓.... ......▓..
....░.... ...░..... ......░.. ...░.... ....░.... ...░..... ....░.... ......░..

-‐‑–—  .   …           ,   :   ;   !   ?
...... ... ........... ... ... ... ..▄ .........
...... ... ........... ... ... ... .▄█ .........
...... ... ........... ... ... ... ███ ▄██▀▀██▄.
...... ... ........... ... ▄▄▄ ▄▄▄ ███ ▀....▀██▓
.▄▄▄▄█ ... ........... ... ██▓ ██▓ ██▓ ....▄██▀.
▀▀▀▀.. ... ........... ... ▀▀. ▀▀. █▓. ...██▓...
...... ▄▄▄ ▄▄▄.▄▄▄.▄▄▄ ▄▄▄ ▄▄▄ ▄▄▄ ▀.. ...▀.....
...... ██▒ ██▒.██▒.██▒ ██▓ ██▒ ██▓ ██▓ ...██▓...
...... ▀▓. ▀▓..▀▓..▀▓. .█▒ ▀▓. .█▒ ▀▒. ...▀▒....
...... .▒. .▒.......▒. ▄▀. .▒. ▄▀. .░. ....░....
...... .░. .░......... ... .░. ... ... .........

'’‘`´ "“”„   «        »        (     )     /        |
...   ...... ........ ........ ....▄ ▄.... .......▄ ▄..
.▄▄   .▄▄.▄▄ ........ ........ ..▄█▀ ▀█▄.. ......▄█ █▄.
.██   .██.██ ........ ........ .▄██. .▀██. .....██▀ ███
▄█▀   ▄█▀▄█▀ ...▄...▄ ▄...▄... ▄██▓. ..███ ....██▓. ███
▀..   ▀..▀.. .▄█▀.▄█▀ ▀█▄.▀█▄. ███.. ..███ ...██▓.. ██▓
...   ...... ██▄.██▄. .▄██.▄██ ██▓.. ..██▓ ..██▓... ██▓
...   ...... .▀█▄.▀█▄ ▄█▀.▄█▀. ██▒.. ..██▒ .██▒.... ██▒
...   ...... ...▀...▀ ▀...▀... ▀█▓▄. .▄█▓░ ██▒..... █▓░
...   ...... ........ ........ .▀██. .██▀. █▒...... █▒.
...   ...... ........ ........ ...▀▄ ▄▀... ▓....... ▓..
...   ...... ........ ........ ....░ ░.... ░....... ░..

·•  &           +        =       *       #           @            %
... ........... ........ ....... ....... ........... ............ ..........
... ........... ........ ....... ....... ...▄....▄.. ............ ..........
... ..▄██▀█▄... ........ ....... █▄.█.▄█ ..▄██..▄██. ..▄██▀▀██▄.. ▄█▄.....▄█
... .███..██▓.. ...▄▄... ....... .▀███▀. ▄▄██▓▄▄██▓▄ ▄██▀....▀██▄ █▓█...▄█▀.
▄▄▄ .▀██▄██▀... ...██... ██████▓ ▄█▀█▀█▄ ▀▀██▓▀▀██▓▀ ██▓.▄██▀█▄██ ▀█▀.▄█▀...
██▓ .▄███▀..▄█▄ ▄▄▄██▄▄▄ ....... ▀..▀..▀ ..██▒..██▒. ██▓.██▓.█▓██ ..▄█▀.....
▀▀. ███▀██▄██▀. ▀▀▀██▀▀▀ ██████▒ ....... ▄▄██▄▄▄██▄. ██▒.▀██▀▀█▀▀ ▄█▀..▄█▄..
... ▀██▄▄▄███▄. ...█▓... ....... ....... ▀██▓▀▀██▓▀. ▀██▄.....▄▄. ▀....█▓█..
... ..▀▀▓▀▀.▀█▓ ...▒.... ....... ....... .█▒...█▒... ..▀▀█████▀.. .....▀█▀..
... ....▒.....░ ........ ....... ....... .▓....▓.... ......▓..... ..........
... ....░...... ........ ....... ....... .░....░.... ......░..... ..........
"##;

/// The rows of each character's letter.
static LETTERS: LazyLock<HashMap<char, [&str; LETTER]>> = LazyLock::new(|| {
    let mut letters = HashMap::new();
    for band in ALPHABET.trim().split("\n\n") {
        let lines: Vec<Vec<_>> = band
            .lines()
            .map(|l| l.split_whitespace().collect())
            .collect();
        for (column, characters) in lines[0].iter().enumerate() {
            let rows = std::array::from_fn(|row| lines[row + 1][column]);
            letters.extend(characters.chars().map(|c| (c, rows)));
        }
    }
    letters
});

/// What stands above a letter, in place of its spikes.
struct Mark {
    blocks: [&'static str; 2],
    /// The character that puts it on the letter before, as a Mac may write an `å`.
    alone: char,
    /// The letters that are one character with it, and the same letters without it.
    with: &'static str,
    without: &'static str,
}

static MARKS: [Mark; 7] = [
    Mark {
        blocks: ["▄▀▀▄", "▀▄▄▀"],
        alone: '\u{30a}',
        with: "ÅŮ",
        without: "AU",
    },
    Mark {
        blocks: ["██.██", "▀▒.▀▒"],
        alone: '\u{308}',
        with: "ÄËÏÖÜŸ",
        without: "AEIOUY",
    },
    Mark {
        blocks: ["..▄██", ".▀▀.."],
        alone: '\u{301}',
        with: "ÁÉÍÓÚÝĆŃŚŹ",
        without: "AEIOUYCNSZ",
    },
    Mark {
        blocks: ["██▄..", "..▀▀."],
        alone: '\u{300}',
        with: "ÀÈÌÒÙ",
        without: "AEIOU",
    },
    Mark {
        blocks: [".▄██▄.", "▀▀..▀▀"],
        alone: '\u{302}',
        with: "ÂÊÎÔÛ",
        without: "AEIOU",
    },
    Mark {
        blocks: ["██▄▄██", "..▀▀.."],
        alone: '\u{30c}',
        with: "ČĎĚŇŘŠŤŽ",
        without: "CDENRSTZ",
    },
    Mark {
        blocks: ["▄██▄▄█", "▀..▀▀."],
        alone: '\u{303}',
        with: "ÃÑÕ",
        without: "ANO",
    },
];

impl Mark {
    /// A letter without its mark, and the mark, if it's one that has any.
    fn off(letter: char) -> (char, Option<&'static Self>) {
        MARKS
            .iter()
            .find_map(|mark| {
                let place = mark.with.chars().position(|with| with == letter)?;
                Some((mark.without.chars().nth(place)?, Some(mark)))
            })
            .unwrap_or((letter, None))
    }
}

/// The title drawn as an SVG, in the colour of the text around it, for a page that says
/// it in words too. Nothing if it can't be: it's too long, or has a letter there's no
/// drawing of.
pub fn draw(title: &str) -> Option<String> {
    art(title).map(|art| svg(&art))
}

/// Rows of characters, as many as a letter has.
type Rows = [String; LETTER];

/// The title in lines of letters, each as wide as the next.
fn art(title: &str) -> Option<Vec<Rows>> {
    let words: Vec<Rows> = title.split_whitespace().map(word).collect::<Option<_>>()?;
    // A word that was only an emoji is gone.
    let words: Vec<Rows> = words
        .into_iter()
        .filter(|word| !word[0].is_empty())
        .collect();
    let widths: Vec<usize> = words.iter().map(|word| word[0].chars().count()).collect();
    let mut rest = words.as_slice();
    let mut lines: Vec<Rows> = wrap(&widths)?
        .into_iter()
        .map(|count| {
            let (line, after) = rest.split_at(count);
            rest = after;
            std::array::from_fn(|row| {
                let words: Vec<&str> = line.iter().map(|word| word[row].as_str()).collect();
                words.join(SPACE).replace('.', " ")
            })
        })
        .collect();
    let widest = lines.iter().map(|line| line[0].chars().count()).max()?;
    let columns = widest.max(*COLUMNS.start());
    for row in lines.iter_mut().flatten() {
        *row = format!("{row:^columns$}");
    }
    Some(lines)
}

/// A word in block letters, or nothing if there's no drawing of one of its letters.
fn word(text: &str) -> Option<Rows> {
    let mut rows = Rows::default();
    let mut characters = text
        .chars()
        .filter(|c| !is_picture(*c))
        .flat_map(char::to_uppercase)
        .peekable();
    while let Some(character) = characters.next() {
        let (letter, mark) = Mark::off(character);
        let alone = |c: &char| MARKS.iter().find(|mark| mark.alone == *c);
        let mark = mark.or_else(|| {
            let mark = characters.peek().and_then(alone);
            characters.next_if(|_| mark.is_some());
            mark
        });
        let mut letter = *LETTERS.get(&letter)?;
        if let Some(mark) = mark {
            letter[..2].copy_from_slice(&mark.blocks);
        }
        // An `Í` is as wide as its mark.
        let width = letter.iter().map(|row| row.chars().count()).max()?;
        for (row, blocks) in rows.iter_mut().zip(letter) {
            let _ = write!(row, "{blocks:.^width$}.");
        }
    }
    Some(rows)
}

/// Whether it's an emoji, or a part of one. They're left out, as the title's own are:
/// there's no drawing a cake in a few rows of blocks.
fn is_picture(character: char) -> bool {
    matches!(character,
        '\u{200d}' | '\u{20e3}' | '\u{fe0e}' | '\u{fe0f}'
        | '\u{2300}'..='\u{23ff}'
        | '\u{25a0}'..='\u{27bf}'
        | '\u{2b00}'..='\u{2bff}'
        | '\u{1f000}'..='\u{1faff}'
        | '\u{e0020}'..='\u{e007f}')
}

/// How many words go on each line, in as few columns as take no more than `MAX_LINES`;
/// nothing if there are none, or that's more columns than fit.
fn wrap(widths: &[usize]) -> Option<Vec<usize>> {
    if widths.is_empty() {
        return None;
    }
    COLUMNS.into_iter().find_map(|columns| {
        let (mut lines, mut left) = (Vec::new(), 0);
        for width in widths {
            match (
                lines.last_mut(),
                usize::checked_sub(left, SPACE.len() + width),
            ) {
                (Some(words), Some(room)) => {
                    *words += 1;
                    left = room;
                }
                _ => {
                    lines.push(1);
                    left = columns.checked_sub(*width)?;
                }
            }
        }
        (lines.len() <= MAX_LINES).then_some(lines)
    })
}

/// How much of a shade is ink: the length of its lines, and of the gaps between them. An
/// old screen would show it so, and dots would take a page many more of them.
const SHADES: [(char, &str); 3] = [('▓', ".35 .15"), ('▒', ".25 .25"), ('░', ".13 .37")];

/// What a line of letters is drawn in: the colour of the text around it, giving way to the
/// look's own from the middle of the letters and down, in ten lines like those of the
/// shades. Two stops at the same place make an edge, and their colours are the
/// stylesheet's (`.art-ink`).
static INK: LazyLock<String> = LazyLock::new(|| {
    let mut ink = String::from(concat!(
        r#"<linearGradient id="art-ink" class="art-ink" gradientUnits="userSpaceOnUse""#,
        r#" x2="0" y1="9" y2="14">"#
    ));
    for line in 0..10 {
        let (start, edge) = (line * 100, line * 90 + 95);
        for stop in [start, edge, edge, start + 100] {
            let _ = write!(ink, r#"<stop offset="{}"/>"#, f64::from(stop) / 1000.0);
        }
    }
    ink + "</linearGradient>"
});

/// The lines of letters as a drawing, in which a character is a square wide and two high.
fn svg(lines: &[Rows]) -> String {
    /// From the top of one line to the top of the next.
    const STEP: usize = 2 * (LETTER - SHARED);
    let columns = lines[0][0].chars().count();
    let height = STEP * lines.len() + 2 * SHARED;
    let mut svg = format!(
        r#"<svg viewBox="0 0 {columns} {height}" aria-hidden="true">{}"#,
        *INK
    );
    for (line, rows) in lines.iter().enumerate() {
        let rows = rows.each_ref().map(|row| row.chars().collect::<Vec<_>>());
        let _ = write!(svg, r#"<g transform="translate(0 {})">"#, line * STEP);
        for (shade, lines) in SHADES {
            // Down the middle of its column.
            let mut path = Path::from("M.5 0");
            for x in 0..columns {
                let mut y = 0;
                let column = rows.each_ref().map(|row| row[x]);
                for run in column.chunk_by(|a, b| a == b) {
                    if run[0] == shade {
                        path.go((x, y));
                        path.down(run.len() * 2);
                    }
                    y += run.len() * 2;
                }
            }
            let _ = write!(
                svg,
                r#"<path stroke="url(#art-ink)" stroke-dasharray="{lines}" d="{}"/>"#,
                path.data
            );
        }
        let mut path = Path::from("");
        let halves = rows.iter().flat_map(|row| {
            let half = |half| row.iter().map(|c| *c == '█' || *c == half).collect();
            [half('▀'), half('▄')]
        });
        for (corner, (width, height)) in rectangles(halves.collect()) {
            path.go(corner);
            let _ = write!(path.data, "h{width}");
            path.down(height);
            let _ = write!(path.data, "h-{width}");
        }
        let _ = write!(svg, r#"<path fill="url(#art-ink)" d="{}"/></g>"#, path.data);
    }
    svg + "</svg>"
}

/// A place in the drawing, or a size: across, and down.
type Point = (usize, usize);

/// The squares that are filled as rectangles, by their upper left corner and their size:
/// each is as wide as it can be, and then as high. They're far fewer than the squares.
fn rectangles(mut filled: Vec<Vec<bool>>) -> Vec<(Point, Point)> {
    let mut found = Vec::new();
    for y in 0..filled.len() {
        let mut x = 0;
        while let Some(gap) = filled[y][x..].iter().position(|filled| *filled) {
            x += gap;
            let width = filled[y][x..].iter().take_while(|filled| **filled);
            let across = x..x + width.count();
            let rows = filled[y..].iter();
            let height = rows.take_while(|row| row[across.clone()].iter().all(|filled| *filled));
            let height = height.count();
            for row in &mut filled[y..y + height] {
                row[across.clone()].fill(false);
            }
            found.push(((x, y), (across.len(), height)));
        }
    }
    found
}

/// An SVG path, each piece of it placed from where the last one ended, which takes fewer
/// digits.
struct Path {
    data: String,
    at: Point,
}

impl Path {
    fn from(start: &str) -> Self {
        Self {
            data: start.to_owned(),
            at: (0, 0),
        }
    }

    fn go(&mut self, to: Point) {
        let across = to.0.cast_signed() - self.at.0.cast_signed();
        let down = to.1.cast_signed() - self.at.1.cast_signed();
        let _ = write!(self.data, "m{across} {down}");
        self.at = to;
    }

    fn down(&mut self, by: usize) {
        let _ = write!(self.data, "v{by}");
        self.at.1 += by;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Draws the title, and checks that every character of its art is in the drawing.
    fn drawn(title: &str) -> String {
        let svg = draw(title).unwrap_or_else(|| panic!("{title} can't be drawn"));
        let art = art(title).unwrap().concat().concat();
        let count = |character| art.chars().filter(|c| *c == character).count();
        let number = |text: &str| {
            let digits = text.split(|c: char| !c.is_ascii_digit()).next().unwrap();
            digits.parse::<usize>().unwrap()
        };
        // How much ink there is, in squares.
        let (mut shades, mut blocks) = ([0; 3], 0);
        for path in svg.split("<path ").skip(1) {
            let (_, data) = path.split_once(" d=\"").unwrap();
            let (data, _) = data.split_once('"').unwrap();
            let shade = |(_, lines): &(char, &str)| path.contains(&format!("\"{lines}\""));
            if let Some(shade) = SHADES.iter().position(shade) {
                shades[shade] += data.split('v').skip(1).map(number).sum::<usize>();
            } else {
                let rectangles = data.split('m').skip(1).map(|rectangle| {
                    let (_, size) = rectangle.split_once('h').unwrap();
                    number(size) * number(size.split_once('v').unwrap().1)
                });
                blocks += rectangles.sum::<usize>();
            }
        }
        assert_eq!(shades, SHADES.map(|(shade, _)| 2 * count(shade)), "{title}");
        let squares = 2 * count('█') + count('▀') + count('▄');
        assert_eq!(blocks, squares, "{title}");
        svg
    }

    #[test]
    fn sets_a_title_in_letters_that_drip() {
        let expected = "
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
        let art = art("Blå jul").unwrap();
        let lines: Vec<_> = art[0].iter().map(|line| line.trim_end()).collect();
        assert_eq!(lines.join("\n"), expected[1..]);
        // The same with the ring as a character of its own, and emoji around it.
        let same = super::art("🎄 Bla\u{30a} jul ❤️");
        assert_eq!(same, Some(art));
    }

    #[test]
    fn draws_blocks_and_shades() {
        assert_eq!(
            drawn("i"),
            format!(
                concat!(
                    r#"<svg viewBox="0 0 64 22" aria-hidden="true">{}"#,
                    r#"<g transform="translate(0 0)">"#,
                    r#"<path stroke="url(#art-ink)" stroke-dasharray=".35 .15" d="M.5 0m30 18v2m1 -6v2m1 -8v4"/>"#,
                    r#"<path stroke="url(#art-ink)" stroke-dasharray=".25 .25" d="M.5 0m31 16v2m1 -6v2"/>"#,
                    r#"<path stroke="url(#art-ink)" stroke-dasharray=".13 .37" d="M.5 0m30 20v2m2 -8v2"/>"#,
                    r#"<path fill="url(#art-ink)" d="m31 1h1v13h-1m-1 -11h1v15h-1m2 -14h1v4h-1"/>"#,
                    "</g></svg>"
                ),
                *INK
            )
        );
    }

    #[test]
    fn has_the_letters_a_title_needs() {
        for (character, rows) in LETTERS.iter() {
            let width = rows[0].chars().count();
            for row in rows {
                assert_eq!(row.chars().count(), width, "{character}: {row}");
                assert!(row.chars().all(|c| "█▀▄▓▒░.".contains(c)), "{character}");
            }
        }
        for mark in &MARKS {
            assert_eq!(mark.with.chars().count(), mark.without.chars().count());
            let [above, below] = mark.blocks.map(|row| row.chars().count());
            assert_eq!(above, below);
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
            for word in text.split(' ') {
                drawn(word);
            }
        }
    }

    #[test]
    fn breaks_a_title_into_lines_a_phone_shows() {
        for (title, lines, columns) in [
            ("Fest!", 1, 64),
            ("Christmas party", 2, 89),
            ("Sommerfest på Huk", 2, 104),
            (
                "Kari og Olas store sommerfest på hytta i Hallingdal 2026",
                3,
                184,
            ),
        ] {
            let art = art(title).unwrap();
            assert_eq!(art.len(), lines, "{title}");
            for row in art.iter().flatten() {
                assert_eq!(row.chars().count(), columns, "{title}");
            }
            // Pages with a guest's link aren't compressed, so it can't weigh them down.
            assert!(drawn(title).len() < 12_000, "{title}");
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
            assert_eq!(draw(title), None, "{title}");
        }
    }
}
