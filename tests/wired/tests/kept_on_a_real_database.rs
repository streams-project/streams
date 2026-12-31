//! Two servers on one real Postgres. Each keeps what it read in memory, and each hears what the
//! other writes through the database, so neither goes on answering with what has changed.

mod database;
#[path = "../../../server/crates/server/src/heard.rs"]
mod heard;

use std::sync::Arc;
use std::time::Duration;

use heard::Heard;
use server_accounts::{
    AuthError, AuthService, BuiltInAuth, CodePost, Door, KeptAccounts, PgStore, StepUpMethod,
    new_account_id,
};
use server_domain::limits::DEFAULT_LIMITS;
use server_domain::{AccountStore, DoorError, ManualClock, NewAccount, ProfileLimitsRow};
use server_library::{KeptLibrary, LibraryRead, LibraryStore, PgLibrary, Taste, learn};
use sqlx::PgPool;

/// Long enough for a loaded computer. A write that is never heard fails here.
const HEARD_WITHIN: Duration = Duration::from_secs(20);

struct Server {
    door: Door,
    accounts: Arc<KeptAccounts>,
    library: Arc<KeptLibrary>,
}

fn server(pool: PgPool, me: &str) -> Server {
    let clock = Arc::new(ManualClock::new(1_000_000));
    let accounts = Arc::new(KeptAccounts::new(Arc::new(PgStore::new(pool.clone()))));
    let library = Arc::new(KeptLibrary::new(
        Arc::new(PgLibrary::new(pool.clone())),
        1024 * 1024,
    ));
    Heard {
        me: me.into(),
        accounts: accounts.clone(),
        library: library.clone(),
    }
    .follow(pool);
    Server {
        door: Door::new(accounts.clone(), clock, DEFAULT_LIMITS),
        accounts,
        library,
    }
}

/// Ask again until the answer is the wanted one.
async fn until<F: Future<Output = bool>>(what: &str, mut asked: impl FnMut() -> F) {
    let end = tokio::time::Instant::now() + HEARD_WITHIN;
    while !asked().await {
        assert!(tokio::time::Instant::now() < end, "never heard: {what}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test]
async fn each_server_hears_what_the_other_writes() {
    let db = database::fresh().await;
    let one = server(db.another_pool().await, "one");
    let two = server(db.another_pool().await, "two");
    let account = NewAccount {
        id: new_account_id(),
        email: "kept@example.test".into(),
        first_name: "Kept".into(),
        last_name: "Test".into(),
    };
    sqlx::query("insert into auth.users (id) values ($1)")
        .bind(account.id.0)
        .execute(&db.pool)
        .await
        .expect("an account");
    one.door.create_account(&account).await.expect("made");
    let (_, tokens) = one
        .door
        .open_session(account.id, "test", StepUpMethod::Password)
        .await
        .expect("signed in");
    let member = one.door.member(&tokens.access).await.expect("a member");
    let main = one.door.profiles(&member).await.expect("profiles")[0].id;

    // A profile entered on one server is in use on the other.
    assert!(two.door.member(&tokens.access).await.is_ok());
    one.door
        .enter_profile(&member, main, None)
        .await
        .expect("entered");
    until("the profile in use", || async {
        let member = two.door.member(&tokens.access).await.expect("a member");
        two.door.scope(&member).await.is_ok()
    })
    .await;

    // The library: both servers are following by now, or nothing would be kept at all.
    until("the library is kept", || async {
        two.library.stamp(main).is_some() && one.library.stamp(main).is_some()
    })
    .await;
    assert_eq!(two.library.latest(main).await.expect("a number"), 0);
    let mut tx = one.library.begin(main).await.expect("begin");
    let seq = tx.next_seq().await.expect("a change number");
    tx.commit().await.expect("commit");
    until("a change number", || async {
        two.library.latest(main).await.expect("a number") == seq
    })
    .await;

    // What a viewer likes is learned with no change number, and is heard of all the same.
    assert_eq!(
        two.library.taste_of(main).await.expect("taste"),
        Taste::default()
    );
    let mut taste = Taste::default();
    learn(&mut taste, &["Drama".to_owned()], 1.0);
    let mut tx = one.library.begin(main).await.expect("begin");
    tx.put_taste(&taste).await.expect("learned");
    tx.commit().await.expect("commit");
    until("the taste", || async {
        two.library.taste_of(main).await.expect("taste").weights == taste.weights
    })
    .await;

    // Limits set on one hold on the other.
    let there = two.door.member(&tokens.access).await.expect("a member");
    assert_ne!(
        two.door.scope(&there).await.expect("scope").age_limit(),
        "PG"
    );
    let limits = ProfileLimitsRow {
        age_limit: "PG".into(),
        blocked_names: vec![],
    };
    one.accounts
        .set_limits(account.id, main, &limits)
        .await
        .expect("limits");
    until("the limits", || async {
        two.door.scope(&there).await.expect("scope").age_limit() == "PG"
    })
    .await;

    // The sign-in service removes the rows of an account, and the store says so to the others.
    sqlx::query("delete from auth.users where id = $1")
        .bind(account.id.0)
        .execute(&db.pool)
        .await
        .expect("deleted");
    one.accounts
        .delete_account(account.id)
        .await
        .expect("said to the others");
    for server in [&one, &two] {
        until("the account is gone", || async {
            server.door.member(&tokens.access).await == Err(DoorError::Unauthorized)
        })
        .await;
    }
}

/// The post of a server that sends none.
struct NoPost;

#[async_trait::async_trait]
impl CodePost for NoPost {
    async fn deliver(&self, _email: &str, _code: &str, _recovery: bool) -> Result<(), AuthError> {
        Ok(())
    }

    async fn warn_tried(&self, _email: &str) -> Result<(), AuthError> {
        Ok(())
    }
}

/// The account goes with the sign-in service's own write. If nothing after it is ever done, every
/// server still refuses its devices, the one that deleted it included.
#[tokio::test]
async fn an_account_whose_deletion_was_cut_short_is_refused_everywhere() {
    let db = database::fresh().await;
    let one = server(db.another_pool().await, "one");
    let two = server(db.another_pool().await, "two");
    // Made on a connection that writes under the name of the first server, as the server does it.
    let options = db.pool.connect_options().as_ref().clone();
    let named = PgPool::connect_with(options.application_name("one")).await;
    let auth = BuiltInAuth::new(named.expect("a pool"), Arc::new(NoPost));
    let who = auth.sign_up("gone@example.test", "a-long-password").await;
    let account = NewAccount {
        id: who.expect("joins").account,
        email: "gone@example.test".into(),
        first_name: "Gone".into(),
        last_name: "Test".into(),
    };
    one.door.create_account(&account).await.expect("made");
    let (_, tokens) = one
        .door
        .open_session(account.id, "test", StepUpMethod::Password)
        .await
        .expect("signed in");
    // Asked until both keep the row, which they do once they follow the channel.
    for server in [&one, &two] {
        until("the channel is open", || async {
            server
                .library
                .stamp(server_accounts::new_profile_id())
                .is_some()
        })
        .await;
        assert!(server.door.member(&tokens.access).await.is_ok());
    }
    auth.delete(account.id).await.expect("deleted");
    for server in [&one, &two] {
        until("the account is gone", || async {
            server.door.member(&tokens.access).await == Err(DoorError::Unauthorized)
        })
        .await;
    }
}
