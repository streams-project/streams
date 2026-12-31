//! The one eligibility function, and the audience rules beside it.

use server_domain::catalog::{
    ADULT, CatalogItem, FAMILY, FLAG_SUGGESTIVE, KIDS, KidsChannels, TEEN, TitleProfiles,
};

use crate::tier::Tier;

/// Genres that keep a title out of both kids tiers.
const KIDS_BLOCKED_GENRES: [&str; 10] = [
    "Horror",
    "Crime",
    "Thriller",
    "Mystery",
    "War",
    "War & Politics",
    "Talk",
    "News",
    "Soap",
    "Western",
];

/// Keywords that mark violent or sexual content. They apply to titles that carry keywords.
const KIDS_BLOCKED_KEYWORDS: [&str; 14] = [
    "gore",
    "violence",
    "blood",
    "murder",
    "serial killer",
    "torture",
    "rape",
    "sex",
    "nudity",
    "drugs",
    "suicide",
    "zombie",
    "slasher",
    "erotic",
];

/// Keyword the loader puts on a title of a channel the set names as a children's channel.
pub const CHILDRENS_CHANNEL: &str = "channel:children";

fn has_genre(item: &CatalogItem, name: &str) -> bool {
    item.genres.iter().any(|g| g.eq_ignore_ascii_case(name))
}

/// Of those genres, the ones that are no harm in themselves. A cartoon for children that is a mystery
/// or a western is still a cartoon for children.
const KIDS_MILD_GENRES: [&str; 2] = ["Mystery", "Western"];

/// A genre or a keyword that keeps a title from children whatever its certificate or its written
/// profile says.
fn blocked_for_children(item: &CatalogItem) -> bool {
    let made_for_children =
        has_genre(item, "Kids") || (has_genre(item, "Family") && has_genre(item, "Animation"));
    KIDS_BLOCKED_GENRES
        .iter()
        .filter(|g| !(made_for_children && KIDS_MILD_GENRES.contains(g)))
        .any(|g| has_genre(item, g))
        || item
            .keywords
            .iter()
            .any(|k| KIDS_BLOCKED_KEYWORDS.iter().any(|b| k.contains(b)))
}

/// Whether a fact says a reality show is for children and not only harmless to them: a board that
/// calls it fit for everyone or made for the young, a children's channel, or a written profile that
/// names children or families. A PG alone says nothing of the kind.
fn meant_for_children(item: &CatalogItem, models: &(impl TitleProfiles + ?Sized)) -> bool {
    // the American codes are G, TV-Y, TV-Y7 and TV-G
    item.cert == 1
        || item.cert_gb == 1
        || matches!(item.cert_us, 1 | 6 | 7 | 8)
        || item.keywords.iter().any(|k| k == CHILDRENS_CHANNEL)
        || models
            .get(item.id)
            .is_some_and(|model| model.audience & (KIDS | FAMILY) != 0)
}

/// May this tier see this title?
#[must_use]
pub fn eligible(tier: Tier, item: &CatalogItem, models: &(impl TitleProfiles + ?Sized)) -> bool {
    if tier == Tier::Adult {
        return true;
    }
    if item.adult || item.flags & FLAG_SUGGESTIVE != 0 {
        return false;
    }
    if tier.is_kids() && blocked_for_children(item) {
        return false;
    }
    if item.cert == 0 {
        let Some(model) = models.get(item.id) else {
            return false;
        };
        return match tier {
            Tier::LittleKids | Tier::OlderKids => model.suits_children(),
            Tier::Twelve => model.suits_teens(),
            Tier::Fifteen | Tier::Adult => !model
                .content
                .iter()
                .any(|c| matches!(c.as_str(), "sex" | "nudity")),
        };
    }
    if item.cert > tier.max_cert() {
        return false;
    }
    if !tier.is_kids() {
        return true;
    }
    let kids_or_family = has_genre(item, "Kids") || has_genre(item, "Family");
    let kids_reality = has_genre(item, "Reality")
        && !matches!(item.tv_type.as_deref(), Some("Talk Show" | "News"))
        && meant_for_children(item, models);
    match tier {
        Tier::LittleKids => kids_or_family,
        _ => kids_or_family || has_genre(item, "Animation") || kids_reality,
    }
}

/// A page of an adult genre does not carry children's titles for an adult caller. Kids tiers are
/// limited by eligibility, and pages about kids, family, animation or anime keep them.
///
/// A mild certificate alone does not make a title a children's one: most westerns, musicals and
/// comedies made before 1970 are a U or a PG, and they belong on their own genre's page.
#[must_use]
pub fn audience_fits(
    keeps_children: bool,
    tier: Tier,
    models: &(impl TitleProfiles + ?Sized),
    item: &CatalogItem,
) -> bool {
    if keeps_children || tier.is_kids() {
        return true;
    }
    if item.cert >= 3 {
        return true;
    }
    if let Some(model) = models.get(item.id) {
        return model.audience & (TEEN | ADULT) != 0;
    }
    !has_genre(item, "Kids") && !has_genre(item, "Family")
}

/// Whether a title is made for children, for a children's home page. A U or PG certificate alone
/// is not enough.
#[must_use]
pub fn kid_interest(models: &(impl TitleProfiles + ?Sized), item: &CatalogItem) -> bool {
    match models.get(item.id) {
        Some(model) => model.audience & (KIDS | FAMILY) != 0,
        None => item
            .genres
            .iter()
            .any(|g| matches!(g.as_str(), "Kids" | "Family" | "Animation")),
    }
}

/// A title made for children: Kids genre, a US TV-Y or TV-Y7 rating, a children's channel, or an
/// animated series rated U with no US rating.
#[must_use]
pub fn is_childrens_title(channels: &KidsChannels, item: &CatalogItem) -> bool {
    item.genres.iter().any(|g| g == "Kids")
        || matches!(item.cert_us, 6 | 7)
        || item.networks.iter().any(|n| channels.holds(n))
        || (item.media_type == "tv"
            && item.cert_us == 0
            && item.cert_gb == 1
            && item.genres.iter().any(|g| g == "Animation"))
}

#[cfg(test)]
pub(crate) mod tests {
    use std::collections::HashMap;

    use server_domain::catalog::{Lgbtq, TitleProfile};

    use super::*;

    #[derive(Default)]
    struct MemoryProfiles(HashMap<u32, TitleProfile>);

    impl TitleProfiles for MemoryProfiles {
        fn get(&self, key: u32) -> Option<&TitleProfile> {
            self.0.get(&key)
        }
    }

    pub(crate) fn item(genres: &[&str], keywords: &[&str], adult: bool, flags: u8) -> CatalogItem {
        CatalogItem {
            id: 1,
            title_id: 1,
            media_type: "tv".into(),
            title: "t".into(),
            release_year: None,
            genres: genres.iter().map(ToString::to_string).collect(),
            overview_chars: 0,
            director: None,
            poster_path: None,
            backdrop_path: None,
            logo_path: None,
            art_path: None,
            card_path: None,
            vote_average: 7.0,
            popularity: 10.0,
            is_anime: false,
            vote_count: 100,
            adult,
            original_language: "en".into(),
            tv_type: None,
            countries: Default::default(),
            keywords: keywords.iter().map(ToString::to_string).collect(),
            runtime: 0,
            networks: Default::default(),
            other_names: Default::default(),
            flags,
            cert: 0,
            cert_gb: 0,
            cert_us: 0,
        }
    }

    fn with_cert(mut it: CatalogItem, cert: u8) -> CatalogItem {
        it.cert = cert;
        it
    }

    fn rated(cert: u8) -> CatalogItem {
        with_cert(item(&["Drama"], &[], false, 0), cert)
    }

    fn allows(tier: Tier, it: &CatalogItem) -> bool {
        eligible(tier, it, &MemoryProfiles::default())
    }

    fn with_model(id: u32, audience: u8, content: &[&str]) -> MemoryProfiles {
        let mut map = HashMap::new();
        map.insert(
            id,
            TitleProfile {
                audience,
                lgbtq: Lgbtq::None,
                themes: Default::default(),
                tone: Default::default(),
                content: content.iter().map(|s| (*s).to_owned()).collect(),
            },
        );
        MemoryProfiles(map)
    }

    #[test]
    fn s67_a_known_age_rating_decides_what_each_tier_sees() {
        let kids_title = |c| with_cert(item(&["Kids", "Family"], &[], false, 0), c);
        assert!(
            allows(Tier::LittleKids, &kids_title(1)) && !allows(Tier::LittleKids, &kids_title(2))
        );
        assert!(
            allows(Tier::OlderKids, &kids_title(2)) && !allows(Tier::OlderKids, &kids_title(3))
        );
        assert!(!allows(Tier::OlderKids, &rated(2)));
        let mystery = with_cert(item(&["Mystery", "Drama", "Crime"], &[], false, 0), 2);
        assert!(!allows(Tier::OlderKids, &mystery));
        let cartoon = |other| with_cert(item(&["Animation", "Family", other], &[], false, 0), 2);
        assert!(allows(Tier::OlderKids, &cartoon("Mystery")));
        assert!(allows(Tier::OlderKids, &cartoon("Western")));
        assert!(!allows(Tier::OlderKids, &cartoon("Horror")));
        assert!(!allows(
            Tier::OlderKids,
            &with_cert(item(&["Family"], &[], false, 0), 0)
        ));
        assert!(allows(Tier::Twelve, &rated(3)) && !allows(Tier::Twelve, &rated(4)));
        assert!(allows(Tier::Fifteen, &rated(4)) && !allows(Tier::Fifteen, &rated(5)));
        assert!(allows(Tier::Adult, &rated(5)));
    }

    #[test]
    fn s67_policy_by_genre_keyword_and_flag() {
        let kids_show = with_cert(item(&["Kids", "Animation"], &[], false, 0), 1);
        let family_film = with_cert(item(&["Family", "Comedy"], &["friendship"], false, 0), 1);
        let adult_cartoon = with_cert(item(&["Animation", "Comedy"], &[], false, 0), 2);
        let horror = with_cert(item(&["Horror", "Family"], &[], false, 0), 1);
        let violent = with_cert(
            item(&["Animation", "Action"], &["gore", "war"], false, 0),
            2,
        );
        let drama = with_cert(item(&["Drama"], &[], false, 0), 2);
        let adult_flag = item(&["Drama"], &[], true, 0);
        let suggestive = item(&["Animation"], &[], false, FLAG_SUGGESTIVE);
        for tier in [
            Tier::LittleKids,
            Tier::OlderKids,
            Tier::Twelve,
            Tier::Fifteen,
            Tier::Adult,
        ] {
            assert!(allows(tier, &kids_show), "{tier:?} kids show");
        }
        assert!(allows(Tier::LittleKids, &family_film));
        assert!(!allows(Tier::LittleKids, &adult_cartoon));
        assert!(allows(Tier::OlderKids, &adult_cartoon));
        for tier in [Tier::LittleKids, Tier::OlderKids] {
            assert!(!allows(tier, &horror), "{tier:?} horror");
            assert!(!allows(tier, &violent), "{tier:?} violent keywords");
            assert!(!allows(tier, &drama), "{tier:?} plain drama");
        }
        assert!(allows(Tier::Fifteen, &drama) && allows(Tier::Fifteen, &horror));
        assert!(!allows(Tier::Fifteen, &adult_flag) && !allows(Tier::Fifteen, &suggestive));
        assert!(allows(Tier::Adult, &adult_flag));
    }

    #[test]
    fn h33_s196_kids_reality_follows_the_server_rule() {
        let show = with_cert(item(&["Reality"], &[], false, 0), 1);
        assert!(allows(Tier::OlderKids, &show));
        assert!(!allows(Tier::LittleKids, &show));
        let mut talk = show;
        talk.tv_type = Some("Talk Show".into());
        assert!(!allows(Tier::OlderKids, &talk));
    }

    /// A PG says a reality show does no harm, not that it is for children.
    #[test]
    fn h33_s196_a_reality_show_on_a_pg_alone_is_not_for_children() {
        let show = |words: &[&str], us: u8| {
            let mut it = with_cert(item(&["Reality"], words, false, 0), 2);
            it.cert_us = us;
            it
        };
        // grown-ups who adopt grown-ups, and builders racing with chain reactions: TV-PG
        let adopting = show(&["adoption", "adult adoption"], 9);
        let machines = show(&["competition", "engineering"], 9);
        for refused in [&adopting, &machines] {
            assert!(!allows(Tier::OlderKids, refused));
            assert!(allows(Tier::Twelve, refused), "older profiles keep it");
        }
        // any one fact that says it is for children lets it in
        let mut family = machines.clone();
        family.genres.push("Family".into());
        assert!(allows(Tier::OlderKids, &family), "a family genre");
        let mut channel = machines.clone();
        channel.keywords.push(CHILDRENS_CHANNEL.into());
        assert!(allows(Tier::OlderKids, &channel), "a children's channel");
        assert!(allows(Tier::OlderKids, &show(&["baking"], 8)), "a TV-G");
        let kids = with_model(1, KIDS | FAMILY, &[]);
        assert!(eligible(Tier::OlderKids, &machines, &kids), "its profile");
        let grown = with_model(1, ADULT, &[]);
        assert!(!eligible(Tier::OlderKids, &machines, &grown));
        // and none of them lifts a limit
        let mut older = channel;
        older.cert = 3;
        assert!(!allows(Tier::OlderKids, &older));
    }

    #[test]
    fn s67_h32_an_unrated_title_with_no_profile_is_refused_below_18() {
        let unrated = item(&["Drama"], &[], false, 0);
        for tier in [
            Tier::LittleKids,
            Tier::OlderKids,
            Tier::Twelve,
            Tier::Fifteen,
        ] {
            assert!(!allows(tier, &unrated), "{tier:?}");
        }
        assert!(allows(Tier::Adult, &unrated));
    }

    #[test]
    fn s68_an_unrated_title_uses_the_model_profile() {
        let kids = with_model(1, KIDS | FAMILY, &[]);
        let unrated = {
            let mut it = item(&["Drama"], &[], false, 0);
            it.media_type = "movie".into();
            it
        };
        assert!(eligible(Tier::OlderKids, &unrated, &kids));
        assert!(eligible(Tier::Twelve, &unrated, &kids));
        for (genres, words) in [
            (&["Family", "Horror"][..], &[][..]),
            (&["Family"], &["murder"]),
        ] {
            let mut blocked = item(genres, words, false, 0);
            blocked.media_type = "movie".into();
            assert!(
                !eligible(Tier::OlderKids, &blocked, &kids),
                "a written profile does not lift the genre and keyword blocks"
            );
        }
        let grown = with_model(1, ADULT, &["nudity"]);
        assert!(!eligible(Tier::OlderKids, &unrated, &grown));
        assert!(!eligible(Tier::Twelve, &unrated, &grown));
        assert!(!eligible(Tier::Fifteen, &unrated, &grown));
        let adult_flag = item(&["Drama"], &[], true, 0);
        assert!(!eligible(Tier::OlderKids, &adult_flag, &kids));
    }

    #[test]
    fn s70_audience_on_an_adult_genre_page() {
        let none = MemoryProfiles::default();
        let family = with_cert(item(&["Family"], &[], false, 0), 2);
        assert!(!audience_fits(false, Tier::Adult, &none, &family));
        assert!(audience_fits(true, Tier::Adult, &none, &family));
        assert!(audience_fits(false, Tier::OlderKids, &none, &family));
        assert!(audience_fits(false, Tier::Adult, &none, &rated(3)));
        for mild in [1, 2] {
            assert!(
                audience_fits(false, Tier::Adult, &none, &rated(mild)),
                "an old drama rated U or PG stays on its genre's page"
            );
        }
        assert!(!audience_fits(
            false,
            Tier::Adult,
            &none,
            &item(&["Kids"], &[], false, 0)
        ));
    }

    /// The channel names belong to the data set, so a test names its own.
    fn channels() -> KidsChannels {
        KidsChannels::from_names(["A Kids Channel"])
    }

    #[test]
    fn s71_childrens_titles() {
        let listed = channels();
        let mut series = item(&["Comedy"], &[], false, 0);
        assert!(!is_childrens_title(&listed, &series));
        series.networks = ["A Kids Channel"].into();
        assert!(is_childrens_title(&listed, &series));
        let mut young = item(&["Drama"], &[], false, 0);
        young.cert_us = 6;
        assert!(is_childrens_title(&listed, &young));
        let mut cartoon = item(&["Animation"], &[], false, 0);
        cartoon.cert_gb = 1;
        assert!(is_childrens_title(&listed, &cartoon));
        assert!(kid_interest(&MemoryProfiles::default(), &cartoon));
        assert!(!kid_interest(&MemoryProfiles::default(), &rated(1)));
    }

    /// Why a set with no channel list may fail open on this clause: the age gate reads the channel
    /// only to let a reality show in, so without the list it refuses more and never less, and every reader asks `tier.is_kids() || !is_childrens_title(..)`, so an empty list changes
    /// an adult page and no child's page. A reader that ever uses the clause to let a title
    /// through to a child breaks this test, and the decision has to be taken again.
    #[test]
    fn s71_with_no_channel_list_only_an_adult_page_changes() {
        let listed = channels();
        let empty = KidsChannels::default();
        let mut series = with_cert(item(&["Family"], &[], false, 0), 1);
        series.networks = ["A Kids Channel"].into();
        assert!(is_childrens_title(&listed, &series));
        assert!(!is_childrens_title(&empty, &series), "the clause is off");
        // the question every reader of the rule asks: may this surface show the title?
        let shown = |tier: Tier, channels: &KidsChannels| {
            tier.is_kids() || !is_childrens_title(channels, &series)
        };
        for tier in [Tier::LittleKids, Tier::OlderKids] {
            assert!(allows(tier, &series), "{tier:?} may see it by its rating");
            assert_eq!(shown(tier, &listed), shown(tier, &empty), "{tier:?}");
        }
        assert!(!shown(Tier::Adult, &listed));
        assert!(
            shown(Tier::Adult, &empty),
            "with no list the adult page loses the exclusion"
        );
    }
}
