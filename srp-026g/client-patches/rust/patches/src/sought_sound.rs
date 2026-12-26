//! A sound that the game's data may lack, asked for without faulting the game (`srp_validate::recording`): the
//! takes of patch 614, and of patch 625 its takes and its lines of text. Its files are looked for, then it is asked
//! for; both queries come back to the same callback, by the same serial.
#![forbid(unsafe_code)]

use core::sync::atomic::{AtomicBool, Ordering};

use srp_validate::recording::{Name, Next, Slot, Unsought};

use crate::vostok::Thread;
use crate::vostok::log::{self, Piece::Text};
use crate::vostok::resources::{self, Arrived, QueryCallback, QueryResults, QueryTag, Serial};
use crate::vostok::sound::Emitter;

pub(crate) type SoughtSound = Slot<Emitter>;

/// Looks for the files of a sound, whose slot the caller has set to [`Slot::Sought`].
pub(crate) fn look(thread: &Thread, sound: &Unsought, serial: Serial, callback: QueryCallback) {
    if let Some(files) = sound.files() {
        resources::query_files(thread, &files.paths(), serial, callback);
    }
}

/// Either query of a sound came back. The name to ask it by, if its files came: the caller asks once it has let its
/// lock go. `told` is set once a sound of its kind was said to be missing, so that a game without a pack says it once.
#[must_use]
pub(crate) fn came(results: &QueryResults<'_>, tag: QueryTag, slot: &mut SoughtSound, told: &AtomicBool) -> Option<Name> {
    let sound = || match results.arrived(tag) {
        Arrived::Track(_, sound) => sound,
        _ => None,
    };
    match slot.answered(|| results.files_came(), sound) {
        Next::Ask(name) => return Some(name),
        Next::Missing(name) => {
            if !told.swap(true, Ordering::Relaxed) {
                let name = name.as_c_str().to_str().unwrap_or_default();
                log::line(&[Text("sounds: not in the game's data, so silent (the first of its kind): "), Text(name)]);
            }
        }
        Next::Nothing => {}
    }
    None
}
