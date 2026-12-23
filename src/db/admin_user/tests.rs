use jiff::SignedDuration;

use super::*;
use crate::db::{access, board, event, games};

const HASH: &str = "$argon2id$v=19$m=8,t=1,p=1$c2FsdHNhbHQ$aGFzaA";

#[sqlx::test]
async fn users_come_and_go_with_their_roles(db: PgPool) {
    assert!(!any(&db).await.unwrap());
    assert_eq!(
        create(&db, "kari", Some("editor"), Some(HASH), None)
            .await
            .unwrap(),
        Ok(())
    );
    assert_eq!(
        create(&db, "kari", None, Some(HASH), None).await.unwrap(),
        Err(Taken::Name)
    );
    assert!(any(&db).await.unwrap());
    assert!(set_role(&db, "kari", None).await.unwrap());
    let credential = find(&db, "kari").await.unwrap().unwrap().credential();
    assert_eq!(
        change_password(&db, credential, HASH).await.unwrap(),
        Some(AccountCredential {
            id: credential.id,
            version: credential.version + 1,
        })
    );
    let kari = find(&db, "kari").await.unwrap().unwrap();
    assert_eq!((kari.role, kari.version), (None, 1));

    let party = event::tests::event(&db).await;
    access::give(&db, party.id, "kari", access::EventRole::Viewer)
        .await
        .unwrap();
    assert!(delete(&db, "kari").await.unwrap());
    assert!(!access::has_any(&db, "kari").await.unwrap());
    assert!(find(&db, "kari").await.unwrap().is_none());
    assert!(!delete(&db, "kari").await.unwrap());
}

#[sqlx::test]
async fn a_recreated_name_gets_a_new_account_identity(db: PgPool) {
    create(
        &db,
        "kari",
        Some("editor"),
        Some(HASH),
        Some("kari@example.com"),
    )
    .await
    .unwrap()
    .unwrap();
    let predecessor = find(&db, "kari").await.unwrap().unwrap();
    assert_eq!(predecessor.version, 0);

    assert!(delete(&db, "kari").await.unwrap());
    create(
        &db,
        "kari",
        Some("editor"),
        Some(HASH),
        Some("kari@example.com"),
    )
    .await
    .unwrap()
    .unwrap();
    let replacement = find(&db, "kari").await.unwrap().unwrap();
    assert_eq!(replacement.version, predecessor.version);
    assert_ne!(replacement.id, predecessor.id);
    assert_eq!(
        change_password(&db, predecessor.credential(), HASH)
            .await
            .unwrap(),
        None
    );
    assert_eq!(
        set_email_for_account(&db, predecessor.credential(), Some("other@example.com"))
            .await
            .unwrap(),
        Ok(false)
    );
    assert_eq!(
        consume_password_reset(
            &db,
            predecessor.credential(),
            "kari@example.com",
            Timestamp::now() + SignedDuration::from_hours(1),
            HASH,
        )
        .await
        .unwrap(),
        None
    );
}

#[sqlx::test]
async fn only_one_password_write_from_a_verified_snapshot_wins(db: PgPool) {
    create(&db, "kari", None, Some(HASH), Some("kari@example.com"))
        .await
        .unwrap()
        .unwrap();
    let expected = find(&db, "kari").await.unwrap().unwrap().credential();
    let changed_hash = "$argon2id$v=19$m=8,t=1,p=1$c2FsdHNhbHQ$Y2hhbmdlZA";
    let reset_hash = "$argon2id$v=19$m=8,t=1,p=1$c2FsdHNhbHQ$cmVzZXQ";

    let (changed, reset) = tokio::join!(
        change_password(&db, expected, changed_hash),
        consume_password_reset(
            &db,
            expected,
            "kari@example.com",
            Timestamp::now() + SignedDuration::from_hours(1),
            reset_hash,
        ),
    );
    let changed = changed.unwrap();
    let reset = reset.unwrap();
    assert_eq!(
        usize::from(changed.is_some()) + usize::from(reset.is_some()),
        1
    );

    let winner = find(&db, "kari").await.unwrap().unwrap();
    assert_eq!(winner.version, expected.version + 1);
    assert!(
        winner.password_hash.as_deref() == Some(changed_hash)
            || winner.password_hash.as_deref() == Some(reset_hash)
    );
}

#[sqlx::test]
async fn an_admins_new_password_stands_whatever_the_old_one_was(db: PgPool) {
    create(&db, "kari", None, Some(HASH), None)
        .await
        .unwrap()
        .unwrap();
    let kari = find(&db, "kari").await.unwrap().unwrap();
    let hers = "$argon2id$v=19$m=8,t=1,p=1$c2FsdHNhbHQ$Y2hhbmdlZA";
    let admins = "$argon2id$v=19$m=8,t=1,p=1$c2FsdHNhbHQ$cmVzZXQ";

    // Kari changes hers just before the admin's lands: the admin's replaces it, and
    // logs her out of the session she got with hers.
    let changed = change_password(&db, kari.credential(), hers).await.unwrap();
    assert_eq!(changed.map(|credential| credential.version), Some(1));
    let set = set_password(&db, kari.id, admins).await.unwrap();
    assert_eq!(set.map(|credential| credential.version), Some(2));
    let now = find(&db, "kari").await.unwrap().unwrap();
    assert_eq!(now.password_hash.as_deref(), Some(admins));

    // Not for another account that has taken the name since.
    assert!(delete(&db, "kari").await.unwrap());
    create(&db, "kari", None, Some(HASH), None)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(set_password(&db, kari.id, admins).await.unwrap(), None);
    let replacement = find(&db, "kari").await.unwrap().unwrap();
    assert_eq!(replacement.password_hash.as_deref(), Some(HASH));
}

#[sqlx::test]
async fn a_reset_write_rechecks_email_and_expiry(db: PgPool) {
    create(&db, "kari", None, Some(HASH), Some("kari@example.com"))
        .await
        .unwrap()
        .unwrap();
    let expected = find(&db, "kari").await.unwrap().unwrap().credential();
    assert_eq!(
        set_email(&db, "kari", Some("new@example.com"))
            .await
            .unwrap(),
        Ok(true)
    );
    assert_eq!(
        consume_password_reset(
            &db,
            expected,
            "kari@example.com",
            Timestamp::now() + SignedDuration::from_hours(1),
            HASH,
        )
        .await
        .unwrap(),
        None
    );
    let current = find(&db, "kari").await.unwrap().unwrap().credential();
    assert_eq!(
        consume_password_reset(
            &db,
            current,
            "new@example.com",
            Timestamp::now() - SignedDuration::from_secs(1),
            HASH,
        )
        .await
        .unwrap(),
        None
    );
}

#[sqlx::test]
async fn the_database_refuses_what_the_form_would(db: PgPool) {
    for (name, role, hash) in [
        ("kåre", None, HASH),
        ("", None, HASH),
        ("ola", Some("owner"), HASH),
        ("ola", None, "hunter2"),
    ] {
        assert!(
            create(&db, name, role, Some(hash), None).await.is_err(),
            "{name} {role:?} {hash}"
        );
    }
}

#[sqlx::test]
async fn an_address_is_one_users_and_finds_them(db: PgPool) {
    create(&db, "kari", None, None, Some("kari@example.com"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        create(&db, "ola", None, Some(HASH), Some("kari@example.com"))
            .await
            .unwrap(),
        Err(Taken::Email)
    );
    create(&db, "ola", None, Some(HASH), None)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        set_email(&db, "ola", Some("kari@example.com"))
            .await
            .unwrap(),
        Err(Taken::Email)
    );
    for typed in ["kari", "Kari@Example.com"] {
        let found = find_by_name_or_email(&db, typed).await.unwrap().unwrap();
        assert_eq!(found.name, "kari", "{typed}");
        assert_eq!(found.password_hash, None);
    }
    assert!(
        find_by_name_or_email(&db, "nobody")
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        create(&db, "per", None, None, Some("Per@Example.com"))
            .await
            .is_err(),
        "addresses are lower case"
    );
}

/// A name or an address that's taken is no error in the database, which would write the
/// address to a log of its own: an error would end the transaction, and it goes on.
#[sqlx::test]
async fn what_is_taken_is_no_database_error(db: PgPool) {
    let kari = Some("kari@example.com");
    create(&db, "kari", None, None, kari)
        .await
        .unwrap()
        .unwrap();
    create(&db, "ola", None, Some(HASH), None)
        .await
        .unwrap()
        .unwrap();
    let ola = find(&db, "ola").await.unwrap().unwrap().credential();

    let mut tx = db.begin().await.unwrap();
    let named = create(&mut *tx, "kari", None, Some(HASH), None).await;
    assert_eq!(named.unwrap(), Err(Taken::Name));
    let addressed = create(&mut *tx, "per", None, Some(HASH), kari).await;
    assert_eq!(addressed.unwrap(), Err(Taken::Email));
    let set = set_email(&mut *tx, "ola", kari).await;
    assert_eq!(set.unwrap(), Err(Taken::Email));
    let own = set_email_for_account(&mut *tx, ola, kari).await;
    assert_eq!(own.unwrap(), Err(Taken::Email));
    // Their own again is nobody else's.
    assert_eq!(set_email(&mut *tx, "kari", kari).await.unwrap(), Ok(true));
    assert_eq!(set_email(&mut *tx, "per", None).await.unwrap(), Ok(false));
    tx.commit().await.unwrap();
}

/// How the host's posts and scores are signed, the oldest first: None is by `user`.
async fn signatures(db: &PgPool, user: &str) -> Vec<Option<String>> {
    sqlx::query_scalar(
        "select host_label from (
             select id, host_label from board_post where host_name = $1
             union all select id, host_label from game_host where host_name = $1
         ) signed order by id",
    )
    .bind(user)
    .fetch_all(db)
    .await
    .unwrap()
}

/// A host with no name but `user`, who writes on a board.
fn host(user: &str) -> board::Writer<'_> {
    board::Writer::Host {
        name: user,
        label: None,
        role: "editor",
    }
}

/// A post by a host with no name but `user`, and a place in the event's games.
async fn write_and_play(db: &PgPool, event: Uuid, user: &str) {
    board::create(db, event, None, host(user), "Welcome")
        .await
        .unwrap()
        .unwrap();
    games::join(db, event, user, None).await.unwrap();
}

#[sqlx::test]
async fn a_new_name_goes_on_what_they_have_signed(db: PgPool) {
    let party = event::tests::event(&db).await.id;
    board::set_state(&db, party, board::BoardState::Open)
        .await
        .unwrap();
    let mut conn = db.acquire().await.unwrap();
    for user in ["kari", "ola"] {
        create(&db, user, Some("editor"), Some(HASH), None)
            .await
            .unwrap()
            .unwrap();
        write_and_play(&db, party, user).await;
    }
    assert_eq!(find(&db, "kari").await.unwrap().unwrap().full_name, None);
    let set =
        async |conn: &mut PgConnection, name: Option<&str>| set_full_name(conn, "kari", name).await;
    assert!(set(&mut conn, Some("Kari Nordman")).await.unwrap());
    assert!(set(&mut conn, Some("Kari Nordmann")).await.unwrap());
    let kari = find(&db, "kari").await.unwrap().unwrap();
    assert_eq!(kari.full_name.as_deref(), Some("Kari Nordmann"));
    // Not who she is, so her sessions and links stay good.
    assert_eq!((kari.name.as_str(), kari.version), ("kari", 0));
    let named = Some("Kari Nordmann".to_owned());
    assert_eq!(signatures(&db, "kari").await, [named.clone(), named]);
    assert_eq!(signatures(&db, "ola").await, [None, None]);

    assert!(set(&mut conn, None).await.unwrap());
    assert_eq!(signatures(&db, "kari").await, [None, None]);
    // Nobody by that name, and a name the form would refuse.
    let nobody = set_full_name(&mut conn, "per", Some("Per")).await;
    assert!(!nobody.unwrap());
    for unusable in [String::new(), "Kari\n".into(), "k".repeat(101)] {
        assert!(set(&mut conn, Some(&unusable)).await.is_err());
    }
}

/// What a deleted host leaves is still signed by them, and a later account of the same
/// name neither owns it nor renames it.
#[sqlx::test]
async fn a_later_account_of_the_same_name_inherits_nothing(db: PgPool) {
    let party = event::tests::event(&db).await.id;
    board::set_state(&db, party, board::BoardState::Open)
        .await
        .unwrap();
    let news = board::create(&db, party, None, host("ola"), "News")
        .await
        .unwrap()
        .unwrap();
    let mut conn = db.acquire().await.unwrap();
    for full_name in [None, Some("Kari Olsen")] {
        create(&db, "kari", Some("editor"), Some(HASH), None)
            .await
            .unwrap()
            .unwrap();
        // Nothing is theirs yet: no post, no place in the games, no vote on Ola's news.
        assert!(signatures(&db, "kari").await.is_empty());
        let vote = board::Voter::Host("kari");
        let shown = board::page(&db, party, Some(vote), 0).await.unwrap();
        assert!(shown.posts.iter().all(|post| post.vote == 0));

        write_and_play(&db, party, "kari").await;
        board::vote(&db, party, news, vote, 1).await.unwrap();
        set_full_name(&mut conn, "kari", full_name).await.unwrap();
        delete(&db, "kari").await.unwrap();
    }
    // Both of them voted, posted and played, and both still sign what they did.
    let shown = board::page(&db, party, None, 0).await.unwrap();
    let on_news = shown.posts.iter().find(|post| post.id == news).unwrap();
    assert_eq!(on_news.score, 2);
    let signed: Vec<String> = sqlx::query_scalar(
        "select coalesce(host_label, host_name) from (
             select id, host_label, host_name from board_post
             union all select id, host_label, host_name from game_host
         ) signed order by id",
    )
    .fetch_all(&db)
    .await
    .unwrap();
    assert_eq!(signed, ["ola", "kari", "kari", "Kari Olsen", "Kari Olsen"]);
}

/// A host deleted up to v0.14.2 left what they signed by the name they logged in with. A
/// later account of that name gives its own name to none of it.
#[sqlx::test]
async fn a_new_name_leaves_what_an_earlier_account_signed(db: PgPool) {
    let party = event::tests::event(&db).await.id;
    board::set_state(&db, party, board::BoardState::Open)
        .await
        .unwrap();
    write_and_play(&db, party, "kari").await;
    create(&db, "kari", Some("editor"), Some(HASH), None)
        .await
        .unwrap()
        .unwrap();
    let post = board::create(&db, party, None, host("kari"), "Mine");
    post.await.unwrap().unwrap();
    let mut conn = db.acquire().await.unwrap();
    set_full_name(&mut conn, "kari", Some("Kari Olsen"))
        .await
        .unwrap();
    let signed = signatures(&db, "kari").await;
    assert_eq!(signed, [None, None, Some("Kari Olsen".to_owned())]);
}

#[sqlx::test]
async fn a_single_sign_on_hosts_name_goes_on_what_they_have_signed(db: PgPool) {
    let party = event::tests::event(&db).await.id;
    board::set_state(&db, party, board::BoardState::Open)
        .await
        .unwrap();
    // They have no account here: who they are is the provider's `sub`.
    write_and_play(&db, party, "2b1c7e4a-sub").await;
    sign_as(&db, "2b1c7e4a-sub", Some("Kari Nordmann"))
        .await
        .unwrap();
    let named = Some("Kari Nordmann".to_owned());
    assert_eq!(
        signatures(&db, "2b1c7e4a-sub").await,
        [named.clone(), named]
    );
}
