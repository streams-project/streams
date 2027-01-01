//! Title routes through the real router, on the sample set read through its manifest.
#![allow(clippy::disallowed_types)] // a test reads answers as a client does

mod common;

use axum::http::{Method, StatusCode};
use common::{call, get, harness, harness_no_data, member};
use contract::screen::TitleDetail;
use serde_json::json;
use server_catalog::sample::special;

/// A token whose session has entered the named kind of profile.
async fn watching(server: &common::Harness, kids: bool) -> String {
    let (_, token) = member(&server.door).await;
    let profiles = get("/v1/profiles").token(&token).on(&server.state).await;
    let list = profiles.body["profiles"].as_array().unwrap();
    let chosen = list.iter().find(|p| p["kids"] == kids).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let path = format!("/v1/profiles/{chosen}/enter");
    let entered = call(Method::POST, &path)
        .token(&token)
        .json(json!({}))
        .on(&server.state)
        .await;
    assert_eq!(entered.status, StatusCode::OK);
    assert_eq!(entered.body["home"], if kids { "kids" } else { "home" });
    token
}

#[tokio::test]
async fn h30_tmk1_a_session_with_no_profile_reads_no_title() {
    let server = harness(&[]);
    let (_, token) = member(&server.door).await;
    let answer = get("/v1/titles/movie/100")
        .token(&token)
        .on(&server.state)
        .await;
    assert_eq!(answer.status, StatusCode::FORBIDDEN);
    assert_eq!(answer.code(), "profile_required");
    let none = get("/v1/titles/movie/100").on(&server.state).await;
    assert_eq!(none.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn s108_h131_a_title_reads_as_the_contract_type_with_facts_from_the_catalogue() {
    let server = harness(&[("IMAGE_BASE", "https://images.host.example/t/")]);
    let token = watching(&server, false).await;
    let answer = get("/v1/titles/movie/100")
        .token(&token)
        .on(&server.state)
        .await;
    assert_eq!(answer.status, StatusCode::OK);
    let page: TitleDetail = serde_json::from_value(answer.body).expect("TitleDetail");
    assert_eq!(page.title.to_string(), "movie:100");
    assert_eq!(page.images.len(), 2);
    assert!(
        page.images[0]
            .url
            .starts_with("https://images.host.example/t/")
    );
    assert!(!page.more_like_this.is_empty(), "S104");
    assert!(
        page.more_like_this
            .iter()
            .all(|tile| tile.title != page.title)
    );
}

#[tokio::test]
async fn s108_a_title_names_its_cast_and_who_made_it() {
    let server = harness(&[]);
    let token = watching(&server, false).await;
    let answer = get("/v1/titles/movie/100")
        .token(&token)
        .on(&server.state)
        .await;
    let page: TitleDetail = serde_json::from_value(answer.body).expect("TitleDetail");
    assert_eq!(page.cast, ["Player 0", "Player 5", "Player 10, Jr."]);
    assert_eq!(page.made_by, ["Director 2"]);
}

#[tokio::test]
async fn h57_a_film_and_a_series_with_one_id_are_two_titles() {
    let server = harness(&[]);
    let token = watching(&server, false).await;
    let id = special::SHARED_ID;
    let film = get(&format!("/v1/titles/movie/{id}"))
        .token(&token)
        .on(&server.state)
        .await;
    let series = get(&format!("/v1/titles/tv/{id}"))
        .token(&token)
        .on(&server.state)
        .await;
    assert_eq!(film.body["name"], "Twin Film");
    assert_eq!(series.body["name"], "Twin Series");
}

#[tokio::test]
async fn h35_tmk10_a_kids_session_is_refused_a_title_its_tier_cannot_see() {
    let server = harness(&[]);
    let token = watching(&server, true).await;
    let path = format!("/v1/titles/movie/{}", special::ADULT_FLAG);
    let refused = get(&path).token(&token).on(&server.state).await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    assert_eq!(refused.code(), "refused");
    assert!(
        refused.body.get("name").is_none(),
        "H34: a refusal carries no title fact"
    );
    let adult = watching(&server, false).await;
    assert_eq!(
        get(&path).token(&adult).on(&server.state).await.status,
        StatusCode::OK
    );
}

#[tokio::test]
async fn h60_changing_profile_changes_the_answer_on_the_same_token() {
    let server = harness(&[]);
    let token = watching(&server, false).await;
    let path = format!("/v1/titles/movie/{}", special::ADULT_FLAG);
    assert_eq!(
        get(&path).token(&token).on(&server.state).await.status,
        StatusCode::OK
    );
    let profiles = get("/v1/profiles").token(&token).on(&server.state).await;
    let kids = profiles.body["profiles"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["kids"] == true)
        .unwrap();
    let enter = format!("/v1/profiles/{}/enter", kids["id"].as_str().unwrap());
    call(Method::POST, &enter)
        .token(&token)
        .json(json!({}))
        .on(&server.state)
        .await;
    assert_eq!(
        get(&path).token(&token).on(&server.state).await.status,
        StatusCode::FORBIDDEN
    );
}

#[tokio::test]
async fn h28_a_client_header_cannot_name_a_profile() {
    let server = harness(&[]);
    let token = watching(&server, true).await;
    let path = format!("/v1/titles/movie/{}", special::ADULT_FLAG);
    let answer = get(&path)
        .token(&token)
        .header("x-profile-id", "00000000-0000-0000-0000-000000000000")
        .header("x-maturity", "adult")
        .on(&server.state)
        .await;
    assert_eq!(answer.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn h57_a_bare_id_or_an_unknown_kind_has_no_route() {
    let server = harness(&[]);
    let token = watching(&server, false).await;
    for path in [
        "/v1/titles/100",
        "/v1/titles/film/100",
        "/v1/titles/movie/0",
        "/v1/titles/movie/abc",
    ] {
        let answer = get(path).token(&token).on(&server.state).await;
        assert_eq!(answer.status, StatusCode::NOT_FOUND, "{path}");
    }
}

#[tokio::test]
async fn a_title_outside_the_catalogue_answers_no_longer_available() {
    let server = harness(&[]);
    let token = watching(&server, false).await;
    let answer = get("/v1/titles/movie/999999")
        .token(&token)
        .on(&server.state)
        .await;
    assert_eq!(answer.status, StatusCode::NOT_FOUND);
    assert_eq!(answer.code(), "no_longer_available");
}

#[tokio::test]
async fn tmt18_a_title_is_private_and_revalidated() {
    let server = harness(&[]);
    let token = watching(&server, false).await;
    let first = get("/v1/titles/movie/100")
        .token(&token)
        .on(&server.state)
        .await;
    assert_eq!(first.headers["cache-control"], "private, no-cache");
    let tag = first.headers["etag"].to_str().unwrap().to_owned();
    let again = get("/v1/titles/movie/100")
        .token(&token)
        .header("if-none-match", &tag)
        .on(&server.state)
        .await;
    assert_eq!(again.status, StatusCode::NOT_MODIFIED);
}

#[tokio::test]
async fn tmk1_the_public_title_is_off_without_a_stated_tier_and_filtered_with_one() {
    let closed = harness(&[]);
    let off = get("/v1/public/titles/movie/100").on(&closed.state).await;
    assert_eq!(off.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(off.code(), "unsupported");

    let open = harness(&[("VISITOR_TIER", "PG")]);
    let family = get("/v1/public/titles/movie/106").on(&open.state).await;
    assert_eq!(
        family.status,
        StatusCode::OK,
        "a U title under a PG tier: {}",
        family.body
    );
    let adult = format!("/v1/public/titles/movie/{}", special::ADULT_FLAG);
    assert_eq!(
        get(&adult).on(&open.state).await.status,
        StatusCode::FORBIDDEN
    );
    assert!(
        family.headers["cache-control"]
            .to_str()
            .unwrap()
            .starts_with("public")
    );
}

#[tokio::test]
async fn the_public_trending_list_is_off_without_a_tier_and_keeps_to_it_with_one() {
    let closed = harness(&[]);
    let off = get("/v1/public/trending").on(&closed.state).await;
    assert_eq!(off.status, StatusCode::SERVICE_UNAVAILABLE);

    let open = harness(&[("VISITOR_TIER", "PG")]);
    let answer = get("/v1/public/trending").on(&open.state).await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    let list: contract::screen::PublicTitles =
        serde_json::from_value(answer.body.clone()).expect("PublicTitles");
    assert!(
        !list.titles.is_empty(),
        "the sample set has titles: {}",
        answer.body
    );
    assert!(list.titles.len() <= 10);
    let adult = format!("movie:{}", special::ADULT_FLAG);
    assert!(
        list.titles
            .iter()
            .all(|title| title.title.to_string() != adult)
    );
    assert!(
        answer.headers["cache-control"]
            .to_str()
            .unwrap()
            .starts_with("public")
    );
}

#[tokio::test]
async fn anonymous_title_cache_returns_public_swr_etag_304_and_bypasses_authenticated() {
    let server = harness(&[("ACCOUNTS_REQUIRED", "false"), ("VISITOR_TIER", "12")]);

    // 1. Visitor title request populates anonymous pre-encoded PublicSwr cache + ETag.
    let vis1 = get("/v1/titles/movie/106").on(&server.state).await;
    assert_eq!(vis1.status, StatusCode::OK, "{}", vis1.body);
    assert_eq!(
        vis1.headers["cache-control"],
        "public, max-age=30, stale-while-revalidate=60"
    );
    let etag = vis1.headers["etag"].to_str().unwrap().to_owned();

    // 2. Conditional visitor request returns 304 Not Modified.
    let vis_304 = get("/v1/titles/movie/106")
        .header("if-none-match", &etag)
        .on(&server.state)
        .await;
    assert_eq!(vis_304.status, StatusCode::NOT_MODIFIED);

    // 3. Public visitor route also serves pre-encoded PublicSwr + ETag + 304.
    let pub1 = get("/v1/public/titles/movie/106").on(&server.state).await;
    assert_eq!(pub1.status, StatusCode::OK, "{}", pub1.body);
    assert_eq!(
        pub1.headers["cache-control"],
        "public, max-age=3600, stale-while-revalidate=60"
    );
    let pub_etag = pub1.headers["etag"].to_str().unwrap().to_owned();
    let pub_304 = get("/v1/public/titles/movie/106")
        .header("if-none-match", &pub_etag)
        .on(&server.state)
        .await;
    assert_eq!(pub_304.status, StatusCode::NOT_MODIFIED);

    // 4. Signed-in profile MUST bypass cache (private, no-cache) and keep personal state isolated.
    let token = watching(&server, false).await;
    let rate = json!({ "ops": [{ "op_id": "title-cache-rate", "command": "rate", "title": "movie:106", "rating": "love" }] });
    let sent = call(Method::POST, "/v1/commands")
        .token(&token)
        .json(rate)
        .on(&server.state)
        .await;
    assert_eq!(sent.status, StatusCode::OK);

    let member = get("/v1/titles/movie/106")
        .token(&token)
        .on(&server.state)
        .await;
    assert_eq!(member.status, StatusCode::OK);
    assert_eq!(member.headers["cache-control"], "private, no-cache");
    assert_eq!(member.body["rating"], "love");

    // Re-checking visitor response confirms zero leakage of member's personal rating.
    let vis2 = get("/v1/titles/movie/106").on(&server.state).await;
    assert_eq!(vis2.status, StatusCode::OK);
    assert!(vis2.body.get("rating").is_none(), "{}", vis2.body);

    // 5. Kids profile strictly bypasses cache and is refused adult-only titles.
    let kids_token = watching(&server, true).await;
    let adult_path = format!("/v1/titles/movie/{}", special::ADULT_FLAG);
    let kids_106 = get("/v1/titles/movie/106")
        .token(&kids_token)
        .on(&server.state)
        .await;
    assert_eq!(kids_106.headers["cache-control"], "private, no-cache");
    assert_eq!(
        get(&adult_path)
            .token(&kids_token)
            .on(&server.state)
            .await
            .status,
        StatusCode::FORBIDDEN
    );
}

#[tokio::test]
async fn s213_with_no_data_set_titles_say_they_are_off() {
    let server = harness_no_data(&[]);
    let token = watching(&server, false).await;
    let answer = get("/v1/titles/movie/100")
        .token(&token)
        .on(&server.state)
        .await;
    assert_eq!(answer.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(answer.code(), "unsupported");
    // The label names what is off, for the client's own words. The sentence is drawn as it is by a
    // client with none, so it never tells a viewer about a server.
    assert_eq!(answer.body["notice"]["label"], "notice.off.titles");
    let text = answer.body["notice"]["text"].as_str().unwrap();
    assert!(!text.is_empty() && !text.contains("server"), "{text}");
}

#[tokio::test]
async fn a_series_names_its_seasons_and_a_season_lists_its_episodes() {
    let server = harness(&[]);
    let token = watching(&server, false).await;
    let id = special::SHARED_ID;
    let series = get(&format!("/v1/titles/tv/{id}"))
        .token(&token)
        .on(&server.state)
        .await;
    let seasons = series.body["seasons"].as_array().unwrap();
    assert_eq!(
        seasons.len(),
        1,
        "specials are not on the menu: {seasons:?}"
    );
    assert_eq!(seasons[0]["number"], 1);
    assert_eq!(seasons[0]["episode_count"], 2);

    let season = get(&format!("/v1/titles/tv/{id}/seasons/1"))
        .token(&token)
        .on(&server.state)
        .await;
    assert_eq!(season.status, StatusCode::OK, "{}", season.body);
    let episodes = season.body["episodes"].as_array().unwrap();
    assert_eq!(episodes.len(), 2);
    assert_eq!(episodes[0]["name"], "First Episode");
    assert_eq!(episodes[1]["runtime_min"], 44);

    let film = get(&format!("/v1/titles/movie/{id}/seasons/1"))
        .token(&token)
        .on(&server.state)
        .await;
    assert_eq!(film.status, StatusCode::NOT_FOUND, "a film has no seasons");
}

/// Saves how far this profile got in an episode.
async fn watched(server: &common::Harness, token: &str, op: &str, episode: u32, position_s: u32) {
    let title = format!("tv:{}", special::SHARED_ID);
    let ops = json!({ "ops": [{
        "op_id": op,
        "command": "position",
        "title": title,
        "episode": { "season": 1, "episode": episode },
        "position_s": position_s,
        "duration_s": 3_000,
    }] });
    let sent = call(Method::POST, "/v1/commands")
        .token(token)
        .json(ops)
        .on(&server.state)
        .await;
    assert_eq!(sent.status, StatusCode::OK, "{}", sent.body);
}

#[tokio::test]
async fn a_title_says_where_this_profile_picks_up() {
    let server = harness(&[]);
    let token = watching(&server, false).await;
    let path = format!("/v1/titles/tv/{}", special::SHARED_ID);
    let read = || get(&path).token(&token);
    let fresh = read().on(&server.state).await;
    assert!(fresh.body.get("resume").is_none(), "{}", fresh.body);

    watched(&server, &token, "a", 1, 600).await;
    let halfway = read().on(&server.state).await;
    assert_eq!(
        halfway.body["resume"],
        json!({ "episode": { "season": 1, "episode": 1 }, "position_s": 600 })
    );

    watched(&server, &token, "b", 1, 2_990).await;
    let next = read().on(&server.state).await;
    assert_eq!(
        next.body["resume"],
        json!({ "episode": { "season": 1, "episode": 2 }, "position_s": 0 }),
        "a finished episode leads to the next one"
    );

    watched(&server, &token, "c", 2, 2_990).await;
    let done = read().on(&server.state).await;
    assert!(
        done.body.get("resume").is_none(),
        "nothing follows the last episode: {}",
        done.body
    );
}

/// The public route and the visitor's title route answer different pages for one title: only the
/// visitor's carries seasons. Whichever is asked first must not decide what the other says.
#[tokio::test]
async fn the_public_and_visitor_title_pages_never_answer_for_each_other() {
    // A series with no coming date: a coming one skips the visitor cache and would prove nothing.
    let id = 114;
    for first_public in [true, false] {
        // The image host keeps each case in its own cache entries.
        let base = format!("https://{first_public}.images.example/t/");
        let server = harness(&[
            ("ACCOUNTS_REQUIRED", "false"),
            ("VISITOR_TIER", "15"),
            ("IMAGE_BASE", base.as_str()),
        ]);
        let public = format!("/v1/public/titles/tv/{id}");
        let visitor = format!("/v1/titles/tv/{id}");
        let order = if first_public {
            [&public, &visitor]
        } else {
            [&visitor, &public]
        };
        for path in order {
            let answer = get(path).on(&server.state).await;
            assert_eq!(answer.status, StatusCode::OK, "{path}: {}", answer.body);
            let page: TitleDetail = serde_json::from_value(answer.body).expect("TitleDetail");
            assert_eq!(
                page.seasons.is_empty(),
                *path == public,
                "{path}, public first: {first_public}"
            );
        }
    }
}

fn varies_on(answer: &common::Answer) -> Vec<String> {
    answer
        .headers
        .get_all("vary")
        .iter()
        .flat_map(|value| value.to_str().unwrap().split(','))
        .map(|name| name.trim().to_ascii_lowercase())
        .collect()
}

/// A browser or a front cache may hand a `public` answer to the next request for the same address.
/// It must be told which request headers the answer was made from, or a visitor's page reaches a
/// signed in Kids profile, and one country's certificate reaches another.
#[tokio::test]
async fn a_public_answer_names_the_request_headers_it_was_made_from() {
    let server = harness(&[("ACCOUNTS_REQUIRED", "false"), ("VISITOR_TIER", "15")]);
    for (path, needed) in [
        // A series with a coming date takes the uncached branch, one without takes the cached one.
        (
            "/v1/titles/tv/102",
            &["authorization", "accept-language"][..],
        ),
        (
            "/v1/titles/tv/114",
            &["authorization", "accept-language"][..],
        ),
        ("/v1/screens/home", &["authorization", "client-class"][..]),
        ("/v1/public/titles/tv/114", &["accept-language"][..]),
        ("/v1/public/trending", &["accept-language"][..]),
    ] {
        // Twice, so the answer built and the answer held both say it.
        for _ in 0..2 {
            let answer = get(path).on(&server.state).await;
            assert_eq!(answer.status, StatusCode::OK, "{path}: {}", answer.body);
            let cache = answer.headers["cache-control"].to_str().unwrap();
            assert!(cache.starts_with("public"), "{path}: {cache}");
            let vary = varies_on(&answer);
            for name in needed {
                assert!(
                    vary.iter().any(|v| v == name),
                    "{path} lacks {name}: {vary:?}"
                );
            }
        }
    }
}

/// The title page and its seasons say the same thing of a title the catalogue lacks.
#[tokio::test]
async fn a_season_of_a_title_outside_the_catalogue_answers_no_longer_available() {
    let server = harness(&[]);
    let token = watching(&server, false).await;
    for path in ["/v1/titles/tv/999999", "/v1/titles/tv/999999/seasons/1"] {
        let answer = get(path).token(&token).on(&server.state).await;
        assert_eq!(
            answer.status,
            StatusCode::NOT_FOUND,
            "{path}: {}",
            answer.body
        );
        assert_eq!(answer.code(), "no_longer_available", "{path}");
    }
}

/// A page made while the catalogue file could not be read lacks its story, cast or seasons. It is
/// answered, and nobody keeps it: not this server, and not whatever stands before it.
#[tokio::test]
async fn a_visitors_page_made_without_the_catalogue_file_is_kept_by_nobody() {
    // A name of its own, because title pages are kept for every server of this process.
    let server = harness(&[
        ("ACCOUNTS_REQUIRED", "false"),
        ("VISITOR_TIER", "15"),
        ("BRAND_NAME", "Without a file"),
    ]);
    let file = server.dir.join("catalog.db");
    let away = server.dir.join("catalog.away");
    // One that comes out later takes a road of its own.
    let set = server.state.data.as_ref().unwrap().load();
    let today = server_catalog::fresh::ymd((common::START_MS / 86_400_000) as i64);
    let viewer = server_rules::Viewer::visitor(server_rules::Tier::Fifteen);
    let coming = set.fresh.items.iter().find(|item| {
        let key = server_catalog::item_key(&item.media_type, item.id);
        item.release_date > today && viewer.see(&*set, key).is_some()
    });
    let coming = coming.expect("a coming title");
    let coming = format!("/v1/titles/{}/{}", coming.media_type, coming.id);
    let paths = [
        "/v1/titles/movie/100",
        coming.as_str(),
        "/v1/public/titles/movie/100",
        "/v1/public/trending",
    ];
    std::fs::rename(&file, &away).unwrap();
    let faults = || server.state.data.as_ref().unwrap().load().faults();
    let mut lacking = Vec::new();
    for path in paths {
        let before = faults();
        let answer = get(path).on(&server.state).await;
        assert_eq!(answer.status, StatusCode::OK, "{path}: {}", answer.body);
        assert!(faults() > before, "{path} read nothing");
        assert_eq!(answer.headers["cache-control"], "no-store", "{path}");
        lacking.push(answer.body);
    }
    std::fs::rename(&away, &file).unwrap();
    for (path, lacking) in paths.into_iter().zip(lacking) {
        let answer = get(path).on(&server.state).await;
        assert_ne!(answer.body, lacking, "{path}");
        let kept = answer.headers["cache-control"].to_str().unwrap();
        assert!(kept.starts_with("public"), "{path}: {kept}");
    }
}
