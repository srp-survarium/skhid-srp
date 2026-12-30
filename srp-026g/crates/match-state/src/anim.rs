//! The players' animation trees, as a world says them (`world_frame::animation`, the one
//! description of their bits).
//!
//! | kind | most | rows | read by |
//! |---|---|---|---|
//! | tree | 20 (one a place) | `head` 20, `stands` 48 | the pose |
//! | lexeme | 63 a tree (its count's six bits) | `state` 20, `events` 36, `node` 56, `moved` 12, `operands` 4 | every step moves `state`; `events` when one is due; `node` when the tree changes |
//! | operand | 252 a tree | 16 | with its lexeme's weights and speed |
//!
//! A lexeme's rows are the format's own records (`world_frame::animation::{State, Events,
//! Node}`), held as they are: the animation rules read and write those (`animation::saved`).
//! The format bounds a tree's operands only by the memory a game reads the tree into
//! (`TREE_ROOM`, some 2,300 of them); a lexeme names at most three, each a value or a change
//! between two, so 252 is four for each of 63 lexemes. A tree with more is [`Full`]
//! (`DecodeFault::Full`), not read short.
//!
//! [`Full`]: crate::column::Full

use world_frame::animation::{self as wire, Events, Head, Node, Operand, Parted, Small, State};

use crate::bounds::PLACES;
use crate::column::{Cell, Each, Full};
use crate::error::{DecodeFault, EncodeFault};
use crate::id::Place;
use crate::{group, index, row, state_row, table};

pub const MAX_LEXEMES: usize = wire::MAX_LEXEMES;
/// Four for each lexeme (the module's doc).
pub const MAX_OPERANDS: usize = 4 * MAX_LEXEMES;

index! {
    /// A lexeme of a tree: its rank in the tree.
    pub struct LexemeIx(u8) < MAX_LEXEMES;
    /// An operand of a tree: its rank among the tree's, lexeme by lexeme, each before what it
    /// changes from and to.
    pub struct OperandIx(u16) < MAX_OPERANDS;
}

row! {
    /// Which of the tree's operands are a lexeme's: `count` from `first` on.
    pub struct Operands[size 4, align 2] {
        pub first: u16 = 0,
        pub count: u16 = 0,
    }
}

state_row! {
    Option<Head>[size 16, align 4] = None;
    State[size 20, align 4] = State { interval: Small::low(0), before: Small::low(0), seconds: 0.0, weight: 0.0, past: false, stays: false };
    Events[size 36, align 4] = Events { clips: None, weights: None };
    Node[size 56, align 4] = NODE;
    Operand[size 16, align 4] = Operand::Weight { fade: wire::Fade::AtOnce, weight: 0.0 };
}

const NODE: Node = Node {
    time_driver: Small::low(0),
    weight_driver: Small::low(0),
    first: wire::Interval { clip: Small::low(0), nth: Small::low(0) },
    second: None,
    leads: false,
    weight_fade: wire::Fade::AtOnce,
    speed_fade: wire::Fade::AtOnce,
    of_second_object: false,
    group: wire::Optional::NONE,
    weight_group: wire::Optional::NONE,
    stays_at_end: false,
    layer: Small::low(0),
    parts: wire::Parts::All,
    unique_id: wire::Optional::NONE,
    is_heard: false,
    moves_object: false,
    operands: Small::low(0),
};

table! {
    pub struct Lexemes[LexemeIx; MAX_LEXEMES] of Lexeme {
        /// Where it is: what a step moves.
        hot state: State,
        /// What comes next for it.
        hot events: Events,
        /// What it is: changes when the tree does.
        cold node: Node,
        /// Where its clip had its first bone, or how far it has moved its object.
        hot moved: [f32; 3],
        cold operands: Operands,
    }

    pub struct TreeOperands[OperandIx; MAX_OPERANDS] of TreeOperand {
        hot operand: Operand,
    }
}

group! {
    /// One player's tree.
    pub struct Tree {
        /// `None`: the player has no tree (its block's flag is clear).
        pub head: Cell<Option<Head>> = Cell::EMPTY,
        /// Where the first object stands: three axes and a place.
        pub stands: Cell<[f32; 12]> = Cell::EMPTY,
        pub lexemes: Lexemes = Lexemes::EMPTY,
        pub operands: TreeOperands = TreeOperands::EMPTY,
    }
}

/// Every place's tree.
pub type Trees = Each<Place, Tree, PLACES>;

/// A tree being told what a world says of it.
struct Told<'a> {
    tree: &'a mut Tree,
    head: Head,
    /// The lexeme whose operands come now.
    of: Option<LexemeIx>,
    full: Option<Full>,
}

impl Told<'_> {
    fn lexeme(&mut self, lexeme: usize) -> Option<LexemeIx> {
        while self.tree.lexemes.len() <= lexeme {
            let empty = Lexeme {
                state: <State as crate::column::Row>::EMPTY,
                events: <Events as crate::column::Row>::EMPTY,
                node: NODE,
                moved: [0.0; 3],
                operands: Operands { first: 0, count: 0 },
            };
            if let Err(full) = self.tree.lexemes.push(empty) {
                self.full.get_or_insert(full);
                return None;
            }
        }
        LexemeIx::new(lexeme)
    }
}

impl Parted for Told<'_> {
    fn set_head(&mut self, head: Head) {
        self.head = head;
    }

    fn set_state(&mut self, lexeme: usize, state: State) {
        if let Some(id) = self.lexeme(lexeme) {
            self.tree.lexemes.state[id] = state;
        }
    }

    fn set_events(&mut self, lexeme: usize, events: Events) {
        if let Some(id) = self.lexeme(lexeme) {
            self.tree.lexemes.events[id] = events;
        }
    }

    fn set_stands(&mut self, stands: [f32; 12]) {
        self.tree.stands.set(stands);
    }

    fn set_node(&mut self, lexeme: usize, node: Node) {
        if let Some(id) = self.lexeme(lexeme) {
            self.tree.lexemes.node[id] = node;
        }
    }

    fn operands_of(&mut self, lexeme: usize) {
        self.of = self.lexeme(lexeme);
        if let Some(id) = self.of {
            self.tree.lexemes.operands[id] = Operands { first: self.tree.operands.len() as u16, count: 0 };
        }
    }

    fn set_operand(&mut self, operand: Operand) {
        match self.tree.operands.push(TreeOperand { operand }) {
            Ok(_) => {
                if let Some(id) = self.of {
                    self.tree.lexemes.operands[id].count += 1;
                }
            }
            Err(full) => {
                self.full.get_or_insert(full);
            }
        }
    }

    fn set_moved(&mut self, lexeme: usize, moved: [f32; 3]) {
        if let Some(id) = self.lexeme(lexeme) {
            self.tree.lexemes.moved[id] = moved;
        }
    }
}

/// A tree saying itself to a world's writer.
struct Says<'a> {
    tree: &'a Tree,
    head: Head,
    /// The next operand to say.
    next: usize,
}

impl Says<'_> {
    fn lexeme(&self, lexeme: usize) -> Option<LexemeIx> {
        self.tree.lexemes.id(lexeme)
    }
}

impl Parted for Says<'_> {
    fn head(&mut self) -> Head {
        self.head
    }

    fn state(&mut self, lexeme: usize) -> State {
        self.lexeme(lexeme).map(|id| self.tree.lexemes.state[id]).unwrap_or_default()
    }

    fn events(&mut self, lexeme: usize) -> Events {
        self.lexeme(lexeme).map(|id| self.tree.lexemes.events[id]).unwrap_or_default()
    }

    fn stands(&mut self) -> [f32; 12] {
        *self.tree.stands.get()
    }

    fn node(&mut self, lexeme: usize) -> Node {
        self.lexeme(lexeme).map(|id| self.tree.lexemes.node[id]).unwrap_or_default()
    }

    fn operand(&mut self) -> Operand {
        self.tree.operands.id(self.next).map(|id| self.tree.operands.operand[id]).unwrap_or_default()
    }

    fn set_operand(&mut self, _: Operand) {
        self.next += 1;
    }

    fn moved(&mut self, lexeme: usize) -> [f32; 3] {
        self.lexeme(lexeme).map(|id| self.tree.lexemes.moved[id]).unwrap_or_default()
    }
}

/// Reads the tree at the start of `bytes` into `tree`; `None` for a player with none.
pub(crate) fn decode(bytes: Option<&[u8]>, tree: &mut Tree) -> Result<(), DecodeFault> {
    tree.lexemes.clear();
    tree.operands.clear();
    tree.stands.set([0.0; 12]);
    tree.head.set(None);
    let Some(bytes) = bytes else {
        return Ok(());
    };
    let mut told = Told { tree, head: Head::default(), of: None, full: None };
    wire::read(bytes, &mut told).map_err(DecodeFault::Tree)?;
    let Told { tree, head, full, .. } = told;
    if let Some(full) = full {
        return Err(DecodeFault::Full(full));
    }
    tree.head.set(Some(head));
    Ok(())
}

/// Writes `tree` to the start of `out` and says how many bytes it took; `None` for a player
/// with none.
pub(crate) fn encode(tree: &Tree, out: &mut [u8]) -> Result<Option<usize>, EncodeFault> {
    let Some(head) = *tree.head.get() else {
        return Ok(None);
    };
    let head = Head { lexemes: Small::low(tree.lexemes.len() as u32), ..head };
    let mut says = Says { tree, head, next: 0 };
    wire::write(&mut says, out).map(Some).map_err(EncodeFault::Tree)
}
