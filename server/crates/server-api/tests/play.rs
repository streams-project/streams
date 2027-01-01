//! The play gate through the real router, with a scripted finder.
#![allow(clippy::disallowed_types)] // a test reads answers as a client does

mod common;

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::http::{Method, StatusCode};
use common::{Harness, call, get, harness_play, harness_play_with};
use contract::driver::KeySystem;
use contract::finder::{FindAnswer, FindOutcome, FindRequest, FoundSource};
use contract::play::{AttemptKind, PlayAnswer};
use contract::{EpisodeRef, TitleKey};
use serde_json::json;
use server_catalog::sample::special;
use server_domain::ProfileId;
use server_library::{EpisodeProgress, LibraryStore};
use server_play::{
    Finder, FinderError, FinderJob, FinderReply, FoundFile, MemoryFinder, MemorySubtitles, PlayLog,
    Subtitles,
};
use tokio::sync::Notify;

fn source(url: &str) -> FoundSource {
    FoundSource {
        url: url.to_owned(),
        kind: AttemptKind::Hls,
        group: String::from("a-provider"),
        headers: BTreeMap::new(),
        verified: true,
        container: None,
        height: None,
        audio: Vec::new(),
        key_system: None,
        ttl_s: None,
        cache_scope: None,
    }
}

fn found(urls: &[&str]) -> FindAnswer {
    FindAnswer {
        outcome: FindOutcome::Found,
        sources: urls.iter().map(|url| source(url)).collect(),
        job: None,
    }
}

async fn enter(server: &Harness, kids: bool) -> String {
    let (_, token) = common::member(&server.door).await;
    let list = get("/v1/profiles").token(&token).on(&server.state).await;
    let profiles = list.body["profiles"].as_array().unwrap();
    let id = profiles.iter().find(|p| p["kids"] == kids).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    call(Method::POST, &format!("/v1/profiles/{id}/enter"))
        .token(&token)
        .json(json!({}))
        .on(&server.state)
        .await;
    token
}

fn play(title: &str) -> common::Call {
    call(Method::POST, "/v1/play").json(json!({ "title": title }))
}

#[tokio::test]
async fn s112_a_play_answers_ranked_attempts_with_where_to_start() {
    let finder = Arc::new(MemoryFinder::answering(found(&[
        "https://host.example/1.m3u8",
    ])));
    let server = harness_play(finder.clone());
    let token = enter(&server, false).await;
    let batch = json!({ "ops": [{ "op_id": "a", "command": "position", "title": "movie:100", "position_s": 120, "duration_s": 6000 }] });
    call(Method::POST, "/v1/commands")
        .token(&token)
        .json(batch)
        .on(&server.state)
        .await;
    let answer = play("movie:100").token(&token).on(&server.state).await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    let answer: PlayAnswer = serde_json::from_value(answer.body).expect("PlayAnswer");
    assert_eq!(answer.attempts.len(), 1);
    assert_eq!(answer.start_at_ms, 120_000, "C31");
    assert!(answer.autoplay_next, "S46");
    assert_eq!(answer.episode, None, "a film has none");
    assert_eq!(finder.seen.lock().unwrap()[0].budget_ms, 8000);
    assert!(answer.age_card.is_some());
}

#[tokio::test]
async fn tmk2_h35_h46_h79_h90_a_refused_title_reaches_no_finder() {
    let finder = Arc::new(MemoryFinder::answering(found(&[
        "https://host.example/1.m3u8",
    ])));
    let server = harness_play(finder.clone());
    let token = enter(&server, true).await;
    let adult = format!("movie:{}", special::ADULT_FLAG);
    let answer = play(&adult).token(&token).on(&server.state).await;
    assert_eq!(answer.status, StatusCode::FORBIDDEN);
    assert_eq!(answer.code(), "refused");
    assert!(
        finder.seen.lock().unwrap().is_empty(),
        "no provider work for a refused title"
    );
}

#[tokio::test]
async fn h78_title_facts_come_from_the_catalogue_and_the_client_cannot_steer_a_search() {
    let finder = Arc::new(MemoryFinder::answering(found(&[
        "https://host.example/1.m3u8",
    ])));
    let server = harness_play(finder.clone());
    let token = enter(&server, false).await;
    let body = json!({ "title": "movie:9002", "name": "Something Else", "year": 1900 });
    let answer = call(Method::POST, "/v1/play")
        .token(&token)
        .json(body)
        .on(&server.state)
        .await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    let seen = finder.seen.lock().unwrap();
    assert_eq!(seen[0].name, "Twin Film");
    assert_eq!(seen[0].year, Some(2020));
}

#[tokio::test]
async fn h57_a_bare_id_does_not_parse_and_an_unknown_title_is_gone() {
    let finder = Arc::new(MemoryFinder::default());
    let server = harness_play(finder);
    let token = enter(&server, false).await;
    let bare = call(Method::POST, "/v1/play")
        .token(&token)
        .json(json!({ "title": 100 }))
        .on(&server.state)
        .await;
    assert_eq!(bare.status, StatusCode::BAD_REQUEST);
    let gone = play("movie:999999").token(&token).on(&server.state).await;
    assert_eq!(gone.code(), "no_longer_available");
}

#[tokio::test]
async fn c34_a_series_takes_an_episode_and_a_film_takes_none() {
    let finder = Arc::new(MemoryFinder::answering(found(&[
        "https://host.example/1.m3u8",
    ])));
    let server = harness_play(finder);
    let token = enter(&server, false).await;
    let series = format!("tv:{}", special::SHARED_ID);
    let film_episode = call(Method::POST, "/v1/play")
        .token(&token)
        .json(json!({ "title": "movie:100", "episode": { "season": 1, "episode": 1 } }))
        .on(&server.state)
        .await;
    assert_eq!(film_episode.status, StatusCode::BAD_REQUEST);
    let good = call(Method::POST, "/v1/play")
        .token(&token)
        .json(json!({ "title": series, "episode": { "season": 1, "episode": 2 } }))
        .on(&server.state)
        .await;
    assert_eq!(good.status, StatusCode::OK, "{}", good.body);
    assert_eq!(good.body["episode"], json!({ "season": 1, "episode": 2 }));
}

/// Saves how far this profile got in an episode of 3000 s.
async fn watched(server: &Harness, token: &str, title: &str, episode: u32, position_s: u32) {
    watched_in(server, token, title, (1, episode), position_s).await;
}

/// The same in any season.
async fn watched_in(
    server: &Harness,
    token: &str,
    title: &str,
    (season, episode): (u32, u32),
    position_s: u32,
) {
    server.clock.advance_ms(1_000);
    let sent = call(Method::POST, "/v1/commands")
        .token(token)
        .json(json!({ "ops": [{
            "op_id": format!("{title}-{season}-{episode}-{position_s}"),
            "command": "position",
            "title": title,
            "episode": { "season": season, "episode": episode },
            "position_s": position_s,
            "duration_s": 3_000,
        }] }))
        .on(&server.state)
        .await;
    assert_eq!(
        sent.body["answers"][0]["outcome"], "applied",
        "{}",
        sent.body
    );
}

/// A finder with an answer for each of this many plays.
fn finding(plays: usize) -> Arc<MemoryFinder> {
    let finder = Arc::new(MemoryFinder::default());
    for _ in 0..plays {
        finder.push(found(&["https://host.example/1.m3u8"]));
    }
    finder
}

/// Play on a series is one request: the server picks the episode the title page would.
#[tokio::test]
async fn a_series_with_no_episode_plays_where_this_profile_is_in_it() {
    let finder = finding(6);
    let server = harness_play(finder.clone());
    let token = enter(&server, false).await;
    let series = format!("tv:{}", special::SHARED_ID);
    // What was watched last, then the episode that plays and where it starts.
    let steps = [
        (None, 1, 0, "one never started plays its first episode"),
        (Some((1, 600)), 1, 600_000, "the one in progress goes on"),
        (Some((2, 900)), 2, 900_000, "the newest one in progress"),
        (
            Some((1, 2_880)),
            2,
            900_000,
            "the next one, at its own place",
        ),
        (
            Some((2, 2_880)),
            1,
            0,
            "after the last, the first from the top",
        ),
        (Some((2, 5)), 2, 5_000, "and a second viewing goes on too"),
    ];
    for (last, episode, start_at_ms, why) in steps {
        if let Some((episode, position_s)) = last {
            watched(&server, &token, &series, episode, position_s).await;
        }
        let answer = play(&series).token(&token).on(&server.state).await;
        assert_eq!(answer.status, StatusCode::OK, "{why}: {}", answer.body);
        let chosen = json!({ "season": 1, "episode": episode });
        assert_eq!(answer.body["episode"], chosen, "{why}");
        assert_eq!(answer.body["start_at_ms"], start_at_ms, "{why}");
        let next = (episode == 1).then(|| json!({ "season": 1, "episode": 2 }));
        assert_eq!(answer.body.get("next_episode").cloned(), next, "{why}");
        let asked = finder.seen.lock().unwrap().last().unwrap().episode.clone();
        assert_eq!(json!(asked), chosen, "the finder looks for it: {why}");
        // The title page says the same episode and the same place, and nothing of a series that
        // starts over.
        let goes_on = (start_at_ms > 0).then_some((1, episode, start_at_ms));
        assert_eq!(resumes(&server, &token, &series).await, goes_on, "{why}");
    }
}

/// The profile in use, as the library knows it.
async fn profile_of(server: &Harness, token: &str) -> ProfileId {
    let member = server.door.member(token).await.expect("a member");
    server.door.scope(&member).await.expect("a scope").profile()
}

/// A place in an episode of 3000 s that another server saved, which this one has not heard of.
async fn watched_elsewhere(
    server: &Harness,
    token: &str,
    title: &str,
    (season, episode): (u32, u32),
    position_s: u32,
) {
    server.clock.advance_ms(1_000);
    let mut tx = server
        .books
        .begin(profile_of(server, token).await)
        .await
        .expect("begin");
    let row = EpisodeProgress {
        title: TitleKey::parse(title).expect("a title"),
        episode: Some(EpisodeRef { season, episode }),
        position_s,
        duration_s: 3_000,
        completed: position_s >= 2_850,
        version: 1,
        changed_ms: server_domain::Clock::now_ms(&*server.clock),
        seq: tx.next_seq().await.expect("a number"),
        active_session_id: None,
        restart_epoch: 0,
    };
    tx.put_progress(&row).await.expect("put");
    tx.commit().await.expect("commit");
}

/// What plays of a series, and from where.
async fn plays(server: &Harness, token: &str, title: &str) -> (u64, u64, u64) {
    let answer = play(title).token(token).on(&server.state).await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    let number = |value: &serde_json::Value| value.as_u64().expect("a number");
    (
        number(&answer.body["episode"]["season"]),
        number(&answer.body["episode"]["episode"]),
        number(&answer.body["start_at_ms"]),
    )
}

/// Where the title page says a series goes on, as [`plays`] says it, or none when it starts over.
async fn resumes(server: &Harness, token: &str, title: &str) -> Option<(u64, u64, u64)> {
    let page = format!("/v1/titles/{}", title.replace(':', "/"));
    let page = get(&page).token(token).on(&server.state).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    let resume = page.body.get("resume")?;
    let number = |value: &serde_json::Value| value.as_u64().expect("a number");
    Some((
        number(&resume["episode"]["season"]),
        number(&resume["episode"]["episode"]),
        number(&resume["position_s"]) * 1000,
    ))
}

/// A finder that says when it was asked, and answers when it is told to.
#[derive(Default)]
struct SlowFinder {
    found: MemoryFinder,
    asked: Notify,
    answer: Notify,
}

#[async_trait::async_trait]
impl Finder for SlowFinder {
    async fn find(&self, request: &FindRequest) -> Result<FinderReply, FinderError> {
        self.asked.notify_one();
        self.answer.notified().await;
        self.found.find(request).await
    }
    async fn rest(&self, job: &FinderJob) -> Result<FinderReply, FinderError> {
        self.found.rest(job).await
    }
}

/// The episode and its place are one choice: what another device does while the sources are looked
/// for changes neither.
#[tokio::test]
async fn an_episode_finished_elsewhere_meanwhile_still_starts_at_its_place() {
    let finder = Arc::new(SlowFinder::default());
    finder.found.push(found(&["https://host.example/1.m3u8"]));
    let server = harness_play(finder.clone());
    let token = enter(&server, false).await;
    let series = format!("tv:{}", special::SHARED_ID);
    watched(&server, &token, &series, 1, 600).await;
    let other_device = async {
        finder.asked.notified().await;
        watched(&server, &token, &series, 1, 3_000).await;
        finder.answer.notify_one();
    };
    let (played, ()) = tokio::join!(plays(&server, &token, &series), other_device);
    assert_eq!(played, (1, 1, 600_000));
}

/// A place another server saved a moment ago counts, though what is kept here does not hold it.
#[tokio::test]
async fn a_place_saved_on_another_server_is_where_play_goes_on() {
    let server = harness_play(finding(2));
    let token = enter(&server, false).await;
    let series = format!("tv:{}", special::SHARED_ID);
    watched(&server, &token, &series, 1, 600).await;
    assert_eq!(plays(&server, &token, &series).await, (1, 1, 600_000));
    // The title page is read, so the history is kept.
    let page = format!("/v1/titles/tv/{}", special::SHARED_ID);
    get(&page).token(&token).on(&server.state).await;
    watched_elsewhere(&server, &token, &series, (1, 2), 700).await;
    assert_eq!(plays(&server, &token, &series).await, (1, 2, 700_000));
}

/// A series that starts over does so from the top, whatever is left of an older viewing.
#[tokio::test]
async fn a_series_that_starts_over_starts_at_its_very_beginning() {
    let server = harness_play(finding(2));
    let token = enter(&server, false).await;
    let series = format!("tv:{}", special::SHARED_ID);
    watched(&server, &token, &series, 1, 600).await;
    watched(&server, &token, &series, 2, 2_990).await;
    assert_eq!(
        plays(&server, &token, &series).await,
        (1, 1, 0),
        "after the last"
    );

    watched(&server, &token, &series, 1, 900).await;
    let hide = json!({ "ops": [{ "op_id": "hide", "command": "hide", "title": series }] });
    call(Method::POST, "/v1/commands")
        .token(&token)
        .json(hide)
        .on(&server.state)
        .await;
    assert_eq!(
        plays(&server, &token, &series).await,
        (1, 1, 0),
        "removed from Continue Watching"
    );
}

/// After the last episode of a season comes the first there is of the next one there is.
#[tokio::test]
async fn a_series_goes_on_over_a_season_that_is_missing() {
    let gap = "INSERT INTO seasons VALUES ('tv',105,4,'Season 4','','','',1);
        INSERT INTO episodes VALUES ('tv',105,4,2,'Later','','','',40,0);";
    let server = common::harness_play_on(finding(2), &[], gap);
    let token = enter(&server, false).await;
    watched(&server, &token, "tv:105", 2, 2_990).await;
    let answer = play("tv:105").token(&token).on(&server.state).await;
    let (now, next) = (&answer.body["episode"], &answer.body["next_episode"]);
    assert_eq!(*now, json!({ "season": 1, "episode": 3 }));
    assert_eq!(*next, json!({ "season": 4, "episode": 2 }));
    watched(&server, &token, "tv:105", 3, 2_990).await;
    assert_eq!(plays(&server, &token, "tv:105").await, (4, 2, 0));
}

/// Series 105 has episodes 1 and 3 and says that is all of its season. 114 lists none.
const SHORTENED_SERIES: &str = "
    DELETE FROM episodes WHERE title_id = 105 AND episode_number = 2;
    UPDATE seasons SET episode_count = 2 WHERE title_id = 105;
    DELETE FROM episodes WHERE title_id = 114;
    DELETE FROM seasons WHERE title_id = 114;";

/// An unfinished episode that has left the catalogue is not asked of anybody: the next one there
/// is plays, and after the last the series starts over. The title page says the same.
#[tokio::test]
async fn an_unfinished_episode_that_left_the_catalogue_gives_way_to_the_next() {
    let finder = finding(4);
    let server = common::harness_play_on(finder.clone(), &[], SHORTENED_SERIES);
    let token = enter(&server, false).await;
    watched(&server, &token, "tv:105", 2, 900).await;
    assert_eq!(plays(&server, &token, "tv:105").await, (1, 3, 0));
    assert_eq!(resumes(&server, &token, "tv:105").await, Some((1, 3, 0)));
    watched(&server, &token, "tv:105", 3, 400).await;
    watched(&server, &token, "tv:105", 2, 950).await;
    let own_place = (1, 3, 400_000);
    assert_eq!(plays(&server, &token, "tv:105").await, own_place);
    assert_eq!(resumes(&server, &token, "tv:105").await, Some(own_place));
    watched(&server, &token, "tv:105", 5, 900).await;
    assert_eq!(plays(&server, &token, "tv:105").await, (1, 1, 0));
    assert_eq!(resumes(&server, &token, "tv:105").await, None);

    // A catalogue that lists no episodes of a series does not say that this one is gone.
    watched(&server, &token, "tv:114", 1, 600).await;
    assert_eq!(plays(&server, &token, "tv:114").await, (1, 1, 600_000));
    assert_eq!(
        resumes(&server, &token, "tv:114").await,
        Some((1, 1, 600_000))
    );
}

/// A catalogue can be pulled in part. An unfinished episode gives way only when its season is there
/// in full without it, else the viewer stays where they are.
#[tokio::test]
async fn an_unfinished_episode_stays_while_its_season_may_be_only_partly_known() {
    // Seasons 1 and 3 of series 105 are there in full, with 3 and 2 episodes.
    const THIRD: &str = "INSERT INTO seasons VALUES ('tv',105,3,'Season 3','','','',2);
        INSERT INTO episodes VALUES ('tv',105,3,1,'','','','',40,0), ('tv',105,3,2,'','','','',40,0);";
    let cases = [
        ("", (2, 3), (2, 3, 600_000), "season 2 is missing"),
        (
            "INSERT INTO seasons VALUES ('tv',105,2,'Season 2','','','',5);
             INSERT INTO episodes VALUES ('tv',105,2,1,'','','','',40,0), ('tv',105,2,5,'','','','',40,0);",
            (2, 3),
            (2, 3, 600_000),
            "season 2 is half listed",
        ),
        (
            "INSERT INTO seasons VALUES ('tv',105,2,'Season 2','','','',0);",
            (2, 3),
            (2, 3, 600_000),
            "season 2 is named and nothing more",
        ),
        (
            "INSERT INTO episodes VALUES ('tv',105,2,1,'','','','',40,0);",
            (2, 3),
            (2, 3, 600_000),
            "nothing says how long season 2 is",
        ),
        (
            "INSERT INTO seasons VALUES ('tv',105,2,'Season 2','','','',2);
             INSERT INTO episodes VALUES ('tv',105,2,1,'','','','',40,0), ('tv',105,2,4,'','','','',40,0);",
            (2, 3),
            (2, 4, 0),
            "season 2 is there in full without it",
        ),
        ("", (1, 4), (3, 1, 0), "season 1 is, and there is no season 2"),
    ];
    for (second, unfinished, expected, why) in cases {
        let server = common::harness_play_on(finding(1), &[], &format!("{THIRD}{second}"));
        let token = enter(&server, false).await;
        watched_in(&server, &token, "tv:105", unfinished, 600).await;
        assert_eq!(plays(&server, &token, "tv:105").await, expected, "{why}");
        let page = resumes(&server, &token, "tv:105").await;
        assert_eq!(page, Some(expected), "{why}");
    }
}

/// One series starts at episode 5 and has a special before it, and one has no episodes.
const ODD_SERIES: &str = "
    UPDATE episodes SET episode_number = episode_number + 4 WHERE title_id = 105;
    INSERT INTO seasons VALUES ('tv',105,0,'Specials','','','',1);
    INSERT INTO episodes VALUES ('tv',105,0,1,'A Special','','','',20,0);
    DELETE FROM episodes WHERE title_id = 114;
    DELETE FROM seasons WHERE title_id = 114;";

#[tokio::test]
async fn the_first_episode_is_the_first_there_is_and_a_series_with_none_says_so() {
    let finder = finding(1);
    let open = [("ACCOUNTS_REQUIRED", "false"), ("VISITOR_TIER", "15")];
    let server = common::harness_play_on(finder.clone(), &open, ODD_SERIES);
    let first = play("tv:105").on(&server.state).await;
    assert_eq!(first.status, StatusCode::OK, "{}", first.body);
    assert_eq!(first.body["episode"], json!({ "season": 1, "episode": 5 }));
    assert_eq!(first.body["start_at_ms"], 0);
    let nothing = play("tv:114").on(&server.state).await;
    assert_eq!(nothing.status, StatusCode::NOT_FOUND, "{}", nothing.body);
    assert_eq!(nothing.code(), "no_source");
    assert_eq!(finder.seen.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn a_series_with_no_episode_is_held_to_the_rules_before_one_is_picked() {
    let finder = finding(2);
    // The refused one has no episode, so picking one before the rules would answer no_source.
    let for_kids = "UPDATE catalog SET genres = 'Kids' WHERE title_id = 9002 AND media_type = 'tv';
        DELETE FROM episodes WHERE title_id = 102;";
    let server = common::harness_play_on(finder.clone(), &[], for_kids);
    let kids = enter(&server, true).await;
    let refused = play("tv:102").token(&kids).on(&server.state).await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN, "{}", refused.body);
    assert_eq!(refused.code(), "refused");
    let gone = play("tv:999999").token(&kids).on(&server.state).await;
    assert_eq!(gone.code(), "no_longer_available");
    assert!(finder.seen.lock().unwrap().is_empty());

    let series = format!("tv:{}", special::SHARED_ID);
    let allowed = play(&series).token(&kids).on(&server.state).await;
    assert_eq!(allowed.status, StatusCode::OK, "{}", allowed.body);
    assert_eq!(
        allowed.body["episode"],
        json!({ "season": 1, "episode": 1 })
    );

    // A guardian blocks the same series by its name.
    let token = enter(&server, false).await;
    let list = get("/v1/profiles").token(&token).on(&server.state).await;
    let profiles = list.body["profiles"].as_array().unwrap();
    let grown = profiles.iter().find(|p| p["kids"] == false).unwrap();
    let limits = format!("/v1/profiles/{}/limits", grown["id"].as_str().unwrap());
    let limited = call(Method::PUT, &limits)
        .token(&token)
        .json(json!({ "age_rating": "18", "blocked_titles": ["Twin Series"] }))
        .on(&server.state)
        .await;
    assert_eq!(limited.status, StatusCode::OK, "{}", limited.body);
    let blocked = play(&series).token(&token).on(&server.state).await;
    assert_eq!(blocked.status, StatusCode::FORBIDDEN, "{}", blocked.body);
    assert_eq!(finder.seen.lock().unwrap().len(), 1);
}

/// A viewer in the middle of a series is never sent back to its start by a file that will not read.
#[tokio::test]
async fn a_catalogue_that_will_not_read_picks_no_episode() {
    for position_s in [600, 2_990] {
        let finder = finding(1);
        let server = harness_play(finder.clone());
        let token = enter(&server, false).await;
        let series = format!("tv:{}", special::SHARED_ID);
        watched(&server, &token, &series, 1, position_s).await;
        let file = server.dir.join("catalog.db");
        std::fs::rename(&file, file.with_extension("away")).expect("moved away");
        let answer = play(&series).token(&token).on(&server.state).await;
        let status = StatusCode::SERVICE_UNAVAILABLE;
        assert_eq!(answer.status, status, "{position_s}: {}", answer.body);
        assert!(finder.seen.lock().unwrap().is_empty());
    }
}

#[tokio::test]
async fn the_answer_names_the_next_episode_and_none_after_the_last() {
    for (episode, next) in [(1, Some(json!({ "season": 1, "episode": 2 }))), (2, None)] {
        // The test finder answers one request.
        let finder = Arc::new(MemoryFinder::answering(found(&[
            "https://host.example/1.m3u8",
        ])));
        let server = harness_play(finder);
        let token = enter(&server, false).await;
        let series = format!("tv:{}", special::SHARED_ID);
        let answer = call(Method::POST, "/v1/play")
            .token(&token)
            .json(json!({ "title": series, "episode": { "season": 1, "episode": episode } }))
            .on(&server.state)
            .await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        assert_eq!(answer.body.get("next_episode").cloned(), next);
    }
}

#[tokio::test]
async fn h17_a_miss_is_a_real_answer_and_a_dead_finder_is_not_a_miss() {
    let finder = Arc::new(MemoryFinder::default());
    let server = harness_play(finder.clone());
    let token = enter(&server, false).await;
    let miss = play("movie:100").token(&token).on(&server.state).await;
    assert_eq!(miss.status, StatusCode::NOT_FOUND);
    assert_eq!(miss.code(), "no_source");
    finder.down.store(true, std::sync::atomic::Ordering::SeqCst);
    let dead = play("movie:100").token(&token).on(&server.state).await;
    assert_eq!(dead.status, StatusCode::SERVICE_UNAVAILABLE);
    assert!(dead.headers.contains_key("retry-after"));
}

#[tokio::test]
async fn tmk15_a_play_id_stops_working_after_a_profile_switch_and_for_anyone_else() {
    let finder = Arc::new(MemoryFinder::answering(FindAnswer {
        outcome: FindOutcome::Partial,
        sources: vec![source("https://host.example/1.m3u8")],
        job: Some(String::from("job-1")),
    }));
    finder.push_rest(found(&["https://host.example/late.m3u8"]));
    let server = harness_play(finder);
    let token = enter(&server, false).await;
    let other = enter(&server, false).await;
    let answer = play("movie:100").token(&token).on(&server.state).await;
    assert_eq!(answer.body["more"], true, "{}", answer.body);
    let id = answer.body["play_id"].as_str().unwrap().to_owned();
    let path = format!("/v1/play/{id}/more");
    let stolen = call(Method::POST, &path)
        .token(&other)
        .on(&server.state)
        .await;
    assert_eq!(stolen.status, StatusCode::NOT_FOUND);
    let good = call(Method::POST, &path)
        .token(&token)
        .on(&server.state)
        .await;
    assert_eq!(
        good.body["attempts"][0]["url"], "https://host.example/late.m3u8",
        "{}",
        good.body
    );
    assert_eq!(good.body["more"], false);
    assert_ne!(
        answer.body["attempts"][0]["id"],
        good.body["attempts"][0]["id"]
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
    let events = format!("/v1/play/{id}/events");
    let late = call(Method::POST, &events)
        .token(&token)
        .json(json!({ "events": [] }))
        .on(&server.state)
        .await;
    assert_eq!(late.status, StatusCode::NOT_FOUND, "K15");
}

#[tokio::test]
async fn s213_with_no_finder_playback_says_it_is_off() {
    let server = common::harness(&[]);
    let token = enter(&server, false).await;
    let answer = play("movie:100").token(&token).on(&server.state).await;
    assert_eq!(answer.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(answer.code(), "unsupported");
}

#[tokio::test]
async fn h5_the_saved_card_filters_attempts_and_says_how_many_went() {
    let finder = Arc::new(MemoryFinder::answering(found(&[
        "https://host.example/1.m3u8",
        "https://host.example/2.mkv",
    ])));
    let server = harness_play(finder);
    let token = enter(&server, false).await;
    let mut card: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../platform/contract/fixtures/2026-11-05/valid/CapabilityCard.web.json"
    ))
    .unwrap();
    card["containers"] = json!(["ts", "mp4"]);
    let saved = call(Method::POST, "/v1/devices/me")
        .token(&token)
        .json(json!({ "device_key": "0123456789abcdef", "card_hash": "h1", "card": card }))
        .on(&server.state)
        .await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.body);
    let answer = play("movie:100").token(&token).on(&server.state).await;
    assert_eq!(
        answer.body["attempts"].as_array().unwrap().len(),
        1,
        "{}",
        answer.body
    );
    assert_eq!(answer.body["dropped"], 1);
}

#[tokio::test]
async fn c53_s108_marks_answer_for_a_play_and_a_report_needs_a_member() {
    let finder = Arc::new(MemoryFinder::answering(found(&[
        "https://host.example/1.m3u8",
    ])));
    let server = harness_play(finder);
    let token = enter(&server, false).await;
    let answer = play("movie:100").token(&token).on(&server.state).await;
    let id = answer.body["play_id"].as_str().unwrap().to_owned();
    let marks = call(Method::POST, &format!("/v1/play/{id}/marks"))
        .token(&token)
        .json(json!({ "attempt": "a0", "duration_ms": 1_000_000 }))
        .on(&server.state)
        .await;
    assert_eq!(marks.body["windows"], json!([]), "{}", marks.body);
    let report = json!({ "code": "player", "build": "b1" });
    let none = call(Method::POST, "/v1/reports")
        .json(report.clone())
        .on(&server.state)
        .await;
    assert_eq!(none.status, StatusCode::UNAUTHORIZED);
    let good = call(Method::POST, "/v1/reports")
        .token(&token)
        .json(report)
        .on(&server.state)
        .await;
    assert_eq!(good.status, StatusCode::OK);
}

fn srt(lines: usize) -> Vec<u8> {
    let mut out = String::new();
    for n in 0..lines {
        let minute = n / 60;
        let second = n % 60;
        out.push_str(&format!(
            "{}\n00:{minute:02}:{second:02},000 --> 00:{minute:02}:{second:02},900\nStay with me now, please\n\n",
            n + 1
        ));
    }
    out.into_bytes()
}

fn with_subtitles(server: &mut Harness, files: Vec<(FoundFile, Vec<u8>)>) {
    let source = MemorySubtitles { files };
    let state = Arc::get_mut(&mut server.state).expect("one owner");
    state.subtitles = Some(Subtitles::new(Arc::new(source)));
}

fn file(locator: &str, language: &str, hearing_impaired: bool) -> FoundFile {
    FoundFile {
        locator: locator.to_owned(),
        language: language.to_owned(),
        hearing_impaired,
    }
}

#[tokio::test]
async fn c39_s178_s176_a_list_groups_by_language_puts_hearing_impaired_last_and_hides_the_source() {
    let mut server = common::harness(&[]);
    with_subtitles(
        &mut server,
        vec![
            (
                file("https://files.example/a?key=hidden", "EN", true),
                srt(20),
            ),
            (file("https://files.example/b", "English", false), srt(20)),
            (file("https://files.example/c", "BR_PT", false), srt(20)),
            (
                file("https://files.example/d", "Spanish - Forced", false),
                srt(20),
            ),
        ],
    );
    let token = enter(&server, false).await;
    let answer = get("/v1/subtitles?title=movie:100")
        .token(&token)
        .on(&server.state)
        .await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    let text = answer.body.to_string();
    assert!(
        !text.contains("hidden") && !text.contains("files.example"),
        "S176: {text}"
    );
    let languages = answer.body["languages"].as_array().unwrap();
    assert_eq!(languages.len(), 2, "forced files leave the list");
    assert_eq!(languages[0]["lang"], "en");
    assert_eq!(languages[0]["files"][0]["hearing_impaired"], false);
    assert_eq!(languages[0]["files"][1]["hearing_impaired"], true);
    assert_eq!(languages[1]["lang"], "pt-BR");
}

#[tokio::test]
async fn c43_a_file_reads_as_clean_cues_or_webvtt_and_a_bad_file_tells_the_core_to_move_on() {
    let mut server = common::harness(&[]);
    with_subtitles(
        &mut server,
        vec![
            (file("good", "en", false), srt(20)),
            (
                file("note", "de", false),
                b"a note pointing at a download site".to_vec(),
            ),
        ],
    );
    let token = enter(&server, false).await;
    let listed = get("/v1/subtitles?title=movie:100")
        .token(&token)
        .on(&server.state)
        .await;
    let languages = listed.body["languages"].as_array().unwrap();
    let id_of = |lang: &str| {
        let found = languages.iter().find(|l| l["lang"] == lang).unwrap();
        found["files"][0]["id"].as_str().unwrap().to_owned()
    };
    let good = get(&format!("/v1/subtitles/{}", id_of("en")))
        .token(&token)
        .on(&server.state)
        .await;
    assert_eq!(
        good.body["cues"].as_array().unwrap().len(),
        20,
        "{}",
        good.body
    );
    assert_eq!(good.body["last_end_ms"], 19_900);
    let text = get(&format!("/v1/subtitles/{}?delay_ms=1000", id_of("en")))
        .token(&token)
        .header("accept", "text/vtt")
        .on(&server.state)
        .await;
    assert!(
        text.headers["content-type"]
            .to_str()
            .unwrap()
            .starts_with("text/vtt")
    );
    let bad = get(&format!("/v1/subtitles/{}", id_of("de")))
        .token(&token)
        .on(&server.state)
        .await;
    assert_eq!(bad.status, StatusCode::UNPROCESSABLE_ENTITY);
    let unknown = get("/v1/subtitles/nothing")
        .token(&token)
        .on(&server.state)
        .await;
    assert_eq!(unknown.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn tmk3_a_subtitle_list_and_file_stay_refused_for_a_title_the_viewer_may_not_see() {
    let mut server = common::harness(&[]);
    with_subtitles(&mut server, vec![(file("one", "en", false), srt(20))]);
    let adult = enter(&server, false).await;
    let kids = enter(&server, true).await;
    let path = format!("/v1/subtitles?title=movie:{}", special::ADULT_FLAG);
    let listed = get(&path).token(&adult).on(&server.state).await;
    let id = listed.body["languages"][0]["files"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(
        get(&path).token(&kids).on(&server.state).await.status,
        StatusCode::FORBIDDEN
    );
    let read = get(&format!("/v1/subtitles/{id}"))
        .token(&kids)
        .on(&server.state)
        .await;
    assert_eq!(read.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn s213_with_no_source_subtitles_say_they_are_off() {
    let server = common::harness(&[]);
    let token = enter(&server, false).await;
    let answer = get("/v1/subtitles?title=movie:100")
        .token(&token)
        .on(&server.state)
        .await;
    assert_eq!(answer.code(), "unsupported");
}

#[tokio::test]
async fn c54_a_film_gets_no_marks() {
    let finder = Arc::new(MemoryFinder::answering(found(&[
        "https://host.example/1.m3u8",
    ])));
    let server = harness_play(finder);
    let token = enter(&server, false).await;
    let answer = play("movie:100").token(&token).on(&server.state).await;
    let id = answer.body["play_id"].as_str().unwrap().to_owned();
    let marks = call(Method::POST, &format!("/v1/play/{id}/marks"))
        .token(&token)
        .json(json!({ "attempt": "a0", "duration_ms": 3_000_000 }))
        .on(&server.state)
        .await;
    assert_eq!(marks.body["windows"], json!([]));
}

/// What a play did at its hosts reaches the table, and the read path gives it back.
///
/// This is the pair that was missing. `POST /v1/play/{id}/events` has been in the contract and
/// mounted since `0110_play.sql`, and no client ever called it; `reachability` has been in the
/// schema just as long with no insert, update or select anywhere in the tree. A write with no
/// reader is how both of those happened, so the write and the read are tested together or not at
/// all.
///
/// The report names a host, an attempt and three numbers. It names no profile, and there is
/// nowhere in `reachability` to put one.
#[tokio::test]
async fn c36_c104_a_play_report_reaches_the_table_and_reads_back_by_class_host_and_day() {
    let finder = Arc::new(MemoryFinder::answering(found(&[
        "https://host.example/one.m3u8",
    ])));
    let mut server = harness_play(finder);
    let log = Arc::new(server_play::MemoryPlayLog::default());
    Arc::get_mut(&mut server.state)
        .expect("one owner")
        .keep_play_log(log.clone());
    let token = enter(&server, false).await;
    let answer = play("movie:100").token(&token).on(&server.state).await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    let id = answer.body["play_id"]
        .as_str()
        .expect("a play id")
        .to_owned();
    let events = format!("/v1/play/{id}/events");
    let body = json!({
        "events": [
            { "name": "failure", "at_ms": 0, "host": "bad.example", "failure": "segment" },
            { "name": "first_frame", "at_ms": 0, "host": "host.example", "first_frame_ms": 1_200 },
            { "name": "rebuffer", "at_ms": 30_000, "host": "host.example" },
            { "name": "rebuffer", "at_ms": 61_000, "host": "host.example" },
            { "name": "ended", "at_ms": 90_000, "host": "host.example" }
        ]
    });
    let sent = call(Method::POST, &events)
        .token(&token)
        .header("client-class", "tv")
        .json(body)
        .on(&server.state)
        .await;
    assert_eq!(sent.status, StatusCode::OK, "{}", sent.body);
    assert_eq!(sent.body["done"], true);

    let rows = log.rows();
    assert!(!rows.is_empty(), "the report reached the table");
    assert!(
        rows.iter().all(|row| row.class == "tv"),
        "the class is the one the server read from the header: {rows:?}"
    );

    let day = server_play::health::day_of(server.state.clock.now_ms());
    let read = log.health_since(day).await;
    let host = read
        .iter()
        .find(|day| day.host == "host.example")
        .expect("the host that played");
    assert_eq!(host.tries, 1);
    assert_eq!(host.starts, 1);
    assert_eq!(host.mean_start_ms(), Some(1_200));
    assert_eq!(host.rebuffers, 2, "a count of rebuffers, never a length");
    assert_eq!(host.gave_up, 0);
    assert!(host.failures.is_empty());
    let bad = read
        .iter()
        .find(|day| day.host == "bad.example")
        .expect("the host that broke");
    assert_eq!(bad.failures, vec![("segment".to_owned(), 1)]);
    assert_eq!(bad.tries, 1, "it was tried");
    assert_eq!(bad.starts, 0, "and it never showed a frame");
    assert_eq!(
        bad.gave_up, 0,
        "the play did not end here, it moved on, which is a failure and not a walk away"
    );

    // And the shape an operator sees on the hourly timer, which is what stops this being a third
    // table nobody reads.
    let lines = server_play::health::lines(&read);
    let line = lines
        .iter()
        .find(|line| line.contains("host.example"))
        .expect("a line per class, host and day");
    assert!(line.contains("tv"), "{line}");
    assert!(line.contains("first frame 1200ms"), "{line}");
    assert!(line.contains("rebuffers 2"), "{line}");
    let broke = lines
        .iter()
        .find(|line| line.contains("bad.example"))
        .expect("the host that broke");
    assert!(broke.contains("[segment 1]"), "{broke}");

    let filtered = log.health_for(day, Some("tv"), Some("host.example")).await;
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].first_frame_ms_sum(), 1_200);
    assert_eq!(filtered[0].ended_without_picture(), 0);

    let summary = log.health_summary(day).await;
    assert_eq!(summary.len(), 2);
}

/// Playback health is not a record of a person, so the personal-rows answer does not govern it.
///
/// It used to. `play_events` keyed every row to `profile_id` and the handler could only write
/// through a writer that had taken the viewer's answer, which made a count about a streaming host
/// into a row about a viewer and let one viewer's answer decide whether anyone could see that a
/// host had stopped working. The rows moved to `reachability`, which has no profile column, and
/// the write that takes them has no parameter a person could be passed through, so this holds
/// whatever the answer on the session is.
#[tokio::test]
async fn c36_c104_playback_health_is_kept_whatever_the_consent_answer() {
    let finder = Arc::new(MemoryFinder::answering(found(&[
        "https://host.example/one.m3u8",
    ])));
    let mut server = harness_play(finder);
    let log = Arc::new(server_play::MemoryPlayLog::default());
    Arc::get_mut(&mut server.state)
        .expect("one owner")
        .keep_play_log(log.clone());
    let token = enter(&server, false).await;
    let answer = play("movie:100").token(&token).on(&server.state).await;
    let id = answer.body["play_id"]
        .as_str()
        .expect("a play id")
        .to_owned();
    let events = format!("/v1/play/{id}/events");
    let body = json!({
        "events": [
            { "name": "first_frame", "at_ms": 0, "host": "host.example", "first_frame_ms": 900 }
        ]
    });

    // Consent is off until it is given, which is where every session starts.
    let off = call(Method::POST, &events)
        .token(&token)
        .json(body.clone())
        .on(&server.state)
        .await;
    assert_eq!(off.status, StatusCode::OK, "{}", off.body);
    let day = server_play::health::day_of(server.state.clock.now_ms());
    let after_off = log.health_since(day).await;
    assert_eq!(after_off.len(), 1, "a host said nothing about a person");
    assert_eq!(after_off[0].starts, 1);

    let given = call(Method::PUT, "/v1/consent")
        .token(&token)
        .json(json!({ "personal": true }))
        .on(&server.state)
        .await;
    assert_eq!(given.status, StatusCode::OK, "{}", given.body);
    let on = call(Method::POST, &events)
        .token(&token)
        .json(body)
        .on(&server.state)
        .await;
    assert_eq!(on.status, StatusCode::OK, "{}", on.body);
    let after_on = log.health_since(day).await;
    assert_eq!(
        after_on[0].starts, 2,
        "the same answer either way: the row has no person in it to consent to"
    );
}

/// A fault report is not a record of a person: the row has no account or profile column, so the
/// personal-rows answer does not govern it and a client with consent off is still able to say
/// that something broke.
#[tokio::test]
async fn c53_s108_a_fault_report_is_kept_whatever_the_consent_answer() {
    let finder = Arc::new(MemoryFinder::answering(found(&[
        "https://host.example/x.m3u8",
    ])));
    let mut server = harness_play(finder);
    let log = Arc::new(server_play::MemoryPlayLog::default());
    Arc::get_mut(&mut server.state)
        .expect("one owner")
        .keep_play_log(log.clone());
    let token = enter(&server, false).await;
    let sent = call(Method::POST, "/v1/reports")
        .token(&token)
        .json(json!({ "code": "player_failed", "build": "test-build" }))
        .on(&server.state)
        .await;
    assert_eq!(sent.status, StatusCode::OK, "{}", sent.body);
    assert_eq!(log.reports.lock().expect("the log").len(), 1);
}

async fn spawn_mock_drm() -> String {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind mock drm");
    let port = listener.local_addr().expect("addr").port();
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            tokio::spawn(async move {
                let mut buf = vec![0u8; 8192];
                let mut total = 0usize;
                let mut header_end = None;
                while total < buf.len() {
                    let Ok(n) = socket.read(&mut buf[total..]).await else {
                        return;
                    };
                    if n == 0 {
                        break;
                    }
                    total += n;
                    if let Some(pos) = buf[..total].windows(4).position(|w| w == b"\r\n\r\n") {
                        header_end = Some(pos + 4);
                        break;
                    }
                }
                let Some(head_end) = header_end else {
                    return;
                };
                let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
                let path = head
                    .lines()
                    .next()
                    .and_then(|line| line.split_whitespace().nth(1))
                    .unwrap_or("");
                let mut content_length = 0usize;
                let mut auth = None::<String>;
                let mut req_ct = None::<String>;
                for line in head.lines().skip(1) {
                    if let Some((name, value)) = line.split_once(':') {
                        let lower = name.trim().to_ascii_lowercase();
                        let val = value.trim().to_owned();
                        if lower == "content-length" {
                            content_length = val.parse().unwrap_or(0);
                        } else if lower == "authorization" {
                            auth = Some(val);
                        } else if lower == "content-type" {
                            req_ct = Some(val);
                        }
                    }
                }
                while total < head_end + content_length {
                    let Ok(n) = socket.read(&mut buf[total..]).await else {
                        return;
                    };
                    if n == 0 {
                        break;
                    }
                    total += n;
                }
                let body = &buf[head_end..head_end + content_length];
                let (status, ct, reply): (&str, &str, Vec<u8>) = match path {
                    "/license" => {
                        if auth.as_deref() != Some("Bearer mock-drm-secret") {
                            ("401 Unauthorized", "application/octet-stream", Vec::new())
                        } else {
                            let _ = &req_ct;
                            let mut out = Vec::from(b"LIC:");
                            out.extend_from_slice(body);
                            ("200 OK", "application/octet-stream", out)
                        }
                    }
                    "/cert" => {
                        if auth.as_deref() != Some("Bearer mock-drm-secret") {
                            ("401 Unauthorized", "application/octet-stream", Vec::new())
                        } else {
                            (
                                "200 OK",
                                "application/pkix-cert",
                                b"DER-CERT-BYTES".to_vec(),
                            )
                        }
                    }
                    _ => ("404 Not Found", "text/plain", Vec::new()),
                };
                let head_resp = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: {ct}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    reply.len()
                );
                let _ = socket.write_all(head_resp.as_bytes()).await;
                let _ = socket.write_all(&reply).await;
            });
        }
    });
    format!("http://127.0.0.1:{port}")
}

fn protected_source(
    url: &str,
    kind: AttemptKind,
    height: Option<u32>,
    key_system: KeySystem,
) -> FoundSource {
    FoundSource {
        url: url.to_owned(),
        kind,
        group: String::from("a-provider"),
        headers: BTreeMap::new(),
        verified: true,
        container: Some(String::from(if kind == AttemptKind::Dash {
            "fmp4"
        } else {
            "ts"
        })),
        height,
        audio: Vec::new(),
        key_system: Some(key_system),
        ttl_s: None,
        cache_scope: None,
    }
}

#[tokio::test]
async fn drm_capability_filtering_returns_path_only_key_delivery_and_honest_miss() {
    let finder = Arc::new(MemoryFinder::answering(FindAnswer {
        outcome: FindOutcome::Found,
        sources: vec![
            protected_source(
                "https://cdn.example/fp.m3u8",
                AttemptKind::Hls,
                Some(1080),
                KeySystem::FairPlay,
            ),
            protected_source(
                "https://cdn.example/wv_hd.mpd",
                AttemptKind::Dash,
                Some(1080),
                KeySystem::Widevine,
            ),
            protected_source(
                "https://cdn.example/wv_sd.mpd",
                AttemptKind::Dash,
                Some(720),
                KeySystem::Widevine,
            ),
        ],
        job: None,
    }));
    finder.push(FindAnswer {
        outcome: FindOutcome::Found,
        sources: vec![
            protected_source(
                "https://cdn.example/fp.m3u8",
                AttemptKind::Hls,
                Some(1080),
                KeySystem::FairPlay,
            ),
            protected_source(
                "https://cdn.example/wv_hd.mpd",
                AttemptKind::Dash,
                Some(1080),
                KeySystem::Widevine,
            ),
            protected_source(
                "https://cdn.example/wv_sd.mpd",
                AttemptKind::Dash,
                Some(720),
                KeySystem::Widevine,
            ),
        ],
        job: None,
    });
    // Protected sources are offered only by a server that can hand out their licences.
    let server = harness_play_with(
        finder,
        &[("DRM_LICENSE_ADDRESS", "https://drm.example/key")],
    );
    let token = enter(&server, false).await;

    // Uncapable device (no capability card registered) drops every protected source.
    let miss = play("movie:100").token(&token).on(&server.state).await;
    assert_eq!(miss.status, StatusCode::NOT_FOUND, "{}", miss.body);
    assert_eq!(miss.code(), "no_source");

    // Capable TV device supporting Widevine up to 720p receives only wv_sd with path-only key.
    let mut card: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../platform/contract/fixtures/2026-11-05/valid/CapabilityCard.tv_protected.json"
    ))
    .unwrap();
    card["key_systems"] = json!(["widevine"]);
    card["secure_max_height"] = json!(720);
    card["attempt_kinds"] = json!(["hls", "dash"]);
    card["containers"] = json!(["ts", "fmp4"]);
    let registered = call(Method::POST, "/v1/devices/me")
        .token(&token)
        .json(json!({ "device_key": "0123456789abcdef", "card_hash": "tv-wv", "card": card }))
        .on(&server.state)
        .await;
    assert_eq!(registered.status, StatusCode::OK, "{}", registered.body);

    let answer = play("movie:100").token(&token).on(&server.state).await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    assert_eq!(answer.body["dropped"], 2);
    let attempts = answer.body["attempts"].as_array().unwrap();
    assert_eq!(attempts.len(), 1);
    let play_id = answer.body["play_id"].as_str().unwrap();
    assert_eq!(
        attempts[0]["key"],
        json!({
            "system": "widevine",
            "path": format!("/v1/play/{play_id}/key"),
        })
    );
}

#[tokio::test]
async fn drm_switched_off_offers_no_protected_source_to_a_device_that_could_play_it() {
    let finder = Arc::new(MemoryFinder::answering(FindAnswer {
        outcome: FindOutcome::Found,
        sources: vec![protected_source(
            "https://cdn.example/wv.mpd",
            AttemptKind::Dash,
            Some(720),
            KeySystem::Widevine,
        )],
        job: None,
    }));
    let server = harness_play_with(
        finder,
        &[
            ("DRM_LICENSE_ADDRESS", "https://drm.example/key"),
            ("DRM_ENABLED", "false"),
        ],
    );
    let token = enter(&server, false).await;
    let card: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../platform/contract/fixtures/2026-11-05/valid/CapabilityCard.tv_protected.json"
    ))
    .unwrap();
    let registered = call(Method::POST, "/v1/devices/me")
        .token(&token)
        .json(json!({ "device_key": "0123456789abcdef", "card_hash": "tv-off", "card": card }))
        .on(&server.state)
        .await;
    assert_eq!(registered.status, StatusCode::OK, "{}", registered.body);

    let miss = play("movie:100").token(&token).on(&server.state).await;
    assert_eq!(miss.status, StatusCode::NOT_FOUND, "{}", miss.body);
    assert_eq!(miss.code(), "no_source");
}

#[tokio::test]
async fn unconfigured_drm_returns_unsupported_off_error_and_checks_ownership() {
    let finder = Arc::new(MemoryFinder::answering(found(&[
        "https://host.example/1.m3u8",
    ])));
    let server = harness_play(finder);
    let token = enter(&server, false).await;
    let other_user = enter(&server, false).await;

    let played = play("movie:100").token(&token).on(&server.state).await;
    assert_eq!(played.status, StatusCode::OK, "{}", played.body);
    let id = played.body["play_id"].as_str().unwrap();

    // Another user cannot probe key delivery even when DRM is off.
    let stolen = call(Method::POST, &format!("/v1/play/{id}/key"))
        .token(&other_user)
        .bytes(b"challenge")
        .on(&server.state)
        .await;
    assert_eq!(stolen.status, StatusCode::NOT_FOUND);

    // Owner gets honest 503 error.off.drm when DRM_LICENSE_ADDRESS is unset.
    let off = call(Method::POST, &format!("/v1/play/{id}/key"))
        .token(&token)
        .bytes(b"challenge")
        .on(&server.state)
        .await;
    assert_eq!(off.status, StatusCode::SERVICE_UNAVAILABLE, "{}", off.body);
    assert_eq!(off.code(), "unsupported");
    assert_eq!(off.body["label"], "error.off.drm");

    let cert_off = call(Method::GET, &format!("/v1/play/{id}/key/cert"))
        .token(&token)
        .on(&server.state)
        .await;
    assert_eq!(
        cert_off.status,
        StatusCode::SERVICE_UNAVAILABLE,
        "{}",
        cert_off.body
    );
    assert_eq!(cert_off.code(), "unsupported");
    assert_eq!(cert_off.body["label"], "error.off.drm");
}

#[tokio::test]
async fn drm_proxy_delivers_licence_and_cert_and_enforces_ownership_and_caps() {
    let base = spawn_mock_drm().await;
    let license_url = format!("{base}/license");
    let cert_url = format!("{base}/cert");
    let finder = Arc::new(MemoryFinder::answering(FindAnswer {
        outcome: FindOutcome::Found,
        sources: vec![protected_source(
            "https://cdn.example/wv.mpd",
            AttemptKind::Dash,
            Some(720),
            KeySystem::Widevine,
        )],
        job: None,
    }));
    let server = harness_play_with(
        finder,
        &[
            ("DRM_LICENSE_ADDRESS", license_url.as_str()),
            ("DRM_CERT_ADDRESS", cert_url.as_str()),
            ("DRM_TOKEN", "mock-drm-secret"),
        ],
    );
    let token = enter(&server, false).await;
    let other_user = enter(&server, false).await;

    let card: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../platform/contract/fixtures/2026-11-05/valid/CapabilityCard.tv_protected.json"
    ))
    .unwrap();
    let registered = call(Method::POST, "/v1/devices/me")
        .token(&token)
        .json(json!({ "device_key": "0123456789abcdef", "card_hash": "tv-drm", "card": card }))
        .on(&server.state)
        .await;
    assert_eq!(registered.status, StatusCode::OK, "{}", registered.body);

    let played = play("movie:100").token(&token).on(&server.state).await;
    assert_eq!(played.status, StatusCode::OK, "{}", played.body);
    let raw_play = played.body.to_string();
    assert!(
        !raw_play.contains(&base),
        "the DRM server address leaked: {raw_play}"
    );
    assert!(!raw_play.contains("mock-drm-secret"), "DRM token leaked");

    let play_id = played.body["play_id"].as_str().unwrap();
    let key_path = format!("/v1/play/{play_id}/key");
    let cert_path = format!("/v1/play/{play_id}/key/cert");
    assert_eq!(
        played.body["attempts"][0]["key"],
        json!({
            "system": "widevine",
            "path": key_path,
            "certificate_path": cert_path,
        })
    );

    // Owner proxies licence challenge and receives the licence bytes + no-store.
    let licence = call(Method::POST, &key_path)
        .token(&token)
        .header("content-type", "application/x-playback")
        .bytes(b"binary-challenge")
        .on(&server.state)
        .await;
    assert_eq!(licence.status, StatusCode::OK);
    assert_eq!(licence.headers["cache-control"], "no-store");
    assert_eq!(licence.headers["content-type"], "application/octet-stream");
    assert_eq!(licence.bytes, b"LIC:binary-challenge");

    // Owner fetches certificate via relative path.
    let cert = call(Method::GET, &cert_path)
        .token(&token)
        .on(&server.state)
        .await;
    assert_eq!(cert.status, StatusCode::OK);
    assert_eq!(cert.headers["cache-control"], "no-store");
    assert_eq!(cert.headers["content-type"], "application/octet-stream");
    assert_eq!(cert.bytes, b"DER-CERT-BYTES");

    // Oversized challenge is refused cleanly.
    let huge = call(Method::POST, &key_path)
        .token(&token)
        .bytes(vec![0u8; server_play::MAX_CHALLENGE_BYTES + 1])
        .on(&server.state)
        .await;
    assert_eq!(huge.status, StatusCode::BAD_REQUEST, "{}", huge.body);
    assert_eq!(huge.code(), "bad_request");

    // Another user is refused with 404.
    assert_eq!(
        call(Method::POST, &key_path)
            .token(&other_user)
            .bytes(b"x")
            .on(&server.state)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        call(Method::GET, &cert_path)
            .token(&other_user)
            .on(&server.state)
            .await
            .status,
        StatusCode::NOT_FOUND
    );

    // Switching to another profile on the same session invalidates ownership.
    let list = get("/v1/profiles").token(&token).on(&server.state).await;
    let kids = list.body["profiles"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["kids"] == true)
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    call(Method::POST, &format!("/v1/profiles/{kids}/enter"))
        .token(&token)
        .json(json!({}))
        .on(&server.state)
        .await;
    assert_eq!(
        call(Method::POST, &key_path)
            .token(&token)
            .bytes(b"x")
            .on(&server.state)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        call(Method::GET, &cert_path)
            .token(&token)
            .on(&server.state)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn finder_request_carries_catalogue_language_and_runtime_fields() {
    let finder = Arc::new(MemoryFinder::answering(found(&[
        "https://host.example/stream.m3u8",
    ])));
    let server = harness_play(finder.clone());
    let token = enter(&server, false).await;
    let answer = play("movie:100").token(&token).on(&server.state).await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    let seen = finder.seen.lock().unwrap();
    assert_eq!(seen.len(), 1);
    assert!(
        seen[0].original_language.is_some(),
        "catalogue original_language should be forwarded: {:?}",
        seen[0]
    );
    assert!(
        seen[0].runtime_min.is_some(),
        "catalogue runtime should be forwarded: {:?}",
        seen[0]
    );
}

#[tokio::test]
async fn reachability_failures_soft_demote_host_on_next_play_without_dropping_it() {
    let answer_pair = found(&[
        "https://flaky.example/stream.m3u8",
        "https://steady.example/stream.m3u8",
    ]);
    let finder = Arc::new(MemoryFinder::answering(answer_pair.clone()));
    finder.push(answer_pair);
    let mut server = harness_play(finder);
    let log = Arc::new(server_play::MemoryPlayLog::default());
    Arc::get_mut(&mut server.state)
        .expect("one owner")
        .keep_play_log(log);
    let token = enter(&server, false).await;

    let first = play("movie:100").token(&token).on(&server.state).await;
    assert_eq!(first.status, StatusCode::OK, "{}", first.body);
    let play_id = first.body["play_id"].as_str().unwrap().to_owned();
    assert_eq!(
        first.body["attempts"][0]["url"],
        "https://flaky.example/stream.m3u8"
    );

    // Report five failed play tries for flaky.example (fold counts at most one try per report,
    // and host_penalties_from requires tries >= 5 with >= 60% failure rate).
    for _ in 0..5 {
        let events_body = json!({
            "events": [
                { "name": "failure", "at_ms": 0, "host": "flaky.example", "failure": "segment" },
                { "name": "first_frame", "at_ms": 400, "host": "steady.example", "first_frame_ms": 500 }
            ]
        });
        let posted = call(Method::POST, &format!("/v1/play/{play_id}/events"))
            .token(&token)
            .json(events_body)
            .on(&server.state)
            .await;
        assert_eq!(posted.status, StatusCode::OK, "{}", posted.body);
    }

    // Next play demotes flaky.example behind steady.example while keeping both candidates.
    let second = play("movie:100").token(&token).on(&server.state).await;
    assert_eq!(second.status, StatusCode::OK, "{}", second.body);
    let attempts = second.body["attempts"].as_array().unwrap();
    assert_eq!(attempts.len(), 2);
    assert_eq!(attempts[0]["url"], "https://steady.example/stream.m3u8");
    assert_eq!(attempts[1]["url"], "https://flaky.example/stream.m3u8");
}

#[tokio::test]
async fn initial_and_late_attempts_carry_their_own_url_deadlines() {
    let initial = "https://initial.example/start.m3u8?Expires=2000000000";
    let late = "https://late.example/episode.m3u8?hdnts=st=2000000000~exp=2000000030";
    let finder = Arc::new(MemoryFinder::answering(FindAnswer {
        outcome: FindOutcome::Partial,
        sources: vec![source(initial)],
        job: Some(String::from("expiry-job")),
    }));
    finder.push_rest(found(&[late, "https://open.example/episode.mp4"]));
    let server = harness_play(finder);
    let token = enter(&server, false).await;
    let first = play("movie:100").token(&token).on(&server.state).await;
    assert_eq!(first.status, StatusCode::OK, "{}", first.body);
    assert_eq!(first.body["attempts"][0]["url"], initial);
    assert_eq!(
        first.body["attempts"][0]["expires_at_ms"],
        2_000_000_000_000_u64
    );
    let id = first.body["play_id"].as_str().unwrap();
    let more = call(Method::POST, &format!("/v1/play/{id}/more"))
        .token(&token)
        .on(&server.state)
        .await;
    assert_eq!(more.status, StatusCode::OK, "{}", more.body);
    let attempts = more.body["attempts"].as_array().unwrap();
    let signed = attempts
        .iter()
        .find(|attempt| attempt["url"] == late)
        .unwrap();
    assert_eq!(signed["expires_at_ms"], 2_000_000_030_000_u64);
    let open = attempts
        .iter()
        .find(|attempt| attempt["url"] == "https://open.example/episode.mp4")
        .unwrap();
    assert!(open.get("expires_at_ms").is_none());
}

#[tokio::test]
async fn explicit_download_grant_is_bound_to_a_profile_and_exact_clear_attempt() {
    use server_play::{HttpFinder, OpenFilms};

    let url = "https://media.example/licensed.mp4";
    let digest = "a".repeat(64);
    let expiry = common::START_MS + 600_000;
    let films = OpenFilms::from_json(&json!([
        {"title":"movie:100", "url":url, "kind":"file", "licence":"CC0",
         "download":{"total_bytes":8192, "sha256":digest, "expires_at_ms":expiry}},
        {"title":"movie:100", "url":"https://media.example/watch-only.mp4", "kind":"file", "licence":"CC0"}
    ]).to_string()).unwrap();
    let server = harness_play(Arc::new(
        HttpFinder::new(&[], "").unwrap().with_open_films(films),
    ));
    let token = enter(&server, false).await;
    let other = enter(&server, false).await;
    let answer = play("movie:100").token(&token).on(&server.state).await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    let attempts = answer.body["attempts"].as_array().unwrap();
    let allowed = attempts.iter().find(|a| a["url"] == url).unwrap()["id"]
        .as_str()
        .unwrap();
    let unlicensed = attempts.iter().find(|a| a["url"] != url).unwrap()["id"]
        .as_str()
        .unwrap();
    let path = format!(
        "/v1/play/{}/download",
        answer.body["play_id"].as_str().unwrap()
    );
    let request = |id: &str| call(Method::POST, &path).json(json!({"attempt_id":id}));
    let anonymous = request(allowed).on(&server.state).await;
    assert_eq!(anonymous.status, StatusCode::UNAUTHORIZED);
    for (id, caller) in [(allowed, &other), (unlicensed, &token), ("missing", &token)] {
        let refused = request(id).token(caller).on(&server.state).await;
        assert_eq!(refused.status, StatusCode::NOT_FOUND, "{}", refused.body);
    }

    let grant = request(allowed).token(&token).on(&server.state).await;
    assert_eq!(grant.status, StatusCode::OK, "{}", grant.body);
    assert_eq!(grant.headers["cache-control"], "private, no-store");
    assert_eq!(grant.body["title"], "movie:100");
    assert_eq!(grant.body["url"], url);
    assert_eq!(grant.body["total_bytes"], 8192);
    assert_eq!(grant.body["sha256"], digest);
    assert_eq!(grant.body["expires_at_ms"], expiry);
    let profiles = get("/v1/profiles").token(&token).on(&server.state).await;
    let profiles = profiles.body["profiles"].as_array().unwrap();
    assert_eq!(
        grant.body["profile_id"],
        profiles.iter().find(|p| p["kids"] == false).unwrap()["id"]
    );

    let kids = profiles.iter().find(|p| p["kids"] == true).unwrap()["id"]
        .as_str()
        .unwrap();
    let switched = call(Method::POST, &format!("/v1/profiles/{kids}/enter"))
        .token(&token)
        .json(json!({}))
        .on(&server.state)
        .await;
    assert_eq!(switched.status, StatusCode::OK);
    assert_eq!(
        request(allowed)
            .token(&token)
            .on(&server.state)
            .await
            .status,
        StatusCode::NOT_FOUND
    );

    let new_token = enter(&server, false).await;
    let answer = play("movie:100").token(&new_token).on(&server.state).await;
    let new_path = format!(
        "/v1/play/{}/download",
        answer.body["play_id"].as_str().unwrap()
    );
    let id = answer.body["attempts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["url"] == url)
        .unwrap()["id"]
        .as_str()
        .unwrap();
    server.clock.advance_ms(600_000);
    let expired = call(Method::POST, &new_path)
        .json(json!({"attempt_id":id}))
        .token(&new_token)
        .on(&server.state)
        .await;
    assert_eq!(expired.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_download_is_offered_and_granted_by_one_rule() {
    use server_play::{HttpFinder, OpenFilms};

    let row = |title: &str, file: &str, every: bool, verified: bool| {
        json!({"title":title, "url":format!("https://media.example/{file}.mp4"), "kind":"file",
               "licence":"CC0", "every_episode":every, "verified":verified,
               "download":{"total_bytes":8192, "sha256":"a".repeat(64),
                           "expires_at_ms":common::START_MS + 600_000}})
    };
    let films = OpenFilms::from_json(
        &json!([
            row("movie:100", "film", false, false),
            row("tv:102", "series", true, false),
            row("tv:105", "whole", false, false),
            row("movie:106", "family", false, false),
            row("movie:118", "vouched", false, true),
            {"title":"movie:103", "url":"https://media.example/watch.mp4", "kind":"file", "licence":"CC0"}
        ])
        .to_string(),
    )
    .unwrap();
    let server = harness_play(Arc::new(
        HttpFinder::new(&[], "").unwrap().with_open_films(films),
    ));
    let token = enter(&server, false).await;
    let kids = enter(&server, true).await;
    let offer = async |title: &str, token: &str| {
        get(&format!("/v1/titles/{}/download", title.replace(':', "/")))
            .token(token)
            .on(&server.state)
            .await
    };
    let ask = async |body: serde_json::Value, token: &str| {
        call(Method::POST, "/v1/downloads")
            .token(token)
            .json(body)
            .on(&server.state)
            .await
    };

    // What is offered is granted, and what is not offered is not.
    let film = offer("movie:100", &token).await;
    assert_eq!(film.status, StatusCode::OK, "{}", film.body);
    assert_eq!(film.body["total_bytes"], 8192);
    assert_eq!(film.headers["cache-control"], "private, no-store");
    let grant = ask(json!({"title":"movie:100"}), &token).await;
    assert_eq!(grant.status, StatusCode::OK, "{}", grant.body);
    assert_eq!(grant.body["url"], "https://media.example/film.mp4");
    assert_eq!(grant.headers["cache-control"], "private, no-store");

    let series = offer("tv:102", &token).await;
    assert_eq!(series.body["total_bytes"], 8192);
    let episode = json!({"season":1, "episode":2});
    let grant = ask(json!({"title":"tv:102", "episode":episode}), &token).await;
    assert_eq!(grant.status, StatusCode::OK, "{}", grant.body);
    assert_eq!(grant.body["episode"], episode);
    // A series is asked for by the episode.
    assert_eq!(
        ask(json!({"title":"tv:102"}), &token).await.status,
        StatusCode::BAD_REQUEST
    );

    // A file that stands for the series and not its episodes, and one that is only for watching.
    for (title, body) in [
        ("tv:105", json!({"title":"tv:105", "episode":episode})),
        ("movie:103", json!({"title":"movie:103"})),
    ] {
        let none = offer(title, &token).await;
        assert_eq!(none.status, StatusCode::OK, "{title} {}", none.body);
        assert!(none.body.get("total_bytes").is_none(), "{title}");
        assert_eq!(ask(body, &token).await.status, StatusCode::NOT_FOUND);
    }

    // A Kids profile is refused a title it may not see, and a file nobody vouched for.
    assert_ne!(offer("movie:100", &kids).await.status, StatusCode::OK);
    assert_ne!(
        ask(json!({"title":"movie:100"}), &kids).await.status,
        StatusCode::OK
    );
    let unvouched = offer("movie:106", &kids).await;
    assert_eq!(unvouched.status, StatusCode::OK, "{}", unvouched.body);
    assert!(unvouched.body.get("total_bytes").is_none());
    assert_eq!(
        ask(json!({"title":"movie:106"}), &kids).await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(offer("movie:118", &kids).await.body["total_bytes"], 8192);
    assert_eq!(
        ask(json!({"title":"movie:118"}), &kids).await.status,
        StatusCode::OK
    );

    // No visitor, and nothing past the end date.
    let nobody = get("/v1/titles/movie/100/download").on(&server.state).await;
    assert_eq!(nobody.status, StatusCode::UNAUTHORIZED);
    server.clock.advance_ms(600_000);
    let late = offer("movie:100", &token).await;
    assert!(late.body.get("total_bytes").is_none(), "{}", late.body);
    assert_eq!(
        ask(json!({"title":"movie:100"}), &token).await.status,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn visitor_mode_allows_play_more_marks_events_and_subtitles_while_preserving_tier_and_isolation()
 {
    // Default (`ACCOUNTS_REQUIRED=true`) still rejects unauthenticated playback with 401.
    let closed_finder = Arc::new(MemoryFinder::answering(found(&[
        "https://host.example/closed.m3u8",
    ])));
    let closed = harness_play(closed_finder);
    assert_eq!(
        play("movie:100").on(&closed.state).await.status,
        StatusCode::UNAUTHORIZED
    );

    // Visitor mode (`ACCOUNTS_REQUIRED=false`, `VISITOR_TIER=15`) allows full playback flow.
    let finder = Arc::new(MemoryFinder::answering(FindAnswer {
        outcome: FindOutcome::Partial,
        sources: vec![source("https://host.example/visitor-early.m3u8")],
        job: Some(String::from("visitor-job-1")),
    }));
    finder.push_rest(found(&["https://host.example/visitor-late.m3u8"]));
    finder.push(found(&["https://host.example/visitor-tv.m3u8"]));
    finder.push(found(&["https://host.example/member-film.m3u8"]));
    let mut server = harness_play_with(
        finder.clone(),
        &[("ACCOUNTS_REQUIRED", "false"), ("VISITOR_TIER", "15")],
    );
    with_subtitles(
        &mut server,
        vec![(file("sub-visitor-en", "en", false), srt(20))],
    );

    // Visitor plays a film within tier 15.
    let film = play("movie:100").on(&server.state).await;
    assert_eq!(film.status, StatusCode::OK, "{}", film.body);
    let visitor_play_id = film.body["play_id"].as_str().unwrap().to_owned();
    assert_eq!(film.body["start_at_ms"], 0);
    assert_eq!(film.body["more"], true);

    // Visitor follows up with /more, /events, /subtitles, and /subtitles/{file}.
    let more = call(Method::POST, &format!("/v1/play/{visitor_play_id}/more"))
        .on(&server.state)
        .await;
    assert_eq!(more.status, StatusCode::OK, "{}", more.body);
    assert_eq!(
        more.body["attempts"][0]["url"],
        "https://host.example/visitor-late.m3u8"
    );

    let ev = call(Method::POST, &format!("/v1/play/{visitor_play_id}/events"))
        .json(json!({ "events": [] }))
        .on(&server.state)
        .await;
    assert_eq!(ev.status, StatusCode::OK, "{}", ev.body);

    let sub_list = get("/v1/subtitles?title=movie:100").on(&server.state).await;
    assert_eq!(sub_list.status, StatusCode::OK, "{}", sub_list.body);
    let file_id = sub_list.body["languages"][0]["files"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let sub_body = get(&format!("/v1/subtitles/{file_id}"))
        .on(&server.state)
        .await;
    assert_eq!(sub_body.status, StatusCode::OK, "{}", sub_body.body);

    // Downloads remain strictly profile-bound (401 for visitors).
    let attempt_id = film.body["attempts"][0]["id"].as_str().unwrap();
    let dl = call(
        Method::POST,
        &format!("/v1/play/{visitor_play_id}/download"),
    )
    .json(json!({ "attempt_id": attempt_id }))
    .on(&server.state)
    .await;
    assert_eq!(dl.status, StatusCode::UNAUTHORIZED);

    // Sample TV shows beyond special::SHARED_ID now have real Season 1 episodes and next_episode.
    let tv_play = call(Method::POST, "/v1/play")
        .json(json!({ "title": "tv:102", "episode": { "season": 1, "episode": 1 } }))
        .on(&server.state)
        .await;
    assert_eq!(tv_play.status, StatusCode::OK, "{}", tv_play.body);
    assert_eq!(
        tv_play.body["next_episode"],
        json!({ "season": 1, "episode": 2 })
    );
    let tv_play_id = tv_play.body["play_id"].as_str().unwrap().to_owned();
    let marks = call(Method::POST, &format!("/v1/play/{tv_play_id}/marks"))
        .json(json!({
            "attempt": tv_play.body["attempts"][0]["id"],
            "duration_ms": 2_400_000,
            "delay_ms": 0
        }))
        .on(&server.state)
        .await;
    assert_eq!(marks.status, StatusCode::OK, "{}", marks.body);

    // Visitor is STILL blocked by tier rules (adult film -> 403, no finder call).
    let seen_before = finder.seen.lock().unwrap().len();
    let adult = play(&format!("movie:{}", special::ADULT_FLAG))
        .on(&server.state)
        .await;
    assert_eq!(adult.status, StatusCode::FORBIDDEN);
    assert_eq!(finder.seen.lock().unwrap().len(), seen_before);

    // Cross-owner isolation: a signed-in member cannot use a visitor's play_id and vice versa.
    let token = enter(&server, false).await;
    assert_eq!(
        call(Method::POST, &format!("/v1/play/{visitor_play_id}/events"))
            .token(&token)
            .json(json!({ "events": [] }))
            .on(&server.state)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    let member_play = play("movie:100").token(&token).on(&server.state).await;
    let member_play_id = member_play.body["play_id"].as_str().unwrap();
    assert_eq!(
        call(Method::POST, &format!("/v1/play/{member_play_id}/events"))
            .json(json!({ "events": [] }))
            .on(&server.state)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
}

/// A grown up profile of the account that is not the main one, entered. It may become a Kids one.
async fn enter_another(server: &Harness) -> (String, String) {
    let token = enter(server, false).await;
    let made = call(Method::POST, "/v1/profiles")
        .token(&token)
        .json(json!({"name": "Tom", "kids": false}))
        .on(&server.state)
        .await;
    let id = made.body["id"].as_str().unwrap().to_owned();
    let entered = call(Method::POST, &format!("/v1/profiles/{id}/enter"))
        .token(&token)
        .json(json!({}))
        .on(&server.state)
        .await;
    assert_eq!(entered.status, StatusCode::OK, "{}", entered.body);
    (id, token)
}

async fn make_kids(server: &Harness, id: &str, token: &str) {
    let made = call(Method::PATCH, &format!("/v1/profiles/{id}"))
        .token(token)
        .json(json!({"kids": true}))
        .on(&server.state)
        .await;
    assert_eq!(made.status, StatusCode::OK, "{}", made.body);
}

/// A play is opened under the rules of a grown up. The same profile in a Kids profile's place gets
/// nothing more out of it, though the title itself is a family one.
#[tokio::test]
async fn a_profile_made_a_kids_one_in_the_middle_of_a_play_gets_no_unverified_source() {
    let finder = Arc::new(MemoryFinder::answering(FindAnswer {
        outcome: FindOutcome::Partial,
        sources: vec![source("https://host.example/1.m3u8")],
        job: Some(String::from("job-1")),
    }));
    let mut late = found(&["https://host.example/unverified.m3u8"]);
    late.sources[0].verified = false;
    finder.push_rest(late);
    let server = harness_play(finder);
    let (id, token) = enter_another(&server).await;
    let answer = play("movie:106").token(&token).on(&server.state).await;
    assert_eq!(answer.body["more"], true, "{}", answer.body);
    make_kids(&server, &id, &token).await;
    let path = format!("/v1/play/{}/more", answer.body["play_id"].as_str().unwrap());
    let more = call(Method::POST, &path)
        .token(&token)
        .on(&server.state)
        .await;
    assert_eq!(more.status, StatusCode::FORBIDDEN, "{}", more.body);
}

#[tokio::test]
async fn a_profile_made_a_kids_one_in_the_middle_of_a_play_is_granted_no_file() {
    use server_play::{HttpFinder, OpenFilms};
    let films = OpenFilms::from_json(
        &json!([{
            "title": "movie:106", "url": "https://media.example/family.mp4", "kind": "file",
            "licence": "CC0", "download": {
                "total_bytes": 8192, "sha256": "a".repeat(64),
                "expires_at_ms": common::START_MS + 600_000,
            },
        }])
        .to_string(),
    )
    .unwrap();
    let finder = HttpFinder::new(&[], "").unwrap().with_open_films(films);
    let server = harness_play(Arc::new(finder));
    let (id, token) = enter_another(&server).await;
    let answer = play("movie:106").token(&token).on(&server.state).await;
    let attempt = &answer.body["attempts"][0]["id"];
    let path = format!(
        "/v1/play/{}/download",
        answer.body["play_id"].as_str().unwrap()
    );
    let ask = || {
        call(Method::POST, &path)
            .token(&token)
            .json(json!({ "attempt_id": attempt }))
    };
    assert_eq!(ask().on(&server.state).await.status, StatusCode::OK);
    make_kids(&server, &id, &token).await;
    let refused = ask().on(&server.state).await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN, "{}", refused.body);
}
