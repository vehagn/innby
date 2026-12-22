-- A note the hosts keep on a guest, invited or signed up through a group link alike: who
-- to seat them with, or that they'll be late. Only hosts read it, never the guest it's
-- about. It's in the guest's row so that it goes with them, however they go. The last
-- release's pods, which don't know it, leave it as it is.
alter table rsvp add column host_note text
    check (length(host_note) between 1 and 500
           and host_note !~ '[\x01-\x08\x0b\x0c\x0d\x0e-\x1f\x7f]');
