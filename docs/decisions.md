# Decisions

Why Innby is built the way it is. [architecture.md](architecture.md) describes the result.

## What it's for, and not for

Innby is for a host's private events, a hundred guests or so each. It aims to:

- let guests answer with **no account and no e-mail address**, through a personal link
  or a group's link;
- show every guest who's coming, with each name shown as its guest chose;
- keep as little as it can, and delete all of it 30 days after each event;
- work in whichever languages it has a file for, with no JavaScript.

It deliberately leaves out payments and tickets, capacity limits and waitlists, guest
accounts, a JavaScript front end, and a public list of who's coming.

## Choices

| Question | Choice | Why |
|---|---|---|
| Language | Rust | Queries and templates checked at compile time, strong types for states such as an answer, and a static binary for an image with nothing else in it. The dev container makes setup a non-issue. |
| Shape | One binary, several workloads | A single process would cope with the load, but splitting by task keeps credentials apart: only the mailer has SMTP, and the admin UI can be kept off the internet. Real microservices would add RPC, service auth and more images for nothing. Postgres links the workloads, and an outbox table carries mail. |
| Authorisation for guests | The link itself | No accounts to forget, nothing to type. Links are HMAC-signed, so nothing secret is stored, and a leaked one can be replaced. |
| Getting in | Personal links, and group links | Personal links for people the host knows; group links for a club's chat, where people sign up by name. |
| E-mail | Optional, with double opt-in | Most guests never need it; those who do get reminders and their link. |
| Guest list | Behind every link, names as chosen | Guests like to see who's coming; each chooses full name, initial, or hidden. An invitation may be in the name of one person, a couple or a family, so what's said beside it, and on the button for two, is how many come in all: "Kari & Ola Nordmann +1" read as three. |
| Capacity | No limit, no waitlist | It's a party: count heads, no locking needed. |
| Party size for group sign-up | Set per group, 2 by default | The guest plus one, unless the host says otherwise. |
| Answer deadline | Optional, unset by default | Answers can change until the event. |
| Events | As many as the host likes, made in the admin UI | Each with its own QR code style, so each party's printed invitations look its own. |
| How an event looks | A look to pick, and the host's own CSS on top | Most hosts want a party that looks like Christmas, not a colour picker, so the ready-made looks come first, each a block of the stylesheet's tokens and tested for contrast in light and dark. CSS is for the rest: it can say anything a set of fields could and more, and an event file carries it as it is. It can't load anything, as nothing on a guest's page may, so no pictures or fonts; uploads would mean storing and serving files, for later if anyone misses them. A scanner that knows strings, comments and the few functions that load, rather than a CSS parser: the browser's Content Security Policy is the wall, and a parser is a large dependency to stand behind it. |
| Light or dark | The device's, unless the look or the host says; a guest's pick wins | A party drawn for the dark should open in it, and the look is what knows that, so a host needn't. One who wants an elegant dinner in the dark, or the party in daylight, can say so for their event. The guest is the one reading, so what they pick at the top of the page counts over both. |
| Pictures around a look | Characters in an SVG; the same by night and by day in one | They go with the titles in ASCII art, are sharp on any screen and weigh a few kilobytes. A jellyfish can have its colours turned about for a light page, but a building by day isn't one by night turned about: the lamplight would be blue. So each picture has both, but for *Party*'s, the same characters in other colours, and the stylesheet shows the half that goes with the page, whether it's the device or the guest that picked it. |
| A title as ASCII art | A drawing, from letters of Innby's own, of a kind the host picks | As text it would fall apart on the devices whose fixed-width letters don't have the blocks, lines and shades, or not all as wide as each other, and a screen reader would read them out one by one. An SVG in the page is the same everywhere, fits a phone, and takes the look's colours; the title in words stays beside it, hidden from sight. The letters are files in the code rather than FIGlet fonts, which would have to have *æ*, *ø* and *å* and come with a licence each. They're kept in the characters they're drawn from, so any editor will do for a new kind. Which kind is a choice of its own rather than the look's, since letters that drip may suit a birthday and not a wedding in the same colours, and the Style tab shows the event's own title in each, which says more than their names do. |
| Front page | About Innby, plus a way back to remembered invitations | Event details only on link pages, so the front page says nothing about anyone's party. |
| Retention | 30 days after each event | Long enough for afterthoughts, and then gone. No backups, on purpose. |
| Languages | A TOML file each, with fallbacks, found when built | Plain strings don't need Fluent; each language is a module that holds the texts it has and names where the rest come from, in the end English, the base, which a translator into anything can read. Adding one is adding its file: no list of languages in the code, the schema or the templates, so a translator needn't touch Rust. |
| Which languages are offered | The admin picks the site's, a host narrows their event's | A file being there doesn't mean a host wants it: a formal party needn't offer English (Simplified), and an event written in two languages needn't offer seven. The standards cover naming and matching, which Innby follows: BCP 47 tags, and RFC 4647's lookup of the browser's `Accept-Language` among the languages on offer. Which ones are on offer is each site's to say, so that's a setting in the admin UI, kept in the database, where the event's is too. |
| CSRF | `Sec-Fetch-Site` and `Origin` | No tokens or cookies needed, as Go's `CrossOriginProtection` does it. |
| Admin login | Passwords, single sign-on, or both | A user or a few with passwords and roles in the config, for a small install, and more that an admin makes in the admin UI, without a restart; an OpenID Connect provider, with roles, where there is one. Config users stay read-only in the UI, so the config can always let someone in. Users made in the UI may have an address, for a link to set a password: an admin needn't think one up and pass it on, and someone who forgets theirs needn't ask. Each stored account has a generated UUID, deleted with its row, so reusing a name cannot revive its sessions or links. JWTs and versioned refresh tokens bind to its UUID and password version; links also bind to the address and expiry. Existing password sessions and links are intentionally invalidated when this credential format changes; hosts sign in again or request a new link. |
| Roles | viewer < organiser < editor < creator < admin, each with what the one below has | A viewer can't act as a guest, so sees no links; an organiser runs what's said to the guests, the message board and reminders, and gets the guest list to plan with, still without the links and addresses; an editor runs the events there are. Making events is apart from that: a helper who runs parties needn't be able to start them, and one who may start them needn't be able to delete everyone's or make users, which is an admin's. A creator owns what they make: they may delete it and give roles for it, so each event keeps who made it. |
| Roles for one event | In the database, given on the event's Access tab | Events come and go in the admin UI, so neither the config nor the provider can name them. A role by login name, deleted with the event, lets a helper run one party without seeing the others. Admins give it, as they make and delete events. |
| Hosts' names | One optional field, for show alone, given by an admin or the provider | "kari.n (Editor)" tells a guest little. One field rather than a first and a last, as names don't all come in two parts, and guests' are one too. For show alone, so two hosts may share a name and a new one logs nobody out. An admin gives it, not the host, since guests take it for who's speaking; for a provider's hosts, the provider says who may change it. Single sign-on hosts have no row in the database, and get none for this: their name stays in their login and on what they sign, and it's the provider's to change. On a post it's kept, not looked up, since theirs can't be; a change is written to what they've signed already, so nobody goes by two names. |
| Password credential identity | Immutable account UUID plus password version | The UUID distinguishes accounts that reuse a login name; the version distinguishes passwords within one account. Conditional writes check both, so only one operation from a verified snapshot succeeds, and its returned version is what a replacement session carries. The UUID is deleted with the account, with no separate retention period. |
| Image | Written by `just image`, no Containerfile | Just the binary in an OCI layout, with reproducible digests and no build tool needed. The example games' image is the same idea: one layer, `games/`, added to a distroless Node.js base by digest, with skopeo and jq. The commands delegate to focused scripts, sharing only identical OCI blob and index operations. |
| Minigames | Any web page on an origin of its own, with a score token | Plug-and-play: Innby lists the games, links to them, and keeps scores through a small API, and the games stay apart from it. On the site's own origin a game's JavaScript could read a guest's link and act as them, so a game gets a token that only saves that guest's scores in that game. Only each guest's best is kept, shown by their name as on the guest list. Using the remember-me cookie to know the player was considered, but would have needed the games on the site's origin. |
| Hosts playing the games | Any role on the event, by choice, ranked with the guests and signed "Hagen (Editor)" | A host is at the party too, and a table with the hosts on it is more fun than one without. Any role may play, since it changes nothing of the event's. Ranked with the guests rather than apart, signed with their name and role as the message board signs a host's post, so guests see who set the score and that it's a host's; guests see the name up to any `@`. A host chooses to play, in a row of their own (`game_host`), and may stop, which deletes their scores: their name on guests' tables is theirs to give. Their score token names that row, so the game never sees their login name, and carries their role, signed; a host's role comes from their login, which the site can't ask, so the token lasts 12 hours, and the Games tab makes a new one each time. A Play button that posted and redirected to the game would have needed `form-action` to allow the games' origin; choosing to play once, then following plain links, needs nothing of the site's headers. |
| Scores that can't be made up | The game's own server works the score out, and sends it with the game's key | A browser can send any score. Limits, server-timed rounds and signed clients only raise the bar; a server that replays the player's moves with the game's own rules, one file shared with the page, decides the score itself, and Innby, which knows no game's rules, takes scores for such a game only from it. Keys are derived from the link key, so there's no new secret to keep, and the internal port is reachable only from the games' pods. |
| Times | jiff, with the time zone database compiled in | chrono, which Innby used first, is no longer maintained (RUSTSEC-2026-0543), nor is chrono-tz. jiff knows time zones itself, so the images still need no tzdata, and it keeps an event's zone with its times. sqlx reads Postgres's timestamps as chrono's or time's types and not jiff's, so `sqlx.toml` has the query macros read every `timestamptz` as jiff-sqlx's wrapper, which turns into jiff's. jiff names days and months in English alone, so each language's file names its own, falling back as its texts do, where chrono took them from a locale database. |
| Allocator | mimalloc, purging freed memory at once, without huge pages | The images are static musl binaries, and musl's own allocator keeps what it frees: benchmarked, `innby serve` held 113 MiB and `innby admin` 171 MiB after load, over the chart's 64 MiB, and never shrank. With mimalloc purging at once they stayed under 20 and 34 MiB, as fast or faster (the 1500-guest list went from 990 to 1350 requests a second). jemalloc did about as well, but its arm64 builds must be told the system's page size. mimalloc also asks Linux for transparent huge pages, and a 2 MiB page counts whole however little of it is used: once the guest's page carried a full board, that took `innby serve` past its budget, and turning them off for the process halved its peak at the same speed. `just bench` checks it on every release. |
| Deployment | A general Helm chart, published to GHCR | No CRDs needed; routes, policies and CloudNativePG are options. |
| Saving | With a Save button | Saving as you type needs JavaScript. Instead, forms are open rather than folded away, but for the parts few need (other languages, the host's own question, reading an event file), Save is the main button, and the QR code's preview says it shows the saved style. |
| The host's own question | One per event, with set choices | Hosts want to know who brings what, or who stays for dinner. A pick among the host's choices can't carry anything else, so it's the way to ask what has a set of answers. The form asks hosts not to ask about health, diet or faith. Other guests never see the picks. |
| Open questions | Up to five per event, answered in a guest's own words | Some questions have no set of answers: who's driving and has room, a word for the couple. Innby first left free text out of the RSVP, since guests may write anything in it, health among it; hosts asked for it anyway, and a message board already takes free text, so the open questions take the board's safeguards. Off unless asked, every answer optional and at most 500 characters, seen by hosts alone, deleted with the RSVP; the host's form asks hosts not to ask about health, diet or faith, and the guest's form and the notice ask guests not to write about anyone's health or beliefs. Answers are kept by place, as picks are, but follow their question's words in the event's language when the host moves it, and a reworded question loses its answers, which were to something else. |
| The hosts' note on a guest | One per invitation or sign-up, written by organisers, read by every host of the event, never shown to the guest | Hosts who share a party keep track of who's late and who sits where, and otherwise do it in a document with everyone's names in it, which nobody deletes. One note rather than a thread, since the message board is where hosts talk. An organiser runs what's around the guests without changing their invitations, so the note is theirs to write; a viewer who helps at the door is who it's for. It's about the guest and not from them, so it isn't in the download of their data: it could name someone else, and hosts wouldn't write it. They have a right to ask for it, so the page with the download and the notice say that there may be one, and the form tells hosts so, and not to write about health, diet or faith. The code reads it apart from the guest's row, which their pages and the download are made from, so it can't slip into either. A guest's page in the admin UI is therefore open to viewers, without the link, the QR code and the e-mail status. |
| The reply | One form, with how many and the host's questions before the buttons, and a line once given | Answering is the one thing every guest does, on the page their link opens, with the event above it and the board below. A reply that was one tap left how many and the host's questions on another tab, where guests didn't find them, so the form asks for them first and the buttons give them all at once; none is needed, since left as they are, a guest is one person who picked and answered nothing. That puts the buttons below the questions, on a phone out of sight of the top of the page, so there a link beside when and where leads to the form, and what the host doesn't need, the box to be remembered by, is after the buttons. Once answered, the card is the answer and a link to change it on Update answer, so the page doesn't ask again. An answer can be taken back to not answered, which deletes what was told with it. A group sign-up asks for a name alone, and the form stays open on the new guest's Event tab. The full name the form preselects, left as it is by a guest who can't come, stays no choice. |
| Calendar | A file from Innby, for guests who are coming | A link to a calendar service would send the event to that service; an iCalendar file reaches any calendar with no third party and no JavaScript. It holds the event alone, never the guest's name, nor their link, which would let whoever sees their calendar answer for them, unless they choose it: Update answer offers the file with the link too, for a guest whose calendar is theirs alone, and says why it's not the one by the time. An end is optional, so without one the entry lasts three hours. |
| Map | A link to a search, in the maps the device has | A map in the page would tell its server about every guest who opens it; a link tells nobody anything until a guest follows it, and then the address alone, with no referrer. On Android a `geo:` link opens the maps app the guest uses. iPhones can't be counted on to know `geo:`, so they get Apple Maps, which opens on the web without the app. Computers mostly do nothing with it, so they get OpenStreetMap, which is no phone maker's and works in any browser, and so do pages opened inside another Android app, where a `geo:` link can end in an error. The browser's User-Agent says which it is, and is neither kept nor logged; an iPad's says it's a Mac, so it gets OpenStreetMap. |
| Compression | Gzip for the stylesheet and the privacy notice alone | Every other page holds a link, a guest's key, and many show what someone typed, such as a name signed up through a group link. Compressing both together lets whoever chooses that text and sees the response's size guess the link (BREACH). The stylesheet is most of what a first visit fetches, so gzipping it, once, gets most of the gain. |
| Copying a link | A link beside its field | A copy button needs JavaScript. Browsers already offer to copy a link that's held or right-clicked, so each link field has an Open link beside it, and a hint saying so. |
| Times of day | The browser's own field, in steps of a quarter of an hour, taking any minute | Most events start on the hour or at a quarter past, so the time fields have a 15-minute `step` from midnight (`min`, without which a saved 19:07 would be where the steps start). Chrome's and Edge's pickers offer the quarters from version 156, Firefox's from 154, and Chrome's arrow keys step by them. A step alone makes every other minute an error the browser won't send, yet a host may want 19:07, so the event forms are `novalidate` and the server takes any minute. That costs the browser's own checks of the form: a missing title or start comes back from the server one error per round trip, on the form shown again, and an end or deadline whose date is half typed and whose time is empty is sent as two empty fields, which the server can't tell from none, so it's saved as none without a word. Suggestions from a `<datalist>` were tried first, but Chrome lists all 96 quarters from midnight with its usual picker behind Other…, Firefox ignores them, and Safari honours neither: a Mac has no time picker, and an iPhone's shows every minute. |
| Styling | One stylesheet of tokens and components | The look changes in CSS alone: colours, type and spacing are tokens at the top, and each kind of thing is one class. A test keeps the templates and the stylesheet in step. |
| Events as code | Import and export, not sync | A file per event, versioned like a Kubernetes manifest, read into the form for a new event. Syncing events from a ConfigMap or Secret was considered, but would put addresses in a public repository or need a watcher; a file the host keeps and imports when needed does what's wanted. Never guests, whose names mustn't outlive the event. |
| What the notice says of the install | Settings, each a sentence in every language | The notice must name who handles guests' data and where they may complain, which differs from one install to the next: the mail service (`INNBY_MAIL_PROCESSOR`), the hosting provider (`INNBY_HOSTING`) and the authority (`INNBY_AUTHORITY_NAME` and `_URL`). Unset, each says the general case: the host's own servers, and the authority where the guest or the host is. The homelab uses MailerSend, an existing account in the EU, on its own servers, under Datatilsynet. |
| Message board | Per event, off by default, four states, threads with votes, no automatic moderation | Guests want to ask about the dress code or share a taxi, and a group chat would need everyone's number. A board on the guests' pages needs nothing new: the personal link already says who's writing, so posting needs no account, and the remember-me cookie, which only holds that link, adds nothing to it. Hosts choose per event whether there's one, whether guests may post or only read and vote on the hosts' news, or keep it hidden while they prepare it; off keeps the posts, so turning it back on loses nothing. Names follow the guest list, so a guest who isn't listed doesn't appear by name here either. Hosts sign with their name and role, as "Hagen (Editor)", so guests know which host answered and what they may decide; without a name of their own, it's their login name, which guests see only up to any `@`, since a provider may name its users by their address. Hosts vote too, once each by login name, as guests do, and the score adds both up; at first they appeared only as "the hosts" and didn't vote. Votes fold away what guests don't want to see, and no filter decides it for them; hosts can delete any post, and a guest can post 30 times an hour. A board holds 500 posts and a thread 100, shown 50 a page in whole threads: without a bound, guests could fill a board until a crowd reading it ran a pod out of memory. Posts take a little Markdown, written here rather than with a crate, since a post needs only emphasis, code, links, lists and quotes, and a renderer that escapes everything else can't let HTML through. It's free text, which the RSVP otherwise avoids, so the notice asks guests not to write about anyone's health or beliefs, and a guest's posts lose their text with them. |
| Metrics | Hand-written Prometheus text, anonymous by type, on a port of their own | Operations need to see errors, slow pages and stuck mail; guests needn't be seen to do that. Only operational numbers, never per event or guest, since a count of one is a person. Label values are a type that only code, route patterns and status codes make, so a request's link or address can't slip in later. A few hundred lines rather than a crate, as for the OIDC client: the format is simple, and fewer dependencies is less to audit. Not on the sites' ports, so nothing public serves them. |
| Logs | An error by its kind, never in its own words | A log has to say what failed, or nobody can mend it, yet an error's own words can quote what it was about: Postgres names the value it couldn't read, a provider describes the login it refused. Logging nothing of the cause keeps those out and leaves a 500 unexplained; scrubbing each message misses the next one. So what a log says of an error is a type, `Cause`, made only from words in the code and from a database error's SQLSTATE code and the constraint or table it names, as `metrics::Label` is for metrics. A failed login through the provider is said in words about its settings and its answers' statuses and codes, never its descriptions. |
| Event file compatibility before going live | None kept | Until Innby is live, the event file's format changes within `innby/v1`. New format versions come once it's live. |
| Schema changes | A migration each, numbered, never edited once on main | sqlx's migrator is already in the binary, records what a database has run with each file's checksum, and refuses to go on if one changed, so a database is never quietly unlike a new one. The schema of the first install with real guests, v0.12.1's, is the baseline, `0001_schema.sql`, rather than the history before it, which no database needs. Not even its opening comment, which says it changes in place, can be mended without its checksum changing. Numbers rather than timestamps, so two branches that each add one collide in review rather than running in an order no one tested; a test holds every file to the checksum it had when it was added, so an edit fails in CI rather than at a pod's start. No down migrations: a release that has to be undone is undone by another migration forward. |

## History

Innby began as `fest`, a single-event RSVP page for one party, and grew from there. The
main steps, oldest first:

1. A dev container, the skeleton, the schema, signed links and the RSVP page.
2. The admin UI, a group sign-up page, optional e-mail with the outbox and mailer, the
   janitor and the privacy notice.
3. The container image and CI; the first deployment, with Cilium policies.
4. Hardening: a strict CSP, timeouts, `cargo deny`, and a first pentest's fixes.
5. Group links in place of the open sign-up page, and the guest list with name choices.
6. Nynorsk, British and American English, and Simplified and Traditional Chinese.
7. Renamed from `fest` to Innby; multi-arch images and a local copy with Compose.
8. The admin UI in every language, a JWT login, styled QR codes, tabs, and end-to-end
   tests.
9. Several events, each deleted 30 days after it starts, and a front page about Innby.
10. Single sign-on with roles.
11. The Helm chart, published to GHCR, with the admin UI under `/admin` if wanted.
12. Restructuring into modules, with a map for people and agents; languages as modules
    with fallbacks.
13. A second pentest: stricter names, capped headers, and a login limit per address.
14. Event files: export, import and copying events, with their group links.
15. The stylesheet as tokens and components, a banner on every page, and sample data.
16. The code organised by page, with handlers named for what they do and every module
    described.
17. A third pentest: a cap on the remembered links the front page reads, control
    characters refused in event texts, a stricter QR colour, and tests dated years
    ahead.
18. QR code styles per event.
19. Before going live: the migrations squashed into one schema, event texts as maps by
    language, and the database checking what the app checks.
20. More password users with roles, roles for one event, and a benchmark with a memory
    budget, run on every release, which led to mimalloc.
21. Remembering a device with a box on the answer, and minigames with high scores, with
    Snake, Tetris and Balloon (in Rust) scored by their own server.
22. Links to copy without JavaScript, remembering a device on group sign-up, a New event
    tab, icons on the admin's tabs, an event's end, and the event for guests' calendars;
    the schema in one file again until going live.
23. Telling guests of a new time or place, the host's own question, the calendar file in
    reminders, and gzip where it's safe.
24. Guests' tabs, events in the host's own language, forms that are safe to send twice,
    and a device that remembers each invitation; the admin token's claims named as the
    standards name them.
25. The site's handlers ending in an error with `?`, as the admin's do, and what was
    said twice said once. A fourth pentest: a cap on the client addresses a rate limit
    remembers, the scheme in the `Origin` check, no caching of an unknown path under a
    link, user names with a letter or digit, and the janitor sweeping expired tokens.
26. Times on the 24-hour clock, a trail of where an admin page is, and languages as
    files alone: a new one is its file in `locales/`, with no list to change.
27. English as the base language, with its Traditional and Simplified variants as
    modules beside the others; a score of how far each is translated, in `innby
    languages` and the benchmark's results; and the admin choosing which languages the
    site offers, each host which their event does.
28. A creator role, the build in the footer, the hosting and the supervisory authority
    named in the notice by settings, an icon, anonymous metrics with a ServiceMonitor and
    a Grafana dashboard, and a message board per event, in a little Markdown, so many
    posts an hour. A fifth pentest, of the board: a bound on its posts and its threads,
    and pages of whole threads, since one page held every post, which a full board read
    by a crowd could have run a pod out of memory with; no link inside a link's text; no
    characters that turn text around; and the board in the benchmark, its worst page
    among them.
29. Spot the guest, an example game played with a pointer: one guest to find in a crowd,
    five rounds a game, the faster the better, scored by its own server as the others are.
30. Live, with v0.12.1: its schema is the baseline, and every change after it a
    migration of its own. The first is the schema gone over once more: an index for each
    query that grows with the guests, scores tied to the games their event offers, and a
    few more of what the app checks.
31. A look for each event to pick, from *Elegant* to *Halloween*, and the host's own CSS
    on top, which may load nothing.
32. An event's title as ASCII art, for hosts who'd like it to look like the 1990s, and the
    emoji beside the title to do without.
33. *Party*, a dark look with a jellyfish, a galaxy and balloons drawn in characters
    beside the page.
34. Light or dark for each event's guests to start with, for its host to say.
35. A choice of 14 kinds of letters for a title that's ASCII art, with serifs and without,
    from *Elegant* to *Scary*.
36. *Housewarming*, a look with the party on one floor of a block of flats and a cat among
    the moving boxes, by night in the dark and by day in light.
37. A switch for a look's pictures, for hosts who like its colours and want a quiet page.
38. Pictures in ASCII art for every look, from a candelabra for *Elegant* to pumpkins for
    *Halloween*, by night and by day.
39. Looks for games nights: *Board games*, *D&D* and *Twilight Imperium*, the last dark
    as *Party* is, with letters for their titles: *Tiles*, *Grimoire* and *Hyperspace*.
    The pictures are drawn for Innby: the ships go by the shapes of the game's pieces, so
    players know them, but nothing is traced from the games' own art.

`git log` has the details.
