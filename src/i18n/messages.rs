//! Every user-facing string, from `locales/{code}.toml` with the gaps filled in from the
//! language's fallbacks (see `language`), as one struct per language.

use std::{borrow::Borrow, fmt::Display};

use serde::Serialize;

use super::{count, fill, read::readable};
use crate::{
    admin::role::Role,
    db::{
        access::EventRole,
        qr,
        rsvp::{NameDisplay, Response},
    },
    style::{Look, ascii::Lettering},
    theme::Theme,
};

readable! {
/// Every user-facing string. A language's file may leave any of them out, for its
/// fallbacks to fill in, but may not have others. `{name}` and the like in a text are filled in with `fill`.
#[derive(Debug, Serialize)]
pub struct Messages {
    /// What the language switch is, for screen readers.
    pub languages: String,
    pub theme: String,
    pub theme_auto: String,
    pub theme_light: String,
    pub theme_dark: String,
    /// The link to Innby's source, by its icon in the header.
    pub source_code: String,
    pub privacy_link: String,
    /// In the privacy notice, who sends the mail: a processor `INNBY_MAIL_PROCESSOR`
    /// names, or the host's own server.
    pub privacy_mail_processor: String,
    pub privacy_mail_own: String,
    /// Where the site runs: a provider `INNBY_HOSTING` names, or the host's own server.
    pub privacy_hosting: String,
    pub privacy_hosting_own: String,
    /// Who guests may complain to: the authority `INNBY_AUTHORITY_NAME` names, linked, or
    /// the one where they or the host are.
    pub privacy_authority: String,
    pub privacy_authority_any: String,

    // Event
    /// `strftime` format for dates and times, as jiff reads it, with `%A`, `%a`, `%B` and
    /// `%b` in the language's own names (`language.days` and the like).
    pub date_format: String,
    /// The same for a time alone, when an event ends on the day it starts.
    pub time_format: String,
    /// When an event starts and ends: `{start}`, and `{end}` as a time alone or as a date
    /// and time.
    pub when_until: String,
    pub when: String,
    pub place: String,
    pub site_intro: String,
    pub your_invitations: String,
    /// Remembered invitations to events that are over.
    pub past_invitations: String,
    pub rsvp_hint: String,

    // RSVP page
    pub greeting: String,
    /// Shown until the guest has answered: what we store and why (GDPR Art. 13/14). It's
    /// the whole notice in short, so it holds for whatever the event has: questions, a
    /// message board, games.
    pub first_visit_notice: String,
    /// To a guest who answered under an earlier version of the privacy notice, before a
    /// link to it, and the button that says they've seen it.
    pub notice_changed: String,
    pub notice_seen: String,
    pub keep_link: String,
    /// On a phone, the link at the top of the Event tab to the answer's form further down.
    pub answer_invitation: String,
    /// The heading of the answer's form on the Update answer tab, where the Event tab
    /// leads once the guest has answered.
    pub details_heading: String,
    /// The tabs of a guest's pages, and the bar's name for screen readers.
    pub tab_event: String,
    pub tab_guests: String,
    pub tab_you: String,
    pub tabs_label: String,
    pub device_heading: String,
    /// On the page of a guest who answered before the time or place changed.
    pub changed_notice: String,
    /// The empty pick for the host's question.
    pub choice_none: String,
    /// Under the open questions on the answer's form.
    pub open_answers_hint: String,
    pub calendar_hint: String,
    pub add_to_calendar: String,
    /// The file with the link to the guest's page, on Update answer: its heading, what
    /// it is, and the link to it.
    pub calendar_heading: String,
    pub calendar_with_link_text: String,
    pub calendar_with_link: String,
    /// Below the answer's form, before the guest has answered, ahead of `calendar_with_link`.
    pub calendar_keep_link: String,
    /// In that file, after the event's own text: "{link}" to the guest's page.
    pub calendar_link: String,
    /// The link beside where the event is, and what it does, in a tooltip.
    pub show_on_map: String,
    pub map_hint: String,
    /// The same where it opens the phone's own maps app, or Apple Maps.
    pub map_hint_app: String,
    pub map_hint_apple: String,
    pub saved: String,
    pub your_answer: String,
    /// For one who hasn't answered; one who has is shown the button they pressed.
    pub answer_pending: String,
    pub how_many: String,
    /// "{n} person".
    pub people_one: String,
    /// "{n} people".
    pub people_other: String,
    pub attend: String,
    /// For an invitation for two, a button beside `attend`. The name on it may be one
    /// person's or a couple's, so it says how many come in all, which is right for both.
    pub attend_two: String,
    pub decline: String,
    /// Once the guest has answered, the Event tab's link to change it on Update answer.
    pub change_answer: String,
    /// Taking the answer back, to not answered yet, on Update answer: the button, what
    /// it does, and the notice after.
    pub withdraw_answer: String,
    pub withdraw_hint: String,
    pub withdrawn_notice: String,
    pub reply_by: String,
    pub answers_closed: String,
    pub name_heading: String,
    pub change_name: String,
    /// Under the name of a guest who signed up themselves: they may change it once an hour.
    pub name_once_an_hour: String,
    /// They changed it less than an hour ago.
    pub name_error_busy: String,
    pub data_heading: String,
    pub data_text: String,
    pub export: String,
    pub delete_confirm: String,
    pub delete: String,
    pub save_link_title: String,
    pub save_link_text: String,

    // Remembering the guest on this device
    pub remember_device: String,
    pub remember_hint: String,
    pub remembered_text: String,
    pub forget_device: String,
    pub remembered_notice: String,
    pub forgotten_notice: String,
    /// On the front page, for a guest this device remembers.
    pub welcome_back: String,
    pub to_your_page: String,
    pub not_you: String,
    /// Forgets one invitation on this device, from the front page.
    pub forget_here: String,
    /// On each front-page invitation to an event this device remembers more than once,
    /// as when two people signed up through a group's link on one phone.
    pub remembered_twice: String,

    // Optional e-mail
    pub email_heading: String,
    pub email_intro: String,
    pub email_label: String,
    /// The consent statement next to the unticked box (GDPR Art. 7).
    pub email_consent: String,
    pub email_add: String,
    pub email_pending: String,
    pub email_pending_hint: String,
    pub email_confirmed: String,
    pub email_remove: String,
    pub email_sent_notice: String,
    pub email_removed_notice: String,
    pub email_confirmed_notice: String,
    pub invalid_email: String,
    pub consent_required: String,
    pub confirm_title: String,
    pub confirm_text: String,
    pub confirm_button: String,
    pub confirm_invalid_text: String,
    pub lost_link: String,
    pub lost_title: String,
    pub lost_text: String,
    pub lost_button: String,
    pub lost_sent_title: String,
    pub lost_sent_text: String,

    // Guest list
    pub guest_list_heading: String,
    /// The button to the guest list, which is on a page of its own.
    pub see_guest_list: String,
    pub back_to_sign_up: String,
    pub guest_list_coming: String,
    pub guest_list_pending: String,
    /// "+ {n} more", for guests who'd rather not be listed.
    pub guest_list_more: String,
    /// "{n} invitation", for how many have yet to reply.
    pub invitations_one: String,
    /// "{n} invitations".
    pub invitations_other: String,
    pub guest_list_empty: String,
    pub guest_list_note: String,
    /// After your own name on the guest list: "(you)".
    pub you: String,
    // Minigames on the guest's page
    pub games_heading: String,
    pub games_hint: String,
    pub play: String,
    /// In a high score table, for a guest who isn't on the guest list.
    pub a_guest: String,
    /// A host's name and role, signing their high score, as "Hagen (Editor)".
    pub host_signed: String,
    pub no_scores: String,
    pub col_player: String,
    pub col_score: String,
    /// Between whole seconds and hundredths: "12.34".
    pub decimal_mark: String,
    pub seconds: String,
    // The message board on the guest's page
    pub board_heading: String,
    /// What a guest may do: post too, or read and vote on what hosts post.
    pub board_hint_open: String,
    pub board_hint_hosts: String,
    /// An open board, for a guest whose name isn't on the guest list: hidden, with a link
    /// to show it (`board_show_name`), or as they aren't coming.
    pub board_hint_unlisted: String,
    pub board_hint_declined: String,
    pub board_show_name: String,
    /// Below the posts, folding out the form for a new thread, and its box's label.
    pub board_new: String,
    pub board_send: String,
    pub board_reply: String,
    pub board_delete: String,
    pub board_up: String,
    pub board_down: String,
    pub board_score: String,
    /// A post folded away for its score below zero: "{score}".
    pub board_folded: String,
    /// Read out beside a reply past the depth replies nest to, which lines up with the
    /// post it answers, for the "↪" and name the page shows: "{name}", as the board signs
    /// that post.
    pub board_answers: String,
    pub board_deleted: String,
    /// Beside a host's name on the board.
    pub board_host: String,
    /// A host's name and role, signing their post, as "Hagen (Editor)".
    pub board_signed: String,
    pub board_empty: String,
    pub board_posted: String,
    pub board_deleted_notice: String,
    /// The guest's own posts on Update answer, to delete, while the board isn't shown.
    pub posts_heading: String,
    pub posts_text: String,
    /// Under the box: the Markdown it takes, and "{n}" characters at most.
    pub board_format: String,
    /// "{n}" characters at most.
    pub board_error_body: String,
    /// Too many posts in an hour.
    pub board_error_busy: String,
    /// A post from a guest who isn't on the guest list.
    pub board_error_unlisted: String,
    /// A thread, or the board, holds "{n}" posts at most.
    pub board_error_thread: String,
    pub board_error_full: String,
    /// The links between pages: what they are, and "{n}" of "{count}".
    pub board_pages: String,
    pub board_previous: String,
    pub board_next: String,
    pub board_page: String,
    /// The post a reply answered was deleted meanwhile.
    pub board_error_gone: String,
    pub name_display_label: String,
    /// Saves how the name shows on its own, once answers have closed.
    pub name_display_save: String,
    pub display_full: String,
    pub display_partial: String,
    pub display_hidden: String,
    /// A choice with what others would see: "{label} ({name})".
    pub display_choice: String,

    // Group sign-up
    pub join_group: String,
    pub join_heading: String,
    /// What we store and why (GDPR Art. 13), shown where the data is collected; as
    /// `first_visit_notice`, it holds for whatever the guest's page then asks.
    pub join_notice: String,
    pub your_name: String,
    pub join_button: String,

    // Errors and outcomes
    pub invalid_party_size: String,
    pub invalid_choice: String,
    pub invalid_answer: String,
    pub invalid_name: String,
    pub confirm_delete: String,
    pub gone_title: String,
    pub gone_text: String,
    pub deleted_title: String,
    pub deleted_text: String,
    pub to_home: String,
    pub too_many_attempts: String,
    pub not_found_title: String,
    pub not_found_text: String,

    pub admin: AdminMessages,
    pub mail: Mails,
}
}

readable! {
/// The host's admin pages. Pairs ending in `_one` and `_other` are for one of something
/// and for any other number, picked with `count`.
#[derive(Debug, Serialize)]
pub struct AdminMessages {
    /// After "Innby" in the header and the page titles.
    pub admin: String,
    pub log_out: String,
    pub log_in: String,
    pub log_in_text: String,
    pub logged_out: String,
    pub user_name: String,
    pub password: String,
    pub wrong_login: String,
    pub too_many_logins: String,
    pub log_in_with: String,
    pub log_in_or: String,
    pub login_expired: String,
    pub login_cancelled: String,
    pub login_failed: String,
    pub no_role: String,
    pub forbidden: String,
    pub not_found: String,
    pub saved: String,
    pub events: String,
    /// What screen readers call the trail above a page's tabs.
    pub trail: String,
    pub no_events: String,
    pub new_event: String,
    pub create_event: String,
    pub event_created: String,
    pub event_deleted: String,
    pub details: String,
    /// The language an event is written in, chosen on its form.
    pub event_language: String,
    pub event_language_hint: String,
    pub event_title: String,
    pub event_description: String,
    pub event_location: String,
    pub event_starts: String,
    /// What a screen reader calls the time field beside a date's, as "Starts: time".
    pub time_of: String,
    pub event_ends: String,
    pub event_ends_hint: String,
    /// Under the Details tab's form: who's told of a new time or place.
    pub event_change_hint: String,
    pub event_question: String,
    pub event_choices: String,
    pub event_question_hint: String,
    pub event_open_questions: String,
    pub event_open_questions_hint: String,
    pub event_time_zone: String,
    pub event_deadline: String,
    pub event_deadline_hint: String,
    pub event_languages: String,
    pub event_languages_hint: String,
    /// The languages an event's pages are offered in, ticked in its form.
    pub event_offered: String,
    pub event_offered_hint: String,
    pub event_retention_hint: String,
    pub delete_event: String,
    pub error_event_title: String,
    pub error_event_text: String,
    pub error_event_control: String,
    pub error_event_time: String,
    pub error_event_deadline: String,
    pub error_event_ends: String,
    pub error_event_question: String,
    pub error_event_open_questions: String,
    pub error_event_past: String,
    pub error_time_zone: String,
    pub col_event: String,
    pub col_when: String,
    pub event_groups: String,
    pub event_groups_hint: String,
    pub import_event: String,
    pub import_hint: String,
    pub event_file: String,
    pub event_file_upload: String,
    pub read_file: String,
    pub imported_notice: String,
    pub copied_notice: String,
    pub export_event: String,
    pub export_hint: String,
    pub copy_event: String,
    pub error_event_groups: String,
    pub error_event_file: String,
    pub error_file_language: String,
    pub error_file_too_large: String,
    pub error_file_not_text: String,
    pub error_no_file: String,
    pub error_file_unversioned: String,
    pub error_file_version: String,
    pub error_file_kind: String,

    // The headcount
    pub coming_one: String,
    pub coming_other: String,
    pub parties_one: String,
    pub parties_other: String,
    pub not_coming: String,
    pub no_answer: String,

    // Invitations
    pub new_invitations: String,
    pub new_invitations_hint: String,
    pub names: String,
    /// Example lines in the empty box, one per line.
    pub names_placeholder: String,
    pub max_per_invitation: String,
    pub create_invitations: String,
    pub all_invitation_links: String,
    pub invitation_links: String,
    pub invitation_links_hint: String,
    pub no_invitations: String,
    pub invitations_created_one: String,
    pub invitations_created_other: String,

    // Group links
    pub group_links: String,
    pub group_links_hint: String,
    pub closed: String,
    pub no_groups: String,
    /// The label of a group's link field, for screen readers.
    pub link_for: String,
    /// A link to a guest's or group's page, beside its field. Browsers offer to copy a
    /// link that's held or right-clicked, which a button can't do without JavaScript.
    pub open_link: String,
    /// The same in a table, for screen readers; it starts with `open_link`.
    pub open_link_for: String,
    /// How to copy a link with `open_link`.
    pub copy_link_hint: String,
    pub new_groups: String,
    /// Example lines in the empty box, one per line.
    pub groups_placeholder: String,
    pub max_per_sign_up: String,
    pub create_groups: String,
    pub groups_created_one: String,
    pub groups_created_other: String,
    pub sign_up_link: String,
    pub group_link_hint_one: String,
    pub group_link_hint_other: String,
    pub group_link: String,
    pub group_new_link_hint: String,
    pub no_sign_ups: String,
    pub group_name: String,
    pub max_for_new_sign_ups: String,
    pub delete_group: String,
    pub group_in_use_hint: String,

    // QR codes
    pub qr_heading: String,
    pub qr_hint: String,
    pub qr_shape: String,
    pub qr_square: String,
    pub qr_rounded: String,
    pub qr_dots: String,
    pub qr_color: String,
    /// What goes in the middle of the code.
    pub qr_icon: String,
    pub qr_none: String,
    pub qr_heart: String,
    pub qr_star: String,
    pub qr_emoji: String,
    pub qr_save: String,
    pub qr_saved: String,
    pub qr_carried: String,
    /// Under the example code on the index page.
    pub qr_preview: String,
    pub qr_download: String,

    // How the event's pages look
    pub style: String,
    pub style_hint: String,
    /// Over the ready-made looks.
    pub style_look: String,
    pub look_innby: String,
    pub look_party: String,
    pub look_housewarming: String,
    pub look_elegant: String,
    pub look_summer: String,
    pub look_garden: String,
    pub look_christmas: String,
    pub look_halloween: String,
    pub look_neon: String,
    pub look_board_games: String,
    pub look_dnd: String,
    pub look_twilight_imperium: String,
    /// Which of the two a guest's page starts in: what suits the look, what the guest's
    /// device prefers, or `theme_light` or `theme_dark`.
    pub style_scheme: String,
    pub style_scheme_look: String,
    pub style_scheme_device: String,
    pub style_scheme_hint: String,
    /// The look's pictures around the page, and where that is.
    pub style_ascii_art: String,
    pub style_ascii_art_hint: String,
    pub style_title_emoji: String,
    /// Over the letters the title can be drawn in, and no such letters.
    pub style_ascii_title: String,
    pub style_ascii_hint: String,
    pub style_ascii_none: String,
    pub style_ascii_serif: String,
    pub style_ascii_sans: String,
    /// Over them all, for a title there can't be a drawing of, and in place of one of them,
    /// for a title that's too long for it.
    pub style_ascii_unfit: String,
    pub style_ascii_long: String,
    pub lettering_elegant: String,
    pub lettering_calligraphy: String,
    pub lettering_engraved: String,
    pub lettering_poster: String,
    pub lettering_pearls: String,
    pub lettering_typewriter: String,
    pub lettering_scary: String,
    pub lettering_christmas_card: String,
    pub lettering_blackletter: String,
    pub lettering_grimoire: String,
    pub lettering_modern: String,
    pub lettering_slanted: String,
    pub lettering_fine_line: String,
    pub lettering_shadow: String,
    pub lettering_light_bulbs: String,
    pub lettering_dollar_signs: String,
    pub lettering_arcade: String,
    pub lettering_tiles: String,
    pub lettering_hyperspace: String,
    pub style_css: String,
    pub style_css_hint: String,
    /// The link to docs/styling.md.
    pub style_css_guide: String,
    pub style_css_limit: String,
    pub style_save: String,
    pub style_saved: String,
    pub style_carried: String,
    /// The link to the event's page in its saved style.
    pub style_preview: String,
    /// On that page, whose guest is made up, and the way back.
    pub style_preview_note: String,
    pub style_preview_back: String,

    // Minigames
    pub games: String,
    pub games_hint: String,
    pub games_none: String,
    pub save_games: String,
    /// Hosts playing the games themselves: "{name}" is how their scores are signed.
    pub games_play: String,
    pub games_play_hint: String,
    pub games_join: String,
    /// Takes the host off the tables too: their name is only there beside their scores.
    pub games_leave: String,
    /// Deleting "{name}"'s score, for screen readers; it starts with `delete`.
    pub games_delete_score: String,

    // Message board
    pub board: String,
    pub board_hint: String,
    /// What the board is, each with what it means.
    pub board_state: String,
    pub board_off: String,
    pub board_off_hint: String,
    pub board_hidden: String,
    pub board_hidden_hint: String,
    pub board_hosts: String,
    pub board_hosts_hint: String,
    pub board_open: String,
    pub board_open_hint: String,
    pub save_board: String,
    /// While it's off: "{n}" posts kept.
    pub board_kept: String,
    pub board_new_host: String,

    // An event's sections in its tab bar, where they aren't a page's name, and the row
    // of a section's own pages
    pub section_invitations: String,
    pub section_settings: String,
    pub section_pages: String,
    // Access: roles for one event
    pub access: String,
    pub access_hint: String,
    /// With single sign-on: that its hosts are named by `sub`. `{name}` is the provider's.
    pub access_hint_sso: String,
    pub no_access: String,
    pub col_role: String,
    pub role_viewer: String,
    pub role_organiser: String,
    pub role_editor: String,
    pub roles_hint: String,
    pub give_access: String,
    pub remove_access: String,
    pub error_user_name: String,
    pub no_events_given: String,

    // Users: password users an admin makes
    pub users: String,
    pub users_hint: String,
    pub no_users: String,
    pub new_user: String,
    pub create_user: String,
    /// The name others see a user by, beside the user name they log in with.
    pub full_name: String,
    pub full_name_hint: String,
    pub save_name: String,
    pub role_admin: String,
    pub role_creator: String,
    pub role_none: String,
    pub users_roles_hint: String,
    pub password_hint: String,
    pub new_password: String,
    pub new_password_hint: String,
    pub set_password: String,
    pub save_role: String,
    pub delete_user: String,
    pub users_config: String,
    pub users_config_hint: String,
    pub error_role: String,
    pub error_password: String,
    pub error_new_user_name: String,
    pub error_user_taken: String,
    pub error_yourself: String,
    // A password user's own account, and a new password by mail
    pub account: String,
    /// "{name}": their user name.
    pub account_hint: String,
    /// "{name}": the name others see them by.
    pub account_name_hint: String,
    pub email: String,
    pub email_hint: String,
    pub save_email: String,
    pub error_email: String,
    pub error_email_taken: String,
    pub current_password: String,
    pub change_password: String,
    pub password_hint_self: String,
    pub error_current_password: String,
    pub forgot_password: String,
    pub forgot_title: String,
    pub forgot_hint: String,
    pub forgot_field: String,
    pub forgot_send: String,
    pub forgot_sent: String,
    pub too_many_resets: String,
    pub set_password_title: String,
    /// "{name}": whose password it is.
    pub set_password_hint: String,
    pub password_set_notice: String,
    pub link_dead: String,
    /// On the Users tab: what an address does for a user.
    pub user_email_hint: String,
    pub send_password_link: String,
    pub password_link_sent: String,
    pub error_password_or_email: String,
    pub no_password_yet: String,

    // Languages: which of them the site offers guests, for admins
    pub languages: String,
    pub languages_hint: String,
    pub languages_default_hint: String,
    pub languages_translated_hint: String,
    pub col_language: String,
    pub col_offered: String,
    pub col_default: String,
    pub col_fallback: String,
    pub col_translated: String,
    /// What the base language falls back to.
    pub fallback_none: String,
    /// How far a language is translated: `{percent}`, `{own}` texts of `{total}`.
    pub translated_share: String,
    /// What screen readers call a language's tick and its default button.
    pub offer_language: String,
    pub default_language: String,
    pub error_no_languages: String,
    pub error_default_language: String,

    // Guests
    pub guests: String,
    /// Under the guests' heading when the table shows one answer only.
    pub show_all: String,
    /// When the table shows one answer and nobody has given it.
    pub no_guests_shown: String,
    pub no_guests: String,
    pub download_csv: String,
    pub link: String,
    pub guest_link: String,
    pub guest_link_hint: String,
    pub new_link: String,
    pub new_link_hint: String,
    pub edit: String,
    pub name_or_household: String,
    pub max_people: String,
    pub save: String,
    pub delete: String,
    pub delete_guest: String,
    /// The hosts' note on a guest: its field, under the heading `col_note`, and who reads it.
    pub note_label: String,
    pub note_hint: String,
    pub save_note: String,

    // Reminders
    pub reminders: String,
    pub subscribers_one: String,
    pub subscribers_other: String,
    /// `{days}` is how long a sent reminder is remembered, and so keeps the next away.
    pub reminders_hint: String,
    pub send_reminders: String,
    pub reminders_queued_one: String,
    pub reminders_queued_other: String,
    pub change_notices_one: String,
    pub change_notices_other: String,
    /// Over the tally of picks for the host's question.
    pub tally_hint: String,
    /// How many guests answered an open question.
    pub open_answers_one: String,
    pub open_answers_other: String,
    /// Over a guest's answers to the open questions, on their page.
    pub answers_heading: String,

    // Responses
    pub responses: String,
    /// Beside the host's choices: those coming who picked none of them.
    pub no_pick: String,
    /// When the event has neither kind of question; a link to its details follows.
    pub no_questions: String,

    // Table columns and facts, also the CSV's header
    pub col_name: String,
    pub col_answer: String,
    pub col_choice: String,
    pub col_people: String,
    pub col_max_people: String,
    pub col_source: String,
    pub col_guest_list: String,
    pub col_email: String,
    pub col_answered: String,
    pub col_created: String,
    pub col_group: String,
    pub col_signed_up: String,
    pub col_people_each: String,
    pub col_link: String,
    pub col_note: String,

    // A guest's row
    pub answer_pending: String,
    pub answer_attending: String,
    pub answer_declined: String,
    pub source_invitation: String,
    /// A sign-up through a group's link.
    pub source_group: String,
    pub email_unconfirmed: String,
    pub email_confirmed: String,
    pub listed_full: String,
    pub listed_partial: String,
    pub listed_hidden: String,

    // Errors
    pub error_party_size: String,
    pub error_name: String,
    pub error_group_name: String,
    /// A batch line that needs fixing: "Line {n}: {error}".
    pub error_line: String,
    pub error_no_names: String,
    pub error_note: String,
    pub error_confirm_delete: String,
    pub error_group_in_use: String,
    pub error_qr_color: String,
    pub error_qr_emoji: String,
    pub error_css_long: String,
    pub error_css_character: String,
    pub error_css_loads: String,
    pub error_css_rule: String,
    pub error_css_backslash: String,
    pub error_css_unclosed: String,
    pub error_css_unopened: String,
}
}

impl AdminMessages {
    /// Takes references too, as templates pass them.
    pub fn qr_shape_name(&self, shape: impl Borrow<qr::Shape>) -> &str {
        match shape.borrow() {
            qr::Shape::Square => &self.qr_square,
            qr::Shape::Rounded => &self.qr_rounded,
            qr::Shape::Dots => &self.qr_dots,
        }
    }

    /// A host's role by its name in this language, as the users, access and sign-offs
    /// show it.
    pub fn role_name(&self, role: Role) -> &str {
        match role {
            Role::Viewer => &self.role_viewer,
            Role::Organiser => &self.role_organiser,
            Role::Editor => &self.role_editor,
            Role::Creator => &self.role_creator,
            Role::Admin => &self.role_admin,
        }
    }

    pub fn event_role_name(&self, role: impl Borrow<EventRole>) -> &str {
        self.role_name(Role::from(*role.borrow()))
    }

    /// A colour scheme for an event's pages to start in, light and dark by the names they
    /// have on the switch (`t`).
    pub fn scheme_name<'t>(&'t self, theme: impl Borrow<Theme>, t: &'t Messages) -> &'t str {
        match theme.borrow() {
            Theme::Auto => &self.style_scheme_device,
            theme => theme.label(t),
        }
    }

    pub fn look_name(&self, look: impl Borrow<Look>) -> &str {
        match look.borrow() {
            Look::Innby => &self.look_innby,
            Look::Party => &self.look_party,
            Look::Housewarming => &self.look_housewarming,
            Look::Elegant => &self.look_elegant,
            Look::Summer => &self.look_summer,
            Look::Garden => &self.look_garden,
            Look::Christmas => &self.look_christmas,
            Look::Halloween => &self.look_halloween,
            Look::Neon => &self.look_neon,
            Look::BoardGames => &self.look_board_games,
            Look::Dnd => &self.look_dnd,
            Look::TwilightImperium => &self.look_twilight_imperium,
        }
    }

    pub fn lettering_name(&self, lettering: impl Borrow<Lettering>) -> &str {
        match lettering.borrow() {
            Lettering::Elegant => &self.lettering_elegant,
            Lettering::Calligraphy => &self.lettering_calligraphy,
            Lettering::Engraved => &self.lettering_engraved,
            Lettering::Poster => &self.lettering_poster,
            Lettering::Pearls => &self.lettering_pearls,
            Lettering::Typewriter => &self.lettering_typewriter,
            Lettering::Scary => &self.lettering_scary,
            Lettering::ChristmasCard => &self.lettering_christmas_card,
            Lettering::Blackletter => &self.lettering_blackletter,
            Lettering::Grimoire => &self.lettering_grimoire,
            Lettering::Modern => &self.lettering_modern,
            Lettering::Slanted => &self.lettering_slanted,
            Lettering::FineLine => &self.lettering_fine_line,
            Lettering::Shadow => &self.lettering_shadow,
            Lettering::LightBulbs => &self.lettering_light_bulbs,
            Lettering::DollarSigns => &self.lettering_dollar_signs,
            Lettering::Arcade => &self.lettering_arcade,
            Lettering::Tiles => &self.lettering_tiles,
            Lettering::Hyperspace => &self.lettering_hyperspace,
        }
    }

    pub fn qr_icon_name(&self, icon: impl Borrow<qr::Icon>) -> &str {
        match icon.borrow() {
            qr::Icon::None => &self.qr_none,
            qr::Icon::Heart => &self.qr_heart,
            qr::Icon::Star => &self.qr_star,
            qr::Icon::Emoji => &self.qr_emoji,
        }
    }
}

readable! {
/// The mails, in plain text.
#[derive(Debug, Serialize)]
pub struct Mails {
    /// Under every mail.
    pub footer: String,
    /// After a reminder's text, when the event's calendar file is attached.
    pub calendar_attached: String,
    pub confirm_email: MailText,
    pub email_in_use: MailText,
    pub rsvp_link: MailText,
    pub reminder: MailText,
    /// The event's start, end or place changed.
    pub event_changed: MailText,
    /// To a host made in the admin UI: a link to set a new password, which they asked for,
    /// or a first one, which an admin asked for. `{name}`, `{url}`, and how long it works,
    /// `{hours}` or `{days}`.
    pub password_reset: MailText,
    pub password_set: MailText,
}
}

readable! {
#[derive(Debug, Serialize)]
pub struct MailText {
    pub subject: String,
    pub body: String,
}
}

impl Messages {
    /// "1 person", "3 people".
    pub fn people_count(&self, n: i32) -> String {
        let text = if n == 1 {
            &self.people_one
        } else {
            &self.people_other
        };
        fill(text, &[("n", &n)])
    }

    /// "1 invitation", "3 invitations".
    pub fn invitation_count(&self, n: impl Display) -> String {
        count(n, &self.invitations_one, &self.invitations_other)
    }

    /// "+ 3 more".
    pub fn more_guests(&self, n: impl Display) -> String {
        fill(&self.guest_list_more, &[("n", &n)])
    }

    /// The label for a guest list choice.
    pub fn name_display(&self, display: NameDisplay) -> &str {
        match display {
            NameDisplay::Full => &self.display_full,
            NameDisplay::Partial => &self.display_partial,
            NameDisplay::Hidden => &self.display_hidden,
        }
    }

    /// A guest's answer in the words of the button they pressed, e.g. "Two of us are
    /// coming", with how many where the form has a list to say it: "I'm coming · 3 people".
    pub fn answer(&self, response: Response, party_size: i32, max_party_size: i32) -> String {
        match (response, party_size, max_party_size) {
            (Response::Pending, ..) => self.answer_pending.clone(),
            (Response::Declined, ..) => self.decline.clone(),
            (Response::Attending, _, 1) | (Response::Attending, 1, 2) => self.attend.clone(),
            (Response::Attending, _, 2) => self.attend_two.clone(),
            (Response::Attending, ..) => {
                format!("{} · {}", self.attend, self.people_count(party_size))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use serde_json::Value;

    use super::*;
    use crate::i18n::{Lang, bold_count};

    /// The `{…}` placeholders in a text.
    fn placeholders(text: &str) -> BTreeSet<&str> {
        text.split('{')
            .skip(1)
            .filter_map(|part| part.split_once('}').map(|(key, _)| key))
            .collect()
    }

    /// Every text of `lang` next to the base language's, as `(key, base, text)`.
    fn next_to_base(lang: Lang) -> Vec<(String, String, String)> {
        fn walk(path: String, nb: &Value, other: &Value, out: &mut Vec<(String, String, String)>) {
            match (nb, other) {
                (Value::Object(nb), Value::Object(other)) => {
                    for (key, nb) in nb {
                        walk(format!("{path}{key}."), nb, &other[key], out);
                    }
                }
                (Value::String(nb), Value::String(other)) => {
                    out.push((path, nb.clone(), other.clone()));
                }
                mismatch => panic!("{path}: {mismatch:?}"),
            }
        }
        let [nb, other] =
            [Lang::base(), lang].map(|lang| serde_json::to_value(lang.messages()).unwrap());
        let mut out = Vec::new();
        walk(String::new(), &nb, &other, &mut out);
        out
    }

    #[test]
    fn languages_use_the_same_placeholders() {
        for &lang in Lang::all() {
            let texts = next_to_base(lang);
            assert!(texts.len() > 90, "{}", texts.len());
            for (key, base, text) in texts {
                assert_eq!(placeholders(&base), placeholders(&text), "{lang:?} {key}");
            }
        }
    }

    #[test]
    fn says_an_answer_as_its_button_does() {
        let (nb, zh) = (Lang::NB.messages(), Lang::ZH_HANS.messages());
        let coming = |size, max| nb.answer(Response::Attending, size, max);
        assert_eq!(coming(1, 1), "Jeg kommer");
        assert_eq!(coming(1, 2), "Jeg kommer");
        assert_eq!(coming(2, 2), "Vi er to som kommer");
        // More than two are picked from a list, which the button doesn't repeat.
        assert_eq!(coming(1, 3), "Jeg kommer · 1 person");
        assert_eq!(coming(3, 4), "Jeg kommer · 3 personer");
        assert_eq!(zh.answer(Response::Attending, 3, 3), "我会参加 · 3 人");
        assert_eq!(nb.answer(Response::Declined, 2, 2), "Jeg kan ikke");
        assert_eq!(nb.answer(Response::Pending, 1, 2), "Ikke svart ennå");
    }

    #[test]
    fn counts_people() {
        let [nb, nn, en, us] = [Lang::NB, Lang::NN, Lang::EN, Lang::EN_US].map(Lang::messages);
        let gb = Lang::EN_GB.messages();
        assert_eq!(en.people_count(1), "1 person");
        assert_eq!(gb.people_count(1), "1 guest");
        assert_eq!(nb.people_count(3), "3 personer");
        assert_eq!(nn.people_count(3), "3 personar");
        assert_eq!(us.people_count(2), "2 people");
        assert_eq!(en.more_guests(3), "+ 3 more");
        assert_eq!(en.invitation_count(1), "1 invitation");
        assert_eq!(nn.invitation_count(4), "4 invitasjonar");
        assert_eq!(nb.more_guests(1), "+ 1 til");
        assert_eq!(
            count(1, &us.admin.coming_one, &us.admin.coming_other),
            "1 person going"
        );
        assert_eq!(
            bold_count(3, &nb.admin.coming_one, &nb.admin.coming_other),
            "<strong>3</strong> personer kommer"
        );
    }
}
