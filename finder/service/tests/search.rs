//! The finder's promises, with scripted providers and real waiting.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use contract::EpisodeRef;
use contract::finder::{FindAnswer, FindOutcome, FindRequest, FinderHealth, FoundSource};
use contract::hello::ServiceState;
use contract::play::AttemptKind;
use contract_proto::convert::{PROTOBUF_MEDIA_TYPE, ProtoWire};
use finder_service::{Failed, Finder, Provider, Settings, router};
use http_body_util::BodyExt;
use tower::ServiceExt;

struct Scripted {
    name: &'static str,
    after: Duration,
    url: Option<&'static str>,
    fails: bool,
    calls: AtomicU32,
}

impl Scripted {
    fn new(name: &'static str, after_ms: u64, url: Option<&'static str>) -> Arc<Self> {
        Arc::new(Self {
            name,
            after: Duration::from_millis(after_ms),
            url,
            fails: false,
            calls: AtomicU32::new(0),
        })
    }

    fn failing(name: &'static str) -> Arc<Self> {
        Arc::new(Self {
            name,
            after: Duration::ZERO,
            url: None,
            fails: true,
            calls: AtomicU32::new(0),
        })
    }
}

#[async_trait]
impl Provider for Scripted {
    fn name(&self) -> &str {
        self.name
    }

    async fn find(&self, _: &FindRequest) -> Result<Vec<FoundSource>, Failed> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        tokio::time::sleep(self.after).await;
        if self.fails {
            return Err(Failed(String::from("scripted")));
        }
        Ok(self.url.into_iter().map(source).collect())
    }
}

fn source(url: &str) -> FoundSource {
    FoundSource {
        url: url.to_owned(),
        kind: AttemptKind::Hls,
        group: String::from("g"),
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

fn ask(budget_ms: u32) -> FindRequest {
    serde_json::from_value(serde_json::json!({
        "title": "movie:7", "name": "A Film", "budget_ms": budget_ms,
    }))
    .expect("a request")
}

fn settings() -> Settings {
    Settings {
        tokens: vec![String::from("right")],
        provider_deadline: Duration::from_millis(400),
        grace: Duration::from_millis(60),
        job_keep: Duration::from_secs(5),
        ..Settings::default()
    }
}

fn finder(providers: Vec<Arc<dyn Provider>>) -> Finder {
    Finder::new(settings(), providers)
}

#[tokio::test]
async fn all_providers_are_heard_when_they_are_quick() {
    let finder = finder(vec![
        Scripted::new("a", 0, Some("https://a.test/1")),
        Scripted::new("b", 10, Some("https://b.test/1")),
    ]);
    let answer = finder.find(&ask(300)).await;
    assert_eq!(answer.outcome, FindOutcome::Found);
    assert_eq!(answer.sources.len(), 2);
    assert_eq!(answer.job, None);
}

#[tokio::test]
async fn the_same_link_from_two_providers_counts_once() {
    let finder = finder(vec![
        Scripted::new("a", 0, Some("https://same.test/1")),
        Scripted::new("b", 0, Some("https://same.test/1")),
    ]);
    assert_eq!(finder.find(&ask(300)).await.sources.len(), 1);
}

#[tokio::test]
async fn a_slow_provider_does_not_hold_a_found_title_back() {
    let finder = finder(vec![
        Scripted::new("quick", 0, Some("https://a.test/1")),
        Scripted::new("slow", 300, Some("https://b.test/1")),
    ]);
    let began = Instant::now();
    let answer = finder.find(&ask(5000)).await;
    assert!(
        began.elapsed() < Duration::from_millis(250),
        "{:?}",
        began.elapsed()
    );
    assert_eq!(answer.outcome, FindOutcome::Partial);
    assert_eq!(answer.sources.len(), 1);
    assert!(answer.job.is_some());
}

#[tokio::test]
async fn the_budget_ends_a_search_with_nothing_yet() {
    let finder = finder(vec![Scripted::new("slow", 300, Some("https://a.test/1"))]);
    let answer = finder.find(&ask(30)).await;
    assert_eq!(answer.outcome, FindOutcome::Pending);
    assert!(answer.job.is_some());
}

#[tokio::test]
async fn a_hung_provider_is_cut_at_its_deadline() {
    let finder = finder(vec![Scripted::new(
        "hung",
        60_000,
        Some("https://a.test/1"),
    )]);
    let began = Instant::now();
    let answer = finder.find(&ask(60_000)).await;
    assert!(
        began.elapsed() < Duration::from_millis(800),
        "{:?}",
        began.elapsed()
    );
    assert_eq!(answer.outcome, FindOutcome::NotFound);
}

struct Panics;

#[async_trait]
impl Provider for Panics {
    fn name(&self) -> &str {
        "panics"
    }

    async fn find(&self, _: &FindRequest) -> Result<Vec<FoundSource>, Failed> {
        panic!("a page it could not read");
    }
}

#[tokio::test]
async fn a_provider_that_panics_is_one_failure_and_the_search_ends() {
    let finder = finder(vec![
        Arc::new(Panics),
        Scripted::new("good", 0, Some("https://a.test/1")),
    ]);
    let answer = finder.find(&ask(5000)).await;
    assert_eq!(answer.outcome, FindOutcome::Found);
    assert_eq!(answer.job, None);
}

#[tokio::test]
async fn two_viewers_share_one_search() {
    let slow = Scripted::new("slow", 100, Some("https://a.test/1"));
    let finder = finder(vec![slow.clone()]);
    let request = ask(500);
    let (first, second) = tokio::join!(finder.find(&request), finder.find(&request));
    assert_eq!(first.sources.len(), 1);
    assert_eq!(second.sources.len(), 1);
    assert_eq!(slow.calls.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn a_finished_search_is_not_reused() {
    let quick = Scripted::new("quick", 0, Some("https://a.test/1"));
    let finder = finder(vec![quick.clone()]);
    finder.find(&ask(300)).await;
    finder.find(&ask(300)).await;
    assert_eq!(quick.calls.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn a_failing_provider_rests_and_the_others_carry_on() {
    let bad = Scripted::failing("bad");
    let good = Scripted::new("good", 0, Some("https://a.test/1"));
    let finder = finder(vec![bad.clone(), good.clone()]);
    for _ in 0..7 {
        assert_eq!(finder.find(&ask(300)).await.sources.len(), 1);
    }
    assert_eq!(bad.calls.load(Ordering::SeqCst), 5);
    assert_eq!(good.calls.load(Ordering::SeqCst), 7);
}

fn asking(req: &FindRequest, token: Option<&str>) -> Request<Body> {
    let mut request = Request::post("/v1/find")
        .header(header::CONTENT_TYPE, PROTOBUF_MEDIA_TYPE)
        .header(header::ACCEPT, PROTOBUF_MEDIA_TYPE);
    if let Some(token) = token {
        request = request.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    request
        .body(Body::from(req.encode_proto().expect("proto")))
        .expect("a request")
}

async fn body<T: ProtoWire>(answer: axum::response::Response) -> T {
    let bytes = answer
        .into_body()
        .collect()
        .await
        .expect("a body")
        .to_bytes();
    T::decode_proto(&bytes).expect("protobuf")
}

#[tokio::test]
async fn the_routes_check_the_token_and_read_the_rest_by_job() {
    let quick = Scripted::new("quick", 0, Some("https://a.test/1"));
    let slow = Scripted::new("slow", 150, Some("https://b.test/1"));
    let app = router(Arc::new(finder(vec![quick, slow])));
    let req = ask(5000);

    let wrong = app.clone().oneshot(asking(&req, Some("wrong"))).await;
    assert_eq!(wrong.expect("answers").status(), StatusCode::UNAUTHORIZED);

    let first = app.clone().oneshot(asking(&req, Some("right"))).await;
    let first: FindAnswer = body(first.expect("answers")).await;
    let job = first.job.expect("a job");

    tokio::time::sleep(Duration::from_millis(200)).await;
    let rest = Request::get(format!("/v1/find/{job}"))
        .header(header::AUTHORIZATION, "Bearer right")
        .body(Body::empty())
        .expect("a request");
    let rest: FindAnswer = body(app.clone().oneshot(rest).await.expect("answers")).await;
    assert_eq!(rest.outcome, FindOutcome::Found);
    assert_eq!(rest.sources.len(), 2);

    let health = Request::get("/v1/health")
        .body(Body::empty())
        .expect("a request");
    let health: FinderHealth = body(app.oneshot(health).await.expect("answers")).await;
    assert_eq!(health.state, ServiceState::Ready);
}

#[tokio::test]
async fn with_no_token_set_finding_is_off_and_health_says_so() {
    let mut off = settings();
    off.tokens.clear();
    let app = router(Arc::new(Finder::new(
        off,
        vec![Scripted::new("a", 0, Some("https://a.test/1"))],
    )));
    let req = ask(100);
    let answer = app.clone().oneshot(asking(&req, Some("any"))).await;
    assert_eq!(
        answer.expect("answers").status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
    let health = Request::get("/v1/health")
        .body(Body::empty())
        .expect("a request");
    let health: FinderHealth = body(app.oneshot(health).await.expect("answers")).await;
    assert_eq!(health.state, ServiceState::Degraded);
}

/// The fixtures the Rust contract, the core and the Roku mirror all read. A source shape or an
/// answer the published bytes already carry is read from them here rather than invented again.
const FOUND: &str =
    include_str!("../../../platform/contract/fixtures/2026-11-05/valid/FindAnswer.found.json");
const NOT_FOUND: &str =
    include_str!("../../../platform/contract/fixtures/2026-11-05/valid/FindAnswer.not_found.json");
const PUBLISHED_REQUEST: &str =
    include_str!("../../../platform/contract/fixtures/2026-11-05/valid/FindRequest.basic.json");
const PUBLISHED_HEALTH: &str =
    include_str!("../../../platform/contract/fixtures/2026-11-05/valid/FinderHealth.basic.json");

/// A provider that answers with the sources of a published answer, whatever it is asked.
struct Published(Vec<FoundSource>);

#[async_trait]
impl Provider for Published {
    fn name(&self) -> &str {
        "published"
    }

    async fn find(&self, _: &FindRequest) -> Result<Vec<FoundSource>, Failed> {
        Ok(self.0.clone())
    }
}

fn as_json<T: serde::Serialize>(value: &T) -> serde_json::Value {
    serde_json::to_value(value).expect("json")
}

/// A budget wide enough that a loaded machine cannot turn a finished search into a pending one.
/// What is being proved here is what a source looks like coming out, not how fast it got there,
/// and the wait ends the moment the provider is done whatever this number says.
const UNHURRIED: u32 = 10_000;

#[tokio::test]
async fn a_source_from_the_published_bytes_comes_back_as_it_went_in() {
    let published: FindAnswer = serde_json::from_str(FOUND).expect("the fixture");
    let finder = finder(vec![Arc::new(Published(published.sources.clone()))]);
    let answer = finder.find(&ask(UNHURRIED)).await;
    assert_eq!(answer.outcome, FindOutcome::Found);
    // Every fact the fixture carries, including the headers and the height a player needs, is
    // handed on untouched: this service adds nothing to a source and takes nothing away.
    assert_eq!(
        as_json(&answer),
        serde_json::from_str::<serde_json::Value>(FOUND).expect("json")
    );
}

#[tokio::test]
async fn a_provider_that_holds_nothing_gives_the_published_not_found() {
    let finder = finder(vec![Arc::new(Published(Vec::new()))]);
    let answer = finder.find(&ask(UNHURRIED)).await;
    assert_eq!(
        as_json(&answer),
        serde_json::from_str::<serde_json::Value>(NOT_FOUND).expect("json")
    );
}

/// A provider that writes down the episode it was asked for, so a test can prove which search a
/// request joined.
#[derive(Default)]
struct Asked(Mutex<Vec<Option<EpisodeRef>>>);

#[async_trait]
impl Provider for Asked {
    fn name(&self) -> &str {
        "asked"
    }

    async fn find(&self, request: &FindRequest) -> Result<Vec<FoundSource>, Failed> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(request.episode.clone());
        tokio::time::sleep(Duration::from_millis(80)).await;
        Ok(vec![source("https://a.test/1")])
    }
}

/// Two viewers share one search, and an episode is part of what makes a search the same one.
/// Keyed on the title alone, the published request below would have been handed the sources of
/// whichever episode of that series was already running.
#[tokio::test]
async fn the_published_episode_request_does_not_join_another_episode_s_search() {
    let asked = Arc::new(Asked::default());
    let apart = finder(vec![asked.clone()]);
    let third: FindRequest = serde_json::from_str(PUBLISHED_REQUEST).expect("the fixture");
    assert_eq!(
        third.episode.as_ref().map(|e| e.episode),
        Some(3),
        "the published request names episode three"
    );
    let mut first = third.clone();
    first.episode = third
        .episode
        .clone()
        .map(|e| EpisodeRef { episode: 1, ..e });

    let (a, b) = tokio::join!(apart.find(&first), apart.find(&third));
    assert_eq!(a.outcome, FindOutcome::Found);
    assert_eq!(b.outcome, FindOutcome::Found);
    let seen = asked
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    assert_eq!(seen.len(), 2, "two episodes are two searches: {seen:?}");

    // The same episode twice while one is still running is one search, which is the sharing the
    // key is for.
    let again = Arc::new(Asked::default());
    let shared = finder(vec![again.clone()]);
    let (_, _) = tokio::join!(shared.find(&third), shared.find(&third));
    assert_eq!(
        again.0.lock().unwrap_or_else(PoisonError::into_inner).len(),
        1
    );
}

/// What a viewer gets when no source answers at all. A finder that cannot look must not say the
/// title does not exist: the server reads not found as a four hundred and four and the television
/// draws a dead end, while nothing answering is a five hundred and three with a retry.
#[tokio::test]
async fn with_every_provider_resting_the_answer_is_not_a_not_found() {
    let bad = Scripted::failing("bad");
    let app = router(Arc::new(finder(vec![bad.clone()])));
    let req = ask(300);

    // Five failures in a row are what rests a provider, and until then it is still asked.
    for _ in 0..5 {
        let answer = app
            .clone()
            .oneshot(asking(&req, Some("right")))
            .await
            .expect("answers");
        assert_eq!(answer.status(), StatusCode::OK);
        let answer: FindAnswer = body(answer).await;
        assert_eq!(
            answer.outcome,
            FindOutcome::NotFound,
            "a working provider held nothing"
        );
    }
    assert_eq!(bad.calls.load(Ordering::SeqCst), 5);

    let dark = app
        .clone()
        .oneshot(asking(&req, Some("right")))
        .await
        .expect("answers");
    assert_eq!(dark.status(), StatusCode::SERVICE_UNAVAILABLE);
    let bytes = dark.into_body().collect().await.expect("a body").to_bytes();
    let why = String::from_utf8_lossy(&bytes).into_owned();
    assert!(
        why.contains("resting"),
        "the reason names what happened: {why}"
    );
    // Nothing was asked, which is the whole point of resting.
    assert_eq!(bad.calls.load(Ordering::SeqCst), 5);

    let health = Request::get("/v1/health")
        .body(Body::empty())
        .expect("a request");
    let health: FinderHealth = body(app.oneshot(health).await.expect("answers")).await;
    assert_eq!(health.state, ServiceState::Degraded);
}

#[tokio::test]
async fn a_finder_with_no_providers_says_so_rather_than_not_found() {
    let app = router(Arc::new(finder(Vec::new())));
    let req = ask(300);
    let answer = app
        .clone()
        .oneshot(asking(&req, Some("right")))
        .await
        .expect("answers");
    assert_eq!(answer.status(), StatusCode::SERVICE_UNAVAILABLE);
    let bytes = answer
        .into_body()
        .collect()
        .await
        .expect("a body")
        .to_bytes();
    assert!(String::from_utf8_lossy(&bytes).contains("no providers"));

    // The published health shape, with this build's own state.
    let health = Request::get("/v1/health")
        .body(Body::empty())
        .expect("a request");
    let health: FinderHealth = body(app.oneshot(health).await.expect("answers")).await;
    let published: FinderHealth = serde_json::from_str(PUBLISHED_HEALTH).expect("the fixture");
    assert_eq!(
        published.state,
        ServiceState::Ready,
        "the published health is a finder that can look"
    );
    assert_eq!(health.state, ServiceState::Degraded);
}

/// A job names a run that already asked, so its sources outlive the providers going down. Reading
/// one must not be refused the way a new search is, or a partial answer is lost at the moment the
/// viewer most needs it.
#[tokio::test]
async fn a_job_is_read_by_its_own_rule_when_the_finder_has_gone_dark() {
    let app = router(Arc::new(finder(Vec::new())));
    let rest = Request::get("/v1/find/nothing-was-ever-started")
        .header(header::AUTHORIZATION, "Bearer right")
        .body(Body::empty())
        .expect("a request");
    let answer = app.oneshot(rest).await.expect("answers");
    assert_eq!(
        answer.status(),
        StatusCode::NOT_FOUND,
        "the job route answers about jobs"
    );
}

#[tokio::test]
async fn cached_positive_and_genuine_not_found_avoid_repeat_provider_calls() {
    let hit = Scripted::new("hit", 0, Some("https://cached.test/stream.m3u8"));
    let mut cfg = settings();
    cfg.cache_ttl = Duration::from_secs(60);
    cfg.negative_cache_ttl = Duration::from_secs(60);
    let f = Finder::new(cfg.clone(), vec![hit.clone()]);
    assert_eq!(f.find(&ask(300)).await.outcome, FindOutcome::Found);
    assert_eq!(f.find(&ask(300)).await.outcome, FindOutcome::Found);
    assert_eq!(
        hit.calls.load(Ordering::SeqCst),
        1,
        "second call served from cache"
    );

    // Genuine Ok([]) is negative-cached, whereas provider errors are NOT negative-cached.
    let miss = Scripted::new("miss", 0, None);
    let f_miss = Finder::new(cfg.clone(), vec![miss.clone()]);
    assert_eq!(f_miss.find(&ask(300)).await.outcome, FindOutcome::NotFound);
    assert_eq!(f_miss.find(&ask(300)).await.outcome, FindOutcome::NotFound);
    assert_eq!(miss.calls.load(Ordering::SeqCst), 1, "genuine miss cached");

    let err = Scripted::failing("err");
    let f_err = Finder::new(cfg, vec![err.clone()]);
    assert_eq!(f_err.find(&ask(300)).await.outcome, FindOutcome::NotFound);
    assert_eq!(f_err.find(&ask(300)).await.outcome, FindOutcome::NotFound);
    assert_eq!(
        err.calls.load(Ordering::SeqCst),
        2,
        "errors must not poison negative cache"
    );
}

#[tokio::test]
async fn canonical_url_dedup_merges_tracking_variants_and_keeps_richer_source() {
    struct Fixed(&'static str, FoundSource);
    #[async_trait]
    impl Provider for Fixed {
        fn name(&self) -> &str {
            self.0
        }
        async fn find(&self, _: &FindRequest) -> Result<Vec<FoundSource>, Failed> {
            Ok(vec![self.1.clone()])
        }
    }

    let mut plain = source("https://CDN.Example:443/v/master.m3u8?b=2&utm_source=x&a=1");
    plain.verified = false;
    plain.height = Some(720);

    let mut rich = source("https://cdn.example/v/master.m3u8?b=2&a=1");
    rich.verified = true;
    rich.height = Some(1080);

    let f = finder(vec![
        Arc::new(Fixed("p1", plain)),
        Arc::new(Fixed("p2", rich)),
    ]);
    let answer = f.find(&ask(500)).await;
    assert_eq!(answer.sources.len(), 1);
    assert!(answer.sources[0].verified);
    assert_eq!(answer.sources[0].height, Some(1080));
}

#[tokio::test]
async fn rate_limited_provider_rests_immediately_and_reports_slot_health() {
    struct RateLimited(AtomicU32);
    #[async_trait]
    impl Provider for RateLimited {
        fn name(&self) -> &str {
            "limited"
        }
        async fn find(&self, _: &FindRequest) -> Result<Vec<FoundSource>, Failed> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Err(Failed::rate_limited(Duration::from_secs(30)))
        }
    }

    let rl = Arc::new(RateLimited(AtomicU32::new(0)));
    let good = Scripted::new("good", 0, Some("https://ok.test/1.m3u8"));
    let app = router(Arc::new(finder(vec![rl.clone(), good])));
    let req = ask(300);

    // First call triggers 429 -> rests immediately (no waiting for 5 failures).
    let r1 = app
        .clone()
        .oneshot(asking(&req, Some("right")))
        .await
        .expect("answers");
    assert_eq!(r1.status(), StatusCode::OK);
    let r2 = app
        .clone()
        .oneshot(asking(&req, Some("right")))
        .await
        .expect("answers");
    assert_eq!(r2.status(), StatusCode::OK);
    assert_eq!(rl.0.load(Ordering::SeqCst), 1, "rested after single 429");

    let health: FinderHealth = body(
        app.oneshot(Request::get("/v1/health").body(Body::empty()).expect("req"))
            .await
            .expect("answers"),
    )
    .await;
    assert_eq!(health.state, ServiceState::Ready);
    assert_eq!(health.slots.len(), 2);
    let limited_slot = health
        .slots
        .iter()
        .find(|s| s.name == "limited")
        .expect("limited slot");
    assert_eq!(limited_slot.state, ServiceState::Degraded);
    assert!(limited_slot.resting_remaining_s.unwrap_or(0) >= 1);
}

#[tokio::test]
async fn half_open_probe_admits_one_request_and_recovers_on_success() {
    struct Flaky {
        fail_first: AtomicU32,
        calls: AtomicU32,
    }
    #[async_trait]
    impl Provider for Flaky {
        fn name(&self) -> &str {
            "flaky"
        }
        async fn find(&self, _: &FindRequest) -> Result<Vec<FoundSource>, Failed> {
            let n = self.calls.fetch_add(1, Ordering::SeqCst);
            if n < self.fail_first.load(Ordering::SeqCst) {
                return Err(Failed(String::from("boom")));
            }
            tokio::time::sleep(Duration::from_millis(40)).await;
            Ok(vec![source("https://recovered.test/1.m3u8")])
        }
    }

    let flaky = Arc::new(Flaky {
        fail_first: AtomicU32::new(1),
        calls: AtomicU32::new(0),
    });
    let mut cfg = settings();
    cfg.failures_to_rest = 1;
    cfg.rest = Duration::from_millis(60);
    let f = Finder::new(cfg, vec![flaky.clone()]);

    // 1st call fails -> opens circuit for 60ms.
    assert_eq!(f.find(&ask(300)).await.outcome, FindOutcome::NotFound);
    assert!(f.dark().is_some());

    // Wait for rest to expire -> enters half-open.
    tokio::time::sleep(Duration::from_millis(80)).await;
    assert!(f.dark().is_none());

    // Two distinct titles concurrently while half-open: only ONE probe admitted.
    let req1 = ask(300);
    let mut req2 = ask(300);
    req2.title = contract::TitleKey::parse("movie:99").expect("title");
    let (a, b) = tokio::join!(f.find(&req1), f.find(&req2));
    assert_eq!(
        flaky.calls.load(Ordering::SeqCst),
        2,
        "only one half-open probe admitted"
    );
    assert!(a.outcome == FindOutcome::Found || b.outcome == FindOutcome::Found);

    // After probe succeeded, circuit is closed again.
    let c = f.find(&req2).await;
    assert_eq!(c.outcome, FindOutcome::Found);
}

#[tokio::test]
async fn enriched_find_request_fields_reach_provider() {
    struct Echo(Mutex<Option<FindRequest>>);
    #[async_trait]
    impl Provider for Echo {
        fn name(&self) -> &str {
            "echo"
        }
        async fn find(&self, req: &FindRequest) -> Result<Vec<FoundSource>, Failed> {
            *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(req.clone());
            Ok(vec![source("https://echo.test/1.m3u8")])
        }
    }

    let echo = Arc::new(Echo(Mutex::new(None)));
    let f = finder(vec![echo.clone()]);
    let req: FindRequest = serde_json::from_value(serde_json::json!({
        "title": "movie:10331",
        "name": "Night of the Living Dead",
        "year": 1968,
        "budget_ms": 1000,
        "imdb_id": "tt0063350",
        "original_language": "en",
        "is_anime": false,
        "other_names": ["Night of the Flesh Eaters"],
        "runtime_min": 96
    }))
    .expect("enriched request");
    assert_eq!(f.find(&req).await.outcome, FindOutcome::Found);
    let seen = echo
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
        .expect("seen");
    assert_eq!(seen.imdb_id.as_deref(), Some("tt0063350"));
    assert_eq!(seen.original_language.as_deref(), Some("en"));
    assert_eq!(seen.is_anime, Some(false));
    assert_eq!(seen.other_names, vec!["Night of the Flesh Eaters"]);
    assert_eq!(seen.runtime_min, Some(96));
}

#[tokio::test]
async fn different_metadata_for_same_title_does_not_collide_in_cache() {
    struct MetadataAware(AtomicU32);
    #[async_trait]
    impl Provider for MetadataAware {
        fn name(&self) -> &str {
            "meta"
        }
        async fn find(&self, req: &FindRequest) -> Result<Vec<FoundSource>, Failed> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(vec![source(&format!(
                "https://meta.test/{}",
                req.imdb_id.as_deref().unwrap_or(&req.name)
            ))])
        }
    }

    let prov = Arc::new(MetadataAware(AtomicU32::new(0)));
    let mut cfg = settings();
    cfg.cache_ttl = Duration::from_secs(60);
    cfg.negative_cache_ttl = Duration::from_secs(60);
    let f = Finder::new(cfg, vec![prov.clone()]);

    let base: FindRequest = serde_json::from_value(serde_json::json!({
        "title": "movie:777",
        "name": "Alpha",
        "year": 2020,
        "budget_ms": 500,
        "imdb_id": "tt0000100",
        "original_language": "en",
        "is_anime": false,
        "other_names": ["Alpha One", "Alpha Two"],
        "runtime_min": 100
    }))
    .unwrap();

    // First call populates cache; same metadata with different budget_ms & reordered other_names hits cache.
    let first = f.find(&base).await;
    assert_eq!(first.sources[0].url, "https://meta.test/tt0000100");
    let mut same_meta_diff_budget = base.clone();
    same_meta_diff_budget.budget_ms = 5000;
    same_meta_diff_budget.imdb_id = Some(" TT0000100 ".to_owned());
    same_meta_diff_budget.other_names = vec!["Alpha Two".to_owned(), "Alpha One".to_owned()];
    let hit = f.find(&same_meta_diff_budget).await;
    assert_eq!(hit.sources[0].url, "https://meta.test/tt0000100");
    assert_eq!(prov.0.load(Ordering::SeqCst), 1);

    // Varying any metadata dimension misses the first entry and invokes the provider again.
    let mut variants = Vec::new();
    let mut v = base.clone();
    v.name = "Beta".to_owned();
    variants.push(v);

    let mut v = base.clone();
    v.year = Some(2021);
    variants.push(v);

    let mut v = base.clone();
    v.imdb_id = Some("tt0000200".to_owned());
    variants.push(v);

    let mut v = base.clone();
    v.original_language = Some("ja".to_owned());
    variants.push(v);

    let mut v = base.clone();
    v.is_anime = Some(true);
    variants.push(v);

    let mut v = base.clone();
    v.runtime_min = Some(24);
    variants.push(v);

    let mut v = base.clone();
    v.other_names = vec!["Gamma".to_owned()];
    variants.push(v);

    for (idx, req) in variants.iter().enumerate() {
        let ans = f.find(req).await;
        assert_eq!(ans.outcome, FindOutcome::Found);
        assert_eq!(prov.0.load(Ordering::SeqCst), (idx as u32) + 2);
    }
}

#[tokio::test]
async fn post_invalidate_evicts_entries_tightens_adaptive_ttl_and_swr_refreshes_in_background() {
    use finder_service::InvalidateReply;

    struct Counting(AtomicU32);
    #[async_trait]
    impl Provider for Counting {
        fn name(&self) -> &str {
            "counting"
        }
        async fn find(&self, _: &FindRequest) -> Result<Vec<FoundSource>, Failed> {
            let n = self.0.fetch_add(1, Ordering::SeqCst) + 1;
            let mut src = source(&format!("https://cdn.example/stream_{n}.mp4?v={n}"));
            src.group = "counting".to_owned();
            Ok(vec![src])
        }
    }

    let prov = Arc::new(Counting(AtomicU32::new(0)));
    let mut cfg = settings();
    cfg.cache_ttl = Duration::from_millis(60);
    cfg.negative_cache_ttl = Duration::from_secs(30);
    cfg.cache_swr = Duration::from_secs(5);
    cfg.adaptive_cache.min_ttl = Duration::from_millis(10);

    let f = Arc::new(Finder::new(cfg, vec![prov.clone()]));
    let app = router(Arc::clone(&f));

    // 1. Populate cache and verify SWR background refresh after primary TTL expires.
    let first = f.find(&ask(300)).await;
    assert_eq!(first.sources[0].url, "https://cdn.example/stream_1.mp4?v=1");
    assert_eq!(prov.0.load(Ordering::SeqCst), 1);

    tokio::time::sleep(Duration::from_millis(80)).await;

    // Stale read returns cached v1 immediately and triggers a background refresh to v2.
    let stale_hit = f.find(&ask(300)).await;
    assert_eq!(
        stale_hit.sources[0].url,
        "https://cdn.example/stream_1.mp4?v=1"
    );
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(prov.0.load(Ordering::SeqCst), 2);

    let refreshed = f.find(&ask(300)).await;
    assert_eq!(
        refreshed.sources[0].url,
        "https://cdn.example/stream_2.mp4?v=2"
    );

    // 2. Unauthorized POST /v1/invalidate is rejected; empty body returns 400.
    let unauth = app
        .clone()
        .oneshot(
            Request::post("/v1/invalidate")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"title":"movie:7"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

    let bad_req = app
        .clone()
        .oneshot(
            Request::post("/v1/invalidate")
                .header(header::AUTHORIZATION, "Bearer right")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from("{}"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_req.status(), StatusCode::BAD_REQUEST);

    // 3. Authorized POST /v1/invalidate evicts entry and tightens provider's adaptive TTL.
    let ttl_before = f.effective_provider_ttl("counting");
    let inv_resp = app
        .clone()
        .oneshot(
            Request::post("/v1/invalidate")
                .header(header::AUTHORIZATION, "Bearer right")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"url":"https://cdn.example/stream_2.mp4?v=2&utm_source=test"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(inv_resp.status(), StatusCode::OK);
    let inv_bytes = http_body_util::BodyExt::collect(inv_resp.into_body())
        .await
        .expect("body")
        .to_bytes();
    let reply: InvalidateReply = serde_json::from_slice(&inv_bytes).expect("invalidate json");
    assert_eq!(reply.evicted, 1);
    assert_eq!(reply.providers_penalized, vec!["counting".to_owned()]);

    let ttl_after = f.effective_provider_ttl("counting");
    assert!(ttl_after < ttl_before, "{ttl_after:?} vs {ttl_before:?}");
    assert_eq!(
        f.provider_stability("counting")
            .unwrap()
            .confirmed_stale_evictions,
        1
    );

    // Next find re-queries the provider rather than returning the evicted URL.
    let after_inv = f.find(&ask(300)).await;
    assert_eq!(
        after_inv.sources[0].url,
        "https://cdn.example/stream_3.mp4?v=3"
    );
    assert_eq!(prov.0.load(Ordering::SeqCst), 3);
}

#[tokio::test]
async fn expired_offers_neither_mask_valid_alternatives_nor_create_negative_cache_hits() {
    let expired = Scripted::new("old", 0, Some("https://old.test/f?Expires=1"));
    let fresh = Scripted::new("live", 0, Some("https://live.test/f"));
    let mut cfg = settings();
    cfg.cache_ttl = Duration::from_secs(300);
    cfg.negative_cache_ttl = Duration::from_secs(60);
    let empty = Finder::new(cfg.clone(), vec![expired.clone()]);
    for _ in 0..2 {
        let answer = empty.find(&ask(300)).await;
        assert_eq!(answer.outcome, FindOutcome::NotFound);
        assert!(answer.sources.is_empty());
    }
    assert_eq!(expired.calls.load(Ordering::SeqCst), 2);
    let mixed = Finder::new(cfg, vec![expired, fresh.clone()]);
    for _ in 0..2 {
        let answer = mixed.find(&ask(300)).await;
        assert_eq!(answer.outcome, FindOutcome::Found);
        assert_eq!(answer.sources.len(), 1);
        assert_eq!(answer.sources[0].url, "https://live.test/f");
    }
    assert_eq!(fresh.calls.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn same_address_with_different_headers_keeps_both_playback_options() {
    struct Contexts;
    #[async_trait]
    impl Provider for Contexts {
        fn name(&self) -> &str {
            "contexts"
        }

        async fn find(&self, _: &FindRequest) -> Result<Vec<FoundSource>, Failed> {
            Ok(["offline", "online", "offline"]
                .into_iter()
                .map(|context| {
                    let mut offer = source("https://same.test/clip");
                    offer
                        .headers
                        .insert("X-Media-Context".into(), context.into());
                    offer
                })
                .collect())
        }
    }

    let answer = finder(vec![Arc::new(Contexts)]).find(&ask(300)).await;
    assert_eq!(answer.sources.len(), 2);
    assert_eq!(answer.sources[0].headers["X-Media-Context"], "offline");
    assert_eq!(answer.sources[1].headers["X-Media-Context"], "online");
}
