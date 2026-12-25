//! The minigames a host can offer on an event's page: `INNBY_GAMES`, each game's id,
//! whether it scores points or time, whether its own server sends the scores, and its
//! name; and where they're served from, each under `/{id}/` at `INNBY_GAMES_URL`, or at an
//! address of its own, `INNBY_GAME_URL_{ID}`. See docs/games.md.
//!
//! The games are JavaScript, so they live on origins other than the site's: there, a game
//! could read a guest's pages, and their link with them.

use anyhow::{Result, anyhow, bail, ensure};

use super::{Config, env::Env};

/// How a game's scores rank.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ScoreKind {
    /// Points: the most wins.
    Points,
    /// Milliseconds taken: the fewest wins.
    Time,
}

impl ScoreKind {
    pub fn higher_wins(self) -> bool {
        self == ScoreKind::Points
    }

    /// A score as the pages show it: points as they are, time in seconds to a
    /// hundredth.
    pub fn show(self, score: i64, t: &crate::i18n::Messages) -> String {
        match self {
            ScoreKind::Points => score.to_string(),
            ScoreKind::Time => {
                let hundredths = score / 10;
                let seconds = format!(
                    "{}{}{:02}",
                    hundredths / 100,
                    t.decimal_mark,
                    hundredths % 100
                );
                crate::i18n::fill(&t.seconds, &[("n", &seconds)])
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Game {
    /// How events and scores name it, and its path under `INNBY_GAMES_URL`.
    pub id: String,
    /// Where its page is, with no slash at the end: `https://games.example.com/snake`.
    pub url: String,
    /// Whether that's an address of its own, `INNBY_GAME_URL_{ID}`, rather than one under
    /// `INNBY_GAMES_URL`.
    pub own_url: bool,
    pub kind: ScoreKind,
    /// Whether the game's own server sends its scores, through the internal API with
    /// the game's key, having worked them out itself. Browsers can't send them then,
    /// so a score can't be made up with a request.
    pub server: bool,
    /// As the pages show it, in every language.
    pub name: String,
}

impl Game {
    /// Where a guest plays it. The fragment, which browsers never send to a server, tells
    /// the game where Innby is, the guest's score token and their language.
    pub fn play_url(&self, site: &str, token: &str, lang: &str) -> String {
        format!("{}/#innby={site}&token={token}&lang={lang}", self.url)
    }
}

#[derive(Debug, Clone, Default)]
pub struct Games {
    pub list: Vec<Game>,
}

/// The longest game id, so ids stay a path segment and a column of their own.
pub const MAX_ID_LEN: usize = 40;

impl Games {
    pub fn find(&self, id: &str) -> Option<&Game> {
        self.list.iter().find(|game| game.id == id)
    }

    /// The games' origins, which alone may call the scores API from a browser.
    pub fn origins(&self) -> Vec<String> {
        let mut origins: Vec<String> = self
            .list
            .iter()
            .filter_map(|game| url::Url::parse(&game.url).ok())
            .map(|url| url.origin().ascii_serialization())
            .collect();
        origins.sort_unstable();
        origins.dedup();
        origins
    }
}

impl Config {
    /// The keys games' servers send scores with, each with its game's id: the one asked
    /// for, or those of all the games at `INNBY_GAMES_URL`, which one server has. A game
    /// at an address of its own has a server of its own, so its key isn't among them.
    pub fn game_keys(&self, game: Option<&str>) -> Result<Vec<(&str, String)>> {
        let games: Vec<&Game> = match game {
            Some(id) => vec![
                self.games
                    .find(id)
                    .filter(|game| game.server)
                    .ok_or_else(|| {
                        anyhow!("INNBY_GAMES has no game {id:?} with server: before its name")
                    })?,
            ],
            None => self
                .games
                .list
                .iter()
                .filter(|game| game.server && !game.own_url)
                .collect(),
        };
        Ok(games
            .into_iter()
            .map(|game| (game.id.as_str(), self.link_key.game_key(&game.id)))
            .collect())
    }
}

impl<F: Fn(&str) -> Option<String>> Env<F> {
    /// `INNBY_GAMES`: `id:points|time:Name` each, apart by lines or `;`, as in
    /// `pinball:points:Pinball; quiz:time:Quick quiz`, with `server:` before the name
    /// for a game whose server sends the scores: `snake:points:server:Snake`. Each is under
    /// `INNBY_GAMES_URL` by its id, unless it has an address of its own, as in
    /// `INNBY_GAME_URL_SNAKE`.
    pub(super) fn games(&self, base_url: &str) -> Result<Games> {
        let Some(list) = self.optional("INNBY_GAMES") else {
            return Ok(Games::default());
        };
        let shared = self.games_address("INNBY_GAMES_URL", base_url)?;
        let mut games = Games::default();
        for entry in list
            .split([';', '\n'])
            .map(str::trim)
            .filter(|entry| !entry.is_empty())
        {
            let mut game = parse_game(entry).map_err(|err| anyhow!("INNBY_GAMES: {err}"))?;
            ensure!(
                games.find(&game.id).is_none(),
                "INNBY_GAMES: there's already a game {}",
                game.id
            );
            let own = format!(
                "INNBY_GAME_URL_{}",
                game.id.to_ascii_uppercase().replace('-', "_")
            );
            (game.url, game.own_url) = match (self.games_address(&own, base_url)?, &shared) {
                (Some(url), _) => (url, true),
                (None, Some(shared)) => (format!("{shared}/{}", game.id), false),
                (None, None) => bail!(
                    "INNBY_GAMES_URL must be set for INNBY_GAMES, or {own} for {}",
                    game.id
                ),
            };
            games.list.push(game);
        }
        Ok(games)
    }

    /// An address games are served from, with any path and no slash at the end, on an
    /// origin other than the site's.
    fn games_address(&self, key: &str, base_url: &str) -> Result<Option<String>> {
        let Some(url) = self.optional(key) else {
            return Ok(None);
        };
        let url = url.trim().trim_end_matches('/').to_owned();
        let parsed = url::Url::parse(&url)
            .ok()
            .filter(|parsed| matches!(parsed.scheme(), "http" | "https") && parsed.host().is_some())
            .filter(|parsed| parsed.query().is_none() && parsed.fragment().is_none())
            .ok_or_else(|| {
                anyhow!("{key}: expected an address like https://games.example.com, got {url:?}")
            })?;
        ensure!(
            parsed.origin() != url::Url::parse(base_url)?.origin(),
            "{key}: games need an origin of their own, such as https://games.example.com: \
             on the site's, a game could read guests' links"
        );
        Ok(Some(url))
    }
}

/// A game as it's listed, still without its address.
fn parse_game(entry: &str) -> Result<Game> {
    let mut fields = entry.splitn(3, ':').map(str::trim);
    let (Some(id), Some(kind), Some(rest)) = (fields.next(), fields.next(), fields.next()) else {
        bail!("expected id:points|time:Name, as pinball:points:Pinball, got {entry:?}");
    };
    let (server, name) = match rest.split_once(':') {
        Some(("server", name)) => (true, name.trim()),
        _ => (false, rest),
    };
    ensure!(
        (1..=MAX_ID_LEN).contains(&id.len())
            && id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
        "{id:?}: a game's id is up to {MAX_ID_LEN} letters a to z, digits and -"
    );
    let kind = match kind {
        "points" => ScoreKind::Points,
        "time" => ScoreKind::Time,
        other => bail!("{id}: a game scores points or time, not {other:?}"),
    };
    ensure!(
        !name.is_empty() && name.chars().count() <= 100 && !name.contains(char::is_control),
        "{id}: a game's name is one line of up to 100 characters"
    );
    Ok(Game {
        id: id.to_owned(),
        url: String::new(),
        own_url: false,
        kind,
        server,
        name: name.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn games(pairs: &[(&str, &str)]) -> Result<Games> {
        let env: HashMap<&str, &str> = pairs.iter().copied().collect();
        Env(|key: &str| env.get(key).map(|value| value.to_string()))
            .games("https://fest.example.com")
    }

    #[test]
    fn reads_the_games_and_where_they_are() {
        assert!(games(&[]).unwrap().list.is_empty());
        let found = games(&[
            ("INNBY_GAMES_URL", "https://games.example.com/"),
            (
                "INNBY_GAMES",
                "pinball:points:Pinball; \n quiz:time:Quick quiz: round 1\n",
            ),
        ])
        .unwrap();
        assert_eq!(found.origins(), ["https://games.example.com"]);
        assert_eq!(found.list.len(), 2);
        let quiz = found.find("quiz").unwrap();
        assert!(!quiz.server);
        assert_eq!(
            (quiz.kind, quiz.name.as_str()),
            (ScoreKind::Time, "Quick quiz: round 1")
        );
        assert_eq!(
            quiz.play_url("https://fest.example.com", "a.b", "en"),
            "https://games.example.com/quiz/#innby=https://fest.example.com&token=a.b&lang=en"
        );
        // Under a path of its own.
        let under = games(&[
            ("INNBY_GAMES_URL", "https://example.org/games"),
            ("INNBY_GAMES", "quiz:time:Quiz"),
        ])
        .unwrap();
        assert_eq!(under.list[0].url, "https://example.org/games/quiz");
        assert_eq!(under.origins(), ["https://example.org"]);
    }

    #[test]
    fn a_game_can_have_an_address_of_its_own() {
        let list = (
            "INNBY_GAMES",
            "quiz:time:Quiz; big-game:points:server:Big game",
        );
        let own = ("INNBY_GAME_URL_BIG_GAME", "https://big.example.org:8443/");
        let shared = ("INNBY_GAMES_URL", "https://games.example.com");
        let found = games(&[list, own, shared]).unwrap();
        let urls: Vec<&str> = found.list.iter().map(|game| game.url.as_str()).collect();
        assert_eq!(
            urls,
            [
                "https://games.example.com/quiz",
                "https://big.example.org:8443"
            ]
        );
        assert_eq!(
            found.origins(),
            ["https://big.example.org:8443", "https://games.example.com"]
        );
        // Where each has one, there's no need of the one they'd share, but only then.
        assert!(games(&[("INNBY_GAMES", "big-game:points:Big game"), own]).is_ok());
        let missing = games(&[list, own]).unwrap_err().to_string();
        assert!(
            missing.contains("INNBY_GAME_URL_QUIZ for quiz"),
            "{missing}"
        );
        // Nor may one be on the site's own origin.
        let own = ("INNBY_GAME_URL_BIG_GAME", "https://fest.example.com/big");
        let refused = games(&[list, own, shared]).unwrap_err().to_string();
        assert!(
            refused.starts_with("INNBY_GAME_URL_BIG_GAME") && refused.contains("of their own"),
            "{refused}"
        );
    }

    #[test]
    fn a_game_can_have_its_server_send_the_scores() {
        let found = games(&[
            ("INNBY_GAMES_URL", "https://games.example.com"),
            (
                "INNBY_GAMES",
                "snake:points:server:Snake; quiz:time:server: the quiz",
            ),
        ])
        .unwrap();
        let snake = found.find("snake").unwrap();
        assert!(snake.server && snake.name == "Snake");
        let quiz = found.find("quiz").unwrap();
        assert!(quiz.server && quiz.name == "the quiz");
    }

    #[test]
    fn a_games_server_gets_the_keys_of_the_games_it_has() {
        let config = crate::config::tests::parse(&[
            ("INNBY_GAMES_URL", "https://games.example.com"),
            ("INNBY_GAME_URL_BIG_GAME", "https://big.example.org"),
            (
                "INNBY_GAMES",
                "big-game:points:server:Big game; snake:points:server:Snake; quiz:time:Quiz; \
                 spot:points:server:Spot",
            ),
        ])
        .unwrap();
        let key = |id: &str| config.link_key.game_key(id);
        // Not the quiz's, which has no server, nor that of the game on another's.
        assert_eq!(
            config.game_keys(None).unwrap(),
            [("snake", key("snake")), ("spot", key("spot"))]
        );
        assert_eq!(
            config.game_keys(Some("big-game")).unwrap(),
            [("big-game", key("big-game"))]
        );
        for id in ["quiz", "tetris", "../snake"] {
            let refused = config.game_keys(Some(id)).unwrap_err().to_string();
            assert!(refused.contains("with server: before"), "{refused}");
        }
    }

    #[test]
    fn shows_points_and_seconds() {
        let (en, nb) = (
            crate::i18n::Lang::EN.messages(),
            crate::i18n::Lang::NB.messages(),
        );
        assert_eq!(ScoreKind::Points.show(1200, en), "1200");
        assert_eq!(ScoreKind::Time.show(12_345, en), "12.34 s");
        assert_eq!(ScoreKind::Time.show(905, nb), "0,90 s");
    }

    #[test]
    fn refuses_what_cant_work() {
        let err = |url: &str, list: &str| {
            let pairs = [("INNBY_GAMES_URL", url), ("INNBY_GAMES", list)];
            format!("{:#}", games(&pairs).unwrap_err())
        };
        let url = "https://games.example.com";
        assert!(err("", "quiz:time:Quiz").contains("INNBY_GAMES_URL must be set"));
        assert!(
            err("https://fest.example.com/games", "quiz:time:Quiz").contains("origin of their own")
        );
        assert!(err("games.example.com", "quiz:time:Quiz").contains("expected an address"));
        assert!(err(url, "quiz:Quiz").contains("expected id:points|time:Name"));
        assert!(err(url, "Quiz:time:Quiz").contains("a game's id"));
        assert!(err(url, "quiz:score:Quiz").contains("points or time"));
        assert!(err(url, "quiz:time:Quiz; quiz:points:Again").contains("already a game quiz"));
    }
}
