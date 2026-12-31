//! The fact rules of a request: what a title must carry to be in the row. Every list is "any of"; an empty list or a missing bound asks nothing.
use serde::Deserialize;
use server_domain::catalog::CatalogItem;

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Rules {
    /// At least one of these source genres (movie and series names, such as "Science Fiction" and "Sci-Fi & Fantasy")
    #[serde(default)]
    pub genres_any: Vec<String>,
    /// None of these genres
    #[serde(default)]
    pub genres_none: Vec<String>,
    /// At least one of these source keywords (lower case, whole keyword)
    #[serde(default)]
    pub keywords_any: Vec<String>,
    /// Release year from and to, inclusive
    pub year_min: Option<i32>,
    pub year_max: Option<i32>,
    /// One of these original languages
    #[serde(default)]
    pub languages_any: Vec<String>,
    /// One of these origin countries
    #[serde(default)]
    pub countries_any: Vec<String>,
    /// Anime or not; none asks nothing
    pub anime: Option<bool>,
    /// Every one of these groups: a title carries at least one genre of each group (a group holds the film and series names of one genre, such as
    /// ["Action", "Action & Adventure"])
    #[serde(default)]
    pub genres_all: Vec<Vec<String>>,
    /// Longest runtime in minutes (film runtime or median episode runtime); a title without a known runtime does not pass
    pub runtime_max: Option<u32>,
    /// Every one of these groups: a title carries at least one keyword of each group (a subject, a mood, an award tag), for composed rows
    #[serde(default)]
    pub keyword_groups: Vec<Vec<String>>,
    /// None of these original languages ("International": not English)
    #[serde(default)]
    pub languages_none: Vec<String>,
    /// One of these source series types (Miniseries, Scripted, Documentary, Reality ...); a film never passes
    #[serde(default)]
    pub tv_types_any: Vec<String>,
    /// Rating floor with 200 votes or more behind it ("Critically Acclaimed")
    pub vote_min: Option<f32>,
    /// Every one of these genres as the engine's genre pages read them (`genre_spec::resolve` on the title's own media type: a Romance or Horror series is found by
    /// keyword, a Thriller series may be a Mystery), the genre blocks of composed rows
    #[serde(default)]
    pub genre_specs: Vec<String>,
    /// One of these US certificates (TV-Y, TV-Y7, TV-G, TV-PG, TV-14, TV-MA, G, PG, PG-13, R): the audience tier of a cartoon
    #[serde(default)]
    pub us_ratings_any: Vec<String>,
    /// One of these networks (the channel a series ran on)
    #[serde(default)]
    pub networks_any: Vec<String>,
    /// None of these keywords
    #[serde(default)]
    pub keywords_none: Vec<String>,
    /// Shortest runtime in minutes; a title without a known runtime does not pass
    pub runtime_min: Option<u32>,
    /// None of these networks (a preschool channel keeps a series out of the after-school tiers)
    #[serde(default)]
    pub networks_none: Vec<String>,
}

impl Rules {
    /// Does the title carry what the request asks? The cheap checks come first.
    pub fn passes(&self, it: &CatalogItem, facts: &crate::genre_spec::SpecFacts<'_>) -> bool {
        if self.anime.is_some_and(|a| a != it.is_anime) {
            return false;
        }
        if self
            .year_min
            .is_some_and(|y| it.release_year.is_none_or(|r| r < y))
            || self
                .year_max
                .is_some_and(|y| it.release_year.is_none_or(|r| r > y))
        {
            return false;
        }
        if !self.languages_any.is_empty() && !it.original_language.is_one_of(&self.languages_any) {
            return false;
        }
        if !self.countries_any.is_empty()
            && !it
                .countries
                .iter()
                .any(|c| c.is_one_of(&self.countries_any))
        {
            return false;
        }
        if !self.genres_any.is_empty() && !it.genres.iter().any(|g| g.is_one_of(&self.genres_any)) {
            return false;
        }
        if it.genres.iter().any(|g| g.is_one_of(&self.genres_none)) {
            return false;
        }
        if !self
            .genres_all
            .iter()
            .all(|group| it.genres.iter().any(|g| g.is_one_of(group)))
        {
            return false;
        }
        if self
            .runtime_max
            .is_some_and(|m| it.runtime == 0 || it.runtime > m)
        {
            return false;
        }
        if self.runtime_min.is_some_and(|m| it.runtime < m) {
            return false;
        }
        if !self.languages_none.is_empty() && it.original_language.is_one_of(&self.languages_none) {
            return false;
        }
        if !self.tv_types_any.is_empty()
            && !it
                .tv_type
                .as_deref()
                .is_some_and(|t| self.tv_types_any.iter().any(|w| w == t))
        {
            return false;
        }
        if self
            .vote_min
            .is_some_and(|v| it.vote_average < v || it.vote_count < 200)
        {
            return false;
        }
        if !self
            .genre_specs
            .iter()
            .all(|g| crate::genre_spec::resolve(g, &it.media_type, facts.events).matches(it, facts))
        {
            return false;
        }
        if !self
            .keyword_groups
            .iter()
            .all(|group| it.keywords.iter().any(|k| k.is_one_of(group)))
        {
            return false;
        }
        if !self.keywords_none.is_empty()
            && it.keywords.iter().any(|k| k.is_one_of(&self.keywords_none))
        {
            return false;
        }
        if !self.us_ratings_any.is_empty()
            && !self
                .us_ratings_any
                .iter()
                .any(|r| server_domain::catalog::us_label(it.cert_us) == Some(r.as_str()))
        {
            return false;
        }
        if !self.networks_any.is_empty()
            && !it.networks.iter().any(|n| n.is_one_of(&self.networks_any))
        {
            return false;
        }
        if !self.networks_none.is_empty()
            && it.networks.iter().any(|n| n.is_one_of(&self.networks_none))
        {
            return false;
        }
        if !self.keywords_any.is_empty()
            && !it.keywords.iter().any(|k| k.is_one_of(&self.keywords_any))
        {
            return false;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::genre_spec::SpecFacts;
    use server_catalog::events::EventStore;

    impl Rules {
        fn ok(&self, it: &CatalogItem) -> bool {
            static NONE: std::sync::OnceLock<EventStore> = std::sync::OnceLock::new();
            self.passes(
                it,
                &SpecFacts {
                    events: NONE.get_or_init(EventStore::default),
                    judged: false,
                },
            )
        }
    }

    fn item(
        genres: &[&str],
        keywords: &[&str],
        year: i32,
        lang: &str,
        countries: &[&str],
        anime: bool,
    ) -> CatalogItem {
        CatalogItem {
            id: 1,
            title_id: 1,
            media_type: "movie".into(),
            title: "t".into(),
            release_year: Some(year),
            genres: genres.iter().map(|s| s.to_string()).collect(),
            overview_chars: 0,
            director: None,
            poster_path: None,
            backdrop_path: None,
            logo_path: None,
            art_path: None,
            card_path: None,
            vote_average: 7.0,
            popularity: 10.0,
            is_anime: anime,
            vote_count: 100,
            adult: false,
            original_language: lang.into(),
            tv_type: None,
            countries: countries.iter().map(|s| s.to_string()).collect(),
            keywords: keywords.iter().map(|s| s.to_string()).collect(),
            cert: 0,
            cert_gb: 0,
            cert_us: 0,
            runtime: 100,
            networks: Default::default(),
            flags: 0,
            other_names: Default::default(),
        }
    }

    #[test]
    fn every_rule_must_hold_and_empty_rules_ask_nothing() {
        let heist_thriller = item(
            &["Thriller", "Crime"],
            &["heist", "bank"],
            1995,
            "en",
            &["US"],
            false,
        );
        assert!(Rules::default().ok(&heist_thriller));
        let r = Rules {
            genres_any: vec!["Thriller".into()],
            keywords_any: vec!["heist".into()],
            year_min: Some(1990),
            year_max: Some(1999),
            ..Default::default()
        };
        assert!(r.ok(&heist_thriller));
        assert!(
            !r.ok(&item(&["Comedy"], &["heist"], 1995, "en", &["US"], false)),
            "wrong genre"
        );
        assert!(
            !r.ok(&item(
                &["Thriller"],
                &["robbery"],
                1995,
                "en",
                &["US"],
                false
            )),
            "no keyword"
        );
        assert!(
            !r.ok(&item(&["Thriller"], &["heist"], 2001, "en", &["US"], false)),
            "outside the decade"
        );
        let korean = Rules {
            languages_any: vec!["ko".into()],
            ..Default::default()
        };
        assert!(
            korean.ok(&item(&["Drama"], &[], 2010, "ko", &["KR"], false))
                && !korean.ok(&heist_thriller)
        );
        let british = Rules {
            languages_any: vec!["en".into()],
            countries_any: vec!["GB".into()],
            ..Default::default()
        };
        assert!(
            !british.ok(&heist_thriller)
                && british.ok(&item(&["Drama"], &[], 2010, "en", &["GB"], false))
        );
        let not_anime = Rules {
            anime: Some(false),
            genres_none: vec!["Animation".into()],
            ..Default::default()
        };
        assert!(!not_anime.ok(&item(&["Action"], &[], 2010, "ja", &["JP"], true)));
        assert!(!not_anime.ok(&item(&["Animation"], &[], 2010, "ja", &["JP"], false)));
        let no_year = CatalogItem {
            release_year: None,
            ..heist_thriller.clone()
        };
        assert!(!r.ok(&no_year), "a decade rule needs a known year");
    }
}
