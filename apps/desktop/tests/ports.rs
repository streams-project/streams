//! The three ports a desktop really fills: the files behind secrets and the store, and a real
//! request over a real socket. Nothing here is mocked at the socket.

use std::collections::BTreeMap;
use std::io::{Read as _, Write as _};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::time::Duration;

use contract::core_msg::{HttpMethod, NoAnswerReason};
use contract::driver::DriverCommand;
use desktop::{
    Answer, Call, FileSecrets, FileStore, HttpNetwork, Network, NoPlayer, PLAYER_BIN_ENV, Player,
    PlayerBackend, Secrets, Store, SubprocessPlayer,
};

/// How long a test waits for a player it has just written to say something. The system checks each
/// new program before its first run, one after the other, which takes seconds when several tests
/// start together on a busy machine. A test that passes never waits this long.
const PATIENCE: Duration = Duration::from_secs(30);

/// A folder of this test's own, under the target folder so a run leaves nothing behind elsewhere.
fn folder(name: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).expect("a folder for this test");
    path
}

#[test]
fn a_secret_goes_in_comes_back_and_goes() {
    let secrets = FileSecrets::new(folder("secrets-round-trip"));
    assert_eq!(secrets.get("session"), None);
    assert!(secrets.put("session", br#"{"kept":true}"#));
    assert_eq!(
        secrets.get("session").as_deref(),
        Some(&br#"{"kept":true}"#[..])
    );
    assert!(secrets.put("session", b"second"));
    assert_eq!(secrets.get("session").as_deref(), Some(&b"second"[..]));
    secrets.delete("session");
    assert_eq!(secrets.get("session"), None);
    // Deleting what is not there is not a fault: the core drops a secret it never wrote.
    secrets.delete("session");
}

#[cfg(unix)]
#[test]
fn a_secret_file_is_the_owners_alone() {
    use std::os::unix::fs::PermissionsExt as _;

    let at = folder("secrets-rights");
    let secrets = FileSecrets::new(&at);
    assert!(secrets.put("device", b"key"));
    let only = std::fs::read_dir(&at)
        .expect("the folder")
        .filter_map(Result::ok)
        .next()
        .expect("one file");
    let mode = only.metadata().expect("its rights").permissions().mode();
    assert_eq!(mode & 0o777, 0o600, "mode was {:o}", mode & 0o777);
}

#[test]
fn a_refused_folder_is_said_to_be_refused_rather_than_pretended() {
    // A file where the folder should be: nothing can be written under it on any system.
    let at = folder("secrets-refused");
    let blocked = at.join("wall");
    std::fs::write(&blocked, "").expect("a file in the way");
    let secrets = FileSecrets::new(blocked.join("secrets"));
    assert!(!secrets.put("session", b"token"));
    assert_eq!(secrets.get("session"), None);
}

#[test]
fn the_store_lists_the_layers_own_keys_in_order_and_nothing_else() {
    let at = folder("store-keys");
    let store = FileStore::new(&at);
    for key in [
        "q/0000000000000002",
        "q/0000000000000001",
        "index",
        "c/0000000000000001",
    ] {
        assert!(store.put(key, key.as_bytes()), "{key} was refused");
    }
    // A file this host did not write, which must never come back as a key.
    std::fs::write(at.join("notes.txt"), "stray").expect("a stray file");
    assert_eq!(
        store.keys("q/"),
        vec![
            String::from("q/0000000000000001"),
            String::from("q/0000000000000002")
        ]
    );
    assert_eq!(store.keys("index"), vec![String::from("index")]);
    assert_eq!(store.get("index").as_deref(), Some(&b"index"[..]));
    store.delete("index");
    assert_eq!(store.get("index"), None);
    assert!(store.keys("").contains(&String::from("c/0000000000000001")));
    assert!(!store.keys("").contains(&String::from("notes.txt")));
}

#[test]
fn a_store_with_no_folder_lists_nothing_and_reads_nothing() {
    let store = FileStore::new(folder("store-empty").join("never-made"));
    assert_eq!(store.keys("q/"), Vec::<String>::new());
    assert_eq!(store.get("index"), None);
}

/// A server of this test's own: it answers the first caller with these bytes and stops.
fn once(reply: &'static str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let at = listener.local_addr().expect("its address");
    std::thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let mut heard = [0_u8; 1024];
            let _ = stream.read(&mut heard);
            let _ = stream.write_all(reply.as_bytes());
            let _ = stream.flush();
        }
    });
    format!("http://{at}")
}

fn network() -> (tokio::runtime::Runtime, HttpNetwork) {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("a runtime");
    let port = HttpNetwork::new(runtime.handle().clone()).expect("tls on this machine");
    (runtime, port)
}

fn ask(port: &HttpNetwork, url: String, deadline_ms: u32) -> Answer {
    let (back, answers) = channel();
    port.send(
        Call {
            method: HttpMethod::Get,
            url,
            headers: BTreeMap::from([(String::from("Api-Version"), String::from("2026-11-05"))]),
            body: None,
            deadline_ms,
        },
        Box::new(move |answer| {
            let _ = back.send(answer);
        }),
    );
    answers
        .recv_timeout(Duration::from_secs(10))
        .expect("an answer within ten seconds")
}

#[test]
fn a_real_answer_brings_back_its_status_its_etag_and_its_body() {
    let (_runtime, port) = network();
    let at = once("HTTP/1.1 200 OK\r\nContent-Length: 13\r\nETag: \"w-7\"\r\n\r\n{\"screen\":1}\n");
    match ask(&port, format!("{at}/v1/screens/home"), 5_000) {
        Answer::Reply { status, etag, body } => {
            assert_eq!(status, 200);
            assert_eq!(etag.as_deref(), Some("\"w-7\""));
            assert_eq!(body, b"{\"screen\":1}\n");
        }
        Answer::NoReply { reason } => panic!("no answer came: {reason:?}"),
    }
}

#[test]
fn an_error_status_is_an_answer_too() {
    let (_runtime, port) = network();
    let at = once("HTTP/1.1 503 Service Unavailable\r\nContent-Length: 2\r\n\r\n{}");
    match ask(&port, format!("{at}/v1/hello"), 5_000) {
        Answer::Reply { status, body, .. } => {
            assert_eq!(status, 503);
            assert_eq!(body, b"{}");
        }
        Answer::NoReply { reason } => panic!("no answer came: {reason:?}"),
    }
}

#[test]
fn a_server_that_never_answers_ends_at_the_deadline() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let at = listener.local_addr().expect("its address");
    std::thread::spawn(move || {
        // Held open and silent, which is the fault the deadline is for.
        let held = listener.accept();
        std::thread::sleep(Duration::from_secs(5));
        drop(held);
    });
    let (_runtime, port) = network();
    match ask(&port, format!("http://{at}/v1/hello"), 300) {
        Answer::NoReply { reason } => assert_eq!(reason, NoAnswerReason::Timeout),
        Answer::Reply { status, .. } => panic!("a silent server answered {status}"),
    }
}

#[test]
fn nothing_listening_is_no_answer_at_all() {
    // A port bound and dropped: the address is real and nothing is behind it.
    let taken = TcpListener::bind("127.0.0.1:0").expect("a port");
    let at = taken.local_addr().expect("its address");
    drop(taken);
    let (_runtime, port) = network();
    match ask(&port, format!("http://{at}/v1/hello"), 2_000) {
        Answer::NoReply { reason } => assert_eq!(reason, NoAnswerReason::Offline),
        Answer::Reply { status, .. } => panic!("a closed port answered {status}"),
    }
}

#[test]
fn the_connection_watch_says_nothing_yet_and_says_so_by_doing_nothing() {
    let (_runtime, port) = network();
    let (back, heard) = channel();
    port.watch(Box::new(move |online| {
        let _ = back.send(online);
    }));
    assert!(heard.recv_timeout(Duration::from_millis(200)).is_err());
}

#[test]
fn no_film_plays_and_a_command_to_a_host_with_no_driver_goes_nowhere_quietly() {
    // The port hands nothing back, so what is proved here is that every command is taken and none
    // of them reaches anything: a dropped command is the whole behaviour, and the play is rescued
    // by the core's own start deadline, which `platform/kit/core` proves and this crate does not.
    let mut player = NoPlayer;
    for command in [
        DriverCommand::Play,
        DriverCommand::Pause,
        DriverCommand::Seek { to_ms: 1_000 },
    ] {
        player.command(command);
    }
}

#[test]
fn subprocess_player_builds_mpv_and_ffplay_args_and_falls_back_when_missing() {
    let headers = BTreeMap::from([
        (
            String::from("User-Agent"),
            String::from("DesktopClient/1.0"),
        ),
        (
            String::from("Referer"),
            String::from("https://ref.example/"),
        ),
        (String::from("X-Custom"), String::from("abc\r\nInjected: 1")),
    ]);

    let mpv_args = SubprocessPlayer::build_args(
        PlayerBackend::Mpv,
        "https://cdn.example/master.m3u8",
        &headers,
        12_500,
        80,
        None,
    );
    assert!(mpv_args.contains(&String::from("--idle=no")));
    assert!(mpv_args.contains(&String::from("--start=12.500")));
    assert!(mpv_args.contains(&String::from("--volume=80")));
    assert!(mpv_args.contains(&String::from("--user-agent=DesktopClient/1.0")));
    assert!(mpv_args.contains(&String::from("--referrer=https://ref.example/")));
    assert!(mpv_args.contains(&String::from(
        "--http-header-fields=X-Custom: abcInjected: 1"
    )));
    assert_eq!(
        mpv_args.windows(2).last(),
        Some(
            &[
                String::from("--"),
                String::from("https://cdn.example/master.m3u8")
            ][..]
        )
    );

    let ffplay_args = SubprocessPlayer::build_args(
        PlayerBackend::Ffplay,
        "https://cdn.example/film.mp4",
        &headers,
        5_000,
        100,
        None,
    );
    assert!(ffplay_args.contains(&String::from("-autoexit")));
    assert!(ffplay_args.windows(2).any(|w| w == ["-ss", "5"]));
    assert!(
        ffplay_args
            .windows(2)
            .any(|w| w[0] == "-headers" && w[1].contains("Referer: https://ref.example/\r\n"))
    );
    assert_eq!(
        ffplay_args.windows(2).last(),
        Some(
            &[
                String::from("-i"),
                String::from("https://cdn.example/film.mp4")
            ][..]
        )
    );

    // Explicit playback rates map to `--speed` on mpv/custom and `-af atempo=` on ffplay.
    let mpv_fast = SubprocessPlayer::build_args_with_rate(
        PlayerBackend::Mpv,
        "https://cdn.example/master.m3u8",
        &BTreeMap::new(),
        0,
        100,
        125,
        None,
    );
    assert!(mpv_fast.contains(&String::from("--speed=1.25")));
    let ffplay_fast = SubprocessPlayer::build_args_with_rate(
        PlayerBackend::Ffplay,
        "https://cdn.example/film.mp4",
        &BTreeMap::new(),
        0,
        100,
        150,
        None,
    );
    assert!(ffplay_fast.windows(2).any(|w| w == ["-af", "atempo=1.5"]));
    let custom_slow = SubprocessPlayer::build_args_with_rate(
        PlayerBackend::Custom,
        "https://cdn.example/film.mp4",
        &BTreeMap::new(),
        0,
        100,
        75,
        None,
    );
    assert!(custom_slow.contains(&String::from("--speed=0.75")));

    // Missing player binary / empty PATH falls back cleanly with a user-facing message.
    let mut missing = SubprocessPlayer::detect_with(Some("/nonexistent/streams-player"), None);
    assert_eq!(missing.backend(), None);
    let reason = missing
        .unavailable_reason()
        .expect("user-facing fallback reason");
    assert!(reason.contains(PLAYER_BIN_ENV));
    missing.command(DriverCommand::Open {
        url: String::from("https://cdn.example/film.mp4"),
        headers: BTreeMap::new(),
        start_at_ms: 0,
        generation: 1,
        max_height: None,
        max_bitrate: None,
        key: None,
    });
    assert!(!missing.is_running());

    let no_path = SubprocessPlayer::detect_with(None, Some(std::ffi::OsStr::new("")));
    assert_eq!(no_path.backend(), None);
    assert!(
        no_path
            .unavailable_reason()
            .is_some_and(|r| r.contains("mpv") && r.contains("ffplay"))
    );
}

#[cfg(unix)]
#[test]
fn ffplay_applies_volume_to_the_running_film_and_the_next_film() {
    use std::os::unix::fs::PermissionsExt as _;

    let dir = folder("ffplay-live-mute");
    let binary = dir.join("ffplay");
    std::fs::write(&binary, "#!/bin/sh\nexec sleep 30\n").unwrap();
    std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut player = SubprocessPlayer::with_binary(PlayerBackend::Ffplay, &binary);
    let open = |generation| DriverCommand::Open {
        url: format!("https://cdn.example/film-{generation}.mp4"),
        headers: BTreeMap::new(),
        start_at_ms: 5_000,
        generation,
        max_height: None,
        max_bitrate: None,
        key: None,
    };
    let muted = |player: &SubprocessPlayer| {
        player
            .last_launch_args()
            .unwrap()
            .windows(2)
            .any(|pair| pair == ["-volume", "0"])
    };

    player.command(open(1));
    assert!(player.is_running());
    player.command(DriverCommand::Volume { percent: 0 });
    assert!(
        muted(&player),
        "ffplay kept running with its original launch volume"
    );
    assert!(player.is_running());
    player.command(open(2));
    assert!(muted(&player), "the next film opened at full volume");
    player.command(DriverCommand::Volume { percent: 100 });
    assert!(!muted(&player), "the running film stayed muted");
}

#[cfg(unix)]
#[test]
fn mpv_opens_a_new_film_at_the_volume_already_set() {
    let mut player = SubprocessPlayer::with_binary(PlayerBackend::Mpv, "/usr/bin/true");
    player.command(DriverCommand::Volume { percent: 0 });
    player.command(DriverCommand::Open {
        url: "https://cdn.example/film.mp4".into(),
        headers: BTreeMap::new(),
        start_at_ms: 0,
        generation: 1,
        max_height: None,
        max_bitrate: None,
        key: None,
    });
    assert!(
        player
            .last_launch_args()
            .unwrap()
            .iter()
            .any(|arg| arg == "--volume=0")
    );
}

#[cfg(unix)]
#[test]
fn subprocess_player_launches_seeks_pauses_resumes_and_cleans_up_mock_binary() {
    use std::os::unix::fs::PermissionsExt as _;

    let dir = folder("subprocess-player-mock");
    let log_file = dir.join("invocations.log");
    let pid_file = dir.join("last.pid");
    let mock_bin = dir.join("mock-ffplay");
    let script = format!(
        "#!/bin/sh\necho \"$@\" >> \"{}\"\necho \"$$\" > \"{}\"\nexec sleep 30\n",
        log_file.display(),
        pid_file.display()
    );
    std::fs::write(&mock_bin, script).expect("write mock binary");
    std::fs::set_permissions(&mock_bin, std::fs::Permissions::from_mode(0o755))
        .expect("chmod mock binary");

    let mut player = SubprocessPlayer::detect_with(mock_bin.to_str(), None);
    assert_eq!(player.backend(), Some(PlayerBackend::Ffplay));

    // 1. Open launches mock subprocess with start offset.
    player.command(DriverCommand::Open {
        url: String::from("https://cdn.example/movie.mp4"),
        headers: BTreeMap::new(),
        start_at_ms: 3_000,
        generation: 1,
        max_height: None,
        max_bitrate: None,
        key: None,
    });
    assert!(player.is_running());
    assert!(
        player
            .last_launch_args()
            .is_some_and(|args| args.windows(2).any(|w| w == ["-ss", "3"]))
    );

    let wait_for = |pred: &dyn Fn() -> bool| {
        let deadline = std::time::Instant::now() + PATIENCE;
        while !pred() && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
    };

    wait_for(&|| pid_file.exists());
    let first_pid = std::fs::read_to_string(&pid_file)
        .expect("first pid written")
        .trim()
        .to_owned();

    // 2. Seek relaunches at new offset and kills prior child.
    player.command(DriverCommand::Seek { to_ms: 42_500 });
    assert!(player.is_running());
    assert!(
        player
            .last_launch_args()
            .is_some_and(|args| args.windows(2).any(|w| w == ["-ss", "42.500"]))
    );
    wait_for(&|| {
        std::fs::read_to_string(&log_file)
            .map(|s| s.contains("-ss 42.500"))
            .unwrap_or(false)
    });

    // 3. Rate change updates launch speed (`-af atempo=1.5`) on active ffplay subprocess.
    player.command(DriverCommand::Rate { percent: 150 });
    assert!(player.is_running());
    assert!(
        player
            .last_launch_args()
            .is_some_and(|args| args.windows(2).any(|w| w == ["-af", "atempo=1.5"]))
    );

    // 4. Pause stops active process; Play resumes cleanly with rate preserved.
    player.command(DriverCommand::Pause);
    assert!(!player.is_running());
    player.command(DriverCommand::Play);
    assert!(player.is_running());
    assert!(
        player
            .last_launch_args()
            .is_some_and(|args| args.windows(2).any(|w| w == ["-af", "atempo=1.5"]))
    );

    // 5. Close kills child cleanly.
    player.command(DriverCommand::Close);
    assert!(!player.is_running());

    // Verify first pid is no longer running (`kill -0` fails) and multiple invocations logged.
    let alive = std::process::Command::new("kill")
        .args(["-0", &first_pid])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    assert!(!alive, "prior child pid {first_pid} should have exited");

    let logged = std::fs::read_to_string(&log_file).unwrap_or_default();
    assert!(logged.contains("-ss 3 -i https://cdn.example/movie.mp4"));
    assert!(logged.contains("-ss 42.500 -i https://cdn.example/movie.mp4"));
}

#[cfg(unix)]
#[test]
fn ffplay_retries_http_hls_and_delivers_first_frame_when_paused_while_starting() {
    use contract::driver::DriverEvent;
    use std::os::unix::fs::PermissionsExt as _;
    use std::sync::{Arc, Mutex};

    let hls_args = SubprocessPlayer::build_args(
        PlayerBackend::Ffplay,
        "https://cdn.example/master.m3u8",
        &BTreeMap::new(),
        0,
        100,
        None,
    );
    assert!(hls_args.windows(2).any(|w| w == ["-reconnect", "1"]));
    assert!(hls_args.windows(2).any(|w| w == ["-seg_max_retry", "3"]));
    let local_args = SubprocessPlayer::build_args(
        PlayerBackend::Ffplay,
        "file:///tmp/offline.mp4",
        &BTreeMap::new(),
        0,
        100,
        None,
    );
    assert!(!local_args.contains(&String::from("-reconnect")));
    assert!(!local_args.contains(&String::from("-seg_max_retry")));

    let dir = folder("ffplay-pause-starting");
    let mock_bin = dir.join("mock-ffplay");
    let script = "#!/bin/sh\nsleep 0.15\necho '  Duration: 00:10:00.00, start: 0.000000' >&2\necho '   0.25 A-V:  0.000 fd=   0 aq=   10KB vq=   10KB sq=    0B' >&2\nexec sleep 30\n";
    std::fs::write(&mock_bin, script).expect("write mock ffplay");
    std::fs::set_permissions(&mock_bin, std::fs::Permissions::from_mode(0o755))
        .expect("chmod mock ffplay");

    let mut player = SubprocessPlayer::detect_with(mock_bin.to_str(), None);
    let events: Arc<Mutex<Vec<(u32, DriverEvent)>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    player.listen(Box::new(move |generation, ev| {
        sink.lock().unwrap().push((generation, ev));
    }));

    player.command(DriverCommand::Open {
        url: String::from("https://cdn.example/master.m3u8"),
        headers: BTreeMap::new(),
        start_at_ms: 0,
        generation: 7,
        max_height: None,
        max_bitrate: None,
        key: None,
    });
    // Pause arrives while ffplay is still probing before FirstFrame.
    player.command(DriverCommand::Pause);

    let deadline = std::time::Instant::now() + PATIENCE;
    while std::time::Instant::now() < deadline {
        let got_first = events
            .lock()
            .unwrap()
            .iter()
            .any(|(g, ev)| *g == 7 && matches!(ev, DriverEvent::FirstFrame));
        if got_first && !player.is_running() {
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }

    let seen = events.lock().unwrap().clone();
    assert!(
        seen.iter()
            .any(|(g, ev)| *g == 7 && matches!(ev, DriverEvent::FirstFrame)),
        "ffplay must emit FirstFrame before stopping on early Pause so Core clears start deadline; got {seen:?}"
    );
    assert!(
        !seen
            .iter()
            .any(|(_, ev)| matches!(ev, DriverEvent::Error { .. })),
        "early Pause must not report a network error; got {seen:?}"
    );
    assert!(
        !player.is_running(),
        "ffplay must stop once paused after FirstFrame"
    );
}

#[cfg(unix)]
#[test]
fn ffplay_resumes_at_the_media_clock_after_a_slow_start() {
    use contract::driver::DriverEvent;
    use std::os::unix::fs::PermissionsExt as _;

    let binary = folder("ffplay-slow-resume").join("ffplay");
    std::fs::write(
        &binary,
        "#!/bin/sh\nsleep 0.6\necho '  12.25 A-V: 0.000' >&2\nexec sleep 30\n",
    )
    .unwrap();
    std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut player = SubprocessPlayer::with_binary(PlayerBackend::Ffplay, binary);
    let (sent, heard) = channel();
    player.listen(Box::new(move |_, event| {
        if let DriverEvent::Position { time_ms, .. } = event {
            let _ = sent.send(time_ms);
        }
    }));
    player.command(DriverCommand::Open {
        generation: 1,
        url: "https://cdn.example/film.mp4".into(),
        headers: BTreeMap::new(),
        start_at_ms: 12_000,
        max_height: None,
        max_bitrate: None,
        key: None,
    });
    // Restarting before any clock line arrives keeps the requested start instead of wall time.
    std::thread::sleep(Duration::from_millis(200));
    player.command(DriverCommand::Volume { percent: 0 });
    let before_clock = player.last_launch_args().unwrap();
    assert!(
        before_clock.windows(2).any(|pair| pair == ["-ss", "12"]),
        "restart before first clock should keep requested start, got {before_clock:?}"
    );
    assert_eq!(heard.recv_timeout(PATIENCE).unwrap(), 12_250);
    player.command(DriverCommand::Pause);
    assert!(!player.is_running());
    player.command(DriverCommand::Play);
    let args = player.last_launch_args().unwrap();
    assert!(
        args.windows(2).any(|pair| pair == ["-ss", "12.250"]),
        "restart should seek to the media clock, got {args:?}"
    );
}

#[cfg(unix)]
#[test]
fn ffplay_hls_resume_uses_media_clock_after_playlist_wait() {
    use contract::driver::DriverEvent;
    use std::io::{Read as _, Write as _};
    use std::os::unix::fs::PermissionsExt as _;

    let dir = folder("ffplay-hls-slow-resume");
    let (bin, log) = (dir.join("ffplay"), dir.join("log"));
    let script = format!(
        "#!/bin/sh\necho \"$@\" >> '{}'\necho '  12.25 A-V: 0.000' >&2\nexec sleep 30\n",
        log.display()
    );
    std::fs::write(&bin, script).expect("write mock ffplay");
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    let server = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let at = server.local_addr().expect("address");
    std::thread::spawn(move || {
        if let Some(mut req) = server.incoming().flatten().next() {
            let _ = req.read(&mut [0_u8; 2048]);
            std::thread::sleep(Duration::from_millis(400));
            let body = "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=2000000,RESOLUTION=1280x720\nhd.m3u8\n#EXT-X-STREAM-INF:BANDWIDTH=400000,RESOLUTION=320x180\nld.m3u8\n";
            let _ = write!(
                req,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });

    let runtime = tokio::runtime::Runtime::new().expect("runtime");
    let mut player = SubprocessPlayer::detect_with(bin.to_str(), None).on(runtime.handle().clone());
    let (sent, heard) = channel();
    player.listen(Box::new(move |_, event| {
        if let DriverEvent::Position { time_ms, .. } = event {
            let _ = sent.send(time_ms);
        }
    }));

    player.command(DriverCommand::Open {
        generation: 1,
        url: format!("http://{at}/master.m3u8"),
        headers: BTreeMap::new(),
        start_at_ms: 12_000,
        max_height: None,
        max_bitrate: None,
        key: None,
    });
    // Pause while the playlist is still being fetched; resume must use the first reported clock.
    player.command(DriverCommand::Pause);
    assert_eq!(heard.recv_timeout(PATIENCE).unwrap(), 12_250);
    let deadline = std::time::Instant::now() + PATIENCE;
    while player.is_running() && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!player.is_running());

    player.command(DriverCommand::Play);
    let deadline = std::time::Instant::now() + PATIENCE;
    let lines = || {
        std::fs::read_to_string(&log)
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    while lines().len() < 2 && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    let launches = lines();
    assert_eq!(launches.len(), 2, "expected two launches, got {launches:?}");
    assert!(
        launches[0].contains("-ss 12 "),
        "initial launch should keep requested start, got {:?}",
        launches[0]
    );
    assert!(
        launches[1].contains("-ss 12.250 "),
        "HLS restart should seek to reported media clock, got {:?}",
        launches[1]
    );
    player.command(DriverCommand::Close);
}

/// A server slow to give its playlist must not hold the window: the command comes back at once, and
/// the player starts on one stream when the playlist is here, or never if it was closed meanwhile.
#[cfg(unix)]
#[test]
fn a_slow_playlist_never_holds_the_window() {
    use std::io::{Read as _, Write as _};
    use std::os::unix::fs::PermissionsExt as _;

    let dir = folder("ffplay-slow-playlist");
    let (bin, log) = (dir.join("ffplay"), dir.join("log"));
    let script = format!(
        "#!/bin/sh\necho \"$@\" >> '{}'\nexec sleep 30\n",
        log.display()
    );
    std::fs::write(&bin, script).expect("write mock ffplay");
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    let server = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let at = server.local_addr().expect("address");
    std::thread::spawn(move || {
        for mut each in server.incoming().flatten() {
            let _ = each.read(&mut [0_u8; 2048]);
            std::thread::sleep(Duration::from_millis(500));
            let body = "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=2000000,RESOLUTION=1280x720\nhd.m3u8\n#EXT-X-STREAM-INF:BANDWIDTH=200000,RESOLUTION=320x180\nld.m3u8\n";
            let _ = write!(
                each,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    let runtime = tokio::runtime::Runtime::new().expect("runtime");
    let mut player = SubprocessPlayer::detect_with(bin.to_str(), None).on(runtime.handle().clone());
    player.listen(Box::new(|_, _| {}));
    let open = |generation: u32| DriverCommand::Open {
        url: format!("http://{at}/{generation}/master.m3u8"),
        headers: BTreeMap::new(),
        start_at_ms: 0,
        generation,
        max_height: None,
        max_bitrate: None,
        key: None,
    };

    let before = std::time::Instant::now();
    player.command(open(1));
    assert!(
        before.elapsed() < Duration::from_millis(250),
        "the window waited"
    );
    assert!(
        player.is_running(),
        "a player being started counts as running"
    );
    player.command(DriverCommand::Close);
    assert!(!player.is_running());
    player.command(open(2));

    let deadline = std::time::Instant::now() + PATIENCE;
    let said = || std::fs::read_to_string(&log).unwrap_or_default();
    while !said().contains("/2/") && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(25));
    }
    assert!(
        said().contains("/2/hd.m3u8"),
        "one stream is opened: {}",
        said()
    );
    assert!(
        !said().contains("/1/"),
        "a closed one never starts: {}",
        said()
    );
    player.command(DriverCommand::Close);
}

#[test]
fn pick_hls_variant_selects_single_muxed_variant_and_preserves_separate_audio_masters() {
    let master = "\
#EXTM3U
#EXT-X-STREAM-INF:BANDWIDTH=2149280,RESOLUTION=1280x720
url_0/hd.m3u8
#EXT-X-STREAM-INF:BANDWIDTH=246440,RESOLUTION=320x184
url_2/ld.m3u8
#EXT-X-STREAM-INF:BANDWIDTH=6221600,RESOLUTION=1920x1080
url_8/fhd.m3u8
";
    assert_eq!(
        desktop::pick_hls_variant("https://cdn.example/show/master.m3u8", master, None, None)
            .as_deref(),
        Some("https://cdn.example/show/url_0/hd.m3u8")
    );
    assert_eq!(
        desktop::pick_hls_variant(
            "https://cdn.example/show/master.m3u8",
            master,
            Some(1080),
            None
        )
        .as_deref(),
        Some("https://cdn.example/show/url_8/fhd.m3u8")
    );
    assert_eq!(
        desktop::pick_hls_variant(
            "https://cdn.example/show/master.m3u8",
            master,
            Some(360),
            None
        )
        .as_deref(),
        Some("https://cdn.example/show/url_2/ld.m3u8")
    );

    // Separate audio renditions stay on the master playlist so audio is never dropped.
    let split_audio = "\
#EXTM3U
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"a\",NAME=\"English\",URI=\"audio/en.m3u8\"
#EXT-X-STREAM-INF:BANDWIDTH=2000000,RESOLUTION=1280x720,AUDIO=\"a\"
video/720.m3u8
#EXT-X-STREAM-INF:BANDWIDTH=4000000,RESOLUTION=1920x1080,AUDIO=\"a\"
video/1080.m3u8
";
    assert_eq!(
        desktop::pick_hls_variant(
            "https://cdn.example/show/master.m3u8",
            split_audio,
            None,
            None
        ),
        None
    );

    // Unsafe non-HTTP(S) URIs inside a playlist are rejected.
    let hostile = "\
#EXTM3U
#EXT-X-STREAM-INF:BANDWIDTH=500000,RESOLUTION=640x360
file:///etc/passwd
#EXT-X-STREAM-INF:BANDWIDTH=1000000,RESOLUTION=1280x720
file:///etc/hosts
";
    assert_eq!(
        desktop::pick_hls_variant("https://cdn.example/show/master.m3u8", hostile, None, None),
        None
    );
}

#[test]
fn parse_mpv_ipc_line_decodes_position_tracks_end_and_error_events() {
    use contract::driver::{DriverEvent, ErrorClass};

    assert_eq!(
        desktop::parse_mpv_ipc_line(r#"{"event":"property-change","name":"time-pos","data":12.5}"#),
        vec![DriverEvent::Position {
            time_ms: 12_500,
            duration_ms: None,
            video_width: None,
            has_picture: None,
        }]
    );
    assert_eq!(
        desktop::parse_mpv_ipc_line(r#"{"event":"end-file","reason":"eof"}"#),
        vec![DriverEvent::Ended]
    );
    assert_eq!(
        desktop::parse_mpv_ipc_line(r#"{"event":"end-file","reason":"error"}"#),
        vec![DriverEvent::Error {
            class: ErrorClass::Network
        }]
    );
    assert_eq!(
        desktop::parse_mpv_ipc_line(
            r#"{"event":"property-change","name":"eof-reached","data":true}"#
        ),
        vec![DriverEvent::Ended]
    );
    let tracks = desktop::parse_mpv_ipc_line(
        r#"{"event":"property-change","name":"track-list","data":[{"type":"audio","id":1,"lang":"en","title":"English"},{"type":"sub","id":2,"lang":"ar","title":"Arabic"}]}"#,
    );
    assert_eq!(tracks.len(), 1);
    match &tracks[0] {
        DriverEvent::Tracks { audio, text } => {
            assert_eq!(audio.len(), 1);
            assert_eq!(audio[0].id, "1");
            assert_eq!(text.len(), 1);
            assert_eq!(text[0].lang.as_deref(), Some("ar"));
        }
        other => panic!("expected Tracks, got {other:?}"),
    }
    assert!(desktop::parse_mpv_ipc_line("not json").is_empty());
}

#[test]
fn unavailable_player_emits_error_immediately_via_listen() {
    use contract::driver::{DriverEvent, ErrorClass};
    use std::sync::{Arc, Mutex};

    let mut player = SubprocessPlayer::detect_with(Some("definitely-missing-player-xyz"), None);
    let received = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&received);
    player.listen(Box::new(move |generation, event| {
        sink.lock().expect("lock").push((generation, event));
    }));
    player.command(DriverCommand::Open {
        url: "https://cdn.example/movie.mp4".to_owned(),
        headers: BTreeMap::new(),
        start_at_ms: 0,
        generation: 7,
        max_height: None,
        max_bitrate: None,
        key: None,
    });
    let events = received.lock().expect("lock").clone();
    assert_eq!(
        events,
        vec![(
            7,
            DriverEvent::Error {
                class: ErrorClass::Unknown
            }
        )]
    );
}

/// A value an earlier build kept as text reads back as its bytes, and bytes that are no text are
/// kept whole: the protobuf session is bytes (decision 82).
#[test]
fn bytes_that_are_no_text_are_kept_whole() {
    let secrets = FileSecrets::new(folder("secrets-bytes"));
    let bytes = [0x0a, 0x02, b'r', b't', 0xff, 0x00];
    assert!(secrets.put("session.pb", &bytes));
    assert_eq!(secrets.get("session.pb").as_deref(), Some(&bytes[..]));
}

#[test]
fn parse_ffplay_stderr_extracts_duration_video_width_and_live_timestamps() {
    assert_eq!(
        desktop::parse_ffplay_duration_ms(
            "  Duration: 00:00:12.00, start: 0.000000, bitrate: 6641 kb/s"
        ),
        Some(12_000)
    );
    assert_eq!(
        desktop::parse_ffplay_duration_ms("  Duration: 01:02:03.45, start: 0.000000"),
        Some(3_723_450)
    );
    assert_eq!(desktop::parse_ffplay_duration_ms("Duration: N/A"), None);
    assert_eq!(
        desktop::parse_ffplay_video_width(
            "  Stream #0:0[0x1](und): Video: h264, yuv420p, 1280x720 [SAR 1:1 DAR 16:9], 24 fps"
        ),
        Some(1280)
    );
    assert_eq!(
        desktop::parse_ffplay_time_ms("   1.28 A-V:  0.002 fd=   0 aq=   12KB vq=   48KB"),
        Some(1_280)
    );
    assert_eq!(
        desktop::parse_ffplay_time_ms("   0.54 M-A:  0.000 fd=   0 aq=   12KB vq=    0KB"),
        Some(540)
    );
    assert_eq!(
        desktop::parse_ffplay_time_ms("    nan M-A:    nan fd=   0"),
        None
    );
    assert_eq!(
        desktop::parse_ffplay_time_ms("  -0.04 M-A:  0.000 fd=   0"),
        None
    );
}

#[cfg(unix)]
#[test]
fn subprocess_ffplay_emits_first_frame_live_position_and_ended_from_stderr() {
    use contract::driver::DriverEvent;
    use std::os::unix::fs::PermissionsExt as _;
    use std::sync::{Arc, Mutex};

    let dir = folder("subprocess-ffplay-telemetry");
    let mock_bin = dir.join("mock-ffplay");
    let script = "#!/bin/sh\n\
printf '  Duration: 00:00:12.00, start: 0.000000\\n' >&2\n\
printf '  Stream #0:0: Video: h264, yuv420p, 1280x720, 24 fps\\n' >&2\n\
printf '   0.30 A-V:  0.000 fd=   0\\r' >&2\n\
sleep 0.05\n\
printf '   1.05 A-V:  0.001 fd=   0\\r' >&2\n\
sleep 0.05\n\
exit 0\n";
    std::fs::write(&mock_bin, script).expect("write mock ffplay");
    std::fs::set_permissions(&mock_bin, std::fs::Permissions::from_mode(0o755))
        .expect("chmod mock ffplay");

    let mut player = SubprocessPlayer::detect_with(mock_bin.to_str(), None);
    assert_eq!(player.backend(), Some(PlayerBackend::Ffplay));
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    player.listen(Box::new(move |generation, ev| {
        sink.lock().expect("lock").push((generation, ev));
    }));
    player.command(DriverCommand::Open {
        url: String::from("https://cdn.example/sample.mp4"),
        headers: BTreeMap::new(),
        start_at_ms: 0,
        generation: 3,
        max_height: None,
        max_bitrate: None,
        key: None,
    });

    let deadline = std::time::Instant::now() + PATIENCE;
    loop {
        let done = events
            .lock()
            .expect("lock")
            .iter()
            .any(|(_, ev)| matches!(ev, DriverEvent::Ended));
        if done || std::time::Instant::now() >= deadline {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }

    let got = events.lock().expect("lock").clone();
    assert!(
        got.iter()
            .any(|(g, ev)| *g == 3 && matches!(ev, DriverEvent::FirstFrame)),
        "expected FirstFrame from ffplay stderr: {got:?}"
    );
    assert!(
        got.iter().any(|(g, ev)| *g == 3
            && matches!(
                ev,
                DriverEvent::Position {
                    time_ms: 1_050,
                    duration_ms: Some(12_000),
                    video_width: Some(1280),
                    has_picture: Some(true),
                }
            )),
        "expected live Position with duration and video_width: {got:?}"
    );
    assert!(
        got.iter()
            .any(|(g, ev)| *g == 3 && matches!(ev, DriverEvent::Ended)),
        "expected Ended when ffplay exited after playback: {got:?}"
    );
}

#[cfg(unix)]
#[test]
fn subprocess_ffplay_normalizes_hls_start_pts_offset() {
    use contract::driver::DriverEvent;
    use std::os::unix::fs::PermissionsExt as _;
    use std::sync::{Arc, Mutex};

    let dir = folder("subprocess-ffplay-hls-offset");
    let mock_bin = dir.join("mock-ffplay");
    let script = "#!/bin/sh\n\
printf '  Duration: 00:00:12.00, start: 1.400000, bitrate: 0 kb/s\\n' >&2\n\
printf '  Stream #0:0: Video: h264, yuv420p, 1280x720, 24 fps\\n' >&2\n\
printf '   3.40 A-V:  0.000 fd=   0\\r' >&2\n\
sleep 0.05\n\
exit 0\n";
    std::fs::write(&mock_bin, script).expect("write mock ffplay");
    std::fs::set_permissions(&mock_bin, std::fs::Permissions::from_mode(0o755))
        .expect("chmod mock ffplay");

    let mut player = SubprocessPlayer::detect_with(mock_bin.to_str(), None);
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    player.listen(Box::new(move |generation, ev| {
        sink.lock().expect("lock").push((generation, ev));
    }));
    player.command(DriverCommand::Open {
        url: String::from("https://cdn.example/master.m3u8"),
        headers: BTreeMap::new(),
        start_at_ms: 0,
        generation: 4,
        max_height: None,
        max_bitrate: None,
        key: None,
    });

    let deadline = std::time::Instant::now() + PATIENCE;
    loop {
        let done = events
            .lock()
            .expect("lock")
            .iter()
            .any(|(_, ev)| matches!(ev, DriverEvent::Ended));
        if done || std::time::Instant::now() >= deadline {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }

    let got = events.lock().expect("lock").clone();
    assert!(
        got.iter().any(|(g, ev)| *g == 4
            && matches!(
                ev,
                DriverEvent::Position {
                    time_ms: 2_000,
                    duration_ms: Some(12_000),
                    video_width: Some(1280),
                    has_picture: Some(true),
                }
            )),
        "expected HLS start: 1.400000 offset to be subtracted from 3.40s -> 2000ms: {got:?}"
    );
}
