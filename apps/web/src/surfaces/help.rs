//! Help centre: topics, search, articles, policies, contact info, and network check.

use contract::core_msg::HttpMethod;
use contract::help::{
    HelpArticle, HelpBlock, HelpBlockKind, HelpHome, HelpLine, HelpPolicy, HelpResults, HelpSection,
};
use leptos::prelude::*;

use super::label_text;
use super::words::{fill, in_digits};
use crate::host;
use crate::ports::address;
use crate::state::Shared;

#[derive(Clone, Debug)]
enum HelpView {
    Home,
    Article(HelpArticle),
    Policy(HelpPolicy),
}

fn render_line(line: HelpLine) -> impl IntoView {
    line.runs
        .into_iter()
        .map(|run| {
            if run.bold {
                view! { <strong>{run.text}</strong> }.into_any()
            } else {
                view! { <span>{run.text}</span> }.into_any()
            }
        })
        .collect_view()
}

fn render_block(block: HelpBlock) -> AnyView {
    match block.kind {
        HelpBlockKind::Heading => view! {
            <div class="help-block">
                {block.lines.into_iter().map(|line| view! { <h3>{render_line(line)}</h3> }).collect_view()}
            </div>
        }
        .into_any(),
        HelpBlockKind::Steps => view! {
            <ol class="help-steps">
                {block.lines.into_iter().map(|line| view! { <li>{render_line(line)}</li> }).collect_view()}
            </ol>
        }
        .into_any(),
        HelpBlockKind::List => view! {
            <ul class="help-list">
                {block.lines.into_iter().map(|line| view! { <li>{render_line(line)}</li> }).collect_view()}
            </ul>
        }
        .into_any(),
        HelpBlockKind::Note => view! {
            <aside class="help-note">
                {block.lines.into_iter().map(|line| view! { <p>{render_line(line)}</p> }).collect_view()}
            </aside>
        }
        .into_any(),
        _ => view! {
            <div class="help-block">
                {block.lines.into_iter().map(|line| view! { <p>{render_line(line)}</p> }).collect_view()}
            </div>
        }
        .into_any(),
    }
}

fn render_section(section: HelpSection) -> impl IntoView {
    let title = section.title;
    let blocks = section.blocks;
    if section.folded {
        view! {
            <details class="help-section">
                <summary>{title.unwrap_or_default()}</summary>
                {blocks.into_iter().map(render_block).collect_view()}
            </details>
        }
        .into_any()
    } else {
        view! {
            <section class="help-section">
                {title.map(|t| view! { <h2>{t}</h2> })}
                {blocks.into_iter().map(render_block).collect_view()}
            </section>
        }
        .into_any()
    }
}

#[component]
pub fn Help() -> impl IntoView {
    let shared = expect_context::<Shared>();
    let started = RwSignal::new(false);
    let unavailable = RwSignal::new(false);
    let home = RwSignal::new(None::<HelpHome>);
    let current = RwSignal::new(HelpView::Home);
    let query = RwSignal::new(String::new());
    let results = RwSignal::new(None::<HelpResults>);
    let net_status = RwSignal::new(None::<String>);
    let net_busy = RwSignal::new(false);

    Effect::new(move |_| {
        if started.get_untracked() {
            return;
        }
        started.set(true);
        host::ask(HttpMethod::Get, "/v1/help", None, move |status, text| {
            if (200..300).contains(&status)
                && let Ok(parsed) = serde_json::from_str::<HelpHome>(&text)
            {
                home.set(Some(parsed));
            } else {
                unavailable.set(true);
            }
        });
    });

    let open_article = Callback::new(move |slug: String| {
        let encoded: String = js_sys::encode_uri_component(&slug).into();
        let path = format!("/v1/help/articles/{encoded}");
        host::ask(HttpMethod::Get, &path, None, move |status, text| {
            if (200..300).contains(&status)
                && let Ok(article) = serde_json::from_str::<HelpArticle>(&text)
            {
                current.set(HelpView::Article(article));
            }
        });
    });

    let open_policy = Callback::new(move |id: String| {
        let encoded: String = js_sys::encode_uri_component(&id).into();
        let path = format!("/v1/help/policies/{encoded}");
        host::ask(HttpMethod::Get, &path, None, move |status, text| {
            if (200..300).contains(&status)
                && let Ok(policy) = serde_json::from_str::<HelpPolicy>(&text)
            {
                current.set(HelpView::Policy(policy));
            }
        });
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
        let path = format!("/v1/help/search?q={encoded}");
        host::ask(HttpMethod::Get, &path, None, move |status, text| {
            if (200..300).contains(&status)
                && let Ok(found) = serde_json::from_str::<HelpResults>(&text)
            {
                current.set(HelpView::Home);
                results.set(Some(found));
            }
        });
    };

    let check_network = move |_| {
        net_busy.set(true);
        net_status.set(None);
        let started_ms = host::window().performance().map_or(0.0, |p| p.now());
        host::ask(HttpMethod::Get, "/v1/hello", None, move |status, _| {
            net_busy.set(false);
            let elapsed = host::window()
                .performance()
                .map_or(0.0, |p| (p.now() - started_ms).max(0.0))
                .round() as u32;
            if (200..300).contains(&status) {
                let digits = shared.digits.get_untracked();
                let ms_text = in_digits(&elapsed.to_string(), &digits);
                let ok_text = label_text(shared, "help.check.ok");
                net_status.set(Some(fill(&ok_text, "ms", &ms_text)));
            } else {
                net_status.set(Some(label_text(shared, "help.check.fail")));
            }
        });
    };

    let support_email = move || {
        shared.hello.with(|h| {
            h.as_ref()
                .map(|hello| hello.brand.support_email.clone())
                .filter(|s| !s.trim().is_empty())
        })
    };

    let go_back = move |_| match current.get_untracked() {
        HelpView::Home => address::back(),
        _ => current.set(HelpView::Home),
    };

    view! {
        <div class="sheet help-page">
            <header class="sheet-top">
                <button
                    class="plain"
                    aria-label=move || label_text(shared, "common.back")
                    on:click=go_back
                >
                    {move || label_text(shared, "common.back")}
                </button>
                <h1>{move || label_text(shared, "help.title")}</h1>
            </header>
            <main class="help-body">
                <p class="help-intro">{move || label_text(shared, "help.intro")}</p>
                <form class="help-search" on:submit=run_search>
                    <label class="said" for="help-search-field">{move || label_text(shared, "nav.search")}</label>
                    <input
                        id="help-search-field"
                        type="search"
                        autocomplete="off"
                        aria-label=move || label_text(shared, "nav.search")
                        bind:value=query
                    />
                    <button class="solid" type="submit">{move || label_text(shared, "nav.search")}</button>
                </form>

                {move || match current.get() {
                    HelpView::Article(article) => view! {
                        <article class="help-card">
                            <h2>{article.title}</h2>
                            {article.sections.into_iter().map(render_section).collect_view()}
                            {(!article.related.is_empty()).then(|| view! {
                                <div class="help-related">
                                    {article.related.into_iter().map(|link| {
                                        let slug = link.slug;
                                        view! {
                                            <button class="plain help-link" type="button" on:click=move |_| open_article.run(slug.clone())>
                                                {link.title}
                                            </button>
                                        }
                                    }).collect_view()}
                                </div>
                            })}
                        </article>
                    }.into_any(),
                    HelpView::Policy(policy) => view! {
                        <article class="help-card">
                            <h2>{policy.title}</h2>
                            {policy.updated.map(|u| view! { <p class="help-updated">{u}</p> })}
                            {policy.sections.into_iter().map(render_section).collect_view()}
                        </article>
                    }.into_any(),
                    HelpView::Home => {
                        if let Some(found) = results.get() {
                            if found.articles.is_empty() {
                                return view! {
                                    <p class="sheet-empty">{label_text(shared, "error.not_found")}</p>
                                }.into_any();
                            }
                            return view! {
                                <section class="help-card">
                                    {found.articles.into_iter().map(|link| {
                                        let slug = link.slug;
                                        view! {
                                            <button class="help-article-btn" type="button" on:click=move |_| open_article.run(slug.clone())>
                                                <strong>{link.title}</strong>
                                                {link.summary.map(|s| view! { <small>{s}</small> })}
                                            </button>
                                        }
                                    }).collect_view()}
                                </section>
                            }.into_any();
                        }
                        if unavailable.get() {
                            return view! {
                                <p class="settings-note">{label_text(shared, "help.off")}</p>
                            }.into_any();
                        }
                        let Some(data) = home.get() else {
                            return view! {
                                <p class="settings-note" role="status">{label_text(shared, "say.loading")}</p>
                            }.into_any();
                        };
                        view! {
                            <div class="help-grid">
                                {(!data.popular.is_empty()).then(|| view! {
                                    <section class="help-card">
                                        <h2>{label_text(shared, "help.centre")}</h2>
                                        {data.popular.into_iter().map(|link| {
                                            let slug = link.slug;
                                            view! {
                                                <button class="help-article-btn" type="button" on:click=move |_| open_article.run(slug.clone())>
                                                    <strong>{link.title}</strong>
                                                    {link.summary.map(|s| view! { <small>{s}</small> })}
                                                </button>
                                            }
                                        }).collect_view()}
                                    </section>
                                })}
                                {data.topics.into_iter().map(|topic| view! {
                                    <section class="help-card">
                                        <h2>{topic.title}</h2>
                                        {topic.groups.into_iter().map(|group| view! {
                                            <div class="help-group">
                                                <h3>{group.title}</h3>
                                                {group.articles.into_iter().map(|link| {
                                                    let slug = link.slug;
                                                    view! {
                                                        <button class="help-article-btn" type="button" on:click=move |_| open_article.run(slug.clone())>
                                                            <strong>{link.title}</strong>
                                                            {link.summary.map(|s| view! { <small>{s}</small> })}
                                                        </button>
                                                    }
                                                }).collect_view()}
                                            </div>
                                        }).collect_view()}
                                    </section>
                                }).collect_view()}
                                {(!data.policies.is_empty()).then(|| view! {
                                    <section class="help-card">
                                        <h2>{label_text(shared, "help.policies")}</h2>
                                        {data.policies.into_iter().map(|policy| {
                                            let id = policy.id;
                                            view! {
                                                <button class="plain help-link" type="button" on:click=move |_| open_policy.run(id.clone())>
                                                    {policy.title}
                                                </button>
                                            }
                                        }).collect_view()}
                                    </section>
                                })}
                            </div>
                        }.into_any()
                    }
                }}

                <section class="help-tools">
                    <div class="settings-card">
                        <h2>{move || label_text(shared, "help.check")}</h2>
                        <p class="settings-note">{move || label_text(shared, "help.check.hint")}</p>
                        <button
                            class="glass settings-action"
                            type="button"
                            disabled=move || net_busy.get()
                            on:click=check_network
                        >
                            {move || label_text(shared, "help.check")}
                        </button>
                        {move || net_status.get().map(|text| view! {
                            <p class="settings-note" role="status">{text}</p>
                        })}
                    </div>
                    <div class="settings-card">
                        <h2>{move || label_text(shared, "help.contact")}</h2>
                        {move || match support_email() {
                            Some(email) => {
                                let href = format!("mailto:{email}");
                                view! {
                                    <p class="settings-note">
                                        {label_text(shared, "help.contact.hint")}
                                        " "
                                        <a class="help-mail" href=href>{email}</a>
                                    </p>
                                }.into_any()
                            },
                            None => view! {
                                <p class="settings-note">{label_text(shared, "help.contact.none")}</p>
                            }.into_any(),
                        }}
                    </div>
                </section>
            </main>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use crate::surfaces::tests_support::english;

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
            "help.title",
            "nav.search",
            "say.loading",
        ] {
            assert!(book.contains_key(key), "strings/en.json has no {key}");
        }
    }
}
