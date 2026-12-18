//! The marks drawn on visible sights (`docs/notes/reticle-choice.md`, "The
//! drawing"; the game's side is `vostok::reticle`).
//!
//! - **When.** After patch 161 has placed the attachments, each visible
//!   sight gets its mark on the same frame and in the same projection.
//!   Only the selected sight can be edited. Hiding or releasing a weapon
//!   removes both marks, including during Artefact carry.
//! - **Where.** Scale about the model's aim locator, then apply the same
//!   transform as the visible sight, including its ordinary hip model.
//! - **How.** The pattern's model with its material appended once, and the appended material's
//!   emission the colour times the brightness's multiplier ([`emission`]), set when it changes.
//! - **Which models.** A pattern is asked for the first time a draw wants it, on the game's
//!   thread ([`on_tick`]), one query at a time, and kept for the process ([`Patterns`]).
//!
//! What a match computes does not change: the reticle is drawn alone.

use core::ffi::CStr;

use weapon_modules::{Affine, AttachEye, DictId, Kind};

use super::live::{self, Target};
use super::table::{self, Brightness};
use weapon_pickup::reticle::Sight;
use crate::vostok::attachments::{self, WeaponId};
use crate::vostok::resources::{Arrived, QueryResults, QueryTag};
use crate::vostok::reticle::{self, DrawnGun, Emission, Emitter, Leaving, LocalView, Pattern, ReticleScene};
use crate::vostok::{Context, Flow, Lock, NoExit, Thread};

/// The patterns kept at once: every pattern of every scope's list (0.69d0 has ten).
const MOST: usize = 16;
/// A quarter stop per step. Level 6 matches the old minimum, where
/// the bloom no longer obscures the pattern. Only this material changes.
const MULTIPLIERS: [f32; Brightness::MAX as usize + 1] = [
    0.883_883_5, 1.051_120_5, 1.25, 1.486_508_8, 1.767_767, 2.102_241, 2.5, 2.973_017_7, 3.535_534, 4.204_482, 5.0,
];

/// The appended material's emission for a colour and a brightness.
pub fn emission(rgb: [f32; 3], brightness: Brightness) -> Emission {
    let multiplier = MULTIPLIERS[usize::from(brightness.get()).min(MULTIPLIERS.len() - 1)];
    Emission([rgb[0] * multiplier, rgb[1] * multiplier, rgb[2] * multiplier, 1.0])
}

/// The reticle's frame: the pattern scaled by `scale` about its aiming point, at the optic's `aim`
/// place `aim` in its model's frame, in the aimed model's frame `aimed`.
pub fn place(scale: f32, aim: &Affine, aimed: &Affine) -> Affine {
    let scaled = Affine { x: [scale, 0.0, 0.0], y: [0.0, scale, 0.0], z: [0.0, 0.0, scale], t: [0.0; 3] };
    scaled.then(aim).then(aimed)
}

/// What a draw wants shown: a pattern's model, where, and its emission.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Want {
    pub scope: Option<Target>,
    pub model: &'static CStr,
    pub at: Affine,
    pub emission: Emission,
}

/// A pattern's load.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Load<P> {
    /// A draw wants it; not asked yet.
    Wanted,
    /// Its query is out.
    Asked,
    /// Here; its material appended to its model or not yet, and the emission set last.
    Ready { pattern: P, prepared: Prepared },
    /// Its model or material did not load: never drawn.
    Missing,
}

/// A loaded pattern's material on its model.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Prepared {
    NotAppended,
    Appended { emitting: Option<Emission> },
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Slot<P> {
    model: &'static CStr,
    load: Load<P>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum View {
    Lobby,
    Weapon(WeaponId),
}

/// The aimed optic remains the input target while its next pattern loads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Aimed<P> {
    scope: Option<Target>,
    view: View,
    pattern: Option<P>,
}

/// What a draw does to the scene, in this order.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Steps<P> {
    /// A pattern out of the scene.
    pub hide: Option<P>,
    /// The pattern's material appended to its model.
    pub append: Option<P>,
    /// The appended material's emission.
    pub emit: Option<(P, Emission)>,
    /// A pattern in the scene at a frame.
    pub show: Option<(P, Affine)>,
}

/// The patterns and the one reticle shown. `P` is a loaded pattern ([`Pattern`] in the game).
#[derive(Debug)]
pub struct Patterns<P> {
    slots: [Option<Slot<P>>; MOST],
    aimed: Option<Aimed<P>>,
}

impl<P: Copy + PartialEq> Patterns<P> {
    pub const NEW: Patterns<P> = Patterns { slots: [const { None }; MOST], aimed: None };

    /// The place of `model`'s slot, a new one (wanted) when it has none; None when every place
    /// is taken.
    fn slot(&mut self, model: &'static CStr) -> Option<usize> {
        if let Some(at) = self.slots.iter().position(|slot| slot.is_some_and(|slot| slot.model == model)) {
            return Some(at);
        }
        let free = self.slots.iter().position(Option::is_none)?;
        self.slots[free] = Some(Slot { model, load: Load::Wanted });
        Some(free)
    }

    /// Draw this sight's mark for `weapon`, or retire it if the sight is hidden.
    pub fn draw(&mut self, weapon: WeaponId, want: Option<Want>) -> Steps<P> {
        self.draw_for(View::Weapon(weapon), want)
    }

    fn draw_for(&mut self, view: View, want: Option<Want>) -> Steps<P> {
        let mut steps = Steps { hide: None, append: None, emit: None, show: None };
        let ready = want.and_then(|want| {
            let at = self.slot(want.model)?;
            match self.slots[at]?.load {
                Load::Ready { pattern, prepared } => Some((at, pattern, prepared, want)),
                Load::Wanted | Load::Asked | Load::Missing => None,
            }
        });
        let Some((at, pattern, prepared, want)) = ready else {
            // nothing to show for this weapon: its own reticle goes, another weapon's stays
            // unless this one wanted one (one aimed view at a time)
            if want.is_some() || self.aimed.is_some_and(|aimed| aimed.view == view) {
                steps.hide = self.aimed.and_then(|aimed| aimed.pattern);
                self.aimed = want.map(|want| Aimed { scope: want.scope, view, pattern: None });
            }
            return steps;
        };
        steps.hide = self.aimed.and_then(|aimed| aimed.pattern).filter(|old| *old != pattern);
        let emitting = match prepared {
            Prepared::NotAppended => {
                steps.append = Some(pattern);
                None
            }
            Prepared::Appended { emitting } => emitting,
        };
        if emitting != Some(want.emission) {
            steps.emit = Some((pattern, want.emission));
        }
        self.slots[at] = Some(Slot {
            model: want.model,
            load: Load::Ready { pattern, prepared: Prepared::Appended { emitting: Some(want.emission) } },
        });
        steps.show = Some((pattern, want.at));
        self.aimed = Some(Aimed { scope: want.scope, view, pattern: Some(pattern) });
        steps
    }

    /// `weapon` leaves the scene: its reticle with it.
    pub fn leave(&mut self, weapon: WeaponId) -> Option<P> {
        let shown = self.aimed.filter(|shown| shown.view == View::Weapon(weapon))?;
        self.aimed = None;
        shown.pattern
    }

    /// The next pattern to ask for, when no query is out.
    pub fn next_ask(&mut self) -> Option<&'static CStr> {
        if self.slots.iter().flatten().any(|slot| slot.load == Load::Asked) {
            return None;
        }
        let slot = self.slots.iter_mut().flatten().find(|slot| slot.load == Load::Wanted)?;
        slot.load = Load::Asked;
        Some(slot.model)
    }

    /// The query out came back: its pattern, or None when it did not load.
    pub fn arrived(&mut self, pattern: Option<P>) {
        if let Some(slot) = self.slots.iter_mut().flatten().find(|slot| slot.load == Load::Asked) {
            slot.load = match pattern {
                Some(pattern) => Load::Ready { pattern, prepared: Prepared::NotAppended },
                None => Load::Missing,
            };
        }
    }
}

/// A model has one in-scene bit and one intrusive octree link. The lobby
/// can keep its models while a match starts and draw again before it ends.
/// Even identical marks must use distinct instances in the two scenes.
#[derive(Clone, Copy)]
enum WorldView {
    Lobby,
    ThirdPerson,
    Teammate(usize),
}

/// The game's patterns and the emission parameter, registered with the first append.
struct Reticles {
    patterns: Patterns<Pattern>,
    // Two copies can use the same pattern with different model parameters.
    second: Patterns<Pattern>,
    lobby: [Patterns<Pattern>; 2],
    third_person: [Patterns<Pattern>; 2],
    // Model instances carry their transform and emission. Two nearby
    // teammates can use the same pattern with different colours.
    others: [[Patterns<Pattern>; 2]; weapon_pickup::PLACES as usize],
    loading: Option<(WorldView, usize)>,
    emitter: Option<Emitter>,
}

impl Reticles {
    fn world(&mut self, view: WorldView) -> &mut [Patterns<Pattern>; 2] {
        match view {
            WorldView::Lobby => &mut self.lobby,
            WorldView::ThirdPerson => &mut self.third_person,
            WorldView::Teammate(place) => &mut self.others[place],
        }
    }

    fn ask_world(&mut self) -> Option<&'static CStr> {
        if self.loading.is_some() {
            return None;
        }
        let teammates = (0..self.others.len()).map(WorldView::Teammate);
        for view in [WorldView::Lobby, WorldView::ThirdPerson].into_iter().chain(teammates) {
            for (side, patterns) in self.world(view).iter_mut().enumerate() {
                if let Some(model) = patterns.next_ask() {
                    self.loading = Some((view, side));
                    return Some(model);
                }
            }
        }
        None
    }
}

static RETICLES: Lock<Reticles> = Lock::new(Reticles {
    patterns: Patterns::NEW,
    second: Patterns::NEW,
    lobby: [const { Patterns::NEW }; 2],
    third_person: [const { Patterns::NEW }; 2],
    others: [const { [const { Patterns::NEW }; 2] }; weapon_pickup::PLACES as usize],
    loading: None,
    emitter: None,
});

#[derive(Clone, Copy)]
pub(super) struct Bench {
    pub gun: u16,
    pub main: Option<u32>,
    pub second: Option<u32>,
}

/// The workbench can show an unequipped item. Otherwise only the
/// local character's held instance may use the displayed kit.
#[derive(Clone, Copy)]
enum LobbyWeapon {
    Workbench(Bench),
    Character(WeaponId, Bench),
}

impl LobbyWeapon {
    fn selection(self, id: WeaponId) -> Option<Bench> {
        match self {
            Self::Workbench(bench) => Some(bench),
            Self::Character(held, bench) => (held == id).then_some(bench),
        }
    }
}

static LOBBY_WEAPON: Lock<Option<LobbyWeapon>> = Lock::new(None);

pub(super) fn set_bench(thread: &Thread, item: Option<Bench>) {
    LOBBY_WEAPON.with(thread, |shown| *shown = item.map(LobbyWeapon::Workbench));
}

/// The shown copy may change without a new player or weapon being made.
pub fn on_character(ctx: &mut Context<'_>) -> Flow<NoExit> {
    use weapon_kit::{Held, Logical, Slot};
    let Some(held) = crate::vostok::lobby_dress::shown_weapon(ctx) else { return Flow::Continue };
    let character = held.and_then(|(weapon, item)| {
        let kit = Logical::unpack(item.looks.upgrades.as_slice()).ok()?;
        let copy = |slot| match kit.get(slot)? {
            Held::Item { id, .. } => Some(id),
            Held::Named(..) if slot == Slot::SecondSight => table::second(ctx.thread(), item.id),
            Held::Named(..) => None,
        };
        let bench = Bench { gun: item.looks.dict, main: copy(Slot::Scope), second: copy(Slot::SecondSight) };
        Some(LobbyWeapon::Character(weapon, bench))
    });
    LOBBY_WEAPON.with(ctx.thread(), |shown| {
        if !matches!(shown, Some(LobbyWeapon::Workbench(_))) {
            *shown = character;
        }
    });
    Flow::Continue
}

/// A held teammate's marks and a lobby inspection use the same visible
/// models and depth-tested transforms. Neither is an input target.
fn mounted(gun: &DrawnGun<'_>, view: Mounted) -> Option<[Option<Want>; 2]> {
    let thread = gun.thread();
    let kept = attachments::kept(thread, gun.id())?;
    let named = kept.named;
    let mark = |kind, sight, fitted: Option<DictId>| {
        let dict = fitted?;
        let drawn = match view {
            Mounted::Lobby(bench) => {
                let item = if sight == Sight::Main { bench.main } else { bench.second };
                let (id, drawn) = table::inspection(thread, item?, None)?;
                // A preview without an inventory entry has only its model key.
                if gun.inventory_gun().unwrap_or(named.gun).get() != bench.gun || id != dict.get() {
                    return None;
                }
                drawn
            }
            Mounted::Teammate(key) => key.drawn(thread, sight, dict.get())?,
        };
        let lens = aim_place(thread, kept.body, dict, kind)?;
        Some(Want {
            scope: None,
            model: drawn.model,
            at: place(drawn.scale, &lens, &gun.normal_frame(kind)?),
            emission: emission(drawn.rgb, drawn.brightness),
        })
    };
    Some([
        mark(Kind::Scope, Sight::Main, named.wanted.scope),
        mark(Kind::SecondSight, Sight::Second, named.wanted.second_sight.map(|s| s.0)),
    ])
}

#[derive(Clone, Copy)]
enum Mounted {
    Lobby(Bench),
    Teammate(live::Key),
}

/// Both cameras use the same fitted copy, even before the first live
/// update. Only a selected first-person sight accepts keyboard edits.
fn local_marks(gun: &DrawnGun<'_>, view: LocalView) -> Option<[Option<Want>; 2]> {
    let thread = gun.thread();
    let kept = attachments::kept(thread, gun.id())?;
    let named = kept.named;
    let key = live::held(thread, gun.id());
    let (main, second, selected) = match view {
        LocalView::FirstPerson { main } => {
            // Patch 161 shows the second aimed mesh only when selected.
            let second = named.wanted.second_sight.and_then(|_| gun.second_aimed_model());
            (main, second, Some(if second.is_some() { Sight::Second } else { Sight::Main }))
        }
        LocalView::ThirdPerson => (None, None, None),
    };
    let mark = |kind, sight, dict: Option<DictId>, model: Option<Affine>| {
        let dict = dict?;
        let frame = model.or_else(|| gun.normal_frame(kind))?;
        let aim = aim_place(thread, kept.body, dict, kind)?;
        let (drawn, target) = if let Some(key) = key
            && let Some(target) = key.borrowed(sight, dict.get())
        {
            (key.drawn(thread, sight, dict.get())?, Some(target))
        } else {
            let fitted = gun.profile_item().and_then(|(weapon, records)| {
                let kit = weapon_kit::Logical::unpack(records.as_slice()).ok()?;
                live::fitted(weapon, &kit, dict.get(), sight)
            });
            let (drawn, scope) = table::drawn(thread, dict.get(), fitted)?;
            (drawn, scope.map(Target::Own))
        };
        Some(Want {
            scope: if selected == Some(sight) { target } else { None },
            model: drawn.model,
            at: place(drawn.scale, &aim, &frame),
            emission: emission(drawn.rgb, drawn.brightness),
        })
    };
    Some([
        mark(Kind::Scope, Sight::Main, named.wanted.scope, main),
        mark(Kind::SecondSight, Sight::Second, named.wanted.second_sight.map(|s| s.0), second),
    ])
}

pub(super) fn selected(thread: &Thread, held: WeaponId) -> Option<Target> {
    RETICLES.with(thread, |reticles| {
        [reticles.patterns.aimed, reticles.second.aimed].into_iter().flatten()
            .find_map(|shown| (shown.view == View::Weapon(held)).then_some(shown.scope).flatten())
    })
}

/// The optic's `aim` place in its model's frame: the modules table's locator, the same in every
/// slot it takes (the porter refuses a collimator with two). Its origin is where 0.69d0 draws the
/// reticle (the optic's `reticle` slot) and where the players' dot was baked; its axes are the
/// eye's, which the camera takes (a locator's frame on its slot is the locator after a half turn
/// about y, `Placement::child`): the pattern stands upright and unmirrored before the eye.
fn aim_place(thread: &Thread, gun: DictId, dict: DictId, kind: Kind) -> Option<Affine> {
    let module = attachments::modules(thread)?.gun(gun)?.fit(dict, kind)?;
    lens(&module)
}

pub(super) fn lens(module: &weapon_modules::Module<'_>) -> Option<Affine> {
    let locator = module
        .attaches()
        .find_map(|attach| {
            attach
                .adds()
                .find(|&(slot, _)| slot == weapon_modules::SlotId::Reticle)
                .map(|(_, loc)| loc)
        })
        .or_else(|| {
            let (AttachEye::Own(locator) | AttachEye::InGunPlane(locator)) =
                module.attaches().find_map(|attach| attach.eye())?;
            Some(locator)
        })?;
    Some(Affine { t: locator.t, ..locator.then(&Affine::HALF_TURN) })
}

/// Inspection replaces the held mark in the lobby scene only.
pub(super) fn inspect(thread: &Thread, scene: &ReticleScene<'_>, want: Option<Want>) {
    RETICLES.with(thread, |reticles| {
        let steps = reticles.lobby[0].draw_for(View::Lobby, want);
        run(scene, &mut reticles.emitter, steps, Layer::World);
    });
}

enum Layer {
    World,
    FirstPerson(Sight),
}

fn run(scene: &ReticleScene<'_>, emitter: &mut Option<Emitter>, steps: Steps<Pattern>, layer: Layer) {
    if let Some(pattern) = steps.hide {
        scene.hide(pattern);
    }
    if steps.append.is_some() || steps.emit.is_some() {
        *emitter = emitter.or_else(|| scene.register());
    }
    if let Some(pattern) = steps.append {
        scene.append(pattern);
    }
    if let (Some((pattern, emission)), Some(emitter)) = (steps.emit, *emitter) {
        scene.emit(emitter, pattern, emission);
    }
    if let Some((pattern, at)) = steps.show {
        match layer {
            Layer::World => scene.show_world_pattern(pattern, &at),
            Layer::FirstPerson(sight) => scene.show(sight, pattern, &at),
        }
    }
}

/// `attachments.draw` follows each visible model after patch 161's draw.
pub fn on_draw(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(gun) = DrawnGun::at_draw(ctx) else { return Flow::Continue };
    let Some(scene) = gun.scene() else { return Flow::Continue };
    let lobby = LOBBY_WEAPON.with(gun.thread(), |shown| *shown);
    if let Some(view) = lobby {
        let marks = view.selection(gun.id()).and_then(|bench| mounted(&gun, Mounted::Lobby(bench)));
        RETICLES.with(gun.thread(), |reticles| {
            if reticles.lobby[0].aimed.is_some_and(|a| a.view == View::Lobby) {
                return;
            }
            for (patterns, want) in reticles.lobby.iter_mut().zip(marks.unwrap_or([None; 2])) {
                let steps = patterns.draw(gun.id(), want);
                run(&scene, &mut reticles.emitter, steps, Layer::World);
            }
        });
        return Flow::Continue;
    }
    // The lobby may clear its character before the held weapon's last draw.
    RETICLES.with(gun.thread(), |reticles| {
        for pattern in reticles.lobby.iter_mut().filter_map(|bank| bank.leave(gun.id())) {
            scene.hide(pattern);
        }
    });
    if !gun.local() {
        let other = live::held(gun.thread(), gun.id());
        let marks = other.and_then(|key| mounted(&gun, Mounted::Teammate(key))).unwrap_or([None; 2]);
        RETICLES.with(gun.thread(), |reticles| {
            if let Some(key) = other {
                for (patterns, want) in reticles.others[key.place()].iter_mut().zip(marks) {
                    let steps = patterns.draw(gun.id(), want);
                    run(&scene, &mut reticles.emitter, steps, Layer::World);
                }
            } else {
                for patterns in reticles.others.iter_mut().flatten() {
                    if let Some(pattern) = patterns.leave(gun.id()) {
                        scene.hide(pattern);
                    }
                }
            }
        });
        return Flow::Continue;
    }
    let Some(view) = gun.local_view() else {
        leave(gun.thread(), gun.id(), Some(&scene));
        return Flow::Continue;
    };
    let marks = local_marks(&gun, view).unwrap_or([None; 2]);
    RETICLES.with(gun.thread(), |reticles| {
        // A camera change can happen without a hide between draws. Retire
        // the other projection even when the new pattern is still loading.
        for (sight, first) in [(Sight::Main, &mut reticles.patterns), (Sight::Second, &mut reticles.second)] {
            let third = &mut reticles.third_person[sight as usize];
            let (active, old, layer) = match view {
                LocalView::FirstPerson { .. } => (first, third, Layer::FirstPerson(sight)),
                LocalView::ThirdPerson => (third, first, Layer::World),
            };
            if let Some(pattern) = old.leave(gun.id()) {
                scene.hide(pattern);
            }
            run(&scene, &mut reticles.emitter, active.draw(gun.id(), marks[sight as usize]), layer);
        }
    });
    Flow::Continue
}

fn leave(thread: &Thread, weapon: WeaponId, scene: Option<&ReticleScene<'_>>) {
    RETICLES.with(thread, |reticles| {
        let banks = [&mut reticles.patterns, &mut reticles.second].into_iter()
            .chain(&mut reticles.third_person).chain(&mut reticles.lobby).chain(reticles.others.iter_mut().flatten());
        for pattern in banks.filter_map(|bank| bank.leave(weapon)) {
            if let Some(scene) = scene {
                scene.hide(pattern);
            } else {
                pattern.retire();
            }
        }
    });
}

/// `attachments.hidden`.
pub fn on_hidden(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some((weapon, scene)) = reticle::leaving(ctx, Leaving::Hidden) {
        leave(ctx.thread(), weapon, Some(&scene));
    }
    Flow::Continue
}

/// `attachments.culled`.
pub fn on_culled(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some((weapon, scene)) = reticle::leaving(ctx, Leaving::Culled) {
        leave(ctx.thread(), weapon, Some(&scene));
    }
    Flow::Continue
}

/// `attachments.release`: the weapon goes; its reticle out of the scene while the scene lives.
pub fn on_release(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some((weapon, scene)) = reticle::released(ctx) {
        leave(ctx.thread(), weapon, scene.as_ref());
    }
    Flow::Continue
}

/// Artefact carry took `weapon`'s models out of the scene and skips its draw: its reticle goes too
/// (the next draw puts it back).
pub fn weapon_hidden(thread: &Thread, weapon: WeaponId, scene: &ReticleScene<'_>) {
    leave(thread, weapon, Some(scene));
}

/// `game.tick`: the next pattern a draw wanted is asked for, on the game's thread.
pub fn on_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if let Some(model) = RETICLES.with(thread, |reticles| reticles.patterns.next_ask()) {
        reticle::ask(thread, model, crate::vostok::reticle_on_loaded_entry());
    }
    if let Some(model) = RETICLES.with(thread, |reticles| reticles.second.next_ask()) {
        reticle::ask(thread, model, crate::vostok::reticle_on_second_entry());
    }
    // One outstanding world query. Its callback always goes back to the
    // requesting instance, even if the player has since changed weapons.
    let other = RETICLES.with(thread, Reticles::ask_world);
    if let Some(model) = other {
        reticle::ask(thread, model, crate::vostok::reticle_on_other_entry());
    }
    Flow::Continue
}

/// The patch's queries come back (on the game's thread).
pub fn on_loaded(results: QueryResults<'_>, tag: QueryTag) {
    let thread = results.thread();
    if let Arrived::Assets(assets) = results.arrived(tag) {
        let pattern = reticle::arrived(&assets);
        RETICLES.with(thread, |reticles| reticles.patterns.arrived(pattern));
    }
}

pub fn on_second(results: QueryResults<'_>, tag: QueryTag) {
    let thread = results.thread();
    if let Arrived::Assets(assets) = results.arrived(tag) {
        let pattern = reticle::arrived(&assets);
        RETICLES.with(thread, |reticles| reticles.second.arrived(pattern));
    }
}

pub fn on_other(results: QueryResults<'_>, tag: QueryTag) {
    let thread = results.thread();
    if let Arrived::Assets(assets) = results.arrived(tag) {
        let pattern = reticle::arrived(&assets);
        RETICLES.with(thread, |reticles| {
            if let Some((view, side)) = reticles.loading.take() {
                reticles.world(view)[side].arrived(pattern);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOT: &CStr = c"weapons/reticles_069/dot";
    const CROSS: &CStr = c"weapons/reticles_069/ncstar_cross";
    const GUN: WeaponId = WeaponId::numbered(1);
    const OTHER: WeaponId = WeaponId::numbered(2);

    fn want(model: &'static CStr, red: f32) -> Want {
        Want { scope: None, model, at: Affine::translation(0.0, 0.0, 1.0), emission: Emission([red, 0.0, 0.0, 1.0]) }
    }

    fn loaded(model: &'static CStr, pattern: u32) -> Patterns<u32> {
        let mut patterns = Patterns::NEW;
        assert_eq!(patterns.draw(GUN, Some(want(model, 1.0))), Steps::default());
        assert_eq!(patterns.next_ask(), Some(model));
        patterns.arrived(Some(pattern));
        patterns
    }

    #[test]
    fn closing_the_workbench_does_not_leave_a_model_or_take_a_weapon_out() {
        let mut patterns = Patterns::<u32>::NEW;
        let view = Some(want(DOT, 1.0));
        assert_eq!(patterns.draw_for(View::Lobby, view), Steps::default());
        assert_eq!(patterns.next_ask(), Some(DOT));
        assert_eq!(patterns.draw_for(View::Lobby, None), Steps::default());
        patterns.arrived(Some(7));
        assert!(patterns.aimed.is_none());
        let shown = patterns.draw_for(View::Lobby, view);
        assert_eq!(shown.append, Some(7));
        assert_eq!(patterns.leave(GUN), None);
        assert_eq!(patterns.draw_for(View::Lobby, None).hide, Some(7));
        let game = patterns.draw(GUN, Some(want(DOT, 2.0)));
        assert_eq!(game.append, None);
        assert_eq!(game.emit, Some((7, Emission([2., 0., 0., 1.]))));
        assert_eq!(patterns.draw_for(View::Lobby, None), Steps::default());
        assert_eq!(patterns.leave(GUN), Some(7));
    }

    #[test]
    fn character_marks_are_only_for_the_held_instance() {
        let selection = Bench { gun: 12, main: Some(50), second: Some(51) };
        let view = LobbyWeapon::Character(GUN, selection);
        assert!(view.selection(WeaponId::numbered(2)).is_none());
        let shown = view.selection(GUN).unwrap();
        assert_eq!((shown.main, shown.second), (Some(50), Some(51)));
    }

    #[test]
    fn default_matches_the_old_minimum_and_four_steps_double_emission() {
        let at = |b| emission([1.0, 0.5, 0.0], Brightness::new(b).unwrap()).0;
        assert_eq!(at(Brightness::DEFAULT.get()), [2.5, 1.25, 0.0, 1.0]);
        assert_eq!(at(10), [5.0, 2.5, 0.0, 1.0]);
        assert!(at(0)[0] > 0.0);
        assert!((0..=6).all(|b| (2.0 * at(b)[0] - at(b + 4)[0]).abs() < 1e-5));
        assert!((0..10).all(|b| at(b)[0] < at(b + 1)[0]));
    }

    #[test]
    fn the_size_scales_about_the_aim_place() {
        let aim = Affine::translation(0.0, 0.05, 0.1);
        let aimed = Affine::translation(1.0, 2.0, 3.0);
        let at = place(0.5, &aim, &aimed);
        assert_eq!(at.t, [1.0, 2.05, 3.1]);
        assert_eq!((at.x[0], at.y[1], at.z[2]), (0.5, 0.5, 0.5));
    }

    #[test]
    fn a_pattern_is_asked_once_and_one_query_at_a_time() {
        let mut patterns = Patterns::<u32>::NEW;
        patterns.draw(GUN, Some(want(DOT, 1.0)));
        patterns.draw(GUN, Some(want(CROSS, 1.0)));
        assert_eq!(patterns.next_ask(), Some(DOT));
        assert_eq!(patterns.next_ask(), None);
        patterns.arrived(None);
        assert_eq!(patterns.next_ask(), Some(CROSS));
        patterns.arrived(Some(7));
        // the dot did not load: it is never asked again, and nothing is shown for it
        patterns.draw(GUN, Some(want(DOT, 1.0)));
        assert_eq!(patterns.next_ask(), None);
        assert_eq!(patterns.draw(GUN, Some(want(CROSS, 1.0))).show.map(|(p, _)| p), Some(7));
    }

    #[test]
    fn appended_once_emitted_on_change_and_moved_each_draw() {
        let mut patterns = loaded(DOT, 7);
        let first = patterns.draw(GUN, Some(want(DOT, 1.0)));
        assert_eq!((first.hide, first.append), (None, Some(7)));
        assert_eq!(first.emit, Some((7, Emission([1.0, 0.0, 0.0, 1.0]))));
        assert!(first.show.is_some());
        let again = patterns.draw(GUN, Some(want(DOT, 1.0)));
        assert_eq!((again.hide, again.append, again.emit), (None, None, None));
        assert!(again.show.is_some());
        let brighter = patterns.draw(GUN, Some(want(DOT, 2.0)));
        assert_eq!((brighter.append, brighter.emit), (None, Some((7, Emission([2.0, 0.0, 0.0, 1.0])))));
    }

    #[test]
    fn the_reticle_leaves_with_its_aimed_optic_and_its_weapon() {
        let mut patterns = loaded(DOT, 7);
        patterns.draw(GUN, Some(want(DOT, 1.0)));
        // another weapon drawn without an aimed optic leaves it
        assert_eq!(patterns.draw(OTHER, None), Steps::default());
        assert_eq!(patterns.leave(OTHER), None);
        // the aimed optic out: the reticle out, once
        assert_eq!(patterns.draw(GUN, None).hide, Some(7));
        assert_eq!(patterns.draw(GUN, None).hide, None);
        // shown again, then the weapon hidden
        patterns.draw(GUN, Some(want(DOT, 1.0)));
        assert_eq!(patterns.leave(GUN), Some(7));
        assert_eq!(patterns.leave(GUN), None);
    }

    #[test]
    fn a_new_pattern_replaces_the_shown_one() {
        let mut patterns = loaded(DOT, 7);
        patterns.draw(GUN, Some(want(DOT, 1.0)));
        // the cross not loaded yet: the dot goes, nothing stands in its place
        assert_eq!(patterns.draw(GUN, Some(want(CROSS, 1.0))).hide, Some(7));
        assert_eq!(patterns.next_ask(), Some(CROSS));
        patterns.arrived(Some(8));
        let steps = patterns.draw(GUN, Some(want(CROSS, 1.0)));
        assert_eq!((steps.hide, steps.append), (None, Some(8)));
        let back = patterns.draw(GUN, Some(want(DOT, 1.0)));
        assert_eq!((back.hide, back.append, back.emit), (Some(8), None, None));
        assert_eq!(back.show.map(|(p, _)| p), Some(7));
    }
}
