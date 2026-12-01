//! One pinned Postgres for the tests of a file, and a fresh database for each test, so no test
//! reads what another wrote. The cluster is made in the temporary folder, migrated from nothing,
//! and stopped when the last test holding it ends. Nothing a person keeps is ever opened.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Weak};

use launcher::postgres::{Postgres, install};
use sqlx::postgres::PgPoolOptions;
use sqlx::{Connection, PgConnection, PgPool};
use tokio::sync::Mutex;

/// Removes the cluster's folder, after the field above it has stopped the database.
struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

// Fields drop in the order written here: the database stops, then its folder goes.
struct Cluster {
    running: Postgres,
    _folder: Folder,
}

static CLUSTER: Mutex<Weak<Cluster>> = Mutex::const_new(Weak::new());
static MADE: AtomicU32 = AtomicU32::new(0);

/// A migrated database of one test's own.
pub struct Database {
    pub pool: PgPool,
    // Read by the tests that need a second server; the other files compile this module too.
    #[allow(dead_code)]
    url: String,
    _cluster: Arc<Cluster>,
}

impl Database {
    /// Another pool on the same database, as a second server would hold.
    #[allow(dead_code)]
    pub async fn another_pool(&self) -> PgPool {
        pool(&self.url).await
    }
}

// Several tests share one cluster, and a default pool each would pass its connection limit.
async fn pool(url: &str) -> PgPool {
    PgPoolOptions::new()
        .max_connections(4)
        .connect(url)
        .await
        .expect("the database answers")
}

async fn cluster() -> Arc<Cluster> {
    let mut held = CLUSTER.lock().await;
    if let Some(running) = held.upgrade() {
        return running;
    }
    let turn = MADE.fetch_add(1, Ordering::Relaxed);
    let folder = std::env::temp_dir().join(format!("wired_db_{}_{turn}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let cache = Path::new(env!("CARGO_TARGET_TMPDIR")).join("database");
    let bin = install(&cache).await.expect("the database installs");
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .expect("a free port")
        .local_addr()
        .expect("address")
        .port();
    let running = Postgres::start(&bin, &folder.join("data"), port).expect("it starts");
    let made = Arc::new(Cluster {
        running,
        _folder: Folder(folder),
    });
    *held = Arc::downgrade(&made);
    made
}

/// A new empty database with every migration applied.
pub async fn fresh() -> Database {
    let cluster = cluster().await;
    let name = format!("t{}", MADE.fetch_add(1, Ordering::Relaxed));
    let mut admin = PgConnection::connect(&cluster.running.url)
        .await
        .expect("the database answers");
    sqlx::query(&format!("create database {name}"))
        .execute(&mut admin)
        .await
        .expect("a new database");
    let (server, _) = cluster
        .running
        .url
        .rsplit_once('/')
        .expect("a database name in the address");
    let url = format!("{server}/{name}");
    let pool = pool(&url).await;
    sqlx::migrate!("../../server/migrations")
        .run(&pool)
        .await
        .expect("the migrations apply from nothing");
    Database {
        pool,
        url,
        _cluster: cluster,
    }
}
