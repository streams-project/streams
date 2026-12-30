//! The way in: the door, signing in, making an account, choosing a new password, answering a
//! device that shows a code, and who is watching.
//!
//! The pages stand on the window itself with no card round them. They hand the core what was typed
//! and draw where the core says it stands: what to send, what a refusal means and when a code may
//! be asked for again are the core's. Every word comes from `strings/`.

use std::time::Duration;

use contract::account::{AvatarSets, Profile};
use contract::address;
use contract::core_msg::{AccountStep, AccountStepState, Action, HttpMethod};
use contract::hello::{Language, LanguageList};
use contract::screen::{ImageRole, PublicTitles, TitleDetail};
use leptos::prelude::*;
use wasm_bindgen::JsCast;

use super::profile::ProfileSettings;
use super::{brand_name, focus, icons, label_text, notice_words, safe_image_url, words};
use crate::host;
use crate::state::Shared;

/// The pages of signing in, which share one address.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Password,
    EmailCode,
    Join,
    RecoveryEmail,
    RecoveryFinish,
}

/// What the door hands to the page after it: which page was asked for, and the address typed so
/// far. Never a password.
#[derive(Clone, Copy, Debug)]
pub struct Way {
    page: RwSignal<Page>,
    email: RwSignal<String>,
}

impl Way {
    pub fn new() -> Self {
        Self {
            page: RwSignal::new(Page::default()),
            email: RwSignal::new(String::new()),
        }
    }
}

/// What a page opens on when another page sent the viewer to it. Leaving a card or a profile's
/// settings that were opened this way goes back to that page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Arrival {
    /// The faces, with this profile's own settings open.
    Profile(String),
    /// The faces, with the card for a new profile.
    Add,
    /// The faces, with this profile's lock asking for its PIN.
    Enter(String),
    /// The faces, to be changed and not to be watched with.
    Manage,
    /// Settings, at the place that moves a profile to another account.
    Transfer,
}

#[component]
pub fn Logo() -> impl IntoView {
    let shared = expect_context::<Shared>();
    view! {
        <a class="logo" href=address::HOME>
            <img src="/lockup.svg" alt=move || brand_name(shared)/>
        </a>
    }
}

const EMAIL: &str = "signin-email";
const PASSWORD: &str = "signin-password";
const NEW_PASSWORD: &str = "recovery-password";
const NAME: &str = "join-name";
const CODE: &str = "signin-code";
const DEVICE_CODE: &str = "activate-code";
const GATE_HEAD: &str = "gate-head";

/// Put the keyboard on a line once the page that holds it is drawn.
pub(super) fn put_on(id: &str) {
    let id = id.to_owned();
    request_animation_frame(move || {
        let line = document()
            .get_element_by_id(&id)
            .and_then(|line| line.dyn_into::<web_sys::HtmlElement>().ok());
        if let Some(line) = line {
            let _ = line.focus();
        }
    });
}

/// The first of these lines with nothing in it.
fn first_empty(lines: &[(&'static str, RwSignal<String>)]) -> Option<&'static str> {
    lines
        .iter()
        .find(|(_, typed)| typed.with_untracked(|typed| typed.trim().is_empty()))
        .map(|(id, _)| *id)
}

/// One line to type in.
///
/// Its name stands in it and moves up out of the way of what is typed, and is a real label all the
/// while: a placeholder is gone the moment anything is typed, and a reader need not be told it. A
/// password can be looked at, so a slip in one is found before it is sent.
#[component]
pub(super) fn Field(
    id: &'static str,
    label: &'static str,
    value: RwSignal<String>,
    #[prop(default = "text")] kind: &'static str,
    #[prop(default = "")] fills: &'static str,
    #[prop(default = false)] capitals: bool,
) -> impl IntoView {
    let shared = expect_context::<Shared>();
    let secret = kind == "password";
    let looking = RwSignal::new(false);
    view! {
        <p class="entry" class:entry-secret=secret>
            <input
                id=id
                type=move || if secret && looking.get() { "text" } else { kind }
                placeholder=" "
                autocomplete=if fills.is_empty() { "off" } else { fills }
                autocapitalize=if capitals { "characters" } else if fills == "name" { "words" } else { "none" }
                spellcheck="false"
                bind:value=value
            />
            <label for=id>{move || label_text(shared, label)}</label>
            {secret.then(|| view! {
                <button
                    class="entry-eye"
                    type="button"
                    aria-label=move || label_text(
                        shared,
                        if looking.get() { "signin.password.hide" } else { "signin.password.show" },
                    )
                    on:click=move |_| looking.update(|on| *on = !*on)
                >
                    {move || icons::icon(if looking.get() { icons::EYE_OFF } else { icons::EYE })}
                </button>
            })}
        </p>
    }
}

/// A box for each digit of a code, with one line under all of them, so a reader and a keyboard
/// meet a code and not four letters. A code reads one way on a page of either direction. A PIN
/// shows that a digit is there and not which.
#[component]
pub(super) fn CodeBoxes(
    id: &'static str,
    label: &'static str,
    value: RwSignal<String>,
    #[prop(into)] digits: Signal<usize>,
    #[prop(default = false)] secret: bool,
) -> impl IntoView {
    let shared = expect_context::<Shared>();
    let typed = move |event: leptos::ev::Event| {
        let line = event_target::<web_sys::HtmlInputElement>(&event);
        let kept: String = line
            .value()
            .chars()
            .filter(|mark| mark.is_numeric())
            .take(digits.get_untracked())
            .collect();
        line.set_value(&kept);
        value.set(kept);
    };
    view! {
        <div class="boxes" dir="ltr">
            <input
                id=id
                type=if secret { "password" } else { "text" }
                aria-label=move || label_text(shared, label)
                autocomplete=if secret { "off" } else { "one-time-code" }
                inputmode="numeric"
                spellcheck="false"
                prop:value=value
                on:input=typed
            />
            {move || (0..digits.get()).map(|place| {
                let here = move || {
                    value.with(|typed| typed.chars().count()).min(digits.get() - 1) == place
                };
                view! {
                    <span class="box" class:here=here aria-hidden="true">
                        {move || value.with(|typed| typed.chars().nth(place))
                            .map(|mark| if secret { '•' } else { mark })}
                    </span>
                }
            }).collect_view()}
        </div>
    }
}

fn email_digits(shared: Shared) -> Signal<usize> {
    Signal::derive(move || code_digits(shared) as usize)
}

pub(super) fn pin_digits(shared: Shared) -> Signal<usize> {
    Signal::derive(move || {
        shared
            .hello
            .with(|hello| hello.as_ref().map_or(4, |hello| hello.limits.pin_digits))
            .max(1) as usize
    })
}

fn code_digits(shared: Shared) -> u32 {
    shared
        .hello
        .with(|hello| hello.as_ref().map_or(4, |hello| hello.limits.code_digits))
        .max(1)
}

fn stands(shared: Shared, step: AccountStep, state: AccountStepState) -> bool {
    shared.account.with(|now| {
        now.as_ref()
            .is_some_and(|now| now.step == step && now.state == state)
    })
}

fn sending(shared: Shared) -> bool {
    shared.account.with(|now| {
        now.as_ref()
            .is_some_and(|now| now.state == AccountStepState::Sending)
    })
}

/// Hand the core one thing to do about the account, and take down what went wrong last time.
fn ask_core(shared: Shared, action: Action) {
    shared.notice.set(None);
    host::act(action);
}

/// What went wrong, beside the lines it is about.
#[component]
fn Trouble() -> impl IntoView {
    let shared = expect_context::<Shared>();
    move || {
        notice_words(shared).map(|words| {
            view! {
                <p class="door-trouble" role="alert">
                    {icons::icon(icons::ALERT)}
                    <span>{words}</span>
                </p>
            }
        })
    }
}

/// The one thing a page is for. Nothing can be pressed while an answer is on its way.
#[component]
fn Go(label: &'static str, step: AccountStep) -> impl IntoView {
    let shared = expect_context::<Shared>();
    view! {
        <button
            class="go"
            type="submit"
            class:working=move || stands(shared, step, AccountStepState::Sending)
            disabled=move || sending(shared)
        >
            {move || label_text(shared, label)}
        </button>
    }
}

/// The quiet other way.
#[component]
fn Quiet(label: &'static str, on_press: Callback<()>) -> impl IntoView {
    let shared = expect_context::<Shared>();
    view! {
        <button
            class="quiet"
            type="button"
            disabled=move || sending(shared)
            on:click=move |_| on_press.run(())
        >
            {move || label_text(shared, label)}
        </button>
    }
}

#[component]
fn Or() -> impl IntoView {
    let shared = expect_context::<Shared>();
    view! { <p class="or">{move || label_text(shared, "signin.or")}</p> }
}

/// Words that name the service say nothing until its name is here.
fn once_named(shared: Shared, label: &str) -> String {
    Some(label_text(shared, label))
        .filter(|words| !words.contains('{'))
        .unwrap_or_default()
}

/// A question, and the words after it that can be pressed.
#[component]
fn Turn(ask: &'static str, label: &'static str, on_press: Callback<()>) -> impl IntoView {
    let shared = expect_context::<Shared>();
    view! {
        <p class="turn">
            <span>{move || once_named(shared, ask)}" "</span>
            <button type="button" on:click=move |_| on_press.run(())>
                {move || label_text(shared, label)}
            </button>
        </p>
    }
}

#[component]
fn PasswordHint() -> impl IntoView {
    let shared = expect_context::<Shared>();
    let words = move || {
        let least = shared
            .hello
            .with(|hello| hello.as_ref().map_or(8, |hello| hello.limits.password_min));
        words::filled(
            shared,
            "signup.password.hint",
            "n",
            &words::number(shared, least),
        )
    };
    view! { <p class="hint">{words}</p> }
}

/// Help, and the language of the page, at the foot of every page of the door.
#[component]
fn Foot() -> impl IntoView {
    let shared = expect_context::<Shared>();
    let languages = RwSignal::new(Vec::<Language>::new());
    Effect::new(move |_| {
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
    });
    view! {
        <footer class="door-foot">
            <button type="button" on:click=move |_| host::go(address::HELP)>
                {move || label_text(shared, "door.help")}
            </button>
            {move || {
                let list = languages.get();
                let current = shared.lang.get();
                (list.len() > 1).then(|| view! {
                    <span class="pick">
                        <select
                            aria-label=move || label_text(shared, "help.language")
                            on:change=move |event| {
                                host::choose_language(shared, &event_target_value(&event));
                            }
                        >
                            {list.into_iter().map(|language| {
                                let chosen = language.code == current;
                                view! {
                                    <option value=language.code selected=chosen>{language.name}</option>
                                }
                            }).collect_view()}
                        </select>
                        {icons::icon(icons::CARET)}
                    </span>
                })
            }}
        </footer>
        <super::ops::OpsEntry/>
    }
}

/// Fewer pictures than this repeat too plainly to be a wall.
const FEWEST: usize = 5;
const MOST: usize = 24;
const WALL_ROWS: usize = 9;
const WALL_ACROSS: usize = 10;
/// How wide the boxes of a row are, in turn. No two rows next to each other begin alike.
const CELLS_WIDE: [u32; 7] = [377, 300, 377, 170, 377, 330, 250];

/// The wide pictures of these titles, one from each title before a second from any, each once.
fn wall_pictures(titles: &[TitleDetail]) -> Vec<String> {
    let each: Vec<Vec<&str>> = titles
        .iter()
        .map(|title| {
            title
                .images
                .iter()
                .filter(|image| matches!(image.role, ImageRole::Backdrop | ImageRole::Still))
                .filter_map(|image| safe_image_url(&image.url))
                .collect()
        })
        .collect();
    let deepest = each.iter().map(Vec::len).max().unwrap_or(0);
    let mut found: Vec<String> = Vec::new();
    for turn in 0..deepest {
        for url in each.iter().filter_map(|urls| urls.get(turn)) {
            if found.len() < MOST && !found.iter().any(|kept| kept == url) {
                found.push((*url).to_owned());
            }
        }
    }
    found
}

/// Which picture each box of the wall holds, row by row.
fn hung(count: usize) -> Vec<Vec<usize>> {
    // A step that shares no factor with how many pictures there are, so a row uses all of them
    // before one comes round again.
    let step = [5, 3, 2]
        .into_iter()
        .find(|step| !count.is_multiple_of(*step))
        .unwrap_or(1);
    (0..WALL_ROWS)
        .map(|row| {
            (0..WALL_ACROSS)
                .map(|column| (column * step + row * 3) % count.max(1))
                .collect()
        })
        .collect()
}

/// The leaning wall of today's titles, under a shade that keeps the middle dark enough to read on.
#[component]
fn Wall() -> impl IntoView {
    let pictures = RwSignal::new(Vec::<String>::new());
    Effect::new(move |_| {
        host::ask(
            HttpMethod::Get,
            "/v1/public/trending",
            None,
            move |status, bytes| {
                if (200..300).contains(&status)
                    && let Some(found) = host::read::<PublicTitles>(&bytes)
                {
                    pictures.set(wall_pictures(&found.titles));
                }
            },
        );
    });
    move || {
        let pictures = pictures.get();
        if pictures.len() < FEWEST {
            return view! { <div class="wash" aria-hidden="true"></div> }.into_any();
        }
        let rows = hung(pictures.len())
            .into_iter()
            .enumerate()
            .map(|(row, places)| {
                let cells = places
                    .into_iter()
                    .enumerate()
                    .map(|(column, place)| {
                        let wide = CELLS_WIDE[(column + row * 2) % CELLS_WIDE.len()];
                        view! {
                            <img
                                src=pictures[place].clone()
                                alt=""
                                decoding="async"
                                style=format!("width:{wide}px")
                            />
                        }
                    })
                    .collect_view();
                view! { <div class="wall-row">{cells}</div> }
            })
            .collect_view();
        view! {
            <div class="wall" aria-hidden="true"><div class="wall-lean">{rows}</div></div>
        }
        .into_any()
    }
}

/// The door: today's titles behind one headline and one line to start on.
///
/// It only opens when accounts are required (`platform/core/src/routes.rs` sends `/` straight to
/// Home when they are off), so it never offers a guest a way round it.
#[component]
pub fn Landing() -> impl IntoView {
    let shared = expect_context::<Shared>();
    let way = expect_context::<Way>();
    let open = move |page: Page| {
        way.page.set(page);
        host::go(address::SIGN_IN);
    };
    view! {
        <div class="door">
            <Wall/>
            <header class="door-top">
                <Logo/>
                <button class="door-in" on:click=move |_| open(Page::Password)>
                    {move || label_text(shared, "door.sign_in")}
                </button>
            </header>
            <main class="door-hero">
                <h1>{move || label_text(shared, "door.watch")}</h1>
                <p>{move || label_text(shared, "door.lead")}</p>
                <form novalidate on:submit=move |event| {
                    event.prevent_default();
                    open(Page::Join);
                }>
                    <Field id=EMAIL label="signin.email" kind="email" fills="email" value=way.email/>
                    <button class="go" type="submit">
                        <span>{move || label_text(shared, "door.join")}</span>
                        {icons::turning(icons::ONWARD)}
                    </button>
                </form>
            </main>
            <Foot/>
        </div>
    }
}

/// Counts whole seconds down to nothing.
#[derive(Clone, Copy)]
struct Countdown {
    left: RwSignal<u32>,
    ticking: StoredValue<Option<IntervalHandle>>,
}

impl Countdown {
    fn new() -> Self {
        let countdown = Self {
            left: RwSignal::new(0),
            ticking: StoredValue::new(None),
        };
        on_cleanup(move || countdown.stop());
        countdown
    }

    fn stop(self) {
        if let Some(ticking) = self.ticking.try_update_value(Option::take).flatten() {
            ticking.clear();
        }
    }

    fn start(self, seconds: u32) {
        self.stop();
        self.left.set(seconds);
        // Read off the clock and not counted in ticks: a tab in the background is given few.
        let ends = now_ms() + f64::from(seconds) * 1000.0;
        let ticking = set_interval_with_handle(
            move || {
                let left = ((ends - now_ms()) / 1000.0).ceil().max(0.0) as u32;
                if self.left.get_untracked() != left {
                    self.left.set(left);
                }
                if left == 0 {
                    self.stop();
                }
            },
            Duration::from_millis(250),
        )
        .ok();
        self.ticking.set_value(ticking);
    }
}

fn now_ms() -> f64 {
    host::window()
        .performance()
        .map_or(0.0, |clock| clock.now())
}

/// Where the code went, with the address standing out so a slip in it is seen.
#[component]
fn Sent(email: RwSignal<String>) -> impl IntoView {
    let shared = expect_context::<Shared>();
    move || {
        let minutes = shared.hello.with(|hello| {
            hello
                .as_ref()
                .map_or(15, |hello| hello.limits.code_valid_s / 60)
        });
        let text = words::filled(
            shared,
            "signin.code.sent",
            "n",
            &words::number(shared, code_digits(shared)),
        )?;
        let text = words::fill(&text, "minutes", &words::number(shared, minutes));
        let (before, after) = text.split_once("{email}")?;
        let email = email.get().trim().to_owned();
        Some(view! {
            <p class="lead">{before.to_owned()}<b><bdi>{email}</bdi></b>{after.to_owned()}</p>
        })
    }
}

/// Counts down to when another code may be asked for, then is the words that ask.
#[component]
fn Resend(countdown: Countdown, on_press: Callback<()>) -> impl IntoView {
    let shared = expect_context::<Shared>();
    move || {
        let left = countdown.left.get();
        if left == 0 {
            return view! {
                <button
                    class="middle-link"
                    type="button"
                    disabled=move || sending(shared)
                    on:click=move |_| on_press.run(())
                >
                    {move || label_text(shared, "signin.code.resend")}
                </button>
            }
            .into_any();
        }
        let clock = shared
            .digits
            .with(|digits| words::in_digits(&format!("{}:{:02}", left / 60, left % 60), digits));
        view! {
            <p class="middle-link waits">
                {words::filled(shared, "signin.code.resend_in", "time", &clock)}
            </p>
        }
        .into_any()
    }
}

/// Signing in, making an account and choosing a new password.
#[component]
pub fn SignIn() -> impl IntoView {
    let shared = expect_context::<Shared>();
    let Way { page, email } = expect_context::<Way>();
    let password = RwSignal::new(String::new());
    let new_password = RwSignal::new(String::new());
    let name = RwSignal::new(String::new());
    let code = RwSignal::new(String::new());
    let countdown = Countdown::new();
    // The next visit starts at the front page of signing in.
    on_cleanup(move || page.set(Page::Password));

    let lines = move || match page.get_untracked() {
        Page::Password => vec![(EMAIL, email), (PASSWORD, password)],
        Page::EmailCode => vec![(CODE, code)],
        Page::Join => vec![(EMAIL, email), (NAME, name), (PASSWORD, password)],
        Page::RecoveryEmail => vec![(EMAIL, email)],
        Page::RecoveryFinish => vec![(CODE, code), (NEW_PASSWORD, new_password)],
    };
    let settle = move || {
        if let Some(line) = first_empty(&lines()) {
            put_on(line);
        }
    };
    // What was typed for the last page goes, and the address stays.
    let turn_to = move |to: Page| {
        password.set(String::new());
        new_password.set(String::new());
        code.set(String::new());
        shared.notice.set(None);
        page.set(to);
        settle();
    };
    let open = move |to: Page| Callback::new(move |()| turn_to(to));
    settle();

    // Moves on when the core says a code is on its way, and goes back to the line to try again
    // when it says no. What it said before this page opened is not for this page.
    Effect::new(move |heard: Option<()>| {
        let now = shared.account.get();
        let (Some(()), Some(now)) = (heard, now) else {
            return;
        };
        match (now.state, now.step) {
            (AccountStepState::Done, AccountStep::SendCode | AccountStep::StartRecovery) => {
                turn_to(if now.step == AccountStep::SendCode {
                    Page::EmailCode
                } else {
                    Page::RecoveryFinish
                });
                countdown.start(now.resend_in.unwrap_or(0));
            }
            (AccountStepState::Failed, step) => {
                if matches!(step, AccountStep::SignInCode | AccountStep::FinishRecovery) {
                    code.set(String::new());
                }
                settle();
            }
            _ => {}
        }
    });

    let send = move |step: AccountStep| {
        let email = email.get_untracked();
        if email.trim().is_empty() {
            put_on(EMAIL);
            return;
        }
        ask_core(
            shared,
            if step == AccountStep::StartRecovery {
                Action::StartRecovery { email }
            } else {
                Action::SendCode { email }
            },
        );
    };
    let submit = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        if let Some(line) = first_empty(&lines()) {
            put_on(line);
            return;
        }
        let email = email.get_untracked();
        let action = match page.get_untracked() {
            Page::Password => Action::SignIn {
                email,
                password: password.get_untracked(),
            },
            Page::EmailCode => Action::SignInCode {
                email,
                code: code.get_untracked(),
            },
            Page::Join => Action::SignUp {
                email,
                password: password.get_untracked(),
                name: name.get_untracked(),
            },
            Page::RecoveryEmail => Action::StartRecovery { email },
            Page::RecoveryFinish => Action::FinishRecovery {
                email,
                code: code.get_untracked(),
                new_password: new_password.get_untracked(),
            },
        };
        ask_core(shared, action);
    };
    let heading = move |label: &'static str| view! { <h1>{move || label_text(shared, label)}</h1> };
    let lead = move |label: &'static str| view! { <p class="lead">{move || once_named(shared, label)}</p> };
    let body = move || {
        match page.get() {
        Page::Password => view! {
            {heading("door.sign_in")}
            <Field id=EMAIL label="signin.email" kind="email" fills="username" value=email/>
            <Field id=PASSWORD label="signin.password" kind="password" fills="current-password" value=password/>
            <Trouble/>
            <Go label="door.sign_in" step=AccountStep::SignIn/>
            <Or/>
            <Quiet label="signin.use_code" on_press=Callback::new(move |()| send(AccountStep::SendCode))/>
            <button class="middle-link" type="button" on:click=move |_| turn_to(Page::RecoveryEmail)>
                {move || label_text(shared, "signin.forgot")}
            </button>
            <Turn ask="signin.new_here" label="door.join" on_press=open(Page::Join)/>
        }
        .into_any(),
        Page::EmailCode => view! {
            {heading("signin.code.enter")}
            <Sent email=email/>
            <CodeBoxes id=CODE label="signin.code" value=code digits=email_digits(shared)/>
            <Trouble/>
            <Go label="door.sign_in" step=AccountStep::SignInCode/>
            <Or/>
            <Quiet label="signin.use_password" on_press=open(Page::Password)/>
            <Resend countdown=countdown on_press=Callback::new(move |()| send(AccountStep::SendCode))/>
        }
        .into_any(),
        Page::Join => view! {
            {heading("signup.title")}
            {lead("signup.lead")}
            <Field id=EMAIL label="signin.email" kind="email" fills="username" value=email/>
            <Field id=NAME label="profile.name" fills="name" value=name/>
            <Field id=PASSWORD label="signin.password" kind="password" fills="new-password" value=password/>
            <PasswordHint/>
            <Trouble/>
            <Go label="door.join" step=AccountStep::SignUp/>
            <Turn ask="signin.have_account" label="door.sign_in" on_press=open(Page::Password)/>
        }
        .into_any(),
        Page::RecoveryEmail => view! {
            {heading("recover.title")}
            {lead("recover.lead")}
            <Field id=EMAIL label="signin.email" kind="email" fills="username" value=email/>
            <Trouble/>
            <Go label="recover.send" step=AccountStep::StartRecovery/>
            <Or/>
            <Quiet label="recover.back" on_press=open(Page::Password)/>
            <p class="aside">{move || label_text(shared, "recover.tv")}</p>
        }
        .into_any(),
        Page::RecoveryFinish => view! {
            {heading("recover.new")}
            <Sent email=email/>
            <CodeBoxes id=CODE label="signin.code" value=code digits=email_digits(shared)/>
            <Field id=NEW_PASSWORD label="signin.new_password" kind="password" fills="new-password" value=new_password/>
            <PasswordHint/>
            <Trouble/>
            <Go label="signin.reset_password" step=AccountStep::FinishRecovery/>
            <Resend countdown=countdown on_press=Callback::new(move |()| send(AccountStep::StartRecovery))/>
        }
        .into_any(),
    }
    };
    view! {
        <div class="door">
            <div class="wash" aria-hidden="true"></div>
            <header class="door-top"><Logo/></header>
            <main class="door-page">
                <form novalidate on:submit=submit>{body}</form>
            </main>
            <Foot/>
        </div>
    }
}

/// Let in, or refuse, a device that shows a code. The core shows this page only to a signed in
/// person, so a session that is still starting never reaches these buttons.
#[component]
pub fn Activate() -> impl IntoView {
    let shared = expect_context::<Shared>();
    let code = RwSignal::new(String::new());
    Effect::new(move |_| {
        let held = shared
            .route
            .with(|route| route.as_ref().and_then(|route| route.code.clone()));
        if let Some(held) = held {
            code.set(held);
        }
    });
    let answer = move |allow: bool| {
        let user_code = code.get_untracked();
        if user_code.trim().is_empty() {
            put_on(DEVICE_CODE);
            return;
        }
        ask_core(
            shared,
            if allow {
                Action::ApproveDevice { user_code }
            } else {
                Action::DenyDevice { user_code }
            },
        );
    };
    let answered = move || {
        stands(shared, AccountStep::ApproveDevice, AccountStepState::Done)
            || stands(shared, AccountStep::DenyDevice, AccountStepState::Done)
    };
    view! {
        <div class="door">
            <div class="wash" aria-hidden="true"></div>
            <header class="door-top"><Logo/></header>
            <main class="door-page">
                <h1>{move || label_text(shared, "settings.pair_tv")}</h1>
                {move || if answered() {
                    view! {
                        <p class="lead" role="status">{move || label_text(shared, "common.done")}</p>
                        <button class="go" type="button" on:click=move |_| host::go(address::HOME)>
                            {move || label_text(shared, "nav.home")}
                        </button>
                    }.into_any()
                } else {
                    view! {
                        <form novalidate on:submit=move |event| {
                            event.prevent_default();
                            answer(true);
                        }>
                            <p class="lead">{move || label_text(shared, "signin.step2")}</p>
                            <Field id=DEVICE_CODE label="signin.code" capitals=true value=code/>
                            <Trouble/>
                            <Go label="common.done" step=AccountStep::ApproveDevice/>
                            <Quiet label="common.cancel" on_press=Callback::new(move |()| answer(false))/>
                        </form>
                    }.into_any()
                }}
            </main>
            <Foot/>
        </div>
    }
}

/// The picture a profile wears. A profile nobody has chosen one for names a word and not an
/// address, and wears one of the brand's own when the brand has any. The places are the desktop's
/// (`apps/desktop/src/surfaces/gate.rs`), so a profile looks the same on both.
pub fn wears(shared: Shared, place: usize, profile: &Profile) -> Option<String> {
    if let Some(chosen) = profile.avatar.as_deref().and_then(safe_image_url) {
        return Some(chosen.to_owned());
    }
    let place = if profile.kids {
        6 + place % 4
    } else {
        place % 6
    };
    shared.faces.with(|faces| {
        place
            .checked_rem(faces.len())
            .and_then(|place| faces.get(place))
            .cloned()
    })
}

/// Read the brand's own pictures once, for the profiles that have none of their own.
pub fn read_faces(shared: Shared) {
    let asked = StoredValue::new(false);
    Effect::new(move |_| {
        let bare = shared.profiles.with(|profiles| {
            let mut bare = profiles
                .iter()
                .filter(|profile| profile.avatar.as_deref().and_then(safe_image_url).is_none());
            // A child's profile is offered the children's pictures only.
            bare.clone()
                .find(|profile| !profile.kids)
                .or_else(|| bare.next())
                .map(|profile| profile.id.clone())
        });
        let Some(bare) = bare.filter(|_| !asked.get_value()) else {
            return;
        };
        asked.set_value(true);
        let id: String = js_sys::encode_uri_component(&bare).into();
        host::ask(
            HttpMethod::Get,
            &format!("/v1/profiles/{id}/avatars"),
            None,
            move |status, bytes| {
                if (200..300).contains(&status)
                    && let Some(found) = host::read::<AvatarSets>(&bytes)
                {
                    let faces = found.sets.iter().flat_map(|set| &set.pictures);
                    shared.faces.set(
                        faces
                            .filter_map(|picture| safe_image_url(&picture.path))
                            .map(str::to_owned)
                            .collect(),
                    );
                }
            },
        );
    });
}

/// The id of one profile's face on the page.
fn face_id(profile: &str) -> String {
    format!("person-{profile}")
}

const PIN: &str = "gate-pin";
const PROFILE_NAME: &str = "profile-new-name";

/// Who is watching.
///
/// A profile is a picture or a letter and a name, and whether it is locked is a padlock nobody can
/// hear, so a locked profile says so from `say.profile_locked` as the phone's does
/// (`apps/android/surfaces/phone/.../profiles/GateGrid.kt`, through `says`).
#[component]
pub fn Profiles() -> impl IntoView {
    let shared = expect_context::<Shared>();
    let gate = NodeRef::<leptos::html::Div>::new();
    focus::trap_modal(gate);
    // The faces are still on their way, so the keyboard waits on the question before them. The first
    // Tab from there is the first face.
    put_on(GATE_HEAD);
    let pin_for = RwSignal::new(None::<String>);
    let pin = RwSignal::new(String::new());
    let managing = RwSignal::new(false);
    let adding = RwSignal::new(false);
    let opened = RwSignal::new(None::<String>);
    let new_name = RwSignal::new(String::new());
    let new_kids = RwSignal::new(false);
    let trouble = RwSignal::new(None::<&'static str>);
    // Why the PIN did not open the profile, said in the card it was typed into.
    let pin_wrong = RwSignal::new(None::<String>);
    let sent_here = match expect_context::<RwSignal<Option<Arrival>>>()
        .try_update_untracked(Option::take)
        .flatten()
    {
        Some(Arrival::Profile(id)) => {
            managing.set(true);
            opened.set(Some(id));
            true
        }
        Some(Arrival::Add) => {
            managing.set(true);
            adding.set(true);
            put_on(PROFILE_NAME);
            true
        }
        Some(Arrival::Enter(id)) => {
            pin_for.set(Some(id));
            put_on(PIN);
            true
        }
        Some(Arrival::Manage) => {
            managing.set(true);
            false
        }
        Some(Arrival::Transfer) | None => false,
    };
    let active_is_kids = Memo::new(move |_| {
        let active_id = shared
            .session
            .with(|s| s.as_ref().and_then(|session| session.profile.clone()));
        active_id.is_some_and(|id| {
            shared
                .profiles
                .with(|list| list.iter().any(|p| p.id == id && p.kids))
        })
    });
    Effect::new(move |_| {
        if active_is_kids.get() && managing.get_untracked() {
            managing.set(false);
            adding.set(false);
            opened.set(None);
        }
    });

    let refresh_profiles = move || {
        host::ask(
            HttpMethod::Get,
            "/v1/profiles",
            None,
            move |status, bytes| {
                if (200..300).contains(&status)
                    && let Some(list) = host::read::<contract::account::ProfileList>(&bytes)
                {
                    shared.profiles.set(list.profiles);
                }
            },
        );
    };
    let can_add = move || {
        let max = shared.hello.with(|h| {
            h.as_ref()
                .map_or(5_usize, |hello| hello.limits.profiles_max as usize)
        });
        shared.profiles.with(Vec::len) < max
    };
    let card_open = move || adding.get() || pin_for.with(Option::is_some);
    let card_up = move || adding.get_untracked() || pin_for.with_untracked(Option::is_some);
    let close_card = move || {
        if sent_here && card_up() {
            crate::ports::address::back();
        }
        adding.set(false);
        pin_for.set(None);
        pin.set(String::new());
        pin_wrong.set(None);
        trouble.set(None);
    };
    super::on_window(leptos::ev::keydown, move |event| {
        if event.key() == "Escape" {
            close_card();
        }
    });
    let enter = move |profile: &Profile| {
        if managing.get_untracked() {
            close_card();
            opened.set(Some(profile.id.clone()));
            return;
        }
        if profile.has_pin {
            pin_for.set(Some(profile.id.clone()));
            put_on(PIN);
        } else {
            host::act(Action::EnterProfile {
                profile: profile.id.clone(),
                pin: None,
            });
        }
    };
    // The last digit sends the PIN. The card stays until the profile opens: a refusal is said in it,
    // over empty boxes.
    let send_pin = move || {
        put_on(PIN);
        if pin.with_untracked(|pin| pin.chars().count()) < pin_digits(shared).get_untracked() {
            return;
        }
        if let Some(profile) = pin_for.get_untracked() {
            pin_wrong.set(None);
            ask_core(
                shared,
                Action::EnterProfile {
                    profile,
                    pin: Some(pin.get_untracked()),
                },
            );
            pin.set(String::new());
        }
    };
    Effect::new(move |_| {
        if pin.with(|pin| pin.chars().count()) >= pin_digits(shared).get() {
            send_pin();
        }
    });
    Effect::new(move |_| {
        if pin_for.with(Option::is_some)
            && let Some(words) = notice_words(shared)
        {
            shared.notice.set(None);
            pin_wrong.set(Some(words));
        }
    });
    let submit_pin = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        send_pin();
    };
    let submit_add = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        let name = new_name.get_untracked();
        if name.trim().is_empty() {
            trouble.set(Some("error.name"));
            return;
        }
        let kids = new_kids.get_untracked();
        let body = host::write(&contract::account::ProfileCreate {
            name: name.trim().to_owned(),
            kids,
        });
        host::ask(HttpMethod::Post, "/v1/profiles", body, move |status, _| {
            if (200..300).contains(&status) {
                new_name.set(String::new());
                new_kids.set(false);
                refresh_profiles();
                close_card();
            } else {
                trouble.set(Some("problem-failed"));
            }
        });
    };
    // Back at the pencils, with the keyboard on the profile that was open.
    let leave = Callback::new(move |()| {
        if sent_here {
            crate::ports::address::back();
        } else if let Some(id) = opened.get_untracked() {
            opened.set(None);
            put_on(&face_id(&id));
        }
    });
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
    // The faces go while a profile's page is open, so nothing behind it can be pressed or read.
    let faces = move || {
        view! {
            <h1 id=GATE_HEAD tabindex="-1">{move || label_text(shared, if managing.get() { "profiles.manage" } else { "profiles.who" })}</h1>
            <div class="people" inert=card_open>
                {move || shared.profiles.get().into_iter().enumerate().map(|(place, profile)| {
                    let chosen = profile.clone();
                    let letter = profile.name.chars().next().unwrap_or('?').to_string();
                    let avatar = wears(shared, place, &profile);
                    let img_failed = RwSignal::new(false);
                    let says = if managing.get() {
                        format!("{}: {}", label_text(shared, "profile.edit"), profile.name)
                    } else if profile.has_pin {
                        super::words::filled(shared, "say.profile_locked", "name", &profile.name)
                            .unwrap_or_else(|| profile.name.clone())
                    } else {
                        profile.name.clone()
                    };
                    let kids = profile.kids;
                    let locked = profile.has_pin;
                    view! {
                        <button class="person" id=face_id(&profile.id) aria-label=says on:click=move |_| enter(&chosen)>
                            <span class="face" class:kids=kids aria-hidden="true">
                                <span class="face-letter">{letter.clone()}</span>
                                {move || avatar.clone().filter(|_| !img_failed.get()).map(|url| view! {
                                    <img
                                        class="face-img"
                                        src=url
                                        alt=""
                                        decoding="async"
                                        on:error=move |_| img_failed.set(true)
                                    />
                                })}
                                {move || managing.get().then(|| view! {
                                    <span class="face-edit">
                                        <span>{icons::icon(icons::EDIT)}</span>
                                    </span>
                                })}
                                {locked.then(|| view! {
                                    <span class="face-lock">{icons::icon(icons::LOCK)}</span>
                                })}
                                {kids.then(|| view! {
                                    <span class="face-kids">{label_text(shared, "profile.badge.kids")}</span>
                                })}
                            </span>
                            <span class="person-name">{profile.name.clone()}</span>
                        </button>
                    }
                }).collect_view()}
                {move || (!active_is_kids.get() && can_add()).then(|| view! {
                    <button
                        class="person"
                        type="button"
                        aria-label=move || label_text(shared, "profile.add")
                        on:click=move |_| {
                            trouble.set(None);
                            adding.set(true);
                            put_on(PROFILE_NAME);
                        }
                    >
                        <span class="face face-add" aria-hidden="true">{icons::icon(icons::ADD)}</span>
                        <span class="person-name">{move || label_text(shared, "profile.add")}</span>
                    </button>
                })}
            </div>
            {move || (!managing.get()).then(|| pin_for.get().map(|_| view! {
                <div class="gate-card">
                    <form class="pin" on:submit=submit_pin>
                        <h2>{label_text(shared, "profile.pin.enter")}</h2>
                        <CodeBoxes id=PIN label="say.pin" value=pin digits=pin_digits(shared) secret=true/>
                        {move || pin_wrong.get().map(|words| view! {
                            <p class="door-trouble" role="alert">
                                {icons::icon(icons::ALERT)}
                                <span>{words}</span>
                            </p>
                        })}
                        <div class="row-of-buttons">
                            <button class="solid" type="submit">{label_text(shared, "common.done")}</button>
                            <button class="glass" type="button" on:click=move |_| close_card()>
                                {label_text(shared, "common.cancel")}
                            </button>
                        </div>
                    </form>
                </div>
            }))}
            {move || adding.get().then(|| view! {
                <div class="gate-card">
                <form class="profile-form" novalidate on:submit=submit_add>
                    <h2>{label_text(shared, "profile.add")}</h2>
                    <Field id=PROFILE_NAME label="profile.name" value=new_name/>
                    <button
                        type="button"
                        class="profile-kids"
                        role="switch"
                        aria-checked=move || if new_kids.get() { "true" } else { "false" }
                        on:click=move |_| new_kids.update(|k| *k = !*k)
                    >
                        <span>{label_text(shared, "profile.add.kids")}</span>
                        <span class="switch" aria-hidden="true"></span>
                    </button>
                    {said}
                    <div class="row-of-buttons">
                        <button class="solid" type="submit">{label_text(shared, "common.done")}</button>
                        <button class="glass" type="button" on:click=move |_| close_card()>
                            {label_text(shared, "common.cancel")}
                        </button>
                    </div>
                </form>
                </div>
            })}
            {move || (!active_is_kids.get()).then(|| view! {
                <button
                    class="gate-manage"
                    class:done=move || managing.get()
                    type="button"
                    inert=card_open
                    on:click=move |_| {
                        let next = !managing.get_untracked();
                        managing.set(next);
                        adding.set(false);
                        close_card();
                    }
                >
                    {move || (!managing.get()).then(|| icons::icon(icons::EDIT))}
                    <span>{move || label_text(shared, if managing.get() { "common.done" } else { "profiles.manage" })}</span>
                </button>
            })}
        }
    };
    view! {
        <div
            class="gate"
            class:gate-page=move || opened.with(Option::is_some)
            node_ref=gate
            role="dialog"
            aria-modal="true"
            aria-label=move || label_text(
                shared,
                if opened.with(Option::is_some) { "profile.settings" } else { "profiles.who" },
            )
        >
            <header class="door-top">
                <span class="logo"><img src="/lockup.svg" alt=move || brand_name(shared)/></span>
            </header>
            {move || match opened.get() {
                Some(id) => view! { <ProfileSettings id=id leave=leave/> }.into_any(),
                None => faces().into_any(),
            }}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::{CELLS_WIDE, MOST, WALL_ACROSS, hung, wall_pictures};
    use crate::surfaces::tests_support::{english, flat, source};
    use contract::screen::PublicTitles;

    /// Every label this page names is in the strings file, read off this page and not off a list
    /// beside it.
    #[test]
    fn every_label_this_page_names_is_in_the_strings_file() {
        let page = source("apps/web/src/surfaces/door.rs");
        let page = page.split("#[cfg(test)]").next().expect("the page");
        let book = english();
        let families = [
            "common.",
            "door.",
            "error.",
            "help.",
            "nav.",
            "notice.",
            "problem-",
            "profile.",
            "profiles.",
            "recover.",
            "say.",
            "settings.",
            "signin.",
            "signup.",
        ];
        let named: Vec<&str> = page
            .split('"')
            .skip(1)
            .step_by(2)
            .filter(|word| families.iter().any(|family| word.starts_with(family)))
            .collect();
        assert!(named.len() > 40, "read only {} labels", named.len());
        for label in named {
            assert!(book.contains_key(label), "strings/en.json has no {label}");
        }
    }

    /// What to send, and what an answer means, are the core's. This page asks the server for
    /// nothing about an account but its profiles.
    #[test]
    fn no_page_of_signing_in_speaks_to_the_account_routes_itself() {
        let page = source("apps/web/src/surfaces/door.rs");
        let route = ["/v1", "/auth"].concat();
        assert!(!page.contains(&route), "door.rs asks {route} itself");
    }

    #[test]
    fn the_wall_takes_one_picture_from_each_title_before_a_second_and_repeats_none() {
        let mut read: PublicTitles = serde_json::from_str(&source(
            "platform/contract/fixtures/2026-11-05/valid/PublicTitles.basic.json",
        ))
        .expect("PublicTitles.basic.json reads");
        let mut title = read.titles.remove(0);
        let mut still = title.images.first().cloned().expect("a picture");
        still.role = contract::screen::ImageRole::Backdrop;
        let mut wears = |names: &[&str]| {
            title.images = names
                .iter()
                .map(|name| {
                    still.url = format!("https://pictures.example/{name}.jpg");
                    still.clone()
                })
                .collect();
            title.clone()
        };
        let titles = [wears(&["a", "b"]), wears(&["c", "a"]), wears(&["d"])];
        let names: Vec<String> = wall_pictures(&titles)
            .iter()
            .map(|url| {
                url.trim_start_matches("https://pictures.example/")
                    .replace(".jpg", "")
            })
            .collect();
        assert_eq!(names, ["a", "c", "d", "b"]);
    }

    #[test]
    fn no_picture_hangs_beside_itself_however_many_there_are() {
        for count in 5..=MOST {
            for row in hung(count) {
                assert_eq!(row.len(), WALL_ACROSS);
                assert!(row.iter().all(|place| *place < count));
                for pair in row.windows(2) {
                    assert_ne!(pair[0], pair[1], "{count} pictures: {row:?}");
                }
            }
        }
        assert_ne!(CELLS_WIDE[0], CELLS_WIDE[3]);
    }

    /// Every control of the door is at least 48 high, whatever its words are.
    #[test]
    fn door_controls_keep_48px_minimum_touch_targets() {
        let css = flat(&source("apps/web/style.css"));
        let door = css
            .split_once(".door {")
            .expect("door rule")
            .1
            .split_once(".door-top {")
            .expect("door-top rule")
            .0;
        for selector in ["& .logo {", "& button {", "& input {"] {
            let body = door
                .split_once(selector)
                .unwrap_or_else(|| panic!("missing {selector} inside .door"))
                .1
                .split_once('}')
                .expect("closing brace")
                .0;
            assert!(
                body.contains("min-height: 48px;"),
                "{selector} must enforce min-height: 48px; got: {body}"
            );
        }
    }

    /// The approved sizes, which the desktop and the Mac draw too, and one plain white line round
    /// the line in use: no ring of colour and no glow.
    #[test]
    fn the_door_has_the_sizes_and_the_line_of_the_other_surfaces() {
        let css = flat(&source("apps/web/style.css"));
        let desktop = source("apps/desktop/src/surfaces/door.rs");
        for (name, rule) in [
            ("FIELD_HIGH", ".entry input { width: 100%; height: "),
            ("PILL_HIGH", ".go, .quiet { width: 100%; min-height: "),
        ] {
            let high = desktop
                .split_once(&format!("const {name}: f64 = "))
                .and_then(|(_, rest)| rest.split_once(".0;"))
                .unwrap_or_else(|| panic!("no {name} in the desktop's door"))
                .0;
            assert!(
                css.contains(&format!("{rule}{high}px;")),
                "style.css must say `{rule}{high}px;`"
            );
        }
        assert!(css.contains("--line-in-use: 2px solid var(--text);"));
        for rule in [".entry input:focus {", ".boxes:focus-within .here {"] {
            let body = css
                .split_once(rule)
                .unwrap_or_else(|| panic!("no {rule}"))
                .1
                .split_once('}')
                .expect("closing brace")
                .0;
            assert!(
                body.contains("outline: var(--line-in-use);"),
                "{rule} {body}"
            );
            assert!(!body.contains("shadow"), "{rule} {body}");
        }
    }
}
