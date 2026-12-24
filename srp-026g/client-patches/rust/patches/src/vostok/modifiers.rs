//! A kit's modifiers in the game's memory, for patch 479 (modifiers): 68 numbers of its own, from the skills, and a list of
//! nodes of each kind, one for each worn item, artefact, medicine and weapon that changes it.

use core::iter::successors;

use game_core::modifiers::{Modifier, Modifiers, total};

use super::context::{Context, Reg};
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
        if let Some(springs) = artefact_skills::shared_modifier(self.thread, self.at, index) {
            own += springs;
        }
        if let Some(carried) = crate::artefact_hunt::shared_modifier(self.thread, ModifiersKey::of(self.at), index) {
            own += carried;
        }
        let list = self.list(kind);
        list.sort();
        match artefact_skills::own_modifier(self.thread, list.0, index) {
            Some(sum) => own + sum,
            // SAFETY: as `list`.
            None => total(own, list.nodes().map(|node| unsafe { read(node.value()) })),
        }
    }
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

/// The most kinds one value asks together: how fast one moves with a weapon at the eye asks two.
const TOGETHER: usize = 8;

/// The same with several kinds, each with its part.
pub fn apply_together(ctx: &mut Context<'_>) {
    // SAFETY: at apply_modifiers' start a live kit's modifiers, the kinds and the base value are on the stack.
    let changed = unsafe {
        let told = site::modifiers_apply_together::arguments(ctx).expect("modifiers: apply_modifiers' arguments");
        let kit = KitModifiers::of(told.modifiers().expect("modifiers: whose"), ctx.thread());
        let given = told.parts().expect("modifiers: the kinds");
        let first = given.begin().expect("modifiers: the first kind");
        let count = given.end().and_then(|end| end.index_from(first)).expect("modifiers: how many kinds");
        let mut parts = [(Modifier::Dispersion, 0.0); TOGETHER];
        let parts = parts.get_mut(..count).expect("modifiers: more kinds together than any value asks");
        for (at, part) in parts.iter_mut().enumerate() {
            let given = first.at(at);
            *part = (Modifier::at(read(given.kind())).expect("modifiers: a kind"), read(given.weight()));
        }
        kit.applied_together(parts, read(told.base()))
    };
    ctx.set_xmm_f32(0, changed);
}

/// Whether a kind that only says yes or no says yes.
pub fn has(ctx: &mut Context<'_>) {
    use site::modifiers_has as at;
    // SAFETY: as `apply`; the answer goes back in EAX.
    let answer = unsafe {
        KitModifiers::of(at::modifiers(ctx).expect("modifiers: whose"), ctx.thread())
            .has(Modifier::at(at::kind(ctx)).expect("modifiers: a kind"))
    };
    ctx.set_reg(Reg::Eax, u32::from(answer));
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
