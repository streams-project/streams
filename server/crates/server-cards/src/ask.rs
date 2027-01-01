//! What the picture service and the picture host are asked for: the list of a title's pictures and
//! drawn names, and then a few of those, small.

use std::cmp::Reverse;
use std::time::Duration;

use net_guard::{Ask, Guard, Limits, Refusal};
use serde::Deserialize;
use server_domain::catalog::CardChoice;

/// Pictures and drawn names looked at for one title, the ones the voters like best first.
pub const PICTURES: usize = 5;
pub const LETTERINGS: usize = 2;
/// The sizes they are read in. The choice is made on 160 cells across, so more would be thrown away.
const PICTURE_SIZE: &str = "w300";
const LETTERING_SIZE: &str = "w185";
const LIST_BYTES: usize = 2 * 1024 * 1024;
const FILE_BYTES: usize = 1024 * 1024;
const WITHIN: Duration = Duration::from_secs(10);

/// A title by the name the service knows it by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Title {
    pub series: bool,
    pub id: u32,
}

/// The host's address with no size at its end: an install may have given one.
fn without_size(address: &str) -> &str {
    let address = address.trim_end_matches('/');
    match address.rsplit_once("/w") {
        Some((host, size)) if size.parse::<u32>().is_ok() => host,
        _ => address,
    }
}

/// Where to ask.
pub struct Service {
    guard: Guard,
    lists: String,
    token: String,
    files: String,
}

/// What came of it.
pub enum Heard {
    /// The files to choose from, and their names.
    Files(Files),
    /// The service has no such title, or nothing a card can be made of.
    Nothing,
    /// It did not answer this time.
    NotNow,
}

pub struct Files {
    pub pictures: Vec<(String, Vec<u8>)>,
    pub letterings: Vec<(String, Vec<u8>)>,
}

impl Files {
    /// The card these make, if any.
    #[must_use]
    pub fn card(&self) -> Option<CardChoice> {
        let bytes = |of: &[(String, Vec<u8>)]| -> Vec<Vec<u8>> {
            of.iter().map(|(_, bytes)| bytes.clone()).collect()
        };
        let place = crate::choose(&bytes(&self.pictures), &bytes(&self.letterings))?;
        let card = CardChoice {
            picture: self.pictures[place.picture].0.as_str().into(),
            logo: self.letterings[place.lettering].0.as_str().into(),
            at: place.at,
            white: place.white,
        };
        card.valid().then_some(card)
    }
}

#[derive(Deserialize)]
struct Listed {
    #[serde(default)]
    backdrops: Vec<Listing>,
    #[serde(default)]
    logos: Vec<Listing>,
}

#[derive(Deserialize)]
struct Listing {
    file_path: String,
    #[serde(default)]
    iso_639_1: Option<String>,
    #[serde(default)]
    aspect_ratio: f32,
    #[serde(default)]
    width: u32,
    #[serde(default)]
    vote_average: f32,
    #[serde(default)]
    vote_count: u32,
}

/// The best liked first, and the larger of two nobody has voted on.
fn best(mut of: Vec<Listing>, many: usize) -> Vec<String> {
    of.sort_by(|a, b| {
        let liked = |one: &Listing| one.vote_count as f32 * one.vote_average;
        let larger = || Reverse(a.width).cmp(&Reverse(b.width));
        liked(b).total_cmp(&liked(a)).then_with(larger)
    });
    of.truncate(many);
    of.into_iter().map(|one| one.file_path).collect()
}

/// The pictures with no words on them and the English drawn names, from the service's answer.
fn picked(answer: &[u8]) -> Option<(Vec<String>, Vec<String>)> {
    let Listed {
        mut backdrops,
        mut logos,
    } = serde_json::from_slice(answer).ok()?;
    backdrops.retain(|one| {
        one.iso_639_1.is_none()
            && (1.7..1.85).contains(&one.aspect_ratio)
            && one.file_path.ends_with(".jpg")
    });
    logos.retain(|one| one.file_path.ends_with(".png"));
    // A name nobody gave a language stands in only where there is no English one.
    let of = |language: Option<&str>, logos: &mut Vec<Listing>| -> Vec<Listing> {
        logos
            .extract_if(.., |one| one.iso_639_1.as_deref() == language)
            .collect()
    };
    let mut names = of(Some("en"), &mut logos);
    if names.is_empty() {
        names = of(None, &mut logos);
    }
    Some((best(backdrops, PICTURES), best(names, LETTERINGS)))
}

impl Service {
    /// # Errors
    /// The client could not be built.
    pub fn new(lists: &str, token: &str, files: &str) -> Result<Self, Refusal> {
        let operator = [lists.to_owned(), files.to_owned()];
        Ok(Self {
            guard: Guard::new(Limits::fetch(FILE_BYTES).within(WITHIN), &operator)?,
            lists: lists.trim_end_matches('/').to_owned(),
            token: token.to_owned(),
            files: without_size(files).to_owned(),
        })
    }

    async fn file(&self, size: &str, name: String) -> Option<(String, Vec<u8>)> {
        let ask = Ask::get(format!("{}/{size}{name}", self.files));
        let got = self.guard.fetch(&ask).await.ok()?;
        got.ok().then_some((name, got.bytes))
    }

    /// Several at once, in the order they were named. One that did not come is left out.
    async fn files(&self, size: &str, names: Vec<String>) -> Vec<(String, Vec<u8>)> {
        let asked = names.into_iter().map(|name| self.file(size, name));
        futures_util::future::join_all(asked)
            .await
            .into_iter()
            .flatten()
            .collect()
    }

    /// Everything a title's card is chosen from.
    pub async fn hear(&self, title: Title) -> Heard {
        let kind = if title.series { "tv" } else { "movie" };
        let list = Ask::get(format!("{}/{kind}/{}/images", self.lists, title.id))
            .query("include_image_language", "en,null")
            .accept("application/json")
            .bearer(&self.token);
        let limits = Limits::fetch(LIST_BYTES).within(WITHIN);
        let answer = match self.guard.fetch_with(&list, limits).await {
            Ok(answer) if answer.ok() => answer,
            Ok(answer) if answer.status == 404 => return Heard::Nothing,
            Ok(_) | Err(_) => return Heard::NotNow,
        };
        let Some((pictures, letterings)) = picked(&answer.bytes) else {
            return Heard::NotNow;
        };
        if pictures.is_empty() || letterings.is_empty() {
            return Heard::Nothing;
        }
        let (pictures, letterings) = tokio::join!(
            self.files(PICTURE_SIZE, pictures),
            self.files(LETTERING_SIZE, letterings)
        );
        if pictures.is_empty() || letterings.is_empty() {
            return Heard::NotNow;
        }
        Heard::Files(Files {
            pictures,
            letterings,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_size_at_the_end_of_the_host_is_given_up() {
        for given in [
            "https://i.example/t",
            "https://i.example/t/",
            "https://i.example/t/w780",
        ] {
            assert_eq!(without_size(given), "https://i.example/t");
        }
    }

    #[test]
    fn pictures_with_words_or_another_shape_are_passed_over_and_the_best_liked_comes_first() {
        let answer = br#"{"id": 1, "backdrops": [
            {"file_path": "/few.jpg", "iso_639_1": null, "aspect_ratio": 1.778, "width": 3840, "vote_average": 5.0, "vote_count": 1},
            {"file_path": "/words.jpg", "iso_639_1": "en", "aspect_ratio": 1.778, "width": 3840, "vote_average": 9.0, "vote_count": 90},
            {"file_path": "/long.jpg", "iso_639_1": null, "aspect_ratio": 2.4, "width": 3840, "vote_average": 9.0, "vote_count": 90},
            {"file_path": "/small.jpg", "iso_639_1": null, "aspect_ratio": 1.778, "width": 1280},
            {"file_path": "/large.jpg", "iso_639_1": null, "aspect_ratio": 1.778, "width": 3840},
            {"file_path": "/many.jpg", "iso_639_1": null, "aspect_ratio": 1.778, "width": 1920, "vote_average": 5.4, "vote_count": 30}
        ], "logos": [
            {"file_path": "/drawn.svg", "iso_639_1": "en", "aspect_ratio": 3.0, "width": 900, "vote_count": 9, "vote_average": 9.0},
            {"file_path": "/fr.png", "iso_639_1": "fr", "aspect_ratio": 3.0, "width": 900},
            {"file_path": "/none.png", "iso_639_1": null, "aspect_ratio": 3.0, "width": 900, "vote_count": 9, "vote_average": 9.0},
            {"file_path": "/en.png", "iso_639_1": "en", "aspect_ratio": 3.0, "width": 900}
        ]}"#;
        let (pictures, letterings) = picked(answer).expect("a list");
        assert_eq!(
            pictures,
            ["/many.jpg", "/few.jpg", "/large.jpg", "/small.jpg"]
        );
        assert_eq!(letterings, ["/en.png"]);
        let without_english = String::from_utf8_lossy(answer).replace("\"en\"", "\"de\"");
        let (_, letterings) = picked(without_english.as_bytes()).expect("a list");
        assert_eq!(letterings, ["/none.png"]);
        assert!(picked(b"<html>busy</html>").is_none());
    }
}
