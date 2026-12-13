//! A tier in a folder on another host, over ssh (`docs/notes/bot_map_cache.md` §1): the 0.26g host's
//! [`DEFAULT_ROOT`]. Every call is one `ssh <host> <command>` that runs a short POSIX `sh` script there; the client is the
//! system's OpenSSH, with the user's own config and agent (keys, user name, port, host key), so no key is in the repository,
//! the environment or a log. `BatchMode=yes`: ssh never asks for a password or a new host key, it fails.
//!
//! The host runs a live game, so the store is a guest there:
//! - every command runs under `nice -n 19 ionice -c3` (the idle CPU and disk classes);
//! - a store is refused when it would leave the disk under [`MIN_FREE_GB`] free or the folder over [`CAP_GB`] (`gc` keeps it
//!   near its budget; this is the floor under a missed gc).
//!
//! A store sends the file's size and sha256 with it; the host writes a name of its own (`.part-<pid>`), checks both, then
//! hard-links it to the object's name, which fails when the name is taken: nothing is overwritten, and a file cut short or
//! changed on the way is never stored.
//!
//! More than one login may write the folder: a store makes its folders group-writable (`umask 002`), and stored files are
//! read-only to all, so another writer can still delete them (gc) but no one changes them. A read records nothing on the
//! host (a reader may not own the file, and stored files are read-only): an object's time is when it was stored, and its
//! later uses are the use lists that writers' runs store (`uses/`, [`crate::gc`]).
//!
//! A host out of reach (ssh's own failure: no connection, a refused key) is not called again by this tier: every later
//! call fails at once with the first failure, so a build without the host loses one connect timeout, not one a file.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

use crate::{Backend, Listed, Put, check_path};

/// The ssh to run (default `ssh` on the PATH).
pub const SSH_ENV: &str = "SRP_MAP_CACHE_SSH";
/// The host `ssh` alone names: a `Host` entry of the user's ssh config (`docs/notes/bot_map_cache.md` §5).
pub const DEFAULT_HOST: &str = "srp-map-cache";
/// The folder on it.
pub const DEFAULT_ROOT: &str = "/srv/srp-map-cache";
/// A store is refused when the host's disk would have less free.
pub const MIN_FREE_GB: u64 = 15;
/// A store is refused when the folder would hold more (`gc`'s default budget is 10 GB).
pub const CAP_GB: u64 = 12;

/// Every remote command runs under these: the idle CPU and disk classes.
pub const NICE: &str = "nice -n 19 ionice -c3";

/// The scripts, run by `sh -c <script> srp-map-cache <arguments>`; `$1` is the folder. Exit 3: no such object (a read) or
/// the name taken (a store); 4: refused (a guard, a file that did not arrive whole); others: failed.
const GET: &str = r#"cd -- "$1" || exit 5
[ -f "$2" ] || exit 3
exec cat -- "$2""#;

/// `$2` path, `$3` size, `$4` sha256, `$5` the disk's floor and `$6` the folder's cap (kB). Folders it makes are
/// group-writable (another writer's store and gc).
const PUT: &str = r#"cd -- "$1" || exit 5
umask 002
[ -e "$2" ] && exit 3
kb=$(( ($3 + 1023) / 1024 ))
free=$(df -Pk . | awk 'NR == 2 { print $4 }')
used=$(du -sk . | awk '{ print $1 }')
if [ $(( free - kb )) -lt "$5" ]; then echo "the disk would have under $5 kB free ($free kB now)" >&2; exit 4; fi
if [ $(( used + kb )) -gt "$6" ]; then echo "the folder would hold over $6 kB ($used kB now): run gc" >&2; exit 4; fi
d=$(dirname -- "$2")
mkdir -p -- "$d" || exit 5
t="$d/.part-$$"
trap 'rm -f -- "$t"' EXIT
cat > "$t" || exit 5
n=$(wc -c < "$t")
if [ $(( n + 0 )) -ne "$3" ]; then echo "received $(( n + 0 )) of $3 bytes" >&2; exit 4; fi
s=$(sha256sum < "$t")
if [ "${s%% *}" != "$4" ]; then echo "received other bytes than sent (sha256 ${s%% *})" >&2; exit 4; fi
chmod 0444 "$t"
ln -- "$t" "$2" 2>/dev/null && exit 0
[ -e "$2" ] && exit 3
echo "cannot link $2" >&2
exit 5"#;

/// `$2` the folder under the root to list (`.` for all): `<path> TAB <size> TAB <seconds>` lines, dot names left out.
const LIST: &str = r#"cd -- "$1" || exit 5
[ -d "$2" ] || exit 0
exec find "./$2" -type f ! -name '.*' -printf '%p\t%s\t%T@\n'"#;

const DELETE: &str = r#"cd -- "$1" || exit 5
shift
exec rm -f -- "$@""#;

pub struct Ssh {
    program: PathBuf,
    host: String,
    root: String,
    min_free_kb: u64,
    cap_kb: u64,
    /// ssh's first failure in this run: the host is not called again.
    out_of_reach: OnceLock<String>,
}

/// A script's end: its exit code and what it said on stderr; or ssh's own failure (255: no connection, refused key).
struct Ran {
    code: i32,
    stdout: Vec<u8>,
    stderr: String,
}

impl Ssh {
    /// `host`: an ssh destination (a config `Host`, `user@name`); `root`: the folder there, an absolute path below `/` (an
    /// empty one would be the login's home folder, `/` the whole disk).
    pub fn new(host: &str, root: &str, program: PathBuf) -> Result<Self, String> {
        let host_fine = !host.is_empty()
            && !host.starts_with('-')
            && host.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-@".contains(&b));
        let trimmed = root.trim_end_matches('/');
        let root_fine = trimmed.starts_with('/')
            && trimmed.len() > 1
            && trimmed.split('/').all(|p| p != ".." && p != ".")
            && trimmed.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-/".contains(&b));
        if !host_fine || !root_fine {
            return Err(format!("ssh:{host}:{root}: not ssh:<host>:<folder> (an absolute folder below /)"));
        }
        Ok(Self {
            program,
            host: host.to_owned(),
            root: trimmed.to_owned(),
            min_free_kb: MIN_FREE_GB << 20,
            cap_kb: CAP_GB << 20,
            out_of_reach: OnceLock::new(),
        })
    }

    /// `spec`: `<host>:<folder>`, or empty for [`DEFAULT_HOST`] and [`DEFAULT_ROOT`]; the ssh [`SSH_ENV`] names.
    pub fn from_vars(spec: &str, var: &impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let (host, root) = if spec.is_empty() {
            (DEFAULT_HOST, DEFAULT_ROOT)
        } else {
            spec.split_once(':').ok_or_else(|| format!("ssh:{spec}: not ssh:<host>:<folder>"))?
        };
        let program = var(SSH_ENV).filter(|p| !p.is_empty()).map_or_else(|| PathBuf::from("ssh"), PathBuf::from);
        Self::new(host, root, program)
    }

    /// Other guards than [`MIN_FREE_GB`] and [`CAP_GB`] (kB).
    pub fn with_limits(mut self, min_free_kb: u64, cap_kb: u64) -> Self {
        self.min_free_kb = min_free_kb;
        self.cap_kb = cap_kb;
        self
    }

    /// Runs `script` on the host with the root and `args`, `stdin` as its input and `stdout` (none: kept) as its output.
    fn run(&self, script: &str, args: &[&str], stdin: Stdio, stdout: Option<Stdio>) -> Result<Ran, String> {
        if let Some(first) = self.out_of_reach.get() {
            return Err(format!("{first} (earlier in this run: not called again)"));
        }
        let ran = self.run_once(script, args, stdin, stdout);
        if let Err(why) = &ran {
            let _ = self.out_of_reach.set(why.clone());
        }
        ran
    }

    /// [`Self::run`]'s one call: an error is ssh's own failure (or no ssh to run).
    fn run_once(&self, script: &str, args: &[&str], stdin: Stdio, stdout: Option<Stdio>) -> Result<Ran, String> {
        let mut remote = format!("{NICE} sh -c {} srp-map-cache {}", quote(script), quote(&self.root));
        for arg in args {
            remote.push(' ');
            remote.push_str(&quote(arg));
        }
        let keep = stdout.is_none();
        let child = Command::new(&self.program)
            .args(["-T", "-o", "BatchMode=yes", "-o", "ConnectTimeout=20", "-o", "ServerAliveInterval=15"])
            .args(["-o", "ServerAliveCountMax=4", "--", &self.host, &remote])
            .stdin(stdin)
            .stdout(stdout.unwrap_or_else(Stdio::piped))
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("{}: {e}", self.program.display()))?;
        let output = child.wait_with_output().map_err(|e| format!("{}: {e}", self.program.display()))?;
        let stderr = String::from_utf8_lossy(&output.stderr).trim().chars().take(600).collect();
        let code = output.status.code().ok_or_else(|| format!("{} ended by a signal", self.program.display()))?;
        if code == 255 {
            return Err(format!("ssh to {} failed: {stderr}", self.host));
        }
        Ok(Ran { code, stdout: if keep { output.stdout } else { Vec::new() }, stderr })
    }

    fn failed(&self, what: &str, path: &str, ran: &Ran) -> String {
        format!("{what} {path} on {}: exit {}: {}", self.host, ran.code, ran.stderr)
    }

    /// [`Backend::put_new`] with the size and sha256 the host must receive.
    fn put_checked(&self, path: &str, src: &Path, size: u64, sha256: &str) -> Result<Put, String> {
        check_path(path)?;
        let file = std::fs::File::open(src).map_err(|e| format!("{}: {e}", src.display()))?;
        let (size, floor, cap) = (size.to_string(), self.min_free_kb.to_string(), self.cap_kb.to_string());
        let ran = self.run(PUT, &[path, &size, sha256, &floor, &cap], Stdio::from(file), None)?;
        match ran.code {
            0 => Ok(Put::Stored),
            3 => Ok(Put::Taken),
            4 => Err(format!("{path} refused by {}: {}", self.host, ran.stderr)),
            _ => Err(self.failed("store", path, &ran)),
        }
    }
}

/// `text` as one `sh` word.
fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

impl Backend for Ssh {
    fn describe(&self) -> String {
        format!("ssh:{}:{}", self.host, self.root)
    }

    fn get(&self, path: &str, dest: &Path) -> Result<bool, String> {
        check_path(path)?;
        let file = std::fs::File::create(dest).map_err(|e| format!("{}: {e}", dest.display()))?;
        let ran = self.run(GET, &[path], Stdio::null(), Some(Stdio::from(file)));
        match ran {
            Ok(ran) if ran.code == 0 => Ok(true),
            Ok(ran) => {
                let _ = std::fs::remove_file(dest);
                if ran.code == 3 { Ok(false) } else { Err(self.failed("read", path, &ran)) }
            }
            Err(why) => {
                let _ = std::fs::remove_file(dest);
                Err(why)
            }
        }
    }

    fn put_new(&self, path: &str, src: &Path) -> Result<Put, String> {
        let (sha256, size) = crate::sha256_file(src)?;
        self.put_checked(path, src, size, &sha256)
    }

    fn list(&self, prefix: &str) -> Result<Vec<Listed>, String> {
        if !prefix.is_empty() && !prefix.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-/".contains(&b)) {
            return Err(format!("{prefix:?}: not a cache prefix"));
        }
        // The folder the prefix is in; the files under it whose paths start with the prefix.
        let folder = prefix.rfind('/').map_or("", |cut| &prefix[..cut]);
        if !folder.is_empty() {
            check_path(folder)?;
        }
        let ran = self.run(LIST, &[if folder.is_empty() { "." } else { folder }], Stdio::null(), None)?;
        if ran.code != 0 {
            return Err(self.failed("list", prefix, &ran));
        }
        let text = String::from_utf8(ran.stdout).map_err(|_| format!("list {prefix} on {}: not text", self.host))?;
        let mut out = Vec::new();
        for line in text.lines() {
            let mut columns = line.split('\t');
            let (Some(path), Some(size), Some(time)) = (columns.next(), columns.next(), columns.next()) else {
                return Err(format!("list {prefix} on {}: {line:?}", self.host));
            };
            let path = path.trim_start_matches("./").trim_start_matches('/');
            // Dot names (a store's file under way, a folder of the host's) are not objects.
            if !path.starts_with(prefix) || path.split('/').any(|part| part.starts_with('.')) {
                continue;
            }
            let size = size.parse().map_err(|_| format!("list {prefix} on {}: {line:?}", self.host))?;
            let modified = time.split('.').next().and_then(|s| s.parse().ok()).unwrap_or(0);
            out.push(Listed { path: path.to_owned(), size, modified });
        }
        out.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(out)
    }

    fn delete(&self, path: &str) -> Result<(), String> {
        self.delete_all(&[path.to_owned()])
    }

    fn delete_all(&self, paths: &[String]) -> Result<(), String> {
        for chunk in paths.chunks(200) {
            let mut args = Vec::with_capacity(chunk.len());
            for path in chunk {
                check_path(path)?;
                args.push(path.as_str());
            }
            let ran = self.run(DELETE, &args, Stdio::null(), None)?;
            if ran.code != 0 {
                return Err(self.failed("delete", &chunk.join(" "), &ran));
            }
        }
        Ok(())
    }
}

#[cfg(all(test, unix))]
mod tests;
