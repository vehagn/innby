//! What a host may do in the admin UI. A user who logs in with a password has the role
//! the config gives them (the built-in user is an admin); a single sign-on user gets the
//! highest role their identity provider lists for Innby. Either may have none.
//!
//! - **viewer** sees the events, their headcounts, who's coming and the hosts' notes on
//!   them, and plays their minigames. Not the personal links, e-mail addresses or the guest
//!   export: those let you act as a guest.
//! - **organiser** also runs the event's message board, sends reminders, writes the notes
//!   on guests, and downloads the guest list without the links and addresses.
//! - **editor** runs events that exist: invites guests, makes group links, sends
//!   reminders, downloads the guest list, and changes an event's details and the style
//!   of its QR codes.
//! - **creator** also makes new events, typed, copied from another, or read from a file,
//!   and deletes the ones they made and gives roles for them.
//! - **admin** also deletes any event and gives roles for any, deletes scores in the
//!   minigames, makes password users, and picks the languages the site offers.
//!
//! A host's own role is for every event. An admin can give anyone a role for one event,
//! viewer, organiser or editor, by who they are (`Host::user`, `db::access`): on that event's pages,
//! and its guests' and groups', they have the higher of the two. A host without a role of
//! their own sees only the events they have one for.
//!
//! Routes are grouped by the role they need (see `admin::router`), and pages read the
//! role of the request from here to show only what it may use.

use std::sync::Arc;

use axum::{
    extract::{RawPathParams, Request, State},
    http::StatusCode,
    middleware::Next,
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

use super::lang;
use crate::{
    db::{
        access::{self, EventRole, Scope},
        admin_user::AccountCredential,
    },
    http::server_error,
    i18n::{Messages, fill},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Viewer,
    Organiser,
    Editor,
    Creator,
    Admin,
}

impl From<EventRole> for Role {
    fn from(role: EventRole) -> Self {
        match role {
            EventRole::Viewer => Role::Viewer,
            EventRole::Organiser => Role::Organiser,
            EventRole::Editor => Role::Editor,
        }
    }
}

/// Who a request is from.
#[derive(Debug, Clone)]
pub struct Host {
    /// Who they are, by which an event gives them a role: the user name they log in
    /// with a password by, or the provider's `sub` for a single sign-on login, which
    /// only the provider gives out.
    pub user: Arc<str>,
    /// The name they sign what others see with, such as a board post: their full name, if
    /// an admin or the provider gives them one, or else the name they log in with. It
    /// needn't be theirs alone, so nothing they may do goes by it.
    pub label: Arc<str>,
    /// Their role for every event, or on an event's pages, the higher of that and the
    /// event's for them.
    pub role: Option<Role>,
    /// On an event's pages, whether they made it, which lets a creator delete it and
    /// give roles for it.
    pub made_it: bool,
    /// Their password user's account identity, if they have an account page.
    pub credential: Option<AccountCredential>,
}

tokio::task_local! {
    static HOST: Host;
}

impl Host {
    pub fn new(user: &str, role: Option<Role>) -> Self {
        Self {
            user: Arc::from(user),
            label: Arc::from(user),
            role,
            made_it: false,
            credential: None,
        }
    }

    /// A host known by `user` who signs as `label`: a password user with a full name, or
    /// a single sign-on host, whose `user` is their `sub`.
    pub fn signing_as(user: &str, label: &str, role: Option<Role>) -> Self {
        Self {
            label: Arc::from(label),
            ..Self::new(user, role)
        }
    }

    /// Their label, for a row that keeps it beside their name: none when it's the same.
    pub fn stored_label(&self) -> Option<&str> {
        (self.label != self.user).then_some(&*self.label)
    }

    pub fn has_account(&self) -> bool {
        self.credential.is_some()
    }

    /// The host of the request being handled. Outside a login, nobody with no role.
    pub fn current() -> Host {
        HOST.try_with(Host::clone)
            .unwrap_or_else(|_| Host::new("", None))
    }

    /// Handles the request as this host.
    pub async fn scope<T>(self, future: impl Future<Output = T>) -> T {
        HOST.scope(self, future).await
    }
}

impl Role {
    pub const ALL: [Role; 5] = [
        Role::Viewer,
        Role::Organiser,
        Role::Editor,
        Role::Creator,
        Role::Admin,
    ];

    /// The name an identity provider lists, as in `innby: [editor]`, and the config.
    pub fn name(self) -> &'static str {
        match self {
            Role::Viewer => "viewer",
            Role::Organiser => "organiser",
            Role::Editor => "editor",
            Role::Creator => "creator",
            Role::Admin => "admin",
        }
    }

    pub fn from_name(name: &str) -> Option<Role> {
        Role::ALL.into_iter().find(|role| role.name() == name)
    }

    pub fn from_stored(name: Option<&str>) -> Option<Role> {
        name.and_then(Role::from_name)
    }

    /// How a host signs what guests see of them, such as a high score: their name
    /// (`Host::label`) and their role for the event, by its name, as "Hagen (Editor)", in
    /// the page's language; with a role Innby doesn't know, the name alone.
    pub fn signature(t: &Messages, name: &str, role: &str, full_name: bool) -> String {
        let name = Role::signed_name(name, full_name);
        match Role::from_name(role) {
            Some(role) => fill(
                &t.host_signed,
                &[("name", &name), ("role", &t.admin.role_name(role))],
            ),
            None => name.to_owned(),
        }
    }

    /// The name a host signs with: whole for hosts (`full_name`), and for guests only up
    /// to an `@`, since an identity provider may name its users by their address, which
    /// isn't for everyone invited.
    pub fn signed_name(name: &str, full_name: bool) -> &str {
        match full_name {
            true => name,
            false => name.split_once('@').map_or(name, |(local, _)| local),
        }
    }

    /// The role of the request being handled, if it has one.
    pub fn current() -> Option<Role> {
        HOST.try_with(|host| host.role).ok().flatten()
    }

    /// Whether the request may run an event's message board, send reminders, write notes on
    /// its guests and download its guest list.
    pub fn can_organise() -> bool {
        Role::current() >= Some(Role::Organiser)
    }

    /// Whether the request may change an event's guests, links and details.
    pub fn can_edit() -> bool {
        Role::current() >= Some(Role::Editor)
    }

    /// Whether the request may make new events.
    pub fn can_create() -> bool {
        Role::current() >= Some(Role::Creator)
    }

    /// Whether the request may delete the event it's about and give roles for it: an
    /// admin may for any event, a creator for those they made.
    pub fn can_manage_event() -> bool {
        let host = Host::current();
        host.role >= Some(Role::Admin) || (host.role >= Some(Role::Creator) && host.made_it)
    }

    /// Whether the request may delete any event, give roles for any, delete scores, make
    /// users and pick the site's languages.
    pub fn is_admin() -> bool {
        Role::current() >= Some(Role::Admin)
    }

    /// The highest role among a claim's values: a list of names or a single one.
    /// Names Innby doesn't know are ignored, so the same claim can serve other apps.
    pub fn from_claim(claim: &serde_json::Value) -> Option<Role> {
        let names: Vec<&str> = match claim {
            serde_json::Value::String(name) => vec![name.as_str()],
            serde_json::Value::Array(names) => {
                names.iter().filter_map(serde_json::Value::as_str).collect()
            }
            _ => Vec::new(),
        };
        Role::ALL
            .into_iter()
            .rev()
            .find(|role| names.contains(&role.name()))
    }
}

/// Middleware for every page behind the login: on a page about an event, or about one
/// of its guests or groups, the host has the higher of their own role and the one the
/// event gives them. The path's parameter says which it's about (see `paths`).
pub async fn for_event(
    State(db): State<PgPool>,
    params: RawPathParams,
    request: Request,
    next: Next,
) -> Response {
    let host = Host::current();
    let id = |name: &str| {
        params
            .iter()
            .find(|(key, _)| *key == name)
            .and_then(|(_, value)| value.parse::<Uuid>().ok())
    };
    let event = id("event");
    let scope = (event.map(Scope::Event))
        .or_else(|| id("guest").map(Scope::Guest))
        .or_else(|| id("group").map(Scope::Group));
    let Some(scope) = scope else {
        return next.run(request).await;
    };
    // No event gives more than an editor's role, and only a creator's own events give
    // them more than they have.
    let given = async {
        let given = match host.role < Some(Role::Editor) {
            true => access::role(&db, scope, &host.user).await?,
            false => None,
        };
        let made_it = match (event, host.role) {
            (Some(event), Some(Role::Creator)) => access::made(&db, event, &host.user).await?,
            _ => false,
        };
        Ok::<_, sqlx::Error>((given, made_it))
    };
    match given.await {
        Ok((given, made_it)) => {
            let role = host.role.max(given.map(Role::from));
            Host {
                role,
                made_it,
                ..host
            }
            .scope(next.run(request))
            .await
        }
        Err(err) => server_error(err),
    }
}

/// Middleware for routes that need a viewer.
pub async fn viewer(request: Request, next: Next) -> Response {
    require(Role::Viewer, request, next).await
}

/// Middleware for routes that need an organiser.
pub async fn organiser(request: Request, next: Next) -> Response {
    require(Role::Organiser, request, next).await
}

/// Middleware for routes that need an editor.
pub async fn editor(request: Request, next: Next) -> Response {
    require(Role::Editor, request, next).await
}

/// Middleware for routes that need a creator.
pub async fn creator(request: Request, next: Next) -> Response {
    require(Role::Creator, request, next).await
}

/// Middleware for an event's routes that need an admin, or the creator who made it.
pub async fn event_manager(request: Request, next: Next) -> Response {
    if Role::can_manage_event() {
        next.run(request).await
    } else {
        (StatusCode::FORBIDDEN, lang::text().forbidden.as_str()).into_response()
    }
}

/// Middleware for routes that need an admin.
pub async fn admin(request: Request, next: Next) -> Response {
    require(Role::Admin, request, next).await
}

async fn require(role: Role, request: Request, next: Next) -> Response {
    if Role::current() >= Some(role) {
        next.run(request).await
    } else {
        (StatusCode::FORBIDDEN, lang::text().forbidden.as_str()).into_response()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn takes_the_highest_role_it_knows() {
        assert_eq!(
            Role::from_claim(&json!(["viewer", "admin"])),
            Some(Role::Admin)
        );
        assert_eq!(
            Role::from_claim(&json!(["editor", "owner"])),
            Some(Role::Editor)
        );
        assert_eq!(Role::from_claim(&json!("viewer")), Some(Role::Viewer));
        // Exact names only.
        assert_eq!(Role::from_claim(&json!(["Admin", "admins"])), None);
        assert_eq!(Role::from_claim(&json!([])), None);
        assert_eq!(Role::from_claim(&json!({ "admin": true })), None);
        assert_eq!(Role::from_claim(&json!(null)), None);
    }

    #[tokio::test]
    async fn a_creator_makes_events_but_is_no_admin() {
        assert!(Role::Editor < Role::Creator && Role::Creator < Role::Admin);
        assert_eq!(Role::from_name("creator"), Some(Role::Creator));
        assert_eq!(
            Role::from_claim(&json!(["editor", "creator"])),
            Some(Role::Creator)
        );
        Host::new("ola", Some(Role::Creator))
            .scope(async {
                assert!(Role::can_edit() && Role::can_create());
                assert!(!Role::is_admin());
            })
            .await;
    }

    #[tokio::test]
    async fn the_role_lasts_for_the_request() {
        assert_eq!(Role::current(), None);
        Host::new("ola", Some(Role::Editor))
            .scope(async {
                assert!(Role::can_edit());
                assert!(!Role::can_create() && !Role::is_admin());
                assert_eq!(&*Host::current().user, "ola");
            })
            .await;
    }
}
