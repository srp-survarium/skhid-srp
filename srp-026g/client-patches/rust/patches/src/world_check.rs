//! Patch 87: shared semantic validation before either native world load.
//! The existing framing parser and weapon-pickup preparation keep one owner.
//! Every refusal is logged (`log::refusal`: at most a line a second,
//! counting the ones between).
//!
//! A world's clip ids are bounded by this game's own animations registry
//! ([`world::Frame::clips_within`]), after patch 85 and patch 279 made and
//! registered the guns the world names (`weapon_pickup::before_world_load`:
//! an Arms Race world may name a ladder gun this game registers then).
#![forbid(unsafe_code)]

use srp_validate::carried::{Carried, Receiver};
use srp_validate::{world, Part, Reason, Refusal, MAX_PLAYERS};

use crate::vostok::breadcrumbs::{self, Crumb, Reading};
use crate::vostok::log::{refusal as log_refusal, Piece};
use crate::vostok::{Context, Flow, Thread, WorldCheckOnRawExit, WorldCheckOnUnpackedExit, WorldLoad};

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
    let hunt = crate::artefact_hunt::params(thread);
    let catch = crate::catch_battery::limits(thread);
    let desk = crate::range_desk::context(thread);
    let read = state.split_first_chunk::<4>().zip(game.as_ref()).and_then(|((time, body), game)| {
        let context = game.context(u32::from_le_bytes(*time), hunt.as_ref(), catch, desk);
        world::front_frame(body, context.places).ok().map(|frame| (frame, context))
    });
    f(read.as_ref().map(|(frame, context)| (frame, context)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure { NoTime, NoMatch, Invalid(Refusal), NoRegistry }

/// The world, and the replay it carries (patch 278) if it carries one.
type Sent<'s> = (world::Frame<'s>, Option<Carried<'s>>);

fn parse<'s>(state: &'s [u8], game: Option<Match>, hunt: Option<&artefact_hunt_rule::Params>,
             catch: Option<catch_battery_rule::Limits>, desk: world::Desk, receiver: Receiver) -> Result<Sent<'s>, Failure> {
    let (time, body) = state.split_first_chunk::<4>().ok_or(Failure::NoTime)?;
    let game = game.ok_or(Failure::NoMatch)?;
    let context = game.context(u32::from_le_bytes(*time), hunt, catch, desk);
    // A resync's world may carry its replay after the effects (patch 278,
    // `srp_validate::carried`): checked here with the world, fed by patch 278.
    let (frame, replay) = world::sent_frame(body, context.places, time.len(), receiver).map_err(Failure::Invalid)?;
    world::validate_frame(&frame, &context).map_err(Failure::Invalid)?;
    Ok((frame, replay))
}

pub fn verdict(state: &[u8], game: Option<Match>, hunt: Option<&artefact_hunt_rule::Params>,
               catch: Option<catch_battery_rule::Limits>, desk: world::Desk, receiver: Receiver) -> Result<(), Failure> {
    parse(state, game, hunt, catch, desk, receiver).map(|_| ())
}

pub fn on_unpacked(ctx: &mut Context<'_>) -> Flow<WorldCheckOnUnpackedExit> {
    if check(ctx.thread(), WorldLoad::at_unpacked(ctx)) { Flow::Continue }
    else { Flow::Exit(WorldCheckOnUnpackedExit::Refused) }
}
pub fn on_raw(ctx: &mut Context<'_>) -> Flow<WorldCheckOnRawExit> {
    if check(ctx.thread(), WorldLoad::at_raw(ctx)) { Flow::Continue }
    else { Flow::Exit(WorldCheckOnRawExit::Refused) }
}

/// A world the site could not read is refused before the native load. A world that parses is
/// loaded, patch 85's guns its records name made first
/// (`weapon_pickup::before_world_load`: outside any tick, before the load).
fn check(thread: &Thread, load: Option<WorldLoad<'_>>) -> bool {
    let Some(load) = load else {
        log_refusal(thread, &[Piece::Text("world_check: a world at a load with no readable state; not loaded")]);
        return false;
    };
    // Patch 171: a hunt's world is read with the rule's own parameters.
    let hunt = crate::artefact_hunt::params(thread);
    // Patch 270: Catch the Battery's with its rule's limits.
    let catch = crate::catch_battery::limits(thread);
    // The range desk: a shooting range's world carries its state.
    let desk = crate::range_desk::context(thread);
    let parsed = parse(load.state(), load.match_context(), hunt.as_ref(), catch, desk, load.receiver());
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
            if desk == world::Desk::Range && !range_desk_ready(&load, &frame, hunt.as_ref(), catch) {
                return false;
            }
            if !crate::weapon_pickup::before_world_load(&load, frame.native()) {
                return false;
            }
            // The clips it names index this game's registry, with the guns it
            // names registered now.
            let within = match frame.native().highest_clip() {
                None => Ok(()),
                Some(_) => load.registered_clips().ok_or(Failure::NoRegistry)
                    .and_then(|clips| frame.clips_within(clips).map_err(Failure::Invalid)),
            };
            if let Err(error) = within {
                let len = load.state().len();
                load.discard();
                log(thread, error, len);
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
            log(thread, error, len);
            false
        }
    }
}

/// A range world's desk read again with the context it was checked with, its builds made ready
/// before the load (`range_desk::before_world_load`). False: the world waits.
fn range_desk_ready(load: &WorldLoad<'_>, frame: &world::Frame<'_>, hunt: Option<&artefact_hunt_rule::Params>,
                    catch: Option<catch_battery_rule::Limits>) -> bool {
    let state = load.state();
    let (Some(time), Some(game)) = (state.first_chunk::<4>(), load.match_context()) else { return false };
    let context = game.context(u32::from_le_bytes(*time), hunt, catch, world::Desk::Range);
    match world::Rules::read(&frame.rules(), &context) {
        Ok(rules) => crate::range_desk::before_world_load(load, frame.native(), &rules),
        Err(_) => false,
    }
}

fn log(thread: &Thread, error: Failure, len: usize) {
    let (part, offset, slot) = match error {
        Failure::NoTime => ("missing time", 0, None),
        Failure::NoMatch => ("unknown match rules", 0, None),
        Failure::NoRegistry => ("no numbered animation registry", 0, None),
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
    log_refusal(thread, &[Piece::Text("world_check: a world refused, "), Piece::Text(part),
           Piece::Text(if slot.is_some() { " " } else { "" }),
           slot.map_or(Piece::Text(""), |slot| Piece::Dec(u32::from(slot))),
           Piece::Text(" at "), Piece::Hex(offset as u32),
           clip[0], clip[1], clip[2], clip[3], clip[4],
           Piece::Text(" ("), Piece::Dec(len as u32), Piece::Text(" bytes); not loaded, a new one requested")]);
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
        assert_eq!(verdict(&[1,2,3], game, None, None, world::Desk::Off, PLAYING), Err(Failure::NoTime));
        assert_eq!(verdict(&[0;20], None, None, None, world::Desk::Off, PLAYING), Err(Failure::NoMatch));
        assert!(matches!(verdict(&[0;20], game, None, None, world::Desk::Off, PLAYING), Err(Failure::Invalid(_))));
    }
}
