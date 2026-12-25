//! Innby: an RSVP site that keeps as little about its guests as it can. One binary, run
//! as several workloads (`innby serve`, `admin`, `mailer`, `janitor`, `migrate`), linked
//! only by Postgres. AGENTS.md has the map of the whole repository.
//!
//! - `web`: the public site. `admin`: the host's UI. `http`: what both listeners share.
//! - `mailer`: sends the outbox's mail. `janitor`: the retention rules.
//! - `db`: the queries, per table. `config`: the settings. `i18n`: languages and texts.
//! - `link`: signed links. `paths`: every route and link. `theme`: the colour scheme.
//! - `style`: how an event's pages look, and checking a host's own CSS.
//! - `random`: tokens. `testing` and `e2e`: test helpers and end-to-end journeys.
//! - `board`: a message board post as both sites show it, in `markdown`.
//! - `metrics`: anonymous metrics for Prometheus. `alloc`: the memory allocator.

mod admin;
mod alloc;
mod board;
mod calendar;
mod cause;
mod config;
mod db;
#[cfg(test)]
mod e2e;
mod http;
mod i18n;
mod icons;
mod janitor;
mod link;
mod mailer;
mod markdown;
mod metrics;
mod paths;
mod random;
mod style;
#[cfg(test)]
mod testing;
mod theme;
mod version;
mod web;

use std::io::Read;

use anyhow::Context;
use clap::{Parser, Subcommand};
use tracing_subscriber::EnvFilter;

use crate::{
    config::{AdminConfig, Config, MailConfig},
    metrics::Reads,
};

/// RSVP service for a host's events.
#[derive(Parser)]
#[command(version = version::long(), about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Serve the public website.
    Serve,
    /// Serve the host's admin UI.
    Admin,
    /// Send queued mail.
    Mailer,
    /// Delete data that is past its retention, then exit.
    Janitor,
    /// Apply the database migrations.
    Migrate,
    /// Create an invitation and print the guest's link.
    Invite {
        /// The event's id, from its address in the admin UI. Needed when there's more
        /// than one.
        #[arg(long)]
        event: Option<uuid::Uuid>,
        /// The guest or household, e.g. "Kari & Ola".
        name: String,
        /// How many people the invitation covers.
        #[arg(default_value_t = 1)]
        max_party_size: i32,
    },
    /// List events, or export or import one as a TOML file.
    Event {
        #[command(subcommand)]
        command: EventCommand,
    },
    /// List the languages, with what each falls back to and how far it's translated.
    Languages,
    /// Hash a password read from stdin, for INNBY_ADMIN_PASSWORD_HASH or INNBY_ADMIN_USERS.
    HashPassword,
    /// Print the key a game's server sends its scores with, or put it in a file (see
    /// docs/games.md).
    GameKey {
        /// The game's id in INNBY_GAMES, e.g. "snake". With --dir it can be left out, for
        /// the keys of all those with a server at INNBY_GAMES_URL.
        #[arg(required_unless_present = "dir")]
        game: Option<String>,
        /// Write each key to a file in this folder, named by the game's id, rather than
        /// print it.
        #[arg(long)]
        dir: Option<std::path::PathBuf>,
    },
}

#[derive(Subcommand)]
enum EventCommand {
    /// List the events, the soonest first, with their ids.
    List,
    /// Print an event and its group links as a TOML file.
    Export {
        /// The event's id, from `innby event list` or its address in the admin UI.
        id: uuid::Uuid,
    },
    /// Make a new event, and its group links, from a TOML file (`-` reads stdin).
    Import { file: std::path::PathBuf },
}

fn main() -> anyhow::Result<()> {
    // Before the runtime starts its threads, as mimalloc's options want.
    alloc::configure();
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .context("starting the async runtime")?
        .block_on(run())
}

async fn run() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .json()
        .with_writer(std::io::stderr)
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();
    i18n::load();

    match Cli::parse().command {
        Command::Serve => {
            let (config, db) = (Config::from_env()?, db::pool()?);
            let metrics = config.metrics_listen;
            metrics::alongside(metrics, db.clone(), Reads::Overdue, web::serve(config, db)).await
        }
        Command::Admin => {
            let (config, db) = (Config::from_env()?, db::pool()?);
            let admin = AdminConfig::from_env(&config)?;
            let metrics = config.metrics_listen;
            metrics::alongside(
                metrics,
                db.clone(),
                Reads::Nothing,
                admin::serve(config, admin, db),
            )
            .await
        }
        Command::Mailer => {
            let (config, db) = (Config::from_env()?, db::pool()?);
            let metrics = config.metrics_listen;
            let mailer = mailer::run(config, MailConfig::from_env()?, db.clone());
            metrics::alongside(metrics, db, Reads::Outbox, mailer).await
        }
        Command::Janitor => janitor::run(&db::connect().await?, jiff::Timestamp::now())
            .await
            .map(drop),
        Command::Migrate => db::migrate(&db::connect().await?).await,
        Command::Invite {
            event,
            name,
            max_party_size,
        } => {
            let config = Config::from_env()?;
            let db = db::connect().await?;
            println!(
                "{}",
                admin::cli::invite(&config, &db, event, &name, max_party_size).await?
            );
            Ok(())
        }
        Command::Event { command } => {
            let db = db::connect().await?;
            match command {
                EventCommand::List => print!("{}", admin::cli::event_list(&db).await?),
                EventCommand::Export { id } => {
                    print!("{}", admin::cli::export_event(&db, id).await?)
                }
                EventCommand::Import { file } => {
                    let text = if file.as_os_str() == "-" {
                        let mut text = String::new();
                        std::io::stdin().read_to_string(&mut text)?;
                        text
                    } else {
                        std::fs::read_to_string(&file)
                            .with_context(|| format!("reading {}", file.display()))?
                    };
                    println!("{}", admin::cli::import_event(&db, &text).await?);
                }
            }
            Ok(())
        }
        Command::GameKey { game, dir } => {
            let config = Config::from_env()?;
            for (id, key) in config.game_keys(game.as_deref())? {
                match &dir {
                    None => println!("{key}"),
                    Some(dir) => {
                        let file = dir.join(id);
                        std::fs::write(&file, key)
                            .with_context(|| format!("writing {}", file.display()))?;
                    }
                }
            }
            Ok(())
        }
        Command::Languages => {
            print!("{}", i18n::progress_table());
            Ok(())
        }
        Command::HashPassword => {
            let mut password = String::new();
            std::io::stdin()
                .read_to_string(&mut password)
                .context("reading the password from stdin")?;
            let password = password.trim_end_matches(['\r', '\n']);
            anyhow::ensure!(!password.is_empty(), "the password is empty");
            println!("{}", admin::auth::hash_password(password)?);
            Ok(())
        }
    }
}
