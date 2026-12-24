//! The shooting range's weapon desk on the server (`docs/notes/shooting-range-desk.md`, 2.4): a
//! player's request (client report kind 9, `srp_validate::desk_request`) checked by the lobby's own
//! rule for a range build, then its commit made: profile-input relays of the picker's place to every
//! game, the picker's own too, at ticks this server chooses. Values the server makes are final, so
//! no game plays a commit it later takes back; the match's desk state is mirrored here by the one
//! step every game plays (`range_desk::State::step`).

use std::time::Instant;

use range_desk::{Build, Commit, Place, Played, State, Value};
use srp_validate::desk_request::Request;
use survarium::v026g::{animation_registry, shooting_range, weapon_modules::Modules};

use super::{Game, TooLate, world_validation};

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
            for &value in &values {
                if let Played::Fault(fault) = desk.state.step(place, value) {
                    // The commit was made from this state: a fault is this server's own.
                    panic!("match {id:#x}: the desk's own commit played a fault at place {index}: {fault:?}");
                }
            }
            desk.free_from = self.relay_own(index, values.into_iter().map(Value::byte), desk.free_from, TooLate::StillGoes, now);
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
