//! The library's change numbers on a real Postgres, migrated from nothing.

mod database;

use server_accounts::{new_account_id, new_profile_id};
use server_library::{LibraryStore, LibraryTx, PgLibrary};

#[tokio::test]
async fn h53_one_writer_per_profile_keeps_change_numbers_in_order() {
    let db = database::fresh().await;
    let account = new_account_id();
    let profile = new_profile_id();
    sqlx::query("insert into auth.users (id) values ($1)")
        .bind(account.0)
        .execute(&db.pool)
        .await
        .expect("an account");
    sqlx::query("insert into profiles (id, user_id, name, is_main) values ($1, $2, 'Main', true)")
        .bind(profile.0)
        .bind(account.0)
        .execute(&db.pool)
        .await
        .expect("a profile");
    let store = PgLibrary::new(db.pool.clone());
    let mut tx: Box<dyn LibraryTx> = store.begin(profile).await.expect("begin");
    let first = tx.next_seq().await.expect("seq");
    let second = tx.next_seq().await.expect("seq");
    assert_eq!(second, first + 1);
    tx.commit().await.expect("commit");
}
