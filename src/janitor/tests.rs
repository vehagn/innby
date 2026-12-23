use super::*;
use crate::{
    db::{
        outbox::{self, Kind},
        rsvp::{self, EmailStatus},
    },
    i18n::Lang,
    web::PRIVACY_VERSION,
};

fn event_start() -> Timestamp {
    "2054-12-12T18:00:00Z".parse().unwrap()
}

async fn the_event(db: &PgPool) -> uuid::Uuid {
    crate::db::event::tests::event(db).await.id
}

/// Moves every recorded consent `hours` into the past.
async fn backdate_consent(db: &PgPool, hours: i32) {
    sqlx::query!(
        "update rsvp set email_consent_at = email_consent_at - make_interval(hours => $1)",
        hours,
    )
    .execute(db)
    .await
    .unwrap();
}

#[sqlx::test]
async fn clears_addresses_left_unconfirmed(db: PgPool) {
    let stale = rsvp::create_invite(&db, the_event(&db).await, "Kari", 1)
        .await
        .unwrap();
    rsvp::set_email(&db, stale.id, "kari@example.com", Lang::NB, PRIVACY_VERSION)
        .await
        .unwrap();
    outbox::enqueue(&db, stale.id, Kind::ConfirmEmail)
        .await
        .unwrap();
    backdate_consent(&db, 49).await;

    let fresh = rsvp::create_invite(&db, the_event(&db).await, "Ola", 1)
        .await
        .unwrap();
    rsvp::set_email(&db, fresh.id, "ola@example.com", Lang::NB, PRIVACY_VERSION)
        .await
        .unwrap();
    let confirmed = rsvp::create_invite(&db, the_event(&db).await, "Per", 1)
        .await
        .unwrap();
    rsvp::set_email(
        &db,
        confirmed.id,
        "per@example.com",
        Lang::NB,
        PRIVACY_VERSION,
    )
    .await
    .unwrap();
    rsvp::confirm_email(&db, confirmed.id, "per@example.com")
        .await
        .unwrap();
    backdate_consent(&db, 240).await;
    // Ola's consent is now 10 days old too, so give it back a fresh one.
    sqlx::query!(
        "update rsvp set email_consent_at = now() where id = $1",
        fresh.id
    )
    .execute(&db)
    .await
    .unwrap();

    let report = run(&db, Timestamp::now()).await.unwrap();
    assert_eq!(report.emails_cleared, 1);

    let stale = rsvp::find(&db, stale.id).await.unwrap().unwrap();
    assert_eq!((stale.email, stale.email_status), (None, EmailStatus::None));
    let unsent: i64 = sqlx::query_scalar!(r#"select count(*) as "n!" from outbox"#)
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(unsent, 0);
    assert!(
        rsvp::find(&db, fresh.id)
            .await
            .unwrap()
            .unwrap()
            .email
            .is_some()
    );
    assert!(
        rsvp::find(&db, confirmed.id)
            .await
            .unwrap()
            .unwrap()
            .email
            .is_some()
    );
}

#[sqlx::test]
async fn deletes_old_sent_and_abandoned_mail(db: PgPool) {
    let guest = rsvp::create_invite(&db, the_event(&db).await, "Kari", 1)
        .await
        .unwrap();
    for kind in [Kind::RsvpLink, Kind::Reminder, Kind::ConfirmEmail] {
        outbox::enqueue(&db, guest.id, kind).await.unwrap();
    }
    sqlx::query!(
        r#"
        update outbox set
            sent_at = case when kind = 'rsvp_link' then now() - interval '8 days' end,
            attempts = case when kind = 'reminder' then $1 else 0 end,
            created_at = now() - interval '8 days'
        "#,
        outbox::MAX_ATTEMPTS,
    )
    .execute(&db)
    .await
    .unwrap();

    let report = run(&db, Timestamp::now()).await.unwrap();
    assert_eq!(report.mails_deleted, 2);
    let left: Vec<Kind> = sqlx::query_scalar!(r#"select kind as "kind: Kind" from outbox"#)
        .fetch_all(&db)
        .await
        .unwrap();
    assert_eq!(left, [Kind::ConfirmEmail]);
}

#[sqlx::test]
async fn deletes_everything_30_days_after_the_event(db: PgPool) {
    let guest = rsvp::tests::sign_up(&db, "Kari", 1).await.unwrap();
    outbox::enqueue(&db, guest.id, Kind::RsvpLink)
        .await
        .unwrap();

    let almost = event_start() + KEEP_AFTER_EVENT - SignedDuration::from_secs(1);
    assert_eq!(run(&db, almost).await.unwrap().rsvps_deleted, 0);

    let due = event_start() + KEEP_AFTER_EVENT;
    assert_eq!(run(&db, due).await.unwrap().rsvps_deleted, 1);
    assert!(crate::db::event::list(&db).await.unwrap().is_empty());
    assert!(rsvp::find(&db, guest.id).await.unwrap().is_none());
    let mails: i64 = sqlx::query_scalar!(r#"select count(*) as "n!" from outbox"#)
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(mails, 0);
}

#[sqlx::test]
async fn sweeps_expired_logins_and_form_tokens(db: PgPool) {
    use crate::db::{admin_form, admin_login};
    let now = Timestamp::now();
    let (hour, day) = (
        SignedDuration::from_hours(1),
        SignedDuration::from_hours(24),
    );
    // Saving one sweeps those expired before it, so the expired one goes in last. A
    // digest is an HMAC-SHA-512's 64 bytes.
    admin_login::save_refresh_token(&db, &[1; 64], now + hour)
        .await
        .unwrap();
    admin_login::save_refresh_token(&db, &[2; 64], now - hour)
        .await
        .unwrap();
    let (gone, kept) = (uuid::Uuid::from_u128(1), uuid::Uuid::from_u128(2));
    admin_login::revoke_jwt(&db, gone, now + hour)
        .await
        .unwrap();
    admin_login::revoke_jwt(&db, kept, now + day * 3)
        .await
        .unwrap();
    admin_form::note(&db, "a-form-token-of-some-length", "/events")
        .await
        .unwrap();

    // Nothing has expired yet, but for the one refresh token.
    assert_eq!(run(&db, now).await.unwrap().tokens_deleted, 1);
    // A day and a bit on: the other refresh token, the first JWT and the form's token.
    let report = run(&db, now + day + SignedDuration::from_mins(90))
        .await
        .unwrap();
    assert_eq!(report.tokens_deleted, 3);
    assert!(admin_login::is_revoked(&db, kept).await.unwrap());
    assert!(!admin_login::is_revoked(&db, gone).await.unwrap());
}

/// A rule that can't be applied keeps none of the others from it, and the run says so.
#[sqlx::test]
async fn one_failing_rule_stops_no_other(db: PgPool) {
    rsvp::tests::sign_up(&db, "Kari", 1).await.unwrap();
    // Neither unconfirmed addresses nor tokens can go.
    sqlx::raw_sql(
        "create function broken() returns trigger language plpgsql as
             $$ begin raise exception 'broken'; end $$;
         create trigger broken before update on rsvp execute function broken();
         create trigger broken before delete on admin_refresh_token execute function broken();",
    )
    .execute(&db)
    .await
    .unwrap();
    let due = event_start() + KEEP_AFTER_EVENT;
    let logs = crate::testing::logs::Capture::new();
    let error = logs.run(run(&db, due)).await.unwrap_err();
    assert_eq!(error.to_string(), "2 of the retention rules failed");
    let logs = logs.text();
    assert!(logs.contains("rule=\"unconfirmed addresses\""), "{logs}");
    assert!(logs.contains("rule=\"tokens\""), "{logs}");
    assert!(crate::db::event::list(&db).await.unwrap().is_empty());
}

#[sqlx::test]
async fn says_what_is_overdue(db: PgPool) {
    let guest = rsvp::tests::sign_up(&db, "Kari", 1).await.unwrap();
    let due = event_start() + KEEP_AFTER_EVENT;
    let nothing = retention::Overdue {
        events: 0.0,
        addresses: 0.0,
        mail: 0.0,
    };
    assert_eq!(overdue(&db, Timestamp::now()).await.unwrap(), nothing);
    assert_eq!(overdue(&db, due).await.unwrap().events, 0.0);
    let hour = SignedDuration::from_hours(1);
    assert_eq!(overdue(&db, due + hour).await.unwrap().events, 3600.0);

    rsvp::set_email(&db, guest.id, "kari@example.com", Lang::NB, PRIVACY_VERSION)
        .await
        .unwrap();
    outbox::enqueue(&db, guest.id, Kind::ConfirmEmail)
        .await
        .unwrap();
    let now = Timestamp::now();
    sqlx::query("update outbox set sent_at = $1")
        .bind(jiff_sqlx::Timestamp::from(now))
        .execute(&db)
        .await
        .unwrap();
    backdate_consent(&db, 49).await;
    let late = overdue(&db, now + KEEP_SENT_MAIL + hour * 2).await.unwrap();
    assert!((late.mail - 7200.0).abs() < 1.0, "{late:?}");
    assert!(late.addresses > 3600.0, "{late:?}");
    // Nothing is once the rules have been applied.
    let at = now + KEEP_SENT_MAIL + hour * 2;
    run(&db, at).await.unwrap();
    assert_eq!(overdue(&db, at).await.unwrap(), nothing);
}
