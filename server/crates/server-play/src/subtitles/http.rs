//! Subtitles from one or more separate programs over HTTP. Each holds its providers and keys so
//! this server knows neither, and concurrent fan-out merges results across all configured packs.

use std::collections::HashSet;
use std::time::Duration;

use async_trait::async_trait;
use contract::{EpisodeRef, TitleKey};
use net_guard::{Ask, Guard, Limits};
use serde::Deserialize;

use super::clean::MAX_BYTES;
use super::source::{FoundFile, SubtitleError, SubtitleMeta, SubtitleSource};

/// The largest file list a pack may send. A list is a few dozen short entries.
const LIST_BYTES: usize = 256 * 1024;
/// Total budget for concurrent subtitle search fan-out across all configured packs.
const SEARCH_BUDGET: Duration = Duration::from_secs(10);
#[derive(Debug, Deserialize)]
struct Offered {
    locator: String,
    language: String,
    #[serde(default)]
    hearing_impaired: bool,
}

#[derive(Debug, Deserialize)]
struct Offers {
    files: Vec<Offered>,
}

/// One or more subtitle programs over HTTP.
#[derive(Clone, Debug)]
pub struct HttpSubtitles {
    addresses: Vec<String>,
    token: String,
    guard: Guard,
}

impl HttpSubtitles {
    /// A client for a single subtitle program.
    ///
    /// # Errors
    /// The HTTP client could not be built.
    pub fn new(address: &str, token: &str) -> Result<Self, SubtitleError> {
        Self::from_urls(&[address.to_owned()], token)
    }

    /// A client fanning out across one or more subtitle programs.
    ///
    /// # Errors
    /// Empty address list or the HTTP client could not be built.
    pub fn from_urls(addresses: &[String], token: &str) -> Result<Self, SubtitleError> {
        let addresses: Vec<String> = addresses
            .iter()
            .map(|a| a.trim().trim_end_matches('/').to_owned())
            .filter(|a| !a.is_empty())
            .collect();
        if addresses.is_empty() {
            return Err(SubtitleError::Unavailable);
        }
        // The packs' addresses are this install's own configuration, so they are allowed to be
        // loopback, which is where the launcher puts them. Nothing a pack hands back gets that.
        let guard = Guard::new(Limits::fetch(MAX_BYTES), &addresses)
            .map_err(|_| SubtitleError::Unavailable)?;
        Ok(Self {
            addresses,
            token: token.to_owned(),
            guard,
        })
    }

    async fn read(&self, ask: &Ask, bytes: usize) -> Result<Vec<u8>, SubtitleError> {
        let answer = self
            .guard
            .fetch_with(ask, Limits::fetch(bytes))
            .await
            .map_err(|_| SubtitleError::Unavailable)?;
        if !answer.ok() {
            return Err(SubtitleError::Unavailable);
        }
        Ok(answer.bytes)
    }

    fn build_search_ask(
        &self,
        address: &str,
        title: TitleKey,
        episode: Option<&EpisodeRef>,
        meta: &SubtitleMeta,
    ) -> Ask {
        let mut ask = Ask::get(format!("{address}/v1/search"))
            .bearer(&self.token)
            .query("title", title.to_string());
        if let Some(found) = episode {
            ask = ask
                .query("season", found.season.to_string())
                .query("episode", found.episode.to_string());
        }
        if let Some(name) = &meta.name {
            ask = ask.query("name", name.clone());
        }
        if let Some(year) = meta.year {
            ask = ask.query("year", year.to_string());
        }
        if let Some(lang) = &meta.original_language {
            ask = ask.query("lang", lang.clone());
        }
        ask
    }
}

#[async_trait]
impl SubtitleSource for HttpSubtitles {
    async fn search(
        &self,
        title: TitleKey,
        episode: Option<&EpisodeRef>,
    ) -> Result<Vec<FoundFile>, SubtitleError> {
        self.search_with_meta(title, episode, &SubtitleMeta::default())
            .await
    }

    async fn search_with_meta(
        &self,
        title: TitleKey,
        episode: Option<&EpisodeRef>,
        meta: &SubtitleMeta,
    ) -> Result<Vec<FoundFile>, SubtitleError> {
        let mut calling = tokio::task::JoinSet::new();
        for (idx, address) in self.addresses.iter().enumerate() {
            let ask = self.build_search_ask(address, title, episode, meta);
            let guard = self.guard.clone();
            calling.spawn(async move {
                let res = guard
                    .fetch_with(&ask, Limits::fetch(LIST_BYTES).within(SEARCH_BUDGET))
                    .await;
                (idx, res)
            });
        }

        let until = tokio::time::Instant::now() + SEARCH_BUDGET;
        let mut per_pack: Vec<(usize, Vec<Offered>)> = Vec::new();
        while !calling.is_empty() {
            let Ok(Some(done)) = tokio::time::timeout_at(until, calling.join_next()).await else {
                break;
            };
            if let Ok((idx, Ok(fetched))) = done
                && fetched.ok()
                && let Ok(offers) = serde_json::from_slice::<Offers>(&fetched.bytes)
            {
                per_pack.push((idx, offers.files));
            }
        }
        if per_pack.is_empty() {
            return Err(SubtitleError::Unavailable);
        }
        per_pack.sort_by_key(|(idx, _)| *idx);

        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for (idx, files) in per_pack {
            for file in files {
                // Locators are opaque and unique only within their issuing pack.
                // Keep the owner attached for the full lifetime of a listed file.
                let locator = if self.addresses.len() == 1 {
                    file.locator
                } else {
                    format!("{idx}:{}", file.locator)
                };
                if seen.insert((
                    locator.clone(),
                    file.language.clone(),
                    file.hearing_impaired,
                )) {
                    out.push(FoundFile {
                        locator,
                        language: file.language,
                        hearing_impaired: file.hearing_impaired,
                    });
                }
            }
        }
        Ok(out)
    }

    async fn fetch(&self, locator: &str) -> Result<Vec<u8>, SubtitleError> {
        let (address, raw) = if let [address] = self.addresses.as_slice() {
            (address, locator)
        } else {
            let (index, raw) = locator.split_once(':').ok_or(SubtitleError::Unknown)?;
            let address = index
                .parse::<usize>()
                .ok()
                .and_then(|i| self.addresses.get(i))
                .ok_or(SubtitleError::Unknown)?;
            (address, raw)
        };
        let ask = Ask::get(format!("{address}/v1/file"))
            .bearer(&self.token)
            .query("locator", raw);
        self.read(&ask, MAX_BYTES).await
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::subtitles::source::Subtitles;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// A subtitle pack over raw TCP. Raw, because what is proved here is this module's own caps
    /// and the guard behind them, not what any library does with a URL. It answers the same list
    /// and the same file whatever it is asked, so each test reads one size.
    async fn pack_at(list: Vec<u8>, file: Vec<u8>) -> (String, Arc<Mutex<Vec<String>>>) {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("a port");
        let address = format!("http://{}", listener.local_addr().expect("an address"));
        let noting = Arc::clone(&seen);
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let (list, file, noting) = (list.clone(), file.clone(), Arc::clone(&noting));
                tokio::spawn(async move {
                    let mut head = [0u8; 4096];
                    let read = stream.read(&mut head).await.unwrap_or(0);
                    let asked = String::from_utf8_lossy(&head[..read]).into_owned();
                    if let Some(first_line) = asked.lines().next() {
                        noting
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .push(first_line.to_owned());
                    }
                    let body = if asked.contains("/v1/search") {
                        list
                    } else {
                        file
                    };
                    let answer = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
                        body.len()
                    );
                    let _ = stream.write_all(answer.as_bytes()).await;
                    let _ = stream.write_all(&body).await;
                    let _ = stream.flush().await;
                });
            }
        });
        (address, seen)
    }

    async fn pack(list: Vec<u8>, file: Vec<u8>) -> HttpSubtitles {
        let (address, _) = pack_at(list, file).await;
        // The pack's address is this install's own configuration, which is what lets it be
        // loopback. Nothing a pack hands back gets that allowance.
        HttpSubtitles::new(&address, "token").expect("a client")
    }

    fn a_list(entries: usize) -> Vec<u8> {
        let files: Vec<String> = (0..entries)
            .map(|n| format!(r#"{{"locator":"file-{n}","language":"en"}}"#))
            .collect();
        format!(r#"{{"files":[{}]}}"#, files.join(",")).into_bytes()
    }

    fn title() -> TitleKey {
        TitleKey::parse("movie:603").expect("a title")
    }

    /// The caps are the point of this module and nothing was pinning them: a regression to a
    /// whole-body read, or to a different number here from the one the reader judges a file by,
    /// would have passed the suite in silence.
    #[tokio::test]
    async fn h74_a_list_over_the_cap_is_not_read() {
        let small = pack(a_list(20), Vec::new()).await;
        assert_eq!(
            small.search(title(), None).await.expect("a list").len(),
            20,
            "a list well under the cap did not arrive"
        );
        // Each entry is about 44 bytes, so this is comfortably past the 256 kB a list may be.
        let big = a_list(7_000);
        assert!(
            big.len() > LIST_BYTES,
            "the test's own list is not over the cap"
        );
        let over = pack(big, Vec::new()).await;
        assert_eq!(
            over.search(title(), None).await,
            Err(SubtitleError::Unavailable),
            "a list of any size was read"
        );
    }

    /// `clean::MAX_BYTES` is the one number: it stops the fetch and it judges the file. The
    /// comment that said so was false once already, which is this project's own H75.
    #[tokio::test]
    async fn c43_h75_a_file_is_fetched_up_to_the_byte_the_reader_judges_it_by() {
        let at_the_cap = pack(Vec::new(), vec![b'x'; MAX_BYTES]).await;
        assert_eq!(
            at_the_cap.fetch("f").await.expect("the file").len(),
            MAX_BYTES,
            "a file at the cap was refused"
        );
        let over = pack(Vec::new(), vec![b'x'; MAX_BYTES + 1]).await;
        assert_eq!(
            over.fetch("f").await,
            Err(SubtitleError::Unavailable),
            "one byte past the cap was read"
        );
    }

    #[tokio::test]
    async fn multiple_subtitle_packs_fan_out_route_fetches_and_cache_lists() {
        let (first_addr, first_seen) = pack_at(
            br#"{"files":[{"locator":"alpha://en","language":"en"}]}"#.to_vec(),
            b"ALPHA_BYTES".to_vec(),
        )
        .await;
        let (second_addr, second_seen) = pack_at(
            br#"{"files":[{"locator":"beta://ja","language":"ja"}]}"#.to_vec(),
            b"BETA_BYTES".to_vec(),
        )
        .await;

        let client = HttpSubtitles::from_urls(&[first_addr, second_addr], "token").expect("client");
        let meta = SubtitleMeta {
            name: Some(String::from("Matrix")),
            year: Some(1999),
            original_language: Some(String::from("en")),
        };
        let found = client
            .search_with_meta(title(), None, &meta)
            .await
            .expect("merged");
        assert_eq!(found.len(), 2);

        // Metadata query parameters were forwarded.
        let first_req = first_seen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .join("\n");
        assert!(first_req.contains("name=Matrix"), "{first_req}");
        assert!(first_req.contains("year=1999"), "{first_req}");
        assert!(first_req.contains("lang=en"), "{first_req}");

        // Fetching beta's locator goes ONLY to the second pack.
        first_seen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clear();
        second_seen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clear();
        let bytes = client.fetch(&found[1].locator).await.expect("beta bytes");
        assert_eq!(bytes, b"BETA_BYTES");
        assert!(first_seen.lock().unwrap().is_empty());
        assert_eq!(second_seen.lock().unwrap().len(), 1);

        // Subtitles::list caches repeated lookups for the same title.
        let svc = Subtitles::new(Arc::new(client));
        first_seen.lock().unwrap().clear();
        let one = svc.list_with_meta(title(), None, &meta).await.expect("one");
        let two = svc.list_with_meta(title(), None, &meta).await.expect("two");
        assert_eq!(one.languages.len(), 2);
        assert_eq!(two.languages.len(), 2);
        assert_eq!(
            first_seen.lock().unwrap().len(),
            1,
            "second list served from cache"
        );
    }

    #[tokio::test]
    async fn identical_pack_locators_keep_their_owner_and_unknown_files_never_fan_out() {
        let list = br#"{"files":[{"locator":"shared","language":"en"}]}"#.to_vec();
        let (a, first) = pack_at(list.clone(), vec![1]).await;
        let (b, second) = pack_at(list, vec![2]).await;
        let client = HttpSubtitles::from_urls(&[a, b], "token").unwrap();
        let files = client.search(title(), None).await.unwrap();
        assert_eq!(files.len(), 2);
        assert_ne!(files[0].locator, files[1].locator);
        assert_eq!(client.fetch(&files[1].locator).await.unwrap(), vec![2]);
        assert_eq!(client.fetch("shared").await, Err(SubtitleError::Unknown));
        assert_eq!(first.lock().unwrap().len(), 1);
        let requests = second.lock().unwrap();
        assert_eq!(requests.len(), 2);
        assert!(requests[1].contains("locator=shared"));
    }

    #[tokio::test]
    async fn simultaneous_playback_and_marks_share_one_fetch_and_check_episode_scope() {
        let mut body = String::new();
        for n in 0..30 {
            body.push_str(&format!(
                "{}\n00:00:{n:02},000 --> 00:00:{n:02},900\nStay with me now, please\n\n",
                n + 1
            ));
        }
        let (addr, seen) = pack_at(a_list(1), body.into_bytes()).await;
        let service = Arc::new(Subtitles::new(Arc::new(
            HttpSubtitles::new(&addr, "token").unwrap(),
        )));
        let tv = TitleKey::parse("tv:603").unwrap();
        let ep = EpisodeRef {
            season: 1,
            episode: 2,
        };
        let listed = service.list(tv, Some(&ep)).await.unwrap();
        let id = &listed.languages[0].files[0].id;
        let mut tasks = tokio::task::JoinSet::new();
        for i in 0..128 {
            let (service, id, ep) = (service.clone(), id.clone(), ep.clone());
            tasks.spawn(async move {
                match i % 3 {
                    0 => {
                        service.body(&id).await.unwrap();
                    }
                    1 => {
                        service.vtt(&id, 0).await.unwrap();
                    }
                    _ => {
                        service
                            .detect_marks(&id, tv, Some(&ep), 900_000, 0, &Default::default())
                            .await
                            .unwrap();
                    }
                }
            });
        }
        while let Some(result) = tasks.join_next().await {
            result.unwrap();
        }
        assert_eq!(
            service
                .detect_marks(id, tv, None, 900_000, 0, &Default::default())
                .await,
            Err(SubtitleError::Unknown)
        );
        let prior = crate::subtitles::detect::SkipMarks {
            intro: Some([0.1, 0.2]),
            ..Default::default()
        };
        let marks = service
            .detect_marks(id, tv, Some(&ep), 0, 100, &prior)
            .await
            .unwrap();
        assert_eq!(marks, prior);
        let other = service.list(title(), None).await.unwrap();
        assert_ne!(&other.languages[0].files[0].id, id);
        assert_eq!(service.title_of(id), Some(tv));
        assert_eq!(
            seen.lock()
                .unwrap()
                .iter()
                .filter(|line| line.contains("/v1/file"))
                .count(),
            1
        );
    }
}
