//! HMAC-signed links. Possession of a link is the guest's authorisation, and nothing
//! secret is stored: the server recomputes the tag from the key and the row.

use std::{fmt, str::FromStr};

use anyhow::{Result, anyhow, ensure};
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use hmac::{Hmac, KeyInit, Mac};
use jiff::Timestamp;
use sha2::Sha256;
use uuid::Uuid;

/// Tags are truncated to 128 bits, which keeps links short and is still far beyond guessing.
const TAG_LEN: usize = 16;
const MIN_KEY_LEN: usize = 32;

#[derive(Clone)]
pub struct LinkKey(Hmac<Sha256>);

impl fmt::Debug for LinkKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("LinkKey(..)")
    }
}

impl LinkKey {
    /// Parses a standard base64 key of at least 32 bytes, e.g. from `openssl rand -base64 32`.
    pub fn from_base64(encoded: &str) -> Result<Self> {
        let key = STANDARD
            .decode(encoded.trim())
            .map_err(|_| anyhow!("not valid base64"))?;
        ensure!(
            key.len() >= MIN_KEY_LEN,
            "must decode to at least {MIN_KEY_LEN} bytes, got {}",
            key.len()
        );
        Ok(Self(
            Hmac::new_from_slice(&key).expect("HMAC takes keys of any length"),
        ))
    }

    /// A MAC over a purpose and the given fields. Every field is length-prefixed, so
    /// different field splits can never produce the same input.
    fn mac(&self, purpose: &str, fields: &[&[u8]]) -> Hmac<Sha256> {
        let mut mac = self.0.clone();
        for field in std::iter::once(purpose.as_bytes()).chain(fields.iter().copied()) {
            mac.update(&(field.len() as u32).to_be_bytes());
            mac.update(field);
        }
        mac
    }

    fn id_mac(&self, purpose: Purpose, id: Uuid, nonce: i32) -> Hmac<Sha256> {
        let purpose = match purpose {
            Purpose::Rsvp => "rsvp",
            Purpose::Group => "group",
        };
        self.mac(purpose, &[id.as_bytes(), &nonce.to_be_bytes()])
    }

    fn email_mac(&self, id: Uuid, email: &str, expires: i64) -> Hmac<Sha256> {
        self.mac(
            "email",
            &[id.as_bytes(), email.as_bytes(), &expires.to_be_bytes()],
        )
    }

    /// The path segment of a guest's RSVP link or a group's sign-up link: `{id}.{tag}`.
    pub fn link(&self, purpose: Purpose, id: Uuid, nonce: i32) -> String {
        let mac = self.id_mac(purpose, id, nonce);
        format!("{}.{}", encode_id(id), encode_tag(mac))
    }

    /// Checks the link's tag in constant time against the row's current nonce.
    pub fn verify(&self, purpose: Purpose, link: &IdLink, nonce: i32) -> bool {
        self.id_mac(purpose, link.id, nonce)
            .verify_truncated_left(&link.tag)
            .is_ok()
    }

    /// A guest's score token for one game: `{id}.{tag}`, signing the game and the
    /// guest's link nonce, so it saves only that guest's scores in that game, and stops
    /// with their link. It goes to the game, on an origin of its own, in place of the
    /// link, which opens everything else.
    pub fn score_token(&self, id: Uuid, nonce: i32, game: &str) -> String {
        let mac = self.score_mac(id, nonce, game);
        format!("{}.{}", encode_id(id), encode_tag(mac))
    }

    /// Checks a score token in constant time against the guest's current nonce.
    pub fn verify_score(&self, token: &IdLink, nonce: i32, game: &str) -> bool {
        self.score_mac(token.id, nonce, game)
            .verify_truncated_left(&token.tag)
            .is_ok()
    }

    /// The key a game's server proves itself with on the internal scores API. It's
    /// derived from this key and the game's id, so there's no other secret to keep:
    /// `innby game-key {id}` prints it for the game's server.
    pub fn game_key(&self, game: &str) -> String {
        URL_SAFE_NO_PAD.encode(
            self.mac("game key", &[game.as_bytes()])
                .finalize()
                .into_bytes(),
        )
    }

    /// Checks a game's key in constant time.
    pub fn verify_game_key(&self, game: &str, key: &str) -> bool {
        URL_SAFE_NO_PAD.decode(key.trim()).is_ok_and(|key| {
            self.mac("game key", &[game.as_bytes()])
                .verify_slice(&key)
                .is_ok()
        })
    }

    /// A playing host's score token for one game: `{id}.{role}.{expires}.{tag}`, where
    /// `id` is their row of `game_host`. It signs the game, their role for the event,
    /// which their score is signed with, and when it stops: a host's role comes from the
    /// admin UI's login, which the site can't ask, so a token outlives it only so long.
    /// It stops sooner if they stop playing, which deletes the row.
    pub fn host_score_token(&self, id: Uuid, role: &str, game: &str, expires: Timestamp) -> String {
        let expires = expires.as_second();
        let mac = self.host_score_mac(id, role, game, expires);
        format!("{}.{role}.{expires}.{}", encode_id(id), encode_tag(mac))
    }

    /// Checks a host's score token in constant time. Expiry is the caller's check.
    pub fn verify_host_score(&self, token: &HostScoreToken, game: &str) -> bool {
        self.host_score_mac(token.id, &token.role, game, token.expires.as_second())
            .verify_truncated_left(&token.tag)
            .is_ok()
    }

    fn host_score_mac(&self, id: Uuid, role: &str, game: &str, expires: i64) -> Hmac<Sha256> {
        self.mac(
            "host score",
            &[
                id.as_bytes(),
                role.as_bytes(),
                game.as_bytes(),
                &expires.to_be_bytes(),
            ],
        )
    }

    fn score_mac(&self, id: Uuid, nonce: i32, game: &str) -> Hmac<Sha256> {
        self.mac(
            "score",
            &[id.as_bytes(), &nonce.to_be_bytes(), game.as_bytes()],
        )
    }

    /// The path segment of an e-mail confirmation link: `{id}.{expires}.{tag}`. It signs
    /// the address too, so it stops working as soon as the guest changes it.
    pub fn email_link(&self, id: Uuid, email: &str, expires: Timestamp) -> String {
        let expires = expires.as_second();
        format!(
            "{}.{expires}.{}",
            encode_id(id),
            encode_tag(self.email_mac(id, email, expires))
        )
    }

    /// The last path segment of a link to set a host's password: `{expires}.{tag}`, under
    /// their user name. It signs their account identity, address and password version,
    /// so it stops if the account is replaced, the address changes or the password does.
    pub fn password_link(
        &self,
        user: &str,
        account_id: Uuid,
        email: &str,
        version: i32,
        expires: Timestamp,
    ) -> String {
        let expires = expires.as_second();
        let mac = self.password_mac(user, account_id, email, version, expires);
        format!("{expires}.{}", encode_tag(mac))
    }

    /// Checks a password link's tag against the host as they are now. Expiry is the
    /// caller's check.
    pub fn verify_password(
        &self,
        link: &PasswordLink,
        user: &str,
        account_id: Uuid,
        email: &str,
        version: i32,
    ) -> bool {
        self.password_mac(user, account_id, email, version, link.expires.as_second())
            .verify_truncated_left(&link.tag)
            .is_ok()
    }

    fn password_mac(
        &self,
        user: &str,
        account_id: Uuid,
        email: &str,
        version: i32,
        expires: i64,
    ) -> Hmac<Sha256> {
        self.mac(
            "password",
            &[
                user.as_bytes(),
                account_id.as_bytes(),
                email.as_bytes(),
                &version.to_be_bytes(),
                &expires.to_be_bytes(),
            ],
        )
    }

    /// Checks the tag against the guest's current address. Expiry is the caller's check.
    pub fn verify_email(&self, link: &EmailLink, email: &str) -> bool {
        self.email_mac(link.id, email, link.expires.as_second())
            .verify_truncated_left(&link.tag)
            .is_ok()
    }
}

fn encode_id(id: Uuid) -> String {
    URL_SAFE_NO_PAD.encode(id.as_bytes())
}

fn encode_tag(mac: Hmac<Sha256>) -> String {
    URL_SAFE_NO_PAD.encode(&mac.finalize().into_bytes()[..TAG_LEN])
}

fn decode_id(encoded: &str) -> Result<Uuid, ()> {
    let bytes = URL_SAFE_NO_PAD.decode(encoded).map_err(drop)?;
    Uuid::from_slice(&bytes).map_err(drop)
}

fn decode_tag(encoded: &str) -> Result<[u8; TAG_LEN], ()> {
    let bytes = URL_SAFE_NO_PAD.decode(encoded).map_err(drop)?;
    bytes.try_into().map_err(drop)
}

/// What an `{id}.{tag}` link opens. Each signs a different purpose, so neither kind of
/// link works as the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// A guest's RSVP page, `/r/{link}`.
    Rsvp,
    /// A group's sign-up page, `/join/{link}`.
    Group,
}

/// A parsed but not yet verified `{id}.{tag}` link: a guest's RSVP link or a group's
/// sign-up link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdLink {
    pub id: Uuid,
    tag: [u8; TAG_LEN],
}

impl FromStr for IdLink {
    type Err = ();

    fn from_str(link: &str) -> Result<Self, ()> {
        let (id, tag) = link.split_once('.').ok_or(())?;
        Ok(Self {
            id: decode_id(id)?,
            tag: decode_tag(tag)?,
        })
    }
}

/// A parsed but not yet verified e-mail confirmation link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmailLink {
    pub id: Uuid,
    pub expires: Timestamp,
    tag: [u8; TAG_LEN],
}

impl FromStr for EmailLink {
    type Err = ();

    fn from_str(link: &str) -> Result<Self, ()> {
        let mut parts = link.split('.');
        let (Some(id), Some(expires), Some(tag), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(());
        };
        Ok(Self {
            id: decode_id(id)?,
            expires: Timestamp::from_second(expires.parse().map_err(drop)?).map_err(drop)?,
            tag: decode_tag(tag)?,
        })
    }
}

/// A parsed but not yet verified host's score token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostScoreToken {
    pub id: Uuid,
    /// The host's role for the event, by its name, as `editor`.
    pub role: String,
    pub expires: Timestamp,
    tag: [u8; TAG_LEN],
}

impl FromStr for HostScoreToken {
    type Err = ();

    fn from_str(token: &str) -> Result<Self, ()> {
        let mut parts = token.split('.');
        let (Some(id), Some(role), Some(expires), Some(tag), None) = (
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
        ) else {
            return Err(());
        };
        if role.is_empty() || !role.bytes().all(|byte| byte.is_ascii_lowercase()) {
            return Err(());
        }
        Ok(Self {
            id: decode_id(id)?,
            role: role.to_owned(),
            expires: Timestamp::from_second(expires.parse().map_err(drop)?).map_err(drop)?,
            tag: decode_tag(tag)?,
        })
    }
}

/// What a link to set a host's password says: when it stops working, and its tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PasswordLink {
    pub expires: Timestamp,
    tag: [u8; TAG_LEN],
}

impl FromStr for PasswordLink {
    type Err = ();

    fn from_str(link: &str) -> Result<Self, ()> {
        let (expires, tag) = link.split_once('.').ok_or(())?;
        Ok(Self {
            expires: Timestamp::from_second(expires.parse().map_err(drop)?).map_err(drop)?,
            tag: decode_tag(tag)?,
        })
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// base64 of "0123456789abcdef0123456789abcdef".
    pub const KEY: &str = "MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=";

    fn key() -> LinkKey {
        LinkKey::from_base64(KEY).unwrap()
    }

    fn id() -> Uuid {
        "0192f0c1-7a3e-7b4c-8d2e-0123456789ab".parse().unwrap()
    }

    #[test]
    fn link_round_trips() {
        let link = key().link(Purpose::Rsvp, id(), 0);
        assert_eq!(link.len(), 22 + 1 + 22);
        let parsed: IdLink = link.parse().unwrap();
        assert_eq!(parsed.id, id());
        assert!(key().verify(Purpose::Rsvp, &parsed, 0));
    }

    #[test]
    fn group_and_rsvp_links_are_not_interchangeable() {
        let group: IdLink = key().link(Purpose::Group, id(), 0).parse().unwrap();
        assert!(key().verify(Purpose::Group, &group, 0));
        assert!(!key().verify(Purpose::Group, &group, 1));
        assert!(!key().verify(Purpose::Rsvp, &group, 0));
        let rsvp: IdLink = key().link(Purpose::Rsvp, id(), 0).parse().unwrap();
        assert!(!key().verify(Purpose::Group, &rsvp, 0));
    }

    #[test]
    fn a_score_token_saves_one_guests_scores_in_one_game() {
        let token: IdLink = key().score_token(id(), 0, "quiz").parse().unwrap();
        assert!(key().verify_score(&token, 0, "quiz"));
        assert!(!key().verify_score(&token, 0, "pinball"));
        // A new link for the guest stops it.
        assert!(!key().verify_score(&token, 1, "quiz"));
        // It isn't their link, nor is their link a token.
        assert!(!key().verify(Purpose::Rsvp, &token, 0));
        let rsvp: IdLink = key().link(Purpose::Rsvp, id(), 0).parse().unwrap();
        assert!(!key().verify_score(&rsvp, 0, "quiz"));
    }

    #[test]
    fn a_host_score_token_signs_their_role_game_and_expiry() {
        let expires = Timestamp::from_second(1_800_000_000).unwrap();
        let token = key().host_score_token(id(), "editor", "quiz", expires);
        let parsed: HostScoreToken = token.parse().unwrap();
        assert_eq!(
            (parsed.id, parsed.role.as_str(), parsed.expires),
            (id(), "editor", expires)
        );
        assert!(key().verify_host_score(&parsed, "quiz"));
        assert!(!key().verify_host_score(&parsed, "pinball"));
        // Neither a higher role nor a later expiry may be written in.
        for forged in [
            token.replace(".editor.", ".admin."),
            token.replace("1800000000", "1900000000"),
        ] {
            let forged: HostScoreToken = forged.parse().unwrap();
            assert!(!key().verify_host_score(&forged, "quiz"));
        }
        // A guest's token isn't a host's, nor the other way round.
        assert!(token.parse::<IdLink>().is_err());
        let guest = key().score_token(id(), 0, "quiz");
        assert!(guest.parse::<HostScoreToken>().is_err());
        for bad in ["", "a.b.c.d", &token.replace(".editor.", ".Editor.")] {
            assert!(bad.parse::<HostScoreToken>().is_err(), "{bad:?}");
        }
    }

    #[test]
    fn each_game_has_a_key_of_its_own() {
        let snake = key().game_key("snake");
        assert_eq!(snake.len(), 43);
        assert!(key().verify_game_key("snake", &snake));
        assert!(!key().verify_game_key("tetris", &snake));
        assert!(!key().verify_game_key("snake", &snake[..42]));
        assert!(!key().verify_game_key("snake", "not base64!"));
        let other = LinkKey::from_base64("YW5vdGhlci1rZXktb2YtYXQtbGVhc3QtMzItYnl0ZXM=").unwrap();
        assert!(!other.verify_game_key("snake", &snake));
    }

    #[test]
    fn bumped_nonce_invalidates_link() {
        let parsed: IdLink = key().link(Purpose::Rsvp, id(), 0).parse().unwrap();
        assert!(!key().verify(Purpose::Rsvp, &parsed, 1));
    }

    #[test]
    fn other_key_rejects_link() {
        let other = LinkKey::from_base64(&STANDARD.encode([7u8; 32])).unwrap();
        let parsed: IdLink = key().link(Purpose::Rsvp, id(), 0).parse().unwrap();
        assert!(!other.verify(Purpose::Rsvp, &parsed, 0));
    }

    #[test]
    fn tampered_tag_is_rejected() {
        let link = key().link(Purpose::Rsvp, id(), 0);
        let (id_part, tag) = link.split_once('.').unwrap();
        let flipped = if tag.starts_with('A') { 'B' } else { 'A' };
        let tampered = format!("{id_part}.{flipped}{}", &tag[1..]);
        let parsed: IdLink = tampered.parse().unwrap();
        assert!(!key().verify(Purpose::Rsvp, &parsed, 0));
    }

    #[test]
    fn malformed_links_do_not_parse() {
        let link = key().link(Purpose::Rsvp, id(), 0);
        for bad in [
            "",
            "nodot",
            "a.b",
            &link[..30],
            &format!("{link}A"),
            "!!.??",
        ] {
            assert!(bad.parse::<IdLink>().is_err(), "{bad:?}");
        }
    }

    #[test]
    fn email_link_is_bound_to_address_and_expiry() {
        let expires = Timestamp::from_second(1_800_000_000).unwrap();
        let link = key().email_link(id(), "kari@example.com", expires);
        let parsed: EmailLink = link.parse().unwrap();
        assert_eq!((parsed.id, parsed.expires), (id(), expires));
        assert!(key().verify_email(&parsed, "kari@example.com"));
        assert!(!key().verify_email(&parsed, "ola@example.com"));

        let later = link.replace("1800000000", "1900000000");
        assert!(!key().verify_email(&later.parse().unwrap(), "kari@example.com"));
        // An RSVP tag over the same id is no e-mail tag.
        let rsvp_tag = key().link(Purpose::Rsvp, id(), 0);
        let (_, rsvp_tag) = rsvp_tag.split_once('.').unwrap();
        let (prefix, _) = link.rsplit_once('.').unwrap();
        let forged: EmailLink = format!("{prefix}.{rsvp_tag}").parse().unwrap();
        assert!(!key().verify_email(&forged, "kari@example.com"));
    }

    #[test]
    fn malformed_email_links_do_not_parse() {
        let expires = Timestamp::from_second(1_800_000_000).unwrap();
        let link = key().email_link(id(), "kari@example.com", expires);
        for bad in [
            "",
            "a.b",
            "a.b.c",
            &format!("{link}.x"),
            &link.replace("1800000000", "soon"),
        ] {
            assert!(bad.parse::<EmailLink>().is_err(), "{bad:?}");
        }
    }

    #[test]
    fn rejects_short_or_invalid_keys() {
        assert!(LinkKey::from_base64(&STANDARD.encode([1u8; 16])).is_err());
        assert!(LinkKey::from_base64("not base64!").is_err());
    }

    #[test]
    fn a_password_link_works_once_and_for_one_address() {
        let expires = Timestamp::now();
        let account_id = id();
        let replacement_id = Uuid::from_u128(1);
        let link = key().password_link("kari", account_id, "kari@example.com", 3, expires);
        let parsed: PasswordLink = link.parse().unwrap();
        assert_eq!(parsed.expires.as_second(), expires.as_second());
        assert!(key().verify_password(&parsed, "kari", account_id, "kari@example.com", 3));
        // Not once the password changes, nor for another address or user.
        assert!(!key().verify_password(&parsed, "kari", account_id, "kari@example.com", 4));
        assert!(!key().verify_password(&parsed, "kari", replacement_id, "kari@example.com", 3));
        assert!(!key().verify_password(&parsed, "kari", account_id, "ola@example.com", 3));
        assert!(!key().verify_password(&parsed, "ola", account_id, "kari@example.com", 3));
        assert!("123".parse::<PasswordLink>().is_err());
    }

    #[test]
    fn legacy_password_links_without_an_account_id_are_rejected() {
        let expires = Timestamp::now().as_second();
        let version = 3i32;
        let old_mac = key().mac(
            "password",
            &[
                b"kari",
                b"kari@example.com",
                &version.to_be_bytes(),
                &expires.to_be_bytes(),
            ],
        );
        let old_link = format!("{expires}.{}", encode_tag(old_mac));
        let parsed: PasswordLink = old_link.parse().unwrap();
        assert!(!key().verify_password(&parsed, "kari", id(), "kari@example.com", version,));
    }
}
