//! The library on a real Postgres, migrated from nothing: its change numbers, and the position
//! reports of many viewers saved in one transaction.

mod database;

use std::sync::Arc;

use contract::command::{Outcome, PositionIntent};
use contract::{EpisodeRef, TitleKey, TitleKind};
use server_accounts::{new_account_id, new_profile_id};
use server_domain::ProfileId;
use server_library::{
    HiddenTitle, LibraryRead, LibraryStore, LibraryTx, MemoryLibrary, PgLibrary, PositionAsk,
};
use sqlx::PgPool;

async fn a_profile(pool: &PgPool) -> ProfileId {
    let (account, profile) = (new_account_id(), new_profile_id());
    sqlx::query("insert into auth.users (id) values ($1)")
        .bind(account.0)
        .execute(pool)
        .await
        .expect("an account");
    sqlx::query("insert into profiles (id, user_id, name, is_main) values ($1, $2, 'Main', true)")
        .bind(profile.0)
        .bind(account.0)
        .execute(pool)
        .await
        .expect("a profile");
    profile
}

/// A small number that looks random and is the same on every run.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (self.0 >> 33) % sides
    }

    fn of<T: Clone>(&mut self, choices: &[T]) -> T {
        choices[usize::try_from(self.roll(choices.len() as u64)).unwrap()].clone()
    }
}

fn series() -> TitleKey {
    TitleKey::new(TitleKind::Tv, 7).unwrap()
}

/// Any report a player could send: late ones, restarts, two devices, a film and episodes, and one
/// the rule refuses.
fn any_report(dice: &mut Dice, profile: ProfileId, n: u64) -> PositionAsk {
    let film = dice.roll(3) == 0;
    let episode = dice.of(&[1, 1, 2]);
    PositionAsk {
        profile,
        op_id: format!("op-{}", if dice.roll(12) == 0 { n / 2 } else { n }),
        title: if film {
            TitleKey::new(TitleKind::Movie, 3).unwrap()
        } else {
            series()
        },
        episode: (!film).then_some(EpisodeRef { season: 1, episode }),
        position_s: u32::try_from(dice.roll(1300)).unwrap(),
        duration_s: dice.of(&[1200, 1200, 1200, 1200, 0]),
        watch_session_id: dice
            .of(&[Some("one"), Some("one"), Some("two"), None])
            .map(Into::into),
        intent: dice.of(&[
            None,
            Some(PositionIntent::Progress),
            Some(PositionIntent::Restart),
        ]),
        base_version: dice.of(&[None, None, Some(0), Some(2), Some(50)]),
        at: 1_000_000 + n * 1000 - dice.roll(9) * 1000,
        age_known: dice.roll(2) == 0,
    }
}

/// The rule is checked on the store in memory by many tests. Here the database is told the same
/// things in groups, and must answer and hold the same.
#[tokio::test]
async fn reports_saved_together_leave_what_reports_saved_alone_leave() {
    let db = database::fresh().await;
    let real = PgLibrary::new(db.pool.clone());
    let memory = Arc::new(MemoryLibrary::default());
    let mut profiles = Vec::new();
    for _ in 0..4 {
        profiles.push(a_profile(&db.pool).await);
    }
    let mut dice = Dice(20_261_230);
    let mut seen = [0; 3];
    for n in 1..=120_u64 {
        let first = usize::try_from(dice.roll(4)).unwrap();
        let asks: Vec<PositionAsk> = profiles[first..]
            .iter()
            .map(|profile| any_report(&mut dice, *profile, n))
            .collect();
        let together = real.report(&asks, n).await.expect("saved together");
        for (ask, outcome) in asks.iter().zip(&together) {
            let alone = memory.report(std::slice::from_ref(ask), n).await.unwrap();
            assert_eq!(alone, [*outcome], "report {n}: {ask:?}");
            seen[match outcome {
                Outcome::Applied => 0,
                Outcome::Superseded => 1,
                _ => 2,
            }] += 1;
        }
        // Now and then a title is hidden, or history cleared, on both.
        if dice.roll(10) == 0 {
            let (profile, clears) = (dice.of(&profiles), dice.roll(3) == 0);
            let stores: [&dyn LibraryStore; 2] = [&real, &memory];
            for store in stores {
                let mut tx = store.begin(profile).await.expect("begin");
                let seq = tx.next_seq().await.expect("seq");
                let at = 1_000_000 + n * 1000;
                if clears {
                    tx.clear_history(at, seq).await.expect("cleared");
                } else {
                    let hidden = HiddenTitle {
                        title: series(),
                        hidden_ms: at,
                        seq,
                    };
                    tx.put_hidden(&hidden).await.expect("hidden");
                }
                tx.commit().await.expect("commit");
            }
        }
    }
    assert!(seen.iter().all(|count| *count > 10), "{seen:?}");
    for profile in profiles {
        let held = real.positions(profile, 50).await.expect("positions");
        let mut wanted = memory.positions(profile, 50).await.unwrap();
        let mut held = held;
        for rows in [&mut held, &mut wanted] {
            rows.sort_by_key(|row| (row.title.id(), row.episode.clone().map(|one| one.episode)));
        }
        assert_eq!(held, wanted);
        assert_eq!(
            real.latest(profile).await.unwrap(),
            memory.latest(profile).await.unwrap()
        );
        let episode = Some(EpisodeRef {
            season: 1,
            episode: 1,
        });
        let mut held = real
            .watch_sessions(profile, series(), episode.clone())
            .await
            .unwrap();
        let mut wanted = memory
            .watch_sessions(profile, series(), episode)
            .await
            .unwrap();
        for rows in [&mut held, &mut wanted] {
            rows.sort_by(|a, b| a.watch_session_id.cmp(&b.watch_session_id));
        }
        assert_eq!(held, wanted);
        let hidden = real.hidden_titles(profile, 9).await.unwrap();
        assert_eq!(hidden, memory.hidden_titles(profile, 9).await.unwrap());
    }
}

/// A group is saved whole or not at all, so what is tried again alone was never half there.
#[tokio::test]
async fn one_unknown_profile_leaves_nothing_of_its_group_behind() {
    let db = database::fresh().await;
    let store = PgLibrary::new(db.pool.clone());
    let known = a_profile(&db.pool).await;
    let mut dice = Dice(1);
    let mut ask = any_report(&mut dice, known, 1);
    ask.duration_s = 1200;
    let mut lost = ask.clone();
    lost.profile = new_profile_id();
    assert!(store.report(&[ask.clone(), lost], 1).await.is_err());
    assert!(
        store
            .positions(known, 9)
            .await
            .expect("positions")
            .is_empty()
    );
    let saved = store.report(&[ask], 2).await.expect("saved alone");
    assert_eq!(saved, [Outcome::Applied]);
    assert_eq!(store.positions(known, 9).await.expect("positions").len(), 1);
}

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
