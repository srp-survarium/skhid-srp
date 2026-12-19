//! The machine's clock, kernel32's QueryPerformanceCounter: a patch that
//! steps something by the real time (the ragdolls, a frame each), and a
//! wait for a moment of it (patch 255's frame rate limit).

use core::ffi::c_void;
use core::ptr::{NonNull, null, null_mut};

use super::hook::Thread;
use crate::frame_warp::show::{Wakes, Woke, asks};
use crate::mouse_stream::Stamp;
use crate::raw;

/// The performance counter now, in its ticks.
pub fn counter(_: &Thread) -> u64 {
    ticks()
}

/// The performance counter now, on any thread (a thread of vostok's own
/// has no [`Thread`]: the mouse stream's).
pub(in crate::vostok) fn ticks() -> u64 {
    let mut out = [0u32; 2];
    // SAFETY: the exe's import; it writes the 8 bytes it is given.
    unsafe { (raw::engine_query_performance_counter)(out.as_mut_ptr()) };
    u64::from(out[0]) | u64::from(out[1]) << 32
}

/// The processor's time-stamp counter (rdtsc): cycles, for timing a
/// step inside one run (patch 297's check).
pub fn cycles(_: &Thread) -> u64 {
    // SAFETY: rdtsc reads the time-stamp counter; no memory, no mode.
    unsafe { core::arch::x86::_rdtsc() }
}

/// The counter's ticks a second.
pub fn frequency(_: &Thread) -> u64 {
    ticks_per_second()
}

/// The same on any thread (the mouse stream's).
pub(in crate::vostok) fn ticks_per_second() -> u64 {
    let mut out = [0u32; 2];
    // SAFETY: as counter.
    unsafe { (raw::engine_query_performance_frequency)(out.as_mut_ptr()) };
    u64::from(out[0]) | u64::from(out[1]) << 32
}

/// The counter in milliseconds (wraps: for logs of how long a step took).
pub fn milliseconds(thread: &Thread) -> u32 {
    let frequency = frequency(thread).max(1);
    (u128::from(counter(thread)) * 1000 / u128::from(frequency)) as u32
}

/// A moment of the machine's clock, in milliseconds: what a key's hold is
/// timed by (real time, whatever the game's clock does). It wraps (49 days),
/// so only the time between two moments is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RealTime(u32);

impl RealTime {
    pub fn now(thread: &Thread) -> RealTime {
        RealTime(milliseconds(thread))
    }

    /// The milliseconds from `earlier` to this moment, across a wrap of the clock.
    pub const fn since(self, earlier: RealTime) -> u32 {
        self.0.wrapping_sub(earlier.0)
    }

    /// A made-up moment for the patches' unit tests.
    #[cfg(test)]
    pub const fn at(ms: u32) -> RealTime {
        RealTime(ms)
    }
}

/// A frame clock: the real time from one frame's tick to the next.
#[derive(Clone, Copy)]
pub struct FrameClock(Ticking);
#[derive(Clone, Copy)]
enum Ticking {
    Unstarted,
    Running { ticks: u32, frequency: u32 },
}

impl FrameClock {
    pub const UNSTARTED: FrameClock = FrameClock(Ticking::Unstarted);

    /// The real time since the last tick, s (1/60 the first time).
    pub fn tick(&mut self, thread: &Thread) -> f32 {
        let ticks = counter(thread) as u32;
        match self.0 {
            Ticking::Running { ticks: last, frequency } => {
                self.0 = Ticking::Running { ticks, frequency };
                ticks.wrapping_sub(last) as f32 / frequency as f32
            }
            Ticking::Unstarted => {
                let frequency = frequency(thread);
                if frequency > 0 && frequency <= u64::from(u32::MAX) {
                    self.0 = Ticking::Running { ticks, frequency: frequency as u32 };
                }
                1.0 / 60.0
            }
        }
    }
}


/// How a [`Sleeper`] waits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SleepKind {
    /// A high-resolution waitable timer (Windows 10 1803 and later), woken
    /// about 1 ms early.
    Timer,
    /// Sleep at a 1 ms timer resolution (timeBeginPeriod), woken about 2 ms early.
    Coarse,
}

/// A wait for a moment of the performance counter, on one thread: the
/// system's sleep for all but its last 1-2 ms, then a spin on the counter.
#[derive(Clone, Copy)]
pub struct Sleeper(Sleeping);

#[derive(Clone, Copy)]
enum Sleeping {
    Unmade,
    Timer(NonNull<c_void>),
    Coarse,
}

/// CREATE_WAITABLE_TIMER_HIGH_RESOLUTION.
const HIGH_RESOLUTION: u32 = 2;
/// TIMER_ALL_ACCESS: STANDARD_RIGHTS_REQUIRED, SYNCHRONIZE and the timer's two.
const TIMER_ACCESS: u32 = 0xF << 16 | 1 << 20 | 3;
/// INFINITE.
const FOREVER: u32 = u32::MAX;

impl Sleeper {
    pub const UNMADE: Sleeper = Sleeper(Sleeping::Unmade);

    /// Its way of waiting, made the first time: the timer when Windows makes
    /// one, else the system's timer resolution set to 1 ms for the process.
    pub fn make(&mut self, _: &Thread) -> SleepKind {
        match self.0 {
            Sleeping::Timer(_) => return SleepKind::Timer,
            Sleeping::Coarse => return SleepKind::Coarse,
            Sleeping::Unmade => {}
        }
        // SAFETY: GetModuleHandleA, LoadLibraryA and GetProcAddress (the exe's
        // imports) with NUL-terminated names; kernel32 and winmm stay loaded.
        // CreateWaitableTimerExW's own export with no attributes and no name;
        // timeBeginPeriod's with a period, no pointers.
        unsafe {
            let kernel32 = (raw::engine_get_module_handle_a)(c"kernel32.dll".as_ptr().cast());
            let create = NonNull::new(if kernel32.is_null() {
                null_mut()
            } else {
                (raw::engine_get_proc_address)(kernel32, c"CreateWaitableTimerExW".as_ptr().cast())
            });
            if let Some(timer) = create.and_then(|create| {
                NonNull::new(raw::engine_create_waitable_timer_ex_w(create, null(), null(), HIGH_RESOLUTION, TIMER_ACCESS))
            }) {
                self.0 = Sleeping::Timer(timer);
                return SleepKind::Timer;
            }
            let winmm = (raw::engine_load_library_a)(c"winmm.dll".as_ptr().cast());
            if let Some(begin) = NonNull::new(if winmm.is_null() {
                null_mut()
            } else {
                (raw::engine_get_proc_address)(winmm, c"timeBeginPeriod".as_ptr().cast())
            }) {
                raw::engine_time_begin_period(begin, 1);
            }
        }
        self.0 = Sleeping::Coarse;
        SleepKind::Coarse
    }

    /// Returns when the counter is at `due` or past it (at once when it is),
    /// `frequency` the counter's ticks a second.
    pub fn sleep_until(&mut self, thread: &Thread, due: u64, frequency: u64) {
        let millisecond = divide(frequency, 1000).max(1);
        let kind = self.make(thread);
        let early = match kind {
            SleepKind::Timer => millisecond,
            SleepKind::Coarse => 2 * millisecond,
        };
        let now = counter(thread);
        if let Some(sleep) = due.checked_sub(now).and_then(|left| left.checked_sub(early)).filter(|&t| t > 0) {
            match self.0 {
                Sleeping::Timer(timer) => {
                    // relative, in 100 ns
                    let after = -(divide(sleep * FILE_TIME_SECOND, frequency) as i64);
                    let words = [after as u32, (after >> 32) as u32];
                    // SAFETY: the exe's imports on the timer this Sleeper made and
                    // keeps (never closed); SetWaitableTimer reads the 8 bytes given.
                    unsafe {
                        if (raw::engine_set_waitable_timer)(timer.as_ptr(), words.as_ptr(), 0, null_mut(), null_mut(), 0) != 0 {
                            (raw::engine_wait_for_single_object)(timer.as_ptr(), FOREVER);
                        }
                    }
                }
                _ => {
                    let whole = divide(sleep, millisecond) as u32;
                    // SAFETY: the exe's import, no pointers.
                    unsafe { (raw::engine_sleep)(whole) };
                }
            }
        }
        while counter(thread) < due {
            core::hint::spin_loop();
        }
    }

    /// As [`Sleeper::sleep_until`], and woken meanwhile by `event` (an
    /// auto-reset event's handle; `wait_any` WaitForMultipleObjects) during
    /// the system's part of the sleep: `woken` runs at each wake on this
    /// thread, and at the counter's moment it last returned (Some), never in
    /// the last 1-2 ms (the spin's). The timer is set at each turn for that
    /// turn's moment (the next asked one, or the system part's end), so a
    /// signal left on it from before, or one that comes early, only makes a
    /// turn more. Returns the ticks slept and spun (`woken`'s own left out)
    /// and the wakes that asked.
    pub(in crate::vostok) fn sleep_until_woken(&mut self, thread: &Thread, due: u64, frequency: u64,
                                               event: NonNull<c_void>, wait_any: NonNull<c_void>,
                                               woken: &mut dyn FnMut(&Thread) -> Option<u64>) -> (u64, Wakes) {
        const WAIT_TIMEOUT: u32 = 0x102;
        let started = counter(thread);
        let millisecond = divide(frequency, 1000).max(1);
        let early = match self.make(thread) {
            SleepKind::Timer => millisecond,
            SleepKind::Coarse => 2 * millisecond,
        };
        let wake = due.saturating_sub(early);
        let (mut asked, mut spent, mut wakes) = (None::<u64>, 0u64, Wakes::NONE);
        loop {
            let now = counter(thread);
            if now >= wake {
                break;
            }
            // the system's wait to the end of the sleep's part, or the moment asked
            let until = asked.map_or(wake, |at| at.min(wake));
            let woke = match self.0 {
                Sleeping::Timer(timer) => {
                    let after = -(divide(until.saturating_sub(now) * FILE_TIME_SECOND, frequency).max(1) as i64);
                    let words = [after as u32, (after >> 32) as u32];
                    let handles = [timer.as_ptr(), event.as_ptr()];
                    // SAFETY: SetWaitableTimer on the timer this Sleeper made and
                    // keeps (never closed), reading the 8 bytes given; then
                    // WaitForMultipleObjects (its export, the caller's) on two live
                    // handles, the timer and the caller's event, any.
                    let answer = unsafe {
                        if (raw::engine_set_waitable_timer)(timer.as_ptr(), words.as_ptr(), 0, null_mut(), null_mut(), 0) == 0 {
                            break;
                        }
                        raw::engine_wait_for_multiple_objects(wait_any, 2, handles.as_ptr().cast(), 0, FOREVER)
                    };
                    match answer {
                        0 => Woke::Timeout,
                        1 => Woke::Event,
                        _ => break,
                    }
                }
                Sleeping::Coarse | Sleeping::Unmade => {
                    let timeout = divide(until.saturating_sub(now).saturating_add(millisecond - 1), millisecond) as u32;
                    // SAFETY: the exe's import on the caller's live event, a timeout.
                    match unsafe { (raw::engine_wait_for_single_object)(event.as_ptr(), timeout) } {
                        0 => Woke::Event,
                        WAIT_TIMEOUT => Woke::Timeout,
                        _ => break,
                    }
                }
            };
            let now = counter(thread);
            if !asks(woke, asked.map(Stamp::at), Stamp::at(now)) {
                continue;
            }
            wakes.count(woke);
            asked = woken(thread);
            spent += counter(thread).saturating_sub(now);
        }
        while counter(thread) < due {
            core::hint::spin_loop();
        }
        (counter(thread).saturating_sub(started).saturating_sub(spent), wakes)
    }
}

/// A moment of the wall clock: kernel32's FILETIME, 100 ns since 1601 UTC.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FileTime(u64);

/// FILETIME's ticks a second.
const FILE_TIME_SECOND: u64 = 10u64.pow(7);

impl FileTime {
    /// Now (GetSystemTimeAsFileTime).
    pub fn now(_: &Thread) -> FileTime {
        let mut out = [0u32; 2];
        // SAFETY: the exe's import; it writes the 8 bytes it is given.
        unsafe { (raw::engine_get_system_time_as_file_time)(out.as_mut_ptr()) };
        FileTime(u64::from(out[0]) | u64::from(out[1]) << 32)
    }

    /// `seconds` later.
    pub fn after_seconds(self, seconds: u32) -> FileTime {
        FileTime(self.0.saturating_add(u64::from(seconds) * FILE_TIME_SECOND))
    }

    /// The whole seconds from `self` to `later` (at most u32::MAX); 0 when
    /// it is not later.
    pub fn seconds_until(self, later: FileTime) -> u32 {
        let seconds = divide(later.0.saturating_sub(self.0), FILE_TIME_SECOND);
        u32::try_from(seconds).unwrap_or(u32::MAX)
    }

    /// The moment in the machine's time zone (FileTimeToLocalFileTime, then
    /// FileTimeToSystemTime); None when kernel32 refuses it.
    pub fn local(self, _: &Thread) -> Option<LocalTime> {
        let utc = [self.0 as u32, (self.0 >> 32) as u32];
        let mut local = [0u32; 2];
        // SYSTEMTIME: eight u16, two to a word: year, month; weekday, day;
        // hour, minute; second, milliseconds.
        let mut parts = [0u32; 4];
        // SAFETY: the exe's imports; each reads the 8 bytes of its first
        // argument and writes its second's 8 (16) bytes.
        let done = unsafe {
            (raw::engine_file_time_to_local_file_time)(utc.as_ptr(), local.as_mut_ptr()) != 0
                && (raw::engine_file_time_to_system_time)(local.as_ptr(), parts.as_mut_ptr()) != 0
        };
        done.then(|| LocalTime {
            year: parts[0] as u16,
            month: (parts[0] >> 16) as u8,
            day: (parts[1] >> 16) as u8,
            hour: parts[2] as u8,
            minute: (parts[2] >> 16) as u8,
            second: parts[3] as u8,
        })
    }
}

/// A wall-clock moment as the player's machine shows it, to the second (a
/// ban's end shows its minute, a run's logs are named by its second).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalTime {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

/// `n / d` by shifts and subtractions: the arena links no `__udivdi3`.
pub fn divide(n: u64, d: u64) -> u64 {
    let (mut quotient, mut rest) = (0u64, 0u64);
    for bit in (0..64).rev() {
        rest = rest << 1 | (n >> bit & 1);
        if rest >= d {
            rest -= d;
            quotient |= 1 << bit;
        }
    }
    quotient
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seconds_between_file_times() {
        let start = FileTime(133_000_000_000_000_000);
        assert_eq!(start.seconds_until(start.after_seconds(1800)), 1800);
        assert_eq!(start.after_seconds(1800).seconds_until(start), 0);
        assert_eq!(start.seconds_until(FileTime(start.after_seconds(1).0 - 1)), 0);
        assert_eq!(start.seconds_until(start.after_seconds(u32::MAX)), u32::MAX);
        assert_eq!(divide(u64::MAX, 3), u64::MAX / 3);
    }
}
