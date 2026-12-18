//! The page: which kinds of rows are built, in which order, and where they are placed among each other.
use super::*;

/// A page made from requests needs this many request rows, else it is built the older way.
const REQUEST_PAGE_MIN_ROWS: usize = 8;
/// A page of composed rows needs this many; below it the page is built the older way.
const COMPOSED_PAGE_MIN_ROWS: usize = 1; // a thin page shows what it has

/// The ids of the titles already in a row of the page.
fn taken_ids(rows: &[Row]) -> HashSet<u32> {
    rows.iter()
        .flat_map(|r| r.items.iter().map(|i| i.id))
        .collect()
}

/// The ids in the first screen of every row of the page (composed pages keep only these unique across rows).
fn first_screen_ids(rows: &[Row]) -> HashSet<u32> {
    rows.iter()
        .flat_map(|r| r.items.iter().take(FIRST_SCREEN).map(|i| i.id))
        .collect()
}

/// The titles of the rows already on the page, lower case.
fn lower_titles(rows: &[Row]) -> HashSet<String> {
    rows.iter().map(|r| r.title.to_lowercase()).collect()
}

/// Inserts extra rows at positions `first`, `first + 3`, `first + 6` ... (or at the end when the page is shorter), keeping the first rows of the page.
fn interleave(rows: &mut Vec<Row>, extra: Vec<Row>, first: usize) {
    for (n, r) in extra.into_iter().enumerate() {
        let at = (first + 3 * n).min(rows.len());
        rows.insert(at, r);
    }
}

impl<'a> PageContext<'a> {
    /// A children's profile (age limited to children).
    pub(crate) fn is_kids(&self) -> bool {
        self.tier.is_kids()
    }

    /// A page of no genre, no language and no animation split: Home, Films or Series.
    pub(crate) fn is_plain_page(&self) -> bool {
        self.genre.is_none() && self.language.is_none() && self.animation.is_none()
    }

    /// Pre-baked non-personal row pools shared across all sessions for one `(dataset, surface, genre, tier, slot)`.
    pub fn prebake_shared_pool(&self, collection: Option<&str>) -> SharedPagePool {
        if let Some(id) = collection {
            let collection_rows = if id.starts_with("kids_") {
                self.build_kids_collection(id).map(|found| found.0)
            } else {
                self.build_mood_collection(id).map(|found| found.0)
            };
            return SharedPagePool {
                collection_rows,
                requests: None,
                clusters: None,
                charts: Vec::new(),
                new_row_pool: None,
                popular_row_pool: None,
                hero_pool: None,
                en_tiles_tier: self.tier.as_str(),
                en_tiles: rustc_hash::FxHashMap::default(),
            };
        }

        let requests = self.request_page().then(|| self.prebake_request_pool());
        let needs_clusters = self.language.is_none()
            && self.genre.is_none()
            && self.animation.is_none()
            && !(self.tier.is_kids() && self.profiles.has_profiles())
            && requests.as_ref().is_none_or(|r| {
                let floor = if r.composed {
                    COMPOSED_PAGE_MIN_ROWS
                } else {
                    REQUEST_PAGE_MIN_ROWS
                };
                r.requests.len() < floor
            });
        let clusters = needs_clusters.then(|| self.prebake_cluster_pool());
        let charts = self.build_chart_rows();
        let composed = self.composed_rows();
        let new_row_pool =
            if self.language.is_none() && self.animation.is_none() && (!self.is_kids() || composed)
            {
                self.build_new_row_pool()
            } else {
                None
            };
        let popular_row_pool = if composed
            && (self.genre.is_none() || self.is_kids())
            && self.language.is_none()
            && self.animation.is_none()
        {
            self.build_popular_row_pool()
        } else {
            None
        };
        let hero_pool = Some(std::sync::Arc::new(crate::hero::HeroPool::build(
            self.data,
            self.tier,
            self.surface,
            self.genre_spec,
        )));
        SharedPagePool {
            collection_rows: None,
            requests,
            clusters,
            charts,
            new_row_pool,
            popular_row_pool,
            hero_pool,
            en_tiles_tier: self.tier.as_str(),
            en_tiles: rustc_hash::FxHashMap::default(),
        }
    }

    /// Assemble one user's personalized page from a pre-baked `SharedPagePool`.
    pub fn build_page_from_pool(&self, pool: &SharedPagePool) -> Vec<Row> {
        let by_request = pool.requests.is_some();
        let mut rows = match &pool.requests {
            Some(req_pool) => self.build_request_page_from_pool(req_pool),
            None => Vec::new(),
        };
        let floor = if self.composed_rows() {
            COMPOSED_PAGE_MIN_ROWS
        } else {
            REQUEST_PAGE_MIN_ROWS
        };
        let by_request =
            by_request && rows.iter().filter(|r| r.archetype != "trending").count() >= floor;
        if !by_request && !(self.composed_rows() && self.request_page()) {
            rows = match (&pool.clusters, self.own_builder_page()) {
                (_, Some(own)) => own,
                (Some(cluster_pool), None) => self.cluster_page_from_pool(cluster_pool),
                (None, None) => self.build_page_rows_inner(),
            };
        }
        self.layer_season(&mut rows, by_request);
        self.layer_kids_banners(&mut rows);
        if by_request {
            self.layer_night(&mut rows);
        } else {
            self.layer_feel(&mut rows);
        }
        self.layer_personal_with_pool(&mut rows, Some(pool));
        self.layer_hygiene(&mut rows);
        rows = self.place_charts_with(rows, Some(&pool.charts));
        Self::dedup_remakes(&mut rows);
        rows
    }

    fn dedup_remakes(rows: &mut [Row]) {
        // another version of the same title (a remake, a re-release) is not a second suggestion in one row
        for row in rows {
            let mut seen: HashSet<(String, String)> = HashSet::default();
            row.items.retain(|i| {
                seen.insert((
                    i.media_type.clone(),
                    server_catalog::people::normalise(&i.title),
                ))
            });
        }
    }

    /// The page for this request: rows from the builder for the page kind, then the Top 10 rows are placed by value among
    /// them (see `place_charts`).
    pub fn build_page(&self) -> Vec<Row> {
        let rows = self.build_page_rows();
        let mut rows = self.place_charts(rows);
        Self::dedup_remakes(&mut rows);
        rows
    }

    /// The rows of the page, layer by layer.
    pub(crate) fn build_page_rows(&self) -> Vec<Row> {
        // with request rows on, the topic rows of the page come from requests (page/requests.rs); a genre page that gets too few falls back to its own builder
        let by_request = self.request_page();
        let mut rows = if by_request {
            self.build_request_page()
        } else {
            Vec::new()
        };
        // a page of composed rows is what its supply gives; the older request page needs a full first screen
        let floor = if self.composed_rows() {
            COMPOSED_PAGE_MIN_ROWS
        } else {
            REQUEST_PAGE_MIN_ROWS
        };
        let by_request =
            by_request && rows.iter().filter(|r| r.archetype != "trending").count() >= floor;
        // a page of composed rows never falls back to the older builders: what its supply gives is the page
        if !by_request && !(self.composed_rows() && self.request_page()) {
            rows = self.build_page_rows_inner();
        }
        self.layer_season(&mut rows, by_request);
        self.layer_kids_banners(&mut rows);
        if by_request {
            self.layer_night(&mut rows)
        } else {
            self.layer_feel(&mut rows)
        }
        self.layer_personal(&mut rows);
        self.layer_hygiene(&mut rows);
        rows
    }

    /// Collection banners (an event, a mood) and up to two seasonal rows (from the row vocabulary, only inside their calendar window) near the top of the home, films and series pages.
    fn layer_season(&self, rows: &mut Vec<Row>, by_request: bool) {
        if !(self.is_plain_page() && !self.is_kids() && !self.taxonomy.entries.is_empty()) {
            return;
        }
        // the collection rows (an event's banner, a mood) are built first so the seasonal rows take what is left
        let collections = self.build_collection_rows(&taken_ids(rows), 4);
        rows.extend(collections);
        // a page made from requests has its seasonal rows already (calendar requests)
        if by_request {
            return;
        }
        let used = taken_ids(rows);
        let titles = lower_titles(rows);
        // sub groups of the season's pool when they exist, the flat keyword rows otherwise
        let seasonal = {
            let sub = self.build_seasonal_sub_rows(&used);
            if sub.is_empty() {
                self.build_seasonal_rows(&used)
            } else {
                sub
            }
        };
        for (n, row) in seasonal
            .into_iter()
            .filter(|r| !titles.contains(&r.title.to_lowercase()))
            .enumerate()
        {
            let at = (if n == 0 { 2 } else { 5 + n }).min(rows.len());
            rows.insert(at, row);
        }
    }

    /// A children's page gets its banner collections (named ones and the ones in season), placed by slot like the adult banners.
    fn layer_kids_banners(&self, rows: &mut Vec<Row>) {
        if !(self.is_kids() && self.kids_entries && self.is_plain_page()) {
            return;
        }
        let banners = self.build_kids_collection_rows(&taken_ids(rows), 3);
        rows.extend(banners);
    }

    /// Rows about how the titles feel and what they are about: late night moods lead a night page, vibe rows, attribute rows, topic rows and one mood row are mixed in.
    /// Every page that is not a children's or a language page gets them.
    fn layer_feel(&self, rows: &mut Vec<Row>) {
        if self.is_kids() || self.language.is_some() || self.animation.is_some() {
            return;
        }
        let used = taken_ids(rows);
        let mut night_rows: Vec<Row> = Vec::new();
        if self.late_night && self.genre.is_none() {
            night_rows.extend(self.build_mood_rows(&used, 2, true));
        }
        let mut taken = used;
        night_rows.iter().for_each(|r| {
            r.items.iter().for_each(|i| {
                taken.insert(i.id);
            })
        });
        // topic rows that carry only a genre name ("Comedies", "Documentary & Drama") are replaced by rows named for how their titles feel
        let before = rows.len();
        if self.genre.is_none() {
            rows.retain(|r| {
                !(r.kind.is_empty() && r.archetype == "thematic" && is_plain_genre_title(&r.title))
            });
        }
        let removed = before - rows.len();
        let titles = lower_titles(rows);
        let vibes: Vec<Row> = self
            .build_vibe_rows(&taken, 3 + removed.min(8))
            .into_iter()
            .filter(|r| !titles.contains(&r.title.to_lowercase()))
            .collect();
        let night = night_rows.len();
        let mut taken_all = taken;
        vibes.iter().for_each(|r| {
            r.items.iter().for_each(|i| {
                taken_all.insert(i.id);
            })
        });
        let attrs: Vec<Row> = self
            .build_attribute_rows(&taken_all, 2)
            .into_iter()
            .filter(|r| !titles.contains(&r.title.to_lowercase()))
            .collect();
        interleave(rows, night_rows, 1);
        interleave(rows, vibes, 3 + night);
        interleave(rows, attrs, 5 + night);
        // topic rows (what the titles are about), a few for each page
        let topic_rows = self.build_topic_rows(
            &taken_ids(rows),
            if self.genre.is_none() { 4 } else { 3 },
            &lower_titles(rows),
        );
        interleave(rows, topic_rows, 4 + night);
        // one mood row among the topic rows on a page without a genre
        if self.genre.is_none() && !self.late_night {
            let on_page = lower_titles(rows);
            let moods: Vec<Row> = self
                .build_mood_rows(&taken_ids(rows), 3, false)
                .into_iter()
                .filter(|r| !on_page.contains(&r.title.to_lowercase()))
                .take(1)
                .collect();
            interleave(rows, moods, 8);
        }
    }

    /// A night page made from requests leads with two late night mood rows.
    fn layer_night(&self, rows: &mut Vec<Row>) {
        if !(self.late_night && self.genre.is_none()) {
            return;
        }
        let moods = self.build_mood_rows(&taken_ids(rows), 2, true);
        interleave(rows, moods, 1);
    }

    /// Personal rows, New Releases and collections: added here, placed by slot in `place_charts`.
    /// On a page of composed rows every page gets them, children's pages included, and every page gets New Releases and Everyone's Watching filtered to its scope.
    fn layer_personal(&self, rows: &mut Vec<Row>) {
        self.layer_personal_with_pool(rows, None);
    }

    fn layer_personal_with_pool(&self, rows: &mut Vec<Row>, pool: Option<&SharedPagePool>) {
        let composed = self.composed_rows();
        if (self.is_kids() && !composed) || self.language.is_some() || self.animation.is_some() {
            return;
        }
        // composed rows share titles past their first screens, so personal rows avoid only what the first screens show
        let taken_now = if composed {
            first_screen_ids(rows)
        } else {
            taken_ids(rows)
        };
        // on a genre page the personal rows choose among the page's own titles
        let scope = self.page_scope(rows);
        let prebaked_charts = pool.map(|p| p.charts.as_slice());
        let mut extra =
            self.build_personal_rows_with_charts(&taken_now, scope.as_ref(), prebaked_charts);
        if self.genre.is_none() || composed {
            let mut taken_all = taken_now;
            extra.iter().for_each(|r| {
                r.items.iter().for_each(|i| {
                    taken_all.insert(i.id);
                })
            });
            let new_row = match pool {
                Some(p) => Self::filter_new_row(p.new_row_pool.as_ref(), &taken_all),
                None => self.build_new_row(&taken_all),
            };
            if let Some(r) = new_row {
                extra.push(r);
            }
            // Everyone's Watching: the plain pages and every children's page
            if composed && (self.genre.is_none() || self.is_kids()) {
                let popular_row = match pool {
                    Some(p) => Self::filter_popular_row(p.popular_row_pool.as_ref(), &taken_all),
                    None => self.build_popular_row(&taken_all),
                };
                if let Some(r) = popular_row {
                    extra.push(r);
                }
            }
        }
        rows.extend(extra);
    }

    /// Rows that do not belong on a page: a row named for adult content, and on a page without a genre a row of fewer than 8 titles (it looks unfinished next to full rows).
    fn layer_hygiene(&self, rows: &mut Vec<Row>) {
        rows.retain(|r| !is_suggestive_title(&r.title));
        if self.genre.is_none() {
            rows.retain(|r| r.meta.is_some() || r.items.len() >= 8);
        }
    }
}
