# How Innby works

Innby is a small RSVP site: guests say whether they're coming to a host's events, about a
hundred guests each. This page describes how it works today. [decisions.md](decisions.md)
explains why it's built this way, and [development.md](development.md) how to work on it.

## Words used here

| Word | Means |
|---|---|
| **Host** | Whoever runs the events, and the admin UI. Several people can be hosts, each with a role. |
| **Guest** | Anyone invited, or who signed up through a group link. Guests have no accounts. |
| **Event** | One party, with a title, a place, a start and perhaps an end. Everything else belongs to an event. |
| **Invitation** | A guest or household the host invites by name. It has a **personal link**. |
| **Group link** | A link the host makes for a group of people, such as a club's chat. Anyone with it can sign up by giving a name, and then gets a personal link of their own. |
| **RSVP**, **answer** | A guest's reply: coming or not, how many, and how their name shows. One row in `rsvp` per invitation or sign-up. |
| **Guest list** | Who's coming and who hasn't answered, shown to every guest. |

## What guests and hosts do

**A guest** opens their personal link (`/r/{link}`). Nothing else is needed: no account,
no password, no e-mail address. Their pages are tabs, each a page of its own under the
link: **Event** (the event, its calendar file unless they can't come, the answer, and
below it the message board when it's on for guests), **Guest list**, **Games** when the
event offers any, and **Update answer** (the answer's form again, name, e-mail, this
device, their data). Until they've answered, the Event tab is the answer's form: how
many are coming, how their name shows, the host's questions, and the box to have the
device remember them, given all at once with **Attending** or **Can't come**. On a phone,
a link by when and where leads down to it, past what the host wrote. Once they
have, the card there is their answer and a link, *Change your answer*, to the same form
on Update answer. None of the rest is needed for a "coming" to count: left as it is,
they're one person, with nothing picked or answered. There they:

- answer **Attending** or **Can't come**, with how many are coming, and the host's own
  question if the event asks one, by picking one of its choices, and any open questions
  it asks, in their own words;
- take their answer back, to not answered yet, which deletes what they told the host
  with it;
- choose how their name shows on the guest list: in full, as first name and initial, or
  not at all;
- see the guest list, on a page of its own (`/r/{link}/guests`);
- unless they've said they can't come, add the event to their calendar, as a file
  (`/r/{link}/event.ics`) with the event alone in it, never their name or link, unless
  they choose a file with their link (below the answer's form before they answer, on
  Update answer after); an event with no set end lasts three hours there;
- optionally add an e-mail address, to get reminders and their link by mail;
- optionally have the device remember them, so the front page leads back here
  ([below](#the-front-page-and-remembered-devices));
- play the minigames the host offers, if any, each with a high score table
  ([games.md](games.md));
- read the event's message board below their answer, if the host has one on, and vote
  posts up or down;
  where it's open to guests, post and reply too while their name is on the guest list,
  signed with it as the list shows it, and delete their own posts
  ([below](#the-message-board));
- change any of it until the event, download everything kept about them as JSON, or
  delete it all. A guest who signed up through a group's link typed their own name, so
  they may also change it, once an hour; the name on a personal invitation is the
  host's to change.

Someone with a **group link** (`/join/{link}`) types their name, may have the device
remember them, and is then sent to a personal link of their own, coming, with a reminder
to keep it; there, as any guest, they say how many are coming and answer the host's
questions, in the answer's form, left open for them on the Event tab. The form carries a random
token of its own: sent again, as when the answer to the first was lost on the way, it
leads to that first sign-up rather than making a second.

**The host** works in the admin UI (`innby admin`). Its first page lists the **Events**;
beside it, admins have a **New event** tab, a **Users** tab and a **Languages** tab, for
the languages the site offers guests. Each tab has an icon, and
a host whose role allows only one tab gets no tab bar, just the page. An event's pages
come in up to five sections, its tabs: **Guests**, with the guests and
their responses; **Invitations**, with the invitation
links, the group links and the QR codes; **Board**; **Games**; and **Settings**, with the
details, the style and access. A section's tab opens the first of its pages the host may see, and a
section with more than one shows them as a quieter row of sub-tabs under it, so the bar
fits on a phone. The pages are:

- **Guests:** the headcount (coming, no answer, not coming), every guest in a table with
  their pick for the host's question and the hosts' note on them, a CSV export, and *Send
  reminders*. A guest's page has the **note**, up to 500 characters that the hosts keep
  for each other, on an invitation or a sign-up alike: whoever may see the event reads it,
  an organiser writes it, and the guest never sees it. For an editor the page also edits
  their name and party size, makes them a new link (if theirs leaked), shows their QR
  code, or deletes them.
- **Responses:** what the guests answered, added up: the headcount again, how many people
  of those coming each of the host's choices is for and who picked it, and every answer to
  the open questions, under its question. Only here, so there's one count to plan by.
- **Invitation links:** many invitations at once, one per line (`Kari & Ola, 2`), each
  link in a field with an *Open* link beside it: held or right-clicked, the browser offers
  to copy it, which a copy button couldn't do without JavaScript.
- **Group links:** the same for groups, each with its link, QR code and sign-ups.
- **QR codes:** the style every QR code of the event is drawn in: the module shape, a
  colour, and a heart, star or emoji in the middle. Each event has its own, so each
  party's printed invitations and posters look its own; a new event starts plain.
- **Games**, when `INNBY_GAMES` lists any: which minigames the event offers, and each
  one's high scores. Turning a game off deletes its scores, and an admin may delete any
  one of them, such as one that was made up. Every host of the event may play them from
  here too: once they choose to, each game has a link with a score token of theirs, and
  their scores are ranked with the guests', signed with their name and role, as
  "Hagen (Editor)", until they delete them, which takes their name off too.
- **Board:** what the event's message board is, and while there is one, its posts, with
  every guest's name in full, to post and reply as a host, vote, or delete any post. A
  host's post is signed with their name (below) and their role for the event when they
  wrote it, as "Hagen (Editor)"; guests see the name up to any `@`, since a provider may
  name its users by their address. A host votes once a post, by login name, as each
  guest does, and the score adds both up.
- **Details:** the language the event is written in, its title and description (in that
  language, and optionally in each other), place, start and end, time zone and answer
  deadline; the event as a file; or deleting the event. The host may ask guests one
  question of their own, with two to twenty choices; other guests never see the picks,
  and changing the choices in the event's language clears them, since a pick is a place
  in the list. It may also ask up to five open questions, a line each, that guests
  answer in up to 500 characters of their own; only hosts see the answers, on the
  Responses tab, the guest's page and in the CSV. Answers are kept by place too, but follow
  their question's words in the event's language: moving a question keeps them, and
  rewording one clears its answers, which were to something else. A new start, end or place is mailed to every guest with a confirmed
  address, whatever their answer, and noted on the pages of those who answered before it
  until they answer again.
- **Style:** how the event's pages look to its guests: one of the looks Innby comes with,
  each shown as itself, whether the pages start light or dark, whether the look's emoji
  stand beside the title, the letters the title is drawn in if it's to be ASCII art, each
  shown on the title itself, and the host's own CSS on top, with a page to see it on.
  The form is long, so its Save stays at the bottom of the screen.
  [styling.md](styling.md) is the guide to all of it.
- **Access**, for admins: who else may see or run this event alone, by the name they log
  in with, as a viewer, an organiser or an editor.

**New events** are typed into a form on the New event tab, which also takes group links,
a line each. The form can be filled in for you: from an **event file** (below), or by
*Copy to a new event* on another event's Details tab, for next year's party. Either way
the new event's pages and QR codes keep the style they had. A start more than 30 days ago is
refused, new or changed, since the janitor would delete the event at once: an old event
file imported without a new date, say. An end is optional, and must come after the
start; guests see it beside the start, and without one their calendars show the event as
three hours long.

**Event files** hold an event's details, its group links, and the style of its pages and
QR codes, in TOML, but never its guests. *Download as a file* on the Details tab saves one; *Import
an event* on the New event tab reads one, uploaded or pasted, into the new event's form,
to check and change before creating it. Like a Kubernetes manifest, a file says what it is:

```toml
apiVersion = "innby/v1"
kind = "Event"
starts = "2026-12-12T19:00"
ends = "2026-12-13T01:00"
time_zone = "Europe/Oslo"
location = "Storgata 1, Oslo"

[title]
nb = "Julebord"
en = "Christmas party"

[qr]
shape = "dots"
color = "#b71c1c"
icon = "star"

[style]
look = "christmas"

[[groups]]
name = "Climbing club"
max_party_size = 2
```

Innby reads `apiVersion` and `kind` first, so a file in a later format, or of another
kind, is refused by name rather than misread. A change to the format gets a new version, read
alongside the old one, so a file a host kept can always be imported.
`innby event list`, `export` and `import` do the same from the command line.

**Languages:** each language is a file in `locales/`, a module that holds the texts it
has and falls back to others for the rest, in the end to English, the base. Innby comes
with English, its Traditional (British, formal) and Simplified (American) variants,
Bokmål, Nynorsk, and Simplified and Traditional Chinese.
[translating.md](translating.md) has the details. A page's language comes from `?lang=`
or the browser's `Accept-Language`, matched as BCP 47's lookup does (RFC 4647), among
the languages on offer:

- **The site** offers the languages an admin ticks on the **Languages** tab, with one of
  them the default for a browser that asks for none. A file may be there without the
  site using it. Until an admin picks, it offers them all, with English the default.
  `innby serve` reads the choice from the database and keeps it for ten seconds.
- **An event** is written in one language, the host's own when they make it, and may
  have its texts in others; a guest reading a language it lacks gets the nearest it
  has, as the site's texts fall back, and in the end the event's own. Its host can
  narrow its pages to some of the site's languages, in its form. Its own language is
  always offered there, and is those pages' default.
- **The admin UI** stays in every language.

A guest's language is kept with their answer, for their mail: the language of the page
they answered on. Calculating an event's offer does not change request state: the
`Guest` and `Joining` boundaries install it explicitly before choosing the language,
so the page and its language menu use the same offer.

## One binary, several workloads

Innby is one Rust binary, `innby`, run as separate workloads. They don't call each other;
Postgres links them.

| Command | Runs as | Does | Needs |
|---|---|---|---|
| `innby serve` | Deployment, 2 replicas | The public site, on port 8080 | the database, the link key |
| `innby admin` | Deployment | The admin UI, on port 8081 | the database, the link key, the admin's secrets |
| `innby mailer` | Deployment, 1 replica | Sends the mail queued in the database, over SMTP | the database, the link key, SMTP |
| `innby janitor` | CronJob, hourly | Deletes what the retention rules say is due | the database |
| `innby migrate` | init container of `serve` | Brings the database schema up to date | the database |
| `innby game-key --dir DIR [GAME]` | init container of the games | Works out the keys the games send their scores with, a file for each ([games.md](games.md)) | the link key |
| `innby invite [--event ID] NAME [MAX]` | by hand | Makes an invitation and prints its link | the database, the link key |
| `innby event list`, `export ID`, `import FILE` | by hand | Lists events, prints one as an event file, or makes one from a file | the database |
| `innby hash-password` | by hand | Hashes a host's password, read from stdin | nothing |

Splitting it this way keeps each part to what it needs: the public site has no SMTP
credentials, the admin UI can be kept off the internet, and each workload can have its
own network policy.

How the parts fit together, and what they say to each other. Every workload is the same
binary; only Postgres links them, and the gateways decide who reaches which. The games run
apart from Innby, on an origin of their own (see [games.md](games.md)), and monitoring is
optional (`metrics` in the chart).

```mermaid
flowchart TB
    guest([Guest's browser])
    host([Host's browser])

    subgraph games [Minigames]
        gamepages[Game pages]
        gameservers[Game servers<br/>work out the scores]
    end

    external[External gateway<br/>HTTPRoute or Ingress]
    internal[Internal gateway]

    subgraph innby [Innby's workloads]
        direction TB
        migrate["innby migrate<br/>init container"]
        serve["innby serve<br/>public site :8080<br/>internal API :8083"]
        admin["innby admin<br/>admin UI :8081"]
        mailer["innby mailer<br/>sends the outbox"]
        janitor["innby janitor<br/>CronJob, hourly"]
    end

    db[("Postgres 18<br/>CloudNativePG")]

    oidc[OpenID Connect provider<br/>such as Authelia]
    smtp[Mail service<br/>such as MailerSend]
    inbox([Guests' and hosts' inboxes])

    subgraph monitoring [Monitoring]
        prometheus[Prometheus<br/>ServiceMonitor]
        grafana[Grafana<br/>GrafanaDashboard]
    end

    guest -->|"answers, guest list, board"| external --> serve
    host -->|"events, guests, users"| internal --> admin
    host -.->|logs in| oidc
    admin -->|"keys, tokens"| oidc

    guest -->|"plays, with a score token"| gamepages
    gamepages -->|"scores, CORS"| serve
    gamepages --> gameservers
    gameservers -->|"scores, internal API"| serve

    migrate -->|schema| db
    serve <--> db
    admin <--> db
    mailer <-->|"mail jobs"| db
    janitor -->|"deletes what's due"| db

    mailer -->|SMTP| smtp --> inbox

    grafana -->|queries| prometheus
    prometheus -.->|"/metrics :9090"| innby
```

Pages are rendered on the server from [askama](https://github.com/askama-rs/askama)
templates, with no JavaScript, and the stylesheet with its pictures, the templates, texts
and migrations are all compiled into the binary. The container image holds nothing but
that binary. One stylesheet styles both sites, built from tokens (colours, type, spacing)
and a handful of components, so the look changes there alone.

## Links are the keys

A guest's link *is* their access: whoever has it can answer for them. So links are hard to
guess, and nothing secret about them is stored.

```
/r/{id}.{sig}
  id  = base64url(rsvp.id)                                              22 characters
  sig = base64url(HMAC-SHA256(INNBY_LINK_KEY, "rsvp" ‖ id ‖ link_nonce)[:16])   128 bits
```

- The server recomputes the signature and compares it in constant time. A copy of the
  database gives nobody a working link, yet the host can show a guest's link again at any
  time.
- **A new link** for a guest bumps `link_nonce`, which makes the old one stop working.
- **Group links** (`/join/…`) are signed the same way, with their own purpose.
- **E-mail confirmation links** (`/e/…`) also sign the address and an expiry 48 hours
  ahead, so they stop working when the address changes.
- `INNBY_LINK_KEY` signs them all. Changing it breaks every link.

Because links sit in URLs, the site takes care with them: link pages are `no-store`, no
page sends a `Referer`, nothing is loaded from other sites, logs record the route pattern
(`/r/{link}`) and never the path, and the guest list is a page of its own, so a chat
app's link preview never shows another guest's name. Host-flow logs likewise use actions,
bounded roles and record or job ids, never host names, addresses, passwords, bearer tokens
or signed links; SMTP errors stay in the outbox rather than the logs.

An error's own words can quote what it was about, so a log line says what failed as a
`Cause` (`src/cause.rs`) instead, which can't be made from them: a database error is its
SQLSTATE code and the constraint or table it names, as `database error 23505 on
admin_user_email_key`, and anything else is words from the code. A failed login through
the provider is logged in words about the provider's settings and how it answered: its
status and, if it's one the specifications name, its error code, never the error's
description, what the browser brought back, or what userinfo said.

## E-mail, optional

A guest can add an address on their page, ticking an unticked consent box. The address is
saved unconfirmed, and a confirmation mail is queued in the same transaction (the
**outbox**). The confirmation mail contains nothing a guest typed, so nobody can use it to
send a message to someone else. The guest confirms by pressing a button on the page the
mail links to: mail scanners that open links can't confirm for them. Then their link
comes by mail, and later any reminders the host sends, and word when the event's start,
end or place changes. A reminder or a change notice to a guest who's coming carries the
event as a calendar file, as their page offers it.

- Only a *confirmed* address must be unique within an event. If someone else already has
  it, that person gets a mail pointing to `/lost`, and the page looks the same either way,
  so it never reveals whose address is whose.
- `/lost` mails a guest their links for every event where the address is confirmed. It
  answers the same whether or not the address is known, and looks it up after answering,
  so its timing doesn't tell either.
- Mail is in the language the guest used when adding the address.
- The **mailer** checks the outbox every 5 seconds and takes one job at a time: it moves
  the job's next try five minutes on, which keeps other mailers off it, re-reads the guest
  (skipping the mail if the address changed), signs a fresh link, sends the mail and
  records how it went. No lock is held while the mail server has it, so a slow one never
  keeps a guest from deleting their answer. A server that hasn't taken a mail within a
  minute has failed, and a failed send is retried with backoff, from a minute up to six
  hours, ten times at most. Told to stop, the mailer finishes the mail it's on; one killed
  before it could record a mail that went sends that one again. SMTP errors go into the
  outbox row, not the logs, since they often quote the address.
- Rate limits: adding an address and `/lost` allow 5 mails an hour per client address and
  100 a day in all. Like every limit here, they're counted in the memory of each process,
  so with two pods of the site, as the chart runs, up to twice as much gets through, and
  a restart starts them over. They're there to stop a flood, not to count exactly, and a
  count the pods share would mean storing addresses.

## The front page and remembered devices

`/` is about Innby, not any one event: event details show only on link pages. If a guest
asks a device to remember them, by ticking the box below the answer buttons or on the
group sign-up form (unticked until they do, since a box ticked for them wouldn't be
asking; once answers close, a button does it), the browser keeps their link in one
cookie per invitation (`__Host-innby-{invitation}` over HTTPS, so two sign-ups to one
event through a group's link are both remembered; `HttpOnly`, `SameSite=Lax`,
expiring when the event's data is deleted). The front page then lists each remembered
invitation, those to come or under way first, the soonest first, and those over after
them, under a heading of their own, each with a button back. The cookie gives no access by
itself: pages still read the link from the URL. A link that stops working is dropped
from the cookie the next time the front page sees it, and answering with the box
unticked, *Forget it here* on the front page or *Forget this device* on the guest's
details drops it on demand. The front page reads ten such
cookies at most, and looks them all up in one query. These are the public site's only
cookies; language and colour scheme travel in `?lang=` and `?theme=`.

## The guest list

Every link page has a *See who's coming* button to the guest list. It lists everyone
invited who hasn't declined, under **Coming** and **Not answered yet**, each name as its
guest chose:

| Choice | Shown as |
|---|---|
| Full name | Kari Nordmann |
| First name and initial | Kari N. (or the family name alone in Chinese, Japanese or Korean script: 王**) |
| Hidden | not listed; the list ends "+ 1 more", counting those a hidden guest brings too |

Guests choose in the answer's form, and once answers have closed, in a form of its own
on Update answer, since the privacy notice lets them change it at any time.
Until a guest chooses, their name shows as first name and initial before they answer,
and in full once they're coming. A name that more than one is coming under says how many
they are, as "Kari & Ola Nordmann · 2 people". Each heading's total counts hidden guests
too.

Names are letters in any script, with their accents, spaces, and the punctuation names
use (`- ' . , &` and middle dots); a group's name may also have digits. Anything else,
such as `<`, emoji or digits in a person's name, is refused with a message saying what's
allowed.

## The admin UI

**Where:** on a hostname of its own, or under a path of the site's, such as `/admin`
(`INNBY_ADMIN_URL`). Under a path, its pages, links and cookies stay under that path.

**Logging in**, either way or both:

- **A user name and password**, checked against an argon2 hash. The users are the
  built-in admin (`INNBY_ADMIN_USER` and `INNBY_ADMIN_PASSWORD_HASH`; leave the hash out
  to turn it off) and any in `INNBY_ADMIN_USERS`, each `name:role:hash`, as
  `ola:editor:$argon2id$…`, apart by spaces or lines; the role may be `none`; and those
  an admin makes on the **Users** tab, beside Events, with a role and a first password,
  kept in `admin_user`. A login sets an HS512 JWT good for a day and a refresh token good
  for 30 days, both `HttpOnly` cookies; logging out revokes both. Changing a config user,
  their role or their password logs every browser out. A user made on the Users tab has
  a generated account UUID and a password version; both are in password sessions and
  refresh tokens, so deleting and recreating the same name never revives the old ones.
  Their role is read on each request, so a new one counts at once, and a new password or
  their deletion logs them out everywhere. An admin can't change or delete themselves
  there, but for their name.
  Such a user may have an e-mail address, which an admin sets on the Users tab or they
  set on their own **Account** page, where they also change their password, giving the
  current one. With an address, "Forgot your password?" on the login page mails them a
  link to set a new one, which works for an hour; an admin can make a user with an
  address and no password, and they're mailed a link to set their first, which works for
  a week. The link is signed with the link key over the user, account UUID, address,
  password version and expiry, so it works once and not after the account or address
  changes; the mailer signs it as the mail goes out, so nothing secret is stored, and
  it leads to `INNBY_ADMIN_URL`. Asking says the same whether or not there's such a
  user, and is limited to 5 an hour per address and 50 from all. The config's users
  and a provider's have no account page and no such link: their logins live elsewhere.
  Passwords are hashed before the write, without holding database locks. The write
  checks the expected UUID and version, and a mailed link's address and expiry too,
  then returns the new version. Only that result authorises a replacement session;
  stale operations cannot overwrite a newer password or consume a link twice. A host
  whose own change finds the password changed since their request began is sent to log
  in again, as their login is over by then. An admin's new password for a user rests on
  nobody's knowing the old one, so it's written to the account by its UUID alone, and
  stands whatever the password was.
  Ten attempts in 15 minutes from one address lock that address out for the rest of the
  window, and 100 from all addresses together lock everyone out, which bounds guessing
  from many addresses.
- **Single sign-on** through an OpenID Connect provider such as Authelia, which also says
  what role each host has. [single-sign-on.md](single-sign-on.md) explains the roles and
  the setup.

The JWT uses the registered claim names where there are any: `sub` for the user, and for
a password login `amr: ["pwd"]` (RFC 8176) with no role, since a password user's is read
on each request. A provider's login has `provider: true`, Innby's own, as no standard
names it, the role the provider gave in `roles` (RFC 9068), which Innby takes at its
word until the token expires, and the name it gave in `name`.

**Names:** a host may have a first and last name beside what they log in with. It's what
others see of them, on board posts, among the high scores and on the admin pages, and
nothing else: roles, sessions and links never go by it, as it needn't be theirs alone. An
admin gives a password user theirs on the Users tab (`admin_user.full_name`), and only an
admin can, so nobody takes someone else's; the user's Account page says what it is. A
provider's host has the one it gives (see [single-sign-on.md](single-sign-on.md)), and
the config's users have none. Without one, their user name stands in its place. Posts and
scores keep the name they're signed with beside who signed them (`host_label`), and a
change goes on those there already, so a wrong name is put right everywhere at once: an
admin's when they save it, a provider's at the host's next login. Deleting a
password user leaves what they signed, under a random name in place of their user name, so
an account made later with that name doesn't own it, vote as them or beat their scores.

**Roles:** a *viewer* sees events, headcounts, who's coming and the hosts' notes on them,
but not links, e-mail status or the guest export, since those let you act as a guest. An
*organiser* also runs the event's message board, sends reminders, writes the notes and
downloads the guest list, without the links and addresses, which would let them act as a
guest. An *editor* also runs
events: invitations, group links, guests, reminders, the guest export, the details, the
style of the pages and the QR codes, and the event file. A *creator* also makes new events, by hand, by
copying one or from a file, and deletes the events they made and gives roles for them.
An *admin* does that for every event, deletes scores in the minigames, makes password
users and picks the site's languages. Each event keeps the name of the host who made it
for this, which goes with the event. Pages check the role, and only show what it allows.

A host's own role, from the config (`none` there for no role) or the provider, is for
every event. On an event's Access tab, an admin can give anyone a role for that event
alone, viewer, organiser or editor, by who they are: a password user's name, or the
provider's `sub`, which a provider's users can't pick as they may a user name, so a role
never passes to someone who takes a name (a `sub` that's a password user's name is
turned away). On that event's pages, and its guests' and groups', a host has the higher
of their own role and the event's. Without a role of their own, they see only the events
that give them one; through the provider, they can't log in until one does. The role for
an event is looked up on each request, so taking it away works at once.

## The message board

An event can have a message board (`event.board`), which its editors set on the Board tab
to one of four states:

| State | Hosts | Guests |
|---|---|---|
| Off | no board; its posts are kept | no board |
| Hidden | read, post, reply, delete | no board |
| Hosts post | read, post, reply, delete | read and vote |
| Open | read, post, reply, delete | read, vote, post and reply |

Threads show the best score first, then the newest; replies the best, then the oldest, as
a conversation reads, nested three deep. Deeper ones line up at the third level, each
after the post it answers and saying whom it answers ("↪ Kari N."), so a long exchange
doesn't narrow away on a phone. A page holds whole threads until it has 50 posts, and
only its posts' text is read from the database; a vote, post or deletion leads back to
the page the thread is on now. A board holds 500 posts at most, and a thread 100, so the
largest page is bounded: the benchmark draws a full thread of the longest posts, in
characters of three bytes each, under the memory budget. A post whose votes add up below
zero is folded away with its replies, one click to open, and nothing else is moderated:
no filters, no automatic hiding beyond that. Guests vote with their personal link, one
vote a post, not on their own; the same vote again takes it back, and nobody sees who
voted how, only the sum.

A post is at most 2000 characters, in a little Markdown (`src/markdown.rs`): bold,
italics, code, links to the web or an e-mail address, lists and quotes, and line breaks
where the writer made them. Everything else is escaped, so a post holds no HTML of its
own; links are marked `nofollow ugc`, and characters that turn text around, with which a
link's address could show back to front, are refused. A guest may post or reply 30 times
an hour, counted
in memory by their RSVP rather than their address, so a household on one network doesn't
share it; hosts aren't counted.

Nobody posts anonymously. A post shows its guest's name as the guest list does at the
time it's read, so only a guest on the list may post or reply: one who hid their name is
pointed to Update answer to show it, and one who isn't coming, and so isn't on it, reads
and votes only. A guest who leaves the list after posting keeps their first name and
initial on what they wrote, rather than becoming "a guest". And since a new name shows on
every post at once, a guest who may change their name can do so once an hour, counted
in memory as posts are.

Hosts sign with their name and role, as "Hagen (Editor)": their first and last name if
they have one, and otherwise their user name, which guests see only up to any `@`, as a
provider may use an address for one. Hosts see everyone's name in full. A guest may delete
their own posts, and a host any. With the board off or hidden the posts are kept, so the
guest finds theirs on Update answer instead, to delete there. A deleted post with replies
stays as "[deleted]", so the replies keep their place; without replies it goes, with any
empty posts above it that were only kept for it. Deleting a guest does the same to their
posts, in the database (`board_post_forget`), and deletes their votes. Forms post and the
page comes back, with no JavaScript: a reply form folds out under each post, and on a
guest's page the form for a new thread folds out below them all, so a guest has read
what's been said before writing; a new thread that can't be posted comes back to its form,
open, with why. The vote buttons say which way the guest voted. Everything on the board,
posts, replies and votes, is deleted with its event.

## Data and retention

The schema is the commented
[`migrations/0001_schema.sql`](../migrations/0001_schema.sql), as v0.12.1 shipped it, and
the migrations after it, each a change of its own. Every table, with how they hang
together: a solid line is a foreign key, a dashed one a login name the database doesn't
tie to a row, since a name in the config or at the provider has no row. The tables on
their own are the admin's logins and settings.

```mermaid
erDiagram
    event ||--o{ invite_group : "has group links"
    event ||--o{ rsvp : "has guests"
    invite_group |o--o{ rsvp : "signed up through"
    event ||--o{ event_access : "gives a role for"
    event ||--o{ event_game : offers
    rsvp ||--o{ game_score : "has a best"
    event_game ||--o{ game_score : "kept while offered"
    event_game ||--o{ game_host_score : "kept while offered"
    event ||--o{ game_host : "has playing hosts"
    game_host ||--o{ game_host_score : "has a best"
    event ||--o{ board_post : "has on its board"
    board_post |o--o{ board_post : "answers, in a thread"
    rsvp |o--o{ board_post : writes
    board_post ||--o{ board_vote : gets
    rsvp ||--o{ board_vote : casts
    board_post ||--o{ board_host_vote : "gets from hosts"
    rsvp |o--o{ outbox : "is mailed"
    admin_user |o--o{ outbox : "is mailed"
    admin_user |o..o{ event : "made, by name"
    admin_user |o..o{ event_access : "is given, by name"

    event {
        uuid id PK
        text lang "written in"
        text created_by "host's login name"
        text_array langs "offered in"
        jsonb title "by language"
        jsonb description "by language"
        text location
        timestamptz starts_at
        timestamptz ends_at
        timestamptz changed_at "time or place"
        jsonb question "by language"
        jsonb choices "by language"
        jsonb open_questions "by language"
        text time_zone
        timestamptz rsvp_deadline
        qr_shape qr_shape
        text qr_color
        qr_icon qr_icon
        text qr_emoji
        board_state board "off, hidden, hosts, open"
        text look "how its pages look"
        color_scheme color_scheme "null for what suits the look"
        boolean ascii_art
        boolean title_emoji
        text ascii_title "its letters, or null"
        text css "the host's own"
        text css_version "generated"
    }
    invite_group {
        uuid id PK
        uuid event_id FK
        text name
        int max_party_size
        int link_nonce "bumped to revoke"
        timestamptz created_at
    }
    rsvp {
        uuid id PK
        uuid event_id FK
        uuid group_id FK
        text name
        rsvp_response response
        int party_size
        int max_party_size
        name_display name_display
        int link_nonce "bumped to revoke"
        text lang
        text email UK "per event, once confirmed"
        email_status email_status
        timestamptz email_consent_at
        text privacy_version
        timestamptz responded_at
        timestamptz created_at
        smallint choice "the host's question"
        text_array answers "the open questions"
        text host_note "the hosts', never the guest's to see"
        text sign_up_token
    }
    outbox {
        bigint id PK
        uuid rsvp_id FK "a guest's"
        text admin_user FK "or a host's"
        text lang "a host's mail's"
        outbox_kind kind
        timestamptz created_at
        int attempts
        timestamptz next_try_at
        timestamptz sent_at
        text last_error
    }
    event_access {
        uuid event_id PK, FK
        text user_name PK "login name"
        event_role role "viewer, organiser, editor"
    }
    event_game {
        uuid event_id PK, FK
        text game PK "id in INNBY_GAMES"
    }
    game_score {
        uuid rsvp_id PK, FK
        uuid event_id FK "the guest's"
        text game PK, FK
        bigint score "points or ms"
        timestamptz scored_at
    }
    game_host {
        uuid id PK "their score tokens name it"
        uuid event_id FK
        text host_name "login name"
        text host_label "the name they sign with, if another"
    }
    game_host_score {
        uuid host_id PK, FK
        uuid event_id FK "the host's row's"
        text game PK, FK
        text host_role "theirs when they set it"
        bigint score "points or ms"
        timestamptz scored_at
    }
    board_post {
        uuid id PK
        uuid event_id FK
        uuid parent_id FK "the post it answers"
        uuid thread_id FK "its thread's first"
        uuid rsvp_id FK "a guest's"
        text host_name "or a host's"
        text host_label "the name it's signed with, if another"
        text host_role "theirs when they wrote it"
        text body "none once deleted"
        timestamptz created_at
    }
    board_vote {
        uuid post_id PK, FK
        uuid rsvp_id PK, FK
        smallint vote "1 or -1"
    }
    board_host_vote {
        uuid post_id PK, FK
        text host_name PK "by login name"
        smallint vote "1 or -1"
    }
    admin_user {
        text name PK
        text full_name "first and last, for show"
        uuid id UK "immutable account identity"
        text role "or none"
        text password_hash "argon2, none until set"
        text email UK
        int version "bumped by a new password"
        timestamptz created_at
    }
    site_languages {
        boolean only_row PK
        text_array offered
        text default_lang
    }
    admin_form_sent {
        text token PK
        text page
        timestamptz sent_at
    }
    admin_refresh_token {
        bytea digest PK "keyed hash"
        timestamptz expires_at
    }
    admin_revoked_jwt {
        uuid jti PK
        timestamptz expires_at
    }
```

In short:

| Table | Holds |
|---|---|
| `event` | the language it's written in and those its pages are offered in, title and description (maps by language code, with that language always there), place, start and any end, time zone, answer deadline, when its time or place last changed, the host's question and its choices, its open questions, the style of its QR codes, its pages' look, whether they start light or dark, whether their title has emoji beside it, the letters it's drawn in if it's ASCII art, and the host's own CSS |
| `rsvp` | each invitation or sign-up: name, answer, party size and its maximum, link nonce, language, optional e-mail and its status and consent time, privacy notice version, how the name shows, the group it came through, the pick for the host's question, the answers to its open questions, the hosts' note on the guest |
| `invite_group` | group links: name, maximum party size, link nonce |
| `event_access` | roles for one event: the name a host logs in with, viewer, organiser or editor |
| `event_game`, `game_score` | the minigames an event offers, and each guest's best score in each |
| `game_host`, `game_host_score` | hosts who play an event's minigames, by login name, and each one's best score in each, with their role when they set it |
| `board_post`, `board_vote`, `board_host_vote` | the event's message board: each post's text, whose it is (a guest, or a host by login name and role) and what it answers; each guest's and each host's vote on a post, up or down |
| `outbox` | mail to send, to a guest or to a host made in the admin UI (in the language they asked in): kind, attempts, next try, when sent, last error |
| `admin_user` | password users an admin makes: name, immutable account UUID, an optional first and last name, role, argon2 hash (none until they set one from a link), an optional e-mail address, and a version that a new password bumps |
| `site_languages` | the languages the site offers guests and its default, once an admin has picked: one row |
| `admin_form_sent` | for a day, the token of each admin form that made something, and where it led, so the same form sent twice makes it once |
| `admin_refresh_token`, `admin_revoked_jwt` | keyed hashes of refresh tokens, and logged-out JWTs, until they'd expire |

Deleting an event deletes everything in it, and deleting an answer deletes its mail. Enums
such as the answer are Postgres enum types, and queries are checked against the schema at
compile time (`sqlx`). The database checks what the app checks, too: a title in the event's language,
texts only in the site's languages and within their lengths, no control characters, a
lower-case address, and a sign-up's group in the sign-up's own event.

**Retention**, enforced hourly by `innby janitor`:

| What | Kept |
|---|---|
| An event and everything in it | until 30 days after it starts |
| An e-mail address not confirmed | 48 hours |
| A record of sent mail | 7 days |
| Client addresses for rate limits | in memory only, for the limit's window, 20 000 at most per limit |
| Hosts' refresh tokens (as keyed hashes), logged-out JWTs and the admin forms' tokens | until they expire; a day for a form's |

Each rule is applied whatever becomes of the others, and the janitor's Job fails if one
did. Since nobody watches a CronJob, the site's metrics say what's overdue, and with the
Prometheus Operator the chart sets an alert on it (see [Metrics](#metrics)).

Nothing is backed up on purpose: nothing should outlive those 30 days.

## Privacy and security

Innby is built to keep as little as it can. [ropa.md](ropa.md) is the GDPR record of
processing, with the legal bases; the privacy notice is at `/privacy` in every language
(`templates/privacy/`).

- **Kept:** a name or label, the answer and party size, the language, the pick for the
  host's question if there is one, the answers to its open questions if the guest gives
  any, and, only if the guest adds one, an e-mail address. No dietary needs (that would
  be health data), no IP addresses. Open answers are free text, so the forms ask hosts
  not to ask, and guests not to write, about health or beliefs.
- **Shown to others:** the guest list, as each guest chose. Hosts see everything; how much
  of it depends on their role.
- **No third parties:** no CDNs, fonts, analytics or CAPTCHAs; a honeypot field and rate
  limits keep bots out of group sign-up.
- **Headers:** a strict Content Security Policy (no scripts at all, no framing),
  `Referrer-Policy: no-referrer`, `X-Content-Type-Options: nosniff`, cross-origin
  isolation, `noindex`, and HSTS over HTTPS.
- **A host's own CSS:** an event's pages can have some, on top of Innby's. Whoever may
  write it already decides what the page says, so they may decide how it looks; what they
  can't do is have it load anything, which would tell another site who opens an
  invitation, and when. The Content Security Policy sees to that in the browser, and
  the CSS is checked when it's saved or imported (`style::css`), which tells the host and
  stands behind the policy. It's a stylesheet of its own, `/styles/{event}`, since the
  policy allows no inline styles, and browsers keep each version of it. It's on that
  event's pages alone, never the admin UI's, where it could mislead another host. Innby's
  stylesheet is in a cascade layer: the event's CSS wins over it, but for a few rules. By
  those the link to the privacy notice and the words a guest consents by don't go by
  accident, and nothing moves for guests who've asked for less motion.
- **Forms:** cross-site form posts are refused using the browser's `Sec-Fetch-Site`
  header (or `Origin` on older browsers, which must be the site's own, scheme and
  host), so no CSRF tokens are needed.
- **Compression:** only the stylesheet, its pictures and the privacy notice are gzipped.
  A page that holds a link is never compressed, so its size can't give the link away
  (BREACH).
- **Limits:** requests time out after 15 seconds and their headers after 10, headers are
  capped at 16 KiB and bodies at 2 MB.
- **Containers:** non-root, read-only, no capabilities, no service account token.
- **Metrics:** anonymous, on a port of their own that no route reaches (see below).

## Metrics

With `INNBY_METRICS_LISTEN` set, the site, the admin UI and the mailer each serve
metrics for Prometheus at `/metrics` on that address, a port apart from the pages, which
no route or Ingress leads to and the network policies open only to whoever scrapes them.
The chart turns them on, with a ClusterIP Service each, a ServiceMonitor and an alert where
the cluster has the Prometheus Operator, and, if asked, a dashboard for Grafana
(`charts/innby/dashboards/innby.json`).

They say how Innby is doing, never who did what:

| Metric | What |
|---|---|
| `innby_http_requests_total` | Requests, by route pattern (`/r/{link}`, never the link), method and status |
| `innby_http_request_duration_seconds` | How long they took, by route pattern and method |
| `innby_mails_total` | Mail jobs sent, failed or dropped (mailer) |
| `innby_outbox_jobs` | Mail not sent: waiting, or given up on (mailer) |
| `innby_retention_overdue_seconds` | How long past its deletion the oldest data is, by kind: events, unconfirmed addresses, records of mail; 0 for none (site) |
| `innby_db_connections` | The database pool's connections, idle or in use |
| `innby_process_resident_memory_bytes`, `innby_process_start_time_seconds` | The process |
| `innby_build_info` | The release and commit |

Nothing is counted per event or per guest, so no number can single anyone out, and a
label's value can only come from the code, a route's pattern or a status code
(`metrics::Label`): a request's path, with the link in it, its address and its headers
can't reach one. A method outside GET, HEAD and POST counts as `other`, so a client
can't invent label values either. A test sends a guest's request and checks the metrics
hold its route and nothing it carried.

## Running it

The Helm chart in [`charts/innby`](../charts/innby/README.md) runs the workloads above on
any cluster with a Postgres to reach. It can add HTTPRoutes or Ingresses, and standard or
Cilium network policies. [`deploy/`](../deploy/README.md) is one homelab's installation
of it.
