//! Door, session and profile rules on the memory store.

use std::sync::Arc;

use server_accounts::{
    Door, KeptAccounts, Member, MemoryStore, StepUpMethod, new_account_id, new_session_id,
};
use server_domain::limits::DEFAULT_LIMITS;
use server_domain::{
    AccountId, AccountStore, Consent, DoorError, IssuedTokens, ManualClock, NewAccount, ProfileId,
    ProfileKind, ProfileLimitsRow, ProfilePatch,
};

struct Bench {
    store: Arc<MemoryStore>,
    clock: Arc<ManualClock>,
    door: Door,
    account: AccountId,
}

/// The door as the server runs it: in front of a store that remembers.
async fn bench() -> Bench {
    let store = Arc::new(MemoryStore::new());
    let kept = Arc::new(KeptAccounts::new(store.clone()));
    bench_on(store, kept).await
}

async fn bench_on(store: Arc<MemoryStore>, asked: Arc<dyn AccountStore>) -> Bench {
    let clock = Arc::new(ManualClock::new(1_000_000));
    let door = Door::new(asked, clock.clone(), DEFAULT_LIMITS);
    let account = NewAccount {
        id: new_account_id(),
        email: "ada@example.test".into(),
        first_name: "Ada".into(),
        last_name: "L".into(),
    };
    door.create_account(&account).await.unwrap();
    Bench {
        store,
        clock,
        door,
        account: account.id,
    }
}

impl Bench {
    async fn sign_in(&self) -> (Member, IssuedTokens) {
        let (_, tokens) = self
            .door
            .open_session(self.account, "test device", StepUpMethod::Password)
            .await
            .unwrap();
        let member = self.door.member(&tokens.access).await.unwrap();
        (member, tokens)
    }

    async fn profile(&self, member: &Member, kind: ProfileKind) -> ProfileId {
        let all = self.door.profiles(member).await.unwrap();
        all.iter().find(|row| row.kind == kind).unwrap().id
    }
}

#[tokio::test]
async fn h30_tmk1_a_session_with_no_profile_gets_no_scope() {
    let bench = bench().await;
    let (member, _) = bench.sign_in().await;
    assert_eq!(
        bench.door.scope(&member).await,
        Err(DoorError::ProfileRequired)
    );
}

#[tokio::test]
async fn h31_tmp1_the_scope_comes_from_the_session_row() {
    let bench = bench().await;
    let (member, tokens) = bench.sign_in().await;
    let kids = bench.profile(&member, ProfileKind::Kids).await;
    bench.door.enter_profile(&member, kids, None).await.unwrap();
    let member = bench.door.member(&tokens.access).await.unwrap();
    let scope = bench.door.scope(&member).await.unwrap();
    assert_eq!(scope.profile(), kids);
    assert_eq!(scope.age_limit(), "PG");
    assert_eq!(scope.kind(), ProfileKind::Kids);
}

#[tokio::test]
async fn h31_a_profile_of_another_account_is_not_found() {
    let first = bench().await;
    let (member, _) = first.sign_in().await;
    let other = NewAccount {
        id: new_account_id(),
        email: "b@example.test".into(),
        first_name: "B".into(),
        last_name: "C".into(),
    };
    first.door.create_account(&other).await.unwrap();
    let (_, tokens) = first
        .door
        .open_session(other.id, "other", StepUpMethod::Password)
        .await
        .unwrap();
    let stranger = first.door.member(&tokens.access).await.unwrap();
    let theirs = first.door.profiles(&stranger).await.unwrap()[0].id;
    assert_eq!(
        first.door.enter_profile(&member, theirs, None).await,
        Err(DoorError::NotFound)
    );
}

#[tokio::test]
async fn h60_tmp2_deleting_the_active_profile_brings_the_picker_back() {
    let bench = bench().await;
    let (member, tokens) = bench.sign_in().await;
    let extra = bench
        .door
        .create_profile(&member, "Tom", false)
        .await
        .unwrap();
    bench
        .door
        .enter_profile(&member, extra.id, None)
        .await
        .unwrap();
    let member = bench.door.member(&tokens.access).await.unwrap();
    bench.door.delete_profile(&member, extra.id).await.unwrap();
    let member = bench.door.member(&tokens.access).await.unwrap();
    assert_eq!(
        bench.door.scope(&member).await,
        Err(DoorError::ProfileRequired)
    );
}

#[tokio::test]
async fn s43_a_pin_is_checked_on_the_server_and_locks() {
    let bench = bench().await;
    let (member, _) = bench.sign_in().await;
    let main = bench.profile(&member, ProfileKind::Adult).await;
    bench
        .door
        .set_pin(&member, main, Some("1234"))
        .await
        .unwrap();
    assert_eq!(
        bench.door.enter_profile(&member, main, None).await,
        Err(DoorError::PinRequired)
    );
    for _ in 0..5 {
        assert_eq!(
            bench.door.enter_profile(&member, main, Some("0000")).await,
            Err(DoorError::PinWrong)
        );
    }
    assert!(matches!(
        bench.door.enter_profile(&member, main, Some("1234")).await,
        Err(DoorError::PinLocked { .. })
    ));
    assert!(
        bench
            .store
            .events(bench.account)
            .contains(&"pin_locked".to_owned())
    );
    bench.clock.advance_ms(900_001);
    assert!(
        bench
            .door
            .enter_profile(&member, main, Some("1234"))
            .await
            .is_ok()
    );
}

#[tokio::test]
async fn s42_a_step_up_lasts_300_seconds_and_refresh_never_renews_it() {
    let bench = bench().await;
    let (member, tokens) = bench.sign_in().await;
    let main = bench.profile(&member, ProfileKind::Adult).await;
    assert!(bench.door.has_step_up(&member));
    bench.clock.advance_ms(301_000);
    let renewed = bench.door.refresh(&tokens.refresh).await.unwrap();
    let member = bench.door.member(&renewed.access).await.unwrap();
    assert!(!bench.door.has_step_up(&member));
    assert_eq!(
        bench.door.set_pin(&member, main, Some("1234")).await,
        Err(DoorError::StepUpRequired)
    );
}

#[tokio::test]
async fn h27_tmp6_limits_need_a_step_up() {
    let bench = bench().await;
    let (member, _) = bench.sign_in().await;
    let main = bench.profile(&member, ProfileKind::Adult).await;
    bench.clock.advance_ms(301_000);
    let member = bench
        .door
        .member(&bench.sign_in_no_step_up().await)
        .await
        .unwrap();
    let row = ProfileLimitsRow {
        age_limit: "12".into(),
        blocked_names: vec![],
    };
    assert_eq!(
        bench.door.set_limits(&member, main, row).await,
        Err(DoorError::StepUpRequired)
    );
}

impl Bench {
    async fn sign_in_no_step_up(&self) -> String {
        let (_, tokens) = self
            .door
            .open_device_session(self.account, "device code")
            .await
            .unwrap();
        tokens.access
    }
}

#[tokio::test]
async fn tmt11_a_device_code_session_has_no_step_up_power() {
    let bench = bench().await;
    let access = bench.sign_in_no_step_up().await;
    let member = bench.door.member(&access).await.unwrap();
    assert!(!bench.door.has_step_up(&member));
}

#[tokio::test]
async fn s40_main_and_last_profile_rules() {
    let bench = bench().await;
    let (member, _) = bench.sign_in().await;
    let main = bench.profile(&member, ProfileKind::Adult).await;
    let kids = bench.profile(&member, ProfileKind::Kids).await;
    assert_eq!(
        bench.door.delete_profile(&member, main).await,
        Err(DoorError::Refused("main_profile"))
    );
    assert_eq!(
        bench.door.set_main_profile(&member, kids).await,
        Err(DoorError::Refused("main_profile_kids"))
    );
    let patch = ProfilePatch {
        kind: Some(ProfileKind::Kids),
        ..ProfilePatch::default()
    };
    assert_eq!(
        bench.door.update_profile(&member, main, patch).await,
        Err(DoorError::Refused("main_profile_kids"))
    );
    bench.door.delete_profile(&member, kids).await.unwrap();
    assert_eq!(
        bench.door.delete_profile(&member, main).await,
        Err(DoorError::Refused("last_profile"))
    );
}

#[tokio::test]
async fn s38_five_profiles_kids_included_and_names_are_unique() {
    let bench = bench().await;
    let (member, _) = bench.sign_in().await;
    assert_eq!(
        bench.door.create_profile(&member, " ada ", false).await,
        Err(DoorError::Refused("profile_name_taken"))
    );
    for name in ["One", "Two", "Three"] {
        bench
            .door
            .create_profile(&member, name, false)
            .await
            .unwrap();
    }
    assert_eq!(
        bench.door.create_profile(&member, "Six", false).await,
        Err(DoorError::Refused("profile_limit"))
    );
}

#[tokio::test]
async fn tmt10_an_outage_is_not_a_sign_out() {
    let store = Arc::new(MemoryStore::new());
    let bench = bench_on(store.clone(), store).await;
    let (_, tokens) = bench.sign_in().await;
    bench.store.set_down(true);
    assert!(matches!(
        bench.door.member(&tokens.access).await,
        Err(DoorError::Unavailable { .. })
    ));
    assert!(matches!(
        bench.door.refresh(&tokens.refresh).await,
        Err(DoorError::Unavailable { .. })
    ));
    bench.store.set_down(false);
    assert!(bench.door.member(&tokens.access).await.is_ok());
}

#[tokio::test]
async fn tmt2_a_revoked_session_stops_on_the_next_request() {
    let bench = bench().await;
    let (member, tokens) = bench.sign_in().await;
    bench.door.sign_out(&member, false).await.unwrap();
    assert_eq!(
        bench.door.member(&tokens.access).await,
        Err(DoorError::Unauthorized)
    );
}

#[tokio::test]
async fn s58_the_access_token_lapses_after_fifteen_minutes() {
    let bench = bench().await;
    let (_, tokens) = bench.sign_in().await;
    bench.clock.advance_ms(900_000);
    assert_eq!(
        bench.door.member(&tokens.access).await,
        Err(DoorError::Unauthorized)
    );
    assert!(bench.door.refresh(&tokens.refresh).await.is_ok());
}

#[tokio::test]
async fn tmt1_a_lost_reply_gets_the_same_next_token() {
    let bench = bench().await;
    let (_, tokens) = bench.sign_in().await;
    let first = bench.door.refresh(&tokens.refresh).await.unwrap();
    let again = bench.door.refresh(&tokens.refresh).await.unwrap();
    assert_eq!(first.refresh, again.refresh);
    // Using next kills the old current, and reuse of a dead token ends the session.
    let third = bench.door.refresh(&first.refresh).await.unwrap();
    let fourth = bench.door.refresh(&third.refresh).await.unwrap();
    assert_eq!(
        bench.door.refresh(&tokens.refresh).await,
        Err(DoorError::SessionEnded)
    );
    assert_eq!(
        bench.door.refresh(&fourth.refresh).await,
        Err(DoorError::SessionEnded)
    );
}

#[tokio::test]
async fn tmt1_strict_alternation_ends_past_the_reuse_window() {
    // A thief and the device hold one token and take turns, so no dead token is ever shown.
    let bench = bench().await;
    let (_, tokens) = bench.sign_in().await;
    let thief = bench.door.refresh(&tokens.refresh).await.unwrap();
    let device = bench.door.refresh(&tokens.refresh).await.unwrap();
    assert_eq!(thief.refresh, device.refresh);
    let thief = bench.door.refresh(&thief.refresh).await.unwrap();
    bench
        .clock
        .advance_ms(u64::from(DEFAULT_LIMITS.refresh_reuse_s) * 1000 + 1);
    assert_eq!(
        bench.door.refresh(&device.refresh).await,
        Err(DoorError::SessionEnded)
    );
    assert_eq!(
        bench.door.refresh(&thief.refresh).await,
        Err(DoorError::SessionEnded)
    );
}

#[tokio::test]
async fn s126_a_session_idle_for_thirty_days_ends() {
    let bench = bench().await;
    let (_, tokens) = bench.sign_in().await;
    bench
        .clock
        .advance_ms(u64::from(DEFAULT_LIMITS.idle_s) * 1000 + 1);
    assert_eq!(
        bench.door.refresh(&tokens.refresh).await,
        Err(DoorError::SessionEnded)
    );
}

#[tokio::test]
async fn tmt9_invented_tokens_are_metered_before_a_lookup() {
    let bench = bench().await;
    for _ in 0..600 {
        bench.door.meter_call("203.0.113.9").unwrap();
    }
    assert!(matches!(
        bench.door.meter_call("203.0.113.9"),
        Err(DoorError::RateLimited { .. })
    ));
    assert!(bench.door.meter_call("203.0.113.10").is_ok());
}

#[tokio::test]
async fn tmt7_sign_in_tries_are_metered_by_name_and_address() {
    let bench = bench().await;
    for n in 0..10 {
        bench
            .door
            .meter_sign_in("Ada@example.test", &format!("198.51.100.{n}"))
            .unwrap();
    }
    assert!(matches!(
        bench
            .door
            .meter_sign_in(" ada@example.test ", "198.51.100.99"),
        Err(DoorError::RateLimited { .. })
    ));
}

#[tokio::test]
async fn tmt1_a_device_many_steps_behind_a_thief_ends_the_session() {
    let bench = bench().await;
    let (_, tokens) = bench.sign_in().await;
    let mut thief = bench.door.refresh(&tokens.refresh).await.unwrap();
    for _ in 0..20 {
        thief = bench.door.refresh(&thief.refresh).await.unwrap();
    }
    assert_eq!(
        bench.door.refresh(&tokens.refresh).await,
        Err(DoorError::SessionEnded)
    );
    assert_eq!(
        bench.door.refresh(&thief.refresh).await,
        Err(DoorError::SessionEnded)
    );
}

#[tokio::test]
async fn h31_a_stale_copy_of_a_session_cannot_undo_a_consent_or_a_profile() {
    let bench = bench().await;
    let (held, tokens) = bench.sign_in().await;
    let door = &bench.door;
    door.set_consent(&held, Consent { personal: true })
        .await
        .unwrap();
    let profile = bench.profile(&held, ProfileKind::Adult).await;
    door.enter_profile(&held, profile, None).await.unwrap();
    door.record_step_up(&held, StepUpMethod::Code)
        .await
        .unwrap();
    let scope = door
        .scope(&door.member(&tokens.access).await.unwrap())
        .await
        .unwrap();
    assert!(scope.consent().personal, "entering a profile kept consent");
    door.refresh(&tokens.refresh).await.unwrap();
    let after = door
        .store()
        .session(held.session_id())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        after.active_profile,
        Some(profile),
        "a refresh kept the profile"
    );
    assert!(after.consent.personal, "a refresh kept consent");
}

#[tokio::test]
async fn tmt12_signing_a_device_out_needs_a_recent_password_or_code() {
    let bench = bench().await;
    let (proved, _) = bench.sign_in().await;
    let plain = bench
        .door
        .member(&bench.sign_in_no_step_up().await)
        .await
        .unwrap();
    // A device session proved nothing, and a stolen access token is no better, so neither may
    // throw the account's devices off.
    assert_eq!(
        bench.door.remove_device(&plain, proved.session_id()).await,
        Err(DoorError::StepUpRequired)
    );
    assert_eq!(
        bench.door.remove_other_devices(&plain).await,
        Err(DoorError::StepUpRequired)
    );
    assert_eq!(
        bench.door.remove_device(&proved, new_session_id()).await,
        Err(DoorError::NotFound),
        "a device this account does not hold is simply not there"
    );
    bench.door.remove_other_devices(&proved).await.unwrap();
    let store = bench.door.store();
    assert!(store.session(plain.session_id()).await.unwrap().is_none());
    assert!(store.session(proved.session_id()).await.unwrap().is_some());
}

#[tokio::test]
async fn s39_a_picture_name_the_column_cannot_hold_is_refused_here() {
    let bench = bench().await;
    let (member, _) = bench.sign_in().await;
    let main = bench.profile(&member, ProfileKind::Adult).await;
    let patch = |avatar: &str| ProfilePatch {
        avatar: Some(avatar.to_owned()),
        ..ProfilePatch::default()
    };
    // Left to the column, these come back as a store that is busy and a client that retries for
    // ever, and the memory store takes them where Postgres does not.
    assert_eq!(
        bench
            .door
            .update_profile(&member, main, patch(&"a".repeat(65)))
            .await,
        Err(DoorError::BadValue("avatar"))
    );
    assert_eq!(
        bench.door.update_profile(&member, main, patch("")).await,
        Err(DoorError::BadValue("avatar"))
    );
    assert_eq!(
        bench
            .door
            .update_profile(&member, main, patch("two words"))
            .await,
        Err(DoorError::BadValue("avatar"))
    );
    let kept = bench
        .door
        .update_profile(&member, main, patch("/avatars/orange.webp"))
        .await
        .unwrap();
    assert_eq!(kept.avatar, "/avatars/orange.webp");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn tmt1_two_refreshes_at_once_leave_the_device_with_a_token_the_row_knows() {
    let bench = bench().await;
    for _ in 0..50 {
        let (_, tokens) = bench.sign_in().await;
        // The device holds both: the token whose reply it kept, and the one it was offered.
        let offered = bench.door.refresh(&tokens.refresh).await.unwrap();
        let (one, two) = (bench.door.clone(), bench.door.clone());
        let (current, next) = (tokens.refresh.clone(), offered.refresh.clone());
        let tries = tokio::join!(
            tokio::spawn(async move { one.refresh(&current).await }),
            tokio::spawn(async move { two.refresh(&next).await }),
        );
        let offer = tries.0.expect("the task");
        let promote = tries.1.expect("the task");
        assert_ne!(
            promote.as_ref().err(),
            Some(&DoorError::SessionEnded),
            "the token the server itself offered is never read as a theft"
        );
        // When both were answered, the retry either came first or overlapped the promotion, and
        // either way the token the device was given last must be one the row knows. A write that
        // put the pair it had read back over the promotion is what used to break that.
        if let (Ok(_), Ok(held)) = (&offer, &promote) {
            assert!(
                bench.door.refresh(&held.refresh).await.is_ok(),
                "the promotion that was answered still stands"
            );
        }
    }
}

#[tokio::test]
async fn tmt1_the_token_that_promoted_answers_the_same_twice() {
    let bench = bench().await;
    let (_, tokens) = bench.sign_in().await;
    let offered = bench.door.refresh(&tokens.refresh).await.unwrap();
    let first = bench.door.refresh(&offered.refresh).await.unwrap();
    let again = bench.door.refresh(&offered.refresh).await.unwrap();
    assert_eq!(
        first.refresh, again.refresh,
        "a device that sends the same token twice gets the same answer twice"
    );
    assert!(
        bench.door.refresh(&again.refresh).await.is_ok(),
        "and it is still signed in"
    );
}

/// The hash of a PIN takes a while, and the profile may have gone to another account by then.
#[tokio::test]
async fn a_pin_is_never_written_to_a_profile_that_moved_away_meanwhile() {
    let bench = bench().await;
    let (member, _) = bench.sign_in().await;
    let extra = bench.door.create_profile(&member, "Tom", false).await;
    let extra = extra.unwrap().id;
    let other = NewAccount {
        id: new_account_id(),
        email: "b@example.test".into(),
        first_name: "B".into(),
        last_name: "C".into(),
    };
    bench.door.create_account(&other).await.unwrap();
    // The first runs until it waits for the hash, then the second runs whole.
    let (set, moved) = tokio::join!(
        bench.door.set_pin(&member, extra, Some("9876")),
        bench.store.move_profile(bench.account, extra, other.id, 5),
    );
    moved.unwrap();
    let row = bench.store.profile(other.id, extra).await.unwrap().unwrap();
    assert!(!row.has_pin, "the PIN of the account it left");
    assert_eq!(set, Err(DoorError::NotFound));
}

/// Once the new tokens are written they are the only ones that work, so nothing after that may
/// keep them from the device.
#[tokio::test]
async fn a_renewal_that_was_written_is_answered_though_the_store_goes_away() {
    let bench = bench().await;
    let (_, tokens) = bench.sign_in().await;
    bench.store.go_down_after_a_renewal();
    let (account, renewed) = bench.door.refresh_for(&tokens.refresh).await.unwrap();
    assert_eq!(account, bench.account);
    bench.store.set_down(false);
    assert!(bench.door.member(&renewed.access).await.is_ok());
}
