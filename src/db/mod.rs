//! Postgres: the pool, the migrations in `migrations/`, and the queries, one module per
//! table. A migration is never changed once it's on main, where a database may have run
//! it; the test below holds each to the checksum it had then. Queries are `sqlx::query!` macros, checked against the schema at compile time
//! with the offline data in `.sqlx/` (`just db prepare` after changing one).
//!
//! - `event`: events, and deleting each one with everything in it.
//! - `rsvp`: guests' answers. `group`: group sign-up links. `outbox`: mail jobs.
//! - `qr`: the QR code style. `access`: who may see or run one event.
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
    use super::MIGRATOR;

    /// Every migration, by version, with the SHA-384 sqlx checks it by. A migration on
    /// main may have run on a database already, which would then refuse to migrate if
    /// it changed, and a database made new would differ from one that ran it before.
    /// So a checksum here is added with its migration, and never changed after.
    const CHECKSUMS: &[(i64, &str)] = &[
        (
            1,
            "4e4f9455b924cc44a14c7039fd7d5c360049771770c092230973af199d02be22a09eb28d700e60f8bbb6a7d6e27ee6d6",
        ),
        (
            2,
            "9a91d2b25ecacb0835b719cb901d0f01b2df8763e19c7d4cf4a35b59c6b0e43a7d3925b6763a1b8c739fcc542d4e8662",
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
}
