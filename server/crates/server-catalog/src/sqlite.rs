//! Shared read-only SQLite opener applying `query_only = ON` and configurable `mmap_size`.

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

use rusqlite::{Connection, OpenFlags};

/// Default memory-mapped I/O window for read-only catalog SQLite files (256 MiB).
pub const DEFAULT_SQLITE_MMAP_BYTES: u64 = 268_435_456;

/// Maximum configurable `PRAGMA mmap_size` value (2 GiB) to guard against malformed inputs.
const MAX_SQLITE_MMAP_BYTES: u64 = 2 * 1024 * 1024 * 1024;

static CONFIGURED_MMAP_BYTES: AtomicU64 = AtomicU64::new(DEFAULT_SQLITE_MMAP_BYTES);

/// Configure the process-wide SQLite `PRAGMA mmap_size` window from the binary entrypoint (`0` disables mmap).
pub fn set_configured_mmap_bytes(bytes: u64) {
    CONFIGURED_MMAP_BYTES.store(bytes.min(MAX_SQLITE_MMAP_BYTES), Ordering::Relaxed);
}

/// Resolve the configured SQLite `PRAGMA mmap_size` window (defaults to `268_435_456`; `0` disables mmap).
#[must_use]
pub fn configured_mmap_bytes() -> u64 {
    CONFIGURED_MMAP_BYTES.load(Ordering::Relaxed)
}

/// Apply `PRAGMA query_only = ON` and `PRAGMA mmap_size = <bytes>` on an already-opened connection.
pub fn configure_read_only(conn: &Connection, mmap_bytes: u64) -> rusqlite::Result<()> {
    conn.pragma_update(None, "query_only", true)?;
    conn.pragma_update(None, "mmap_size", mmap_bytes.min(MAX_SQLITE_MMAP_BYTES))?;
    Ok(())
}

/// Open a read-only SQLite connection with `SQLITE_OPEN_READ_ONLY`, `query_only = ON`, and
/// configured `mmap_size`.
pub fn open_read_only(path: &Path) -> rusqlite::Result<Connection> {
    open_read_only_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
}

/// Open a read-only SQLite connection with custom `OpenFlags` (e.g. `SQLITE_OPEN_NO_MUTEX`),
/// applying `query_only = ON` and configured `mmap_size`.
pub fn open_read_only_with_flags(path: &Path, flags: OpenFlags) -> rusqlite::Result<Connection> {
    let conn = Connection::open_with_flags(path, flags)?;
    configure_read_only(&conn, configured_mmap_bytes())?;
    Ok(conn)
}

/// Connections to one file that stay open between readers. Opening one reads the whole schema
/// again, which takes ten times as long as finding one title in it.
#[derive(Default)]
pub(crate) struct Readers(Mutex<Vec<Connection>>);

/// Readers rarely meet, because what they read is kept.
const IDLE: usize = 4;

impl Readers {
    fn idle(&self) -> std::sync::MutexGuard<'_, Vec<Connection>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Read the file at `path`, which is the same file every time. A connection that read nothing
    /// is closed, so a fault in one is gone with it.
    pub fn read<T>(&self, path: &Path, read: impl FnOnce(&Connection) -> Option<T>) -> Option<T> {
        // One reader holds a connection at a time, so SQLite need not lock it as well.
        let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let waiting = self.idle().pop();
        let conn = match waiting {
            Some(conn) => conn,
            None => open_read_only_with_flags(path, flags).ok()?,
        };
        let found = read(&conn)?;
        let mut idle = self.idle();
        if idle.len() < IDLE {
            idle.push(conn);
        }
        Some(found)
    }
}
