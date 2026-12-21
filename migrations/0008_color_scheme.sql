-- Whether an event's pages are light or dark to a guest who hasn't picked either: as the
-- guest's device is ('auto'), light, or dark. Null for what suits the event's look, so
-- one made for the dark is dark without its host having to know.
create type color_scheme as enum ('auto', 'light', 'dark');
alter table event add color_scheme color_scheme;
