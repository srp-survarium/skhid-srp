//! One set of clocks per room window. Game time can start at zero and
//! advance by many ticks before the next frame. Never replay missed polls.
#![forbid(unsafe_code)]
use super::{Duration, FIRST, FORM, Key, POOL, STATE};
use std::cell::Cell;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Need {
    Pool,
    Form,
    Ready,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Hidden,
    List,
    Room,
    Create,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Poll {
    Pool,
    Form,
    List,
    State,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Pace {
    #[default]
    Initial,
    Known,
}

#[derive(Default)]
pub struct Schedule {
    any: Cell<Option<Duration>>,
    list: Cell<Option<Duration>>,
    pool: Cell<Option<Duration>>,
    form: Cell<Option<Duration>>,
    state: Cell<Option<Duration>>,
    members: Cell<Option<(Key, Duration)>>,
    last_click: Cell<Option<(Key, Duration)>>,
    pace: Cell<Pace>,
    fast_until: Cell<Option<Duration>>,
}

fn due(now: Duration, last: Option<Duration>, seconds: u64) -> bool {
    last.is_none_or(|t| now.saturating_sub(t) >= Duration::from_secs(seconds))
}

impl Schedule {
    /// Record the request *before* dispatch. Member and friend lookups use
    /// separate addresses and should never starve membership updates.
    pub fn sent(&self, address: u32, now: Duration) {
        self.any.set(Some(now));
        match address {
            FIRST => self.list.set(Some(now)),
            STATE => self.state.set(Some(now)),
            FORM => self.form.set(Some(now)),
            page if (POOL..FIRST + 30).contains(&page) => self.pool.set(Some(now)),
            _ => {}
        }
    }

    pub fn received_state(&self) {
        self.pace.set(Pace::Known);
    }

    pub fn reveal(&self) {
        self.any.set(None);
        self.list.set(None);
    }

    pub fn reset_account(&self) {
        self.reveal();
        self.pace.set(Pace::Initial);
        self.form.set(None);
        self.state.set(None);
        self.members.set(None);
        self.last_click.set(None);
        self.fast_until.set(None);
    }

    pub fn watch(&self, now: Duration, window: Duration) {
        self.fast_until.set(Some(now.saturating_add(window)));
    }

    pub fn fast(&self, now: Duration) -> bool {
        self.fast_until.get().is_some_and(|until| now < until)
    }

    /// The member list of another room can be requested immediately.
    pub fn request_members(&self, key: Key, now: Duration, force: bool) -> bool {
        if let Some((same, sent)) = self.members.get()
            && same == key
            && !force
            && !due(now, Some(sent), 3)
        {
            return false;
        }
        self.members.set(Some((key, now)));
        true
    }

    pub fn member_key(&self) -> Option<Key> {
        self.members.get().map(|(key, _)| key)
    }

    pub fn clear_click(&self) {
        self.last_click.set(None);
    }

    pub fn double_click(&self, key: Key, now: Duration) -> bool {
        if let Some((last, at)) = self.last_click.take()
            && key == last
            && now.saturating_sub(at) < Duration::from_millis(450)
        {
            return true;
        }
        self.last_click.set(Some((key, now)));
        false
    }

    pub fn next(&self, now: Duration, page: Page, following: bool, missing: Need) -> Option<Poll> {
        match missing {
            Need::Pool if due(now, self.pool.get(), 3) => return Some(Poll::Pool),
            Need::Form if due(now, self.form.get(), 3) => return Some(Poll::Form),
            _ => {}
        }
        let fast = self.fast(now);
        // Keep the list live even during faster post-click polling. Give
        // membership the first request while a room or queue is active.
        let list_due = page == Page::List && due(now, self.list.get(), 3);
        if following || fast || page == Page::Room {
            if due(now, self.any.get(), if fast { 1 } else { 2 })
                && (!list_due || self.any.get().is_none() || self.state.get().is_none())
            {
                return Some(Poll::State);
            }
            return list_due.then_some(Poll::List);
        }
        if list_due {
            return Some(Poll::List);
        }
        let interval = match self.pace.get() {
            Pace::Initial => 2,
            Pace::Known => 5,
        };
        due(now, self.state.get(), interval).then_some(Poll::State)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const ZERO: Duration = Duration::ZERO;

    #[test]
    fn background_updates_do_not_catch_up_in_a_burst() {
        let s = Schedule::default();
        let poll = |ms| s.next(Duration::from_millis(ms), Page::List, false, Need::Pool);
        assert_eq!(poll(0), Some(Poll::Pool));
        s.sent(POOL, ZERO);
        assert_eq!(poll(0), Some(Poll::List));
        s.sent(FIRST, ZERO);
        assert_eq!(poll(0), Some(Poll::State));
        s.sent(STATE, ZERO);
        assert_eq!(poll(1000), None);
        assert_eq!(poll(2000), Some(Poll::State));
        s.received_state();
        assert_eq!(poll(2000), None);
        assert_eq!(poll(80_000), Some(Poll::Pool));
        s.sent(POOL, Duration::from_secs(80));
        assert_eq!(poll(80_000), Some(Poll::List));
    }

    #[test]
    fn members_and_double_click_are_scoped_to_the_current_row() {
        let s = Schedule::default();
        let a = Key(9);
        let b = Key(13);
        assert!(s.request_members(a, ZERO, false));
        assert!(!s.request_members(a, ZERO, false));
        assert!(s.request_members(b, ZERO, false));
        assert_eq!(s.member_key(), Some(b));
        assert!(!s.double_click(a, ZERO));
        assert!(s.double_click(a, ZERO));
        assert!(!s.double_click(a, ZERO));
        assert!(!s.double_click(b, ZERO));
        assert!(!s.double_click(b, Duration::from_millis(450)));
        s.reset_account();
        assert!(!s.double_click(b, Duration::from_millis(451)));
        assert_eq!(s.member_key(), None);
    }
}
