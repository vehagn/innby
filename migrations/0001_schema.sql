-- Innby's schema as it was first released, the baseline every later migration builds on.
-- Events hold everything else: their guests' answers, the group links guests sign up
-- through, the mail queued for those guests, who besides the hosts may see the event,
-- the games it offers with their scores, and its message board; deleting an event
-- deletes all of it. The admin's login tables stand apart; of them, only the password
-- users an admin makes hold personal data.
--
-- Released, so never edited: a database that has run it keeps it as it was, and
-- `innby migrate` refuses to go on if the file no longer matches. Change the schema
-- with a new migration beside it (`just db new NAME`); see docs/development.md.

-- A language, by the code its file in locales/ has, as `en-us`. The languages are
-- whatever files there are, so the database checks the shape of a code rather than a
-- list; the app reads a code it no longer has as its base language.
create function lang_ok(code text) returns boolean
language sql immutable as $$
    select code ~ '^[a-z0-9]+(-[a-z0-9]+)*$' and length(code) <= 20
$$;
-- Whether these are all language codes: a set of languages, as the site and each event
-- keep the ones they offer.
create function langs_ok(codes text[]) returns boolean
language sql immutable as $$
    select coalesce(bool_and(lang_ok(code)), true) from unnest(codes) code
$$;
-- Whether a map of texts by language code holds only language codes, each a text
-- of at most `longest` characters with no control characters, but for line breaks and
-- tabs when `lines` allows them. The app checks the same; this keeps a stray query or
-- a crafted import from storing what the pages can't show.
create function texts_ok(texts jsonb, longest int, lines boolean) returns boolean
language sql immutable as $$
    select jsonb_typeof(texts) = 'object' and coalesce(bool_and(
        lang_ok(key)
        and jsonb_typeof(value) = 'string'
        and length(value #>> '{}') <= longest
        and (value #>> '{}') !~ case
            when lines then '[\x01-\x08\x0b\x0c\x0e-\x1f\x7f]' else '[[:cntrl:]]' end
    ), true)
    from jsonb_each(case jsonb_typeof(texts) when 'object' then texts else '{}' end)
$$;
-- Whether a guest's answers to an event's open questions are at most five, each at most
-- 500 characters with no control characters but for line breaks and tabs.
create function answers_ok(answers text[]) returns boolean
language sql immutable as $$
    select cardinality(answers) <= 5 and coalesce(bool_and(
        answer is not null
        and length(answer) <= 500
        and answer !~ '[\x01-\x08\x0b\x0c\x0e-\x1f\x7f]'
    ), true)
    from unnest(answers) answer
$$;
-- Whether a name a person gives, or a host gives a guest or a group, is one line of
-- 1 to `longest` characters.
create function name_ok(name text, longest int) returns boolean
language sql immutable as $$
    select length(name) between 1 and longest and name !~ '[[:cntrl:]]'
$$;
-- Whether an e-mail address is as the app keeps one (db::rsvp::normalize_email):
-- trimmed and lower-case, with a local part and a domain with a dot in it. Looser than
-- the app, never stricter, so whatever the app takes is stored.
create function email_ok(email text) returns boolean
language sql immutable as $$
    select email = lower(email) and length(email) <= 254
        and email ~ '^[^@[:space:][:cntrl:]]{1,64}@[^@[:space:][:cntrl:]]+$'
        and split_part(email, '@', 2) ~ '^[^.-].*\..*[^.-]$'
$$;
-- The name a host logs in with, in the config, at the identity provider or made in the
-- admin UI: the database ties it to no row, since a name from the config or the
-- provider has none.
create function login_name_ok(name text) returns boolean
language sql immutable as $$
    select name_ok(name, 254)
$$;
-- A host's role, for every event or for one: what admin::role::Role names.
create function role_ok(role text) returns boolean
language sql immutable as $$
    select role in ('admin', 'creator', 'editor', 'organiser', 'viewer')
$$;
-- A minigame, by its id in INNBY_GAMES.
create function game_ok(game text) returns boolean
language sql immutable as $$
    select game ~ '^[a-z0-9-]{1,40}$'
$$;
-- The random token a form carries, so that the same form sent twice makes one thing.
create function form_token_ok(token text) returns boolean
language sql immutable as $$
    select token ~ '^[A-Za-z0-9_-]{16,64}$'
$$;

create type qr_shape as enum ('square', 'rounded', 'dots');
create type qr_icon as enum ('none', 'heart', 'star', 'emoji');
-- An event's message board: off, none at all, its posts kept; hidden, for hosts alone;
-- hosts, where hosts post and guests read and vote; open, where guests post too.
create type board_state as enum ('off', 'hidden', 'hosts', 'open');

-- One party, as the host describes it, with the style its QR codes are drawn in.
create table event (
    id                  uuid primary key default uuidv7(),
    -- The language the host writes the event in: it has a title in it, and the other
    -- languages fall back to it.
    lang                text not null check (lang_ok(lang)),
    -- The name the host who made it logs in with, so a creator may delete it and give
    -- roles for it; null for one made from the command line, or by a user since deleted.
    created_by          text check (login_name_ok(created_by)),
    -- The languages its pages are offered in, of those the site offers: empty for all
    -- of them. Its own language always is.
    langs               text[] not null default '{}' check (langs_ok(langs)),
    -- Each by language code, as `{"nb": "Julebord", "en": "Christmas party"}`, so a new
    -- language needs no new column.
    title               jsonb not null
        check (coalesce(title ->> lang, '') <> '' and texts_ok(title, 200, false)),
    description         jsonb not null default '{}' check (texts_ok(description, 5000, true)),
    location            text not null default ''
        check (length(location) <= 200 and location !~ '[[:cntrl:]]'),
    starts_at           timestamptz not null,
    -- Null for an event with no set end.
    ends_at             timestamptz check (ends_at > starts_at),
    -- When its start, end or place last changed, once it was made. Guests who answered
    -- before are told, on their page and by mail.
    changed_at          timestamptz,
    -- The host's own question to guests, by language like the title, and its choices,
    -- a line each; none when it's empty in the event's language.
    question            jsonb not null default '{}' check (texts_ok(question, 200, false)),
    choices             jsonb not null default '{}' check (texts_ok(choices, 2000, true)),
    -- Up to five questions guests answer in their own words, a line each, by language
    -- like the title; none when it's empty in the event's language.
    open_questions      jsonb not null default '{}'
        check (texts_ok(open_questions, 1004, true)),
    -- Dates show in the event's time zone, wherever the guest is. An IANA name, which
    -- the app checks it knows; the database checks its shape.
    time_zone           text not null default 'Europe/Oslo'
        check (time_zone ~ '^[A-Za-z0-9_+-]+(/[A-Za-z0-9_+-]+)*$' and length(time_zone) <= 64),
    -- Guests can answer until then; null means until the event starts.
    rsvp_deadline       timestamptz,
    qr_shape            qr_shape not null default 'rounded',
    -- The dark modules' colour, as #rrggbb. The light ones are always white.
    qr_color            text not null default '#00695c' check (qr_color ~ '^#[0-9a-f]{6}$'),
    qr_icon             qr_icon not null default 'none',
    -- The emoji in the middle, when qr_icon is 'emoji'.
    qr_emoji            text not null default ''
        check (length(qr_emoji) <= 8 and qr_emoji !~ '[[:cntrl:]]'),
    board               board_state not null default 'off'
);

-- No index on `starts_at`, by which events are listed and the janitor deletes them: a
-- site has a handful of events, which a scan reads faster than an index.

-- Sign-up links the host makes, one per group of people, e.g. "Climbing club". Anyone
-- with a group's link can sign up with a name and gets their own RSVP link back.
create table invite_group (
    id             uuid primary key default uuidv7(),
    event_id       uuid not null references event on delete cascade,
    name           text not null check (name_ok(name, 100)),
    -- How many people each sign-up may cover.
    max_party_size int not null default 2 check (max_party_size between 1 and 20),
    -- Bumped to revoke the group's link; part of the HMAC input.
    link_nonce     int not null default 0 check (link_nonce >= 0),
    created_at     timestamptz not null default now(),
    -- For sign-ups to name their group and its event together.
    unique (id, event_id)
);

-- An event's groups, in the order they were made (the ids are UUIDv7).
create index invite_group_event on invite_group (event_id, id);

create type rsvp_response as enum ('pending', 'attending', 'declined');
create type email_status as enum ('none', 'unconfirmed', 'confirmed');
-- How the guest's name shows in the guest list that every link shows. Null until the
-- guest chooses: their first name and an initial before they answer, and their full name
-- once they're coming. Declined guests are never listed.
create type name_display as enum ('full', 'partial', 'hidden');

-- One row per invitation or group sign-up: a single guest or a household.
create table rsvp (
    id               uuid primary key default uuidv7(),
    event_id         uuid not null references event on delete cascade,
    -- The group link a sign-up came through, which must be the same event's; none for an
    -- invitation. A group with sign-ups can't be deleted.
    group_id         uuid,
    -- Label for invitations, self-given name for sign-ups.
    name             text not null check (name_ok(name, 100)),
    response         rsvp_response not null default 'pending',
    party_size       int not null default 1,
    max_party_size   int not null default 1 check (max_party_size between 1 and 20),
    name_display     name_display,
    -- Bumped to revoke the guest's link; part of the HMAC input.
    link_nonce       int not null default 0 check (link_nonce >= 0),
    -- The guest's language, for their mail.
    lang             text not null check (lang_ok(lang)),
    -- Optional, normalised (trimmed, lower-case), only kept with consent.
    email            text check (email_ok(email)),
    email_status     email_status not null default 'none',
    email_consent_at timestamptz,
    -- Version of the privacy notice the guest saw when they last acted: the date it was
    -- written, as web::PRIVACY_VERSION.
    privacy_version  text check (privacy_version ~ '^[0-9]{4}-[0-9]{2}-[0-9]{2}$'),
    -- When they last said whether they're coming; none while they haven't.
    responded_at     timestamptz,
    created_at       timestamptz not null default now(),
    -- Their pick among the event's choices, by its place in the list; cleared when the
    -- host changes the list.
    choice           smallint check (choice between 0 and 19),
    -- Their answers to the event's open questions, in the questions' order, empty for
    -- one they left blank; none at all if they answered none.
    answers          text[] not null default '{}' check (answers_ok(answers)),
    -- For a sign-up: the random token of the form it was sent from, so that the same
    -- form sent again, as when the answer to the first was lost on the way, leads to
    -- this sign-up rather than making another.
    sign_up_token    text check (form_token_ok(sign_up_token)),
    foreign key (group_id, event_id) references invite_group (id, event_id),
    -- For posts on the board and scores in games to name their guest and its event
    -- together.
    unique (id, event_id),
    check (party_size between 1 and max_party_size),
    check (response = 'pending' or responded_at is not null),
    check (sign_up_token is null or group_id is not null),
    check ((email is null) = (email_status = 'none')),
    check ((email_consent_at is null) = (email is null))
);

-- An event's guests, in the order they came (the ids are UUIDv7).
create index rsvp_event on rsvp (event_id, id);
-- A group's sign-ups, so a group with some isn't deleted, and one sent twice is found.
create index rsvp_group on rsvp (group_id) where group_id is not null;
create unique index rsvp_sign_up_token on rsvp (group_id, sign_up_token)
    where sign_up_token is not null;
-- An address is unique within an event once it's confirmed, not before. Until then
-- several RSVPs may hold it, so adding an address never shows whether another guest
-- already has it. One guest can be invited to several events. Address first, so the
-- index also finds every event an address is confirmed for, as /lost asks.
create unique index rsvp_confirmed_email_uq on rsvp (email, event_id)
    where email_status = 'confirmed';
-- Addresses never confirmed, which the janitor forgets once their time is up: few at
-- any time, so it needn't read every guest of every event to find them.
create index rsvp_unconfirmed on rsvp (email_consent_at) where email_status = 'unconfirmed';

-- Hosts who log in with a password, made by an admin on the admin UI's Users tab, beside
-- those in the config (INNBY_ADMIN_USER, INNBY_ADMIN_USERS), whose names they can't take.
-- Unlike the other login tables, this holds personal data, a host's user name and, if
-- they have one, their e-mail address, kept until an admin deletes them.
create table admin_user (
    -- Distinguishes this account from any later one with the same login name.
    id            uuid not null unique default uuidv7(),
    -- With a letter or digit, so its page's address is never `/users/..`. A name never
    -- changes, so mail to the user names them by it.
    name          text primary key
        check (name ~ '^[A-Za-z0-9._@-]{1,100}$' and name ~ '[A-Za-z0-9]'),
    -- Their role for every event; null for none, so they see only the events that give
    -- them one.
    role          text check (role_ok(role)),
    -- argon2, as `innby hash-password` makes it; none until they set one from the link an
    -- admin had mailed them.
    password_hash text check (password_hash like '$argon2%'),
    -- Optional, normalised (trimmed, lower-case): for a link to set a new password, which
    -- they or an admin may ask for.
    email         text unique check (email_ok(email)),
    -- Bumped by a new password. Sessions carry it, so a new password logs the user out
    -- everywhere.
    version       int not null default 0 check (version >= 0),
    created_at    timestamptz not null default now()
);

create type outbox_kind as enum (
    'confirm_email', 'email_in_use', 'rsvp_link', 'reminder', 'event_changed',
    'password_reset', 'password_set'
);

-- Mail jobs for `innby mailer`, written in the same transaction as the change that
-- causes them: to a guest, in their language, or to a host made in the admin UI, about
-- their password, in the language of the page that asked for it. Mail goes with whoever
-- it's to.
create table outbox (
    id          bigint generated always as identity primary key,
    rsvp_id     uuid references rsvp on delete cascade,
    admin_user  text references admin_user (name) on delete cascade,
    lang        text check (lang_ok(lang)),
    kind        outbox_kind not null,
    created_at  timestamptz not null default now(),
    attempts    int not null default 0 check (attempts >= 0),
    next_try_at timestamptz not null default now(),
    sent_at     timestamptz,
    -- Why the last try failed, in the code's words (cause::Cause), never the server's.
    last_error  text,
    check (num_nonnulls(rsvp_id, admin_user) = 1),
    check ((admin_user is null) = (lang is null)),
    check ((admin_user is null) = (kind not in ('password_reset', 'password_set')))
);

-- Mail still to send, for the mailer.
create index outbox_due on outbox (next_try_at) where sent_at is null;
-- A guest's or a host's mail by kind, so the same mail isn't queued twice.
create index outbox_rsvp on outbox (rsvp_id, kind) where rsvp_id is not null;
create index outbox_admin_user on outbox (admin_user, kind) where admin_user is not null;

-- A role for one event: an admin's role is for every event, so it's not among them.
create type event_role as enum ('viewer', 'organiser', 'editor');

-- Hosts who may see or run one event, by the name they log in with, which an admin gives
-- them on the event's Access tab. Someone with a role of their own (in the config, or at
-- the identity provider) has it for every event; this gives others one event, or more
-- than their own role allows for it. Deleted with the event.
create table event_access (
    event_id  uuid not null references event on delete cascade,
    user_name text not null check (login_name_ok(user_name)),
    role      event_role not null,
    primary key (event_id, user_name)
);

-- The events a host has access to, for their list of events.
create index event_access_user on event_access (user_name);

-- What an admin has picked on the admin UI's Languages tab: the languages the site
-- offers guests, of those it has files for, and the one a guest gets whose browser asks
-- for none of them. One row at most; without it, the site offers every language it has,
-- and English by default. No personal data.
create table site_languages (
    only_row     boolean primary key default true check (only_row),
    offered      text[] not null check (cardinality(offered) > 0 and langs_ok(offered)),
    default_lang text not null check (default_lang = any (offered))
);

-- Admin forms that made something, by the random token each form carries, for a day:
-- the same form sent again, as when the answer to the first was lost on the way, goes
-- where the first went rather than making it all again. No personal data.
create table admin_form_sent (
    token   text primary key check (form_token_ok(token)),
    -- The admin page the form led to.
    page    text not null check (length(page) <= 200),
    sent_at timestamptz not null default now()
);

-- The host's logins, kept as LLDAP keeps them. A login gets a JWT that lasts a day and a
-- refresh token that gets new JWTs for a month.

-- Refresh tokens, by their keyed hash (HMAC-SHA-512).
create table admin_refresh_token (
    digest     bytea primary key check (octet_length(digest) = 64),
    expires_at timestamptz not null
);

-- JWTs logged out before they expired.
create table admin_revoked_jwt (
    jti        uuid primary key,
    expires_at timestamptz not null
);

-- The minigames an event offers, by their id in INNBY_GAMES. The games themselves are
-- served elsewhere; see docs/games.md.
create table event_game (
    event_id uuid not null references event on delete cascade,
    game     text not null check (game_ok(game)),
    primary key (event_id, game)
);

-- Each guest's best score in each game, and only that: points, or milliseconds taken.
-- Deleted with the guest, and when the event stops offering the game: the score names
-- the guest's event and the game together, so the database holds to both.
create table game_score (
    rsvp_id   uuid not null,
    event_id  uuid not null,
    game      text not null,
    score     bigint not null check (score between 0 and 1000000000000),
    scored_at timestamptz not null default now(),
    primary key (rsvp_id, game),
    foreign key (rsvp_id, event_id) references rsvp (id, event_id) on delete cascade,
    foreign key (event_id, game) references event_game on delete cascade
);

-- A game's high score table, and its scores to delete when the event stops offering it.
create index game_score_table on game_score (event_id, game, score);

-- Hosts who play an event's games from the admin UI, by the name they log in with. A
-- host's score token names this row, so deleting it, when they stop playing, stops
-- their tokens and takes their scores. Deleted with the event.
create table game_host (
    id        uuid primary key default uuidv7(),
    event_id  uuid not null references event on delete cascade,
    host_name text not null check (login_name_ok(host_name)),
    unique (event_id, host_name),
    -- For scores to name their host and its event together.
    unique (id, event_id)
);

-- Each playing host's best score in each game, as `game_score` is a guest's, with their
-- role for the event when they set it, which the score is signed with. Deleted with
-- the host's row, and when the event stops offering the game.
create table game_host_score (
    host_id   uuid not null,
    event_id  uuid not null,
    game      text not null,
    host_role text not null check (role_ok(host_role)),
    score     bigint not null check (score between 0 and 1000000000000),
    scored_at timestamptz not null default now(),
    primary key (host_id, game),
    foreign key (host_id, event_id) references game_host (id, event_id) on delete cascade,
    foreign key (event_id, game) references event_game on delete cascade
);

create index game_host_score_table on game_host_score (event_id, game, score);

-- Posts on an event's message board (`event.board`), each a thread's first or a reply to
-- another of the same event's. A guest's or a host's: a guest by their RSVP, shown as on
-- the guest list; a host by the name they log in with and the role they had for the
-- event when they wrote it, which the post is signed with.
create table board_post (
    id         uuid primary key default uuidv7(),
    event_id   uuid not null references event on delete cascade,
    -- The post it answers, and the first of its thread; none for a thread's first.
    parent_id  uuid,
    thread_id  uuid,
    rsvp_id    uuid,
    host_name  text check (login_name_ok(host_name)),
    host_role  text check (role_ok(host_role)),
    -- Lines and tabs allowed. None for a post deleted, or whose guest was, which stays,
    -- empty, while there are replies to it.
    body       text check (length(body) between 1 and 2000
                           and body !~ '[\x01-\x08\x0b\x0c\x0d\x0e-\x1f\x7f]'),
    created_at timestamptz not null default now(),
    unique (id, event_id),
    foreign key (parent_id, event_id) references board_post (id, event_id) on delete cascade,
    foreign key (thread_id, event_id) references board_post (id, event_id) on delete cascade,
    check ((parent_id is null) = (thread_id is null)),
    foreign key (rsvp_id, event_id) references rsvp (id, event_id) on delete set null (rsvp_id),
    check (rsvp_id is null or host_name is null),
    check ((host_name is null) = (host_role is null)),
    check ((body is null) = (rsvp_id is null and host_name is null))
);

-- An event's posts, in the order they were written (the ids are UUIDv7).
create index board_post_event on board_post (event_id, id);
create index board_post_parent on board_post (parent_id) where parent_id is not null;
create index board_post_thread on board_post (thread_id) where thread_id is not null;
create index board_post_rsvp on board_post (rsvp_id) where rsvp_id is not null;

-- A post whose guest is deleted loses its text with them.
create function board_post_forget() returns trigger
language plpgsql as $$
begin
    if new.rsvp_id is null and old.rsvp_id is not null then
        new.body := null;
    end if;
    return new;
end
$$;

create trigger board_post_forget before update of rsvp_id on board_post
    for each row execute function board_post_forget();

-- Guests' votes on posts, up or down, one each a post. Never shown, only their sum.
-- Deleted with the guest, and with the post.
create table board_vote (
    post_id uuid not null references board_post on delete cascade,
    rsvp_id uuid not null references rsvp on delete cascade,
    vote    smallint not null check (vote in (-1, 1)),
    primary key (post_id, rsvp_id)
);

create index board_vote_rsvp on board_vote (rsvp_id);

-- Hosts' votes on posts, as guests', one each a post by the name they log in with.
-- Deleted with the post, and so with the event.
create table board_host_vote (
    post_id   uuid not null references board_post on delete cascade,
    host_name text not null check (login_name_ok(host_name)),
    vote      smallint not null check (vote in (-1, 1)),
    primary key (post_id, host_name)
);
