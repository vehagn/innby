//! A title set in letters (`set`), drawn as an SVG in which a character is a square wide
//! and two high. Its colours are the stylesheet's, by the classes `art-ink` and
//! `art-text`.

use std::fmt::{Display, Formatter, Result as Written, Write};

use super::{ABOVE, Design, Fill, Rows, halves};

/// How much of a shade is ink: the length of its lines, and of the gaps between them. An
/// old screen would show it so, and dots would take a page many more of them.
const SHADES: [(char, &str); 3] = [('▓', ".35 .15"), ('▒', ".25 .25"), ('░', ".13 .37")];

/// Dots, as the dashes of a line: they have no length, and the line's round ends are what's
/// left of them. The line can be as long as its row, which takes a page far fewer bytes
/// than a circle each.
pub const DOTS: &str = r#"stroke-width=".8" stroke-linecap="round" stroke-dasharray="0 1""#;

/// The lines of letters as a drawing, whose name no other on the page may have.
pub fn draw(lines: &[Rows], design: &Design, name: &str) -> String {
    let ink = format!("url(#ink-{name})");
    let columns = lines[0][0].len();
    let capitals = ABOVE..ABOVE + design.height.div_ceil(2);
    let (mut body, mut y, mut hanging) = (String::new(), 0, None);
    for rows in lines {
        // The rows above the capitals and below them take room only where they're used.
        let used = |row: &Vec<char>| row.iter().any(|c| *c != ' ');
        let first = rows.iter().position(used).unwrap_or(capitals.start);
        let last = rows.iter().rposition(used).unwrap_or(capitals.start);
        let standing = capitals.start.saturating_sub(first).cast_signed();
        y += match hanging {
            Some(hanging) => design.leading.max(hanging + standing + design.clear),
            None => standing,
        };
        // A row is as far down in its line as in its letter, wherever the line starts, since
        // the ink changes on the way down.
        let _ = write!(
            body,
            r#"<g transform="translate(0 {})">"#,
            2 * (y - capitals.start.cast_signed())
        );
        let mut add = |path: Path, how: &str| {
            if !path.data.is_empty() {
                let _ = write!(body, r#"<path {how} d="{path}"/>"#);
            }
        };
        for (shade, dashes) in SHADES {
            let how = format!(r#"stroke="{ink}" stroke-dasharray="{dashes}""#);
            add(shaded(rows, shade), &how);
        }
        let how = format!(
            r#"stroke="{ink}" stroke-width="{}" stroke-linecap="square" fill="none""#,
            design.stroke
        );
        add(stroked(rows), &how);
        match design.fill {
            Fill::Nothing => {}
            Fill::Solid | Fill::Shaded => {
                add(solid(squares(rows)), &format!(r#"fill="{ink}""#));
            }
            Fill::Dots => {
                add(dotted(&squares(rows)), &format!(r#"stroke="{ink}" {DOTS}"#));
            }
            Fill::Stripes => {
                add(
                    striped(&squares(rows)),
                    &format!(r#"stroke="{ink}" stroke-width=".5""#),
                );
            }
            Fill::Characters(characters) => body += &written(rows, characters, design),
        }
        body += "</g>";
        y += capitals.len().cast_signed();
        hanging = Some((last + 1).saturating_sub(capitals.end).cast_signed());
    }
    let ink = match design.fill {
        Fill::Characters(_) => String::new(),
        _ => self::ink(name, design),
    };
    let height = 2 * (y + hanging.unwrap_or(0));
    format!(r#"<svg viewBox="0 0 {columns} {height}" aria-hidden="true">{ink}{body}</svg>"#)
}

/// How far down the ink starts to change, and where it's done, in tenths of a square: from
/// a good half down the capitals to just below their feet.
fn change(design: &Design) -> [usize; 2] {
    [62, 104].map(|percent| 20 * ABOVE + design.height * percent / 10)
}

/// What a line of letters is drawn in: the colour of the text around it, giving way to the
/// look's own further down, in lines like those of the shades. Each line has four stops: the
/// first two are of the one colour and the last two of the other, and those in the middle,
/// at the same place, make an edge. Thin strokes and dots would be cut up by that, so
/// theirs changes gradually.
fn ink(name: &str, design: &Design) -> String {
    let [start, end] = change(design).map(Tenths::of);
    let mut ink = format!(
        r#"<linearGradient id="ink-{name}" class="art-ink" gradientUnits="userSpaceOnUse" x2="0" y1="{start}" y2="{end}">"#
    );
    if matches!(design.fill, Fill::Solid | Fill::Shaded) {
        for line in 0..10 {
            let (start, edge) = (line * 100, line * 90 + 95);
            for stop in [start, edge, edge, start + 100] {
                let _ = write!(ink, r#"<stop offset="{}"/>"#, f64::from(stop) / 1000.0);
            }
        }
    } else {
        ink += r#"<stop/><stop/><stop offset="1"/><stop offset="1"/>"#;
    }
    ink + "</linearGradient>"
}

/// The squares of the rows that are filled.
fn squares(rows: &Rows) -> Vec<Vec<bool>> {
    let half = |row: &Vec<char>, half: usize| row.iter().map(|c| halves(*c)[half]).collect();
    rows.iter()
        .flat_map(|row| [half(row, 0), half(row, 1)])
        .collect()
}

/// The filled squares as rectangles: each is as wide as it can be, and then as high. They're
/// far fewer than the squares.
fn solid(mut filled: Vec<Vec<bool>>) -> Path {
    let mut path = Path::default();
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
            path.go((10 * x, 10 * y));
            path.draw((10 * across.end, 10 * y));
            path.draw((10 * across.end, 10 * (y + height)));
            path.draw((10 * x, 10 * (y + height)));
        }
    }
    path
}

/// The filled squares as dotted lines, from the middle of the first of them to the edge of
/// the last. They go down, as most of a letter's strokes do.
fn dotted(filled: &[Vec<bool>]) -> Path {
    let mut path = Path::default();
    for x in 0..filled[0].len() {
        let mut y = 0;
        let column: Vec<bool> = filled.iter().map(|row| row[x]).collect();
        for run in column.chunk_by(|a, b| a == b) {
            if run[0] {
                path.go((10 * x + 5, 10 * y + 5));
                path.draw((10 * x + 5, 10 * (y + run.len())));
            }
            y += run.len();
        }
    }
    path
}

/// The filled squares as lines across the middle of each of their rows, from the edge of
/// the first of them to the edge of the last.
fn striped(filled: &[Vec<bool>]) -> Path {
    let mut path = Path::default();
    for (y, row) in filled.iter().enumerate() {
        let mut x = 0;
        for run in row.chunk_by(|a, b| a == b) {
            if run[0] {
                path.go((10 * x, 10 * y + 5));
                path.draw((10 * (x + run.len()), 10 * y + 5));
            }
            x += run.len();
        }
    }
    path
}

/// The characters of a shade as lines down the middle of their columns.
fn shaded(rows: &Rows, shade: char) -> Path {
    let mut path = Path::default();
    for x in 0..rows[0].len() {
        let mut y = 0;
        let column: Vec<char> = rows.iter().map(|row| row[x]).collect();
        for run in column.chunk_by(|a, b| a == b) {
            if run[0] == shade {
                path.go((10 * x + 5, 20 * y));
                path.draw((10 * x + 5, 20 * (y + run.len())));
            }
            y += run.len();
        }
    }
    path
}

/// The blocks as characters, in rows of text. Each row is of one colour, by the group it's
/// in, since Safari takes long to draw text in a gradient. It's ten times the size and
/// scaled down, as browsers have a smallest size for text.
fn written(rows: &Rows, [whole, upper, lower]: [char; 3], design: &Design) -> String {
    let [start, end] = change(design);
    // A letter of a fixed-width font is six tenths as wide as the font's size.
    let mut text = String::from(
        r#"<g class="art-text" font-size="16.6" stroke-width=".7" transform="scale(.1)">"#,
    );
    let mut group = 0;
    text += "<g>";
    for (number, row) in rows.iter().enumerate() {
        while group < 3 && 20 * number + 10 > start + (end - start) * group / 3 {
            text += "</g><g>";
            group += 1;
        }
        let row: String = row
            .iter()
            .map(|character| match character {
                '█' => whole,
                '▀' => upper,
                '▄' => lower,
                // One that text in a page keeps, however many there are.
                _ => '\u{a0}',
            })
            .collect();
        let start = row.chars().take_while(|c| *c == '\u{a0}').count();
        let row = row.trim();
        if !row.is_empty() {
            let _ = write!(
                text,
                r#"<text x="{}" y="{}" textLength="{}">{row}</text>"#,
                10 * start,
                20 * number + 15,
                10 * row.chars().count()
            );
        }
    }
    text + "</g></g>"
}

/// The characters that are lines, as strokes that go on from one character to the next
/// where they meet, so there are no seams.
fn stroked(rows: &Rows) -> Path {
    let (mut strokes, mut path) = (Vec::new(), Path::default());
    for (y, row) in rows.iter().enumerate() {
        for (x, character) in row.iter().enumerate() {
            let at = |x_in: usize, y_in: usize| (10 * x + x_in, 20 * y + y_in);
            for [x1, y1, x2, y2] in lines(*character) {
                strokes.push((at(*x1, *y1), at(*x2, *y2)));
            }
            if let Some([x1, y1, x2, y2]) = curve(*character) {
                path.go(at(x1, y1));
                path.turn(at(x2, y2));
            }
        }
    }
    // Those of one direction, on one line, together, and in the order they're drawn.
    strokes.sort_by_key(|(from, to)| {
        let across = (to.0.cast_signed() - from.0.cast_signed()).signum();
        let down = 2 * (to.1.cast_signed() - from.1.cast_signed()).signum();
        let line = from.0.cast_signed() * down - from.1.cast_signed() * across;
        (across, down, line, from.1, from.0)
    });
    let mut strokes = strokes.into_iter().peekable();
    while let Some((from, mut to)) = strokes.next() {
        while let Some((_, further)) = strokes.next_if(|(next, _)| *next == to) {
            to = further;
        }
        path.go(from);
        path.draw(to);
    }
    path
}

/// Whether there's a way to draw a character of a letters file.
#[cfg(test)]
pub fn can_draw(character: char) -> bool {
    halves(character) != [false; 2]
        || SHADES.iter().any(|(shade, _)| *shade == character)
        || !lines(character).is_empty()
}

/// The straight lines of a character, from one point in it to another, in tenths of a
/// square: a character is ten wide and twenty high.
fn lines(character: char) -> &'static [[usize; 4]] {
    match character {
        '─' => &[[0, 10, 10, 10]],
        '│' => &[[5, 0, 5, 20]],
        '╴' => &[[0, 10, 5, 10]],
        '╶' => &[[5, 10, 10, 10]],
        '╵' => &[[5, 0, 5, 10]],
        '╷' => &[[5, 10, 5, 20]],
        '┌' => &[[5, 10, 10, 10], [5, 10, 5, 20]],
        '┐' => &[[0, 10, 5, 10], [5, 10, 5, 20]],
        '└' => &[[5, 10, 10, 10], [5, 0, 5, 10]],
        '┘' => &[[0, 10, 5, 10], [5, 0, 5, 10]],
        '├' => &[[5, 0, 5, 20], [5, 10, 10, 10]],
        '┤' => &[[5, 0, 5, 20], [0, 10, 5, 10]],
        '┬' => &[[0, 10, 10, 10], [5, 10, 5, 20]],
        '┴' => &[[0, 10, 10, 10], [5, 0, 5, 10]],
        '┼' => &[[0, 10, 10, 10], [5, 0, 5, 20]],
        // Next to a double line, a single one ends at it, and at a corner goes on across it.
        '║' => &[[3, 0, 3, 20], [7, 0, 7, 20]],
        '╓' => &[[3, 10, 10, 10], [3, 10, 3, 20], [7, 10, 7, 20]],
        '╖' => &[[0, 10, 7, 10], [3, 10, 3, 20], [7, 10, 7, 20]],
        '╙' => &[[3, 10, 10, 10], [3, 0, 3, 10], [7, 0, 7, 10]],
        '╜' => &[[0, 10, 7, 10], [3, 0, 3, 10], [7, 0, 7, 10]],
        '╟' => &[[7, 10, 10, 10], [3, 0, 3, 20], [7, 0, 7, 20]],
        '╢' => &[[0, 10, 3, 10], [3, 0, 3, 20], [7, 0, 7, 20]],
        '╥' => &[[0, 10, 10, 10], [3, 10, 3, 20], [7, 10, 7, 20]],
        '╨' => &[[0, 10, 10, 10], [3, 0, 3, 10], [7, 0, 7, 10]],
        '╫' => &[[0, 10, 10, 10], [3, 0, 3, 20], [7, 0, 7, 20]],
        '═' => &[[0, 8, 10, 8], [0, 12, 10, 12]],
        '╔' => &[
            [3, 8, 10, 8],
            [3, 8, 3, 20],
            [7, 12, 10, 12],
            [7, 12, 7, 20],
        ],
        '╗' => &[[0, 8, 7, 8], [7, 8, 7, 20], [0, 12, 3, 12], [3, 12, 3, 20]],
        '╚' => &[[3, 12, 10, 12], [3, 0, 3, 12], [7, 8, 10, 8], [7, 0, 7, 8]],
        '╝' => &[[0, 12, 7, 12], [7, 0, 7, 12], [0, 8, 3, 8], [3, 0, 3, 8]],
        '╱' | '/' => &[[10, 0, 0, 20]],
        '╲' | '\\' => &[[0, 0, 10, 20]],
        '_' => &[[0, 20, 10, 20]],
        // A dot, as three lines close together.
        '■' => &[[4, 8, 6, 8], [4, 10, 6, 10], [4, 12, 6, 12]],
        // The rest of a round corner.
        '╭' | '╮' => &[[5, 15, 5, 20]],
        '╰' | '╯' => &[[5, 0, 5, 5]],
        _ => &[],
    }
}

/// The turn of a round corner, from a point down the character's middle to one beside it.
fn curve(character: char) -> Option<[usize; 4]> {
    match character {
        '╭' => Some([5, 15, 10, 10]),
        '╮' => Some([5, 15, 0, 10]),
        '╰' => Some([5, 5, 10, 10]),
        '╯' => Some([5, 5, 0, 10]),
        _ => None,
    }
}

/// A place in the drawing in tenths of a square: across, and down.
type Point = (usize, usize);

/// A length in tenths of a square, written in squares.
#[derive(PartialEq)]
struct Tenths(isize);

impl Tenths {
    fn of(length: usize) -> Self {
        Self(length.cast_signed())
    }

    fn from(from: usize, to: usize) -> Self {
        Self(to.cast_signed() - from.cast_signed())
    }
}

impl Display for Tenths {
    fn fmt(&self, f: &mut Formatter<'_>) -> Written {
        let (sign, length) = (if self.0 < 0 { "-" } else { "" }, self.0.unsigned_abs());
        match (length / 10, length % 10) {
            (whole, 0) => write!(f, "{sign}{whole}"),
            (0, tenths) => write!(f, "{sign}.{tenths}"),
            (whole, tenths) => write!(f, "{sign}{whole}.{tenths}"),
        }
    }
}

/// An SVG path, each piece of it placed from where the last one ended, which takes fewer
/// digits.
#[derive(Default)]
struct Path {
    data: String,
    at: Point,
}

impl Path {
    fn go(&mut self, to: Point) {
        let (across, down) = self.to(to);
        let _ = write!(self.data, "m{across} {down}");
    }

    fn draw(&mut self, to: Point) {
        let _ = match self.to(to) {
            (across, Tenths(0)) => write!(self.data, "h{across}"),
            (Tenths(0), down) => write!(self.data, "v{down}"),
            (across, down) => write!(self.data, "l{across} {down}"),
        };
    }

    /// Draws a quarter of a turn that starts out up or down.
    fn turn(&mut self, to: Point) {
        let (across, down) = self.to(to);
        let _ = write!(self.data, "q0 {down} {across} {down}");
    }

    /// How far it is to a place, which it then is at.
    fn to(&mut self, to: Point) -> (Tenths, Tenths) {
        let from = std::mem::replace(&mut self.at, to);
        (Tenths::from(from.0, to.0), Tenths::from(from.1, to.1))
    }
}

impl Display for Path {
    fn fmt(&self, f: &mut Formatter<'_>) -> Written {
        f.write_str(&self.data)
    }
}
