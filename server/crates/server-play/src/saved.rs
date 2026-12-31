//! What may be kept on a device. One rule answers both the page that draws a button and the
//! request for the file, so a button never leads to a refusal.

use contract::finder::FindRequest;
use contract::play::{DownloadAsk, DownloadGrant, DownloadOffer};
use contract::{EpisodeRef, TitleKey, TitleKind};
use server_accounts::ProfileScope;
use server_catalog::DataSet;
use server_rules::Viewer;
use server_rules::answer::SafeDownloadGrant;

use crate::gate::{DEFAULT_BUDGET_MS, Play, PlayError, episode_fits, packed};

/// A file the operator lets a device keep.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saveable {
    pub url: String,
    pub total_bytes: u64,
    pub sha256: String,
    pub expires_at_ms: u64,
    /// Vouched for, which is what a Kids profile needs.
    pub verified: bool,
}

/// The first file this viewer may keep, with the end date that comes first: the operator's or
/// the address's own.
fn allowed(files: Vec<Saveable>, kids: bool, now_ms: u64) -> Option<Saveable> {
    files
        .into_iter()
        .filter(|file| file.verified || !kids)
        .map(|file| Saveable {
            expires_at_ms: net_guard::url_expiry_ms(&file.url)
                .map_or(file.expires_at_ms, |end| end.min(file.expires_at_ms)),
            ..file
        })
        .find(|file| file.expires_at_ms > now_ms)
}

impl Play {
    /// The file for a title this viewer may see, or none.
    fn saveable(
        &self,
        data: &DataSet,
        viewer: &Viewer,
        title: TitleKey,
        episode: Option<EpisodeRef>,
        now_ms: u64,
    ) -> Result<Option<Saveable>, PlayError> {
        let key = packed(title);
        if !data.catalog.contains_key(&key) {
            return Err(PlayError::Gone);
        }
        let visible = viewer.see(data, key).ok_or(PlayError::Refused)?;
        let item = visible.item();
        let files = self.finder.saveable(&FindRequest {
            title,
            episode,
            name: item.title.to_string(),
            year: item.release_year.and_then(|year| u32::try_from(year).ok()),
            budget_ms: DEFAULT_BUDGET_MS,
            imdb_id: None,
            original_language: None,
            is_anime: None,
            other_names: Vec::new(),
            runtime_min: None,
        });
        Ok(allowed(files, viewer.tier().is_kids(), now_ms))
    }

    /// Whether a title, or each episode of a series, can be kept on a device.
    ///
    /// # Errors
    /// `Gone` and `Refused`, as for a play.
    pub fn download_offer(
        &self,
        data: &DataSet,
        viewer: &Viewer,
        title: TitleKey,
        now_ms: u64,
    ) -> Result<DownloadOffer, PlayError> {
        // A list names a series once for all its episodes, so any episode asks for all of them.
        let episode = (title.kind() == TitleKind::Tv).then_some(EpisodeRef {
            season: 1,
            episode: 1,
        });
        let found = self.saveable(data, viewer, title, episode, now_ms)?;
        Ok(DownloadOffer {
            total_bytes: found.map(|file| file.total_bytes),
        })
    }

    /// The grant for a title or an episode, with no play in progress.
    ///
    /// # Errors
    /// `Bad` when the episode does not fit the title, `NoSource` when it cannot be kept, and
    /// `Gone` and `Refused` as for a play.
    pub fn download_ask(
        &self,
        data: &DataSet,
        viewer: &Viewer,
        scope: &ProfileScope,
        ask: DownloadAsk,
        now_ms: u64,
    ) -> Result<SafeDownloadGrant, PlayError> {
        let DownloadAsk { title, episode } = ask;
        if !episode_fits(title, episode.as_ref()) {
            return Err(PlayError::Bad);
        }
        let file = self
            .saveable(data, viewer, title, episode.clone(), now_ms)?
            .ok_or(PlayError::NoSource)?;
        let visible = viewer.see(data, packed(title)).ok_or(PlayError::Refused)?;
        SafeDownloadGrant::new(
            visible,
            DownloadGrant {
                title,
                episode,
                profile_id: scope.profile().to_string(),
                url: file.url,
                total_bytes: file.total_bytes,
                sha256: file.sha256,
                expires_at_ms: file.expires_at_ms,
            },
        )
        .ok_or(PlayError::Refused)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(url: &str, verified: bool, expires_at_ms: u64) -> Saveable {
        Saveable {
            url: url.to_owned(),
            total_bytes: 10,
            sha256: "a".repeat(64),
            expires_at_ms,
            verified,
        }
    }

    #[test]
    fn a_kids_profile_is_given_only_a_file_someone_vouched_for() {
        let files = || {
            vec![
                file("https://a.example/1", false, 50),
                file("https://a.example/2", true, 50),
            ]
        };
        assert_eq!(
            allowed(files(), false, 10).unwrap().url,
            "https://a.example/1"
        );
        assert_eq!(
            allowed(files(), true, 10).unwrap().url,
            "https://a.example/2"
        );
        assert_eq!(
            allowed(vec![file("https://a.example/1", false, 50)], true, 10),
            None
        );
    }

    #[test]
    fn a_file_past_its_end_is_passed_over_for_one_that_is_not() {
        let files = vec![
            file("https://a.example/1", true, 10),
            file("https://a.example/2", true, 11),
        ];
        assert_eq!(
            allowed(files.clone(), false, 10).unwrap().url,
            "https://a.example/2"
        );
        assert_eq!(allowed(files, false, 11), None);
    }

    #[test]
    fn an_address_that_runs_out_first_sets_the_end() {
        let signed = file("https://a.example/f.mp4?expires=1800000000", true, u64::MAX);
        let end = allowed(vec![signed], false, 10).unwrap().expires_at_ms;
        assert_eq!(end, 1_800_000_000_000);
    }
}
