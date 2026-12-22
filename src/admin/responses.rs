//! An event's Responses tab: the guests' answers added up, question by question: how many
//! are coming, who picked each of the host's choices, and what guests wrote to the open
//! questions.

use askama::Template;
use axum::{
    extract::{Path, State},
    response::Response,
};
use uuid::Uuid;

use super::{
    guests::GuestRow,
    lang,
    page::{AdminState, PageError, load_event},
};
use crate::{
    db::{
        event::Event,
        rsvp::{self, Headcount, Rsvp},
    },
    http::render,
    i18n::count,
    paths::EventLinks,
};

/// One of the host's choices, or none of them, and who among those coming picked it.
struct Pick {
    choice: String,
    /// The people they are, with everyone they bring, which is what to buy food for. How
    /// many guests that is isn't said: beside this it'd be a second answer to "how many?".
    people: i32,
    guests: Vec<GuestRow>,
}

/// The host's question, with a row for each choice.
struct Picks {
    question: String,
    rows: Vec<Pick>,
}

/// An open question with every answer to it, those of guests who are coming first.
struct Written {
    question: String,
    /// How many answered it, as "3 answers".
    count: String,
    answers: Vec<(GuestRow, String)>,
}

#[derive(Template)]
#[template(path = "admin/responses.html")]
struct ResponsesTab {
    event: Event,
    links: EventLinks,
    headcount: Headcount,
    picks: Option<Picks>,
    written: Vec<Written>,
    error: Option<String>,
}

pub(super) async fn show(
    State(state): State<AdminState>,
    Path(id): Path<Uuid>,
) -> Result<Response, PageError> {
    let event = load_event(&state, id).await?;
    let (rsvps, headcount) =
        tokio::try_join!(rsvp::list(&state.db, id), rsvp::headcount(&state.db, id))?;
    Ok(render(ResponsesTab {
        links: EventLinks::new(id),
        picks: picks(&event, &rsvps),
        written: written(&event, &rsvps),
        event,
        headcount,
        error: None,
    }))
}

fn row(event: &Event, rsvp: &Rsvp) -> GuestRow {
    // The page doesn't show where a guest came from, so it needs no groups.
    GuestRow::new(rsvp, event.details.starts_at.time_zone(), &[])
}

/// The picks of those coming: what the others picked before they changed their mind is
/// nothing to plan by.
fn picks(event: &Event, rsvps: &[Rsvp]) -> Option<Picks> {
    let (question, choices) = event.details.question(lang::current())?;
    let pick = |choice: &str, place: Option<usize>| {
        let picked: Vec<_> = rsvps
            .iter()
            .filter(|rsvp| rsvp.response == rsvp::Response::Attending)
            // A place past the last choice counts as no pick, so the rows add up.
            .filter(|rsvp| rsvp.pick().filter(|&pick| pick < choices.len()) == place)
            .collect();
        Pick {
            choice: choice.to_owned(),
            people: picked.iter().map(|rsvp| rsvp.party_size).sum(),
            guests: picked.into_iter().map(|rsvp| row(event, rsvp)).collect(),
        }
    };
    let mut rows: Vec<_> = choices
        .iter()
        .enumerate()
        .map(|(place, choice)| pick(choice, Some(place)))
        .collect();
    let none = pick(&lang::text().no_pick, None);
    if !none.guests.is_empty() {
        rows.push(none);
    }
    Some(Picks {
        question: question.to_owned(),
        rows,
    })
}

fn written(event: &Event, rsvps: &[Rsvp]) -> Vec<Written> {
    let text = lang::text();
    let mut rsvps: Vec<_> = rsvps.iter().collect();
    rsvps.sort_by_key(|rsvp| rsvp.response != rsvp::Response::Attending);
    event
        .details
        .open_questions(lang::current())
        .into_iter()
        .enumerate()
        .map(|(place, question)| {
            let answers: Vec<_> = rsvps
                .iter()
                .filter(|rsvp| !rsvp.answer(place).is_empty())
                .map(|rsvp| (row(event, rsvp), rsvp.answer(place).to_owned()))
                .collect();
            Written {
                question: question.to_owned(),
                count: count(
                    answers.len(),
                    &text.open_answers_one,
                    &text.open_answers_other,
                ),
                answers,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use sqlx::PgPool;

    use super::*;
    use crate::{
        admin::{role::Role, testing::Admin},
        db::event,
        i18n::{Lang, Texts},
        testing::body,
        web::PRIVACY_VERSION,
    };

    /// Answers for the guest: how many, their pick and what they wrote.
    async fn answer(
        admin: &Admin,
        guest: &Rsvp,
        response: rsvp::Response,
        (party_size, choice, written): (i32, Option<i16>, &str),
    ) {
        rsvp::respond(&admin.db, guest.id, response, Lang::EN, PRIVACY_VERSION)
            .await
            .unwrap();
        let details = rsvp::Details {
            party_size,
            name_display: None,
            choice,
            answers: vec![written.to_owned()],
        };
        rsvp::set_details(&admin.db, guest.id, &details, Lang::EN, PRIVACY_VERSION)
            .await
            .unwrap();
    }

    #[sqlx::test]
    async fn adds_up_the_answers(db: PgPool) {
        use rsvp::Response::{Attending, Declined};
        let admin = Admin::new(db);
        let page = format!("{}/responses", admin.event().await);
        let html = body(admin.get(&page).await).await;
        assert!(html.contains("asks its guests no questions"), "{html}");

        let event = event::tests::event(&admin.db).await;
        let mut details = event.details.clone();
        let own = |text| Texts::from([(event.details.lang, text)]);
        details.question = own("Dish?");
        details.choices = own("Salad\nCake");
        details.open_questions = own("Allergies?");
        event::update(&admin.db, event.id, &details).await.unwrap();

        let kari = admin.invite("Kari", 3).await;
        let per = admin.invite("Per", 1).await;
        let ola = admin.invite("Ola", 2).await;
        admin.invite("Silent", 1).await;
        // Ola was invited last but one, and comes after those coming.
        answer(&admin, &ola, Declined, (2, Some(0), "<b>Nuts</b>")).await;
        answer(&admin, &kari, Attending, (3, Some(0), "Milk\nand eggs")).await;
        answer(&admin, &per, Attending, (1, None, "")).await;

        let html = body(admin.get(&page).await).await;
        assert!(html.contains("<strong>4</strong> people coming"), "{html}");
        // One guest, three people; Ola, who isn't coming, brings no salad.
        let rows: Vec<String> = html
            .split("<tr>")
            .map(|row| row.split_whitespace().collect::<Vec<_>>().join(" "))
            .collect();
        let named = |guest: &Rsvp| format!(r#"<a href="/guests/{}">{}</a>"#, guest.id, guest.name);
        for (choice, people, names) in [
            ("Salad", 3, named(&kari)),
            ("Cake", 0, String::new()),
            ("No pick", 1, named(&per)),
        ] {
            let row =
                format!(r#"<td>{choice}</td> <td>{people}</td> <td class="wrap">{names}</td>"#);
            assert!(rows.iter().any(|r| r.starts_with(&row)), "{row}\n{html}");
        }
        assert!(html.contains("2 answers"), "{html}");
        let (first, last) = (html.find("Milk\nand eggs"), html.rfind("Nuts"));
        assert!(first.is_some() && first < last, "{html}");
        let declined = r#"<span class="status declined">not coming</span>"#;
        assert_eq!(html.matches(declined).count(), 1, "{html}");
        assert!(!html.contains(r#"class="status attending""#), "{html}");
        assert!(!html.contains("<b>Nuts") && !html.contains("Silent"));

        // A viewer reads the same, without links to the guests' pages.
        let viewer = Admin::as_role(admin.db.clone(), Role::Viewer);
        let html = body(viewer.get(&page).await).await;
        assert!(html.contains("Milk\nand eggs") && !html.contains("/guests/"));
    }
}
