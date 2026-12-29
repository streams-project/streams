use server_domain::catalog::CatalogItem;

/// Bayesian quality score constants.
/// CalibratedRating(i) = (pop × vote + C × μ₀) / (pop + C)
/// Quality(i) = 2.0 × CalibratedRating + 4.5 × ln(1 + pop)
const C: f32 = 25.0;
const MU_0: f32 = 6.0;

/// Dirichlet-Normal Bayesian calibrated rating.
pub fn calibrated_rating(vote_average: f32, popularity: f32) -> f32 {
    (popularity * vote_average + C * MU_0) / (popularity + C)
}

/// Full quality score. Combines calibrated vote with log-popularity confidence.
pub fn bayesian_quality_score(vote_average: f32, popularity: f32) -> f32 {
    2.0 * calibrated_rating(vote_average, popularity) + 4.5 * (1.0 + popularity).ln()
}

/// Popularity-adjusted score for ANN result reranking.
/// Penalises extremely popular items to counter embedding-space density bias.
/// The coefficient 0.08 is a tunable config — start here, adjust empirically.
pub fn rerank_score(cosine_sim: f32, popularity: f32) -> f32 {
    cosine_sim - popularity_penalty(popularity)
}

pub(crate) fn popularity_penalty(popularity: f32) -> f32 {
    0.08 * popularity.ln_1p()
}

/// Quality score of a title for ranking members. Uses the vote count as the confidence behind the rating when it is
/// known (catalog_v2, pulled titles); falls back to popularity for titles that were never pulled.
pub fn item_quality(item: &CatalogItem) -> f32 {
    if item.vote_count > 0 {
        let vc = item.vote_count as f32;
        let calibrated = (vc * item.vote_average + C * MU_0) / (vc + C);
        2.0 * calibrated + 4.5 * (1.0 + item.popularity).ln()
    } else {
        bayesian_quality_score(item.vote_average, item.popularity)
    }
}

/// Votes a rating is pulled towards the middle by, and the middle. The data builder settles ratings
/// with the same two numbers.
const SETTLE_VOTES: f32 = 10.0;
/// What a title in a row is rated at least, once its rating is settled.
const ROW_RATING: f32 = 5.0;
/// The same on a page whose members were chosen one by one, and for reality and children's titles.
const NICHE_ROW_RATING: f32 = 4.5;

/// What the order takes off a title with no wide picture: about a point of rating.
const NO_WIDE_PICTURE: f32 = 2.0;

/// A rating pulled to the middle while few have voted. One 10 from one person is a 6.4, and a title
/// nobody voted on yet is neither good nor bad.
#[must_use]
pub fn settled_rating(item: &CatalogItem) -> f32 {
    let votes = item.vote_count as f32;
    (votes * item.vote_average + SETTLE_VOTES * MU_0) / (votes + SETTLE_VOTES)
}

/// May a title somebody vouches for stand in a row? It needs a poster and must not be known to be
/// poor. A wide picture is not asked for: every app draws the poster in a wide place when there is none. How popular it is today is not asked.
#[must_use]
pub fn vouched_member(item: &CatalogItem, niche: bool) -> bool {
    let least = if niche { NICHE_ROW_RATING } else { ROW_RATING };
    settled_rating(item) >= least && item.has_poster()
}

/// The order of titles somebody vouches for: how good people say it is, how strongly it is vouched
/// for (0 to 1), and a little for today's popularity. A title with no wide picture comes later,
/// because a poster cut to a wide tile looks worse. On the scale of [`item_quality`].
#[must_use]
pub fn vouched_quality(item: &CatalogItem, proof: f32) -> f32 {
    2.0 * settled_rating(item) + 18.0 * proof + 0.5 * item.popularity.max(0.0).ln_1p()
        - if item.has_backdrop() {
            0.0
        } else {
            NO_WIDE_PICTURE
        }
}

/// Sort items best quality first, ties by id (a page must not depend on the hash map order of the catalog). The score is computed once per item, not once per comparison.
pub fn sort_by_quality(items: &mut Vec<&CatalogItem>) {
    sort_by(items, item_quality);
}

/// Sort items by a score, best first, ties by id.
pub fn sort_by(items: &mut Vec<&CatalogItem>, score: impl Fn(&CatalogItem) -> f32) {
    let mut keyed: Vec<(f32, &CatalogItem)> = items.iter().map(|i| (score(i), *i)).collect();
    keyed.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.id.cmp(&b.1.id)));
    items.clear();
    items.extend(keyed.into_iter().map(|k| k.1));
}

/// A Top 10 needs real titles: art, a decent rating, scripted or documentary TV.
#[must_use]
pub fn chart_ok(item: &CatalogItem) -> bool {
    item.vote_average >= 6.0
        && item.has_poster()
        && item.has_backdrop()
        && item.has_overview()
        && !matches!(
            item.tv_type.as_deref(),
            Some("Reality" | "Video" | "News" | "Talk Show" | "Soap")
        )
}

/// Cheap quality gate for row members: drops obscure, unrated and stub entries.
#[must_use]
pub fn passes_member_quality(item: &CatalogItem) -> bool {
    item.vote_average >= 6.0
        && item.popularity >= 2.0
        && item.has_overview()
        && item.has_poster()
        && item.has_backdrop()
}

/// A title few have found: rated 7.4 or more, popularity under 30, with 150 votes or more.
pub const GEM_MIN_RATING: f32 = 7.4;
/// Popularity below this counts as little known.
pub const GEM_MAX_POPULARITY: f32 = 30.0;

/// True for a title few have found yet.
#[must_use]
pub fn is_gem(item: &CatalogItem) -> bool {
    item.vote_average >= GEM_MIN_RATING
        && item.popularity < GEM_MAX_POPULARITY
        && item.vote_count >= 150
}
