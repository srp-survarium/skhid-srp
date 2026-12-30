//! Opt-in timings for the software renderer. Groups, cache updates and
//! tint operations can be nested. Timings are inclusive, so never sum
//! them as a frame duration. No movie data is collected.
#![forbid(unsafe_code)]

use std::{
    cell::RefCell,
    io::Write,
    sync::LazyLock,
    time::{Duration, Instant},
};

static ENABLED: LazyLock<bool> = LazyLock::new(|| {
    super::enabled() && std::env::var("SKHID_RUST_UI_PROFILE").as_deref() == Ok("1")
});

pub(super) fn enabled() -> bool {
    *ENABLED
}

// Keep the array index and reported order identical.
macro_rules! operations {
    ($($kind:ident),+ $(,)?) => {
        #[derive(Clone, Copy, Debug)]
        pub(crate) enum Work {
            $($kind,)+
        }
        const KINDS: &[Work] = &[$(Work::$kind,)+];
    };
}

operations!(
    Cache, Bitmap, Shape, Glyph, Solid, Gradient, BitmapFill, Grid, Border, Label, Mixed, Tint,
    Mask, Blend, Alpha, Drawing, Surface, Damage, Reset, Restore, Partial, Full, Resample,
);

#[derive(Default, Clone, Copy)]
struct Cost {
    duration: Duration,
    count: u64,
}

thread_local! {
    static COSTS: RefCell<[Cost; KINDS.len()]> = RefCell::new([Cost::default(); KINDS.len()]);
}

#[must_use]
pub(crate) struct Timer(Work, Instant);

impl Work {
    pub(crate) fn begin(self) -> Option<Timer> {
        ENABLED.then(|| Timer(self, Instant::now()))
    }
}

impl Drop for Timer {
    fn drop(&mut self) {
        let duration = self.1.elapsed();
        COSTS.with_borrow_mut(|costs| {
            let item = &mut costs[self.0 as usize];
            item.duration += duration;
            item.count += 1;
        });
    }
}

pub(super) fn report(movie: crate::Movie, file: &mut impl Write) {
    if !*ENABLED {
        return;
    }
    let costs = COSTS.take();
    let (free, region) = crate::ffi::space();
    let _ = write!(
        file,
        "{movie:?} profile {} MiB free, largest {} MiB",
        free >> 20,
        region >> 20
    );
    for &kind in KINDS {
        let cost = costs[kind as usize];
        if cost.count > 0 {
            let _ = write!(
                file,
                ", {kind:?} {} in {} us",
                cost.count,
                cost.duration.as_micros()
            );
        }
    }
    let _ = writeln!(file);
}
