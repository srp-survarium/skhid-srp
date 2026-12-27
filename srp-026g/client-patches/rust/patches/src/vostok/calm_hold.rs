//! The native side of patch 608: where the hands of a man's weapon are told to go, and his arms.
//!
//! A weapon has four places for a hand and four sets of its fingers: idle, reload, reload pivot and
//! the lobby's. The hand solver (`hand_to_weapon_ik_solver`, weapon +1A20h) and the finger corrector
//! (`fingers_to_weapon_corrector`, weapon +20F0h) hold which one each hand has now, with the change to
//! it over 0.3 s; a game saves both with its own states, and a world that is sent has neither
//! (0x2988A0). The clips say which: a clip's word is an event, and both make a target of it (0x392D90,
//! 0x390AC0). No clip of a match asks for the lobby's place.
//!
//! In the pose that is drawn the solver (0x3930B0) turns the upper arm and the forearm so that the hand is
//! on its place, the elbow in the plane where the clip has it (0x3931A0). It writes these two and the hand,
//! each in the space of the bone before it (0x397B40 goes up that chain); the bones that hang on them get
//! their places after it (0x39F7F0).

use calm_hold::arm::Arm;
use calm_hold::right::Way;
use mission_rule::Place;
use weapon_modules::{Affine, DictId, FINGERS, Placement};

use super::attachments::{HandSet, Records, WeaponId};
use super::calm_walk::gun;
use super::context::{Context, Reg};
use super::hook::Thread;
use super::log::{self, Piece};
use super::types::GameTime;
use super::world::{Skeleton, floats, read, write_floats};
use crate::raw;

/// The additive weapon `hands_only/*` layer applied over base body clips (0x31EBD0 sets node+0x54 = 1;
/// layer 4 is look-pitch via 0x335E01, layer 5 is recoil/aim via 0x2E14C2).
const HANDS_LAYER: u32 = 1;
const HANDS_LAYER_SAVED_MAX: usize = 8;

/// Saved hands-layer (layer 1) weights for one player while `update_bones_matrices` computes his drawn pose.
#[derive(Clone, Copy)]
pub struct SavedHandsLayer {
    count: u8,
    entries: [(usize, u32); HANDS_LAYER_SAVED_MAX],
}

impl SavedHandsLayer {
    pub const EMPTY: SavedHandsLayer = SavedHandsLayer { count: 0, entries: [(0, 0); HANDS_LAYER_SAVED_MAX] };

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }
}

/// A player's animation tree right before or after `update_bones_matrices` computes his drawn bones.
pub struct BoneTree<'t> {
    player: raw::Player,
    place: Place,
    time: GameTime,
    gun: Option<DictId>,
    _thread: &'t Thread,
}

impl<'t> BoneTree<'t> {
    /// At `calm_hold.bones_before`.
    pub fn before(ctx: &'t Context<'_>) -> Option<BoneTree<'t>> {
        // SAFETY: wrapper of update_bones_matrices (0x2956E0); ECX is the player's step item whose +1F8h is the live player.
        unsafe {
            let player = raw::site::calm_hold_bones_before::item(ctx)?.player()?;
            BoneTree::of(ctx.thread(), player)
        }
    }

    /// At `calm_hold.bones_after`.
    pub fn after(ctx: &'t Context<'_>) -> Option<BoneTree<'t>> {
        // SAFETY: same step item immediately after call 0x2FF600 returns.
        unsafe {
            let player = raw::site::calm_hold_bones_after::item(ctx)?.player()?;
            BoneTree::of(ctx.thread(), player)
        }
    }

    /// # Safety
    /// `player` is alive for the hook.
    unsafe fn of(thread: &'t Thread, player: raw::Player) -> Option<BoneTree<'t>> {
        // SAFETY: the caller's.
        unsafe {
            let place = Place::new(read(player.place()))?;
            let time = GameTime(read(player.time()));
            Some(BoneTree { player, place, time, gun: gun(player), _thread: thread })
        }
    }

    pub fn place(&self) -> Place {
        self.place
    }

    pub fn time(&self) -> GameTime {
        self.time
    }

    pub fn gun(&self) -> Option<DictId> {
        self.gun
    }

    /// Temporarily zeroes this player's non-zero layer-1 (`hands_only`) animation weights for the duration of
    /// `update_bones_matrices`, returning the exact original bit patterns so they can be restored immediately after.
    pub fn silence_hands_layer(&self) -> SavedHandsLayer {
        let mut saved = SavedHandsLayer::EMPTY;
        // SAFETY: the live player's animation tree on the bone-compute path; only weights of nodes belonging to this
        // player on layer 1 are saved and zeroed, then restored in `on_bones_after` before simulation continues.
        unsafe {
            let Some(tree) = self.player.animation_tree() else { return saved };
            let Some(animations) = tree.animations() else { return saved };
            let count = read(tree.animation_count()) as usize;
            let owner = self.player.address();
            for at in 0..count {
                let state = animations.at(at);
                let Some(node) = state.node() else { continue };
                if read(node.animated_object()) != owner || read(node.layer()) != HANDS_LAYER {
                    continue;
                }
                let weight = read(state.weight());
                // Match animation_layers_026g.asm: NaN counts as non-zero.
                if weight != 0.0 {
                    if usize::from(saved.count) < HANDS_LAYER_SAVED_MAX {
                        saved.entries[usize::from(saved.count)] = (at, weight.to_bits());
                        saved.count += 1;
                        state.weight().write_volatile(0.0);
                    } else {
                        log::line(&[Piece::Text("calm_hold: hands-layer save table full for place "), Piece::Dec(u32::from(self.place.get()))]);
                        break;
                    }
                }
            }
        }
        saved
    }

    /// Restores the exact layer-1 weight bit patterns saved by [`silence_hands_layer`].
    pub fn restore_hands_layer(&self, saved: SavedHandsLayer) {
        if saved.is_empty() {
            return;
        }
        // SAFETY: restores the exact same tree slots zeroed immediately prior to call 0x2FF600.
        unsafe {
            let Some(tree) = self.player.animation_tree() else { return };
            let Some(animations) = tree.animations() else { return };
            let count = read(tree.animation_count()) as usize;
            for &(at, bits) in &saved.entries[..usize::from(saved.count)] {
                if at < count {
                    animations.at(at).weight().write_volatile(f32::from_bits(bits));
                }
            }
        }
    }
}

/// A weapon's two hands.
const LEFT: u32 = 0;
const RIGHT: u32 = 1;

/// The floats of a joint's matrix.
const MATRIX: usize = 16;
/// The forefinger's three joints among a set's floats: the thumb's are before them.
const FOREFINGER: core::ops::Range<usize> = 3 * MATRIX..6 * MATRIX;

/// Which of its places a hand goes to, or its fingers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goes {
    /// The place that the weapon's clips ask for while its man only holds it.
    Aiming,
    /// The lobby's, which a calm man of a mission has for his own.
    Calm,
    /// Nowhere: where his clip has it.
    Free,
}

/// The number of a place, as the hand solver or the finger corrector has it.
type Number = fn(Goes) -> u32;

impl Goes {
    /// A hand's target in the hand solver.
    fn target(self) -> u32 {
        match self {
            Goes::Aiming => HandSet::Idle.index() as u32,
            Goes::Calm => HandSet::Lobby.index() as u32,
            Goes::Free => 5,
        }
    }

    /// Its fingers' in the finger corrector.
    fn fingers(self) -> u32 {
        match self {
            Goes::Free => 4,
            Goes::Aiming | Goes::Calm => self.target(),
        }
    }
}

/// The hands on the weapon that a man holds, at his tick.
pub struct Hands<'t> {
    weapon: raw::Weapon,
    records: Records<'t>,
    time: GameTime,
    place: Option<Place>,
}

impl<'t> Hands<'t> {
    /// At `battery.carrier_tick`; none if he holds nothing that hands are put on.
    pub fn at(ctx: &'t Context<'_>) -> Option<Hands<'t>> {
        // SAFETY: base_player::tick's live player and the item he holds. A client's weapon has an
        // object with a hand solver and a finger corrector, which its vtable tells.
        unsafe {
            let player = raw::site::battery_carrier_tick::player(ctx)?;
            let held = player.held_item()?;
            if read(held.vtable()) != raw::image::WEAPON_VTABLE {
                return None;
            }
            let weapon = held.weapon();
            if read(weapon.hands_object_vtable()) != raw::image::FINGER_CORRECTION_VTABLE {
                return None;
            }
            let (records, time, place) = (Records::of(ctx.thread(), weapon), GameTime(read(player.time())), Place::new(read(player.place())));
            Some(Hands { weapon, records, time, place })
        }
    }

    /// Whether this is a whole tick of the world, not a frame drawn between two of them.
    pub fn at_a_whole_tick(&self) -> bool {
        self.time.tick().start() == self.time
    }

    /// Whose hands they are, and his time.
    pub fn holder(&self) -> Option<(Place, GameTime)> {
        self.place.map(|place| (place, self.time))
    }

    pub fn weapon(&self) -> WeaponId {
        self.records.id()
    }

    pub fn gun(&self) -> Option<DictId> {
        self.records.gun()
    }

    /// Whether the left one is at the calm place, on its way there or on its way back.
    pub fn left_is_calm(&self) -> bool {
        // SAFETY: the live weapon's own record of its left hand.
        let way = unsafe {
            let hand = self.weapon.hand_ik();
            (read(hand.target()), read(hand.previous()), read(hand.blend_end()))
        };
        self.is_calm(way) || self.fingers_are_calm(LEFT)
    }

    /// The same of the right one's fingers.
    pub fn right_fingers_are_calm(&self) -> bool {
        self.fingers_are_calm(RIGHT)
    }

    fn fingers_are_calm(&self, hand: u32) -> bool {
        // SAFETY: the live weapon's own records of its hands' fingers, the hand one of the two.
        self.is_calm(unsafe {
            let fingers = self.weapon.hand_fingers().at(hand as usize);
            (read(fingers.target()), read(fingers.previous()), read(fingers.blend_end()))
        })
    }

    fn is_calm(&self, (target, previous, blend_end): (u32, u32, u32)) -> bool {
        let calm = Goes::Calm.target();
        target == calm || previous == calm && self.time.0 < blend_end
    }

    /// The left one and its fingers set off for there, wherever they are.
    pub fn left_goes(&self, to: Goes) {
        self.left_goes_from(|_, _| true, to);
    }

    /// The left one and its fingers go back to the aiming place from the calm one, and from where his clip has them if
    /// that was a motion's. One that another clip has at a third place, as in a reload, is not called back.
    pub fn left_goes_back(&self, from_a_motion: impl Fn() -> bool) {
        let leaves = |at, number: Number| at == number(Goes::Calm) || at == number(Goes::Free) && from_a_motion();
        self.left_goes_from(leaves, Goes::Aiming);
    }

    /// `leaves` says of each, by the number of the place that it is at, whether it sets off.
    fn left_goes_from(&self, leaves: impl Fn(u32, Number) -> bool, to: Goes) {
        let (long, now) = (0, self.time.0);
        let sets_off = |at: u32, number: Number| at != number(to) && leaves(at, number);
        // SAFETY: the live weapon's solver and corrector, by the game's own change of a target (as
        // 0x298680 makes one), on the simulation's thread.
        unsafe {
            let (hand, fingers) = (self.weapon.hand_ik(), self.weapon.hand_fingers());
            if sets_off(read(hand.target()), Goes::target) {
                raw::engine_hand_set_target(LEFT, Some(hand), now, long, to.target());
            }
            if sets_off(read(fingers.target()), Goes::fingers) {
                raw::engine_fingers_set_target(LEFT, now, Some(fingers), long, to.fingers());
            }
        }
    }

    /// The right one and its fingers go back to where each was before a motion had them, if that was a motion's.
    pub fn right_goes_back(&self, from_a_motion: impl Fn() -> bool) {
        if self.is_free(RIGHT) && from_a_motion() {
            self.goes_back(RIGHT);
        }
    }

    fn is_free(&self, hand: u32) -> bool {
        // SAFETY: the live weapon's own record of one of its two hands.
        unsafe { read(self.weapon.hand_ik().at(hand as usize).target()) == Goes::Free.target() }
    }

    /// Both hands and their fingers go where the clip has them, from wherever on the gun they are.
    pub fn both_go_free(&self) {
        let free = |at: u32, place: u32| (at != place).then_some(place);
        for hand in [LEFT, RIGHT] {
            self.sends(hand, |at| free(at, Goes::Free.target()), |at| free(at, Goes::Free.fingers()));
        }
    }

    /// Both go back from where the clip has them to where each was before: the weapon keeps that of each.
    pub fn both_go_back(&self) {
        for hand in [LEFT, RIGHT] {
            self.goes_back(hand);
        }
    }

    /// One hand and its fingers go back to where each was before it went free: the weapon keeps that of each.
    fn goes_back(&self, hand: u32) {
        let back = |at: u32, free: u32, before: u32| (at == free && before != free).then_some(before);
        // SAFETY: the live weapon's own records of one of its two hands.
        let (of_hand, of_fingers) = unsafe {
            let solver = self.weapon.hand_ik().at(hand as usize);
            (read(solver.previous()), read(self.weapon.hand_fingers().at(hand as usize).previous()))
        };
        self.sends(
            hand,
            |at| back(at, Goes::Free.target(), of_hand),
            |at| back(at, Goes::Free.fingers(), of_fingers),
        );
    }

    /// Sends one hand, and its fingers, off: each to what is said of it by the number of the place it is at.
    fn sends(&self, hand: u32, to: impl Fn(u32) -> Option<u32>, fingers_to: impl Fn(u32) -> Option<u32>) {
        let (long, now) = (0, self.time.0);
        // SAFETY: the live weapon's solver and corrector, by the game's own change of a target (as
        // 0x298680 makes one), on the simulation's thread; the hand is one of the two.
        unsafe {
            let (solver, fingers) = (self.weapon.hand_ik(), self.weapon.hand_fingers());
            if let Some(target) = to(read(solver.at(hand as usize).target())) {
                raw::engine_hand_set_target(hand, Some(solver), now, long, target);
            }
            if let Some(target) = fingers_to(read(fingers.at(hand as usize).target())) {
                raw::engine_fingers_set_target(hand, now, Some(fingers), long, target);
            }
        }
    }

    /// The right one's fingers go from the aiming set to the calm one, or back. Fingers that a clip has at
    /// a third set, or leaves to itself, stay with it.
    pub fn right_fingers_go(&self, to: Goes) {
        let from = if to == Goes::Calm { Goes::Aiming } else { Goes::Calm };
        // SAFETY: as in `left_goes`.
        unsafe {
            let hands = self.weapon.hand_fingers();
            if read(hands.at(RIGHT as usize).target()) == from.target() {
                raw::engine_fingers_set_target(RIGHT, self.time.0, Some(hands), 0, to.target());
            }
        }
    }

    /// The weapon's calm place, in the lobby's stead: `hand` on the bone that its aiming one hangs on.
    pub fn put_left(&mut self, hand: &Affine, fingers: &[Affine; FINGERS]) {
        let bone = self.records.left_hand(HandSet::Idle).bone;
        self.records.set_left_hand(HandSet::Lobby, &Placement { bone, offset: *hand });
        self.records.set_left_fingers(HandSet::Lobby, fingers);
    }

    /// The right one's calm fingers, in the lobby's stead: `forefinger`, its three joints each in the one
    /// before it, and the others as for aiming.
    pub fn put_forefinger(&mut self, forefinger: &[Affine; 3]) {
        // SAFETY: two of the right hand's four sets, inside the weapon's own object.
        unsafe {
            let sets = self.weapon.right_fingers();
            let of = |set: HandSet| sets.at(set.index()).matrices();
            let mut fingers: [f32; FINGERS * MATRIX] = floats(of(HandSet::Idle));
            for (matrix, joint) in fingers[FOREFINGER].as_chunks_mut::<MATRIX>().0.iter_mut().zip(forefinger) {
                *matrix = joint.matrix();
            }
            write_floats(of(HandSet::Lobby), fingers);
        }
    }
}

/// Where a man's hands are on their ways as his pose is drawn, right after they were put on his weapon.
pub struct PlacedHands<'t> {
    records: Records<'t>,
    solved: raw::HandIk,
    fingers: raw::Weapon,
    place: Option<Place>,
    now: u32,
}

impl<'t> PlacedHands<'t> {
    /// At `calm_hold.hands_placed`; none if he holds nothing that hands are put on.
    pub fn at(ctx: &'t Context<'_>) -> Option<PlacedHands<'t>> {
        use raw::site::calm_hold_hands_placed as site;
        // SAFETY: process_hands_ik's frame and its arguments, as at `hands_ik.placed`: the held weapon (0 for
        // none), alive while mt_draw's bone pass runs on this thread; a weapon in somebody's hands has him for its
        // user.
        unsafe {
            let (frame, args) = (site::frame(ctx)?, site::args(ctx)?);
            let weapon = frame.weapon()?;
            if read(weapon.hands_object_vtable()) != raw::image::FINGER_CORRECTION_VTABLE {
                return None;
            }
            let place = weapon.user().and_then(|user| Place::new(read(user.place())));
            let records = Records::of(ctx.thread(), weapon);
            Some(PlacedHands { records, solved: weapon.hand_ik(), fingers: weapon, place, now: read(args.time()) })
        }
    }

    pub fn gun(&self) -> Option<DictId> {
        self.records.gun()
    }

    /// Whose they are.
    pub fn place(&self) -> Option<Place> {
        self.place
    }

    /// How far the left hand is at the calm place ([`Way::calm_share`]).
    pub fn left_calm_share(&self) -> f32 {
        let calm = Goes::Calm.target();
        // SAFETY: the live weapon's own record of its left hand.
        let way = unsafe {
            let hand = self.solved;
            let (end, length) = (read(hand.blend_end()), read(hand.blend_length()));
            Way { to_calm: read(hand.target()) == calm, from_calm: read(hand.previous()) == calm, end, length }
        };
        way.calm_share(self.now)
    }

    /// The same of the right hand's fingers: the hand itself goes nowhere else when a man turns calm.
    pub fn right_calm_share(&self) -> f32 {
        let calm = Goes::Calm.fingers();
        // SAFETY: the live weapon's own record of its right hand's fingers.
        let way = unsafe {
            let fingers = self.fingers.hand_fingers().at(RIGHT as usize);
            let (target, previous) = (read(fingers.target()), read(fingers.previous()));
            let (end, length) = (read(fingers.blend_end()), read(fingers.blend_length()));
            Way { to_calm: target == calm, from_calm: previous == calm, end, length }
        };
        way.calm_share(self.now)
    }
}

/// Which of a man's arms.
#[derive(Clone, Copy)]
pub enum Side {
    Left,
    Right,
}

impl Side {
    /// The names of its bones: the upper arm, the forearm and the hand.
    fn bones(self) -> [&'static str; 3] {
        match self {
            Side::Left => ["LeftArm", "LeftForeArm", "LeftHand"],
            Side::Right => ["RightArm", "RightForeArm", "RightHand"],
        }
    }
}

/// The bones of one of his arms there: the upper arm, the forearm and the hand, each in the space of the bone
/// before it.
pub struct BoneArm {
    bones: [raw::Float4x4; 3],
    base: Affine,
}

impl BoneArm {
    /// At `calm_hold.hands_placed`. It looks three names up in his skeleton.
    pub fn at(ctx: &Context<'_>, side: Side) -> Option<BoneArm> {
        let figure = Figure::at(ctx)?;
        let [upper, fore, hand] = side.bones();
        let (upper, base) = figure.bone(upper)?;
        Some(BoneArm { bones: [upper, figure.bone(fore)?.0, figure.bone(hand)?.0], base })
    }

    pub fn pose(&self) -> Arm {
        // SAFETY: three matrices of the user's bones, which the solver has just written.
        let [upper, fore, hand] = self.bones.map(|bone| Affine::from_matrix(&unsafe { floats(bone.value()) }));
        Arm { upper, fore, hand }
    }

    /// The space that the upper arm is in, in the model's.
    pub fn base(&self) -> Affine {
        self.base
    }

    pub fn put(&mut self, arm: &Arm) {
        for (bone, place) in self.bones.iter().zip([&arm.upper, &arm.fore, &arm.hand]) {
            // SAFETY: as in `pose`; the bones that hang on these are made after the site.
            unsafe { write_floats(bone.value(), place.matrix()) };
        }
    }
}

/// The bone that the gun in his hands is drawn at, in the space of the bone before it.
pub struct BoneGun {
    bone: raw::Float4x4,
    base: Affine,
}

impl BoneGun {
    /// At `calm_hold.hands_placed`.
    pub fn at(ctx: &Context<'_>) -> Option<BoneGun> {
        let (bone, base) = Figure::at(ctx)?.bone("Weapon")?;
        Some(BoneGun { bone, base })
    }

    pub fn pose(&self) -> Affine {
        // SAFETY: a matrix of the user's bones, this frame's.
        Affine::from_matrix(&unsafe { floats(self.bone.value()) })
    }

    /// The space that it is in, in the model's.
    pub fn base(&self) -> Affine {
        self.base
    }

    pub fn put(&mut self, place: &Affine) {
        // SAFETY: as in `pose`; the gun is drawn at it after the site (0x247716).
        unsafe { write_floats(self.bone.value(), place.matrix()) };
    }
}

/// The user's bones in the pose that is drawn, each in the space of the bone before it.
struct Figure<'t> {
    skeleton: Skeleton<'t>,
    bones: raw::Float4x4,
}

impl<'t> Figure<'t> {
    fn at(ctx: &'t Context<'_>) -> Option<Figure<'t>> {
        // SAFETY: the site's arguments, as in `PlacedHands::at`: the user's bones and his skeleton.
        unsafe {
            let args = raw::site::calm_hold_hands_placed::args(ctx)?;
            let skeleton = Skeleton::at(ctx, args.skeleton()?.skeleton()?);
            Some(Figure { skeleton, bones: args.bones()? })
        }
    }

    /// The matrix of the skeleton's `index`th bone: the array leaves object_movement, the skeleton's first, out.
    fn matrix(&self, index: u32) -> Option<raw::Float4x4> {
        // SAFETY: a matrix of the array for each bone of the skeleton but the first; the index is a bone's.
        index.checked_sub(1).map(|at| unsafe { self.bones.at(at as usize) })
    }

    /// A bone by its name: its matrix, and the space that it is in, in the model's.
    fn bone(&self, name: &str) -> Option<(raw::Float4x4, Affine)> {
        let index = self.skeleton.bone_index(name)?;
        let mut base = Affine::IDENTITY;
        let mut above = self.skeleton.bone_parent(index);
        while let Some(bone) = above.and_then(|parent| self.matrix(parent)) {
            // SAFETY: a matrix of the user's bones.
            base = base.then(&Affine::from_matrix(&unsafe { floats(bone.value()) }));
            above = above.and_then(|parent| self.skeleton.bone_parent(parent));
        }
        Some((self.matrix(index)?, base))
    }
}

/// The weapon that `held` is, when it is one. Every thing that a man holds has a hand IK solver, a battery, a medkit
/// and a grenade too, and their clips say the hands' places to it as a weapon's do: only its own kind tells what is
/// round a solver.
///
/// # Safety
/// `held` is alive.
unsafe fn weapon_of(held: raw::PortableInteractiveObject) -> Option<raw::Weapon> {
    // SAFETY: the caller's; a finger correction object is built inside a weapon alone.
    unsafe { (read(held.vtable()) == raw::image::FINGER_CORRECTION_VTABLE).then(|| held.weapon()) }
}

/// A clip's word about the place of a hand or of its fingers, before the game takes it, when it is said to a weapon.
/// One said to anything else, a thing in a man's hands that is no weapon or a map's animated object, is not ours: the
/// game takes it as it is.
pub struct Word<'t> {
    records: Records<'t>,
    holder: Option<(Place, GameTime)>,
    hand: u32,
    /// Where the hand is of these places, or its fingers; none for a clip's own ones.
    at: Option<Goes>,
}

impl<'t> Word<'t> {
    /// At `calm_hold.hand_word`, of either hand.
    pub fn of_the_hand(ctx: &'t Context<'_>) -> Option<Word<'t>> {
        use raw::site::calm_hold_hand_word as site;
        // SAFETY: the event's own frame: its solver is alive, and when a held object's handler called, so is that
        // object round it.
        unsafe {
            let frame = site::frame(ctx)?;
            if read(frame.return_address()) != raw::image::HAND_WORD_RETURN_OF_HELD_OBJECT {
                return None;
            }
            let (solver, hand) = (frame.hand_ik()?, read(frame.hand()));
            let weapon = weapon_of(solver.held_object())?;
            let at = (hand <= RIGHT).then(|| solver.at(hand as usize).target())?;
            Some(Word::on(ctx, weapon, hand, read(at), Goes::target))
        }
    }

    /// At `calm_hold.fingers_word`, of either hand.
    pub fn of_the_fingers(ctx: &'t Context<'_>) -> Option<Word<'t>> {
        use raw::site::calm_hold_fingers_word as site;
        // SAFETY: as `of_the_hand`, its corrector.
        unsafe {
            let frame = site::frame(ctx)?;
            if read(frame.return_address()) != raw::image::FINGERS_WORD_RETURN_OF_HELD_OBJECT {
                return None;
            }
            let (hands, hand) = (frame.fingers()?, read(frame.hand()));
            let weapon = weapon_of(hands.held_object())?;
            let fingers = (hand <= RIGHT).then(|| hands.at(hand as usize))?;
            Some(Word::on(ctx, weapon, hand, read(fingers.target()), Goes::fingers))
        }
    }

    /// # Safety
    /// `weapon` is alive.
    unsafe fn on(ctx: &'t Context<'_>, weapon: raw::Weapon, hand: u32, at: u32, number: Number) -> Word<'t> {
        let at = [Goes::Aiming, Goes::Calm, Goes::Free].into_iter().find(|&place| number(place) == at);
        // SAFETY: the caller's; a weapon in somebody's hands has him for its user.
        unsafe {
            let holder = weapon.user().and_then(|user| Some((Place::new(read(user.place()))?, GameTime(read(user.time())))));
            Word { records: Records::of(ctx.thread(), weapon), holder, hand, at }
        }
    }

    /// Whose hand it is, and his time.
    pub fn holder(&self) -> Option<(Place, GameTime)> {
        self.holder
    }

    pub fn at(&self) -> Option<Goes> {
        self.at
    }

    pub fn is_to_the_left(&self) -> bool {
        self.hand == LEFT
    }

    pub fn gun(&self) -> Option<DictId> {
        self.records.gun()
    }

    /// Whether it is said to a hand, or its fingers, that are where a calm man of a mission has them and
    /// everybody in the lobby.
    pub fn is_at_the_calm(&self) -> bool {
        self.at == Some(Goes::Calm)
    }

    /// Whether it is said to a left hand that is at the calm place `hand`.
    pub fn is_to_the_calm(&self, hand: &Affine) -> bool {
        self.is_at_the_calm() && self.records.left_hand(HandSet::Lobby).offset == *hand
    }
}

/// A word for the aiming place that a hand does not hear: it stays at `at`.
pub fn hand_stays(ctx: &mut Context<'_>, at: Goes) {
    stays(ctx, at.target());
}

/// The same of a hand's fingers.
pub fn fingers_stay(ctx: &mut Context<'_>, at: Goes) {
    stays(ctx, at.fingers());
}

/// A hand that is where its clip has it hears no word at all.
pub fn hand_stays_free(ctx: &mut Context<'_>) {
    ctx.set_reg(Reg::Eax, Goes::Free.target());
}

/// The same of its fingers.
pub fn fingers_stay_free(ctx: &mut Context<'_>) {
    ctx.set_reg(Reg::Eax, Goes::Free.fingers());
}

fn stays(ctx: &mut Context<'_>, at: u32) {
    if ctx.reg(Reg::Eax) == Goes::Aiming.target() {
        ctx.set_reg(Reg::Eax, at);
    }
}
