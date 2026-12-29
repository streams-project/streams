//! The one command. Its name comes from `brand.json`, so this file never states it.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use launcher::address::{self, Family, Site};
use launcher::backup::{self, BackupContext};
use launcher::brand::{Brand, Refusal};
use launcher::data::{self, Data, Found};
use launcher::films;
use launcher::migrations;
use launcher::postgres::{self, Postgres};
use launcher::running;
use launcher::site;
use launcher::supervise::{
    PackHealth, PackKind, Program, answers, check_pack_health, keep, log_path,
};
use rand::Rng;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// Everything found once at the start.
///
/// The brand is held as it came out of the file, refusal and all. A brand file one key out of step
/// with this program used to stop every command before it began, `doctor` among them, so the one
/// command whose job is to say what is wrong was the first thing taken away by the thing that was
/// wrong. The commands that need the look still stop; `doctor` and `help` do not.
struct Stack {
    root: PathBuf,
    brand: std::result::Result<Brand, Refusal>,
    home: PathBuf,
    programs: PathBuf,
}

impl Stack {
    fn brand_file(&self) -> PathBuf {
        self.root.join("brand.json")
    }

    /// The look, for a command that cannot do its work without it.
    ///
    /// # Errors
    /// When the brand file did not read, with what is the matter with it.
    fn brand(&self) -> Result<&Brand> {
        self.brand
            .as_ref()
            .map_err(|why| anyhow::anyhow!(why.sentence(&self.brand_file())))
    }

    /// What to call this program in a sentence to a person: the brand's command, or, when the
    /// brand file will not read, the name of the file this program was started from.
    fn command(&self) -> String {
        if let Ok(brand) = &self.brand {
            return brand.command.clone();
        }
        std::env::current_exe()
            .ok()
            .and_then(|exe| Some(exe.file_stem()?.to_string_lossy().into_owned()))
            .unwrap_or_else(|| String::from("this program"))
    }
}

const DEFAULT_PORT: u16 = 8080;
const READY_WITHIN: Duration = Duration::from_secs(60);
/// A finder is a small program with no database, so it answers long before the server does.
const FINDER_READY_WITHIN: Duration = Duration::from_secs(20);

fn hex_secret() -> String {
    let bytes: [u8; 32] = rand::rng().random();
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Ports for the children, every one of them chosen before any child starts.
///
/// Each listener is held open until `release`, so two children are never handed the same number:
/// asking the system for a free port and letting go of it each time could answer with the same one
/// twice. The window between letting go and a child binding is still there, which is why a child
/// that cannot bind has to be noticed rather than left restarting into a log file.
///
/// Every number handed out is remembered whether or not its listener is still held, so a port let
/// go of for a child that starts at once cannot be handed out a second time by the system.
#[derive(Debug, Default)]
struct Ports {
    held: Vec<std::net::TcpListener>,
    given: Vec<u16>,
}

impl Ports {
    /// Tries at finding a number this run has not already spoken for.
    const TRIES: u8 = 64;

    /// A port for a child started after `release`, held open until then.
    fn take(&mut self) -> Result<u16> {
        let (listener, port) = self.pick()?;
        self.held.push(listener);
        Ok(port)
    }

    /// A port for a child asked to bind it right now, let go of before this returns.
    ///
    /// The database starts in the middle of the run, so holding its port until `release` told it to
    /// bind a port this program still had open. Only this one number is let go of early, and it
    /// stays spoken for, so the rest of the handover is unchanged.
    fn take_and_free(&mut self) -> Result<u16> {
        let (listener, port) = self.pick()?;
        drop(listener);
        Ok(port)
    }

    /// A fresh listener on a number this run has not handed out before.
    fn pick(&mut self) -> Result<(std::net::TcpListener, u16)> {
        for _ in 0..Self::TRIES {
            let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
            let port = listener.local_addr()?.port();
            if !self.given.contains(&port) {
                self.given.push(port);
                return Ok((listener, port));
            }
        }
        bail!("no free port was found for a child to listen on")
    }

    /// Let the children have them.
    fn release(self) {}
}

/// One finder's name and the address it listens on.
type Listening = (String, String);

/// This repository, from where the program sits: `bin/` or `target/<profile>/`.
fn find_root() -> Result<PathBuf> {
    let exe = std::env::current_exe()?;
    let mut folder = exe.parent().map(Path::to_path_buf);
    while let Some(here) = folder {
        if here.join("brand.json").exists() {
            return Ok(here);
        }
        folder = here.parent().map(Path::to_path_buf);
    }
    let here = std::env::current_dir()?;
    if here.join("brand.json").exists() {
        return Ok(here);
    }
    bail!("run this from a copy of the repository: brand.json was not found")
}

fn open_stack() -> Result<Stack> {
    let root = find_root()?;
    let brand = Brand::read_or_say(&root.join("brand.json"));
    let home = match std::env::var_os("STACK_HOME") {
        Some(home) => {
            if home.is_empty() || home.to_string_lossy().trim().is_empty() {
                bail!("STACK_HOME is set to an empty path");
            }
            PathBuf::from(home)
        }
        None => {
            let user = std::env::var_os("HOME").context("HOME is not set")?;
            // With no brand to name the folder, the program's own file name names it, which is
            // the same word on every install this program ever made: it was copied into `bin/`
            // under the brand's command. So `doctor` looks in the right place even now.
            let folder = match &brand {
                Ok(brand) => brand.command.clone(),
                Err(_) => std::env::current_exe()
                    .ok()
                    .and_then(|exe| Some(exe.file_stem()?.to_string_lossy().into_owned()))
                    .context("the brand file does not read and this program has no name either")?,
            };
            Path::new(&user).join(format!(".{folder}"))
        }
    };
    let exe = std::env::current_exe()?;
    let programs = exe
        .parent()
        .context("the program has no folder")?
        .to_path_buf();
    Ok(Stack {
        root,
        brand,
        home,
        programs,
    })
}

/// The private values of this install, made once.
fn secrets(stack: &Stack) -> Result<Value> {
    let path = stack.home.join("secrets.json");
    if let Ok(text) = std::fs::read_to_string(&path) {
        return Ok(serde_json::from_str(&text)?);
    }
    let made = json!({"finder_token": hex_secret()});
    postgres::write_private(&path, &made.to_string())?;
    Ok(made)
}

fn target_dir(stack: &Stack) -> PathBuf {
    match std::env::var_os("CARGO_TARGET_DIR").filter(|v| !v.is_empty()) {
        Some(raw) => {
            let path = PathBuf::from(raw);
            if path.is_absolute() {
                path
            } else {
                stack.root.join(path)
            }
        }
        None => stack.root.join("target"),
    }
}

fn release_dir(stack: &Stack) -> PathBuf {
    target_dir(stack).join("release")
}

fn compiled_core_wasm(stack: &Stack) -> Option<PathBuf> {
    [
        target_dir(stack).join("wasm32v1-none/wasm/bridge_wasm.wasm"),
        stack
            .programs
            .join("../wasm32v1-none/wasm/bridge_wasm.wasm"),
    ]
    .into_iter()
    .find(|path| path.is_file())
}

/// The core for a television: next to this program in `bin/`, or where cargo left it.
fn core_wasm(stack: &Stack) -> Option<PathBuf> {
    let installed = stack.programs.join("core.wasm");
    if installed.is_file() {
        return Some(installed);
    }
    compiled_core_wasm(stack)
}

/// The data set in use: this install's own, or a generated sample until one is built.
///
/// The sample is written into a folder of its own with its key under a name of its own, so the
/// operator's `data/` stays theirs and a real set can never be checked against the sample's
/// published key. The sample's film list goes with it, so a real catalogue drops that list
/// instead of inheriting one test film for every id.
fn data_set(stack: &Stack) -> Result<Data> {
    let sample_key = server_catalog::sample::sample_key_pem();
    match data::read(&stack.home, &sample_key)? {
        Found::Operator(own) => {
            // An install that once ran without a catalogue kept the seeded film list, and the
            // finder that reads it answers before the catalogue, so a test film stood in front of
            // every real title with the same id. It is decided here on every start, so an install
            // that already has the file is reached and not only a fresh one.
            if let Some(aside) = films::retire_seed(&own.films)? {
                println!(
                    "The sample film list was moved to {}, so this catalogue answers for itself.",
                    aside.display()
                );
            }
            return Ok(own);
        }
        Found::Nothing => {
            println!(
                "No catalogue yet, so the site shows a generated sample with invented titles."
            );
        }
        // An older version of this program wrote the sample into the operator's own folder, which
        // left the published sample key standing as this install's trust root. That is refused
        // now, and until this branch existed the refusal asked a person to delete two files by
        // hand to undo something this program had done to them.
        Found::Reseeded { manifest, key } => println!(
            "This install was holding the generated sample under the names a real catalogue is \
             read from, so the sample's key would have accepted a set signed by anyone. The \
             manifest was moved to {} and its key to {}, and the sample is written fresh in a \
             folder of its own.",
            manifest.display(),
            key.display()
        ),
    }
    let (folder, key) = data::sample_at(&stack.home);
    // Around today, so New & Popular has titles that are new and coming on any day it is started.
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| u64::try_from(since.as_millis()).unwrap_or(0));
    let today = server_catalog::fresh::days_of_ms(now_ms);
    let manifest = server_catalog::sample::write_sample_around(&folder, today);
    std::fs::write(&key, &sample_key)?;
    let films = folder.join("films.json");
    let titles: Vec<films::Title> = server_catalog::sample::sample_titles()
        .into_iter()
        .map(|title| (title.kind.to_owned(), title.id))
        .collect();
    films::seed(&films, &titles)?;
    Ok(Data {
        manifest,
        key,
        films,
        sample: true,
    })
}

fn base_env(pairs: &[(&str, String)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .filter(|(_, value)| !value.is_empty())
        .map(|(name, value)| ((*name).to_owned(), value.clone()))
        .collect()
}

fn migrate(stack: &Stack, database: &Postgres) -> Result<()> {
    let output = Command::new(stack.programs.join("server"))
        .arg("migrate")
        .env_clear()
        .env("DATABASE_URL", &database.url)
        .output()
        .context("the server program did not run")?;
    if !output.status.success() {
        // What the runner says is true and gives a person nothing to do with it. The same
        // comparison `doctor` makes says which file, and what kind of disagreement it is.
        let mut said = format!(
            "the database update failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
        for problem in migration_trouble(stack, &database.url) {
            said.push_str(&format!("\n  {problem}"));
        }
        bail!(said);
    }
    Ok(())
}

/// Every way this copy's migration files and that database's record disagree, said plainly.
///
/// Nothing here is allowed to be the reason a command fails, so a look that cannot be taken comes
/// back as a line saying so rather than as an error of its own.
fn migration_trouble(stack: &Stack, url: &str) -> Vec<String> {
    let steps = match migrations::steps(&migrations::folder(&stack.root)) {
        Ok(steps) => steps,
        Err(why) => return vec![format!("the migration files could not be read: {why:#}")],
    };
    let Some(bin) = postgres::installed(&stack.home.join("postgres")) else {
        return Vec::new();
    };
    match migrations::applied(&bin.join("psql"), url) {
        Ok(applied) => migrations::compare(&steps, &applied).problems(),
        Err(why) => vec![format!(
            "and what it has applied could not be read: {why:#}"
        )],
    }
}

/// Source packs live in `packs/<name>/`, each its own program.
/// Packs named `subtitles` or `subtitles-*` answer for subtitles. Every other pack finds films.
const SUBTITLE_PACK: &str = "subtitles";
const SUBTITLE_PACK_PREFIX: &str = "subtitles-";

/// Operational finder-runtime tuning variables safe to forward to packs.
const FINDER_TUNING_VARS: &[&str] = &[
    "FINDER_PROVIDER_DEADLINE_MS",
    "FINDER_GRACE_MS",
    "FINDER_JOB_KEEP_S",
    "FINDER_FAILURES_TO_REST",
    "FINDER_REST_S",
    "FINDER_CACHE_TTL_S",
    "FINDER_NEGATIVE_CACHE_TTL_S",
    "FINDER_CACHE_MAX_ENTRIES",
];

fn is_subtitle_pack(name: &str) -> bool {
    name == SUBTITLE_PACK || name.starts_with(SUBTITLE_PACK_PREFIX)
}

/// Environment variable prefix for pack-specific operator configuration (`PACK_<UPPER_SNAKE>_`).
fn pack_env_prefix(name: &str) -> String {
    let normalized: String = name
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() {
                ch.to_ascii_uppercase()
            } else {
                '_'
            }
        })
        .collect();
    format!("PACK_{normalized}_")
}

/// Build the clean environment for one pack process.
///
/// Children always start with `env_clear()`, so only the explicit base settings, `PACK_CONFIG_DIR`,
/// `HOME` (if set), safe operational `FINDER_*` tuning knobs, and that pack's own `PACK_<NAME>_*`
/// variables reach it. Server secrets (`DATABASE_URL`, `OPERATOR_TOKEN`, `DRM_*`, `MAIL_*`,
/// `FINDER_TOKEN`, `FINDER_URLS`) and other packs' variables are never forwarded.
fn pack_env(
    name: &str,
    home: &Path,
    base: &[(&str, String)],
    read_env: impl Fn(&str) -> Option<String>,
    all_env: &[(String, String)],
) -> BTreeMap<String, String> {
    let mut env = base_env(base);
    env.insert(
        String::from("PACK_CONFIG_DIR"),
        home.join("packs").join(name).to_string_lossy().into_owned(),
    );
    if let Some(user_home) = read_env("HOME").filter(|v| !v.trim().is_empty()) {
        env.insert(String::from("HOME"), user_home);
    }
    for var in FINDER_TUNING_VARS {
        if let Some(value) = read_env(var).filter(|v| !v.trim().is_empty()) {
            env.insert((*var).to_owned(), value);
        }
    }
    let prefix = pack_env_prefix(name);
    for (key, value) in all_env {
        if key.starts_with(&prefix) && !value.trim().is_empty() && !env.contains_key(key) {
            env.insert(key.clone(), value.clone());
        }
    }
    env
}

/// A discovered pack binary: `(pack_name, release_binary_path)`.
type PackBinary = (String, PathBuf);

const PACK_MANIFEST_FILE: &str = "pack.json";
const ALLOW_UNVERIFIED_PACKS_ENV: &str = "STREAMS_ALLOW_UNVERIFIED_PACKS";

#[derive(Debug, serde::Deserialize)]
struct PackManifest {
    schema_version: u32,
    security_tier: String,
    net_guard: bool,
    #[serde(default)]
    binary_sha256: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
enum PackTrust {
    Guarded,
    Unverified(String),
}

fn sha256_file_hex(path: &Path) -> Result<String, std::io::Error> {
    let file = std::fs::File::open(path)?;
    let mut reader = std::io::BufReader::new(file);
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let read = reader.read(&mut buf)?;
        if read == 0 {
            break;
        }
        hasher.update(&buf[..read]);
    }
    let digest = hasher.finalize();
    Ok(digest.iter().map(|b| format!("{b:02x}")).collect())
}

/// Inspect a pack's `pack.json` security manifest and, when `binary_sha256` is specified,
/// verify the SHA-256 digest of the on-disk release binary.
///
/// Note: Static manifest and binary-digest attestation are necessary to detect unpinned or
/// tampered pack binaries on disk, but are NOT sufficient on their own without OS-level code
/// signing and process sandboxing (e.g., Landlock/seccomp namespaces or platform entitlements).
fn inspect_pack_manifest(pack_dir: &Path, binary_path: &Path) -> PackTrust {
    let manifest_path = pack_dir.join(PACK_MANIFEST_FILE);
    let raw = match std::fs::read_to_string(&manifest_path) {
        Ok(text) => text,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return PackTrust::Unverified(format!("missing {PACK_MANIFEST_FILE}"));
        }
        Err(err) => {
            return PackTrust::Unverified(format!("unreadable {PACK_MANIFEST_FILE}: {err}"));
        }
    };
    let manifest: PackManifest = match serde_json::from_str(&raw) {
        Ok(parsed) => parsed,
        Err(err) => {
            return PackTrust::Unverified(format!("invalid {PACK_MANIFEST_FILE}: {err}"));
        }
    };
    if manifest.schema_version != 1 {
        return PackTrust::Unverified(format!(
            "unsupported {PACK_MANIFEST_FILE} schema_version {}",
            manifest.schema_version
        ));
    }
    if !manifest
        .security_tier
        .trim()
        .eq_ignore_ascii_case("guarded")
        || !manifest.net_guard
    {
        return PackTrust::Unverified(format!(
            "security_tier={:?}, net_guard={}",
            manifest.security_tier, manifest.net_guard
        ));
    }
    if let Some(expected_raw) = manifest.binary_sha256.as_deref() {
        let expected = expected_raw.trim().to_ascii_lowercase();
        let valid_hex = expected.len() == 64 && expected.bytes().all(|b| b.is_ascii_hexdigit());
        if !valid_hex {
            return PackTrust::Unverified(format!("invalid binary_sha256 in {PACK_MANIFEST_FILE}"));
        }
        let actual = match sha256_file_hex(binary_path) {
            Ok(hex) => hex,
            Err(err) => {
                return PackTrust::Unverified(format!("could not hash pack binary: {err}"));
            }
        };
        if actual != expected {
            return PackTrust::Unverified(format!(
                "binary_sha256 mismatch (expected {expected}, got {actual})"
            ));
        }
    }
    PackTrust::Guarded
}

fn allow_unverified_packs_from_env(value: Option<&str>) -> bool {
    value.is_some_and(|raw| {
        let trimmed = raw.trim();
        trimmed == "1" || trimmed.eq_ignore_ascii_case("true")
    })
}

/// Discover compiled release binaries under `packs/`, returning `(video_finders, subtitle_packs)`
/// sorted deterministically by pack name.
///
/// Fails closed by default: only packs carrying a verified `pack.json` (`schema_version = 1`,
/// `security_tier = "guarded"`, `net_guard = true`) are loaded unless `allow_unverified` is set.
fn discover_packs_with_policy(
    packs_dir: &Path,
    allow_unverified: bool,
) -> (Vec<PackBinary>, Vec<PackBinary>) {
    let Ok(entries) = std::fs::read_dir(packs_dir) else {
        return (Vec::new(), Vec::new());
    };
    let mut video = Vec::new();
    let mut subtitles = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let pack_dir = entry.path();
        let program = pack_dir.join("target/release").join(&name);
        if !program.exists() {
            continue;
        }
        match inspect_pack_manifest(&pack_dir, &program) {
            PackTrust::Guarded => {}
            PackTrust::Unverified(reason) => {
                if !allow_unverified {
                    eprintln!(
                        "warning: skipping unverified pack '{name}' ({reason}); \
                         set {ALLOW_UNVERIFIED_PACKS_ENV}=1 to allow legacy/unverified packs"
                    );
                    continue;
                }
                eprintln!(
                    "warning: loading unverified pack '{name}' ({reason}) because \
                     {ALLOW_UNVERIFIED_PACKS_ENV} is enabled"
                );
            }
        }
        if is_subtitle_pack(&name) {
            subtitles.push((name, program));
        } else {
            video.push((name, program));
        }
    }
    video.sort_by(|a, b| a.0.cmp(&b.0));
    subtitles.sort_by(|a, b| a.0.cmp(&b.0));
    (video, subtitles)
}

/// Discover compiled release binaries under `packs/`, honouring `STREAMS_ALLOW_UNVERIFIED_PACKS`.
fn discover_packs(packs_dir: &Path) -> (Vec<PackBinary>, Vec<PackBinary>) {
    let allow_unverified =
        allow_unverified_packs_from_env(std::env::var(ALLOW_UNVERIFIED_PACKS_ENV).ok().as_deref());
    discover_packs_with_policy(packs_dir, allow_unverified)
}

/// Every subtitle pack this copy has, with the address each one listens on.
fn subtitle_packs(
    stack: &Stack,
    token: &str,
    ports: &mut Ports,
) -> Result<(Vec<Program>, Vec<Listening>)> {
    let (_, list) = discover_packs(&stack.root.join("packs"));
    let all_env: Vec<(String, String)> = std::env::vars().collect();
    let mut programs = Vec::new();
    let mut listening = Vec::new();
    for (name, path) in list {
        let port = ports.take()?;
        listening.push((name.clone(), format!("http://127.0.0.1:{port}")));
        let env = pack_env(
            &name,
            &stack.home,
            &[
                ("FINDER_BIND", format!("127.0.0.1:{port}")),
                ("FINDER_SERVICE_TOKEN", token.to_owned()),
            ],
            |key| std::env::var(key).ok(),
            &all_env,
        );
        programs.push(Program {
            log: log_path(&stack.home, &name),
            name,
            path,
            env,
        });
    }
    Ok((programs, listening))
}

fn packs(stack: &Stack) -> Vec<PackBinary> {
    discover_packs(&stack.root.join("packs")).0
}

fn subtitle_pack_binaries(stack: &Stack) -> Vec<PackBinary> {
    discover_packs(&stack.root.join("packs")).1
}

/// Every finder this copy has, with the address each one listens on.
fn finders(
    stack: &Stack,
    token: &str,
    films: &Path,
    ports: &mut Ports,
) -> Result<(Vec<Program>, Vec<Listening>)> {
    if !films.exists() {
        std::fs::write(films, "[]")?;
    }
    let all_env: Vec<(String, String)> = std::env::vars().collect();
    let mut programs = Vec::new();
    let mut listening = Vec::new();
    for (name, path) in packs(stack) {
        let port = ports.take()?;
        listening.push((name.clone(), format!("http://127.0.0.1:{port}")));
        let env = pack_env(
            &name,
            &stack.home,
            &[
                ("FINDER_BIND", format!("127.0.0.1:{port}")),
                ("FINDER_SERVICE_TOKEN", token.to_owned()),
                ("FINDER_FILMS", films.to_string_lossy().into_owned()),
            ],
            |key| std::env::var(key).ok(),
            &all_env,
        );
        programs.push(Program {
            log: log_path(&stack.home, &name),
            name,
            path,
            env,
        });
    }
    Ok((programs, listening))
}

/// Ctrl-C, or the stop a service manager sends.
async fn stop_asked() -> Result<()> {
    use tokio::signal::unix::{SignalKind, signal};
    let mut terminate = signal(SignalKind::terminate())?;
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        _ = terminate.recv() => {}
    }
    Ok(())
}

struct UpOptions {
    port: u16,
    public: bool,
    site_address: Option<String>,
}

fn up_options(words: &[String]) -> Result<UpOptions> {
    let mut options = UpOptions {
        port: DEFAULT_PORT,
        public: false,
        site_address: None,
    };
    let mut words = words.iter();
    while let Some(word) = words.next() {
        match word.as_str() {
            "--public" => options.public = true,
            "--port" => {
                let value = words.next().context("--port needs a number")?;
                options.port = value.parse().context("--port needs a number")?;
            }
            "--site-address" => {
                let value = words.next().context("--site-address needs an address")?;
                options.site_address = Some(address::checked(value)?);
            }
            other => bail!("unknown option {other}"),
        }
    }
    Ok(options)
}

async fn up(stack: &Stack, options: &UpOptions) -> Result<()> {
    let brand = stack.brand()?;
    std::fs::create_dir_all(&stack.home)?;
    // First of all, before a file is written or a program is started: one launcher at a time on
    // one home folder. A second run takes over from the first instead of starting beside it, and
    // a handover that cannot finish stops here, with the running copy untouched. Nothing else is
    // running in this process yet, so the wait inside blocks nothing.
    let _claim = running::claim(&stack.home, &mut |line| println!("{line}"))?;
    let token = secrets(stack)?["finder_token"]
        .as_str()
        .context("the secrets file has no finder token")?
        .to_owned();
    let site = site::publish(&stack.root, &stack.home, brand)?;
    let data = data_set(stack)?;
    println!("Preparing the database...");
    let bin = postgres::install(&stack.home.join("postgres")).await?;
    let mut ports = Ports::default();
    let (mut programs, listening) = finders(stack, &token, &data.films, &mut ports)?;
    let (subtitle_programs, subtitle_listening) = subtitle_packs(stack, &token, &mut ports)?;
    programs.extend(subtitle_programs);
    let subtitle_urls = subtitle_listening
        .iter()
        .map(|(_, url)| url.as_str())
        .collect::<Vec<&str>>()
        .join(",");
    let subtitle_url = subtitle_listening
        .first()
        .map(|(_, url)| url.clone())
        .unwrap_or_default();
    // The database binds its port as it starts, so this one number is let go of here and not
    // at `release` below, where the children that start after this point take theirs.
    let database = Postgres::start(
        &bin,
        &stack.home.join("database/data"),
        ports.take_and_free()?,
    )?;
    migrate(stack, &database)?;
    let host = if options.public {
        "0.0.0.0"
    } else {
        "127.0.0.1"
    };
    let local = format!("http://127.0.0.1:{}", options.port);
    let reach = Site {
        chosen: options.site_address.as_deref(),
        domain: &brand.domain,
        public: options.public,
        port: options.port,
        lan: address::lan_ip(),
    };
    let site_address = reach.address();
    address::write_deployment(&stack.root, &site_address)?;
    let [accounts_required, visitor_tier] =
        server_visitor_settings(|name| std::env::var(name).ok());
    let mut server = Program {
        name: String::from("server"),
        path: stack.programs.join("server"),
        log: log_path(&stack.home, "server"),
        env: base_env(&[
            ("SERVER_LISTEN", format!("{host}:{}", options.port)),
            ("DATABASE_URL", database.url.clone()),
            (
                "DATA_MANIFEST",
                data.manifest.to_string_lossy().into_owned(),
            ),
            ("DATA_PUBLIC_KEYS", data.key.to_string_lossy().into_owned()),
            (
                "FINDER_URLS",
                listening
                    .iter()
                    .map(|(_, url)| url.as_str())
                    .collect::<Vec<&str>>()
                    .join(","),
            ),
            (
                "FINDER_TOKEN",
                if listening.is_empty() && subtitle_listening.is_empty() {
                    String::new()
                } else {
                    token.clone()
                },
            ),
            ("OPEN_FILMS_FILE", data.films.to_string_lossy().into_owned()),
            ("SUBTITLE_URL", subtitle_url),
            ("SUBTITLE_URLS", subtitle_urls),
            ("WEB_ROOT", site.to_string_lossy().into_owned()),
            (
                "STRINGS_DIR",
                if stack.root.join("strings").exists() {
                    stack.root.join("strings")
                } else {
                    std::path::PathBuf::from("strings")
                }
                .to_string_lossy()
                .into_owned(),
            ),
            (
                "HELP_DIR",
                if stack.root.join("help").exists() {
                    stack.root.join("help")
                } else {
                    std::path::PathBuf::from("help")
                }
                .to_string_lossy()
                .into_owned(),
            ),
            ("SITE_ADDRESS", site_address.clone()),
            ("BRAND_NAME", brand.name.clone()),
            ("SUPPORT_EMAIL", brand.support_email.clone()),
            // Where a built catalogue's posters live. A sample has none, so it stays empty.
            (
                "IMAGE_BASE",
                std::env::var("IMAGE_BASE").unwrap_or_default(),
            ),
            (
                "IMAGE_BASE_ART",
                std::env::var("IMAGE_BASE_ART").unwrap_or_default(),
            ),
            // A build shipping its own server defaults to accounts off with a visitor tier so the
            // viewer opens onto browsing instead of a login wall; set ACCOUNTS_REQUIRED=true to
            // require accounts.
            accounts_required,
            visitor_tier,
        ]),
    };
    for (name, value) in server_drm_settings(|name| std::env::var(name).ok()) {
        server.env.insert(String::from(name), value);
    }

    // The children take the ports from here on, so the holder lets go of them first.
    ports.release();
    let mut children = tokio::task::JoinSet::new();
    for program in programs {
        children.spawn(keep(program));
    }
    // The server is kept apart from the finders because the service is nothing without it: when
    // `keep` gives up on it, this run ends and says why. Before that it sat here with the line
    // below on the screen and a dead server behind it, which is how a second launcher that could
    // not take the port stayed invisible for three hours on 2026-11-11.
    let server_log = log_path(&stack.home, "server");
    let mut server_gave_up = tokio::task::spawn(keep(server));
    // A finder that never came up used to show as nothing at all: play simply found no sources.
    //
    // All of them at once, and alongside the server's own wait: asked one after another, every
    // finder that never answers pushed the line below back by its whole wait, so a copy with
    // three dead packs took a minute of waits before it said it was running.
    let mut probing = tokio::task::JoinSet::new();
    for (name, url) in listening {
        probing.spawn(async move {
            (
                "finder",
                name,
                check_pack_health(
                    &format!("{url}/v1/health"),
                    PackKind::VideoFinder,
                    FINDER_READY_WITHIN,
                )
                .await,
            )
        });
    }
    for (name, url) in subtitle_listening {
        probing.spawn(async move {
            (
                "subtitle pack",
                name,
                check_pack_health(
                    &format!("{url}/v1/health"),
                    PackKind::SubtitlePack,
                    FINDER_READY_WITHIN,
                )
                .await,
            )
        });
    }
    let server_ready = answers(&format!("{local}/v1/ready"), READY_WITHIN).await;
    while let Some(probed) = probing.join_next().await {
        match probed {
            Ok((_, _, PackHealth::Ready)) => {}
            Ok((kind, name, PackHealth::Incompatible(why))) => eprintln!(
                "PROBLEM the {name} {kind} is incompatible with this server ({why}). See {}",
                log_path(&stack.home, &name).display()
            ),
            Ok((kind, name, PackHealth::Unreachable)) => eprintln!(
                "PROBLEM the {name} {kind} is not answering, so its results are missing. See {}",
                log_path(&stack.home, &name).display()
            ),
            Err(_) => eprintln!("PROBLEM a pack could not be asked whether it came up"),
        }
    }
    if !server_ready {
        eprintln!(
            "The server is not answering yet, see {}",
            log_path(&stack.home, "server").display()
        );
    }
    // Said before the line below and not after it: a server `keep` has already given up on is a
    // run with nothing to answer, and claiming it is running at an address is the sentence that
    // hid this for three hours.
    if server_gave_up.is_finished() {
        children.shutdown().await;
        drop(database);
        bail!(
            "the server could not be started, so there is nothing at {local}. See {}",
            server_log.display()
        );
    }
    println!("{} is running at {local}", brand.name);
    if site_address != local {
        println!("Other devices reach it at {site_address}");
    }
    if reach.stuck_on_this_machine() {
        println!("This machine has no network address, so a phone cannot follow a TV code here.");
        println!("Name one with --site-address.");
    }
    println!("Press Ctrl-C to stop.");
    let server_went = tokio::select! {
        asked = stop_asked() => {
            asked?;
            false
        }
        _ = &mut server_gave_up => true,
    };
    println!("Stopping...");
    // The server goes first, so nothing is answering while its sources are taken away.
    server_gave_up.abort();
    let _ = (&mut server_gave_up).await;
    children.shutdown().await;
    drop(database);
    if server_went {
        bail!(
            "the server could not be kept running, so nothing was left to answer. See {}",
            server_log.display()
        );
    }
    Ok(())
}

/// Copy a binary into `bin/` atomically via an exclusively created sibling temp file + rename
/// so replacing a running executable never hits `ETXTBSY` on Linux or AMFI kills on macOS.
fn copy_atomic(from: &Path, to: &Path) -> Result<()> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT_TMP: AtomicU64 = AtomicU64::new(0);

    let parent = to
        .parent()
        .ok_or_else(|| anyhow::anyhow!("destination has no parent: {}", to.display()))?;
    let name = to.file_name().and_then(|n| n.to_str()).unwrap_or("binary");
    let pid = std::process::id();

    let (mut dst, tmp) = loop {
        let seq = NEXT_TMP.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!(".{name}.tmp.{pid}.{seq}"));
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => break (file, candidate),
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(err.into()),
        }
    };

    let result = (|| -> Result<()> {
        let mut src = std::fs::File::open(from)?;
        let perms = src.metadata()?.permissions();
        std::io::copy(&mut src, &mut dst)?;
        dst.sync_all()?;
        drop(dst);
        std::fs::set_permissions(&tmp, perms)?;
        std::fs::rename(&tmp, to)?;
        Ok(())
    })();

    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

fn files_differ(a: &Path, b: &Path) -> bool {
    let Ok(am) = std::fs::metadata(a) else {
        return false;
    };
    let Ok(bm) = std::fs::metadata(b) else {
        return false;
    };
    if am.len() != bm.len() {
        return true;
    }
    match (std::fs::read(a), std::fs::read(b)) {
        (Ok(ab), Ok(bb)) => ab != bb,
        _ => false,
    }
}

fn is_stale_against(src: &Path, dst: &Path) -> bool {
    match (
        std::fs::metadata(src).and_then(|m| m.modified()),
        std::fs::metadata(dst).and_then(|m| m.modified()),
    ) {
        (Ok(sm), Ok(dm)) if sm > dm => files_differ(src, dst),
        _ => false,
    }
}

fn install_from(
    bin: &Path,
    command: &str,
    exe: &Path,
    source_dir: &Path,
    release_launcher: &Path,
    wasm_src: Option<&Path>,
) -> Result<PathBuf> {
    std::fs::create_dir_all(bin)?;
    let target = bin.join(command);

    // Validate required build artifacts before modifying anything in `bin/`.
    let server_from = source_dir.join("server");
    if !server_from.is_file() {
        bail!(
            "cannot install: server binary not found at {}",
            server_from.display()
        );
    }

    let finder_from = source_dir.join("finder-open-films");
    let launcher_from = if exe == target { release_launcher } else { exe };

    if server_from != bin.join("server") {
        copy_atomic(&server_from, &bin.join("server"))?;
    }
    if finder_from.is_file() && finder_from != bin.join("finder-open-films") {
        copy_atomic(&finder_from, &bin.join("finder-open-films"))?;
    }
    if let Some(core) = wasm_src.filter(|core| core.is_file() && *core != bin.join("core.wasm")) {
        copy_atomic(core, &bin.join("core.wasm"))?;
    }
    // Replace the launcher binary last so a failure above never leaves a mismatched launcher.
    if launcher_from.is_file() && launcher_from != target {
        copy_atomic(launcher_from, &target)?;
    }
    Ok(target)
}

/// Copy the programs into `bin/`, with this one under the brand's command name.
fn install(stack: &Stack) -> Result<()> {
    let brand = stack.brand()?;
    let bin = stack.root.join("bin");
    let exe = std::env::current_exe()?;
    let release = release_dir(stack);
    let source_dir = if stack.programs == bin {
        release.clone()
    } else {
        stack.programs.clone()
    };
    let wasm = compiled_core_wasm(stack).or_else(|| core_wasm(stack));
    let target = install_from(
        &bin,
        &brand.command,
        &exe,
        &source_dir,
        &release.join("launcher"),
        wasm.as_deref(),
    )?;
    println!("{} is ready", target.display());
    Ok(())
}

fn line(ok: bool, text: &str) -> bool {
    println!("{} {text}", if ok { "ok     " } else { "PROBLEM" });
    ok
}

fn is_root() -> bool {
    Command::new("id")
        .arg("-u")
        .output()
        .is_ok_and(|output| String::from_utf8_lossy(&output.stdout).trim() == "0")
}

/// What `doctor` can say about the database this install keeps.
///
/// Every answer here is one of three: it looked and found nothing wrong, it looked and found
/// something, or it could not look -- and the third is a `PROBLEM`, never a pass. `doctor` printed
/// eight `ok` lines one second after `up` had stopped on a migration it could not apply, because
/// it checked four file paths and never opened the database. A check that cannot see the broken
/// thing is worse than no check: it is the sentence that sends a person away.
///
/// `check_types.py` holds the same line for the languages it cannot compile, and says why: "a
/// guard that proved nothing is a failure, not a pass".
fn database(stack: &Stack) -> bool {
    let folder = migrations::folder(&stack.root);
    let steps = match migrations::steps(&folder) {
        Ok(steps) => steps,
        Err(why) => {
            return line(
                false,
                &format!(
                    "database: COULD NOT CHECK, the migration files in {} do not read: {why:#}",
                    folder.display()
                ),
            );
        }
    };
    let data = stack.home.join("database/data");
    if !postgres::made(&data) {
        return line(
            true,
            &format!(
                "database: none yet, up makes one and applies {} migrations",
                steps.len()
            ),
        );
    }
    let Some(bin) = postgres::installed(&stack.home.join("postgres")) else {
        return line(
            false,
            &format!(
                "database: COULD NOT CHECK, there is one in {} and the database program is not \
                 installed here, so nothing could ask it what it holds",
                data.display()
            ),
        );
    };
    let psql = bin.join("psql");
    if !psql.exists() {
        return line(
            false,
            &format!(
                "database: COULD NOT CHECK, {} is not there to ask it anything",
                psql.display()
            ),
        );
    }
    // A database already serving is asked where it listens and left alone. A stopped one is
    // started on a port of this run's own and stopped again, and `Postgres` stops only what it
    // started, so neither path can take down anybody else's.
    let mut ports = Ports::default();
    // Held until this function ends, so a database started to be asked a question is stopped
    // again when the asking is done.
    let _started;
    let url = match postgres::running_pid(&data) {
        Some(_) => match postgres::running_port(&data) {
            Some(port) => postgres::url(&data, port),
            None => Err(anyhow::anyhow!(
                "a database is running in {} and its pid file does not say on which port",
                data.display()
            )),
        },
        None => match ports
            .take_and_free()
            .and_then(|port| Postgres::start(&bin, &data, port))
        {
            Ok(database) => {
                let url = database.url.clone();
                _started = database;
                Ok(url)
            }
            Err(why) => Err(why),
        },
    };
    let url = match url {
        Ok(url) => url,
        Err(why) => {
            return line(
                false,
                &format!("database: COULD NOT CHECK, it would not come up: {why:#}"),
            );
        }
    };
    let applied = match migrations::applied(&psql, &url) {
        Ok(applied) => applied,
        Err(why) => {
            return line(
                false,
                &format!("database: COULD NOT CHECK, it did not answer: {why:#}"),
            );
        }
    };
    let compared = migrations::compare(&steps, &applied);
    let mut good = line(
        compared.settled(),
        &format!(
            "database: asked it, {} of {} migrations applied{}",
            compared.agreed + compared.changed.len() + compared.gone.len(),
            steps.len(),
            if compared.pending.is_empty() {
                String::new()
            } else {
                format!(", {} waiting for the next up", compared.pending.len())
            }
        ),
    );
    for problem in compared.problems() {
        good &= line(false, &problem);
    }
    good
}

fn doctor(stack: &Stack) -> bool {
    let mut good = match &stack.brand {
        Ok(brand) => line(true, &format!("brand: {}", brand.name)),
        Err(why) => {
            let name = Brand::name_in(&stack.brand_file());
            line(
                false,
                &format!(
                    "brand: {}{}",
                    name.map(|name| format!("{name}, but ")).unwrap_or_default(),
                    why.sentence(&stack.brand_file())
                ),
            )
        }
    };
    good &= line(
        stack.programs.join("server").exists(),
        "the server program is built",
    );
    let bin = stack.root.join("bin");
    if stack.programs == bin {
        let release = release_dir(stack);
        let command = stack.command();
        for (src_name, dst_name) in [
            ("server", "server"),
            ("finder-open-films", "finder-open-films"),
            ("launcher", command.as_str()),
        ] {
            let src = release.join(src_name);
            let dst = bin.join(dst_name);
            if is_stale_against(&src, &dst) {
                good &= line(
                    false,
                    &format!(
                        "bin/{dst_name} is older than {} (run `bin/{command} install`)",
                        src.display()
                    ),
                );
            }
        }
        if let Some(wasm_src) = compiled_core_wasm(stack) {
            let wasm_dst = bin.join("core.wasm");
            if is_stale_against(&wasm_src, &wasm_dst) {
                good &= line(
                    false,
                    &format!(
                        "bin/core.wasm is older than {} (run `bin/{command} install`)",
                        wasm_src.display()
                    ),
                );
            }
        }
    }
    good &= line(
        stack.root.join("apps/web/dist/index.html").exists(),
        "the website is built",
    );
    good &= line(core_wasm(stack).is_some(), "the TV core is built");
    good &= line(
        !is_root(),
        "not running as root, which the database refuses",
    );
    let data = stack.home.join("data/manifest.json").exists();
    line(
        true,
        if data {
            "catalogue: present"
        } else {
            "catalogue: none yet, a sample is used"
        },
    );
    let packs = packs(stack);
    line(true, &format!("source packs: {}", packs.len()));
    let subtitles = subtitle_pack_binaries(stack);
    line(true, &format!("subtitle packs: {}", subtitles.len()));
    good & database(stack)
}

fn backup_cmd(stack: &Stack, words: &[String]) -> Result<()> {
    let command = stack.command();
    let ctx = BackupContext {
        root: &stack.root,
        home: &stack.home,
        brand: stack.brand.as_ref().ok(),
        command: &command,
    };
    backup::run_backup(&ctx, words)
}

fn restore_cmd(stack: &Stack, words: &[String]) -> Result<()> {
    let command = stack.command();
    let ctx = BackupContext {
        root: &stack.root,
        home: &stack.home,
        brand: stack.brand.as_ref().ok(),
        command: &command,
    };
    backup::run_restore(&ctx, words)
}

/// The DRM settings a person set in their own environment. The server is started with a clean one,
/// so a setting not passed on here cannot be set at all.
fn server_drm_settings(read_env: impl Fn(&str) -> Option<String>) -> Vec<(&'static str, String)> {
    [
        "DRM_ENABLED",
        "DRM_LICENSE_ADDRESS",
        "DRM_CERT_ADDRESS",
        "DRM_TOKEN",
    ]
    .into_iter()
    .filter_map(|name| {
        read_env(name)
            .filter(|value| !value.trim().is_empty())
            .map(|value| (name, value))
    })
    .collect()
}

fn server_visitor_settings(
    read_env: impl Fn(&str) -> Option<String>,
) -> [(&'static str, String); 2] {
    let accounts_required = read_env("ACCOUNTS_REQUIRED")
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| String::from("false"));
    let visitor_tier = read_env("VISITOR_TIER")
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| String::from("15"));
    [
        ("ACCOUNTS_REQUIRED", accounts_required),
        ("VISITOR_TIER", visitor_tier),
    ]
}

struct BuildOptions {
    family: Family,
    server: Option<String>,
}

fn parse_build_options(words: &[String]) -> Result<BuildOptions> {
    let mut family: Option<Family> = None;
    let mut server: Option<String> = None;
    let mut iter = words.iter();
    while let Some(word) = iter.next() {
        match word.as_str() {
            "--server" => {
                let value = iter.next().context("--server needs an address")?;
                server = Some(address::checked(value)?);
            }
            other if other.starts_with('-') => bail!("unknown build option {other}"),
            other => {
                let Some(parsed) = Family::from_word(other) else {
                    bail!("{other} cannot be built here. Ready now: web, android, apple, desktop");
                };
                if family.is_some() {
                    bail!("name one family at a time: web, android, apple or desktop");
                }
                family = Some(parsed);
            }
        }
    }
    let family = family.context("name what to build. Ready now: web, android, apple, desktop")?;
    Ok(BuildOptions { family, server })
}

fn resolve_bind(root: &Path, options: &BuildOptions) -> Result<String> {
    let candidate = match &options.server {
        Some(server) => server.clone(),
        None => address::read_deployment(root)?.server,
    };
    address::check_bind(&candidate, options.family)
}

fn find_java_home() -> Result<PathBuf> {
    if let Some(home) = std::env::var_os("JAVA_HOME") {
        let path = PathBuf::from(home);
        if path.join("bin/java").is_file() {
            return Ok(path);
        }
    }
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let java = dir.join("java");
            if java.is_file()
                && Command::new(&java)
                    .arg("-version")
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .status()
                    .is_ok_and(|s| s.success())
                && let Some(home) = dir.parent()
            {
                return Ok(home.to_path_buf());
            }
        }
    }
    let jbr = std::env::var_os("JBR_HOME").map_or_else(
        || PathBuf::from("/Applications/Android Studio.app/Contents/jbr/Contents/Home"),
        PathBuf::from,
    );
    if jbr.join("bin/java").is_file() {
        return Ok(jbr);
    }
    bail!("no working JDK was found; set JAVA_HOME or install Android Studio")
}

fn find_android_sdk(android_dir: &Path) -> Result<PathBuf> {
    for var in ["ANDROID_HOME", "ANDROID_SDK_ROOT"] {
        if let Some(sdk) = std::env::var_os(var) {
            let path = PathBuf::from(sdk);
            if path.join("platforms").is_dir() {
                return Ok(path);
            }
        }
    }
    let local_props = android_dir.join("local.properties");
    if let Ok(text) = std::fs::read_to_string(&local_props) {
        for line in text.lines() {
            if let Some(raw) = line.strip_prefix("sdk.dir=") {
                let candidate = PathBuf::from(raw.trim());
                if candidate.join("platforms").is_dir() {
                    return Ok(candidate);
                }
            }
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        for suffix in ["Library/Android/sdk", "Android/Sdk"] {
            let candidate = Path::new(&home).join(suffix);
            if candidate.join("platforms").is_dir() {
                return Ok(candidate);
            }
        }
    }
    bail!("no Android SDK was found; set ANDROID_HOME or configure apps/android/local.properties")
}

fn ensure_android_keystore(
    stack: &Stack,
    alias: &str,
    java_home: &Path,
) -> Result<(PathBuf, String)> {
    let keytool = java_home.join("bin/keytool");
    if !keytool.is_file() {
        bail!("keytool was not found under {}", java_home.display());
    }
    let keys_dir = stack.home.join("keys");
    std::fs::create_dir_all(&keys_dir)?;
    let keystore = keys_dir.join("android.keystore");
    let pass_file = keys_dir.join("android.pass");
    let pass = if let Ok(existing) = std::fs::read_to_string(&pass_file) {
        existing.trim().to_owned()
    } else {
        let secret = hex_secret();
        postgres::write_private(&pass_file, &format!("{secret}\n"))?;
        secret
    };
    if !keystore.exists() {
        let status = Command::new(&keytool)
            .args(["-genkeypair", "-v", "-storetype", "PKCS12", "-keystore"])
            .arg(&keystore)
            .args([
                "-alias",
                alias,
                "-keyalg",
                "RSA",
                "-keysize",
                "2048",
                "-validity",
                "10000",
                "-storepass",
                &pass,
                "-keypass",
                &pass,
                "-dname",
                "CN=App Signing",
            ])
            .status()
            .context("keytool did not run")?;
        if !status.success() {
            bail!("could not generate Android signing keystore");
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&keystore, std::fs::Permissions::from_mode(0o600))?;
        }
    }
    if let Ok(list) = Command::new(&keytool)
        .args(["-list", "-v", "-keystore"])
        .arg(&keystore)
        .args(["-storepass", &pass, "-alias", alias])
        .output()
        && list.status.success()
    {
        let stdout = String::from_utf8_lossy(&list.stdout);
        if let Some(sha) = stdout
            .lines()
            .find(|line| line.trim().starts_with("SHA256:"))
        {
            println!("Android signing key ({alias}): {}", sha.trim());
        }
    }
    Ok((keystore, pass))
}

fn build(stack: &Stack, words: &[String]) -> Result<()> {
    let options = parse_build_options(words)?;
    match options.family {
        Family::Web => {
            let status = Command::new("trunk")
                .args(["build", "--release"])
                .current_dir(stack.root.join("apps/web"))
                .status()
                .context("trunk did not run. Install it with: cargo install trunk --locked")?;
            if !status.success() {
                bail!("the website did not build");
            }
            site::publish(&stack.root, &stack.home, stack.brand()?)?;
            Ok(())
        }
        Family::Android => {
            let brand = stack.brand()?;
            let server = resolve_bind(&stack.root, &options)?;
            let android_dir = stack.root.join("apps/android");
            let java_home = find_java_home()?;
            let sdk = find_android_sdk(&android_dir)?;
            let (keystore, pass) = ensure_android_keystore(stack, &brand.command, &java_home)?;
            let status = Command::new(android_dir.join("gradlew"))
                .args([
                    ":app:assembleRelease",
                    &format!("-Pserver={server}"),
                    &format!("-Pkeystore={}", keystore.display()),
                    &format!("-PkeystorePassword={pass}"),
                    &format!("-PkeyAlias={}", brand.command),
                    &format!("-PkeyPassword={pass}"),
                ])
                .current_dir(&android_dir)
                .env("JAVA_HOME", &java_home)
                .env("ANDROID_HOME", &sdk)
                .status()
                .context("gradlew did not run")?;
            if !status.success() {
                bail!("the Android release build failed");
            }
            println!(
                "Built Android APKs bound to {server} in {}",
                android_dir.join("app/build/outputs/apk/release").display()
            );
            Ok(())
        }
        Family::Apple => {
            let server = resolve_bind(&stack.root, &options)?;
            let apple_dir = stack.root.join("apps/apple");
            let status = Command::new("python3")
                .arg(apple_dir.join("write-brand.py"))
                .env("STREAMS_SERVER", &server)
                .status()
                .context("write-brand.py did not run")?;
            if !status.success() {
                bail!("could not prepare Apple brand and deployment files");
            }
            let status = Command::new(apple_dir.join("build-core.sh"))
                .current_dir(&apple_dir)
                .env("STREAMS_SERVER", &server)
                .status()
                .context("apps/apple/build-core.sh did not run")?;
            if !status.success() {
                bail!("could not build Apple core library");
            }
            println!(
                "Prepared Apple deployment config bound to {server} at {}",
                apple_dir.join("Deployment.xcconfig").display()
            );
            Ok(())
        }
        Family::Desktop => {
            let server = resolve_bind(&stack.root, &options)?;
            // Desktop reads `deployment.json` at runtime when `--server` / `STREAMS_SERVER` is
            // absent, so write it alongside the build-time env.
            address::write_deployment(&stack.root, &server)?;
            let status = Command::new("cargo")
                .args(["build", "--release", "--locked", "-p", "desktop"])
                .current_dir(&stack.root)
                .env("STREAMS_SERVER", &server)
                .status()
                .context("cargo did not build the desktop crate")?;
            if !status.success() {
                bail!("the desktop build failed");
            }
            println!(
                "Built desktop shell bound to {server} (wrote {})",
                stack.root.join("deployment.json").display()
            );
            Ok(())
        }
    }
}

fn help(command: &str) {
    println!(
        "{command} up [--port N] [--public] [--site-address URL]   start everything\n\
         {command} doctor                                            check this install\n\
         {command} backup [FILE]                                     save the database, while stopped\n\
         {command} restore FILE                                      restore the database, while stopped\n\
         {command} build <web|android|apple|desktop> [--server URL]  build and bind a family\n\
         {command} install                                           put this program in bin/"
    );
}

async fn run() -> Result<bool> {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let stack = open_stack()?;
    let (word, rest) = words
        .split_first()
        .map_or(("help", &[][..]), |(word, rest)| (word.as_str(), rest));
    match word {
        "up" => up(&stack, &up_options(rest)?).await?,
        "doctor" => return Ok(doctor(&stack)),
        "backup" => backup_cmd(&stack, rest)?,
        "restore" => restore_cmd(&stack, rest)?,
        "build" => build(&stack, rest)?,
        "install" => install(&stack)?,
        _ => help(&stack.command()),
    }
    Ok(true)
}

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(why) => {
            eprintln!("{why:#}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The whole of `data_set` over a home that is in the state an older version of this program
    /// left behind. The type's own rule is tested in `data.rs`; this is the call path, which is
    /// the half that decided whether a person had to delete two files by hand.
    #[test]
    fn an_install_holding_the_sample_at_the_operators_path_starts_on_a_fresh_sample() {
        let root = find_root().expect("the repository");
        let home = std::env::temp_dir().join(format!("data-set-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("data")).expect("a home");
        let stack = Stack {
            brand: Brand::read_or_say(&root.join("brand.json")),
            programs: root.join("bin"),
            root,
            home: home.clone(),
        };
        // The sample written where the operator's own set is read from, which is what the older
        // version did and what the owner's install had held since 8 November.
        let built = server_catalog::sample::write_sample(&home.join("data"));
        assert_eq!(built, home.join("data/manifest.json"));
        std::fs::write(
            home.join("data/data_key.pem"),
            server_catalog::sample::sample_key_pem(),
        )
        .expect("a key");

        let data = data_set(&stack).expect("the start refused to carry on");

        // It carries on, on the sample, under the sample's own names.
        assert!(data.sample);
        let (folder, key) = data::sample_at(&home);
        assert_eq!(data.manifest, folder.join("manifest.json"));
        assert_eq!(data.key, key);
        assert!(data.key.exists() && data.manifest.exists());
        // And the published key is no longer the trust root of the operator's path.
        assert!(!home.join("data/data_key.pem").exists());
        assert!(home.join("data/data_key.pem.sample").exists());
        assert!(home.join("data/manifest.json.sample").exists());
        // A second start has nothing left to move and still runs.
        assert!(data_set(&stack).expect("a second start").sample);
        std::fs::remove_dir_all(&home).expect("cleaned");
    }

    /// The name of the variable that turns the test below into a port binder.
    const BIND_PORT: &str = "LAUNCHER_TEST_BIND_PORT";

    /// A child process that binds the port it was handed, which is what the database is. With the
    /// variable unset this does nothing, so it costs an ordinary run nothing; the test below runs
    /// this same binary again with it set.
    #[test]
    fn bind_the_port_this_run_was_given() {
        let Ok(asked) = std::env::var(BIND_PORT) else {
            return;
        };
        let port: u16 = asked.parse().expect("a port number");
        let bound = std::net::TcpListener::bind(("127.0.0.1", port));
        assert!(bound.is_ok(), "the child could not bind {port}: {bound:?}");
    }

    /// The same proof as below, against a real other process rather than this one. It is the test
    /// the audit asked for and the one whose absence let the boot breaker through: every proof of
    /// `Ports` was over a type, and what broke was a child being told to bind a number this
    /// program still held.
    #[test]
    fn a_port_a_child_process_is_handed_is_bound_by_it_and_a_held_one_is_not() {
        let mut ports = Ports::default();
        let now = ports.take_and_free().expect("a port to bind now");
        let held = ports.take().expect("a held port");
        let child = |port: u16| {
            Command::new(std::env::current_exe().expect("this test binary"))
                .args(["tests::bind_the_port_this_run_was_given", "--exact"])
                .env(BIND_PORT, port.to_string())
                .output()
                .expect("the child ran")
        };
        assert!(
            child(now).status.success(),
            "a port handed over for a child to bind now was still held by this program"
        );
        assert!(
            !child(held).status.success(),
            "a port this program is holding was free for a child to take, so two children can \
             be handed the same number"
        );
    }

    /// The database is handed a port and binds it at once, so the launcher must not still have it.
    /// Holding it until `release` is what stopped `up` and `backup` starting the database at all.
    #[test]
    fn a_port_for_a_child_that_binds_now_is_let_go_of_and_never_handed_out_twice() {
        let mut ports = Ports::default();
        let held = ports.take().expect("a held port");
        let now = ports.take_and_free().expect("a port to bind now");
        assert_ne!(held, now);
        // What the database does with it, which only works because nothing here holds it.
        let child = std::net::TcpListener::bind(("127.0.0.1", now)).expect("the child binds it");
        drop(child);
        // A port still held here cannot be bound by a child, which is the race this type closes.
        assert!(
            std::net::TcpListener::bind(("127.0.0.1", held)).is_err(),
            "a held port was free for a child to take"
        );
        // And letting one go early does not put its number back in the hat.
        let mut more: Vec<u16> = Vec::new();
        for _ in 0..16 {
            more.push(ports.take().expect("a port"));
        }
        more.push(ports.take_and_free().expect("another port"));
        assert!(!more.contains(&now), "a freed port was handed out twice");
        assert!(!more.contains(&held));
        let mut seen = more.clone();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), more.len(), "two children got the same port");
    }

    #[test]
    fn shipping_server_defaults_to_open_visitor_access_unless_overridden() {
        assert_eq!(
            server_visitor_settings(|_| None),
            [
                ("ACCOUNTS_REQUIRED", String::from("false")),
                ("VISITOR_TIER", String::from("15")),
            ]
        );
        assert_eq!(
            server_visitor_settings(|k| match k {
                "ACCOUNTS_REQUIRED" => Some(String::from("true")),
                "VISITOR_TIER" => Some(String::from("PG")),
                _ => None,
            }),
            [
                ("ACCOUNTS_REQUIRED", String::from("true")),
                ("VISITOR_TIER", String::from("PG")),
            ]
        );
    }

    #[test]
    fn build_options_and_deployment_bind_enforce_device_reachability() {
        let dir = std::env::temp_dir().join(format!("launcher-bind-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        address::write_deployment(&dir, "http://127.0.0.1:8080").unwrap();

        let android = parse_build_options(&[String::from("android")]).unwrap();
        assert!(resolve_bind(&dir, &android).is_err());

        let android_override = parse_build_options(&[
            String::from("android"),
            String::from("--server"),
            String::from("http://192.168.1.40:8080/"),
        ])
        .unwrap();
        assert_eq!(
            resolve_bind(&dir, &android_override).unwrap(),
            "http://192.168.1.40:8080"
        );

        let desktop = parse_build_options(&[String::from("desktop")]).unwrap();
        assert_eq!(
            resolve_bind(&dir, &desktop).unwrap(),
            "http://127.0.0.1:8080"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_drm_settings_a_person_set_reach_the_server_and_no_others() {
        assert!(server_drm_settings(|_| None).is_empty());
        let forwarded = server_drm_settings(|name| match name {
            "DRM_ENABLED" => Some(String::from("false")),
            "DRM_LICENSE_ADDRESS" => Some(String::from("https://drm.example/key")),
            "DRM_TOKEN" => Some(String::from("  ")),
            _ => None,
        });
        assert_eq!(
            forwarded,
            [
                ("DRM_ENABLED", String::from("false")),
                (
                    "DRM_LICENSE_ADDRESS",
                    String::from("https://drm.example/key")
                ),
            ]
        );
    }

    #[test]
    fn discover_packs_separates_video_finders_from_multiple_subtitle_packs() {
        let dir = std::env::temp_dir().join(format!("launcher-packs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let guarded_manifest =
            br#"{"schema_version":1,"security_tier":"guarded","net_guard":true}"#;
        for name in ["beta", "alpha", "subtitles", "subtitles-extra", "unbuilt"] {
            let pack_dir = dir.join(name);
            let bin_dir = pack_dir.join("target/release");
            std::fs::create_dir_all(&bin_dir).unwrap();
            std::fs::write(pack_dir.join(PACK_MANIFEST_FILE), guarded_manifest).unwrap();
            if name != "unbuilt" {
                std::fs::write(bin_dir.join(name), b"bin").unwrap();
            }
        }
        let (video, subtitles) = discover_packs_with_policy(&dir, false);
        let video_names: Vec<&str> = video.iter().map(|(n, _)| n.as_str()).collect();
        let subtitle_names: Vec<&str> = subtitles.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(video_names, vec!["alpha", "beta"]);
        assert_eq!(subtitle_names, vec!["subtitles", "subtitles-extra"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_operator_film_list_needs_no_finder_child() {
        let root =
            std::env::temp_dir().join(format!("launcher-local-films-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let stack = Stack {
            home: root.clone(),
            programs: root.clone(),
            root: root.clone(),
            brand: Err(Refusal::Wrong("unused in this test".into())),
        };
        let films = root.join("films.json");
        let (children, listening) =
            finders(&stack, "test-token", &films, &mut Ports::default()).unwrap();
        assert!(children.is_empty());
        assert!(listening.is_empty());
        assert_eq!(std::fs::read_to_string(films).unwrap(), "[]");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn discover_packs_skips_unverified_and_legacy_packs_unless_opted_in() {
        let dir = std::env::temp_dir().join(format!("launcher-pack-guard-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);

        let cases: &[(&str, Option<&[u8]>)] = &[
            (
                "guarded-video",
                Some(br#"{"schema_version":1,"security_tier":"guarded","net_guard":true}"#),
            ),
            (
                "subtitles-guarded",
                Some(br#"{"schema_version":1,"security_tier":"guarded","net_guard":true}"#),
            ),
            // Legacy unmanifested pack (e.g. packs/sources).
            ("sources", None),
            // Explicit non-guarded tier or net_guard=false.
            (
                "legacy-explicit",
                Some(br#"{"schema_version":1,"security_tier":"legacy","net_guard":false}"#),
            ),
            (
                "net-guard-false",
                Some(br#"{"schema_version":1,"security_tier":"guarded","net_guard":false}"#),
            ),
            // Unsupported schema_version or corrupt JSON.
            (
                "wrong-schema",
                Some(br#"{"schema_version":99,"security_tier":"guarded","net_guard":true}"#),
            ),
            ("corrupt-manifest", Some(b"{not-json")),
        ];

        for (name, manifest) in cases {
            let pack_dir = dir.join(name);
            let bin_dir = pack_dir.join("target/release");
            std::fs::create_dir_all(&bin_dir).unwrap();
            std::fs::write(bin_dir.join(name), b"bin").unwrap();
            if let Some(bytes) = manifest {
                std::fs::write(pack_dir.join(PACK_MANIFEST_FILE), bytes).unwrap();
            }
        }

        // Fail-closed by default: only guarded packs load.
        let (video_default, subs_default) = discover_packs_with_policy(&dir, false);
        assert_eq!(
            video_default
                .iter()
                .map(|(n, _)| n.as_str())
                .collect::<Vec<_>>(),
            vec!["guarded-video"]
        );
        assert_eq!(
            subs_default
                .iter()
                .map(|(n, _)| n.as_str())
                .collect::<Vec<_>>(),
            vec!["subtitles-guarded"]
        );

        // Explicit opt-in loads legacy/unverified packs too.
        let (video_override, subs_override) = discover_packs_with_policy(&dir, true);
        assert_eq!(
            video_override
                .iter()
                .map(|(n, _)| n.as_str())
                .collect::<Vec<_>>(),
            vec![
                "corrupt-manifest",
                "guarded-video",
                "legacy-explicit",
                "net-guard-false",
                "sources",
                "wrong-schema",
            ]
        );
        assert_eq!(
            subs_override
                .iter()
                .map(|(n, _)| n.as_str())
                .collect::<Vec<_>>(),
            vec!["subtitles-guarded"]
        );

        assert!(allow_unverified_packs_from_env(Some("1")));
        assert!(allow_unverified_packs_from_env(Some(" true ")));
        assert!(!allow_unverified_packs_from_env(Some("0")));
        assert!(!allow_unverified_packs_from_env(Some("false")));
        assert!(!allow_unverified_packs_from_env(Some("")));
        assert!(!allow_unverified_packs_from_env(None));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn discover_packs_verifies_binary_sha256_when_declared_in_manifest() {
        let dir = std::env::temp_dir().join(format!("launcher-pack-sha256-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);

        let good_bytes = b"verified-release-binary";
        let good_hex: String = Sha256::digest(good_bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let bad_hex = "0".repeat(64);

        let specs = [
            (
                "pinned-match",
                good_bytes.as_slice(),
                format!(
                    r#"{{"schema_version":1,"security_tier":"guarded","net_guard":true,"binary_sha256":"{}"}}"#,
                    good_hex.to_ascii_uppercase()
                ),
            ),
            (
                "pinned-mismatch",
                b"tampered-binary".as_slice(),
                format!(
                    r#"{{"schema_version":1,"security_tier":"guarded","net_guard":true,"binary_sha256":"{bad_hex}"}}"#,
                ),
            ),
            (
                "pinned-malformed",
                good_bytes.as_slice(),
                r#"{"schema_version":1,"security_tier":"guarded","net_guard":true,"binary_sha256":"not-hex"}"#.to_owned(),
            ),
        ];

        for (name, bin_bytes, manifest) in &specs {
            let pack_dir = dir.join(name);
            let bin_dir = pack_dir.join("target/release");
            std::fs::create_dir_all(&bin_dir).unwrap();
            std::fs::write(bin_dir.join(name), bin_bytes).unwrap();
            std::fs::write(pack_dir.join(PACK_MANIFEST_FILE), manifest).unwrap();
        }

        let (video_default, _) = discover_packs_with_policy(&dir, false);
        assert_eq!(
            video_default
                .iter()
                .map(|(n, _)| n.as_str())
                .collect::<Vec<_>>(),
            vec!["pinned-match"]
        );

        let (video_override, _) = discover_packs_with_policy(&dir, true);
        assert_eq!(
            video_override
                .iter()
                .map(|(n, _)| n.as_str())
                .collect::<Vec<_>>(),
            vec!["pinned-malformed", "pinned-match", "pinned-mismatch"]
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pack_env_forwards_pack_prefix_and_tuning_while_excluding_server_secrets() {
        let all = vec![
            (
                String::from("PACK_SAMPLE_PACK_ENDPOINT"),
                String::from("https://media.example"),
            ),
            (String::from("PACK_SAMPLE_PACK_EMPTY"), String::from("   ")),
            (
                String::from("PACK_OTHER_PACK_SECRET"),
                String::from("other-only"),
            ),
            (
                String::from("DATABASE_URL"),
                String::from("postgres://secret"),
            ),
            (
                String::from("OPERATOR_TOKEN"),
                String::from("operator-secret"),
            ),
            (String::from("DRM_TOKEN"), String::from("drm-secret")),
            (String::from("MAIL_TOKEN"), String::from("mail-secret")),
            (String::from("FINDER_TOKEN"), String::from("finder-secret")),
            (
                String::from("FINDER_URLS"),
                String::from("http://127.0.0.1:9000"),
            ),
            (String::from("FINDER_CACHE_TTL_S"), String::from("120")),
            (String::from("HOME"), String::from("/var/tmp/home")),
        ];
        let lookup = |key: &str| all.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone());
        let env = pack_env(
            "sample-pack",
            Path::new("/var/tmp/stack-home"),
            &[
                ("FINDER_BIND", String::from("127.0.0.1:9100")),
                ("FINDER_SERVICE_TOKEN", String::from("service-token")),
            ],
            lookup,
            &all,
        );
        assert_eq!(
            env.get("FINDER_BIND").map(String::as_str),
            Some("127.0.0.1:9100")
        );
        assert_eq!(
            env.get("FINDER_SERVICE_TOKEN").map(String::as_str),
            Some("service-token")
        );
        assert_eq!(
            env.get("PACK_CONFIG_DIR").map(String::as_str),
            Some("/var/tmp/stack-home/packs/sample-pack")
        );
        assert_eq!(env.get("HOME").map(String::as_str), Some("/var/tmp/home"));
        assert_eq!(
            env.get("FINDER_CACHE_TTL_S").map(String::as_str),
            Some("120")
        );
        assert_eq!(
            env.get("PACK_SAMPLE_PACK_ENDPOINT").map(String::as_str),
            Some("https://media.example")
        );
        for excluded in [
            "PACK_SAMPLE_PACK_EMPTY",
            "PACK_OTHER_PACK_SECRET",
            "DATABASE_URL",
            "OPERATOR_TOKEN",
            "DRM_TOKEN",
            "MAIL_TOKEN",
            "FINDER_TOKEN",
            "FINDER_URLS",
        ] {
            assert!(
                !env.contains_key(excluded),
                "{excluded} must never leak into a pack environment"
            );
        }
    }

    #[test]
    fn install_validates_required_server_and_updates_wasm_atomically() {
        let dir = std::env::temp_dir().join(format!(
            "streams-install-test-{}-{}",
            std::process::id(),
            hex_secret()
        ));
        let bin = dir.join("bin");
        let release = dir.join("target/release");
        let wasm_dir = dir.join("target/wasm32v1-none/wasm");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::create_dir_all(&release).unwrap();
        std::fs::create_dir_all(&wasm_dir).unwrap();

        let installed_launcher = bin.join("streams");
        std::fs::write(&installed_launcher, b"old-launcher").unwrap();
        std::fs::write(bin.join("core.wasm"), b"old-wasm").unwrap();
        let release_launcher = release.join("launcher");
        std::fs::write(&release_launcher, b"new-launcher").unwrap();

        // Missing server must fail before modifying launcher or anything in bin/.
        let err = install_from(
            &bin,
            "streams",
            &installed_launcher,
            &release,
            &release_launcher,
            None,
        )
        .unwrap_err();
        assert!(err.to_string().contains("server binary not found"));
        assert_eq!(std::fs::read(&installed_launcher).unwrap(), b"old-launcher");

        // With server + compiled wasm present, all artifacts including core.wasm update.
        std::fs::write(release.join("server"), b"new-server").unwrap();
        let compiled_wasm = wasm_dir.join("bridge_wasm.wasm");
        std::fs::write(&compiled_wasm, b"new-wasm").unwrap();
        install_from(
            &bin,
            "streams",
            &installed_launcher,
            &release,
            &release_launcher,
            Some(&compiled_wasm),
        )
        .unwrap();
        assert_eq!(std::fs::read(bin.join("server")).unwrap(), b"new-server");
        assert_eq!(std::fs::read(bin.join("core.wasm")).unwrap(), b"new-wasm");
        assert_eq!(std::fs::read(&installed_launcher).unwrap(), b"new-launcher");

        // Identical contents with a newer mtime must not be reported stale.
        assert!(!is_stale_against(
            &release.join("server"),
            &bin.join("server")
        ));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
