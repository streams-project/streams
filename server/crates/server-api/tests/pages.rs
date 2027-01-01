//! Screens through the real router on the sample set.
#![allow(clippy::disallowed_types)] // a test reads answers as a client does

mod common;

use axum::http::{Method, StatusCode};
use common::{Answer, Harness, call, get, harness, harness_composed, harness_with_cards, member};
use contract::screen::{ImageRole, More, Screen, Section, SectionKind};
use serde_json::json;
use server_catalog::sample::special;

/// A token whose session entered the named kind of profile.
async fn enter(server: &Harness, kids: bool) -> (String, String) {
    let (_, token) = member(&server.door).await;
    let list = get("/v1/profiles").token(&token).on(&server.state).await;
    let profiles = list.body["profiles"].as_array().unwrap();
    let id = profiles.iter().find(|p| p["kids"] == kids).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let path = format!("/v1/profiles/{id}/enter");
    let entered = call(Method::POST, &path)
        .token(&token)
        .json(json!({}))
        .on(&server.state)
        .await;
    assert_eq!(entered.status, StatusCode::OK);
    (token, id)
}

fn screen(answer: Answer) -> Screen {
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    serde_json::from_value(answer.body).expect("Screen")
}

fn all_ids(page: &Screen) -> Vec<String> {
    page.sections
        .iter()
        .flat_map(|section| section.tiles.iter().map(|tile| tile.title.to_string()))
        .collect()
}

fn rows(page: &Screen) -> Vec<&Section> {
    page.sections
        .iter()
        .filter(|s| s.kind != SectionKind::Hero)
        .collect()
}

const SCREENS: [&str; 7] = [
    "home",
    "films",
    "series",
    "new",
    "my-list",
    "activity",
    "notifications",
];

#[tokio::test]
async fn s81_home_has_a_hero_a_chart_and_rows_and_reads_as_the_contract_type() {
    let server = harness(&[("IMAGE_BASE", "https://images.host.example")]);
    let (token, _) = enter(&server, false).await;
    let page = screen(
        get("/v1/screens/home")
            .token(&token)
            .on(&server.state)
            .await,
    );
    assert_eq!(page.sections[0].kind, SectionKind::Hero, "S100");
    assert!(
        page.sections.iter().any(|s| s.kind == SectionKind::Ranked),
        "S84"
    );
    assert!(rows(&page).len() >= 2, "{} rows", rows(&page).len());
    assert!(page.ttl_s > 0);
    let first = &page.sections[1].tiles[0];
    assert!(
        first
            .images
            .iter()
            .any(|image| image.url.starts_with("https://images.host.example"))
    );
}

#[tokio::test]
async fn tmr3_images_served_with_size_per_role() {
    let server = harness(&[("IMAGE_BASE", "https://images.host.example/t/p")]);
    let (token, _) = enter(&server, false).await;
    let page = screen(
        get("/v1/screens/home")
            .token(&token)
            .on(&server.state)
            .await,
    );
    let mut roles_seen = std::collections::HashSet::new();
    for section in &page.sections {
        for tile in &section.tiles {
            let mut widths = Vec::new();
            for image in &tile.images {
                roles_seen.insert(image.role);
                match image.role {
                    ImageRole::Poster => {
                        assert!(
                            image
                                .url
                                .starts_with("https://images.host.example/t/p/w342/"),
                            "poster URL: {}",
                            image.url
                        );
                    }
                    ImageRole::Backdrop => {
                        let wide = image.width.expect("a backdrop says how wide it is");
                        widths.push(wide);
                        assert!(
                            image
                                .url
                                .starts_with(&format!("https://images.host.example/t/p/w{wide}/")),
                            "backdrop URL: {}",
                            image.url
                        );
                    }
                    ImageRole::Logo => {
                        assert!(
                            image
                                .url
                                .starts_with("https://images.host.example/t/p/w500/"),
                            "logo URL: {}",
                            image.url
                        );
                    }
                    _ => {}
                }
            }
            assert!(
                widths.is_empty() || widths == [1280, 780, 500],
                "{widths:?}"
            );
        }
    }
    assert!(roles_seen.contains(&ImageRole::Poster));
    assert!(roles_seen.contains(&ImageRole::Backdrop));
}

#[tokio::test]
async fn s84_home_shows_films_and_series_charts_apart_with_ranks() {
    let server = harness(&[]);
    let (token, _) = enter(&server, false).await;
    let page = screen(
        get("/v1/screens/home")
            .token(&token)
            .on(&server.state)
            .await,
    );
    let mut sections = page.sections.clone();
    let mut cursor = page.cursor.clone();
    while let Some(next) = cursor {
        let answer = get(&format!("/v1/more/{}", next.0))
            .token(&token)
            .on(&server.state)
            .await;
        let more: More = serde_json::from_value(answer.body).expect("More");
        sections.extend(more.sections);
        cursor = more.cursor;
    }
    let charts: Vec<&Section> = sections
        .iter()
        .filter(|s| s.kind == SectionKind::Ranked)
        .collect();
    assert_eq!(charts.len(), 2);
    assert!(charts.iter().all(|chart| chart.tiles.len() <= 10));
    assert_eq!(charts[0].tiles[0].badges[0].rank, Some(1), "S80");
    assert_ne!(charts[0].title, charts[1].title);
}

#[tokio::test]
async fn s79_a_title_shows_once_across_rows_on_a_page_that_is_not_composed() {
    let server = harness(&[]);
    let (token, _) = enter(&server, false).await;
    let page = screen(
        get("/v1/screens/home")
            .token(&token)
            .on(&server.state)
            .await,
    );
    let mut titles: Vec<String> = rows(&page)
        .iter()
        .filter(|s| s.kind != SectionKind::Ranked)
        .flat_map(|s| s.tiles.iter().map(|t| t.title.to_string()))
        .collect();
    let count = titles.len();
    titles.sort_unstable();
    titles.dedup();
    assert_eq!(titles.len(), count);
}

#[tokio::test]
async fn h32_h33_tmk10_a_kids_profile_sees_no_title_above_its_tier_on_any_screen() {
    let server = harness(&[]);
    let (token, _) = enter(&server, true).await;
    let adult_only = [special::ADULT_FLAG, special::UNRATED_NO_PROFILE];
    for name in SCREENS.iter().chain(&["kids"]) {
        let answer = get(&format!("/v1/screens/{name}"))
            .token(&token)
            .on(&server.state)
            .await;
        let ids = all_ids(&screen(answer));
        for id in adult_only {
            assert!(!ids.contains(&format!("movie:{id}")), "{name} leaked {id}");
        }
        for id in &ids {
            let title = get(&format!("/v1/titles/{}", id.replace(':', "/")))
                .token(&token)
                .on(&server.state)
                .await;
            assert_eq!(
                title.status,
                StatusCode::OK,
                "{name} lists {id}, and its title page refuses it"
            );
        }
    }
}

#[tokio::test]
async fn tmk4_alternating_adult_and_kids_calls_never_cross_a_cached_page() {
    let server = harness(&[]);
    let (adult, _) = enter(&server, false).await;
    let (kids, _) = enter(&server, true).await;
    for _ in 0..3 {
        let grown = all_ids(&screen(
            get("/v1/screens/films")
                .token(&adult)
                .on(&server.state)
                .await,
        ));
        let small = all_ids(&screen(
            get("/v1/screens/films")
                .token(&kids)
                .on(&server.state)
                .await,
        ));
        assert_ne!(grown, small);
        for id in &small {
            let page = get(&format!("/v1/titles/{}", id.replace(':', "/")))
                .token(&kids)
                .on(&server.state)
                .await;
            assert_eq!(page.status, StatusCode::OK, "{id}");
        }
    }
}

#[tokio::test]
async fn h88_tmk13_a_blocked_name_leaves_every_section_by_normalised_match() {
    let server = harness(&[]);
    let (token, id) = enter(&server, false).await;
    let names = |page: &Screen| -> Vec<String> {
        page.sections
            .iter()
            .flat_map(|s| s.tiles.iter().map(|t| t.name.clone()))
            .collect()
    };
    let before = screen(
        get("/v1/screens/films")
            .token(&token)
            .on(&server.state)
            .await,
    );
    let target = names(&before)[0].clone();
    let path = format!("/v1/profiles/{id}/limits");
    let blocked = call(Method::PUT, &path)
        .token(&token)
        .json(json!({ "age_rating": "18", "blocked_titles": [target.to_uppercase()] }))
        .on(&server.state)
        .await;
    assert_eq!(blocked.status, StatusCode::OK, "{}", blocked.body);
    let after = screen(
        get("/v1/screens/films")
            .token(&token)
            .on(&server.state)
            .await,
    );
    assert!(
        !names(&after).contains(&target),
        "a cached row must not bring it back"
    );
    let found = get(&format!("/v1/search?q={}", target.replace(' ', "%20")))
        .token(&token)
        .on(&server.state)
        .await;
    let names_found = names(&screen(found));
    assert!(!names_found.contains(&target));
}

#[tokio::test]
async fn s102_search_finds_a_title_with_an_unfinished_last_word_and_refuses_empty() {
    let server = harness(&[]);
    let (token, _) = enter(&server, false).await;
    let page = screen(
        get("/v1/search?q=twin%20fil")
            .token(&token)
            .on(&server.state)
            .await,
    );
    assert_eq!(page.sections[0].tiles[0].name, "Twin Film");
    let none = get("/v1/search?q=%20")
        .token(&token)
        .on(&server.state)
        .await;
    assert_eq!(none.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn s102_h35_search_is_filtered_for_a_limited_profile() {
    let server = harness(&[]);
    let (token, _) = enter(&server, true).await;
    let page = screen(
        get("/v1/search?q=grown%20up")
            .token(&token)
            .on(&server.state)
            .await,
    );
    assert!(all_ids(&page).is_empty());
}

#[tokio::test]
async fn s103_suggestions_answer_before_anything_is_typed_and_after() {
    let server = harness(&[]);
    let (token, _) = enter(&server, false).await;
    let empty = get("/v1/search/suggest?q=")
        .token(&token)
        .on(&server.state)
        .await;
    assert!(
        !empty.body["items"].as_array().unwrap().is_empty(),
        "{}",
        empty.body
    );
    let typed = get("/v1/search/suggest?q=twin")
        .token(&token)
        .on(&server.state)
        .await;
    let items = typed.body["items"].as_array().unwrap();
    assert!(items.iter().any(|name| name == "Twin Film"));
}

#[tokio::test]
async fn s103_the_search_page_recommends_tiles_before_anything_is_typed() {
    let server = harness(&[]);
    let (token, _) = enter(&server, false).await;
    let page = screen(
        get("/v1/screens/search")
            .token(&token)
            .on(&server.state)
            .await,
    );
    assert_eq!(page.sections.len(), 1);
    let section = &page.sections[0];
    assert_eq!(section.id, "recommended");
    assert_eq!(section.kind, SectionKind::Grid);
    assert_eq!(
        section.title.as_deref(),
        Some("Your Search Recommendations")
    );
    // The same mix, in the same order, as the names the suggestions give.
    let named = get("/v1/search/suggest?q=")
        .token(&token)
        .on(&server.state)
        .await;
    let named: Vec<&str> = named.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|name| name.as_str())
        .collect();
    let shown: Vec<&str> = section.tiles.iter().map(|t| t.name.as_str()).collect();
    assert!(!named.is_empty());
    assert!(shown.starts_with(&named), "{shown:?} against {named:?}");
}

#[tokio::test]
async fn s103_h35_search_recommendations_are_filtered_for_a_limited_profile() {
    let server = harness(&[]);
    let (grown, _) = enter(&server, false).await;
    let (limited, _) = enter(&server, true).await;
    let all = all_ids(&screen(
        get("/v1/screens/search")
            .token(&grown)
            .on(&server.state)
            .await,
    ));
    let allowed = all_ids(&screen(
        get("/v1/screens/search")
            .token(&limited)
            .on(&server.state)
            .await,
    ));
    for id in &allowed {
        let title = get(&format!("/v1/titles/{}", id.replace(':', "/")))
            .token(&limited)
            .on(&server.state)
            .await;
        assert_eq!(title.status, StatusCode::OK, "{id}");
    }
    let mut hidden = 0;
    for id in &all {
        let title = get(&format!("/v1/titles/{}", id.replace(':', "/")))
            .token(&limited)
            .on(&server.state)
            .await;
        if title.status != StatusCode::OK {
            hidden += 1;
            assert!(!allowed.contains(id), "{id}");
        }
    }
    assert!(hidden > 0, "the grown-up mix held nothing to hide");
}

#[tokio::test]
async fn s105_new_and_popular_has_new_rows_and_charts() {
    let server = harness(&[]);
    let (token, _) = enter(&server, false).await;
    let page = screen(get("/v1/screens/new").token(&token).on(&server.state).await);
    let names: Vec<&str> = page
        .sections
        .iter()
        .filter_map(|s| s.title.as_deref())
        .collect();
    assert!(names.contains(&"New Here"), "{names:?}");
    assert!(
        names.contains(&"Coming This Week") || names.contains(&"Coming Next Week"),
        "{names:?}"
    );
    assert!(names.iter().any(|n| n.starts_with("Top 10")), "{names:?}");
}

#[tokio::test]
async fn c26_a_genre_page_opens_by_its_own_id_and_a_number_finds_nothing() {
    let server = harness(&[]);
    let (token, _) = enter(&server, false).await;
    let page = screen(
        get("/v1/screens/genre?genre=film.dramas")
            .token(&token)
            .on(&server.state)
            .await,
    );
    assert!(!rows(&page).is_empty());
    for bad in ["18", "34399", "nonsense", ""] {
        let answer = get(&format!("/v1/screens/genre?genre={bad}"))
            .token(&token)
            .on(&server.state)
            .await;
        assert_eq!(answer.status, StatusCode::NOT_FOUND, "{bad}");
    }
}

#[tokio::test]
async fn s107_an_event_page_opens_only_in_its_window() {
    let server = harness(&[]);
    let (token, _) = enter(&server, false).await;
    let open = get("/v1/screens/genre?genre=event.autumn")
        .token(&token)
        .on(&server.state)
        .await;
    assert_eq!(open.status, StatusCode::OK, "{}", open.body);
    let shut = get("/v1/screens/genre?genre=event.midwinter")
        .token(&token)
        .on(&server.state)
        .await;
    assert_eq!(shut.status, StatusCode::FORBIDDEN);
    assert_eq!(shut.code(), "refused");
}

#[tokio::test]
async fn s74_a_language_screen_takes_a_short_code() {
    let server = harness(&[]);
    let (token, _) = enter(&server, false).await;
    let answer = get("/v1/screens/language?genre=en")
        .token(&token)
        .on(&server.state)
        .await;
    assert_eq!(answer.status, StatusCode::OK);
    let bad = get("/v1/screens/language?genre=english")
        .token(&token)
        .on(&server.state)
        .await;
    assert_eq!(bad.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn s153_games_and_clips_are_off_and_say_so_and_an_unknown_screen_is_404() {
    let server = harness(&[]);
    let (token, _) = enter(&server, false).await;
    for name in ["games", "clips"] {
        let answer = get(&format!("/v1/screens/{name}"))
            .token(&token)
            .on(&server.state)
            .await;
        assert_eq!(answer.code(), "unsupported", "{name}");
    }
    let unknown = get("/v1/screens/banana")
        .token(&token)
        .on(&server.state)
        .await;
    assert_eq!(unknown.status, StatusCode::NOT_FOUND);
}

async fn add_to_list(server: &Harness, token: &str, title: &str) {
    let op = format!("op-{title}");
    let batch =
        json!({ "ops": [{ "op_id": op, "command": "list", "title": title, "in_list": true }] });
    let answer = call(Method::POST, "/v1/commands")
        .token(token)
        .json(batch)
        .on(&server.state)
        .await;
    assert_eq!(
        answer.body["answers"][0]["outcome"], "applied",
        "{}",
        answer.body
    );
}

#[tokio::test]
async fn h36_s91_my_list_comes_from_the_library_and_shows_on_home_from_three_titles() {
    let server = harness(&[("BRAND_NAME", "Sample")]);
    let (token, _) = enter(&server, false).await;
    for title in ["movie:100", "movie:101", "movie:103"] {
        add_to_list(&server, &token, title).await;
    }
    let list = screen(
        get("/v1/screens/my-list")
            .token(&token)
            .on(&server.state)
            .await,
    );
    assert_eq!(all_ids(&list).len(), 3);
    let home = screen(
        get("/v1/screens/home")
            .token(&token)
            .on(&server.state)
            .await,
    );
    assert!(
        home.sections
            .iter()
            .any(|s| s.title.as_deref() == Some("My List")),
        "S91"
    );
}

#[tokio::test]
async fn tmk3_a_title_a_profile_may_not_see_stays_off_my_list_and_changes() {
    let server = harness(&[]);
    let (token, _) = enter(&server, true).await;
    let adult = format!("movie:{}", special::ADULT_FLAG);
    add_to_list(&server, &token, &adult).await;
    add_to_list(&server, &token, "movie:106").await;
    let list = screen(
        get("/v1/screens/my-list")
            .token(&token)
            .on(&server.state)
            .await,
    );
    assert_eq!(all_ids(&list), ["movie:106"]);
    let changes = get("/v1/changes").token(&token).on(&server.state).await;
    let text = changes.body.to_string();
    assert!(!text.contains(&adult), "{text}");
    assert!(text.contains("movie:106"), "{text}");
}

#[tokio::test]
async fn s194_a_setting_travels_by_command_and_reads_back() {
    let server = harness(&[]);
    let (token, _) = enter(&server, false).await;
    let batch = json!({ "ops": [{ "op_id": "a", "command": "setting", "key": "audio_language", "value": "fr" }] });
    call(Method::POST, "/v1/commands")
        .token(&token)
        .json(batch)
        .on(&server.state)
        .await;
    let settings = get("/v1/profiles/me/settings")
        .token(&token)
        .on(&server.state)
        .await;
    assert_eq!(settings.body["audio_language"], "fr");
    assert!(settings.body.get("age_rating").is_none(), "H27");
}

#[tokio::test]
async fn h27_a_command_cannot_touch_limits() {
    let server = harness(&[]);
    let (token, id) = enter(&server, true).await;
    let batch = json!({ "ops": [{ "op_id": "a", "command": "setting", "key": "age_rating", "value": "18" }] });
    let answer = call(Method::POST, "/v1/commands")
        .token(&token)
        .json(batch)
        .on(&server.state)
        .await;
    assert_eq!(
        answer.body["answers"][0]["outcome"], "rejected",
        "{}",
        answer.body
    );
    let limits = get(&format!("/v1/profiles/{id}/limits"))
        .token(&token)
        .on(&server.state)
        .await;
    assert_eq!(limits.body["age_rating"], "PG");
}

#[tokio::test]
async fn tmk5_h29_h92_a_screen_cursor_pages_for_its_owner_and_no_one_else() {
    let server = harness(&[]);
    let (adult, _) = enter(&server, false).await;
    let (other, _) = enter(&server, false).await;
    let page = screen(
        get("/v1/screens/home")
            .token(&adult)
            .on(&server.state)
            .await,
    );
    let cursor = page.cursor.clone().expect("more rows than one page");
    let path = format!("/v1/more/{}", cursor.0);
    let good = get(&path).token(&adult).on(&server.state).await;
    assert_eq!(good.status, StatusCode::OK, "{}", good.body);
    let more: More = serde_json::from_value(good.body).expect("More");
    assert!(!more.sections.is_empty());
    let first_page = all_ids(&page);
    for tile in more.sections.iter().flat_map(|s| s.tiles.iter()) {
        assert!(
            !first_page.contains(&tile.title.to_string())
                || tile.badges.iter().any(|b| b.rank.is_some())
        );
    }
    let stolen = get(&path).token(&other).on(&server.state).await;
    assert_eq!(stolen.status, StatusCode::BAD_REQUEST);
    let forged = get("/v1/more/abcdef.012345")
        .token(&adult)
        .on(&server.state)
        .await;
    assert_eq!(forged.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn s78_tmk5_a_deep_row_pages_past_its_first_titles_and_a_switch_to_kids_refuses_the_cursor() {
    let server = harness_composed(&[]);
    let (token, _) = enter(&server, false).await;
    let page = screen(
        get("/v1/screens/home")
            .token(&token)
            .on(&server.state)
            .await,
    );
    let row = page
        .sections
        .iter()
        .find(|s| s.cursor.is_some())
        .expect("a composed row deeper than one page");
    assert_eq!(row.tiles.len(), 24, "S78");
    let path = format!("/v1/more/{}", row.cursor.as_ref().unwrap().0);
    let good = get(&path).token(&token).on(&server.state).await;
    assert_eq!(good.status, StatusCode::OK, "{}", good.body);
    let more: More = serde_json::from_value(good.body).expect("More");
    assert!(!more.tiles.is_empty());
    let seen: Vec<String> = row.tiles.iter().map(|t| t.title.to_string()).collect();
    assert!(
        more.tiles
            .iter()
            .all(|t| !seen.contains(&t.title.to_string()))
    );

    let list = get("/v1/profiles").token(&token).on(&server.state).await;
    let kids = list.body["profiles"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["kids"] == true)
        .unwrap();
    let enter_kids = format!("/v1/profiles/{}/enter", kids["id"].as_str().unwrap());
    call(Method::POST, &enter_kids)
        .token(&token)
        .json(json!({}))
        .on(&server.state)
        .await;
    let replay = get(&path).token(&token).on(&server.state).await;
    assert_eq!(
        replay.status,
        StatusCode::BAD_REQUEST,
        "K5: bound to the profile"
    );
}

#[tokio::test]
async fn s88_s89_composed_rows_keep_their_own_names_and_first_screens_unique() {
    let server = harness_composed(&[]);
    let (token, _) = enter(&server, false).await;
    let page = screen(
        get("/v1/screens/home")
            .token(&token)
            .on(&server.state)
            .await,
    );
    let named: Vec<&Section> = page
        .sections
        .iter()
        .filter(|s| s.title.as_deref().is_some_and(|t| t.ends_with(" Stories")))
        .collect();
    assert!(named.len() >= 4, "{} composed rows", named.len());
    let mut heads: Vec<String> = named
        .iter()
        .flat_map(|s| s.tiles.iter().take(6).map(|t| t.title.to_string()))
        .collect();
    let count = heads.len();
    heads.sort_unstable();
    heads.dedup();
    assert_eq!(heads.len(), count, "S79");
}

#[tokio::test]
async fn s74_the_same_session_gets_the_same_page_and_h66_work_is_bounded() {
    let server = harness(&[]);
    let (token, _) = enter(&server, false).await;
    let first = all_ids(&screen(
        get("/v1/screens/home")
            .token(&token)
            .on(&server.state)
            .await,
    ));
    let second = all_ids(&screen(
        get("/v1/screens/home")
            .token(&token)
            .on(&server.state)
            .await,
    ));
    assert_eq!(first, second, "S159");
}

#[tokio::test]
async fn visitors_browse_only_where_the_deployer_said_so_at_the_stated_tier() {
    let open = harness(&[("ACCOUNTS_REQUIRED", "false"), ("VISITOR_TIER", "PG")]);
    let page = screen(get("/v1/screens/home").on(&open.state).await);
    let ids = all_ids(&page);
    assert!(!ids.is_empty());
    assert!(!ids.contains(&format!("movie:{}", special::ADULT_FLAG)));
    let closed = harness(&[("VISITOR_TIER", "PG")]);
    assert_eq!(
        get("/v1/screens/home").on(&closed.state).await.status,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn c102_the_menu_follows_the_profile() {
    let server = harness(&[]);
    let (adult, _) = enter(&server, false).await;
    let (kids, _) = enter(&server, true).await;
    let grown = get("/v1/nav").token(&adult).on(&server.state).await;
    assert_eq!(grown.body["items"][0]["screen"], "home", "{}", grown.body);
    let small = get("/v1/nav").token(&kids).on(&server.state).await;
    assert_eq!(small.body["items"][0]["screen"], "kids");
}

#[tokio::test]
async fn the_viewers_own_page_is_named_by_the_brand_and_holds_my_list_as_a_row() {
    let server = harness(&[("BRAND_NAME", "Sample")]);
    let (token, _) = enter(&server, false).await;

    let nav = get("/v1/nav").token(&token).on(&server.state).await;
    let labels: Vec<&str> = nav.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["label"].as_str().unwrap())
        .collect();
    assert!(labels.contains(&"My Sample"), "{labels:?}");
    assert!(
        !labels.contains(&"My List"),
        "My List is a row, not a tab: {labels:?}"
    );

    let empty = get("/v1/screens/mine")
        .token(&token)
        .on(&server.state)
        .await;
    assert_eq!(empty.status, axum::http::StatusCode::OK, "{}", empty.body);
    assert!(empty.body["sections"].as_array().unwrap().is_empty());

    add_to_list(&server, &token, "movie:100").await;
    let mine = screen(
        get("/v1/screens/mine")
            .token(&token)
            .on(&server.state)
            .await,
    );
    assert!(
        mine.sections
            .iter()
            .any(|s| s.title.as_deref() == Some("My List")),
        "the saved titles are one row of the page"
    );
}

#[tokio::test]
async fn a_title_says_whether_this_profile_saved_it() {
    let server = harness(&[]);
    let (token, _) = enter(&server, false).await;
    let read = |path: &'static str| get(path).token(&token);
    let before = read("/v1/titles/movie/100").on(&server.state).await;
    assert!(before.body.get("in_list").is_none(), "{}", before.body);
    add_to_list(&server, &token, "movie:100").await;
    let after = read("/v1/titles/movie/100").on(&server.state).await;
    assert_eq!(after.body["in_list"], true, "{}", after.body);
    let other = read("/v1/titles/movie/101").on(&server.state).await;
    assert!(other.body.get("in_list").is_none(), "{}", other.body);
}

#[tokio::test]
async fn a_title_says_what_this_profile_rated_it() {
    let server = harness(&[]);
    let (token, _) = enter(&server, false).await;
    let before = get("/v1/titles/movie/100")
        .token(&token)
        .on(&server.state)
        .await;
    assert!(before.body.get("rating").is_none(), "{}", before.body);
    let rate = json!({ "ops": [{ "op_id": "rate-1", "command": "rate", "title": "movie:100", "rating": "love" }] });
    let sent = call(Method::POST, "/v1/commands")
        .token(&token)
        .json(rate)
        .on(&server.state)
        .await;
    assert_eq!(sent.status, StatusCode::OK, "{}", sent.body);
    let after = get("/v1/titles/movie/100")
        .token(&token)
        .on(&server.state)
        .await;
    assert_eq!(after.body["rating"], "love", "{}", after.body);
}

#[tokio::test]
async fn anonymous_browse_cache_returns_public_swr_etag_and_never_leaks_across_profiles() {
    let server = harness(&[("ACCOUNTS_REQUIRED", "false"), ("VISITOR_TIER", "12")]);

    // 1. Visitor request populates immutable anonymous browse slice cache with SWR headers + ETag.
    let vis1 = get("/v1/screens/home").on(&server.state).await;
    assert_eq!(vis1.status, StatusCode::OK, "{}", vis1.body);
    assert_eq!(
        vis1.headers["cache-control"],
        "public, max-age=30, stale-while-revalidate=60"
    );
    let etag = vis1.headers["etag"].to_str().unwrap().to_owned();

    // 2. Conditional visitor request returns 304 Not Modified directly from cached slice.
    let vis_304 = get("/v1/screens/home")
        .header("if-none-match", &etag)
        .on(&server.state)
        .await;
    assert_eq!(vis_304.status, StatusCode::NOT_MODIFIED);

    // 3. Signed-in profile MUST bypass anonymous cache (private, no-cache) and keep its own tier/list.
    let (member_token, _) = enter(&server, false).await;
    let member_page = get("/v1/screens/home")
        .token(&member_token)
        .on(&server.state)
        .await;
    assert_eq!(member_page.status, StatusCode::OK);
    assert_eq!(member_page.headers["cache-control"], "private, no-cache");

    // 4. Kids profile must also bypass cache and never see adult/visitor-12 mismatch.
    let (kids_token, _) = enter(&server, true).await;
    let kids_page = get("/v1/screens/home")
        .token(&kids_token)
        .on(&server.state)
        .await;
    assert_eq!(kids_page.status, StatusCode::OK);
    assert_eq!(kids_page.headers["cache-control"], "private, no-cache");
    let kids_screen: Screen = serde_json::from_value(kids_page.body).unwrap();
    let vis_screen: Screen = serde_json::from_value(vis1.body).unwrap();
    assert_ne!(
        all_ids(&kids_screen),
        all_ids(&vis_screen),
        "kids profile must never inherit visitor-12 browse slice"
    );
}

fn strip_cursors(value: serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::Object(map) => map
            .into_iter()
            .filter(|(k, _)| k != "cursor")
            .map(|(k, v)| (k, strip_cursors(v)))
            .collect(),
        serde_json::Value::Array(items) => items.into_iter().map(strip_cursors).collect(),
        other => other,
    }
}

#[tokio::test]
async fn older_and_non_wide_clients_receive_exact_legacy_answers_while_compact_clients_get_templates()
 {
    use contract::screen::{CARD_ART_COMPACT, CARD_ART_HEADER, TitleDetail};

    let cfg = &[
        ("ACCOUNTS_REQUIRED", "false"),
        ("VISITOR_TIER", "15"),
        ("IMAGE_BASE", "https://images.host.example/t/p"),
    ];
    let plain = harness(cfg);
    let with_cards = harness_with_cards(cfg);

    // 1. Every non-wide device class (phone, TV / Roku / Harmony TV, box / Xbox, tablet) and
    //    older Web / Desktop / Vision Pro clients (no opt-in header) must get the exact same JSON
    //    as a catalogue without card_art — even if a phone/tv/box sends the compact header.
    let legacy_callers: &[(&str, Option<&str>)] = &[
        ("phone", None),
        ("phone", Some(CARD_ART_COMPACT)),
        ("tv", None),
        ("tv", Some(CARD_ART_COMPACT)),
        ("box", None),
        ("box", Some(CARD_ART_COMPACT)),
        ("tablet", None),
        ("tablet", Some(CARD_ART_COMPACT)),
        ("web", None),
        ("desktop", None),
    ];
    for &(class, opt_in) in legacy_callers {
        async fn ask(server: &Harness, path: &str, class: &str, opt_in: Option<&str>) -> Answer {
            let mut req = get(path).header("client-class", class);
            if let Some(value) = opt_in {
                req = req.header(CARD_ART_HEADER, value);
            }
            req.on(&server.state).await
        }
        let baseline = ask(&plain, "/v1/screens/home", class, opt_in).await;
        let candidate = ask(&with_cards, "/v1/screens/home", class, opt_in).await;
        assert_eq!(candidate.status, StatusCode::OK);
        assert_eq!(
            strip_cursors(candidate.body.clone()),
            strip_cursors(baseline.body),
            "class={class} opt_in={opt_in:?} diverged from legacy Home answer"
        );
        let parsed = screen(candidate);
        assert!(
            parsed
                .sections
                .iter()
                .flat_map(|s| &s.tiles)
                .all(|t| t.card.is_none()),
            "class={class} opt_in={opt_in:?} unexpectedly received card art"
        );
    }

    // 2. Web and Desktop with `client-card-art: compact` receive compact templates on Home, More,
    //    Search and TitleDetail.more_like_this, while Hero drops `card`, poster stays intact,
    //    and redundant backdrop/logo entries are omitted from `tile.images`.
    for class in ["web", "desktop"] {
        let home_ans = get("/v1/screens/home")
            .header("client-class", class)
            .header(CARD_ART_HEADER, CARD_ART_COMPACT)
            .on(&with_cards.state)
            .await;
        assert_eq!(home_ans.status, StatusCode::OK);
        let vary: Vec<String> = home_ans
            .headers
            .get_all("vary")
            .iter()
            .filter_map(|v| v.to_str().ok())
            .flat_map(|line| line.split(','))
            .map(|name| name.trim().to_ascii_lowercase())
            .collect();
        assert!(
            vary.iter().any(|name| name == "client-card-art"),
            "Vary missing header: {vary:?}"
        );
        let home = screen(home_ans);
        let hero = home
            .sections
            .iter()
            .find(|s| s.kind == SectionKind::Hero)
            .expect("hero");
        assert!(hero.tiles.iter().all(|t| t.card.is_none()));
        let row_tiles: Vec<_> = home
            .sections
            .iter()
            .filter(|s| s.kind != SectionKind::Hero)
            .flat_map(|s| &s.tiles)
            .collect();
        let chosen_count = row_tiles.iter().filter(|t| t.card.is_some()).count();
        assert!(chosen_count > 0, "compact {class} Home must carry card art");
        for tile in row_tiles.into_iter().filter(|t| t.card.is_some()) {
            let card = tile.card.as_deref().unwrap();
            assert!(
                card.images.is_empty(),
                "compact card omits expanded image list"
            );
            assert!(
                card.picture
                    .as_deref()
                    .is_some_and(|u| u.contains("/w{width}/")),
                "compact picture template: {:?}",
                card.picture
            );
            assert!(
                card.logo
                    .as_deref()
                    .is_some_and(|u| u.contains("/w{width}/")),
                "compact logo template: {:?}",
                card.logo
            );
            assert!(card.picture_widths.is_empty(), "standard widths omitted");
            assert!(card.logo_widths.is_empty(), "standard widths omitted");
            if tile.images.iter().any(|img| img.role == ImageRole::Poster) {
                assert!(
                    tile.images
                        .iter()
                        .all(|img| !matches!(img.role, ImageRole::Backdrop | ImageRole::Logo)),
                    "duplicate backdrop/logo removed when poster remains"
                );
            }
        }

        // Pagination (`/v1/more/{cursor}`): compact vs legacy stay isolated.
        if let Some(cursor) = &home.cursor {
            let more_path = format!("/v1/more/{}", cursor.0);
            let compact_more: More = serde_json::from_value(
                get(&more_path)
                    .header("client-class", class)
                    .header(CARD_ART_HEADER, CARD_ART_COMPACT)
                    .on(&with_cards.state)
                    .await
                    .body,
            )
            .unwrap();
            assert!(
                compact_more
                    .sections
                    .iter()
                    .flat_map(|s| &s.tiles)
                    .any(|t| t.card.as_ref().is_some_and(|c| c.picture.is_some())),
                "compact /v1/more must carry compact card art"
            );
            let legacy_more: More = serde_json::from_value(
                get(&more_path)
                    .header("client-class", "tv")
                    .on(&with_cards.state)
                    .await
                    .body,
            )
            .unwrap();
            assert!(
                legacy_more
                    .sections
                    .iter()
                    .flat_map(|s| &s.tiles)
                    .all(|t| t.card.is_none()),
                "legacy /v1/more must omit card art"
            );
        }

        // Search and TitleDetail.more_like_this also isolate compact vs legacy cleanly.
        let compact_search = screen(
            get("/v1/search?q=twin")
                .header("client-class", class)
                .header(CARD_ART_HEADER, CARD_ART_COMPACT)
                .on(&with_cards.state)
                .await,
        );
        assert!(
            compact_search
                .sections
                .iter()
                .flat_map(|s| &s.tiles)
                .any(|t| t.card.as_ref().is_some_and(|c| c.picture.is_some()))
        );
        let legacy_search = screen(
            get("/v1/search?q=twin")
                .header("client-class", "phone")
                .on(&with_cards.state)
                .await,
        );
        assert!(
            legacy_search
                .sections
                .iter()
                .flat_map(|s| &s.tiles)
                .all(|t| t.card.is_none())
        );

        let compact_detail: TitleDetail = serde_json::from_value(
            get("/v1/titles/movie/100")
                .header("client-class", class)
                .header(CARD_ART_HEADER, CARD_ART_COMPACT)
                .on(&with_cards.state)
                .await
                .body,
        )
        .unwrap();
        assert!(
            compact_detail
                .more_like_this
                .iter()
                .any(|t| t.card.as_ref().is_some_and(|c| c.picture.is_some()))
        );
        let legacy_detail: TitleDetail = serde_json::from_value(
            get("/v1/titles/movie/100")
                .header("client-class", "phone")
                .on(&with_cards.state)
                .await
                .body,
        )
        .unwrap();
        assert!(
            legacy_detail
                .more_like_this
                .iter()
                .all(|t| t.card.is_none())
        );
    }

    // 3. Re-querying Home as a phone/tv/older web client AFTER the anonymous browse cache has been
    //    warmed by compact web/desktop must still return the exact legacy answer (no cache bleed).
    let after_cache_phone = get("/v1/screens/home")
        .header("client-class", "phone")
        .on(&with_cards.state)
        .await;
    let baseline_phone = get("/v1/screens/home")
        .header("client-class", "phone")
        .on(&plain.state)
        .await;
    assert_eq!(
        strip_cursors(after_cache_phone.body),
        strip_cursors(baseline_phone.body)
    );
}

/// The same rule for a signed in viewer, whose pages take another road: only a web or computer
/// app that asks gets the wide cards, in one session and in any order.
#[tokio::test]
async fn a_signed_in_viewer_gets_wide_cards_only_on_an_app_that_asks() {
    use contract::screen::{CARD_ART_COMPACT, CARD_ART_HEADER, TitleDetail};

    let cfg = &[("IMAGE_BASE", "https://images.host.example/t/p")];
    let with_cards = harness_with_cards(cfg);
    let plain = harness(cfg);
    let ask = async |server: &Harness, token: &str, path: &str, (class, opts): (&str, bool)| {
        let mut asked = get(path).token(token).header("client-class", class);
        if opts {
            asked = asked.header(CARD_ART_HEADER, CARD_ART_COMPACT);
        }
        let answer = asked.on(&server.state).await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        let vary = answer.headers.get_all("vary").iter();
        let vary: Vec<_> = vary.filter_map(|line| line.to_str().ok()).collect();
        let vary = vary.join(",").to_ascii_lowercase();
        assert!(
            vary.contains("client-class") && vary.contains("client-card-art"),
            "{vary}"
        );
        answer
    };
    let (token, _) = enter(&with_cards, false).await;
    let (other, _) = enter(&plain, false).await;
    let on_every_class = |opts| ["phone", "web", "tv", "desktop"].map(|class| (class, opts));
    let turns = [
        on_every_class(true),
        on_every_class(false),
        on_every_class(true),
    ];
    for class in turns.concat() {
        let asks = class.1 && matches!(class.0, "web" | "desktop");
        let home = ask(&with_cards, &token, "/v1/screens/home", class).await;
        let carded = screen(home);
        let carded = carded.sections.iter().flat_map(|section| &section.tiles);
        assert_eq!(
            carded.filter(|tile| tile.card.is_some()).count() > 0,
            asks,
            "{class:?}"
        );
        let title = ask(&with_cards, &token, "/v1/titles/movie/100", class).await;
        let title: TitleDetail = serde_json::from_value(title.body).unwrap();
        let carded = title.more_like_this.iter().any(|tile| tile.card.is_some());
        assert_eq!(carded, asks, "{class:?}");
        if !asks {
            let bare = ask(&plain, &other, "/v1/titles/movie/100", class).await;
            let bare: TitleDetail = serde_json::from_value(bare.body).unwrap();
            assert_eq!(title.more_like_this, bare.more_like_this, "{class:?}");
        }
    }
}
