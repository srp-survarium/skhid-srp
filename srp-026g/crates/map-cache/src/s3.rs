//! A tier in an S3-compatible store (Cloudflare R2, Backblaze B2, MinIO, AWS S3), spoken to through `curl` (its
//! `--aws-sigv4`): no HTTP, TLS or signing crates in the workspace. Objects are at `<endpoint>/<bucket>/<path>` (path style).
//!
//! The keys are read from a file (`SRP_MAP_CACHE_S3_KEYS`: `<key id>:<secret>`) and handed to curl on its standard input
//! (`--config -`), never on a command line, in the environment of curl, or in a log. With no keys the store is read
//! anonymously (a public bucket). A store is written with `If-None-Match: *`: a taken name answers 412 and is left as it was.
//! Every request names its body's sha256 (`x-amz-content-sha256`), which the store checks against what it received.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::{Backend, Listed, Put, check_path};

/// The file with the store's keys, `<key id>:<secret>`.
pub const KEYS_ENV: &str = "SRP_MAP_CACHE_S3_KEYS";
/// The signing region (`auto` for R2, the default).
pub const REGION_ENV: &str = "SRP_MAP_CACHE_S3_REGION";
/// The curl to run (default `curl` on the PATH).
pub const CURL_ENV: &str = "SRP_MAP_CACHE_CURL";

/// The sha256 of no bytes: a request without a body.
const EMPTY_SHA256: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

pub struct S3 {
    /// `<endpoint>/<bucket>`, no `/` at the end.
    base: String,
    region: String,
    keys: Option<Keys>,
    curl: PathBuf,
}

/// The key id and secret; Debug shows neither.
struct Keys {
    id: String,
    secret: String,
}

impl std::fmt::Debug for Keys {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Keys(..)")
    }
}

/// A curl run's answer: the HTTP status, and the response body where one was kept.
struct Answer {
    status: u32,
}

impl S3 {
    /// `base`: `https://<endpoint>/<bucket>`.
    pub fn new(base: &str, region: &str, keys_file: Option<&Path>, curl: PathBuf) -> Result<Self, String> {
        let base = base.trim_end_matches('/').to_owned();
        let (scheme, rest) = base.split_once("://").ok_or_else(|| format!("s3:{base}: not <scheme>://<endpoint>/<bucket>"))?;
        if !(scheme == "https" || scheme == "http") || !rest.contains('/') {
            return Err(format!("s3:{base}: not http(s)://<endpoint>/<bucket>"));
        }
        let keys = match keys_file {
            None => None,
            Some(file) => {
                let text = std::fs::read_to_string(file).map_err(|e| format!("{KEYS_ENV}={}: {e}", file.display()))?;
                let (id, secret) = text.trim().split_once(':').ok_or_else(|| format!("{KEYS_ENV}={}: not <key id>:<secret>", file.display()))?;
                if id.is_empty() || secret.is_empty() || [id, secret].iter().any(|s| s.contains(['"', '\\', '\n', '\r'])) {
                    return Err(format!("{KEYS_ENV}={}: not <key id>:<secret>", file.display()));
                }
                Some(Keys { id: id.to_owned(), secret: secret.to_owned() })
            }
        };
        Ok(Self { base, region: region.to_owned(), keys, curl })
    }

    /// The store at `base` with the keys, region and curl the variables name.
    pub fn from_vars(base: &str, var: &impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let keys = var(KEYS_ENV).filter(|k| !k.is_empty()).map(PathBuf::from);
        let region = var(REGION_ENV).filter(|r| !r.is_empty()).unwrap_or_else(|| "auto".to_owned());
        let curl = var(CURL_ENV).filter(|c| !c.is_empty()).map_or_else(|| PathBuf::from("curl"), PathBuf::from);
        Self::new(base, &region, keys.as_deref(), curl)
    }

    fn url(&self, path: &str) -> Result<String, String> {
        check_path(path)?;
        Ok(format!("{}/{path}", self.base))
    }

    /// Runs curl on `url` with `args`, its body to `out`; the keys and the signing in its config on stdin.
    fn curl(&self, url: &str, args: &[&str], out: &Path, body_sha256: &str) -> Result<Answer, String> {
        let mut config = String::new();
        if let Some(keys) = &self.keys {
            config.push_str(&format!("user = \"{}:{}\"\n", keys.id, keys.secret));
            config.push_str(&format!("aws-sigv4 = \"aws:amz:{}:s3\"\n", self.region));
        }
        // `-q` first: no `~/.curlrc` (a `--fail` there would turn 404 and 412 into errors). A store out of reach fails in
        // 20 s, and a transfer slower than 1 kB/s for a minute is cut: a stalled store is a miss, not a run that waits forever.
        let mut child = Command::new(&self.curl)
            .args(["-q", "--silent", "--show-error", "--globoff", "--connect-timeout", "20", "--speed-limit", "1024"])
            .args(["--speed-time", "60", "--config", "-", "--write-out", "%{http_code}", "--output"])
            .arg(out)
            .args(["--header", &format!("x-amz-content-sha256: {body_sha256}")])
            .args(args)
            .arg(url)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("{}: {e} (a curl with --aws-sigv4 is needed: {CURL_ENV})", self.curl.display()))?;
        child.stdin.take().expect("piped").write_all(config.as_bytes()).map_err(|e| format!("curl's stdin: {e}"))?;
        let output = child.wait_with_output().map_err(|e| format!("curl: {e}"))?;
        let status: u32 = String::from_utf8_lossy(&output.stdout).trim().parse().unwrap_or(0);
        if !output.status.success() || status == 0 {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("curl {url}: {} {}", output.status, stderr.trim()));
        }
        Ok(Answer { status })
    }

    /// A failed request's message: its status and the start of the store's answer.
    fn failed(&self, what: &str, url: &str, answer: &Answer, body: &Path) -> String {
        let text = std::fs::read(body).map(|b| String::from_utf8_lossy(&b[..b.len().min(300)]).into_owned()).unwrap_or_default();
        format!("{what} {url}: HTTP {} {}", answer.status, text.trim())
    }

    fn scratch(&self, what: &str) -> PathBuf {
        crate::own_name(&std::env::temp_dir(), what, "s3")
    }
}

/// `text` with every byte but the unreserved ones percent-encoded (a query value).
fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

/// The text of each `<tag>...</tag>` in `xml`, in order.
fn tags<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let (open, close) = (format!("<{tag}>"), format!("</{tag}>"));
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find(&open) {
        let after = &rest[start + open.len()..];
        let Some(end) = after.find(&close) else { break };
        out.push(&after[..end]);
        rest = &after[end + close.len()..];
    }
    out
}

/// An ISO 8601 UTC time (`2026-12-05T18:00:00.000Z`) as Unix seconds.
pub fn parse_time(text: &str) -> Option<u64> {
    let (date, time) = text.split_once('T')?;
    let mut d = date.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, day) = (d.next()??, d.next()??, d.next()??);
    let mut t = time.trim_end_matches('Z').split(':');
    let (h, min) = (t.next()?.parse::<i64>().ok()?, t.next()?.parse::<i64>().ok()?);
    let s = t.next()?.split('.').next()?.parse::<i64>().ok()?;
    let days = crate::days_from_civil(y, u32::try_from(m).ok()?, u32::try_from(day).ok()?);
    u64::try_from(days * 86_400 + h * 3600 + min * 60 + s).ok()
}

/// A listing page's objects, and the token of the next page if it is cut.
fn parse_listing(xml: &str) -> Result<(Vec<Listed>, Option<String>), String> {
    let mut out = Vec::new();
    for object in tags(xml, "Contents") {
        let key = tags(object, "Key").first().copied().ok_or("an object with no key")?;
        let size = tags(object, "Size").first().and_then(|s| s.parse().ok()).ok_or("an object with no size")?;
        let modified = tags(object, "LastModified").first().and_then(|t| parse_time(t)).unwrap_or(0);
        out.push(Listed { path: key.to_owned(), size, modified });
    }
    let truncated = tags(xml, "IsTruncated").first().is_some_and(|t| *t == "true");
    let next = tags(xml, "NextContinuationToken").first().map(|t| (*t).to_owned());
    match (truncated, next) {
        (true, None) => Err("a cut listing with no next token".into()),
        (true, next) => Ok((out, next)),
        (false, _) => Ok((out, None)),
    }
}

impl Backend for S3 {
    fn describe(&self) -> String {
        format!("s3:{}{}", self.base, if self.keys.is_some() { "" } else { " (anonymous)" })
    }

    fn get(&self, path: &str, dest: &Path) -> Result<bool, String> {
        let url = self.url(path)?;
        let answer = self.curl(&url, &[], dest, EMPTY_SHA256)?;
        match answer.status {
            200 => Ok(true),
            404 => {
                let _ = std::fs::remove_file(dest);
                Ok(false)
            }
            _ => {
                let why = self.failed("GET", &url, &answer, dest);
                let _ = std::fs::remove_file(dest);
                Err(why)
            }
        }
    }

    fn put_new(&self, path: &str, src: &Path) -> Result<Put, String> {
        let url = self.url(path)?;
        let (sha256, _) = crate::sha256_file(src)?;
        let body = self.scratch("put");
        let src = src.to_str().ok_or_else(|| format!("{}: not a UTF-8 path", src.display()))?;
        // `Expect:` off: no wait for a 100 Continue a store may not send.
        let answer = self.curl(&url, &["--upload-file", src, "--header", "If-None-Match: *", "--header", "Expect:"], &body, &sha256);
        let result = answer.and_then(|answer| match answer.status {
            200 | 201 | 204 => Ok(Put::Stored),
            // 412: the name is taken. (409, another write of the name under way, is a failure: that write may not finish.)
            412 => Ok(Put::Taken),
            _ => Err(self.failed("PUT", &url, &answer, &body)),
        });
        let _ = std::fs::remove_file(&body);
        result
    }

    fn list(&self, prefix: &str) -> Result<Vec<Listed>, String> {
        let mut out = Vec::new();
        let mut token: Option<String> = None;
        loop {
            let mut url = format!("{}?list-type=2&prefix={}", self.base, encode(prefix));
            if let Some(token) = &token {
                url.push_str(&format!("&continuation-token={}", encode(token)));
            }
            let body = self.scratch("list");
            let answer = self.curl(&url, &[], &body, EMPTY_SHA256);
            let page = answer.and_then(|answer| {
                if answer.status != 200 {
                    return Err(self.failed("LIST", &url, &answer, &body));
                }
                parse_listing(&std::fs::read_to_string(&body).map_err(|e| e.to_string())?)
            });
            let _ = std::fs::remove_file(&body);
            let (objects, next) = page?;
            out.extend(objects);
            match next {
                Some(next) => token = Some(next),
                None => return Ok(out),
            }
        }
    }

    fn delete(&self, path: &str) -> Result<(), String> {
        let url = self.url(path)?;
        let body = self.scratch("delete");
        let answer = self.curl(&url, &["--request", "DELETE"], &body, EMPTY_SHA256);
        let result = answer.and_then(|answer| match answer.status {
            200 | 204 | 404 => Ok(()),
            _ => Err(self.failed("DELETE", &url, &answer, &body)),
        });
        let _ = std::fs::remove_file(&body);
        result
    }
}

#[cfg(test)]
mod tests;
