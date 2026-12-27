//! Patch 606: how a calm man of a mission stands and walks (docs/notes/calm_walk.md).
//!
//! The mission's rule says who is calm. While he stands or walks forward with his sights down, the
//! game's own pick of his clips takes them from the calm list instead of his weapon's: he stands,
//! sets off, walks, stops, or jogs if the rule says so (the crate calm-walk says which). Where he would stand
//! he plays the motion that the rule has him play, from the list of motions. Crouched in place he plays a
//! motion for a crouched man the same way. With his sights up, firing, sprinting or going another way he
//! moves as any man.
//!
//! A man in bulky armour plays the twin of a clip that has one (`mission_rule::twins`).
//!
//! What he plays now is read from his own tree of clips, which is part of the world; all that is kept
//! here is which of a clip and its twin each man was given as it began. The game picks again only when something of the man changes; a clip of a moment that
//! comes to its end, and the rule's word, are such a change too.
#![forbid(unsafe_code)]

use calm_walk::{Clip, Doing, GIVES_WAY_MS, Pick, Plays, next, outdated, unarmed};
use ::mission_rule::twins::{self, Chosen};
use ::mission_rule::{CalmPace, ClipSlot, PLACES, Place, Playing};
use calm_hold::slung::Depth;
use weapon_modules::DictId;

use crate::vostok::calm_walk::{Picked, Request, Ticked};
use crate::vostok::types::GameTime;
use crate::vostok::{Context, Flow, Lock, NoExit, Thread};
use crate::{calm_clips, mission_rule, mission_slung};

/// What each man was given to wear for the clip that he plays: for the work of his hands and for his motion. Each is
/// kept by itself, for both can be his at once and neither choice is to be made anew at every tick.
static WORN: Lock<[[Option<Chosen>; 2]; PLACES as usize]> = Lock::new([[None; 2]; PLACES as usize]);

/// Last crouched motion played by each unarmed man inside a scene, held across clip gaps so he never falls back to
/// Survarium's default crouched rifle-holding pose.
static LAST_CROUCH_MOTION: Lock<[Option<ClipSlot>; PLACES as usize]> = Lock::new([None; PLACES as usize]);

/// Which of the two a clip is of.
#[derive(Clone, Copy)]
enum Of {
    Job,
    Motion,
}

/// The picked clips of a man who stands.
pub fn on_stand_clips(ctx: &mut Context<'_>) -> Flow<NoExit> {
    picked(Picked::standing(ctx));
    Flow::Continue
}

/// The picked clips of a man who crouches in place.
pub fn on_crouch_clips(ctx: &mut Context<'_>) -> Flow<NoExit> {
    picked(Picked::crouching(ctx));
    Flow::Continue
}

/// The picked clips of a man who walks.
pub fn on_run_clips(ctx: &mut Context<'_>) -> Flow<NoExit> {
    picked(Picked::walking(ctx));
    Flow::Continue
}

fn picked(picked: Option<Picked<'_>>) {
    let Some(picked) = picked else { return };
    let thread = picked.thread();
    let Some(lists) = calm_clips::lists(thread, picked.gun()) else { return };
    let man = Man { place: picked.place(), torso: picked.torso() };
    // The work of his hands is his whether he is calm or not.
    if let Some(job) = job(thread, man, picked.time(), picked.doing()) {
        picked.take(lists, Pick::Motion(job));
        return;
    }
    let (doing, pace, motion) = goes_by(thread, man, picked.time(), picked.doing());
    if pace.is_some()
        && let Some(pick) = next(doing, picked.plays(doing, lists, motion), motion)
    {
        picked.take(lists, pick);
    }
}

/// What the man who does `keys` goes by: what he does at his pace, the pace if he is calm, and the clip of the motion
/// that he is to play. One with no gun stands at rest (`calm_walk::unarmed`).
fn goes_by(thread: &Thread, man: Man, now: GameTime, keys: Doing) -> (Doing, Option<CalmPace>, Option<ClipSlot>) {
    let pace = mission_rule::calm(thread, man.place);
    let rest = ::mission_rule::rest_clip().filter(|_| mission_rule::unarmed(thread, man.place));
    let doing = keys.at(pace);
    let (pace, motion) = unarmed(doing, pace, motion(thread, man, now, keys), rest);
    let in_scene = crate::mission_scene::is_on(thread);
    let pace = if doing == Doing::Crouches && motion.is_some() && in_scene && mission_rule::unarmed(thread, man.place) {
        pace.or(Some(CalmPace::Walk))
    } else {
        pace
    };
    // Inside an active scene (camera or black fade), let explicit scene motions override Stop/Start immediately
    // without changing ambient guards' foot-planting Stop transitions.
    let doing = if doing == Doing::Stands && motion.is_some() && in_scene {
        Doing::Halts
    } else {
        doing
    };
    (doing, pace, motion)
}

/// Lead time for picking the next clip before the current one ends. Inside an active scene we keep exact clip ends
/// (`0 ms`) so one-shot acts and hand suppression never drop 400 ms early and expose a fallback weapon pose.
fn ahead_ms(thread: &Thread) -> u32 {
    if crate::mission_scene::is_on(thread) { 0 } else { GIVES_WAY_MS }
}

/// What a man at `place` is to play of his motion at the tick `now`, whatever he does meanwhile: a clip that ends
/// gives way before it is over (except inside a scene, where exact ends hold).
pub(crate) fn motion_in_time(thread: &Thread, place: Place, now: GameTime) -> Option<Playing> {
    mission_rule::motion(thread, place, now, ahead_ms(thread))
}

/// What a man at `place` is to be at, at the tick `now`: the work of his hands, or else his motion.
pub(crate) fn act_in_time(thread: &Thread, place: Place, now: GameTime) -> Option<Playing> {
    mission_rule::job(thread, place, GameTime(now.0.wrapping_add(ahead_ms(thread)))).or_else(|| motion_in_time(thread, place, now))
}

/// Whose clip is picked, and what he wears: that decides between a clip and its twin.
#[derive(Clone, Copy)]
struct Man {
    place: Place,
    torso: Option<DictId>,
}

/// The clip of the work of his hands that a man who does `doing` is to play: in place, standing or crouched.
fn job(thread: &Thread, man: Man, now: GameTime, doing: Doing) -> Option<ClipSlot> {
    let in_place = matches!(doing, Doing::Stands | Doing::Halts | Doing::Crouches);
    let job = mission_rule::job(thread, man.place, GameTime(now.0.wrapping_add(ahead_ms(thread))));
    let matched = job.filter(|_| in_place);
    let slot = matched.map(|playing| worn(thread, man, Of::Job, playing));
    if let (Some(playing), Some(clip)) = (matched, slot) {
        let at = usize::from(man.place.get());
        if doing == Doing::Crouches && playing.during == ::mission_rule::During::Crouches {
            LAST_CROUCH_MOTION.with(thread, |kept| kept[at] = Some(clip));
        } else if playing.during == ::mission_rule::During::Stands {
            LAST_CROUCH_MOTION.with(thread, |kept| kept[at] = None);
        }
    }
    slot
}

/// The clip of the motion that a man who does `doing` is to play.
fn motion(thread: &Thread, man: Man, now: GameTime, doing: Doing) -> Option<ClipSlot> {
    let in_scene = crate::mission_scene::is_on(thread);
    let is_unarmed = mission_rule::unarmed(thread, man.place);
    let active = motion_in_time(thread, man.place, now);
    let matched = active.filter(|motion| {
        motion.during == doing.during()
            || (in_scene && is_unarmed && doing.during() == ::mission_rule::During::Stands && motion.during == ::mission_rule::During::Crouches)
    });
    let slot = matched.map(|motion| worn(thread, man, Of::Motion, motion));
    let at = usize::from(man.place.get());
    if doing == Doing::Crouches {
        if let Some(clip) = slot {
            LAST_CROUCH_MOTION.with(thread, |kept| kept[at] = Some(clip));
        } else if in_scene && is_unarmed {
            return LAST_CROUCH_MOTION.with(thread, |kept| kept[at]);
        }
    } else if !in_scene || !is_unarmed || active.is_some_and(|motion| motion.during == ::mission_rule::During::Stands) {
        LAST_CROUCH_MOTION.with(thread, |kept| kept[at] = None);
    }
    slot
}

/// The clip that the ticked man plays for his motion `playing`: what his tree is to be asked for.
pub(crate) fn worn_motion(thread: &Thread, ticked: &Ticked, playing: Playing) -> ClipSlot {
    worn(thread, Man { place: ticked.place(), torso: ticked.torso(thread) }, Of::Motion, playing)
}

/// The clip that this man plays for `playing`: its twin if he is in bulky armour and the list has one
/// (`mission_rule::twins`). Chosen as the clip starts.
fn worn(thread: &Thread, man: Man, of: Of, playing: Playing) -> ClipSlot {
    // a piece that no skin was made of is unknown: the plain clip
    let depth = man.torso.and_then(|piece| mission_slung::needs(thread, piece));
    WORN.with(thread, |kept| {
        let kept = &mut kept[usize::from(man.place.get())][of as usize];
        twins::worn(kept, playing.clip, playing.since, || depth.is_some_and(Depth::is_bulky))
    })
}

/// What a match before this one chose.
pub(crate) fn forget_worn(thread: &Thread) {
    WORN.with(thread, |kept| *kept = [[None; 2]; PLACES as usize]);
    LAST_CROUCH_MOTION.with(thread, |kept| *kept = [None; PLACES as usize]);
}

/// A standing man's request: the stop, and the walk that goes on to it, play as walking clips though
/// his keys are up.
pub fn on_stand_request(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let kinds = calm_clips::every_kind(ctx.thread());
    if let Some(request) = kinds.and_then(|kinds| Request::standing(ctx, kinds.map(|lists| lists.calm)))
        && matches!(request.clip(), Clip::Stop | Clip::Walk)
    {
        request.play_as_a_walk();
    }
    Flow::Continue
}

/// A walking man's request: the start begins with its first step. (The game begins its forward clips
/// with their second.)
pub fn on_run_request(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let kinds = calm_clips::every_kind(ctx.thread());
    if let Some(request) = kinds.and_then(|kinds| Request::walking(ctx, kinds.map(|lists| lists.calm)))
        && request.clip() == Clip::Start
    {
        request.begin_with_the_first_step();
    }
    Flow::Continue
}

/// A player's tick before his animations.
pub fn on_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if let Some(ticked) = Ticked::at(ctx)
        && let Some(lists) = calm_clips::lists(thread, ticked.gun())
    {
        let man = Man { place: ticked.place(), torso: ticked.torso(thread) };
        if let Some(job) = job(thread, man, ticked.time(), ticked.doing()) {
            if ticked.plays(ticked.doing(), lists, Some(job)) != Plays::Motion(job) {
                ticked.pick_again();
            }
            return Flow::Continue;
        }
        let (doing, pace, motion) = goes_by(thread, man, ticked.time(), ticked.doing());
        if outdated(pace.is_some(), doing, ticked.plays(doing, lists, motion), motion) {
            ticked.pick_again();
        }
    }
    Flow::Continue
}
