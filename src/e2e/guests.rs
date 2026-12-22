//! Journeys of a guest with a personal invitation.

use axum::http::{StatusCode, header};
use sqlx::PgPool;

use super::{World, admin, en};
use crate::{
    db::rsvp::Response,
    i18n::{count, filled},
};

#[sqlx::test]
async fn an_invited_household_answers_and_shows_on_the_guest_list(db: PgPool) {
    let world = World::new(db);
    let (t, a) = (en(), admin());

    // The host invites two households and copies the first one's link.
    let mut host = world.host().await;
    host.click(&a.section_invitations).await;
    host.click(&a.invitation_links).await;
    host.fill(&a.names, "Kari Nordmann, 3\nPer Hansen");
    host.press(&a.create_invitations).await.expect(&count(
        2,
        &a.invitations_created_one,
        &a.invitations_created_other,
    ));
    let link = host.value(&filled(&a.link_for, "name", "Kari Nordmann"));

    // Kari opens it, is told what's kept, and says all three are coming.
    let mut kari = world.browser();
    kari.open(&link)
        .await
        .expect(&filled(&t.greeting, "name", "Kari Nordmann"))
        .expect(t.first_visit_notice.trim());
    // How many comes first, and the button gives it with the answer.
    kari.select(&t.how_many, &t.people_count(3));
    kari.press(&t.attend)
        .await
        .expect(&t.saved)
        .expect(&t.answer(Response::Attending, 3, 3))
        .expect_not(&t.how_many);
    // Once answered, the Event tab leads to the form on Update answer.
    kari.click(&t.change_answer)
        .await
        .expect(&t.details_heading)
        .expect(&t.how_many);

    // The guest list shows the household with how many they are, and the
    // invitation still waiting for an answer by first name and initial.
    kari.click(&t.tab_guests)
        .await
        .expect(&format!("{} · {}", t.guest_list_coming, t.people_count(3)))
        .expect(&format!("Kari Nordmann · {} {}", t.people_count(3), t.you))
        .expect(&format!(
            "{} · {}",
            t.guest_list_pending,
            t.invitation_count(1)
        ))
        .expect("Per H.")
        .expect_not("Per Hansen");

    // The host's headcount has them, and its tile shows just those coming.
    host.click(&a.guests)
        .await
        .expect(&count(3, &a.coming_one, &a.coming_other))
        .expect(&count(1, &a.no_answer, &a.no_answer));
    let tile = format!(
        "{} {}",
        count(3, &a.coming_one, &a.coming_other),
        count(1, &a.parties_one, &a.parties_other)
    );
    host.click(&tile)
        .await
        .expect("Kari Nordmann")
        .expect_not("Per Hansen")
        .expect(&a.show_all);
}

#[sqlx::test]
async fn a_guest_hides_their_name_then_declines(db: PgPool) {
    let world = World::new(db);
    let t = en();
    let link = world.invite("Kari Nordmann", 2).await;
    let mut kari = world.browser();
    kari.open(&link).await;
    // Kari asks to be left off the guest list; others then see a count only.
    kari.select(&t.name_display_label, &t.display_hidden);
    kari.press(&t.attend).await;
    kari.click(&t.tab_guests)
        .await
        .expect_not("Kari Nordmann")
        .expect(&t.more_guests(1));
    let mut ola = world.browser();
    ola.open(&world.invite("Ola", 1).await).await;
    ola.click(&t.tab_guests)
        .await
        .expect_not("Kari")
        .expect(&t.more_guests(1));

    // Then Kari can't come after all, and drops off the list. By now the Event tab shows
    // her answer, with a link to change it on Update answer.
    kari.click(&t.tab_event)
        .await
        .expect(&t.answer(Response::Attending, 1, 2))
        .expect_not(&t.decline);
    kari.click(&t.change_answer).await;
    kari.press(&t.decline)
        .await
        .expect(&t.answer(Response::Declined, 1, 2));
    kari.click(&t.tab_guests)
        .await
        .expect_not(&t.more_guests(1));
    let list = ola.page().url.clone();
    ola.open(&list).await.expect_not(&t.more_guests(1));
}

#[sqlx::test]
async fn a_guest_downloads_and_deletes_their_data(db: PgPool) {
    let world = World::new(db);
    let t = en();
    let link = world.invite("Kari Nordmann", 1).await;
    let mut kari = world.browser();
    kari.open(&link).await;

    // Her data is on her details tab.
    kari.click(&t.tab_you).await.expect(&t.data_heading);
    let export = kari.download(&t.export).await;
    assert_eq!(export.headers[header::CONTENT_TYPE], "application/json");
    assert!(
        export.body.contains(r#""name":"Kari Nordmann""#),
        "{}",
        export.body
    );

    // Deleting needs the box ticked.
    kari.press(&t.delete).await.expect(&t.confirm_delete);
    kari.check(&t.delete_confirm);
    kari.press(&t.delete).await.expect(&t.deleted_title);

    let gone = kari.open(&link).await;
    assert_eq!(gone.status, StatusCode::NOT_FOUND);
    gone.expect(&t.gone_title);
    let mut host = world.host().await;
    host.page().expect(&admin().no_guests);
    host.click(&admin().section_invitations).await;
    host.click(&admin().invitation_links)
        .await
        .expect(&admin().no_invitations);
}

#[sqlx::test]
async fn a_remembered_device_finds_the_way_back(db: PgPool) {
    let world = World::new(db);
    let t = en();
    let link = world.invite("Kari Nordmann", 1).await;
    let mut phone = world.browser();
    phone.open(&link).await;
    // She ticks the box as she answers.
    phone.check(&t.remember_device);
    phone.press(&t.attend).await.expect(&t.saved);

    // Later, the front page greets Kari and leads back to her page.
    phone
        .open(&world.site("/"))
        .await
        .expect(&filled(&t.welcome_back, "name", "Kari Nordmann"));
    phone
        .click(&t.to_your_page)
        .await
        .expect(&filled(&t.greeting, "name", "Kari Nordmann"));

    // Nobody else's device knows her.
    let mut laptop = world.browser();
    laptop.open(&world.site("/")).await.expect(&t.rsvp_hint);

    // "Not you?" makes the phone forget.
    phone.open(&world.site("/")).await;
    phone.press(&t.forget_here).await.expect(&t.rsvp_hint);
    assert!(
        phone.cookie_names().is_empty(),
        "{:?}",
        phone.cookie_names()
    );
}

#[sqlx::test]
async fn the_host_asks_a_question_and_sees_what_guests_pick(db: PgPool) {
    let world = World::new(db);
    let (t, a) = (en(), admin());
    let english = "English";

    // The host asks what each guest brings, in the event's Bokmål and in English.
    let mut host = world.host().await;
    host.click(&a.section_settings)
        .await
        .expect(&a.event_question_hint);
    host.fill(&a.event_question, "Hva tar du med?")
        .fill(&a.event_choices, "Salat\nDessert")
        .fill(
            &format!("{} · {english}", a.event_question),
            "What will you bring?",
        )
        .fill(
            &format!("{} · {english}", a.event_choices),
            "Salad\nDessert",
        );
    host.press(&a.save).await.expect(&a.saved);

    // Kari brings dessert.
    let link = world.invite("Kari", 1).await;
    let mut kari = world.browser();
    kari.open(&link).await.expect("What will you bring?");
    kari.select("What will you bring?", "Dessert");
    kari.press(&t.attend).await.expect(&t.saved);

    // Per signs up through a group link, with a salad.
    host.click(&a.section_invitations).await;
    host.click(&a.group_links).await;
    host.fill(&a.names, "Climbing club, 2");
    host.press(&a.create_groups).await;
    let group_link = host.value(&filled(&a.link_for, "name", "Climbing club"));
    let mut per = world.browser();
    per.open(&group_link).await;
    per.fill(&t.your_name, "Per Hansen");
    per.press(&t.join_button).await.expect(&t.save_link_title);
    per.select("What will you bring?", "Salad");
    per.press(&t.attend).await.expect(&t.saved);

    // The host sees who brings what beside each guest, and added up on Responses, and
    // gets it in the CSV.
    let picks = format!("{} {} {}", a.col_choice, a.col_people, a.guests);
    host.click(&a.guests).await.expect("What will you bring?");
    host.page().expect_not(&a.col_choice);
    host.click(&a.responses)
        .await
        .expect(&format!("{picks} Salad 1 Per Hansen Dessert 1 Kari"));
    host.click(&a.guests).await;
    let csv = host.download(&a.download_csv).await;
    assert!(
        csv.body.contains(r#","What will you bring?""#),
        "{}",
        csv.body
    );
    assert!(csv.body.contains(r#","Dessert""#), "{}", csv.body);

    // New choices mean the old picks may mean something else, so they're cleared.
    host.click(&a.section_settings).await;
    host.fill(&a.event_choices, "Salat\nDessert\nDrikke").fill(
        &format!("{} · {english}", a.event_choices),
        "Salad\nDessert\nDrinks",
    );
    host.press(&a.save).await.expect(&a.saved);
    host.click(&a.guests).await;
    host.click(&a.responses)
        .await
        .expect(&format!("{picks} Salad 0 Dessert 0 Drinks 0"));
    kari.open(&link).await;
    let page = kari.click(&t.tab_you).await;
    let none = format!(r#"<option value="" selected>{}</option>"#, t.choice_none);
    assert!(page.body.contains(&none), "{}", page.body);
}

#[sqlx::test]
async fn the_host_asks_open_questions_and_reads_the_answers(db: PgPool) {
    let world = World::new(db);
    let (t, a) = (en(), admin());
    let english = "English";

    // The host asks two questions to answer in words, in Bokmål and in English.
    let mut host = world.host().await;
    host.click(&a.section_settings)
        .await
        .expect(&a.event_open_questions_hint);
    host.fill(&a.event_open_questions, "Hvem kjører?\nEn hilsen?")
        .fill(
            &format!("{} · {english}", a.event_open_questions),
            "Who drives?\nA word for the hosts?",
        );
    host.press(&a.save).await.expect(&a.saved);

    // Kari answers the first and leaves the second blank; her page keeps what she wrote.
    let link = world.invite("Kari", 1).await;
    let mut kari = world.browser();
    kari.open(&link).await.expect(&t.open_answers_hint);
    kari.fill("Who drives?", "  We do, with room for two.  ");
    kari.press(&t.attend).await.expect(&t.saved);
    kari.click(&t.change_answer)
        .await
        .expect(&t.details_heading)
        .expect(&t.open_answers_hint);
    assert_eq!(kari.value("Who drives?"), "We do, with room for two.");
    assert_eq!(kari.value("A word for the hosts?"), "");

    // Per signs up through a group link and answers the second.
    host.click(&a.section_invitations).await;
    host.click(&a.group_links).await;
    host.fill(&a.names, "Climbing club, 2");
    host.press(&a.create_groups).await;
    let group_link = host.value(&filled(&a.link_for, "name", "Climbing club"));
    let mut per = world.browser();
    per.open(&group_link).await;
    per.fill(&t.your_name, "Per Hansen");
    per.press(&t.join_button).await.expect(&t.save_link_title);
    per.fill("A word for the hosts?", "Thanks!");
    per.press(&t.attend).await.expect(&t.saved);

    // An answer too long is refused, and what was typed is shown again to shorten.
    let mut eve = world.browser();
    eve.open(&group_link).await;
    eve.fill(&t.your_name, "Eve");
    eve.press(&t.join_button).await;
    let long = "x".repeat(501);
    eve.fill("Who drives?", &long);
    eve.press(&t.attend).await.expect(&t.invalid_answer);
    assert_eq!(eve.value("Who drives?"), long);

    // The host reads them on the Responses tab and in the CSV.
    let one = count(1, &a.open_answers_one, &a.open_answers_other);
    host.click(&a.guests).await.expect_not("Who drives?");
    host.click(&a.responses)
        .await
        .expect(&format!("Who drives? {one}"))
        .expect("We do, with room for two.")
        .expect(&format!("A word for the hosts? {one}"))
        .expect("Thanks!");
    host.click(&a.guests).await;
    let csv = host.download(&a.download_csv).await;
    assert!(
        csv.body
            .contains(r#","Who drives?","A word for the hosts?""#),
        "{}",
        csv.body
    );
    assert!(
        csv.body.contains(r#","We do, with room for two.","""#),
        "{}",
        csv.body
    );

    // Moving a question keeps its answers; rewording one clears them.
    host.click(&a.section_settings).await;
    host.fill(
        &a.event_open_questions,
        "En hilsen til vertskapet?\nHvem kjører?",
    )
    .fill(
        &format!("{} · {english}", a.event_open_questions),
        "A word for the hosts?\nWho drives?",
    );
    host.press(&a.save).await.expect(&a.saved);
    let none = count(0, &a.open_answers_one, &a.open_answers_other);
    host.click(&a.guests).await;
    host.click(&a.responses)
        .await
        .expect(&format!("A word for the hosts? {none}"))
        .expect(&format!("Who drives? {one}"))
        .expect("We do, with room for two.")
        .expect_not("Thanks!");
    kari.open(&link).await;
    kari.click(&t.tab_you).await;
    assert_eq!(kari.value("Who drives?"), "We do, with room for two.");
}

#[sqlx::test]
async fn a_guest_answers_and_writes_on_the_board_from_one_page(db: PgPool) {
    let world = World::new(db);
    let t = en();
    let event = world.event().await;
    crate::db::board::set_state(&world.db, event.id, crate::db::board::BoardState::Open)
        .await
        .unwrap();
    let link = world.invite("Kari Nordmann", 1).await;

    // The board is below the answer, on the page her link opens, not a tab of its own.
    let mut kari = world.browser();
    kari.open(&link)
        .await
        .expect(&t.board_heading)
        .expect(&t.board_empty);
    assert!(
        !kari
            .page()
            .doc
            .links
            .iter()
            .any(|l| l.text == t.board_heading),
        "no Board tab"
    );
    // Writing a post is folded away below the posts, under a line that opens it, though
    // the test browser types through.
    kari.press(&t.attend)
        .await
        .expect(&t.saved)
        .expect_folded(&t.board_new);
    kari.fill(&t.board_new, "Who brings cake?");
    kari.press(&t.board_send)
        .await
        .expect(&t.board_posted)
        .expect("Who brings cake?")
        .expect(&t.answer(Response::Attending, 1, 2));
}
