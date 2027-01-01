//! The same session gives the same bytes on every side of the boundary: native, through the C host
//! and in a browser from a local file. Native means the kit's own host calling the six functions.
//! Covers H110 H111 H112 H115 H116 H117.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use kit_core::host::{Mode, run};
use kit_core::paths::{cargo, root, target_folder, target_root, workspace};
use kit_core::sessions::{common, scripts};
use kit_core::wasm::{I32, Signature, scan_file, shape};
use serde_json::{Value, json};

/// A ratchet on the raw module, and not a budget. Said plainly on 2026-11-14 after the third
/// time it was hit, because calling it a ceiling has been misleading every time.
///
/// What it is: the size of the last build that was allowed, so the module cannot grow unseen.
/// What it is not: anything derived. It was born in `901b7ac` as the then-current size rounded
/// up to 700_000, deferring to a 400 KB "target" whose only statement anywhere in this tree is a
/// sentence in `platform/bridges/README.md` naming no device, no download budget and no memory
/// limit. It was nudged to 701_000 on 2026-11-13 for an 886-byte play report, which left 46
/// bytes -- a coincidence, not a margin.
///
/// Why it moved again, with the measurement, so the next person does not repeat the search:
/// key delivery (`cc1f607`) cost 5_067 bytes. `twiggy diff` of two unstripped builds attributes
/// every one of them, and the attribution is complete -- the unstripped delta of 10_562 minus
/// the 5_495 of function names that `strip = true` removes is exactly 5_067. Where they went:
///
///   KeySystem                      3_242   64%   a new enum, as `Vec<KeySystem>`
///   CapabilityCard's two fields      897   18%
///   KeyDelivery, map included        329    6%
///   Attempt.bitrate                  284    6%
///   DriverCommand.key                210    4%
///   AttemptKind::Dash                 93    2%
///
/// The lesson is in the first and third rows together, and it is the thing to check before the
/// next addition to the contract: **a field whose type the module already carries is nearly free,
/// and a `Vec<NewType>` costs about 3 KB.** `KeyDelivery`'s `BTreeMap<String, String>` is 329
/// bytes because four other fields already link that codegen; `KeySystem` is 3_242 because a new
/// type in a new container pays for its own visitor, its field visitor, two enum paths and the
/// whole sequence machinery. Measured, not guessed: `Vec<(String, String)>` in place of that map
/// costs 463 bytes MORE, and `key_systems: Vec<String>` would give 3_143 back -- which still
/// leaves the module 1_675 over the old number, so no shape change kept it and the only honest
/// options were to move this or to drop the feature.
///
/// The number below is the measured size of the build that introduced it, with no slack. Zero
/// slack is deliberate: every growth should be a decision somebody wrote down, which is what this
/// comment is.
///
/// 2026-12-01: from 706_003, for 3_839 bytes. DRM comes in with the work of a side worktree
/// (`KeySystem` on a source and `KeyDelivery` on an attempt now reach the core's wire), and the
/// owner decided the feature is wanted, behind a switch. The owner also decided that protobuf
/// replaces JSON before the accounts work; JSON handling was 65% of this module on 2026-11-13, so
/// this number is expected to come down then and should be lowered to what is measured.
///
/// 2026-12-04: from 709_842, for 2_455 bytes (decision 82, D1a). Every http body and kept value is
/// now `contract::Body`, bytes that are a string on the JSON wire, and every body goes through one
/// seam that picks the wire (`core/src/wire.rs`). The JSON-only module grew 4_407 bytes over the
/// build before it; 2_455 of that is past the old number. Looked for first: a second serde_json
/// reader per type (`from_slice` beside `from_str`) was 25_612 and is gone; `Body`'s serializer
/// error path is 146. The rest is spread over the body paths, with no single part to take out. The
/// compressed module stays under `GZIP_CEILING` unchanged (194_249 measured). Expected to come
/// down when JSON leaves the module (D7), and to be lowered then to what is measured.
///
/// 2026-12-04: from 712_297, for 831 bytes (decision 82, D1b). What the core and its offline
/// layer keep moved into `contract::kept`, so one schema keeps it on both wires, and every kept
/// key is named by the handle's wire. The protobuf-only part (reading what an earlier wire kept,
/// once) is behind the `proto` feature or folds away in a JSON-only build; this is the rest. The
/// compressed module stays under `GZIP_CEILING` unchanged (194_266 measured).
/// 2026-12-07: down from 713_128 to 490_268 (-222_860 bytes / -31.3%) after decision 82 D7
/// removed serde_json and the JSON boundary from core, offline, and bridge-wasm (ABI 2).
///
/// 2026-12-28: from 490_268, for 36_515 bytes, the size of features already merged. The owner asked
/// for the failing check to be fixed. Measured with `twiggy diff` at four commits: 487_922 at the
/// ABI 2 merge; 504_303 with subtitle files, playback speed and visitor playback (most of it the
/// subtitle list types and their readers); 526_783 with sign up, recovery, confirming and answering
/// a device in the core (six new actions, about 361 bytes of prost merge loop each). Nothing large
/// is waste. The one part to take out is `split_whitespace` with `join`, about 2_100 bytes.
///
/// 2026-12-29: from 526_783, for 16_280 bytes, for downloads on phones, which the owner asked for.
/// The list itself lives in the offline layer behind its `saved` feature, which this module does
/// not turn on; with the list inside, the module was 589_890. What is left is the contract's new
/// wire types (two actions, an event, an effect and the list on `View`), which every core reads
/// and writes. `twiggy top` names 9_468 bytes of them, the largest 580 (`DownloadView`); the rest
/// is in `Action`, `Event` and `View`, which grew by a branch each. About 1_500 bytes are the drop
/// of the list's unused map, the one part that could still be taken out.
///
/// 2026-12-31: from 543_063, for 4 bytes. Same-worktree comparison against `integrate/speed`
/// (543_063 raw, 156_980 compressed) shows the function section (2,607 bytes) and data section
/// (38,207 bytes) are unchanged and no `CardArt` code or strings are linked into `core.wasm`.
/// Adding `CardArt` to `contract.v1.rs` and `validate.rs` shifted generated validator line numbers
/// and function layout in `contract-proto`, adding 4 bytes to the code section (501,604 to
/// 501,608).
///
/// 2026-12-31: from 543_067, for 128 bytes: a pause while a film is still starting now clears the
/// start deadline and playing again sets it anew, and a client that only keeps downloads starts
/// ready. Both are faults a viewer met, so the bytes stay.
///
/// 2026-12-31: from 543_195, for 2_082 bytes: a switch of profile waits until the server has
/// answered the commands of the profile being left, a batch made during a switch waits for its
/// end, and what the profile before asked for is not kept for the next one. Without it a grown up's
/// queued commands could be written to a Kids profile. It first measured 2_845; three loops over
/// the held requests became one, and one walk over the answers on their way serves sign out too.
///
/// 2026-12-31: from 545_277, for 491 bytes: the answer to a play names the episode that plays, so
/// Play on a series takes one request and not two. The bytes read, check and keep that one field.
///
/// 2027-01-01: from 545_768, for 1_643 bytes: requests on profile routes name the profile they
/// were made for in `client-profile`, a switch with no clear answer or a `conflict` mismatch reads
/// `/v1/profiles` (new optional `active` field) to reconcile before sending queued batches, and
/// sign-out drops an in-flight renewal so a late answer cannot restore the session. Trimming
/// `entered` to take only the profile id and kind saved 126 bytes raw (52 compressed).
///
/// 2027-01-01: from 547_411, for 1_379 bytes: a play ends in the profile it was started in, a press
/// of the viewer is kept or said to have failed, one question asks which profile is in use and is
/// asked again until it is answered, and a picker that waits is opened only on this device. Without
/// it a film's place or a list change could land in another profile or vanish. It first measured
/// 2_065; one walk over the requests serves every question about them and every forgetting.
///
/// 2027-01-01: from 548_790, for 10 bytes: the question which profile is in use goes before a batch
/// after a renewal, and the picker that asks after idle time is still there after a restart.
///
/// 2027-01-01: from 548_800, for 115 bytes: after a restart the picker stays owed until the
/// profiles are known, and their list is asked for until it comes. A key pressed early opened a
/// locked profile without its PIN.
///
/// 2027-01-01: from 548_915, for 23 bytes: that list holds no batch back. While it failed, a
/// change of the viewer waited behind it, and signing out lost it.
const SIZE_CEILING: u64 = 548_938;

/// What a television actually downloads, which nothing measured until 2026-11-14.
///
/// The wasm module binds one consumer, the web and television page. The launcher copies
/// `core.wasm` into `bin/` and the server serves it through a `CompressionLayer`
/// (`server-api/src/site.rs`), so the bytes on the wire are compressed and the raw ratchet above
/// cannot tell anyone whether that got better or worse. `cc1f607` is 5_067 raw bytes and far
/// fewer on the wire; a change that grew the raw module while shrinking the compressed one would
/// have been refused by a ratchet and never noticed by anybody.
///
/// Also a ratchet at today's measurement, for the same reason and with the same honesty: the
/// budget this should be derived from -- a television on a slow connection, a first-paint
/// deadline -- has never been stated, and stating it is the owner's. When it is, this is the
/// number that should carry it, and the raw one above stays only as a growth alarm.
///
/// 2026-12-01: from 193_005, for the DRM wire types written above `SIZE_CEILING`.
/// 2026-12-07: down from 194_324 to 145_607 (-48_717 bytes / -25.1%) after decision 82 D7
/// removed serde_json and the JSON boundary from core, offline, and bridge-wasm (ABI 2).
/// 2026-12-28: from 145_607, for the features written above `SIZE_CEILING`.
/// 2026-12-29: from 153_067, for 1 byte. The module is the same 526_783 bytes; 5 of them differ,
/// the line numbers of panic places in the generated validators, which moved when a title gained
/// its cast and who made it. No code was added.
/// 2026-12-29: from 153_068, for the downloads types written above `SIZE_CEILING`.
/// 2026-12-31: from 156_980, for 4 bytes from the `contract-proto` layout and validator line-number
/// shift written above `SIZE_CEILING`; no `CardArt` code or data reaches `core.wasm`.
/// 2026-12-31: from 156_984, for the two fixes written above `SIZE_CEILING`.
/// 2026-12-31: from 157_020, for 880 bytes, for the switch of profile written above `SIZE_CEILING`.
/// 2026-12-31: from 157_900, for 96 bytes, for the episode of a play written above `SIZE_CEILING`.
/// 2027-01-01: from 157_996, for 784 bytes, for `client-profile`, `ProfileList.active`, profile
/// reconciliation and sign-out refresh drop written above `SIZE_CEILING`.
/// 2027-01-01: from 158_780, for 694 bytes, for the play, the press, the question and the picker
/// written above `SIZE_CEILING`.
/// 2027-01-01: from 159_474, for 17 bytes, for the order and the restart written above it.
/// 2027-01-01: from 159_491, for 47 bytes, for the picker that stays owed.
/// 2027-01-01: from 159_538, for 12 bytes, for the list that holds no batch back.
const GZIP_CEILING: u64 = 159_550;

/// One run of one session: its name, its tape and the bytes the native run wrote.
struct Run {
    name: String,
    tape: String,
    transcript: String,
}

fn runs() -> Vec<Run> {
    let common = common();
    let mut found = Vec::new();
    for script in scripts() {
        for (mode, word) in [(Mode::LayerOff, "off"), (Mode::LayerOn, "on")] {
            let report = run(&script, &common, mode).unwrap();
            found.push(Run {
                name: format!("{}.{word}", script.name),
                tape: report.tape,
                transcript: report.transcript,
            });
        }
    }
    found
}

fn folder(part: &str) -> PathBuf {
    target_folder(&format!("kit-cross/{part}"))
}

fn differ(name: &str, wanted: &str, have: &str) -> Option<String> {
    if wanted == have {
        return None;
    }
    let line = wanted
        .lines()
        .zip(have.lines())
        .position(|(a, b)| a != b)
        .unwrap_or_else(|| wanted.lines().count().min(have.lines().count()));
    Some(format!(
        "{name}: differs at line {line}\n want {}\n have {}",
        wanted.lines().nth(line).unwrap_or("(end)"),
        have.lines().nth(line).unwrap_or("(end)")
    ))
}

/// Build the terminal host into the folder this build writes into, and give back its path. The
/// template takes that folder from `TARGET_DIR`, so the library it links is the one this build
/// just wrote and no fixed `target` name is assumed.
fn terminal() -> PathBuf {
    // Tests run side by side and all want this one file, so it is built once.
    static BUILT: OnceLock<PathBuf> = OnceLock::new();
    BUILT
        .get_or_init(|| {
            let target = target_root();
            let built = Command::new("make")
                .arg("-C")
                .arg(root().join("templates/terminal"))
                .arg(format!("TARGET_DIR={}", target.display()))
                .env("CARGO", cargo())
                .output()
                .expect("make runs");
            assert!(
                built.status.success(),
                "{}\n{}",
                String::from_utf8_lossy(&built.stdout),
                String::from_utf8_lossy(&built.stderr)
            );
            target.join("terminal/terminal")
        })
        .clone()
}

#[test]
fn h110_h112_every_session_gives_the_same_bytes_through_the_c_host() {
    let host = terminal();
    let folder = folder("c");
    let runs = runs();
    assert!(runs.len() >= 168, "only {} runs", runs.len());
    let mut failures = Vec::new();
    for run in &runs {
        let path = folder.join(format!("{}.tape", run.name));
        fs::write(&path, &run.tape).unwrap();
        fs::write(
            folder.join(format!("{}.native.txt", run.name)),
            &run.transcript,
        )
        .unwrap();
        let output = Command::new(&host)
            .arg(&path)
            .output()
            .expect("the host runs");
        if !output.status.success() {
            failures.push(format!(
                "{}: {}",
                run.name,
                String::from_utf8_lossy(&output.stderr)
            ));
            continue;
        }
        let text = String::from_utf8(output.stdout).unwrap();
        fs::write(folder.join(format!("{}.c.txt", run.name)), &text).unwrap();
        failures.extend(differ(&run.name, &run.transcript, &text));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

fn first_tape(part: &str, change: impl Fn(&str) -> String) -> (std::process::Output, Run) {
    let host = terminal();
    let run = runs().into_iter().next().unwrap();
    let path = folder(part).join("changed.tape");
    fs::write(&path, change(&run.tape)).unwrap();
    (Command::new(&host).arg(&path).output().unwrap(), run)
}

#[test]
fn a_tape_that_does_not_fit_what_the_core_asked_stops_the_c_host() {
    let (output, _) = first_tape("no-fit", |tape| {
        tape.replace("\"/v1/hello\"", "\"/v1/other\"")
    });
    assert!(!output.status.success());
    let text = String::from_utf8_lossy(&output.stderr);
    assert!(text.contains("does not fit"), "{text}");
}

#[test]
fn a_changed_clock_changes_the_bytes_so_the_compare_can_fail() {
    let (output, run) = first_tape("clock", |tape| tape.replace("wall 1793", "wall 1794"));
    assert!(output.status.success());
    assert_ne!(String::from_utf8(output.stdout).unwrap(), run.transcript);
}

fn linked_module(extra: &[&str], target_dir: &Path) -> PathBuf {
    let built = Command::new(cargo())
        .args(extra)
        .args(["build", "--locked", "--offline", "--profile", "wasm"])
        .args(["-p", "bridge-wasm", "--target", "wasm32v1-none"])
        .arg("--manifest-path")
        .arg(workspace().join("Cargo.toml"))
        .arg("--target-dir")
        .arg(target_dir)
        .output()
        .expect("cargo build runs");
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    target_dir.join("wasm32v1-none/wasm/bridge_wasm.wasm")
}

#[test]
fn the_kit_finds_the_folder_this_build_writes_into() {
    let target = target_root();
    let exe = std::env::current_exe().unwrap();
    assert!(target.is_dir(), "{} is no folder", target.display());
    assert!(
        exe.starts_with(&target),
        "{} is not inside {}",
        exe.display(),
        target.display()
    );
    assert!(folder("c").starts_with(&target));
}

#[test]
fn h110_h115_h117_the_linked_module_shows_six_functions_of_i32_and_imports_nothing() {
    let bytes = fs::read(linked_module(&[], &target_root())).unwrap();
    let shape = shape(&bytes).unwrap();
    assert_eq!(shape.imports, 0);
    assert_eq!(shape.others, ["memory"]);
    let i32s = |count: usize| vec![I32; count];
    let want: BTreeMap<String, Signature> = [
        ("core_abi", 0, 1),
        ("core_alloc", 1, 1),
        ("core_close", 1, 0),
        ("core_free", 2, 0),
        ("core_open", 2, 1),
        ("core_step", 5, 1),
    ]
    .into_iter()
    .map(|(name, params, results)| (name.to_string(), (i32s(params), i32s(results))))
    .collect();
    assert_eq!(shape.functions, want);
}

#[test]
fn the_shape_reader_sees_an_import_and_an_i64() {
    let module = |sections: &[&[u8]]| {
        let mut bytes = b"\0asm\x01\0\0\0".to_vec();
        for section in sections {
            bytes.extend(*section);
        }
        bytes
    };
    let kinds: &[u8] = &[1, 5, 1, 0x60, 1, 0x7e, 0];
    let functions: &[u8] = &[3, 2, 1, 0];
    let export: &[u8] = &[7, 5, 1, 1, b'f', 0, 0];
    let body: &[u8] = &[10, 4, 1, 2, 0, 0x0b];
    let found = shape(&module(&[kinds, functions, export, body])).unwrap();
    assert_eq!(found.functions["f"], (vec![0x7e], Vec::new()));
    let import: &[u8] = &[2, 7, 1, 1, b'a', 1, b'b', 0, 0];
    assert_eq!(shape(&module(&[kinds, import])).unwrap().imports, 1);
    assert!(
        shape(b"\0asm\x0d\0\x01\0").is_err(),
        "a component is no module"
    );
}

#[test]
fn h115_the_linked_module_runs_on_the_first_version_of_the_format() {
    let bytes = fs::read(linked_module(&[], &target_root())).unwrap();
    let mut found = BTreeSet::new();
    scan_file(&bytes, &mut found).unwrap();
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn h115_the_feature_list_of_the_linked_module_shows_mutable_globals_only() {
    let extra = ["--config", "profile.wasm.strip=false"];
    let bytes = fs::read(linked_module(&extra, &target_folder("kit-unstripped"))).unwrap();
    let mut found = BTreeSet::new();
    scan_file(&bytes, &mut found).unwrap();
    let want: BTreeSet<String> = ["mutable-globals".to_string()].into();
    assert_eq!(found, want);
}

#[test]
fn the_linked_module_stays_under_its_ceiling() {
    let size = fs::metadata(linked_module(&[], &target_root()))
        .unwrap()
        .len();
    assert!(size <= SIZE_CEILING, "core.wasm is {size} bytes");
}

/// The compressed size, because that is what is served and nothing held it.
///
/// `gzip` rather than a crate: this file already shells out to `cargo`, and a dependency added to
/// measure a number is a dependency the shipped core would carry in its lock file for nothing.
/// The server compresses with brotli where a client asks for it, which is smaller again -- gzip
/// is the floor of what a television pays, and a floor that moves is the signal wanted here.
#[test]
fn the_served_module_stays_under_its_compressed_ceiling() {
    let module = linked_module(&[], &target_root());
    let raw_len = fs::metadata(&module).expect("the linked module").len();
    // The module goes to gzip as a path, not through its stdin. Writing 700 KB to a pipe before
    // reading the 190 KB that comes back deadlocks: gzip blocks on a full stdout and stops
    // reading, and this side blocks on a full stdin. It hung for nine minutes on 2026-11-19.
    let done = Command::new("gzip")
        .args(["-9", "-c"])
        .arg(&module)
        .output()
        .expect("gzip runs: it is on every machine this project builds on");
    assert!(done.status.success(), "gzip refused the module");
    let size = done.stdout.len() as u64;
    assert!(
        size <= GZIP_CEILING,
        "core.wasm is {size} bytes compressed, which is what a television downloads \
         ({raw_len} bytes raw)"
    );
}

#[test]
fn h111_no_binding_generator_reaches_a_bridge() {
    let output = Command::new(cargo())
        .args(["tree", "--locked", "--offline", "--edges", "normal"])
        .args(["--prefix", "none", "--format", "{p}", "--manifest-path"])
        .arg(workspace().join("Cargo.toml"))
        .args(["-p", "bridge-c", "-p", "bridge-wasm"])
        .output()
        .expect("cargo tree runs");
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    let names: BTreeSet<&str> = text
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .collect();
    let allowed = [
        "anyhow",
        "bridge-c",
        "bridge-wasm",
        "bytes",
        "contract",
        "contract-proto",
        "core",
        "either",
        "itertools",
        "offline",
        "proc-macro2",
        "prost",
        "prost-derive",
        "quote",
        "serde",
        "serde_core",
        "serde_derive",
        "syn",
        "unicode-ident",
    ];
    let extra: Vec<&&str> = names
        .iter()
        .filter(|name| !allowed.contains(*name))
        .collect();
    assert!(extra.is_empty(), "{extra:?}");
    assert!(!names.contains("serde_json"), "serde_json reached a bridge");
    assert!(names.contains("bridge-wasm"));
    let loader = fs::read_to_string(root().join("bridges/ts/core.ts")).unwrap();
    assert!(!loader.lines().any(|line| line.starts_with("import")));
}

#[test]
fn h116_the_toolchain_is_pinned_to_one_exact_version() {
    let text = fs::read_to_string(workspace().join("rust-toolchain.toml")).unwrap();
    let line = text
        .lines()
        .find(|line| line.starts_with("channel"))
        .unwrap();
    let version = line.split('"').nth(1).unwrap();
    let parts: Vec<&str> = version.split('.').collect();
    assert_eq!(parts.len(), 3, "{version}");
    assert!(
        parts.iter().all(|part| part.parse::<u32>().is_ok()),
        "{version}"
    );
}

fn base64(bytes: &[u8]) -> String {
    const WORDS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::with_capacity(bytes.len() / 3 * 4 + 4);
    for part in bytes.chunks(3) {
        let group = u32::from(part[0]) << 16
            | u32::from(*part.get(1).unwrap_or(&0)) << 8
            | u32::from(*part.get(2).unwrap_or(&0));
        for at in 0..4 {
            if at <= part.len() {
                text.push(char::from(WORDS[(group >> (18 - at * 6)) as usize & 63]));
            } else {
                text.push('=');
            }
        }
    }
    text
}

fn from_hex(text: &str) -> Vec<u8> {
    text.as_bytes()
        .chunks(2)
        .map(|pair| {
            let pair = std::str::from_utf8(pair).unwrap();
            u8::from_str_radix(pair, 16).unwrap()
        })
        .collect()
}

fn compiled_scripts(compiler: &str, out: &Path) -> (String, String) {
    let no_ambient_types = out.join("types");
    fs::create_dir_all(&no_ambient_types).unwrap();
    let done = Command::new(compiler)
        .args(["--strict", "--target", "es2017", "--lib", "es2017,dom"])
        .args(["--module", "esnext", "--moduleResolution", "bundler"])
        .arg("--typeRoots")
        .arg(&no_ambient_types)
        .args(["--rootDir", "."])
        .arg("--outDir")
        .arg(out)
        .args(["bridges/ts/core.ts", "kit/core/browser/player.ts"])
        .current_dir(root())
        .output()
        .expect("the compiler runs");
    assert!(
        done.status.success(),
        "{}",
        String::from_utf8_lossy(&done.stdout)
    );
    (
        fs::read_to_string(out.join("bridges/ts/core.js")).unwrap(),
        fs::read_to_string(out.join("kit/core/browser/player.js")).unwrap(),
    )
}

/// Run the page in the browser and give back what it wrote.
fn browser_run(browser: &str, page: &Path, work: &Path) -> Value {
    let dump = work.join("dom.html");
    let mut child = Command::new(browser)
        .args(["--headless=new", "--disable-gpu", "--no-first-run"])
        .args(["--no-default-browser-check", "--disable-extensions"])
        .args(["--disable-sync", "--disable-background-networking"])
        .arg("--host-resolver-rules=MAP * ~NOTFOUND")
        .arg(format!(
            "--user-data-dir={}",
            work.join("profile").display()
        ))
        .args(["--virtual-time-budget=600000", "--dump-dom"])
        .arg(format!("file://{}", page.display()))
        .stdout(File::create(&dump).unwrap())
        .stderr(Stdio::null())
        .spawn()
        .expect("the browser starts");
    let limit = Instant::now() + Duration::from_secs(300);
    while child.try_wait().unwrap().is_none() {
        assert!(Instant::now() < limit, "the browser did not finish");
        std::thread::sleep(Duration::from_millis(100));
    }
    let text = fs::read_to_string(&dump).unwrap();
    let start = text
        .find("<pre id=\"result\">")
        .expect("the page has a result")
        + 17;
    let end = start + text[start..].find("</pre>").unwrap();
    assert!(end > start, "the page wrote no result");
    serde_json::from_slice(&from_hex(&text[start..end])).unwrap()
}

#[test]
#[ignore = "needs KIT_BROWSER, a browser binary, and TSC, a TypeScript compiler"]
fn h115_every_session_gives_the_same_bytes_in_a_headless_browser_from_a_local_file() {
    let browser = std::env::var("KIT_BROWSER").expect("KIT_BROWSER names a browser binary");
    let compiler = std::env::var("TSC").expect("TSC names a TypeScript compiler");
    let work = folder("browser");
    let (core, player) = compiled_scripts(&compiler, &work.join("scripts"));
    let wasm = fs::read(linked_module(&[], &target_root())).unwrap();
    fs::write(work.join("core.wasm"), &wasm).unwrap();
    let runs = runs();
    let tapes: BTreeMap<&str, &str> = runs
        .iter()
        .map(|run| (run.name.as_str(), run.tape.as_str()))
        .collect();
    let tapes = serde_json::to_string(&tapes)
        .unwrap()
        .replace('<', "\\u003c");
    let config_typed: contract::core_msg::CoreConfig =
        serde_json::from_value(common().config).unwrap();
    let config_bytes = contract_proto::convert::ProtoWire::encode_proto(&config_typed).unwrap();
    let config_hex: String = config_bytes.iter().map(|b| format!("{b:02x}")).collect();
    let step_typed: contract::core_msg::CoreIn = serde_json::from_value(json!({
        "contract": "2026-11-05", "events": [], "mono_ms": 0, "now_ms": 1000, "type": "core_in",
    }))
    .unwrap();
    let step_bytes = contract_proto::convert::ProtoWire::encode_proto(&step_typed).unwrap();
    let step_hex: String = step_bytes.iter().map(|b| format!("{b:02x}")).collect();
    let template = fs::read_to_string(root().join("kit/core/browser/page.html")).unwrap();
    let page = template
        .replace("/*TAPES*/", &tapes)
        .replace("/*CORE*/", &core)
        .replace("/*PLAYER*/", &player)
        .replace("/*CONFIG*/", &json!(config_hex).to_string())
        .replace("/*STEP*/", &json!(step_hex).to_string())
        .replace("/*WASM*/", &base64(&wasm));
    let path = work.join("page.html");
    fs::write(&path, page).unwrap();
    let answer = browser_run(&browser, &path.canonicalize().unwrap(), &work);
    assert!(answer["error"].is_null(), "{}", answer["error"]);
    let mut failures = Vec::new();
    for run in &runs {
        let hex = answer["runs"][&run.name].as_str().expect("a run per tape");
        let text = String::from_utf8(from_hex(hex)).unwrap();
        fs::write(work.join(format!("{}.browser.txt", run.name)), &text).unwrap();
        failures.extend(differ(&run.name, &run.transcript, &text));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
    let stats = &answer["stats"];
    let mut failed = String::new();
    for (name, held) in stats["checks"].as_object().unwrap() {
        if held != &json!(true) {
            let _ = writeln!(failed, "{name}");
        }
    }
    assert!(failed.is_empty(), "{failed}");
    println!("{stats:#}");
}
