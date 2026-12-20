//! The shooting range's weapon desk on the server (`docs/notes/shooting-range-desk.md`, 2.4): a
//! player's request (client report kind 9, `srp_validate::desk_request`) checked by the lobby's own
//! rule for a range build, then its commit made: profile-input relays of the picker's place to every
//! game, the picker's own too, at ticks this server chooses. Values the server makes are final, so
//! no game plays a commit it later takes back; the match's desk state is mirrored here by the one
//! step every game plays (`range_desk::State::step`).

use std::time::Instant;

use range_desk::{Build, Commit, Place, Played, State, Value};
use srp_validate::desk_request::Request;
use survarium::v026g::match_msgs::tick_byte;
use survarium::v026g::{animation_registry, shooting_range, weapon_modules::Modules};

use super::{Game, Recipients, Relayed, world_validation};

/// How far past the match clock a commit's first value is for: every game must have its relay
/// before it plays that tick (a relay that comes 500 ms or more behind a game's clock is moved by
/// it, `change_input` 0x1FAD1E), and a tick is not final for 250 ms.
const LEAD_MS: u32 = 300;
/// A commit's values go one a wire tick: the place's tick takes the newest of a tick.
const VALUE_MS: u32 = survarium::v026g::match_msgs::TICK_MS;

/// A range match's desk as its games will have it.
pub(super) struct Desk {
    /// What every game's world holds of the desk once the commits made so far are played.
    state: State,
    /// The first time a next commit may take: commits never overlap, so builds are listed in the
    /// order they were committed, here and in every game.
    free_from: u32,
    /// Each place's last request number: a copy resent until acked has the same.
    heard: [Option<u16>; range_desk::PLACES as usize],
}

impl Desk {
    /// The desk of a match on `map`: a range map's only (its options' tag 13).
    pub(super) fn of(map: &survarium::v026g::maps::MapMode) -> Option<Desk> {
        map.is_range().then_some(Desk { state: State::EMPTY, free_from: 0, heard: [None; range_desk::PLACES as usize] })
    }

    /// The listed builds, in their order.
    pub(super) fn builds(&self) -> Vec<Build> {
        self.state.builds().map(|(_, build)| build).collect()
    }
}

impl Game {
    /// A place's desk request (`accept_report`): its commit, or the refusal's one value, relayed to
    /// every game at the next free ticks.
    pub(super) fn desk_request(&mut self, index: usize, request: Request, now: Instant) {
        let id = self.id;
        let Some(mut desk) = self.desk.take() else {
            log::warn!("Match {id:#x}: player {index} asked the weapon desk for a build outside a shooting range: refused");
            return;
        };
        let place = u8::try_from(index).ok().and_then(Place::new);
        let fresh = desk.heard.get(index).is_some_and(|heard| *heard != Some(request.number));
        if let (Some(place), true) = (place, fresh) {
            desk.heard[index] = Some(request.number);
            let values: Vec<Value> = match self.desk_commit(&desk.state, request.build) {
                Ok(commit) => {
                    log::info!("Match {id:#x}: player {index}'s desk build {:?}: {commit:?}", request.build);
                    commit.values().collect()
                }
                Err(why) => {
                    log::warn!("Match {id:#x}: player {index}'s desk build {:?} refused: {why}", request.build);
                    vec![Value::Refused]
                }
            };
            let first = (self.clock(now) + LEAD_MS).max(desk.free_from).div_ceil(VALUE_MS) * VALUE_MS;
            let mut time = first;
            for value in values {
                // Never on a tick of the place's own profile input: a game keeps one value a place a
                // tick (0x1FBFC2), and would keep another than the others do.
                while self.inputs.iter().any(|&(at, of, what)| at == time && of == index && matches!(what, Relayed::Profile { .. })) {
                    time += VALUE_MS;
                }
                if let Played::Fault(fault) = desk.state.step(place, value) {
                    // The commit was made from this state: a fault is this server's own.
                    panic!("match {id:#x}: the desk's own commit played a fault at place {index}: {fault:?}");
                }
                let what = Relayed::Profile { tick: tick_byte(time), value: value.byte() };
                self.relay_to(index, &what, time, now, Recipients::Everyone);
                self.inputs.push((time, index, what));
                time += VALUE_MS;
            }
            desk.free_from = time;
        }
        self.desk = Some(desk);
    }

    /// What the server commits for `build` at the desk now: the lobby's rule for a range build
    /// (`shooting_range::desk_fits`), room among the match's 32 builds, and room in the match's
    /// animations registry for its gun (2048 pairs, `animation_registry::POOL`).
    fn desk_commit(&self, state: &State, build: Build) -> Result<Commit, &'static str> {
        shooting_range::desk_fits(&build, Modules::shared())?;
        let commit = state.commit_for(build).ok_or("the match's 32 builds are listed")?;
        if let Commit::New(build) = commit {
            let listed: Vec<Build> = state.builds().map(|(_, listed)| listed).chain([build]).collect();
            let roster = world_validation::Roster::of(&self.formed).with_desk(&listed);
            let known = roster.profiles.len().min(srp_validate::MAX_PLAYERS);
            let pairs = animation_registry::shared()
                .clips_by_places(roster.map.map(), &roster.profiles[..known], &world_validation::past_kits(&roster))
                .last()
                .map_or(0, |clips| clips.count());
            if pairs > animation_registry::POOL {
                return Err("its gun's animations would take the match's registry past its 2048 pairs");
            }
        }
        Ok(commit)
    }
}
