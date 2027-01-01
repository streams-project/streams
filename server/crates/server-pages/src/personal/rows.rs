//! Rows made for one profile: Picked for You Today, Gems, Because You Watched, More Like, Watch Next, My List, Continue Watching and New Releases.
use server_catalog::near::{Centre, Near, Pick};

use super::*;
use crate::page::{ROW_DEPTH, SharedPagePool, Verdicts};

const NEW_RELEASE_DAYS: i64 = 45;
/// A title is a gem when it is rated well by enough people but few have found it yet.
const GEM_MIN_RATING: f32 = 7.4;
const GEM_MAX_POPULARITY: f32 = 30.0;

/// Titles in the Everyone's Watching row: four rows of ROW_SIZE, the depth a popular row is paged
/// to before the same titles start coming round again.
const POPULAR_ROW: usize = crate::page::ROW_SIZE * 4;
/// The scope's own titles a thin page draws its session rows from (best quality first)
const SCOPE_POOL: usize = 3000;
/// How much a title's closeness to its genre page counts next to its closeness to the profile when
/// a genre page ranks its personal rows. A personal row is the profile's row, so taste leads by an
/// order of magnitude: a tenth of the taste weight, which also keeps page fit under the quality
/// term of the same score (0.25 in `rank_by_taste`). A decision of this repository, not a fit to
/// anyone else's pages.
const PAGE_FIT_WEIGHT: f32 = 0.1;
/// A genre page's centre is the mean of this many of its row titles at most.
const PAGE_CENTRE_TITLES: usize = 4000;

/// How far around a taste Picked for You Today looks, and Gems for You, which few titles pass.
const PICKED_DEPTH: usize = 800;
const GEMS_DEPTH: usize = 2500;
/// The gems among the titles near a taste.
const GEMS: Pick = Pick {
    name: "gems",
    test: is_gem,
};
/// More than adding up a score in single precision is ever off by.
const ROUNDING: f32 = 1e-5;
/// Titles that go on to be ranked by taste, best quality first, off a genre page.
const RANKED: usize = 400;

/// What a genre page's personal rows choose from: the titles of the page's own rows.
pub(crate) struct PageScope {
    pub keys: Vec<u32>,
    /// Those that have a vector: the row of each, and how much its closeness to the page's
    /// centre, the mean of their vectors centred on the corpus mean, adds to its score.
    fits: Vec<(usize, f32)>,
}

/// What the personal rows of one page choose from, and how far each search goes off a genre page.
#[derive(Clone, Copy)]
pub(crate) struct Choice<'p> {
    page: Option<&'p PageScope>,
    verdicts: Option<&'p Verdicts>,
    taken: &'p HashSet<u32>,
}

impl<'p> Choice<'p> {
    /// The same choice, with these titles taken.
    fn past<'t>(self, taken: &'t HashSet<u32>) -> Choice<'t>
    where
        'p: 't,
    {
        Choice { taken, ..self }
    }
}

pub fn is_gem(item: &CatalogItem) -> bool {
    item.vote_average >= GEM_MIN_RATING
        && item.popularity < GEM_MAX_POPULARITY
        && item.vote_count >= 150
}

pub(crate) fn meta(
    key: &str,
    args: serde_json::Value,
    reason: Option<serde_json::Value>,
) -> Option<serde_json::Value> {
    let mut m = json!({ "title_key": key, "title_args": args });
    if let (Some(r), Some(obj)) = (reason, m.as_object_mut()) {
        obj.insert("reason".to_string(), r);
    }
    Some(m)
}

/// The names of a row about one title.
pub(crate) struct About<'n> {
    key: &'n str,
    kind: &'n str,
    title: String,
    archetype: &'n str,
}

/// The keys of the best `most` of `about`, the best first and those with one score by their key.
/// Each comes with about its score, and two that are further than `apart` from each other are in
/// their right order: only the others are asked for their exact score.
fn best_first<T: Copy>(
    mut about: Vec<(f32, T)>,
    apart: f32,
    most: usize,
    exactly: impl Fn(T) -> f32,
    key: impl Fn(T) -> u32,
) -> Vec<u32> {
    let nearest = |a: &(f32, T), b: &(f32, T)| b.0.total_cmp(&a.0);
    if most > 0 && about.len() > most {
        let (_, last, _) = about.select_nth_unstable_by(most - 1, nearest);
        let least = last.0 - apart;
        about.retain(|one| one.0 >= least);
    }
    about.sort_unstable_by(nearest);
    let mut found: Vec<u32> = Vec::with_capacity(about.len());
    let mut close: Vec<(f32, u32)> = Vec::new();
    for group in about.chunk_by(|a, b| a.0 - b.0 <= apart) {
        if found.len() >= most {
            break;
        }
        if let [(_, one)] = group {
            found.push(key(*one));
            continue;
        }
        close.clear();
        close.extend(group.iter().map(|(_, one)| (exactly(*one), key(*one))));
        close.sort_unstable_by(|a, b| {
            let better = b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal);
            better.then(a.1.cmp(&b.1))
        });
        found.extend(close.iter().map(|(_, key)| *key));
    }
    found.truncate(most);
    found
}

impl<'a> PageContext<'a> {
    /// A title of the profile's own lists (saved, recent): any surface rule and age rule of the page, but not the audience rule (a parent's list may hold children's titles).
    pub(crate) fn personal_ok(&self, item: &CatalogItem) -> bool {
        !item.adult
            && (self.is_kids() || !self.childrens_title(item))
            && (self.surface == "both"
                || item.media_type == self.surface
                || item.media_type == "both")
            && self
                .genre_spec
                .is_none_or(|g| g.matches(item, &self.facts()))
            && self.maturity_allows(item)
            && self.allowed_by_nets(item)
    }

    pub(crate) fn vector_of(&self, key: u32) -> Option<Vec<f32>> {
        let ix = self.vectors.index_of(key)?;
        if self.vectors.is_zero_row(ix) {
            return None;
        }
        Some(self.vectors.get_f32(ix))
    }

    /// The mean of the vectors of some titles, each with a weight, normalised; None when none has a vector.
    pub(crate) fn taste_of(&self, parts: &[(u32, f32)]) -> Option<Vec<f32>> {
        let mut sum = vec![0f32; self.vectors.dims];
        let mut any = false;
        for (key, w) in parts {
            if let Some(v) = self.vector_of(*key) {
                for (a, x) in sum.iter_mut().zip(&v) {
                    *a += w * x;
                }
                any = true;
            }
        }
        if !any {
            return None;
        }
        l2_normalize(&mut sum);
        Some(sum)
    }

    /// The scope of a genre page's personal rows: the titles of its rows so far, in page order, and their centre. None off a genre page or without vectors.
    pub(crate) fn page_scope(&self, rows: &[Row]) -> Option<PageScope> {
        self.genre.as_ref()?;
        let mut seen: HashSet<u32> = HashSet::default();
        let keys: Vec<u32> = rows
            .iter()
            .flat_map(|r| r.items.iter().map(|i| i.id))
            .filter(|k| seen.insert(*k))
            .collect();
        // Each vector is needed twice, for the centre and for how near it is to that.
        let dims = self.vectors.dims.max(1);
        let mut held: Vec<usize> = Vec::with_capacity(keys.len());
        let mut centred: Vec<f32> = Vec::with_capacity(keys.len() * dims);
        let mut centre = vec![0f32; dims];
        let mut in_centre = 0usize;
        for (at, key) in keys.iter().enumerate() {
            let row = self.vectors.index_of(*key);
            let Some(row) = row.filter(|row| !self.vectors.is_zero_row(*row)) else {
                continue;
            };
            let one = self.centred_vector(row);
            if at < PAGE_CENTRE_TITLES {
                centre.iter_mut().zip(&one).for_each(|(a, x)| *a += x);
                in_centre += 1;
            }
            held.push(row);
            centred.extend(one);
        }
        if in_centre == 0 {
            return None;
        }
        l2_normalize(&mut centre);
        let near = centred
            .chunks_exact(dims)
            .map(|one| cosine_sim(&centre, one));
        let fits = held
            .into_iter()
            .zip(near.map(|near| PAGE_FIT_WEIGHT * near))
            .collect();
        Some(PageScope { keys, fits })
    }

    /// Whether a personal row of this page may show this title, whoever the viewer is.
    fn personal_fits(&self, item: &CatalogItem) -> bool {
        self.matches_filters(item)
            && self.member_ok(item)
            && self.reliable(item)
            && (self.is_kids() || !self.childrens_title(item))
    }

    /// The best titles for a personal row, as many as a row looks at, ranked by closeness to
    /// `taste`, the vector of `centre`, plus a little quality. `gems_only` keeps the hidden
    /// favourites. They are chosen among the `depth` titles nearest to it. On a genre page every
    /// title of the page is weighed instead, and closeness to the page's centre counts as well.
    fn rank_by_taste(
        &self,
        centre: Centre,
        taste: &[f32],
        depth: usize,
        gems_only: bool,
        choice: Choice<'_>,
    ) -> Vec<&'a CatalogItem> {
        let (catalog, vectors) = (self.catalog, self.vectors);
        let allowed = |row: usize| {
            let key = vectors.ids[row];
            !choice.taken.contains(&key) && {
                let judge = || {
                    catalog
                        .get(&key)
                        .is_some_and(|item| self.personal_fits(item))
                };
                match choice.verdicts {
                    Some(known) => known.of(row, judge),
                    None => judge(),
                }
            }
        };
        let quality = self.data.quality_by_row();
        let score = |row: usize, likeness: f32, fit: f32| {
            likeness + fit + 0.25 * (quality[row] / 35.0).min(1.5)
        };
        let asked = vectors.asked(taste);
        // The score by about how near a title is, its row, and its fit.
        let about: Vec<(f32, (usize, f32))> = match choice.page {
            Some(page) => page
                .fits
                .iter()
                .filter(|(row, _)| allowed(*row))
                .filter(|(row, _)| {
                    !gems_only || catalog.get(&vectors.ids[*row]).is_some_and(is_gem)
                })
                .map(|(row, fit)| (score(*row, asked.about(*row), *fit), (*row, *fit)))
                .collect(),
            None => {
                let near = self
                    .data
                    .near(centre, taste, depth, gems_only.then_some(GEMS));
                let mut near: Vec<(f32, u32, Near)> = near
                    .iter()
                    .filter(|one| allowed(one.row as usize))
                    .map(|one| {
                        (
                            quality[one.row as usize],
                            vectors.ids[one.row as usize],
                            *one,
                        )
                    })
                    .collect();
                if near.len() > RANKED {
                    near.select_nth_unstable_by(RANKED, |a, b| {
                        b.0.total_cmp(&a.0).then(a.1.cmp(&b.1))
                    });
                    near.truncate(RANKED);
                }
                near.into_iter()
                    .filter(|(_, _, one)| !one.likeness.is_nan())
                    .map(|(_, _, one)| (one.row as usize, one.likeness))
                    .map(|(row, likeness)| (score(row, likeness, 0.0), (row, 0.0)))
                    .collect()
            }
        };
        let apart = 2.0 * (asked.doubt() + ROUNDING);
        let exactly = |(row, fit): (usize, f32)| score(row, asked.exactly(row), fit);
        best_first(about, apart, ROW_DEPTH, exactly, |(row, _)| {
            vectors.ids[row]
        })
        .into_iter()
        .filter_map(|key| catalog.get(&key))
        .collect()
    }

    /// The titles from `keys` without a taste (a profile with no history): quality order shaken per session.
    pub(crate) fn rank_by_session(
        &self,
        keys: &[u32],
        taken: &HashSet<u32>,
        gems_only: bool,
        salt: usize,
    ) -> Vec<&CatalogItem> {
        let mut cands: Vec<(f32, &CatalogItem)> = self
            .eligible(keys, taken, false)
            .into_iter()
            .filter(|i| (self.is_kids() || !self.childrens_title(i)) && (!gems_only || is_gem(i)))
            // up to 150 films and 150 series (series have larger popularity numbers and would fill the first 300 alone)
            .scan((0usize, 0usize), |n, i| {
                let slot = if i.media_type == "tv" {
                    &mut n.1
                } else {
                    &mut n.0
                };
                *slot += 1;
                Some((*slot <= 150).then_some(i))
            })
            .flatten()
            .enumerate()
            .map(|(rank, i)| {
                (
                    40.0 * entry_noise(self.session, salt + i.id as usize) - rank as f32,
                    i,
                )
            })
            .collect();
        cands.sort_by(|a, b| {
            b.0.partial_cmp(&a.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.1.id.cmp(&b.1.id))
        });
        cands.into_iter().map(|c| c.1).collect()
    }

    pub(crate) fn list_row(
        &self,
        least: usize,
        keys: &[u32],
        archetype: &str,
        key: &str,
        reason: &str,
    ) -> Option<Row> {
        let items: Vec<&CatalogItem> = keys
            .iter()
            .filter_map(|k| self.catalog.get(k))
            .filter(|i| self.personal_ok(i))
            .take(15)
            .collect();
        // The title is the key until the page fills in the words.
        let mut r = self.row_of_at_least(least, key, "personal", &items)?;
        r.archetype = archetype.to_string();
        r.meta = meta(key, json!({}), Some(json!({ "kind": reason })));
        Some(r)
    }

    /// A row about one title (its neighbours, on a genre page among the page's own titles); the row title and its reason name that title.
    pub(crate) fn about_title_row(
        &self,
        anchor: &CatalogItem,
        about: About<'_>,
        choice: Choice<'_>,
    ) -> Option<Row> {
        let About {
            key,
            kind,
            title,
            archetype,
        } = about;
        let v = self.vector_of(anchor.id)?;
        let ranked = self.rank_by_taste(Centre::Title(anchor.id), &v, 400, false, choice);
        let mut r = self.row_of(&title, "personal", &ranked)?;
        r.archetype = archetype.to_string();
        r.meta = meta(
            key,
            json!({ "title": anchor.title.as_str() }),
            Some(
                json!({ "kind": kind, "title": anchor.title.as_str(), "id": anchor.title_id, "media_type": anchor.media_type.as_str() }),
            ),
        );
        Some(r)
    }

    /// The titles the page may show, best quality first, for a profile without history on a page whose scope the popularity chart leaves nearly empty (Stand-up,
    /// Black Stories, Documentaries): the scope's own titles, up to SCOPE_POOL.
    fn scope_keys(&self) -> Vec<u32> {
        let mut v: Vec<&CatalogItem> = self
            .catalog
            .values()
            .filter(|i| self.matches_filters(i) && self.member_ok(i) && self.reliable(i))
            .collect();
        self.catalog.sort_by_quality(&mut v);
        v.into_iter().take(SCOPE_POOL).map(|i| i.id).collect()
    }

    /// The titles the page's Top 10 rows will hold (the most popular of each type the page may show): a profile without history must not meet them again in its
    /// Top Picks (place_charts strips a Top 10 title out of every other row, which left the Home page's Top Picks under six titles and dropped it).
    fn chart_ids(&self) -> HashSet<u32> {
        let mut out: HashSet<u32> = HashSet::default();
        if self.genre.is_some() {
            return out;
        }
        for t in ["movie", "tv"] {
            out.extend(
                self.catalog
                    .chart_keys
                    .iter()
                    .filter_map(|k| self.catalog.get(k))
                    .filter(|i| {
                        i.media_type == t
                            && self.matches_filters(i)
                            && !self
                                .fresh
                                .is_upcoming(&i.media_type, i.title_id, &self.today_ymd)
                    })
                    .take(crate::page::TOP_N)
                    .map(|i| i.id),
            );
        }
        out
    }

    /// A row's candidates for a profile without history: the popularity chart's first `chart` titles the page may show (the gems list for `gems_only`), shaken per session;
    /// when the page's scope leaves fewer than a row of them, the scope's own titles instead (its gems: rated 7 or more and little watched).
    fn session_pool(
        &self,
        chart: usize,
        used: &HashSet<u32>,
        gems_only: bool,
        salt: usize,
        page: Option<&PageScope>,
    ) -> Vec<&CatalogItem> {
        // a genre page's own titles, best quality first, shaken per session
        if let Some(p) = page {
            let ranked = self.rank_by_session(&p.keys, used, gems_only, salt);
            return if gems_only {
                ranked
            } else {
                blend_types(ranked)
            };
        }
        let from_chart = if gems_only {
            self.rank_by_session(self.catalog.gem_keys.as_slice(), used, true, salt)
        } else {
            self.rank_by_session(
                &self.catalog.chart_keys[..self.catalog.chart_keys.len().min(chart)],
                used,
                false,
                salt,
            )
        };
        if from_chart.len() >= crate::page::COHERENCE_MIN_ITEMS {
            return blend_types(from_chart);
        }
        let scope = self.scope_keys();
        let ranked = self.rank_by_session(&scope, used, false, salt);
        if gems_only {
            ranked
                .into_iter()
                .filter(|i| i.vote_average >= 7.0 && i.popularity < GEM_MAX_POPULARITY)
                .collect()
        } else {
            blend_types(ranked)
        }
    }

    /// All personal rows of this page. `taken` holds the titles other rows of the page already use; discovery rows avoid them and avoid the profile's own titles.
    /// A children's genre page carries no Top Picks and no Next Watch. On a genre page `page` holds the
    /// page's own titles: every personal row chooses among them.
    pub(crate) fn build_personal_rows(
        &self,
        taken: &HashSet<u32>,
        page: Option<&PageScope>,
        pool: Option<&SharedPagePool>,
    ) -> Vec<Row> {
        let verdicts = pool.map(|pool| &*pool.verdicts);
        let choice = Choice {
            page,
            verdicts,
            taken,
        };
        let own_lists = self.signals;
        let nothing = crate::signals::Signals::default();
        // with consent off the profile's lists are drawn, and nothing is recommended from them
        let sig = if own_lists.personal {
            own_lists
        } else {
            &nothing
        };
        let kids_genre_page = self.is_kids() && self.genre.is_some();
        let own: HashSet<u32> = sig
            .saved
            .iter()
            .chain(&sig.recent)
            .chain(&sig.liked)
            .copied()
            .collect();
        let mut rows: Vec<Row> = Vec::new();
        let on_home = self.genre.is_none() && self.language.is_none();
        if on_home {
            if let Some(r) = self.list_row(
                1,
                &own_lists.recent,
                "continue",
                "row.continue_watching",
                "continue",
            ) {
                rows.push(r);
            }
            if let Some(r) = self.list_row(1, &own_lists.saved, "list", "row.my_list", "saved") {
                rows.push(r);
            }
        }
        let mut used: HashSet<u32> = taken.clone();
        used.extend(own.iter().copied());
        if let Some(pool) = pool {
            for c in &pool.charts {
                used.extend(c.items.iter().map(|i| i.id));
            }
        } else {
            used.extend(self.chart_ids());
        }
        // titles of the profile in the order of use for anchors: the latest watched first, then liked, then saved
        let anchors = |keys: &[u32], skip: &HashSet<u32>| -> Vec<&CatalogItem> {
            keys.iter()
                .filter(|k| !skip.contains(*k))
                .filter_map(|k| self.catalog.get(k))
                .filter(|i| self.personal_ok(i))
                .collect()
        };
        let mut anchor_used: HashSet<u32> = HashSet::default();
        // Because You Watched <title>: up to two of the latest watched titles
        for a in anchors(&sig.recent, &anchor_used).into_iter().take(2) {
            anchor_used.insert(a.id);
            if let Some(r) = self.about_title_row(
                a,
                About {
                    key: "row.because_you_watched",
                    kind: "because_you_watched",
                    title: format!("Because You Watched {}", a.title),
                    archetype: "byw",
                },
                choice.past(&used),
            ) {
                r.items.iter().for_each(|i| {
                    used.insert(i.id);
                });
                rows.push(r);
            }
        }
        // More Like <title>: a liked or saved title
        let liked_first: Vec<u32> = sig.liked.iter().chain(&sig.saved).copied().collect();
        if let Some(a) = anchors(&liked_first, &anchor_used).into_iter().next() {
            anchor_used.insert(a.id);
            if let Some(r) = self.about_title_row(
                a,
                About {
                    key: "row.more_like",
                    kind: "more_like",
                    title: format!("More Like {}", a.title),
                    archetype: "more_like",
                },
                choice.past(&used),
            ) {
                r.items.iter().for_each(|i| {
                    used.insert(i.id);
                });
                rows.push(r);
            }
        }
        // the profile's taste: recent titles weigh most, then liked, then saved; none of it for a new profile
        let mut parts: Vec<(u32, f32)> = Vec::new();
        for (n, k) in sig.recent.iter().take(8).enumerate() {
            parts.push((*k, 1.0 * 0.85f32.powi(n as i32)));
        }
        for k in sig.liked.iter().take(10) {
            parts.push((*k, 1.2));
        }
        for k in sig.saved.iter().take(10) {
            parts.push((*k, 0.8));
        }
        let taste = self.taste_of(&parts);
        // Picked for You Today and Gems for You look around the same point.
        if let (Some(taste), None) = (&taste, page) {
            let gems = (GEMS_DEPTH, GEMS);
            self.data
                .near_both(&Centre::of(&parts), taste, PICKED_DEPTH, gems);
        }
        // Picked for You Today
        let top = match &taste {
            Some(t) => self.rank_by_taste(
                Centre::of(&parts),
                t,
                PICKED_DEPTH,
                false,
                choice.past(&used),
            ),
            None if kids_genre_page => Vec::new(),
            None => self.session_pool(1500, &used, false, 100_003, page),
        };
        if let Some(mut r) = self.row_of("Picked for You Today", "personal", &top) {
            r.archetype = "top_picks".to_string();
            r.meta = meta(
                "row.todays_top_picks",
                json!({}),
                Some(json!({ "kind": if taste.is_some() { "taste" } else { "popular" } })),
            );
            r.items.iter().for_each(|i| {
                used.insert(i.id);
            });
            rows.push(r);
        }
        let composed = self.composed_rows();
        // Watch Next: close to the latest watched titles; a profile without history gets well liked titles chosen by its session
        let latest: Vec<(u32, f32)> = sig.recent.iter().take(3).map(|k| (*k, 1.0)).collect();
        let next = match self.taste_of(&latest) {
            Some(t) => self.rank_by_taste(Centre::of(&latest), &t, 600, false, choice.past(&used)),
            None if composed && !kids_genre_page => {
                self.session_pool(3000, &used, false, 300_007, page)
            }
            None => Vec::new(),
        };
        if let Some(mut r) = self.row_of("Watch Next", "personal", &next) {
            r.archetype = "next_watch".to_string();
            r.meta = meta(
                "row.your_next_watch",
                json!({}),
                Some(json!({ "kind": if sig.recent.is_empty() { "popular" } else { "recent" } })),
            );
            r.items.iter().for_each(|i| {
                used.insert(i.id);
            });
            rows.push(r);
        }
        // You Might Love These: near what the profile liked or saved (not what it watched last); on every composed page, and for a new profile by session
        if on_home || composed {
            let chosen: Vec<(u32, f32)> = sig
                .liked
                .iter()
                .take(10)
                .map(|k| (*k, 1.0))
                .chain(sig.saved.iter().take(10).map(|k| (*k, 0.8)))
                .collect();
            let love = match self.taste_of(&chosen) {
                Some(t) => {
                    self.rank_by_taste(Centre::of(&chosen), &t, 800, false, choice.past(&used))
                }
                None if composed => self.session_pool(4000, &used, false, 400_009, page),
                None => Vec::new(),
            };
            if let Some(mut r) = self.row_of("You Might Love These", "personal", &love) {
                r.archetype = "love_these".to_string();
                r.meta = meta(
                    "row.we_think_youll_love",
                    json!({}),
                    Some(
                        json!({ "kind": if sig.liked.is_empty() && sig.saved.is_empty() { "popular" } else { "liked" } }),
                    ),
                );
                r.items.iter().for_each(|i| {
                    used.insert(i.id);
                });
                rows.push(r);
            }
            if let Some(r) = self.list_row(
                3,
                &sig.liked,
                "favourites",
                "row.familiar_favourites",
                "liked",
            ) {
                rows.push(r);
            }
        }
        // Gems for You: hidden favourites near the taste, or the best of them for a new profile
        let gems = match &taste {
            Some(t) => {
                self.rank_by_taste(Centre::of(&parts), t, GEMS_DEPTH, true, choice.past(&used))
            }
            None => self.session_pool(0, &used, true, 200_017, page),
        };
        if let Some(mut r) = self.row_of("Gems for You", "personal", &gems) {
            r.archetype = "gems".to_string();
            r.meta = meta(
                "row.gems_for_you",
                json!({}),
                Some(json!({ "kind": if taste.is_some() { "taste" } else { "popular" } })),
            );
            rows.push(r);
        }
        rows
    }

    /// Pre-baked candidate list for Everyone's Watching without `taken` filtering, for shared row pools.
    pub(crate) fn build_popular_row_pool(&self) -> Option<Row> {
        let row_items: Vec<crate::page::RowItem> = self
            .catalog
            .chart_keys
            .iter()
            .filter_map(|k| self.catalog.get(k))
            .filter(|i| {
                self.matches_filters(i)
                    && i.has_poster()
                    && i.has_overview()
                    && !self
                        .fresh
                        .is_upcoming(&i.media_type, i.title_id, &self.today_ymd)
            })
            .filter(|i| self.is_kids() || !self.childrens_title(i))
            .take(crate::page::TOP_N + POPULAR_ROW + crate::page::FIRST_SCREEN * 6)
            .map(crate::page::RowItem::from_catalog)
            .collect();
        if row_items.len() < crate::page::TOP_N + 10 {
            return None;
        }
        Some(Row {
            title: "Everyone's Watching".to_string(),
            archetype: "popular".to_string(),
            kind: "popular".to_string(),
            items: row_items,
            meta: meta("row.everyones_watching", json!({}), None),
        })
    }

    pub(crate) fn filter_popular_row(pool: Option<&Row>, taken: &HashSet<u32>) -> Option<Row> {
        let pool = pool?;
        let items: Vec<crate::page::RowItem> = pool
            .items
            .iter()
            .filter(|i| !taken.contains(&i.id))
            .skip(crate::page::TOP_N)
            .take(POPULAR_ROW)
            .cloned()
            .collect();
        if items.len() < 10 {
            return None;
        }
        let mut r = pool.clone();
        r.items = items;
        Some(r)
    }

    /// Everyone's Watching: the most popular titles this page may show after its Top 10, up to POPULAR_ROW titles.
    pub(crate) fn build_popular_row(&self, taken: &HashSet<u32>) -> Option<Row> {
        let items: Vec<&CatalogItem> = self
            .catalog
            .chart_keys
            .iter()
            .filter_map(|k| self.catalog.get(k))
            .filter(|i| {
                !taken.contains(&i.id)
                    && self.catalog.new_or_coming(i.id)
                    && self.matches_filters(i)
                    && i.has_poster()
                    && i.has_overview()
                    && !self
                        .fresh
                        .is_upcoming(&i.media_type, i.title_id, &self.today_ymd)
            })
            .filter(|i| self.is_kids() || !self.childrens_title(i))
            .skip(crate::page::TOP_N)
            .take(POPULAR_ROW)
            .collect();
        if items.len() < 10 {
            return None;
        }
        let row_items: Vec<crate::page::RowItem> = items
            .iter()
            .map(|i| crate::page::RowItem::from_catalog(i))
            .collect();
        Some(Row {
            title: "Everyone's Watching".to_string(),
            archetype: "popular".to_string(),
            kind: "popular".to_string(),
            items: row_items,
            meta: meta("row.everyones_watching", json!({}), None),
        })
    }

    /// Pre-baked New Releases candidates without `taken` filtering, for shared row pools.
    pub(crate) fn build_new_row_pool(&self) -> Option<Row> {
        let today = self.today_days;
        let mut items: Vec<&CatalogItem> = self
            .fresh
            .items
            .iter()
            .filter(|f| {
                server_catalog::fresh::parse_days(&f.release_date)
                    .is_some_and(|d| (0..=NEW_RELEASE_DAYS).contains(&(today - d)))
            })
            .filter_map(|f| {
                self.catalog
                    .get(&server_catalog::catalog::item_key(&f.media_type, f.id))
            })
            .filter(|i| {
                self.catalog.new_or_coming(i.id)
                    && self.matches_filters(i)
                    && i.has_poster()
                    && i.has_overview()
                    && self.reliable(i)
            })
            .collect();
        items.sort_by(|a, b| {
            b.popularity
                .partial_cmp(&a.popularity)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.id.cmp(&b.id))
        });
        let row_items: Vec<crate::page::RowItem> = items
            .into_iter()
            .take(crate::page::ROW_SIZE * 4)
            .map(crate::page::RowItem::from_catalog)
            .collect();
        if row_items.len() < 3 {
            return None;
        }
        Some(Row {
            title: "New Releases".to_string(),
            archetype: "new".to_string(),
            kind: "new".to_string(),
            items: row_items,
            meta: meta("row.new_releases", json!({}), None),
        })
    }

    pub(crate) fn filter_new_row(pool: Option<&Row>, taken: &HashSet<u32>) -> Option<Row> {
        let pool = pool?;
        let items: Vec<crate::page::RowItem> = pool
            .items
            .iter()
            .filter(|i| !taken.contains(&i.id))
            .take(crate::page::ROW_SIZE)
            .cloned()
            .collect();
        if items.len() < 3 {
            return None;
        }
        let mut r = pool.clone();
        r.items = items;
        Some(r)
    }

    /// Titles that came out in the last weeks (the real release dates of fresh.json), best known first; None when fewer than six.
    pub(crate) fn build_new_row(&self, taken: &HashSet<u32>) -> Option<Row> {
        let today = self.today_days;
        let mut items: Vec<&CatalogItem> = self
            .fresh
            .items
            .iter()
            .filter(|f| {
                server_catalog::fresh::parse_days(&f.release_date)
                    .is_some_and(|d| (0..=NEW_RELEASE_DAYS).contains(&(today - d)))
            })
            .filter_map(|f| {
                self.catalog
                    .get(&server_catalog::catalog::item_key(&f.media_type, f.id))
            })
            .filter(|i| {
                !taken.contains(&i.id)
                    && self.catalog.new_or_coming(i.id)
                    && self.matches_filters(i)
                    && i.has_poster()
                    && i.has_overview()
                    && self.reliable(i)
            })
            .collect();
        items.sort_by(|a, b| {
            b.popularity
                .partial_cmp(&a.popularity)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.id.cmp(&b.id))
        });
        let mut r = self.row_of_any("New Releases", "new", &items)?;
        r.archetype = "new".to_string();
        r.meta = meta("row.new_releases", json!({}), None);
        Some(r)
    }
}

#[cfg(test)]
mod order_tests {
    use super::best_first;

    #[test]
    fn scores_that_are_nearly_right_give_the_order_of_the_right_ones() {
        let mut state = 7_u32;
        let mut roll = |sides: u32| {
            state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (state >> 16) % sides
        };
        const APART: f32 = 0.02;
        for count in [0, 1, 59, 60, 61, 400] {
            // Few enough different scores that some are the same.
            let exact: Vec<f32> = (0..count).map(|_| roll(300) as f32 / 300.0).collect();
            let about: Vec<(f32, usize)> = (0..count as usize)
                .map(|at| {
                    let off = roll(2001) as f32 / 1000.0 - 1.0;
                    (exact[at] + off * APART * 0.499, at)
                })
                .collect();
            let mut wanted: Vec<u32> = (0..count).collect();
            wanted.sort_by(|a, b| {
                let score = |key: &u32| exact[*key as usize];
                score(b).total_cmp(&score(a)).then(a.cmp(b))
            });
            wanted.truncate(60);
            let asked = std::cell::Cell::new(0);
            let exactly = |at: usize| {
                asked.set(asked.get() + 1);
                exact[at]
            };
            let found = best_first(about, APART, 60, exactly, |at| at as u32);
            assert_eq!(found, wanted, "of {count}");
            assert!(
                count < 400 || asked.get() < 200,
                "asked {} times",
                asked.get()
            );
        }
    }
}
