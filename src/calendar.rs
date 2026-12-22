//! An event as a calendar file (iCalendar, RFC 5545): the guest's page offers it to
//! those coming (`web::calendar`), and reminders to them carry it. It holds the event
//! alone, as everyone invited sees it, and nothing about the guest: not their name, nor
//! unless they ask for it their link, which would let whoever sees their calendar answer
//! for them. A guest who keeps their calendar to themselves may want the way back to
//! their page in it, so the Update answer tab offers the file with the link too.
//!
//! A file, rather than a link to a calendar service, sends nothing to anyone else, and
//! needs no JavaScript: phones, computers and mail apps open it in their calendar.

use jiff::{SignedDuration, Timestamp, ZonedDateTime};

use crate::{
    db::event::Event,
    i18n::{Lang, fill},
};

/// How long an event with no set end lasts in a calendar.
pub const UNSET_LENGTH: SignedDuration = SignedDuration::from_hours(3);

/// Its media type.
pub const CONTENT_TYPE: &str = "text/calendar; charset=utf-8";

/// The file for the site at `base_url`, in `lang`, with the link to the guest's `page`
/// if they asked for it.
pub fn file(event: &Event, lang: Lang, base_url: &str, page: Option<&str>) -> String {
    ics(event, lang, host(base_url), page, Timestamp::now())
}

/// The site's host, which makes the event's id unique among everyone's calendars.
fn host(base_url: &str) -> &str {
    let rest = base_url
        .split_once("://")
        .map_or(base_url, |(_, rest)| rest);
    rest.split('/').next().unwrap_or(rest)
}

/// The calendar file: one event, its times in UTC, which every calendar shows in its own
/// zone.
fn ics(event: &Event, lang: Lang, host: &str, page: Option<&str>, now: Timestamp) -> String {
    let details = &event.details;
    let starts = details.starts_at.timestamp();
    let ends = details
        .ends_at
        .as_ref()
        .map_or(starts + UNSET_LENGTH, ZonedDateTime::timestamp);
    let mut lines = vec![
        "BEGIN:VCALENDAR".to_owned(),
        "VERSION:2.0".to_owned(),
        "PRODID:-//Innby//Innby//EN".to_owned(),
        "CALSCALE:GREGORIAN".to_owned(),
        "METHOD:PUBLISH".to_owned(),
        "BEGIN:VEVENT".to_owned(),
        // The same for every guest and every download, so adding it again updates it
        // in calendars that look.
        format!("UID:{}@{host}", event.id),
        format!("DTSTAMP:{}", utc(now)),
        format!("DTSTART:{}", utc(starts)),
        format!("DTEND:{}", utc(ends)),
        format!("SUMMARY:{}", text(details.title(lang))),
    ];
    if !details.location.is_empty() {
        lines.push(format!("LOCATION:{}", text(&details.location)));
    }
    // The link after the event's text, which every calendar shows; and as its URL,
    // which some show as a link of its own.
    let link = page.map(|page| fill(&lang.messages().calendar_link, &[("link", &page)]));
    let description = match (details.description(lang), link) {
        (description, None) => description.to_owned(),
        ("", Some(link)) => link,
        (description, Some(link)) => format!("{description}\n\n{link}"),
    };
    if !description.is_empty() {
        lines.push(format!("DESCRIPTION:{}", text(&description)));
    }
    if let Some(page) = page {
        lines.push(format!("URL:{page}"));
    }
    lines.extend(["END:VEVENT".to_owned(), "END:VCALENDAR".to_owned()]);
    lines.iter().map(|line| fold(line)).collect()
}

/// A moment in UTC, as `20261212T180000Z`.
fn utc(at: Timestamp) -> String {
    at.strftime("%Y%m%dT%H%M%SZ").to_string()
}

/// A text value, with the characters that mean something in the format escaped, and
/// line breaks as `\n`.
fn text(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => out.push_str("\\\\"),
            ';' => out.push_str("\\;"),
            ',' => out.push_str("\\,"),
            '\r' if chars.peek() == Some(&'\n') => {}
            '\r' | '\n' => out.push_str("\\n"),
            c => out.push(c),
        }
    }
    out
}

/// A line as the format wants it: no longer than 75 bytes, the rest on lines that start
/// with a space, never splitting a character, each ending in CRLF.
fn fold(line: &str) -> String {
    let mut out = String::with_capacity(line.len() + line.len() / 70 * 3 + 2);
    let mut width = 0;
    for c in line.chars() {
        if width + c.len_utf8() > 75 {
            out.push_str("\r\n ");
            width = 1;
        }
        out.push(c);
        width += c.len_utf8();
    }
    out.push_str("\r\n");
    out
}

#[cfg(test)]
mod tests;
