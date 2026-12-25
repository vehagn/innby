# Minigames

A host can offer minigames on an event, each with a high score table: points, or time
taken. Guests play from their own page, and their best score in each game shows there,
in the game, and on the event's Games tab in the admin UI. Hosts can play too, from
that tab.

Innby doesn't contain the games. A game is any web page, served from an origin of its
own, that talks to Innby's scores API. There are two kinds:

- **A game in the browser** sends its scores from the guest's browser. It can be a single
  HTML file, but anyone can make a score up with a request, so it suits a game where that
  doesn't matter.
- **A game with a server of its own** has that server work the score out, and send it
  to Innby's internal API with the game's key. The browser never says what it scored.

The examples are all of the second kind, and score in one of two ways:

- **By replaying the round.** The browser plays with the game's rules, and the server
  replays the moves with the same rules to score them. [`games/snake/`](../games/snake/)
  and [`games/tetris/`](../games/tetris/) are two, meant to be copied.
  [`games/spot/`](../games/spot/), Spot the guest, is a third, played with a pointer and
  scored by how fast it goes. [`games/balloon/`](../games/balloon/) is a fourth, with its
  rules in Rust, built to WebAssembly that both run.
- **By playing it on the server**, as it happens. [`games/reaction/`](../games/reaction/)
  is one: the server says when to click, and times it.

[`games/serve.js`](../games/serve.js) serves the examples, with Node.js and no packages,
and `just up` runs it on :8082.

## Setting games up

1. Serve the games on an origin other than the site's, one game per path:
   `https://games.example.com/quiz/`, `https://games.example.com/snake/`. For games in the
   browser, a static file server or a bucket does; Innby needn't reach it.
2. List them for Innby:

   ```sh
   INNBY_GAMES_URL=https://games.example.com
   INNBY_GAMES="quiz:points:Quick quiz; reaction:time:server:Reaction"
   ```

   Each game is `id:points|time:Name`, apart by `;` or lines. The id is its path under
   `INNBY_GAMES_URL` and how scores name it: letters a to z, digits and `-`. `points`
   means the most wins; `time` is milliseconds taken, and the fewest wins. The name is
   what the pages show, in every language. For a game with a server of its own, put
   `server:` before the name, as for Reaction here, and Innby takes its scores from that
   server alone. In the chart, put both under
   `extraConfig`, and see [the server's own section](#a-game-with-a-server-of-its-own).

   A game that's served somewhere else has its page's address in `INNBY_GAME_URL_{ID}`, as
   `INNBY_GAME_URL_BIG_QUIZ=https://big-quiz.example.org` for `big-quiz`. If all of them do,
   `INNBY_GAMES_URL` can be left out.
3. On an event's **Games** tab, tick the games it offers. Turning one off deletes its
   scores.

### Why an origin of their own

A game is JavaScript, and JavaScript on the site's own origin can do whatever the
guest's browser can there: read the guest's pages, their personal link with them, and
answer or delete their reply. So Innby refuses an address for a game on the site's origin,
and a game gets a **score token** instead of the link. It saves and reads that guest's
scores in that one game, nothing else, and stops working when the guest gets a new link.

A subdomain (`games.example.com` beside `fest.example.com`) or another port will do: the
origin is what counts.

## Writing a game

### Starting

The guest's page links to `{INNBY_GAMES_URL}/{id}/`, or the game's own address, with three
values in the fragment:

```
https://games.example.com/reaction/#innby=https://fest.example.com&token=AZJ3….k2Pq…&lang=en
```

| Value | |
|---|---|
| `innby` | The site's origin, where the API is |
| `token` | The guest's score token for this game, or a host's |
| `lang` | The guest's language: `nb`, `nn`, `en`, `en-us`, `zh-hans` or `zh-hant` |

Browsers never send the fragment to a server, so the token doesn't reach the games'
server or its logs. Read it, then take it out of the address bar with
`history.replaceState`, so a bookmark or a link to the page doesn't carry it.

A host's Games tab links the same way, with a token of theirs; a game needn't tell the
two apart.

Without a token, as when someone opens the game directly, let them play, and say that
their score is kept only when they play from their invitation's page.

### Back to the event

Give the player a button back to the event, as every example has at the top of its page,
out of the way of the buttons a round is played with. The page they came from has their
personal link for an address, so Innby doesn't tell the game where it is. The browser
knows, and going back in its history takes a guest to their Games tab, and a host to
theirs, with the scores as they are by then:

```js
button.addEventListener("click", () => history.back());
```

Two things to mind:

- **Show it only when there's a way back.** `history.length` is 1 when the game was
  opened in a tab of its own, and without a token the player didn't come from Innby. The
  examples keep that they did in `history.state`, with the `replaceState` that takes the
  token out of the address bar, so the button is still there after a reload.
- **Add nothing to the history**, or go back past it: `history.back()` goes back one
  step, and a link to a `#part` of the page is a step too.

A game that uses `../lib/client.js` gets both from `wayBack(button)`, called after
`guest()`.

### The API

Both calls take the token as `Authorization: Bearer {token}`, and `?lang=` for the names
of those who aren't on the guest list. Only the games' origins may call them.

**`GET {innby}/api/games/{id}/scores`**: the event's high score table.

**`POST {innby}/api/games/{id}/scores`** with `{"score": 1234}` (`Content-Type:
application/json`): keeps the score if it's the guest's best, and answers with the table.
A score is a whole number from 0: points, or milliseconds for a game of time. Send one a
round; a client may send 600 an hour.

```js
const answer = await fetch(`${innby}/api/games/quiz/scores?lang=${lang}`, {
  method: "POST",
  headers: { Authorization: `Bearer ${token}`, "Content-Type": "application/json" },
  body: JSON.stringify({ score }),
});
if (answer.ok) show(await answer.json());
```

Both answer:

```json
{
  "game": "reaction",
  "kind": "time",
  "scores": [
    { "name": "Ola N.", "score": 213, "shown": "0.21 s", "you": false, "host": false },
    { "name": "Hagen (Editor)", "score": 230, "shown": "0.23 s", "you": false, "host": true },
    { "name": "Kari Nordmann", "score": 248, "shown": "0.24 s", "you": true, "host": false }
  ],
  "yours": 248
}
```

| Field | |
|---|---|
| `scores` | The ten best, the best first; of two equal, the earlier |
| `name` | As on the guest list: full, or first name and initial, as each guest chose; *A guest*, in their language, for those not on it; a host by their name, or else their login name up to any `@`, and their role, as *Hagen (Editor)* |
| `shown` | The score as Innby's pages show it: points, or seconds to a hundredth |
| `you` | Whether it's the player's own |
| `host` | Whether a host set it |
| `yours` | The player's best, whether or not it's in the ten; `null` before their first |

| Status | |
|---|---|
| 401 | No token, or one that isn't valid for this game: malformed, forged, for a guest who got a new link or was deleted, or a host's that's more than 12 hours old or whose host stopped playing |
| 404 | No such game, or the guest's event doesn't offer it |
| 422 | A score that isn't a whole number from 0 to 10¹² |
| 429 | Too many scores from one address |

### Things to know

- **Scores can be made up** in a game in the browser. Anyone with a token can send any
  score, whatever the page does to hide how, so give a game where that matters
  [a server of its own](#a-game-with-a-server-of-its-own).
- **Names are personal data.** Show them, but don't keep or send them anywhere.
- **Load nothing from other sites**, so guests' browsers don't tell anyone else who's
  playing.

## A game with a server of its own

The browser can't be trusted with a score, since whoever holds the guest's token can
send any. So the game's server works the score out itself, and is the only one that may
send it.

**What it can't stop is a program that plays.** The server knows that a round was played,
by the rules and in real time, but not by whom. Someone who writes a program to play Snake
gets the score it earns, though that's some work. In Reaction it takes a few lines, since
there's nothing to it but answering: the server only refuses what's faster than anyone's
nerves. An admin can still [delete a score](#how-innby-keeps-scores) nobody believes.

### Replaying a round

A round of Snake, Tetris, Balloon or Spot the guest goes:

1. The page asks its server for a round, `POST api/rounds`, and gets an id and a random
   seed. The server notes when.
2. The page plays with the game's rules, `logic.js`, and that seed, a tick at a time,
   and notes each move the player makes, as `[tick, move]`.
3. At the end it sends the moves, `POST api/rounds/{id}` with `{moves, token, lang}`.
4. The server replays them from the seed with the same `logic.js`, which gives the score,
   and sends it to Innby with the guest's token and the game's key. It answers with
   Innby's table.

The rules are one file that both the browser and the server run, so they can't drift
apart. The server refuses a round that's unknown, finished already, more than two hours
old, not over when the moves run out, or that took less real time than its ticks need.
That last means a program could still play, but only as fast as a person.

### Playing it on the server

Some games can't be replayed: Reaction is over before there's anything to replay. So it's
played on the server, over a WebSocket, and a round goes:

1. The page opens `api/play`, and says who's playing: `{token, lang}`. That's in a message
   rather than the address, so the token doesn't reach any log.
2. The server plays the round with it. In Reaction it says `{"go": true}` when the box is
   to turn green, and times the click that comes back, less the time a message takes there
   and back.
3. The server sends the score to Innby with the guest's token and the game's key, and the
   page gets it with Innby's table: `{score, saved, scores, …}`, or `{error}` for a round
   that doesn't count.

A round belongs to its connection: when that ends, so does the round, without a score. A
guest plays one at a time. Whatever's in front of the games has to let WebSockets through
and keep them open for as long as a round, which most proxies do for as long as something
is said.

To write one, copy `games/reaction/`: its `server.js` has `play(connection)`, which plays
a round and returns the score, or nothing for one that doesn't count. `connect` in
`../lib/client.js` is the page's end of it.

### Playing each other

A game played on its server can have several guests in one round. Innby tells the server
[whose a token is](#innbys-internal-api) and at which event, and the rest is the game's to
do. None of the examples does it. [Arena](https://github.com/vehagn/innby-arena), a shooter
in a repository of its own, does. Some things to keep to:

- **Only guests of the same `event` meet.** A game's server has every event's guests at
  once, and those of one shouldn't learn of another.
- **Names are Innby's.** `name` is what the guest list shows, "a guest" for who isn't on it,
  and a host's as the table has it. Show that, and never a name the browser sends, which
  could be anyone's or anything. Don't keep it past the round or log it.
- **Tell them first.** Innby's privacy notice says that others see a guest's best score by
  their name, and that a game gets only a key to save it with. That others see who's playing
  is for the game's page to say, before anyone joins and in the guest's language, and only
  then may its server ask for the name.
- **They can't write to each other.** That's for the message board, where hosts can delete
  what's said.
- **The score table is for what compares.** A score against friends depends on the
  friends, who may also give it away, so don't send it.

### Writing one that's replayed

Copy `games/snake/` and change three files:

| File | |
|---|---|
| `logic.js` | The rules, with no side effects: `start(seed)` returns a state with `tick`, `score` and `over`; `step(state, moves)` moves it on one tick; `TICK_MS` is how long a tick is, and `MOVES` names the moves there are. Take every random number from `random(seed)` in `../lib/random.js`, so a replay comes out the same. |
| `page.js` | Draws the state, and wires the keys and buttons: `play`, `controls`, `scores`, `showScores` and `wayBack` from `../lib/client.js` do the rest. |
| `index.html` | The page, with buttons marked `data-move="{move}"` for touch screens, and the button [back to the event](#back-to-the-event). |

A game needn't be played with keys. In `games/spot/` a move is a click on one of a
crowd, named by its place, and the page turns a `pointerdown` on its canvas into one
itself, without `controls`. Its score is the time taken, in ticks, and the server checks
less of that than it may seem: a round can't be sent sooner than its ticks take, but it
can take longer, and ticks stop while the page is out of sight. So going away from a
crowd is a move too, `away`, which gives the round up: the page makes it on
`visibilitychange`, and the replay scores it as the browser did. That stops a search at
leisure in a screenshot, not a program: the seed gives the crowd, so one that reads it can
send a perfect game, as a program can play any of these.

Its music and sounds, in `sound.js`, are made in the browser with Web Audio rather than
played from files, so the game still loads nothing from anywhere; they follow the states
the page draws, start with the click on *Play*, as browsers require, and can be muted.

`games/serve.js` finds a game by its `logic.js`, or its `server.js`, and serves its API; add
tests beside those in `games/test/`, which `just test` runs with `node --test`. List the game in
`INNBY_GAMES` with `server:`, and give its server the key.

#### In Rust

[`games/balloon/`](../games/balloon/) has its rules in Rust, built to WebAssembly, which
the page and the server both run, so the rules are still one thing. Copy it and change:

| File | |
|---|---|
| `src/lib.rs` | The rules, in whole numbers, with every random number from the seed. Its own crate and workspace, with tests beside the rules. |
| `src/wasm.rs` | The rules as plain WebAssembly exports: `start(seed)`, `step(moves)`, `tick`, `score` and `over`, and whatever the page needs to draw. No bindings or generated code. |
| `logic.js` | Loads the `.wasm` and wraps it in `start` and `step`, as `../lib/replay.js` expects; a round gets an instance of its own. |
| `page.js`, `index.html` | As for a game in JavaScript. |

`just games` builds every `games/*/Cargo.toml` for `wasm32-unknown-unknown` and puts
`{id}.wasm` beside its page (it isn't committed); `just up` and `just test` run it first,
and `just test` and `just lint` cover the crates too. Any language that compiles to
WebAssembly can do the same.

### The game's key

`innby game-key {id}` prints it. It's derived from `INNBY_LINK_KEY` and the game's id,
so Innby keeps nothing new, and changing the link key changes every game's key. The
game's server needs it, and nothing else does. `games/serve.js` takes it as
`INNBY_GAME_KEY_{ID}` (`INNBY_GAME_KEY_SNAKE`).

`innby game-key --dir {folder} {id}` writes it to a file there instead, named by the game's
id, and without an id writes those of all the games with a server at `INNBY_GAMES_URL`.
`games/serve.js` reads them from the folder in `INNBY_GAME_KEYS_DIR`.

### Innby's internal API

`innby serve` listens for games' servers on a port of its own, `INNBY_INTERNAL_LISTEN`
(`0.0.0.0:8083`), which no route leads to, when a game in `INNBY_GAMES` has a server.

**`GET /internal/games/{id}/scores`** and **`POST`** with `{"score": 1234}` work as the
browser's calls do, with the same answers, but take:

| Header | |
|---|---|
| `Authorization: Bearer {key}` | The game's key, which says which game is speaking |
| `Innby-Token: {token}` | The guest's score token, from the page, which says for whom |

**`GET /internal/games/{id}/player`**, with the same headers, says who a token is for, as far
as a game where guests play each other needs to know:

```json
{ "player": "0198f3c2-…", "event": "0198f3b0-…" }
```

`player` is the same whichever of a player's tokens it is, and `event` the same for everyone
at the event, hosts who play too. Both are ids that mean nothing outside Innby. With
`?name=true` there's also a `name`, `"Kari N."`, as in the table, with `&lang=` for the
words around it: ask for it only when others are to see it, and the player [has been told
so](#playing-each-other). If the event doesn't offer the game, it's a 404.

A wrong or missing key is a 401, as is a token that isn't valid for the game. A browser
sending a score for such a game to the public API gets a 403.

### In Kubernetes

The examples come as an image, `ghcr.io/vehagn/innby-games`, which CI builds with each of
Innby's (`just games-image` writes it locally): `games/`, with the Rust games built, on
Google's distroless Node.js, as one layer more. The chart runs it with `games.enabled`,
on its own hostname (`games.url`), with each game's key from a Secret:

```sh
kubectl create secret generic innby-games-keys \
  --from-literal=INNBY_GAME_KEY_REACTION="$(innby game-key reaction)" \
  --from-literal=INNBY_GAME_KEY_SNAKE="$(innby game-key snake)" \
  --from-literal=INNBY_GAME_KEY_TETRIS="$(innby game-key tetris)" \
  --from-literal=INNBY_GAME_KEY_BALLOON="$(innby game-key balloon)" \
  --from-literal=INNBY_GAME_KEY_SPOT="$(innby game-key spot)"
```

```yaml
games:
  enabled: true
  url: https://games.example.com
  keys:
    existingSecret: innby-games-keys
```

The site's pods then open 8083 behind the `{release}-internal` Service, the chart's
network policies, plain or Cilium, let only the games' pods in, and the games reach
nothing else. The games reach Innby at `http://{release}-internal:8083`
(`INNBY_INTERNAL_URL`), and rounds live in their server's memory, so it runs one replica.

[Arena](https://github.com/vehagn/innby-arena), which isn't among the examples, has a chart
of its own, which comes with Innby's and is turned on with `arena.enabled`
([its README](../charts/innby/README.md#arena)).

For a games server of your own, run it in the release's namespace with labels of its
own, list its games in `extraConfig`, or in `games.list` with the examples, and set
`games.internal.enabled` with those labels in `games.internal.podLabels`.

## How Innby keeps scores

Only each guest's best score in each game is kept, in `game_score`, beside the games an
event offers in `event_game` (`migrations/`). A score names its guest's event and the
game together, so the database deletes it with its guest, when the event stops offering
the game, and with the event, 30 days after it starts. An admin can also delete any one
score, a guest's or a host's, with *Delete* beside it on the event's Games tab: one that
was made up, say. The player may still play, and their next score takes its place. A
guest's export includes their scores, and the privacy notice says what's kept and for how
long. The code is in `src/web/games.rs` (the guest's page and the API),
`src/admin/games.rs` (the Games tab), `src/db/games.rs` and `src/config/games.rs`.

## Hosts playing

Any host with a role on an event may play its games, from its Games tab: a viewer as
much as an admin, since playing changes nothing of the event's. They choose to first,
with *Play the games*, which makes them a row of `game_host`; from then on the tab links
each game with a score token of theirs, and *Stop playing* deletes the row and their
scores with it. Their best in each game is kept in `game_host_score`, with their role for
the event when they set it, ranked with the guests' and signed as the message board
signs a host's post: their name, or else their login name, and their role, as *Hagen
(Editor)*, with the name only up to any `@` for guests. Hosts see it whole in the admin UI.

A host's token is `{id}.{role}.{expires}.{tag}`: it names their row, never their login
name, and signs the game, their role and when it stops. Their role comes from the admin
UI's login, which the site can't ask, so the token lasts 12 hours, and the tab makes a new
one each time it's opened. Leaving the tab's link to play, rather than a button that
posts and redirects, keeps the admin UI's `form-action 'self'`.
