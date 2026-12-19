-- What the queries that grow with the guests need, and more of what the app checks,
-- checked by the database too. 0001 stays as v0.12.1 shipped it, so its opening comment,
-- that the file changes in place, no longer holds.
--
-- The site's pods run this while v0.12.1's still serve, so everything here suits both:
-- what v0.12.1 writes passes every check, and scores it writes get their event from a
-- trigger.

-- Scores name their event, so the database ties each to its player's event and to a game
-- that event offers, and deletes it when the event stops offering the game. Until now the
-- app did that, in queries of its own.

alter table game_score add column event_id uuid;
update game_score s set event_id = r.event_id from rsvp r where r.id = s.rsvp_id;
-- Any left from a game the event has since stopped offering, which no page shows and the
-- app would have deleted.
delete from game_score s where not exists (
    select from event_game g where g.event_id = s.event_id and g.game = s.game
);
alter table game_score
    alter column event_id set not null,
    drop constraint game_score_rsvp_id_fkey,
    add foreign key (rsvp_id, event_id) references rsvp (id, event_id) on delete cascade,
    add foreign key (event_id, game) references event_game on delete cascade;
-- A game's high score table, and its scores to delete when the event stops offering it.
create index game_score_table on game_score (event_id, game, score);

-- For scores to name their host and its event together.
alter table game_host add unique (id, event_id);

alter table game_host_score add column event_id uuid;
update game_host_score s set event_id = h.event_id from game_host h where h.id = s.host_id;
delete from game_host_score s where not exists (
    select from event_game g where g.event_id = s.event_id and g.game = s.game
);
alter table game_host_score
    alter column event_id set not null,
    drop constraint game_host_score_host_id_fkey,
    add foreign key (host_id, event_id) references game_host (id, event_id) on delete cascade,
    add foreign key (event_id, game) references event_game on delete cascade;
create index game_host_score_table on game_host_score (event_id, game, score);

-- v0.12.1 doesn't name the event when it keeps a score, so the database fills it in. No
-- later release needs this: a migration after the next release can drop both.
create function game_score_event() returns trigger
language plpgsql as $$
begin
    select event_id into new.event_id from rsvp where id = new.rsvp_id;
    return new;
end
$$;
create trigger game_score_event before insert on game_score
    for each row when (new.event_id is null) execute function game_score_event();

create function game_host_score_event() returns trigger
language plpgsql as $$
begin
    select event_id into new.event_id from game_host where id = new.host_id;
    return new;
end
$$;
create trigger game_host_score_event before insert on game_host_score
    for each row when (new.event_id is null) execute function game_host_score_event();

-- Addresses never confirmed, which the janitor forgets once their time is up: few at any
-- time, so it needn't read every guest of every event to find them.
create index rsvp_unconfirmed on rsvp (email_consent_at) where email_status = 'unconfirmed';

-- A guest's or a host's mail by kind, so the same mail isn't queued twice.
drop index outbox_rsvp;
create index outbox_rsvp on outbox (rsvp_id, kind) where rsvp_id is not null;
drop index outbox_admin_user;
create index outbox_admin_user on outbox (admin_user, kind) where admin_user is not null;

-- No index on event's `starts_at`, by which events are listed and the janitor deletes
-- them: a site has a handful of events, which a scan reads faster than an index.

-- The name a host logs in with, in the config, at the identity provider or made in the
-- admin UI, as 0001 checks it where it stands: for the columns that come after.
create function login_name_ok(name text) returns boolean
language sql immutable as $$
    select length(name) between 1 and 254 and name !~ '[[:cntrl:]]'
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

alter table event
    -- An IANA name, which the app checks it knows; the database checks its shape.
    add check (time_zone ~ '^[A-Za-z0-9_+-]+(/[A-Za-z0-9_+-]+)*$' and length(time_zone) <= 64),
    add check (qr_emoji !~ '[[:cntrl:]]');

alter table invite_group add check (link_nonce >= 0);

alter table rsvp
    add check (link_nonce >= 0),
    drop constraint rsvp_email_check,
    add constraint rsvp_email_check check (email_ok(email)),
    -- The date the notice was written, as web::PRIVACY_VERSION.
    add check (privacy_version ~ '^[0-9]{4}-[0-9]{2}-[0-9]{2}$'),
    -- When they last said whether they're coming; none while they haven't.
    add check (response = 'pending' or responded_at is not null),
    add check (sign_up_token is null or group_id is not null);

alter table admin_user
    drop constraint admin_user_email_check,
    add constraint admin_user_email_check check (email_ok(email)),
    add check (version >= 0);

alter table outbox add check (attempts >= 0);

-- HMAC-SHA-512.
alter table admin_refresh_token add check (octet_length(digest) = 64);
