-- How an event's pages look to its guests. Columns with defaults alone, so the release
-- before this one keeps running beside it: its queries name the columns they use.
alter table event
    -- One of the looks the stylesheet has, by its code, as `christmas`. The looks are
    -- whatever the stylesheet has, so the database checks the shape of a code rather than
    -- a list, as with languages; the app shows one it doesn't have as Innby's own.
    add look text not null default 'innby'
        check (look ~ '^[a-z0-9]+(-[a-z0-9]+)*$' and length(look) <= 20),
    -- The host's own CSS, on top of the look; empty for none. The app checks that it
    -- loads nothing (`style::css`), which takes more than a check here can do.
    add css text not null default ''
        check (length(css) <= 20000 and css !~ '[\x01-\x08\x0b-\x1f\x7f]');

-- Which CSS it is, for its address, so browsers can keep each for good; none without any.
-- It only tells one version from the next, so md5 will do.
alter table event
    add css_version text generated always as
        (case when css <> '' then left(md5(css), 12) end) stored;
