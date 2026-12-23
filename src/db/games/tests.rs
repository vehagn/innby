use super::*;
use crate::db::{event, rsvp};

/// The name a line goes by, guest's or host's.
fn name(entry: &Entry) -> &str {
    match &entry.name {
        Name::Guest { name, .. } | Name::Host { name, .. } => name,
    }
}

#[sqlx::test]
async fn keeps_each_guests_best_while_the_event_offers_the_game(db: PgPool) {
    let party = event::tests::event(&db).await;
    let kari = rsvp::create_invite(&db, party.id, "Kari", 1).await.unwrap();
    let ola = rsvp::create_invite(&db, party.id, "Ola", 1).await.unwrap();
    // Not offered yet.
    assert!(!record(&db, kari.id, "quiz", 900, false).await.unwrap());
    offer(&db, party.id, &["quiz".into(), "pinball".into()])
        .await
        .unwrap();
    assert_eq!(offered(&db, party.id).await.unwrap(), ["pinball", "quiz"]);

    // Time: the least wins, and a slower round doesn't replace it.
    for (who, ms) in [
        (kari.id, 900),
        (kari.id, 1200),
        (ola.id, 700),
        (kari.id, 800),
    ] {
        assert!(record(&db, who, "quiz", ms, false).await.unwrap());
    }
    let quiz = table(&db, party.id, "quiz", false, 10).await.unwrap();
    let scores: Vec<_> = quiz
        .iter()
        .map(|entry| (name(entry), entry.score))
        .collect();
    assert_eq!(scores, [("Ola", 700), ("Kari", 800)]);
    // Points: the most wins.
    record(&db, kari.id, "pinball", 50, true).await.unwrap();
    record(&db, kari.id, "pinball", 40, true).await.unwrap();
    let best = of_guest(&db, kari.id).await.unwrap();
    let best: Vec<_> = best
        .iter()
        .map(|best| (best.game.as_str(), best.score))
        .collect();
    assert_eq!(best, [("pinball", 50), ("quiz", 800)]);
    assert_eq!(
        table(&db, party.id, "quiz", false, 1).await.unwrap().len(),
        1
    );

    // Turning a game off deletes its scores.
    offer(&db, party.id, &["pinball".into()]).await.unwrap();
    assert!(
        table(&db, party.id, "quiz", false, 10)
            .await
            .unwrap()
            .is_empty()
    );
    assert!(!record(&db, ola.id, "quiz", 600, false).await.unwrap());
    // And deleting a guest, theirs.
    rsvp::delete(&db, kari.id).await.unwrap();
    assert!(
        table(&db, party.id, "pinball", true, 10)
            .await
            .unwrap()
            .is_empty()
    );
}

#[sqlx::test]
async fn a_host_plays_beside_the_guests_until_they_stop(db: PgPool) {
    let party = event::tests::event(&db).await;
    let other = event::create(&db, &event::tests::details()).await.unwrap();
    let kari = rsvp::create_invite(&db, party.id, "Kari", 1).await.unwrap();
    offer(&db, party.id, &["quiz".into()]).await.unwrap();
    let hagen = join(&db, party.id, "hagen", None).await.unwrap();
    // Joining again is the same row; at another event, another.
    assert_eq!(join(&db, party.id, "hagen", None).await.unwrap(), hagen);
    assert_eq!(playing(&db, party.id, "hagen").await.unwrap(), Some(hagen));
    assert_eq!(playing(&db, party.id, "kari").await.unwrap(), None);
    assert_ne!(join(&db, other.id, "hagen", None).await.unwrap(), hagen);
    assert_eq!(
        host(&db, hagen).await.unwrap(),
        Some(Host {
            id: hagen,
            event_id: party.id,
            name: "hagen".into(),
        })
    );

    // Only a game the event offers, and only a better time, which takes the role then.
    assert!(
        !record_host(&db, hagen, "editor", "pinball", 1, true)
            .await
            .unwrap()
    );
    record(&db, kari.id, "quiz", 800, false).await.unwrap();
    for (role, ms) in [("viewer", 900), ("editor", 700), ("admin", 750)] {
        assert!(
            record_host(&db, hagen, role, "quiz", ms, false)
                .await
                .unwrap()
        );
    }
    let quiz = table(&db, party.id, "quiz", false, 10).await.unwrap();
    assert_eq!(
        quiz,
        [
            Entry {
                player: Player::Host(hagen),
                name: Name::Host {
                    name: "hagen".into(),
                    role: "editor".into()
                },
                score: 700,
            },
            Entry {
                player: Player::Guest(kari.id),
                name: Name::Guest {
                    name: "Kari".into(),
                    response: Response::Pending,
                    name_display: None,
                },
                score: 800,
            },
        ]
    );
    assert_eq!(
        best(&db, Player::Host(hagen), "quiz").await.unwrap(),
        Some(700)
    );
    assert_eq!(
        best(&db, Player::Guest(kari.id), "quiz").await.unwrap(),
        Some(800)
    );
    assert_eq!(
        best(&db, Player::Host(hagen), "pinball").await.unwrap(),
        None
    );

    // Turning the game off takes the host's score too, but they still play.
    offer(&db, party.id, &[]).await.unwrap();
    offer(&db, party.id, &["quiz".into()]).await.unwrap();
    assert!(
        table(&db, party.id, "quiz", false, 10)
            .await
            .unwrap()
            .is_empty()
    );
    assert!(host(&db, hagen).await.unwrap().is_some());

    // Stopping takes their row and their scores.
    record_host(&db, hagen, "editor", "quiz", 700, false)
        .await
        .unwrap();
    assert!(leave(&db, party.id, "hagen").await.unwrap());
    assert!(!leave(&db, party.id, "hagen").await.unwrap());
    assert_eq!(host(&db, hagen).await.unwrap(), None);
    assert!(
        table(&db, party.id, "quiz", false, 10)
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        !record_host(&db, hagen, "editor", "quiz", 600, false)
            .await
            .unwrap()
    );

    // And deleting the event, the rest.
    event::delete(&db, other.id).await.unwrap();
    assert_eq!(playing(&db, other.id, "hagen").await.unwrap(), None);
}

#[sqlx::test]
async fn the_database_keeps_scores_to_games_their_guests_event_offers(db: PgPool) {
    let party = event::tests::event(&db).await;
    let other = event::create(&db, &event::tests::details()).await.unwrap();
    let kari = rsvp::create_invite(&db, party.id, "Kari", 1).await.unwrap();
    offer(&db, other.id, &["quiz".into()]).await.unwrap();
    // Kari's event doesn't offer the game, and a score can't claim she's at the other.
    for event_id in [party.id, other.id] {
        let stored = sqlx::query!(
            "insert into game_score (rsvp_id, event_id, game, score) values ($1, $2, 'quiz', 1)",
            kari.id,
            event_id,
        )
        .execute(&db)
        .await;
        assert!(stored.is_err(), "{stored:?}");
    }
}

#[sqlx::test]
async fn a_single_sign_on_host_signs_their_scores_with_the_name_they_have_now(db: PgPool) {
    let party = event::tests::event(&db).await;
    offer(&db, party.id, &["quiz".into()]).await.unwrap();
    let sub = "2b1c7e4a-sub";
    let host = join(&db, party.id, sub, Some("kari")).await.unwrap();
    record_host(&db, host, "editor", "quiz", 700, false)
        .await
        .unwrap();
    let names = |db: PgPool| async move {
        let table = table(&db, party.id, "quiz", false, 10).await.unwrap();
        table
            .iter()
            .map(|entry| name(entry).to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(names(db.clone()).await, ["kari"]);
    // Known by sub, the same row, with the name the provider gives now.
    assert_eq!(
        join(&db, party.id, sub, Some("kari.n")).await.unwrap(),
        host
    );
    assert_eq!(playing(&db, party.id, sub).await.unwrap(), Some(host));
    assert_eq!(names(db.clone()).await, ["kari.n"]);
    assert_eq!(
        super::host(&db, host).await.unwrap().unwrap().name,
        "kari.n"
    );
    assert_eq!(playing(&db, party.id, "kari.n").await.unwrap(), None);
}

#[sqlx::test]
async fn deletes_one_players_score_in_one_game_of_the_event(db: PgPool) {
    let party = event::tests::event(&db).await;
    let other = event::create(&db, &event::tests::details()).await.unwrap();
    let games = ["quiz".into(), "pinball".into()];
    offer(&db, party.id, &games).await.unwrap();
    let kari = rsvp::create_invite(&db, party.id, "Kari", 1).await.unwrap();
    let hagen = join(&db, party.id, "hagen", None).await.unwrap();
    let players = [Player::Guest(kari.id), Player::Host(hagen)];
    for game in ["quiz", "pinball"] {
        record(&db, kari.id, game, 10, false).await.unwrap();
        record_host(&db, hagen, "editor", game, 20, false)
            .await
            .unwrap();
    }

    for player in players {
        // Not from another event's page, nor in a game they haven't played.
        assert!(!delete_score(&db, other.id, player, "quiz").await.unwrap());
        assert!(!delete_score(&db, party.id, player, "chess").await.unwrap());
        assert!(best(&db, player, "quiz").await.unwrap().is_some());

        assert!(delete_score(&db, party.id, player, "quiz").await.unwrap());
        assert!(!delete_score(&db, party.id, player, "quiz").await.unwrap());
        assert_eq!(best(&db, player, "quiz").await.unwrap(), None);
        // Their score in the other game stays.
        assert!(best(&db, player, "pinball").await.unwrap().is_some());
    }

    // They still play, and a worse score than the deleted one is now their best.
    assert!(record(&db, kari.id, "quiz", 900, false).await.unwrap());
    assert!(
        record_host(&db, hagen, "editor", "quiz", 800, false)
            .await
            .unwrap()
    );
    assert_eq!(best(&db, players[0], "quiz").await.unwrap(), Some(900));
    assert_eq!(best(&db, players[1], "quiz").await.unwrap(), Some(800));
}
