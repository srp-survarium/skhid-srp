//! The scenes of clips that a map's objects play (`object_skeleton_visual`: windmills, fans, strips of cloth), by the rules of
//! `animation::scene`: made of their config, ended, and asked what a target of theirs plays. A scene lies in the game's memory
//! in the game's layout: who plays it is native still, and goes by the table of targets and each target's time.

use core::ffi::CStr;

use animation::blend::Blend;
use animation::clip::Kind;
use animation::lexeme::Interval;
use animation::scene::{self, Classes, Clip, Cut, Link, Mix, Played, Plays, Scene, Share, Told};

use super::animation_resources::{Asked, NO_FILES, Outcome, Unmanaged, hold, release_config, root};
use super::config::{ConfigTable, ConfigValue};
use super::context::{Context, Reg};
use super::lexemes;
use super::pose::PinnedClip;
use super::world::read;
use crate::raw::{self, image, site};

const CLASSES: Classes = Classes {
    target: image::SCENE_TARGET,
    clip: image::SCENE_CLIP,
    mix: image::SCENE_MIX,
    allocator: image::PROCESS_ALLOCATOR,
    at_once: image::BLEND_AT_ONCE,
    even: image::BLEND_EVEN,
    soft: image::BLEND_SOFT,
    lexeme: image::EXPRESSION_CLIP,
    weight: image::EXPRESSION_WEIGHT,
    product: image::EXPRESSION_PRODUCT,
    sum: image::EXPRESSION_SUM,
};

/// A value that every scene's config has.
fn required<'t>(table: &ConfigTable<'t>, name: &CStr) -> ConfigValue<'t> {
    table.required(name).expect("a value of a scene's config")
}

fn whole(value: ConfigValue<'_>) -> u32 {
    value.integer().expect("a whole number of a scene's config")
}

fn number(value: ConfigValue<'_>) -> f32 {
    value.number().expect("a number of a scene's config")
}

fn table(value: ConfigValue<'_>) -> ConfigTable<'_> {
    value.table().expect("a table of a scene's config")
}

/// A number that is not there when it is -1.
fn named(number: u32) -> Option<u32> {
    (number != u32::MAX).then_some(number)
}

fn told_blend(told: &ConfigTable<'_>) -> Blend {
    let seconds = || number(required(told, c"time"));
    match whole(required(told, c"type")) {
        0 => Blend::Instant,
        1 => Blend::Linear { seconds: seconds() },
        2 => Blend::Soft { seconds: seconds(), edge: number(required(told, c"epsilon")) },
        other => panic!("a scene's interpolator of type {other}"),
    }
}

/// `clips` gives the clips of all intervals one after the other, as they were asked for (0x3AC0B0).
fn told_clip(told: &ConfigTable<'_>, clips: &mut impl Iterator<Item = u32>) -> Clip {
    let integer = |name| whole(required(told, name));
    let optional = |name| told.get(name).expect("a value of a scene's clip").map(whole);
    let [time, weight] = [c"time_synchronization", c"weight_synchronization"].map(|name| table(required(told, name)));
    let intervals = required(told, c"intervals").entries().expect("a clip's intervals");
    let cuts = intervals.iter().map(|interval| Cut {
        which: whole(required(&table(interval.expect("a clip's interval")), c"interval_id")),
        clip: clips.next().expect("a clip that was asked for"),
    });
    Clip {
        cuts: cuts.collect(),
        starts: number(required(told, c"offset")),
        speed: number(required(&table(required(told, c"time_scale")), c"value")),
        speed_blend: told_blend(&table(required(&time, c"time_interpolator"))),
        time_group: named(whole(required(&time, c"time_synchronizing_group"))),
        blend: told_blend(&table(required(&weight, c"weight_interpolator"))),
        weight_group: named(whole(required(&weight, c"weight_synchronizing_group"))),
        repeats_from: named(integer(c"cycle_from_interval_id")),
        playback: lexemes::playback(optional(c"playback_type").unwrap_or(0)),
        parts: optional(c"bone_mask").unwrap_or(u32::MAX),
        mixing: integer(c"mixing_type"),
    }
}

fn told_node(told: &ConfigTable<'_>, clips: &mut impl Iterator<Item = u32>) -> (u32, Told) {
    let node = match whole(required(told, c"type")) {
        0 => {
            let caption = required(told, c"caption").text().expect("a target's caption");
            let digits = caption.to_str().ok().and_then(|caption| caption.strip_prefix("TARGET_"));
            Told::Target { number: digits.and_then(|digits| digits.parse().ok()).expect("a target's caption") }
        }
        1 => Told::Clip(told_clip(told, clips)),
        2 => Told::Mix,
        other => panic!("a scene's node of type {other}"),
    };
    (whole(required(told, c"id")), node)
}

struct ToldLink<'t>(ConfigTable<'t>);

impl Link for ToldLink<'_> {
    fn source(&self) -> u32 {
        whole(required(&self.0, c"src_id"))
    }

    fn destination(&self) -> u32 {
        whole(required(&self.0, c"dst_id"))
    }

    fn lasts(&self) -> f32 {
        number(required(&self.0, c"playing_time"))
    }

    fn weight(&self) -> (f32, Blend) {
        (number(required(&self.0, c"weight")), told_blend(&table(required(&self.0, c"interpolator"))))
    }
}

fn told(config: ConfigValue<'_>, mut clips: impl Iterator<Item = u32>) -> Scene {
    let scene = table(required(&table(config), c"scene"));
    let entries = |name| required(&scene, name).entries().expect("a list of a scene's config");
    let nodes = entries(c"nodes");
    let nodes = nodes.iter().map(|node| told_node(&table(node.expect("a scene's node")), &mut clips)).collect();
    let links = entries(c"links");
    let links = links.iter().map(|link| ToldLink(table(link.expect("a scene's link"))));
    Scene::new(nodes, links).expect("a scene of clips")
}

/// Puts a scene into one piece of memory: a resource's head, and the scene behind it. Whoever ends the resource gives the
/// piece back (0x3AC310).
fn lay(scene: &Scene) -> Outcome {
    let bytes = raw::ClipScene::SIZE + 4 * scene.cooked(0, &CLASSES).len();
    // SAFETY: the process's own allocator, which 0x3AC310 gives a scene back to. The memory holds a head, which the
    // constructor writes, and the scene behind it, which is all of the rest.
    let made = unsafe {
        let memory = raw::engine_process_malloc(bytes as u32);
        assert!(!memory.is_null(), "memory for a scene");
        let made = raw::engine_make_scene(memory).expect("a scene in its memory");
        let behind = made.address() + raw::ClipScene::SIZE as u32;
        let words = scene.cooked(behind, &CLASSES);
        (behind as usize as *mut u32).copy_from_nonoverlapping(words.as_ptr(), words.len());
        for clip in clips(made) {
            hold(clip.references());
        }
        made
    };
    // the size the game says of every scene, whatever hangs on it
    Outcome::Made { resource: Unmanaged::Scene(made), bytes: 0x128, memory: image::UNMANAGED_RESOURCE_ALLOCATOR }
}

/// How many things of `size` bytes there are from one address to another.
fn between(first: u32, end: u32, size: usize) -> core::ops::Range<usize> {
    0..(end - first) as usize / size
}

/// The clip of every interval of a scene, each of which holds it.
///
/// # Safety
/// The scene is whole, and lives as long as this is used.
unsafe fn clips(scene: raw::ClipScene) -> impl Iterator<Item = raw::ManagedResource> {
    // SAFETY: the caller's; a scene's list has a pointer to each of its nodes, and a scene has nodes.
    unsafe {
        let first = scene.nodes().expect("a scene's nodes");
        let end = scene.nodes_end().expect("a scene's nodes");
        between(first.address(), end.address(), raw::SceneNodeSlot::SIZE)
            .map(move |at| first.at(at).node().expect("a scene's node"))
            .filter(|node| read(node.kind()) == scene::CLIP)
            .flat_map(|clip| intervals(clip))
            .map(|interval| interval.clip().expect("a scene's clip"))
    }
}

/// # Safety
/// A clip's node of a whole scene, which lives as long as this is used.
unsafe fn intervals(clip: raw::SceneNode) -> impl Iterator<Item = raw::SceneInterval> {
    // SAFETY: the caller's; a clip has intervals.
    unsafe {
        let first = clip.intervals().expect("a clip's intervals");
        let end = clip.intervals_end().expect("a clip's intervals");
        between(first.address(), end.address(), raw::SceneIntervalSlot::SIZE)
            .map(move |at| first.at(at).interval().expect("a clip's interval"))
    }
}

/// A scene is made of its config and its clips (0x3AAFC0).
pub fn make(ctx: &mut Context<'_>) {
    // SAFETY: at the callback's start: the results of the cook's request for clips, and the config they were asked by, with a
    // reference that is the callback's to let go.
    unsafe {
        let arguments = site::scene_cook_make::arguments(ctx).expect("the arguments");
        let asked = Asked::of(arguments.results(), ctx);
        let config = arguments.config().expect("a scene's config");
        let made = if asked.succeeded() { lay(&told(root(config), asked.clips())) } else { Outcome::Failed(NO_FILES) };
        asked.query().finish(made);
        release_config(config);
    }
}

/// A scene ends: its clips are let go, then its head is (0x3B5B10). The memory is the caller's to give back.
pub fn end(ctx: &mut Context<'_>) {
    // SAFETY: at the destructor: a scene of ours that nobody holds any more. Each reference is let go once, and nothing of the
    // scene is read afterwards.
    unsafe {
        let scene = site::scene_cook_end::scene(ctx).expect("a scene");
        for clip in clips(scene) {
            let mut clip = Some(clip);
            raw::engine_managed_release((&raw mut clip).cast());
        }
        raw::engine_end_resource(scene.address() as usize as *mut _);
        ctx.set_reg(Reg::Eax, scene.address());
    }
}

/// What a node of a scene plays.
///
/// # Safety
/// A clip or a mix of a whole scene, which lives during the call.
unsafe fn played(node: raw::SceneNode) -> Played {
    // SAFETY: the caller's; a record's fields are its kind's, and all it leads to is of the same scene.
    unsafe {
        let blend = |blend: Option<raw::AnimationBlend>| lexemes::read_blend(blend.expect("a scene's blend"));
        Played(match read(node.kind()) {
            scene::CLIP => Plays::Clip(Clip {
                cuts: intervals(node)
                    .map(|one| Cut { which: read(one.which()), clip: one.clip().expect("a scene's clip").address() })
                    .collect(),
                starts: read(node.starts()),
                speed: read(node.speed()),
                speed_blend: blend(node.speed_blend()),
                time_group: named(read(node.time_group())),
                blend: blend(node.weight_blend()),
                weight_group: named(read(node.weight_group())),
                repeats_from: named(read(node.repeats_from())),
                playback: lexemes::playback(read(node.playback())),
                parts: read(node.parts()),
                mixing: read(node.mixing()),
            }),
            scene::MIX => {
                let first = node.shares().expect("a mix's shares");
                let end = node.shares_end().expect("a mix's shares");
                let shares = between(first.address(), end.address(), raw::SceneShare::SIZE).map(|at| {
                    let share = first.at(at);
                    let weight = share.weight().expect("a share's weight");
                    let of = played(share.node().expect("what a share is of"));
                    Share { weight: read(weight.weight()), blend: blend(weight.blend()), of }
                });
                Plays::Mix(Mix::new(shares.collect()).expect("a mix has a share"))
            }
            other => panic!("a scene's node of kind {other} is played"),
        })
    }
}

/// What a target plays goes into the asker's buffer as an expression (0x3B5A60).
pub fn say(ctx: &mut Context<'_>) {
    use site::scene_play_say as at;
    // SAFETY: at the function's start: a target of a live scene, room for an expression, and the asker's buffer for its nodes.
    unsafe {
        let arguments = at::arguments(ctx).expect("the arguments");
        let (made, buffer) = (arguments.made().expect("room for an expression"), arguments.buffer().expect("a buffer"));
        let target = at::target(ctx).expect("a scene's target");
        assert!(read(target.kind()) == scene::TARGET, "a target is asked what it plays");
        let played = played(target.plays().expect("what a target plays"));
        let first = read(buffer.place());
        let said = played.says(first, buffer.address(), &CLASSES, |cut| look(cut));
        let bytes = 4 * said.words.len() as u32;
        let left = read(buffer.bytes_left()).checked_sub(bytes).expect("an expression fits its buffer");
        (first as usize as *mut u32).copy_from_nonoverlapping(said.words.as_ptr(), said.words.len());
        buffer.place().write(first + bytes);
        buffer.bytes_left().write(left);
        made.root().write(said.root);
        made.owner().write(said.owner);
        ctx.set_reg(Reg::Eax, made.address());
    }
}

/// Where in its clip an interval is, and what kind of clip that is. The interval an expression gets of it holds the clip
/// twice, which whoever lets the expression go gives back (0x2968E4).
///
/// # Safety
/// The clip is a scene's.
unsafe fn look(cut: Cut) -> (Interval, Kind) {
    /// No number in a world.
    const NO_NUMBER: u32 = 0xFFFF;
    let mut made = raw::AnimationIntervalStorage::zeroed();
    let mut clip = cut.clip;
    // SAFETY: the caller's, and room of ours for an interval, whose two references go into the expression.
    unsafe {
        raw::engine_cut_clip(cut.which, NO_NUMBER, Some(made.handle()), (&raw mut clip).cast());
        let made = made.handle();
        let pinned = PinnedClip::from_clip(made.clip().expect("an interval's clip"));
        let interval = Interval { start: read(made.start()), length: read(made.length()) };
        (interval, pinned.clip().kind())
    }
}
