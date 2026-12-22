//! `/login/oidc`, which sends the browser to the provider, and the callback it comes back
//! to.

use std::{collections::HashMap, sync::Arc};

use axum::{
    extract::{Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{AppendHeaders, IntoResponse, Redirect, Response},
};
use jiff::{SignedDuration, Timestamp};

use super::{Callback, FLOW_COOKIE, FLOW_LIFETIME, Flow, LoginError, Provider};
use crate::{
    admin::{
        auth::{self, Auth},
        lang,
        role::Role,
    },
    cause::Cause,
    http::cookie,
    i18n::fill,
    paths,
};

/// `/login/oidc`: off to the provider.
pub async fn start(State(auth): State<Arc<Auth>>) -> Response {
    let Some(provider) = auth.oidc() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    match provider.start(Timestamp::now()).await {
        Ok((url, flow)) => {
            let sealed = auth.seal(
                FLOW_COOKIE,
                &serde_json::to_vec(&flow).expect("flows serialize"),
            );
            let cookie = auth.cookie(FLOW_COOKIE, &sealed, FLOW_LIFETIME);
            (
                AppendHeaders([(header::SET_COOKIE, cookie)]),
                Redirect::to(url.as_str()),
            )
                .into_response()
        }
        Err(err) => {
            tracing::error!("OIDC login couldn't start: {err:#}");
            failed(&auth, provider).await
        }
    }
}

/// `/login/oidc/callback`: back from the provider.
pub async fn callback(
    State(auth): State<Arc<Auth>>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let Some(provider) = auth.oidc() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let field = |name: &str| query.get(name).cloned();
    let callback = Callback {
        code: field("code"),
        state: field("state"),
        iss: field("iss"),
        error: field("error"),
    };
    let clear = auth.cookie(FLOW_COOKIE, "", SignedDuration::ZERO);
    let flow = cookie::get(&headers, FLOW_COOKIE)
        .and_then(|sealed| auth.open(FLOW_COOKIE, sealed))
        .and_then(|json| serde_json::from_slice::<Flow>(&json).ok());
    let result = match &flow {
        Some(flow) => provider.finish(flow, &callback, Timestamp::now()).await,
        None => Err(LoginError::Expired),
    };
    // The provider may know many people Innby doesn't: one with no role there gets in
    // only if an event gives them one. A `sub` that's a password user's name would be
    // given that user's roles for events, so it's turned away until one is renamed.
    let result = match result {
        Ok(login) => match admits(&auth, &login).await {
            Ok(Admitted::Yes) => match auth.start_oidc_session(&login).await {
                Ok(cookie) => Ok((login.role, cookie)),
                Err(err) => Err(failure(&err)),
            },
            Ok(Admitted::NoRole) => Err(LoginError::NoRole { user: login.user }),
            Ok(Admitted::PasswordUser) => Err(LoginError::Failed(anyhow::anyhow!(
                "the provider's sub for this host is a password user's name"
            ))),
            Err(err) => Err(failure(&err)),
        },
        Err(err) => Err(err),
    };
    let text = lang::text();
    let mut response = match result {
        Ok((role, cookie)) => {
            tracing::info!(
                role = role.map_or("none", Role::name),
                "host logged in through OIDC"
            );
            let home = Redirect::to(&paths::admin(paths::HOME));
            (AppendHeaders([(header::SET_COOKIE, cookie)]), home).into_response()
        }
        Err(LoginError::Expired) => {
            tracing::warn!("OIDC callback without a login in progress, or a stale one");
            auth::login_error(&auth, StatusCode::BAD_REQUEST, text.login_expired.clone()).await
        }
        Err(LoginError::Cancelled) => {
            auth::login_error(
                &auth,
                StatusCode::UNAUTHORIZED,
                text.login_cancelled.clone(),
            )
            .await
        }
        Err(LoginError::NoRole { user }) => {
            tracing::warn!("OIDC login without an Innby role");
            let message = fill(
                &text.no_role,
                &[("name", &provider.name()), ("user", &user)],
            );
            auth::login_error(&auth, StatusCode::FORBIDDEN, message).await
        }
        Err(LoginError::Failed(err)) => {
            tracing::error!("OIDC login failed: {err:#}");
            failed(&auth, provider).await
        }
    };
    response.headers_mut().append(header::SET_COOKIE, clear);
    response
}

/// The database's failure, said as any is: by its kind.
fn failure(err: &sqlx::Error) -> LoginError {
    LoginError::Failed(anyhow::Error::msg(Cause::from(err)))
}

enum Admitted {
    Yes,
    NoRole,
    PasswordUser,
}

async fn admits(auth: &Auth, login: &super::Login) -> sqlx::Result<Admitted> {
    if auth.is_password_user(&login.user).await? {
        Ok(Admitted::PasswordUser)
    } else if auth.admits(&login.user, login.role).await? {
        Ok(Admitted::Yes)
    } else {
        Ok(Admitted::NoRole)
    }
}

async fn failed(auth: &Auth, provider: &Provider) -> Response {
    let message = fill(&lang::text().login_failed, &[("name", &provider.name())]);
    auth::login_error(auth, StatusCode::BAD_GATEWAY, message).await
}
