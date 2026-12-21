-- A dump of the database restores again. pg_dump empties the search path for the
-- restore, and these two, which 0001's checks call, found `lang_ok` through it, so the
-- first row with a text by language stopped the restore. Written as an expression rather
-- than a string, a body is tied to what it calls when it's made, and is dumped with the
-- names in full. A function that calls another of the schema's is to be written this way.
--
-- What they check is as before, so nothing stored needs checking again.

create or replace function langs_ok(codes text[]) returns boolean
language sql immutable
return (select coalesce(bool_and(lang_ok(code)), true) from unnest(codes) code);

create or replace function texts_ok(texts jsonb, longest int, lines boolean) returns boolean
language sql immutable
return jsonb_typeof(texts) = 'object' and (
    select coalesce(bool_and(
        lang_ok(key)
        and jsonb_typeof(value) = 'string'
        and length(value #>> '{}') <= longest
        and (value #>> '{}') !~ case
            when lines then '[\x01-\x08\x0b\x0c\x0e-\x1f\x7f]' else '[[:cntrl:]]' end
    ), true)
    from jsonb_each(case jsonb_typeof(texts) when 'object' then texts else '{}' end)
);
