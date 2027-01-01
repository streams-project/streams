//! The store rules, run against the memory store. The same bodies run against a real Postgres in
//! `postgres.rs`, so a rule can never hold on one store and not on the other. Here they run
//! through the store that remembers, which must never answer with what a write has changed.

mod conformance;

use std::sync::Arc;

use conformance::{Both, make_account};
use server_accounts::{KeptAccounts, MemoryStore, new_account_id};
use server_domain::{AccountId, AccountStore};

/// A memory store with two accounts, as every body here needs.
async fn both() -> (Arc<dyn AccountStore>, AccountId, AccountId) {
    let store: Arc<dyn AccountStore> = Arc::new(KeptAccounts::new(Arc::new(MemoryStore::new())));
    let one = make_account(&store, new_account_id(), "one@example.test").await;
    let two = make_account(&store, new_account_id(), "two@example.test").await;
    (store, one, two)
}

#[tokio::test]
async fn tmt1_a_token_write_that_lost_the_race_changes_nothing() {
    let (store, one, two) = both().await;
    let both = Both {
        store: &store,
        one,
        two,
    };
    conformance::tmt1_a_token_write_that_lost_the_race_changes_nothing(&both).await;
}

// Two tasks really run at once only on a runtime with more than one thread. On the single
// threaded default this body proved the return contract and not the race.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn n11_an_approved_device_code_is_taken_once() {
    let (store, one, two) = both().await;
    let both = Both {
        store: &store,
        one,
        two,
    };
    conformance::n11_an_approved_device_code_is_taken_once(&both).await;
}

#[tokio::test]
async fn tmp8_a_moved_profile_leaves_its_pin_and_kids_flag_behind() {
    let (store, one, two) = both().await;
    let both = Both {
        store: &store,
        one,
        two,
    };
    conformance::tmp8_a_moved_profile_leaves_its_pin_and_kids_flag_behind(&both).await;
}

#[tokio::test]
async fn tmp8_a_refused_move_changes_nothing() {
    let (store, one, two) = both().await;
    let both = Both {
        store: &store,
        one,
        two,
    };
    conformance::tmp8_a_refused_move_changes_nothing(&both).await;
}

#[tokio::test]
async fn tmt2_only_the_session_that_is_kept_survives() {
    let (store, one, two) = both().await;
    let both = Both {
        store: &store,
        one,
        two,
    };
    conformance::tmt2_only_the_session_that_is_kept_survives(&both).await;
}

#[tokio::test]
async fn s57_a_session_of_another_account_is_not_theirs_to_remove() {
    let (store, one, two) = both().await;
    let both = Both {
        store: &store,
        one,
        two,
    };
    conformance::s57_a_session_of_another_account_is_not_theirs_to_remove(&both).await;
}

#[tokio::test]
async fn s39_a_picture_name_at_the_limit_is_kept() {
    let (store, one, two) = both().await;
    let both = Both {
        store: &store,
        one,
        two,
    };
    conformance::s39_a_picture_name_at_the_limit_is_kept(&both).await;
}

#[tokio::test]
async fn s55_deleting_an_account_leaves_nothing_of_it() {
    let (store, one, two) = both().await;
    let both = Both {
        store: &store,
        one,
        two,
    };
    conformance::s55_deleting_an_account_leaves_nothing_of_it(&both, async {}).await;
}

#[tokio::test]
async fn s51_the_prune_keeps_the_retention_it_is_given() {
    let (store, one, two) = both().await;
    let both = Both {
        store: &store,
        one,
        two,
    };
    conformance::s51_the_prune_keeps_the_retention_it_is_given(&both).await;
}

#[tokio::test]
async fn changing_a_pin_during_verification_invalidates_the_result() {
    use server_accounts::shared_bcrypt_limiter;
    use server_domain::StoreError;
    use server_domain::pin::PinCheck;

    let (store, one, _) = both().await;
    let id = store.profiles_of(one).await.unwrap()[0].id;
    let limiter = shared_bcrypt_limiter();
    let old = limiter.hash("1234", 4).await.unwrap();
    let new = limiter.hash("4567", 4).await.unwrap();
    store.set_pin(one, id, Some(old)).await.unwrap();
    let check = PinCheck {
        pin: Some("1234"),
        now_ms: 1,
    };
    // Poll the check first so it releases the row mutex to run bcrypt before replacement.
    let (attempt, replacement) = tokio::join!(
        biased;
        store.pin_attempt(id, check),
        store.set_pin(one, id, Some(new)),
    );
    replacement.unwrap();
    assert_eq!(attempt, Err(StoreError::Unavailable));
}

#[tokio::test]
async fn a_kids_profile_told_again_that_it_is_one_keeps_its_limit() {
    let (store, one, two) = both().await;
    let both = Both {
        store: &store,
        one,
        two,
    };
    conformance::a_kids_profile_told_again_that_it_is_one_keeps_its_limit(&both).await;
}

#[tokio::test]
async fn a_profile_that_moved_takes_no_pin_from_the_account_it_left() {
    let (store, one, two) = both().await;
    let both = Both {
        store: &store,
        one,
        two,
    };
    conformance::a_profile_that_moved_takes_no_pin_from_the_account_it_left(&both).await;
}
