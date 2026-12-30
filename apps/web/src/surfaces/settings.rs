//! The account pages: a list of places down the side, and the one that is open beside it.
//!
//! The reference keeps each on an address of its own (`/account/security`, `/account/devices`). The
//! core has one address for all of ours, so the place is the part of it after the `#`, which the
//! browser's own Back walks through and a reload keeps.
//!
//! The desktop window (`apps/desktop/src/surfaces/settings.rs`) and the Mac (`MacSettings.swift`)
//! draw the same pages number for number. Change the style sheet first, then those two.

use contract::account::{
    Account, CodeSend, Confirm, DeviceList, DeviceSession, Profile, ProfileSettings, ProfileUpdate,
};
use contract::address as route_address;
use contract::command::{Command, SettingKey};
use contract::core_msg::{Action, HttpMethod, SessionState, SessionView};
use contract::error::{ErrorBody, ErrorCode};
use contract::hello::{Language, LanguageList};
use leptos::prelude::*;

use super::browse::Top;
use super::door::{Arrival, Field, put_on};
use super::watch::{CaptionBg, CaptionColor, CaptionSize, CaptionStyle};
use super::{brand_name, focus, icons, label_text, maybe_text, on_window, privacy, profile};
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

/// The name every session opened by this app gives itself.
const APP: &str = "web";

/// The names a session has when it was opened by a password: the app's code, and not a name a viewer
/// would know a device by.
const CODES: [&str; 5] = [APP, "apple", "desktop", "android", "tv"];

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
        .find(|said| !said.is_empty() && !CODES.contains(said))
        .unwrap_or_default()
        .to_owned()
}

/// The day a device was last seen, as the interface's language writes a day (`en-GB` for `en`,
/// full month name). Nothing for a session the server has no time for.
fn last_seen(at_ms: u64, lang: &str, digits: &str) -> Option<String> {
    super::words::moment_day(at_ms, lang, digits)
}

/// The places of these pages, in the order the menu lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Account,
    Devices,
    Profiles,
    Playback,
    Languages,
    Subtitles,
    Privacy,
}

impl Part {
    /// The places a viewer has. A kids profile has no account and no devices, and a visitor has
    /// only the language.
    fn shown(signed_in: bool, kids: bool) -> &'static [Self] {
        match (signed_in, kids) {
            (false, _) => &[Self::Languages],
            (true, true) => &[
                Self::Playback,
                Self::Languages,
                Self::Subtitles,
                Self::Privacy,
            ],
            (true, false) => &[
                Self::Account,
                Self::Devices,
                Self::Profiles,
                Self::Playback,
                Self::Languages,
                Self::Subtitles,
                Self::Privacy,
            ],
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Account => "settings.account",
            Self::Devices => "settings.devices",
            Self::Profiles => "profiles.manage",
            Self::Playback => "settings.playback",
            Self::Languages => "settings.languages",
            Self::Subtitles => "settings.subtitles",
            Self::Privacy => privacy::PRIVACY,
        }
    }

    const fn mark(self) -> &'static str {
        match self {
            Self::Account => icons::PERSON,
            Self::Devices => icons::DEVICES,
            Self::Profiles => icons::FACE,
            Self::Playback => icons::PREVIEW,
            Self::Languages => icons::GLOBE,
            Self::Subtitles => icons::SUBTITLES,
            Self::Privacy => icons::LOCK,
        }
    }

    /// The word that stands for this place in the address.
    const fn word(self) -> &'static str {
        match self {
            Self::Account => "account",
            Self::Devices => "devices",
            Self::Profiles => "profiles",
            Self::Playback => "playback",
            Self::Languages => "languages",
            Self::Subtitles => "subtitles",
            Self::Privacy => "privacy",
        }
    }
}

/// The place an address names, where this viewer has it, else the first they have.
fn part_at(word: &str, shown: &[Part]) -> Part {
    shown
        .iter()
        .find(|part| part.word() == word)
        .or_else(|| shown.first())
        .copied()
        .unwrap_or(Part::Languages)
}

/// How large the words of the sample are drawn, in pixels.
const fn sample_size(size: CaptionSize) -> u32 {
    match size {
        CaptionSize::Small => 18,
        CaptionSize::Medium => 24,
        CaptionSize::Large => 32,
    }
}

/// The id of the open place's heading, which names the page and takes the keyboard when it changes.
const HEAD: &str = "settings-head";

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

/// A row that says one thing about the account and changes nothing.
#[component]
fn FactRow(
    mark: &'static str,
    label: &'static str,
    #[prop(into)] value: Signal<String>,
) -> impl IntoView {
    let shared = expect_context::<Shared>();
    view! {
        <div class="settings-row">
            {icons::icon(mark)}
            <span class="settings-row-text">
                <span class="settings-name">{move || label_text(shared, label)}</span>
                <span class="settings-help"><bdi>{value}</bdi></span>
            </span>
        </div>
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

/// A row that is a few answers side by side, one of them chosen.
#[component]
pub(super) fn ChoiceRow<T>(
    id: &'static str,
    mark: &'static str,
    label: &'static str,
    #[prop(optional)] help: Option<&'static str>,
    /// Each answer and the label of its words.
    answers: Vec<(T, &'static str)>,
    /// The one chosen, or none while nobody has said.
    #[prop(into)]
    chosen: Signal<Option<T>>,
    on_choose: Callback<T>,
) -> impl IntoView
where
    T: Copy + PartialEq + Send + Sync + 'static,
{
    let shared = expect_context::<Shared>();
    view! {
        <div class="settings-row settings-row-choice">
            {icons::icon(mark)}
            <div class="settings-row-text">
                <span class="settings-name" id=id>{move || label_text(shared, label)}</span>
                {help.map(|key| view! {
                    <span class="settings-help">{move || label_text(shared, key)}</span>
                })}
            </div>
            <div class="settings-choice" role="radiogroup" aria-labelledby=id>
                {answers.into_iter().map(|(value, key)| view! {
                    <button
                        type="button"
                        role="radio"
                        class:chosen=move || chosen.get() == Some(value)
                        aria-checked=move || if chosen.get() == Some(value) { "true" } else { "false" }
                        on:click=move |_| on_choose.run(value)
                    >
                        {move || label_text(shared, key)}
                    </button>
                }).collect_view()}
            </div>
        </div>
    }
}

/// The question itself. A question that names a television has a second form for every other device,
/// under the same label with `_here` after it, and that one is asked wherever this server has it.
fn asked(say: impl Fn(&str) -> Option<String>, prompt: &str) -> String {
    say(&format!("{prompt}_here"))
        .or_else(|| say(prompt))
        .unwrap_or_default()
}

/// The question before something, in the place it was asked from. `grave` is for what cannot be
/// taken back.
#[component]
pub(super) fn ConfirmRow(
    prompt_key: &'static str,
    #[prop(optional)] grave: bool,
    on_confirm: Callback<()>,
    on_cancel: Callback<()>,
) -> impl IntoView {
    let shared = expect_context::<Shared>();
    let prompt = move || asked(|label| maybe_text(shared, label), prompt_key);
    view! {
        <div class="settings-confirm" role="group" aria-label=prompt>
            <p class="settings-confirm-text">{prompt}</p>
            <div class="row-of-buttons">
                <button class="solid" class:grave=grave type="button" on:click=move |_| on_confirm.run(())>
                    {move || label_text(shared, "common.done")}
                </button>
                <button class="quiet" type="button" on:click=move |_| on_cancel.run(())>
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
    let devices_read = RwSignal::new(false);
    let devices_error = RwSignal::new(false);
    let account = RwSignal::new(None::<Account>);
    let caption = RwSignal::new(CaptionStyle::default());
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
    // A request of the privacy card that the identity dialog let through, for the card to send
    // again (`privacy::PrivacyRows`).
    let privacy_confirmed = RwSignal::new(None::<String>);
    let privacy_step_up = Callback::new(move |tag: &'static str| {
        step_up_error.set(false);
        step_up_retry.set(Some(tag.to_owned()));
        step_up_open.set(true);
    });

    let signed_in = Memo::new(move |_| {
        shared.session.with(|s| {
            s.as_ref()
                .is_some_and(|session| session.state == SessionState::SignedIn)
        })
    });
    let is_kids = Memo::new(move |_| {
        shared.session.with(|s| {
            shared
                .profiles
                .with(|profiles| active_profile_is_kids(s.as_ref(), profiles))
        })
    });
    let named = RwSignal::new(address::fragment());
    // The menu over any page, this one too, can ask for the place that moves a profile.
    let sent = expect_context::<RwSignal<Option<Arrival>>>();
    Effect::new(move |_| {
        if sent.with(|sent| *sent == Some(Arrival::Transfer)) {
            sent.set(None);
            named.set(Part::Privacy.word().to_owned());
        }
    });
    // The browser's own Back and Forward change the word and nothing else.
    on_window(leptos::ev::hashchange, move |_| {
        named.set(address::fragment())
    });
    let part = Memo::new(move |_| {
        named.with(|word| part_at(word, Part::shown(signed_in.get(), is_kids.get())))
    });
    let open = move |next: Part| {
        if part.get_untracked() != next {
            address::set_fragment(next.word());
            named.set(next.word().to_owned());
        }
        host::window().scroll_to_with_x_and_y(0.0, 0.0);
        put_on(HEAD);
    };
    // A question asked on one place is not still open when the viewer comes back to it.
    Effect::new(move |_| {
        part.track();
        confirm_history.set(false);
        history_cleared.set(false);
        confirm_sign_out_all.set(false);
        confirm_delete_account.set(false);
        confirm_remove_others.set(false);
        confirm_device.set(None);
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
                    devices_read.set(true);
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
        if signed_in.get_untracked() {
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
                        caption.set(CaptionStyle::from_map(&settings.subtitle_style));
                    }
                },
            );
        }
        if signed_in.get_untracked() && !is_kids.get_untracked() {
            host::ask(
                HttpMethod::Get,
                "/v1/account",
                None,
                move |status, bytes| {
                    if (200..300).contains(&status) {
                        account.set(host::read::<Account>(&bytes));
                    }
                },
            );
        }
    });
    // Asked for when the place is opened and not before: the server may want a password first, and
    // nobody is asked for one to change a language.
    Effect::new(move |_| {
        if part.get() == Part::Devices && !devices_read.get_untracked() {
            fetch_devices();
        }
        if is_kids.get() {
            step_up_open.set(false);
        }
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
    let speak = move |code: String| {
        if busy_lang.get_untracked() || shared.lang.with_untracked(|now| *now == code) {
            return;
        }
        host::choose_language(shared, &code);
        let Some(profile_id) = active_profile_id() else {
            return;
        };
        busy_lang.set(true);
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
    };
    let change_caption = move |change: fn(&mut CaptionStyle, usize), to: usize| {
        caption.update(|style| change(style, to));
        host::act(Action::Command {
            command: Command::Setting {
                key: SettingKey::SubtitleStyle,
                value: caption.get_untracked().to_setting_json(),
            },
        });
    };
    let shut_step_up = move || {
        step_up_open.set(false);
        step_up_password.set(String::new());
        step_up_code.set(String::new());
        step_up_use_code.set(false);
        step_up_error.set(false);
    };

    let account_page = move || {
        let name = Signal::derive(move || {
            account.with(|held| {
                held.as_ref()
                    .map(|held| format!("{} {}", held.first_name, held.last_name))
                    .unwrap_or_default()
                    .trim()
                    .to_owned()
            })
        });
        let email = Signal::derive(account_email);
        view! {
            <div class="settings-card">
                {move || (!name.with(String::is_empty)).then(|| view! {
                    <FactRow mark=icons::PERSON label="settings.account_name" value=name/>
                })}
                <FactRow mark=icons::MAIL label="settings.account_email" value=email/>
            </div>
            <h2>{move || label_text(shared, "settings.title")}</h2>
            <div class="settings-card">
                <PressRow
                    mark=icons::SCREEN
                    label="settings.pair_tv"
                    on_press=Callback::new(move |()| host::go(route_address::ACTIVATE))
                />
                {[Part::Devices, Part::Profiles, Part::Privacy].into_iter().map(|to| view! {
                    <PressRow
                        mark=to.mark()
                        label=to.label()
                        on_press=Callback::new(move |()| open(to))
                    />
                }).collect_view()}
            </div>
            {move || if confirm_delete_account.get() {
                view! {
                    <div class="settings-card settings-last">
                        <ConfirmRow
                            prompt_key="settings.delete_account.ask"
                            grave=true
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
                        class="settings-grave settings-last"
                        type="button"
                        on:click=move |_| confirm_delete_account.set(true)
                    >
                        {move || label_text(shared, "settings.delete_account")}
                    </button>
                }.into_any()
            }}
        }
    };

    let device_row = move |device: DeviceSession| {
        let id = StoredValue::new(device.id.clone());
        let current = device.current;
        // This browser can say what it is. Another session has only what it was opened with.
        let here = (current && device.name == APP)
            .then(|| host::window().navigator().user_agent().ok())
            .flatten()
            .and_then(|agent| browser_name(&agent));
        let name = device_label(
            here.as_deref().unwrap_or(&device.name),
            &label_text(shared, "help.device"),
            &brand_name(shared),
        );
        let seen = shared.lang.with(|lang| {
            shared
                .digits
                .with(|digits| last_seen(device.last_seen_ms, lang, digits))
        });
        let asking = move || confirm_device.with(|asked| asked.as_ref() == Some(&id.get_value()));
        view! {
            <li>
                {move || if asking() {
                    view! {
                        <ConfirmRow
                            prompt_key="settings.device_remove.ask"
                            on_confirm=Callback::new(move |()| {
                                confirm_device.set(None);
                                remove_device_now(id.get_value());
                            })
                            on_cancel=Callback::new(move |()| confirm_device.set(None))
                        />
                    }.into_any()
                } else {
                    view! {
                        <div class="settings-row">
                            {icons::icon(icons::DEVICES)}
                            <div class="settings-row-text">
                                <span class="settings-name"><bdi>{name.clone()}</bdi></span>
                                {seen.clone().map(|day| view! { <span class="settings-help">{day}</span> })}
                            </div>
                            {if current {
                                view! {
                                    <span class="settings-tick" role="img" aria-label=label_text(shared, "say.chosen")>
                                        {icons::icon(icons::CHECK)}
                                    </span>
                                }.into_any()
                            } else {
                                view! {
                                    <button
                                        class="settings-small"
                                        type="button"
                                        on:click=move |_| confirm_device.set(Some(id.get_value()))
                                    >
                                        {label_text(shared, "settings.device_remove")}
                                    </button>
                                }.into_any()
                            }}
                        </div>
                    }.into_any()
                }}
            </li>
        }
    };
    let devices_page = move || {
        view! {
            {move || devices_error.get().then(|| view! {
                <p class="settings-note" role="alert">{label_text(shared, "problem-failed")}</p>
            })}
            {move || (!devices_read.get() && !devices_error.get()).then(|| view! {
                <p class="settings-note" role="status">{label_text(shared, "say.loading")}</p>
            })}
            {move || (!devices.with(Vec::is_empty)).then(|| view! {
                <ul class="settings-card settings-list">
                    {move || devices.get().into_iter().map(device_row).collect_view()}
                </ul>
            })}
            <div class="settings-card settings-more">
                <PressRow
                    mark=icons::SCREEN
                    label="settings.pair_tv"
                    on_press=Callback::new(move |()| host::go(route_address::ACTIVATE))
                />
                {move || devices.with(|list| list.iter().any(|d| !d.current)).then(|| {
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
        }
    };

    let to_faces = move |arrival: Arrival| {
        sent.set(Some(arrival));
        host::go(route_address::PROFILES);
    };
    let profiles_page = move || {
        let can_add = move || {
            let most = shared.hello.with(|hello| {
                hello
                    .as_ref()
                    .map_or(5, |hello| hello.limits.profiles_max as usize)
            });
            shared.profiles.with(Vec::len) < most
        };
        view! {
            <div class="settings-card">
                {move || shared.profiles.get().into_iter().map(|one| {
                    let id = StoredValue::new(one.id.clone());
                    let on = shared.session.with(|session| {
                        session.as_ref().and_then(|s| s.profile.as_ref()) == Some(&one.id)
                    });
                    let (kids, locked) = (one.kids, one.has_pin);
                    let name = one.name.clone();
                    view! {
                        <button
                            class="settings-row settings-press"
                            type="button"
                            on:click=move |_| to_faces(Arrival::Profile(id.get_value()))
                        >
                            <profile::Wears profile=Signal::stored(Some(one))/>
                            <span class="settings-row-text">
                                <span class="settings-name">
                                    <bdi>{name}</bdi>
                                    {locked.then(|| icons::icon(icons::LOCK))}
                                </span>
                                {kids.then(|| view! {
                                    <span class="settings-help">{label_text(shared, "profile.age.kids")}</span>
                                })}
                            </span>
                            {on.then(|| view! {
                                <span class="settings-tick" role="img" aria-label=label_text(shared, "say.chosen")>
                                    {icons::icon(icons::CHECK)}
                                </span>
                            })}
                            {icons::turning(icons::ONWARD)}
                        </button>
                    }
                }).collect_view()}
                {move || can_add().then(|| view! {
                    <div class="settings-add">
                        <button class="quiet" type="button" on:click=move |_| to_faces(Arrival::Add)>
                            {move || label_text(shared, "profile.add")}
                        </button>
                        <p>{move || label_text(shared, "profile.add.help")}</p>
                    </div>
                })}
            </div>
        }
    };

    let playback_page = move || {
        view! {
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
        }
    };

    let languages_page = move || {
        view! {
            <div class="settings-card" role="radiogroup" aria-labelledby=HEAD>
                {move || languages.get().into_iter().map(|one| {
                    let code = StoredValue::new(one.code);
                    let on = move || shared.lang.with(|now| code.with_value(|code| now == code));
                    view! {
                        <button
                            class="settings-row settings-press settings-pick"
                            type="button"
                            role="radio"
                            aria-checked=move || if on() { "true" } else { "false" }
                            on:click=move |_| speak(code.get_value())
                        >
                            <span class="settings-row-text">
                                <span class="settings-name"><bdi>{one.name}</bdi></span>
                            </span>
                            {move || on().then(|| icons::icon(icons::CHECK))}
                        </button>
                    }
                }).collect_view()}
            </div>
        }
    };

    let subtitles_page = move || {
        let sizes = [CaptionSize::Small, CaptionSize::Medium, CaptionSize::Large];
        let colors = [CaptionColor::White, CaptionColor::Yellow];
        let grounds = [CaptionBg::None, CaptionBg::Black];
        view! {
            <div class="settings-sample">
                <span style=move || {
                    let style = caption.get();
                    format!(
                        "font-size:{}px;color:{};background:{}",
                        sample_size(style.size),
                        style.color.css(),
                        style.background.css()
                    )
                }>
                    {move || label_text(shared, "settings.subtitle_preview")}
                </span>
            </div>
            <div class="settings-card settings-more">
                <ChoiceRow
                    id="settings-caption-size"
                    mark=icons::SUBTITLES
                    label="settings.subtitle_size"
                    answers=sizes.into_iter().enumerate().map(|(at, one)| (at, one.label())).collect()
                    chosen=Signal::derive(move || sizes.iter().position(|one| *one == caption.get().size))
                    on_choose=Callback::new(move |at| change_caption(|style, at| {
                        style.size = [CaptionSize::Small, CaptionSize::Medium, CaptionSize::Large][at];
                    }, at))
                />
                <ChoiceRow
                    id="settings-caption-color"
                    mark=icons::EDIT
                    label="settings.subtitle_color"
                    answers=colors.into_iter().enumerate().map(|(at, one)| (at, one.label())).collect()
                    chosen=Signal::derive(move || colors.iter().position(|one| *one == caption.get().color))
                    on_choose=Callback::new(move |at| change_caption(|style, at| {
                        style.color = [CaptionColor::White, CaptionColor::Yellow][at];
                    }, at))
                />
                <ChoiceRow
                    id="settings-caption-ground"
                    mark=icons::SCREEN
                    label="settings.subtitle_background"
                    answers=grounds.into_iter().enumerate().map(|(at, one)| (at, one.label())).collect()
                    chosen=Signal::derive(move || grounds.iter().position(|one| *one == caption.get().background))
                    on_choose=Callback::new(move |at| change_caption(|style, at| {
                        style.background = [CaptionBg::None, CaptionBg::Black][at];
                    }, at))
                />
            </div>
        }
    };

    let privacy_page = move || {
        view! {
            <div class="settings-card settings-privacy">
                <privacy::PrivacyRows
                    kids=is_kids
                    step_up=privacy_step_up
                    confirmed=privacy_confirmed
                />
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
            </div>
        }
    };

    let step_up = move || {
        let dialog = NodeRef::<leptos::html::Div>::new();
        focus::trap_modal(dialog);
        view! {
            <div class="gate-card settings-stepup-over">
            <div
                class="profile-form"
                node_ref=dialog
                role="dialog"
                aria-modal="true"
                aria-labelledby="settings-stepup-head"
            >
                <h2 id="settings-stepup-head">{move || label_text(shared, "settings.confirm_identity")}</h2>
                <form novalidate on:submit=submit_step_up>
                    {move || if step_up_use_code.get() {
                        view! { <Field id="settings-stepup-code" label="signin.code" fills="one-time-code" capitals=true value=step_up_code/> }
                    } else {
                        view! { <Field id="settings-stepup-password" label="signin.password" kind="password" fills="current-password" value=step_up_password/> }
                    }}
                    {move || step_up_error.get().then(|| view! {
                        <p class="door-trouble" role="alert">
                            {icons::icon(icons::ALERT)}
                            <span>{move || label_text(shared, if step_up_use_code.get() { "error.code" } else { "error.sign_in" })}</span>
                        </p>
                    })}
                    <div class="row-of-buttons">
                        <button class="solid" type="submit">
                            {move || label_text(shared, "common.done")}
                        </button>
                        <button class="glass" type="button" on:click=move |_| shut_step_up()>
                            {move || label_text(shared, "common.cancel")}
                        </button>
                    </div>
                    {move || if step_up_use_code.get() {
                        view! {
                            <button
                                class="settings-other-way"
                                type="button"
                                on:click=move |_| {
                                    step_up_use_code.set(false);
                                    step_up_code.set(String::new());
                                    step_up_error.set(false);
                                }
                            >
                                {move || label_text(shared, "signin.use_password")}
                            </button>
                        }.into_any()
                    } else {
                        view! {
                            <button class="settings-other-way" type="button" on:click=send_step_up_code>
                                {move || label_text(shared, "signin.use_code")}
                            </button>
                        }.into_any()
                    }}
                </form>
            </div>
            </div>
        }
    };

    view! {
        <div class="page settings-page">
            <Top bare=true/>
            <div class="settings-frame">
                <nav class="settings-menu" aria-label=move || label_text(shared, "settings.title")>
                    <button class="settings-back" type="button" on:click=move |_| host::go(route_address::HOME)>
                        {icons::turning(icons::BACK)}
                        <span>{move || label_text(shared, "common.back")}</span>
                    </button>
                    {move || Part::shown(signed_in.get(), is_kids.get()).iter().map(|place| {
                        let place = *place;
                        view! {
                            <button
                                class="settings-menu-item"
                                type="button"
                                aria-current=move || (part.get() == place).then_some("page")
                                on:click=move |_| open(place)
                            >
                                {icons::icon(place.mark())}
                                <span>{move || label_text(shared, place.label())}</span>
                            </button>
                        }
                    }).collect_view()}
                </nav>
                <main class="settings-body">
                    <h1 id=HEAD tabindex="-1">{move || label_text(shared, part.get().label())}</h1>
                    {move || match part.get() {
                        Part::Account => account_page().into_any(),
                        Part::Devices => devices_page().into_any(),
                        Part::Profiles => profiles_page().into_any(),
                        Part::Playback => playback_page().into_any(),
                        Part::Languages => languages_page().into_any(),
                        Part::Subtitles => subtitles_page().into_any(),
                        Part::Privacy => privacy_page().into_any(),
                    }}
                </main>
            </div>
            {move || step_up_open.get().then(step_up)}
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
            "settings.account_name",
            "settings.autoplay_next",
            "settings.autoplay_previews",
            "settings.clear_history",
            "settings.clear_history.ask",
            "settings.cleared",
            "settings.confirm_identity",
            "settings.delete_account",
            "settings.delete_account.ask",
            "settings.device_remove",
            "settings.device_remove.ask",
            "settings.devices",
            "settings.devices_sign_out_others",
            "settings.devices_sign_out_others.ask",
            "settings.history",
            "settings.languages",
            "profile.add",
            "profile.age.kids",
            "profiles.manage",
            "say.chosen",
            "say.loading",
            "settings.bg_black",
            "settings.bg_none",
            "settings.color_white",
            "settings.color_yellow",
            "settings.size_large",
            "settings.size_medium",
            "settings.size_small",
            "settings.subtitle_background",
            "settings.subtitle_color",
            "settings.subtitle_preview",
            "settings.subtitle_size",
            "settings.subtitles",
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
    fn an_address_opens_its_place_and_only_for_a_viewer_who_has_it() {
        use super::{Part, part_at};

        let adult = Part::shown(true, false);
        for part in adult {
            assert_eq!(part_at(part.word(), adult), *part);
        }
        assert_eq!(part_at("", adult), Part::Account);
        assert_eq!(part_at("nowhere", adult), Part::Account);
        // An account, its devices and its profiles are not a kids profile's, whatever is typed.
        let kids = Part::shown(true, true);
        for word in ["account", "devices", "profiles"] {
            assert_eq!(part_at(word, kids), Part::Playback);
        }
        assert_eq!(Part::shown(false, false), [Part::Languages]);
        assert_eq!(
            part_at("devices", Part::shown(false, false)),
            Part::Languages
        );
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
        // An app's code is not a name.
        assert_eq!(device_label("web", "Device", "B"), "Device");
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

    #[test]
    fn settings_spacing_modifiers_follow_settings_card() {
        let css = include_str!("../../style.css");
        let card = css
            .find(".settings-card {")
            .expect(".settings-card rule in style.css");
        for modifier in [".settings-more {", ".settings-last {"] {
            let at = css
                .find(modifier)
                .unwrap_or_else(|| panic!("{modifier} rule in style.css"));
            assert!(
                at > card,
                "{modifier} must follow .settings-card so its margin-top is not reset to 0"
            );
        }
    }

    #[test]
    fn a_question_that_names_a_television_is_asked_in_its_other_form_where_there_is_one() {
        use super::asked;
        let mut words = english();
        let label = "settings.sign_out_everywhere.ask";
        words.remove(&format!("{label}_here"));
        assert_eq!(asked(|key| words.get(key).cloned(), label), words[label]);
        words.insert(format!("{label}_here"), "Sign out here?".into());
        assert_eq!(
            asked(|key| words.get(key).cloned(), label),
            "Sign out here?"
        );
    }
}
