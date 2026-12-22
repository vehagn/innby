//! Postgres: the pool, the migrations in `migrations/`, and the queries, one module per
//! table. A migration is never changed once it's on main, where a database may have run
//! it; the test below holds each to the checksum it had then. Queries are `sqlx::query!`
//! macros, checked against the schema at compile time with the offline data in `.sqlx/`
//! (`just db prepare` after changing one).
//!
//! - `event`: events, and deleting each one with everything in it.
//! - `rsvp`: guests' answers. `group`: group sign-up links. `outbox`: mail jobs.
//! - `qr`: the QR code style. `style`: how the event's pages look. `access`: who may see or run one event.
//! - `games`: the minigames an event offers, and the guests' best scores.
//! - `board`: an event's message board, its posts and the guests' votes.
//! - `admin_login`: refresh tokens and revoked JWTs. `admin_user`: hosts who log in with
//!   a password, made in the admin UI.
//! - `admin_form`: admin forms that made something, so one sent twice makes it once.
//! - `languages`: the languages the site offers guests, as an admin picks them.
//! - `retention`: deleting what's no longer needed.

pub mod access;
pub mod admin_form;
pub mod admin_login;
pub mod admin_user;
pub mod board;
pub mod event;
pub mod games;
pub mod group;
pub mod languages;
pub mod outbox;
pub mod qr;
pub mod retention;
pub mod rsvp;
pub mod style;

use std::time::Duration;

use anyhow::{Context, Result};
use sqlx::{PgPool, postgres::PgPoolOptions};

use crate::config::database_url;

/// The migrations in `migrations/`, compiled into the binary. sqlx records each one a
/// database runs with its checksum, and refuses to go on if a file no longer matches.
static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!();

fn pool_options() -> PgPoolOptions {
    PgPoolOptions::new()
        .max_connections(5)
        .acquire_timeout(Duration::from_secs(3))
}

/// A pool for `DATABASE_URL` that connects on first use, so the servers start (and
/// report not ready) while the database is unavailable.
pub fn pool() -> Result<PgPool> {
    pool_options()
        .connect_lazy(&database_url()?)
        .context("parsing DATABASE_URL")
}

/// A pool with an established connection, for commands that need the database right away.
pub async fn connect() -> Result<PgPool> {
    pool_options()
        .connect(&database_url()?)
        .await
        .context("connecting to the database")
}

pub async fn migrate(pool: &PgPool) -> Result<()> {
    MIGRATOR.run(pool).await.context("running migrations")?;
    tracing::info!("database migrated");
    Ok(())
}

pub async fn ping(pool: &PgPool) -> sqlx::Result<()> {
    sqlx::query("select 1").execute(pool).await.map(drop)
}

#[cfg(test)]
mod tests {
    use sqlx::PgPool;

    use super::MIGRATOR;

    /// Every migration, by version, with the SHA-384 sqlx checks it by. A migration on
    /// main may have run on a database already, which would then refuse to migrate if
    /// it changed, and a database made new would differ from one that ran it before.
    /// So a checksum here is added with its migration, and never changed after.
    const CHECKSUMS: &[(i64, &str)] = &[
        (
            1,
            "9f0d5893d599e37e5870cd0e95acae61230070a535bab8d4790f3519fefbde9e8f7492344894f8d14e432b7552491be0",
        ),
        (
            2,
            "a9e7a51fe9d01612292f65007969b35055125cb460583cbe47ff100ac0c3263d8efc4d539fa0968d5f09d5d83d2273a6",
        ),
        (
            3,
            "9a91d2b25ecacb0835b719cb901d0f01b2df8763e19c7d4cf4a35b59c6b0e43a7d3925b6763a1b8c739fcc542d4e8662",
        ),
        (
            4,
            "885d4546ed25c8aa8c496dc74ff906c800c95efa4e0dae7cccb560fd401b5a023c6c0382953b8001e046f3b829e4d203",
        ),
        (
            5,
            "9fc853eead8addeaf58e839c8a1b7528a7abffc6eed651a1f1017f8ede743f1f3fbd42c52f60cff3757d9041eb6e65a8",
        ),
        (
            6,
            "10b21980fd3d8eaa39d07f1e34e55b006de28592ced838dafd474f243c488e56eaa2069494d4eedf868ffa0efabd3bd7",
        ),
        (
            7,
            "664ba4443e592b621c3d0746acf846bd4895ef9c9e83618b81253540c6f70703068b18caf12b6c8d7373c9e114f9ef0f",
        ),
        (
            8,
            "8aaf3b543c5e77be927af42fa3e6102ba645d6991842ec6e938555cf8ca0f2229c07de5bc36654ecdc7107af2fa7a2b1",
        ),
        (
            9,
            "ecb651b7e9c4ab23ec04b99800ae266e4d0895af648deeb161a478d15438196c851dd4cbe6a445a68f4db967e406da4e",
        ),
        (
            10,
            "136251db7248efa852a6ad12e80579a32a8caa4b62354a55f4383852df5f38b7ffcbdca3ca7ae6acc81b49d100247275",
        ),
        (
            11,
            "4e6dfb05ee3f521faebf57e172e3c32cf9821347fbb79362936f0fb4667ce25175f84e2af941c3c3fc7b596cc10b3350",
        ),
        (
            12,
            "49e0b7709783bf7a707148b6166231ba7fd57b12bffeafe07b389e32b25993c661235fa02a32cbbc2b57995c84338a1f",
        ),
    ];

    #[test]
    fn migrations_are_numbered_in_order_and_never_change() {
        let migrations: Vec<_> = MIGRATOR.iter().collect();
        for (place, migration) in migrations.iter().enumerate() {
            let version = i64::try_from(place).unwrap() + 1;
            // Numbered 0001, 0002 and on, so none can be made to run before another
            // that's already run (`just db new`).
            assert_eq!(migration.version, version, "{}", migration.description);
            let checksum: String = migration
                .checksum
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect();
            match CHECKSUMS.get(place) {
                Some(&(_, kept)) => assert_eq!(
                    checksum, kept,
                    "migration {version} changed; add a new one instead"
                ),
                None => panic!(
                    "add migration {version} to CHECKSUMS in src/db/mod.rs: ({version}, \"{checksum}\")"
                ),
            }
        }
        assert_eq!(
            migrations.len(),
            CHECKSUMS.len(),
            "a migration in CHECKSUMS is gone"
        );
    }

    /// A title that was drawn while there was one kind of letters keeps them.
    #[sqlx::test(migrations = false)]
    async fn a_title_that_was_ascii_art_stays_as_it_was(db: PgPool) {
        MIGRATOR.run_to(8, &db).await.unwrap();
        sqlx::raw_sql(
            r#"insert into event (lang, title, starts_at, ascii_title) values
                ('en', '{"en": "Drawn"}', now(), true), ('en', '{"en": "Plain"}', now(), false)"#,
        )
        .execute(&db)
        .await
        .unwrap();
        MIGRATOR.run(&db).await.unwrap();
        let letterings = "select ascii_title from event order by title ->> 'en'";
        let letterings: Vec<Option<String>> =
            sqlx::query_scalar(letterings).fetch_all(&db).await.unwrap();
        assert_eq!(letterings, [Some("scary".to_owned()), None]);
    }

    /// The first install went live on v0.12.1, whose schema is migration 1, so a database
    /// with what that wrote has to run every later migration and keep it all. Plain SQL,
    /// as the queries here are for the newest schema.
    #[sqlx::test(migrations = false)]
    async fn a_database_live_on_v0_12_1_migrates_with_its_data(db: PgPool) {
        MIGRATOR.run_to(1, &db).await.unwrap();
        sqlx::raw_sql(
            r#"
            insert into event (id, lang, title, starts_at) values
                ('00000000-0000-7000-8000-000000000001', 'nb', '{"nb": "Fest"}', now());
            insert into invite_group (id, event_id, name) values
                ('00000000-0000-7000-8000-000000000002',
                 '00000000-0000-7000-8000-000000000001', 'Klatreklubben');
            insert into rsvp (id, event_id, name, lang, max_party_size) values
                ('00000000-0000-7000-8000-000000000003',
                 '00000000-0000-7000-8000-000000000001', 'Kari', 'nb', 2);
            update rsvp set response = 'attending', responded_at = now(), party_size = 2,
                choice = 1, answers = '{"Vi kjører"}', privacy_version = '2026-11-24',
                email = 'kari@example.com', email_status = 'unconfirmed',
                email_consent_at = now();
            insert into rsvp (event_id, group_id, name, response, lang, privacy_version,
                responded_at, sign_up_token) values
                ('00000000-0000-7000-8000-000000000001',
                 '00000000-0000-7000-8000-000000000002', 'Per', 'attending', 'nb',
                 '2026-11-24', now(), 'abcdefghijklmnop');
            insert into admin_user (name, role, email) values
                ('liv', 'editor', 'liv@example.com');
            insert into admin_refresh_token (digest, expires_at) values
                (decode(repeat('ab', 64), 'hex'), now() + interval '1 day');
            insert into outbox (rsvp_id, kind) values
                ('00000000-0000-7000-8000-000000000003', 'confirm_email');
            insert into outbox (admin_user, lang, kind) values ('liv', 'nb', 'password_set');
            insert into event_game (event_id, game) values
                ('00000000-0000-7000-8000-000000000001', 'snake');
            insert into game_score (rsvp_id, game, score) values
                ('00000000-0000-7000-8000-000000000003', 'snake', 40);
            insert into game_host (id, event_id, host_name) values
                ('00000000-0000-7000-8000-000000000004',
                 '00000000-0000-7000-8000-000000000001', 'liv');
            insert into game_host_score (host_id, game, host_role, score) values
                ('00000000-0000-7000-8000-000000000004', 'snake', 'editor', 50);
            insert into board_post (event_id, rsvp_id, body) values
                ('00000000-0000-7000-8000-000000000001',
                 '00000000-0000-7000-8000-000000000003', 'Hei!');
            "#,
        )
        .execute(&db)
        .await
        .unwrap();
        // Every table's rows, but for columns added since.
        let kept = "select jsonb_object_agg(name, rows) from (
            select 'rsvp' as name, jsonb_agg(to_jsonb(r) order by id) as rows from rsvp r
            union all select 'outbox', jsonb_agg(to_jsonb(o) order by id) from outbox o
            union all select 'admin_user', jsonb_agg(to_jsonb(u)) from admin_user u
            union all select 'post', jsonb_agg(to_jsonb(p)) from board_post p
            union all select 'score', jsonb_agg(to_jsonb(s)) from game_score s
            union all select 'host_score', jsonb_agg(to_jsonb(s)) from game_host_score s
            ) as tables";
        let rows = || sqlx::query_scalar::<_, serde_json::Value>(kept).fetch_one(&db);
        let before = rows().await.unwrap();
        MIGRATOR.run(&db).await.unwrap();
        let after = rows().await.unwrap();
        for (table, rows) in before.as_object().unwrap() {
            let (rows, after) = (rows.as_array().unwrap(), after[table].as_array().unwrap());
            assert_eq!(rows.len(), after.len(), "{table}");
            for (row, after) in rows.iter().zip(after) {
                for (column, value) in row.as_object().unwrap() {
                    assert_eq!(value, &after[column], "{table}.{column}");
                }
            }
        }

        // v0.12.1's pods serve on while the new ones start, and keep scores without
        // naming the event.
        for score in [
            "insert into game_score (rsvp_id, game, score)
             select id, 'snake', 60 from rsvp where name = 'Per' returning event_id",
            "insert into game_host_score (host_id, game, host_role, score)
             select id, 'snake', 'editor', 70 from game_host
             on conflict (host_id, game) do update set score = excluded.score
             returning event_id",
        ] {
            let event: uuid::Uuid = sqlx::query_scalar(score).fetch_one(&db).await.unwrap();
            assert_eq!(event.as_u128() & 0xff, 1, "{score}");
        }

        // A dump of it restores: pg_dump checks every row again with no search path, so
        // a check has to find what it calls without one.
        let mut restore = db.begin().await.unwrap();
        sqlx::raw_sql("set local search_path = ''")
            .execute(&mut *restore)
            .await
            .unwrap();
        let checks: Vec<String> = sqlx::query_scalar(
            "select format('alter table %s add %s', conrelid::regclass, pg_get_constraintdef(oid))
             from pg_constraint where contype = 'c' and conrelid <> 0",
        )
        .fetch_all(&mut *restore)
        .await
        .unwrap();
        assert!(checks.iter().any(|check| check.contains("texts_ok")));
        for check in checks {
            let checked = sqlx::raw_sql(sqlx::AssertSqlSafe(check.clone()))
                .execute(&mut *restore)
                .await;
            assert!(checked.is_ok(), "{check}: {checked:?}");
        }
    }
}
