//! Built in sign in against a real Postgres, migrated from nothing.

use std::path::Path;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use launcher::postgres::{Postgres, install};
use server_accounts::{AuthError, AuthService, BuiltInAuth, CodePost};

#[derive(Default)]
struct Letterbox(Mutex<Vec<(String, bool)>>, Mutex<Vec<String>>);

#[async_trait]
impl CodePost for Letterbox {
    async fn deliver(&self, _email: &str, code: &str, recovery: bool) -> Result<(), AuthError> {
        self.0
            .lock()
            .expect("the box")
            .push((code.to_owned(), recovery));
        Ok(())
    }

    async fn warn_tried(&self, email: &str) -> Result<(), AuthError> {
        self.1.lock().expect("the warnings").push(email.to_owned());
        Ok(())
    }
}

impl Letterbox {
    fn last(&self) -> String {
        let letters = self.0.lock().expect("the box");
        letters.last().expect("a letter").0.clone()
    }
    fn count(&self) -> usize {
        self.0.lock().expect("the box").len()
    }
    fn warnings(&self) -> Vec<String> {
        self.1.lock().expect("the warnings").clone()
    }
    /// The warnings leave beside the answer, so a test waits for the number it expects.
    async fn warned(&self, times: usize) -> Vec<String> {
        for _ in 0..200 {
            if self.warnings().len() >= times {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        // Long enough for one too many to arrive as well.
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        self.warnings()
    }
}

fn free_port() -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a free port");
    listener.local_addr().expect("address").port()
}

async fn database(name: &str) -> (Postgres, sqlx::PgPool) {
    let dir = std::env::temp_dir().join(format!("wired_auth_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let cache = Path::new(env!("CARGO_TARGET_TMPDIR")).join("database");
    let bin = install(&cache).await.expect("the database installs");
    let running = Postgres::start(&bin, &dir.join("data"), free_port()).expect("it starts");
    let pool = sqlx::PgPool::connect(&running.url)
        .await
        .expect("it answers");
    sqlx::migrate!("../../server/migrations")
        .run(&pool)
        .await
        .expect("the migrations apply from nothing");
    (running, pool)
}

const EMAIL: &str = "ada@example.test";
const PASSWORD: &str = "correct-horse-battery";

#[tokio::test]
async fn sign_in_holds_on_a_real_database() {
    let (running, pool) = database("all").await;
    let post = Arc::new(Letterbox::default());
    let auth = BuiltInAuth::new(pool.clone(), post.clone());

    // Joining, and the address is one person whatever its case.
    let ada = auth.sign_up(EMAIL, PASSWORD).await.expect("joins");
    assert_eq!(
        auth.sign_up("ADA@example.test", PASSWORD).await.err(),
        Some(AuthError::Taken)
    );
    assert_eq!(
        auth.check_password(" Ada@Example.test ", PASSWORD)
            .await
            .expect("signs in")
            .account,
        ada.account
    );
    assert_eq!(
        auth.check_password(EMAIL, "wrong-password").await.err(),
        Some(AuthError::Refused)
    );
    assert_eq!(
        auth.check_password("nobody@example.test", PASSWORD)
            .await
            .err(),
        Some(AuthError::Refused)
    );

    // A password carried over from the old service signs in unchanged.
    let carried = bcrypt::hash("an-old-password", 10).expect("a hash");
    sqlx::query("insert into auth.users (email, encrypted_password) values ($1, $2)")
        .bind("old@example.test")
        .bind(carried)
        .execute(&pool)
        .await
        .expect("an old account");
    assert!(
        auth.check_password("old@example.test", "an-old-password")
            .await
            .is_ok()
    );

    // A code works once, and no stored form of it can be read back.
    auth.send_code(EMAIL).await.expect("a code");
    let code = post.last();
    let stored: String = sqlx::query_scalar("select code_hash from auth.login_codes")
        .fetch_one(&pool)
        .await
        .expect("a row");
    assert!(!stored.contains(&code));
    assert_eq!(
        auth.check_code(EMAIL, &code).await.expect("right").account,
        ada.account
    );
    assert_eq!(
        auth.check_code(EMAIL, &code).await.err(),
        Some(AuthError::Refused)
    );

    // Five wrong tries end a code, even for the person holding the right one.
    auth.send_code(EMAIL).await.expect("a code");
    let code = post.last();
    let wrong = if code == "0000" { "0001" } else { "0000" };
    for _ in 0..5 {
        assert_eq!(
            auth.check_code(EMAIL, wrong).await.err(),
            Some(AuthError::Refused)
        );
    }
    assert_eq!(
        auth.check_code(EMAIL, &code).await.err(),
        Some(AuthError::Refused)
    );

    // The holder hears of it once. A stranger who asks for more codes and ends those too does not
    // fill their letterbox, and a day later it is said again.
    assert_eq!(post.warned(1).await, [EMAIL]);
    let end_a_code = async || {
        auth.send_code(EMAIL).await.expect("a code");
        let wrong = if post.last() == "0000" {
            "0001"
        } else {
            "0000"
        };
        for _ in 0..5 {
            assert!(auth.check_code(EMAIL, wrong).await.is_err());
        }
    };
    end_a_code().await;
    assert_eq!(post.warned(2).await, [EMAIL], "not twice in one day");
    sqlx::query("update auth.login_codes set warned_at = now() - interval '25 hours'")
        .execute(&pool)
        .await
        .expect("a day passes");
    end_a_code().await;
    assert_eq!(post.warned(2).await, [EMAIL, EMAIL]);
    // Wrong codes for an address with no account write to nobody and keep nothing.
    for _ in 0..6 {
        assert!(
            auth.check_code("nobody@example.test", "0000")
                .await
                .is_err()
        );
    }
    assert_eq!(post.warned(3).await.len(), 2);

    // A code lives fifteen minutes.
    auth.send_code(EMAIL).await.expect("a code");
    let lives: f64 = sqlx::query_scalar(
        "select extract(epoch from expires_at - now())::float8 from auth.login_codes",
    )
    .fetch_one(&pool)
    .await
    .expect("a row");
    assert!((890.0..=900.0).contains(&lives), "{lives} seconds");

    // An expired code is refused.
    auth.send_code(EMAIL).await.expect("a code");
    let code = post.last();
    sqlx::query("update auth.login_codes set expires_at = now() - interval '1 second'")
        .execute(&pool)
        .await
        .expect("expired");
    assert_eq!(
        auth.check_code(EMAIL, &code).await.err(),
        Some(AuthError::Refused)
    );

    // A sign in code cannot finish a recovery.
    auth.send_code(EMAIL).await.expect("a code");
    let sign_in_code = post.last();
    assert_eq!(
        auth.finish_recovery(EMAIL, &sign_in_code, "a-new-password")
            .await
            .err(),
        Some(AuthError::Refused)
    );

    // Recovery changes the password.
    auth.send_recovery(EMAIL).await.expect("a code");
    let code = post.last();
    auth.finish_recovery(EMAIL, &code, "a-new-password")
        .await
        .expect("recovers");
    assert!(auth.check_password(EMAIL, "a-new-password").await.is_ok());
    assert_eq!(
        auth.check_password(EMAIL, PASSWORD).await.err(),
        Some(AuthError::Refused)
    );

    // Asking for an unknown address looks the same and sends nothing.
    let sent = post.count();
    assert!(auth.send_code("nobody@example.test").await.is_ok());
    assert_eq!(post.count(), sent);

    // Changes stay on the one person, and a taken address is refused.
    auth.set_phone(ada.account, "+15550100")
        .await
        .expect("phone");
    assert_eq!(
        auth.identity(ada.account)
            .await
            .expect("found")
            .phone
            .as_deref(),
        Some("+15550100")
    );
    assert_eq!(
        auth.set_email(ada.account, "old@example.test").await.err(),
        Some(AuthError::Taken)
    );
    auth.set_email(ada.account, "new@example.test")
        .await
        .expect("moves");
    assert_eq!(
        auth.find_email("NEW@example.test").await.expect("asked"),
        Some(ada.account)
    );
    auth.delete(ada.account).await.expect("gone");
    assert_eq!(
        auth.find_email("new@example.test").await.expect("asked"),
        None
    );

    drop(running);
}

/// A code belongs to the account that asked for it, not to whoever holds the address next.
#[tokio::test]
async fn a_code_ends_when_its_account_leaves_the_address() {
    let (running, pool) = database("left").await;
    let post = Arc::new(Letterbox::default());
    let auth = BuiltInAuth::new(pool, post.clone());
    let ada = auth.sign_up(EMAIL, PASSWORD).await.expect("joins");
    auth.sign_up("taken@example.test", PASSWORD)
        .await
        .expect("joins");
    auth.send_code(EMAIL).await.expect("a code");
    let code = post.last();
    auth.send_recovery(EMAIL).await.expect("a code");
    let recovery = post.last();

    // An address that cannot be taken changes nothing, codes included.
    let refused = auth.set_email(ada.account, "taken@example.test").await;
    assert_eq!(refused, Err(AuthError::Taken));
    assert!(auth.check_code(EMAIL, &code).await.is_ok());
    auth.send_code(EMAIL).await.expect("a code");
    let code = post.last();

    auth.set_email(ada.account, "new@example.test")
        .await
        .expect("moves");
    auth.sign_up(EMAIL, PASSWORD)
        .await
        .expect("somebody else joins");
    assert_eq!(
        auth.check_code(EMAIL, &code).await.err(),
        Some(AuthError::Refused)
    );
    assert_eq!(
        auth.take_recovery(EMAIL, &recovery).await.err(),
        Some(AuthError::Refused)
    );
    drop(running);
}

/// Somebody joins with the address a moment after its holder left it, while a code is on its way
/// in or out. Whichever is first, the code never speaks for the one it was not made for.
#[tokio::test]
async fn a_code_speaks_only_for_the_account_it_was_made_for() {
    let (running, pool) = database("bound").await;
    let post = Arc::new(Letterbox::default());
    let auth = Arc::new(BuiltInAuth::new(pool.clone(), post.clone()));
    let waits = async |on: usize| {
        let sql = "select count(*) from pg_stat_activity where wait_event_type = 'Lock'";
        for _ in 0..500 {
            let waiting: i64 = sqlx::query_scalar(sql).fetch_one(&pool).await.unwrap();
            if usize::try_from(waiting).unwrap() >= on {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        panic!("nobody waits");
    };
    for (n, recovery) in [false, true].into_iter().enumerate() {
        let purpose = if recovery { "recovery" } else { "sign_in" };
        let open = async |email: String, code: String| {
            if recovery {
                auth.take_recovery(&email, &code).await
            } else {
                auth.check_code(&email, &code).await
            }
        };

        // Used while the address changes hands. The code's row is held, so the use waits on it.
        let email = format!("used-{n}@example.test");
        let ada = auth.sign_up(&email, PASSWORD).await.expect("joins");
        let sent = if recovery {
            auth.send_recovery(&email).await
        } else {
            auth.send_code(&email).await
        };
        sent.expect("a code");
        let mut held = pool.begin().await.unwrap();
        sqlx::query("select 1 from auth.login_codes where email = $1 for update")
            .bind(&email)
            .execute(&mut *held)
            .await
            .unwrap();
        let (used, ()) = tokio::join!(open(email.clone(), post.last()), async {
            waits(1).await;
            let away = "update auth.users set email = 'away-' || email where id = $1";
            let moved = sqlx::query(away).bind(ada.account.0).execute(&pool).await;
            moved.unwrap();
            auth.sign_up(&email, PASSWORD).await.expect("another joins");
            held.commit().await.unwrap();
        });
        if let Ok(who) = used {
            assert_eq!(
                who.account, ada.account,
                "{purpose}: opened somebody else's"
            );
        }

        // Made while the address changes hands. A row on its way in holds the making up.
        let email = format!("made-{n}@example.test");
        let ada = auth.sign_up(&email, PASSWORD).await.expect("joins");
        let mut held = pool.begin().await.unwrap();
        let row = "insert into auth.login_codes (email, purpose, code_hash, expires_at) \
                   values ($1, $2, 'x', now())";
        let row = sqlx::query(row).bind(&email).bind(purpose);
        row.execute(&mut *held).await.unwrap();
        let (making, leaving) = (auth.clone(), auth.clone());
        let to = email.clone();
        let making = tokio::spawn(async move {
            if recovery {
                making.send_recovery(&to).await
            } else {
                making.send_code(&to).await
            }
        });
        waits(1).await;
        let away = format!("away-{email}");
        let mut leaving = tokio::spawn(async move { leaving.set_email(ada.account, &away).await });
        // It either goes through or waits for the code that is being made.
        let soon = std::time::Duration::from_millis(500);
        let left = tokio::time::timeout(soon, &mut leaving).await;
        held.rollback().await.unwrap();
        making.await.unwrap().expect("a code");
        match left {
            Ok(done) => done.unwrap().expect("moves"),
            Err(_) => leaving.await.unwrap().expect("moves"),
        }
        auth.sign_up(&email, PASSWORD).await.expect("another joins");
        let late = open(email.clone(), post.last()).await;
        assert_eq!(late.err(), Some(AuthError::Refused), "{purpose}: made late");
    }
    drop(running);
}
