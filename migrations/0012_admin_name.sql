-- The first and last name of a host who logs in with a password, which an admin gives on
-- the Users tab: what others see of them, beside the user name they log in with. Never
-- who they are: roles, sessions and links go by `name` and `id`. None for one who has
-- only a user name, as all had until now. The last release's pods don't read it.
--
-- What a host has signed keeps their name beside who they are (`host_label`), as a
-- single sign-on host's already does.
alter table admin_user add column full_name text
    check (length(full_name) between 1 and 100 and full_name !~ '[[:cntrl:]]');
