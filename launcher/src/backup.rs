//! Database backup and restore for an install home.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use server_catalog::manifest::DatasetManifest;
use sha2::{Digest, Sha256};

use crate::address::{self, Deployment};
use crate::brand::Brand;
use crate::migrations;
use crate::postgres::{self, Postgres};
use crate::running::{self, Standing};

/// Deployment metadata saved alongside a SQL dump.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupMetadata {
    pub format_version: u32,
    pub created_at_utc: String,
    pub backup_file: String,
    pub backup_bytes: u64,
    pub backup_sha256: String,
    pub pg_version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brand_command: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brand_domain: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deployment: Option<Deployment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dataset_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub migrations_applied: Option<usize>,
}

/// Inputs for [`run_backup`] and [`run_restore`].
pub struct BackupContext<'a> {
    pub root: &'a Path,
    pub home: &'a Path,
    pub brand: Option<&'a Brand>,
    pub command: &'a str,
}

fn unix_secs_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// Formats UTC seconds as `YYYY-MM-DD-HHMMSS`.
#[must_use]
pub fn utc_timestamp_from_unix_secs(secs: u64) -> String {
    let date = address::utc_date_from_unix_secs(secs);
    let day_secs = secs % 86_400;
    let hh = day_secs / 3600;
    let mm = (day_secs % 3600) / 60;
    let ss = day_secs % 60;
    format!("{date}-{hh:02}{mm:02}{ss:02}")
}

/// Formats UTC seconds as `YYYY-MM-DDTHH:MM:SSZ`.
#[must_use]
pub fn utc_iso_from_unix_secs(secs: u64) -> String {
    let date = address::utc_date_from_unix_secs(secs);
    let day_secs = secs % 86_400;
    let hh = day_secs / 3600;
    let mm = (day_secs % 3600) / 60;
    let ss = day_secs % 60;
    format!("{date}T{hh:02}:{mm:02}:{ss:02}Z")
}

/// Parse CLI arguments for `backup [output-file]`.
///
/// # Errors
/// Fails if an unknown option, empty path, or more than one output path is supplied.
pub fn parse_backup_args(words: &[String]) -> Result<Option<PathBuf>> {
    match words {
        [] => Ok(None),
        [arg] if arg.starts_with('-') => {
            bail!("unknown backup option {arg}; usage: backup [output-file]")
        }
        [arg] if arg.trim().is_empty() => bail!("backup output path cannot be empty"),
        [arg] => Ok(Some(PathBuf::from(arg))),
        _ => bail!("backup accepts at most one output file path"),
    }
}

/// Parse CLI arguments for `restore <backup-file>`.
///
/// # Errors
/// Fails if missing the path, given an option flag, empty path, or extra positional arguments.
pub fn parse_restore_args(words: &[String]) -> Result<PathBuf> {
    match words {
        [] => bail!("restore requires a backup file path; usage: restore <backup-file>"),
        [arg] if arg.starts_with('-') => {
            bail!("unknown restore option {arg}; usage: restore <backup-file>")
        }
        [arg] if arg.trim().is_empty() => bail!("restore backup file path cannot be empty"),
        [arg] => Ok(PathBuf::from(arg)),
        _ => bail!("restore accepts exactly one backup file path"),
    }
}

/// Resolve the backup SQL destination path.
///
/// Uses `<home>/backups/backup-<timestamp>.sql` when `explicit` is `None`. When `explicit` is an
/// existing directory, places `backup-<timestamp>.sql` inside it.
///
/// # Errors
/// Fails if `explicit` is an empty path.
pub fn resolve_backup_path(
    home: &Path,
    explicit: Option<&Path>,
    timestamp: &str,
) -> Result<PathBuf> {
    let default_name = format!("backup-{timestamp}.sql");
    match explicit {
        None => Ok(home.join("backups").join(default_name)),
        Some(path) if path.as_os_str().is_empty() => bail!("backup output path cannot be empty"),
        Some(path) if path.is_dir() => Ok(path.join(default_name)),
        Some(path) => Ok(path.to_path_buf()),
    }
}

/// Path of the deployment metadata sidecar beside a backup SQL file.
#[must_use]
pub fn metadata_path(backup_file: &Path) -> PathBuf {
    let mut name = OsString::from(backup_file.as_os_str());
    name.push(".meta.json");
    PathBuf::from(name)
}

fn sha256_hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for byte in digest {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

/// Locate the Postgres binary directory from `DATABASE_BIN` or `<home>/postgres` without fetching.
///
/// # Errors
/// Fails with an actionable message if no Postgres binaries exist or any required binary is missing.
pub fn locate_postgres_bin_with(
    home: &Path,
    database_bin: Option<&OsStr>,
    required: &[&str],
    command: &str,
) -> Result<PathBuf> {
    let bin = match database_bin.filter(|val| !val.is_empty()) {
        Some(raw) => {
            let path = PathBuf::from(raw);
            if !path.is_dir() {
                bail!(
                    "DATABASE_BIN ({}) is not a directory; point it to a Postgres bin folder or \
                     unset it",
                    path.display()
                );
            }
            path
        }
        None => match postgres::cache_bin(&home.join("postgres")) {
            Some(path) => path,
            None => bail!(
                "Postgres binaries were not found under {}; run `{command} up` first or set \
                 DATABASE_BIN",
                home.join("postgres").display()
            ),
        },
    };
    for tool in required {
        if !bin.join(tool).is_file() {
            bail!(
                "required Postgres binary `{tool}` was not found in {}; run `{command} up` or \
                 check DATABASE_BIN",
                bin.display()
            );
        }
    }
    Ok(bin)
}

fn locate_postgres_bin(home: &Path, required: &[&str], command: &str) -> Result<PathBuf> {
    let env_bin = std::env::var_os("DATABASE_BIN");
    locate_postgres_bin_with(home, env_bin.as_deref(), required, command)
}

fn verify_existing_stack_home(home: &Path, command: &str) -> Result<()> {
    if home.as_os_str().is_empty() {
        bail!("STACK_HOME is empty");
    }
    if !home.exists() {
        bail!(
            "stack home {} does not exist yet; run `{command} up` first or check STACK_HOME",
            home.display()
        );
    }
    if !home.is_dir() {
        bail!("stack home {} is not a directory", home.display());
    }
    Ok(())
}

fn ensure_stopped(home: &Path, data: &Path, action: &str) -> Result<()> {
    if home.exists()
        && let (Standing::Held(pid), _) = running::who_holds(home)?
    {
        bail!(
            "stop the service first (process {pid} holds {}), {action} cannot run while the \
             stack is running",
            home.display()
        );
    }
    if data.exists()
        && let Some(pg_pid) = postgres::running_pid(data)
    {
        bail!(
            "stop the service first (database process {pg_pid} is running in {}), {action} \
             cannot run while the database is running",
            data.display()
        );
    }
    Ok(())
}

/// Validate that a backup file exists, is a regular non-empty file, and matches its sidecar hash
/// if `<file>.meta.json` is present.
///
/// # Errors
/// Fails when missing, not a regular file, empty/whitespace-only, or failing metadata checksum.
pub fn validate_restore_file(path: &Path) -> Result<(u64, Option<BackupMetadata>)> {
    if !path.exists() {
        bail!("backup file {} does not exist", path.display());
    }
    let meta = std::fs::metadata(path)
        .with_context(|| format!("could not inspect backup file {}", path.display()))?;
    if !meta.is_file() {
        bail!("backup path {} is not a regular file", path.display());
    }
    if meta.len() == 0 {
        bail!("backup file {} is empty", path.display());
    }
    let bytes = std::fs::read(path)
        .with_context(|| format!("could not read backup file {}", path.display()))?;
    if bytes.iter().all(u8::is_ascii_whitespace) {
        bail!("backup file {} is empty", path.display());
    }
    let sidecar_path = metadata_path(path);
    let sidecar = if sidecar_path.is_file() {
        let raw = std::fs::read_to_string(&sidecar_path).with_context(|| {
            format!("could not read backup metadata {}", sidecar_path.display())
        })?;
        let parsed: BackupMetadata = serde_json::from_str(&raw).with_context(|| {
            format!("invalid backup metadata JSON in {}", sidecar_path.display())
        })?;
        let actual_sha = sha256_hex(&bytes);
        if !parsed.backup_sha256.is_empty() && parsed.backup_sha256 != actual_sha {
            bail!(
                "backup file {} failed checksum verification against {}",
                path.display(),
                sidecar_path.display()
            );
        }
        Some(parsed)
    } else {
        None
    };
    Ok((meta.len(), sidecar))
}

#[cfg(unix)]
fn restrict_permissions(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    Ok(())
}

#[cfg(not(unix))]
fn restrict_permissions(_path: &Path) -> Result<()> {
    Ok(())
}

fn collect_metadata(
    ctx: &BackupContext<'_>,
    data: &Path,
    file: &Path,
    bytes: &[u8],
    created_at_utc: String,
    migrations_applied: Option<usize>,
) -> BackupMetadata {
    let pg_version = std::fs::read_to_string(data.join("PG_VERSION"))
        .map(|s| s.trim().to_owned())
        .unwrap_or_default();
    let dataset_version = DatasetManifest::read(&ctx.home.join("data/manifest.json"))
        .ok()
        .map(|(manifest, _)| manifest.dataset_version);
    let deployment = address::read_deployment(ctx.root).ok();
    let backup_file = file
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| file.display().to_string());
    BackupMetadata {
        format_version: 1,
        created_at_utc,
        backup_file,
        backup_bytes: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
        backup_sha256: sha256_hex(bytes),
        pg_version,
        brand_command: ctx.brand.map(|b| b.command.clone()),
        brand_domain: ctx
            .brand
            .map(|b| b.domain.clone())
            .filter(|d| !d.is_empty()),
        deployment,
        dataset_version,
        migrations_applied,
    }
}

/// Run the `backup [output-file]` command.
///
/// # Errors
/// Fails if `STACK_HOME` or database is uninitialized, the stack is running, Postgres binaries are
/// missing, `pg_dump` fails, or writing backup/metadata fails.
pub fn run_backup(ctx: &BackupContext<'_>, words: &[String]) -> Result<()> {
    let explicit = parse_backup_args(words)?;
    verify_existing_stack_home(ctx.home, ctx.command)?;
    let data = ctx.home.join("database/data");
    if !postgres::made(&data) {
        bail!(
            "no database has been initialized in {}; run `{} up` first",
            data.display(),
            ctx.command
        );
    }
    ensure_stopped(ctx.home, &data, "a backup")?;
    let bin = locate_postgres_bin(ctx.home, &["pg_ctl", "pg_dump"], ctx.command)?;
    let now_secs = unix_secs_now();
    let file = resolve_backup_path(
        ctx.home,
        explicit.as_deref(),
        &utc_timestamp_from_unix_secs(now_secs),
    )?;
    if let Some(parent) = file.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?;
    }

    let existed_before = file.exists();
    let port = postgres::free_port()?;
    let database = Postgres::start(&bin, &data, port)?;
    let output = Command::new(bin.join("pg_dump"))
        .arg(&database.url)
        .args([
            "--clean",
            "--if-exists",
            "--no-owner",
            "--no-privileges",
            "--file",
        ])
        .arg(&file)
        .stdin(Stdio::null())
        .output()
        .with_context(|| format!("{} did not run", bin.join("pg_dump").display()))?;
    if !output.status.success() {
        drop(database);
        if !existed_before {
            let _ = std::fs::remove_file(&file);
        }
        bail!(
            "the backup failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    let migrations_applied = if bin.join("psql").is_file() {
        migrations::applied(&bin.join("psql"), &database.url)
            .ok()
            .map(|rows| rows.len())
    } else {
        None
    };
    drop(database);

    let bytes = std::fs::read(&file)
        .with_context(|| format!("the backup file {} could not be read", file.display()))?;
    if bytes.is_empty() {
        if !existed_before {
            let _ = std::fs::remove_file(&file);
        }
        bail!(
            "pg_dump exited cleanly but wrote an empty file at {}",
            file.display()
        );
    }
    restrict_permissions(&file)?;

    let meta = collect_metadata(
        ctx,
        &data,
        &file,
        &bytes,
        utc_iso_from_unix_secs(now_secs),
        migrations_applied,
    );
    let meta_file = metadata_path(&file);
    let mut meta_text = serde_json::to_string_pretty(&meta)?;
    meta_text.push('\n');
    postgres::write_private(&meta_file, &meta_text)?;

    println!("Saved backup {} ({} bytes)", file.display(), bytes.len());
    println!("Saved metadata {}", meta_file.display());
    Ok(())
}

/// Run the `restore <backup-file>` command.
///
/// # Errors
/// Fails if the backup path is missing/empty/corrupt, the stack or database is currently running,
/// Postgres binaries are missing, or `psql` fails.
pub fn run_restore(ctx: &BackupContext<'_>, words: &[String]) -> Result<()> {
    let backup_file = parse_restore_args(words)?;
    if ctx.home.as_os_str().is_empty() {
        bail!("STACK_HOME is empty");
    }
    if ctx.home.exists() && !ctx.home.is_dir() {
        bail!("stack home {} is not a directory", ctx.home.display());
    }
    let (bytes, sidecar) = validate_restore_file(&backup_file)?;
    let data = ctx.home.join("database/data");
    ensure_stopped(ctx.home, &data, "a restore")?;

    let required: &[&str] = if postgres::made(&data) {
        &["pg_ctl", "psql"]
    } else {
        &["initdb", "pg_ctl", "psql"]
    };
    let bin = locate_postgres_bin(ctx.home, required, ctx.command)?;
    let port = postgres::free_port()?;
    let database = Postgres::start(&bin, &data, port)?;
    let output = Command::new(bin.join("psql"))
        .arg(&database.url)
        .args(["--set", "ON_ERROR_STOP=1", "--file"])
        .arg(&backup_file)
        .stdin(Stdio::null())
        .output()
        .with_context(|| format!("{} did not run", bin.join("psql").display()))?;
    if !output.status.success() {
        drop(database);
        bail!(
            "the restore failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    let migrations_applied = migrations::applied(&bin.join("psql"), &database.url)
        .ok()
        .map(|rows| rows.len());
    drop(database);

    println!("Restored {} ({bytes} bytes)", backup_file.display());
    if let Some(meta) = sidecar {
        println!(
            "Backup metadata: created {}, pg_version {}, sha256 {}",
            meta.created_at_utc, meta.pg_version, meta.backup_sha256
        );
    }
    if let Some(count) = migrations_applied {
        println!("Database migrations present after restore: {count}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("launcher-backup-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch dir");
        dir
    }

    #[test]
    fn utc_timestamps_format_deterministically() {
        assert_eq!(utc_timestamp_from_unix_secs(0), "1970-01-01-000000");
        assert_eq!(utc_iso_from_unix_secs(0), "1970-01-01T00:00:00Z");
        assert_eq!(
            utc_timestamp_from_unix_secs(1_794_826_800 + 3723),
            "2026-11-16-120203"
        );
        assert_eq!(
            utc_iso_from_unix_secs(1_794_826_800 + 3723),
            "2026-11-16T12:02:03Z"
        );
    }

    #[test]
    fn backup_path_resolution_supports_default_explicit_file_and_directory() {
        let dir = scratch("paths");
        let home = dir.join("home");
        let default_path = resolve_backup_path(&home, None, "2026-11-16-120000").unwrap();
        assert_eq!(
            default_path,
            home.join("backups/backup-2026-11-16-120000.sql")
        );

        let custom = dir.join("custom/out.sql");
        assert_eq!(
            resolve_backup_path(&home, Some(&custom), "2026-11-16-120000").unwrap(),
            custom
        );

        let existing_dir = dir.join("existing-dir");
        std::fs::create_dir_all(&existing_dir).unwrap();
        assert_eq!(
            resolve_backup_path(&home, Some(&existing_dir), "2026-11-16-120000").unwrap(),
            existing_dir.join("backup-2026-11-16-120000.sql")
        );

        assert!(resolve_backup_path(&home, Some(Path::new("")), "2026-11-16-120000").is_err());
        assert_eq!(
            metadata_path(Path::new("/tmp/backup.sql")),
            PathBuf::from("/tmp/backup.sql.meta.json")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cli_parsing_validates_backup_and_restore_arguments() {
        let s = |v: &str| v.to_owned();
        assert_eq!(parse_backup_args(&[]).unwrap(), None);
        assert_eq!(
            parse_backup_args(&[s("/tmp/my.sql")]).unwrap(),
            Some(PathBuf::from("/tmp/my.sql"))
        );
        assert!(parse_backup_args(&[s("--bad")]).is_err());
        assert!(parse_backup_args(&[s("  ")]).is_err());
        assert!(parse_backup_args(&[s("a.sql"), s("b.sql")]).is_err());

        assert!(parse_restore_args(&[]).is_err());
        assert_eq!(
            parse_restore_args(&[s("/tmp/in.sql")]).unwrap(),
            PathBuf::from("/tmp/in.sql")
        );
        assert!(parse_restore_args(&[s("--help")]).is_err());
        assert!(parse_restore_args(&[s("  ")]).is_err());
        assert!(parse_restore_args(&[s("a.sql"), s("b.sql")]).is_err());
    }

    #[test]
    fn restore_validation_refuses_missing_empty_directory_and_checksum_mismatch() {
        let dir = scratch("validate");
        let missing = dir.join("missing.sql");
        assert!(
            validate_restore_file(&missing)
                .unwrap_err()
                .to_string()
                .contains("does not exist")
        );

        let subdir = dir.join("subdir");
        std::fs::create_dir_all(&subdir).unwrap();
        assert!(
            validate_restore_file(&subdir)
                .unwrap_err()
                .to_string()
                .contains("not a regular file")
        );

        let empty = dir.join("empty.sql");
        std::fs::write(&empty, b"").unwrap();
        assert!(
            validate_restore_file(&empty)
                .unwrap_err()
                .to_string()
                .contains("empty")
        );

        let whitespace = dir.join("ws.sql");
        std::fs::write(&whitespace, "   \n\t  ").unwrap();
        assert!(
            validate_restore_file(&whitespace)
                .unwrap_err()
                .to_string()
                .contains("empty")
        );

        let valid = dir.join("good.sql");
        let sql = b"SELECT 1;\n";
        std::fs::write(&valid, sql).unwrap();
        let (len, meta) = validate_restore_file(&valid).unwrap();
        assert_eq!(len, sql.len() as u64);
        assert!(meta.is_none());

        let meta_val = BackupMetadata {
            format_version: 1,
            created_at_utc: String::from("2026-11-16T12:00:00Z"),
            backup_file: String::from("good.sql"),
            backup_bytes: sql.len() as u64,
            backup_sha256: sha256_hex(sql),
            pg_version: String::from("18"),
            brand_command: Some(String::from("sample")),
            brand_domain: None,
            deployment: None,
            dataset_version: None,
            migrations_applied: Some(8),
        };
        std::fs::write(
            metadata_path(&valid),
            serde_json::to_string_pretty(&meta_val).unwrap(),
        )
        .unwrap();
        let (_, parsed) = validate_restore_file(&valid).unwrap();
        assert_eq!(parsed.unwrap().migrations_applied, Some(8));

        std::fs::write(&valid, b"SELECT 2;\n").unwrap();
        assert!(
            validate_restore_file(&valid)
                .unwrap_err()
                .to_string()
                .contains("checksum")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn locate_postgres_bin_checks_required_tools_and_missing_dirs() {
        let dir = scratch("pgbin");
        let home = dir.join("home");
        std::fs::create_dir_all(&home).unwrap();

        assert!(
            locate_postgres_bin_with(&home, None, &["pg_ctl", "pg_dump"], "sample")
                .unwrap_err()
                .to_string()
                .contains("not found")
        );

        let missing_dir = dir.join("nope");
        assert!(
            locate_postgres_bin_with(&home, Some(missing_dir.as_os_str()), &["pg_ctl"], "sample")
                .unwrap_err()
                .to_string()
                .contains("DATABASE_BIN")
        );

        let bin = dir.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join("pg_ctl"), "").unwrap();
        assert!(
            locate_postgres_bin_with(
                &home,
                Some(bin.as_os_str()),
                &["pg_ctl", "pg_dump"],
                "sample"
            )
            .unwrap_err()
            .to_string()
            .contains("pg_dump")
        );

        std::fs::write(bin.join("pg_dump"), "").unwrap();
        assert_eq!(
            locate_postgres_bin_with(
                &home,
                Some(bin.as_os_str()),
                &["pg_ctl", "pg_dump"],
                "sample"
            )
            .unwrap(),
            bin
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
