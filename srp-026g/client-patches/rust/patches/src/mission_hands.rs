//! Patch 626: a mission's man whose gun is not to be seen, and the small thing in his right hand (docs/notes/client_patch.md).
//!
//! The mission's rule says whose gun is put away, and each motion's row whether the gun is out of the picture while its
//! clip plays and what he holds. The gun's models leave the scene by the way the carried artifact has it (patch 36's), and
//! under such a motion both hands are let go of it (patch 608). The thing is a model at his right hand, put there from the bones of each frame
//! that is drawn. All of it is read from the rule and his own tree of clips, so it is the same in every game, after a
//! rollback and for one who comes back.
#![forbid(unsafe_code)]

use core::ffi::CStr;

use ::mission_rule::{Grip, HandThing, PLACES, Place, Playing, RowGun};
use ragdoll::math::{Pose, Quat, Vec3};

use crate::calm_walk::act_in_time;
use crate::ragdoll::{matrix_of, pose_of};
use crate::vostok::artefact_hunt::ArtefactScene;
use crate::vostok::calm_walk::Motions;
use crate::vostok::draw::DrawnBones;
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
/// The folded map lies on the fingers, near enough to the palm for the thumb to lie over it, and to the little finger's
/// side of the hand, so that the thumb's pad is well in from its edge and the fingers of two men who hold it at its two
/// ends pass beside each other.
const UNDER_THUMB: Vec3 = Vec3::new(-0.0825, 0.034, -0.0225);

/// A thing's model, the point of the model that is in the hand, in the model's own space, and where in the hand's
/// bone that point is.
const fn model(thing: HandThing) -> (&'static CStr, Vec3, Vec3) {
    match thing {
        HandThing::Cigarette => (c"props/mission/cigarette", Vec3::new(0.0, 0.005, 0.0), PALM),
        // the game's own bottle, held by its neck
        HandThing::Bottle => (c"props/kitchen/bottle_vodka", Vec3::new(0.0, 0.24, 0.0), PALM),
        HandThing::Sheet => (c"props/mission/sheet", Vec3::new(0.1, 0.02, 0.0), PALM),
        // folded, held near one short end
        HandThing::Map => (c"props/mission/map_folded", Vec3::new(0.09, 0.0, 0.0), UNDER_THUMB),
        HandThing::Rope => (c"props/mission/rope_tied", Vec3::new(0.0, 0.033, 0.0), PALM),
    }
}

/// Which instance is the man's at `place` of this thing.
fn instance(thing: HandThing, place: usize) -> usize {
    let thing = HandThing::ALL.iter().position(|&one| one == thing).unwrap_or_default();
    thing * MEN + place
}

/// An instance: asked for when it is first to be seen, kept for the process.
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
/// stays on his back. A gun that is put away for good leaves his hands where his clips put them.
pub(crate) fn hands_are_off_gun(thread: &Thread, place: Place, now: GameTime) -> bool {
    act_in_time(thread, place, now).is_some_and(|act| act.gun != RowGun::Held)
}

/// What `player` is seen to be at: a clip of a motion that he is to play, which his tree has and which has had time to
/// take him over.
fn seen_at(thread: &Thread, player: &Player<'_>) -> Option<Playing> {
    let (place, now) = (Place::new(player.place())?, GameTime(player.carry_time().0));
    let act = act_in_time(thread, place, now)?;
    let has_taken_him = mission_rule::began(thread, place).is_none_or(|began| now.0.wrapping_sub(began) >= BLEND_MS);
    let plays = |motions: Motions<'_>| motions.is_played_by(player);
    (has_taken_him && calm_clips::every_kind(thread).is_some_and(|kinds| kinds.iter().any(|lists| plays(lists.motions)))).then_some(act)
}

/// Whether `player`'s gun is not to be seen.
pub(crate) fn hides_gun(thread: &Thread, player: &Player<'_>) -> bool {
    mission_rule::running(thread)
        && (Place::new(player.place()).is_some_and(|place| mission_rule::stowed(thread, place))
            || seen_at(thread, player).is_some_and(|act| act.gun == RowGun::Away))
}

/// Where a thing's model is in the bone of the hand that holds it, with the point `grip` of the model at `at`.
/// Under the palm it is turned over about the hand's width, so that its face is still up, and lies over the same
/// place: the hand then has it by the other end.
/// End for end it is turned about the hand's up axis through the model's own middle, which stays where it was: two
/// men who face each other with their palms up have it in one place, the same way round.
fn in_hand(grip: Vec3, at: Vec3, how: Grip) -> Pose {
    match how {
        Grip::OnPalm => Pose::new(Quat::IDENTITY, at - grip),
        Grip::OnPalmTurned => Pose::new(Quat::from_axis_angle(Vec3::Y, core::f32::consts::PI), at - grip),
        Grip::UnderPalm => {
            let turned = Quat::from_axis_angle(Vec3::new(0.0, 0.0, 1.0), core::f32::consts::PI);
            Pose::new(turned, at - Vec3::new(grip.x, -grip.y, grip.z))
        }
    }
}

/// A man's bones, made for this frame's draw: where the thing in his hand is now.
pub(crate) fn on_bones(bones: &DrawnBones<'_>) {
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
        let hand = bones.skeleton().bone_index("RightHand")?.checked_sub(1)?;
        let hand = crate::observer_turn::attached_hand(bones, pose_of(&bones.get(hand)?)?);
        let world = pose_of(&player.transform())?;
        let (_, point, at) = model(thing);
        let in_hand = in_hand(point, at, grip);
        Some(Held { thing, matrix: matrix_of(world.then(hand).then(in_hand)), frames: 0 })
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
    let shown = LOADED.with(thread, |loaded| {
        core::array::from_fn(|place| show(&scene, loaded, before[place], held[place].map(|held| (instance(held.thing, place), held.matrix))))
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
        LOADED.with(thread, |loaded| {
            for instance in shown.into_iter().flatten() {
                if let Instance::Ready(model) = &loaded[instance] {
                    scene.hide(*model);
                }
            }
        });
    }
    SHOWN.set(thread, [None; MEN]);
    HELD.with(thread, |all| *all = [None; MEN]);
    Flow::Continue
}

fn serial(instance: usize) -> Serial {
    (0..instance).fold(Serial::FIRST, |serial, _| serial.next())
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

    /// The two men face each other, palms up, each with the map's middle at the same place of his hand.
    #[test]
    fn a_map_passes_to_the_man_opposite_without_turning_or_moving() {
        let (_, grip, at) = model(HandThing::Map);
        let middle = at - grip;
        // The other hand: turned half round about the upright, so that the two middles meet.
        let half_round = Quat::from_axis_angle(Vec3::Y, core::f32::consts::PI);
        let other = Pose::new(half_round, middle - half_round.rotate(middle));
        let gives = in_hand(grip, at, Grip::OnPalm);
        let takes = other.then(in_hand(grip, at, Grip::OnPalmTurned));
        for point in [Vec3::ZERO, grip, Vec3::new(-0.1, 0.005, 0.06)] {
            assert!((gives.apply(point) - takes.apply(point)).length() < 1e-5, "{point:?}");
        }
    }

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
}
