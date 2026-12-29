//! A game callback can die in either order. The movie can release its
//! reference first, or the game can delete the callback directly while
//! one or more movies still refer to it. All those registrations must
//! stop using the object before the deleting destructor resumes.
#![forbid(unsafe_code)]

use std::{
    collections::HashMap,
    num::NonZeroU32,
    sync::{Arc, LazyLock, Mutex, RwLock, Weak},
};

static LIVE: LazyLock<Mutex<HashMap<NonZeroU32, Weak<Registration>>>> =
    LazyLock::new(Default::default);

enum State {
    Live,
    Retired,
}

pub(crate) struct Registration {
    identity: NonZeroU32,
    state: RwLock<State>,
}

impl Registration {
    /// The caller holds a reference to the current allocation. Movie
    /// close and direct deletion may run on different threads.
    pub(crate) fn new(identity: NonZeroU32) -> Arc<Self> {
        let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(current) = live.get(&identity).and_then(Weak::upgrade) {
            return current;
        }
        let registration = Arc::new(Self {
            identity,
            state: RwLock::new(State::Live),
        });
        live.insert(identity, Arc::downgrade(&registration));
        registration
    }

    /// Pin only a reference-count operation. Game dispatch uses the
    /// registered thread and must allow reentrant handler destruction.
    pub(crate) fn while_live<T>(&self, op: impl FnOnce() -> T) -> Option<T> {
        let state = self.state.read().unwrap_or_else(|e| e.into_inner());
        match *state {
            State::Live => Some(op()),
            State::Retired => None,
        }
    }

    pub(crate) fn live(&self) -> bool {
        self.while_live(|| ()).is_some()
    }

    pub(crate) fn retire(identity: NonZeroU32) -> bool {
        let removed = LIVE
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&identity);
        let Some(old) = removed.and_then(|weak| weak.upgrade()) else {
            return false;
        };
        *old.state.write().unwrap_or_else(|e| e.into_inner()) = State::Retired;
        true
    }
}

impl Drop for Registration {
    fn drop(&mut self) {
        let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
        // A new allocation can already own this identity. Only the last
        // movie using the current generation can remove its entry.
        if live
            .get(&self.identity)
            .is_some_and(|weak| std::ptr::eq(weak.as_ptr(), self))
        {
            live.remove(&self.identity);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_delete_invalidates_every_view_but_not_a_reused_identity() {
        let key = NonZeroU32::new(1).unwrap();
        let first = Registration::new(key);
        let other = Registration::new(key);
        assert!(first.live() && other.live());
        assert!(Registration::retire(key));
        assert!(!Registration::retire(key));
        assert!(!first.live());
        assert_eq!(other.while_live(|| 1), None);

        let next = Registration::new(key);
        drop((first, other));
        assert!(next.live());
        assert!(Arc::ptr_eq(&next, &Registration::new(key)));
        drop(next);
        assert!(!LIVE.lock().unwrap().contains_key(&key));
    }

    #[test]
    fn direct_delete_waits_for_an_in_flight_release() {
        let key = NonZeroU32::new(2).unwrap();
        let entry = Registration::new(key);
        std::thread::scope(|scope| {
            let delete = entry
                .while_live(|| {
                    let delete = scope.spawn(move || Registration::retire(key));
                    // The destructor has found the callback and unpublished
                    // its key, but cannot free the object during this release.
                    while LIVE.lock().unwrap().contains_key(&key) {
                        std::thread::yield_now();
                    }
                    assert!(!delete.is_finished());
                    delete
                })
                .unwrap();
            assert!(delete.join().unwrap());
        });
        assert!(!entry.live());
    }
}
