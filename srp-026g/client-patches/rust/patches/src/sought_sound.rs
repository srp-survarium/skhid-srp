//! A sound that the game's data may lack, asked for without faulting the game (`srp_validate::recording`): the
//! takes of patch 614, and of patch 625 its takes and its lines of text. Its files are looked for, then it is asked
//! for; both queries come back to the same callback, by the same serial.
#![forbid(unsafe_code)]

use core::sync::atomic::{AtomicBool, Ordering};

use srp_validate::recording::{Next, Slot, Unsought};

use crate::vostok::Thread;
use crate::vostok::log::{self, Piece::Text};
use crate::vostok::resources::{self, Arrived, QueryCallback, QueryResults, QueryTag, Serial};
use crate::vostok::sound::Emitter;

pub(crate) type SoughtSound = Slot<Emitter>;

/// Looks for the files of a sound, whose slot the caller has set to [`Slot::Sought`]. The game may answer in the
/// same call, so the caller holds no lock.
pub(crate) fn look(thread: &Thread, sound: &Unsought, serial: Serial, callback: QueryCallback) {
    if let Some(files) = sound.files() {
        resources::query_files(thread, &files.paths(), serial, callback);
    }
}

/// Either query of a sound came back: what is to be done now. For the caller's slot, under its lock; what it says
/// is done by [`follow`] once the lock is free.
#[must_use]
pub(crate) fn came(results: &QueryResults<'_>, tag: QueryTag, slot: &mut SoughtSound) -> Next {
    let sound = || match results.arrived(tag) {
        Arrived::Track(_, sound) => sound,
        _ => None,
    };
    slot.answered(|| results.files_came(), sound)
}

/// Asks for a sound whose files came. The game may answer in the same call, so the caller holds no lock. `told` is
/// set once a sound of its kind was said to be missing, so that a game without a pack says it once.
pub(crate) fn follow(thread: &Thread, next: Next, told: &AtomicBool, serial: Serial, callback: QueryCallback) {
    match next {
        Next::Ask(name) => resources::query_track(thread, name.as_c_str(), serial, callback),
        Next::Missing(name) => {
            if !told.swap(true, Ordering::Relaxed) {
                let name = name.as_c_str().to_str().unwrap_or_default();
                log::line(&[Text("sounds: not in the game's data, so silent (the first of its kind): "), Text(name)]);
            }
        }
        Next::Nothing => {}
    }
}
