//! Keeps each program running. A program that exits is started again after a growing wait, and
//! everything stops together.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use tokio::process::{Child, Command};

const FIRST_WAIT: Duration = Duration::from_secs(1);
const LONGEST_WAIT: Duration = Duration::from_secs(30);
/// Running this long counts as healthy, so the next failure waits the shortest time again.
const STEADY: Duration = Duration::from_secs(60);
/// Failures in a row, none of which ran steadily, before a program is left stopped. A program that
/// cannot take its port never runs steadily, and without this it restarted into a log file for as
/// long as the service was up with nothing on the screen saying so.
const FAILURES_TO_GIVE_UP: u32 = 5;

/// One program to keep running.
#[derive(Clone, Debug)]
pub struct Program {
    pub name: String,
    pub path: PathBuf,
    pub env: BTreeMap<String, String>,
    pub log: PathBuf,
}

impl Program {
    fn spawn(&self) -> Result<Child> {
        if let Some(folder) = self.log.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let log = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.log)?;
        Command::new(&self.path)
            .env_clear()
            .envs(&self.env)
            .stdin(Stdio::null())
            .stdout(log.try_clone()?)
            .stderr(log)
            .kill_on_drop(true)
            .spawn()
            .with_context(|| format!("{} did not start", self.path.display()))
    }
}

/// The next wait, doubling up to the longest.
#[must_use]
pub fn next_wait(wait: Duration, ran_for: Duration) -> Duration {
    if ran_for >= STEADY {
        FIRST_WAIT
    } else {
        (wait * 2).min(LONGEST_WAIT)
    }
}

/// Failures in a row with nothing steady between them, and whether that is now enough to leave
/// the program stopped. A program that cannot take its port fails the same way every time, so
/// trying for ever only hides it.
#[must_use]
pub fn give_up(failures: u32, ran_for: Duration) -> (u32, bool) {
    let failures = if ran_for >= STEADY { 0 } else { failures + 1 };
    (failures, failures >= FAILURES_TO_GIVE_UP)
}

/// Run one program for as long as this future lives, or until it has failed to run enough times
/// that something is wrong with it rather than with this moment.
pub async fn keep(program: Program) {
    let mut wait = FIRST_WAIT;
    let mut failures = 0;
    loop {
        let began = Instant::now();
        match program.spawn() {
            Ok(mut child) => {
                let ended = child.wait().await;
                eprintln!(
                    "{} stopped ({:?}), see {}",
                    program.name,
                    ended.ok().and_then(|status| status.code()),
                    program.log.display()
                );
            }
            Err(why) => eprintln!("{why:#}"),
        }
        let ran_for = began.elapsed();
        let stop;
        (failures, stop) = give_up(failures, ran_for);
        if stop {
            eprintln!(
                "PROBLEM {} stopped {failures} times without staying up, so it is left stopped",
                program.name
            );
            eprintln!("See {}", program.log.display());
            return;
        }
        wait = next_wait(wait, ran_for);
        tokio::time::sleep(wait).await;
    }
}

/// Kind of pack binary checked on startup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackKind {
    /// Video source finder speaking ABI-2 protobuf (`application/x-protobuf`, `Finder-Protocol: 2`).
    VideoFinder,
    /// Subtitle pack speaking JSON search + raw VTT/SRT file (`application/json`, `Subtitle-Protocol: 1`).
    SubtitlePack,
}

/// Outcome of probing a pack's `/v1/health` endpoint on startup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PackHealth {
    Ready,
    Unreachable,
    Incompatible(String),
}

const PROTOBUF_MEDIA: &str = "application/x-protobuf";
const JSON_MEDIA: &str = "application/json";
const EXPECTED_FINDER_PROTOCOL: &str = "2";
const EXPECTED_SUBTITLE_PROTOCOL: &str = "1";

fn base_media_type(raw: Option<&str>) -> &str {
    raw.and_then(|v| v.split(';').next())
        .map(str::trim)
        .unwrap_or("")
}

fn read_varint(bytes: &[u8], pos: &mut usize) -> Option<u64> {
    let mut out = 0u64;
    let mut shift = 0u32;
    while *pos < bytes.len() && shift < 64 {
        let byte = bytes[*pos];
        *pos += 1;
        out |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Some(out);
        }
        shift += 7;
    }
    None
}

/// Validate protobuf wire framing of `FinderHealth` (fields: 1 = string `build`, 2 = enum `state`,
/// 3 = repeated message `slots`) without pulling `prost`/`contract` into the launcher crate.
fn is_valid_finder_health_proto(body: &[u8]) -> bool {
    if body.is_empty() {
        return false;
    }
    let mut pos = 0usize;
    let mut saw_health_field = false;
    while pos < body.len() {
        let Some(tag) = read_varint(body, &mut pos) else {
            return false;
        };
        let field = tag >> 3;
        let wire = tag & 0x7;
        if field == 0 {
            return false;
        }
        match wire {
            0 => {
                if read_varint(body, &mut pos).is_none() {
                    return false;
                }
                if field == 2 {
                    saw_health_field = true;
                }
            }
            1 => {
                if pos.checked_add(8).is_none_or(|end| end > body.len()) {
                    return false;
                }
                pos += 8;
            }
            2 => {
                let Some(len) = read_varint(body, &mut pos).and_then(|n| usize::try_from(n).ok())
                else {
                    return false;
                };
                let Some(end) = pos.checked_add(len).filter(|&end| end <= body.len()) else {
                    return false;
                };
                if field == 1 {
                    if std::str::from_utf8(&body[pos..end]).is_err() {
                        return false;
                    }
                    saw_health_field = true;
                }
                pos = end;
            }
            5 => {
                if pos.checked_add(4).is_none_or(|end| end > body.len()) {
                    return false;
                }
                pos += 4;
            }
            _ => return false,
        }
    }
    saw_health_field
}

/// Verify that a pack's `/v1/health` response matches the wire protocol the server requires.
#[must_use]
pub fn inspect_pack_health(
    kind: PackKind,
    content_type: Option<&str>,
    protocol_header: Option<&str>,
    body: &[u8],
) -> PackHealth {
    let media = base_media_type(content_type);
    let trimmed = body.iter().copied().find(|b| !b.is_ascii_whitespace());
    match kind {
        PackKind::VideoFinder => {
            if media.eq_ignore_ascii_case(JSON_MEDIA) || trimmed == Some(b'{') {
                return PackHealth::Incompatible(String::from(
                    "speaks legacy JSON instead of ABI-2 protobuf (rebuild and re-attest this pack against the current finder-service)",
                ));
            }
            if !media.eq_ignore_ascii_case(PROTOBUF_MEDIA) {
                return PackHealth::Incompatible(format!(
                    "answered Content-Type {media:?} instead of {PROTOBUF_MEDIA}"
                ));
            }
            if let Some(version) = protocol_header.map(str::trim).filter(|v| !v.is_empty())
                && version != EXPECTED_FINDER_PROTOCOL
            {
                return PackHealth::Incompatible(format!(
                    "answered Finder-Protocol {version:?}, expected {EXPECTED_FINDER_PROTOCOL}"
                ));
            }
            if !is_valid_finder_health_proto(body) {
                return PackHealth::Incompatible(String::from(
                    "returned a malformed or non-FinderHealth protobuf body",
                ));
            }
            PackHealth::Ready
        }
        PackKind::SubtitlePack => {
            if !media.eq_ignore_ascii_case(JSON_MEDIA) {
                return PackHealth::Incompatible(format!(
                    "answered Content-Type {media:?} instead of {JSON_MEDIA}"
                ));
            }
            if let Some(version) = protocol_header.map(str::trim).filter(|v| !v.is_empty())
                && version != EXPECTED_SUBTITLE_PROTOCOL
            {
                return PackHealth::Incompatible(format!(
                    "answered Subtitle-Protocol {version:?}, expected {EXPECTED_SUBTITLE_PROTOCOL}"
                ));
            }
            if serde_json::from_slice::<serde_json::Value>(body)
                .ok()
                .is_none_or(|v| !v.is_object())
            {
                return PackHealth::Incompatible(String::from(
                    "returned a non-object JSON health body",
                ));
            }
            PackHealth::Ready
        }
    }
}

/// Probe a pack's `/v1/health` endpoint until it answers, verifying protocol compatibility within
/// a bounded per-request deadline.
pub async fn check_pack_health(url: &str, kind: PackKind, within: Duration) -> PackHealth {
    let began = Instant::now();
    let header_name = match kind {
        PackKind::VideoFinder => "finder-protocol",
        PackKind::SubtitlePack => "subtitle-protocol",
    };
    while let Some(remaining) = within.checked_sub(began.elapsed()) {
        if remaining.is_zero() {
            break;
        }
        let per_request = remaining.min(Duration::from_secs(2));
        let Ok(client) = reqwest::Client::builder().timeout(per_request).build() else {
            return PackHealth::Unreachable;
        };
        if let Ok(answer) = client.get(url).send().await
            && answer.status().is_success()
        {
            let content_type = answer
                .headers()
                .get(reqwest::header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned);
            let protocol = answer
                .headers()
                .get(header_name)
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned);
            let body = answer.bytes().await.unwrap_or_default();
            return inspect_pack_health(kind, content_type.as_deref(), protocol.as_deref(), &body);
        }
        let Some(left) = within.checked_sub(began.elapsed()) else {
            break;
        };
        tokio::time::sleep(left.min(Duration::from_millis(200))).await;
    }
    PackHealth::Unreachable
}

/// True once this address answers within a bounded per-request deadline.
pub async fn answers(url: &str, within: Duration) -> bool {
    let began = Instant::now();
    while let Some(remaining) = within.checked_sub(began.elapsed()) {
        if remaining.is_zero() {
            break;
        }
        let per_request = remaining.min(Duration::from_secs(2));
        let Ok(client) = reqwest::Client::builder().timeout(per_request).build() else {
            return false;
        };
        if let Ok(answer) = client.get(url).send().await
            && answer.status().is_success()
        {
            return true;
        }
        let Some(left) = within.checked_sub(began.elapsed()) else {
            break;
        };
        tokio::time::sleep(left.min(Duration::from_millis(200))).await;
    }
    false
}

/// A log path inside the home folder.
#[must_use]
pub fn log_path(home: &Path, name: &str) -> PathBuf {
    home.join("logs").join(format!("{name}.log"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wait_doubles_and_stops_growing() {
        let quick = Duration::from_secs(1);
        assert_eq!(next_wait(FIRST_WAIT, quick), Duration::from_secs(2));
        assert_eq!(next_wait(Duration::from_secs(20), quick), LONGEST_WAIT);
        assert_eq!(next_wait(LONGEST_WAIT, quick), LONGEST_WAIT);
    }

    #[test]
    fn a_program_that_ran_a_while_starts_from_the_shortest_wait() {
        assert_eq!(next_wait(LONGEST_WAIT, STEADY), FIRST_WAIT);
    }

    #[test]
    fn a_program_that_never_stays_up_is_given_up_on() {
        let quick = Duration::from_secs(1);
        let mut failures = 0;
        for _ in 1..FAILURES_TO_GIVE_UP {
            let stop;
            (failures, stop) = give_up(failures, quick);
            assert!(!stop, "{failures} is not yet enough");
        }
        assert_eq!(give_up(failures, quick), (FAILURES_TO_GIVE_UP, true));
        // One steady run clears the record, so a program that works is kept for ever.
        assert_eq!(give_up(FAILURES_TO_GIVE_UP - 1, STEADY), (0, false));
    }

    #[tokio::test(start_paused = true)]
    async fn a_program_that_cannot_run_is_left_stopped_rather_than_restarted_for_ever() {
        let folder = std::env::temp_dir().join(format!("keep-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let program = Program {
            name: String::from("missing"),
            path: folder.join("there-is-no-such-program"),
            env: BTreeMap::new(),
            log: folder.join("missing.log"),
        };
        // The future ends. Without the bound it never would, and this test would hang.
        keep(program).await;
        std::fs::remove_dir_all(&folder).expect("cleaned");
    }

    #[test]
    fn video_finder_health_rejects_legacy_json_and_wrong_protocol_version() {
        let legacy = inspect_pack_health(
            PackKind::VideoFinder,
            Some("application/json"),
            None,
            br#"{"build":"dev","state":"ready","slots":[]}"#,
        );
        assert!(
            matches!(legacy, PackHealth::Incompatible(ref why) if why.contains("legacy JSON")),
            "expected legacy JSON rejection, got {legacy:?}"
        );

        let wrong_proto = inspect_pack_health(
            PackKind::VideoFinder,
            Some("application/x-protobuf"),
            Some("1"),
            b"\x0a\x03dev",
        );
        assert!(
            matches!(wrong_proto, PackHealth::Incompatible(ref why) if why.contains("Finder-Protocol")),
            "expected protocol mismatch, got {wrong_proto:?}"
        );

        let ok_v2 = inspect_pack_health(
            PackKind::VideoFinder,
            Some("application/x-protobuf"),
            Some("2"),
            b"\x0a\x03dev",
        );
        assert_eq!(ok_v2, PackHealth::Ready);

        // Pre-header ABI-2 protobuf binaries stay accepted as long as they speak valid FinderHealth protobuf.
        let ok_pre_header = inspect_pack_health(
            PackKind::VideoFinder,
            Some("application/x-protobuf"),
            None,
            b"\x0a\x03dev",
        );
        assert_eq!(ok_pre_header, PackHealth::Ready);

        // Garbage bytes claiming protobuf Content-Type must be rejected.
        let garbage = inspect_pack_health(
            PackKind::VideoFinder,
            Some("application/x-protobuf"),
            Some("2"),
            b"not-valid-protobuf",
        );
        assert!(
            matches!(garbage, PackHealth::Incompatible(ref why) if why.contains("malformed")),
            "expected malformed protobuf rejection, got {garbage:?}"
        );
    }

    #[tokio::test]
    async fn check_pack_health_enforces_bounded_timeout_and_validates_live_http() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        // 1. Stalled TCP server that accepts and never replies must return Unreachable within deadline.
        let stalled = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let stalled_addr = stalled.local_addr().expect("addr");
        let stall_task = tokio::spawn(async move {
            if let Ok((_sock, _)) = stalled.accept().await {
                tokio::time::sleep(Duration::from_secs(5)).await;
            }
        });
        let start = Instant::now();
        let res = check_pack_health(
            &format!("http://{stalled_addr}/v1/health"),
            PackKind::VideoFinder,
            Duration::from_millis(350),
        )
        .await;
        assert_eq!(res, PackHealth::Unreachable);
        assert!(
            start.elapsed() < Duration::from_secs(2),
            "check_pack_health exceeded bounded deadline: {:?}",
            start.elapsed()
        );
        stall_task.abort();

        // 2. Live HTTP server replying with valid FinderHealth protobuf + Finder-Protocol: 2 -> Ready.
        let ok_listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let ok_addr = ok_listener.local_addr().expect("addr");
        let ok_task = tokio::spawn(async move {
            if let Ok((mut sock, _)) = ok_listener.accept().await {
                let mut buf = [0u8; 512];
                let _ = sock.read(&mut buf).await;
                let body = b"\x0a\x03dev\x10\x01";
                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/x-protobuf\r\nFinder-Protocol: 2\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = sock.write_all(header.as_bytes()).await;
                let _ = sock.write_all(body).await;
            }
        });
        let ok = check_pack_health(
            &format!("http://{ok_addr}/v1/health"),
            PackKind::VideoFinder,
            Duration::from_secs(2),
        )
        .await;
        assert_eq!(ok, PackHealth::Ready);
        let _ = ok_task.await;
    }

    #[test]
    fn subtitle_pack_health_requires_json_and_matching_protocol() {
        let ok = inspect_pack_health(
            PackKind::SubtitlePack,
            Some("application/json; charset=utf-8"),
            Some("1"),
            br#"{"build":"dev","state":"ready","slots":[]}"#,
        );
        assert_eq!(ok, PackHealth::Ready);

        let bad_media = inspect_pack_health(
            PackKind::SubtitlePack,
            Some("application/x-protobuf"),
            Some("1"),
            b"\x0a\x03dev",
        );
        assert!(matches!(bad_media, PackHealth::Incompatible(_)));

        let bad_version = inspect_pack_health(
            PackKind::SubtitlePack,
            Some("application/json"),
            Some("2"),
            br#"{"build":"dev","state":"ready","slots":[]}"#,
        );
        assert!(matches!(bad_version, PackHealth::Incompatible(_)));
    }
}
