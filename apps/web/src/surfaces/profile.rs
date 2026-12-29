//! One profile's own settings.
//!
//! The pencils of "Manage Profiles" choose a profile and change nothing: a press opens this page
//! in the place of the faces, as the reference does (`/settings/<profile>`, "Manage profile and
//! preferences"). The page lists what the profile has, and each line opens the one page that
//! changes it. The arrow goes up one page at a time and ends at the pencils.
//!
//! Only what the server keeps for a profile that is not watching is here. How a profile plays and
//! how its subtitles look belong to the profile that is watching, and stay on the settings page.

use contract::account::{
    AvatarSet, AvatarSets, Confirm, PinSet, Profile, ProfileLimits, ProfileUpdate,
};
use contract::core_msg::HttpMethod;
use contract::hello::{Language, LanguageList};
use leptos::prelude::*;

use super::door::{CodeBoxes, Field, pin_digits, put_on, wears};
use super::settings::PressRow;
use super::{icons, label_text, maybe_text, on_window, safe_image_url, words};
use crate::host;
use crate::state::Shared;

const HEAD: &str = "profile-head";
const NAME: &str = "profile-edit-name";
const PASSWORD: &str = "profile-lock-password";
const NEW_PIN: &str = "profile-lock-pin";

/// The pages of one profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// What the profile has.
    All,
    /// Its name and its picture.
    Edit,
    Icon,
    Language,
    Lock,
}

impl Step {
    /// The page the arrow goes to. None leaves the profile.
    const fn up(self) -> Option<Self> {
        match self {
            Self::All => None,
            Self::Edit | Self::Language | Self::Lock => Some(Self::All),
            Self::Icon => Some(Self::Edit),
        }
    }

    const fn title(self, locked: bool) -> &'static str {
        match self {
            Self::All => "profile.settings",
            Self::Edit => "profile.edit",
            Self::Icon => "profile.icon",
            Self::Language => "profile.language",
            Self::Lock if locked => "profile.lock.remove",
            Self::Lock => "profile.lock",
        }
    }
}

/// The pages of the lock: who is asking, then the PIN, then the same PIN again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LockStep {
    Password,
    First,
    Second,
}

/// What a save sends: only what the viewer changed, and nothing at all when that is nothing.
fn changed(profile: &Profile, name: &str, avatar: Option<&str>) -> Option<ProfileUpdate> {
    let name = Some(name.trim()).filter(|name| *name != profile.name);
    let avatar = avatar.filter(|next| profile.avatar.as_deref() != Some(*next));
    (name.is_some() || avatar.is_some()).then(|| ProfileUpdate {
        name: name.map(str::to_owned),
        kids: None,
        avatar: avatar.map(str::to_owned),
        language: None,
    })
}

/// The words for what a profile may watch. The server holds the rule, and this only says it.
fn age_words(shared: Shared, kids: bool, limit: &str) -> Option<(String, String)> {
    let key = if kids { "kids" } else { limit };
    let name = maybe_text(shared, &format!("profile.age.{key}"))
        .or_else(|| words::filled(shared, "profile.age.limit", "age", limit))?;
    let help = maybe_text(shared, &format!("profile.age.{key}.help"))
        .or_else(|| maybe_text(shared, "profile.age.limit.help"))?;
    Some((name, help))
}

fn path_of(id: &str, rest: &str) -> String {
    let id: String = js_sys::encode_uri_component(id).into();
    format!("/v1/profiles/{id}{rest}")
}

/// The picture a profile wears, or its letter where the picture cannot be had.
#[component]
pub(super) fn Wears(#[prop(into)] profile: Signal<Option<Profile>>) -> impl IntoView {
    let shared = expect_context::<Shared>();
    let failed = RwSignal::new(None::<String>);
    let picture = move || {
        let profile = profile.get()?;
        let place = shared
            .profiles
            .with(|list| list.iter().position(|one| one.id == profile.id))
            .unwrap_or_default();
        wears(shared, place, &profile).filter(|url| failed.get().as_ref() != Some(url))
    };
    let letter = move || {
        profile
            .get()
            .and_then(|profile| profile.name.chars().next())
            .map(String::from)
    };
    view! {
        <span
            class="face"
            class:kids=move || profile.get().is_some_and(|profile| profile.kids)
            aria-hidden="true"
        >
            <span class="face-letter">{letter}</span>
            {move || picture().map(|url| {
                let missing = url.clone();
                view! {
                    <img
                        class="face-img"
                        src=url
                        alt=""
                        decoding="async"
                        on:error=move |_| failed.set(Some(missing.clone()))
                    />
                }
            })}
        </span>
    }
}

/// One profile's settings, for as long as the account has the profile.
#[component]
pub fn ProfileSettings(id: String, leave: Callback<()>) -> impl IntoView {
    let shared = expect_context::<Shared>();
    let id = StoredValue::new(id);
    let step = RwSignal::new(Step::All);
    let trouble = RwSignal::new(None::<&'static str>);
    let busy = RwSignal::new(false);
    let name = RwSignal::new(String::new());
    let avatar = RwSignal::new(None::<String>);
    let sets = RwSignal::new(Vec::<AvatarSet>::new());
    let languages = RwSignal::new(Vec::<Language>::new());
    let limit = RwSignal::new(None::<String>);
    let deleting = RwSignal::new(false);
    let profile = Memo::new(move |_| {
        shared.profiles.with(|list| {
            list.iter()
                .find(|profile| id.with_value(|id| profile.id == *id))
                .cloned()
        })
    });
    let locked = Memo::new(move |_| profile.with(|p| p.as_ref().is_some_and(|p| p.has_pin)));

    let turn_to = move |next: Step| {
        trouble.set(None);
        deleting.set(false);
        busy.set(false);
        step.set(next);
        put_on(if next == Step::Lock { PASSWORD } else { HEAD });
    };
    let up = move || match step.get_untracked().up() {
        Some(next) => turn_to(next),
        None => leave.run(()),
    };
    // A profile another device deleted has no page.
    Effect::new(move |_| {
        if profile.with(Option::is_none) {
            leave.run(());
        }
    });
    on_window(leptos::ev::keydown, move |event| {
        if event.key() == "Escape" {
            up();
        }
    });
    put_on(HEAD);

    let read = move |rest: &str, then: Callback<Vec<u8>>| {
        let path = id.with_value(|id| path_of(id, rest));
        host::ask(HttpMethod::Get, &path, None, move |status, bytes| {
            if (200..300).contains(&status) {
                then.try_run(bytes);
            }
        });
    };
    read(
        "/avatars",
        Callback::new(move |bytes: Vec<u8>| {
            if let Some(found) = host::read::<AvatarSets>(&bytes) {
                sets.set(found.sets);
            }
        }),
    );
    read(
        "/limits",
        Callback::new(move |bytes: Vec<u8>| {
            if let Some(found) = host::read::<ProfileLimits>(&bytes) {
                limit.set(Some(found.age_rating));
            }
        }),
    );
    host::ask(
        HttpMethod::Get,
        "/v1/languages",
        None,
        move |status, bytes| {
            if (200..300).contains(&status)
                && let Some(found) = host::read::<LanguageList>(&bytes)
            {
                let _ = languages.try_set(found.languages);
            }
        },
    );

    // One change to this profile. The answer is the profile as the server now has it.
    let send = move |change: ProfileUpdate| {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        trouble.set(None);
        let path = id.with_value(|id| path_of(id, ""));
        host::ask(
            HttpMethod::Patch,
            &path,
            host::write(&change),
            move |status, bytes| {
                let kept = (200..300)
                    .contains(&status)
                    .then(|| host::read::<Profile>(&bytes))
                    .flatten();
                if let Some(kept) = &kept {
                    shared.profiles.update(|list| {
                        if let Some(old) = list.iter_mut().find(|old| old.id == kept.id) {
                            old.clone_from(kept);
                        }
                    });
                }
                // The page may have gone while the answer was on its way.
                if busy.try_set(false).is_some() {
                    return;
                }
                if kept.is_some() {
                    turn_to(Step::All);
                } else {
                    trouble.set(Some("problem-failed"));
                }
            },
        );
    };
    let open_edit = Callback::new(move |()| {
        if let Some(profile) = profile.get_untracked() {
            name.set(profile.name);
            avatar.set(profile.avatar);
            turn_to(Step::Edit);
        }
    });
    let save = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        let typed = name.get_untracked();
        if typed.trim().is_empty() {
            trouble.set(Some("error.name"));
            put_on(NAME);
            return;
        }
        let Some(profile) = profile.get_untracked() else {
            return;
        };
        match changed(&profile, &typed, avatar.get_untracked().as_deref()) {
            Some(change) => send(change),
            None => turn_to(Step::All),
        }
    };
    let watching = Memo::new(move |_| {
        shared.session.with(|session| {
            session
                .as_ref()
                .and_then(|session| session.profile.clone())
                .is_some_and(|active| id.with_value(|id| active == *id))
        })
    });
    let speak = move |code: String| {
        // The words on the screen follow only the profile that is watching.
        if watching.get_untracked() {
            host::choose_language(shared, &code);
        }
        send(ProfileUpdate {
            name: None,
            kids: None,
            avatar: None,
            language: Some(code),
        });
    };
    let delete = move |_| {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        trouble.set(None);
        let path = id.with_value(|id| path_of(id, ""));
        let gone = id.get_value();
        host::ask(HttpMethod::Delete, &path, None, move |status, _| {
            if (200..300).contains(&status) {
                // The page closes itself: the account no longer has this profile.
                shared
                    .profiles
                    .update(|list| list.retain(|profile| profile.id != gone));
            } else if busy.try_set(false).is_none() {
                trouble.set(Some("problem-failed"));
            }
        });
    };
    let said = move || {
        trouble.get().map(|key| {
            view! {
                <p class="door-trouble" role="alert">
                    {icons::icon(icons::ALERT)}
                    <span>{label_text(shared, key)}</span>
                </p>
            }
        })
    };
    let spoken = move || {
        let code = profile.with(|p| p.as_ref().and_then(|p| p.language.clone()))?;
        let known = languages.with(|list| {
            list.iter()
                .find(|language| language.code == code)
                .map(|language| language.name.clone())
        });
        Some(known.unwrap_or_else(|| words::readable_language(&code, &code)))
    };

    let all = move || {
        view! {
            <section class="settings-card">
                <button class="settings-row settings-press" type="button" on:click=move |_| open_edit.run(())>
                    <Wears profile=profile/>
                    <span class="settings-row-text">
                        <span class="settings-name"><bdi>{move || profile.get().map(|p| p.name)}</bdi></span>
                        <span class="settings-help">{move || label_text(shared, "profile.settings.edit")}</span>
                    </span>
                    {icons::turning(icons::ONWARD)}
                </button>
                {move || if locked.get() {
                    view! {
                        <PressRow
                            mark=icons::LOCK
                            label="profile.lock.remove"
                            on_press=Callback::new(move |()| turn_to(Step::Lock))
                        />
                    }
                } else {
                    view! {
                        <PressRow
                            mark=icons::LOCK
                            label="profile.lock"
                            help="profile.settings.lock"
                            on_press=Callback::new(move |()| turn_to(Step::Lock))
                        />
                    }
                }}
            </section>
            <section class="settings-card">
                <button class="settings-row settings-press" type="button" on:click=move |_| turn_to(Step::Language)>
                    {icons::icon(icons::GLOBE)}
                    <span class="settings-row-text">
                        <span class="settings-name">{move || label_text(shared, "profile.language")}</span>
                        <span class="settings-help">
                            {move || spoken().unwrap_or_else(|| label_text(shared, "profile.language.help"))}
                        </span>
                    </span>
                    {icons::turning(icons::ONWARD)}
                </button>
                {move || {
                    let kids = profile.with(|p| p.as_ref().is_some_and(|p| p.kids));
                    let (title, help) = age_words(shared, kids, &limit.get()?)?;
                    Some(view! {
                        <div class="settings-row">
                            {icons::icon(icons::PERSON)}
                            <span class="settings-row-text">
                                <span class="settings-name">{title}</span>
                                <span class="settings-help">{help}</span>
                            </span>
                        </div>
                    })
                }}
            </section>
            {said}
            // The first profile of an account stays, and so does the one that is watching.
            {move || (!watching.get() && profile.with(|p| p.as_ref().is_some_and(|p| !p.main))).then(|| {
                if deleting.get() {
                    view! {
                        <div class="settings-card">
                            <div class="settings-confirm" role="group" aria-labelledby="profile-delete-ask">
                                <p id="profile-delete-ask" class="settings-confirm-text">
                                    {move || label_text(shared, "profile.delete.ask")}
                                </p>
                                <div class="row-of-buttons">
                                    <button class="profile-gone" type="button" disabled=move || busy.get() on:click=delete>
                                        {move || label_text(shared, "profile.delete")}
                                    </button>
                                    <button class="quiet" type="button" on:click=move |_| deleting.set(false)>
                                        {move || label_text(shared, "common.cancel")}
                                    </button>
                                </div>
                            </div>
                        </div>
                    }.into_any()
                } else {
                    view! {
                        <button class="settings-delete" type="button" on:click=move |_| deleting.set(true)>
                            {move || label_text(shared, "profile.delete")}
                        </button>
                    }.into_any()
                }
            })}
        }
    };
    let edit = move || {
        let shown = Signal::derive(move || {
            profile.get().map(|mut profile| {
                profile.avatar = avatar.get();
                profile
            })
        });
        view! {
            <form class="profile-edit" novalidate on:submit=save>
                <button
                    class="profile-face"
                    type="button"
                    disabled=move || sets.with(Vec::is_empty)
                    aria-label=move || label_text(shared, "say.avatar_pick")
                    on:click=move |_| turn_to(Step::Icon)
                >
                    <Wears profile=shown/>
                    {move || (!sets.with(Vec::is_empty)).then(|| view! {
                        <span class="profile-face-pencil" aria-hidden="true">{icons::icon(icons::EDIT)}</span>
                    })}
                </button>
                <Field id=NAME label="profile.name" value=name/>
                {said}
                <div class="row-of-buttons">
                    <button class="go" type="submit" class:working=move || busy.get()>
                        {move || label_text(shared, "common.save")}
                    </button>
                    <button class="quiet" type="button" on:click=move |_| turn_to(Step::All)>
                        {move || label_text(shared, "common.cancel")}
                    </button>
                </div>
            </form>
        }
    };
    let icon = move || {
        sets.get()
            .into_iter()
            .map(|set| {
                let set_name = set.name.clone();
                view! {
                    <section class="avatar-set">
                        <h2>{set.name}</h2>
                        <div class="avatar-grid">
                            {set.pictures.into_iter().enumerate().filter_map(|(place, picture)| {
                                let url = safe_image_url(&picture.path)?.to_owned();
                                let path = StoredValue::new(picture.path);
                                let number = words::number(shared, u32::try_from(place + 1).unwrap_or(u32::MAX));
                                let says = words::filled(shared, "say.avatar_in_set", "n", &number)
                                    .map_or(picture.name, |text| words::fill(&text, "set", &set_name));
                                let worn = move || {
                                    avatar.with(|worn| path.with_value(|path| worn.as_ref() == Some(path)))
                                };
                                Some(view! {
                                    <button
                                        type="button"
                                        class="avatar-pick"
                                        class:chosen=worn
                                        aria-label=says
                                        aria-pressed=move || if worn() { "true" } else { "false" }
                                        on:click=move |_| {
                                            avatar.set(Some(path.get_value()));
                                            turn_to(Step::Edit);
                                        }
                                    >
                                        <img class="face-img" src=url alt="" loading="lazy" decoding="async"/>
                                    </button>
                                })
                            }).collect_view()}
                        </div>
                    </section>
                }
            })
            .collect_view()
    };
    let language = move || {
        view! {
            {said}
            <div class="settings-card" role="radiogroup" aria-labelledby=HEAD>
                {move || languages.get().into_iter().map(|one| {
                    let code = StoredValue::new(one.code);
                    let on = move || profile.with(|p| {
                        p.as_ref()
                            .and_then(|p| p.language.as_ref())
                            .is_some_and(|now| code.with_value(|code| now == code))
                    });
                    view! {
                        <button
                            class="settings-row settings-press profile-language"
                            type="button"
                            role="radio"
                            aria-checked=move || if on() { "true" } else { "false" }
                            on:click=move |_| if on() { turn_to(Step::All) } else { speak(code.get_value()) }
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
    let help = move || match step.get() {
        Step::Icon => Some("profile.icon.help"),
        Step::Language => Some("profile.language.help"),
        _ => None,
    };
    view! {
        <section class="profile-page">
            <button
                class="sheet-back"
                type="button"
                aria-label=move || label_text(shared, "common.back")
                on:click=move |_| up()
            >
                {icons::turning(icons::BACK)}
            </button>
            <div class="profile-column">
                <h1 id=HEAD tabindex="-1">
                    {move || label_text(shared, step.get().title(locked.get()))}
                </h1>
                {move || help().map(|key| view! {
                    <p class="profile-help">{label_text(shared, key)}</p>
                })}
                {move || match step.get() {
                    Step::All => all().into_any(),
                    Step::Edit => edit().into_any(),
                    Step::Icon => icon().into_any(),
                    Step::Language => language().into_any(),
                    Step::Lock => view! {
                        <Lock id=id.get_value() locked=locked.get_untracked() done=Callback::new(move |()| turn_to(Step::All))/>
                    }.into_any(),
                }}
            </div>
        </section>
    }
}

/// Put a PIN on a profile, or take away the one it has. The account's password is asked for first,
/// and neither it nor a PIN outlives the page.
#[component]
fn Lock(id: String, locked: bool, done: Callback<()>) -> impl IntoView {
    let shared = expect_context::<Shared>();
    let id = StoredValue::new(id);
    let step = RwSignal::new(LockStep::Password);
    let password = RwSignal::new(String::new());
    let first = StoredValue::new(String::new());
    let pin = RwSignal::new(String::new());
    let trouble = RwSignal::new(None::<&'static str>);
    let busy = RwSignal::new(false);
    let digits = pin_digits(shared);
    let keep = move |pin: Option<String>| {
        busy.set(true);
        let has_pin = pin.is_some();
        let path = id.with_value(|id| path_of(id, "/pin"));
        let body = host::write(&PinSet { pin });
        host::ask(HttpMethod::Put, &path, body, move |status, _| {
            let kept = (200..300).contains(&status);
            if kept {
                shared.profiles.update(|list| {
                    let _ = id.try_with_value(|id| {
                        if let Some(profile) = list.iter_mut().find(|p| p.id == *id) {
                            profile.has_pin = has_pin;
                        }
                    });
                });
            }
            if busy.try_set(false).is_some() {
                return;
            }
            if kept {
                done.try_run(());
            } else {
                trouble.set(Some("problem-failed"));
            }
        });
    };
    let submit = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        if busy.get_untracked() {
            return;
        }
        trouble.set(None);
        match step.get_untracked() {
            LockStep::Password => {
                let typed = password.get_untracked();
                if typed.is_empty() {
                    put_on(PASSWORD);
                    return;
                }
                busy.set(true);
                let body = host::write(&Confirm {
                    password: Some(typed),
                    code: None,
                });
                host::ask(
                    HttpMethod::Post,
                    "/v1/auth/confirm",
                    body,
                    move |status, _| {
                        if busy.try_set(false).is_some() {
                            return;
                        }
                        password.set(String::new());
                        if !(200..300).contains(&status) {
                            trouble.set(Some("error.sign_in"));
                            put_on(PASSWORD);
                        } else if locked {
                            keep(None);
                        } else {
                            step.set(LockStep::First);
                            put_on(NEW_PIN);
                        }
                    },
                );
            }
            _ if pin.with_untracked(|pin| pin.chars().count()) < digits.get_untracked() => {
                put_on(NEW_PIN);
            }
            LockStep::First => {
                first.set_value(pin.get_untracked());
                pin.set(String::new());
                step.set(LockStep::Second);
                put_on(NEW_PIN);
            }
            LockStep::Second => {
                let typed = pin.get_untracked();
                pin.set(String::new());
                if first.with_value(|first| *first == typed) {
                    keep(Some(typed));
                } else {
                    trouble.set(Some("profile.lock.mismatch"));
                    first.set_value(String::new());
                    step.set(LockStep::First);
                    put_on(NEW_PIN);
                }
            }
        }
    };
    view! {
        <form class="profile-edit" novalidate on:submit=submit>
            <p class="profile-help">
                {move || label_text(shared, match step.get() {
                    LockStep::Password => "profile.lock.password.help",
                    LockStep::First => "profile.lock.pin.help",
                    LockStep::Second => "profile.lock.confirm.help",
                })}
            </p>
            {move || if step.get() == LockStep::Password {
                view! {
                    <Field id=PASSWORD label="signin.password" value=password kind="password" fills="current-password"/>
                }.into_any()
            } else {
                view! {
                    <CodeBoxes id=NEW_PIN label="say.pin" value=pin digits=digits secret=true/>
                }.into_any()
            }}
            {move || trouble.get().map(|key| view! {
                <p class="door-trouble" role="alert">
                    {icons::icon(icons::ALERT)}
                    <span>{label_text(shared, key)}</span>
                </p>
            })}
            <div class="row-of-buttons">
                <button class="go" type="submit" class:working=move || busy.get()>
                    {move || label_text(shared, match step.get() {
                        LockStep::Password if locked => "profile.lock.remove",
                        LockStep::Second => "common.save",
                        _ => "common.next",
                    })}
                </button>
                <button class="quiet" type="button" on:click=move |_| done.run(())>
                    {move || label_text(shared, "common.cancel")}
                </button>
            </div>
        </form>
    }
}

#[cfg(test)]
mod tests {
    use super::{Step, changed};
    use crate::surfaces::tests_support::{english, source};
    use contract::account::Profile;

    fn ada() -> Profile {
        serde_json::from_str(r#"{"id":"p-ada","name":"Ada","kids":false,"main":true,"has_pin":false,"avatar":"/avatars/a.webp"}"#)
            .expect("a profile reads")
    }

    #[test]
    fn every_label_this_page_names_is_in_the_strings_file() {
        let page = source("apps/web/src/surfaces/profile.rs");
        let page = page.split("#[cfg(test)]").next().expect("the page");
        let book = english();
        let named: Vec<&str> = page
            .split('"')
            .skip(1)
            .step_by(2)
            .filter(|word| {
                [
                    "common.", "error.", "problem-", "profile.", "say.", "signin.",
                ]
                .iter()
                .any(|family| word.starts_with(family))
                    && !word.contains('{')
            })
            .collect();
        assert!(named.len() > 20, "read only {} labels", named.len());
        for label in named {
            assert!(book.contains_key(label), "strings/en.json has no {label}");
        }
    }

    /// The arrow climbs one page at a time, and only the first page leaves the profile.
    #[test]
    fn the_arrow_goes_up_one_page_and_leaves_only_from_the_first() {
        assert_eq!(Step::All.up(), None);
        for step in [Step::Edit, Step::Language, Step::Lock] {
            assert_eq!(step.up(), Some(Step::All), "{step:?}");
        }
        assert_eq!(Step::Icon.up(), Some(Step::Edit));
    }

    #[test]
    fn a_save_sends_what_was_changed_and_nothing_else() {
        let ada = ada();
        assert!(changed(&ada, " Ada ", ada.avatar.as_deref()).is_none());
        let named = changed(&ada, " Grace ", ada.avatar.as_deref()).expect("a new name");
        assert_eq!(named.name.as_deref(), Some("Grace"));
        assert!(named.avatar.is_none() && named.kids.is_none() && named.language.is_none());
        let worn = changed(&ada, "Ada", Some("/avatars/b.webp")).expect("a new picture");
        assert_eq!(worn.avatar.as_deref(), Some("/avatars/b.webp"));
        assert!(worn.name.is_none());
    }

    /// Nothing changes a profile from "Who's watching?": the page of the faces neither patches nor
    /// deletes one, and opens this page in the place of the faces.
    #[test]
    fn the_page_of_the_faces_changes_no_profile_itself() {
        let door = source("apps/web/src/surfaces/door.rs");
        let door = door.split("#[cfg(test)]").next().expect("the page");
        for verb in ["HttpMethod::Patch", "HttpMethod::Delete", "ProfileUpdate"] {
            assert!(!door.contains(verb), "door.rs uses {verb}");
        }
        assert!(door.contains("<ProfileSettings"));
    }
}
