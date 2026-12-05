//! The S3 tier against a store in the test: a small HTTP server that keeps objects in memory, answers as S3 does (GET, PUT
//! with `If-None-Match: *`, DELETE, ListObjectsV2 in pages of two) and checks every request's AWS signature (SigV4) with the
//! test's secret, as a real store would. The requests go out through the real `curl`.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

use sha2::Digest;

use super::*;
use crate::tests::{built_file, segment_bytes, temp_dir};
use crate::{Fetched, MapCache, Role, Stored, Tier};

const ID: &str = "test-key-id";
const SECRET: &str = "test-secret-0123456789";

#[derive(Default)]
struct State {
    objects: BTreeMap<String, Vec<u8>>,
    /// Every request's head, as received.
    heads: Vec<String>,
    /// Requests whose signature did not check, with why.
    refused: Vec<String>,
    signed: bool,
}

fn sha256_hex(bytes: &[u8]) -> String {
    crate::hex(&sha2::Sha256::digest(bytes))
}

fn hmac(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut block = [0u8; 64];
    if key.len() > 64 {
        block[..32].copy_from_slice(&sha2::Sha256::digest(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let pad = |byte: u8| block.iter().map(|b| b ^ byte).collect::<Vec<u8>>();
    let inner = sha2::Sha256::new().chain_update(pad(0x36)).chain_update(data).finalize();
    sha2::Sha256::new().chain_update(pad(0x5c)).chain_update(inner).finalize().to_vec()
}

/// Whether the request's `Authorization` is the SigV4 signature of what it sent, with [`SECRET`].
fn check_signature(method: &str, target: &str, headers: &BTreeMap<String, String>, body: &[u8]) -> Result<(), String> {
    let auth = headers.get("authorization").ok_or("no Authorization")?;
    let rest = auth.strip_prefix("AWS4-HMAC-SHA256 ").ok_or("not AWS4-HMAC-SHA256")?;
    let field = |name: &str| {
        rest.split(',').map(str::trim).find_map(|p| p.strip_prefix(&format!("{name}="))).ok_or(format!("no {name}"))
    };
    let (credential, signed_headers, signature) = (field("Credential")?, field("SignedHeaders")?, field("Signature")?);
    let mut scope = credential.split('/');
    if scope.next() != Some(ID) {
        return Err("another key id".into());
    }
    let (date, region, service) = (scope.next().ok_or("no date")?, scope.next().ok_or("no region")?, scope.next().ok_or("no service")?);
    if region != "auto" || service != "s3" {
        return Err(format!("scope {region}/{service}"));
    }
    let payload = headers.get("x-amz-content-sha256").ok_or("no x-amz-content-sha256")?;
    if *payload != sha256_hex(body) {
        return Err("x-amz-content-sha256 is not the body's".into());
    }
    if !signed_headers.split(';').any(|h| h == "x-amz-content-sha256") {
        return Err("x-amz-content-sha256 not signed".into());
    }
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let mut pairs: Vec<(&str, &str)> = query.split('&').filter(|p| !p.is_empty()).map(|p| p.split_once('=').unwrap_or((p, ""))).collect();
    pairs.sort();
    let query: Vec<String> = pairs.iter().map(|(k, v)| format!("{k}={v}")).collect();
    let canonical_headers: String = signed_headers
        .split(';')
        .map(|h| format!("{h}:{}\n", headers.get(h).map_or("", |v| v.trim())))
        .collect();
    let canonical = format!("{method}\n{path}\n{}\n{canonical_headers}\n{signed_headers}\n{payload}", query.join("&"));
    let amz_date = headers.get("x-amz-date").ok_or("no x-amz-date")?;
    let to_sign = format!("AWS4-HMAC-SHA256\n{amz_date}\n{date}/{region}/{service}/aws4_request\n{}", sha256_hex(canonical.as_bytes()));
    let mut key = hmac(format!("AWS4{SECRET}").as_bytes(), date.as_bytes());
    for part in [region, service, "aws4_request"] {
        key = hmac(&key, part.as_bytes());
    }
    let expected = crate::hex(&hmac(&key, to_sign.as_bytes()));
    if expected != signature {
        return Err(format!("signature does not check; canonical request:\n{canonical}"));
    }
    Ok(())
}

/// `%XX` decoded.
fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() && let Ok(b) = u8::from_str_radix(&text[i + 1..i + 3], 16) {
            out.push(b);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap()
}

fn respond(stream: &mut TcpStream, status: u32, body: &[u8]) {
    let reason = match status {
        200 => "OK",
        204 => "No Content",
        403 => "Forbidden",
        404 => "Not Found",
        412 => "Precondition Failed",
        _ => "Other",
    };
    let head = format!("HTTP/1.1 {status} {reason}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body);
}

fn serve(mut stream: TcpStream, state: &Mutex<State>) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut head = String::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            return;
        }
        head.push_str(&line);
        if line == "\r\n" {
            break;
        }
    }
    let mut lines = head.lines();
    let mut first = lines.next().unwrap_or_default().split(' ');
    let (method, target) = (first.next().unwrap_or_default().to_owned(), first.next().unwrap_or_default().to_owned());
    let headers: BTreeMap<String, String> = lines
        .filter_map(|l| l.split_once(':'))
        .map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().to_owned()))
        .collect();
    let length: usize = headers.get("content-length").and_then(|l| l.parse().ok()).unwrap_or(0);
    let mut body = vec![0u8; length];
    reader.read_exact(&mut body).unwrap();
    let mut state = state.lock().unwrap();
    state.heads.push(head.clone());
    if state.signed {
        if let Err(why) = check_signature(&method, &target, &headers, &body) {
            state.refused.push(format!("{method} {target}: {why}"));
            respond(&mut stream, 403, b"<Error><Code>SignatureDoesNotMatch</Code></Error>");
            return;
        }
    } else if headers.contains_key("authorization") {
        state.refused.push(format!("{method} {target}: signed on an anonymous store"));
    }
    let (path, query) = target.split_once('?').unwrap_or((&target, ""));
    let key = path.strip_prefix("/bucket/").map(str::to_owned);
    match (method.as_str(), key) {
        ("GET", None) if path == "/bucket" => {
            let params: BTreeMap<&str, String> =
                query.split('&').filter_map(|p| p.split_once('=')).map(|(k, v)| (k, decode(v))).collect();
            let prefix = params.get("prefix").cloned().unwrap_or_default();
            let after = params.get("continuation-token").cloned().unwrap_or_default();
            let keys: Vec<(&String, &Vec<u8>)> =
                state.objects.iter().filter(|(k, _)| k.starts_with(&prefix) && **k > after).collect();
            let page = &keys[..keys.len().min(2)];
            let mut xml = String::from("<?xml version=\"1.0\"?><ListBucketResult>");
            for (k, v) in page {
                xml.push_str(&format!("<Contents><Key>{k}</Key><LastModified>2026-12-05T18:30:15.000Z</LastModified><Size>{}</Size></Contents>", v.len()));
            }
            if keys.len() > 2 {
                xml.push_str(&format!("<IsTruncated>true</IsTruncated><NextContinuationToken>{}</NextContinuationToken>", page[1].0));
            } else {
                xml.push_str("<IsTruncated>false</IsTruncated>");
            }
            xml.push_str("</ListBucketResult>");
            respond(&mut stream, 200, xml.as_bytes());
        }
        ("GET", Some(key)) => match state.objects.get(&key) {
            Some(bytes) => {
                let bytes = bytes.clone();
                respond(&mut stream, 200, &bytes);
            }
            None => respond(&mut stream, 404, b"<Error><Code>NoSuchKey</Code></Error>"),
        },
        ("PUT", Some(key)) => {
            // As S3: a PUT without the condition overwrites; with `If-None-Match: *`, a taken name answers 412.
            let conditional = headers.get("if-none-match").map(String::as_str) == Some("*");
            if !conditional {
                state.refused.push(format!("PUT {key} without If-None-Match: *"));
            }
            match state.objects.entry(key) {
                std::collections::btree_map::Entry::Occupied(_) if conditional => {
                    respond(&mut stream, 412, b"<Error><Code>PreconditionFailed</Code></Error>");
                }
                std::collections::btree_map::Entry::Occupied(mut slot) => {
                    slot.insert(body);
                    respond(&mut stream, 200, b"");
                }
                std::collections::btree_map::Entry::Vacant(slot) => {
                    slot.insert(body);
                    respond(&mut stream, 200, b"");
                }
            }
        }
        ("DELETE", Some(key)) => {
            state.objects.remove(&key);
            respond(&mut stream, 204, b"");
        }
        _ => respond(&mut stream, 400, b"bad request"),
    }
}

/// A store at `http://127.0.0.1:<port>/bucket`, served on a thread of its own.
fn fake_store(signed: bool) -> (String, Arc<Mutex<State>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/bucket", listener.local_addr().unwrap());
    let state = Arc::new(Mutex::new(State { signed, ..State::default() }));
    let served = state.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            serve(stream, &served);
        }
    });
    (base, state)
}

fn keys_file(dir: &Path) -> PathBuf {
    let file = dir.join("keys");
    std::fs::write(&file, format!("{ID}:{SECRET}\n")).unwrap();
    file
}

#[test]
fn objects_go_in_once_come_out_whole_and_list_in_pages() {
    let work = temp_dir("s3");
    let (base, state) = fake_store(true);
    let store = S3::new(&base, "auto", Some(&keys_file(&work)), PathBuf::from("curl")).unwrap();
    assert!(!store.describe().contains(SECRET));
    let (a, b) = (work.join("a"), work.join("b"));
    std::fs::write(&a, b"first").unwrap();
    std::fs::write(&b, b"second").unwrap();
    assert_eq!(store.put_new("built/x.bin", &a).unwrap(), Put::Stored);
    assert_eq!(store.put_new("built/x.bin", &b).unwrap(), Put::Taken);
    for (i, name) in ["memo/w/1.seg", "memo/w/2.seg", "memo/w/3.seg", "memo/v/1.seg"].iter().enumerate() {
        std::fs::write(&a, vec![b'x'; i + 1]).unwrap();
        assert_eq!(store.put_new(name, &a).unwrap(), Put::Stored);
    }
    let out = work.join("out");
    assert!(store.get("built/x.bin", &out).unwrap());
    assert_eq!(std::fs::read(&out).unwrap(), b"first");
    assert!(!store.get("built/none.bin", &out).unwrap());
    assert!(!out.exists());
    let listed = store.list("memo/w/").unwrap();
    assert_eq!(listed.iter().map(|l| (l.path.as_str(), l.size)).collect::<Vec<_>>(), [("memo/w/1.seg", 1), ("memo/w/2.seg", 2), ("memo/w/3.seg", 3)]);
    assert_eq!(listed[0].modified, parse_time("2026-12-05T18:30:15Z").unwrap());
    assert_eq!(store.list("").unwrap().len(), 5);
    store.delete("memo/w/1.seg").unwrap();
    store.delete("memo/w/1.seg").unwrap();
    assert_eq!(store.list("memo/w/").unwrap().len(), 2);
    let state = state.lock().unwrap();
    assert!(state.refused.is_empty(), "{:#?}", state.refused);
    assert!(state.heads.iter().all(|h| !h.contains(SECRET)), "the secret went out");
    drop(state);
    let _ = std::fs::remove_dir_all(work);
}

#[test]
fn a_wrong_secret_is_refused_and_reported() {
    let work = temp_dir("s3-wrong");
    let (base, _state) = fake_store(true);
    let keys = work.join("keys");
    std::fs::write(&keys, format!("{ID}:not-the-secret")).unwrap();
    let store = S3::new(&base, "auto", Some(&keys), PathBuf::from("curl")).unwrap();
    let why = store.get("built/x.bin", &work.join("out")).unwrap_err();
    assert!(why.contains("HTTP 403") && !why.contains("not-the-secret"), "{why}");
    let _ = std::fs::remove_dir_all(work);
}

#[test]
fn an_anonymous_store_is_read_without_a_signature() {
    let work = temp_dir("s3-anon");
    let (base, state) = fake_store(false);
    state.lock().unwrap().objects.insert("built/x.bin".into(), b"open".to_vec());
    let store = S3::new(&base, "auto", None, PathBuf::from("curl")).unwrap();
    assert!(store.get("built/x.bin", &work.join("out")).unwrap());
    assert!(state.lock().unwrap().refused.is_empty());
    let _ = std::fs::remove_dir_all(work);
}

#[test]
fn a_build_stores_through_the_store_and_another_machine_fetches_from_it() {
    let work = temp_dir("s3-cache");
    let (base, state) = fake_store(true);
    let keys = keys_file(&work);
    let tier = |dir: &str, push: bool| {
        let s3 = S3::new(&base, "auto", Some(&keys), PathBuf::from("curl")).unwrap();
        MapCache::new(
            vec![
                Tier { backend: Box::new(crate::local::Dir::new(work.join(dir))), role: Role::Own },
                Tier { backend: Box::new(s3), role: Role::Shared },
            ],
            push,
            dir,
        )
    };
    let grid = work.join("grid.bin");
    built_file(&grid, mapdata::built::GRID_MAGIC, 7, b"a grid");
    let path = "built/grid-0000000000000007.bin";
    let builder = tier("builder", true);
    assert_eq!(builder.store(path, &grid, &[("made", "full")]).unwrap(), vec![Stored::New, Stored::New]);
    let memo = work.join("memo-builder");
    std::fs::create_dir_all(&memo).unwrap();
    std::fs::write(memo.join("rims.1-1.seg"), segment_bytes("rims", &[(9, b"r")])).unwrap();
    assert_eq!(builder.push_memo("0011223344556677", &memo).unwrap().moved, 2);
    builder.record_uses().unwrap();

    let dev = tier("dev", false);
    let dest = work.join("built/grid-0000000000000007.bin");
    assert_eq!(dev.fetch(path, &dest).unwrap(), Fetched::Hit { tier: 1 });
    assert_eq!(std::fs::read(&dest).unwrap(), std::fs::read(&grid).unwrap());
    assert_eq!(dev.pull_memo("0011223344556677", &work.join("memo-dev")).unwrap().moved, 1);
    // The developer's run wrote nothing to the store.
    let objects = state.lock().unwrap().objects.len();
    dev.record_uses().unwrap();
    assert_eq!(state.lock().unwrap().objects.len(), objects);
    assert!(state.lock().unwrap().objects.keys().any(|k| k.starts_with("uses/")));
    let refused = state.lock().unwrap().refused.clone();
    assert!(refused.is_empty(), "{refused:#?}");
    let _ = std::fs::remove_dir_all(work);
}

#[test]
fn listings_and_times_parse() {
    let xml = "<ListBucketResult><Contents><Key>a/b</Key><LastModified>2026-12-05T00:00:01.000Z</LastModified><Size>5</Size>\
               </Contents><IsTruncated>true</IsTruncated><NextContinuationToken>tok</NextContinuationToken></ListBucketResult>";
    let (objects, next) = parse_listing(xml).unwrap();
    assert_eq!(objects, [Listed { path: "a/b".into(), size: 5, modified: 1_796_428_801 }]);
    assert_eq!(next.as_deref(), Some("tok"));
    assert!(parse_listing("<IsTruncated>true</IsTruncated>").is_err());
    assert_eq!(encode("memo/w x"), "memo%2Fw%20x");
}
