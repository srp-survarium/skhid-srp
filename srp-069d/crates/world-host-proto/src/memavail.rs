//! Memory this process can still use: the smaller of the system's MemAvailable and the room left in its own cgroup.
//!
//! `/proc/meminfo` is not scoped to a cgroup: inside a container, a systemd unit with MemoryMax or any memory-limited
//! cgroup it shows the whole machine (measured: 11547 MB MemAvailable inside a 1 GB cgroup with 967 MB of room). So
//! every memory gate of the world host and srp reads [`available`], which also walks the process's cgroup from
//! `/proc/self/cgroup` up to the root of the cgroup mount and takes the tightest level:
//!
//! * cgroup v2 (`0::/path`): per level `min(memory.max, memory.high)` (`max` = no limit) minus `memory.current`;
//! * cgroup v1 (a `memory` controller line): per level `memory.limit_in_bytes` (a value near 2^63 = no limit) minus
//!   `memory.usage_in_bytes`.
//!
//! A level without the files (no controller there, the real root) is skipped. `memory.current` counts page cache too,
//! so the room is a lower bound of what could be freed (conservative). Units: MB = MiB, as MemAvailable / 1024.

use std::path::{Path, PathBuf};

/// The available memory and what bound it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Avail {
    /// min of the two below (MB)
    pub mb: u64,
    pub meminfo_mb: Option<u64>,
    /// the tightest cgroup level: (its path inside the cgroup mount, the limit file, the room in MB)
    pub cgroup: Option<(String, &'static str, u64)>,
}

impl Avail {
    /// "the cgroup /x memory.max - memory.current" or "/proc/meminfo MemAvailable": what set `mb`.
    pub fn source(&self) -> String {
        match (&self.cgroup, self.meminfo_mb) {
            (Some((p, f, room)), m) if m.is_none_or(|m| *room < m) => {
                let used = if *f == "memory.limit_in_bytes" { "memory.usage_in_bytes" } else { "memory.current" };
                format!("cgroup {p} {f} - {used}")
            }
            _ => "/proc/meminfo MemAvailable".to_string(),
        }
    }
}

const MB: u64 = 1024 * 1024;
/// A v1 limit at or above this is "no limit" (the kernel shows 0x7FFFFFFFFFFFF000 rounded to the page).
const V1_UNLIMITED: u64 = 1 << 60;

fn read(p: &Path) -> Option<String> {
    std::fs::read_to_string(p).ok().map(|s| s.trim().to_string())
}

fn num(p: &Path) -> Option<u64> {
    read(p)?.parse().ok()
}

/// A v2 limit file: Some(bytes), None for `max` or a missing file.
fn v2_limit(p: &Path) -> Option<u64> {
    let s = read(p)?;
    if s == "max" { None } else { s.parse().ok() }
}

/// MemAvailable of `<root>/proc/meminfo` in MB.
pub fn meminfo_mb(root: &Path) -> Option<u64> {
    let t = std::fs::read_to_string(root.join("proc/meminfo")).ok()?;
    let line = t.lines().find(|l| l.starts_with("MemAvailable:"))?;
    let kb: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kb / 1024)
}

/// The tightest cgroup level of this process under `root` (normally "/"): (path, limit file, room in MB).
pub fn cgroup_room(root: &Path) -> Option<(String, &'static str, u64)> {
    let cg = std::fs::read_to_string(root.join("proc/self/cgroup")).ok()?;
    let mut best: Option<(String, &'static str, u64)> = None;
    let mut consider = |path: String, file: &'static str, limit: u64, used: u64| {
        let room = limit.saturating_sub(used) / MB;
        if best.as_ref().is_none_or(|b| room < b.2) {
            best = Some((path, file, room));
        }
    };
    // cgroup v2: "0::/path"
    if let Some(rel) = cg.lines().find_map(|l| l.strip_prefix("0::")) {
        let mount = root.join("sys/fs/cgroup");
        let mut rel = PathBuf::from(rel.trim_start_matches('/'));
        loop {
            let dir = mount.join(&rel);
            if let Some(used) = num(&dir.join("memory.current")) {
                let (max, high) = (v2_limit(&dir.join("memory.max")), v2_limit(&dir.join("memory.high")));
                let lim = match (max, high) {
                    (Some(m), Some(h)) if h < m => Some((h, "memory.high")),
                    (Some(m), _) => Some((m, "memory.max")),
                    (None, Some(h)) => Some((h, "memory.high")),
                    (None, None) => None,
                };
                if let Some((l, f)) = lim {
                    consider(format!("/{}", rel.display()), f, l, used);
                }
            }
            if !rel.pop() {
                break;
            }
        }
    }
    // cgroup v1: "N:memory:/path" (or "N:cpu,memory:/path")
    if let Some(rel) = cg.lines().find_map(|l| {
        let mut it = l.splitn(3, ':');
        let (_, ctrl, path) = (it.next()?, it.next()?, it.next()?);
        ctrl.split(',').any(|c| c == "memory").then_some(path)
    }) {
        let mount = root.join("sys/fs/cgroup/memory");
        let mut rel = PathBuf::from(rel.trim_start_matches('/'));
        loop {
            let dir = mount.join(&rel);
            if let (Some(l), Some(u)) = (num(&dir.join("memory.limit_in_bytes")), num(&dir.join("memory.usage_in_bytes")))
                && l < V1_UNLIMITED
            {
                consider(format!("/{}", rel.display()), "memory.limit_in_bytes", l, u);
            }
            if !rel.pop() {
                break;
            }
        }
    }
    best
}

/// The memory available to this process under `root` (normally "/"): None when neither source can be read.
pub fn available_at(root: &Path) -> Option<Avail> {
    let m = meminfo_mb(root);
    let c = cgroup_room(root);
    let mb = match (m, &c) {
        (Some(m), Some(c)) => m.min(c.2),
        (Some(m), None) => m,
        (None, Some(c)) => c.2,
        (None, None) => return None,
    };
    Some(Avail { mb, meminfo_mb: m, cgroup: c })
}

/// [`available_at`] on the real filesystem.
pub fn available() -> Option<Avail> {
    available_at(Path::new("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(name: &str, files: &[(&str, &str)]) -> PathBuf {
        let root = std::env::temp_dir().join(format!("memavail-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for (p, c) in files {
            let f = root.join(p);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, c).unwrap();
        }
        root
    }

    const MEMINFO: &str = "MemTotal:       14680064 kB\nMemFree:         1000000 kB\nMemAvailable:   11824128 kB\n";

    #[test]
    fn a_v2_cgroup_with_room_under_memavailable_binds() {
        // the M1b shape: 1 GB memory.max, 57 MB used, a big machine
        let r = tree("v2", &[
            ("proc/meminfo", MEMINFO),
            ("proc/self/cgroup", "0::/mc2-m1b-1g\n"),
            ("sys/fs/cgroup/mc2-m1b-1g/memory.max", "1073741824\n"),
            ("sys/fs/cgroup/mc2-m1b-1g/memory.high", "max\n"),
            ("sys/fs/cgroup/mc2-m1b-1g/memory.current", "59768832\n"),
        ]);
        let a = available_at(&r).unwrap();
        assert_eq!(a.meminfo_mb, Some(11547));
        assert_eq!(a.cgroup, Some(("/mc2-m1b-1g".to_string(), "memory.max", 967)));
        assert_eq!(a.mb, 967);
        assert_eq!(a.source(), "cgroup /mc2-m1b-1g memory.max - memory.current");
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn the_tightest_level_and_a_lower_memory_high_count() {
        let r = tree("walk", &[
            ("proc/meminfo", MEMINFO),
            ("proc/self/cgroup", "0::/a/b\n"),
            ("sys/fs/cgroup/a/memory.max", "2147483648\n"),
            ("sys/fs/cgroup/a/memory.high", "max\n"),
            ("sys/fs/cgroup/a/memory.current", "1932735283\n"),
            ("sys/fs/cgroup/a/b/memory.max", "max\n"),
            ("sys/fs/cgroup/a/b/memory.high", "1073741824\n"),
            ("sys/fs/cgroup/a/b/memory.current", "104857600\n"),
        ]);
        // a: 2048 - 1843.2 -> 204 MB; a/b: high 1024 - 100 -> 924 MB
        let a = available_at(&r).unwrap();
        assert_eq!(a.cgroup, Some(("/a".to_string(), "memory.max", 204)));
        assert_eq!(a.mb, 204);
        let _ = std::fs::remove_dir_all(&r);
        let r = tree("high", &[
            ("proc/meminfo", MEMINFO),
            ("proc/self/cgroup", "0::/s\n"),
            ("sys/fs/cgroup/s/memory.max", "2147483648\n"),
            ("sys/fs/cgroup/s/memory.high", "1073741824\n"),
            ("sys/fs/cgroup/s/memory.current", "0\n"),
        ]);
        assert_eq!(available_at(&r).unwrap().cgroup, Some(("/s".to_string(), "memory.high", 1024)));
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn no_limit_or_no_controller_leaves_memavailable() {
        let r = tree("none", &[
            ("proc/meminfo", MEMINFO),
            ("proc/self/cgroup", "0::/user.slice/x.scope\n"),
            ("sys/fs/cgroup/user.slice/memory.max", "max\n"),
            ("sys/fs/cgroup/user.slice/memory.high", "max\n"),
            ("sys/fs/cgroup/user.slice/memory.current", "5000000000\n"),
        ]);
        let a = available_at(&r).unwrap();
        assert_eq!((a.mb, a.cgroup.clone()), (11547, None));
        assert_eq!(a.source(), "/proc/meminfo MemAvailable");
        let _ = std::fs::remove_dir_all(&r);
        // a cgroup with more room than MemAvailable: MemAvailable binds
        let r = tree("roomy", &[
            ("proc/meminfo", "MemAvailable:   512000 kB\n"),
            ("proc/self/cgroup", "0::/big\n"),
            ("sys/fs/cgroup/big/memory.max", "8589934592\n"),
            ("sys/fs/cgroup/big/memory.current", "0\n"),
        ]);
        let a = available_at(&r).unwrap();
        assert_eq!(a.mb, 500);
        assert_eq!(a.source(), "/proc/meminfo MemAvailable");
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn a_v1_memory_controller_counts_and_unlimited_is_skipped() {
        let r = tree("v1", &[
            ("proc/meminfo", MEMINFO),
            ("proc/self/cgroup", "12:cpu,cpuacct:/docker/abc\n9:memory:/docker/abc\n0::/\n"),
            ("sys/fs/cgroup/memory/docker/abc/memory.limit_in_bytes", "536870912\n"),
            ("sys/fs/cgroup/memory/docker/abc/memory.usage_in_bytes", "268435456\n"),
            ("sys/fs/cgroup/memory/docker/memory.limit_in_bytes", "9223372036854771712\n"),
            ("sys/fs/cgroup/memory/docker/memory.usage_in_bytes", "268435456\n"),
        ]);
        let a = available_at(&r).unwrap();
        assert_eq!(a.cgroup, Some(("/docker/abc".to_string(), "memory.limit_in_bytes", 256)));
        assert_eq!(a.source(), "cgroup /docker/abc memory.limit_in_bytes - memory.usage_in_bytes");
        let _ = std::fs::remove_dir_all(&r);
    }
}
