//! The range's display guns and the local player's unregistered copy. Only a host commit
//! can move a prepared gun to the pickup cache. Looking, turning and cooking do not step the
//! simulation or allocate animation ids. All the inventory work uses the normal game callbacks.
#![forbid(unsafe_code)]

use range_desk::{Build, DeskBuild};
use weapon_pickup::{PairReload, WeaponSlot};

use crate::vostok::attachments::preview::{self as models, Draft, Picture};
use crate::weapon_balance::Shape;
use crate::vostok::camera::Director;
use crate::vostok::clock::RealTime;
use crate::vostok::gun_cook::{self, CookId, Cooked, Gun};
use crate::vostok::log::{self, Piece::{Dec, Text}};
use crate::vostok::pickup::{self, GunPose};
use crate::vostok::world::{GameWorld, MatchId, Player};
use crate::vostok::{Context, Flow, GameCell, Lock, NoExit, Thread};

use super::placement::{self, View};

/// The only copy which can be requested is the local player's. Every other game follows
/// the existing ordered listing / replay path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Order {
    place: u8,
    build: Build,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Idle,
    Browsing(Build),
    /// A model has reached the scene. The camera keeps it in place until the selection changes.
    Showing(Build),
    /// The player already has control. Wait across frames for the query to complete.
    Preparing(Order, RealTime),
    /// Sent once. Keep the matching gun until the host's decision is played.
    Sent(Order, RealTime),
    Refused,
}

#[derive(Clone, Copy)]
enum Event {
    Look(Build),
    Drawn(Build),
    Take(Order, RealTime),
    Closed,
    Sent(RealTime),
    Answer(u8, Option<(DeskBuild, Build)>),
    Failed,
    Notified,
    Leave,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Keep,
    Hide,
    Release,
    Install(DeskBuild, Build),
}

impl Stage {
    fn step(self, event: Event) -> (Self, Action) {
        use Action::{Hide, Install, Keep, Release};
        use Stage::{Browsing, Idle, Preparing, Refused, Sent, Showing};
        match (self, event) {
            (_, Event::Leave) | (Browsing(_) | Showing(_), Event::Closed) | (Refused, Event::Notified) => (Idle, Release),
            (Showing(current), Event::Look(build)) if current == build => (self, Keep),
            (Idle | Browsing(_) | Showing(_), Event::Look(build)) => (Browsing(build), Keep),
            (Browsing(current), Event::Drawn(build)) if current == build => (Showing(build), Keep),
            (Idle | Browsing(_) | Showing(_), Event::Take(order, now)) => (Preparing(order, now), Hide),
            (Preparing(order, _), Event::Sent(now)) => (Sent(order, now), Keep),
            (Sent(order, _), Event::Answer(place, answer)) if place == order.place => match answer {
                Some((index, build)) if build == order.build => (Idle, Install(index, build)),
                Some(_) => (self, Keep), // a previous commit played during rollback
                None => (Refused, Release),
            },
            (Preparing(..) | Sent(..), Event::Failed) => (Refused, Release),
            (Browsing(_), Event::Failed) => (Idle, Release),
            _ => (self, Keep),
        }
    }

    fn target(self) -> Option<Build> {
        match self {
            Self::Browsing(build) | Self::Preparing(Order { build, .. }, _) => Some(build),
            Self::Idle | Self::Showing(_) | Self::Sent(..) | Self::Refused => None,
        }
    }
}

static STAGE: GameCell<Stage> = GameCell::new(Stage::Idle);
static VIEW: GameCell<View> = GameCell::new(View::DEFAULT);
static NEXT: GameCell<u16> = GameCell::new(0);

/// Only a prepared inventory can enter the simulation. A picture may share its models
/// with that inventory but never changes its item data, clips or ability to be installed.
struct Prepared {
    build: Build,
    gun: Gun,
}

struct Edit {
    build: Build,
    since: RealTime,
    draft: Draft,
}

struct CopyOf {
    of: MatchId,
    original: Prepared,
    original_shape: Option<Shape>,
    picture: Option<(Build, Picture)>,
    edit: Option<Edit>,
    /// Only after Take, when the chosen fittings differ from the original inventory.
    /// Keep the preview's resources warm while the exact playable copy is cooking.
    ordered: Option<Prepared>,
}

fn same_picture(a: Build, b: Build) -> bool {
    Build { round: b.round, ..a } == b
}

impl CopyOf {
    fn playable(&self) -> &Prepared {
        self.ordered.as_ref().unwrap_or(&self.original)
    }

    fn visual(&self) -> Build {
        self.picture.as_ref().map_or(self.original.build, |(build, _)| *build)
    }

    fn hide(&mut self, thread: &Thread) {
        self.edit = None;
        if let Some((_, picture)) = &self.picture {
            picture.hide(thread, &self.original.gun, None);
        }
        gun_cook::hide(thread, self.original.gun.id());
    }

    /// Keep drawing the previous fit until every new model and every locator is ready.
    /// One in-flight query per editor. If a click overtook it, carry useful models into
    /// the newest fit without showing a stale result.
    fn adjust(&mut self, thread: &Thread, build: Build) -> Option<()> {
        if same_picture(self.visual(), build) {
            self.edit = None;
            return Some(());
        }
        let gun = &self.original.gun;
        let now = RealTime::now(thread);
        let mut available = None;
        loop {
            let edit = match self.edit.take() {
                Some(edit) => edit,
                None => {
                    let before = available.as_ref().or_else(|| self.picture.as_ref().map(|(_, p)| p));
                    let draft = Draft::begin(thread, gun, super::assembly::plan(thread, build)?, before)?;
                    Edit { build, since: now, draft }
                }
            };
            if !edit.draft.ready(thread) {
                if now.since(edit.since) >= 3000 { return None; }
                self.edit = Some(edit);
                return Some(());
            }
            let finished = edit.draft.finish(thread);
            if !same_picture(edit.build, build) {
                available = finished.map(|(picture, _)| picture);
                continue;
            }
            let (picture, loaded) = finished?;
            if let Some((_, old)) = &self.picture {
                old.hide(thread, gun, Some(&picture));
            } else {
                gun_cook::hide(thread, gun.id());
            }
            log::line(&[Text("range desk: fitted gun "), Dec(u32::from(build.gun.get())),
                Text(", reused "), Dec((picture.count() - loaded) as u32), Text(" models, loaded "),
                Dec(loaded as u32), Text(" in "), Dec(now.since(edit.since)), Text(" ms")]);
            self.picture = Some((build, picture));
            return Some(());
        }
    }

    fn draw(&mut self, thread: &Thread, camera: &Director<'_>) -> Option<Build> {
        let at = |bounds| {
            let mut view = VIEW.get(thread);
            let transform = view.preview(bounds, camera.view(), camera.projection())?;
            VIEW.set(thread, view);
            Some(transform)
        };
        let gun = &self.original.gun;
        let drawn = if let Some((_, picture)) = &self.picture {
            picture.show(thread, gun, &at(picture.shape())?)
        } else {
            let model = match self.original_shape {
                Some(model) => model,
                None => *self.original_shape.insert(models::original(thread, gun, self.original.build.gun.get())?),
            };
            gun_cook::show(thread, gun.id(), WeaponSlot::First, PairReload::Swap, &at(model)?)
        };
        (drawn && self.edit.is_none()).then(|| self.visual())
    }
}

static COPY: Lock<Option<CopyOf>> = Lock::new(None);

fn current(thread: &Thread, build: Build) -> Option<CookId> {
    COPY.with(thread, |copy| {
        let ready = copy.as_ref()?.playable();
        (ready.build == build).then(|| ready.gun.id())
    })
}

fn remove(thread: &Thread) -> Option<CopyOf> {
    let mut copy = COPY.with(thread, Option::take);
    if let Some(copy) = &mut copy { copy.hide(thread); }
    copy
}

fn run(thread: &Thread, event: Event, player: Option<&Player<'_>>) {
    let (stage, action) = STAGE.get(thread).step(event);
    STAGE.set(thread, stage);
    match action {
        Action::Keep => {}
        Action::Hide => {
            if let Some(copy) = remove(thread) {
                COPY.with(thread, |slot| *slot = Some(copy));
            }
        }
        Action::Release => drop(remove(thread)),
        Action::Install(index, build) => {
            if let (Some(copy), Some(player)) = (remove(thread), player)
                && copy.playable().build == build && player.match_id() == Some(copy.of)
                && matches!(gun_cook::cooked(thread, copy.playable().gun.id()), Cooked::Made { .. })
            {
                let ready = copy.ordered.unwrap_or(copy.original);
                crate::weapon_pickup::desk_prepared(player, thread, index, ready.gun);
            }
        }
    }
}

fn change_view(thread: &Thread, change: impl FnOnce(&mut View)) {
    let mut view = VIEW.get(thread);
    change(&mut view);
    VIEW.set(thread, view);
}

pub fn preview(thread: &Thread, build: Build) {
    if !matches!(STAGE.get(thread), Stage::Showing(old) | Stage::Browsing(old) if old.gun == build.gun) {
        change_view(thread, View::reframe);
    }
    run(thread, Event::Look(build), None);
}

pub fn position(thread: &Thread, centre: u32) {
    change_view(thread, |view| view.position(centre));
}

pub fn turn(thread: &Thread, movement: &crate::vostok::desk_menu::BenchMove) {
    change_view(thread, |view| view.drag(movement));
}

pub fn zoom(thread: &Thread, ms: u32) {
    change_view(thread, |view| view.advance(ms));
}

pub fn take(thread: &Thread, place: u8, build: Build) {
    run(thread, Event::Take(Order { place, build }, RealTime::now(thread)), None);
}

pub fn closed(thread: &Thread) {
    run(thread, Event::Closed, None);
    VIEW.set(thread, View::DEFAULT);
}

pub fn answered(thread: &Thread, player: Option<&Player<'_>>, place: u8, answer: Option<(DeskBuild, Build)>) {
    run(thread, Event::Answer(place, answer), player);
}

pub fn offered(thread: &Thread) -> bool {
    matches!(STAGE.get(thread), Stage::Idle) && !crate::range_desk_menu::is_open(thread)
}

/// A refusal after the desk has closed belongs on the match HUD, once.
pub fn notify(thread: &Thread, movie: &crate::vostok::Movie<'_>) {
    if STAGE.get(thread) == Stage::Refused {
        // A missing HUD method must never leave the desk unavailable.
        run(thread, Event::Notified, None);
        movie.show_message(c"st_srp_desk_refused", 3000);
    }
}

fn start(thread: &Thread, player: &Player<'_>, build: Build) -> Result<Gun, &'static str> {
    let desk = super::dressed(&build)
        .filter(|desk| crate::range_bench::can_preview(thread, &build, desk.parts))
        .ok_or("unknown gun, round, module or part")?;
    gun_cook::start_desk(player, &desk).map_err(gun_cook::Refusal::text)
}

/// Finish the selected gun even if the player is already changing parts. A different
/// gun replaces it, a same-gun edit uses the model query. Only an unsupported or failed
/// fit falls back to cooking that whole preview. Never dispatch or wait on the input path.
fn prepare(thread: &Thread, player: &Player<'_>, of: MatchId, build: Build) {
    let mut previous = COPY.with(thread, Option::take);
    let next = if let Some(copy) = &mut previous
        && copy.of == of
    {
        let ready = copy.playable();
        match gun_cook::cooked(thread, ready.gun.id()) {
            Cooked::Cooking { .. } => Some(Ok(())),
            Cooked::Made { .. } if ready.build.gun == build.gun => {
                if matches!(STAGE.get(thread), Stage::Preparing(..)) {
                    Some(if ready.build == build {
                        Ok(())
                    } else {
                        start(thread, player, build).map(|gun| copy.ordered = Some(Prepared { build, gun }))
                    })
                } else {
                    copy.adjust(thread, build).map(Ok)
                }
            }
            Cooked::Failed { .. } | Cooked::Gone if ready.build == build => Some(Err("inventory query failed")),
            _ => None,
        }
    } else {
        None
    };
    let result = if let Some(result) = next {
        result
    } else {
        if let Some(mut copy) = previous.take() { copy.hide(thread); }
        start(thread, player, build).map(|gun| {
            previous = Some(CopyOf { of, original: Prepared { build, gun }, original_shape: None, picture: None, edit: None, ordered: None });
        })
    };
    COPY.with(thread, |slot| *slot = previous);
    if let Err(why) = result {
        log::refusal(thread, &[Text("range desk: cannot prepare gun "), Dec(u32::from(build.gun.get())), Text(": "), Text(why)]);
        run(thread, Event::Failed, None);
    }
}

/// game.tick, before sending a report. A busy transport simply gets another frame. Bound
/// a failed query or lost response as well, so the desk remains usable after a failure.
pub fn on_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let stage = STAGE.get(thread);
    let (Stage::Preparing(order, since) | Stage::Sent(order, since)) = stage else { return Flow::Continue };
    let now = RealTime::now(thread);
    if now.since(since) >= 8000 {
        log::refusal(thread, &[Text("range desk: timed out waiting for the gun or its approval")]);
        run(thread, Event::Failed, None);
        return Flow::Continue;
    }
    if matches!(stage, Stage::Sent(..)) {
        return Flow::Continue;
    }
    let Some(id) = current(thread, order.build) else { return Flow::Continue };
    if !matches!(gun_cook::cooked(thread, id), Cooked::Made { .. }) {
        return Flow::Continue;
    }
    let Some(connection) = crate::vostok::packet_recovery::Connection::at_game_tick(ctx) else { return Flow::Continue };
    let number = NEXT.get(thread);
    let request = srp_validate::desk_request::Request { number, build: order.build };
    if connection.tell(&srp_validate::report::Report::Desk(request)) {
        NEXT.set(thread, number.wrapping_add(1));
        run(thread, Event::Sent(now), None);
        log::line(&[Text("range desk: gun "), Dec(u32::from(order.build.gun.get())), Text(" ready, requested after "),
                    Dec(now.since(since)), Text(" ms of play (request "), Dec(u32::from(number)), Text(")")]);
    }
    Flow::Continue
}

/// camera.apply: both the original and the layered preview follow the same camera.
pub fn on_camera(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let stage = STAGE.get(thread);
    if let Stage::Browsing(build) | Stage::Showing(build) = stage
        && let Some(camera) = Director::at_apply(ctx)
        && let Some(drawn) = COPY.with(thread, |copy| {
            let copy = copy.as_mut()?;
            if copy.original.build.gun != build.gun { return None; }
            copy.draw(thread, &camera)
        })
        && same_picture(drawn, build)
        && matches!(stage, Stage::Browsing(_))
    {
        run(thread, Event::Drawn(build), None);
        log::line(&[Text("range desk: previewed gun "), Dec(u32::from(build.gun.get()))]);
    }
    Flow::Continue
}

/// Table decorations stay independent of the menu. They are never registered, collidable,
/// or offered by the pickup prompt. An individual missing model cannot disable the desk.
enum Display {
    Empty,
    Loading(Gun),
    Shown(Gun),
    Failed,
}

static DISPLAY: Lock<[Display; 2]> = Lock::new([Display::Empty, Display::Empty]);

impl Display {
    fn step(self, thread: &Thread, player: &Player<'_>, build: Build, pose: GunPose, front: bool) -> Self {
        match self {
            Self::Empty => match start(thread, player, build) {
                Ok(gun) => Self::Loading(gun),
                Err(why) => {
                    log::refusal(thread, &[Text("range desk: display gun not prepared: "), Text(why)]);
                    Self::Failed
                }
            },
            Self::Loading(gun) => {
                let id = gun.id();
                match gun_cook::cooked(thread, id) {
                    Cooked::Cooking { .. } => Self::Loading(gun),
                    Cooked::Made { .. } if pickup::gun_box(thread, id, WeaponSlot::First)
                        .and_then(|model| placement::across(pose, model, front))
                        .is_some_and(|at| gun_cook::show(thread, id, WeaponSlot::First, PairReload::Swap, &at)) => {
                        log::line(&[Text("range desk: displayed gun "), Dec(u32::from(build.gun.get()))]);
                        Self::Shown(gun)
                    }
                    _ => {
                        log::refusal(thread, &[Text("range desk: could not display gun "), Dec(u32::from(build.gun.get()))]);
                        Self::Failed
                    }
                }
            }
            Self::Shown(_) | Self::Failed => self,
        }
    }
}

/// The world's frame, outside the simulation. Never hold a patch lock across a scene or
/// inventory call, including destruction.
pub fn on_after_move(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if !super::running(thread) {
        return Flow::Continue;
    }
    let Some(place) = super::PLACE.get(thread) else { return Flow::Continue };
    let Some(player) = GameWorld::at_after_move(ctx).and_then(|world| world.network_client()?.local_player())
        .filter(|player| player.alive()) else { return Flow::Continue };
    let Some(of) = player.match_id() else { return Flow::Continue };
    if let Some(build) = STAGE.get(thread).target() {
        prepare(thread, &player, of, build);
    }
    if let Some(guns) = place.display {
        for (i, build) in guns.into_iter().enumerate() {
            let Some(state) = DISPLAY.with(thread, |display| {
                matches!(display[i], Display::Empty | Display::Loading(_))
                    .then(|| core::mem::replace(&mut display[i], Display::Empty))
            }) else { continue };
            let next = state.step(thread, &player, build, place.pose, i == 0);
            DISPLAY.with(thread, |display| display[i] = next);
        }
    }
    Flow::Continue
}

pub fn clear(thread: &Thread) {
    run(thread, Event::Leave, None);
    VIEW.set(thread, View::DEFAULT);
    for gun in DISPLAY.with(thread, |display| core::mem::replace(display, [Display::Empty, Display::Empty])) {
        if let Display::Shown(gun) = gun {
            gun_cook::hide(thread, gun.id());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use range_desk::{Item, Parts};

    fn build(n: u16) -> Build {
        Build { gun: Item::new(n).unwrap(), round: Item::new(7).unwrap(), parts: Parts(0),
                scope: None, muzzle: None, grip: None, second_sight: None }
    }

    #[test]
    fn a_quick_pick_while_an_earlier_preview_is_loading_prepares_only_the_pick() {
        let first = build(3);
        let last = build(15);
        let order = Order { place: 2, build: last };
        let now = RealTime::at(5);
        let (looking, _) = Stage::Idle.step(Event::Look(first));
        let (showing, _) = looking.step(Event::Drawn(first));
        assert_eq!(showing.target(), None);
        assert_eq!(showing.step(Event::Look(first)), (showing, Action::Keep));
        assert_eq!(showing.step(Event::Closed), (Stage::Idle, Action::Release));
        for before in [Stage::Idle, looking, showing] {
            let (waiting, hide) = before.step(Event::Take(order, now));
            assert_eq!(hide, Action::Hide);
            assert_eq!(waiting.target(), Some(last));
            for late in [Event::Drawn(first), Event::Look(first), Event::Closed] {
                assert_eq!(waiting.step(late), (waiting, Action::Keep));
            }
            assert_eq!(waiting.step(Event::Failed), (Stage::Refused, Action::Release));
            let (sent, _) = waiting.step(Event::Sent(now));
            assert_eq!(sent.target(), None);
            assert_eq!(sent.step(Event::Failed), (Stage::Refused, Action::Release));
        }
    }

    #[test]
    fn closing_after_take_preserves_only_the_order_until_its_own_commit() {
        let gun = build(3);
        let order = Order { place: 2, build: gun };
        let index = DeskBuild::new(0).unwrap();
        let now = RealTime::at(5);
        let (looking, _) = Stage::Idle.step(Event::Look(gun));
        assert_eq!(looking.step(Event::Closed), (Stage::Idle, Action::Release));
        let (preparing, action) = looking.step(Event::Take(order, now));
        assert_eq!(action, Action::Hide);
        assert_eq!(preparing.step(Event::Closed), (preparing, Action::Keep));
        let (sent, _) = preparing.step(Event::Sent(now));
        for other in [Event::Answer(3, None), Event::Answer(2, Some((index, build(15)))),
                      Event::Look(build(15)), Event::Take(order, now), Event::Closed] {
            assert_eq!(sent.step(other), (sent, Action::Keep));
        }
        assert_eq!(sent.step(Event::Answer(2, Some((index, gun)))), (Stage::Idle, Action::Install(index, gun)));
        assert_eq!(sent.step(Event::Answer(2, None)), (Stage::Refused, Action::Release));
        assert_eq!(Stage::Refused.step(Event::Notified), (Stage::Idle, Action::Release));
        for state in [looking, preparing, sent] {
            assert_eq!(state.step(Event::Leave), (Stage::Idle, Action::Release));
        }
    }
}
