//! The finder, reached over a private route with a service token. Tests use a scripted one.

use std::sync::Mutex;
use std::time::Duration;

use async_trait::async_trait;
use contract::finder::{
    FindAnswer, FindOutcome, FindRequest, FinderHealth, FoundSource, SlotHealth,
};
use contract::hello::ServiceState;
use moka::sync::Cache;
use net_guard::{Ask, Guard, Limits};
use thiserror::Error;
use uuid::Uuid;

/// Why a finder gave no answer.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum FinderError {
    #[error("no finder answered")]
    Unavailable,
}

/// Health of one configured finder endpoint.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FinderStatus {
    pub address: String,
    pub build: Option<String>,
    pub state: ServiceState,
    pub slots: Vec<SlotHealth>,
}

/// What play needs from a finder.
#[async_trait]
pub trait Finder: Send + Sync {
    /// Look for sources within the budget in the request.
    async fn find(&self, request: &FindRequest) -> Result<FindAnswer, FinderError>;
    /// The rest of a partial answer.
    async fn rest(&self, job: &str) -> Result<FindAnswer, FinderError>;
    /// Health of each configured finder endpoint.
    async fn health(&self) -> Vec<FinderStatus> {
        Vec::new()
    }
}

/// A finder with answers set by a test.
#[derive(Debug, Default)]
pub struct MemoryFinder {
    answers: Mutex<Vec<FindAnswer>>,
    rest: Mutex<Vec<FindAnswer>>,
    /// Requests seen, so a test can prove none was made.
    pub seen: Mutex<Vec<FindRequest>>,
    /// True makes every call fail.
    pub down: std::sync::atomic::AtomicBool,
    /// True reports degraded/resting provider health without failing calls.
    pub degraded: std::sync::atomic::AtomicBool,
}

impl MemoryFinder {
    /// A finder that gives this answer, then a not found.
    #[must_use]
    pub fn answering(answer: FindAnswer) -> Self {
        let finder = Self::default();
        finder.push(answer);
        finder
    }

    /// Queue an answer for `find`.
    pub fn push(&self, answer: FindAnswer) {
        self.answers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(answer);
    }

    /// Queue an answer for `rest`.
    pub fn push_rest(&self, answer: FindAnswer) {
        self.rest
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(answer);
    }

    fn up(&self) -> Result<(), FinderError> {
        if self.down.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(FinderError::Unavailable);
        }
        Ok(())
    }
}

fn not_found() -> FindAnswer {
    FindAnswer {
        outcome: FindOutcome::NotFound,
        sources: Vec::new(),
        job: None,
    }
}

#[async_trait]
impl Finder for MemoryFinder {
    async fn find(&self, request: &FindRequest) -> Result<FindAnswer, FinderError> {
        self.up()?;
        self.seen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(request.clone());
        let mut answers = self
            .answers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Ok(if answers.is_empty() {
            not_found()
        } else {
            answers.remove(0)
        })
    }

    async fn rest(&self, _: &str) -> Result<FindAnswer, FinderError> {
        self.up()?;
        let mut answers = self
            .rest
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Ok(if answers.is_empty() {
            not_found()
        } else {
            answers.remove(0)
        })
    }

    async fn health(&self) -> Vec<FinderStatus> {
        let state = if self.down.load(std::sync::atomic::Ordering::SeqCst) {
            ServiceState::Down
        } else if self.degraded.load(std::sync::atomic::Ordering::SeqCst) {
            ServiceState::Degraded
        } else {
            ServiceState::Ready
        };
        vec![FinderStatus {
            address: String::from("memory"),
            build: None,
            state,
            slots: Vec::new(),
        }]
    }
}

/// The largest answer a finder may send. A source list is facts about a few dozen addresses.
const ANSWER_BYTES: usize = 1_000_000;

/// A backstop under the request deadline the API holds a play to, so a finder that answers its
/// headers and then stops writing cannot hold the request open to the end of that deadline. The
/// per-call budget below is what normally ends a search; this only catches the rest.
const BACKSTOP: Duration = Duration::from_secs(12);

/// How long the late attempts of a job may take. A job is already running, so reading it is quick.
const REST_BUDGET: Duration = Duration::from_secs(3);

/// How long an operator health probe waits on one finder endpoint.
const HEALTH_BUDGET: Duration = Duration::from_millis(1500);

/// Job handles remembered, and for how long. A handle is followed up only while the play session
/// holding it lives, so these are that cache's own numbers (`gate.rs`: six hours, a hundred
/// thousand plays), and a handle is written here at the moment its session is written there.
/// A follow-up that superseded an earlier handle leaves the earlier one behind, so under enough
/// churn a live handle can still be dropped by capacity; then the follow-up falls back to asking
/// every finder, which is what every handle used to get, and never to answering nothing.
const JOBS_MAX: u64 = 100_000;
const JOB_TTL: Duration = Duration::from_secs(6 * 3600);

/// Finders over HTTP. Every address is asked at once, and one budget covers the whole fan-out.
///
/// Asking them in turn and taking the first that answered was a defect, not a shortcut: a finder
/// that answers two hundred with a real not found had the same effect as one that holds the title,
/// so the list's first entry decided every play and every other provider was never asked. Asking
/// in turn also spent the budget once per address, which the request deadline above cannot afford.
#[derive(Clone, Debug)]
pub struct HttpFinder {
    addresses: Vec<String>,
    token: String,
    guard: Guard,
    /// Maps each issued job handle to the `(finder_address, remote_job)` pair(s) that still have
    /// work in flight. Single-finder handles stay unchanged; multi-finder partial/pending searches
    /// mint a composite handle (`c:<hex>`) so `POST /v1/play/{id}/more` fans out to every partial
    /// finder rather than silently discarding all handles after the first.
    issued: Cache<String, Vec<(String, String)>>,
}

impl HttpFinder {
    /// A client for these finders.
    ///
    /// # Errors
    /// The HTTP client could not be built.
    pub fn new(addresses: &[String], token: &str) -> Result<Self, FinderError> {
        let addresses: Vec<String> = addresses
            .iter()
            .map(|a| a.trim_end_matches('/').to_owned())
            .collect();
        // These addresses come from this install's own configuration, which is why they are the
        // hosts allowed to sit on a private address: an operator's finder packs listen on
        // loopback. Nothing a provider or a viewer names gets that.
        let guard = Guard::new(Limits::provider(ANSWER_BYTES).within(BACKSTOP), &addresses)
            .map_err(|_| FinderError::Unavailable)?;
        Ok(Self {
            addresses,
            token: token.to_owned(),
            guard,
            issued: Cache::builder()
                .max_capacity(JOBS_MAX)
                .time_to_live(JOB_TTL)
                .build(),
        })
    }

    /// Every call at once, and whatever came back inside the budget.
    ///
    /// The budget covers the fan-out rather than each call, so two slow finders cost what one
    /// does. Calls still running when it ends are dropped with the set.
    async fn all(&self, asks: Vec<(String, Ask)>, budget: Duration) -> Vec<(String, FindAnswer)> {
        let mut calling = tokio::task::JoinSet::new();
        for (address, ask) in asks {
            let guard = self.guard.clone();
            calling.spawn(async move { (address, guard.fetch(&ask).await) });
        }
        let until = tokio::time::Instant::now() + budget;
        let mut answers = Vec::new();
        while !calling.is_empty() {
            let Ok(Some(done)) = tokio::time::timeout_at(until, calling.join_next()).await else {
                break;
            };
            // A finder that answered with an error, or with something that is not an answer, said
            // nothing. A two hundred that says not found did say something, and merges in below.
            if let Ok((address, Ok(found))) = done
                && found.ok()
                && let Ok(answer) = serde_json::from_slice::<FindAnswer>(&found.bytes)
            {
                answers.push((address, answer));
            }
        }
        answers
    }

    /// Remember the finder target(s) behind a merged answer's job handle.
    fn finish(&self, pairs: Vec<(String, FindAnswer)>) -> Option<FindAnswer> {
        let (merged, targets) = merge_with_targets(pairs)?;
        if let Some(handle) = &merged.job
            && !targets.is_empty()
        {
            self.issued.insert(handle.clone(), targets);
        }
        Some(merged)
    }

    /// The `(address, remote_job)` targets a follow-up call goes to.
    fn targets_for(&self, job: &str) -> Vec<(String, String)> {
        match self.issued.get(job) {
            Some(targets) if !targets.is_empty() => targets,
            _ => self
                .addresses
                .iter()
                .map(|address| (address.clone(), job.to_owned()))
                .collect(),
        }
    }
}

/// Everything the finders said, as one answer plus all remaining `(address, remote_job)` targets,
/// or `None` when not one of them answered.
fn merge_with_targets(
    pairs: Vec<(String, FindAnswer)>,
) -> Option<(FindAnswer, Vec<(String, String)>)> {
    if pairs.is_empty() {
        return None;
    }
    let mut sources: Vec<FoundSource> = Vec::new();
    let mut targets: Vec<(String, String)> = Vec::new();
    for (address, answer) in pairs {
        for source in answer.sources {
            if !sources.iter().any(|seen| seen.url == source.url) {
                sources.push(source);
            }
        }
        if let Some(remote_job) = answer.job {
            targets.push((address, remote_job));
        }
    }
    let job = match targets.len() {
        0 => None,
        1 => Some(targets[0].1.clone()),
        _ => Some(format!("c:{}", Uuid::new_v4().simple())),
    };
    let outcome = match (job.is_some(), sources.is_empty()) {
        (false, true) => FindOutcome::NotFound,
        (false, false) => FindOutcome::Found,
        (true, true) => FindOutcome::Pending,
        (true, false) => FindOutcome::Partial,
    };
    Some((
        FindAnswer {
            outcome,
            sources,
            job,
        },
        targets,
    ))
}

#[cfg(test)]
fn merge(answers: Vec<FindAnswer>) -> Option<FindAnswer> {
    let pairs = answers
        .into_iter()
        .enumerate()
        .map(|(i, a)| (format!("http://finder-{i}.invalid"), a))
        .collect();
    merge_with_targets(pairs).map(|(answer, _)| answer)
}

#[async_trait]
impl Finder for HttpFinder {
    async fn find(&self, request: &FindRequest) -> Result<FindAnswer, FinderError> {
        let budget = Duration::from_millis(u64::from(request.budget_ms));
        let body = serde_json::to_vec(request).map_err(|_| FinderError::Unavailable)?;
        let asks = self
            .addresses
            .iter()
            .map(|address| {
                let ask =
                    Ask::post_json(format!("{address}/v1/find"), body.clone()).bearer(&self.token);
                (address.clone(), ask)
            })
            .collect();
        self.finish(self.all(asks, budget).await)
            .ok_or(FinderError::Unavailable)
    }

    async fn rest(&self, job: &str) -> Result<FindAnswer, FinderError> {
        let asks = self
            .targets_for(job)
            .into_iter()
            .map(|(address, remote_job)| {
                let ask = Ask::get(format!("{address}/v1/find/{remote_job}")).bearer(&self.token);
                (address, ask)
            })
            .collect();
        self.finish(self.all(asks, REST_BUDGET).await)
            .ok_or(FinderError::Unavailable)
    }

    async fn health(&self) -> Vec<FinderStatus> {
        let mut calling = tokio::task::JoinSet::new();
        for address in &self.addresses {
            let address = address.clone();
            let guard = self.guard.clone();
            calling.spawn(async move {
                let ask = Ask::get(format!("{address}/v1/health"));
                let limits = Limits::provider(ANSWER_BYTES).within(HEALTH_BUDGET);
                match guard.fetch_with(&ask, limits).await {
                    Ok(fetched) if fetched.ok() => {
                        match serde_json::from_slice::<FinderHealth>(&fetched.bytes) {
                            Ok(parsed) => FinderStatus {
                                address,
                                build: Some(parsed.build),
                                state: parsed.state,
                                slots: parsed.slots,
                            },
                            Err(_) => FinderStatus {
                                address,
                                build: None,
                                state: ServiceState::Degraded,
                                slots: Vec::new(),
                            },
                        }
                    }
                    _ => FinderStatus {
                        address,
                        build: None,
                        state: ServiceState::Down,
                        slots: Vec::new(),
                    },
                }
            });
        }
        let mut out = Vec::with_capacity(self.addresses.len());
        while let Some(done) = calling.join_next().await {
            if let Ok(status) = done {
                out.push(status);
            }
        }
        out.sort_by(|a, b| a.address.cmp(&b.address));
        out
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    /// A finder over HTTP that answers this body after this wait. Raw TCP, because what is proved
    /// here is which addresses were asked and when, not what any library does with them.
    async fn finder_at(body: String, after: Duration) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("a port");
        let address = format!("http://{}", listener.local_addr().expect("an address"));
        tokio::spawn(async move {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            while let Ok((mut stream, _)) = listener.accept().await {
                let body = body.clone();
                tokio::spawn(async move {
                    let mut ignored = [0u8; 4096];
                    let _ = stream.read(&mut ignored).await;
                    tokio::time::sleep(after).await;
                    let reply = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\
                         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = stream.write_all(reply.as_bytes()).await;
                    let _ = stream.flush().await;
                });
            }
        });
        address
    }

    /// A finder that answers this body and writes down the first line of every request it is
    /// sent, so a test can prove which finders were asked and which were not.
    async fn finder_noting(body: String) -> (String, std::sync::Arc<Mutex<Vec<String>>>) {
        let seen = std::sync::Arc::new(Mutex::new(Vec::new()));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("a port");
        let address = format!("http://{}", listener.local_addr().expect("an address"));
        let noting = std::sync::Arc::clone(&seen);
        tokio::spawn(async move {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            while let Ok((mut stream, _)) = listener.accept().await {
                let (body, noting) = (body.clone(), std::sync::Arc::clone(&noting));
                tokio::spawn(async move {
                    let mut head = [0u8; 4096];
                    let read = stream.read(&mut head).await.unwrap_or(0);
                    let line = String::from_utf8_lossy(&head[..read])
                        .lines()
                        .next()
                        .unwrap_or_default()
                        .to_owned();
                    noting
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .push(line);
                    let reply = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\
                         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = stream.write_all(reply.as_bytes()).await;
                    let _ = stream.flush().await;
                });
            }
        });
        (address, seen)
    }

    fn asked(seen: &Mutex<Vec<String>>) -> Vec<String> {
        seen.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// A handle names a job inside one pack, and the follow-up used to be sent to every pack
    /// configured: each one was handed another pack's handle with the service token, and the
    /// whole follow-up budget could be spent on packs that have no such job. One operator with
    /// one pack never saw it, which is why nothing caught it.
    #[tokio::test]
    async fn h78_a_job_handle_goes_only_to_the_finder_that_issued_it() {
        let holder = r#"{"outcome":"partial","sources":[],"job":"job-of-the-first"}"#;
        let (first, first_seen) = finder_noting(String::from(holder)).await;
        let (second, second_seen) = finder_noting(nothing()).await;
        let finder = HttpFinder::new(&[first.clone(), second.clone()], "token").expect("a finder");

        let found = finder.find(&ask(2000)).await.expect("an answer");
        assert_eq!(found.job.as_deref(), Some("job-of-the-first"));
        // Both were asked to search, which is what a search is.
        assert_eq!(asked(&first_seen).len(), 1);
        assert_eq!(asked(&second_seen).len(), 1);
        first_seen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clear();
        second_seen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clear();

        finder.rest("job-of-the-first").await.expect("the rest");
        assert_eq!(
            asked(&first_seen),
            vec![String::from("GET /v1/find/job-of-the-first HTTP/1.1")],
            "the finder that issued the handle was not the one asked"
        );
        assert!(
            asked(&second_seen).is_empty(),
            "another pack was handed this pack's job handle: {:?}",
            asked(&second_seen)
        );

        // A handle this process never issued has nowhere to go, so it is asked of all of them,
        // which is what every handle used to get. It is reachable only after a restart, which
        // loses the plays that hold handles as well.
        finder.rest("job-nobody-issued").await.expect("the rest");
        assert_eq!(asked(&first_seen).len(), 2);
        assert_eq!(asked(&second_seen).len(), 1);
    }

    fn nothing() -> String {
        String::from(r#"{"outcome":"not_found","sources":[]}"#)
    }

    fn holding(url: &str) -> String {
        format!(
            r#"{{"outcome":"found","sources":[{{"url":"{url}","kind":"hls",
            "group":"g","headers":{{}},"verified":false}}]}}"#
        )
    }

    fn ask(budget_ms: u32) -> FindRequest {
        serde_json::from_value(serde_json::json!({
            "title": "movie:7", "name": "A Film", "budget_ms": budget_ms,
        }))
        .expect("a request")
    }

    #[tokio::test]
    async fn s167_a_finder_that_answers_not_found_does_not_hide_the_one_holding_the_title() {
        // The order the launcher writes: the open film pack first, which answers for everything.
        let first = finder_at(nothing(), Duration::ZERO).await;
        let second = finder_at(holding("https://real.example/master.m3u8"), Duration::ZERO).await;
        let finder = HttpFinder::new(&[first, second], "token").expect("a finder");
        let found = finder.find(&ask(2000)).await.expect("an answer");
        assert_eq!(found.outcome, FindOutcome::Found);
        assert_eq!(found.sources.len(), 1);
        assert_eq!(found.sources[0].url, "https://real.example/master.m3u8");
    }

    #[tokio::test]
    async fn s167_the_same_link_from_two_finders_counts_once() {
        let body = holding("https://same.example/a.m3u8");
        let first = finder_at(body.clone(), Duration::ZERO).await;
        let second = finder_at(body, Duration::ZERO).await;
        let finder = HttpFinder::new(&[first, second], "token").expect("a finder");
        assert_eq!(
            finder
                .find(&ask(2000))
                .await
                .expect("an answer")
                .sources
                .len(),
            1
        );
    }

    #[tokio::test]
    async fn s167_h78_one_budget_covers_the_whole_fan_out() {
        let slow = Duration::from_millis(300);
        let first = finder_at(holding("https://a.example/1.m3u8"), slow).await;
        let second = finder_at(holding("https://b.example/2.m3u8"), slow).await;
        let finder = HttpFinder::new(&[first, second], "token").expect("a finder");
        let began = Instant::now();
        let found = finder.find(&ask(400)).await.expect("an answer");
        // Asked in turn, the second would start after the first finished and the budget would be
        // gone, so both sources here are what proves they were asked together.
        assert_eq!(found.sources.len(), 2, "both finders inside one budget");
        assert!(
            began.elapsed() < Duration::from_millis(400),
            "{:?}",
            began.elapsed()
        );
    }

    #[tokio::test]
    async fn s167_with_nothing_answering_the_play_fails_and_does_not_read_a_not_found() {
        let finder =
            HttpFinder::new(&[String::from("http://127.0.0.1:1")], "token").expect("a finder");
        assert_eq!(finder.find(&ask(500)).await, Err(FinderError::Unavailable));
    }

    #[test]
    fn s167_an_answer_still_coming_keeps_its_job_and_merges_as_partial() {
        let pending = FindAnswer {
            outcome: FindOutcome::Pending,
            sources: Vec::new(),
            job: Some(String::from("j1")),
        };
        let found: FindAnswer =
            serde_json::from_str(&holding("https://a.example/1.m3u8")).expect("an answer");
        let merged = merge(vec![pending, found]).expect("merged");
        assert_eq!(merged.outcome, FindOutcome::Partial);
        assert_eq!(merged.job.as_deref(), Some("j1"));
        assert_eq!(merged.sources.len(), 1);
        assert_eq!(merge(Vec::new()), None, "nothing answered");
    }

    #[tokio::test]
    async fn health_probes_report_ready_degraded_and_down_finders() {
        let ready = finder_at(
            r#"{"build":"b-ready","state":"ready"}"#.to_owned(),
            Duration::ZERO,
        )
        .await;
        let dark = finder_at(
            r#"{"build":"b-dark","state":"degraded"}"#.to_owned(),
            Duration::ZERO,
        )
        .await;
        let dead = String::from("http://127.0.0.1:1");
        let finder =
            HttpFinder::new(&[ready.clone(), dark.clone(), dead.clone()], "token").expect("finder");
        let statuses = finder.health().await;
        assert_eq!(statuses.len(), 3);
        let by_addr: std::collections::BTreeMap<&str, &FinderStatus> = statuses
            .iter()
            .map(|status| (status.address.as_str(), status))
            .collect();
        assert_eq!(by_addr[ready.as_str()].state, ServiceState::Ready);
        assert_eq!(by_addr[ready.as_str()].build.as_deref(), Some("b-ready"));
        assert_eq!(by_addr[dark.as_str()].state, ServiceState::Degraded);
        assert_eq!(by_addr[dark.as_str()].build.as_deref(), Some("b-dark"));
        assert_eq!(by_addr[dead.as_str()].state, ServiceState::Down);
        assert_eq!(by_addr[dead.as_str()].build, None);
    }

    #[tokio::test]
    async fn multiple_partial_finders_preserve_all_handles_via_composite_job() {
        async fn scripted_finder(
            find_body: String,
            rest_body: String,
        ) -> (String, std::sync::Arc<Mutex<Vec<String>>>) {
            let seen = std::sync::Arc::new(Mutex::new(Vec::new()));
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
                .await
                .expect("a port");
            let address = format!("http://{}", listener.local_addr().expect("an address"));
            let noting = std::sync::Arc::clone(&seen);
            tokio::spawn(async move {
                use tokio::io::{AsyncReadExt, AsyncWriteExt};
                while let Ok((mut stream, _)) = listener.accept().await {
                    let (find_body, rest_body, noting) = (
                        find_body.clone(),
                        rest_body.clone(),
                        std::sync::Arc::clone(&noting),
                    );
                    tokio::spawn(async move {
                        let mut head = [0u8; 4096];
                        let read = stream.read(&mut head).await.unwrap_or(0);
                        let line = String::from_utf8_lossy(&head[..read])
                            .lines()
                            .next()
                            .unwrap_or_default()
                            .to_owned();
                        noting
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .push(line.clone());
                        let body = if line.starts_with("POST ") {
                            find_body
                        } else {
                            rest_body
                        };
                        let reply = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\
                             Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                            body.len()
                        );
                        let _ = stream.write_all(reply.as_bytes()).await;
                        let _ = stream.flush().await;
                    });
                }
            });
            (address, seen)
        }

        let (first, first_seen) = scripted_finder(
            String::from(r#"{"outcome":"partial","sources":[{"url":"https://early.example/a.m3u8","kind":"hls","group":"ga","headers":{},"verified":true}],"job":"job-alpha"}"#),
            holding("https://late-alpha.example/b.m3u8"),
        )
        .await;
        let (second, second_seen) = scripted_finder(
            String::from(r#"{"outcome":"pending","sources":[],"job":"job-beta"}"#),
            holding("https://late-beta.example/c.m3u8"),
        )
        .await;
        let (third, third_seen) = scripted_finder(nothing(), nothing()).await;

        let finder = HttpFinder::new(&[first, second, third], "token").expect("a finder");
        let initial = finder.find(&ask(2000)).await.expect("initial");
        assert_eq!(initial.outcome, FindOutcome::Partial);
        let composite = initial.job.expect("composite handle");
        assert!(
            composite.starts_with("c:"),
            "expected composite job: {composite}"
        );

        let late = finder.rest(&composite).await.expect("late");
        assert_eq!(late.outcome, FindOutcome::Found);
        assert_eq!(late.job, None);
        let urls: Vec<&str> = late.sources.iter().map(|s| s.url.as_str()).collect();
        assert!(
            urls.contains(&"https://late-alpha.example/b.m3u8"),
            "{urls:?}"
        );
        assert!(
            urls.contains(&"https://late-beta.example/c.m3u8"),
            "{urls:?}"
        );

        assert!(
            asked(&first_seen)
                .iter()
                .any(|line| line.starts_with("GET /v1/find/job-alpha ")),
            "{:?}",
            asked(&first_seen)
        );
        assert!(
            asked(&second_seen)
                .iter()
                .any(|line| line.starts_with("GET /v1/find/job-beta ")),
            "{:?}",
            asked(&second_seen)
        );
        // The third finder finished on POST and must not be polled on GET /more.
        assert_eq!(asked(&third_seen).len(), 1);
    }
}
