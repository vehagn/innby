//! Hosts who log in with a password, made by an admin in the admin UI (`admin::users`),
//! beside those in the config. Their role is read on each request, so a new one counts
//! at once; their UUID and password version bind sessions and links to this account and
//! credential. The UUID is deleted with the account. One may have an e-mail address, for
//! a link to set a password, and have none until they set one from the first such link.
//! One may have a full name too, which others see in place of the name they log in with;
//! it's never who they are.

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use sqlx::{Connection, PgConnection, PgExecutor, PgPool};
use uuid::Uuid;

/// Which account, and which of its passwords: what a session or a link is good for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccountCredential {
    pub id: Uuid,
    pub version: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminUser {
    pub id: Uuid,
    pub name: String,
    /// `admin`, `creator`, `editor`, `organiser` or `viewer`, or none of their own.
    pub role: Option<String>,
    /// None until they set one from a link.
    pub password_hash: Option<String>,
    pub version: i32,
    pub created_at: Timestamp,
    pub email: Option<String>,
    /// First and last name, as others see them. None shows `name`.
    pub full_name: Option<String>,
}

impl AdminUser {
    pub fn credential(&self) -> AccountCredential {
        AccountCredential {
            id: self.id,
            version: self.version,
        }
    }
}

/// Why a user couldn't be made or changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Taken {
    Name,
    Email,
}

/// Whether a database error is a unique index's, and which. The queries look before they
/// write, so this is only for two hosts taking one address at the same moment: an error
/// is logged by Postgres too, whose own log would quote the address.
fn taken(err: &sqlx::Error) -> Option<Taken> {
    let err = err.as_database_error()?;
    match err.constraint()? {
        "admin_user_pkey" => Some(Taken::Name),
        "admin_user_email_key" => Some(Taken::Email),
        _ => None,
    }
}

pub async fn list(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<AdminUser>> {
    sqlx::query_as!(
        AdminUser,
        "select id, name, role, password_hash, version, created_at, email, full_name
         from admin_user order by name"
    )
    .fetch_all(db)
    .await
}

pub async fn find(db: impl PgExecutor<'_>, name: &str) -> sqlx::Result<Option<AdminUser>> {
    sqlx::query_as!(
        AdminUser,
        "select id, name, role, password_hash, version, created_at, email, full_name
         from admin_user where name = $1",
        name
    )
    .fetch_optional(db)
    .await
}

/// The user with this name, or else this address, as someone asking for a new password
/// types either.
pub async fn find_by_name_or_email(
    db: impl PgExecutor<'_>,
    typed: &str,
) -> sqlx::Result<Option<AdminUser>> {
    sqlx::query_as!(
        AdminUser,
        "select id, name, role, password_hash, version, created_at, email, full_name
         from admin_user
         where name = $1 or email = lower($1)
         order by name = $1 desc limit 1",
        typed
    )
    .fetch_optional(db)
    .await
}

/// Whether anyone may log in with a password from the database.
pub async fn any(db: impl PgExecutor<'_>) -> sqlx::Result<bool> {
    sqlx::query_scalar!(r#"select exists (select from admin_user) as "any!""#)
        .fetch_one(db)
        .await
}

/// Makes a user, with a password, or an address for a link to set one, or both.
/// `email` is normalised (`rsvp::normalize_email`). They have no full name until
/// `set_full_name` gives them one.
pub async fn create(
    db: impl PgExecutor<'_>,
    name: &str,
    role: Option<&str>,
    password_hash: Option<&str>,
    email: Option<&str>,
) -> sqlx::Result<Result<(), Taken>> {
    let done = sqlx::query!(
        r#"
        with made as (
            insert into admin_user (name, role, password_hash, email) values ($1, $2, $3, $4)
            on conflict do nothing
            returning 1
        )
        select exists (select from made) as "made!",
            exists (select from admin_user where name = $1) as "name_taken!"
        "#,
        name,
        role,
        password_hash,
        email,
    )
    .fetch_one(db)
    .await?;
    Ok(match (done.made, done.name_taken) {
        (true, _) => Ok(()),
        (false, true) => Err(Taken::Name),
        (false, false) => Err(Taken::Email),
    })
}

/// Sets or clears the user's address, normalised. Returns whether there's such a user,
/// or that another has the address.
pub async fn set_email(
    db: impl PgExecutor<'_>,
    name: &str,
    email: Option<&str>,
) -> sqlx::Result<Result<bool, Taken>> {
    let result = sqlx::query!(
        r#"
        with other as (select from admin_user where email = $2 and name <> $1),
            done as (
                update admin_user set email = $2
                where name = $1 and not exists (select from other)
                returning 1
            )
        select exists (select from other) as "taken!", exists (select from done) as "done!"
        "#,
        name,
        email
    )
    .fetch_one(db)
    .await;
    match result {
        Ok(row) if row.taken => Ok(Err(Taken::Email)),
        Ok(row) => Ok(Ok(row.done)),
        Err(err) => taken(&err).map(Err).ok_or(err),
    }
}

/// Sets the address only for the account credential that authenticated the request.
pub async fn set_email_for_account(
    db: impl PgExecutor<'_>,
    expected: AccountCredential,
    email: Option<&str>,
) -> sqlx::Result<Result<bool, Taken>> {
    let result = sqlx::query!(
        r#"
        with other as (select from admin_user where email = $3 and id <> $1),
            done as (
                update admin_user set email = $3
                where id = $1 and version = $2 and not exists (select from other)
                returning 1
            )
        select exists (select from other) as "taken!", exists (select from done) as "done!"
        "#,
        expected.id,
        expected.version,
        email
    )
    .fetch_one(db)
    .await;
    match result {
        Ok(row) if row.taken => Ok(Err(Taken::Email)),
        Ok(row) => Ok(Ok(row.done)),
        Err(err) => taken(&err).map(Err).ok_or(err),
    }
}

/// Sets or clears the user's full name, normalised (`rsvp::normalize_name`), on what
/// they've signed too. Returns whether there's such a user.
pub async fn set_full_name(
    db: &mut PgConnection,
    name: &str,
    full_name: Option<&str>,
) -> sqlx::Result<bool> {
    let mut tx = db.begin().await?;
    let result = sqlx::query!(
        "update admin_user set full_name = $2 where name = $1",
        name,
        full_name
    )
    .execute(&mut *tx)
    .await?;
    let found = result.rows_affected() == 1;
    if found {
        sign_as(&mut *tx, name, full_name).await?;
    }
    tx.commit().await?;
    Ok(found)
}

/// Signs what a host has written and scored with the name they have now, so that others
/// see one name for them, and a wrong one is put right everywhere. `user` is who they
/// are, however they log in (`admin::role::Host::user`), and `label` the name others see,
/// or None for `user` itself. What an earlier account of the same name signed is someone
/// else's, and stays as it is: `delete` sets it aside now, but up to v0.14.2 left it by
/// that name, so it's told by its age. Ids are UUIDv7, which sort by when they were made.
pub async fn sign_as(db: impl PgExecutor<'_>, user: &str, label: Option<&str>) -> sqlx::Result<()> {
    sqlx::query!(
        "with since as (
             select coalesce((select id from admin_user where name = $1),
                             '00000000-0000-0000-0000-000000000000') as id
         ), posts as (
             update board_post p set host_label = $2 from since
             where p.host_name = $1 and p.id > since.id and p.host_label is distinct from $2
         )
         update game_host h set host_label = $2 from since
         where h.host_name = $1 and h.id > since.id and h.host_label is distinct from $2",
        user,
        label
    )
    .execute(db)
    .await
    .map(drop)
}

pub async fn set_role(
    db: impl PgExecutor<'_>,
    name: &str,
    role: Option<&str>,
) -> sqlx::Result<bool> {
    let result = sqlx::query!(
        "update admin_user set role = $2 where name = $1",
        name,
        role
    )
    .execute(db)
    .await?;
    Ok(result.rows_affected() == 1)
}

/// An admin's new password for an account, whatever its password is by now: it rests on
/// nobody's knowing the old one, so it can't be out of date. None if the account is
/// gone, even if another has its name.
pub async fn set_password(
    db: impl PgExecutor<'_>,
    account: Uuid,
    password_hash: &str,
) -> sqlx::Result<Option<AccountCredential>> {
    sqlx::query_as!(
        AccountCredential,
        "update admin_user set password_hash = $2, version = version + 1
         where id = $1
         returning id, version",
        account,
        password_hash,
    )
    .fetch_optional(db)
    .await
}

/// Changes a password if the account and version are still those verified by the caller.
pub async fn change_password(
    db: impl PgExecutor<'_>,
    expected: AccountCredential,
    password_hash: &str,
) -> sqlx::Result<Option<AccountCredential>> {
    sqlx::query_as!(
        AccountCredential,
        "update admin_user set password_hash = $3, version = version + 1
         where id = $1 and version = $2
         returning id, version",
        expected.id,
        expected.version,
        password_hash,
    )
    .fetch_optional(db)
    .await
}

/// Consumes a verified, unexpired reset link if the account still has its signed address
/// and credential. The update both establishes and returns the new credential.
pub async fn consume_password_reset(
    db: impl PgExecutor<'_>,
    expected: AccountCredential,
    email: &str,
    expires_at: Timestamp,
    password_hash: &str,
) -> sqlx::Result<Option<AccountCredential>> {
    sqlx::query_as!(
        AccountCredential,
        "update admin_user set password_hash = $5, version = version + 1
         where id = $1 and version = $2 and email = $3 and $4 > clock_timestamp()
         returning id, version",
        expected.id,
        expected.version,
        email,
        expires_at.to_sqlx(),
        password_hash,
    )
    .fetch_optional(db)
    .await
}

/// Deletes the user, the roles events gave them by name, and their name on the events
/// they made, none of which another login of the same name may inherit. Nor may it what
/// they leave on the events' boards and high scores, which stays, signed as it was, but
/// belongs to a name no one can log in with.
pub async fn delete(db: &PgPool, name: &str) -> sqlx::Result<bool> {
    let mut tx = db.begin().await?;
    sqlx::query!("delete from event_access where user_name = $1", name)
        .execute(&mut *tx)
        .await?;
    sqlx::query!(
        "update event set created_by = null where created_by = $1",
        name
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "with posts as (
             update board_post
             set host_label = coalesce(host_label, host_name),
                 host_name = 'deleted ' || gen_random_uuid()
             where host_name = $1
         ), votes as (
             update board_host_vote set host_name = 'deleted ' || gen_random_uuid()
             where host_name = $1
         )
         update game_host
         set host_label = coalesce(host_label, host_name),
             host_name = 'deleted ' || gen_random_uuid()
         where host_name = $1",
        name
    )
    .execute(&mut *tx)
    .await?;
    let result = sqlx::query!("delete from admin_user where name = $1", name)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(result.rows_affected() == 1)
}

#[cfg(test)]
mod tests;
