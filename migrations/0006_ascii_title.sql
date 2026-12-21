-- Whether an event's title is drawn as ASCII art on its guests' pages (`style::ascii`).
-- With a default, so the release before this one keeps running beside it.
alter table event add ascii_title boolean not null default false;
