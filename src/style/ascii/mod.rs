//! An event's title as ASCII art, in one of the letterings a host can pick (`Lettering`):
//! letters put together from characters, as on the bulletin boards and in the text files
//! of the 1990s, some elegant and some that drip. The letters are Innby's own, a file of
//! them (`letters/`) for each kind, in the characters they're made of, so any editor will
//! do for a new one. `set` puts a title together from them, and `svg` draws it.
//!
//! It's not sent as text, since some phones' fonts lack the blocks and lines, or make them
//! wider or narrower than each other, and the letters fall apart.

mod set;
mod svg;

use std::ops::RangeInclusive;
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

use set::Letters;

/// The kinds of letters there are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Lettering {
    /// Thick strokes and hairlines, as on an invitation.
    Elegant,
    /// As from a broad pen, a little faded where a stroke starts and ends.
    Calligraphy,
    /// Double lines for the thick strokes and single ones for the thin.
    Engraved,
    /// The elegant ones with a shadow.
    Poster,
    /// The elegant ones in dots.
    Pearls,
    /// The elegant ones in eights.
    Typewriter,
    /// Jagged and heavy, with spikes, and dripping.
    Scary,
    /// Curls that end in a drop, and a star for a dot over the i.
    ChristmasCard,
    /// The calligraphy's letters with nothing faded or dripping, each stroke cut clean at
    /// its foot.
    Blackletter,
    /// The blackletter ones with a shadow, as in an old book of spells.
    Grimoire,
    /// Strokes of one width, and round corners.
    Modern,
    /// A single line, and much air.
    FineLine,
    /// Outlines that lean, as in many a text file's heading.
    Slanted,
    /// Heavy, with a shadow of double lines.
    Shadow,
    /// The modern ones in dots.
    LightBulbs,
    /// The modern ones in dollar signs.
    DollarSigns,
    /// Few and large blocks, as in the games of the 1980s.
    Arcade,
    /// The arcade ones, each on a tile of a word game.
    Tiles,
    /// The modern ones in lines across, as on the covers of science fiction.
    Hyperspace,
}

impl Lettering {
    /// Those with serifs, in the order a host is shown them.
    pub const SERIF: [Self; 10] = [
        Self::Elegant,
        Self::Calligraphy,
        Self::Engraved,
        Self::Poster,
        Self::Pearls,
        Self::Typewriter,
        Self::Scary,
        Self::ChristmasCard,
        Self::Blackletter,
        Self::Grimoire,
    ];

    /// Those without, each beside the one with them that it's most like.
    pub const SANS: [Self; 9] = [
        Self::Modern,
        Self::Slanted,
        Self::FineLine,
        Self::Shadow,
        Self::LightBulbs,
        Self::DollarSigns,
        Self::Arcade,
        Self::Tiles,
        Self::Hyperspace,
    ];

    pub fn all() -> impl Iterator<Item = Self> {
        Self::SERIF.into_iter().chain(Self::SANS)
    }

    /// The form value, and what the database and an event file keep.
    pub fn code(self) -> &'static str {
        match self {
            Self::Elegant => "elegant",
            Self::Calligraphy => "calligraphy",
            Self::Engraved => "engraved",
            Self::Poster => "poster",
            Self::Pearls => "pearls",
            Self::Typewriter => "typewriter",
            Self::Scary => "scary",
            Self::ChristmasCard => "christmas-card",
            Self::Blackletter => "blackletter",
            Self::Grimoire => "grimoire",
            Self::Modern => "modern",
            Self::FineLine => "fine-line",
            Self::Slanted => "slanted",
            Self::Shadow => "shadow",
            Self::LightBulbs => "light-bulbs",
            Self::DollarSigns => "dollar-signs",
            Self::Arcade => "arcade",
            Self::Tiles => "tiles",
            Self::Hyperspace => "hyperspace",
        }
    }

    /// The one with this code, if there is one: none is a title in plain text.
    pub fn from_code(code: &str) -> Option<Self> {
        Self::all().find(|lettering| lettering.code() == code)
    }

    /// The one the database keeps, or plain text for one this version doesn't have, as while
    /// a newer one is rolling out.
    pub fn stored(code: Option<&str>) -> Option<Self> {
        code.and_then(Self::from_code)
    }

    /// The title drawn as an SVG, in the colour of the text around it, for a page that says
    /// it in words too. Nothing if it can't be: it's too long, or has a character there's no
    /// letter for.
    pub fn draw(self, title: &str) -> Option<String> {
        let design = self.design();
        let lines = design.lines(title)?;
        Some(svg::draw(&lines, &design, self.code()))
    }

    fn design(self) -> Design {
        /// A letters file, read when it's first needed.
        macro_rules! letters {
            ($name:literal) => {{
                static LETTERS: LazyLock<Letters> = LazyLock::new(|| {
                    Letters::read(include_str!(concat!("letters/", $name, ".txt")))
                });
                &*LETTERS
            }};
        }
        let elegant = || Design {
            letters: letters!("elegant"),
            columns: 86..=280,
            height: 16,
            gap: 1,
            space: 5,
            tuck: 2,
            leading: 2,
            clear: 1,
            fill: Fill::Solid,
            stroke: "",
        };
        let modern = || Design {
            letters: letters!("modern"),
            gap: 2,
            space: 6,
            ..elegant()
        };
        let calligraphy = || Design {
            letters: letters!("calligraphy"),
            columns: 59..=192,
            height: 11,
            space: 4,
            tuck: 1,
            leading: 1,
            ..elegant()
        };
        match self {
            Self::Elegant => elegant(),
            Self::Calligraphy => calligraphy(),
            Self::Engraved => Design {
                letters: letters!("engraved"),
                columns: 48..=157,
                height: 9,
                tuck: 1,
                leading: 1,
                clear: 0,
                fill: Fill::Nothing,
                stroke: ".2",
                ..elegant()
            },
            Self::Poster => Design {
                fill: Fill::Shaded,
                ..elegant()
            },
            Self::Pearls => Design {
                fill: Fill::Dots,
                space: 6,
                ..elegant()
            },
            Self::Typewriter => Design {
                fill: Fill::Characters(['8', '"', 'o']),
                space: 6,
                ..elegant()
            },
            Self::Scary => Design {
                letters: letters!("scary"),
                columns: 64..=210,
                height: 12,
                tuck: 0,
                leading: 3,
                clear: -2,
                ..elegant()
            },
            Self::ChristmasCard => Design {
                letters: letters!("christmas-card"),
                ..elegant()
            },
            Self::Blackletter => Design {
                letters: letters!("blackletter"),
                ..calligraphy()
            },
            Self::Grimoire => Design {
                letters: letters!("blackletter"),
                fill: Fill::Shaded,
                ..calligraphy()
            },
            Self::Modern => modern(),
            Self::FineLine => Design {
                letters: letters!("fine-line"),
                columns: 37..=110,
                height: 5,
                space: 4,
                leading: 0,
                clear: 0,
                fill: Fill::Nothing,
                stroke: ".28",
                ..elegant()
            },
            Self::Slanted => Design {
                letters: letters!("slanted"),
                columns: 76..=227,
                height: 12,
                space: 4,
                tuck: usize::MAX,
                leading: 1,
                clear: 0,
                fill: Fill::Nothing,
                stroke: ".36",
                ..elegant()
            },
            Self::Shadow => Design {
                letters: letters!("shadow"),
                columns: 54..=175,
                height: 10,
                gap: 0,
                space: 3,
                stroke: ".16",
                ..elegant()
            },
            Self::LightBulbs => Design {
                fill: Fill::Dots,
                ..modern()
            },
            Self::DollarSigns => Design {
                fill: Fill::Characters(['$', '"', 'o']),
                gap: 1,
                ..modern()
            },
            Self::Arcade => Design {
                letters: letters!("arcade"),
                columns: 50..=150,
                height: 7,
                space: 4,
                leading: 1,
                clear: 0,
                ..elegant()
            },
            Self::Tiles => Design {
                letters: letters!("tiles"),
                columns: 64..=276,
                height: 12,
                space: 4,
                tuck: 0,
                leading: 1,
                stroke: ".2",
                ..elegant()
            },
            Self::Hyperspace => Design {
                fill: Fill::Stripes,
                ..modern()
            },
        }
    }
}

/// How a lettering's letters are set, and drawn.
struct Design {
    letters: &'static Letters,
    /// How wide a title is: at least so many columns that the letters of a short one aren't
    /// huge, and at most what still reads on a phone.
    columns: RangeInclusive<usize>,
    /// How high its capitals are, in squares, two to a row.
    height: usize,
    /// How many columns are empty between letters, and between words.
    gap: usize,
    space: usize,
    /// How many columns a letter may move in under the one before, as an `A` does after a
    /// `T`.
    tuck: usize,
    /// How many rows there are between the capitals of a line and those of the next.
    leading: isize,
    /// How many of them at least are empty between what hangs from the one and what stands
    /// on the other, as the ring of an `Å`. With fewer than none, what drips from a line
    /// hangs among the spikes of the next.
    clear: isize,
    fill: Fill,
    /// How wide the lines are, in columns, of letters that have any.
    stroke: &'static str,
}

/// What the blocks of a letter are drawn as.
#[derive(Clone, Copy, PartialEq)]
enum Fill {
    /// There are none: the letters are lines.
    Nothing,
    Solid,
    /// With a shadow of the lightest shade, down and to the right.
    Shaded,
    /// A dot for every square.
    Dots,
    /// A line across each row of squares, half as high as it, so the letters are striped.
    Stripes,
    /// Characters: one for a whole block, for an upper half and for a lower half.
    Characters([char; 3]),
}

/// Rows of characters, each as long as the next, with a space where there's nothing.
type Rows = Vec<Vec<char>>;

/// How many rows a letter has above its capitals' tops, for a mark.
const ABOVE: usize = 2;

/// The halves of a block that a character fills, the upper one and the lower one.
fn halves(character: char) -> [bool; 2] {
    match character {
        '█' => [true, true],
        '▀' => [true, false],
        '▄' => [false, true],
        _ => [false, false],
    }
}

#[cfg(test)]
mod tests;
