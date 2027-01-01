//! A library that remembers never answers with what a write has changed.

use std::sync::Arc;

use contract::command::SettingKey;
use contract::{EpisodeRef, Rating, TitleKey, TitleKind};
use server_accounts::new_profile_id;
use server_domain::{ManualClock, ProfileId};
use server_library::{
    EpisodeProgress, KeptLibrary, Library, LibraryRead, LibraryStore, LibraryTx, MemoryLibrary,
    TitleState,
};

fn film(id: u32) -> TitleKey {
    TitleKey::new(TitleKind::Movie, id).unwrap()
}

/// The store behind, and the one in front that remembers.
fn both() -> (Arc<MemoryLibrary>, KeptLibrary) {
    let store = Arc::new(MemoryLibrary::default());
    (
        store.clone(),
        KeptLibrary::new(Arc::new(store), 1024 * 1024),
    )
}

async fn put(tx: &mut dyn LibraryTx, title: TitleKey, rating: Option<Rating>) {
    let seq = tx.next_seq().await.unwrap();
    let row = TitleState {
        in_list: true,
        added_ms: Some(seq),
        rating,
        rating_changed_ms: seq,
        seq,
        ..TitleState::empty(title)
    };
    tx.put_title(&row).await.unwrap();
}

async fn save(store: &impl LibraryStore, profile: ProfileId, title: TitleKey) {
    let mut tx = store.begin(profile).await.unwrap();
    put(tx.as_mut(), title, Some(Rating::Up)).await;
    tx.commit().await.unwrap();
}

#[tokio::test]
async fn a_write_shows_in_the_next_read() {
    let (_, kept) = both();
    let profile = new_profile_id();
    assert!(kept.list(profile, 40).await.unwrap().is_empty());
    assert_eq!(kept.latest(profile).await.unwrap(), 0);
    let before = kept.stamp(profile);
    save(&kept, profile, film(1)).await;
    assert_eq!(kept.list(profile, 40).await.unwrap(), [film(1)]);
    assert_eq!(
        kept.standing(profile, film(1)).await.unwrap(),
        (true, Some(Rating::Up))
    );
    assert_eq!(kept.latest(profile).await.unwrap(), 1);
    assert_eq!(kept.changes_after(profile, 0, 9).await.unwrap().0.len(), 1);
    assert!(
        kept.changes_after(profile, 1, 9)
            .await
            .unwrap()
            .0
            .is_empty()
    );
    assert_ne!(kept.stamp(profile), before);

    let mut tx = kept.begin(profile).await.unwrap();
    let seq = tx.next_seq().await.unwrap();
    tx.put_setting(SettingKey::UiLanguage, "ar", 1, seq)
        .await
        .unwrap();
    assert_eq!(kept.settings(profile).await.unwrap().ui_language, None);
    tx.commit().await.unwrap();
    let language = kept.settings(profile).await.unwrap().ui_language;
    assert_eq!(language.as_deref(), Some("ar"));
}

#[tokio::test]
async fn what_did_not_change_is_answered_from_memory_until_it_is_heard_of() {
    let (store, kept) = both();
    let profile = new_profile_id();
    save(&kept, profile, film(1)).await;
    assert_eq!(kept.list(profile, 40).await.unwrap().len(), 1);
    // Another server writes. Until this one hears of it, it cannot know.
    save(&store, profile, film(2)).await;
    assert_eq!(kept.list(profile, 40).await.unwrap().len(), 1);
    kept.wrote(profile);
    assert_eq!(kept.list(profile, 40).await.unwrap().len(), 2);
    // While it hears nothing, it asks every time.
    kept.listen(false);
    save(&store, profile, film(3)).await;
    assert_eq!(kept.list(profile, 40).await.unwrap().len(), 3);
    assert_eq!(kept.stamp(profile), None);
    save(&store, profile, film(4)).await;
    kept.listen(true);
    assert_eq!(kept.list(profile, 40).await.unwrap().len(), 4);
}

#[tokio::test]
async fn a_write_that_never_ended_leaves_nothing_kept() {
    let (store, kept) = both();
    let profile = new_profile_id();
    save(&kept, profile, film(1)).await;
    assert_eq!(kept.list(profile, 40).await.unwrap().len(), 1);
    let mut tx = kept.begin(profile).await.unwrap();
    put(tx.as_mut(), film(2), None).await;
    // The request passed its deadline here, and the store may still finish the write.
    drop(tx);
    assert_eq!(kept.stamp(profile), None);
    save(&store, profile, film(2)).await;
    assert_eq!(kept.list(profile, 40).await.unwrap().len(), 2);
}

#[tokio::test]
async fn a_change_number_alone_is_a_write() {
    let (_, kept) = both();
    let profile = new_profile_id();
    assert_eq!(kept.latest(profile).await.unwrap(), 0);
    let before = kept.stamp(profile);
    let mut tx = kept.begin(profile).await.unwrap();
    let seq = tx.next_seq().await.unwrap();
    tx.commit().await.unwrap();
    assert_eq!(kept.latest(profile).await.unwrap(), seq);
    assert_ne!(kept.stamp(profile), before);
}

/// More titles than are kept: the ones past the end are still told apart from ones never saved.
#[tokio::test]
async fn a_title_past_the_kept_rows_still_shows_as_saved() {
    let (_, kept) = both();
    let profile = new_profile_id();
    let mut tx = kept.begin(profile).await.unwrap();
    for id in 1..=600 {
        put(tx.as_mut(), film(id), Some(Rating::Love)).await;
    }
    tx.commit().await.unwrap();
    assert_eq!(kept.list(profile, 40).await.unwrap()[0], film(600));
    assert_eq!(kept.list(profile, 1000).await.unwrap().len(), 600);
    let oldest = kept.standing(profile, film(1)).await.unwrap();
    assert_eq!(oldest, (true, Some(Rating::Love)));
    let never = kept.standing(profile, film(900)).await.unwrap();
    assert_eq!(never, (false, None));
    kept.delete_profile(profile).await.unwrap();
    assert!(kept.list(profile, 40).await.unwrap().is_empty());
}

/// A place in a series as a report leaves it, or as an old version did when it named no episode.
async fn reach(store: &impl LibraryStore, profile: ProfileId, episode: Option<u32>, at: u64) {
    let episode = episode.map(|episode| EpisodeRef { season: 3, episode });
    reach_in(store, profile, episode, at).await;
}

async fn reach_in(
    store: &impl LibraryStore,
    profile: ProfileId,
    episode: Option<EpisodeRef>,
    at: u64,
) {
    let mut tx = store.begin(profile).await.unwrap();
    let row = EpisodeProgress {
        title: TitleKey::new(TitleKind::Tv, 7).unwrap(),
        episode,
        position_s: 300,
        duration_s: 1_000,
        completed: false,
        version: 1,
        changed_ms: at,
        seq: tx.next_seq().await.unwrap(),
        active_session_id: None,
        restart_epoch: 0,
    };
    tx.put_progress(&row).await.unwrap();
    tx.commit().await.unwrap();
}

/// Old versions kept places in a series that name no episode. One newer than the real place does
/// not stand in front of it, in the store or in what is kept of it.
#[tokio::test]
async fn an_old_place_that_names_no_episode_is_passed_over() {
    let (store, kept) = both();
    let profile = new_profile_id();
    reach(&store, profile, Some(4), 10).await;
    reach(&store, profile, None, 20).await;
    let zero = EpisodeRef {
        season: 0,
        episode: 0,
    };
    reach_in(&store, profile, Some(zero), 30).await;
    let title = TitleKey::new(TitleKind::Tv, 7).unwrap();
    let real = Some(EpisodeRef {
        season: 3,
        episode: 4,
    });
    let stores: [Arc<dyn LibraryStore>; 2] = [Arc::new(store), Arc::new(kept)];
    for books in stores {
        let places = books.kept_places_of(profile, title).await.unwrap();
        assert_eq!(places.len(), 1);
        assert_eq!(places[0].episode, real);
        let library = Library::new(books, Arc::new(ManualClock::new(30)));
        let row = library.continue_watching(profile, 10).await.unwrap();
        assert_eq!(row.len(), 1);
        assert_eq!(row[0].episode, real);
    }
}

/// A title page asks the database nothing for the places of a title, until a profile has more than
/// are kept: then an old one may be missing, so the database is asked.
#[tokio::test]
async fn the_places_of_a_title_are_answered_from_memory_while_all_are_kept() {
    let (store, kept) = both();
    let profile = new_profile_id();
    let title = TitleKey::new(TitleKind::Tv, 7).unwrap();
    let places = async || -> Vec<u32> {
        let rows = kept.kept_places_of(profile, title).await.unwrap();
        let episodes = rows.into_iter().filter_map(|row| row.episode);
        episodes.map(|at| at.episode).collect()
    };
    reach(&kept, profile, Some(1), 10).await;
    reach(&kept, profile, Some(2), 20).await;
    assert_eq!(places().await, [2, 1]);
    // Another server writes and this one has not heard of it: what it has read is the answer.
    reach(&store, profile, Some(3), 30).await;
    assert_eq!(places().await, [2, 1]);
    assert_eq!(kept.places_of(profile, title).await.unwrap().len(), 3);

    for film in 1..=600 {
        let mut tx = kept.begin(profile).await.unwrap();
        let mut row = store.places_of(profile, title).await.unwrap().remove(0);
        (row.title, row.episode) = (self::film(film), None);
        (row.changed_ms, row.seq) = (100 + u64::from(film), tx.next_seq().await.unwrap());
        tx.put_progress(&row).await.unwrap();
        tx.commit().await.unwrap();
    }
    assert_eq!(places().await, [3, 2, 1]);
    // A film has one place, so one that is kept is the whole answer.
    let mut tx = store.begin(profile).await.unwrap();
    let mut row = kept.kept_places_of(profile, film(600)).await.unwrap();
    row[0].position_s += 1;
    tx.put_progress(&row[0]).await.unwrap();
    tx.commit().await.unwrap();
    row[0].position_s -= 1;
    assert_eq!(kept.kept_places_of(profile, film(600)).await.unwrap(), row);
}
