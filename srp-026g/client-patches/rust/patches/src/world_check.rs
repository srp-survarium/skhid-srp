//! Patch 87: shared semantic validation before every world of another game
//! is loaded: the 0xE8's two loads and a replay's key frame.
//! What the check holds of a world is the format's (`srp-validate`), and that
//! the parts of the match's state that are Rust's read of it: it asks their
//! reader (`vostok::match_host`), so a world that passes is one the match reads.
//! The existing framing parser and weapon-pickup preparation keep one owner.
//! Every refusal is logged (`log::refusal`: at most a line a second,
//! counting the ones between).
//!
//! A world's clip ids are bounded by this game's own animations registry
//! ([`world::Frame::clips_within`]), after patch 85 and patch 279 made and
//! registered the guns the world names (`weapon_pickup::before_world_load`:
//! an Arms Race world may name a ladder gun this game registers then).
#![forbid(unsafe_code)]

use match_state::error::{DecodeError, DecodeFault};
use srp_validate::carried::{Carried, Receiver};
use srp_validate::{world, Part, Reason, Refusal, MAX_PLAYERS};

use crate::vostok::breadcrumbs::{self, Crumb, Reading};
use crate::vostok::log::{refusal as log_refusal, Piece};
use crate::vostok::{world_state, Context, Flow, KeyFrame, Thread, WorldCheckOnKeyFrameExit, WorldCheckOnRawExit,
    WorldCheckOnUnpackedExit, WorldLoad};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Match {
    pub game_mode: u8,
    pub batteries: usize,
    pub respawn_points: usize,
    /// Of them, the team-2 group's (a free-for-all's spawn history indexes it).
    pub team_2_points: usize,
    /// What each place has in this game: the kits it has a player for, and how many items its profile has. A state's
    /// head is as long as that says; a place without a player has no state a game could load.
    pub profiles: [world::Profile; MAX_PLAYERS],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Rule {
    Mode { game_mode: u8, batteries: usize },
    Respawn { points: usize, team_2: usize },
    Other,
}

impl Match {
    /// A match has one respawn rule and at most one rule of its mode: with
    /// none it is a free-for-all (mode 8: the time, respawn and kd rules
    /// alone, ffa.md), whose world has no rule between the respawn points
    /// and the kd stats, but patch 142's spawn history.
    pub(crate) fn of(rules: impl IntoIterator<Item = Rule>, profiles: [world::Profile; MAX_PLAYERS]) -> Option<Self> {
        let (mut mode, mut respawn) = (None, None);
        for rule in rules {
            match rule {
                Rule::Mode { game_mode, batteries } => {
                    if mode.replace((game_mode, batteries)).is_some() { return None; }
                }
                Rule::Respawn { points, team_2 } => {
                    if respawn.replace((points, team_2)).is_some() { return None; }
                }
                Rule::Other => {}
            }
        }
        let (game_mode, batteries) = mode.unwrap_or((srp_validate::mode::FREE_FOR_ALL, 0));
        let (respawn_points, team_2_points) = respawn?;
        Some(Self { game_mode, batteries, respawn_points, team_2_points, profiles })
    }

    /// The world check's context: a mode-13 world takes the hunt's own
    /// parameters (none: refused as `NoArtefactHuntParams`), a mode-19 world
    /// its rule's own limits (none: `NoCatchTheBatteryLimits`).
    fn context<'a>(&'a self, time: u32, artefact_hunt: Option<&'a artefact_hunt_rule::Params>,
                   catch_the_battery: Option<catch_battery_rule::Limits>, desk: world::Desk) -> world::Context<'a> {
        let artefact_hunt = artefact_hunt.filter(|_| self.game_mode == srp_validate::mode::ARTEFACT_HUNT);
        let catch_the_battery = catch_the_battery.filter(|_| self.game_mode == srp_validate::mode::CATCH_THE_BATTERY);
        world::Context {
            time, places: MAX_PLAYERS, game_mode: self.game_mode,
            batteries: self.batteries, respawn_points: Some(self.respawn_points),
            team_2_points: Some(self.team_2_points),
            // The places' profiles are this game's own: a state's head is read with its place's, by the check and by
            // who reads the heads into the match's state, so what passes the one is read by the other.
            // The native per-item bounds remain at their readers (patch 115).
            // Do not guess swapped inventory or authored map objects.
            profiles: Some(&self.profiles), artefacts: None, objects: None, inventory: None, dict_ids: None,
            artefact_hunt, catch_the_battery,
            // A shooting range's, as its options say (the range desk).
            desk,
            // The game's own registry bounds the clip ids, once the world's
            // guns are registered (`check`).
            clips: None,
        }
    }
}

/// A world of this game's match read with the check's context, by who reads a part of it into the match's state
/// (`vostok::match_host`, at `world_load.read`): the world `state` (its time, then its body) as the format frames it, and
/// the context of [`Match::context`], the one place a context is made. A part whose reader needs more of the match than
/// the check does (the profiles and kits for the players' parts, the map's objects for theirs) adds it there, for both.
/// `None` is handed for a world that does not frame, or a match whose rules are not known.
pub fn read_with<R>(thread: &Thread, game: Option<Match>, state: &[u8], f: impl FnOnce(Option<(&world::Frame<'_>, &world::Context<'_>)>) -> R) -> R {
    let rules = Rules::of(thread);
    let read = state.split_first_chunk::<4>().zip(game.as_ref()).and_then(|((time, body), game)| {
        let context = rules.context(game, u32::from_le_bytes(*time));
        world::front_frame(body, context.places).ok().map(|frame| (frame, context))
    });
    f(read.as_ref().map(|(frame, context)| (frame, context)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    NoTime,
    NoMatch,
    Invalid(Refusal),
    /// The match's state cannot be read of it.
    Unread(DecodeError),
    NoRegistry,
}

/// The world, and the replay it carries (patch 278) if it carries one.
type Sent<'s> = (world::Frame<'s>, Option<Carried<'s>>);

/// Where a world came from, and so what may stand behind it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Came {
    /// A 0xE8, to this receiver. A resync's may carry its replay after the
    /// effects (patch 278, `srp_validate::carried`): checked here with the
    /// world, fed by patch 278.
    Sent(Receiver),
    /// A replay's key frame: the world alone.
    KeyFrame,
}

/// What of this game a world is checked with, besides its match.
struct Rules {
    hunt: Option<artefact_hunt_rule::Params>,
    catch: Option<catch_battery_rule::Limits>,
    desk: world::Desk,
}

impl Rules {
    fn of(thread: &Thread) -> Self {
        Self {
            // Patch 171: a hunt's world is read with the rule's own parameters.
            hunt: crate::artefact_hunt::params(thread),
            // Patch 270: Catch the Battery's with its rule's limits.
            catch: crate::catch_battery::limits(thread),
            // The range desk: a shooting range's world carries its state.
            desk: crate::range_desk::context(thread),
        }
    }

    fn context<'a>(&'a self, game: &'a Match, time: u32) -> world::Context<'a> {
        game.context(time, self.hunt.as_ref(), self.catch, self.desk)
    }
}

/// The one check of a world: as the format, then `reads`, the reader the match's state is read of it with.
fn parse<'s>(
    state: &'s [u8],
    came: Came,
    game: Option<Match>,
    rules: &Rules,
    reads: impl FnOnce(&world::Frame<'_>, &world::Context<'_>) -> Result<(), DecodeError>,
) -> Result<Sent<'s>, Failure> {
    let (time, body) = state.split_first_chunk::<4>().ok_or(Failure::NoTime)?;
    let game = game.ok_or(Failure::NoMatch)?;
    let context = rules.context(&game, u32::from_le_bytes(*time));
    let (frame, replay) = match came {
        Came::Sent(receiver) => world::sent_frame(body, context.places, time.len(), receiver),
        Came::KeyFrame => world::frame(body, context.places).map(|frame| (frame, None)),
    }
    .map_err(Failure::Invalid)?;
    world::validate_frame(&frame, &context).map_err(Failure::Invalid)?;
    reads(&frame, &context).map_err(Failure::Unread)?;
    Ok((frame, replay))
}

/// The clips a world names are of this game's registry as it is now.
fn clips_within(frame: &world::Frame<'_>, registered: impl FnOnce() -> Option<world::Clips>) -> Result<(), Failure> {
    if frame.native().highest_clip().is_none() {
        return Ok(());
    }
    frame.clips_within(registered().ok_or(Failure::NoRegistry)?).map_err(Failure::Invalid)
}

pub fn on_unpacked(ctx: &mut Context<'_>) -> Flow<WorldCheckOnUnpackedExit> {
    if check(ctx.thread(), WorldLoad::at_unpacked(ctx)) { Flow::Continue }
    else { Flow::Exit(WorldCheckOnUnpackedExit::Refused) }
}
pub fn on_raw(ctx: &mut Context<'_>) -> Flow<WorldCheckOnRawExit> {
    if check(ctx.thread(), WorldLoad::at_raw(ctx)) { Flow::Continue }
    else { Flow::Exit(WorldCheckOnRawExit::Refused) }
}

/// The key frame a replay seeks to (`game::replay_seek_to` 0x1EE2E0). One that does not pass is not loaded, and the seek
/// ends as it does for a time the replay has no key frame for (0x1EE302): the replay stays where it is.
pub fn on_key_frame(ctx: &mut Context<'_>) -> Flow<WorldCheckOnKeyFrameExit> {
    let thread = ctx.thread();
    let key = KeyFrame::at(ctx);
    let rules = Rules::of(thread);
    let read = |frame: &world::Frame<'_>, context: &world::Context<'_>| world_state::reads(thread, frame, context);
    let checked = parse(key.state(), Came::KeyFrame, key.match_context(), &rules, read).and_then(|(frame, _)| {
        // A ladder's guns and a desk's are registered with their clips where the load first meets one.
        let whole = crate::free_for_all::ladder(thread).is_none() && rules.desk == world::Desk::Off;
        if whole { clips_within(&frame, || key.registered_clips()) } else { Ok(()) }
    });
    match checked {
        Ok(()) => Flow::Continue,
        Err(error) => {
            log(thread, error, key.state().len(), "the key frame of a replay", "not loaded");
            Flow::Exit(WorldCheckOnKeyFrameExit::Refused)
        }
    }
}

/// A world the site could not read is refused before the native load. A world that parses is
/// loaded, patch 85's guns its records name made first
/// (`weapon_pickup::before_world_load`: outside any tick, before the load).
fn check(thread: &Thread, load: Option<WorldLoad<'_>>) -> bool {
    let Some(load) = load else {
        log_refusal(thread, &[Piece::Text("world_check: a world at a load with no readable state; not loaded")]);
        return false;
    };
    let rules = Rules::of(thread);
    let read = |frame: &world::Frame<'_>, context: &world::Context<'_>| world_state::reads(thread, frame, context);
    let parsed = parse(load.state(), Came::Sent(load.receiver()), load.match_context(), &rules, read);
    let state = load.state();
    breadcrumbs::record(load.thread(), Crumb::World {
        time: state.get(..4).map_or(0, |t| u32::from_le_bytes([t[0], t[1], t[2], t[3]])),
        bytes: state.len() as u32,
        packed: load.packed(),
        local: load.network_client().local_profile(),
        loaded: parsed.is_ok(),
    });
    breadcrumbs::reading(load.thread(), Reading::World);
    match parsed {
        Ok((frame, replay)) => {
            // The range desk's builds first: the picks below name them.
            if rules.desk == world::Desk::Range && !range_desk_ready(&load, &frame, &rules) {
                return false;
            }
            if !crate::weapon_pickup::before_world_load(&load, frame.native()) {
                return false;
            }
            // The clips it names index this game's registry, with the guns it
            // names registered now.
            if let Err(error) = clips_within(&frame, || load.registered_clips()) {
                let len = load.state().len();
                load.discard();
                log(thread, error, len, SENT, AGAIN);
                return false;
            }
            // Patch 278: the replay the world carries, before its load.
            if let Some(replay) = replay {
                crate::world_replay::feed(&load, 4 + frame.body().len(), replay);
            }
            true
        }
        Err(error) => {
            let len = load.state().len();
            load.discard();
            log(thread, error, len, SENT, AGAIN);
            false
        }
    }
}

/// A range world's desk read again with the context it was checked with, its builds made ready
/// before the load (`range_desk::before_world_load`). False: the world waits.
fn range_desk_ready(load: &WorldLoad<'_>, frame: &world::Frame<'_>, rules: &Rules) -> bool {
    let state = load.state();
    let (Some(time), Some(game)) = (state.first_chunk::<4>(), load.match_context()) else { return false };
    let context = rules.context(&game, u32::from_le_bytes(*time));
    match world::Rules::read(&frame.rules(), &context) {
        Ok(rules) => crate::range_desk::before_world_load(load, frame.native(), &rules),
        Err(_) => false,
    }
}

/// What a refused world was, and what comes of it: a 0xE8's.
const SENT: &str = "a world";
const AGAIN: &str = "not loaded, a new one requested";

fn log(thread: &Thread, error: Failure, len: usize, what: &'static str, then: &'static str) {
    let (part, offset, slot) = match error {
        Failure::NoTime => ("missing time", 0, None),
        Failure::NoMatch => ("unknown match rules", 0, None),
        Failure::NoRegistry => ("no numbered animation registry", 0, None),
        // the table that is too small for it, or the part whose reader has no row for it
        Failure::Unread(DecodeError { fault: DecodeFault::Full(full), .. }) => (full.table, 0, None),
        Failure::Unread(_) => ("unread by the match's state", 0, None),
        Failure::Invalid(refusal) => (
            refusal.part.name().trim_end_matches('\0'), refusal.offset,
            if let Part::Player(place) = refusal.part { Some(place) } else { None }),
    };
    // A clip past the registry: its id and the pairs this game has.
    let none = Piece::Text("");
    let clip = match error {
        Failure::Invalid(Refusal { reason: Reason::ClipPastRegistry { id, clips }, .. }) => [
            Piece::Text(": clip id "), Piece::Dec(u32::from(id)),
            Piece::Text(", past this game's "), Piece::Dec(clips as u32), Piece::Text(" registered pairs")],
        _ => [none, none, none, none, none],
    };
    log_refusal(thread, &[Piece::Text("world_check: "), Piece::Text(what), Piece::Text(" refused, "), Piece::Text(part),
           Piece::Text(if slot.is_some() { " " } else { "" }),
           slot.map_or(Piece::Text(""), |slot| Piece::Dec(u32::from(slot))),
           Piece::Text(" at "), Piece::Hex(offset as u32),
           clip[0], clip[1], clip[2], clip[3], clip[4],
           Piece::Text(" ("), Piece::Dec(len as u32), Piece::Text(" bytes); "), Piece::Text(then)]);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_match_has_one_respawn_rule_and_at_most_one_mode_rule() {
        let mode = Rule::Mode { game_mode: 4, batteries: 0 };
        let respawn = Rule::Respawn { points: 3, team_2: 1 };
        let profiles = [world::Profile::default(); MAX_PLAYERS];
        assert_eq!(Match::of([mode, Rule::Other, respawn], profiles), Some(Match {
            game_mode: 4, batteries: 0, respawn_points: 3, team_2_points: 1, profiles,
        }));
        // A free-for-all's rules: the time's, the respawn's and the kd's.
        assert_eq!(Match::of([Rule::Other, respawn, Rule::Other], profiles), Some(Match {
            game_mode: srp_validate::mode::FREE_FOR_ALL, batteries: 0, respawn_points: 3, team_2_points: 1, profiles,
        }));
        for rules in [vec![], vec![mode], vec![mode,mode,respawn],
                      vec![mode,respawn,respawn], vec![respawn,respawn]] { assert_eq!(Match::of(rules, profiles), None); }
    }
    #[test]
    fn missing_time_match_and_incomplete_sections_are_refused() {
        const PLAYING: Receiver = Receiver::Playing { local: 0 };
        let profiles = [world::Profile::default(); MAX_PLAYERS];
        let game = Some(Match { game_mode: 4, batteries: 0, respawn_points: 3, team_2_points: 0, profiles });
        let rules = Rules { hunt: None, catch: None, desk: world::Desk::Off };
        for came in [Came::Sent(PLAYING), Came::KeyFrame] {
            let verdict = |state: &[u8], game| parse(state, came, game, &rules, |_, _| Ok(())).map(drop);
            assert_eq!(verdict(&[1,2,3], game), Err(Failure::NoTime));
            assert_eq!(verdict(&[0;20], None), Err(Failure::NoMatch));
            assert!(matches!(verdict(&[0;20], game), Err(Failure::Invalid(_))));
        }
    }
}
