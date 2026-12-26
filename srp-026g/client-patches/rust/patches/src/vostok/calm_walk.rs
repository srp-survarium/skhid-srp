//! The native side of patch 606: what a man's tree of clips plays now, the clips the game picked for
//! him, and what their request asks of the tree.
//!
//! A tree lists every clip that still weighs in it. One that is on its way out is known by its next
//! weight event. A clip that was itself still coming in when it was given up says so only when that
//! first fade is over, so for a moment two can look alike: the one that belongs to what he does now
//! is taken.

use calm_walk::{Clip, Doing, FORWARD, Pick, Playing, Plays, Step};
use mission_rule::{ClipSlot, ClipSlots, Place};
use weapon_modules::DictId;

use super::context::Context;
use super::hook::Thread;
use super::types::GameTime;
use super::world::{Player, read};
use crate::raw;

/// The calm clips in the order they are looked for: those that belong to what he does come first.
const fn clips(doing: Doing) -> [Clip; 5] {
    match doing {
        Doing::Stands | Doing::Halts | Doing::Crouches => [Clip::Stop, Clip::Stand, Clip::Walk, Clip::Start, Clip::Jog],
        Doing::Walks => [Clip::Start, Clip::Walk, Clip::Stop, Clip::Stand, Clip::Jog],
        Doing::Jogs => [Clip::Jog, Clip::Walk, Clip::Start, Clip::Stop, Clip::Stand],
    }
}

/// A list of movement clips, alive for the match.
#[derive(Clone, Copy)]
pub struct List<'t> {
    clips: raw::LocomotionClips,
    thread: &'t Thread,
}

impl<'t> List<'t> {
    /// # Safety
    /// `clips` is a loaded set and lives for the hook.
    pub(in crate::vostok) unsafe fn new(thread: &'t Thread, clips: raw::LocomotionClips) -> List<'t> {
        List { clips, thread }
    }

    /// Its clip of a slot, by the clip's address.
    pub(in crate::vostok) fn clip(self, slot: u32) -> Option<u32> {
        // SAFETY: a loaded set's 54 clips of standing and walking, each held by the set.
        unsafe { self.clips.stand().at(slot as usize).clip() }.map(|clip| clip.address())
    }

    /// A clip of any of its four tables, which lie on end: a man who stands with his sights down and up, and one who
    /// crouches (0x3359DF, 0x337750).
    fn motion(self, slot: ClipSlot) -> Option<u32> {
        // SAFETY: a loaded set's clips for the first view, each held by the set.
        unsafe { self.clips.stand().at(usize::from(slot.get())).clip() }.map(|clip| clip.address())
    }
}

/// The motions that the match's men can be told to play.
#[derive(Clone, Copy)]
pub struct Motions<'t> {
    pub clips: List<'t>,
    /// Theirs of the list.
    pub slots: ClipSlots,
}

impl Motions<'_> {
    /// The slot of a clip that is one of theirs.
    fn slot_of(self, clip: u32) -> Option<ClipSlot> {
        self.slots.iter().find(|&slot| self.clips.motion(slot) == Some(clip))
    }
}

/// The lists of a mission's match: two of clips that only a calm man plays, and a fallen player's.
#[derive(Clone, Copy)]
pub struct Lists<'t> {
    /// He stands and walks.
    pub calm: List<'t>,
    pub motions: Motions<'t>,
    pub downed: List<'t>,
}

/// The seconds an animation of a tree still has: of the piece it plays, and of all its clip.
struct Left {
    step: Step,
    step_left: f32,
    left: f32,
}

/// # Safety
/// `animation` is a live animation of a tree and `node` its node.
unsafe fn left(animation: raw::AnimationState, node: raw::AnimationNode) -> Option<Left> {
    // SAFETY: the caller's; a node's pieces, `interval_count` of them, live with it.
    unsafe {
        let (pieces, count, now) = (node.intervals()?, read(node.interval_count()), read(animation.interval()));
        let length = |at: u32| read(pieces.at(at as usize).length());
        let step_left = (now < count).then(|| length(now) - read(animation.seconds()))?;
        Some(Left {
            step: if now == 0 { Step::First } else { Step::Second },
            step_left,
            left: step_left + (now + 1..count).map(length).sum::<f32>(),
        })
    }
}

/// The weight event of an animation that ends with it.
const ENDS: u16 = 2;
/// The time group of the walking clips.
const GAIT: u32 = 0;

/// The animations of `player`'s tree that are his own and stay, each with its node and the clip it plays.
///
/// # Safety
/// `player` is alive and his tree is changed by no one while they are gone through.
pub(in crate::vostok) unsafe fn staying(
    player: raw::Player,
) -> impl Iterator<Item = (raw::AnimationState, raw::AnimationNode, u32)> {
    // SAFETY: the caller's; a tree's animations, `animation_count` of them, their nodes and the nodes' pieces
    // live with the tree.
    let tree = unsafe { player.animation_tree().and_then(|tree| Some((read(tree.animation_count()), tree.animations()?))) };
    tree.into_iter().flat_map(move |(count, animations)| {
        (0..count as usize).filter_map(move |at| unsafe {
            let animation = animations.at(at);
            let node = animation.node()?;
            let his = read(node.animated_object()) == player.address() && read(animation.weight_event()) & ENDS == 0;
            let clip = node.intervals()?.at(read(animation.interval()) as usize).clip()?.address();
            his.then_some((animation, node, clip))
        })
    })
}

/// What `player`'s tree plays, with the motion's clip that he is to play now. `own` is his weapon's list, where its
/// plain clips are asked for.
///
/// # Safety
/// `player` is alive and his tree is changed by no one meanwhile.
unsafe fn plays(player: raw::Player, doing: Doing, lists: Lists<'_>, motion: Option<ClipSlot>, own: Option<List<'_>>) -> Plays {
    // SAFETY: the caller's; a node's pieces live with the tree.
    unsafe {
        if player.animation_tree().is_none() {
            return Plays::Other;
        }
        let staying = || staying(player);
        let found = |clip: Option<u32>| staying().find(|(.., plays)| Some(*plays) == clip);
        if let Some(motion) = motion.filter(|&motion| found(lists.motions.clips.motion(motion)).is_some()) {
            return Plays::Motion(motion);
        }
        for clip in clips(doing) {
            if let Some((animation, node, _)) = found(lists.calm.clip(clip.slot()))
                && let Some(Left { step, step_left, left }) = left(animation, node)
            {
                return Plays::Calm(Playing { clip, step, step_left, left });
            }
        }
        if let Some(motion) = staying().find_map(|(.., clip)| lists.motions.slot_of(clip)) {
            return Plays::Motion(motion);
        }
        if own.is_some_and(|own| found(own.clip(doing.slot())).is_some()) {
            return Plays::Plain;
        }
        if staying().any(|(_, node, _)| read(node.time_group()) == GAIT) { Plays::Walking } else { Plays::Other }
    }
}

impl Motions<'_> {
    /// Whether `player`'s tree has a motion's clip that is not on its way out.
    pub fn is_played_by(&self, player: &Player<'_>) -> bool {
        self.is_in_tree(player, ENDS)
    }

    /// The same of one that may be on its way out: while the pose still has something of it.
    pub fn is_seen_on(&self, player: &Player<'_>) -> bool {
        self.is_in_tree(player, 0)
    }

    fn is_in_tree(&self, player: &Player<'_>, but: u16) -> bool {
        // SAFETY: the live player's tree, as in `plays`, on a thread that reads it for his hooks.
        unsafe {
            let tree = player.this.animation_tree();
            let Some((tree, animations)) = tree.and_then(|tree| Some((tree, tree.animations()?))) else { return false };
            (0..read(tree.animation_count()) as usize).any(|at| {
                let animation = animations.at(at);
                let clip = animation.node().and_then(|node| node.intervals()?.at(read(animation.interval()) as usize).clip());
                read(animation.weight_event()) & but == 0 && clip.is_some_and(|clip| self.slot_of(clip.address()).is_some())
            })
        }
    }
}

/// Whether the man of `battery.carrier_tick` has a motion's clip in his tree, one that is on its way out too.
pub fn has_a_motion(ctx: &Context<'_>, motions: Motions<'_>) -> bool {
    in_his_tree(ctx, |plays| motions.slot_of(plays).is_some())
}

/// The same of a clip of the calm walk, by which a calm man stands or walks.
pub fn has_a_calm_clip(ctx: &Context<'_>, calm: List<'_>) -> bool {
    in_his_tree(ctx, |plays| clips(Doing::Stands).iter().any(|clip| calm.clip(clip.slot()) == Some(plays)))
}

/// Whether `is_it` says yes to a clip that the tree of the man of `battery.carrier_tick` has.
fn in_his_tree(ctx: &Context<'_>, is_it: impl Fn(u32) -> bool) -> bool {
    // SAFETY: base_player::tick's live player; his tree, as in `plays`.
    unsafe {
        let tree = raw::site::battery_carrier_tick::player(ctx).and_then(|player| player.animation_tree());
        let Some((tree, animations)) = tree.and_then(|tree| Some((tree, tree.animations()?))) else { return false };
        (0..read(tree.animation_count()) as usize).any(|at| {
            let animation = animations.at(at);
            let clip = animation.node().and_then(|node| node.intervals()?.at(read(animation.interval()) as usize).clip());
            clip.is_some_and(|clip| is_it(clip.address()))
        })
    }
}

/// The dictionary's id of the gun in the player's hands; none for what else he holds.
///
/// # Safety
/// `player` is alive and what he holds is changed by no one meanwhile.
pub(in crate::vostok) unsafe fn gun(player: raw::Player) -> Option<DictId> {
    // SAFETY: the caller's; a weapon's item and its entry in the dictionary live with the weapon.
    unsafe {
        let held = player.held_item()?;
        if ![raw::image::WEAPON_VTABLE, raw::image::WEAPON_CORE_VTABLE].contains(&read(held.vtable())) {
            return None;
        }
        DictId::new(read(held.weapon().item().entry()?.dict_id()))
    }
}

/// The kind of a movement request while the weapon fires.
const FIRING: u32 = 5;

/// The clips the game picked for a man who stands or walks straight ahead with his sights down and
/// does not fire.
pub struct Picked<'t> {
    player: raw::Player,
    pair: raw::ClipPair,
    doing: Doing,
    place: Place,
    gun: Option<DictId>,
    thread: &'t Thread,
}

impl<'t> Picked<'t> {
    /// At `calm_walk.stand_clips`.
    pub fn standing(ctx: &'t Context<'_>) -> Option<Picked<'t>> {
        use raw::site::calm_walk_stand_clips as site;
        // SAFETY: the site's typed registers: its frame, whose pair was just made, its state with
        // its live player, and the request.
        unsafe {
            let (frame, request) = (site::frame(ctx)?, site::request(ctx)?);
            Picked::of(ctx.thread(), frame.state()?, request, frame.clips(), Doing::Stands)
        }
    }

    /// At `calm_walk.crouch_clips`: the crouched states make their pair in the frame of the standing ones.
    pub fn crouching(ctx: &'t Context<'_>) -> Option<Picked<'t>> {
        use raw::site::calm_walk_crouch_clips as site;
        // SAFETY: as `standing`.
        unsafe {
            let (frame, request) = (site::frame(ctx)?, site::request(ctx)?);
            Picked::of(ctx.thread(), frame.state()?, request, frame.clips(), Doing::Crouches)
        }
    }

    /// At `calm_walk.run_clips`.
    pub fn walking(ctx: &'t Context<'_>) -> Option<Picked<'t>> {
        use raw::site::calm_walk_run_clips as site;
        // SAFETY: as `standing`.
        unsafe {
            if site::slot(ctx) != FORWARD {
                return None;
            }
            let (frame, state, request) = (site::frame(ctx)?, site::state(ctx)?, site::request(ctx)?);
            Picked::of(ctx.thread(), state, request, frame.clips(), Doing::Walks)
        }
    }

    /// # Safety
    /// The state's player, the request and the pair are alive for the hook.
    unsafe fn of(
        thread: &'t Thread,
        state: raw::PlayerLogicState,
        request: raw::MovementRequest,
        pair: raw::ClipPair,
        doing: Doing,
    ) -> Option<Picked<'t>> {
        // SAFETY: the caller's.
        unsafe {
            if read(request.aimed()) != 0 || read(request.kind()) == FIRING {
                return None;
            }
            let player = state.player()?;
            Some(Picked { player, pair, doing, place: Place::new(read(player.place()))?, gun: gun(player), thread })
        }
    }

    pub fn thread(&self) -> &'t Thread {
        self.thread
    }

    pub fn place(&self) -> Place {
        self.place
    }

    pub fn gun(&self) -> Option<DictId> {
        self.gun
    }

    /// The torso piece that he is drawn wearing.
    pub fn torso(&self) -> Option<DictId> {
        Player { this: self.player, thread: self.thread }.torso()
    }

    /// By his keys alone: how fast he goes is the rule's to say.
    pub fn doing(&self) -> Doing {
        self.doing
    }

    pub fn time(&self) -> GameTime {
        // SAFETY: the live player's clock.
        GameTime(unsafe { read(self.player.time()) })
    }

    /// What he plays until this pick; `doing` is [`Self::doing`] at his pace, `motion` as in [`plays`].
    pub fn plays(&self, doing: Doing, lists: Lists<'_>, motion: Option<ClipSlot>) -> Plays {
        // SAFETY: the picking player's own tree, on his thread, not yet given the new clips.
        unsafe { plays(self.player, doing, lists, motion, None) }
    }

    /// `pick` in place of the picked pair.
    pub fn take(self, lists: Lists<'_>, pick: Pick) {
        // a list's four tables lie on end, so a slot of any of them is an entry of the first
        let (list, slot) = match pick {
            Pick::Calm(clip) => (lists.calm, clip.slot()),
            Pick::Motion(clip) => (lists.motions.clips, u32::from(clip.get())),
        };
        // SAFETY: the pick's pair, on his thread, and a loaded list.
        unsafe { replace(self.pair, list, 0, slot) };
    }
}

/// The pair of `list` at `table` and `entry` in place of the one that `pair` holds.
///
/// # Safety
/// `pair` is a pick's own, made and not yet read, and alive for the hook.
pub(in crate::vostok) unsafe fn replace(pair: raw::ClipPair, list: List<'_>, table: u32, entry: u32) {
    // SAFETY: the pair holds a reference of each of its clips, which goes back here; the game's own pick
    // makes the new pair there with references of its own. The set is loaded.
    unsafe {
        for given in [pair.first(), pair.second()].into_iter().flatten() {
            let holder = given.address();
            raw::engine_managed_release((&raw const holder).cast_mut().cast());
        }
        raw::engine_movement_clip_pair(Some(list.clips), Some(pair), table, entry);
    }
}

/// The request of a picked calm clip, before the tree reads it.
pub struct Request {
    parameters: raw::LexemeParameters,
    clip: Clip,
}

impl Request {
    /// At `calm_walk.stand_request`; none for a clip that is not one of `calm`'s lists.
    pub fn standing<'t>(ctx: &Context<'_>, calm: impl IntoIterator<Item = List<'t>>) -> Option<Request> {
        // SAFETY: the site's EDI, the filled request.
        unsafe { Request::of(raw::site::calm_walk_stand_request::parameters(ctx)?, calm) }
    }

    /// At `calm_walk.run_request`, the same.
    pub fn walking<'t>(ctx: &Context<'_>, calm: impl IntoIterator<Item = List<'t>>) -> Option<Request> {
        // SAFETY: as `standing`.
        unsafe { Request::of(raw::site::calm_walk_run_request::parameters(ctx)?, calm) }
    }

    /// # Safety
    /// `parameters` are a live request's, its pieces made.
    unsafe fn of<'t>(parameters: raw::LexemeParameters, calm: impl IntoIterator<Item = List<'t>>) -> Option<Request> {
        // SAFETY: the caller's; a clip has a piece at least.
        let plays = unsafe { parameters.intervals()?.at(0).clip()?.address() };
        let of = |list: List<'t>| clips(Doing::Stands).into_iter().find(|clip| list.clip(clip.slot()) == Some(plays));
        let clip = calm.into_iter().find_map(of)?;
        Some(Request { parameters, clip })
    }

    pub fn clip(&self) -> Clip {
        self.clip
    }

    /// It plays as a walking clip does: it moves the body, and its time runs with theirs, so one that
    /// plays gives it its step.
    pub fn play_as_a_walk(self) {
        // SAFETY: the live request, which nothing has read yet.
        unsafe {
            self.parameters.time_group().write(GAIT);
            self.parameters.moves_object().write(1);
        }
    }

    pub fn begin_with_the_first_step(self) {
        // SAFETY: as above.
        unsafe { self.parameters.start_interval().write(0) };
    }
}

/// The posture of a crouched man.
const CROUCHED: u32 = 1;
/// The movements of a posture.
const ON_SITE: u32 = 0;
const RUN: u32 = 2;
/// The state of a weapon that does nothing.
const IDLE: u32 = 3;

/// A man with a weapon who stands, walks or crouches in place, at his tick.
pub struct Ticked {
    player: raw::Player,
    place: Place,
    doing: Doing,
    time: GameTime,
    gun: Option<DictId>,
    /// His weapon's clip set.
    own: Option<raw::LocomotionClips>,
    at_rest: bool,
}

impl Ticked {
    /// At `battery.carrier_tick`, before his animations. Only a whole tick of the world picks anew: a
    /// frame drawn between two of them does not.
    pub fn at(ctx: &Context<'_>) -> Option<Ticked> {
        // SAFETY: base_player::tick's live player, the weapon he holds (the two classes of a gun)
        // with its clip set and posture; his tree, on his thread.
        unsafe {
            let player = raw::site::battery_carrier_tick::player(ctx)?;
            let time = GameTime(read(player.time()));
            if time.tick().start() != time || read(player.alive()) == 0 {
                return None;
            }
            let held = player.held_item()?;
            if ![raw::image::WEAPON_VTABLE, raw::image::WEAPON_CORE_VTABLE].contains(&read(held.vtable())) {
                return None;
            }
            let weapon = held.weapon();
            let animations = weapon.user_animations()?;
            let posture = animations.posture()?;
            let doing = match (read(posture.kind()), read(posture.motion())) {
                (CROUCHED, ON_SITE) => Doing::Crouches,
                (CROUCHED, _) => return None,
                (_, ON_SITE) => Doing::Stands,
                (_, RUN) => Doing::Walks,
                _ => return None,
            };
            let at_rest = read(weapon.state()?.id()) == IDLE && read(weapon.aimed()) == 0;
            let (place, own) = (Place::new(read(player.place()))?, animations.clips());
            Some(Ticked { player, place, doing, time, gun: gun(player), own, at_rest })
        }
    }

    pub fn place(&self) -> Place {
        self.place
    }

    /// By his keys alone: how fast he goes is the rule's to say.
    pub fn doing(&self) -> Doing {
        self.doing
    }

    pub fn time(&self) -> GameTime {
        self.time
    }

    pub fn gun(&self) -> Option<DictId> {
        self.gun
    }

    /// The torso piece that he is drawn wearing.
    pub fn torso(&self, thread: &Thread) -> Option<DictId> {
        Player { this: self.player, thread }.torso()
    }

    /// What he plays before this tick; `doing` is [`Self::doing`] at his pace, `motion` as in [`plays`].
    pub fn plays(&self, doing: Doing, lists: Lists<'_>, motion: Option<ClipSlot>) -> Plays {
        // SAFETY: the live player's tree, on his thread, and the loaded set of the weapon in his hands.
        unsafe {
            let own = self.own.filter(|_| self.at_rest).map(|clips| List::new(lists.calm.thread, clips));
            plays(self.player, doing, lists, motion, own)
        }
    }

    /// Whether his weapon does nothing and his sights are down.
    pub fn is_at_rest(&self) -> bool {
        self.at_rest
    }

    /// The game picks his clips again in this tick, as it does after a new input.
    pub fn pick_again(&self) {
        // SAFETY: the live player's simulation byte, as set_input sets it (0x2D899D).
        unsafe { self.player.need_to_select_animations().write(1) };
    }
}
