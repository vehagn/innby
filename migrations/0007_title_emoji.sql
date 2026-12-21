-- Whether the look's emoji stand beside an event's title on its guests' pages.

alter table event add title_emoji boolean not null default true;
