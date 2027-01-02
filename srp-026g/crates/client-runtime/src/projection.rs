//! Ownership of a temporary native projection. Native effects happen only after
//! a transition returns, under the adapter's captured world-lifetime epoch.
//! The journal belongs to this machine: every successful insertion is removed
//! once in reverse order, or abandoned only when native teardown owns cleanup.
use net_protocol::{input::PlayerId, time::GameTime};

const CAPACITY: usize = 20 * 8;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Input {
    pub player: PlayerId,
    pub time: GameTime,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    pub time: GameTime,
    pub resync: GameTime,
}
struct Journal {
    slots: [Option<Input>; CAPACITY],
    len: usize,
}
impl Journal {
    fn new() -> Self {
        Self {
            slots: [None; CAPACITY],
            len: 0,
        }
    }
    fn can_insert(&self, input: Input) -> bool {
        self.len < CAPACITY && !self.slots[..self.len].contains(&Some(input))
    }
    fn push(&mut self, input: Input) {
        self.slots[self.len] = Some(input);
        self.len += 1;
    }
    fn pop(&mut self) -> Option<Input> {
        self.len = self.len.checked_sub(1)?;
        self.slots[self.len].take()
    }
}
enum Target {
    Confirmed,
    Projected(Frame),
}
enum Phase {
    Baseline,
    Collecting(Frame),
    Inserting { frame: Frame, input: Input },
    Rendering(Frame),
    Removing(Target),
    Discarding(Target),
    Projected(Frame),
    Restoring,
    Finished,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Insertion {
    Inserted,
    Refused,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Collect(Frame),
    Insert(Input),
    Inserted(Insertion),
    Render,
    Remove,
    NextRemoval,
    Removed,
    Restore,
    Restored,
    AbandonBaseline,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Refused,
    Accepted,
    Discard(Input),
    Restore(Frame),
    Projected,
    Finished,
}
pub struct Machine<W> {
    world: W,
    phase: Phase,
    // An independent object owning installed, not-yet-removed nodes. It has the
    // same meaning in every phase (empty before collection and after cleanup).
    // Keeping its storage in place avoids copying 160 slots at every transition.
    journal: Journal,
}
impl<W: Copy + PartialEq> Machine<W> {
    pub fn new(world: W) -> Self {
        Self {
            world,
            phase: Phase::Baseline,
            journal: Journal::new(),
        }
    }
    pub fn world(&self) -> W {
        self.world
    }
    pub fn inserting(&self, world: W, input: Input) -> bool {
        self.world == world
            && matches!(self.phase, Phase::Inserting { input: active, .. } if active == input)
    }
    pub fn transition(&mut self, event: Event) -> Effect {
        use Effect as E;
        use Event as V;
        use Phase as P;
        let phase = core::mem::replace(&mut self.phase, P::Finished);
        let (next, effect) = match (phase, event) {
            (P::Baseline, V::Collect(frame)) => (P::Collecting(frame), E::Accepted),
            (P::Baseline, V::AbandonBaseline) => (P::Finished, E::Finished),
            (P::Collecting(frame), V::Insert(input)) if self.journal.can_insert(input) => {
                (P::Inserting { frame, input }, E::Accepted)
            }
            (P::Inserting { frame, input }, V::Inserted(result)) => {
                if result == Insertion::Inserted {
                    self.journal.push(input);
                }
                (P::Collecting(frame), E::Accepted)
            }
            (P::Collecting(frame), V::Render) if self.journal.len != 0 => {
                (P::Rendering(frame), E::Accepted)
            }
            (P::Collecting(_), V::Remove) => (P::Removing(Target::Confirmed), E::Accepted),
            (P::Rendering(frame), V::Remove) => {
                (P::Removing(Target::Projected(frame)), E::Accepted)
            }
            (P::Removing(target), V::NextRemoval) => {
                if let Some(input) = self.journal.slots[..self.journal.len]
                    .last()
                    .copied()
                    .flatten()
                {
                    (P::Discarding(target), E::Discard(input))
                } else {
                    match target {
                        Target::Confirmed => (P::Finished, E::Finished),
                        Target::Projected(frame) => (P::Projected(frame), E::Projected),
                    }
                }
            }
            (P::Discarding(target), V::Removed) => {
                self.journal.pop();
                (P::Removing(target), E::Accepted)
            }
            (P::Projected(frame), V::Restore) => (P::Restoring, E::Restore(frame)),
            (P::Restoring, V::Restored) => (P::Finished, E::Finished),
            (phase, _) => (phase, E::Refused),
        };
        self.phase = next;
        effect
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::owner::Owner;
    use net_protocol::input::Roster;
    fn input(n: u32) -> Input {
        Input {
            player: Roster::new(20).unwrap().player((n % 20) as u8).unwrap(),
            time: GameTime::from_millis(950 + n / 20 * 50),
        }
    }
    fn frame() -> Frame {
        Frame {
            time: GameTime::from_millis(1000),
            resync: GameTime::from_millis(900),
        }
    }
    fn insert(m: &mut Machine<u32>, i: Input) {
        assert_eq!(m.transition(Event::Insert(i)), Effect::Accepted);
        assert!(m.inserting(7, i));
        assert_eq!(
            m.transition(Event::Inserted(Insertion::Inserted)),
            Effect::Accepted
        );
        assert!(!m.inserting(7, i));
    }
    #[test]
    fn render_removes_all_inputs_in_reverse_order_before_restore() {
        let mut m = Machine::new(7);
        assert_eq!(m.transition(Event::Collect(frame())), Effect::Accepted);
        insert(&mut m, input(0));
        insert(&mut m, input(1));
        assert_eq!(m.transition(Event::Restore), Effect::Refused);
        assert_eq!(m.transition(Event::Render), Effect::Accepted);
        assert_eq!(m.transition(Event::Remove), Effect::Accepted);
        for n in [1, 0] {
            assert_eq!(m.transition(Event::NextRemoval), Effect::Discard(input(n)));
            assert_eq!(m.transition(Event::NextRemoval), Effect::Refused);
            assert_eq!(m.transition(Event::Restore), Effect::Refused);
            assert_eq!(m.transition(Event::Removed), Effect::Accepted);
        }
        assert_eq!(m.transition(Event::NextRemoval), Effect::Projected);
        assert_eq!(m.transition(Event::Restore), Effect::Restore(frame()));
        assert_eq!(m.transition(Event::Restore), Effect::Refused);
        assert_eq!(m.transition(Event::Restored), Effect::Finished);
        assert_eq!(m.transition(Event::Collect(frame())), Effect::Refused);
    }
    #[test]
    fn refused_insertions_and_aborted_collection_do_not_create_projection() {
        let mut m = Machine::new(7);
        m.transition(Event::Collect(frame()));
        m.transition(Event::Insert(input(0)));
        assert_eq!(m.transition(Event::Remove), Effect::Refused);
        assert_eq!(
            m.transition(Event::Inserted(Insertion::Refused)),
            Effect::Accepted
        );
        assert_eq!(m.transition(Event::Render), Effect::Refused);
        insert(&mut m, input(1));
        assert_eq!(m.transition(Event::Remove), Effect::Accepted);
        assert_eq!(m.transition(Event::NextRemoval), Effect::Discard(input(1)));
        m.transition(Event::Removed);
        assert_eq!(m.transition(Event::NextRemoval), Effect::Finished);
        assert_eq!(m.transition(Event::Restore), Effect::Refused);
    }
    #[test]
    fn capacity_and_duplicate_checks_precede_native_insertion() {
        let mut m = Machine::new(7);
        m.transition(Event::Collect(frame()));
        insert(&mut m, input(0));
        assert_eq!(m.transition(Event::Insert(input(0))), Effect::Refused);
        for n in 1..CAPACITY as u32 {
            insert(&mut m, input(n));
        }
        assert_eq!(
            m.transition(Event::Insert(input(CAPACITY as u32))),
            Effect::Refused
        );
        m.transition(Event::Remove);
        for n in (0..CAPACITY as u32).rev() {
            assert_eq!(m.transition(Event::NextRemoval), Effect::Discard(input(n)));
            m.transition(Event::Removed);
        }
        assert_eq!(m.transition(Event::NextRemoval), Effect::Finished);
    }
    #[test]
    fn world_retirement_rejects_old_completion_after_identity_reuse() {
        for stage in 0..6 {
            let owner = Owner::new();
            let old = owner.replace(Machine::new(7)).ok().unwrap();
            old.run(|m, _| {
                m.transition(Event::Collect(frame()));
                if stage >= 1 {
                    m.transition(Event::Insert(input(0)));
                }
                if stage >= 2 {
                    m.transition(Event::Inserted(Insertion::Inserted));
                    m.transition(Event::Render);
                }
                if stage >= 3 {
                    m.transition(Event::Remove);
                    m.transition(Event::NextRemoval);
                }
                if stage >= 4 {
                    m.transition(Event::Removed);
                    m.transition(Event::NextRemoval);
                }
                if stage >= 5 {
                    m.transition(Event::Restore);
                }
            })
            .unwrap();
            old.invalidate();
            let next = owner.replace(Machine::new(7)).ok().unwrap();
            assert!(!old.is_current());
            assert!(old.run(|m, _| m.transition(Event::Restored)).is_err());
            old.invalidate();
            assert!(next.is_current());
            assert_eq!(
                next.run(|m, _| m.transition(Event::Collect(frame()))),
                Ok(Effect::Accepted)
            );
        }
    }
}
