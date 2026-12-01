//! Operator health console (`/ops`), backed by `GET /internal/health`.

use contract::address as contract_address;
use contract::hello::ServiceState;
use leptos::prelude::*;

use super::label_text;
use super::words::in_digits;
use crate::host;
use crate::ports::ops;
use crate::state::Shared;

fn state_label(shared: Shared, state: ServiceState) -> String {
    match state {
        ServiceState::Ready => label_text(shared, "ops.state.ready"),
        ServiceState::Degraded => label_text(shared, "ops.state.degraded"),
        ServiceState::Down => label_text(shared, "ops.state.down"),
        _ => String::from("—"),
    }
}

fn state_class(state: ServiceState) -> &'static str {
    match state {
        ServiceState::Ready => "ops-state ops-state-ready",
        ServiceState::Degraded => "ops-state ops-state-degraded",
        ServiceState::Down => "ops-state ops-state-down",
        _ => "ops-state",
    }
}

fn yes_no(shared: Shared, yes: bool) -> String {
    label_text(shared, if yes { "ops.yes" } else { "ops.no" })
}

fn digits_str(shared: Shared, raw: &str) -> String {
    shared.digits.with(|digits| in_digits(raw, digits))
}

fn format_failures(shared: Shared, host: &ops::ReachabilityHost) -> String {
    let total = digits_str(shared, &host.failures_total.to_string());
    if host.failures.is_empty() && host.ended_without_picture == 0 {
        return total;
    }
    let parts: Vec<String> = host
        .failures
        .iter()
        .map(|(kind, count)| format!("{kind}: {}", digits_str(shared, &count.to_string())))
        .collect();
    if parts.is_empty() {
        total
    } else {
        format!("{total} ({})", parts.join(", "))
    }
}

/// Accessible link to `/ops`, shown only when an operator token is already held.
#[component]
pub fn OpsEntry() -> impl IntoView {
    let shared = expect_context::<Shared>();
    let available = ops::has_token();
    available.then(|| {
        view! {
            <footer class="page-foot">
                <button class="plain" on:click=move |_| host::open_ops()>
                    {move || label_text(shared, "ops.title")}
                </button>
            </footer>
        }
    })
}

#[component]
pub fn Ops() -> impl IntoView {
    let shared = expect_context::<Shared>();
    let token_input = RwSignal::new(ops::saved_token().unwrap_or_default());
    let has_saved_token = RwSignal::new(ops::has_token());
    let loading = RwSignal::new(false);
    let reply = RwSignal::new(None::<ops::HealthReply>);

    let load = move |token: Option<String>, persist_on_ok: bool| {
        if loading.get_untracked() {
            return;
        }
        loading.set(true);
        let candidate = token.filter(|t| !t.trim().is_empty());
        let saved_attempt = candidate.clone();
        ops::fetch_health(candidate, move |answer| {
            loading.set(false);
            match &answer {
                ops::HealthReply::Ready(_) if persist_on_ok => {
                    if let Some(tok) = saved_attempt {
                        ops::save_token(&tok);
                        has_saved_token.set(true);
                    }
                }
                ops::HealthReply::Unauthorized if ops::has_token() => {
                    ops::clear_token();
                    has_saved_token.set(false);
                }
                _ => {}
            }
            reply.set(Some(answer));
        });
    };

    Effect::new(move |_| {
        load(ops::saved_token(), false);
    });

    let refresh = move |_| {
        let current = token_input.get_untracked();
        let token = if current.trim().is_empty() {
            ops::saved_token()
        } else {
            Some(current)
        };
        load(token, false);
    };

    let submit_token = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        let entered = token_input.get_untracked();
        load(Some(entered), true);
    };

    let clear_token = move |_| {
        ops::clear_token();
        token_input.set(String::new());
        has_saved_token.set(false);
        load(None, false);
    };

    view! {
        <div class="sheet ops-page">
            <header class="sheet-top ops-top">
                <button
                    class="plain"
                    aria-label=move || label_text(shared, "common.back")
                    on:click=move |_| host::go(contract_address::HOME)
                >
                    {move || label_text(shared, "common.back")}
                </button>
                <h1>{move || label_text(shared, "ops.title")}</h1>
                <span class="grow"></span>
                {move || has_saved_token.get().then(|| view! {
                    <button class="plain" on:click=clear_token>
                        {move || label_text(shared, "ops.token.clear")}
                    </button>
                })}
                <button class="glass" disabled=move || loading.get() on:click=refresh>
                    {move || label_text(shared, "ops.refresh")}
                </button>
            </header>
            <main class="ops-body">
                {move || match reply.get() {
                    None => view! {
                        <p class="ops-note" role="status" aria-live="polite">
                            {move || label_text(shared, "say.loading")}
                        </p>
                    }.into_any(),
                    Some(ops::HealthReply::Unauthorized) => view! {
                        <section class="ops-card ops-auth">
                            <p role="alert">{move || label_text(shared, "ops.unauthorized")}</p>
                            <form class="ops-token-form" on:submit=submit_token>
                                <label class="field-name" for="ops-token">
                                    {move || label_text(shared, "ops.token")}
                                </label>
                                <input
                                    id="ops-token"
                                    type="password"
                                    autocomplete="off"
                                    required
                                    aria-label=move || label_text(shared, "ops.token")
                                    bind:value=token_input
                                />
                                <button class="solid" type="submit" disabled=move || loading.get()>
                                    {move || label_text(shared, "ops.token.submit")}
                                </button>
                            </form>
                        </section>
                    }.into_any(),
                    Some(ops::HealthReply::Unavailable(_)) => view! {
                        <section class="ops-card ops-auth">
                            <p role="alert">{move || label_text(shared, "ops.unavailable")}</p>
                            <div class="row-of-buttons">
                                <button class="solid" on:click=refresh>
                                    {move || label_text(shared, "problem.retry")}
                                </button>
                            </div>
                        </section>
                    }.into_any(),
                    Some(ops::HealthReply::Ready(health)) => view! {
                        <HealthReport health=*health/>
                    }.into_any(),
                }}
            </main>
        </div>
    }
}

#[component]
fn HealthReport(health: ops::HealthSnapshot) -> impl IntoView {
    let shared = expect_context::<Shared>();
    let status = health.status;
    let build = health.build;
    let schema = health.schema;
    let catalogue = health.catalogue;
    let finder = health.finder;
    let reachability = health.reachability;
    let features_off = health.features_off;

    let manifest_text = match schema.manifest_schema_loaded {
        Some(loaded) => digits_str(
            shared,
            &format!("{loaded} / {}", schema.manifest_schema_expected),
        ),
        None => format!(
            "— / {}",
            digits_str(shared, &schema.manifest_schema_expected.to_string())
        ),
    };
    let rows_text = catalogue.row_count.map_or_else(
        || String::from("—"),
        |count| digits_str(shared, &count.to_string()),
    );
    let wire_text = format!("{} – {}", build.wire_min, build.wire_max);
    let finder_counts = format!(
        "{} / {} / {}",
        digits_str(shared, &finder.configured_count.to_string()),
        digits_str(shared, &finder.dark_or_degraded.to_string()),
        digits_str(shared, &finder.down.to_string())
    );
    let visitor_suffix = schema
        .visitor_tier
        .as_deref()
        .map(|tier| format!(" ({tier})"))
        .unwrap_or_default();

    view! {
        <section class="ops-summary">
            <span class="ops-summary-label">{move || label_text(shared, "ops.status")}</span>
            <span class=state_class(status)>{move || state_label(shared, status)}</span>
        </section>

        <div class="ops-grid">
            <section class="ops-card">
                <h2>{move || label_text(shared, "ops.build")}</h2>
                <dl class="ops-list">
                    <dt>{move || label_text(shared, "ops.build")}</dt>
                    <dd>{if build.id.is_empty() { String::from("—") } else { build.id }}</dd>
                    <dt>{move || label_text(shared, "ops.wire")}</dt>
                    <dd>{wire_text}</dd>
                </dl>
            </section>

            <section class="ops-card">
                <h2>{move || label_text(shared, "ops.schema")}</h2>
                <dl class="ops-list">
                    <dt>{move || label_text(shared, "ops.database")}</dt>
                    <dd>{move || yes_no(shared, schema.database_connected)}</dd>
                    <dt>{move || label_text(shared, "ops.manifest")}</dt>
                    <dd>{manifest_text}</dd>
                    <dt>{move || label_text(shared, "ops.play_log")}</dt>
                    <dd>{move || yes_no(shared, schema.play_log_active)}</dd>
                    <dt>{move || label_text(shared, "ops.accounts_required")}</dt>
                    <dd>{move || format!("{}{visitor_suffix}", yes_no(shared, schema.accounts_required))}</dd>
                </dl>
            </section>

            <section class="ops-card">
                <h2>{move || label_text(shared, "ops.catalogue")}</h2>
                <dl class="ops-list">
                    <dt>{move || label_text(shared, "ops.loaded")}</dt>
                    <dd>{move || yes_no(shared, catalogue.loaded)}</dd>
                    <dt>{move || label_text(shared, "ops.rows")}</dt>
                    <dd>{rows_text}</dd>
                    <dt>{move || label_text(shared, "ops.index")}</dt>
                    <dd>
                        <span class=state_class(catalogue.index)>
                            {move || state_label(shared, catalogue.index)}
                        </span>
                        {(catalogue.index_errors > 0).then(|| {
                            let errs = digits_str(shared, &catalogue.index_errors.to_string());
                            format!(" ({errs})")
                        })}
                    </dd>
                </dl>
            </section>

            <section class="ops-card">
                <h2>{move || label_text(shared, "ops.finder")}</h2>
                <dl class="ops-list">
                    <dt>{move || label_text(shared, "ops.status")}</dt>
                    <dd>
                        <span class=state_class(finder.state)>
                            {move || state_label(shared, finder.state)}
                        </span>
                    </dd>
                    <dt>{move || label_text(shared, "ops.finder")}</dt>
                    <dd>{finder_counts}</dd>
                </dl>
                {(!finder.finders.is_empty()).then(|| view! {
                    <ul class="ops-finders">
                        {finder.finders.into_iter().map(|probe| view! {
                            <li>
                                <span class="ops-mono">{probe.address}</span>
                                <span class=state_class(probe.state)>
                                    {move || state_label(shared, probe.state)}
                                </span>
                            </li>
                        }).collect_view()}
                    </ul>
                })}
            </section>

            <section class="ops-card">
                <h2>{move || label_text(shared, "ops.features_off")}</h2>
                {if features_off.is_empty() {
                    view! { <p class="ops-empty">{move || label_text(shared, "ops.none")}</p> }.into_any()
                } else {
                    view! {
                        <dl class="ops-list">
                            {features_off.into_iter().map(|off| view! {
                                <dt>{off.feature}</dt>
                                <dd>{off.reason}</dd>
                            }).collect_view()}
                        </dl>
                    }.into_any()
                }}
            </section>
        </div>

        <section class="ops-card ops-reachability">
            <div class="ops-reachability-head">
                <h2>{move || label_text(shared, "ops.reachability")}</h2>
                {(!reachability.day.is_empty()).then(|| view! {
                    <span class="ops-day">{digits_str(shared, &reachability.day)}</span>
                })}
            </div>
            {if !reachability.available || reachability.hosts.is_empty() {
                view! { <p class="ops-empty">{move || label_text(shared, "ops.none")}</p> }.into_any()
            } else {
                view! {
                    <div class="ops-table-wrap">
                        <table class="ops-table">
                            <thead>
                                <tr>
                                    <th scope="col">{move || label_text(shared, "ops.class")}</th>
                                    <th scope="col">{move || label_text(shared, "ops.host")}</th>
                                    <th scope="col">{move || label_text(shared, "ops.tries")}</th>
                                    <th scope="col">{move || label_text(shared, "ops.starts")}</th>
                                    <th scope="col">{move || label_text(shared, "ops.mean_start_ms")}</th>
                                    <th scope="col">{move || label_text(shared, "ops.rebuffers")}</th>
                                    <th scope="col">{move || label_text(shared, "ops.failures")}</th>
                                </tr>
                            </thead>
                            <tbody>
                                {reachability.hosts.into_iter().map(|row| {
                                    let tries = digits_str(shared, &row.tries.to_string());
                                    let starts = digits_str(shared, &row.starts.to_string());
                                    let mean_start = row
                                        .mean_start_ms
                                        .map_or_else(|| String::from("—"), |ms| digits_str(shared, &ms.to_string()));
                                    let rebuffers = digits_str(shared, &row.rebuffers.to_string());
                                    let failures = format_failures(shared, &row);
                                    view! {
                                        <tr>
                                            <td>{row.class}</td>
                                            <td class="ops-mono">{row.host}</td>
                                            <td>{tries}</td>
                                            <td>{starts}</td>
                                            <td>{mean_start}</td>
                                            <td>{rebuffers}</td>
                                            <td>{failures}</td>
                                        </tr>
                                    }
                                }).collect_view()}
                            </tbody>
                        </table>
                    </div>
                }.into_any()
            }}
        </section>
    }
}

#[cfg(test)]
mod tests {
    use contract::hello::ServiceState;

    use super::state_class;
    use crate::surfaces::tests_support::{english, source};

    #[test]
    fn every_label_this_screen_names_is_in_the_strings_file() {
        let book = english();
        for label in [
            "common.back",
            "ops.accounts_required",
            "ops.build",
            "ops.catalogue",
            "ops.class",
            "ops.database",
            "ops.failures",
            "ops.features_off",
            "ops.finder",
            "ops.host",
            "ops.index",
            "ops.loaded",
            "ops.manifest",
            "ops.mean_start_ms",
            "ops.no",
            "ops.none",
            "ops.play_log",
            "ops.reachability",
            "ops.rebuffers",
            "ops.refresh",
            "ops.rows",
            "ops.schema",
            "ops.starts",
            "ops.state.degraded",
            "ops.state.down",
            "ops.state.ready",
            "ops.status",
            "ops.title",
            "ops.token",
            "ops.token.clear",
            "ops.token.submit",
            "ops.tries",
            "ops.unauthorized",
            "ops.unavailable",
            "ops.wire",
            "ops.yes",
            "problem.retry",
            "say.loading",
        ] {
            assert!(book.contains_key(label), "strings/en.json has no {label}");
        }
    }

    #[test]
    fn every_service_state_has_a_styled_class_in_the_stylesheet() {
        let css = source("apps/web/style.css");
        for state in [
            ServiceState::Ready,
            ServiceState::Degraded,
            ServiceState::Down,
        ] {
            let classes = state_class(state);
            let specific = classes.split_whitespace().last().expect("state class");
            assert!(
                css.contains(&format!(".{specific}")),
                "apps/web/style.css is missing .{specific}"
            );
        }
    }
}
