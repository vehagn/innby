-- Whether the pictures of the event's look, in ASCII art, are around its guests' pages. The
-- looks that had some always showed them, so an event has them unless its host says no.

alter table event add ascii_art boolean not null default true;
