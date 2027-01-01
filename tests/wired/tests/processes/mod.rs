//! The real binaries as processes of a test, and a real database under them.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU16, Ordering};
use std::time::{Duration, Instant};

/// A process that ends with the test.
pub struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A port that stays free until its process starts, some seconds later. One the system picks may be
/// given to any connection made in between, so these come from below the range it picks from, each
/// only once, and every test program begins at another place.
pub fn free_port() -> u16 {
    static TAKEN: AtomicU16 = AtomicU16::new(0);
    let begin = 20_000 + (std::process::id() % 600) as u16 * 20;
    std::iter::repeat_with(|| begin + TAKEN.fetch_add(1, Ordering::Relaxed))
        .take(2_000)
        .find(|port| std::net::TcpListener::bind(("127.0.0.1", *port)).is_ok())
        .expect("a free port")
}

pub fn built(name: &str) -> PathBuf {
    static BUILT: OnceLock<()> = OnceLock::new();
    let test = std::env::current_exe().expect("this test");
    let binary = test
        .parent()
        .and_then(Path::parent)
        .expect("the profile folder")
        .join(name);
    if std::env::var_os("WIRED_BINARIES_READY").is_some() && binary.is_file() {
        return binary;
    }
    BUILT.get_or_init(|| {
        let status = Command::new(env!("CARGO"))
            .args([
                "build",
                "--quiet",
                "--locked",
                "-p",
                "server",
                "-p",
                "finder-open-films",
            ])
            .status()
            .expect("cargo runs");
        assert!(status.success(), "the binaries build");
    });
    binary
}

pub fn start(binary: &Path, pairs: &[(&str, String)]) -> Running {
    let mut command = Command::new(binary);
    command
        .env_clear()
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    for (name, value) in pairs {
        command.env(name, value);
    }
    Running(command.spawn().expect("the process starts"))
}

pub async fn wait_for(url: &str) {
    let began = Instant::now();
    while reqwest::get(url).await.is_err() {
        assert!(
            began.elapsed() < Duration::from_secs(30),
            "{url} did not answer"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// A real database, migrated from nothing by the server's own command.
pub async fn migrated(dir: &Path, server: &Path) -> launcher::postgres::Postgres {
    let cache = Path::new(env!("CARGO_TARGET_TMPDIR")).join("database");
    let bin = launcher::postgres::install(&cache)
        .await
        .expect("the database installs");
    let database = launcher::postgres::Postgres::start(&bin, &dir.join("db/data"), free_port())
        .expect("the database starts");
    let migrated = Command::new(server)
        .arg("migrate")
        .env_clear()
        .env("DATABASE_URL", &database.url)
        .output()
        .expect("the server runs");
    assert!(
        migrated.status.success(),
        "{}",
        String::from_utf8_lossy(&migrated.stderr)
    );
    database
}
