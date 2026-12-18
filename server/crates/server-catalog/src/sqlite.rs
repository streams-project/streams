//! Shared read-only SQLite opener applying `query_only = ON` and configurable `mmap_size`.

use std::path::Path;

use rusqlite::{Connection, OpenFlags};

/// Default memory-mapped I/O window for read-only catalog SQLite files (256 MiB).
pub const DEFAULT_SQLITE_MMAP_BYTES: u64 = 268_435_456;

/// Maximum configurable `PRAGMA mmap_size` value (2 GiB) to guard against malformed inputs.
const MAX_SQLITE_MMAP_BYTES: u64 = 2 * 1024 * 1024 * 1024;

/// Resolve configured `STREAMS_SQLITE_MMAP_BYTES` (defaults to `268_435_456`; `0` disables mmap).
#[must_use]
pub fn configured_mmap_bytes() -> u64 {
    std::env::var("STREAMS_SQLITE_MMAP_BYTES")
        .ok()
        .and_then(|raw| raw.trim().parse::<u64>().ok())
        .map_or(DEFAULT_SQLITE_MMAP_BYTES, |v| v.min(MAX_SQLITE_MMAP_BYTES))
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
