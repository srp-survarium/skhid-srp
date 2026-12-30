//! Who is in a match's world when: a list of the times at which somebody came into it or left it, the oldest first, each with
//! who is in it from then on. A world of the past is loaded with those who were in it then.

use engine_math::GameTime;
use game_core::step::Places;

use super::world::read;
use crate::raw;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Change {
    Comes,
    Leaves,
}

impl Change {
    fn of(self, places: Places, place: usize) -> Places {
        match self {
            Change::Comes => places.with(place),
            Change::Leaves => places.without(place),
        }
    }
}

/// Who is in the world at a time.
///
/// # Safety
/// `core` is a live match's, on the thread that changes it.
pub(super) unsafe fn at(core: raw::CoreWorld, time: GameTime) -> Places {
    // SAFETY: the caller's; the list's links lead to live entries.
    unsafe {
        let entry = newest(core, |then| then <= time.0).expect("presence: a world older than all that is known of it");
        Places(read(entry.places()))
    }
}

/// The newest entry whose time is `such`.
///
/// # Safety
/// As `at`.
unsafe fn newest(core: raw::CoreWorld, such: impl Fn(u32) -> bool) -> Option<raw::Presence> {
    // SAFETY: the caller's.
    unsafe { core::iter::successors(core.presence().last(), |entry| entry.previous()).find(|entry| such(read(entry.time()))) }
}

/// Somebody comes or leaves at a time, which may be past: whoever came that late was there before is known by then. They stay
/// so for all that is known after it, but one who comes only until the time they leave at.
///
/// # Safety
/// As `at`, for a place of the match.
pub(super) unsafe fn change(core: raw::CoreWorld, change: Change, place: usize, time: GameTime) {
    // SAFETY: the caller's; an entry is written before it is linked, and the links lead to live ones.
    unsafe {
        let list = core.presence();
        let from = core::iter::successors(list.first(), |entry| entry.next()).find(|entry| read(entry.time()) >= time.0);
        let mut after = match from.filter(|entry| read(entry.time()) == time.0) {
            Some(same) => {
                same.places().write(change.of(Places(read(same.places())), place).0);
                same.next()
            }
            None => {
                let before = newest(core, |then| then < time.0).expect("presence: somebody before all that is known");
                let places = change.of(Places(read(before.places())), place);
                let entry = room(list);
                entry.places().write(places.0);
                entry.time().write(time.0);
                insert(list, entry, from);
                from
            }
        };
        while let Some(entry) = after {
            if change == Change::Comes && Places(read(event_from(core, read(entry.time())).leaving())).has(place) {
                break;
            }
            entry.places().write(change.of(Places(read(entry.places())), place).0);
            after = entry.next();
        }
    }
}

/// What the players' inputs change at a time, or the next time they change something.
///
/// # Safety
/// As `at`.
unsafe fn event_from(core: raw::CoreWorld, time: u32) -> raw::InputEvent {
    // SAFETY: the caller's; the events' links lead to live ones.
    unsafe {
        core::iter::successors(core.input_events().first(), |event| event.next())
            .find(|event| read(event.time()) >= time)
            .expect("presence: what changed who is there")
    }
}

/// An entry of no list: the list's pool's, or its oldest if they are all taken.
///
/// # Safety
/// `list` is live, on the thread that changes it.
unsafe fn room(list: raw::PresenceList) -> raw::Presence {
    // SAFETY: the caller's; a free entry's first word leads to the next free one.
    unsafe {
        let pool = list.pool();
        let entry = if read(pool.held()) < read(pool.capacity()) {
            pool.held().write(read(pool.held()) + 1);
            let free = list.free().expect("presence: a pool with room");
            list.set_free(free.next());
            free
        } else {
            let oldest = list.first().expect("presence: a full list");
            list.count().write(read(list.count()) - 1);
            list.set_first(oldest.next());
            match oldest.next() {
                Some(next) => next.set_previous(None),
                None => list.set_last(None),
            }
            oldest
        };
        entry.set_next(None);
        entry.set_previous(None);
        entry
    }
}

/// # Safety
/// `entry` is of `room`, `after` in the list.
unsafe fn insert(list: raw::PresenceList, entry: raw::Presence, after: Option<raw::Presence>) {
    // SAFETY: the caller's.
    unsafe {
        list.count().write(read(list.count()) + 1);
        let before = after.map_or(list.last(), |after| after.previous());
        entry.set_next(after);
        entry.set_previous(before);
        match before {
            Some(before) => before.set_next(Some(entry)),
            None => list.set_first(Some(entry)),
        }
        match after {
            Some(after) => after.set_previous(Some(entry)),
            None => list.set_last(Some(entry)),
        }
    }
}
