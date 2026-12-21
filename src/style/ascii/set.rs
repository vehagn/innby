//! Puts a title together from a lettering's letters, in as many lines as it needs to be
//! read on a phone.

use std::collections::HashMap;

use super::{Design, Fill, Rows, halves};

const MAX_LINES: usize = 3;

/// What a letters file has where there's nothing, so each row of a letter is one word.
pub const GAP: char = '·';

/// The letters of a file, each as its rows.
pub struct Letters(HashMap<char, Vec<&'static str>>);

/// What stands above a letter.
pub struct Mark {
    /// What it's called in a letters file, which is itself.
    pub sign: char,
    /// The character that puts it on the letter before, as a Mac may write an `å`.
    alone: char,
    /// The letters that are one character with it, and the same letters without it.
    pub with: &'static str,
    pub without: &'static str,
}

pub const MARKS: [Mark; 7] = [
    Mark {
        sign: '°',
        alone: '\u{30a}',
        with: "ÅŮ",
        without: "AU",
    },
    Mark {
        sign: '¨',
        alone: '\u{308}',
        with: "ÄËÏÖÜŸ",
        without: "AEIOUY",
    },
    Mark {
        sign: '´',
        alone: '\u{301}',
        with: "ÁÉÍÓÚÝĆŃŚŹ",
        without: "AEIOUYCNSZ",
    },
    Mark {
        sign: '`',
        alone: '\u{300}',
        with: "ÀÈÌÒÙ",
        without: "AEIOU",
    },
    Mark {
        sign: '^',
        alone: '\u{302}',
        with: "ÂÊÎÔÛ",
        without: "AEIOU",
    },
    Mark {
        sign: 'ˇ',
        alone: '\u{30c}',
        with: "ČĎĚŇŘŠŤŽ",
        without: "CDENRSTZ",
    },
    Mark {
        sign: '~',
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

impl Letters {
    /// Reads a letters file: bands of letters side by side, a blank line between them, each
    /// with its characters above it. Characters that look alike share a letter.
    pub fn read(file: &'static str) -> Self {
        let mut letters = HashMap::new();
        for band in file.trim().split("\n\n") {
            let mut lines = band.lines().map(str::split_whitespace);
            let names: Vec<&str> = lines.next().into_iter().flatten().collect();
            let mut found = vec![Vec::new(); names.len()];
            for line in lines {
                for (letter, row) in found.iter_mut().zip(line) {
                    letter.push(row);
                }
            }
            for (names, letter) in names.into_iter().zip(found) {
                letters.extend(names.chars().map(|name| (name, letter.clone())));
            }
        }
        Self(letters)
    }

    /// A character's letter, with a mark, if it has one, in place of what's in the rows the
    /// mark takes.
    fn letter(&self, character: char, mark: Option<&Mark>) -> Option<Rows> {
        let letter = self.0.get(&character)?;
        let mark = match mark {
            Some(mark) => Some(self.0.get(&mark.sign)?),
            None => None,
        };
        // An `Í` may be as wide as its mark.
        let rows = letter.iter().chain(mark.into_iter().flatten());
        let width = rows.map(|row| row.chars().count()).max()?;
        let rows = letter.iter().enumerate().map(|(number, row)| {
            let above = mark.map(|mark| mark[number]);
            let row = above
                .filter(|row| row.contains(|c| c != GAP))
                .unwrap_or(row);
            let row = format!("{row:^width$}");
            row.chars()
                .map(|c| if c == GAP { ' ' } else { c })
                .collect()
        });
        Some(rows.collect())
    }

    /// How many rows a letter has.
    fn rows(&self) -> usize {
        self.0.values().next().map_or(0, Vec::len)
    }
}

impl Design {
    /// The title in lines of letters, each as wide as the next, or nothing if it can't be.
    pub fn lines(&self, title: &str) -> Option<Vec<Rows>> {
        let words = title.split_whitespace().map(|word| self.word(word));
        let mut words = words.collect::<Option<Vec<Rows>>>()?;
        // One that was only an emoji is gone.
        words.retain(|word| !word[0].is_empty());
        let widths: Vec<usize> = words.iter().map(|word| word[0].len()).collect();
        let mut words = words.into_iter();
        let mut lines: Vec<Rows> = self
            .wrap(&widths)?
            .into_iter()
            .map(|count| {
                let mut line = words.next().unwrap_or_default();
                for word in words.by_ref().take(count - 1) {
                    for (row, more) in line.iter_mut().zip(word) {
                        row.resize(row.len() + self.space, ' ');
                        row.extend(more);
                    }
                }
                line
            })
            .collect();
        let widest = lines.iter().map(|line| line[0].len()).max()?;
        let columns = widest.max(*self.columns.start());
        for row in lines.iter_mut().flatten() {
            let before = (columns - row.len()) / 2;
            row.splice(..0, std::iter::repeat_n(' ', before));
            row.resize(columns, ' ');
        }
        Some(lines)
    }

    /// How many words go on each line, in as few columns as take no more than `MAX_LINES`;
    /// nothing if there are none, or that's more columns than fit.
    fn wrap(&self, widths: &[usize]) -> Option<Vec<usize>> {
        if widths.is_empty() {
            return None;
        }
        self.columns.clone().find_map(|columns| {
            let (mut lines, mut left) = (Vec::new(), 0);
            for width in widths {
                let room = usize::checked_sub(left, self.space + width);
                match (lines.last_mut(), room) {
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

    /// A word, or nothing if there's no letter for one of its characters.
    fn word(&self, text: &str) -> Option<Rows> {
        let mut word = vec![Vec::new(); self.letters.rows()];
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
            self.add(&mut word, &self.letters.letter(letter, mark)?);
        }
        if self.fill == Fill::Shaded && !word[0].is_empty() {
            shade(&mut word);
        }
        Some(word)
    }

    /// Puts a letter after a word's others, as close as its gap to them allows.
    fn add(&self, word: &mut Rows, letter: &Rows) {
        let width = word[0].len();
        let start = match width {
            0 => 0,
            _ => (width + self.gap).saturating_sub(room(word, letter).min(self.tuck)),
        };
        for (row, more) in word.iter_mut().zip(letter) {
            row.resize(width.max(start + more.len()), ' ');
            for (place, character) in row[start..].iter_mut().zip(more) {
                if *character != ' ' {
                    *place = *character;
                }
            }
        }
    }
}

/// How many columns a letter could move in over the edge of what's before it, until they
/// touch. Rows that are next to each other count as well: letters that meet at a corner
/// touch.
fn room(before: &Rows, letter: &Rows) -> usize {
    let blank = |c: &&char| **c == ' ';
    let right = before
        .iter()
        .map(|row| row.iter().rev().take_while(blank).count());
    let left = letter
        .iter()
        .map(|row| row.iter().take_while(blank).count());
    let (right, left): (Vec<_>, Vec<_>) = (right.collect(), left.collect());
    let near = |edge: &[usize], row: usize| {
        let rows = row.saturating_sub(1)..edge.len().min(row + 2);
        edge[rows].iter().copied().min().unwrap_or(0)
    };
    (0..right.len())
        .map(|row| (right[row] + near(&left, row)).min(near(&right, row) + left[row]))
        .min()
        .unwrap_or(0)
}

/// Gives a word a shadow, a square down and to the right of its blocks. There's no shade
/// for half a character, so a corner has none.
fn shade(word: &mut Rows) {
    for row in word.iter_mut() {
        row.push(' ');
    }
    for y in 1..word.len() {
        for x in 1..word[y].len() {
            let [_, above] = halves(word[y - 1][x - 1]);
            let [beside, _] = halves(word[y][x - 1]);
            if word[y][x] == ' ' && above && beside {
                word[y][x] = '░';
            }
        }
    }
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
