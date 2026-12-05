//! The ssh tier against a stand-in for ssh: a script that takes ssh's options up to `--`, the host, and runs the remote
//! command here with `sh -c`, as sshd runs it with the user's shell. So the host's scripts run for real (`df`, `du`, `find`,
//! `ln`, `sha256sum`), in a folder of the test. `nice` and `ionice` are stand-ins too, which refuse any other classes than
//! the idle ones, so a command that would not run as a guest on the live host fails the test.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use super::*;
use crate::tests::{built_file, temp_dir};
use crate::{Fetched, MapCache, Role, Stored, Tier};

const HOST: &str = "cache-host";

/// The stand-in ssh in `dir`, its log of every call (one line: all its arguments), and the host's folder.
struct Fake {
    ssh: PathBuf,
    log: PathBuf,
    root: PathBuf,
}

fn script(path: &Path, text: &str) {
    std::fs::write(path, text).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn fake(dir: &Path) -> Fake {
    let shims = dir.join("shims");
    std::fs::create_dir_all(&shims).unwrap();
    script(&shims.join("nice"), "#!/bin/sh\n[ \"$1\" = -n ] && [ \"$2\" = 19 ] || { echo \"nice: $*\" >&2; exit 97; }\nshift 2\nexec \"$@\"\n");
    script(&shims.join("ionice"), "#!/bin/sh\n[ \"$1\" = -c3 ] || { echo \"ionice: $*\" >&2; exit 98; }\nshift\nexec \"$@\"\n");
    let log = dir.join("ssh.log");
    let ssh = dir.join("ssh");
    script(
        &ssh,
        &format!(
            "#!/bin/sh\nprintf '%s' \"$*\" | tr '\\n' ' ' >> '{log}'\necho >> '{log}'\nwhile [ \"$#\" -gt 0 ] && [ \"$1\" != -- ]; do shift; done\nshift\n\
             if [ \"$1\" != {HOST} ]; then echo \"ssh: Could not resolve hostname $1\" >&2; exit 255; fi\nshift\n\
             PATH='{shims}':$PATH exec sh -c \"$*\"\n",
            log = log.display(),
            shims = shims.display()
        ),
    );
    let root = dir.join("host/srv/srp-map-cache");
    std::fs::create_dir_all(&root).unwrap();
    Fake { ssh, log, root }
}

impl Fake {
    fn tier(&self) -> Ssh {
        Ssh::new(HOST, self.root.to_str().unwrap(), self.ssh.clone()).unwrap()
    }

    fn calls(&self) -> Vec<String> {
        std::fs::read_to_string(&self.log).unwrap_or_default().lines().map(str::to_owned).collect()
    }

    /// Files under the host's folder, dot names too.
    fn files(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut todo = vec![self.root.clone()];
        while let Some(dir) = todo.pop() {
            for entry in std::fs::read_dir(dir).unwrap().filter_map(Result::ok) {
                if entry.file_type().unwrap().is_dir() {
                    todo.push(entry.path());
                } else {
                    out.push(entry.path().strip_prefix(&self.root).unwrap().to_string_lossy().into_owned());
                }
            }
        }
        out.sort();
        out
    }
}

#[test]
fn objects_go_in_once_come_out_whole_list_and_go() {
    let work = temp_dir("ssh");
    let fake = fake(&work);
    let store = fake.tier();
    let (a, b, out) = (work.join("a"), work.join("b"), work.join("out"));
    std::fs::write(&a, b"first").unwrap();
    std::fs::write(&b, b"second, longer").unwrap();
    assert_eq!(store.put_new("built/x.bin", &a).unwrap(), Put::Stored);
    // A taken name keeps its bytes.
    assert_eq!(store.put_new("built/x.bin", &b).unwrap(), Put::Taken);
    assert!(store.get("built/x.bin", &out).unwrap());
    assert_eq!(std::fs::read(&out).unwrap(), b"first");
    assert!(!store.get("built/none.bin", &out).unwrap());
    assert!(!out.exists());
    for (i, name) in ["release/w/1.bin", "release/w/2.bin", "release/w/3.bin", "release/v/1.bin"].iter().enumerate() {
        std::fs::write(&a, vec![b'x'; i + 1]).unwrap();
        assert_eq!(store.put_new(name, &a).unwrap(), Put::Stored);
    }
    let listed = store.list("release/w/").unwrap();
    assert_eq!(
        listed.iter().map(|l| (l.path.as_str(), l.size)).collect::<Vec<_>>(),
        [("release/w/1.bin", 1), ("release/w/2.bin", 2), ("release/w/3.bin", 3)]
    );
    assert!(listed.iter().all(|l| l.modified.abs_diff(crate::now_s()) < 600));
    assert_eq!(store.list("release/").unwrap().len(), 4);
    assert_eq!(store.list("built/x").unwrap().len(), 1);
    assert_eq!(store.list("").unwrap().len(), 5);
    assert!(store.list("nothing/").unwrap().is_empty());
    // A read changes nothing on the host: an object's time is its store's (uses are the writers' use lists).
    let set = std::process::Command::new("touch").arg("-d").arg("@1000000000").arg(fake.root.join("release/v/1.bin")).status();
    assert!(set.unwrap().success());
    assert!(store.get("release/v/1.bin", &out).unwrap());
    store.touch(&["release/v/1.bin".to_owned()]);
    assert_eq!(store.list("release/v/").unwrap()[0].modified, 1_000_000_000);
    // The folders a store makes are group-writable (another writer's stores and gc), whatever the caller's umask.
    for folder in ["built", "release/w", "release/v"] {
        let mode = std::fs::metadata(fake.root.join(folder)).unwrap().permissions().mode();
        assert_eq!(mode & 0o070, 0o070, "{folder}: {mode:o}");
    }
    store.delete_all(&["release/w/1.bin".to_owned(), "release/w/2.bin".to_owned(), "release/w/none.bin".to_owned()]).unwrap();
    store.delete("release/w/1.bin").unwrap();
    assert_eq!(store.list("release/w/").unwrap().len(), 1);
    // Stored files are read-only, and no file under way is left.
    let mode = std::fs::metadata(fake.root.join("built/x.bin")).unwrap().permissions().mode();
    assert_eq!(mode & 0o222, 0, "{mode:o}");
    assert!(fake.files().iter().all(|f| !f.contains(".part")), "{:?}", fake.files());
    // Every call: no questions, and the remote command as a guest of the live game.
    let calls = fake.calls();
    assert!(calls.len() > 10);
    for call in &calls {
        assert!(call.contains("-o BatchMode=yes") && call.contains(&format!("-- {HOST} {NICE} sh -c ")), "{call}");
    }
    let _ = std::fs::remove_dir_all(work);
}

#[test]
fn a_file_that_does_not_arrive_whole_is_not_stored() {
    let work = temp_dir("ssh-whole");
    let fake = fake(&work);
    let store = fake.tier();
    let file = work.join("f");
    std::fs::write(&file, b"twelve bytes").unwrap();
    let (sha256, size) = crate::sha256_file(&file).unwrap();
    let why = store.put_checked("built/a.bin", &file, size + 1, &sha256).unwrap_err();
    assert!(why.contains("received 12 of 13 bytes"), "{why}");
    let why = store.put_checked("built/a.bin", &file, size, &"0".repeat(64)).unwrap_err();
    assert!(why.contains("other bytes than sent"), "{why}");
    assert!(fake.files().is_empty(), "{:?}", fake.files());
    assert_eq!(store.put_checked("built/a.bin", &file, size, &sha256).unwrap(), Put::Stored);
    let _ = std::fs::remove_dir_all(work);
}

#[test]
fn a_store_that_would_fill_the_disk_or_pass_the_cap_is_refused() {
    let work = temp_dir("ssh-guards");
    let fake = fake(&work);
    let file = work.join("f");
    std::fs::write(&file, vec![7u8; 4096]).unwrap();
    let floor = fake.tier().with_limits(u64::MAX >> 12, 1 << 30);
    let why = floor.put_new("built/a.bin", &file).unwrap_err();
    assert!(why.contains("the disk would have under"), "{why}");
    let cap = fake.tier().with_limits(0, 2);
    let why = cap.put_new("built/a.bin", &file).unwrap_err();
    assert!(why.contains("run gc"), "{why}");
    assert!(fake.files().is_empty(), "{:?}", fake.files());
    assert_eq!(fake.tier().with_limits(0, 1 << 30).put_new("built/a.bin", &file).unwrap(), Put::Stored);
    let _ = std::fs::remove_dir_all(work);
}

#[test]
fn a_host_out_of_reach_or_a_missing_folder_is_an_error_not_a_miss() {
    let work = temp_dir("ssh-reach");
    let fake = fake(&work);
    let away = Ssh::new("elsewhere", "/srv/srp-map-cache", fake.ssh.clone()).unwrap();
    let why = away.get("built/x.bin", &work.join("out")).unwrap_err();
    assert!(why.contains("ssh to elsewhere failed") && why.contains("Could not resolve"), "{why}");
    assert!(!work.join("out").exists());
    // Not called again in this run: every later call fails at once, with the first failure.
    let calls = fake.calls().len();
    for _ in 0..3 {
        let why = away.list("built/").unwrap_err();
        assert!(why.contains("Could not resolve") && why.contains("not called again"), "{why}");
    }
    assert!(away.put_new("built/x.bin", &fake.ssh).unwrap_err().contains("not called again"));
    assert_eq!(fake.calls().len(), calls);
    // A script's own failure (here: no such folder) is not the host's: the next call is made.
    let no_folder = Ssh::new(HOST, work.join("none").to_str().unwrap(), fake.ssh.clone()).unwrap();
    assert!(no_folder.get("built/x.bin", &work.join("out")).is_err());
    let calls = fake.calls().len();
    assert!(no_folder.list("").is_err());
    assert_eq!(fake.calls().len(), calls + 1);
    let _ = std::fs::remove_dir_all(work);
}

#[test]
fn hosts_folders_and_paths_are_checked_before_any_call() {
    let ssh = PathBuf::from("ssh");
    // A folder must be absolute and below /: an empty one is the login's home folder, `/` the whole disk.
    for (host, root) in [
        ("-oProxyCommand=x", "/srv"),
        ("a b", "/srv"),
        ("h", "/srv/../etc"),
        ("h", "/srv;rm"),
        ("", "/srv"),
        ("h", ""),
        ("h", "/"),
        ("h", "//"),
        ("h", "cache"),
        ("h", "-x"),
        ("h", "/srv/./x"),
    ] {
        assert!(Ssh::new(host, root, ssh.clone()).is_err(), "{host} {root}");
    }
    let store = Ssh::new("user@host-1.example", "/srv/srp-map-cache/", ssh.clone()).unwrap();
    assert_eq!(store.describe(), "ssh:user@host-1.example:/srv/srp-map-cache");
    assert!(store.get("built/../x", Path::new("/nonexistent/x")).is_err());
    assert!(store.list("built/'x").is_err());
    let none = |_: &str| None;
    assert_eq!(Ssh::from_vars("", &none).unwrap().describe(), format!("ssh:{DEFAULT_HOST}:{DEFAULT_ROOT}"));
    assert_eq!(Ssh::from_vars("box:/cache", &none).unwrap().describe(), "ssh:box:/cache");
    assert!(Ssh::from_vars("box", &none).is_err());
    assert!(Ssh::from_vars("box:/", &none).is_err());
    assert_eq!(quote("a'b"), r"'a'\''b'");
}

/// A builder stores through the host; another machine with only read rights fetches from it into its own folder.
#[test]
fn a_build_stores_on_the_host_and_another_machine_fetches_from_it() {
    let work = temp_dir("ssh-cache");
    let fake = fake(&work);
    let cache = |name: &str, push: bool| {
        MapCache::new(
            vec![
                Tier { backend: Box::new(crate::local::Dir::new(work.join(name))), role: Role::Own },
                Tier { backend: Box::new(fake.tier()), role: Role::Shared },
            ],
            push,
            name,
        )
    };
    let grid = work.join("grid.bin");
    built_file(&grid, mapdata::built::GRID_MAGIC, 7, b"a grid");
    let path = "built/grid-0000000000000007.bin";
    let builder = cache("builder", true);
    assert_eq!(builder.store(path, &grid, &[("made", "full")]).unwrap(), vec![Stored::New, Stored::New]);
    builder.record_uses().unwrap();
    assert!(fake.root.join(path).is_file() && fake.root.join(format!("{path}.sha256")).is_file());

    let dev = cache("dev", false);
    let dest = work.join("built/grid-0000000000000007.bin");
    assert_eq!(dev.fetch(path, &dest).unwrap(), Fetched::Hit { tier: 1 });
    assert_eq!(std::fs::read(&dest).unwrap(), std::fs::read(&grid).unwrap());
    assert!(work.join("dev").join(path).is_file());
    // The developer's run wrote nothing on the host.
    let before = fake.files();
    dev.record_uses().unwrap();
    assert_eq!(fake.files(), before);
    assert!(before.iter().any(|f| f.starts_with("uses/")), "{before:?}");
    // A copy damaged on the host is refused there (and kept: it is not this machine's to drop).
    let host_copy = fake.root.join(path);
    let mut bytes = std::fs::read(&host_copy).unwrap();
    let at = bytes.len() - 6;
    bytes[at] ^= 0xff;
    std::fs::remove_file(&host_copy).unwrap();
    std::fs::write(&host_copy, &bytes).unwrap();
    let fresh = MapCache::new(vec![Tier { backend: Box::new(fake.tier()), role: Role::Shared }], false, "fresh");
    assert_eq!(fresh.fetch(path, &work.join("fresh.bin")).unwrap(), Fetched::Miss);
    assert!(host_copy.is_file());
    let _ = std::fs::remove_dir_all(work);
}
