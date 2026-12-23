# Working on Innby

Everything you need runs in a dev container, so your machine only needs Docker (or
Podman) and [`just`](https://github.com/casey/just). [architecture.md](architecture.md)
explains how Innby works; read it first if you're new.

## Get going

On your machine:

```bash
just dev
```

That builds and starts the dev container, with Postgres 18 and
[Mailpit](https://mailpit.axllent.org/) beside it, and opens a shell in it. The first
time takes a while. It makes a `.env` from `.env.example` if there's none. In that
shell:

```bash
just up
```

That builds and runs your checkout:

| | |
|---|---|
| http://localhost:8080 | the public site |
| http://localhost:8081 | the admin UI; user `admin`, password `innby`, or `editor`, `organiser`, `viewer`, `nobody` (no role) or `helper` (a viewer of the Christmas party only), with the same password |
| http://localhost:8082 | the example minigames in `games/`, on an origin of their own, with the servers of Snake, Tetris, Balloon and Spot the guest |
| http://localhost:8025 | Mailpit, the inbox for every mail the site sends, and the links to set a password for users made in the admin UI |

Ctrl-C stops it. `just dev down`, on your machine, stops the dev container; its database
and build cache are kept for next time.

To try it, log in to the admin UI, create an event, make an invitation on its
*Invitation links* tab, and open the link it gives you. Or start with sample data:

```bash
just db seed
```

That loads [`seed/sample.sql`](../seed/sample.sql): a Christmas party in five weeks
with guests in every state (coming, not coming, no answer, with and without e-mail, in
several languages, listed every way) and three group links; a summer party just begun;
and a birthday party that's over. Dates are relative to today, so it never goes stale.
Loading it again replaces it, and leaves anything else you made alone. A guest's link
is on their page in the admin UI.

VS Code, RustRover and the `devcontainer` CLI open the same container
(`.devcontainer/`). The shell is zsh with completion for `just`, `cargo` and `kubectl`;
Vim and Neovim have rust-analyzer, and `just dev` mounts your own Vim and Neovim
settings read-only if you have them. It leaves your `~/.kube/config` out, since any
dependency's build script could read it in there: `INNBY_DEV_KUBE=1 just dev` mounts it
read-only for `just seal`, and the next `just dev` without that takes it away.

## Commands

`just` lists them all. The ones you'll use:

| Command | Does |
|---|---|
| `just up` | Builds and runs your checkout (above) |
| `just test` | Every test, against the dev database |
| `just lint` | rustfmt, clippy with warnings as errors, the `.sqlx/` query data, and cargo-deny (licences and advisories) |
| `just chart` | Lints and renders the Helm chart, and checks the manifests |
| `just db` | psql on the dev database |
| `just db prepare` | Regenerates `.sqlx/` after you change a query (commit it) |
| `just db reset` | Drops the dev database and rebuilds it from `migrations/` |
| `just db seed` | Loads the sample data in `seed/sample.sql`; `just db fresh` resets first |
| `just db new NAME` | Starts the next migration, `migrations/NNNN_NAME.sql` |
| `just innby …` | Runs an `innby` command, e.g. `just innby invite "Kari & Ola" 2` or `just innby hash-password` |
| `just bench` | Benchmarks a release build; see below |

`just test`, `just lint` and `just chart` are what CI runs; all three must pass. Every
Monday it also checks main's dependencies for new advisories.

**The benchmark.** `just bench` builds the static musl binary the images ship (for this
machine) and runs it, site and admin UI, against a database of its own, `innby_bench`:
the sample data plus [`bench/data.sql`](../bench/data.sql), a wedding of 1500 guests,
fifteen times what Innby is made for. [`oha`](https://github.com/hatoo/oha) sends each
page requests for 10 seconds (`BENCH_DURATION`): 32 at once on the site, where a link
shared in a big chat can send a crowd (`BENCH_CONCURRENCY`), and 4 on the admin UI, which
a few hosts use (`BENCH_ADMIN_CONCURRENCY`). It fails if a page answers anything but
what it should, or if a process ever holds more than its budget, the chart's memory
limit for it less 8 MiB: 56 MiB for `innby serve` (`BENCH_SERVE_BUDGET_MIB`) and 88 MiB
for `innby admin` (`BENCH_ADMIN_BUDGET_MIB`), whose peak includes a login's 19 MiB
password check. The table shows each process's peak after every page, so a jump points
at its page. Speed is reported, not checked, since it depends on the machine. The table is in
`target/bench/results.md`, with how far each language is translated in `languages.md`
beside it; `just bench path/to/innby` benchmarks another binary.

## Find your way in the code

[AGENTS.md](../AGENTS.md) has a one-line map of every module. It's written for coding
agents, but it's the quickest tour for people too. In short:

- `src/web/` is the public site and `src/admin/` the admin UI; each has a `router` that
  lists every page. `src/http/` is what both share.
- In the admin, each tab or page has a module named after it (`events/`, `guests.rs`,
  `invitations.rs`, `groups.rs`, `qr/`), `forms.rs` has what their forms share, and
  `cli.rs` has the host's commands, `innby invite` and `innby event`.
- `src/db/` has the queries, one module per table. `src/mailer/` and `src/janitor.rs`
  are the other two workloads.
- `templates/` has the pages, `locales/` the texts, `static/style.css` the one
  stylesheet, `migrations/` the schema.
- Every module starts with a `//!` comment saying what it holds, and a `mod.rs` lists
  its parts too: the top of a file is the way into it.

## How to…

- **Add a page:** a handler and an askama `Template` struct in the module for its area,
  a template in `templates/` (`templates/admin/` for the admin), its path in
  `src/paths.rs`, and a route in that site's `router`. An admin page goes in the router
  group of the role it needs, and its template hides what the host's role can't use. Name
  an admin path's parameter for what it is, `{event}`, `{guest}` or `{group}`, so a role
  for one event reaches the page (`admin::role::for_event`).
  Handlers are named for what they do, so the router reads as a list of them: `list`,
  `show`, `create`, `edit`, `revoke`, `delete`, `qr`, as in `guests::edit`. A page that
  shows a form again to fix answers 422 (`http::render_form`).
- **Add a text:** a field in `src/i18n/messages.rs`, the text in `locales/en.toml`, and
  its translations; see [translating.md](translating.md). Fill in placeholders with
  `i18n::fill` or `filled`.
- **Change the look:** change the tokens at the top of `static/style.css`: colours
  (each with its light and dark value side by side), type, spacing, corners, widths
  and motion. Nothing else in the stylesheet names a colour or a size of its own, but the
  looks an event can have, which set the tokens anew.
- **Add a look for events to pick:** see [styling.md](styling.md#adding-a-look-to-innby).
- **Style a page:** build it from the components in `static/style.css` (a `card`, a
  `notice`, `facts`, a table in a `table-wrap`, buttons with `secondary` or `danger`,
  a `hint` under a field) and plain elements, which are styled already. A new kind of
  thing gets one class and one rule there, with variants that set its custom
  properties. No inline styles: a test checks that every class a page uses has a rule,
  and that every rule is used.
- **Change the schema:** `just db new NAME` starts the next migration in `migrations/`;
  write the change there, with a comment saying why, and `just db reset`. Never edit a
  migration that's on main, `0001_schema.sql` included: a database that has run it
  keeps it as it was, and `innby migrate` refuses to go on once a file it ran differs.
  `just test` holds each to its checksum in `CHECKSUMS` in `src/db/mod.rs`, and says
  what to add for a new one. Run `just db prepare`, and commit `.sqlx/`. Update
  `seed/sample.sql` and `bench/data.sql` to match; `src/e2e/sample.rs` loads the
  sample, so the tests say when it's out of date.

  The site's pods run the migrations as they start, while the last release's pods
  still serve, so a migration has to suit both: add a column with a default or as
  nullable, and drop or rename one only in a later release, once nothing reads it.
  A release can then be taken back too: `innby migrate` leaves a database that's ahead of
  it as it is, and starts. A migration that takes away what an earlier release uses, as
  dropping, renaming or changing the type of a column does, is named for it, as
  `just db new breaking_drop_old_column`; a release that doesn't have that one yet refuses
  to start rather than fail page by page, and a test asks for the name.
  Each migration runs in a transaction, and fails whole; one that can't, such as
  `create index concurrently`, starts with the line `-- no-transaction`. A function a
  check calls, if it calls another of the schema's, has its body as an expression
  (`return …`) rather than a string, or a dump of the database won't restore. New
  personal data needs what the rules in AGENTS.md say, as ever.
- **Read or write a time:** times are jiff's, a `Timestamp` or, for an event's, a
  `ZonedDateTime` in its zone. The query macros read and write `timestamptz` as
  `jiff_sqlx::Timestamp` (`sqlx.toml` says so): a column that can't be null turns into a
  `Timestamp` by itself, one that can is read into a row struct and converted, as
  `db::event::Row` does, and a parameter is `at.to_sqlx()`.
- **Add a setting:** read it in `src/config/`, describe it in `.env.example`, and, if the
  cluster needs it, add it to the chart (`values.yaml`, `values.schema.json` and
  `templates/configmap.yaml`).
- **Change the event file format:** add `innby/v2` beside `v1` in
  `src/admin/events/file.rs`, write the new one, and keep reading both: hosts have files
  in `v1`, so it stays as it is. Even a new optional field needs a new version, since
  unknown fields are refused, so an older Innby would refuse a file that calls itself
  `v1` and has it.
- **Log an error:** as a `Cause` (`src/cause.rs`), which says what kind of failure it
  was and not what it was about: `tracing::error!(error = %Cause::from(&err), "…")`, or
  `server_error(err)` to answer 500 with it. An error's own words may quote what someone
  typed, so they don't go in a log; a new kind of error gets a `From` there.
- **Keep personal data:** keep it out of the logs, give it a retention rule in
  `src/db/retention.rs`, and update [ropa.md](ropa.md). If it's a guest's, update the
  privacy notices in `templates/privacy/` too, bumping `PRIVACY_VERSION` in
  `src/web/mod.rs`, so that guests who saw the last version are told on their page. The
  notices are to guests, so a host's data is in the ROPA alone.

## Tests

`just test` runs four kinds:

- **Unit tests**, in a `tests` module beside the code they test: at the bottom of the
  file, or in a sibling `tests.rs` when they're long (`rsvp.rs`'s are in
  `rsvp/tests.rs`).
- **Database tests**, marked `#[sqlx::test]`, each on a fresh, throwaway database.
- **End-to-end journeys** in `src/e2e/`, one file per area. A test `Browser` uses the
  real site and admin UI as a person would: it opens links, fills in fields by their
  labels, presses buttons by their text, keeps cookies, and has a client address of its
  own. Mail lands in an inbox the test reads, and single sign-on runs against a fake
  provider. `src/e2e/mod.rs` explains how to add a journey.
- **The example games' tests**, in `games/test/`, with Node.js's own runner
  (`node --test games/test/*.test.js`): their rules, and their servers' rounds; and those of the games
  in Rust, beside their rules. `just games` builds those to WebAssembly first.

Router-level helpers: `web::testing::Site` for the public site, `admin::testing::Admin`
for a logged-in host of any role, or by name with none (`as_user`), with `event()`,
`invite()` and `guests()` for the tests' event, and `crate::testing` for reading
responses.

## Releases, images and CI

- **CI** (`.github/workflows/ci.yaml`) runs `just test` and `just lint` against Postgres,
  and `just chart`, on every push and pull request. On a release it also runs `just
  bench` on the binaries the images hold, with the results in the run's summary and the
  release's notes. The tests and the benchmark run on amd64 and on arm64, at the same
  time and each on a runner of its own; the lints and the chart are the same on both, so
  they run once.
- **Images:** on every push, CI builds static binaries for amd64 and arm64 (`just
  build`, which is `cargo zigbuild`), at the same time and each on a runner of its own
  architecture, so both are run before they're published. `just pack` then puts each
  into an image holding nothing else: no shell, no CA bundle, no tzdata, all of which
  are compiled in. They're pushed to `ghcr.io/vehagn/innby` as one multi-arch image,
  tagged `sha-<commit>`, `latest` from `main`, and the version for a release. The
  packing lives in `scripts/image.sh`; `just image` does both halves on one machine.
- **The example games' image:** CI also builds `ghcr.io/vehagn/innby-games` with the
  same tags (`just games-image`): `games/` on Google's distroless Node.js, for the
  chart's `games`. `scripts/games-image.sh` adds that layer; the two builders share
  only OCI blob and index operations in `scripts/lib/oci.sh`.
- **Releasing:** `just release 0.3.0` bumps the version in `Cargo.toml`, the chart and
  what installs it, and makes a signed tag whose message is the release's notes: the changes since the
  last release, a line a commit, opened in your editor to tidy before it's signed. It
  then pushes. CI publishes the image as `:v0.3.0` and the chart as
  `oci://ghcr.io/vehagn/charts/innby` version `0.3.0`, benchmarks both binaries, and
  makes the [GitHub release](https://github.com/vehagn/innby/releases) from the tag's
  notes, how to get the version, both benchmarks' results, and how far each language is
  translated. The release comes last, so one that's there has its image and chart, and
  passed the benchmark on both architectures. A version with a suffix, such as
  `1.0.0-rc.1`, is marked a pre-release.
- **A local copy of the published image:** on your machine (not in the dev container),
  `just up` runs it with [`compose.yaml`](../compose.yaml), Postgres and Mailpit, on the
  same ports; `just up v0.3.0` runs a given release, and `just down` stops it. To run
  your own build that way, run `just image` in the dev container first, then
  `just up dev` on your machine.

## Conventions

- `cargo fmt`, and clippy with no warnings.
- No JavaScript: forms and links only, under a strict Content Security Policy.
- Docs, comments and texts are plain British English, and comments say why rather than
  what.
- One change per commit, with an imperative subject and a body that says why.
