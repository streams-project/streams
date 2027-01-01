//! The cards worked out so far. A page reads them without waiting for anything: a title that is not
//! here yet is noted, worked out beside the pages, and is here for the next one who asks.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{self, BufRead as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use arc_swap::ArcSwap;
use serde::{Deserialize, Serialize};
use server_domain::catalog::{CardChoice, CatalogItem};
use server_rules::answer::Cards;
use tokio::sync::{Semaphore, mpsc};
use tracing::{info, warn};

use crate::ask::{Heard, Service, Title};

/// Titles asked for at once.
const AT_ONCE: usize = 8;
/// Titles a viewer saw that wait to be worked out. More than this are noted again when next seen.
const WAITING: usize = 4096;
/// Titles nobody has seen yet that are taken up at once. A title seen now goes before all of these.
const AHEAD: usize = 16;
/// How often what was worked out reaches the pages. Each time costs a copy of the list, so it is
/// not done for every title.
const SHOWN_EVERY: Duration = Duration::from_secs(1);
/// A title whose pictures did not come is left alone for this long.
const NOT_BEFORE: Duration = Duration::from_secs(300);
/// The picture service lets nobody keep an answer longer than six months. A card is asked for again
/// before that, and not used after it.
const ASK_AGAIN_DAYS: u32 = 150;
const KEEP_DAYS: u32 = 180;
/// Threads that open pictures. They take turns with the pages for the processor, so there are few.
const THREADS: usize = 2;

/// One worked out card, or that there is none to be made, and the day it was found.
#[derive(Clone, Debug)]
struct Known {
    card: Option<Arc<CardChoice>>,
    day: u32,
}

/// A line of the file.
#[derive(Serialize, Deserialize)]
struct Line {
    series: bool,
    id: u32,
    day: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    picture: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    logo: Option<String>,
    #[serde(default)]
    at: [u32; 4],
    #[serde(default)]
    white: bool,
}

impl Line {
    fn new(title: Title, known: &Known) -> Self {
        let card = known.card.as_deref();
        Self {
            series: title.series,
            id: title.id,
            day: known.day,
            picture: card.map(|card| card.picture.to_string()),
            logo: card.map(|card| card.logo.to_string()),
            at: card.map_or([0; 4], |card| card.at),
            white: card.is_some_and(|card| card.white),
        }
    }

    fn known(self) -> (Title, Known) {
        let card = self.picture.zip(self.logo).map(|(picture, logo)| {
            Arc::new(CardChoice {
                picture: picture.into(),
                logo: logo.into(),
                at: self.at,
                white: self.white,
            })
        });
        let title = Title {
            series: self.series,
            id: self.id,
        };
        let card = card.filter(|card| card.valid());
        (
            title,
            Known {
                card,
                day: self.day,
            },
        )
    }
}

fn today() -> u32 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    let days = since.map_or(0, |since| since.as_secs() / 86_400);
    u32::try_from(days).unwrap_or(u32::MAX)
}

/// Read the kept cards, leaving out what is too old. The last line of a title is the one that holds.
fn read(path: &Path) -> io::Result<(HashMap<Title, Known>, bool)> {
    let file = match fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok((HashMap::new(), false));
        }
        Err(error) => return Err(error),
    };
    let today = today();
    let (mut known, mut lines) = (HashMap::new(), 0);
    for line in io::BufReader::new(file).lines() {
        lines += 1;
        // A line cut short by a stop is one title to work out again.
        let Ok(line) = serde_json::from_str::<Line>(&line?) else {
            continue;
        };
        let (title, one) = line.known();
        if today.saturating_sub(one.day) < KEEP_DAYS {
            known.insert(title, one);
        }
    }
    let worn = lines > known.len() * 2 + 100;
    Ok((known, worn))
}

fn lines<'a>(of: impl Iterator<Item = (&'a Title, &'a Known)>) -> Vec<u8> {
    let mut out = Vec::new();
    for (title, known) in of {
        if serde_json::to_writer(&mut out, &Line::new(*title, known)).is_ok() {
            out.push(b'\n');
        }
    }
    out
}

/// Write the whole file anew beside the old one, and then put it in its place.
fn write_anew(path: &Path, known: &HashMap<Title, Known>) -> io::Result<()> {
    let beside = path.with_extension("new");
    let mut file = fs::File::create(&beside)?;
    file.write_all(&lines(known.iter()))?;
    file.sync_all()?;
    fs::rename(beside, path)
}

fn add(path: &Path, of: &[(Title, Known)]) -> io::Result<()> {
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    file.write_all(&lines(of.iter().map(|(title, known)| (title, known))))
}

/// The cards of every title asked about.
pub struct Book {
    known: ArcSwap<HashMap<Title, Known>>,
    /// Titles noted and not yet answered, so one is not asked for twice at once.
    noted: Mutex<HashSet<Title>>,
    ask: mpsc::Sender<Title>,
    later: mpsc::Sender<Title>,
    /// Times a title was asked about that is not known yet.
    missed: AtomicU64,
    /// Times the pages were shown new cards.
    shown: AtomicU64,
    path: Option<PathBuf>,
}

impl std::fmt::Debug for Book {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Book").finish_non_exhaustive()
    }
}

impl Cards for Book {
    fn card(&self, item: &CatalogItem) -> Option<Arc<CardChoice>> {
        self.find(Title {
            series: item.media_type == "tv",
            id: item.title_id,
        })
    }
}

/// Where the book stood before a page was made.
#[derive(Clone, Copy, Debug)]
pub struct Before {
    missed: u64,
    shown: u64,
}

/// What a page lacks of its cards: nothing, or some that were still being worked out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lacks(Option<u64>);

impl Lacks {
    #[must_use]
    pub const fn nothing(self) -> bool {
        self.0.is_none()
    }
}

impl Book {
    /// Ask this before a page is made, and [`Book::lacks`] after.
    #[must_use]
    pub fn before(&self) -> Before {
        Before {
            shown: self.shown.load(Ordering::Acquire),
            missed: self.missed.load(Ordering::Acquire),
        }
    }

    /// Whether a title without an answer was met since. A page made beside this one may be the one
    /// that met it, and this one is then only made again sooner.
    #[must_use]
    pub fn lacks(&self, before: Before) -> Lacks {
        let missed = self.missed.load(Ordering::Acquire) != before.missed;
        Lacks(missed.then_some(before.shown))
    }

    /// False when a page lacks cards and new ones were found since: it is worth making again.
    #[must_use]
    pub fn still_holds(&self, lacks: Lacks) -> bool {
        lacks
            .0
            .is_none_or(|shown| shown == self.shown.load(Ordering::Acquire))
    }

    /// The card of this title. One that is not known is asked for, and may be here the next time.
    #[must_use]
    pub fn find(&self, title: Title) -> Option<Arc<CardChoice>> {
        let known = self.known.load();
        let Some(one) = known.get(&title) else {
            self.missed.fetch_add(1, Ordering::AcqRel);
            self.note(title);
            return None;
        };
        if today().saturating_sub(one.day) > ASK_AGAIN_DAYS {
            self.note(title);
        }
        one.card.clone()
    }

    /// Open the book and start the work beside the pages. With no path the cards last as long as
    /// this process. Call it inside the runtime.
    #[must_use]
    pub fn open(service: Service, path: Option<PathBuf>) -> Arc<Self> {
        let known = path.as_deref().map(|path| match read(path) {
            Ok((known, worn)) => {
                if worn && let Err(error) = write_anew(path, &known) {
                    warn!("The cards could not be written anew: {error}");
                }
                known
            }
            Err(error) => {
                warn!("The kept cards could not be read, they are made again: {error}");
                HashMap::new()
            }
        });
        let known = known.unwrap_or_default();
        if !known.is_empty() {
            info!("{} cards were kept", known.len());
        }
        let (ask, asked) = mpsc::channel(WAITING);
        let (later, ahead) = mpsc::channel(AHEAD);
        let book = Arc::new(Self {
            known: ArcSwap::from_pointee(known),
            noted: Mutex::default(),
            ask,
            later,
            missed: AtomicU64::new(0),
            shown: AtomicU64::new(0),
            path,
        });
        tokio::spawn(work(Arc::clone(&book), service, asked, ahead));
        book
    }

    fn is_new(&self, title: Title) -> bool {
        let mut noted = self.noted.lock().unwrap_or_else(PoisonError::into_inner);
        noted.insert(title)
    }

    fn forget(&self, title: Title) {
        let mut noted = self.noted.lock().unwrap_or_else(PoisonError::into_inner);
        noted.remove(&title);
    }

    /// Ask for this one, without waiting.
    fn note(&self, title: Title) {
        if self.is_new(title) && self.ask.try_send(title).is_err() {
            self.forget(title);
        }
    }

    /// How many titles have been looked at.
    #[must_use]
    pub fn known(&self) -> usize {
        self.known.load().len()
    }

    /// Work these out while nobody waits for them, in this order.
    pub async fn ahead(&self, titles: impl IntoIterator<Item = Title>) {
        for title in titles {
            if self.known.load().contains_key(&title) || !self.is_new(title) {
                continue;
            }
            if self.later.send(title).await.is_err() {
                return;
            }
        }
    }

    /// Show the pages what was found, and keep it.
    async fn show(&self, found: Vec<(Title, Known)>) {
        let mut known = HashMap::clone(&self.known.load());
        known.extend(found.iter().cloned());
        self.known.store(Arc::new(known));
        self.shown.fetch_add(1, Ordering::AcqRel);
        for (title, _) in &found {
            self.forget(*title);
        }
        if let Some(path) = self.path.clone() {
            let kept = tokio::task::spawn_blocking(move || add(&path, &found)).await;
            if let Ok(Err(error)) = kept {
                warn!("New cards are not kept: {error}");
            }
        }
    }
}

/// Take the noted titles, a few at once, until the book is dropped.
async fn work(
    book: Arc<Book>,
    service: Service,
    mut asked: mpsc::Receiver<Title>,
    mut ahead: mpsc::Receiver<Title>,
) {
    let hands = match rayon::ThreadPoolBuilder::new().num_threads(THREADS).build() {
        Ok(hands) => Arc::new(hands),
        Err(error) => {
            warn!("Cards are off: {error}");
            return;
        }
    };
    let service = Arc::new(service);
    let room = Arc::new(Semaphore::new(AT_ONCE));
    let (found, mut finds) = mpsc::channel::<(Title, Known)>(WAITING);
    let showing = Arc::clone(&book);
    tokio::spawn(async move {
        let mut many = Vec::new();
        while finds.recv_many(&mut many, WAITING).await > 0 {
            showing.show(std::mem::take(&mut many)).await;
            tokio::time::sleep(SHOWN_EVERY).await;
        }
    });
    while let Ok(turn) = Arc::clone(&room).acquire_owned().await {
        // Which title is next is settled only when there is room for one, so that what a viewer
        // sees now never waits behind what nobody has asked for.
        let title = tokio::select! {
            biased;
            Some(title) = asked.recv() => title,
            Some(title) = ahead.recv() => title,
            else => return,
        };
        let (book, service) = (Arc::clone(&book), Arc::clone(&service));
        let (hands, found) = (Arc::clone(&hands), found.clone());
        tokio::spawn(async move {
            let card = match service.hear(title).await {
                Heard::Files(files) => {
                    let choose = move || hands.install(|| files.card());
                    let Ok(card) = tokio::task::spawn_blocking(choose).await else {
                        // A file that stops the reader stays noted, so it is not tried again.
                        return;
                    };
                    card.map(Arc::new)
                }
                Heard::Nothing => None,
                Heard::NotNow => {
                    drop(turn);
                    tokio::time::sleep(NOT_BEFORE).await;
                    book.forget(title);
                    return;
                }
            };
            drop(turn);
            let day = today();
            let _ = found.send((title, Known { card, day })).await;
        });
    }
}
