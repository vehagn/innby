-- The letters an event's title is drawn in as ASCII art, by their code, as `calligraphy`;
-- null for a title in plain text. It was a yes or no while there was one kind of them,
-- `scary`. No release has had it, so none is there to miss the column as it was. As with
-- the looks (0004), the app has the list, and the database checks the shape of a code.
alter table event
    alter column ascii_title drop default,
    alter column ascii_title drop not null,
    alter column ascii_title type text using case when ascii_title then 'scary' end;
alter table event
    add check (ascii_title ~ '^[a-z0-9]+(-[a-z0-9]+)*$' and length(ascii_title) <= 20);
