//! Patch 644: a mission's man who has night vision goggles is seen with them on his head, over his eyes or pushed up
//! (docs/notes/night_vision.md).
//!
//! Who has them and how is the mission's rule's; where they sit on his head, by his face and what he wears there, is
//! the crate goggles-worn's. Two models are put at his head from the bones of each frame that draws him, the goggles
//! and the strap or mount that holds them, so they go where the head goes, a fallen man's too; a mount goes with its
//! helmet when that is shot off. Which of them a man has is read from the rule, so it is the same in every game,
//! after a rollback, for one who comes back and in a recording. Whether they are drawn goes with his head: the game
//! leaves the head, the helmet, the mask and the back slot of the man out of whose eyes the picture is drawn out of it
//! (`player::set_head_visibility`), and so these are left out with them.
//!
//! The same patch hangs the goggles' closed bag on the back of a man whom the rule says to wear it: it goes with his
//! chest as the goggles go with his head.
#![forbid(unsafe_code)]

use core::ffi::CStr;

use ::goggles_worn::{Headwear, TUBES, Worn};
use ::mission_rule::{OnHead, PLACES, Place};
use ragdoll::math::{Pose, Quat, Vec3};

use crate::ragdoll::{matrix_of, pose_of};
use crate::vostok::artefact_hunt::ArtefactScene;
use crate::vostok::draw::DrawnBones;
use crate::vostok::log::{self, Piece::Dec, Piece::Text};
use crate::vostok::resources::{self, Arrived, KeptModel, QueryResults, QueryTag, Serial};
use crate::vostok::world::Player;
use crate::vostok::{Context, Flow, Lock, NoExit, Thread, mission_goggles_on_loaded_entry};
use crate::{faces, mission_drawn, mission_rule};

const MEN: usize = PLACES as usize;
/// What a man may be seen with: the goggles and what holds them on his head, and the bag on his back.
const PARTS: usize = 3;
/// The bag's number among the models ([`Key`]): no seat of the goggles has it.
const BAG_MODEL: u16 = u16::MAX;
/// A model instance stands at one place at a time, so each man has his own of each model he has worn: the goggles,
/// what holds them down and up, and the bag.
const INSTANCES: usize = 7 * MEN;
/// The inventory's slots of what is worn on a head.
const HELMET_SLOT: usize = 0;
const MASK_SLOT: usize = 1;
/// Bones are not made exactly once between two frames: so many may pass without them.
const UNDRAWN_FRAMES: u8 = 3;

/// Whose instance of which model: the goggles are model 0, a strap or mount one more than its seat's number, the bag
/// [`BAG_MODEL`].
#[derive(Clone, Copy, PartialEq, Eq)]
struct Key {
    model: u16,
    place: u8,
}

/// An instance: asked for when it is first to be seen, kept for the process.
#[derive(Clone, Copy)]
enum Instance {
    Free,
    Asked(Key),
    Ready(Key, KeptModel),
    /// Not in the game's data: nothing is seen.
    Missing(Key),
}

static LOADED: Lock<[Instance; INSTANCES]> = Lock::new([const { Instance::Free }; INSTANCES]);

/// The instances of a man's that are in the scene, and the frames since bones of his put them there.
#[derive(Clone, Copy)]
struct Shown {
    parts: [Option<u16>; PARTS],
    /// Where each was last put in the world.
    at: [[f32; 3]; PARTS],
    frames: u8,
}

const NOTHING: Shown = Shown { parts: [None; PARTS], at: [[0.0; 3]; PARTS], frames: 0 };

static SHOWN: Lock<[Shown; MEN]> = Lock::new([NOTHING; MEN]);

/// Where a model is to be.
struct Part {
    model: u16,
    path: &'static CStr,
    matrix: [f32; 16],
}

/// A man's bones, made for this frame's draw, and where what he wore on his head lies if it was shot off.
pub(crate) fn on_bones(bones: &DrawnBones<'_>, shot_off: impl FnOnce() -> Option<[f32; 16]>) {
    let player = bones.player();
    draw(&player, |head| bones.get(head), shot_off);
}

/// The same for a fallen man whose bones the game did not make: ours, in the game's order.
pub(crate) fn on_posed(player: &Player<'_>, bones: &[[f32; 16]], shot_off: Option<[f32; 16]>) {
    draw(player, |head| bones.get(head as usize).copied(), || shot_off);
}

fn draw(player: &Player<'_>, bone: impl Fn(u32) -> Option<[f32; 16]>, shot_off: impl FnOnce() -> Option<[f32; 16]>) {
    let thread = player.thread();
    if !mission_rule::running(thread) {
        return;
    }
    let Some(place) = Place::new(player.place()) else { return };
    let parts = if player.head_shown() {
        let [tubes, harness] = goggles(player, place, &bone, shot_off).map_or([None, None], |parts| parts.map(Some));
        [tubes, harness, bag(player, place, &bone)]
    } else {
        NOTHING.parts.map(|_| None)
    };
    let at = usize::from(place.get());
    let before = SHOWN.with(thread, |shown| shown[at]);
    if parts.iter().all(Option::is_none) && before.parts == NOTHING.parts {
        return;
    }
    let both_goggles = parts[0].is_some() && parts[1].is_some();
    let mut wanted = parts.map(|part| {
        let part = part?;
        instance(thread, Key { model: part.model, place: place.get() }, part.path).map(|found| (found, part.matrix))
    });
    // Gate tubes (0) and harness/strap (1) together so async lazy-loading never renders one without the other.
    if both_goggles && (wanted[0].is_none() || wanted[1].is_none()) {
        wanted[0] = None;
        wanted[1] = None;
    }
    let now = show(player, before.parts, wanted);
    let placed = wanted.map(|wanted| wanted.map_or([0.0; 3], |(_, [.., x, y, z, _])| [x, y, z]));
    SHOWN.with(thread, |shown| shown[at] = Shown { parts: now, at: placed, frames: 0 });
}

/// Its line for each model that a man has on him in the scene. A strap or mount is told by its number, the one in its
/// model's name.
pub fn log_drawn(thread: &Thread) {
    let shown = SHOWN.with(thread, |shown| *shown);
    for (place, shown) in shown.into_iter().enumerate() {
        for (instance, at) in shown.parts.into_iter().zip(shown.at) {
            let loaded = instance.and_then(|instance| LOADED.with(thread, |all| all.get(usize::from(instance)).copied()));
            let Some(Instance::Ready(key, _)) = loaded else { continue };
            let (model, owner) = match key.model {
                0 => (TUBES, ", worn by the man at place "),
                BAG_MODEL => (::goggles_worn::bag::PATH, ", on the back of the man at place "),
                number => {
                    log::line(&[Text("mission draws: the next is strap or mount "), Dec(u32::from(number))]);
                    (c"props/mission/nvg_worn", ", worn by the man at place ")
                }
            };
            mission_drawn::line(model, owner, place as u32, at);
        }
    }
}

/// Where the man's bone of this name is in the world now.
fn pose_of_bone(player: &Player<'_>, name: &str, bone: &impl Fn(u32) -> Option<[f32; 16]>) -> Option<Pose> {
    let at = player.skeleton()?.bone_index(name)?.checked_sub(1)?;
    Some(pose_of(&player.transform())?.then(pose_of(&bone(at)?)?))
}

/// The bag on the man's back; none when he wears none.
fn bag(player: &Player<'_>, place: Place, bone: &impl Fn(u32) -> Option<[f32; 16]>) -> Option<Part> {
    mission_rule::with_rule(player.thread(), |rule, _| rule.wears_bag(place))?.then_some(())?;
    let chest = pose_of_bone(player, ::goggles_worn::bag::BONE, bone)?;
    Some(Part { model: BAG_MODEL, path: ::goggles_worn::bag::PATH, matrix: matrix_of(chest) })
}

/// The two models of the man's goggles as his bones have his head; none when nothing is to be seen of them.
fn goggles(
    player: &Player<'_>,
    place: Place,
    bone: &impl Fn(u32) -> Option<[f32; 16]>,
    shot_off: impl FnOnce() -> Option<[f32; 16]>,
) -> Option<[Part; 2]> {
    let thread = player.thread();
    let now = player.carry_time().0;
    if crate::mission_hands::holds_goggles(thread, place, crate::vostok::types::GameTime(now)) {
        return None;
    }
    let on_head = mission_rule::with_rule(thread, |rule, tables| rule.goggles_on_head(tables, place, now)).flatten()?;
    let shot_off = shot_off();
    let item = |slot| player.item_in_slot(slot).map(|id| id.get());
    let wears = Headwear { helmet: item(HELMET_SLOT), mask: item(MASK_SLOT) };
    let face = faces::face_at(thread, usize::from(place.get()));
    let Worn { seat, on_fallen_headwear } =
        ::goggles_worn::worn(face, wears, on_head == OnHead::Down, shot_off.is_some())?;
    let head = if on_fallen_headwear {
        pose_of(&player.transform())?.then(pose_of(&shot_off?)?)
    } else {
        pose_of_bone(player, "Head", bone)?
    };
    let [x, y, z, w] = seat.turn;
    let [ax, ay, az] = seat.at;
    let tubes = head.then(Pose::new(Quat { x, y, z, w }, Vec3::new(ax, ay, az)));
    Some([
        Part { model: 0, path: TUBES, matrix: matrix_of(tubes) },
        Part { model: seat.harness() + 1, path: seat.harness_path(), matrix: matrix_of(head) },
    ])
}

/// The man's instance of a model, once it has arrived; it is asked for when it is first wanted.
fn instance(thread: &Thread, key: Key, path: &CStr) -> Option<u16> {
    enum Found {
        Ready(usize),
        Ask(usize),
        Not,
    }
    let found = LOADED.with(thread, |loaded| {
        let has = |instance: &Instance| matches!(instance,
            Instance::Asked(of) | Instance::Ready(of, _) | Instance::Missing(of) if *of == key);
        if let Some(at) = loaded.iter().position(has) {
            return if matches!(loaded[at], Instance::Ready(..)) { Found::Ready(at) } else { Found::Not };
        }
        // with no room he is seen without them
        let Some(free) = loaded.iter().position(|instance| matches!(instance, Instance::Free)) else {
            return Found::Not;
        };
        loaded[free] = Instance::Asked(key);
        Found::Ask(free)
    });
    match found {
        Found::Ready(at) => u16::try_from(at).ok(),
        Found::Ask(at) => {
            resources::query_model(thread, path, serial(at), mission_goggles_on_loaded_entry());
            None
        }
        Found::Not => None,
    }
}

fn model(thread: &Thread, instance: u16) -> Option<KeptModel> {
    LOADED.with(thread, |loaded| match loaded.get(usize::from(instance)) {
        Some(Instance::Ready(_, model)) => Some(*model),
        _ => None,
    })
}

/// What a man is seen with brought to what is wanted: the instances that are in the scene after.
fn show(player: &Player<'_>, before: [Option<u16>; PARTS], wanted: [Option<(u16, [f32; 16])>; PARTS])
        -> [Option<u16>; PARTS] {
    let thread = player.thread();
    let Some(scene) = ArtefactScene::of_player(player) else { return before };
    for part in 0..PARTS {
        if before[part] != wanted[part].map(|(instance, _)| instance)
            && let Some(model) = before[part].and_then(|instance| model(thread, instance))
        {
            scene.hide(model);
        }
    }
    wanted.map(|wanted| {
        let (instance, matrix) = wanted?;
        scene.show_placed(model(thread, instance)?, &matrix);
        Some(instance)
    })
}

/// Every frame after the simulation's move: what no drawn man has put back for a while goes from the scene.
pub fn on_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let gone = SHOWN.with(thread, |shown| {
        let mut gone = [None; MEN];
        for (shown, gone) in shown.iter_mut().zip(&mut gone) {
            if shown.parts == NOTHING.parts {
                continue;
            }
            shown.frames += 1;
            if shown.frames > UNDRAWN_FRAMES {
                *gone = Some(shown.parts);
                *shown = NOTHING;
            }
        }
        gone
    });
    if gone.iter().any(Option::is_some) {
        hide(ctx, gone.into_iter().flatten());
    }
    Flow::Continue
}

/// The match's scene is left: nothing of ours stays in it.
pub fn on_deactivate(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let shown = SHOWN.with(ctx.thread(), |shown| core::mem::replace(shown, [NOTHING; MEN]));
    if let Some(world) = crate::vostok::world::GameWorld::at_deactivate(ctx)
        && let Some(scene) = ArtefactScene::of(&world, ctx.thread())
    {
        for instance in shown.into_iter().flat_map(|shown| shown.parts).flatten() {
            if let Some(model) = model(ctx.thread(), instance) {
                scene.hide(model);
            }
        }
    }
    Flow::Continue
}

fn hide(ctx: &Context<'_>, gone: impl Iterator<Item = [Option<u16>; PARTS]>) {
    let thread = ctx.thread();
    let Some(world) = crate::vostok::world::GameWorld::at_after_move(ctx) else { return };
    let Some(scene) = ArtefactScene::of(&world, thread) else { return };
    for instance in gone.flatten().flatten() {
        if let Some(model) = model(thread, instance) {
            scene.hide(model);
        }
    }
}

fn serial(instance: usize) -> Serial {
    (0..instance).fold(Serial::FIRST, |serial, _| serial.next())
}

/// A model's query came back.
pub fn on_loaded(results: QueryResults<'_>, tag: QueryTag) {
    let Arrived::Model(arrived, model) = results.arrived(tag) else { return };
    let thread = results.thread();
    let Some(at) = (0..INSTANCES).find(|&instance| serial(instance) == arrived) else { return };
    let first_missing = LOADED.with(thread, |loaded| {
        // serials are each patch's own: only a model that this one waits for is taken
        let Instance::Asked(key) = loaded[at] else { return false };
        let first = !loaded.iter().any(|instance| matches!(instance, Instance::Missing(_)));
        loaded[at] = model.map_or(Instance::Missing(key), |model| Instance::Ready(key, model));
        first && matches!(loaded[at], Instance::Missing(_))
    });
    if first_missing {
        log::line(&[Text("mission goggles: a model did not load, so what it is a part of is not seen")]);
    }
}
