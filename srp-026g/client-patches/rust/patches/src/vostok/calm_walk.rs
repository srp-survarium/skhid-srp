//! The native side of patch 606: what a man's tree of clips plays now, the clips the game picked for
//! him, and what their request asks of the tree.
//!
//! A tree lists every clip that still weighs in it. One that is on its way out is known by its next
//! weight event. A clip that was itself still coming in when it was given up says so only when that
//! first fade is over, so for a moment two can look alike: the one that belongs to what he does now
//! is taken.

use mission_rule::Place;

use super::context::Context;
use super::hook::Thread;
use super::types::GameTime;
use super::world::read;
use crate::raw;

/// The calm list's clips.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clip {
    Stand,
    Walk,
    Start,
    Stop,
}

impl Clip {
    /// Its slot in a list's clips of standing and walking. The start and the stop have the slots of
    /// two ways that a calm man never goes (scripts/calm-walk/calm_clips.py).
    const fn slot(self) -> u32 {
        match self {
            Clip::Stand => STAND,
            Clip::Walk => FORWARD,
            Clip::Start => 12,
            Clip::Stop => 48,
        }
    }
}

/// The slots of a list for a man who stands and for one who goes straight ahead. The slot after each
/// is the same with the weapon firing.
const STAND: u32 = 0;
const FORWARD: u32 = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Doing {
    Stands,
    Walks,
}

impl Doing {
    /// The slot of what he does.
    const fn slot(self) -> u32 {
        match self {
            Doing::Stands => STAND,
            Doing::Walks => FORWARD,
        }
    }

    /// The calm clips, those that belong to what he does first.
    const fn clips(self) -> [Clip; 4] {
        match self {
            Doing::Stands => [Clip::Stop, Clip::Stand, Clip::Walk, Clip::Start],
            Doing::Walks => [Clip::Start, Clip::Walk, Clip::Stop, Clip::Stand],
        }
    }
}

/// A walking clip has two pieces, a step each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    First,
    Second,
}

/// A calm clip that plays, and the seconds of it that are left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Playing {
    pub clip: Clip,
    pub step: Step,
    pub step_left: f32,
    pub left: f32,
}

/// What a man's tree plays and goes on playing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Plays {
    Calm(Playing),
    /// His weapon's own clip for what he does, where a calm man would play a calm one.
    Plain,
    /// A walking clip of his weapon's.
    Gait,
    Other,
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
    fn clip(self, slot: u32) -> Option<u32> {
        // SAFETY: a loaded set's 54 clips of standing and walking, each held by the set.
        unsafe { self.clips.stand().at(slot as usize).clip() }.map(|clip| clip.address())
    }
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

/// What `player`'s tree plays. `own` is his weapon's list, where its plain clips are asked for.
///
/// # Safety
/// `player` is alive and his tree is changed by no one meanwhile.
unsafe fn plays(player: raw::Player, doing: Doing, calm: List<'_>, own: Option<List<'_>>) -> Plays {
    // SAFETY: the caller's; a tree's animations, `animation_count` of them, their nodes and the
    // nodes' pieces live with the tree.
    unsafe {
        let Some((tree, animations)) = player.animation_tree().and_then(|tree| Some((tree, tree.animations()?))) else {
            return Plays::Other;
        };
        let staying = || {
            (0..read(tree.animation_count()) as usize).filter_map(|at| {
                let animation = animations.at(at);
                let node = animation.node()?;
                let his = read(node.animated_object()) == player.address() && read(animation.weight_event()) & ENDS == 0;
                let clip = node.intervals()?.at(read(animation.interval()) as usize).clip()?.address();
                his.then_some((animation, node, clip))
            })
        };
        let found = |clip: Option<u32>| staying().find(|(.., plays)| Some(*plays) == clip);
        for clip in doing.clips() {
            if let Some((animation, node, _)) = found(calm.clip(clip.slot()))
                && let Some(Left { step, step_left, left }) = left(animation, node)
            {
                return Plays::Calm(Playing { clip, step, step_left, left });
            }
        }
        if own.is_some_and(|own| found(own.clip(doing.slot())).is_some()) {
            return Plays::Plain;
        }
        if staying().any(|(_, node, _)| read(node.time_group()) == GAIT) { Plays::Gait } else { Plays::Other }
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
            Some(Picked { player, pair, doing, place: Place::new(read(player.place()))?, thread })
        }
    }

    pub fn thread(&self) -> &'t Thread {
        self.thread
    }

    pub fn place(&self) -> Place {
        self.place
    }

    pub fn doing(&self) -> Doing {
        self.doing
    }

    /// What he plays until this pick.
    pub fn plays(&self, calm: List<'_>) -> Plays {
        // SAFETY: the picking player's own tree, on his thread, not yet given the new clips.
        unsafe { plays(self.player, self.doing, calm, None) }
    }

    /// `clip` of the list in place of the picked pair.
    pub fn take(self, calm: List<'_>, clip: Clip) {
        // SAFETY: the pair holds a reference of each of its clips, which goes back here; the game's
        // own pick makes the new pair there with references of its own. The set is loaded.
        unsafe {
            for given in [self.pair.first(), self.pair.second()].into_iter().flatten() {
                let holder = given.address();
                raw::engine_managed_release((&raw const holder).cast_mut().cast());
            }
            raw::engine_movement_clip_pair(Some(calm.clips), Some(self.pair), 0, clip.slot());
        }
    }
}

/// The request of a picked calm clip, before the tree reads it.
pub struct Request {
    parameters: raw::LexemeParameters,
    clip: Clip,
}

impl Request {
    /// At `calm_walk.stand_request`; none for a clip that is not the list's.
    pub fn standing(ctx: &Context<'_>, calm: List<'_>) -> Option<Request> {
        // SAFETY: the site's EDI, the filled request.
        unsafe { Request::of(raw::site::calm_walk_stand_request::parameters(ctx)?, calm) }
    }

    /// At `calm_walk.run_request`, the same.
    pub fn walking(ctx: &Context<'_>, calm: List<'_>) -> Option<Request> {
        // SAFETY: as `standing`.
        unsafe { Request::of(raw::site::calm_walk_run_request::parameters(ctx)?, calm) }
    }

    /// # Safety
    /// `parameters` are a live request's, its pieces made.
    unsafe fn of(parameters: raw::LexemeParameters, calm: List<'_>) -> Option<Request> {
        // SAFETY: the caller's; a clip has a piece at least.
        let plays = unsafe { parameters.intervals()?.at(0).clip()?.address() };
        let clip = Doing::Stands.clips().into_iter().find(|clip| calm.clip(clip.slot()) == Some(plays))?;
        Some(Request { parameters, clip })
    }

    pub fn clip(&self) -> Clip {
        self.clip
    }

    /// Its time runs with the walking clips': one that plays gives it its step.
    pub fn run_with_the_gait(self) {
        // SAFETY: the live request, which nothing has read yet.
        unsafe { self.parameters.time_group().write(GAIT) };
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

/// An upright man with a weapon who stands or walks, at his tick.
pub struct Ticked {
    player: raw::Player,
    place: Place,
    doing: Doing,
    plays: Plays,
}

impl Ticked {
    /// At `battery.carrier_tick`, before his animations. Only a whole tick of the world picks anew: a
    /// frame drawn between two of them does not.
    pub fn at(ctx: &Context<'_>, calm: List<'_>) -> Option<Ticked> {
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
                (CROUCHED, _) => return None,
                (_, ON_SITE) => Doing::Stands,
                (_, RUN) => Doing::Walks,
                _ => return None,
            };
            let at_rest = read(weapon.state()?.id()) == IDLE && read(weapon.aimed()) == 0;
            let own = animations.clips().filter(|_| at_rest).map(|clips| List::new(calm.thread, clips));
            let plays = plays(player, doing, calm, own);
            Some(Ticked { player, place: Place::new(read(player.place()))?, doing, plays })
        }
    }

    pub fn place(&self) -> Place {
        self.place
    }

    pub fn doing(&self) -> Doing {
        self.doing
    }

    pub fn plays(&self) -> Plays {
        self.plays
    }

    /// The game picks his clips again in this tick, as it does after a new input.
    pub fn pick_again(&self) {
        // SAFETY: the live player's simulation byte, as set_input sets it (0x2D899D).
        unsafe { self.player.need_to_select_animations().write(1) };
    }
}
