//! Account, playback, language, viewing history, and device settings.

use contract::account::{DeviceList, DeviceSession, ProfileSettings, ProfileUpdate};
use contract::command::{Command, SettingKey};
use contract::core_msg::{Action, HttpMethod, SessionState};
use contract::hello::{Language, LanguageList};
use leptos::prelude::*;

use super::label_text;
use crate::host;
use crate::ports::address;
use crate::state::Shared;

#[component]
fn ConfirmRow(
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
    let confirm_remove_others = RwSignal::new(false);
    let confirm_device = RwSignal::new(None::<String>);
    let busy_lang = RwSignal::new(false);

    let signed_in = move || {
        shared.session.with(|s| {
            s.as_ref()
                .is_some_and(|session| session.state == SessionState::SignedIn)
        })
    };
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

    let fetch_devices = move || {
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
                } else {
                    devices_error.set(true);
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
            fetch_devices();
        }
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
        host::read_words(shared, &code);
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
                {move || signed_in().then(|| view! {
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
                            prop:value=move || shared.lang.get()
                            on:change=change_language
                        >
                            {move || {
                                let list = languages.get();
                                if list.is_empty() {
                                    let current = shared.lang.get();
                                    let label = current.clone();
                                    return view! {
                                        <option value=current>{label}</option>
                                    }.into_any();
                                }
                                list.into_iter().map(|lang| view! {
                                    <option value=lang.code>{lang.name}</option>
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

                {move || signed_in().then(|| view! {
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
                                                        let encoded: String = js_sys::encode_uri_component(&id_del).into();
                                                        let path = format!("/v1/devices?id={encoded}");
                                                        host::ask(HttpMethod::Delete, &path, None, move |status, _| {
                                                            if (200..300).contains(&status) {
                                                                fetch_devices();
                                                            }
                                                        });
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
                                            host::ask(HttpMethod::Delete, "/v1/devices?others=true", None, move |status, _| {
                                                if (200..300).contains(&status) {
                                                    fetch_devices();
                                                }
                                            });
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
            "settings.playback",
            "settings.sign_out_everywhere",
            "settings.sign_out_everywhere.ask",
            "settings.title",
        ] {
            assert!(book.contains_key(key), "strings/en.json has no {key}");
        }
    }
}
