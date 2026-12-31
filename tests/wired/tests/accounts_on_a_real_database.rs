//! The account store against a real Postgres, migrated from nothing.
//!
//! The bodies in `conformance` are the ones that must answer the same here as on the memory store,
//! and `server-accounts/tests/stores.rs` runs the very same bodies there.

#[path = "../../../server/crates/server-accounts/tests/conformance/mod.rs"]
mod conformance;
mod database;

use std::sync::Arc;

use async_trait::async_trait;
use conformance::{Both, make_account};
use server_accounts::{
    AuthError, AuthService, BuiltInAuth, CodePost, Door, PgStore, StepUpMethod, new_account_id,
};
use server_domain::limits::DEFAULT_LIMITS;
use server_domain::{AccountId, AccountStore, DoorError, ManualClock, NewAccount};

async fn door(pool: &sqlx::PgPool) -> (Door, AccountId) {
    let account = NewAccount {
        id: new_account_id(),
        email: "pg@example.test".into(),
        first_name: "Pg".into(),
        last_name: "Test".into(),
    };
    sqlx::query("insert into auth.users (id) values ($1)")
        .bind(account.id.0)
        .execute(pool)
        .await
        .expect("auth row");
    let store: Arc<dyn AccountStore> = Arc::new(PgStore::new(pool.clone()));
    let door = Door::new(store, Arc::new(ManualClock::new(1_000_000)), DEFAULT_LIMITS);
    door.create_account(&account).await.expect("account");
    (door, account.id)
}

/// A store on the test's database, with two accounts whose `auth.users` rows are there.
async fn both(pool: &sqlx::PgPool) -> (Arc<dyn AccountStore>, AccountId, AccountId) {
    let store: Arc<dyn AccountStore> = Arc::new(PgStore::new(pool.clone()));
    let mut made = Vec::new();
    for _ in 0..2 {
        let id = new_account_id();
        sqlx::query("insert into auth.users (id) values ($1)")
            .bind(id.0)
            .execute(pool)
            .await
            .expect("auth row");
        made.push(make_account(&store, id, &format!("{id}@example.test")).await);
    }
    (store, made[0], made[1])
}

/// A post that keeps the codes it was given, so a test can read one.
#[derive(Default)]
struct Letterbox(std::sync::Mutex<Vec<String>>);

#[async_trait]
impl CodePost for Letterbox {
    async fn deliver(&self, _email: &str, code: &str, _recovery: bool) -> Result<(), AuthError> {
        self.0.lock().expect("the box").push(code.to_owned());
        Ok(())
    }
}

// Two tasks really run at once only on a runtime with more than one thread.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn tmt13_one_right_code_signs_in_once_however_many_ask_at_once() {
    let db = database::fresh().await;
    let pool = db.pool.clone();
    let post = Arc::new(Letterbox::default());
    let auth = BuiltInAuth::new(pool, post.clone());
    let email = format!("{}@example.test", new_account_id());
    auth.sign_up(&email, "a-long-enough-password")
        .await
        .expect("an account");
    auth.send_code(&email).await.expect("a code");
    let code = post
        .0
        .lock()
        .expect("the box")
        .last()
        .cloned()
        .expect("a code");
    let auth = Arc::new(auth);
    let (first, second) = (Arc::clone(&auth), Arc::clone(&auth));
    let (one, two) = (email.clone(), email.clone());
    let (right, code_again) = (code.clone(), code.clone());
    let tries = tokio::join!(
        tokio::spawn(async move { first.check_code(&one, &right).await }),
        tokio::spawn(async move { second.check_code(&two, &code_again).await }),
    );
    let signed = [tries.0, tries.1]
        .into_iter()
        .filter(|try_| matches!(try_, Ok(Ok(_))))
        .count();
    assert_eq!(signed, 1, "a code is taken by one submission only");
}

#[tokio::test]
async fn tmt1_a_token_write_that_lost_the_race_changes_nothing() {
    let db = database::fresh().await;
    let (store, one, two) = both(&db.pool).await;
    let both = Both {
        store: &store,
        one,
        two,
    };
    conformance::tmt1_a_token_write_that_lost_the_race_changes_nothing(&both).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn n11_an_approved_device_code_is_taken_once() {
    let db = database::fresh().await;
    let (store, one, two) = both(&db.pool).await;
    let both = Both {
        store: &store,
        one,
        two,
    };
    conformance::n11_an_approved_device_code_is_taken_once(&both).await;
}

#[tokio::test]
async fn tmp8_a_moved_profile_leaves_its_pin_and_kids_flag_behind() {
    let db = database::fresh().await;
    let (store, one, two) = both(&db.pool).await;
    let both = Both {
        store: &store,
        one,
        two,
    };
    conformance::tmp8_a_moved_profile_leaves_its_pin_and_kids_flag_behind(&both).await;
}

#[tokio::test]
async fn tmp8_a_refused_move_changes_nothing() {
    let db = database::fresh().await;
    let (store, one, two) = both(&db.pool).await;
    let both = Both {
        store: &store,
        one,
        two,
    };
    conformance::tmp8_a_refused_move_changes_nothing(&both).await;
}

#[tokio::test]
async fn tmt2_only_the_session_that_is_kept_survives() {
    let db = database::fresh().await;
    let (store, one, two) = both(&db.pool).await;
    let both = Both {
        store: &store,
        one,
        two,
    };
    conformance::tmt2_only_the_session_that_is_kept_survives(&both).await;
}

#[tokio::test]
async fn s57_a_session_of_another_account_is_not_theirs_to_remove() {
    let db = database::fresh().await;
    let (store, one, two) = both(&db.pool).await;
    let both = Both {
        store: &store,
        one,
        two,
    };
    conformance::s57_a_session_of_another_account_is_not_theirs_to_remove(&both).await;
}

#[tokio::test]
async fn s39_a_picture_name_at_the_limit_is_kept() {
    let db = database::fresh().await;
    let (store, one, two) = both(&db.pool).await;
    let both = Both {
        store: &store,
        one,
        two,
    };
    conformance::s39_a_picture_name_at_the_limit_is_kept(&both).await;
}

#[tokio::test]
async fn s38_parallel_inserts_cannot_pass_the_limit() {
    let db = database::fresh().await;
    let (door, account) = door(&db.pool).await;
    let (_, tokens) = door
        .open_session(account, "pg", StepUpMethod::Password)
        .await
        .expect("session");
    let member = door.member(&tokens.access).await.expect("member");
    let tries = (0..8).map(|n| {
        let (door, member) = (door.clone(), member.clone());
        tokio::spawn(async move { door.create_profile(&member, &format!("P{n}"), false).await })
    });
    let mut made = 0;
    for task in tries {
        if task.await.expect("task").is_ok() {
            made += 1;
        }
    }
    assert_eq!(made, 3, "two rows exist, five is the limit");
}

#[tokio::test]
async fn h60_tmp2_deleting_the_active_profile_clears_the_session_row() {
    let db = database::fresh().await;
    let (door, account) = door(&db.pool).await;
    let (_, tokens) = door
        .open_session(account, "pg", StepUpMethod::Password)
        .await
        .expect("session");
    let member = door.member(&tokens.access).await.expect("member");
    let guest = door
        .create_profile(&member, "Guest", false)
        .await
        .expect("guest profile")
        .id;
    door.enter_profile(&member, guest, None)
        .await
        .expect("enter");
    let member = door.member(&tokens.access).await.expect("member");
    door.delete_profile(&member, guest).await.expect("delete");
    let member = door.member(&tokens.access).await.expect("member");
    assert_eq!(door.scope(&member).await, Err(DoorError::ProfileRequired));
}

#[tokio::test]
async fn s55_deleting_an_account_leaves_nothing_of_it() {
    let db = database::fresh().await;
    let (store, one, two) = both(&db.pool).await;
    let both = Both {
        store: &store,
        one,
        two,
    };
    // The real order: the sign in row goes first and the foreign keys carry the rest away.
    let auth = BuiltInAuth::new(db.pool.clone(), Arc::new(Letterbox::default()));
    conformance::s55_deleting_an_account_leaves_nothing_of_it(&both, async {
        auth.delete(one).await.expect("the sign in row goes");
    })
    .await;
}

#[tokio::test]
async fn s51_the_prune_keeps_the_retention_it_is_given() {
    let db = database::fresh().await;
    let (store, one, two) = both(&db.pool).await;
    let both = Both {
        store: &store,
        one,
        two,
    };
    conformance::s51_the_prune_keeps_the_retention_it_is_given(&both).await;
}

#[tokio::test]
async fn passkey_cleanup_removes_expired_challenges_and_account_deletion_cascades() {
    let db = database::fresh().await;
    let (store, account, _) = both(&db.pool).await;
    let statement =
        "insert into auth.webauthn_challenges (user_id, purpose, challenge, rp_id, expires_at)
        values ($1, 'authentication', $2, 'example.test', to_timestamp($3))";
    for (owner, challenge, expires) in [
        (None, 1u8, 999.0),
        (None, 2u8, 1000.0),
        (None, 3u8, 1001.0),
        (Some(account.0), 4u8, 1001.0),
    ] {
        sqlx::query(statement)
            .bind(owner)
            .bind(vec![challenge])
            .bind(expires)
            .execute(&db.pool)
            .await
            .unwrap();
    }
    store.prune(0, 0, 1_000_000).await.unwrap();
    let remaining = || {
        sqlx::query_scalar::<_, Vec<u8>>(
            "select challenge from auth.webauthn_challenges order by challenge",
        )
        .fetch_all(&db.pool)
    };
    assert_eq!(remaining().await.unwrap(), vec![vec![3], vec![4]]);
    BuiltInAuth::new(db.pool.clone(), Arc::new(Letterbox::default()))
        .delete(account)
        .await
        .unwrap();
    assert_eq!(remaining().await.unwrap(), vec![vec![3]]);
}

#[tokio::test]
async fn a_kids_profile_told_again_that_it_is_one_keeps_its_limit() {
    let db = database::fresh().await;
    let (store, one, two) = both(&db.pool).await;
    let both = Both {
        store: &store,
        one,
        two,
    };
    conformance::a_kids_profile_told_again_that_it_is_one_keeps_its_limit(&both).await;
}

/// A profile is deleted from one device while another makes it a Kids one. Both hold the profile's
/// row before anything that hangs on it, so one waits for the other and neither is thrown out.
#[tokio::test]
async fn a_profile_made_a_kids_one_and_deleted_at_once_ends_in_neither_error() {
    let db = database::fresh().await;
    let (store, one, _) = both(&db.pool).await;
    let rows = store.profiles_of(one).await.expect("the profiles");
    let mut grown = rows[0].clone();
    grown.id = server_accounts::new_profile_id();
    (grown.name, grown.is_main) = (String::from("Tom"), false);
    store.insert_profile(&grown, 5).await.expect("a profile");

    // The deletion's first step, taken apart so the change comes between it and the rest.
    let mut deleting = db.pool.begin().await.expect("begin");
    sqlx::query("select 1 from profiles where id = $1 for update")
        .bind(grown.id.0)
        .execute(&mut *deleting)
        .await
        .expect("the row");
    let patch = server_domain::ProfilePatch {
        kind: Some(server_domain::ProfileKind::Kids),
        ..Default::default()
    };
    let (changed, deleted) = tokio::join!(store.update_profile(one, grown.id, &patch), async {
        let waiting = "select count(*) from pg_stat_activity where wait_event_type = 'Lock'";
        while sqlx::query_scalar::<_, i64>(waiting)
            .fetch_one(&db.pool)
            .await
            .expect("a count")
            == 0
        {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        let done = sqlx::query("delete from profiles where id = $1")
            .bind(grown.id.0)
            .execute(&mut *deleting)
            .await;
        deleting.commit().await.and(done.map(|_| ()))
    });
    deleted.expect("the deletion goes through");
    assert_eq!(changed.err(), Some(server_domain::StoreError::NotFound));
}

#[tokio::test]
async fn a_profile_that_moved_takes_no_pin_from_the_account_it_left() {
    let db = database::fresh().await;
    let (store, one, two) = both(&db.pool).await;
    let both = Both {
        store: &store,
        one,
        two,
    };
    conformance::a_profile_that_moved_takes_no_pin_from_the_account_it_left(&both).await;
}
