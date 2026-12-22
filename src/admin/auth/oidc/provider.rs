//! The provider's side of a login: discovery, its keys, the authorization request, and
//! finishing the login the browser comes back with.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, anyhow, bail, ensure};
use axum::http::StatusCode;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use jiff::Timestamp;
use ring::digest;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use subtle::ConstantTimeEq;
use tokio::sync::Mutex;
use url::Url;

use crate::{admin::role::Role, db::access::MAX_USER_LEN};

use super::{FLOW_LIFETIME, KEYS_MIN_AGE, KEYS_TTL, METADATA_TTL, OidcConfig, http, jws};
use crate::random;

/// What the discovery document says, checked.
struct Metadata {
    authorization_endpoint: Url,
    token_endpoint: Url,
    jwks_uri: Url,
    userinfo_endpoint: Option<Url>,
    /// RFC 9207: the provider names itself in the callback, so another provider the
    /// browser was sent to can't pass its code off as this one's.
    iss_parameter: bool,
}

#[derive(Deserialize)]
struct Discovery {
    issuer: String,
    authorization_endpoint: String,
    token_endpoint: String,
    jwks_uri: String,
    userinfo_endpoint: Option<String>,
    code_challenge_methods_supported: Option<Vec<String>>,
    token_endpoint_auth_methods_supported: Option<Vec<String>>,
    #[serde(default)]
    authorization_response_iss_parameter_supported: bool,
}

impl Discovery {
    fn check(self, config: &OidcConfig) -> Result<Metadata> {
        ensure!(
            self.issuer == config.issuer,
            "the provider calls itself {:?}, not {:?}; set INNBY_OIDC_ISSUER to exactly that",
            self.issuer,
            config.issuer
        );
        if let Some(methods) = &self.code_challenge_methods_supported {
            ensure!(
                methods.iter().any(|m| m == "S256"),
                "the provider lacks PKCE with S256"
            );
        }
        // Absent means client_secret_basic, says OpenID Connect Discovery.
        if let Some(methods) = &self.token_endpoint_auth_methods_supported {
            ensure!(
                methods.iter().any(|m| m == "client_secret_basic"),
                "the provider lacks client_secret_basic, which Innby authenticates with"
            );
        }
        let url = |name: &str, value: &str| -> Result<Url> {
            let url: Url = value
                .parse()
                .with_context(|| format!("{name}: {value:?}"))?;
            http::check_url(&url).with_context(|| name.to_owned())?;
            Ok(url)
        };
        Ok(Metadata {
            authorization_endpoint: url("authorization_endpoint", &self.authorization_endpoint)?,
            token_endpoint: url("token_endpoint", &self.token_endpoint)?,
            jwks_uri: url("jwks_uri", &self.jwks_uri)?,
            userinfo_endpoint: self
                .userinfo_endpoint
                .map(|value| url("userinfo_endpoint", &value))
                .transpose()?,
            iss_parameter: self.authorization_response_iss_parameter_supported,
        })
    }
}

struct Fetched<T> {
    at: Instant,
    value: Arc<T>,
}

/// The provider: its settings, and what it published.
pub struct Provider {
    config: OidcConfig,
    metadata: Mutex<Option<Fetched<Metadata>>>,
    keys: Mutex<Option<Fetched<jws::JwkSet>>>,
    /// `KEYS_MIN_AGE`, but none in the tests.
    keys_min_age: Duration,
}

/// A login in progress, kept in a signed cookie in the host's browser.
#[derive(Debug, Serialize, Deserialize)]
pub struct Flow {
    state: String,
    nonce: String,
    /// The PKCE code verifier.
    verifier: String,
    /// Seconds since the epoch.
    exp: i64,
}

/// What the provider sends the browser back with.
#[derive(Debug, Default, Deserialize)]
pub struct Callback {
    pub(super) code: Option<String>,
    pub(super) state: Option<String>,
    pub(super) iss: Option<String>,
    pub(super) error: Option<String>,
}

/// A login the provider vouched for.
#[derive(Debug, PartialEq, Eq)]
pub struct Login {
    /// Who they are: the provider's `sub`, which the provider alone gives out and never
    /// gives anyone else, unlike a user name or address, which its users may be able to
    /// pick. An event's Access tab gives them a role by it.
    pub user: String,
    /// The name they sign with where others see it (`label`). Not who they are: it
    /// needn't be theirs alone.
    pub label: String,
    /// The highest role the provider lists for them, if it lists one.
    pub role: Option<Role>,
}

#[derive(Debug)]
pub enum LoginError {
    /// No login was started in this browser, or it took too long.
    Expired,
    /// The host said no at the provider.
    Cancelled,
    /// The provider knows the host, but lists no Innby role for them, and no event gives
    /// them one.
    NoRole { user: String },
    /// Something's wrong between Innby and the provider: for the log, so it's written
    /// from the provider's settings and its answers' codes, never from what the browser
    /// brought back or what the provider says of the person logging in.
    Failed(anyhow::Error),
}

impl From<anyhow::Error> for LoginError {
    fn from(err: anyhow::Error) -> Self {
        LoginError::Failed(err)
    }
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    token_type: String,
    id_token: Option<String>,
}

impl Provider {
    pub fn new(config: OidcConfig) -> Self {
        Self {
            config,
            metadata: Mutex::new(None),
            keys: Mutex::new(None),
            keys_min_age: KEYS_MIN_AGE,
        }
    }

    pub fn name(&self) -> &str {
        &self.config.name
    }

    async fn metadata(&self) -> Result<Arc<Metadata>> {
        let mut cached = self.metadata.lock().await;
        if let Some(fetched) = &*cached
            && fetched.at.elapsed() < METADATA_TTL
        {
            return Ok(Arc::clone(&fetched.value));
        }
        let fetch = async {
            let url = self.config.discovery()?;
            let response = http::get(&url, None).await?;
            ensure!(
                response.status == StatusCode::OK,
                "{url}: {}",
                response.status
            );
            response
                .json::<Discovery>()
                .with_context(|| url.to_string())?
                .check(&self.config)
        };
        match fetch.await {
            Ok(metadata) => {
                let value = Arc::new(metadata);
                *cached = Some(Fetched {
                    at: Instant::now(),
                    value: Arc::clone(&value),
                });
                Ok(value)
            }
            // A provider that's briefly away doesn't stop logins it already described.
            Err(err) => match &*cached {
                Some(fetched) => {
                    tracing::warn!("OIDC discovery failed, using what it said before: {err:#}");
                    Ok(Arc::clone(&fetched.value))
                }
                None => Err(err.context("OIDC discovery")),
            },
        }
    }

    /// The provider's keys; with `again`, fetched anew unless they just were.
    async fn keys(&self, metadata: &Metadata, again: bool) -> Result<Arc<jws::JwkSet>> {
        let mut cached = self.keys.lock().await;
        if let Some(fetched) = &*cached {
            let age = fetched.at.elapsed();
            if age < KEYS_TTL && !(again && age >= self.keys_min_age) {
                return Ok(Arc::clone(&fetched.value));
            }
        }
        let response = http::get(&metadata.jwks_uri, None).await?;
        ensure!(
            response.status == StatusCode::OK,
            "{}: {}",
            metadata.jwks_uri,
            response.status
        );
        let keys: jws::JwkSet = response.json().context("the provider's keys")?;
        let value = Arc::new(keys);
        *cached = Some(Fetched {
            at: Instant::now(),
            value: Arc::clone(&value),
        });
        Ok(value)
    }

    /// Where to send the browser, and the login to keep until it's back.
    pub async fn start(&self, now: Timestamp) -> Result<(Url, Flow)> {
        let metadata = self.metadata().await?;
        let flow = Flow {
            state: random::token(),
            nonce: random::token(),
            verifier: random::token(),
            exp: (now + FLOW_LIFETIME).as_second(),
        };
        let challenge = digest::digest(&digest::SHA256, flow.verifier.as_bytes());
        let mut url = metadata.authorization_endpoint.clone();
        url.query_pairs_mut()
            .append_pair("response_type", "code")
            .append_pair("client_id", &self.config.client_id)
            .append_pair("redirect_uri", self.config.redirect_uri.as_str())
            .append_pair("scope", &self.config.scopes)
            .append_pair("state", &flow.state)
            .append_pair("nonce", &flow.nonce)
            .append_pair("code_challenge", &URL_SAFE_NO_PAD.encode(challenge))
            .append_pair("code_challenge_method", "S256");
        Ok((url, flow))
    }

    /// Finishes the login the browser came back from.
    pub async fn finish(
        &self,
        flow: &Flow,
        callback: &Callback,
        now: Timestamp,
    ) -> Result<Login, LoginError> {
        let state_ok = callback
            .state
            .as_deref()
            .is_some_and(|state| state.as_bytes().ct_eq(flow.state.as_bytes()).into());
        if !state_ok || flow.exp <= now.as_second() {
            return Err(LoginError::Expired);
        }
        let metadata = self.metadata().await?;
        match &callback.iss {
            // Which one isn't said: the browser brings it, so it could be anything.
            Some(iss) if *iss != self.config.issuer => {
                return Err(anyhow!("the callback came from another issuer").into());
            }
            None if metadata.iss_parameter => {
                return Err(anyhow!("the callback lacks the iss parameter").into());
            }
            _ => {}
        }
        if let Some(error) = &callback.error {
            if error == "access_denied" {
                return Err(LoginError::Cancelled);
            }
            let error = http::error_code(error);
            return Err(anyhow!("the provider answered {error}; its own log says why").into());
        }
        let code = callback
            .code
            .as_deref()
            .ok_or_else(|| anyhow!("the callback has no code"))?;

        let response = http::post_form(
            &metadata.token_endpoint,
            (&self.config.client_id, &self.config.client_secret),
            &[
                ("grant_type", "authorization_code"),
                ("code", code),
                ("redirect_uri", self.config.redirect_uri.as_str()),
                ("code_verifier", &flow.verifier),
            ],
        )
        .await?;
        if response.status != StatusCode::OK {
            return Err(anyhow!("the token endpoint said {}", response.error()).into());
        }
        let tokens: TokenResponse = response.json().context("the token response")?;
        if !tokens.token_type.eq_ignore_ascii_case("Bearer") {
            return Err(anyhow!("token type {:?}, not Bearer", tokens.token_type).into());
        }
        let id_token = tokens
            .id_token
            .as_deref()
            .ok_or_else(|| anyhow!("no ID token; is openid among the scopes?"))?;

        let mut claims = self
            .check_id_token(&metadata, id_token, flow, &tokens.access_token, now)
            .await?;
        let lacks_roles = !claims.contains_key(&self.config.roles_claim);
        if (lacks_roles || full_name(&claims).is_none())
            && let Some(userinfo) = &metadata.userinfo_endpoint
        {
            match userinfo_claims(userinfo, &tokens.access_token, &claims).await {
                Ok(more) => {
                    for (name, value) in more {
                        claims.entry(name).or_insert(value);
                    }
                }
                Err(err) if lacks_roles => return Err(err.into()),
                // Only their name is missing, which nobody is turned away for.
                Err(err) => tracing::warn!("no name from the OIDC provider: {err:#}"),
            }
        }
        // By `sub` alone: a name or an address may be one its users can pick, as another
        // host's, and with it the roles an event gives that host.
        let user = claims
            .get("sub")
            .and_then(Value::as_str)
            .filter(|sub| is_name(sub))
            .ok_or_else(|| anyhow!("the ID token's sub is missing, or longer than Innby keeps"))?
            .to_owned();
        let label = label(&claims).unwrap_or_else(|| user.clone());
        let role = claims
            .get(&self.config.roles_claim)
            .and_then(Role::from_claim);
        Ok(Login { user, label, role })
    }

    async fn check_id_token(
        &self,
        metadata: &Metadata,
        id_token: &str,
        flow: &Flow,
        access_token: &str,
        now: Timestamp,
    ) -> Result<Map<String, Value>> {
        let keys = self.keys(metadata, false).await?;
        let verified = match jws::Token::parse(id_token)?.verify(&keys) {
            Err(jws::Error::UnknownKey) => {
                let keys = self.keys(metadata, true).await?;
                jws::Token::parse(id_token)?.verify(&keys)
            }
            verified => verified,
        }?;
        let expected = jws::Expected {
            issuer: &self.config.issuer,
            client_id: &self.config.client_id,
            nonce: &flow.nonce,
            access_token,
            now: now.as_second(),
        };
        Ok(verified.check(&expected)?)
    }
}

/// A claim's text, trimmed, if the database would keep it as a host's name.
fn text<'a>(claims: &'a Map<String, Value>, claim: &str) -> Option<&'a str> {
    let text = claims.get(claim)?.as_str()?.trim();
    is_name(text).then_some(text)
}

/// Their first and last name, from the standard claims of the `profile` scope: `name`, or
/// else what there is of `given_name` and `family_name`.
fn full_name(claims: &Map<String, Value>) -> Option<String> {
    if let Some(name) = text(claims, "name") {
        return Some(name.to_owned());
    }
    let parts: Vec<&str> = ["given_name", "family_name"]
        .into_iter()
        .filter_map(|claim| text(claims, claim))
        .collect();
    Some(parts.join(" ")).filter(|name| is_name(name))
}

/// The name a host signs with: their first and last, else their `preferred_username`,
/// else their `email`. None if the provider gives no name for them at all.
fn label(claims: &Map<String, Value>) -> Option<String> {
    full_name(claims).or_else(|| {
        ["preferred_username", "email"]
            .into_iter()
            .find_map(|claim| text(claims, claim))
            .map(str::to_owned)
    })
}

/// Whether the database keeps this as a host's name (`login_name_ok`).
fn is_name(name: &str) -> bool {
    (1..=MAX_USER_LEN).contains(&name.chars().count()) && !name.contains(char::is_control)
}

/// The userinfo claims, which must be about the same person as the ID token.
async fn userinfo_claims(
    url: &Url,
    access_token: &str,
    id_claims: &Map<String, Value>,
) -> Result<Map<String, Value>> {
    let response = http::get(url, Some(access_token)).await?;
    ensure!(
        response.status == StatusCode::OK,
        "userinfo said {}",
        response.error()
    );
    // What userinfo says is about a person, so the parser's words about it, which may
    // quote it, are left out.
    let claims: Map<String, Value> = response.json().map_err(|_| {
        anyhow!(
            "userinfo isn't a JSON object; if it's signed, set the client's \
             userinfo_signed_response_alg to none"
        )
    })?;
    if claims.get("sub") != id_claims.get("sub") {
        bail!("userinfo is about another sub than the ID token");
    }
    Ok(claims)
}

#[cfg(test)]
mod tests;
