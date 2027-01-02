//! A kit's modifiers in the game's memory, for patch 479 (modifiers): 68 numbers of its own, from the skills, and a list of
//! nodes of each kind, one for each worn item, artefact, medicine and weapon that changes it.

use core::iter::successors;

use game_core::modifiers::{Modifier, Modifiers, total};

use super::context::Context;
use super::hook::Thread;
use super::medical::kit_modifiers;
use super::world::read;
use super::artefact_hunt::ModifiersKey;
use super::artefact_skills;
use crate::raw::{self, site};

/// A kit's modifiers, with what the artefact skills and a hunt's artefact change of them.
pub struct KitModifiers<'t> {
    at: raw::PlayerParamsModifiersContainer,
    thread: &'t Thread,
}

impl<'t> KitModifiers<'t> {
    /// # Safety
    /// `at` is a live kit's, on the thread that changes it.
    pub unsafe fn of(at: raw::PlayerParamsModifiersContainer, thread: &'t Thread) -> Self {
        KitModifiers { at, thread }
    }

    /// The kit a player wears.
    ///
    /// # Safety
    /// `player` is live, and as for [`of`](Self::of).
    pub unsafe fn of_player(player: raw::Player, thread: &'t Thread) -> Self {
        KitModifiers { at: kit_modifiers(player).expect("modifiers: a player's kit"), thread }
    }

    fn list(&self, kind: Modifier) -> List {
        // SAFETY: `of`'s contract; a kit has a list of every kind.
        List(unsafe { self.at.lists().at(kind as usize) })
    }

    /// A node joins the list of its kind.
    pub fn link(&self, node: raw::ModifierNode) {
        self.list(kind_of(node)).append(node);
    }

    /// It leaves it.
    pub fn unlink(&self, node: raw::ModifierNode) {
        self.list(kind_of(node)).remove(node);
    }

    /// Nothing changes the kit any more: whoever has a node in a list has let go of it.
    pub fn forget_nodes(&self) {
        Modifier::ALL.into_iter().for_each(|kind| self.list(kind).empty());
    }

    /// A linked node's number changes.
    pub fn set(&self, node: raw::ModifierNode, value: f32) {
        // SAFETY: a linked node's neighbours are live.
        unsafe {
            node.value().write(value);
            if node.prev().is_some_and(|before| read(before.value()) > value)
                || node.next().is_some_and(|after| value > read(after.value()))
            {
                self.list(kind_of(node)).0.sorted().write(0);
            }
        }
    }
}

impl Modifiers for KitModifiers<'_> {
    fn sum(&self, kind: Modifier) -> f32 {
        let index = kind as u32;
        // SAFETY: `of`'s contract: a number of its own for every kind.
        let mut own = unsafe { read(self.at.values().add(kind as usize)) };
        // The Springs change six kinds: the others, which are most that are asked for, are asked of them neither here nor
        // below.
        let of_springs = is_of_springs(index);
        if of_springs && let Some(springs) = artefact_skills::shared_modifier(self.thread, self.at, index) {
            own += springs;
        }
        if let Some(carried) = crate::artefact_hunt::shared_modifier(self.thread, ModifiersKey::of(self.at), index) {
            own += carried;
        }
        let list = self.list(kind);
        list.sort();
        let springs = if of_springs { artefact_skills::own_modifier(self.thread, list.0, index) } else { None };
        match springs {
            Some(sum) => own + sum,
            // SAFETY: as `list`.
            None => total(own, list.nodes().map(|node| unsafe { read(node.value()) })),
        }
    }
}

/// The kinds the Springs change, a bit each in words of 32: every sum of every kit asks, so it is one test and no search.
const SPRING_KINDS: [u32; 3] = {
    let (mut bits, mut n) = ([0u32; 3], 0);
    while n < crate::artefact_skills::SPRING_LISTS.len() {
        let kind = crate::artefact_skills::SPRING_LISTS[n];
        bits[(kind / 32) as usize] |= 1 << (kind % 32);
        n += 1;
    }
    bits
};

fn is_of_springs(kind: u32) -> bool {
    SPRING_KINDS.get((kind / 32) as usize).is_some_and(|bits| bits >> (kind % 32) & 1 != 0)
}

fn kind_of(node: raw::ModifierNode) -> Modifier {
    // SAFETY: a node is made with its kind.
    Modifier::at(unsafe { read(node.index()) }).expect("modifiers: a node's kind")
}

/// The nodes of a kind.
#[derive(Clone, Copy)]
struct List(raw::ModifierList);

impl List {
    fn nodes(self) -> impl Iterator<Item = raw::ModifierNode> {
        // SAFETY: a list's links lead to live nodes: who frees one takes it out first.
        unsafe { successors(self.0.first(), |node| node.next()) }
    }

    /// Puts a node that is in no list before another, or last.
    fn insert(self, node: raw::ModifierNode, after: Option<raw::ModifierNode>) {
        // SAFETY: as `nodes`; every link that names the place is written here.
        unsafe {
            let before = match after {
                Some(after) => after.prev(),
                None => self.0.last(),
            };
            node.set_prev(before);
            node.set_next(after);
            match before {
                Some(before) => before.set_next(Some(node)),
                None => self.0.set_first(Some(node)),
            }
            match after {
                Some(after) => after.set_prev(Some(node)),
                None => self.0.set_last(Some(node)),
            }
            self.0.count().write(read(self.0.count()) + 1);
        }
    }

    fn empty(self) {
        // SAFETY: a live kit's list, whose nodes nobody follows any more.
        unsafe {
            self.0.set_first(None);
            self.0.set_last(None);
            self.0.count().write(0);
            self.0.sorted().write(1);
        }
    }

    fn append(self, node: raw::ModifierNode) {
        self.insert(node, None);
        // SAFETY: as `nodes`.
        unsafe {
            if node.prev().is_some_and(|before| read(before.value()) > read(node.value())) {
                self.0.sorted().write(0);
            }
        }
    }

    fn remove(self, node: raw::ModifierNode) {
        // SAFETY: as `insert`, for a node of this list. An empty list has none: the game takes some out twice.
        unsafe {
            if self.0.first().is_none() {
                return;
            }
            let (before, after) = (node.prev(), node.next());
            match before {
                Some(before) => before.set_next(after),
                None => self.0.set_first(after),
            }
            match after {
                Some(after) => after.set_prev(before),
                None => self.0.set_last(before),
            }
            node.set_prev(None);
            node.set_next(None);
            self.0.count().write(read(self.0.count()) - 1);
        }
    }

    /// Puts the nodes in ascending order, if one came or changed out of it.
    fn sort(self) {
        // SAFETY: as `insert`: it takes the list apart from its front and puts each node back in its place.
        unsafe {
            if read(self.0.sorted()) != 0 {
                return;
            }
            let mut rest = self.0.first();
            self.0.set_first(None);
            self.0.set_last(None);
            self.0.count().write(0);
            while let Some(node) = rest {
                rest = node.next();
                self.insert(node, self.nodes().find(|other| read(other.value()) > read(node.value())));
            }
            self.0.sorted().write(1);
        }
    }
}

/// A base value as a kind changes it.
pub fn apply(ctx: &mut Context<'_>) {
    use site::modifiers_apply as at;
    // SAFETY: at apply_modifier's start EAX is a live kit's modifiers and ESI a kind; the numbers are on the stack.
    let changed = unsafe {
        let kit = KitModifiers::of(at::modifiers(ctx).expect("modifiers: whose"), ctx.thread());
        let told = at::arguments(ctx).expect("modifiers: apply's arguments");
        kit.weighed(Modifier::at(at::kind(ctx)).expect("modifiers: a kind"), read(told.base()), read(told.weight()))
    };
    ctx.set_xmm_f32(0, changed);
}

/// A source's number joins a kit's.
pub fn link(ctx: &mut Context<'_>) {
    use site::modifiers_link as at;
    // SAFETY: at link_modifier's start ECX is a node in no list and EDX a live kit's modifiers.
    unsafe {
        KitModifiers::of(at::modifiers(ctx).expect("modifiers: whose"), ctx.thread())
            .link(at::node(ctx).expect("modifiers: what joins"));
    }
}

/// It leaves its list.
pub fn unlink(ctx: &mut Context<'_>) {
    use site::modifiers_unlink as at;
    // SAFETY: at unlink's start ESI is a kit's list and EAX a node of it.
    let (list, node) = unsafe { (at::list(ctx), at::node(ctx)) };
    List(list.expect("modifiers: a list")).remove(node.expect("modifiers: what leaves"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_spring_kinds_bits_are_the_list() {
        for kind in 0..96 {
            assert_eq!(is_of_springs(kind), crate::artefact_skills::SPRING_LISTS.contains(&kind), "{kind}");
        }
    }
}
