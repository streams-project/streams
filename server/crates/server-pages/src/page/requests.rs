//! Rows made from requests (see `crate::requests`): which requests a page takes, how a request becomes a row, and the check every row passes before it is shown.
use super::*;
use crate::requests::Request;

/// A row from a request needs this many titles.
const REQUEST_MIN_ITEMS: usize = 12;
/// Two rows of one page whose request centres are closer than this are too alike (centred cosine).
const REQUEST_MAX_ANCHOR_SIM: f32 = 0.80;
/// The same limit on a genre page, whose rows all share the genre's direction.
const REQUEST_MAX_ANCHOR_SIM_GENRE: f32 = 0.90;
/// At most this share of a page's rows comes from one kind of request (theme, era, origin, mood, calendar).
const REQUEST_KIND_SHARE: f32 = 0.45;
/// Titles ranked by closeness to the request's centre before diversity is applied.
const REQUEST_RANKED: usize = 60;
/// Eligible titles looked at per request (members are sorted best quality first).
const REQUEST_LOOK: usize = 400;
/// The tiles of a row a viewer sees before paging it: unique across the page (version 2).
pub const FIRST_SCREEN: usize = 6;
/// The first tiles of a composed row are made diverse (MMR); the rest follow the ranking. The same
/// count `build` sends with a row, so the diverse head is exactly the tiles a viewer gets at once.
const DIVERSE_HEAD: usize = 24;
/// Pages of its own size a composed row is held for. `request_row` widens its look to `depth * 3`,
/// and five pages is the deepest whole number of pages whose look still fits inside REQUEST_LOOK,
/// so a composed row is always drawn from the eligible pool that constant names.
const ROW_PAGES: usize = 5;
/// The deepest a composed row goes: whole pages of DIVERSE_HEAD tiles, because a viewer reads the
/// row a page at a time through its cursor and a depth that is not a whole number of pages ends in
/// a short last page. Derived, so the depth moves with the paging unit and the look.
pub const MAX_ROW_DEPTH: usize = DIVERSE_HEAD * ROW_PAGES;

/// Share of animated titles a row that is not about animation may hold on a page that is not a child's.
const ANIMATION_SHARE: f32 = 0.25;

/// What a mood or origin row starts from in `request_score`, and what the plainest kind of row
/// starts from. The scale of the kind priors in that function.
const PRIOR_MOOD: f32 = 0.7;
const PRIOR_PLAIN: f32 = 0.6;
/// How far the session's rotation may lift a request (`entry_noise` answers 0 to 1).
const NOISE_WEIGHT: f32 = 0.35;
/// What a row named for a harsh mood loses. A harsh mood row must stay under the plainest kind of
/// row even when the session's rotation lifts it as far as it can go, so the penalty is the gap
/// from the mood prior down to the plain prior plus the whole of the rotation's weight.
const HARSH_PENALTY: f32 = PRIOR_MOOD - PRIOR_PLAIN + NOISE_WEIGHT;

/// Mood words of an adult tone, which sink down a page. This repository's own list: a mood row
/// named by one of these words is not what a page should lead with when anyone may be watching.
const HARSH_MOODS: &[&str] = &[
    "Violent",
    "Raunchy",
    "Gory",
    "Steamy",
    "Scandalous",
    "Scary",
    "Ominous",
    "Chilling",
];

/// Subjects a row may be named for on a child's page (a token of a subject block, matched as a word part).
const KID_SUBJECTS: &[&str] = &[
    "friend",
    "animal",
    "dinosaur",
    "space",
    "time travel",
    "superhero",
    "magic",
    "princess",
    "school",
    "sport",
    "music",
    "dance",
    "robot",
    "pirate",
    "dragon",
    "monster",
    "adventure",
    "family",
    "holiday",
    "christmas",
    "halloween",
    "witch",
    "alien",
    "road trip",
    "teen",
    "high school",
    "fairy",
    "toy",
    "pet",
    "dog",
    "cat",
    "horse",
    "ocean",
    "sea",
    "underwater",
    "jungle",
    "farm",
    "train",
    "car",
    "truck",
    "science",
    "nature",
    "wildlife",
    "circus",
    "camp",
    "summer",
    "winter",
    "snow",
    "ballet",
    "singing",
    "band",
    "unicorn",
    "mermaid",
    "knight",
    "ninja",
    "martial arts",
    "slapstick",
    "prank",
    "mystery",
    "detective",
    "treasure",
    "explorer",
    "new york",
    "london",
    "paris",
    "tokyo",
    "coming-of-age",
    "coming of age",
    "sibling",
    "grandparent",
    "baby",
    "little",
    "puppy",
    "kitten",
    "bunny",
    "bear",
    "penguin",
    "shark",
    "dolphin",
    "whale",
    "zoo",
    "video game",
    "cartoon",
    "comic",
    "lego",
    "doll",
    "superpower",
    "wizard",
    "giant",
    "monster truck",
    "spy",
    "secret agent",
    "talking animal",
    "girl power",
    "feel-good",
];

/// Moods a row may be named for on a child's page.
const KID_MOODS: &[&str] = &[
    "Feel-Good",
    "Heartfelt",
    "Goofy",
    "Quirky",
    "Imaginative",
    "Charming",
    "Exciting",
    "Inspiring",
    "Fun",
    "Cute",
    "Whimsical",
    "Magical",
    "Humorous",
    "Relaxing",
    "Witty",
    "Epic",
];

/// Genres a row may be named for on a child's page.
const KID_GENRES: &[&str] = &[
    "Animation",
    "Family",
    "Adventure",
    "Comedy",
    "Fantasy",
    "Kids",
    "Science Fiction",
    "Music",
    "Action",
    "Documentary",
    "Reality",
    "Mystery",
];
/// On the page of an event, a row composed for that event scores this much more than a row the scope only cuts.
const EVENT_PAGE_OWN_ROW: f32 = 0.8;
/// On a genre page a composed row needs this share of its titles inside the page, unless its own rules name the page's genre.
const GENRE_PAGE_MIN_SHARE: f32 = 0.15;
/// Or this many of its first REQUEST_LOOK titles inside the page.
const GENRE_PAGE_MIN_FIT: usize = 25;
/// Slots the page keeps for its own rows, so composed rows never claim them: the distinct indices
/// of the SLOT_ constants in `tuning` (Continue, Top Picks, the two charts, the list, the four
/// collections, New, the three about rows, Next, Gems, Love, Favourites, Popular). A test counts
/// them from those constants, so this number cannot drift from the slot table.
const RESERVED_SLOTS: usize = 18;
/// Rows of composed requests a page holds at most: the page's own cap less the slots it keeps for
/// its own rows. Derived from this repository's two row caps, not from any outside page count.
const COMPOSED_ROWS_CAP: usize = crate::plan::ROWS_CAP - RESERVED_SLOTS;
/// Rows named for an award or acclaim (Award-Winning Films, Critically Acclaimed Series) per page: one, because rows that loop one word
/// over every genre read as copies.
const AWARD_ROWS_PER_PAGE: usize = 1;
const AWARD_TOKENS: &[&str] = &[
    "award-winning",
    "award",
    "awards",
    "emmy",
    "oscar",
    "bafta",
    "acclaimed",
    "critically-acclaimed",
    "critically",
    "nominees",
    "winners",
];

/// The family a composed row belongs to for the page's rhythm: award (an award or acclaim block), place (an origin block), era (a decade block), or topic (everything else).
fn family_of(r: &Request) -> &'static str {
    if r.def
        .blocks
        .iter()
        .any(|b| b.bucket == "structure" && AWARD_TOKENS.contains(&b.token.as_str()))
    {
        return "award";
    }
    match r.def.template.as_deref() {
        Some(t) if t.contains("{origin}") => "place",
        Some(t) if t.contains("{era}") => "era",
        _ => "topic",
    }
}

/// A stable number for a request id, to seed the session's rotation.
fn id_number(id: &str) -> usize {
    use std::hash::{Hash, Hasher};
    let mut h = rustc_hash::FxHasher::default();
    id.hash(&mut h);
    h.finish() as usize
}

/// Pre-baked request candidate row shared across all sessions of a `(dataset, surface, genre, tier, slot)` pool.
#[derive(Clone)]
pub(crate) struct PrebakedRequest {
    pub(crate) req_idx: usize,
    pub(crate) id_num: usize,
    pub(crate) base_score: f32,
    pub(crate) family: &'static str,
    pub(crate) free: bool,
    pub(crate) row: Row,
}

/// All pre-baked applicable request rows for one `(dataset, surface, genre, tier, slot)`.
#[derive(Clone)]
pub(crate) struct SharedRequestPool {
    pub(crate) composed: bool,
    pub(crate) requests: Vec<PrebakedRequest>,
}

impl SharedRequestPool {
    pub(crate) fn approx_bytes(&self) -> usize {
        self.requests
            .iter()
            .map(|r| r.row.items.len() * 64 + 256)
            .sum::<usize>()
            + 256
    }
}

/// Reorders rows so a row's kind differs from the row before it whenever one of the next rows allows (the first row stays first).
fn spread_by_kind(rows: Vec<Row>) -> Vec<Row> {
    let mut left: Vec<Option<Row>> = rows.into_iter().map(Some).collect();
    let mut out: Vec<Row> = Vec::with_capacity(left.len());
    let mut order: Vec<usize> = (0..left.len()).collect();
    while !order.is_empty() {
        let prev = out.last().map(|r| r.kind.clone());
        let pos = order
            .iter()
            .take(6)
            .position(|&i| {
                prev.as_deref()
                    .is_none_or(|p| left[i].as_ref().is_some_and(|r| r.kind != p))
            })
            .unwrap_or(0);
        let i = order.remove(pos);
        out.extend(left[i].take());
    }
    out
}

impl<'a> PageContext<'a> {
    /// Whether this page is built from requests: the switch is on and requests are loaded. Version 1 serves Home, Films, Series and the genre pages of a profile that is
    /// not a child's; version 2 serves a child's pages too.
    pub(crate) fn request_page(&self) -> bool {
        !self.requests.is_empty()
            && self.language.is_none()
            && self.animation.is_none()
            && (self.requests.version >= 2 || !self.is_kids())
    }

    /// Composed rows: deep, free to run on any page in scope, first screen unique (see the module note).
    pub(crate) fn composed_rows(&self) -> bool {
        self.requests.version >= 2
    }

    /// Does this request belong on this page? In season, a centre to rank by, a name that does not name the other kind of title, and either owned by this page (version 1)
    /// or of a format and profile kind that fit the page (version 2; whether its titles fit the page's genre is decided when the row is built).
    fn request_applies(&self, r: &Request) -> bool {
        if r.anchor.is_empty()
            || !r.season.is_none_or(|s| s.active_on(self.today))
            || entry_names_other_kind(&r.def.name, self.surface)
        {
            return false;
        }
        if !r.free {
            return r.owner_surface == self.surface && r.owner_genre.as_ref() == self.genre_spec;
        }
        let format_ok =
            r.owner_surface == "both" || self.surface == "both" || r.owner_surface == self.surface;
        let profile_ok = match (r.def.profile.as_deref().unwrap_or("any"), self.is_kids()) {
            ("kids", false) => false,
            ("adult", true) => false,
            // a child's page takes rows made for children, and otherwise only rows named for a genre or subject that suits children (no eras, origins,
            // awards or adult genres: a "2000s Romantic Films" row is not a children's row even when its titles are rated PG)
            ("any", true) => {
                let tpl = r.def.template.as_deref().unwrap_or("");
                let plain = matches!(
                    tpl,
                    "{genre} {format}"
                        | "{genre}"
                        | "{subject} {format}"
                        | "{subject} {genre} {format}"
                        | "{subject} {genre}"
                        | "{subject}"
                        | "{event} {format}"
                        | "{event} {genre} {format}"
                        | "{event}"
                );
                let mood = matches!(
                    tpl,
                    "{mood} {format}" | "{mood} {genre} {format}" | "{mood} {genre}"
                ) && KID_MOODS.iter().any(|m| r.def.name.starts_with(m));
                // a subject row reaches a child's page only for subjects children's rows are about ("Revenge Films" with Zootopia in it is not a children's row)
                let subject_ok = r
                    .def
                    .blocks
                    .iter()
                    .filter(|b| b.bucket == "subject")
                    .all(|b| KID_SUBJECTS.iter().any(|k| b.token.contains(k)));
                (plain || mood)
                    && subject_ok
                    && r.def
                        .rules
                        .genre_specs
                        .iter()
                        .all(|g| KID_GENRES.contains(&g.as_str()))
            }
            _ => true,
        };
        format_ok && profile_ok
    }

    /// The share of a request's titles this page may show (its first members, best quality first): a row belongs on a genre page when much of it fits the page,
    /// not when a dozen of its titles happen to pass the page's filter.
    fn page_fit(&self, r: &Request) -> (f32, usize) {
        let head = &r.members[..r.members.len().min(REQUEST_LOOK)];
        if head.is_empty() {
            return (0.0, 0);
        }
        let fit = head
            .iter()
            .filter_map(|k| self.catalog.get(k))
            .filter(|i| self.page_pool_member(i))
            .count();
        (fit as f32 / head.len() as f32, fit)
    }

    /// Non-personal base score of a request before `taste_fit` and session rotation `noise`.
    fn request_base_score(&self, r: &Request) -> f32 {
        let prior = match r.def.kind.as_str() {
            "calendar" => 1.0,
            // an animation tier row is curated by audience and rhythm: it leads like a calendar row
            "tier" => 0.95,
            "theme" => 0.8,
            "origin" | "mood" => PRIOR_MOOD,
            _ => PRIOR_PLAIN,
        };
        // a row whose format matches the page exactly leads on Films and Series
        let fits = if r.free && self.surface != "both" && r.owner_surface == self.surface {
            0.15
        } else {
            0.0
        };
        // harsher moods sit in the lower half of a page
        let harsh = if r.free && HARSH_MOODS.iter().any(|m| r.def.name.starts_with(m)) {
            HARSH_PENALTY
        } else {
            0.0
        };
        // broadly known requests lead; a request made mostly of children's titles sinks on a page that is not a child's
        let appeal = 0.6 * r.appeal;
        let children = if self.is_kids() {
            0.0
        } else {
            0.6 * r.kid_share
        };
        prior + fits + appeal - children - harsh
    }

    /// How much this page wants a request: its kind, the profile's taste when there is one, its size, and the session's rotation (stable inside a session and a slot).
    fn request_score(&self, r: &Request, taste: Option<&[f32]>) -> f32 {
        let taste_fit = taste.map_or(0.0, |t| 0.6 * cosine_sim(t, &r.anchor));
        let noise = if self.session.is_empty() {
            0.0
        } else {
            NOISE_WEIGHT * entry_noise(self.session, id_number(&r.def.id))
        };
        self.request_base_score(r) + taste_fit + noise
    }

    /// The vector of a title centred on the corpus mean, unit length.
    pub(crate) fn centred_vector(&self, ix: usize) -> Vec<f32> {
        let mut c: Vec<f32> = self
            .vectors
            .get_f32(ix)
            .iter()
            .zip(self.mean)
            .map(|(x, m)| x - m)
            .collect();
        l2_normalize(&mut c);
        c
    }

    fn centred_taste(&self) -> Option<Vec<f32>> {
        self.taste.iter().any(|x| x.abs() > 1e-6).then(|| {
            let mut t: Vec<f32> = self
                .taste
                .iter()
                .zip(self.mean)
                .map(|(x, m)| x - m)
                .collect();
            l2_normalize(&mut t);
            t
        })
    }

    fn is_genre_like_request_page(&self) -> bool {
        let genre_like = |spec: &crate::genre_spec::GenreSpec| {
            use crate::genre_spec::GenreSpec::*;
            // a child's Reality page is a scope over the children's rows
            matches!(
                spec,
                Names(_) | Thriller | Horror | Romance | Anime | Musical | Teen | Name(_)
            ) || (matches!(spec, Reality) && !self.is_kids())
        };
        self.composed_rows() && self.genre_spec.is_some_and(genre_like)
    }

    fn names_page_genre(&self, r: &Request) -> bool {
        self.genre_spec.is_some_and(|spec| {
            r.def
                .rules
                .genre_specs
                .iter()
                .any(|g| crate::genre_spec::resolve(g, self.surface, self.events) == *spec)
        })
    }

    /// Pre-bake all applicable request rows (with widened item depth and zero `taken`/user filtering)
    /// so subsequent authenticated requests only score, select, and strip `FIRST_SCREEN` overlaps.
    pub(crate) fn prebake_request_pool(&self) -> SharedRequestPool {
        let composed = self.composed_rows();
        let genre_page = self.is_genre_like_request_page();
        let empty_taken: HashSet<u32> = HashSet::default();

        let applicable: Vec<(usize, f32, &Request)> = self
            .requests
            .requests
            .iter()
            .enumerate()
            .filter(|(_, r)| self.request_applies(r))
            .filter_map(|(req_idx, r)| {
                let mut base_score = self.request_base_score(r);
                if genre_page {
                    let (share, fit) = self.page_fit(r);
                    let named = self.names_page_genre(r);
                    if share < GENRE_PAGE_MIN_SHARE && fit < GENRE_PAGE_MIN_FIT && !named {
                        return None;
                    }
                    base_score += 0.8 * share + if named { 0.4 } else { 0.0 };
                }
                if let Some(ev) = self.genre_spec.and_then(|s| s.event_id())
                    && r.def
                        .blocks
                        .iter()
                        .any(|b| b.bucket == "event" && b.token == ev)
                {
                    base_score += EVENT_PAGE_OWN_ROW;
                }
                Some((req_idx, base_score, r))
            })
            .collect();

        let prebaked: Vec<PrebakedRequest> = applicable
            .into_par_iter()
            .filter_map(|(req_idx, base_score, r)| {
                let extra_depth = if r.free {
                    MAX_ROW_DEPTH + FIRST_SCREEN * 4
                } else {
                    ROW_SIZE + FIRST_SCREEN * 2
                };
                let row = self.request_row_with_depth(r, &empty_taken, extra_depth)?;
                Some(PrebakedRequest {
                    req_idx,
                    id_num: id_number(&r.def.id),
                    base_score,
                    family: family_of(r),
                    free: r.free,
                    row,
                })
            })
            .collect();

        SharedRequestPool {
            composed,
            requests: prebaked,
        }
    }

    /// Build a personalized request page from a pre-baked `SharedRequestPool` without re-running vector
    /// centering, catalog filtering, or greedy MMR per user.
    pub(crate) fn build_request_page_from_pool(&self, pool: &SharedRequestPool) -> Vec<Row> {
        let composed = pool.composed;
        let taste = self.centred_taste();

        let mut scored: Vec<(f32, &PrebakedRequest)> = pool
            .requests
            .iter()
            .map(|pre| {
                let req = &self.requests.requests[pre.req_idx];
                let taste_fit = taste
                    .as_deref()
                    .map_or(0.0, |t| 0.6 * cosine_sim(t, &req.anchor));
                let noise = if self.session.is_empty() {
                    0.0
                } else {
                    NOISE_WEIGHT * entry_noise(self.session, pre.id_num)
                };
                (pre.base_score + taste_fit + noise, pre)
            })
            .collect();
        scored.sort_by(|a, b| {
            b.0.partial_cmp(&a.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| {
                    self.requests.requests[a.1.req_idx]
                        .def
                        .id
                        .cmp(&self.requests.requests[b.1.req_idx].def.id)
                })
        });

        let max_per_kind = if composed {
            usize::MAX
        } else {
            ((self.target_rows as f32 * REQUEST_KIND_SHARE).ceil() as usize).max(2)
        };
        let per_screen = (self.target_rows / crate::plan::INITIAL_ROWS).max(1);
        let family_cap = |fam: &str| -> usize {
            match fam {
                "place" | "era" => per_screen,
                "award" => AWARD_ROWS_PER_PAGE,
                _ => usize::MAX,
            }
        };
        let max_sim = if self.genre_spec.is_some() {
            REQUEST_MAX_ANCHOR_SIM_GENRE
        } else {
            REQUEST_MAX_ANCHOR_SIM
        };
        let target = if composed {
            self.target_rows.clamp(2, COMPOSED_ROWS_CAP)
        } else {
            self.target_rows
        };

        let mut taken: HashSet<u32> = HashSet::default();
        let mut placed: Vec<&[f32]> = Vec::new();
        let mut names: HashSet<String> = HashSet::default();
        let mut per_kind: HashMap<&str, usize> = HashMap::default();
        let mut per_family: HashMap<&str, usize> = HashMap::default();
        let mut made: Vec<Row> = Vec::new();

        for &(_, pre) in &scored {
            if made.len() >= target {
                break;
            }
            if per_kind.get(pre.row.kind.as_str()).copied().unwrap_or(0) >= max_per_kind {
                continue;
            }
            if composed
                && per_family.get(pre.family).copied().unwrap_or(0) >= family_cap(pre.family)
            {
                continue;
            }
            let req = &self.requests.requests[pre.req_idx];
            let alike = pre.row.kind != "tier"
                && pre.family != "award"
                && placed.iter().any(|a| cosine_sim(a, &req.anchor) > max_sim);
            if alike || !names.insert(pre.row.title.to_lowercase()) {
                continue;
            }

            let depth = if pre.free { MAX_ROW_DEPTH } else { ROW_SIZE };
            let min_items = if pre.free && self.genre_spec.is_some() {
                FIRST_SCREEN
            } else {
                REQUEST_MIN_ITEMS
            };
            let kept_items: Vec<RowItem> = pre
                .row
                .items
                .iter()
                .filter(|i| !taken.contains(&i.id))
                .take(depth)
                .cloned()
                .collect();
            if kept_items.len() < min_items {
                continue;
            }

            let row = Row {
                title: pre.row.title.clone(),
                archetype: pre.row.archetype.clone(),
                kind: pre.row.kind.clone(),
                items: kept_items,
                meta: Some(serde_json::json!({
                    "request": req.def.id,
                    "request_order": made.len(),
                })),
            };
            taken.extend(
                row.items
                    .iter()
                    .take(if composed { FIRST_SCREEN } else { usize::MAX })
                    .map(|i| i.id),
            );
            placed.push(&req.anchor);
            *per_kind.entry(pre.row.kind.as_str()).or_insert(0) += 1;
            *per_family.entry(pre.family).or_insert(0) += 1;
            made.push(row);
        }
        if composed { made } else { spread_by_kind(made) }
    }

    /// The rows of a page made from requests: requests by score, each turned into a row while it is unlike the rows placed (centre and kind share) and its titles are not
    /// on the page yet (version 2: not in the first screen of a row yet). The Top 10 rows are added later by `place_charts`, which also takes their titles out of these
    /// rows. Each row records the order it was built in (`request_order`), so a check can rebuild it with exactly the titles that were taken before it.
    pub(crate) fn build_request_page(&self) -> Vec<Row> {
        let composed = self.composed_rows();
        let taste = self.centred_taste();
        let genre_page = self.is_genre_like_request_page();
        let mut scored: Vec<(f32, &Request)> = self
            .requests
            .requests
            .iter()
            .filter(|r| {
                let ok = self.request_applies(r);
                if r.def.kind == "tier" {
                    tracing::debug!(
                        "tier row {} applies on {} kids={}: {} (anchor {}, owner {}, profile {:?})",
                        r.def.name,
                        self.surface,
                        self.is_kids(),
                        ok,
                        !r.anchor.is_empty(),
                        r.owner_surface,
                        r.def.profile
                    );
                }
                ok
            })
            .filter_map(|r| {
                let mut score = self.request_score(r, taste.as_deref());
                if genre_page {
                    // a row belongs on a genre page when a share of it fits the page, or enough of its titles do (a mood row on the Documentaries page: the genre is
                    // 6% of the catalog, so the share is small, but 25 gritty documentaries make a true "Gritty Films" row there), or its rules name the genre
                    let (share, fit) = self.page_fit(r);
                    let named = self.names_page_genre(r);
                    if share < GENRE_PAGE_MIN_SHARE && fit < GENRE_PAGE_MIN_FIT && !named {
                        return None;
                    }
                    score += 0.8 * share + if named { 0.4 } else { 0.0 };
                }
                // on the page of an event (Christmas, Halloween) the rows composed for that event lead the rows the scope merely cuts
                if let Some(ev) = self.genre_spec.and_then(|s| s.event_id())
                    && r.def
                        .blocks
                        .iter()
                        .any(|b| b.bucket == "event" && b.token == ev)
                {
                    score += EVENT_PAGE_OWN_ROW;
                }
                Some((score, r))
            })
            .collect();
        scored.sort_by(|a, b| {
            b.0.partial_cmp(&a.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.1.def.id.cmp(&b.1.def.id))
        });
        let scored_n = scored.len();

        let max_per_kind = if composed {
            usize::MAX
        } else {
            ((self.target_rows as f32 * REQUEST_KIND_SHARE).ceil() as usize).max(2)
        };
        // composed pages keep a rhythm: a row named for a place or an era changes the subject, so
        // at most one of each per screen of rows the page builds at once (INITIAL_ROWS); the rest
        // are topic rows. One rule from this repository's own row budget, in place of two shares.
        let per_screen = (self.target_rows / crate::plan::INITIAL_ROWS).max(1);
        let family_cap = |fam: &str| -> usize {
            match fam {
                "place" | "era" => per_screen,
                "award" => AWARD_ROWS_PER_PAGE,
                _ => usize::MAX,
            }
        };
        let mut taken: HashSet<u32> = HashSet::default();
        let mut placed: Vec<&[f32]> = Vec::new();
        let mut names: HashSet<String> = HashSet::default();
        let mut per_kind: HashMap<&str, usize> = HashMap::default();
        let mut per_family: HashMap<&str, usize> = HashMap::default();
        let mut made: Vec<Row> = Vec::new();
        let target = if composed {
            self.target_rows.clamp(2, COMPOSED_ROWS_CAP)
        } else {
            self.target_rows
        };
        for &(_, req) in &scored {
            if made.len() >= target {
                break;
            }
            if per_kind.get(req.def.kind.as_str()).copied().unwrap_or(0) >= max_per_kind {
                continue;
            }
            let fam = family_of(req);
            if composed && per_family.get(fam).copied().unwrap_or(0) >= family_cap(fam) {
                continue;
            }
            // rows of one genre page all lean the genre's way, so two of them may sit closer than two rows of Home
            let max_sim = if self.genre_spec.is_some() {
                REQUEST_MAX_ANCHOR_SIM_GENRE
            } else {
                REQUEST_MAX_ANCHOR_SIM
            };
            // tier rows and award rows are told apart by facts, not by their centres: every cartoon tier sits in the same corner of the vector space, and
            // "Award-winning Drama Series" sits where "Drama Series" does
            let alike = req.def.kind != "tier"
                && fam != "award"
                && placed.iter().any(|a| cosine_sim(a, &req.anchor) > max_sim);
            if alike || !names.insert(req.def.name.to_lowercase()) {
                continue;
            }
            let Some(mut row) = self.request_row(req, &taken) else {
                continue;
            };
            row.meta =
                Some(serde_json::json!({ "request": req.def.id, "request_order": made.len() }));
            // version 2 keeps only the first screen of a row free of titles already shown; version 1 the whole row
            taken.extend(
                row.items
                    .iter()
                    .take(if composed { FIRST_SCREEN } else { usize::MAX })
                    .map(|i| i.id),
            );
            placed.push(&req.anchor);
            *per_kind.entry(req.def.kind.as_str()).or_insert(0) += 1;
            *per_family.entry(fam).or_insert(0) += 1;
            made.push(row);
        }
        tracing::debug!(
            "request page {} {:?}: {} requests apply, {} rows made",
            self.surface,
            self.genre,
            scored_n,
            made.len()
        );
        if composed { made } else { spread_by_kind(made) }
    }

    /// One request as a row: its members this page may show and that are not on the page yet, ranked by closeness to the request's centre (and a little quality), made
    /// diverse, then checked: the row needs REQUEST_MIN_ITEMS titles and must keep its name's promise (genre, decade and nationality words, see row_label::name_fits).
    /// A composed row goes as deep as its depth allows: its first DIVERSE_HEAD titles are made diverse, the rest follow the ranking.
    pub(crate) fn request_row(&self, req: &Request, taken: &HashSet<u32>) -> Option<Row> {
        let depth = if req.free { MAX_ROW_DEPTH } else { ROW_SIZE };
        self.request_row_with_depth(req, taken, depth)
    }

    pub(crate) fn request_row_with_depth(
        &self,
        req: &Request,
        taken: &HashSet<u32>,
        depth: usize,
    ) -> Option<Row> {
        // a composed row goes as deep as the page's titles allow
        let min_items = if req.free && self.genre_spec.is_some() {
            FIRST_SCREEN
        } else {
            REQUEST_MIN_ITEMS
        };
        let look = if req.free {
            REQUEST_LOOK.max(depth * 3)
        } else {
            REQUEST_LOOK
        };
        // a row that is not about children, families or animation carries no children's titles on a page that is not a child's
        let about_children = req.def.blocks.iter().any(|b| b.bucket == "tier")
            || req
                .def
                .rules
                .genre_specs
                .iter()
                .any(|g| matches!(g.as_str(), "Family" | "Kids" | "Animation"))
            || req
                .def
                .profile
                .as_deref()
                .is_some_and(|p| p == "kids" || p == "both")
            || {
                let n = req.def.name.to_lowercase();
                n.contains("kids")
                    || n.contains("family")
                    || n.contains("cartoon")
                    || n.contains("animat")
                    || n.contains("little")
            };
        let keep_children = self.is_kids() || !req.free || about_children;
        let eligible: Vec<&CatalogItem> = req
            .members
            .iter()
            .filter_map(|k| self.catalog.get(k))
            .filter(|i| {
                !taken.contains(&i.id)
                    && self.page_pool_member(i)
                    && (keep_children || !self.childrens_title(i))
            })
            .take(look)
            .collect();
        if req.def.kind == "tier" {
            tracing::debug!(
                "tier row {}: members {}, eligible {} (kids page {})",
                req.def.name,
                req.members.len(),
                eligible.len(),
                self.is_kids()
            );
        }
        if eligible.len() < min_items {
            return None;
        }
        let mut ranked: Vec<(f32, u32, Vec<f32>)> = eligible
            .iter()
            .filter_map(|it| {
                let ix = self.vectors.index_of(it.id)?;
                if self.vectors.is_zero_row(ix) {
                    return None;
                }
                let c = self.centred_vector(ix);
                let score = cosine_sim(&c, &req.anchor)
                    + 0.1 * (server_catalog::quality::item_quality(it) / 35.0).min(1.5);
                Some((score, it.id, c))
            })
            .collect();
        ranked.sort_by(|a, b| {
            b.0.partial_cmp(&a.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.1.cmp(&b.1))
        });
        // Animation is a world of its own: on a page that is not a child's, a row whose rules do not ask for animation or anime holds at most a share of animated
        // titles and none in its first tiles
        let about_animation = req.def.rules.anime == Some(true)
            || req
                .def
                .rules
                .genre_specs
                .iter()
                .any(|g| g == "Animation" || g == "anime")
            || req
                .def
                .rules
                .genres_all
                .iter()
                .flatten()
                .any(|g| g == "Animation")
            || req.def.name.to_lowercase().contains("anim")
            || req.def.name.to_lowercase().contains("anime");
        let mut diverse_pool = REQUEST_RANKED;
        if req.free && !self.is_kids() && !about_animation {
            let animated = |id: &u32| {
                self.catalog
                    .get(id)
                    .is_some_and(|i| i.is_anime || i.genres.iter().any(|g| g == "Animation"))
            };
            let total = ranked.len();
            let cap = (total as f32 * ANIMATION_SHARE) as usize;
            let mut kept = 0usize;
            let mut head: Vec<(f32, u32, Vec<f32>)> = Vec::with_capacity(total);
            let mut late: Vec<(f32, u32, Vec<f32>)> = Vec::new();
            for r in ranked {
                if animated(&r.1) {
                    if kept < cap {
                        kept += 1;
                        late.push(r);
                    }
                } else {
                    head.push(r);
                }
            }
            // animated titles sit after the diverse head (the first DIVERSE_HEAD tiles are chosen among the others)
            let at = head.len().min(DIVERSE_HEAD);
            let tail: Vec<_> = head.split_off(at);
            ranked = head;
            ranked.extend(late);
            ranked.extend(tail);
            diverse_pool = DIVERSE_HEAD.min(ranked.len());
        }
        let items = if req.free {
            // the first screens are diverse (MMR over the best ranked), the tail is the ranking itself, with no title twice and the franchise cap on the head
            let head: Vec<(u32, Vec<f32>)> = ranked
                .iter()
                .take(diverse_pool)
                .map(|(_, id, v)| (*id, v.clone()))
                .collect();
            let picked = greedy_mmr(&req.anchor, &head, DIVERSE_HEAD.min(depth), MMR_LAMBDA);
            let mut items = self.diverse_titles(&picked, DIVERSE_HEAD.min(depth));
            let mut seen: HashSet<u32> = items.iter().map(|i| i.id).collect();
            for (_, id, _) in &ranked {
                if items.len() >= depth {
                    break;
                }
                if seen.insert(*id)
                    && let Some(it) = self.catalog.get(id)
                {
                    items.push(RowItem::from_catalog(it));
                }
            }
            items
        } else {
            ranked.truncate(REQUEST_RANKED);
            let candidates: Vec<(u32, Vec<f32>)> =
                ranked.into_iter().map(|(_, id, v)| (id, v)).collect();
            let picked = greedy_mmr(&req.anchor, &candidates, ROW_SIZE * 2, MMR_LAMBDA);
            self.diverse_titles(&picked, ROW_SIZE)
        };
        if items.len() < min_items {
            return None;
        }
        let row_catalog: Vec<&CatalogItem> = items
            .iter()
            .filter_map(|i| self.catalog.get(&i.id))
            .collect();
        if !crate::row_label::name_fits(&req.def.name, &row_catalog) {
            if req.def.kind == "tier" {
                tracing::debug!(
                    "tier row {}: name does not fit its {} titles",
                    req.def.name,
                    row_catalog.len()
                );
            }
            return None;
        }
        Some(Row {
            title: req.def.name.clone(),
            archetype: "thematic".to_string(),
            kind: req.def.kind.clone(),
            items,
            meta: Some(serde_json::json!({ "request": req.def.id })),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every number in this file that used to carry an outside page count now comes from one of
    /// this repository's own constants. These checks fail if a number drifts from its reason.
    // Asserting a relation between constants is the job of this test, so the lint against a
    // constant assertion is off here. The assertion still fails when a constant drifts.
    #[allow(clippy::assertions_on_constants)]
    #[test]
    fn s75_the_row_depth_and_the_row_caps_follow_from_this_repository_s_own_numbers() {
        assert_eq!(
            DIVERSE_HEAD,
            crate::build::ROW_PAGE,
            "the diverse head is the tiles a row is sent with, so a viewer's first page is the diverse one"
        );
        assert_eq!(
            MAX_ROW_DEPTH % DIVERSE_HEAD,
            0,
            "a row is read a page at a time, so its depth is whole pages"
        );
        assert!(
            MAX_ROW_DEPTH * 3 <= REQUEST_LOOK,
            "request_row widens its look to depth * 3, which must stay inside REQUEST_LOOK ({REQUEST_LOOK}), else a composed row is drawn from a wider pool than the constant names"
        );
        assert!(
            (MAX_ROW_DEPTH + DIVERSE_HEAD) * 3 > REQUEST_LOOK,
            "ROW_PAGES is the deepest whole number of pages that fits, so one more page must not fit"
        );
        assert_eq!(
            COMPOSED_ROWS_CAP + RESERVED_SLOTS,
            crate::plan::ROWS_CAP,
            "composed rows take the page's cap less the slots the page keeps for its own rows"
        );
    }

    #[test]
    fn s75_the_reserved_slots_are_counted_from_the_slot_table() {
        let mut slots: Vec<usize> = vec![
            SLOT_CONTINUE,
            SLOT_TOP_PICKS,
            SLOT_LIST,
            SLOT_NEW,
            SLOT_NEXT,
            SLOT_GEMS,
            SLOT_LOVE,
            SLOT_FAVOURITES,
            SLOT_POPULAR,
        ];
        slots.extend(SLOT_CHART);
        slots.extend(SLOT_COLLECTION);
        slots.extend(SLOT_ABOUT);
        slots.sort_unstable();
        slots.dedup();
        assert_eq!(
            slots.len(),
            RESERVED_SLOTS,
            "RESERVED_SLOTS must equal the distinct SLOT_ indices in tuning.rs"
        );
    }

    // As above: the penalty is checked against the other constants it was chosen from.
    #[allow(clippy::assertions_on_constants)]
    #[test]
    fn s75_a_harsh_mood_row_cannot_outrank_the_plainest_row_even_at_full_rotation() {
        let lifted = PRIOR_MOOD + NOISE_WEIGHT - HARSH_PENALTY;
        assert!(
            lifted <= PRIOR_PLAIN,
            "a harsh mood row lifted as far as the rotation can lift it ({lifted}) must stay at or under the plain prior ({PRIOR_PLAIN})"
        );
        assert!(
            PRIOR_MOOD + NOISE_WEIGHT - (HARSH_PENALTY - 0.01) > PRIOR_PLAIN,
            "the penalty is the smallest that does it, so a hundredth less must not"
        );
    }
}
