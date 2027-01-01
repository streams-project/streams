//! The library on a real Postgres, migrated from nothing: its change numbers, and the position
//! reports of many viewers saved in one transaction.

mod database;

use std::sync::Arc;

use contract::command::{Outcome, PositionIntent};
use contract::{EpisodeRef, TitleKey, TitleKind};
use server_accounts::{new_account_id, new_profile_id};
use server_domain::ProfileId;
use server_library::{
    HiddenTitle, KeptLibrary, LibraryRead, LibraryStore, LibraryTx, MemoryLibrary, PgLibrary,
    PositionAsk,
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
        for (ask, reported) in asks.iter().zip(&together) {
            let alone = memory.report(std::slice::from_ref(ask), n).await.unwrap();
            assert_eq!(alone[0], *reported, "report {n}: {ask:?}");
            seen[match reported.outcome {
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
    assert_eq!(saved[0].outcome, Outcome::Applied);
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

/// One server's library, kept in memory, beside the database it reads.
struct Watched {
    kept: KeptLibrary,
    real: PgLibrary,
    profile: ProfileId,
}

impl Watched {
    /// What is kept is what the database holds, whichever way it is asked for.
    async fn is_true(&self, after: &str) {
        let (kept, real, profile) = (&self.kept, &self.real, self.profile);
        for limit in [500, 2] {
            let (kept, real) = (kept.recent(profile, limit), real.recent(profile, limit));
            assert_eq!(kept.await.unwrap(), real.await.unwrap(), "{after}");
        }
        assert_eq!(
            kept.latest(profile).await.unwrap(),
            real.latest(profile).await.unwrap(),
            "{after}"
        );
        assert_eq!(
            kept.kept_places_of(profile, series()).await.unwrap(),
            real.places_of(profile, series()).await.unwrap(),
            "{after}"
        );
    }

    async fn report(&self, store: &dyn LibraryStore, ask: &PositionAsk, wanted: Outcome) {
        let reported = store.report(std::slice::from_ref(ask), 1).await.unwrap();
        assert_eq!(reported[0].outcome, wanted, "{ask:?}");
    }

    /// Hide a title, which is what "remove from Continue Watching" does, or clear everything.
    async fn remove(&self, store: &dyn LibraryStore, title: Option<TitleKey>, at: u64) {
        let mut tx = store.begin(self.profile).await.unwrap();
        let seq = tx.next_seq().await.unwrap();
        match title {
            Some(title) => {
                let hidden = HiddenTitle {
                    title,
                    hidden_ms: at,
                    seq,
                };
                tx.put_hidden(&hidden).await.unwrap();
            }
            None => tx.clear_history(at, seq).await.unwrap(),
        }
        tx.commit().await.unwrap();
    }
}

async fn watched(pool: &PgPool) -> Watched {
    Watched {
        kept: KeptLibrary::new(Arc::new(PgLibrary::new(pool.clone())), 1024 * 1024),
        real: PgLibrary::new(pool.clone()),
        profile: a_profile(pool).await,
    }
}

/// A report is put into the kept history without reading it again. After each kind of report and
/// of removal, what is kept is compared with a read of the database.
#[tokio::test]
async fn a_kept_history_that_reports_moved_is_what_the_database_holds() {
    let db = database::fresh().await;
    let w = watched(&db.pool).await;
    let film = |id| TitleKey::new(TitleKind::Movie, id).unwrap();
    let ask = |op: &str, title: TitleKey, at: u64| PositionAsk {
        profile: w.profile,
        op_id: op.into(),
        title,
        episode: (title.kind() == TitleKind::Tv).then_some(EpisodeRef {
            season: 1,
            episode: 1,
        }),
        position_s: 60,
        duration_s: 600,
        watch_session_id: Some("one".into()),
        intent: None,
        base_version: None,
        at,
        age_known: true,
    };
    w.is_true("nothing").await;
    let (applied, late) = (Outcome::Applied, Outcome::Superseded);
    w.report(&w.kept, &ask("a", film(1), 10_000), applied).await;
    w.is_true("the first report").await;
    w.report(&w.kept, &ask("b", series(), 20_000), applied)
        .await;
    w.is_true("a series").await;
    w.report(&w.kept, &ask("c", film(1), 30_000), applied).await;
    w.is_true("the film again").await;

    // The kept rows were moved and not read again: this row, written with no change number as no
    // server writes one, would have come with a new reading.
    let mut by_hand = w.real.recent(w.profile, 1).await.unwrap().remove(0);
    by_hand.title = film(77);
    let mut tx = w.real.begin(w.profile).await.unwrap();
    tx.put_progress(&by_hand).await.unwrap();
    tx.commit().await.unwrap();
    w.report(&w.kept, &ask("d", film(1), 40_000), applied).await;
    let rows = w.kept.recent(w.profile, 9).await.unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!((rows[0].title, rows[0].changed_ms), (film(1), 40_000));
    w.kept.wrote(w.profile);
    w.is_true("read again").await;

    // Refused.
    let refused = PositionAsk {
        duration_s: 0,
        ..ask("e", film(1), 50_000)
    };
    w.report(&w.kept, &refused, Outcome::Rejected).await;
    w.is_true("a refused report").await;
    // Repeated, with another position under the same op id.
    let repeated = PositionAsk {
        position_s: 599,
        ..ask("d", film(1), 60_000)
    };
    w.report(&w.kept, &repeated, applied).await;
    w.is_true("a repeated report").await;
    // Late: an older time for a point that has moved on, and the first word of another film.
    w.report(&w.kept, &ask("f", film(1), 35_000), late).await;
    w.is_true("a late report").await;
    w.report(&w.kept, &ask("g", film(2), 15_000), applied).await;
    w.is_true("a late report of another film").await;
    // A second device: refused while it is behind, then ahead, then starting over.
    let other = |op: &str, at| PositionAsk {
        watch_session_id: Some("two".into()),
        ..ask(op, film(1), at)
    };
    w.report(&w.kept, &other("h", 39_000), late).await;
    w.is_true("a second device behind").await;
    w.report(&w.kept, &other("i", 70_000), applied).await;
    w.is_true("a second device ahead").await;
    let restart = PositionAsk {
        intent: Some(PositionIntent::Restart),
        position_s: 0,
        ..other("j", 71_000)
    };
    w.report(&w.kept, &restart, applied).await;
    w.is_true("starting over").await;
    // More than a column holds.
    let long = PositionAsk {
        position_s: u32::MAX,
        duration_s: u32::MAX,
        ..ask("k", film(3), 72_000)
    };
    w.report(&w.kept, &long, applied).await;
    w.is_true("a very long film").await;

    // Removed from Continue Watching, a report from before that, and watched again after it.
    let second = PositionAsk {
        episode: Some(EpisodeRef {
            season: 1,
            episode: 2,
        }),
        ..ask("l", series(), 73_000)
    };
    w.report(&w.kept, &second, applied).await;
    w.remove(&w.kept, Some(series()), 80_000).await;
    w.is_true("removed").await;
    w.report(&w.kept, &ask("m", series(), 75_000), late).await;
    w.is_true("a report from before the removal").await;
    w.report(&w.kept, &ask("n", series(), 90_000), applied)
        .await;
    w.is_true("watched again, with its other episode").await;
    // Cleared.
    w.remove(&w.kept, None, 100_000).await;
    w.is_true("cleared").await;
    w.report(&w.kept, &ask("o", film(1), 95_000), late).await;
    w.is_true("a report from before the clearing").await;
    w.report(&w.kept, &ask("p", film(1), 110_000), applied)
        .await;
    w.is_true("a report after the clearing").await;

    // Another server on the same database writes, and this one has not heard of it when its own
    // viewer goes on. It reads again, as it did before anything was moved in place.
    w.report(&w.real, &ask("q", film(5), 120_000), applied)
        .await;
    w.report(&w.kept, &ask("r", film(1), 121_000), applied)
        .await;
    w.is_true("another server's report").await;
    w.remove(&w.real, Some(film(5)), 122_000).await;
    w.report(&w.kept, &ask("s", film(1), 123_000), applied)
        .await;
    w.is_true("another server's removal").await;
}

/// The same, for whatever reports come in whatever order, from this server and from another.
#[tokio::test]
async fn a_kept_history_stays_true_over_many_reports() {
    let db = database::fresh().await;
    let w = watched(&db.pool).await;
    let mut dice = Dice(31_122_026);
    for n in 1..=250_u64 {
        let ask = any_report(&mut dice, w.profile, n);
        let elsewhere = dice.roll(8) == 0;
        let store: &dyn LibraryStore = if elsewhere { &w.real } else { &w.kept };
        store.report(&[ask], n).await.unwrap();
        if dice.roll(12) == 0 {
            let title = (dice.roll(3) > 0).then(series);
            w.remove(&w.kept, title, 1_000_000 + n * 1000).await;
        } else if elsewhere {
            // Heard of only once this server has written again.
            continue;
        }
        if dice.roll(3) > 0 {
            w.is_true(&format!("report {n}")).await;
        }
    }
}

/// A place an old version kept with no episode, newer than the real one, is passed over by the
/// database and by what is kept of it.
#[tokio::test]
async fn an_old_place_that_names_no_episode_is_passed_over() {
    let db = database::fresh().await;
    let w = watched(&db.pool).await;
    let real = PositionAsk {
        profile: w.profile,
        op_id: "real".into(),
        title: series(),
        episode: Some(EpisodeRef {
            season: 3,
            episode: 4,
        }),
        position_s: 300,
        duration_s: 1_000,
        watch_session_id: None,
        intent: None,
        base_version: None,
        at: 10_000,
        age_known: true,
    };
    w.report(&w.real, &real, Outcome::Applied).await;
    let mut old = w.real.recent(w.profile, 1).await.unwrap().remove(0);
    old.episode = None;
    old.changed_ms = 20_000;
    let mut tx = w.real.begin(w.profile).await.unwrap();
    old.seq = tx.next_seq().await.unwrap();
    tx.put_progress(&old).await.unwrap();
    tx.commit().await.unwrap();
    w.kept.wrote(w.profile);

    let stores: [&dyn LibraryStore; 2] = [&w.real, &w.kept];
    for store in stores {
        let kept = store.kept_places_of(w.profile, series()).await.unwrap();
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].episode, real.episode);
        let recent = store.recent(w.profile, 9).await.unwrap();
        assert_eq!(recent.len(), 1);
        assert_eq!(recent[0].episode, real.episode);
        let places = store.places_of(w.profile, series()).await.unwrap();
        assert_eq!(places, recent);
    }

    // Every place of the title and of no other, the newest first, and none once it is hidden. What
    // is kept is not asked: nobody told it of these.
    let next = PositionAsk {
        op_id: "next".into(),
        episode: Some(EpisodeRef {
            season: 3,
            episode: 5,
        }),
        at: 30_000,
        ..real.clone()
    };
    let film = PositionAsk {
        op_id: "film".into(),
        title: TitleKey::new(TitleKind::Movie, 7).unwrap(),
        episode: None,
        at: 40_000,
        ..real.clone()
    };
    w.report(&w.real, &next, Outcome::Applied).await;
    w.report(&w.real, &film, Outcome::Applied).await;
    let places = w.kept.places_of(w.profile, series()).await.unwrap();
    let episodes: Vec<_> = places.into_iter().map(|place| place.episode).collect();
    assert_eq!(episodes, [next.episode, real.episode]);
    w.remove(&w.real, Some(series()), 50_000).await;
    let places = w.kept.places_of(w.profile, series()).await.unwrap();
    assert_eq!(places, []);
}
