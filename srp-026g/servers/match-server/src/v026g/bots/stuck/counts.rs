//! The bench's counts of the stuck code, one module a subject. No decision reads them.

/// The bench's counts of the drops shut ([`Stuck::failed_drop`]) and what followed in the watch: stuck again at the
/// spot within [`AGAIN_MS`], off the spot (down, or [`SPOT_M`] away), still there after [`WATCH_MS`], or killed
/// itself first. Fires less the four are the watches a new life or a new shut ended.
#[cfg(test)]
pub(crate) mod drop_shuts {
    use std::sync::atomic::{AtomicU64, Ordering};

    pub(crate) const FIRES: usize = 0;
    pub(crate) const LANDINGS: usize = 1;
    pub(crate) const AGAIN: usize = 2;
    pub(crate) const LEFT: usize = 3;
    pub(crate) const STILL: usize = 4;
    pub(crate) const SELF_KILL: usize = 5;
    /// A drop's landing a search was not kept off: the body stands at its height or under it ([`super::Stuck::shut_landings_from`]).
    pub(crate) const LIFTED: usize = 6;
    /// A search that found no way with the drops it shut, searched again without them (`unstick.drop_shut_last_resort`): a
    /// way found, no way (proof for the plays), past the poll's floors.
    pub(crate) const UNSHUT_FOUND: usize = 7;
    pub(crate) const UNSHUT_NONE: usize = 8;
    pub(crate) const UNSHUT_LEFT: usize = 9;
    /// Stuck again at the spot this soon, ms: the coordinator's 10 s.
    pub(crate) const AGAIN_MS: u32 = 10_000;
    /// Neither within this, ms: still there.
    pub(crate) const WATCH_MS: u32 = 30_000;

    static COUNTS: [AtomicU64; 10] = [const { AtomicU64::new(0) }; 10];

    pub(crate) fn count(kind: usize) {
        add(kind, 1);
    }

    pub(crate) fn add(kind: usize, n: u64) {
        COUNTS[kind].fetch_add(n, Ordering::Relaxed);
    }

    pub(crate) fn counts() -> [u64; 10] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// The bench's counts of the worlds that came [`FIX_GAP_MS`] or more after the one before: all, the stuck notes
/// after one, the off-reckoning notes after one, the stuck checks a tuned gap ended, and the stuck notes with an enemy, and with a friend, beside.
#[cfg(test)]
pub(crate) mod fix_gaps {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTS: [AtomicU64; 6] = [const { AtomicU64::new(0) }; 6];

    pub(crate) fn count(kind: usize) {
        COUNTS[kind].fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn counts() -> [u64; 6] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// The bench's counts of the stuck recovery's floor test (`UnstickTuning::escape_floor`): recoveries it was on for, escapes
/// it refused for no floor under their way, recoveries it left with no walk key, and [ledge-drop escape] escapes it took down
/// off a ledge (`Tactics::drop_free_step`).
#[cfg(test)]
pub(crate) mod escape_floors {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

    pub(crate) fn count(kind: usize) {
        COUNTS[kind].fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn counts() -> [u64; 4] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// [NV1, NV2] The bench's counts of the ladder's new steps: hops made ([`Stuck::hopped`]), hops a world showed got the body off
/// its spot ([`Stuck::seen`]), steps that had no key to press (no escape had a floor under its way and no hop landed:
/// `Bots::fixed`), and runs kept on over a gap of [`AGAIN_MS`] by a body that never left the spot ([`Stuck::walking_in`]).
#[cfg(test)]
pub(crate) mod ladder {
    use std::sync::atomic::{AtomicU64, Ordering};

    pub(crate) const HOPS: usize = 0;
    pub(crate) const FREED: usize = 1;
    pub(crate) const NO_KEYS: usize = 2;
    pub(crate) const KEPT_STILL: usize = 3;

    static COUNTS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

    pub(crate) fn count(kind: usize) {
        COUNTS[kind].fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn counts() -> [u64; 4] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// The bench's counts of the hard falls ([`Stuck::track_fall`]): bodies locked, and worlds the stuck watch kept quiet
/// for them.
#[cfg(test)]
pub(crate) mod fall_locks {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

    pub(crate) fn locked() {
        COUNTS[0].fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn paused() {
        COUNTS[1].fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn counts() -> [u64; 2] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// The bench's counts of the progress watch: bodies it stopped (activity), and those that came to the same leg again within
/// [`AGAIN_MS`] (harm: the watch did not take them off it).
#[cfg(test)]
pub(crate) mod progress_watch {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

    /// `0`: stopped one; `1`: stopped one that was at the same leg lately (also counted as stopped).
    pub(crate) fn count(again: usize) {
        COUNTS[0].fetch_add(1, Ordering::Relaxed);
        if again == 1 {
            COUNTS[1].fetch_add(1, Ordering::Relaxed);
        }
    }

    pub(crate) fn counts() -> [u64; 2] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// The bench's counts of the blind stops: ticks a bot stood for want of a world, stops a world ended, and those worlds
/// that showed the body within [`BLIND_NEEDLESS_M`] of its reckoning (the stop was needless).
#[cfg(test)]
pub(crate) mod blind {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

    pub(crate) fn count(kind: usize) {
        COUNTS[kind].fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn counts() -> [u64; 3] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// The bench's counts of the self-kills ([`SelfKillAct`]): sent, sent again,
/// barred after two.
#[cfg(test)]
pub(crate) mod self_kills {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

    pub(crate) fn count(kind: usize) {
        COUNTS[kind].fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn counts() -> [u64; 3] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}
