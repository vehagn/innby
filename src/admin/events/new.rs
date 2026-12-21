//! The New event tab, for admins (`admin/new_event.html`): the form for a new event,
//! typed, copied from another event with `?copy=`, or read from an event file, and
//! creating it. It's a tab of its own so the events page is just the list.

use std::collections::HashMap;

use askama::Template;
use axum::{
    Form,
    extract::{Multipart, Query, State},
    response::Response,
};
use jiff::Timestamp;
use serde::Deserialize;
use uuid::Uuid;

use super::{
    create_event,
    file::{EventFile, Looks, MAX_BYTES},
    form::EventForm,
    group_lines, site_languages,
};
use crate::{
    admin::{
        forms::{commit_once, form_token, sent_before},
        lang,
        page::{AdminState, PageError, load_event, redirect},
        role::Host,
    },
    db::{
        group,
        qr::{self, Icon, Shape},
        style,
    },
    http::render_form,
    i18n::{LangSet, filled},
    paths,
    style::{Look, Style, ascii::Lettering},
    theme::Theme,
};

#[derive(Template)]
#[template(path = "admin/new_event.html")]
struct NewEventPage {
    draft: Draft,
    /// For the layout; what goes wrong here is said beside the form it's about.
    error: Option<String>,
}

/// The new event as the page's forms show it: the event form, its group links a line
/// each, and an event file the host pasted, kept to fix. Messages about each show in
/// its own card, which the page opens at.
struct Draft {
    form: EventForm,
    groups: String,
    file: String,
    /// About the new event's form: where it came from, or what to fix.
    notice: Option<String>,
    error: Option<String>,
    /// About reading an event file.
    file_notice: Option<String>,
    file_error: Option<String>,
    /// How the event it came from looks, carried in hidden fields.
    looks: Looks,
}

impl Draft {
    fn blank() -> Self {
        Self::new(EventForm::blank(), String::new())
    }

    fn new(form: EventForm, groups: String) -> Self {
        Self {
            form,
            groups,
            file: String::new(),
            notice: None,
            error: None,
            file_notice: None,
            file_error: None,
            looks: Looks::default(),
        }
    }

    fn form(&self) -> &EventForm {
        &self.form
    }

    fn groups(&self) -> &str {
        &self.groups
    }

    fn file(&self) -> &str {
        &self.file
    }
}

#[derive(Deserialize)]
pub(in crate::admin) struct NewEventQuery {
    /// An event to fill the new event's form from.
    copy: Option<Uuid>,
}

/// The forms for a new event: blank, or filled in from another event with `?copy=`.
pub(in crate::admin) async fn show(
    State(state): State<AdminState>,
    Query(query): Query<NewEventQuery>,
) -> Result<Response, PageError> {
    let site = site_languages(&state).await?;
    let Some(id) = query.copy else {
        return Ok(page(Draft::blank(), site));
    };
    let event = load_event(&state, id).await?;
    let groups = group::list(&state.db, id).await?;
    let qr = qr::style(&state.db, id).await?;
    let style = style::find(&state.db, id).await?;
    let title = event.details.title(lang::current()).to_owned();
    let (form, groups, looks) = EventFile::new(&event.details, &groups, &qr, &style)
        .into_form()
        .expect("an event's own file reads back");
    Ok(page(
        Draft {
            notice: Some(filled(&lang::text().copied_notice, "title", title)),
            looks,
            ..Draft::new(form, groups)
        },
        site,
    ))
}

/// The page, its form asking about the languages the site offers.
fn page(mut draft: Draft, site: LangSet) -> Response {
    draft.form.set_site(site);
    let needs_fixing = draft.error.is_some() || draft.file_error.is_some();
    render_form(NewEventPage { draft, error: None }, needs_fixing)
}

/// Creates an event, with any group links, and opens its guests, where invitations
/// start.
pub(in crate::admin) async fn create(
    State(state): State<AdminState>,
    Form(fields): Form<HashMap<String, String>>,
) -> Result<Response, PageError> {
    let token = form_token(fields.get("form_token").map(String::as_str));
    if let Some(first) = sent_before(&state.db, token).await? {
        return Ok(first);
    }
    let mut draft = Draft {
        looks: carried_looks(&fields),
        ..Draft::new(
            EventForm::from_fields(&fields),
            fields.get("groups").cloned().unwrap_or_default(),
        )
    };
    let checked = draft.form.details(Timestamp::now()).and_then(|details| {
        let looks = draft.looks.clone().check()?;
        Ok((details, group_lines(&draft.groups)?, looks))
    });
    let (details, groups, looks) = match checked {
        Ok(checked) => checked,
        Err(error) => {
            draft.error = Some(error);
            let site = site_languages(&state).await?;
            return Ok(page(draft, site));
        }
    };
    let mut tx = state.db.begin().await?;
    let maker = Host::current();
    let event = create_event(&mut tx, &details, &groups, &looks, Some(&maker.user)).await?;
    let page = format!("{}?created", paths::path(paths::EVENT, event.id));
    if let Some(first) = commit_once(&state.db, tx, token, &page, paths::HOME).await? {
        return Ok(first);
    }
    tracing::info!(event = %event.id, groups = groups.len(), "event created");
    Ok(redirect(&page))
}

/// How the event the form came from looks, as the form carries it, if it came from one.
fn carried_looks(fields: &HashMap<String, String>) -> Looks {
    let get = |name: &str| fields.get(name).map(String::as_str);
    let qr = || {
        Some(qr::Style {
            shape: Shape::from_code(get("qr_shape")?)?,
            color: get("qr_color")?.to_owned(),
            icon: Icon::from_code(get("qr_icon").unwrap_or("none"))?,
            emoji: get("qr_emoji").unwrap_or_default().to_owned(),
        })
    };
    let pages = || {
        Some(Style {
            look: Look::from_code(get("look")?)?,
            color_scheme: get("color_scheme").and_then(Theme::from_code),
            ascii_art: get("ascii_art").is_some(),
            title_emoji: get("title_emoji").is_some(),
            ascii_title: get("ascii_title").and_then(Lettering::from_code),
            css: get("css").unwrap_or_default().to_owned(),
        })
    };
    Looks {
        qr: qr(),
        pages: pages(),
    }
}

/// Reads an event file, uploaded or pasted, into the form for a new event, for the host
/// to check and create. Nothing is made yet.
pub(in crate::admin) async fn import(
    State(state): State<AdminState>,
    mut multipart: Multipart,
) -> Result<Response, PageError> {
    let text = lang::text();
    let site = site_languages(&state).await?;
    let file_error = |file: String, error: String| file_error(file, error, site);
    let (mut pasted, mut uploaded) = (String::new(), None);
    loop {
        let field = match multipart.next_field().await {
            Ok(Some(field)) => field,
            Ok(None) => break,
            Err(_) => return Ok(file_error(String::new(), text.error_no_file.clone())),
        };
        let name = field.name().unwrap_or_default().to_owned();
        let Ok(bytes) = field.bytes().await else {
            return Ok(file_error(String::new(), text.error_no_file.clone()));
        };
        if bytes.len() > MAX_BYTES {
            return Ok(file_error(String::new(), text.error_file_too_large.clone()));
        }
        match name.as_str() {
            "file" if !bytes.is_empty() => uploaded = Some(bytes),
            "text" => pasted = String::from_utf8_lossy(&bytes).into_owned(),
            _ => {}
        }
    }
    let file = match uploaded {
        Some(bytes) => match String::from_utf8(bytes.to_vec()) {
            Ok(file) => file,
            Err(_) => {
                return Ok(file_error(String::new(), text.error_file_not_text.clone()));
            }
        },
        None => pasted,
    };
    if file.trim().is_empty() {
        return Ok(file_error(file, text.error_no_file.clone()));
    }
    let read = EventFile::parse(&file).and_then(EventFile::into_form);
    let (form, groups, looks) = match read {
        Ok(read) => read,
        Err(err) => return Ok(file_error(file, err.message())),
    };
    // The form only carries how it looks along, so that's to be mended in the file.
    let looks = match looks.check() {
        Ok(looks) => looks,
        Err(error) => return Ok(file_error(file, error)),
    };
    // Filled in even when something needs fixing, which the form then says.
    let error = form
        .details(Timestamp::now())
        .and_then(|_| group_lines(&groups).map(drop))
        .err();
    let file_notice = filled(&text.imported_notice, "title", form.title());
    let draft = Draft {
        error,
        file_notice: Some(file_notice),
        looks,
        ..Draft::new(form, groups)
    };
    Ok(page(draft, site))
}

/// The page with the file kept to fix, and what's wrong with it.
fn file_error(file: String, error: String, site: LangSet) -> Response {
    let draft = Draft {
        file,
        file_error: Some(error),
        ..Draft::blank()
    };
    page(draft, site)
}
