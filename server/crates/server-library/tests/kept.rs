//! A library that remembers never answers with what a write has changed.

use std::sync::Arc;

use contract::command::SettingKey;
use contract::{Rating, TitleKey, TitleKind};
use server_accounts::new_profile_id;
use server_domain::ProfileId;
use server_library::{
    KeptLibrary, LibraryRead, LibraryStore, LibraryTx, MemoryLibrary, TitleState,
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
