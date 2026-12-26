//! Shared read-only SQLite opener applying `query_only = ON` and configurable `mmap_size`.

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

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
