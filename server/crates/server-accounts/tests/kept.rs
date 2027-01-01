//! An account store that remembers never answers with what a write has changed, and asks the store
//! behind it only once for what did not change.

use std::sync::Arc;

use server_accounts::{Door, KeptAccounts, MemoryStore, StepUpMethod, new_account_id};
use server_domain::limits::DEFAULT_LIMITS;
use server_domain::{AccountStore, DoorError, ManualClock, NewAccount, ProfileLimitsRow};

struct Two {
    store: Arc<MemoryStore>,
    kept: Arc<KeptAccounts>,
    /// This server's door, and the door of another server on the same store.
    here: Door,
    there: Door,
    access: String,
    refresh: String,
}

async fn two() -> Two {
    let store = Arc::new(MemoryStore::new());
    let kept = Arc::new(KeptAccounts::new(store.clone()));
    let clock = Arc::new(ManualClock::new(1_000_000));
    let here = Door::new(kept.clone(), clock.clone(), DEFAULT_LIMITS);
    let there = Door::new(store.clone(), clock, DEFAULT_LIMITS);
    let account = NewAccount {
        id: new_account_id(),
        email: "ada@example.test".into(),
        first_name: "Ada".into(),
        last_name: "L".into(),
    };
    here.create_account(&account).await.unwrap();
    let (_, tokens) = here
        .open_session(account.id, "test device", StepUpMethod::Password)
        .await
        .unwrap();
    Two {
        store,
        kept,
        here,
        there,
        access: tokens.access,
        refresh: tokens.refresh,
    }
}

#[tokio::test]
async fn a_known_device_and_profile_need_no_second_read() {
    let two = two().await;
    let member = two.here.member(&two.access).await.unwrap();
    let main = two.here.profiles(&member).await.unwrap()[0].id;
    two.here.enter_profile(&member, main, None).await.unwrap();
    let member = two.here.member(&two.access).await.unwrap();
    let scope = two.here.scope(&member).await.unwrap();
    two.store.set_down(true);
    let member = two.here.member(&two.access).await.unwrap();
    assert_eq!(two.here.scope(&member).await.unwrap(), scope);
}

#[tokio::test]
async fn a_sign_out_on_another_server_holds_once_heard() {
    let two = two().await;
    let member = two.here.member(&two.access).await.unwrap();
    let there = two.there.member(&two.access).await.unwrap();
    two.there.sign_out(&there, false).await.unwrap();
    two.kept.wrote_session(member.session_id());
    assert_eq!(
        two.here.member(&two.access).await,
        Err(DoorError::Unauthorized)
    );
}

#[tokio::test]
async fn a_token_renewed_on_another_server_holds_once_heard() {
    let two = two().await;
    let member = two.here.member(&two.access).await.unwrap();
    let renewed = two.there.refresh(&two.refresh).await.unwrap();
    two.kept.wrote_session(member.session_id());
    assert_eq!(
        two.here.member(&two.access).await.is_ok(),
        two.there.member(&two.access).await.is_ok()
    );
    assert!(two.here.member(&renewed.access).await.is_ok());
}

#[tokio::test]
async fn limits_set_on_another_server_hold_once_heard() {
    let two = two().await;
    let member = two.here.member(&two.access).await.unwrap();
    let main = two.here.profiles(&member).await.unwrap()[0].id;
    two.here.enter_profile(&member, main, None).await.unwrap();
    let member = two.here.member(&two.access).await.unwrap();
    assert_ne!(two.here.scope(&member).await.unwrap().age_limit(), "PG");
    let limits = ProfileLimitsRow {
        age_limit: "PG".into(),
        blocked_names: vec![],
    };
    two.store
        .set_limits(member.account(), main, &limits)
        .await
        .unwrap();
    two.kept.wrote_profile(main);
    assert_eq!(two.here.scope(&member).await.unwrap().age_limit(), "PG");
}

#[tokio::test]
async fn a_signed_token_reads_its_session_once_and_again_after_a_write_elsewhere() {
    let two = two().await;
    let member = two.here.member(&two.access).await.unwrap();
    let (session, account) = (member.session_id(), member.account());
    two.here.member_known(session, account).await.unwrap();
    two.store.set_down(true);
    assert!(two.here.member_known(session, account).await.is_ok());
    assert_eq!(
        two.here.member_known(session, new_account_id()).await,
        Err(DoorError::Unavailable { retry_after_s: 5 }),
        "a kept row answers for its own account only"
    );
    two.store.set_down(false);
    let there = two.there.member(&two.access).await.unwrap();
    two.there.sign_out(&there, false).await.unwrap();
    two.kept.wrote_session(session);
    assert_eq!(
        two.here.member_known(session, account).await,
        Err(DoorError::Unauthorized)
    );
}

#[tokio::test]
async fn nothing_is_kept_while_other_servers_are_not_heard() {
    let two = two().await;
    assert!(two.here.member(&two.access).await.is_ok());
    two.kept.listen(false);
    let there = two.there.member(&two.access).await.unwrap();
    two.there.sign_out(&there, false).await.unwrap();
    assert_eq!(
        two.here.member(&two.access).await,
        Err(DoorError::Unauthorized)
    );
    // What was read before the silence is not trusted after it either.
    two.kept.listen(true);
    assert_eq!(
        two.here.member(&two.access).await,
        Err(DoorError::Unauthorized)
    );
}

#[tokio::test]
async fn a_pruned_session_is_refused_at_once() {
    let two = two().await;
    assert!(two.here.member(&two.access).await.is_ok());
    let gone = two.kept.prune(2_000_000, 0, 2_000_000).await.unwrap();
    assert_eq!(gone, 1);
    assert_eq!(
        two.here.member(&two.access).await,
        Err(DoorError::Unauthorized),
        "a session deleted by prune must not keep authenticating from cache"
    );
}
