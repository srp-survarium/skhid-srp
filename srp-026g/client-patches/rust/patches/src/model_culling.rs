//! Patch 234: render::scene's model tree is an index of its objects' boxes
//! (the crate spatial-index): its insert, erase and move are done here, its
//! frusta are answered from the index and its moved bytes cleared from it
//! (vostok::models_tree has what and why). The game's own tree has no node.
//! The same objects found, in the index's order: rendering only.

#![forbid(unsafe_code)]

use crate::vostok::log::{Piece::*, line};
use crate::vostok::memory_profile::environment;
use crate::vostok::models_tree::{self, Answer, Compared, Kept, Mirrors, Movement, OctTree, Step, Taken, TreeCallback,
                                 TreeCuboid, TreeObject, TreeResults, TreeTransform};
use crate::vostok::{Context, Flow, GameCell, Lock, NoExit, OrigTreeCuboidCallback, OrigTreeCuboidObjects,
                    OrigTreeDestroy, OrigTreeErase, OrigTreeInsert, OrigTreeMove, OrigTreeUnmoveAll, Thread,
                    model_culling_tree_vtable_handle};

static MIRRORS: Lock<Mirrors> = Lock::new(Mirrors::new());

/// The check (SKHID_CULLING_CHECK=1, read at a tree's birth): the game's own
/// tree is kept beside the index, every objects query is the game's and the
/// index's answer is compared with it. The moved bits are checked against
/// the objects before clearing them.
static CHECK: GameCell<Check> = GameCell::new(Check::Off);

#[derive(Clone, Copy)]
enum Check {
    Off,
    On(Tally),
}

/// The check's sums since its last line.
#[derive(Clone, Copy, Default)]
struct Tally {
    frames: u32,
    movement: Movement,
    queries: u32,
    game: u32,
    mirror: u32,
    only_game: u32,
    only_mirror: u32,
    margin: f32,
}

/// The queries a check line sums.
const TALLIED: u32 = 2000;

impl Tally {
    fn add(self, compared: Compared) -> Tally {
        Tally {
            queries: self.queries + 1,
            game: self.game + compared.game,
            mirror: self.mirror + compared.mirror,
            only_game: self.only_game + compared.differ[0],
            only_mirror: self.only_mirror + compared.differ[1],
            margin: self.margin.max(compared.margin),
            ..self
        }
    }

    fn say(self, held: u32) {
        line(&[Text("model_culling: check: "), Dec(held), Text(" objects, "), Dec(self.frames), Text(" frames, "),
               Dec(self.queries), Text(" queries, the game found "), Dec(self.game),
               Text(", the mirror "), Dec(self.mirror), Text(", only the game "), Dec(self.only_game),
               Text(", only the mirror "), Dec(self.only_mirror), Text(", largest margin of those (um) "),
               Dec((self.margin * 1e6) as u32), Text(", moved "), Dec(self.movement.moved),
               Text(" of "), Dec(self.movement.checked), Text(", movement differences "), Dec(self.movement.differ)]);
    }
}

/// `scene.models_tree_made`: the new tree gets our methods and a mirror.
pub fn on_tree_made(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(tree) = OctTree::made(ctx) {
        let mut value = [0; 4];
        if matches!(CHECK.get(ctx.thread()), Check::Off)
            && environment(ctx.thread(), b"SKHID_CULLING_CHECK\0", &mut value) == Some(b"1") {
            CHECK.set(ctx.thread(), Check::On(Tally::default()));
            line(&[Text("model_culling: the check is on")]);
        }
        let kept = match CHECK.get(ctx.thread()) {
            Check::Off => Kept::Alone,
            Check::On(_) => Kept::Beside,
        };
        MIRRORS.with(ctx.thread(), |mirrors| mirrors.adopt(&tree, model_culling_tree_vtable_handle(), kept));
    }
    Flow::Continue
}

fn tally(thread: &Thread, compared: Compared, held: u32) {
    if let Check::On(tally) = CHECK.get(thread) {
        let tally = tally.add(compared);
        let tally = if tally.queries == TALLIED || compared.differ != [0, 0] {
            tally.say(held);
            Tally::default()
        } else {
            tally
        };
        CHECK.set(thread, Check::On(tally));
    }
}

/// `models_tree.insert`: the object in the index. The game's insert runs
/// only for a tree that is not mirrored, or whose own tree is kept beside.
pub fn on_insert(orig: &OrigTreeInsert, tree: &mut OctTree<'_>, object: &TreeObject<'_>, transform: &TreeTransform<'_>) {
    let thread = tree.thread();
    match MIRRORS.with(thread, |mirrors| mirrors.take(tree, object, transform, Step::Insert)) {
        Taken::Ours => return,
        Taken::GivenBack(mirror) => mirror.rebuild(tree),
        Taken::Games => {}
    }
    orig.call(tree, object, transform);
    MIRRORS.with(thread, |mirrors| mirrors.placed(tree, object));
}

/// `models_tree.erase`.
pub fn on_erase(orig: &OrigTreeErase, tree: &mut OctTree<'_>, object: &TreeObject<'_>) {
    if let Taken::Ours = MIRRORS.with(tree.thread(), |mirrors| mirrors.erased(tree, object)) {
        return;
    }
    orig.call(tree, object);
}

/// `models_tree.move`: the object's new box in the index. The game's move
/// (which may erase and insert the object again through the methods) runs
/// only for a tree that is not mirrored, or whose own tree is kept beside.
pub fn on_move(orig: &OrigTreeMove, tree: &mut OctTree<'_>, object: &TreeObject<'_>, transform: &TreeTransform<'_>) {
    let thread = tree.thread();
    match MIRRORS.with(thread, |mirrors| mirrors.take(tree, object, transform, Step::Move)) {
        Taken::Ours => return,
        Taken::GivenBack(mirror) => mirror.rebuild(tree),
        Taken::Games => {}
    }
    orig.call(tree, object, transform);
    MIRRORS.with(thread, |mirrors| mirrors.placed(tree, object));
}

/// `models_tree.cuboid_objects`: select_models', the shadows' and the
/// stages' frusta.
pub fn on_cuboid_objects(orig: &OrigTreeCuboidObjects, tree: &mut OctTree<'_>, mask: u32, cuboid: &TreeCuboid<'_>,
                         results: &mut TreeResults<'_>) -> bool {
    if let Check::On(_) = CHECK.get(tree.thread()) {
        let thread = tree.thread();
        let (found, compared, held) = MIRRORS.with(thread, |mirrors| {
            let (found, compared) =
                mirrors.compare(tree, mask, cuboid, results, |tree, results| orig.call(tree, mask, cuboid, results));
            (found, compared, mirrors.held(tree))
        });
        if let Some(compared) = compared {
            tally(thread, compared, held);
        }
        return found;
    }
    match MIRRORS.with(tree.thread(), |mirrors| mirrors.fill(tree, mask, cuboid, results)) {
        Answer::Mirrored(found) => found,
        Answer::Game => orig.call(tree, mask, cuboid, results),
    }
}

/// `models_tree.cuboid_callback`: select_models' moved-only query.
pub fn on_cuboid_callback(orig: &OrigTreeCuboidCallback, tree: &mut OctTree<'_>, mask: u32, cuboid: &TreeCuboid<'_>,
                          callback: &mut TreeCallback<'_>) -> bool {
    match models_tree::hand_out(&MIRRORS, tree, mask, cuboid, callback) {
        Answer::Mirrored(found) => found,
        Answer::Game => orig.call(tree, mask, cuboid, callback),
    }
}

/// `models_tree.unmove_all`: at the frame's end.
pub fn on_unmove_all(orig: &OrigTreeUnmoveAll, tree: &mut OctTree<'_>) {
    if let Check::On(mut tally) = CHECK.get(tree.thread()) {
        let movement = MIRRORS.with(tree.thread(), |mirrors| mirrors.compare_movement(tree));
        tally.frames += 1;
        tally.movement.checked += movement.checked;
        tally.movement.moved += movement.moved;
        tally.movement.differ += movement.differ;
        if movement.differ != 0 {
            tally.say(movement.checked);
            tally = Tally::default();
        }
        CHECK.set(tree.thread(), Check::On(tally));
    }
    if !MIRRORS.with(tree.thread(), |mirrors| mirrors.unmove(tree)) {
        orig.call(tree);
    }
}

/// `models_tree.destroy`: the mirror goes with the tree.
pub fn on_destroy(orig: &OrigTreeDestroy, tree: &mut OctTree<'_>, flags: u32) -> u32 {
    MIRRORS.with(tree.thread(), |mirrors| mirrors.release(tree));
    orig.call(tree, flags)
}
