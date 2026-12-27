//! Privacy and data: a copy of what the account holds, the consent that lets rows be ordered for
//! a profile, and moving a profile to another account.
//!
//! Netflix keeps the same three on its account pages: "Personal information access" and "Profile
//! transfer" under Security > Access and privacy, and "Privacy and data settings" on each profile
//! (`netflix-reference/09-account-settings-hierarchy-desktop-web.md`, verified 2026-10-11, and note
//! 137 against the live site on 2026-10-27). Here they are one card on the one settings page, after
//! Devices, which is where the web's settings already keep account access.
//!
//! Every word comes from the server. The keys below are not in `strings/` yet (that folder has one
//! owner), so each control draws only once its words exist: a control with no words would be a
//! button that answers a press and says nothing. The requests themselves are the contract's own
//! (`GET /v1/account/export`, `PUT /v1/consent`, `POST /v1/profiles/{id}/transfer`), sent through
//! the core with this session's token, so no token and no rule lives in this file.

use contract::account::{AccountExport, Consent, Profile, ProfileTransfer};
use contract::core_msg::HttpMethod;
use contract::error::{ErrorBody, ErrorCode};
use leptos::prelude::*;

use super::settings::ConfirmRow;
use super::{label_text, maybe_text};
use crate::host;
use crate::ports::files;
use crate::state::Shared;

pub const PRIVACY: &str = "settings.privacy";
pub const EXPORT: &str = "settings.export";
pub const EXPORT_HELP: &str = "settings.export.help";
pub const EXPORT_DONE: &str = "settings.export.done";
pub const PERSONAL: &str = "settings.personal";
pub const PERSONAL_HELP: &str = "settings.personal.help";
pub const TRANSFER: &str = "settings.transfer";
pub const TRANSFER_HELP: &str = "settings.transfer.help";
pub const TRANSFER_EMAIL: &str = "settings.transfer.email";
pub const TRANSFER_ASK: &str = "settings.transfer.ask";
pub const TRANSFER_DONE: &str = "settings.transfer.done";

/// The words each part of the card needs before it draws. One list per part, so the card can show
/// consent on a server that has those words and not yet the export's.
pub const CARD_WORDS: &[&str] = &[PRIVACY];
pub const CONSENT_WORDS: &[&str] = &[PERSONAL, PERSONAL_HELP];
pub const EXPORT_WORDS: &[&str] = &[EXPORT, EXPORT_HELP, EXPORT_DONE];
pub const TRANSFER_WORDS: &[&str] = &[
    TRANSFER,
    TRANSFER_HELP,
    TRANSFER_EMAIL,
    TRANSFER_ASK,
    TRANSFER_DONE,
];

/// The step-up retry tags this card hands to the settings page's one identity dialog.
pub const RETRY_EXPORT: &str = "privacy:export";
pub const RETRY_TRANSFER: &str = "privacy:transfer";

/// What a server said to one of this card's requests.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    Done,
    /// The account must confirm who it is first, and then the same request goes again.
    StepUp,
    /// Refused, with the label of the words to show: the server's own label where it gave one this
    /// language has, else the general failure.
    Refused(String),
}

const FAILED: &str = "problem-failed";

/// The export file's ending, kept apart so the name is never read as a label.
const FILE_END: &str = "json";

/// Read a status and a body into what the card does next.
pub fn answer(status: u32, body: &[u8]) -> Answer {
    if (200..300).contains(&status) {
        return Answer::Done;
    }
    let said = host::read::<ErrorBody>(body);
    if status == 403
        && said
            .as_ref()
            .is_some_and(|err| err.code == ErrorCode::StepUpRequired)
    {
        return Answer::StepUp;
    }
    Answer::Refused(
        said.map(|err| err.label)
            .filter(|label| !label.is_empty())
            .unwrap_or_else(|| FAILED.to_owned()),
    )
}

/// The words for a refusal: the server's label when this language has words for it, else the
/// general failure. Never an empty line.
fn refusal_text(shared: Shared, label: &str) -> String {
    maybe_text(shared, label).unwrap_or_else(|| label_text(shared, FAILED))
}

/// True when every key in `keys` has words on this server.
pub fn has_words(shared: Shared, keys: &[&str]) -> bool {
    keys.iter().all(|key| maybe_text(shared, key).is_some())
}

/// The account export, read on this app's wire and written out as plain, indented JSON: the shape
/// the contract calls "everything held about an account, in plain JSON". `None` for a body that is
/// not an export.
pub fn export_json(body: &[u8]) -> Option<String> {
    let export = host::read::<AccountExport>(body)?;
    serde_json::to_string_pretty(&export).ok()
}

/// The file the export is saved as, dated by the day it was asked for. `iso_now` is the browser's
/// own `Date.toISOString()`; a value that does not start with a date gives an undated name rather
/// than a wrong one.
pub fn export_file_name(iso_now: &str) -> String {
    let day = iso_now.get(..10).filter(|day| {
        let bytes = day.as_bytes();
        bytes.len() == 10
            && bytes[4] == b'-'
            && bytes[7] == b'-'
            && bytes
                .iter()
                .enumerate()
                .all(|(at, mark)| at == 4 || at == 7 || mark.is_ascii_digit())
    });
    match day {
        Some(day) => format!("account-export-{day}.{FILE_END}"),
        None => format!("account-export.{FILE_END}"),
    }
}

/// The profiles that may move: never the main one, and none at all when it is the only profile.
/// The server refuses both (`Door::transfer_profile`, `Refused("main_profile")`), so offering them
/// would be offering a refusal.
pub fn transferable(profiles: &[Profile]) -> Vec<Profile> {
    if profiles.len() <= 1 {
        return Vec::new();
    }
    profiles.iter().filter(|p| !p.main).cloned().collect()
}

/// `POST /v1/profiles/{id}/transfer`, for an id already made safe for an address.
pub fn transfer_path(encoded_id: &str) -> String {
    format!("/v1/profiles/{encoded_id}/transfer")
}

/// An address worth sending: trimmed, one `@` with something on each side, no spaces. The server
/// decides whether an account has it; this only stops a request that cannot be right.
pub fn plausible_email(raw: &str) -> Option<String> {
    let email = raw.trim();
    let (name, place) = email.split_once('@')?;
    let fits = !name.is_empty()
        && !place.is_empty()
        && !place.contains('@')
        && !email.chars().any(char::is_whitespace);
    fits.then(|| email.to_owned())
}

/// What the transfer part of the card is showing.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Moving {
    Closed,
    Form,
    /// The profile id and the address, waiting for the viewer to confirm.
    Asking(String, String),
}

/// Which profile the transfer picker shows as chosen: keep the viewer's selection while it is
/// still in `candidates`, otherwise fall back to the first transferable profile so the dropdown
/// never renders blank (`selectedIndex = -1`).
pub(crate) fn resolved_transfer_source(selected: &str, candidates: &[Profile]) -> String {
    if candidates.iter().any(|profile| profile.id == selected) {
        selected.to_owned()
    } else {
        candidates
            .first()
            .map(|profile| profile.id.clone())
            .unwrap_or_default()
    }
}

/// Whether the profile just transferred to another account was the one active in this session.
pub(crate) fn transferred_active_profile(active: Option<&str>, transferred: &str) -> bool {
    active == Some(transferred)
}

/// The privacy and data card.
///
/// `step_up` opens the settings page's identity dialog with a retry tag; once the account has
/// confirmed, the page writes that tag into `confirmed` and the request goes again from here.
#[component]
pub fn PrivacyCard(
    kids: Memo<bool>,
    step_up: Callback<&'static str>,
    confirmed: RwSignal<Option<String>>,
) -> impl IntoView {
    let shared = expect_context::<Shared>();
    // Consent is per session and the contract has no read for it, so the card does not claim an
    // answer it has not seen: neither choice shows as chosen until this page sets one.
    let consent = RwSignal::new(None::<bool>);
    let consent_trouble = RwSignal::new(None::<String>);
    let exporting = RwSignal::new(false);
    let exported = RwSignal::new(false);
    let export_trouble = RwSignal::new(None::<String>);
    let moving = RwSignal::new(Moving::Closed);
    let move_from = RwSignal::new(String::new());
    let move_to = RwSignal::new(String::new());
    let move_trouble = RwSignal::new(None::<String>);
    let moved = RwSignal::new(false);
    let pending_move = RwSignal::new(None::<(String, String)>);

    let set_consent = move |personal: bool| {
        consent_trouble.set(None);
        let body = host::write(&Consent { personal });
        host::ask(
            HttpMethod::Put,
            "/v1/consent",
            body,
            move |status, bytes| {
                match answer(status, &bytes) {
                    Answer::Done => consent.set(Some(personal)),
                    // Consent asks for no step up; a server that wants one is refusing.
                    Answer::StepUp => consent_trouble.set(Some(FAILED.to_owned())),
                    Answer::Refused(label) => consent_trouble.set(Some(label)),
                }
            },
        );
    };

    let export_now = move || {
        exporting.set(true);
        exported.set(false);
        export_trouble.set(None);
        host::ask(
            HttpMethod::Get,
            "/v1/account/export",
            None,
            move |status, bytes| {
                exporting.set(false);
                match answer(status, &bytes) {
                    Answer::Done => {
                        let saved = export_json(&bytes).is_some_and(|json| {
                            let now: String = js_sys::Date::new_0().to_iso_string().into();
                            files::save(
                                &export_file_name(&now),
                                "application/json",
                                json.as_bytes(),
                            )
                        });
                        if saved {
                            exported.set(true);
                        } else {
                            export_trouble.set(Some(FAILED.to_owned()));
                        }
                    }
                    Answer::StepUp => step_up.run(RETRY_EXPORT),
                    Answer::Refused(label) => export_trouble.set(Some(label)),
                }
            },
        );
    };

    let move_now = move |profile: String, email: String| {
        move_trouble.set(None);
        let encoded: String = js_sys::encode_uri_component(&profile).into();
        let body = host::write(&ProfileTransfer {
            to_account_email: email.clone(),
        });
        host::ask(
            HttpMethod::Post,
            &transfer_path(&encoded),
            body,
            move |status, bytes| match answer(status, &bytes) {
                Answer::Done => {
                    pending_move.set(None);
                    moving.set(Moving::Closed);
                    move_from.set(String::new());
                    move_to.set(String::new());
                    moved.set(true);
                    // The profile now belongs to the other account; drop it at once and, if the
                    // viewer was currently signed into that profile, return to the profile gate
                    // rather than staying bound to a server-cleared profile id.
                    let was_active = shared.session.with_untracked(|session| {
                        transferred_active_profile(
                            session.as_ref().and_then(|s| s.profile.as_deref()),
                            &profile,
                        )
                    });
                    shared
                        .profiles
                        .update(|list| list.retain(|p| p.id != profile));
                    if was_active {
                        host::go(contract::address::PROFILES);
                    }
                }
                Answer::StepUp => {
                    pending_move.set(Some((profile.clone(), email.clone())));
                    step_up.run(RETRY_TRANSFER);
                }
                Answer::Refused(label) => {
                    pending_move.set(None);
                    moving.set(Moving::Form);
                    move_trouble.set(Some(label));
                }
            },
        );
    };

    // The identity dialog said yes: send again whatever was waiting for it.
    Effect::new(move |_| {
        let Some(tag) = confirmed.get() else { return };
        match tag.as_str() {
            RETRY_EXPORT => {
                confirmed.set(None);
                export_now();
            }
            RETRY_TRANSFER => {
                confirmed.set(None);
                if let Some((profile, email)) = pending_move.get_untracked() {
                    move_now(profile, email);
                }
            }
            _ => {}
        }
    });

    let candidates = Memo::new(move |_| shared.profiles.with(|list| transferable(list)));
    let selected_from = move || resolved_transfer_source(&move_from.get(), &candidates.get());

    let submit_move = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        let from =
            resolved_transfer_source(&move_from.get_untracked(), &candidates.get_untracked());
        let Some(email) = plausible_email(&move_to.get_untracked()) else {
            move_trouble.set(Some(String::from("error.email")));
            return;
        };
        if from.is_empty() {
            return;
        }
        move_from.set(from.clone());
        move_trouble.set(None);
        moving.set(Moving::Asking(from, email));
    };

    let consent_shown = move || has_words(shared, CONSENT_WORDS);
    let export_shown = move || !kids.get() && has_words(shared, EXPORT_WORDS);
    let transfer_shown =
        move || !kids.get() && has_words(shared, TRANSFER_WORDS) && !candidates.get().is_empty();

    view! {
        {move || (has_words(shared, CARD_WORDS) && (consent_shown() || export_shown() || transfer_shown())).then(|| view! {
            <section class="settings-card settings-privacy" aria-labelledby="settings-privacy-head">
                <h2 id="settings-privacy-head">{move || label_text(shared, PRIVACY)}</h2>
                {move || consent_shown().then(|| view! {
                    <div class="settings-row settings-row-stack">
                        <div class="settings-row-text">
                            <span class="settings-label" id="settings-personal-label">{move || label_text(shared, PERSONAL)}</span>
                            <p class="settings-help">{move || label_text(shared, PERSONAL_HELP)}</p>
                        </div>
                        <div class="settings-choice" role="radiogroup" aria-labelledby="settings-personal-label">
                            {[(true, "settings.on"), (false, "settings.off")].into_iter().map(|(value, key)| view! {
                                <button
                                    type="button"
                                    role="radio"
                                    class="glass settings-toggle"
                                    class:chosen=move || consent.get() == Some(value)
                                    aria-checked=move || if consent.get() == Some(value) { "true" } else { "false" }
                                    on:click=move |_| set_consent(value)
                                >
                                    {move || label_text(shared, key)}
                                </button>
                            }).collect_view()}
                        </div>
                    </div>
                    {move || consent_trouble.get().map(|label| view! {
                        <p class="trouble" role="alert">{refusal_text(shared, &label)}</p>
                    })}
                })}
                {move || export_shown().then(|| view! {
                    <div class="settings-row settings-row-stack">
                        <div class="settings-row-text">
                            <span class="settings-label">{move || label_text(shared, EXPORT)}</span>
                            <p class="settings-help">{move || label_text(shared, EXPORT_HELP)}</p>
                        </div>
                        <button
                            class="glass settings-action"
                            type="button"
                            aria-busy=move || if exporting.get() { "true" } else { "false" }
                            disabled=move || exporting.get()
                            on:click=move |_| export_now()
                        >
                            {move || label_text(shared, EXPORT)}
                        </button>
                    </div>
                    {move || exported.get().then(|| view! {
                        <p class="settings-note" role="status">{label_text(shared, EXPORT_DONE)}</p>
                    })}
                    {move || export_trouble.get().map(|label| view! {
                        <p class="trouble" role="alert">{refusal_text(shared, &label)}</p>
                    })}
                })}
                {move || transfer_shown().then(|| view! {
                    <div class="settings-row settings-row-stack">
                        <div class="settings-row-text">
                            <span class="settings-label">{move || label_text(shared, TRANSFER)}</span>
                            <p class="settings-help">{move || label_text(shared, TRANSFER_HELP)}</p>
                        </div>
                        {move || (moving.get() == Moving::Closed).then(|| view! {
                            <button
                                class="glass settings-action"
                                type="button"
                                on:click=move |_| {
                                    moved.set(false);
                                    move_trouble.set(None);
                                    let initial = resolved_transfer_source(
                                        &move_from.get_untracked(),
                                        &candidates.get_untracked(),
                                    );
                                    move_from.set(initial);
                                    moving.set(Moving::Form);
                                }
                            >
                                {move || label_text(shared, TRANSFER)}
                            </button>
                        })}
                    </div>
                    {move || moved.get().then(|| view! {
                        <p class="settings-note" role="status">{label_text(shared, TRANSFER_DONE)}</p>
                    })}
                    {move || match moving.get() {
                        Moving::Closed => ().into_any(),
                        Moving::Form => view! {
                            <form class="settings-form" on:submit=submit_move>
                                <p class="field">
                                    <label class="field-name" for="settings-transfer-profile">
                                        {move || label_text(shared, "profiles.choose")}
                                    </label>
                                    <select
                                        id="settings-transfer-profile"
                                        prop:value=selected_from
                                        on:change=move |event| move_from.set(event_target_value(&event))
                                    >
                                        {move || {
                                            let list = candidates.get();
                                            let chosen_id =
                                                resolved_transfer_source(&move_from.get(), &list);
                                            list.into_iter()
                                                .map(|profile| {
                                                    let chosen = chosen_id == profile.id;
                                                    view! { <option value=profile.id selected=chosen>{profile.name}</option> }
                                                })
                                                .collect_view()
                                        }}
                                    </select>
                                </p>
                                <p class="field">
                                    <label class="field-name" for="settings-transfer-email">
                                        {move || label_text(shared, TRANSFER_EMAIL)}
                                    </label>
                                    <input
                                        id="settings-transfer-email"
                                        type="email"
                                        inputmode="email"
                                        autocomplete="off"
                                        required
                                        bind:value=move_to
                                    />
                                </p>
                                {move || move_trouble.get().map(|label| view! {
                                    <p class="trouble" role="alert">{refusal_text(shared, &label)}</p>
                                })}
                                <div class="row-of-buttons">
                                    <button class="solid" type="submit">
                                        {move || label_text(shared, "common.next")}
                                    </button>
                                    <button
                                        class="glass"
                                        type="button"
                                        on:click=move |_| {
                                            move_trouble.set(None);
                                            moving.set(Moving::Closed);
                                        }
                                    >
                                        {move || label_text(shared, "common.cancel")}
                                    </button>
                                </div>
                            </form>
                        }.into_any(),
                        Moving::Asking(profile, email) => view! {
                            <ConfirmRow
                                prompt_key=TRANSFER_ASK
                                on_confirm=Callback::new(move |()| move_now(profile.clone(), email.clone()))
                                on_cancel=Callback::new(move |()| moving.set(Moving::Form))
                            />
                        }.into_any(),
                    }}
                })}
            </section>
        })}
    }
}

#[cfg(test)]
mod tests {
    use contract::account::{Account, AccountExport, DeviceSession, Profile};
    use contract::error::ErrorBody;

    use super::{
        Answer, CARD_WORDS, CONSENT_WORDS, EXPORT_WORDS, TRANSFER_WORDS, answer, export_file_name,
        export_json, plausible_email, resolved_transfer_source, transfer_path, transferable,
        transferred_active_profile,
    };

    fn profile(id: &str, main: bool, kids: bool) -> Profile {
        Profile {
            id: id.to_owned(),
            name: id.to_owned(),
            kids,
            main,
            has_pin: false,
            avatar: None,
            language: None,
        }
    }

    fn wire_error(json: &str) -> Vec<u8> {
        let err: ErrorBody = serde_json::from_str(json).expect("valid ErrorBody");
        crate::host::write(&err).expect("wire bytes").0
    }

    #[test]
    fn an_answer_reads_done_step_up_and_the_server_s_own_refusal() {
        assert_eq!(answer(200, b""), Answer::Done);
        assert_eq!(answer(204, b""), Answer::Done);
        let step_up = wire_error(
            r#"{"code":"step_up_required","label":"settings.confirm_identity","build":"dev"}"#,
        );
        assert_eq!(answer(403, &step_up), Answer::StepUp);
        // The same code on another status is not a step up: only a 403 asks for one.
        assert_eq!(
            answer(401, &step_up),
            Answer::Refused(String::from("settings.confirm_identity"))
        );
        let kids = wire_error(r#"{"code":"refused","label":"error.kids_profile","build":"dev"}"#);
        assert_eq!(
            answer(403, &kids),
            Answer::Refused(String::from("error.kids_profile"))
        );
        let missing = wire_error(r#"{"code":"not_found","label":"error.not_found","build":"dev"}"#);
        assert_eq!(
            answer(404, &missing),
            Answer::Refused(String::from("error.not_found"))
        );
        // A body that is not an error, or no answer at all, is the general failure.
        assert_eq!(
            answer(500, b"not an error"),
            Answer::Refused(String::from("problem-failed"))
        );
        assert_eq!(
            answer(0, b""),
            Answer::Refused(String::from("problem-failed"))
        );
    }

    #[test]
    fn the_export_is_read_on_the_wire_and_saved_as_plain_json() {
        let export = AccountExport {
            account: Account {
                id: String::from("a-1"),
                email: String::from("viewer@example.test"),
                first_name: String::from("Ada"),
                last_name: String::from("Lovelace"),
                phone: None,
            },
            profiles: vec![
                profile("p-main", true, false),
                profile("p-kid", false, true),
            ],
            devices: vec![DeviceSession {
                id: String::from("s-1"),
                name: String::from("Laptop"),
                class: contract::client::DeviceClass::Web,
                last_seen_ms: 1_766_860_519_000,
                current: true,
            }],
        };
        let bytes = crate::host::write(&export).expect("wire bytes").0;
        let json = export_json(&bytes).expect("an export reads back");
        let back: serde_json::Value = serde_json::from_str(&json).expect("the file is JSON");
        assert_eq!(back["account"]["email"], "viewer@example.test");
        assert_eq!(back["profiles"][0]["id"], "p-main");
        assert_eq!(back["profiles"][1]["kids"], true);
        assert_eq!(back["devices"][0]["current"], true);
        assert!(
            json.contains('\n'),
            "the file is indented for a person to read"
        );
        assert_eq!(export_json(b"\xff\xff not an export"), None);
    }

    #[test]
    fn the_export_file_is_dated_by_the_day_it_was_asked_for() {
        assert_eq!(
            export_file_name("2026-12-27T18:35:19.000Z"),
            "account-export-2026-12-27.json"
        );
        assert_eq!(export_file_name("garbage"), "account-export.json");
        assert_eq!(export_file_name("2026/12/27T00"), "account-export.json");
        assert_eq!(export_file_name(""), "account-export.json");
    }

    #[test]
    fn only_a_profile_that_is_not_main_and_not_alone_may_move() {
        assert!(transferable(&[profile("only", true, false)]).is_empty());
        assert!(transferable(&[profile("solo", false, false)]).is_empty());
        let moving = transferable(&[
            profile("main", true, false),
            profile("kid", false, true),
            profile("guest", false, false),
        ]);
        let ids: Vec<&str> = moving.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, vec!["kid", "guest"]);
        assert_eq!(transfer_path("p%2F1"), "/v1/profiles/p%2F1/transfer");
    }

    #[test]
    fn an_address_must_look_like_one_before_it_is_sent() {
        assert_eq!(
            plausible_email("  second@example.test "),
            Some(String::from("second@example.test"))
        );
        assert_eq!(plausible_email("second"), None);
        assert_eq!(plausible_email("@example.test"), None);
        assert_eq!(plausible_email("second@"), None);
        assert_eq!(plausible_email("a@b@c"), None);
        assert_eq!(plausible_email("sec ond@example.test"), None);
    }

    #[test]
    fn transfer_selection_falls_back_to_first_candidate_and_detects_active_profile() {
        let list = vec![profile("kid", false, true), profile("guest", false, false)];
        assert_eq!(resolved_transfer_source("", &list), "kid");
        assert_eq!(resolved_transfer_source("missing", &list), "kid");
        assert_eq!(resolved_transfer_source("guest", &list), "guest");
        assert_eq!(resolved_transfer_source("guest", &[]), "");
        assert!(transferred_active_profile(Some("guest"), "guest"));
        assert!(!transferred_active_profile(Some("main"), "guest"));
        assert!(!transferred_active_profile(None, "guest"));
    }

    #[test]
    fn every_part_of_the_card_names_words_it_waits_for() {
        for keys in [CARD_WORDS, CONSENT_WORDS, EXPORT_WORDS, TRANSFER_WORDS] {
            assert!(!keys.is_empty());
            assert!(keys.iter().all(|key| key.starts_with("settings.")));
        }
    }
}
