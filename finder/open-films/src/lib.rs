//! Resolve open films from an operator's list, in-process or over the finder contract.
//!
//! The operator lists each film with its licence in a file. Nothing is fetched from anywhere:
//! a title in the list is found, any other title is a real not found.

use std::collections::{BTreeMap, HashMap, HashSet};

use async_trait::async_trait;
use contract::TitleKey;
use contract::finder::{FindRequest, FoundSource};
use contract::play::AttemptKind;
use finder_service::{Failed, Provider};
use serde::Deserialize;

/// One film in the operator's list. A film with no licence cannot be listed.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpenFilm {
    pub title: TitleKey,
    pub url: String,
    pub kind: AttemptKind,
    pub licence: String,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub audio: Vec<String>,
    /// For a series: this one film stands in for each of its episodes.
    #[serde(default)]
    pub every_episode: bool,
}

/// Why a film list was refused.
#[derive(Debug, PartialEq, Eq)]
pub enum ListError {
    Unreadable(String),
    NoLicence(String),
    BadUrl(String),
    EmbedRefused(String),
    TwiceListed(String),
}

impl std::fmt::Display for ListError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unreadable(why) => write!(f, "the film list cannot be read: {why}"),
            Self::NoLicence(title) => write!(f, "{title} has no licence"),
            Self::BadUrl(title) => write!(f, "{title} needs an https address"),
            Self::EmbedRefused(title) => write!(f, "{title} must be a stream or a file"),
            Self::TwiceListed(title) => write!(f, "{title} lists the same address twice"),
        }
    }
}

impl std::error::Error for ListError {}

/// Read and check a film list.
///
/// A title may hold as many rows as the operator has addresses for it, and every one of them is
/// answered: that is how a film gets a second place to come from, which is the whole of what a
/// deployer can do about one address going down. The same address listed twice is not a second
/// place, so it is refused rather than passed on as if it were.
///
/// # Errors
/// Any entry with no licence, an address that is not https, an embed, or a title that lists one
/// address twice.
pub fn parse_films(text: &str) -> Result<Vec<OpenFilm>, ListError> {
    let films: Vec<OpenFilm> =
        serde_json::from_str(text).map_err(|e| ListError::Unreadable(e.to_string()))?;
    let mut seen: HashSet<(&TitleKey, &str)> = HashSet::new();
    for film in &films {
        let name = film.title.to_string();
        if film.licence.trim().is_empty() {
            return Err(ListError::NoLicence(name));
        }
        // The server drops a source that is not https before it reaches a device, so a list that
        // takes http passes its start-up check and then plays nothing: a refusal here is the one
        // place a deployer is told.
        if !film.url.starts_with("https://") {
            return Err(ListError::BadUrl(name));
        }
        if !matches!(film.kind, AttemptKind::Hls | AttemptKind::File) {
            return Err(ListError::EmbedRefused(name));
        }
        if !seen.insert((&film.title, film.url.as_str())) {
            return Err(ListError::TwiceListed(name));
        }
    }
    Ok(films)
}

/// The operator's film list as a provider.
#[derive(Clone, Debug, Default)]
pub struct OpenFilms {
    films: Vec<OpenFilm>,
    by_title: HashMap<TitleKey, Vec<usize>>,
}

impl OpenFilms {
    /// Build an immutable lookup index for the operator's films.
    #[must_use]
    pub fn new(films: Vec<OpenFilm>) -> Self {
        let mut by_title: HashMap<TitleKey, Vec<usize>> = HashMap::new();
        for (index, film) in films.iter().enumerate() {
            by_title.entry(film.title).or_default().push(index);
        }
        Self { films, by_title }
    }

    /// Parse and index the operator's open film list.
    ///
    /// # Errors
    /// See [`parse_films`].
    pub fn from_json(text: &str) -> Result<Self, ListError> {
        parse_films(text).map(Self::new)
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.films.is_empty()
    }

    /// Look up the title using the same episode policy in both transports.
    #[must_use]
    pub fn resolve(&self, request: &FindRequest) -> Vec<FoundSource> {
        self.for_title(request.title, request.episode.is_some())
            .map(source)
            .collect()
    }

    fn for_title(&self, title: TitleKey, episode: bool) -> impl Iterator<Item = &OpenFilm> {
        self.by_title
            .get(&title)
            .into_iter()
            .flatten()
            .map(|&index| &self.films[index])
            .filter(move |film| !episode || film.every_episode)
    }

    /// True if this address belongs to the static title entry.
    #[must_use]
    pub fn has_source(&self, title: TitleKey, episode: bool, url: &str) -> bool {
        self.for_title(title, episode).any(|film| film.url == url)
    }
}

fn source(film: &OpenFilm) -> FoundSource {
    FoundSource {
        url: film.url.clone(),
        kind: film.kind,
        group: "open-films".to_owned(),
        headers: BTreeMap::new(),
        // The operator vouched for the licence; no address was fetched.
        verified: false,
        container: None,
        height: film.height,
        audio: film.audio.clone(),
        key_system: None,
    }
}

#[async_trait]
impl Provider for OpenFilms {
    fn name(&self) -> &str {
        "open-films"
    }

    async fn find(&self, request: &FindRequest) -> Result<Vec<FoundSource>, Failed> {
        Ok(self.resolve(request))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::hint::black_box;
    use std::time::Instant;

    fn next(state: &mut u64) -> u32 {
        *state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        (*state >> 32) as u32
    }

    fn fixture(count: usize) -> Vec<OpenFilm> {
        let mut state = 771;
        (0..count)
            .map(|i| {
                let kind = if next(&mut state).is_multiple_of(2) {
                    "movie"
                } else {
                    "tv"
                };
                let title =
                    TitleKey::parse(&format!("{kind}:{}", next(&mut state) % 2000 + 1)).unwrap();
                OpenFilm {
                    title,
                    url: format!("https://media.example.invalid/{i}"),
                    kind: if i % 2 == 0 {
                        AttemptKind::Hls
                    } else {
                        AttemptKind::File
                    },
                    licence: "CC0".into(),
                    height: (i % 3 == 0).then_some(720),
                    audio: if i % 3 == 0 {
                        vec!["en".into()]
                    } else {
                        vec![]
                    },
                    every_episode: i % 3 == 0,
                }
            })
            .collect()
    }

    fn request(title: TitleKey, episode: bool) -> FindRequest {
        let episode = if episode {
            r#", "episode":{"season":1,"episode":2}"#
        } else {
            ""
        };
        serde_json::from_str(&format!(
            r#"{{"title":"{title}","name":"test","budget_ms":1000{episode}}}"#
        ))
        .unwrap()
    }

    fn scan(films: &[OpenFilm], request: &FindRequest) -> Vec<FoundSource> {
        films
            .iter()
            .filter(|f| f.title == request.title && (request.episode.is_none() || f.every_episode))
            .map(source)
            .collect()
    }

    #[tokio::test]
    async fn indexed_results_match_linear_filter_in_order() {
        let rows = fixture(10000);
        let indexed = OpenFilms::new(rows.clone());
        let mut state = 42;
        for i in 0..1500 {
            let title = if i < 1000 {
                rows[(next(&mut state) as usize) % rows.len()].title
            } else {
                TitleKey::parse(&format!("movie:{}", 2001 + next(&mut state) % 1000)).unwrap()
            };
            for episode in [false, true] {
                let req = request(title, episode);
                assert_eq!(
                    serde_json::to_value(indexed.find(&req).await.unwrap()).unwrap(),
                    serde_json::to_value(scan(&rows, &req)).unwrap()
                );
            }
        }
        assert!(
            OpenFilms::new(vec![])
                .find(&request(rows[0].title, false))
                .await
                .unwrap()
                .is_empty()
        );
    }

    #[tokio::test]
    #[ignore = "reproducible timing experiment; run in release mode"]
    async fn compare_index_to_linear_scan() {
        let rows = fixture(100_000);
        let mut state = 83;
        let requests: Vec<_> = (0..2000)
            .map(|i| {
                let title = if i % 3 == 0 {
                    TitleKey::parse("movie:99999").unwrap()
                } else {
                    rows[(next(&mut state) as usize) % rows.len()].title
                };
                request(title, i % 2 == 0)
            })
            .collect();
        let input = rows.clone();
        let start = Instant::now();
        let indexed = OpenFilms::new(input);
        let build = start.elapsed();
        for req in &requests {
            assert_eq!(
                serde_json::to_value(indexed.find(req).await.unwrap()).unwrap(),
                serde_json::to_value(scan(&rows, req)).unwrap()
            );
        }
        let mut baseline = Vec::new();
        let mut candidate = Vec::new();
        for _ in 0..3 {
            let start = Instant::now();
            for req in &requests {
                black_box(scan(black_box(&rows), black_box(req)));
            }
            baseline.push(start.elapsed());
            let start = Instant::now();
            for req in &requests {
                black_box(indexed.find(black_box(req)).await.unwrap());
            }
            candidate.push(start.elapsed());
        }
        baseline.sort();
        candidate.sort();
        println!(
            "rows={} queries={} build={build:?} baseline_median={:?} indexed_median={:?}",
            rows.len(),
            requests.len(),
            baseline[1],
            candidate[1]
        );
    }
}
