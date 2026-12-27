//! Account, playback, language, viewing history, and device settings.

use contract::account::{
    CodeSend, Confirm, DeviceList, DeviceSession, Profile, ProfileSettings, ProfileUpdate,
};
use contract::address as route_address;
use contract::command::{Command, SettingKey};
use contract::core_msg::{Action, HttpMethod, SessionState, SessionView};
use contract::error::{ErrorBody, ErrorCode};
use contract::hello::{Language, LanguageList};
use leptos::prelude::*;
use wasm_bindgen::JsCast;

use super::{brand_name, focus, icons, label_text, on_window, privacy};
use crate::host;
use crate::ports::address;
use crate::state::Shared;

/// True only when an HTTP 403 carries `ErrorCode::StepUpRequired` (distinct from Kids-profile or
/// policy refusals that return `ErrorCode::Refused`).
fn is_step_up_403(status: u32, body: &[u8]) -> bool {
    status == 403
        && host::read::<ErrorBody>(body).is_some_and(|err| err.code == ErrorCode::StepUpRequired)
}

/// True when the active signed-in session belongs to a Kids profile.
fn active_profile_is_kids(session: Option<&SessionView>, profiles: &[Profile]) -> bool {
    let Some(profile_id) = session
        .filter(|s| s.state == SessionState::SignedIn)
        .and_then(|s| s.profile.as_deref())
    else {
        return false;
    };
    profiles.iter().any(|p| p.id == profile_id && p.kids)
}

/// Strip spaces, hyphens, and lowercase letters from a typed one-time verification code.
fn normalize_step_up_code(raw: &str) -> String {
    raw.chars()
        .filter(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_ascii_uppercase()
}

/// The name every session opened by this app gives itself: the app's code, and not a name a viewer
/// would know a device by.
const APP: &str = "web";

/// The browser and the system it says it runs on, as `Firefox · Windows`. All of these are proper
/// names and are written the same in every language. `None` when it names no browser known here.
///
/// The order matters: most browsers also claim to be Safari, and several to be Chrome.
fn browser_name(agent: &str) -> Option<String> {
    let named = |table: &[(&str, &'static str)]| {
        table
            .iter()
            .find(|(mark, _)| agent.contains(mark))
            .map(|(_, name)| *name)
    };
    let browser = named(&[
        ("Edg", "Edge"),
        ("OPR/", "Opera"),
        ("SamsungBrowser/", "Samsung Internet"),
        ("Firefox/", "Firefox"),
        ("FxiOS/", "Firefox"),
        ("Chrome/", "Chrome"),
        ("CriOS/", "Chrome"),
        ("Safari/", "Safari"),
    ])?;
    let system = named(&[
        ("iPhone", "iPhone"),
        ("iPad", "iPad"),
        ("Android", "Android"),
        ("CrOS", "ChromeOS"),
        ("Mac OS X", "macOS"),
        ("Windows", "Windows"),
        ("Linux", "Linux"),
    ]);
    Some(system.map_or_else(
        || browser.to_owned(),
        |system| format!("{browser} · {system}"),
    ))
}

/// What a signed in device is called in the list: the name it gave, else the word for a device,
/// else the brand's own name.
///
/// A session can be opened with no name at all, and the server states no class for a listed device
/// (`server-api/src/routes/devices.rs`), so the word is the most that can be said of it.
fn device_label(name: &str, word: &str, brand: &str) -> String {
    [name, word, brand]
        .into_iter()
        .map(str::trim)
        .find(|said| !said.is_empty())
        .unwrap_or_default()
        .to_owned()
}

/// The day a device was last seen, as the interface's language writes a day. Nothing for a session
/// the server has no time for.
fn last_seen(at_ms: u64, lang: &str) -> Option<String> {
    if at_ms == 0 {
        return None;
    }
    let day = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(at_ms as f64));
    let shape = js_sys::Object::new();
    for (part, how) in [("day", "numeric"), ("month", "long"), ("year", "numeric")] {
        let _ = js_sys::Reflect::set(&shape, &part.into(), &how.into());
    }
    let lang = if lang.is_empty() { "en" } else { lang };
    Some(day.to_locale_date_string(lang, &shape).into())
}

/// The groups of this page, in the order it draws them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Account,
    Devices,
    Playback,
    Languages,
    Privacy,
}

impl Part {
    /// The groups a viewer has. A kids profile has no account and no devices, and a visitor has
    /// only the language.
    fn shown(signed_in: bool, kids: bool) -> Vec<Self> {
        match (signed_in, kids) {
            (false, _) => vec![Self::Languages],
            (true, true) => vec![Self::Playback, Self::Languages, Self::Privacy],
            (true, false) => vec![
                Self::Account,
                Self::Devices,
                Self::Playback,
                Self::Languages,
                Self::Privacy,
            ],
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Account => "settings.account",
            Self::Devices => "settings.devices",
            Self::Playback => "settings.playback",
            Self::Languages => "settings.languages",
            Self::Privacy => privacy::PRIVACY,
        }
    }

    /// The id of the group's heading, which names the group and is where the menu goes.
    const fn head(self) -> &'static str {
        match self {
            Self::Account => "settings-account-head",
            Self::Devices => "settings-devices-head",
            Self::Playback => "settings-playback-head",
            Self::Languages => "settings-lang-head",
            Self::Privacy => "settings-privacy-head",
        }
    }

    fn heading(self) -> Option<web_sys::HtmlElement> {
        host::window()
            .document()?
            .get_element_by_id(self.head())?
            .dyn_into()
            .ok()
    }

    fn show(self) {
        if let Some(heading) = self.heading() {
            heading.scroll_into_view();
        }
    }
}

/// Which group the page is scrolled to: the last whose heading has passed `line`, else the first.
/// `tops` are the headings' places down the page, in the order drawn.
///
/// At the end of the page the last groups cannot reach the line, so there it is the group the viewer
/// `asked` the menu for, else the last.
fn part_at(tops: &[(Part, f64)], line: f64, at_end: bool, asked: Option<Part>) -> Option<Part> {
    if at_end {
        return asked.or_else(|| tops.last().map(|(part, _)| *part));
    }
    tops.iter()
        .rev()
        .find(|(_, top)| *top <= line)
        .or_else(|| tops.first())
        .map(|(part, _)| *part)
}

/// How far under the top of the window a heading counts as reached: the page's own bar and a
/// little over.
const REACHED_PX: f64 = 120.0;

/// A row that is one control: its mark, its words, and where it leads.
#[component]
pub(super) fn PressRow(
    mark: &'static str,
    label: &'static str,
    #[prop(optional)] help: Option<&'static str>,
    #[prop(optional, into)] busy: Signal<bool>,
    on_press: Callback<()>,
) -> impl IntoView {
    let shared = expect_context::<Shared>();
    view! {
        <button
            class="settings-row settings-press"
            type="button"
            aria-busy=move || if busy.get() { "true" } else { "false" }
            disabled=move || busy.get()
            on:click=move |_| on_press.run(())
        >
            {icons::icon(mark)}
            <span class="settings-row-text">
                <span class="settings-name">{move || label_text(shared, label)}</span>
                {help.map(|key| view! {
                    <span class="settings-help">{move || label_text(shared, key)}</span>
                })}
            </span>
            {icons::turning(icons::ONWARD)}
        </button>
    }
}

/// A row that is one switch. The whole row answers, so a thumb need not find the switch.
#[component]
fn SwitchRow(
    mark: &'static str,
    label: &'static str,
    on: RwSignal<bool>,
    on_press: Callback<()>,
) -> impl IntoView {
    let shared = expect_context::<Shared>();
    view! {
        <button
            class="settings-row settings-press"
            type="button"
            role="switch"
            aria-checked=move || if on.get() { "true" } else { "false" }
            on:click=move |_| on_press.run(())
        >
            {icons::icon(mark)}
            <span class="settings-row-text">
                <span class="settings-name">{move || label_text(shared, label)}</span>
            </span>
            <span class="switch" aria-hidden="true"></span>
        </button>
    }
}

#[component]
pub(super) fn ConfirmRow(
    prompt_key: &'static str,
    on_confirm: Callback<()>,
    on_cancel: Callback<()>,
) -> impl IntoView {
    let shared = expect_context::<Shared>();
    view! {
        <div class="settings-confirm" role="group" aria-label=move || label_text(shared, prompt_key)>
            <p class="settings-confirm-text">{move || label_text(shared, prompt_key)}</p>
            <div class="row-of-buttons">
                <button class="solid" type="button" on:click=move |_| on_confirm.run(())>
                    {move || label_text(shared, "common.done")}
                </button>
                <button class="glass" type="button" on:click=move |_| on_cancel.run(())>
                    {move || label_text(shared, "common.cancel")}
                </button>
            </div>
        </div>
    }
}

#[component]
pub fn Settings() -> impl IntoView {
    let shared = expect_context::<Shared>();
    let loaded = RwSignal::new(false);
    let autoplay_next = RwSignal::new(true);
    let autoplay_previews = RwSignal::new(true);
    let languages = RwSignal::new(Vec::<Language>::new());
    let devices = RwSignal::new(Vec::<DeviceSession>::new());
    let devices_error = RwSignal::new(false);
    let confirm_history = RwSignal::new(false);
    let history_cleared = RwSignal::new(false);
    let confirm_sign_out_all = RwSignal::new(false);
    let confirm_delete_account = RwSignal::new(false);
    let confirm_remove_others = RwSignal::new(false);
    let confirm_device = RwSignal::new(None::<String>);
    let busy_lang = RwSignal::new(false);
    let step_up_open = RwSignal::new(false);
    let step_up_password = RwSignal::new(String::new());
    let step_up_code = RwSignal::new(String::new());
    let step_up_use_code = RwSignal::new(false);
    let step_up_error = RwSignal::new(false);
    let step_up_retry = RwSignal::new(None::<String>);
    let devices_loaded_for = RwSignal::new(None::<String>);
    // A request of the privacy card that the identity dialog let through, for the card to send
    // again (`privacy::PrivacyRows`).
    let privacy_confirmed = RwSignal::new(None::<String>);
    let privacy_step_up = Callback::new(move |tag: &'static str| {
        step_up_error.set(false);
        step_up_retry.set(Some(tag.to_owned()));
        step_up_open.set(true);
    });

    let at_part = RwSignal::new(Part::Languages);
    let asked = StoredValue::new(None::<Part>);
    let signed_in = move || {
        shared.session.with(|s| {
            s.as_ref()
                .is_some_and(|session| session.state == SessionState::SignedIn)
        })
    };
    let is_kids = Memo::new(move |_| {
        shared.session.with(|s| {
            shared
                .profiles
                .with(|profiles| active_profile_is_kids(s.as_ref(), profiles))
        })
    });
    let mark_part = move || {
        let window = host::window();
        let y = window.scroll_y().unwrap_or(0.0);
        let tops: Vec<(Part, f64)> = Part::shown(signed_in(), is_kids.get_untracked())
            .into_iter()
            .filter_map(|part| Some((part, f64::from(part.heading()?.offset_top()))))
            .collect();
        let tall = window
            .document()
            .and_then(|page| page.document_element())
            .map_or(f64::MAX, |page| f64::from(page.scroll_height()));
        let shown = window
            .inner_height()
            .ok()
            .and_then(|high| high.as_f64())
            .unwrap_or(0.0);
        // A page part of a pixel short of its end is at its end.
        let at_end = y + shown >= tall - 2.0;
        if !at_end {
            asked.set_value(None);
        }
        if let Some(part) = part_at(&tops, y + REACHED_PX, at_end, asked.get_value()) {
            at_part.set(part);
        }
    };
    on_window(leptos::ev::scroll, move |_| mark_part());
    Effect::new(move |_| {
        if let Some(first) = Part::shown(signed_in(), is_kids.get()).first() {
            at_part.set(*first);
        }
    });
    let account_email = move || {
        shared
            .session
            .with(|s| s.as_ref().and_then(|session| session.email.clone()))
            .unwrap_or_default()
    };
    let active_profile_id = move || {
        shared
            .session
            .with_untracked(|s| s.as_ref().and_then(|session| session.profile.clone()))
    };
    on_window(leptos::ev::keydown, move |event| {
        if event.key() == "Escape" && step_up_open.get_untracked() {
            step_up_open.set(false);
            step_up_password.set(String::new());
            step_up_code.set(String::new());
            step_up_use_code.set(false);
            step_up_error.set(false);
        }
    });

    let fetch_devices = move || {
        // This also runs from replies, which can arrive after the page has gone.
        if is_kids.try_get_untracked().unwrap_or(true) {
            return;
        }
        host::ask(
            HttpMethod::Get,
            "/v1/devices",
            None,
            move |status, bytes| {
                if (200..300).contains(&status)
                    && let Some(list) = host::read::<DeviceList>(&bytes)
                {
                    devices_error.set(false);
                    devices.set(list.devices);
                } else if is_step_up_403(status, &bytes) {
                    step_up_error.set(false);
                    step_up_retry.set(Some(String::from("devices")));
                    step_up_open.set(true);
                } else if status == 403 {
                    devices_error.set(false);
                    devices.set(Vec::new());
                } else {
                    devices_error.set(true);
                }
            },
        );
    };

    let delete_account_now = move || {
        host::ask(
            HttpMethod::Delete,
            "/v1/account",
            None,
            move |status, bytes| {
                if (200..300).contains(&status) {
                    host::act(Action::SignOut { everywhere: true });
                } else if is_step_up_403(status, &bytes) {
                    step_up_error.set(false);
                    step_up_retry.set(Some(String::from("delete_account")));
                    step_up_open.set(true);
                }
            },
        );
    };

    let remove_device_now = move |id_del: String| {
        let encoded: String = js_sys::encode_uri_component(&id_del).into();
        let path = format!("/v1/devices?id={encoded}");
        let retry_tag = format!("remove_device:{id_del}");
        host::ask(HttpMethod::Delete, &path, None, move |status, bytes| {
            if (200..300).contains(&status) {
                fetch_devices();
            } else if is_step_up_403(status, &bytes) {
                step_up_error.set(false);
                step_up_retry.set(Some(retry_tag));
                step_up_open.set(true);
            }
        });
    };

    let remove_others_now = move || {
        host::ask(
            HttpMethod::Delete,
            "/v1/devices?others=true",
            None,
            move |status, bytes| {
                if (200..300).contains(&status) {
                    fetch_devices();
                } else if is_step_up_403(status, &bytes) {
                    step_up_error.set(false);
                    step_up_retry.set(Some(String::from("remove_others")));
                    step_up_open.set(true);
                }
            },
        );
    };

    let send_step_up_code = move |_| {
        let email = account_email();
        if email.trim().is_empty() {
            step_up_error.set(true);
            return;
        }
        step_up_error.set(false);
        let body = host::write(&CodeSend { email });
        host::ask(HttpMethod::Post, "/v1/auth/code", body, move |status, _| {
            if (200..300).contains(&status) {
                step_up_use_code.set(true);
            } else {
                step_up_error.set(true);
            }
        });
    };

    let submit_step_up = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        let payload = if step_up_use_code.get_untracked() {
            let code = normalize_step_up_code(&step_up_code.get_untracked());
            if code.is_empty() {
                step_up_error.set(true);
                return;
            }
            Confirm {
                password: None,
                code: Some(code),
            }
        } else {
            let pw = step_up_password.get_untracked();
            if pw.is_empty() {
                step_up_error.set(true);
                return;
            }
            Confirm {
                password: Some(pw),
                code: None,
            }
        };
        let body = host::write(&payload);
        host::ask(
            HttpMethod::Post,
            "/v1/auth/confirm",
            body,
            move |status, _| {
                if (200..300).contains(&status) {
                    step_up_password.set(String::new());
                    step_up_code.set(String::new());
                    step_up_use_code.set(false);
                    step_up_error.set(false);
                    step_up_open.set(false);
                    match step_up_retry.try_get_untracked().flatten().as_deref() {
                        Some("devices") => fetch_devices(),
                        Some("delete_account") => delete_account_now(),
                        Some("remove_others") => remove_others_now(),
                        Some(tag) if tag.starts_with("remove_device:") => {
                            if let Some(id) = tag.strip_prefix("remove_device:") {
                                remove_device_now(id.to_owned());
                            }
                        }
                        Some(tag @ (privacy::RETRY_EXPORT | privacy::RETRY_TRANSFER)) => {
                            privacy_confirmed.set(Some(tag.to_owned()));
                        }
                        _ => {}
                    }
                } else {
                    step_up_error.set(true);
                }
            },
        );
    };

    Effect::new(move |_| {
        if loaded.get_untracked() {
            return;
        }
        loaded.set(true);
        host::ask(
            HttpMethod::Get,
            "/v1/languages",
            None,
            move |status, bytes| {
                if (200..300).contains(&status)
                    && let Some(list) = host::read::<LanguageList>(&bytes)
                {
                    languages.set(list.languages);
                }
            },
        );
        if signed_in() {
            host::ask(
                HttpMethod::Get,
                "/v1/profiles/me/settings",
                None,
                move |status, bytes| {
                    if (200..300).contains(&status)
                        && let Some(settings) = host::read::<ProfileSettings>(&bytes)
                    {
                        autoplay_next.set(settings.autoplay_next);
                        autoplay_previews.set(settings.autoplay_previews);
                    }
                },
            );
        }
    });
    Effect::new(move |_| {
        let profile = shared
            .session
            .with(|s| s.as_ref().and_then(|session| session.profile.clone()));
        let kids = is_kids.get();
        if !signed_in() || kids {
            devices.set(Vec::new());
            devices_loaded_for.set(None);
            if kids {
                step_up_open.set(false);
            }
            return;
        }
        if devices_loaded_for.get_untracked() == profile && profile.is_some() {
            return;
        }
        devices_loaded_for.set(profile);
        fetch_devices();
    });

    let toggle_next = move |()| {
        let next = !autoplay_next.get_untracked();
        autoplay_next.set(next);
        host::act(Action::Command {
            command: Command::Setting {
                key: SettingKey::AutoplayNext,
                value: if next { "true" } else { "false" }.to_owned(),
            },
        });
    };
    let toggle_previews = move |()| {
        let next = !autoplay_previews.get_untracked();
        autoplay_previews.set(next);
        host::act(Action::Command {
            command: Command::Setting {
                key: SettingKey::AutoplayPreviews,
                value: if next { "true" } else { "false" }.to_owned(),
            },
        });
    };
    let change_language = move |event: leptos::ev::Event| {
        let code = event_target_value(&event);
        if code.is_empty() {
            return;
        }
        busy_lang.set(true);
        host::choose_language(shared, &code);
        if let Some(profile_id) = active_profile_id() {
            let body = host::write(&ProfileUpdate {
                name: None,
                kids: None,
                avatar: None,
                language: Some(code.clone()),
            });
            let path = format!("/v1/profiles/{profile_id}");
            host::ask(HttpMethod::Patch, &path, body, move |_, _| {
                busy_lang.set(false);
            });
            shared.profiles.update(|list| {
                if let Some(profile) = list.iter_mut().find(|p| p.id == profile_id) {
                    profile.language = Some(code);
                }
            });
        } else {
            busy_lang.set(false);
        }
    };

    view! {
        <div class="sheet settings-page">
            <header class="sheet-top">
                <button
                    class="sheet-back"
                    aria-label=move || label_text(shared, "common.back")
                    on:click=move |_| address::back()
                >
                    {icons::turning(icons::BACK)}
                </button>
                <h1>{move || label_text(shared, "settings.title")}</h1>
            </header>
            <div class="settings-frame">
                // The groups by name, beside them on a wide window. A narrow one shows the groups
                // alone, where the page is short enough to thumb through.
                <nav class="settings-menu" aria-label=move || label_text(shared, "settings.title")>
                    {move || Part::shown(signed_in(), is_kids.get()).into_iter().map(|part| view! {
                        <button
                            class="settings-menu-item"
                            type="button"
                            aria-current=move || (at_part.get() == part).then_some("true")
                            on:click=move |_| {
                                part.show();
                                // The scroll is reported after this, and reads what was asked for.
                                asked.set_value(Some(part));
                                at_part.set(part);
                            }
                        >
                            {move || label_text(shared, part.label())}
                        </button>
                    }).collect_view()}
                </nav>
            <main class="settings-body">
                {move || step_up_open.get().then(|| {
                    let dialog = NodeRef::<leptos::html::Div>::new();
                    focus::trap_modal(dialog);
                    view! {
                        <div class="settings-stepup-scrim">
                        <div
                            class="settings-stepup"
                            node_ref=dialog
                            role="dialog"
                            aria-modal="true"
                            aria-labelledby="settings-stepup-head"
                        >
                            <h2 id="settings-stepup-head">{move || label_text(shared, "settings.confirm_identity")}</h2>
                            <form on:submit=submit_step_up>
                                {move || if step_up_use_code.get() {
                                    view! {
                                        <p class="field">
                                            <label class="field-name" for="settings-stepup-code">
                                                {move || label_text(shared, "signin.code")}
                                            </label>
                                            <input
                                                id="settings-stepup-code"
                                                type="text"
                                                inputmode="numeric"
                                                autocomplete="one-time-code"
                                                required
                                                bind:value=step_up_code
                                            />
                                        </p>
                                    }.into_any()
                                } else {
                                    view! {
                                        <p class="field">
                                            <label class="field-name" for="settings-stepup-password">
                                                {move || label_text(shared, "signin.password")}
                                            </label>
                                            <input
                                                id="settings-stepup-password"
                                                type="password"
                                                autocomplete="current-password"
                                                required
                                                bind:value=step_up_password
                                            />
                                        </p>
                                    }.into_any()
                                }}
                                {move || step_up_error.get().then(|| view! {
                                    <p class="trouble" role="alert">{move || label_text(shared, "problem-failed")}</p>
                                })}
                                <div class="row-of-buttons">
                                    <button class="solid" type="submit">
                                        {move || label_text(shared, "common.done")}
                                    </button>
                                    <button
                                        class="glass"
                                        type="button"
                                        on:click=move |_| {
                                            step_up_open.set(false);
                                            step_up_password.set(String::new());
                                            step_up_code.set(String::new());
                                            step_up_use_code.set(false);
                                            step_up_error.set(false);
                                        }
                                    >
                                        {move || label_text(shared, "common.cancel")}
                                    </button>
                                </div>
                                <div class="door-links">
                                    {move || if step_up_use_code.get() {
                                        view! {
                                            <button
                                                class="plain"
                                                type="button"
                                                on:click=move |_| {
                                                    step_up_use_code.set(false);
                                                    step_up_code.set(String::new());
                                                    step_up_error.set(false);
                                                }
                                            >
                                                {move || label_text(shared, "signin.password")}
                                            </button>
                                        }.into_any()
                                    } else {
                                        view! {
                                            <button class="plain" type="button" on:click=send_step_up_code>
                                                {move || label_text(shared, "signin.code.send")}
                                            </button>
                                        }.into_any()
                                    }}
                                </div>
                            </form>
                        </div>
                        </div>
                    }
                })}
                {move || (signed_in() && !is_kids.get()).then(|| view! {
                    <section class="settings-group" aria-labelledby=Part::Account.head()>
                        <h2 id=Part::Account.head()>{move || label_text(shared, Part::Account.label())}</h2>
                        <div class="settings-card">
                            <div class="settings-row">
                                {icons::icon(icons::MAIL)}
                                <div class="settings-row-text">
                                    <span class="settings-name">{move || label_text(shared, "settings.account_email")}</span>
                                    <span class="settings-help settings-value">{account_email}</span>
                                </div>
                            </div>
                            <PressRow
                                mark=icons::SCREEN
                                label="settings.pair_tv"
                                on_press=Callback::new(move |()| host::go(route_address::ACTIVATE))
                            />
                        </div>
                    </section>

                    <section class="settings-group" aria-labelledby=Part::Devices.head()>
                        <h2 id=Part::Devices.head()>{move || label_text(shared, Part::Devices.label())}</h2>
                        <div class="settings-card">
                            {move || devices_error.get().then(|| view! {
                                <p class="settings-note" role="status">{label_text(shared, "problem-failed")}</p>
                            })}
                            {move || (!devices.with(Vec::is_empty)).then(|| view! {
                            <ul class="settings-devices">
                                {move || devices.get().into_iter().map(|device| {
                                    let id = device.id.clone();
                                    let id_confirm = id.clone();
                                    let id_ask = id.clone();
                                    let current = device.current;
                                    // This browser can say what it is. Another session has only what
                                    // it was opened with.
                                    let here = (current && device.name == APP)
                                        .then(|| host::window().navigator().user_agent().ok())
                                        .flatten()
                                        .and_then(|agent| browser_name(&agent));
                                    let name = device_label(
                                        here.as_deref().unwrap_or(&device.name),
                                        &label_text(shared, "help.device"),
                                        &brand_name(shared),
                                    );
                                    let seen = shared.lang.with(|lang| last_seen(device.last_seen_ms, lang));
                                    let asking = move || confirm_device.get().as_deref() == Some(id_confirm.as_str());
                                    view! {
                                        <li class="settings-row settings-device">
                                            {icons::icon(icons::DEVICES)}
                                            <div class="settings-row-text">
                                                <span class="settings-name">
                                                    {name}
                                                    {current.then(|| view! {
                                                        <span class="chip chip-now">{label_text(shared, "settings.device_current")}</span>
                                                    })}
                                                </span>
                                                {seen.map(|day| view! { <span class="settings-help">{day}</span> })}
                                            </div>
                                            {move || if current {
                                                ().into_any()
                                            } else if asking() {
                                                let id_del = id.clone();
                                                view! {
                                                    <ConfirmRow
                                                        prompt_key="settings.device_remove.ask"
                                                        on_confirm=Callback::new(move |()| {
                                                            confirm_device.set(None);
                                                            remove_device_now(id_del.clone());
                                                        })
                                                        on_cancel=Callback::new(move |()| confirm_device.set(None))
                                                    />
                                                }.into_any()
                                            } else {
                                                let id_open = id_ask.clone();
                                                view! {
                                                    <button
                                                        class="settings-small"
                                                        type="button"
                                                        on:click=move |_| confirm_device.set(Some(id_open.clone()))
                                                    >
                                                        {label_text(shared, "settings.device_remove")}
                                                    </button>
                                                }.into_any()
                                            }}
                                        </li>
                                    }
                                }).collect_view()}
                            </ul>
                            })}
                            {move || (devices.with(|list| list.iter().any(|d| !d.current))).then(|| {
                                if confirm_remove_others.get() {
                                    view! {
                                        <ConfirmRow
                                            prompt_key="settings.devices_sign_out_others.ask"
                                            on_confirm=Callback::new(move |()| {
                                                confirm_remove_others.set(false);
                                                remove_others_now();
                                            })
                                            on_cancel=Callback::new(move |()| confirm_remove_others.set(false))
                                        />
                                    }.into_any()
                                } else {
                                    view! {
                                        <PressRow
                                            mark=icons::LEAVE
                                            label="settings.devices_sign_out_others"
                                            on_press=Callback::new(move |()| confirm_remove_others.set(true))
                                        />
                                    }.into_any()
                                }
                            })}
                            {move || if confirm_sign_out_all.get() {
                                view! {
                                    <ConfirmRow
                                        prompt_key="settings.sign_out_everywhere.ask"
                                        on_confirm=Callback::new(move |()| {
                                            confirm_sign_out_all.set(false);
                                            host::act(Action::SignOut { everywhere: true });
                                        })
                                        on_cancel=Callback::new(move |()| confirm_sign_out_all.set(false))
                                    />
                                }.into_any()
                            } else {
                                view! {
                                    <PressRow
                                        mark=icons::LEAVE
                                        label="settings.sign_out_everywhere"
                                        on_press=Callback::new(move |()| confirm_sign_out_all.set(true))
                                    />
                                }.into_any()
                            }}
                        </div>
                    </section>
                })}

                {move || signed_in().then(|| view! {
                    <section class="settings-group" aria-labelledby=Part::Playback.head()>
                        <h2 id=Part::Playback.head()>{move || label_text(shared, Part::Playback.label())}</h2>
                        <div class="settings-card">
                            <SwitchRow
                                mark=icons::NEXT
                                label="settings.autoplay_next"
                                on=autoplay_next
                                on_press=Callback::new(toggle_next)
                            />
                            <SwitchRow
                                mark=icons::PREVIEW
                                label="settings.autoplay_previews"
                                on=autoplay_previews
                                on_press=Callback::new(toggle_previews)
                            />
                        </div>
                    </section>
                })}

                <section class="settings-group" aria-labelledby=Part::Languages.head()>
                    <h2 id=Part::Languages.head()>{move || label_text(shared, Part::Languages.label())}</h2>
                    <div class="settings-card">
                    <div class="settings-row">
                        {icons::icon(icons::GLOBE)}
                        <label class="settings-row-text settings-name" for="settings-language-select">
                            {move || label_text(shared, "help.language")}
                        </label>
                        <span class="pick">
                        <select
                            id="settings-language-select"
                            aria-label=move || label_text(shared, "help.language")
                            disabled=move || busy_lang.get()
                            prop:value=move || {
                                languages.track();
                                shared.lang.get()
                            }
                            on:change=change_language
                        >
                            {move || {
                                let list = languages.get();
                                let current = shared.lang.get();
                                if list.is_empty() {
                                    let label = super::words::readable_language(&current, &current);
                                    return view! {
                                        <option value=current selected=true>{label}</option>
                                    }.into_any();
                                }
                                list.into_iter().map(|lang| {
                                    let is_selected = lang.code == current;
                                    view! {
                                        <option value=lang.code selected=is_selected>{lang.name}</option>
                                    }
                                }).collect_view().into_any()
                            }}
                        </select>
                        {icons::icon(icons::CARET)}
                        </span>
                    </div>
                    </div>
                </section>

                {move || signed_in().then(|| view! {
                    <section class="settings-group settings-privacy" aria-labelledby=Part::Privacy.head()>
                        <h2 id=Part::Privacy.head()>{move || label_text(shared, Part::Privacy.label())}</h2>
                        <div class="settings-card">
                            {move || if confirm_history.get() {
                                view! {
                                    <ConfirmRow
                                        prompt_key="settings.clear_history.ask"
                                        on_confirm=Callback::new(move |()| {
                                            confirm_history.set(false);
                                            history_cleared.set(true);
                                            host::act(Action::Command { command: Command::ClearHistory });
                                        })
                                        on_cancel=Callback::new(move |()| confirm_history.set(false))
                                    />
                                }.into_any()
                            } else {
                                view! {
                                    <PressRow
                                        mark=icons::HISTORY
                                        label="settings.clear_history"
                                        on_press=Callback::new(move |()| {
                                            history_cleared.set(false);
                                            confirm_history.set(true);
                                        })
                                    />
                                }.into_any()
                            }}
                            {move || history_cleared.get().then(|| view! {
                                <p class="settings-note" role="status">{label_text(shared, "settings.cleared")}</p>
                            })}
                            <privacy::PrivacyRows
                                kids=is_kids
                                step_up=privacy_step_up
                                confirmed=privacy_confirmed
                            />
                        </div>
                    </section>
                })}
                {move || (signed_in() && !is_kids.get()).then(|| view! {
                    <div class="settings-end">
                        {move || if confirm_delete_account.get() {
                            view! {
                                <div class="settings-card">
                                    <ConfirmRow
                                        prompt_key="settings.delete_account.ask"
                                        on_confirm=Callback::new(move |()| {
                                            confirm_delete_account.set(false);
                                            delete_account_now();
                                        })
                                        on_cancel=Callback::new(move |()| confirm_delete_account.set(false))
                                    />
                                </div>
                            }.into_any()
                        } else {
                            view! {
                                <button
                                    class="settings-delete"
                                    type="button"
                                    on:click=move |_| confirm_delete_account.set(true)
                                >
                                    {move || label_text(shared, "settings.delete_account")}
                                </button>
                            }.into_any()
                        }}
                    </div>
                })}
            </main>
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use crate::surfaces::tests_support::english;

    #[test]
    fn every_label_settings_names_is_in_the_strings_file() {
        let book = english();
        for key in [
            "common.back",
            "common.cancel",
            "common.done",
            "help.device",
            "problem-failed",
            "settings.account",
            "settings.account_email",
            "settings.autoplay_next",
            "settings.autoplay_previews",
            "settings.clear_history",
            "settings.clear_history.ask",
            "settings.cleared",
            "settings.confirm_identity",
            "settings.delete_account",
            "settings.delete_account.ask",
            "settings.device_current",
            "settings.device_remove",
            "settings.device_remove.ask",
            "settings.devices",
            "settings.devices_sign_out_others",
            "settings.devices_sign_out_others.ask",
            "settings.history",
            "settings.languages",
            "help.language",
            "settings.off",
            "settings.on",
            "settings.pair_tv",
            "settings.playback",
            "settings.sign_out_everywhere",
            "settings.sign_out_everywhere.ask",
            "settings.title",
            "signin.code",
            "signin.code.send",
            "signin.password",
        ] {
            assert!(book.contains_key(key), "strings/en.json has no {key}");
        }
    }

    #[test]
    fn the_menu_marks_the_group_the_page_is_scrolled_to() {
        use super::{Part, part_at};

        let tops = [
            (Part::Account, 100.0),
            (Part::Devices, 400.0),
            (Part::Privacy, 900.0),
        ];
        assert_eq!(part_at(&tops, 0.0, false, None), Some(Part::Account));
        assert_eq!(part_at(&tops, 399.0, false, None), Some(Part::Account));
        assert_eq!(part_at(&tops, 400.0, false, None), Some(Part::Devices));
        assert_eq!(part_at(&tops, 5000.0, false, None), Some(Part::Privacy));
        assert_eq!(part_at(&[], 0.0, false, None), None);
        assert_eq!(part_at(&tops, 450.0, true, None), Some(Part::Privacy));
        assert_eq!(
            part_at(&tops, 450.0, true, Some(Part::Devices)),
            Some(Part::Devices)
        );
        // An account and its devices are not a kids profile's, and a visitor has neither.
        assert!(!Part::shown(true, true).contains(&Part::Account));
        assert!(!Part::shown(true, true).contains(&Part::Devices));
        assert_eq!(Part::shown(false, false), [Part::Languages]);
    }

    #[test]
    fn a_browser_is_named_by_what_it_is_and_not_by_what_it_also_claims() {
        use super::browser_name;

        for (agent, name) in [
            (
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36",
                "Chrome · macOS",
            ),
            (
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36 Edg/143.0.0.0",
                "Edge · Windows",
            ),
            (
                "Mozilla/5.0 (iPhone; CPU iPhone OS 18_7 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Mobile/15E148 Safari/604.1",
                "Safari · iPhone",
            ),
            (
                "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Mobile Safari/537.36",
                "Chrome · Android",
            ),
            (
                "Mozilla/5.0 (X11; Linux x86_64; rv:140.0) Gecko/20100101 Firefox/140.0",
                "Firefox · Linux",
            ),
        ] {
            assert_eq!(browser_name(agent).as_deref(), Some(name));
        }
        assert_eq!(browser_name("curl/8.7.1"), None);
    }

    #[test]
    fn a_device_with_no_name_is_still_called_something() {
        use super::device_label;

        assert_eq!(device_label(" Living Room ", "Device", "B"), "Living Room");
        assert_eq!(device_label("", "Device", "B"), "Device");
        assert_eq!(device_label("  \t", "Device", "B"), "Device");
        // The words can still be on their way when the list arrives.
        assert_eq!(device_label("", "", "B"), "B");
    }

    #[test]
    fn step_up_403_distinguishes_step_up_required_from_kids_profile_refusal() {
        use contract::error::ErrorBody;

        use super::is_step_up_403;

        let wire = |json: &str| {
            let err: ErrorBody = serde_json::from_str(json).expect("valid ErrorBody");
            crate::host::write(&err).expect("wire bytes").0
        };

        let step_up = wire(
            r#"{"code":"step_up_required","label":"settings.confirm_identity","build":"dev"}"#,
        );
        let kids_refused = wire(r#"{"code":"refused","label":"error.kids_profile","build":"dev"}"#);

        assert!(is_step_up_403(403, &step_up));
        assert!(!is_step_up_403(403, &kids_refused));
        assert!(!is_step_up_403(401, &step_up));
        assert!(!is_step_up_403(403, b"not json"));
    }

    #[test]
    fn active_profile_is_kids_reflects_signed_in_profile_flag() {
        use contract::account::Profile;
        use contract::core_msg::{SessionState, SessionView};

        use super::active_profile_is_kids;

        let profiles = vec![
            Profile {
                id: String::from("p-adult"),
                name: String::from("Ibrahim"),
                kids: false,
                main: true,
                has_pin: false,
                avatar: None,
                language: None,
            },
            Profile {
                id: String::from("p-kids"),
                name: String::from("Kids"),
                kids: true,
                main: false,
                has_pin: false,
                avatar: None,
                language: None,
            },
        ];

        let kids_session: SessionView =
            serde_json::from_str(r#"{"state":"signed_in","email":"a@b.test","profile":"p-kids"}"#)
                .expect("valid SessionView");
        let adult_session = SessionView {
            profile: Some(String::from("p-adult")),
            ..kids_session.clone()
        };
        let signed_out = SessionView {
            state: SessionState::SignedOut,
            ..kids_session.clone()
        };

        assert!(active_profile_is_kids(Some(&kids_session), &profiles));
        assert!(!active_profile_is_kids(Some(&adult_session), &profiles));
        assert!(!active_profile_is_kids(Some(&signed_out), &profiles));
        assert!(!active_profile_is_kids(None, &profiles));
    }
}
