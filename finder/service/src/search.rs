//! One search across every provider, URL canonicalization/deduplication, and the wait for it.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use contract::TitleKey;
use contract::finder::{FindAnswer, FindOutcome, FindRequest, FoundSource};
use rand::Rng;
use tokio::sync::watch;

use crate::cache::SearchCache;
use crate::slot::Slot;
use crate::{Failed, Runs};

fn normalize_opt(value: Option<&str>, ascii_lower: bool) -> Option<String> {
    let trimmed = value?.trim();
    if trimmed.is_empty() {
        return None;
    }
    if ascii_lower {
        Some(trimmed.to_ascii_lowercase())
    } else {
        Some(trimmed.to_owned())
    }
}

/// What makes two requests the same search.
///
/// Includes every identity- and metadata-bearing [`FindRequest`] field while intentionally
/// excluding `budget_ms` so differing client wait budgets still share in-flight searches and
/// cached answers.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub(crate) struct RunKey {
    pub(crate) title: TitleKey,
    pub(crate) episode: Option<(u32, u32)>,
    name: String,
    year: Option<u32>,
    imdb_id: Option<String>,
    original_language: Option<String>,
    is_anime: Option<bool>,
    runtime_min: Option<u32>,
    other_names: Vec<String>,
}

impl RunKey {
    pub(crate) fn of(request: &FindRequest) -> Self {
        let mut other_names: Vec<String> = request
            .other_names
            .iter()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .collect();
        other_names.sort();
        other_names.dedup();

        Self {
            title: request.title,
            episode: request.episode.as_ref().map(|e| (e.season, e.episode)),
            name: request.name.trim().to_owned(),
            year: request.year,
            imdb_id: normalize_opt(request.imdb_id.as_deref(), true),
            original_language: normalize_opt(request.original_language.as_deref(), true),
            is_anime: request.is_anime,
            runtime_min: request.runtime_min,
            other_names,
        }
    }
}

/// Tracking query parameters stripped when deduplicating equivalent stream URLs.
fn is_tracking_param(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.starts_with("utm_")
        || matches!(
            lower.as_str(),
            "fbclid" | "gclid" | "mc_cid" | "mc_eid" | "ref_src"
        )
}

/// Canonical deduplication key for a source URL. Never mutates the returned playback URL.
pub(crate) fn canonical_url_key(raw: &str) -> String {
    let trimmed = raw.trim();
    let without_frag = trimmed.split('#').next().unwrap_or(trimmed);
    let (base, query) = match without_frag.split_once('?') {
        Some((b, q)) => (b, Some(q)),
        None => (without_frag, None),
    };

    let canonical_base = if let Some((scheme, rest)) = base.split_once("://") {
        let scheme = scheme.to_ascii_lowercase();
        let (authority, path) = match rest.find('/') {
            Some(idx) => (&rest[..idx], &rest[idx..]),
            None => (rest, ""),
        };
        let authority_lower = authority.to_ascii_lowercase();
        let stripped_authority = if scheme == "https" {
            authority_lower
                .strip_suffix(":443")
                .unwrap_or(&authority_lower)
        } else if scheme == "http" {
            authority_lower
                .strip_suffix(":80")
                .unwrap_or(&authority_lower)
        } else {
            &authority_lower
        };
        format!("{scheme}://{stripped_authority}{path}")
    } else {
        base.to_owned()
    };

    let Some(query) = query else {
        return canonical_base;
    };
    let mut pairs: Vec<(&str, &str)> = query
        .split('&')
        .filter(|part| !part.is_empty())
        .map(|part| part.split_once('=').unwrap_or((part, "")))
        .filter(|(name, _)| !is_tracking_param(name))
        .collect();
    if pairs.is_empty() {
        return canonical_base;
    }
    pairs.sort_unstable();
    let joined: Vec<String> = pairs
        .into_iter()
        .map(|(k, v)| {
            if v.is_empty() {
                k.to_owned()
            } else {
                format!("{k}={v}")
            }
        })
        .collect();
    format!("{canonical_base}?{}", joined.join("&"))
}

fn richness(source: &FoundSource) -> (u8, u32, u8, u8, u8) {
    (
        u8::from(source.verified),
        source.height.unwrap_or(0),
        u8::from(!source.audio.is_empty()),
        u8::from(source.container.is_some()),
        u8::from(!source.headers.is_empty()),
    )
}

pub(crate) struct Run {
    pub(crate) job: String,
    key: RunKey,
    found: Mutex<Found>,
    left: AtomicUsize,
    changed: watch::Sender<()>,
    cache: Arc<SearchCache>,
}

#[derive(Default)]
struct Found {
    sources: Vec<TimedSource>,
    keys: Vec<String>,
    any_ok: bool,
    first_at: Option<Instant>,
    finished: bool,
}

struct TimedSource {
    source: FoundSource,
    expires_at: Option<SystemTime>,
}

impl Found {
    fn usable(&self, now: SystemTime) -> impl Iterator<Item = &FoundSource> {
        self.sources
            .iter()
            .filter(move |src| src.expires_at.is_none_or(|end| now < end))
            .map(|src| &src.source)
    }
}

fn new_job() -> String {
    let bytes: [u8; 16] = rand::rng().random();
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

impl Run {
    pub(crate) fn start(
        key: RunKey,
        request: &FindRequest,
        slots: &[Arc<Slot>],
        deadline: Duration,
        cache: Arc<SearchCache>,
        runs: Arc<Mutex<Runs>>,
    ) -> Arc<Self> {
        let working: Vec<Arc<Slot>> = slots
            .iter()
            .filter(|slot| slot.try_acquire())
            .cloned()
            .collect();
        let run = Arc::new(Self {
            job: new_job(),
            key,
            found: Mutex::new(Found::default()),
            left: AtomicUsize::new(working.len()),
            changed: watch::channel(()).0,
            cache,
        });
        if working.is_empty() {
            run.lock().finished = true;
        }
        for slot in working {
            let run = run.clone();
            let runs = runs.clone();
            let request = request.clone();
            tokio::spawn(async move {
                // A second task, so a provider that panics on odd input is one failure.
                let provider = slot.provider.clone();
                let searching = tokio::spawn(async move {
                    tokio::time::timeout(deadline, provider.find(&request)).await
                });
                let (succeeded, sources) = match searching.await {
                    Ok(Ok(Ok(sources))) => {
                        slot.succeeded();
                        if !sources.is_empty() {
                            run.cache
                                .policy()
                                .record_validated_hit(slot.provider.name());
                        }
                        (true, sources)
                    }
                    Ok(Ok(Err(failed))) => {
                        slot.failed(&failed);
                        run.cache
                            .policy()
                            .record_upstream_error(slot.provider.name());
                        (false, Vec::new())
                    }
                    Ok(Err(_)) => {
                        slot.failed(&Failed(String::from("no answer by the deadline")));
                        run.cache
                            .policy()
                            .record_upstream_error(slot.provider.name());
                        (false, Vec::new())
                    }
                    Err(_) => {
                        slot.failed(&Failed(String::from("it panicked")));
                        run.cache
                            .policy()
                            .record_upstream_error(slot.provider.name());
                        (false, Vec::new())
                    }
                };
                run.add(succeeded, sources, &runs);
            });
        }
        run
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Found> {
        self.found.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn add(self: &Arc<Self>, succeeded: bool, sources: Vec<FoundSource>, runs: &Mutex<Runs>) {
        let last_provider = {
            let mut found = self.lock();
            if succeeded {
                found.any_ok = true;
            }
            for source in sources {
                let expires_at = crate::cache::source_expiry(&source.url);
                if found.first_at.is_none() && expires_at.is_none_or(|end| SystemTime::now() < end)
                {
                    found.first_at = Some(Instant::now());
                }
                let canon = canonical_url_key(&source.url);
                if let Some(pos) = found.keys.iter().position(|seen| seen == &canon) {
                    if richness(&source) > richness(&found.sources[pos].source) {
                        found.sources[pos] = TimedSource { source, expires_at };
                    }
                } else {
                    found.keys.push(canon);
                    found.sources.push(TimedSource { source, expires_at });
                }
            }
            self.left.fetch_sub(1, Ordering::SeqCst) == 1
        };
        if last_provider {
            // Always acquire the registry before the result lock. Existing job handles
            // still receive the final answer even if invalidation detached this run.
            let mut runs = runs.lock().unwrap_or_else(PoisonError::into_inner);
            let mut found = self.lock();
            if runs
                .by_title
                .get(&self.key)
                .is_some_and(|active| Arc::ptr_eq(active, self))
            {
                runs.by_title.remove(&self.key);
                // A genuine Ok([]) may be cached. All-error runs must remain retryable.
                let usable: Vec<_> = found.usable(SystemTime::now()).cloned().collect();
                // An expired offer is not proof that the title is unavailable.
                if found.any_ok && (found.sources.is_empty() || !usable.is_empty()) {
                    self.cache.put(
                        self.key.clone(),
                        FindAnswer {
                            outcome: if found.sources.is_empty() {
                                FindOutcome::NotFound
                            } else {
                                FindOutcome::Found
                            },
                            sources: usable,
                            job: None,
                        },
                    );
                }
            }
            found.finished = true;
            runs.completed.push_back((Instant::now(), self.job.clone()));
        }
        self.changed.send_replace(());
    }

    pub(crate) fn contains_url(&self, canonical: &str) -> bool {
        self.lock().keys.iter().any(|key| key == canonical)
    }

    pub(crate) fn finished(&self) -> bool {
        self.lock().finished
    }

    fn first_at(&self) -> Option<Instant> {
        self.lock().first_at
    }

    /// Everything known so far.
    pub(crate) fn answer(&self) -> FindAnswer {
        let found = self.lock();
        let finished = found.finished;
        // Live job handles outlast the answer cache. Recheck each URL before
        // returning it and keep usable alternatives from the same search.
        let sources: Vec<_> = found.usable(SystemTime::now()).cloned().collect();
        let outcome = match (finished, sources.is_empty()) {
            (true, true) => FindOutcome::NotFound,
            (true, false) => FindOutcome::Found,
            (false, true) => FindOutcome::Pending,
            (false, false) => FindOutcome::Partial,
        };
        FindAnswer {
            outcome,
            sources,
            job: (!finished).then(|| self.job.clone()),
        }
    }
}

/// Wait until the search is done, the budget ends, or the grace after the first source ends.
pub(crate) async fn wait(run: &Run, budget: Duration, grace: Duration) {
    let began = Instant::now();
    let mut changes = run.changed.subscribe();
    loop {
        if run.finished() {
            return;
        }
        let mut until = began + budget;
        if let Some(first) = run.first_at() {
            until = until.min(first + grace);
        }
        let now = Instant::now();
        if now >= until {
            return;
        }
        // A closed channel cannot happen while `run` is held. Waking early only loops.
        let _ = tokio::time::timeout(until - now, changes.changed()).await;
    }
}

#[cfg(test)]
mod tests {
    use contract::EpisodeRef;

    use super::*;

    fn base_request() -> FindRequest {
        FindRequest {
            title: TitleKey::parse("movie:42").unwrap(),
            episode: None,
            name: "Nosferatu".to_owned(),
            year: Some(1922),
            budget_ms: 1000,
            imdb_id: Some("tt0013442".to_owned()),
            original_language: Some("de".to_owned()),
            is_anime: Some(false),
            other_names: vec!["Nosferatu, eine Symphonie des Grauens".to_owned()],
            runtime_min: Some(94),
        }
    }

    #[test]
    fn run_key_isolates_all_metadata_dimensions_and_excludes_budget() {
        let base = base_request();
        let base_key = RunKey::of(&base);

        // budget_ms must NOT change the key.
        let mut diff_budget = base.clone();
        diff_budget.budget_ms = 9000;
        assert_eq!(RunKey::of(&diff_budget), base_key);

        // Canonicalization: whitespace, casing, and other_names ordering/dedup match.
        let mut canonical = base.clone();
        canonical.name = "  Nosferatu  ".to_owned();
        canonical.imdb_id = Some(" TT0013442 ".to_owned());
        canonical.original_language = Some(" DE ".to_owned());
        canonical.other_names = vec![
            "".to_owned(),
            "  Nosferatu, eine Symphonie des Grauens  ".to_owned(),
            "Nosferatu, eine Symphonie des Grauens".to_owned(),
        ];
        assert_eq!(RunKey::of(&canonical), base_key);

        // Empty/whitespace optional strings normalize to None.
        let mut empty_opt = base.clone();
        empty_opt.imdb_id = None;
        empty_opt.original_language = None;
        let mut blank_opt = base.clone();
        blank_opt.imdb_id = Some("   ".to_owned());
        blank_opt.original_language = Some(String::new());
        assert_eq!(RunKey::of(&empty_opt), RunKey::of(&blank_opt));

        // Each metadata dimension produces a distinct key.
        let mut diff_title = base.clone();
        diff_title.title = TitleKey::parse("movie:43").unwrap();
        assert_ne!(RunKey::of(&diff_title), base_key);

        let mut diff_ep = base.clone();
        diff_ep.episode = Some(EpisodeRef {
            season: 1,
            episode: 2,
        });
        assert_ne!(RunKey::of(&diff_ep), base_key);

        let mut diff_name = base.clone();
        diff_name.name = "Nosferatu the Vampyre".to_owned();
        assert_ne!(RunKey::of(&diff_name), base_key);

        let mut diff_year = base.clone();
        diff_year.year = Some(1979);
        assert_ne!(RunKey::of(&diff_year), base_key);

        let mut diff_imdb = base.clone();
        diff_imdb.imdb_id = Some("tt0079641".to_owned());
        assert_ne!(RunKey::of(&diff_imdb), base_key);

        let mut diff_lang = base.clone();
        diff_lang.original_language = Some("en".to_owned());
        assert_ne!(RunKey::of(&diff_lang), base_key);

        let mut diff_anime = base.clone();
        diff_anime.is_anime = Some(true);
        assert_ne!(RunKey::of(&diff_anime), base_key);

        let mut diff_runtime = base.clone();
        diff_runtime.runtime_min = Some(107);
        assert_ne!(RunKey::of(&diff_runtime), base_key);

        let mut diff_other = base.clone();
        diff_other.other_names = vec!["Nosferatu the Vampire".to_owned()];
        assert_ne!(RunKey::of(&diff_other), base_key);

        // Permuted other_names with multiple entries produce the same key.
        let mut a_names = base.clone();
        a_names.other_names = vec!["Alpha".to_owned(), "Beta".to_owned()];
        let mut b_names = base;
        b_names.other_names = vec!["Beta".to_owned(), "Alpha".to_owned(), "Alpha".to_owned()];
        assert_eq!(RunKey::of(&a_names), RunKey::of(&b_names));
    }
}
