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

use super::{focus, label_text, privacy};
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
    // again (`privacy::PrivacyCard`).
    let privacy_confirmed = RwSignal::new(None::<String>);
    let privacy_step_up = Callback::new(move |tag: &'static str| {
        step_up_error.set(false);
        step_up_retry.set(Some(tag.to_owned()));
        step_up_open.set(true);
    });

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
    let _keys = window_event_listener(leptos::ev::keydown, move |event| {
        if event.key() == "Escape" && step_up_open.get_untracked() {
            step_up_open.set(false);
            step_up_password.set(String::new());
            step_up_code.set(String::new());
            step_up_use_code.set(false);
            step_up_error.set(false);
        }
    });

    let fetch_devices = move || {
        if is_kids.get_untracked() {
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
                    match step_up_retry.get_untracked().as_deref() {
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

    let toggle_next = move |_| {
        let next = !autoplay_next.get_untracked();
        autoplay_next.set(next);
        host::act(Action::Command {
            command: Command::Setting {
                key: SettingKey::AutoplayNext,
                value: if next { "true" } else { "false" }.to_owned(),
            },
        });
    };
    let toggle_previews = move |_| {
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
                    class="plain"
                    aria-label=move || label_text(shared, "common.back")
                    on:click=move |_| address::back()
                >
                    {move || label_text(shared, "common.back")}
                </button>
                <h1>{move || label_text(shared, "settings.title")}</h1>
            </header>
            <main class="settings-body">
                {move || step_up_open.get().then(|| {
                    let dialog = NodeRef::<leptos::html::Div>::new();
                    focus::trap_modal(dialog);
                    view! {
                        <div
                            class="settings-card"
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
                    }
                })}
                {move || (signed_in() && !is_kids.get()).then(|| view! {
                    <section class="settings-card" aria-labelledby="settings-account-head">
                        <h2 id="settings-account-head">{move || label_text(shared, "settings.account")}</h2>
                        <div class="settings-row">
                            <span class="settings-label">{move || label_text(shared, "settings.account_email")}</span>
                            <span class="settings-value">{account_email}</span>
                        </div>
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
                                <button
                                    class="glass settings-action"
                                    type="button"
                                    on:click=move |_| confirm_sign_out_all.set(true)
                                >
                                    {move || label_text(shared, "settings.sign_out_everywhere")}
                                </button>
                            }.into_any()
                        }}
                        <button
                            class="glass settings-action"
                            type="button"
                            on:click=move |_| host::go(route_address::ACTIVATE)
                        >
                            {move || label_text(shared, "settings.pair_tv")}
                        </button>
                        {move || if confirm_delete_account.get() {
                            view! {
                                <ConfirmRow
                                    prompt_key="settings.delete_account.ask"
                                    on_confirm=Callback::new(move |()| {
                                        confirm_delete_account.set(false);
                                        delete_account_now();
                                    })
                                    on_cancel=Callback::new(move |()| confirm_delete_account.set(false))
                                />
                            }.into_any()
                        } else {
                            view! {
                                <button
                                    class="plain settings-action"
                                    type="button"
                                    on:click=move |_| confirm_delete_account.set(true)
                                >
                                    {move || label_text(shared, "settings.delete_account")}
                                </button>
                            }.into_any()
                        }}
                    </section>
                })}

                {move || signed_in().then(|| view! {
                    <section class="settings-card" aria-labelledby="settings-playback-head">
                        <h2 id="settings-playback-head">{move || label_text(shared, "settings.playback")}</h2>
                        <div class="settings-row">
                            <span>{move || label_text(shared, "settings.autoplay_next")}</span>
                            <button
                                type="button"
                                class="glass settings-toggle"
                                class:chosen=move || autoplay_next.get()
                                aria-pressed=move || if autoplay_next.get() { "true" } else { "false" }
                                on:click=toggle_next
                            >
                                {move || label_text(shared, if autoplay_next.get() { "settings.on" } else { "settings.off" })}
                            </button>
                        </div>
                        <div class="settings-row">
                            <span>{move || label_text(shared, "settings.autoplay_previews")}</span>
                            <button
                                type="button"
                                class="glass settings-toggle"
                                class:chosen=move || autoplay_previews.get()
                                aria-pressed=move || if autoplay_previews.get() { "true" } else { "false" }
                                on:click=toggle_previews
                            >
                                {move || label_text(shared, if autoplay_previews.get() { "settings.on" } else { "settings.off" })}
                            </button>
                        </div>
                    </section>
                })}

                <section class="settings-card" aria-labelledby="settings-lang-head">
                    <h2 id="settings-lang-head">{move || label_text(shared, "settings.languages")}</h2>
                    <div class="settings-row">
                        <label for="settings-language-select">{move || label_text(shared, "settings.languages")}</label>
                        <select
                            id="settings-language-select"
                            aria-label=move || label_text(shared, "settings.languages")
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
                    </div>
                </section>

                {move || signed_in().then(|| view! {
                    <section class="settings-card" aria-labelledby="settings-history-head">
                        <h2 id="settings-history-head">{move || label_text(shared, "settings.history")}</h2>
                        {move || history_cleared.get().then(|| view! {
                            <p class="settings-note" role="status">{label_text(shared, "settings.cleared")}</p>
                        })}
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
                                <button
                                    class="glass settings-action"
                                    type="button"
                                    on:click=move |_| {
                                        history_cleared.set(false);
                                        confirm_history.set(true);
                                    }
                                >
                                    {move || label_text(shared, "settings.clear_history")}
                                </button>
                            }.into_any()
                        }}
                    </section>
                })}

                {move || (signed_in() && !is_kids.get()).then(|| view! {
                    <section class="settings-card" aria-labelledby="settings-devices-head">
                        <h2 id="settings-devices-head">{move || label_text(shared, "settings.devices")}</h2>
                        {move || devices_error.get().then(|| view! {
                            <p class="settings-note">{label_text(shared, "problem-failed")}</p>
                        })}
                        <ul class="settings-devices">
                            {move || devices.get().into_iter().map(|device| {
                                let id = device.id.clone();
                                let id_confirm = id.clone();
                                let id_ask = id.clone();
                                let current = device.current;
                                let asking = move || confirm_device.get().as_deref() == Some(id_confirm.as_str());
                                view! {
                                    <li class="settings-device">
                                        <div class="settings-device-info">
                                            <strong>{device.name}</strong>
                                            {current.then(|| view! {
                                                <span class="chip chip-now">{label_text(shared, "settings.device_current")}</span>
                                            })}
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
                                                    class="plain"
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
                                    <button
                                        class="glass settings-action"
                                        type="button"
                                        on:click=move |_| confirm_remove_others.set(true)
                                    >
                                        {label_text(shared, "settings.devices_sign_out_others")}
                                    </button>
                                }.into_any()
                            }
                        })}
                    </section>
                })}

                {move || signed_in().then(|| view! {
                    <privacy::PrivacyCard
                        kids=is_kids
                        step_up=privacy_step_up
                        confirmed=privacy_confirmed
                    />
                })}
            </main>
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
