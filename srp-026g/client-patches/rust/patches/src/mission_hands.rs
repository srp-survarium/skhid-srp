//! Patch 626: a mission's man whose gun is not to be seen, and the small thing that his motion has on him: in his
//! right hand, or round his left forearm (docs/notes/client_patch.md).
//!
//! The mission's rule says whose gun is put away, and each motion's row whether the gun is out of the picture while its
//! clip plays and what he holds. The gun's models leave the scene by the way the carried artifact has it (patch 36's), and
//! under such a motion both hands are let go of it (patch 608). The thing is a model at its bone, put there from the bones of each frame
//! that is drawn. All of it is read from the rule and his own tree of clips, so it is the same in every game, after a
//! rollback and for one who comes back.
#![forbid(unsafe_code)]

use core::f32::consts::FRAC_1_SQRT_2;
use core::ffi::CStr;

use ::mission_rule::{Grip, HandThing, PLACES, Place, Playing, RowGun};
use ragdoll::math::{Pose, Quat, Vec3};

use crate::calm_walk::act_in_time;
use crate::mission_drawn;
use crate::observer_turn::Posed;
use crate::ragdoll::{matrix_of, pose_of};
use crate::vostok::artefact_hunt::ArtefactScene;
use crate::vostok::calm_walk::Motions;
use crate::vostok::log::{self, Piece::Text};
use crate::vostok::resources::{self, Arrived, KeptModel, QueryResults, QueryTag, Serial};
use crate::vostok::types::GameTime;
use crate::vostok::world::{GameWorld, Player};
use crate::vostok::{Context, Flow, GameCell, Lock, NoExit, Thread, mission_hands_on_loaded_entry};
use crate::{calm_clips, mission_rule};

/// A clip takes a man over so long: until then his gun is on its way to where the clip has it, and is still seen.
const BLEND_MS: u32 = 300;

const MEN: usize = PLACES as usize;
const THINGS: usize = HandThing::ALL.len();
/// A model instance stands at one place at a time: each man has his own of each thing.
const INSTANCES: usize = THINGS * MEN;

/// Where the palm of a right hand is in the space of its bone: the fingers go along -x, the palm faces +y.
const PALM: Vec3 = Vec3::new(-0.08, 0.025, 0.0);
/// A thing that is pinched between thumb and fingers lies this much higher, clear of the ball of the thumb.
const PINCHED: Vec3 = Vec3::new(-0.08, 0.043, 0.0);

/// How a thing's model lies in the hand's bone.
#[derive(Clone, Copy)]
enum Lies {
    /// The point `grip` of the model, in the model's own space, is at `at` in the bone's, and the model is not turned.
    By { grip: Vec3, at: Vec3 },
    /// Turned as the clip that handles it was made with it: the model's own space lies so in the bone.
    Posed(Pose),
}

/// The goggles' own model, which every clip with a pair has in the hand in its own way.
const GOGGLES: &CStr = c"props/mission/goggles";

const fn posed(turn: [f32; 4], at: [f32; 3]) -> Lies {
    let [x, y, z, w] = turn;
    let [ax, ay, az] = at;
    Lies::Posed(Pose { rotation: Quat { x, y, z, w }, position: Vec3::new(ax, ay, az) })
}

/// The bandage's two models are made in the space of the bone that they go with (`Gauze`: with the hand as the clip
/// that winds it has it), so they lie in it as they are.
const AS_MADE: Lies = posed([0.0, 0.0, 0.0, 1.0], [0.0; 3]);

/// The bone that a thing goes with.
const fn bone(thing: HandThing) -> &'static str {
    match thing {
        HandThing::ArmTurns => "LeftForeArm",
        HandThing::Cigarette
        | HandThing::Bottle
        | HandThing::Sheet
        | HandThing::Map
        | HandThing::Rope
        | HandThing::Goggles
        | HandThing::GogglesTaken
        | HandThing::GogglesDrawn
        | HandThing::Gauze => "RightHand",
    }
}

/// A thing's model and how it lies in its bone.
const fn model(thing: HandThing) -> (&'static CStr, Lies) {
    const fn by(grip: Vec3, at: Vec3) -> Lies {
        Lies::By { grip, at }
    }
    match thing {
        // between the first and the second finger, its filter out on the palm's side, as a smoker brings it to his lips
        HandThing::Cigarette => (c"props/mission/cigarette", posed([-FRAC_1_SQRT_2, 0.0, 0.0, FRAC_1_SQRT_2], [-0.105, 0.012, 0.0214])),
        // The game's own bottle, its body in the fist: the model stands along its own y, which in the hand is the way the
        // palm faces, so it is turned to lie across the palm with its neck out on the thumb's side.
        HandThing::Bottle => (c"props/kitchen/bottle_vodka", posed([FRAC_1_SQRT_2, 0.0, 0.0, FRAC_1_SQRT_2], [-0.075, 0.06, -0.13])),
        HandThing::Sheet => (c"props/mission/sheet", by(Vec3::new(0.1, 0.02, 0.0), PALM)),
        // folded, pinched near one short end, its width under the middle of the hand, so it is drawn from a pocket unseen
        HandThing::Map => (c"props/mission/map_folded", by(Vec3::new(0.09, 0.0, 0.0), PINCHED)),
        HandThing::Rope => (c"props/mission/rope_tied", by(Vec3::new(0.0, 0.033, 0.0), PALM)),
        // lifted out of a bag and held out to another, and then as the one who takes it has it: the places that the
        // clips were made with
        HandThing::Goggles | HandThing::GogglesDrawn => (GOGGLES, posed([-0.26892, 0.17735, -0.94615, 0.03222], [-0.10126, 0.13554, -0.03504])),
        HandThing::GogglesTaken => (GOGGLES, posed([-0.90694, 0.18035, 0.10694, 0.36537], [-0.10682, 0.05363, 0.02303])),
        HandThing::Gauze => (c"props/mission/gauze_roll", AS_MADE),
        HandThing::ArmTurns => (c"props/mission/arm_turns", AS_MADE),
    }
}

/// Which instance is the man's at `place` of this thing.
fn instance(thing: HandThing, place: usize) -> usize {
    let thing = HandThing::ALL.iter().position(|&one| one == thing).unwrap_or_default();
    thing * MEN + place
}

/// An instance: asked for when it is first to be seen, kept for the process.
#[derive(Clone, Copy)]
enum Instance {
    Unasked,
    Asked,
    Ready(KeptModel),
    /// Not in the game's data: his hand is empty.
    Missing,
}

static LOADED: Lock<[Instance; INSTANCES]> = Lock::new([const { Instance::Unasked }; INSTANCES]);

/// A thing as the bones of the last frame that drew its man have it.
#[derive(Clone, Copy)]
struct Held {
    thing: HandThing,
    matrix: [f32; 16],
    /// The frames since those bones were made: a man who is not drawn any more holds nothing.
    frames: u8,
}

/// Bones are not made exactly once between two frames: so many may pass without them.
const UNDRAWN_FRAMES: u8 = 3;

/// By place. Written as each man's bones are drawn, read once a frame.
static HELD: Lock<[Option<Held>; MEN]> = Lock::new([None; MEN]);

/// The instance of each man that is in the scene.
type InScene = [Option<usize>; MEN];

static SHOWN: GameCell<InScene> = GameCell::new([None; MEN]);

/// Whether what the man at `place` is to be at has both his hands off his gun at `now`: it is out of the picture, or
/// stays on his back.
pub(crate) fn act_takes_hands(thread: &Thread, place: Place, now: GameTime) -> bool {
    act_in_time(thread, place, now).is_some_and(|act| act.gun != RowGun::Held)
}

/// Whether both his hands are to be off his gun at `now`, where his clips put them: by what he is to be at, or for a
/// man with no gun, whatever he plays.
pub(crate) fn hands_are_off_gun(thread: &Thread, place: Place, now: GameTime) -> bool {
    mission_rule::unarmed(thread, place) || act_takes_hands(thread, place, now)
}

/// Whether the man at `place` currently holds a pair of goggles in his hand (so worn goggles stay hidden).
pub(crate) fn holds_goggles(thread: &Thread, place: Place, now: GameTime) -> bool {
    mission_rule::job(thread, place, now)
        .or_else(|| mission_rule::motion(thread, place, now, 0))
        .and_then(|act| act.thing)
        .is_some_and(|(thing, _)| matches!(thing, HandThing::Goggles | HandThing::GogglesTaken | HandThing::GogglesDrawn))
}

/// Whether a clip's `BLEND_MS` wait is satisfied: stowed men and cutscene cameras show props immediately.
fn blend_ready(stowed: bool, under_scene: bool, elapsed_ms: Option<u32>) -> bool {
    stowed || under_scene || elapsed_ms.is_none_or(|ms| ms >= BLEND_MS)
}

/// Clears cached bone-frame props on a cutscene camera cut so nothing lingers from the previous shot.
pub(crate) fn on_cut(thread: &Thread) {
    HELD.with(thread, |all| *all = [None; MEN]);
}

/// What `player` is seen to be at: a clip of a motion that he is to play, which his tree has and which has had time to
/// take him over.
fn seen_at(thread: &Thread, player: &Player<'_>) -> Option<Playing> {
    let (place, now) = (Place::new(player.place())?, GameTime(player.carry_time().0));
    let act = act_in_time(thread, place, now)?;
    let elapsed = mission_rule::began(thread, place).map(|began| now.0.wrapping_sub(began));
    let has_taken_him = blend_ready(
        mission_rule::stowed(thread, place),
        crate::mission_scene::takes_camera(thread),
        elapsed,
    );
    let plays = |motions: Motions<'_>| motions.is_played_by(player);
    (has_taken_him && calm_clips::every_kind(thread).is_some_and(|kinds| kinds.iter().any(|lists| plays(lists.motions)))).then_some(act)
}

/// Whether `player`'s gun is not to be seen.
pub(crate) fn hides_gun(thread: &Thread, player: &Player<'_>) -> bool {
    if !mission_rule::running(thread) {
        return false;
    }
    let Some(place) = Place::new(player.place()) else { return false };
    if mission_rule::stowed(thread, place) {
        return true;
    }
    let now = GameTime(player.carry_time().0);
    if crate::mission_scene::takes_camera(thread)
        && act_in_time(thread, place, now).is_some_and(|act| act.gun == RowGun::Away)
    {
        return true;
    }
    seen_at(thread, player).is_some_and(|act| act.gun == RowGun::Away)
}

/// Where a thing's model is in the bone of the hand that holds it. Under the palm a thing that lies on it is turned
/// over about the hand's width, so that its face is still up, and lies over the same place: the hand then has it by the
/// other end. A posed thing is held one way only.
fn in_hand(lies: Lies, how: Grip) -> Pose {
    match (lies, how) {
        (Lies::Posed(pose), _) => pose,
        (Lies::By { grip, at }, Grip::OnPalm) => Pose::new(Quat::IDENTITY, at - grip),
        (Lies::By { grip, at }, Grip::UnderPalm) => {
            let turned = Quat::from_axis_angle(Vec3::new(0.0, 0.0, 1.0), core::f32::consts::PI);
            Pose::new(turned, at - Vec3::new(grip.x, -grip.y, grip.z))
        }
    }
}

/// A man's bones, made for this frame's draw: where the thing in his hand is now. It goes at the bone as that is
/// drawn.
pub(crate) fn on_bones(bones: &Posed<'_, '_>) {
    let player = bones.player();
    let thread = player.thread();
    if !mission_rule::running(thread) {
        return;
    }
    let Some(place) = Place::new(player.place()) else { return };
    let held = seen_at(thread, &player).filter(|_| player.alive()).and_then(|_| {
        // A thing passes at its own moment of the clip: without the time ahead by which a clip gives way to the next.
        let now = GameTime(player.carry_time().0);
        let (thing, grip) = mission_rule::job(thread, place, now).or_else(|| mission_rule::motion(thread, place, now, 0))?.thing?;
        let at = bones.bone(bone(thing))?;
        let world = pose_of(&player.transform())?;
        let in_hand = in_hand(model(thing).1, grip);
        Some(Held { thing, matrix: matrix_of(world.then(at).then(in_hand)), frames: 0 })
    });
    HELD.with(thread, |all| all[usize::from(place.get())] = held);
}

/// Every frame after the simulation's move: the scene is made to show what the men hold.
pub fn on_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let ctx = &*ctx;
    let thread = ctx.thread();
    let Some(world) = GameWorld::at_after_move(ctx) else { return Flow::Continue };
    let held = HELD.with(thread, |all| {
        for held in all.iter_mut() {
            *held = held.filter(|held| held.frames < UNDRAWN_FRAMES).map(|held| Held { frames: held.frames + 1, ..held });
        }
        *all
    });
    // Preload props assigned by the rule even while a player is frustum-culled (so nothing pops in empty on cut).
    if mission_rule::running(thread) {
        for place in 0..MEN {
            let Some(p) = srp_validate::Place::new(place as u8)
                .and_then(|p| world.player(p))
                .filter(|p| p.inserted() && p.alive())
            else {
                continue;
            };
            let Some(rule_place) = Place::new(place as u8) else { continue };
            let now = GameTime(p.carry_time().0);
            if let Some((thing, _)) = mission_rule::job(thread, rule_place, now)
                .or_else(|| mission_rule::motion(thread, rule_place, now, 0))
                .and_then(|act| act.thing)
            {
                ask(thread, instance(thing, place), model(thing).0);
            }
        }
    }
    let before = SHOWN.get(thread);
    if held.iter().all(Option::is_none) && before.iter().all(Option::is_none) {
        return Flow::Continue;
    }
    for (place, held) in held.iter().enumerate() {
        if let Some(held) = held {
            ask(thread, instance(held.thing, place), model(held.thing).0);
        }
    }
    let Some(scene) = ArtefactScene::of(&world, thread) else { return Flow::Continue };
    let loaded = LOADED.with(thread, |loaded| *loaded);
    let shown = core::array::from_fn(|place| {
        // Nothing is left in the air of a man who is not drawn (patch 647).
        let held = held[place].filter(|_| !crate::mission_near::hides(thread, place as u8));
        show(&scene, &loaded, before[place], held.map(|held| (instance(held.thing, place), held.matrix)))
    });
    SHOWN.set(thread, shown);
    Flow::Continue
}

/// One man's hand brought to what is wanted of it: the instance that is in the scene after.
fn show(scene: &ArtefactScene<'_>, loaded: &[Instance; INSTANCES], before: Option<usize>, wanted: Option<(usize, [f32; 16])>)
        -> Option<usize> {
    if before != wanted.map(|(instance, _)| instance)
        && let Some(Instance::Ready(model)) = before.map(|before| &loaded[before])
    {
        scene.hide(*model);
    }
    let (instance, matrix) = wanted?;
    let Instance::Ready(model) = &loaded[instance] else { return None };
    scene.show_placed(*model, &matrix);
    Some(instance)
}

/// The match's scene is left: nothing of ours stays in it.
pub fn on_deactivate(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let shown = SHOWN.get(thread);
    if let Some(world) = GameWorld::at_deactivate(ctx)
        && let Some(scene) = ArtefactScene::of(&world, thread)
    {
        let loaded = LOADED.with(thread, |loaded| *loaded);
        for instance in shown.into_iter().flatten() {
            if let Instance::Ready(model) = &loaded[instance] {
                scene.hide(*model);
            }
        }
    }
    SHOWN.set(thread, [None; MEN]);
    HELD.with(thread, |all| *all = [None; MEN]);
    Flow::Continue
}

fn serial(instance: usize) -> Serial {
    (0..instance).fold(Serial::FIRST, |serial, _| serial.next())
}

/// Its line for each man whose hand thing is in the scene.
pub fn log_drawn(thread: &Thread) {
    let held = HELD.with(thread, |all| *all);
    for (place, (shown, held)) in SHOWN.get(thread).into_iter().zip(held).enumerate() {
        let (Some(_), Some(held)) = (shown, held) else { continue };
        let [.., x, y, z, _] = held.matrix;
        mission_drawn::line(model(held.thing).0, ", in the hand of the man at place ", place as u32, [x, y, z]);
    }
}

/// Each instance is asked for once.
fn ask(thread: &Thread, instance: usize, path: &CStr) {
    let unasked = LOADED.with(thread, |loaded| {
        let unasked = matches!(loaded[instance], Instance::Unasked);
        if unasked {
            loaded[instance] = Instance::Asked;
        }
        unasked
    });
    if unasked {
        resources::query_model(thread, path, serial(instance), mission_hands_on_loaded_entry());
    }
}

/// A model's query came back.
pub fn on_loaded(results: QueryResults<'_>, tag: QueryTag) {
    let Arrived::Model(arrived, model) = results.arrived(tag) else { return };
    let Some(instance) = (0..INSTANCES).find(|&instance| serial(instance) == arrived) else { return };
    if model.is_none() {
        log::line(&[Text("mission hands: a model did not load, so its thing is not seen")]);
    }
    LOADED.with(results.thread(), |loaded| loaded[instance] = model.map_or(Instance::Missing, Instance::Ready));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A serial names one instance, so no model arrives as another's.
    #[test]
    fn every_thing_of_every_man_has_its_own_instance() {
        let mut seen = [false; INSTANCES];
        for thing in HandThing::ALL {
            for place in 0..MEN {
                let at = instance(thing, place);
                assert!(!seen[at]);
                seen[at] = true;
            }
        }
        assert!(seen.iter().all(|&seen| seen));
    }

    /// A bottle that stands the way the palm faces goes through the hand.
    #[test]
    fn a_bottle_lies_across_the_palm_with_its_neck_out_on_the_thumbs_side() {
        let (_, lies) = model(HandThing::Bottle);
        let pose = in_hand(lies, Grip::OnPalm);
        // the model's own bottom and mouth
        let [bottom, mouth] = [0.005, 0.305].map(|height| pose.apply(Vec3::new(0.0, height, 0.0)));
        let along = mouth - bottom;
        assert!(along.z > 0.29 && along.y.abs() < 0.01, "{along:?}");
        assert!(bottom.y > PALM.y && mouth.y > PALM.y, "over the palm, not in the hand");
    }

    #[test]
    fn a_cigarette_stands_between_two_fingers_with_its_filter_on_the_palms_side() {
        let (_, lies) = model(HandThing::Cigarette);
        let pose = in_hand(lies, Grip::OnPalm);
        // the model's own burnt end and filter
        let [ember, filter] = [-0.0373, 0.0373].map(|along| pose.apply(Vec3::new(0.0, 0.0049, along)));
        let along = filter - ember;
        assert!(along.y > 0.07 && along.x.abs() < 0.01 && along.z.abs() < 0.01, "{along:?}");
    }

    #[test]
    fn blend_delay_is_bypassed_when_stowed_or_under_scene_camera() {
        assert!(blend_ready(true, false, Some(0)));
        assert!(blend_ready(false, true, Some(0)));
        assert!(blend_ready(false, false, None));
        assert!(!blend_ready(false, false, Some(0)));
        assert!(!blend_ready(false, false, Some(BLEND_MS - 1)));
        assert!(blend_ready(false, false, Some(BLEND_MS)));
    }
}
