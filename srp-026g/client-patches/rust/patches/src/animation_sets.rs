//! Patch 391: a set's 0.21 sibling (docs/notes/weapon-handling-021.md, "The
//! second set for 0.21 players: what the exe reads").
//!
//! A `user_animations` set config (a 0.26 set) may name another set,
//! `srp_animation_set_021 = "<its path>"`: its 0.21 sibling, its slots laid
//! out as its own. A 0.21 set may name its own gun-stock hits,
//! `srp_melee_hit` and `srp_melee_sprint_hit`, each `["<first-person clip>",
//! "<body clip>"]` (the melee state's standing and sprint pairs). The set's
//! cook asks for them as more requests of its own query (`on_room` makes room,
//! `on_ask` pushes them), so a set is cooked only with them loaded; its
//! callback (`on_made`) gives them to [`Sets`], which holds one reference of
//! each for the set's life (`on_unmade` gives them back).
//!
//! Every registration of a set's pairs (`user_animations::register_animations`,
//! `on_register`) registers the other set of its pair and the 0.21 set's
//! melee pairs too, in the same kit's batch: everything any holder of a gun
//! may play is in the registry, numbered the same on every game whatever set
//! a holder takes (a late joiner's own load makes the same batches, kit by
//! kit in roster order).
//!
//! A set config without these keys is the game's own: its cook, its
//! registration and every id.
//!
//! A gun's set follows its holder (`on_holder`, weapon_core::set_user, before
//! the gun's activate on every path): a `V021` player's gun plays its set's
//! 0.21 sibling, a `V026` player's (and the lobby's) its 0.26 set, installed
//! with the game's own installer (set_user_animation_resource 0x2DF050) only
//! when it differs; every getter, wait and lexeme reads that one field. Its
//! melee state's gun-stock hits follow the installed set: a 0.21 set's own,
//! else the gun's (kept by us while the 0.21 set's are in, given back at the
//! state's end, `on_melee_gone`).

#![forbid(unsafe_code)]

use crate::vostok::{Context, Flow, NoExit, animation_sets};

/// `animation_sets.room`: the set cook sizes its requests.
pub fn on_room(ctx: &mut Context<'_>) -> Flow<NoExit> {
    animation_sets::room(ctx);
    Flow::Continue
}

/// `animation_sets.ask`: the set cook's requests are all pushed.
pub fn on_ask(ctx: &mut Context<'_>) -> Flow<NoExit> {
    animation_sets::ask(ctx);
    Flow::Continue
}

/// `animation_sets.made`: the set is cooked.
pub fn on_made(ctx: &mut Context<'_>) -> Flow<NoExit> {
    animation_sets::made(ctx);
    Flow::Continue
}

/// `animation_sets.unmade`: the set is destroyed.
pub fn on_unmade(ctx: &mut Context<'_>) -> Flow<NoExit> {
    animation_sets::unmade(ctx);
    Flow::Continue
}

/// `animation_sets.holder`: a gun gets its holder.
pub fn on_holder(ctx: &mut Context<'_>) -> Flow<NoExit> {
    animation_sets::holder(ctx);
    Flow::Continue
}

/// `animation_sets.melee_gone`: a melee state is destroyed.
pub fn on_melee_gone(ctx: &mut Context<'_>) -> Flow<NoExit> {
    animation_sets::melee_gone(ctx);
    Flow::Continue
}

/// `animation_sets.register`: a set's pairs are registered.
pub fn on_register(ctx: &mut Context<'_>) -> Flow<NoExit> {
    animation_sets::register(ctx);
    Flow::Continue
}

/// A set's extra, as its config names one: never both (a 0.26 set has no
/// melee of its own here, a 0.21 set no sibling).
pub use srp_modifier_kinds::AnimationSet;

/// Who holds a gun, for its set: a match's player and the set his kit
/// carries, or the lobby's character (no match kit: 0.26's).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holder {
    Lobby,
    Match(AnimationSet),
}

/// The set a gun takes for `holder`, `installed` its set now and `other`
/// the other set of its pair: None to keep the installed one (a set in no
/// pair, or the one the holder takes already).
pub fn chosen<S: Copy + Eq>(installed: S, other: Option<Other<S>>, holder: Holder) -> Option<S> {
    let (v026, v021) = match other? {
        Other::V021(sibling) => (installed, sibling),
        Other::V026(own) => (own, installed),
    };
    let wanted = match holder {
        Holder::Match(AnimationSet::V021) => v021,
        Holder::Match(AnimationSet::V026) | Holder::Lobby => v026,
    };
    (wanted != installed).then_some(wanted)
}

#[derive(Debug)]
pub enum Extra<S, M> {
    /// A 0.26 set's 0.21 sibling, held.
    Sibling(S),
    /// A 0.21 set's gun-stock hits, held: the standing hit's and the sprint
    /// hit's first-person and body clips.
    Melee(M),
}

/// A held 0.21 set: what it is.
pub trait Sibling {
    type Set: Copy + Eq;
    fn set(&self) -> Self::Set;
}

/// Why a set's extra is refused: each a set config that breaks the rule it names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// A set names itself.
    Itself,
    /// The sibling names a sibling of its own (a 0.21 set names none).
    SiblingHasSibling,
    /// The sibling is already another set's (a 0.21 set is one 0.26 set's).
    SiblingTaken,
    /// The set has an extra already, or is a sibling and names a sibling.
    Twice,
    /// No room: more sets with an extra alive at once than the table holds.
    Full,
}

/// The other set of a set's pair, as the set itself is one or the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Other<S> {
    /// The set is a 0.26 set; this is its 0.21 sibling.
    V021(S),
    /// The set is a 0.21 set; this is the 0.26 set it is the sibling of.
    V026(S),
}

impl<K: Copy + Eq, H: Sibling<Set = K>, M, const N: usize> Default for Sets<K, H, M, N> {
    fn default() -> Self {
        Self::new()
    }
}

struct Cooked<K, H, M> {
    set: K,
    extra: Extra<H, M>,
}

/// Every set alive with an extra: the one owner of the siblings and the
/// 0.21 melee clips.
pub struct Sets<K, H, M, const N: usize> {
    slots: [Option<Cooked<K, H, M>>; N],
}

impl<K: Copy + Eq, H: Sibling<Set = K>, M, const N: usize> Sets<K, H, M, N> {
    pub const fn new() -> Self {
        Self { slots: [const { None }; N] }
    }

    fn cooked(&self) -> impl Iterator<Item = &Cooked<K, H, M>> {
        self.slots.iter().flatten()
    }

    fn sibling_of(&self, set: K) -> Option<&H> {
        self.cooked().find_map(|c| match &c.extra {
            Extra::Sibling(h) if c.set == set => Some(h),
            _ => None,
        })
    }

    /// The 0.26 set whose sibling `set` is.
    fn own_of(&self, set: K) -> Option<K> {
        self.cooked().find_map(|c| match &c.extra {
            Extra::Sibling(h) if h.set() == set => Some(c.set),
            _ => None,
        })
    }

    /// `set` cooked with `extra`. Refused, the extra is handed back for its
    /// references to be given back.
    pub fn cook(&mut self, set: K, extra: Extra<H, M>) -> Result<(), (Refused, Extra<H, M>)> {
        let refused = if self.cooked().any(|c| c.set == set) {
            Some(Refused::Twice)
        } else if let Extra::Sibling(h) = &extra {
            let sibling = h.set();
            if sibling == set {
                Some(Refused::Itself)
            } else if self.sibling_of(sibling).is_some() {
                Some(Refused::SiblingHasSibling)
            } else if self.own_of(sibling).is_some() {
                Some(Refused::SiblingTaken)
            } else if self.own_of(set).is_some() {
                Some(Refused::Twice)
            } else {
                None
            }
        } else {
            None
        };
        if let Some(refused) = refused {
            return Err((refused, extra));
        }
        match self.slots.iter_mut().find(|slot| slot.is_none()) {
            Some(slot) => {
                *slot = Some(Cooked { set, extra });
                Ok(())
            }
            None => Err((Refused::Full, extra)),
        }
    }

    /// `set` is gone: its extra, for its references to be given back (None
    /// for a set without one).
    pub fn uncook(&mut self, set: K) -> Option<Extra<H, M>> {
        let slot = self.slots.iter_mut().find(|slot| slot.as_ref().is_some_and(|c| c.set == set))?;
        slot.take().map(|c| c.extra)
    }

    /// The other set of `set`'s pair; None for a set in no pair.
    pub fn other(&self, set: K) -> Option<Other<K>> {
        if let Some(sibling) = self.sibling_of(set) {
            return Some(Other::V021(sibling.set()));
        }
        self.own_of(set).map(Other::V026)
    }

    /// The 0.26 set of `set`'s family: a 0.21 set's is the 0.26 set it is the
    /// sibling of, any other set's itself (what a holder of it plays as the
    /// rifles' or the pistols', footstep.rs).
    pub fn family(&self, set: K) -> K {
        self.own_of(set).unwrap_or(set)
    }

    /// A 0.21 set's own melee clips.
    pub fn melee(&self, set: K) -> Option<&M> {
        self.cooked().find_map(|c| match &c.extra {
            Extra::Melee(m) if c.set == set => Some(m),
            _ => None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, PartialEq)]
    struct Held(u32);

    impl Sibling for Held {
        type Set = u32;
        fn set(&self) -> u32 {
            self.0
        }
    }

    type Table<const N: usize> = Sets<u32, Held, [u32; 4], N>;

    fn refused<const N: usize>(sets: &mut Table<N>, set: u32, extra: Extra<Held, [u32; 4]>) -> Option<Refused> {
        sets.cook(set, extra).err().map(|(refused, _)| refused)
    }

    #[test]
    fn a_pair_names_each_member_the_other_and_the_sibling_keeps_its_melee() {
        let mut sets = Table::<4>::new();
        assert_eq!(sets.other(1), None);
        // the 0.21 set is cooked first (its 0.26 set's query asks for it), with its melee
        sets.cook(2, Extra::Melee([10, 11, 12, 13])).unwrap();
        sets.cook(1, Extra::Sibling(Held(2))).unwrap();
        assert_eq!(sets.other(1), Some(Other::V021(2)));
        assert_eq!(sets.other(2), Some(Other::V026(1)));
        assert_eq!(sets.other(3), None);
        assert_eq!((sets.family(2), sets.family(1), sets.family(3)), (1, 1, 3));
        assert_eq!(sets.melee(2), Some(&[10, 11, 12, 13]));
        assert_eq!(sets.melee(1), None);
        assert!(matches!(sets.uncook(1), Some(Extra::Sibling(Held(2)))));
        assert_eq!(sets.other(1), None);
        assert_eq!(sets.other(2), None);
        assert_eq!(sets.family(2), 2);
        assert!(matches!(sets.uncook(2), Some(Extra::Melee([10, 11, 12, 13]))));
        assert!(sets.uncook(2).is_none());
    }

    #[test]
    fn a_gun_takes_the_set_of_its_holder_and_keeps_it_when_it_has_it() {
        let (v021, v026, lobby) = (Holder::Match(AnimationSet::V021), Holder::Match(AnimationSet::V026), Holder::Lobby);
        // a 0.26 set installed (as cooked), its sibling 2
        assert_eq!(chosen(1, Some(Other::V021(2)), v021), Some(2));
        assert_eq!(chosen(1, Some(Other::V021(2)), v026), None);
        assert_eq!(chosen(1, Some(Other::V021(2)), lobby), None);
        // its 0.21 set installed (a gun a 0.21 player held before)
        assert_eq!(chosen(2, Some(Other::V026(1)), v026), Some(1));
        assert_eq!(chosen(2, Some(Other::V026(1)), lobby), Some(1));
        assert_eq!(chosen(2, Some(Other::V026(1)), v021), None);
        // a set in no pair: the game's own for every holder
        for holder in [v021, v026, lobby] {
            assert_eq!(chosen(3, None, holder), None);
        }
    }

    #[test]
    fn a_set_config_that_breaks_a_rule_is_refused_and_its_extra_handed_back() {
        let mut sets = Table::<3>::new();
        assert_eq!(refused(&mut sets, 1, Extra::Sibling(Held(1))), Some(Refused::Itself));
        sets.cook(1, Extra::Sibling(Held(2))).unwrap();
        assert_eq!(refused(&mut sets, 3, Extra::Sibling(Held(1))), Some(Refused::SiblingHasSibling));
        assert_eq!(refused(&mut sets, 3, Extra::Sibling(Held(2))), Some(Refused::SiblingTaken));
        assert_eq!(refused(&mut sets, 1, Extra::Sibling(Held(4))), Some(Refused::Twice));
        assert_eq!(refused(&mut sets, 1, Extra::Melee([0; 4])), Some(Refused::Twice));
        assert_eq!(refused(&mut sets, 2, Extra::Sibling(Held(4))), Some(Refused::Twice));
        let Err((_, Extra::Sibling(back))) = sets.cook(2, Extra::Sibling(Held(4))) else { panic!() };
        assert_eq!(back, Held(4));
        sets.cook(5, Extra::Sibling(Held(6))).unwrap();
        sets.cook(6, Extra::Melee([0; 4])).unwrap();
        assert_eq!(refused(&mut sets, 7, Extra::Melee([0; 4])), Some(Refused::Full));
        assert_eq!(sets.other(5), Some(Other::V021(6)));
    }
}
