//! The Users tab, for admins: the password users the admin UI makes, beside the config's,
//! which it shows but can't change. An admin gives each a role, or none, and a first
//! password, or an e-mail address to mail them a link to set one themselves (see
//! `auth::reset`), and their first and last name, if they like; later a new name, role,
//! address or password, a link to set one, or deletes them. A new password or a deletion
//! logs them out everywhere (see `auth`). Of themselves, an admin can change only the
//! name here, so they can't lock themselves out; they have their account page. The name
//! is how others see them, so it's for admins alone to give: nobody can take another's.

use askama::Template;
use axum::{
    Form,
    extract::{Path, Query, State},
    response::Response,
};
use serde::Deserialize;

use super::{
    forms::{DeleteForm, SavedQuery},
    lang,
    page::{AdminState, PageError, saved, saved_to},
    role::{Host, Role},
};
use crate::{
    config::{MAX_USER_LEN, valid_user_name},
    db::{
        admin_user::{self, AdminUser, Taken},
        outbox,
        rsvp::{NameKind, normalize_email, normalize_name},
    },
    http::{render_form, server_error},
    i18n::{fill, filled},
    paths,
};

/// The shortest and longest password the admin UI sets.
const PASSWORD_LEN: std::ops::RangeInclusive<usize> = 10..=200;

/// A user as the pages show them.
pub(super) struct UserRow {
    pub(super) name: String,
    pub(super) full_name: Option<String>,
    pub(super) role: Option<Role>,
    pub(super) path: String,
    pub(super) email: Option<String>,
    /// Whether they have a password yet.
    pub(super) password: bool,
}

impl UserRow {
    fn new(name: &str, role: Option<Role>) -> Self {
        Self {
            name: name.to_owned(),
            full_name: None,
            role,
            path: paths::admin(&paths::path(paths::USER, name)),
            email: None,
            password: true,
        }
    }

    fn stored(user: &AdminUser) -> Self {
        Self {
            full_name: user.full_name.clone(),
            email: user.email.clone(),
            password: user.password_hash.is_some(),
            ..Self::new(&user.name, Role::from_stored(user.role.as_deref()))
        }
    }
}

/// A role in a form: its code, its name, and whether it's ticked.
pub(super) struct RoleChoice {
    pub(super) code: &'static str,
    pub(super) name: &'static str,
    pub(super) checked: bool,
}

fn role_choices(current: &str) -> Vec<RoleChoice> {
    let mut choices: Vec<_> = Role::ALL
        .into_iter()
        .rev()
        .map(|role| RoleChoice {
            code: role.name(),
            name: role_name(&Some(role)),
            checked: role.name() == current,
        })
        .collect();
    choices.push(RoleChoice {
        code: "none",
        name: role_name(&None),
        checked: current == "none",
    });
    choices
}

/// A role's name in the page's language.
pub fn role_name(role: &Option<Role>) -> &'static str {
    let text = lang::text();
    role.map_or(&text.role_none, |role| text.role_name(role))
}

#[derive(Template)]
#[template(path = "admin/users.html")]
struct UsersPage {
    users: Vec<UserRow>,
    from_config: Vec<UserRow>,
    /// The new user's form, kept when it needs fixing.
    name: String,
    full_name: String,
    email: String,
    roles: Vec<RoleChoice>,
    notice: Option<String>,
    error: Option<String>,
}

async fn users_page(
    state: &AdminState,
    form: NewUser,
    notice: Option<String>,
    error: Option<String>,
) -> Result<Response, PageError> {
    let users = admin_user::list(&state.db).await?;
    let needs_fixing = error.is_some();
    let page = UsersPage {
        users: users.iter().map(UserRow::stored).collect(),
        from_config: state
            .auth
            .config_users()
            .iter()
            .map(|login| UserRow::new(&login.user, login.role))
            .collect(),
        roles: role_choices(&form.role),
        name: form.name,
        full_name: form.full_name,
        email: form.email,
        notice,
        error,
    };
    Ok(render_form(page, needs_fixing))
}

#[derive(Deserialize)]
pub(super) struct NewUser {
    name: String,
    #[serde(default)]
    full_name: String,
    role: String,
    #[serde(default)]
    password: String,
    #[serde(default)]
    email: String,
}

/// An address as a form sends it: none if it's empty, or what's wrong with it.
fn email_from(typed: &str) -> Result<Option<String>, String> {
    match typed.trim() {
        "" => Ok(None),
        typed => normalize_email(typed)
            .map(Some)
            .ok_or_else(|| lang::text().error_email.clone()),
    }
}

/// A first and last name as a form sends it: none if it's empty, or what's wrong with it.
/// It may hold what a guest's may, since it shows beside theirs.
fn full_name_from(typed: &str) -> Result<Option<String>, String> {
    match typed.trim() {
        "" => Ok(None),
        typed => normalize_name(typed, NameKind::Person)
            .map(Some)
            .ok_or_else(|| lang::text().error_name.clone()),
    }
}

/// The role as stored, or what's wrong with it.
fn role_from(form: &str) -> Result<Option<&'static str>, String> {
    match form {
        "none" => Ok(None),
        role => Role::from_name(role)
            .map(|role| Some(role.name()))
            .ok_or_else(|| lang::text().error_role.clone()),
    }
}

pub(super) fn check_password(password: &str) -> Result<(), String> {
    if PASSWORD_LEN.contains(&password.chars().count()) {
        Ok(())
    } else {
        let text = &lang::text().error_password;
        Err(fill(
            text,
            &[("min", PASSWORD_LEN.start()), ("max", PASSWORD_LEN.end())],
        ))
    }
}

/// The users, and the form for a new one.
pub(super) async fn list(
    State(state): State<AdminState>,
    Query(query): Query<SavedQuery>,
) -> Result<Response, PageError> {
    let blank = NewUser {
        name: String::new(),
        full_name: String::new(),
        role: "editor".into(),
        password: String::new(),
        email: String::new(),
    };
    let notice = query.saved.map(|_| lang::text().saved.clone());
    users_page(&state, blank, notice, None).await
}

/// Makes a user, with a role, and a first password or an address to mail them a link to
/// set one, or both.
pub(super) async fn create(
    State(state): State<AdminState>,
    Form(form): Form<NewUser>,
) -> Result<Response, PageError> {
    let text = lang::text();
    let name = form.name.trim().to_owned();
    let checked = if !valid_user_name(&name) {
        Err(fill(&text.error_new_user_name, &[("max", &MAX_USER_LEN)]))
    } else if state
        .auth
        .config_users()
        .iter()
        .any(|login| login.user == name)
    {
        Err(filled(&text.error_user_taken, "name", &name))
    } else {
        role_from(&form.role).and_then(|role| {
            let full_name = full_name_from(&form.full_name)?;
            let email = email_from(&form.email)?;
            match (form.password.is_empty(), &email) {
                (true, None) => Err(text.error_password_or_email.clone()),
                (true, Some(_)) => Ok((role, full_name, email)),
                (false, _) => check_password(&form.password).map(|()| (role, full_name, email)),
            }
        })
    };
    let (role, full_name, email) = match checked {
        Ok(checked) => checked,
        Err(error) => return users_page(&state, form, None, Some(error)).await,
    };
    let hash = match form.password.is_empty() {
        true => None,
        false => match state.auth.hash(form.password.clone()).await {
            Ok(hash) => Some(hash),
            Err(err) => return Ok(server_error(err)),
        },
    };
    let mut tx = state.db.begin().await?;
    let made = admin_user::create(&mut *tx, &name, role, hash.as_deref(), email.as_deref()).await?;
    if let Err(taken) = made {
        let error = match taken {
            Taken::Name => filled(&text.error_user_taken, "name", &name),
            Taken::Email => text.error_email_taken.clone(),
        };
        return users_page(&state, form, None, Some(error)).await;
    }
    if full_name.is_some() {
        admin_user::set_full_name(&mut tx, &name, full_name.as_deref()).await?;
    }
    // Without a password, a link to set one, in the language they were made in.
    if hash.is_none() {
        outbox::enqueue_for_host(&mut *tx, &name, outbox::Kind::PasswordSet, lang::current())
            .await?;
    }
    tx.commit().await?;
    tracing::info!("admin user created");
    Ok(saved(paths::USER, &name))
}

#[derive(Template)]
#[template(path = "admin/user.html")]
struct UserPage {
    user: UserRow,
    roles: Vec<RoleChoice>,
    /// Whether it's the admin looking, who can change only their name here.
    yourself: bool,
    links: UserLinks,
    notice: Option<String>,
    error: Option<String>,
}

struct UserLinks {
    page: String,
    delete: String,
}

async fn user_page(
    state: &AdminState,
    name: &str,
    notice: Option<String>,
    error: Option<String>,
) -> Result<Response, PageError> {
    let user = admin_user::find(&state.db, name)
        .await?
        .ok_or(PageError::Missing)?;
    let needs_fixing = error.is_some();
    let row = UserRow::stored(&user);
    let page = UserPage {
        roles: role_choices(row.role.map_or("none", Role::name)),
        user: row,
        yourself: *Host::current().user == user.name,
        links: UserLinks {
            page: paths::admin(&paths::path(paths::USER, name)),
            delete: paths::admin(&paths::path(paths::USER_DELETE, name)),
        },
        notice,
        error,
    };
    Ok(render_form(page, needs_fixing))
}

pub(super) async fn show(
    State(state): State<AdminState>,
    Path(name): Path<String>,
    Query(query): Query<SavedQuery>,
) -> Result<Response, PageError> {
    let notice = query.saved.map(|_| lang::text().saved.clone());
    user_page(&state, &name, notice, None).await
}

/// A user's new name, role, password or address, or a link to set a password: whichever
/// the form sends.
#[derive(Deserialize)]
pub(super) struct EditUser {
    full_name: Option<String>,
    role: Option<String>,
    password: Option<String>,
    email: Option<String>,
    send_link: Option<String>,
}

pub(super) async fn edit(
    State(state): State<AdminState>,
    Path(name): Path<String>,
    Form(form): Form<EditUser>,
) -> Result<Response, PageError> {
    if let Some(typed) = form.full_name {
        let full_name = match full_name_from(&typed) {
            Ok(full_name) => full_name,
            Err(error) => return user_page(&state, &name, None, Some(error)).await,
        };
        let mut db = state.db.acquire().await?;
        if !admin_user::set_full_name(&mut db, &name, full_name.as_deref()).await? {
            return Err(PageError::Missing);
        }
        tracing::info!("admin user's name changed");
        return Ok(saved(paths::USER, &name));
    }
    if *Host::current().user == name {
        let error = lang::text().error_yourself.clone();
        return user_page(&state, &name, None, Some(error)).await;
    }
    if let Some(typed) = form.email {
        let email = match email_from(&typed) {
            Ok(email) => email,
            Err(error) => return user_page(&state, &name, None, Some(error)).await,
        };
        return match admin_user::set_email(&state.db, &name, email.as_deref()).await? {
            Ok(true) => {
                tracing::info!("admin user's address changed");
                Ok(saved(paths::USER, &name))
            }
            Ok(false) => Err(PageError::Missing),
            Err(_) => {
                let error = lang::text().error_email_taken.clone();
                user_page(&state, &name, None, Some(error)).await
            }
        };
    }
    if form.send_link.is_some() {
        let user = admin_user::find(&state.db, &name)
            .await?
            .ok_or(PageError::Missing)?;
        // A first password's link works for longer.
        let kind = match user.password_hash {
            Some(_) => outbox::Kind::PasswordReset,
            None => outbox::Kind::PasswordSet,
        };
        if user.email.is_some() {
            outbox::enqueue_for_host(&state.db, &name, kind, lang::current()).await?;
            tracing::info!("password link sent for an admin user");
        }
        let notice = Some(lang::text().password_link_sent.clone());
        return user_page(&state, &name, notice, None).await;
    }
    let changed = match (form.role, form.password) {
        (Some(role), _) => match role_from(&role) {
            Ok(role) => admin_user::set_role(&state.db, &name, role).await?,
            Err(error) => return user_page(&state, &name, None, Some(error)).await,
        },
        (None, Some(password)) => {
            if let Err(error) = check_password(&password) {
                return user_page(&state, &name, None, Some(error)).await;
            }
            let user = admin_user::find(&state.db, &name)
                .await?
                .ok_or(PageError::Missing)?;
            let hash = match state.auth.hash(password).await {
                Ok(hash) => hash,
                Err(err) => return Ok(server_error(err)),
            };
            // To the account found, which the name may no longer be once it's hashed.
            admin_user::set_password(&state.db, user.id, &hash)
                .await?
                .is_some()
        }
        (None, None) => return user_page(&state, &name, None, None).await,
    };
    if !changed {
        return Err(PageError::Missing);
    }
    tracing::info!("admin user changed");
    Ok(saved(paths::USER, &name))
}

pub(super) async fn delete(
    State(state): State<AdminState>,
    Path(name): Path<String>,
    Form(form): Form<DeleteForm>,
) -> Result<Response, PageError> {
    let text = lang::text();
    if *Host::current().user == name {
        return user_page(&state, &name, None, Some(text.error_yourself.clone())).await;
    }
    if form.confirm.is_none() {
        let error = text.error_confirm_delete.clone();
        return user_page(&state, &name, None, Some(error)).await;
    }
    if !admin_user::delete(&state.db, &name).await? {
        return Err(PageError::Missing);
    }
    tracing::info!("admin user deleted");
    Ok(saved_to(paths::USERS))
}
