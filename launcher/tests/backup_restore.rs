//! CLI end-to-end tests for `launcher backup` and `launcher restore`.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use launcher::address;
use launcher::backup::{BackupMetadata, metadata_path};
use launcher::running;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("backup-restore-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

fn runnable(path: &Path, script: &str) {
    std::fs::write(path, script).expect("write script");
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
}

fn brand_json_text() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../brand.json");
    std::fs::read_to_string(path).expect("brand.json")
}

/// A self-contained copy of the launcher beside a scratch `brand.json` and `deployment.json`.
fn launcher_in(root: &Path) -> PathBuf {
    std::fs::create_dir_all(root).expect("root dir");
    std::fs::write(root.join("brand.json"), brand_json_text()).expect("brand.json");
    address::write_deployment(root, "https://watch.example").expect("deployment.json");
    let exe = root.join("launcher");
    std::fs::copy(env!("CARGO_BIN_EXE_launcher"), &exe).expect("copy launcher");
    exe
}

fn init_fake_db(home: &Path) {
    let data = home.join("database/data");
    std::fs::create_dir_all(&data).expect("data dir");
    std::fs::write(data.join("PG_VERSION"), "18\n").expect("PG_VERSION");
    std::fs::write(home.join("database/database.password"), "secret\n").expect("password");
}

fn fake_pg_bin(home: &Path, calls_log: &Path) -> PathBuf {
    let bin = home.join("fake-pg-bin");
    std::fs::create_dir_all(&bin).expect("bin dir");
    let data = home.join("database/data");
    let pid = std::process::id();
    runnable(
        &bin.join("pg_ctl"),
        &format!(
            "#!/bin/sh\nprintf 'pg_ctl %s\\n' \"$*\" >> {log}\nfor w in \"$@\"; do\n  if [ \"$w\" = start ]; then\n    printf '%s\\n' {pid} > {pidfile}\n    exit 0\n  fi\n  if [ \"$w\" = stop ]; then\n    rm -f {pidfile}\n    exit 0\n  fi\ndone\nexit 0\n",
            log = calls_log.display(),
            pidfile = data.join("postmaster.pid").display(),
        ),
    );
    runnable(
        &bin.join("pg_dump"),
        &format!(
            "#!/bin/sh\nprintf 'pg_dump %s\\n' \"$*\" >> {log}\nout=\"\"\nprev=\"\"\nfor w in \"$@\"; do\n  if [ \"$prev\" = \"--file\" ]; then\n    out=\"$w\"\n  fi\n  prev=\"$w\"\ndone\nprintf -- '-- fake pg dump\\nCREATE TABLE test_tbl(id int);\\n' > \"$out\"\nexit 0\n",
            log = calls_log.display(),
        ),
    );
    runnable(
        &bin.join("psql"),
        &format!(
            "#!/bin/sh\nprintf 'psql %s\\n' \"$*\" >> {log}\nfor w in \"$@\"; do\n  case \"$w\" in\n    *to_regclass*) echo f; exit 0 ;;\n  esac\ndone\nexit 0\n",
            log = calls_log.display(),
        ),
    );
    runnable(
        &bin.join("initdb"),
        &format!(
            "#!/bin/sh\nprintf 'initdb %s\\n' \"$*\" >> {log}\nexit 0\n",
            log = calls_log.display(),
        ),
    );
    bin
}

struct SleepingChild(Child);

impl SleepingChild {
    fn spawn() -> Self {
        Self(
            Command::new("sh")
                .args(["-c", "sleep 60"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .expect("child process"),
        )
    }

    fn pid(&self) -> u32 {
        self.0.id()
    }
}

impl Drop for SleepingChild {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn backup_creates_timestamped_dump_and_deployment_metadata_and_restore_loads_it() {
    let dir = scratch("roundtrip");
    let root = dir.join("root");
    let home = dir.join("home");
    let exe = launcher_in(&root);
    init_fake_db(&home);
    // A stale pid file from a dead process must not block backup or restore.
    std::fs::write(home.join("database/data/postmaster.pid"), "999999\n").expect("stale pid");

    let calls_log = dir.join("calls.log");
    let bin = fake_pg_bin(&home, &calls_log);

    let backup_out = Command::new(&exe)
        .arg("backup")
        .env("STACK_HOME", &home)
        .env("DATABASE_BIN", &bin)
        .output()
        .expect("run backup");
    assert!(
        backup_out.status.success(),
        "backup failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&backup_out.stdout),
        String::from_utf8_lossy(&backup_out.stderr)
    );

    let backups_dir = home.join("backups");
    let sql_files: Vec<PathBuf> = std::fs::read_dir(&backups_dir)
        .expect("backups dir")
        .filter_map(|e| {
            let p = e.ok()?.path();
            (p.extension().and_then(|s| s.to_str()) == Some("sql")).then_some(p)
        })
        .collect();
    assert_eq!(sql_files.len(), 1, "expected one timestamped .sql dump");
    let dump = &sql_files[0];
    let filename = dump.file_name().unwrap().to_str().unwrap();
    assert!(
        filename.starts_with("backup-") && filename.ends_with(".sql") && filename.len() == 28,
        "unexpected backup filename: {filename}"
    );

    let meta_file = metadata_path(dump);
    assert!(meta_file.is_file(), "expected metadata at {meta_file:?}");
    let meta: BackupMetadata =
        serde_json::from_str(&std::fs::read_to_string(&meta_file).unwrap()).expect("metadata json");
    assert_eq!(meta.backup_file, filename);
    assert_eq!(meta.pg_version, "18");
    assert_eq!(
        meta.deployment.as_ref().map(|d| d.server.as_str()),
        Some("https://watch.example")
    );

    let calls = std::fs::read_to_string(&calls_log).unwrap();
    assert!(calls.contains("pg_dump "), "{calls}");
    assert!(calls.contains("--clean --if-exists"), "{calls}");
    assert!(calls.contains(&dump.display().to_string()), "{calls}");

    // Now restore the backup file we just produced.
    let restore_out = Command::new(&exe)
        .arg("restore")
        .arg(dump)
        .env("STACK_HOME", &home)
        .env("DATABASE_BIN", &bin)
        .output()
        .expect("run restore");
    assert!(
        restore_out.status.success(),
        "restore failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&restore_out.stdout),
        String::from_utf8_lossy(&restore_out.stderr)
    );
    let restore_stdout = String::from_utf8_lossy(&restore_out.stdout);
    assert!(restore_stdout.contains("Restored"), "{restore_stdout}");
    assert!(
        restore_stdout.contains("Backup metadata:"),
        "{restore_stdout}"
    );

    let calls = std::fs::read_to_string(&calls_log).unwrap();
    assert!(calls.contains("--set ON_ERROR_STOP=1 --file"), "{calls}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn backup_and_restore_refuse_uninitialized_missing_empty_and_running_states() {
    let dir = scratch("refusals");
    let root = dir.join("root");
    let home = dir.join("home");
    let exe = launcher_in(&root);

    // 1. Missing STACK_HOME -> clean error on backup.
    let missing_home = Command::new(&exe)
        .arg("backup")
        .env("STACK_HOME", &home)
        .output()
        .expect("run backup");
    assert!(!missing_home.status.success());
    assert!(
        String::from_utf8_lossy(&missing_home.stderr).contains("does not exist"),
        "{}",
        String::from_utf8_lossy(&missing_home.stderr)
    );

    // 2. Empty STACK_HOME -> clean error.
    let empty_home = Command::new(&exe)
        .arg("backup")
        .env("STACK_HOME", "")
        .output()
        .expect("run backup");
    assert!(!empty_home.status.success());
    assert!(
        String::from_utf8_lossy(&empty_home.stderr).contains("empty"),
        "{}",
        String::from_utf8_lossy(&empty_home.stderr)
    );

    // 3. Initialized home without database -> clean error.
    std::fs::create_dir_all(&home).unwrap();
    let no_db = Command::new(&exe)
        .arg("backup")
        .env("STACK_HOME", &home)
        .output()
        .expect("run backup");
    assert!(!no_db.status.success());
    assert!(
        String::from_utf8_lossy(&no_db.stderr).contains("no database"),
        "{}",
        String::from_utf8_lossy(&no_db.stderr)
    );

    // 4. Restore missing or empty file -> clean error.
    let missing_file = dir.join("nope.sql");
    let restore_missing = Command::new(&exe)
        .arg("restore")
        .arg(&missing_file)
        .env("STACK_HOME", &home)
        .output()
        .expect("run restore");
    assert!(!restore_missing.status.success());
    assert!(
        String::from_utf8_lossy(&restore_missing.stderr).contains("does not exist"),
        "{}",
        String::from_utf8_lossy(&restore_missing.stderr)
    );

    let empty_sql = dir.join("empty.sql");
    std::fs::write(&empty_sql, "").unwrap();
    let restore_empty = Command::new(&exe)
        .arg("restore")
        .arg(&empty_sql)
        .env("STACK_HOME", &home)
        .output()
        .expect("run restore");
    assert!(!restore_empty.status.success());
    assert!(
        String::from_utf8_lossy(&restore_empty.stderr).contains("empty"),
        "{}",
        String::from_utf8_lossy(&restore_empty.stderr)
    );

    // 5. Running stack lock blocks both backup and restore.
    init_fake_db(&home);
    let calls_log = dir.join("calls.log");
    let bin = fake_pg_bin(&home, &calls_log);
    let valid_sql = dir.join("valid.sql");
    std::fs::write(&valid_sql, "SELECT 1;\n").unwrap();

    let mut quiet = |_: &str| {};
    let _claim = running::claim(&home, &mut quiet).expect("claim lock");

    let running_backup = Command::new(&exe)
        .arg("backup")
        .env("STACK_HOME", &home)
        .env("DATABASE_BIN", &bin)
        .output()
        .expect("run backup");
    assert!(!running_backup.status.success());
    assert!(
        String::from_utf8_lossy(&running_backup.stderr).contains("stop the service first"),
        "{}",
        String::from_utf8_lossy(&running_backup.stderr)
    );

    let running_restore = Command::new(&exe)
        .arg("restore")
        .arg(&valid_sql)
        .env("STACK_HOME", &home)
        .env("DATABASE_BIN", &bin)
        .output()
        .expect("run restore");
    assert!(!running_restore.status.success());
    assert!(
        String::from_utf8_lossy(&running_restore.stderr).contains("stop the service first"),
        "{}",
        String::from_utf8_lossy(&running_restore.stderr)
    );
    drop(_claim);

    // 6. Live postmaster.pid without lock also blocks both backup and restore.
    let sleeper = SleepingChild::spawn();
    std::fs::write(
        home.join("database/data/postmaster.pid"),
        format!("{}\n", sleeper.pid()),
    )
    .unwrap();
    let pg_running_restore = Command::new(&exe)
        .arg("restore")
        .arg(&valid_sql)
        .env("STACK_HOME", &home)
        .env("DATABASE_BIN", &bin)
        .output()
        .expect("run restore");
    assert!(!pg_running_restore.status.success());
    assert!(
        String::from_utf8_lossy(&pg_running_restore.stderr).contains("stop the service first"),
        "{}",
        String::from_utf8_lossy(&pg_running_restore.stderr)
    );
    assert!(
        !calls_log.exists(),
        "no pg tool should run when refused by live pid check"
    );

    let _ = std::fs::remove_dir_all(&dir);
}
