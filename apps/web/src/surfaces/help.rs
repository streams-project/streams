//! Help: the centre's list of articles, one article, one policy, and what a search found.
//!
//! The core has one address for all of it, so an open article is the part of the address after the
//! `#`, which the browser's own Back walks through and a reload keeps. The look is the account
//! pages' own (`settings.rs`): one column, cards that are a line round their rows. The desktop
//! window (`apps/desktop/src/surfaces/help.rs`) and the Mac (`MacHelp.swift`) draw the same numbers.

use contract::address as route_address;
use contract::core_msg::HttpMethod;
use contract::help::{
    HelpArticle, HelpBlock, HelpBlockKind, HelpHome, HelpLine, HelpLink, HelpPolicy, HelpResults,
    HelpRun, HelpSection,
};
use leptos::prelude::*;

use super::browse::Top;
use super::door::put_on;
use super::words::{fill, in_digits};
use super::{icons, label_text, on_window};
use crate::host;
use crate::ports::address;
use crate::state::Shared;

/// The id of the page's heading, which takes the keyboard when another page opens.
const HEAD: &str = "help-head";

/// A page of Help, as the address names it.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Place {
    Home,
    Article(String),
    Policy(String),
}

impl Place {
    /// The page a word after the `#` names. Anything else is the first page.
    fn at(word: &str) -> Self {
        match word.split_once('/') {
            Some(("article", slug)) if !slug.is_empty() => Self::Article(slug.to_owned()),
            Some(("policy", id)) if !id.is_empty() => Self::Policy(id.to_owned()),
            _ => Self::Home,
        }
    }

    fn word(&self) -> String {
        match self {
            Self::Home => String::new(),
            Self::Article(slug) => format!("article/{slug}"),
            Self::Policy(id) => format!("policy/{id}"),
        }
    }

    /// The page an address written in the help text leads to. `None` for one outside Help.
    fn led_to(link: &str) -> Option<Self> {
        let rest = link.strip_prefix(route_address::HELP)?;
        match rest.trim_matches('/').split_once('/') {
            Some(("article", slug)) => Some(Self::Article(slug.to_owned())),
            Some(("legal", id)) => Some(Self::Policy(id.to_owned())),
            Some(_) => None,
            None => Some(Self::Home),
        }
    }
}

/// What the open page has to show.
#[derive(Clone, Debug)]
enum Read {
    Waiting,
    Missing,
    Article(HelpArticle),
    Policy(HelpPolicy),
}

type Open = Callback<Place>;

fn draw_run(run: HelpRun, open: Open) -> AnyView {
    let Some(link) = run.link else {
        return if run.bold {
            view! { <strong>{run.text}</strong> }.into_any()
        } else {
            run.text.into_any()
        };
    };
    match Place::led_to(&link) {
        Some(place) => view! {
            <button class="help-link" type="button" on:click=move |_| open.run(place.clone())>{run.text}</button>
        }
        .into_any(),
        None => view! { <a class="help-link" href=link>{run.text}</a> }.into_any(),
    }
}

fn draw_line(line: HelpLine, open: Open) -> impl IntoView {
    line.runs
        .into_iter()
        .map(|run| draw_run(run, open))
        .collect_view()
}

fn draw_block(block: HelpBlock, open: Open, digits: &str) -> AnyView {
    let lines = block.lines.into_iter();
    match block.kind {
        HelpBlockKind::Heading => lines
            .map(|line| view! { <h3>{draw_line(line, open)}</h3> })
            .collect_view()
            .into_any(),
        // The number is written here and not by the browser, so that it is in the viewer's own
        // digits and stands where the two other apps draw it.
        HelpBlockKind::Steps => view! {
            <ol class="help-list">
                {lines.enumerate().map(|(at, line)| view! {
                    <li>
                        <span class="help-mark" aria-hidden="true">{in_digits(&format!("{}.", at + 1), digits)}</span>
                        <span>{draw_line(line, open)}</span>
                    </li>
                }).collect_view()}
            </ol>
        }
        .into_any(),
        HelpBlockKind::List => view! {
            <ul class="help-list">
                {lines.map(|line| view! {
                    <li>
                        <span class="help-mark" aria-hidden="true">"•"</span>
                        <span>{draw_line(line, open)}</span>
                    </li>
                }).collect_view()}
            </ul>
        }
        .into_any(),
        HelpBlockKind::Note => view! {
            <aside class="help-note">
                {lines.map(|line| view! { <p>{draw_line(line, open)}</p> }).collect_view()}
            </aside>
        }
        .into_any(),
        _ => lines
            .map(|line| view! { <p>{draw_line(line, open)}</p> })
            .collect_view()
            .into_any(),
    }
}

/// The parts of a page, one after the other. Folded ones that follow each other share a card.
fn draw_sections(sections: Vec<HelpSection>, open: Open, digits: &str) -> impl IntoView {
    let mut out = Vec::<AnyView>::new();
    let mut folded = Vec::<AnyView>::new();
    for section in sections {
        let title = section.title;
        let blocks = section
            .blocks
            .into_iter()
            .map(|block| draw_block(block, open, digits))
            .collect_view();
        if section.folded {
            folded.push(
                view! {
                    <details class="help-fold">
                        <summary class="settings-row settings-press">
                            <span class="settings-row-text">
                                <span class="settings-name">{title.unwrap_or_default()}</span>
                            </span>
                            {icons::icon(icons::DOWN)}
                        </summary>
                        <div class="help-text">{blocks}</div>
                    </details>
                }
                .into_any(),
            );
            continue;
        }
        out.extend(fold(&mut folded));
        out.push(
            view! {
                <section class="help-text">
                    {title.map(|title| view! { <h2>{title}</h2> })}
                    {blocks}
                </section>
            }
            .into_any(),
        );
    }
    out.extend(fold(&mut folded));
    out.collect_view()
}

fn fold(folded: &mut Vec<AnyView>) -> Option<AnyView> {
    (!folded.is_empty()).then(|| {
        view! { <div class="settings-card settings-more">{std::mem::take(folded)}</div> }.into_any()
    })
}

/// Articles that belong together, on one card.
#[component]
fn Links(articles: Vec<HelpLink>, open: Open) -> impl IntoView {
    view! {
        <div class="settings-card">
            {articles.into_iter().map(|link| {
                let place = Place::Article(link.slug);
                view! {
                    <button class="settings-row settings-press" type="button" on:click=move |_| open.run(place.clone())>
                        <span class="settings-row-text">
                            <span class="settings-name">{link.title}</span>
                            {link.summary.filter(|said| !said.trim().is_empty()).map(|said| view! {
                                <span class="settings-help">{said}</span>
                            })}
                        </span>
                        {icons::turning(icons::ONWARD)}
                    </button>
                }
            }).collect_view()}
        </div>
    }
}

/// Append the viewer's active language to a Help API path so articles and search match the UI.
fn with_lang(path: &str, lang: &str) -> String {
    let lang = lang.trim();
    if lang.is_empty() {
        path.to_owned()
    } else if path.contains('?') {
        format!("{path}&lang={lang}")
    } else {
        format!("{path}?lang={lang}")
    }
}

#[component]
pub fn Help() -> impl IntoView {
    let shared = expect_context::<Shared>();
    let unavailable = RwSignal::new(false);
    let home = RwSignal::new(None::<HelpHome>);
    let page = RwSignal::new(Read::Waiting);
    let query = RwSignal::new(String::new());
    let results = RwSignal::new(None::<HelpResults>);
    let net_status = RwSignal::new(None::<String>);
    let net_busy = RwSignal::new(false);

    let place = RwSignal::new(Place::at(&address::fragment()));
    // The browser's own Back and Forward change the word and nothing else.
    on_window(leptos::ev::hashchange, move |_| {
        place.set(Place::at(&address::fragment()));
    });

    Effect::new(move |_| {
        let lang = shared.lang.get();
        let path = with_lang("/v1/help", &lang);
        host::ask(HttpMethod::Get, &path, None, move |status, body| {
            if shared.lang.try_get_untracked().as_deref() != Some(lang.as_str()) {
                return;
            }
            if (200..300).contains(&status)
                && let Some(parsed) = host::read::<HelpHome>(&body)
            {
                let _ = unavailable.try_set(false);
                let _ = home.try_set(Some(parsed));
            } else {
                let _ = unavailable.try_set(true);
            }
        });
    });

    // Whatever page is open is read again when the address or language changes. A page that has
    // been left does not draw over the one that is open now.
    Effect::new(move |_| {
        let now = place.get();
        let lang = shared.lang.get();
        page.set(Read::Waiting);
        let encoded = |word: &str| String::from(js_sys::encode_uri_component(word));
        let path = match &now {
            Place::Home => return,
            Place::Article(slug) => {
                with_lang(&format!("/v1/help/articles/{}", encoded(slug)), &lang)
            }
            Place::Policy(id) => with_lang(&format!("/v1/help/policies/{}", encoded(id)), &lang),
        };
        host::ask(HttpMethod::Get, &path, None, move |status, body| {
            if place.try_get_untracked().as_ref() != Some(&now)
                || shared.lang.try_get_untracked().as_deref() != Some(lang.as_str())
            {
                return;
            }
            let read = match (&now, (200..300).contains(&status)) {
                (Place::Article(_), true) => host::read(&body).map(Read::Article),
                (Place::Policy(_), true) => host::read(&body).map(Read::Policy),
                _ => None,
            };
            let _ = page.try_set(read.unwrap_or(Read::Missing));
        });
    });

    let open: Open = Callback::new(move |next: Place| {
        if place.get_untracked() != next {
            address::set_fragment(&next.word());
            place.set(next);
        }
        host::window().scroll_to_with_x_and_y(0.0, 0.0);
        put_on(HEAD);
    });

    let run_search = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        let raw = query.get_untracked();
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            results.set(None);
            return;
        }
        let encoded: String = js_sys::encode_uri_component(trimmed).into();
        let lang = shared.lang.get_untracked();
        let path = with_lang(&format!("/v1/help/search?q={encoded}"), &lang);
        host::ask(HttpMethod::Get, &path, None, move |status, body| {
            if (200..300).contains(&status)
                && let Some(found) = host::read::<HelpResults>(&body)
            {
                let _ = results.try_set(Some(found));
            }
        });
    };

    let check_network = move |_| {
        net_busy.set(true);
        net_status.set(None);
        let started_ms = host::window().performance().map_or(0.0, |p| p.now());
        host::ask(HttpMethod::Get, "/v1/hello", None, move |status, _| {
            let _ = net_busy.try_set(false);
            let elapsed = host::window()
                .performance()
                .map_or(0.0, |p| (p.now() - started_ms).max(0.0))
                .round() as u32;
            let said = if (200..300).contains(&status) {
                let digits = shared.digits.get_untracked();
                let ms_text = in_digits(&elapsed.max(1).to_string(), &digits);
                fill(&label_text(shared, "help.check.ok"), "ms", &ms_text)
            } else {
                label_text(shared, "help.check.fail")
            };
            let _ = net_status.try_set(Some(said));
        });
    };

    let support_email = move || {
        shared.hello.with(|h| {
            h.as_ref()
                .map(|hello| hello.brand.support_email.trim().to_owned())
                .filter(|s| !s.is_empty())
        })
    };

    // A page goes back to the list it was opened from, what was found goes back to the whole list,
    // and the whole list goes back Home.
    let go_back = move |_| {
        if place.get_untracked() != Place::Home {
            open.run(Place::Home);
        } else if results.get_untracked().is_some() {
            results.set(None);
            query.set(String::new());
        } else {
            host::go(route_address::HOME);
        }
    };

    let title = move || match page.get() {
        Read::Article(article) => article.title,
        Read::Policy(policy) => policy.title,
        _ => label_text(shared, "help.centre"),
    };

    let list = move || {
        if let Some(found) = results.get() {
            return if found.articles.is_empty() {
                view! { <p class="help-said" role="status">{label_text(shared, "error.not_found")}</p> }.into_any()
            } else {
                view! { <Links articles=found.articles open=open/> }.into_any()
            };
        }
        if unavailable.get() {
            return view! { <p class="help-said">{label_text(shared, "help.off")}</p> }.into_any();
        }
        let Some(data) = home.get() else {
            return view! { <p class="help-said" role="status">{label_text(shared, "say.loading")}</p> }
                .into_any();
        };
        view! {
            {(!data.popular.is_empty()).then(|| view! { <Links articles=data.popular open=open/> })}
            {data.topics.into_iter().map(|topic| view! {
                <h2>{topic.title}</h2>
                {topic.groups.into_iter().map(|group| view! {
                    <div class="help-group">
                        {(!group.title.is_empty()).then(|| view! { <h3>{group.title}</h3> })}
                        <Links articles=group.articles open=open/>
                    </div>
                }).collect_view()}
            }).collect_view()}
            {(!data.policies.is_empty()).then(|| view! {
                <h2>{label_text(shared, "help.policies")}</h2>
                <div class="settings-card">
                    {data.policies.into_iter().map(|policy| {
                        let place = Place::Policy(policy.id);
                        view! {
                            <button class="settings-row settings-press" type="button" on:click=move |_| open.run(place.clone())>
                                <span class="settings-row-text"><span class="settings-name">{policy.title}</span></span>
                                {icons::turning(icons::ONWARD)}
                            </button>
                        }
                    }).collect_view()}
                </div>
            })}
        }
        .into_any()
    };

    let tools = move || {
        view! {
            <div class="settings-card settings-more">
                <button
                    class="settings-row settings-press"
                    type="button"
                    aria-busy=move || if net_busy.get() { "true" } else { "false" }
                    disabled=move || net_busy.get()
                    on:click=check_network
                >
                    {icons::icon(icons::GLOBE)}
                    <span class="settings-row-text">
                        <span class="settings-name">{move || label_text(shared, "help.check")}</span>
                        <span class="settings-help" role="status">
                            {move || net_status.get().unwrap_or_else(|| label_text(shared, "help.check.hint"))}
                        </span>
                    </span>
                    {icons::turning(icons::ONWARD)}
                </button>
                <div class="settings-row">
                    {icons::icon(icons::MAIL)}
                    <span class="settings-row-text">
                        <span class="settings-name">{move || label_text(shared, "help.contact")}</span>
                        <span class="settings-help">
                            {move || match support_email() {
                                Some(email) => view! {
                                    {label_text(shared, "help.contact.hint")}
                                    " "
                                    <a class="help-link" href=format!("mailto:{email}")><bdi>{email.clone()}</bdi></a>
                                }.into_any(),
                                None => label_text(shared, "help.contact.none").into_any(),
                            }}
                        </span>
                    </span>
                </div>
            </div>
        }
    };

    view! {
        <div class="page settings-page">
            <Top bare=true/>
            <main class="settings-body help-frame">
                <button class="settings-back" type="button" on:click=go_back>
                    {icons::turning(icons::BACK)}
                    <span>{move || label_text(shared, "common.back")}</span>
                </button>
                <h1 id=HEAD tabindex="-1">{title}</h1>
                {move || match (place.get(), page.get()) {
                    (Place::Home, _) => view! {
                        <p class="help-intro">{move || label_text(shared, "help.intro")}</p>
                        <form class="help-search" role="search" on:submit=run_search>
                            {icons::icon(icons::SEARCH)}
                            <input
                                type="search"
                                autocomplete="off"
                                aria-label=move || label_text(shared, "nav.search")
                                placeholder=move || label_text(shared, "nav.search")
                                bind:value=query
                            />
                            <button class="settings-small" type="submit">{move || label_text(shared, "nav.search")}</button>
                        </form>
                        {list}
                        {tools}
                    }.into_any(),
                    (_, Read::Waiting) => view! {
                        <p class="help-said" role="status">{label_text(shared, "say.loading")}</p>
                    }.into_any(),
                    (_, Read::Missing) => view! {
                        <p class="help-said" role="status">{label_text(shared, "error.not_found")}</p>
                    }.into_any(),
                    (_, Read::Article(article)) => {
                        let digits = shared.digits.get();
                        view! {
                            {draw_sections(article.sections, open, &digits)}
                            {(!article.related.is_empty()).then(|| view! {
                                <div class="settings-more"><Links articles=article.related open=open/></div>
                            })}
                        }.into_any()
                    }
                    (_, Read::Policy(policy)) => {
                        let digits = shared.digits.get();
                        view! {
                            {policy.updated.map(|said| view! { <p class="help-intro">{said}</p> })}
                            {draw_sections(policy.sections, open, &digits)}
                        }.into_any()
                    }
                }}
            </main>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::Place;
    use crate::surfaces::tests_support::english;

    #[test]
    fn an_address_names_its_page_and_a_page_its_address() {
        for place in [
            Place::Home,
            Place::Article(String::from("profile-pin")),
            Place::Policy(String::from("privacy")),
        ] {
            assert_eq!(Place::at(&place.word()), place);
        }
        assert_eq!(Place::at("article/"), Place::Home);
        assert_eq!(Place::at("something"), Place::Home);
    }

    #[test]
    fn help_paths_carry_the_active_language() {
        use super::with_lang;

        assert_eq!(with_lang("/v1/help", "ar"), "/v1/help?lang=ar");
        assert_eq!(
            with_lang("/v1/help/search?q=pin", "ar"),
            "/v1/help/search?q=pin&lang=ar"
        );
        assert_eq!(with_lang("/v1/help", "  "), "/v1/help");
    }

    #[test]
    fn a_link_in_the_help_text_opens_the_page_it_names() {
        let base = contract::address::HELP;
        assert_eq!(
            Place::led_to(&format!("{base}/article/sources")),
            Some(Place::Article(String::from("sources")))
        );
        assert_eq!(
            Place::led_to(&format!("{base}/legal/privacy")),
            Some(Place::Policy(String::from("privacy")))
        );
        assert_eq!(Place::led_to(base), Some(Place::Home));
        assert_eq!(Place::led_to(&format!("{base}/contact")), Some(Place::Home));
        assert_eq!(Place::led_to("mailto:help@example.com"), None);
        assert_eq!(Place::led_to("/.well-known/security.txt"), None);
    }

    #[test]
    fn every_label_help_names_is_in_the_strings_file() {
        let book = english();
        for key in [
            "common.back",
            "error.not_found",
            "help.centre",
            "help.check",
            "help.check.fail",
            "help.check.hint",
            "help.check.ok",
            "help.contact",
            "help.contact.hint",
            "help.contact.none",
            "help.intro",
            "help.off",
            "help.policies",
            "nav.search",
            "say.loading",
        ] {
            assert!(book.contains_key(key), "strings/en.json has no {key}");
        }
    }
}
