//! `/replays/<token>` against the hostile requests of `CONTRACT-R1`
//! ("anyone sending crafted HTTP requests by hand"), over a real socket and
//! the page's own request reader, with private files planted beside the
//! replay: a recording, its sidecar, a database, an `.env`. Only the replay
//! ever comes back, and only for a live token; every other answer is the
//! same "not found". Then every other route with the same list.

use std::net::{TcpListener, TcpStream};

use session::v026g::GameAccounts;
use session::v026g::replays::{ReplaySettings, Sidecar, TOKEN_DOWNLOADS, oldest_replayable_here};

use super::*;

const MATCH: u32 = 0x1F07_C8FB;
const REPLAY: &[u8] = b"REPLAY BYTES";
/// In every private file planted; never in an answer.
const SECRET: &str = "SECRET";

/// A lobby and match server that say nothing: for the page's own tests.
pub(crate) struct Quiet;

impl LobbyLink for Quiet {
    fn account_changed(&self, _: u32) {}
    fn set_admin_text(&self, _: &str, _: &str) {}
    fn clear_admin_text(&self) {}
    fn admin_text(&self) -> Option<(String, String)> {
        None
    }    fn game_night(&self, _: Option<session::v026g::game_night::GameNight>) {}
}

impl MatchCounter for Quiet {
    fn active_matches(&self) -> usize {
        0
    }
    fn live_matches(&self) -> Vec<LiveMatch> {
        Vec::new()
    }
    fn remove_player(&self, _account_id: u32) -> Option<u32> {
        None
    }
}

/// A replay folder with the replay of `MATCH` and private files around it.
struct Planted {
    root: PathBuf,
    replays: Arc<Replays>,
}

impl Drop for Planted {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn planted(name: &str) -> Planted {
    let root = std::env::temp_dir().join(format!(
        "srp-web-replays-{name}-{}-{}",
        std::process::id(),
        Replays::now_unix()
    ));
    let _ = std::fs::remove_dir_all(&root);
    let settings = ReplaySettings {
        replay_dir: root.join("replays"),
        record_dir: root.join("recordings"),
        max_recording_bytes: 1 << 20,
        max_replay_bytes: 1 << 20,
    }
    .checked()
    .unwrap();
    let replays = Arc::new(Replays::new(Some(settings.clone()), 6));
    std::fs::write(replays.sur_path(MATCH).unwrap(), REPLAY).unwrap();
    let sidecar = Sidecar {
        match_id: MATCH,
        size: REPLAY.len() as u64,
        sha256: "ab".repeat(32),
        // Games of today's revision: the oldest whose recordings are given.
        revisions: vec![Some(oldest_replayable_here(0))],
        account_ids: Vec::new(),
        made_at: 0,
    };
    std::fs::write(replays.json_path(MATCH).unwrap(), sidecar.to_json()).unwrap();
    let secret = |path: PathBuf| std::fs::write(path, format!("{SECRET} file")).unwrap();
    secret(
        settings
            .record_dir
            .join(format!("rec026g_20261015-120000_{MATCH:08x}.srprec")),
    );
    secret(settings.replay_dir.join("srp.db"));
    secret(settings.replay_dir.join("00000002.json"));
    secret(root.join(".env"));
    secret(root.join("srp.db"));
    Planted { root, replays }
}

pub(crate) fn web(replays: Option<Arc<Replays>>) -> Web {
    Web {
        store: Arc::new(SessionStore::new()),
        token: Some("tok".into()),
        admin_path: Some("/hidden".into()),
        admin_ips: vec![Net::parse("127.0.0.1").unwrap()],
        trust_proxy: false,
        token_failures: Mutex::new((0, None)),
        admin: crate::admin_auth::Gate::default(),
        connections: AtomicU32::new(0),
        downloads: AtomicU32::new(0),
        replay_downloads: AtomicU32::new(0),
        replay_failures: Mutex::new(HashMap::new()),
        replay_asks: Mutex::new(HashMap::new()),
        plans: Default::default(),
        game: Game {
            replays,
            ..quiet_game()
        },
    }
}

/// A game whose lobby and match server say nothing, with no replays.
pub(crate) fn quiet_game() -> Game {
    Game {
        accounts: Arc::new(GameAccounts::new()),
        lobby: Arc::new(Quiet),
        matches: Arc::new(Quiet),
        downloads: Arc::new(crate::Downloads::new(Vec::new(), None, None)),
        game_night_token: None,
        min_patch_revision: 0,
        replays: None,
        ranges: None,
        bots: None,
        results: Arc::new(session::v026g::rewards::Results::new()),
        pools: crate::Pools::every_playable(),
        bot_data: Default::default(),
    }
}

/// A live token of `account` for `MATCH`, as the lobby gives it.
fn token(replays: &Replays, account: u32) -> String {
    let now = Instant::now();
    replays.ask(account, MATCH, Some(oldest_replayable_here(0)), None, now);
    replays.answer(account, now).ready.expect("ready").token
}

/// `raw` sent to the page as it is, over a real connection: the answer.
fn exchange(web: &Web, raw: &[u8]) -> Vec<u8> {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let raw = raw.to_vec();
    let client = thread::spawn(move || {
        let mut stream = TcpStream::connect(address).unwrap();
        let _ = stream.write_all(&raw);
        let mut got = Vec::new();
        let _ = stream.read_to_end(&mut got);
        got
    });
    let (stream, _) = listener.accept().unwrap();
    web.serve(stream);
    client.join().unwrap()
}

pub(crate) fn get(web: &Web, method: &str, target: &str) -> Vec<u8> {
    exchange(
        web,
        format!("{method} {target} HTTP/1.1\r\nHost: skhid.test\r\n\r\n").as_bytes(),
    )
}

fn holds(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|part| part == needle)
}

/// Every target of the contract's list, made from a live `token`.
fn hostile_targets(token: &str) -> Vec<String> {
    let upper = token.to_ascii_uppercase();
    let id = format!("{MATCH:08x}");
    vec![
        "/replays".into(),
        "/replays/".into(),
        "/replays//".into(),
        format!("/replays/{}", &token[1..]),
        format!("/replays/{token}0"),
        format!("/replays/{upper}"),
        format!("/replays/{token}/"),
        format!("/replays/{token}.sur"),
        format!("/replays/{token}.json"),
        format!("/replays/{token}?"),
        format!("/replays/{token}?lang=en"),
        format!("/replays/{token}?file=../{id}.json"),
        format!("/replays/{token}#x"),
        format!("/replays//{token}"),
        format!("/replays/./{token}"),
        format!("/replays/../replays/{token}"),
        format!("/replays/%2e%2e/replays/{token}"),
        format!("/replays/{}%2f", &token[..29]),
        format!("/replays/{}%5c", &token[..29]),
        format!("/replays/{}\\", &token[..31]),
        format!("/replays/{}\\..", &token[..29]),
        format!("/replays/{}%00", &token[..29]),
        format!("/replays/{}\0", &token[..31]),
        format!("/replays/{id}"),
        format!("/replays/{id}.sur"),
        format!("/replays/{id}.json"),
        format!("/replays/{MATCH}"),
        "/replays/../recordings".into(),
        "/replays/..%2f..%2f.env".into(),
        "/replays/%2e%2e%2fsrp.db".into(),
        format!("/replays/rec026g_20261015-120000_{id}.srprec"),
        "/replays/srp.db".into(),
        "/replays/00000002.json".into(),
        "/replays/level_01_day_2.options".into(),
        "/replays/0123456789abcdef0123456789abcdef".into(),
        format!("/replays/{}", "a".repeat(2000)),
        format!("/replays/{token}/{token}"),
        format!("/replays/ {token}"),
    ]
}

#[test]
fn a_token_is_the_whole_target_and_nothing_else_names_a_file() {
    let token = "fedcba9876543210fedcba9876543210";
    assert_eq!(
        replay_token("GET", &format!("/replays/{token}")),
        Some(token)
    );
    assert_eq!(
        replay_token("HEAD", &format!("/replays/{token}")),
        Some(token)
    );
    for method in ["POST", "PUT", "DELETE", "OPTIONS", "get", "TRACE", "PATCH"] {
        assert_eq!(
            replay_token(method, &format!("/replays/{token}")),
            None,
            "{method}"
        );
    }
    // Every hostile target but a well-formed token no lookup knows.
    let unknown = "/replays/0123456789abcdef0123456789abcdef";
    for target in hostile_targets(token) {
        let expected = (target == unknown).then(|| &target[REPLAYS.len()..]);
        assert_eq!(replay_token("GET", &target), expected, "{target:?}");
    }
}

#[test]
fn a_live_token_gets_the_replay_whole_by_head_or_by_range() {
    let planted = planted("live");
    let web = web(Some(planted.replays.clone()));
    let token = token(&planted.replays, 1);
    let whole = String::from_utf8(get(&web, "GET", &format!("/replays/{token}"))).unwrap();
    assert_eq!(
        whole,
        format!(
            "HTTP/1.0 200 OK\r\nContent-Type: application/octet-stream\r\n\
             Content-Disposition: attachment; filename=\"{MATCH:08x}.sur\"\r\n\
             Accept-Ranges: bytes\r\nContent-Length: 12\r\n\
             X-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\nREPLAY BYTES"
        )
    );
    let head = get(&web, "HEAD", &format!("/replays/{token}"));
    assert!(head.starts_with(b"HTTP/1.0 200 OK\r\n"));
    assert!(head.ends_with(b"Connection: close\r\n\r\n"));
    let part = exchange(
        &web,
        format!("GET /replays/{token} HTTP/1.1\r\nRange: bytes=7-\r\n\r\n").as_bytes(),
    );
    let part = String::from_utf8(part).unwrap();
    assert!(
        part.starts_with("HTTP/1.0 206 Partial Content\r\n"),
        "{part}"
    );
    assert!(part.contains("Content-Range: bytes 7-11/12\r\n") && part.ends_with("BYTES"));
    // Its slots are its own, and they come back.
    assert_eq!(web.replay_downloads.load(Ordering::Acquire), 0);
    assert_eq!(web.downloads.load(Ordering::Acquire), 0);
}

#[test]
fn every_hostile_request_gets_the_same_not_found_and_nothing_private() {
    let planted = planted("hostile");
    let web = web(Some(planted.replays.clone()));
    let token = token(&planted.replays, 1);
    let mut asked = 0;
    for target in hostile_targets(&token) {
        for method in ["GET", "HEAD"] {
            // Counted failures are not what this test is about.
            locked(&web.replay_failures).clear();
            let answer = get(&web, method, &target);
            assert_eq!(answer, REPLAY_NOT_FOUND, "{method} {target:?}");
            asked += 1;
        }
    }
    // Other methods, with the live token itself.
    for method in ["POST", "PUT", "DELETE", "OPTIONS", "get", "PATCH"] {
        locked(&web.replay_failures).clear();
        let answer = get(&web, method, &format!("/replays/{token}"));
        assert_eq!(answer, REPLAY_NOT_FOUND, "{method}");
    }
    // An overlong request is not read at all: nothing comes back.
    let long = get(&web, "GET", &format!("/replays/{}", "a".repeat(5000)));
    assert!(long.is_empty() || long == REPLAY_NOT_FOUND);
    // Not one of them used up a download of the token.
    for _ in 0..TOKEN_DOWNLOADS {
        let answer = get(&web, "GET", &format!("/replays/{token}"));
        assert!(answer.ends_with(REPLAY), "{asked}");
    }
    assert_eq!(
        get(&web, "GET", &format!("/replays/{token}")),
        REPLAY_NOT_FOUND
    );
}

#[test]
fn a_token_ends_with_its_downloads_and_is_its_own_matchs_only() {
    let here = planted("used");
    let other = planted("other");
    let web = web(Some(here.replays.clone()));
    let used = token(&here.replays, 1);
    let elsewhere = token(&other.replays, 1);
    for _ in 0..TOKEN_DOWNLOADS {
        assert!(get(&web, "GET", &format!("/replays/{used}")).ends_with(REPLAY));
    }
    // HEAD takes none, but a used-up token gets nothing either way.
    assert_eq!(
        get(&web, "GET", &format!("/replays/{used}")),
        REPLAY_NOT_FOUND
    );
    assert_eq!(
        get(&web, "HEAD", &format!("/replays/{used}")),
        REPLAY_NOT_FOUND
    );
    // A token of another server (one this one never gave): not found.
    assert_eq!(
        get(&web, "GET", &format!("/replays/{elsewhere}")),
        REPLAY_NOT_FOUND
    );
}

#[test]
fn only_a_regular_file_of_the_tokens_match_in_the_replay_folder_is_served() {
    let planted = planted("files");
    let web = web(Some(planted.replays.clone()));
    let sur = planted.replays.sur_path(MATCH).unwrap();
    // The file is gone: the token is good, nothing is served.
    let token_a = token(&planted.replays, 1);
    std::fs::remove_file(&sur).unwrap();
    assert_eq!(
        get(&web, "GET", &format!("/replays/{token_a}")),
        REPLAY_NOT_FOUND
    );
    // A folder in its place.
    std::fs::create_dir(&sur).unwrap();
    assert_eq!(
        get(&web, "GET", &format!("/replays/{token_a}")),
        REPLAY_NOT_FOUND
    );
    std::fs::remove_dir(&sur).unwrap();
    // A link in its place, to a private file.
    #[cfg(unix)]
    {
        let recording = std::fs::read_dir(&planted.replays.settings().unwrap().record_dir)
            .unwrap()
            .flatten()
            .next()
            .unwrap()
            .path();
        std::os::unix::fs::symlink(&recording, &sur).unwrap();
        let answer = get(&web, "GET", &format!("/replays/{token_a}"));
        assert_eq!(answer, REPLAY_NOT_FOUND);
        std::fs::remove_file(&sur).unwrap();
    }
    std::fs::write(&sur, REPLAY).unwrap();
    assert!(get(&web, "GET", &format!("/replays/{token_a}")).ends_with(REPLAY));
}

#[test]
fn failed_lookups_of_an_address_are_answered_429_for_a_minute() {
    let planted = planted("limit");
    let web = web(Some(planted.replays.clone()));
    let token = token(&planted.replays, 1);
    let request = |target: &str| Request {
        method: "GET".into(),
        path: target.into(),
        target: target.into(),
        lang: Lang::En,
        forwarded: String::new(),
        range: String::new(),
        cookie: String::new(),
        encoding: crate::encoding::Encoding::Identity,
        client: Some("203.0.113.9".parse().unwrap()),
        form: Vec::new(),
    };
    let answer = |request: &Request, now: Instant| -> Vec<u8> {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let client = thread::spawn(move || {
            let mut stream = TcpStream::connect(address).unwrap();
            let mut got = Vec::new();
            let _ = stream.read_to_end(&mut got);
            got
        });
        let (mut stream, _) = listener.accept().unwrap();
        web.replay(&mut stream, request, now);
        drop(stream);
        client.join().unwrap()
    };
    let now = Instant::now();
    let wrong = request(&format!("/replays/{}", "0".repeat(32)));
    for _ in 0..REPLAY_FAILURES {
        assert_eq!(answer(&wrong, now), REPLAY_NOT_FOUND);
    }
    let blocked = answer(&request(&format!("/replays/{token}")), now);
    assert!(blocked.starts_with(b"HTTP/1.0 429 Too Many Requests\r\nRetry-After: 60\r\n"));
    // Another address is not.
    let mut other = request(&format!("/replays/{token}"));
    other.client = Some("203.0.113.10".parse().unwrap());
    assert!(answer(&other, now).ends_with(REPLAY));
    // A minute later the address is heard again.
    let later = now + REPLAY_BLOCK;
    assert!(answer(&request(&format!("/replays/{token}")), later).ends_with(REPLAY));
    // Failures spread over more than a minute do not add up.
    let mut at = later;
    for _ in 0..3 * REPLAY_FAILURES {
        at += Duration::from_secs(3);
        assert_eq!(answer(&wrong, at), REPLAY_NOT_FOUND);
    }
}

#[test]
fn a_token_downloads_one_at_a_time_and_many_tokens_share_the_file() {
    let planted = planted("one-at-a-time");
    let web = web(Some(planted.replays.clone()));
    let token = token(&planted.replays, 1);
    // Its download under way (as `Web::replay` holds it while it sends):
    // another, GET or HEAD, is told to come back, takes none of its
    // downloads and is no failed lookup.
    let held = planted
        .replays
        .take_download(&token, true, Instant::now())
        .unwrap();
    for _ in 0..2 * REPLAY_FAILURES {
        for method in ["GET", "HEAD"] {
            assert_eq!(get(&web, method, &format!("/replays/{token}")), REPLAY_BUSY);
        }
    }
    assert!(locked(&web.replay_failures).is_empty());
    drop(held);
    // Four downloads left.
    for _ in 1..TOKEN_DOWNLOADS {
        assert!(get(&web, "GET", &format!("/replays/{token}")).ends_with(REPLAY));
    }
    assert_eq!(
        get(&web, "GET", &format!("/replays/{token}")),
        REPLAY_NOT_FOUND
    );
    // Five players' tokens of one replay, downloading at once: each gets
    // the whole file, a slot each.
    let tokens: Vec<String> = (10..10 + MAX_DOWNLOADS)
        .map(|account| self::token(&planted.replays, account))
        .collect();
    let held: Vec<_> = tokens
        .iter()
        .map(|token| {
            planted
                .replays
                .take_download(token, false, Instant::now())
                .unwrap()
        })
        .collect();
    drop(held);
    let answers: Vec<Vec<u8>> = thread::scope(|scope| {
        let running: Vec<_> = tokens
            .iter()
            .map(|token| {
                let web = &web;
                scope.spawn(move || get(web, "GET", &format!("/replays/{token}")))
            })
            .collect();
        running
            .into_iter()
            .map(|thread| thread.join().unwrap())
            .collect()
    });
    for answer in answers {
        assert!(answer.starts_with(b"HTTP/1.0 200 OK\r\n"));
        assert!(answer.ends_with(REPLAY));
    }
    assert_eq!(web.replay_downloads.load(Ordering::Acquire), 0);
}

#[test]
fn no_logged_value_of_a_request_can_start_a_line() {
    // A `Range` with a bare `\n` and other control characters, read by the
    // page's own reader: the header split keeps them in the value.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let raw = format!(
        "GET /replays/{} HTTP/1.1\r\nRange: bytes=0-\nINFO forged line\r\u{1b}[2J\0\r\n\r\n",
        "0".repeat(32)
    );
    let client = thread::spawn(move || {
        let mut stream = TcpStream::connect(address).unwrap();
        stream.write_all(raw.as_bytes()).unwrap();
        stream
    });
    let (mut stream, _) = listener.accept().unwrap();
    let mut request = read_request(&mut stream).unwrap();
    drop(client.join().unwrap());
    assert!(request.range.contains('\n'));
    request.client = Some("203.0.113.9".parse().unwrap());
    let line = replay_log_line(&request, MATCH, &"ab".repeat(16));
    assert!(!line.chars().any(char::is_control), "{line:?}");
    assert!(
        line.contains(r"bytes=0-\nINFO forged line\r\u{1b}[2J\0"),
        "{line}"
    );
    assert!(line.contains("token ababab…"), "{line}");
    assert!(!line.contains(&"ab".repeat(4)), "{line}");
}

#[test]
fn replays_off_serve_none() {
    let planted = planted("off");
    let token = token(&planted.replays, 1);
    let off = web(None);
    assert_eq!(
        get(&off, "GET", &format!("/replays/{token}")),
        REPLAY_NOT_FOUND
    );
}

/// Every other route of the page, with the same hostile list after it:
/// none reads a file a request names, so none answers with a private file
/// (or the replay). `/download` serves only the configured archive (its own
/// test); with no archive here it is a "not found" page, and `/resources/`
/// (the blobs of the updaters' restore of resources.db, gone) is one too.
#[test]
fn no_other_route_reaches_a_private_file() {
    let planted = planted("routes");
    let web = web(Some(planted.replays.clone()));
    let token = token(&planted.replays, 1);
    let blob = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    let routes = [
        "/".to_owned(),
        "/download".to_owned(),
        format!("/resources/{blob}"),
        "/api/stats".to_owned(),
        "/patches".to_owned(),
        "/patch-sizes".to_owned(),
        "/api/client-files".to_owned(),
        "/launcher".to_owned(),
        "/launcher/places/en".to_owned(),
        "/exchange".to_owned(),
        "/hidden".to_owned(),
    ];
    let id = format!("{MATCH:08x}");
    let tails = [
        String::new(),
        "/".into(),
        "/..".into(),
        "/../replays/".to_owned() + &id + ".sur",
        "/../../.env".into(),
        "/..%2f..%2f.env".into(),
        "/%2e%2e/%2e%2e/srp.db".into(),
        "\\..\\srp.db".into(),
        "%5c..%5csrp.db".into(),
        "//srp.db".into(),
        format!("?file=../replays/{id}.sur"),
        format!("?token={token}"),
        "%00".into(),
        "\0".into(),
        format!("/{token}"),
        format!("/{id}.json"),
        format!("/rec026g_20261015-120000_{id}.srprec"),
    ];
    for route in &routes {
        for tail in &tails {
            for method in ["GET", "HEAD", "POST"] {
                let target = format!("{route}{tail}");
                let answer = get(&web, method, &target);
                assert!(!holds(&answer, SECRET.as_bytes()), "{method} {target:?}");
                assert!(!holds(&answer, REPLAY), "{method} {target:?}");
                assert!(
                    !holds(&answer, b"account_ids") && !holds(&answer, b"sha256\":"),
                    "{method} {target:?}"
                );
            }
        }
    }
    // The blobs of the updaters' restore of resources.db are no longer
    // served: they are the page's "not found".
    for method in ["GET", "HEAD"] {
        let answer = get(&web, method, &format!("/resources/{blob}"));
        assert!(answer.starts_with(b"HTTP/1.0 404 Not Found\r\n"), "{method}");
    }
}

/// `/bot-data`: the list of the bots' data files, one of them from a `Range`, and a 404 for any path not listed (a
/// file beside the listed ones among them).
#[test]
fn bot_data_lists_and_hands_out_only_its_files() {
    let root = std::env::temp_dir().join(format!("srp-web-bot-data-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("built")).unwrap();
    std::fs::write(root.join("level_01_day_4.mapdata"), b"MAP BYTES").unwrap();
    std::fs::write(root.join("built").join("grid-0123456789abcdef.bin"), b"0123456789").unwrap();
    std::fs::write(root.join("srp.db"), format!("{SECRET} file")).unwrap();
    let bot_data = Arc::new(crate::BotData::new(vec![
        ("level_01_day_4.mapdata".into(), root.join("level_01_day_4.mapdata")),
        ("built/grid-0123456789abcdef.bin".into(), root.join("built").join("grid-0123456789abcdef.bin")),
        ("../srp.db".into(), root.join("srp.db")),
    ], &[]));
    let web = Web {
        game: Game {
            bot_data,
            ..quiet_game()
        },
        ..web(None)
    };

    let list = String::from_utf8(get(&web, "GET", "/bot-data")).unwrap();
    let body = list.split_once("\r\n\r\n").unwrap().1;
    assert!(list.starts_with("HTTP/1.0 200 OK\r\n"), "{list}");
    assert_eq!(
        body,
        "level_01_day_4.mapdata 966c1a2a0aa66c64fdb5325fe43effcb04498049221744e54bff99ba9b450c04 9\n\
         built/grid-0123456789abcdef.bin 84d89877f0d4041efb6bf91a16f0248f2fd573e6af05c19f96bedb9f882f7882 10\n"
    );

    let part = get_with(&web, "/bot-data/built/grid-0123456789abcdef.bin", "Range: bytes=4-\r\n");
    assert!(part.starts_with(b"HTTP/1.0 206 Partial Content\r\n"));
    assert!(holds(&part, b"Content-Range: bytes 4-9/10\r\nContent-Length: 6\r\n"));
    assert!(part.ends_with(b"\r\n\r\n456789"));
    let whole = get(&web, "GET", "/bot-data/level_01_day_4.mapdata");
    assert!(whole.starts_with(b"HTTP/1.0 200 OK\r\n") && whole.ends_with(b"\r\n\r\nMAP BYTES"));

    for unlisted in ["/bot-data/srp.db", "/bot-data/../srp.db", "/bot-data/built", "/bot-data/", "/bot-data/x"] {
        let answer = get(&web, "GET", unlisted);
        assert!(answer.starts_with(b"HTTP/1.0 404 Not Found\r\n"), "{unlisted}");
        assert!(!holds(&answer, SECRET.as_bytes()), "{unlisted}");
    }
    let none = self::web(None);
    assert!(get(&none, "GET", "/bot-data").starts_with(b"HTTP/1.0 404 Not Found\r\n"));
    let _ = std::fs::remove_dir_all(root);
}

/// The bots' files that every map needs have places of their own: the maps' downloads never keep them out, nor they the maps'.
/// Whoever finds the places of his file taken is told to come later, as before.
#[test]
fn the_files_every_map_needs_have_places_of_their_own() {
    let root = std::env::temp_dir().join(format!("srp-web-bot-places-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let names = ["bot-grass.json", "bot-leaves.bin", "bot-routes.json", "level_01_day_4.mapdata"];
    for name in names {
        std::fs::write(root.join(name), name).unwrap();
    }
    let files = names.map(|name| (name.to_owned(), root.join(name))).to_vec();
    let bot_data = Arc::new(crate::BotData::new(files, &["bot-leaves.bin", "bot-grass.json"]));
    let web = Web { game: Game { bot_data, ..quiet_game() }, ..web(None) };
    // `count` downloads of the file under way, as `Web::send_file` holds them.
    let busy = |name: &str, count: u32| -> Vec<crate::Slot<'_>> {
        let (_, (slots, _)) = web.game.bot_data.file(&format!("/bot-data/{name}")).unwrap();
        slots.fetch_add(count, Ordering::AcqRel);
        (0..count).map(|_| crate::Slot(slots)).collect()
    };
    let given = |name: &str| {
        let answer = get(&web, "GET", &format!("/bot-data/{name}"));
        let whole = answer.starts_with(b"HTTP/1.0 200 OK\r\n") && answer.ends_with(name.as_bytes());
        assert!(whole || answer.starts_with(b"HTTP/1.0 503 Service Unavailable\r\nRetry-After: 60\r\n"), "{name}");
        whole
    };

    let maps = busy("level_01_day_4.mapdata", 5);
    assert_eq!(names.map(given), [true, true, false, false], "five map files busy");
    drop(maps);
    // Four of the two together, whichever: the next of either waits, and the maps do not.
    let (leaves, grass) = (busy("bot-leaves.bin", 3), busy("bot-grass.json", 1));
    assert_eq!(names.map(given), [false, false, true, true], "four of them busy");
    drop(grass);
    assert_eq!(names.map(given), [true, true, true, true], "one of them done");
    drop(leaves);
    let _ = std::fs::remove_dir_all(root);
}

fn get_with(web: &Web, target: &str, header: &str) -> Vec<u8> {
    exchange(
        web,
        format!("GET {target} HTTP/1.1\r\nHost: skhid.test\r\n{header}\r\n").as_bytes(),
    )
}
