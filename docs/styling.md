# Styling an event

Each event can look its own to its guests: on their personal pages, and on the pages
where a group signs up. A host sets it on the event's **Style** tab, under *Settings*,
in six parts:

1. **A look**, one of those Innby comes with: *Innby* (its own, unless you pick
   another), *Party*, *Housewarming*, *Elegant*, *Summer*, *Garden party*, *Christmas*,
   *Halloween* and *Neon*. Each has colours for light and dark, letters, corners, confetti
   and the emoji beside the title. [*Party*](#the-party-look) and
   [*Housewarming*](#the-housewarming-look) have pictures as well.
2. **Light or dark**, which the pages start in. Unless you say, it's what suits the look:
   dark for *Party*, and for the others whichever the guest's device prefers. A guest can
   always switch, at the top of the page.
3. **The look's ASCII art**, the pictures made of characters around the page, unless you
   untick the box. The rest of the look stays without them.
4. **The emoji beside the title**, unless you untick that one.
5. **The title as ASCII art**, unless you leave it in plain text: letters put together
   from characters, as on the bulletin boards and in the text files of the 1990s, of any
   of [14 kinds](#a-title-as-ascii-art) from *Elegant* to *Scary*.
6. **Your own CSS**, if you want more. It goes on top of the look.

*See the saved style* shows the event's page as a guest who hasn't answered yet sees it,
light or dark as they'd first get it. A style goes along when an event is copied, and into
its file:

```toml
[style]
look = "christmas"
color_scheme = "dark"
ascii_art = true
title_emoji = true
ascii_title = "calligraphy"
css = '''
.title { letter-spacing: 0.05em; }
'''
```

`color_scheme` is `light`, `dark`, or `auto` for whichever the guest's device prefers;
leave it out for what suits the look. `ascii_title` is the kind of letters, by its
[code](#a-title-as-ascii-art); leave it out for a title in plain text.

The front page, the privacy notice and the admin UI always look like Innby.

## The Party look

It has pictures behind the page, made of characters: a jellyfish on the left, a galaxy
and balloons on the right, and stars around them that twinkle. They move a little, and
stay where they are while the page scrolls. A window too narrow to have room for the
pictures beside the page, as a phone's is, has the stars alone. Guests who've asked their
device for less motion have it all at rest.

It's dark on every device, unless you say otherwise or a guest picks light with the
switch at the top of the page.

## The Housewarming look

It has pictures made of characters too. On the left is a block of flats with the party on
one of its floors, and neighbours who sleep, cook or watch a film on the others. On the
right is a lamp over the moving boxes, one with a cat in it. In the dark it's the evening
of the party, and in light the same place by day. The guests dance, the lift brings more
of them up, the lamp swings a little and the cat blinks.

A string of lights hangs over every page, and goes when the page scrolls. The cat lies on
the line above when and where as well. In a window too narrow to have room beside the
page, as a phone's is, the flats and the boxes stand below it instead, just above the
footer. Guests who've asked their device for less motion have it all at rest.

It's light or dark as the guest's device is, unless you say otherwise.

## A title as ASCII art

It takes the place of the title at the top of the event's page and of a group's sign-up
page, in the colours of the look: the text's, and further down the accent's. The Style
tab shows the event's own title in each kind of letters, to pick from. The look's emoji
stand on either side of it, unless you've unticked theirs.

| With serifs | Code | |
|---|---|---|
| *Elegant* | `elegant` | thick strokes and hairlines, as on an invitation |
| *Calligraphy* | `calligraphy` | from a broad pen, a little faded where a stroke starts and ends |
| *Engraved* | `engraved` | double lines and single ones |
| *Poster* | `poster` | *Elegant* with a shadow |
| *Pearls* | `pearls` | *Elegant* in dots |
| *Typewriter* | `typewriter` | *Elegant* in eights |
| *Scary* | `scary` | jagged and heavy, with spikes, and dripping |

| Without serifs | Code | |
|---|---|---|
| *Modern* | `modern` | strokes of one width, and round corners |
| *Slanted* | `slanted` | outlines that lean |
| *Fine line* | `fine-line` | a single line, and much air |
| *Shadow* | `shadow` | heavy, with a shadow of double lines |
| *Light bulbs* | `light-bulbs` | *Modern* in dots |
| *Dollar signs* | `dollar-signs` | *Modern* in dollar signs |
| *Arcade* | `arcade` | few and large blocks, as in the games of the 1980s |

- They all have the letters A to Z, *æ*, *ø* and *å*, the others of the Nordic languages
  and Northern Sámi, common marks above a letter, as in *café*, digits, and common
  punctuation. Emoji in the title itself are left out.
- A title with anything else in it, such as Chinese, a *ç* or a €, stays as it is. So
  does one that wouldn't be readable on a phone: a word of more than about 20 letters, or
  more than three lines of them. Some letters are wider than others, so a long title may
  fit one kind and not another, and the Style tab says which.
- An event in several languages has each of its titles drawn, or not, on its own.

It's a drawing, so it looks the same on every device, and guests who have the page read
out to them hear the title as before. Mails, calendars and the browser's tab have it in
plain words.

## Writing your own CSS

Most of what you'd want to change is a *token*, a custom property at the top of
[`static/style.css`](../static/style.css). Change it on `:root`, and everything made from
it follows:

```css
:root {
  --accent: #8e24aa;
  --accent-text: light-dark(#7b1fa2, #ce93d8);
  --backdrop: linear-gradient(light-dark(#f3e5f5, #311b3f), transparent 20rem);
  --radius-l: 0;
}
```

| Token | Is |
|---|---|
| `--bg`, `--surface` | the page, and the cards on it |
| `--text`, `--text-muted` | the text, and the small grey text |
| `--accent`, `--on-accent` | buttons, and the words on them |
| `--accent-text` | links, and the accent wherever it's text |
| `--border`, `--border-field` | thin lines, and the edges of fields |
| `--backdrop` | a gradient behind the page, over `--bg` |
| `--festive-1` to `--festive-4` | the confetti, and the stars on the guest list |
| `--font`, `--font-display`, `--font-label` | the text's letters, the headings', and the small labels' |
| `--weight-display`, `--glow` | how heavy the title is, and its shadow |
| `--radius-s`, `--radius-m`, `--radius-l` | the corners of fields, buttons and cards |

**Think of light and dark.** Whichever your event starts in, a guest can pick the other,
so give a colour both: `light-dark(#7b1fa2, #ce93d8)` is the first in light and the
second in dark. The ready-made looks are tested to have enough contrast to read, in both;
yours aren't, so look at the page in each, with the switch at its top.

For the rest, there are classes. The ones worth knowing are `.hero` (the title, when and
where), `.title`, `.title-emoji`, `.title-art` (the title as ASCII art, in place of
`.title`, in its `color` and, further down, its `--accent-text`), `.facts`,
`.description`, `.card`, `.notice`, `.tabs`, `.answers` (the buttons to answer with),
`.names` (the guest list), `.confetti`, and in the looks with pictures `.scenery`. In
Party it has `.jellyfish`, `.galaxy`, `.balloons`, `.stars` and `.shooting-star` in it,
and in Housewarming `.flats`, `.lamp` and `.boxes`, with `.lights` after it. They may
change with a new version of Innby, more than the tokens will, so an event with much CSS
is worth a look after an upgrade.

An event's CSS wins over Innby's, however specific Innby's rule is, so there's no need for
`!important`.

## What it can't do

- **Load anything.** No pictures or fonts, from this site or any other: `url()`,
  `src()`, `image()`, `image-set()`, `@import` and `@font-face` are refused. A picture on
  another site would tell that site who opens the invitation, and when. Use gradients,
  emoji and the fonts devices already have.
- **Use other at-rules** than `@media`, `@supports`, `@container` and `@keyframes`, or a
  backslash outside quotes, which could spell one of the refused words.
- **Switch off what guests are owed.** The link to the privacy notice, and the words
  beside a box they tick, stay whatever `display`, `visibility` or `opacity` they're
  given, and nothing moves for guests whose devices ask for less motion. It's there
  against accidents: a host set on hiding them has other ways, and answers for it.
- **Be longer than 20 000 characters.**

The Style tab says which line to change. Behind it, each page tells the browser to load
styles and pictures from this site alone, so CSS that slipped through still couldn't
reach another.

## Adding a look to Innby

1. Add it to `Look` in `src/style/mod.rs`: its code, the emoji beside the title, and if
   it's made for the dark, that it starts in it.
2. Give it a block in section 2 of `static/style.css`, `[data-look="its-code"]`, that sets
   tokens. The tests say if a colour has too little contrast in light or dark. Something
   behind the page, as *Party* and *Housewarming* have, is in `templates/_scenery.html`
   and section 6, and its pictures in `static/art/` and `src/http/art.rs`.
3. Name it in `src/i18n/messages.rs` and `locales/`, and list it here and in the comment
   at the top of an event file (`src/admin/events/file.rs`).

Events keep the look's code, so one that's been released keeps its name.

## Adding a kind of letters

1. Draw them in a text file, `src/style/ascii/letters/its-code.txt`: letters side by side,
   above each the characters it's for, and a `·` wherever it's empty. They can be made of
   blocks (`█▀▄`), shades (`▓▒░`) and the lines that `src/style/ascii/svg.rs` lists. The
   first two rows are for marks, such as the ring of an *å*, and what's below the feet of
   the capitals may drip. Letters that are another kind's drawn in another way, as *Pearls*
   are, need no file.
2. Add it to `Lettering` in `src/style/ascii/mod.rs`: its code, whether it has serifs, and
   its `Design`, which says how far apart its letters and lines are, how wide a title may
   be, and what the blocks are drawn as. The tests say if a letter is missing or uneven,
   and if a long title would be too small on a phone.
3. Name it in `src/i18n/messages.rs` and `locales/`, and list it here and in the comment
   at the top of an event file, as a look is.

Events keep its code too.
