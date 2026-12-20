-- A host who logs in through single sign-on is now known by the provider's `sub`, which
-- the provider alone gives out, rather than by a name its users may be able to pick: a
-- role on an event's Access tab, and who made an event, then can't pass to someone who
-- takes that name. A `sub` means nothing to a reader, so where a host signs what others
-- see, their board posts and their high scores, the name they have at the provider is
-- kept beside it. None for a host who logs in with a password, whose user name is both.

alter table board_post
    add column host_label text check (login_name_ok(host_label)),
    add check (host_label is null or host_name is not null);

alter table game_host
    add column host_label text check (login_name_ok(host_label));
