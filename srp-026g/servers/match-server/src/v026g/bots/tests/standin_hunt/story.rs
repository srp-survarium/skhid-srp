//! What became of a hunt's rounds and of its artefacts ([`Story`]), read off the rule's steps. For the bench's lines alone.

use artefact_hunt_rule::{Artefact, Event, Params, Position, Rule, Spot};
use mapdata::Vec3;

use super::super::super::side::Side;
use super::super::super::view::Place;

/// What became of the artefact and of the rounds, for the bench's lines. Its times are the stand-in's, ms; in a match that began late
/// ([`super::Begun`]) an artefact that lay at tick 0 appeared before it, at a time under 0.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Story {
    pub(crate) rounds: Vec<RoundPlayed>,
    pub(crate) appearances: Vec<Appearance>,
    pub(crate) carries: Vec<Carry>,
    pub(crate) returns: Vec<Return>,
    /// When sudden death began, if the match came to it.
    pub(crate) sudden_death: Option<i32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RoundPlayed {
    pub(crate) from: i32,
    /// The delivery that decided it, and whose; none: it is played still, or the match's end cut it.
    pub(crate) won: Option<(i32, Side)>,
}

/// An artefact, from its appearance at a point of the map to what took it out of the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Appearance {
    pub(crate) from: i32,
    pub(crate) at: Vec3,
    pub(crate) gone: Option<(i32, Gone)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Gone {
    Delivered,
    /// Nobody took it in its time.
    Untaken,
    /// Somebody let go of it, and nobody took it again in its time.
    LeftLying,
}

/// A time somebody had the artefact.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Carry {
    /// Which artefact, by its place in [`Story::appearances`].
    pub(crate) artefact: usize,
    pub(crate) by: Place,
    pub(crate) from: i32,
    /// Where it lay.
    pub(crate) at: Vec3,
    /// None: he has it still, or the match's end cut it.
    pub(crate) end: Option<(i32, CarryEnd)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum CarryEnd {
    Delivered,
    /// He fell, and it lies here.
    Died(Vec3),
    /// He let go of it, and it lies here.
    Dropped(Vec3),
}

/// A man a wave brought back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Return {
    pub(crate) by: Place,
    pub(crate) wave: i32,
    /// When he was first given a walking key; none: not in this life.
    pub(crate) walks: Option<i32>,
}

impl Story {
    /// The rule went from `before` to `after` at `at` by `event`; none: no hunt is played (a restart, or no match).
    pub(super) fn note(&mut self, before: Option<Artefact>, after: Option<Artefact>, event: &Event, at: i32, rule: &Rule, params: &Params) {
        let place_of = |spot: Spot| metres(spot.position(params));
        let ends = |carries: &mut Vec<Carry>, end| {
            if let Some(carry) = carries.last_mut() {
                carry.end = Some((at, end));
            }
        };
        let goes = |appearances: &mut Vec<Appearance>, how| {
            if let Some(artefact) = appearances.last_mut() {
                artefact.gone = Some((at, how));
            }
        };
        if !rule.respawns() {
            self.sudden_death.get_or_insert(at);
        }
        match (before, after) {
            (None, Some(Artefact::Waiting { .. })) => self.rounds.push(RoundPlayed { from: at, won: None }),
            (Some(Artefact::Waiting { .. }), Some(Artefact::Lying { spot, .. })) => {
                self.appearances.push(Appearance { from: at, at: place_of(spot), gone: None });
            }
            (Some(Artefact::Lying { spot, .. }), Some(Artefact::Carried { by, .. })) => {
                let artefact = self.appearances.len().checked_sub(1).expect("an artefact that lies has appeared");
                self.carries.push(Carry { artefact, by: by.index(), from: at, at: place_of(spot), end: None });
            }
            (Some(Artefact::Lying { spot, .. }), Some(Artefact::Waiting { .. })) => {
                goes(&mut self.appearances, if matches!(spot, Spot::Spawner(_)) { Gone::Untaken } else { Gone::LeftLying });
            }
            (Some(Artefact::Carried { .. }), Some(Artefact::Lying { spot, .. })) => {
                let lies = place_of(spot);
                ends(&mut self.carries, if matches!(event, Event::Died { .. }) { CarryEnd::Died(lies) } else { CarryEnd::Dropped(lies) });
            }
            (Some(Artefact::Carried { by, .. }), None) if matches!(event, Event::Deliver { .. }) => {
                ends(&mut self.carries, CarryEnd::Delivered);
                goes(&mut self.appearances, Gone::Delivered);
                if let (Some(round), Some(team)) = (self.rounds.last_mut(), rule.sides().team_of(by)) {
                    round.won = Some((at, Side::of_byte(team as u8)));
                }
            }
            // Nothing changed, or the match ended by the clock.
            _ => {}
        }
    }

    /// What was before the stand-in's tick 0 is no part of its match: only the round under way and the artefact that lies are.
    pub(super) fn cut_what_was_before(&mut self) {
        self.rounds.drain(..self.rounds.len().saturating_sub(1));
        self.appearances.retain(|artefact| artefact.gone.is_none());
        self.carries.clear();
    }
}

fn metres(at: Position) -> Vec3 {
    Vec3::from_array(at.metres())
}
