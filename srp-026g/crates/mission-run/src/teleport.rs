//! When a teleport's people are moved, and whether there is room for them ([`mission::story::Deed::Teleport`]). Times are the
//! match's, in milliseconds; places are the match's.
//!
//! - Nobody is moved in a player's sight by accident: under a short scene's black they wait until it is whole, and a player
//!   who has his own picture has it go black first, unless the author turned that off.
//! - Nobody is put into another: whoever's point somebody stands at, waits until it is free. People moved at one moment do not
//!   stand in each other's way. One who has waited long for his point is put at the nearest free place beside it, so that
//!   somebody who stays there does not hold the story's man back for good.
//! - The dead, and whoever has left, are not moved.
//!
//! A move is over once the games have it ([`Word`]). One whose black or landing got lost on the way is done anew, as a new
//! step: the point is waited for again, and a player's picture goes black again and is whole before he is moved. A landing
//! is never sent on a black that the games are not known to have in time.
//!
//! **No man is moved twice in sight, and none late once the story has moved on.** A landing is done anew only if no game
//! that had to have it has it, and the man still stands nearer to where he stood than to his point, by a world of the
//! landing's time or later. Nothing is done anew after [`TRIES`] tries, later than [`AGAIN_WITHIN_MS`] after the first
//! word of it was sent, for a man whose later move has taken its place, or for a man of the story's who was to be moved
//! behind a scene's picture once the players see their own again. Such a man stays where he is, and the caller reports it.

use std::collections::BTreeMap;

use mission_rule::{ASIDES, Aside, BLACKOUT_MS, FADE_MS};

/// The black is whole, and every game has it: the fade, and a little over it.
pub const WHOLE_BLACK_MS: u32 = FADE_MS + 100;
/// So long after a man was due he waits for his own point, and no longer.
pub const WAITS_FOR_THE_POINT_MS: u32 = 4_000;
/// Two bodies nearer than this on the ground, at about one height, are in each other.
const ROOM_M: f64 = 0.8;
const ONE_HEIGHT_M: f64 = 1.8;
/// So often a move is sent before it is given up.
pub const TRIES: u8 = 3;
/// So long after the first word of a move was sent it is still done anew.
pub const AGAIN_WITHIN_MS: u32 = 8_000;
/// A landing sent so long before a player's black ends is still done behind it: the lead of the server's values and the
/// ticks that the command takes.
const LANDS_WITHIN_MS: u32 = 500;
/// A game that has said nothing of a landing for so long after its tick does not have it.
const SILENT_MS: u32 = 3_000;

/// What is known of the games having what was last sent about a man.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Word {
    /// It is on its way.
    Unheard,
    Had,
    /// No game that had to have it has it, or will.
    Lost,
}

/// What the players see when the step is done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sight {
    /// Each his own picture.
    Own,
    /// A short scene's camera: what it shows is the author's to answer for.
    Camera,
    /// Black since this time.
    Black { since: u32 },
}

/// One who is to stand elsewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Move<P> {
    pub place: usize,
    pub to: P,
}

/// A move that is done now: on the point, or beside it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moved<P> {
    pub place: usize,
    pub to: P,
    pub aside: Aside,
}

/// How far one move has come.
#[derive(Clone, Copy, Debug)]
enum Stage {
    /// To be moved from this time on.
    Due(u32),
    /// His player's black is on its way; he is due at `due` once the games have it, if that is by `until`, which is known
    /// once it has been sent.
    Blacking { due: u32, until: Option<u32> },
    /// The landing is on its way. `from`: where he stood; `at`: its tick, once it has been sent.
    Landing { from: Feet, at: Option<u32> },
}

#[derive(Clone, Copy, Debug)]
struct Waiting<P> {
    to: P,
    stage: Stage,
    /// The author wants a player's own picture black for it.
    black: bool,
    /// It was ordered behind a scene's camera or black.
    hidden: bool,
    tries: u8,
    /// When the first word of it was sent.
    first_sent: Option<u32>,
}

/// The moves that are not over yet.
#[derive(Clone, Debug)]
pub struct Teleports<P>(BTreeMap<usize, Waiting<P>>);

impl<P> Default for Teleports<P> {
    fn default() -> Self {
        Teleports(BTreeMap::new())
    }
}

/// How the match stands as the moves hear of what was sent.
pub struct Now<'a> {
    pub time: u32,
    pub sight: Sight,
    /// Which of the places are players'.
    pub players: &'a [usize],
    /// The time of the newest world that the match trusts.
    pub seen: u32,
    /// Where the living body at each place stands.
    pub living: &'a [Option<Feet>],
}

/// What is to be done about moves whose words got lost.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Again {
    /// The places that are tried anew.
    pub tried: Vec<usize>,
    /// Those of them whose players' pictures have to go black now.
    pub blacked: Vec<usize>,
    /// The places whose men stay where they are.
    pub given_up: Vec<usize>,
}

/// The stage in which one begins who is ordered or tried anew at `now`, and whether his picture has to go black for it.
fn begins(is_player: bool, black: bool, sight: Sight, now: u32) -> (Stage, bool) {
    match sight {
        Sight::Black { since } => (Stage::Due(since.saturating_add(WHOLE_BLACK_MS).max(now)), false),
        Sight::Own if black && is_player => (Stage::Blacking { due: now.saturating_add(WHOLE_BLACK_MS), until: None }, true),
        Sight::Own | Sight::Camera => (Stage::Due(now), false),
    }
}

/// Where a point or a body is: east, up and north, in metres.
pub type Feet = [f64; 3];

fn in_each_other(one: Feet, other: Feet) -> bool {
    (one[0] - other[0]).hypot(one[2] - other[2]) < ROOM_M && (one[1] - other[1]).abs() < ONE_HEIGHT_M
}

impl<P: Copy> Teleports<P> {
    /// These are to be moved, seen as `sight` says at `now`. `players`: which of the places are players'. `black`: the
    /// author wants a player's own picture black for it. Gives the players whose picture has to go black now. A man's later
    /// move takes the place of his earlier one.
    pub fn order(&mut self, moves: &[Move<P>], players: &[usize], black: bool, sight: Sight, now: u32) -> Vec<usize> {
        // They move together, so that a squad does not come apart: a player's black begins at once, and nobody of the step
        // goes before it is whole.
        let begun: Vec<(usize, Stage, bool)> = moves
            .iter()
            .map(|one| {
                let (stage, blacked) = begins(players.contains(&one.place), black, sight, now);
                (one.place, stage, blacked)
            })
            .collect();
        let waits_for_black = begun.iter().any(|&(.., blacked)| blacked);
        let hidden = sight != Sight::Own;
        for (one, &(place, stage, _)) in moves.iter().zip(&begun) {
            let stage = match stage {
                Stage::Due(_) if waits_for_black => Stage::Due(now.saturating_add(WHOLE_BLACK_MS)),
                stage => stage,
            };
            self.0.insert(place, Waiting { to: one.to, stage, black, hidden, tries: 1, first_sent: None });
        }
        begun.into_iter().filter_map(|(place, _, blacked)| blacked.then_some(place)).collect()
    }

    /// The black of the player at `place` has been sent at `now`, for the tick `tick`.
    pub fn black_sent(&mut self, place: usize, now: u32, tick: u32) {
        if let Some(one) = self.0.get_mut(&place)
            && let Stage::Blacking { until, .. } = &mut one.stage
        {
            *until = Some(tick.saturating_add(BLACKOUT_MS).saturating_sub(LANDS_WITHIN_MS));
            one.first_sent.get_or_insert(now);
        }
    }

    /// The landing of the man at `place` has been sent at `now`, for the tick `tick`.
    pub fn landing_sent(&mut self, place: usize, now: u32, tick: u32) {
        if let Some(one) = self.0.get_mut(&place)
            && let Stage::Landing { at, .. } = &mut one.stage
        {
            *at = Some(tick);
            one.first_sent.get_or_insert(now);
        }
    }

    /// Hears of what was sent. `word`: what is known of the last word about a place. `feet`: where a point is. A move that the
    /// games have is over, and one that got lost is tried anew, or given up.
    pub fn hear(&mut self, now: &Now<'_>, word: impl Fn(usize) -> Word, feet: impl Fn(P) -> Feet) -> Again {
        let mut again = Again::default();
        self.0.retain(|&place, one| {
            let Some(stands) = now.living.get(place).copied().flatten() else { return false };
            let is_lost = match one.stage {
                Stage::Due(_) | Stage::Blacking { until: None, .. } | Stage::Landing { at: None, .. } => false,
                Stage::Blacking { due, until: Some(until) } => match word(place) {
                    Word::Had if now.time <= until => {
                        one.stage = Stage::Due(due);
                        false
                    }
                    Word::Had | Word::Lost => true,
                    Word::Unheard => now.time > until,
                },
                Stage::Landing { from, at: Some(at) } => {
                    let is_lost = match word(place) {
                        Word::Had => return false,
                        Word::Lost => true,
                        Word::Unheard => now.time >= at.saturating_add(SILENT_MS),
                    };
                    // Only a world of its time or later can say where he stands since.
                    if is_lost && now.seen >= at {
                        let point = feet(one.to);
                        let far = |other: Feet| (stands[0] - other[0]).hypot(stands[2] - other[2]);
                        if far(point) <= far(from) {
                            return false;
                        }
                        true
                    } else {
                        false
                    }
                }
            };
            if !is_lost {
                return true;
            }
            let is_player = now.players.contains(&place);
            let is_late = one.first_sent.is_some_and(|sent| now.time.saturating_sub(sent) > AGAIN_WITHIN_MS);
            let would_be_seen = one.hidden && !is_player && now.sight == Sight::Own;
            if one.tries >= TRIES || is_late || would_be_seen {
                again.given_up.push(place);
                return false;
            }
            one.tries += 1;
            let (stage, blacked) = begins(is_player, one.black, now.sight, now.time);
            one.stage = stage;
            again.tried.push(place);
            if blacked {
                again.blacked.push(place);
            }
            true
        });
        again
    }

    /// Whether a move is on its way whose games have not said that they have it.
    pub fn is_on_its_way(&self) -> bool {
        self.0.values().any(|one| !matches!(one.stage, Stage::Due(_)))
    }

    /// Whether a scene has to wait at `now` for a move that was ordered in it: its landing is on its way, or it is being
    /// tried anew. It waits no longer than such a move is tried ([`AGAIN_WITHIN_MS`]).
    pub fn holds_a_scene(&self, now: u32) -> bool {
        let is_in_time = |one: &Waiting<P>| one.first_sent.is_some_and(|sent| now.saturating_sub(sent) <= AGAIN_WITHIN_MS);
        let is_on_its_way = |one: &Waiting<P>| one.tries > 1 || matches!(one.stage, Stage::Landing { .. });
        self.0.values().any(|one| one.hidden && is_on_its_way(one) && is_in_time(one))
    }

    /// Those who are moved at `now`; their landings are to be sent. `living`: where the living body at each place stands, None for a
    /// place with nobody alive. `feet`: where a point is. `beside`: where the place so far beside it is, None if a body
    /// cannot stand there.
    pub fn due(
        &mut self,
        now: u32,
        living: &[Option<Feet>],
        feet: impl Fn(P) -> Feet,
        beside: impl Fn(P, Aside) -> Option<Feet>,
    ) -> Vec<Moved<P>> {
        let stands = |place: usize| living.get(place).copied().flatten();
        self.0.retain(|&place, _| stands(place).is_some());
        // Whether a body that is none of `goes` is at `to`.
        let is_taken = |to: Feet, goes: &[usize]| {
            let others = (0..living.len()).filter(|place| !goes.contains(place));
            others.filter_map(stands).any(|body| in_each_other(body, to))
        };
        let due: Vec<(usize, u32, P)> = self
            .0
            .iter()
            .filter_map(|(&place, one)| match one.stage {
                Stage::Due(due) if due <= now => Some((place, due, one.to)),
                _ => None,
            })
            .collect();
        let mut on_point: Vec<usize> = due.iter().map(|&(place, ..)| place).collect();
        // Whoever stays behind keeps his spot, which another of them may want: until nothing changes.
        loop {
            let before = on_point.len();
            let goes = on_point.clone();
            on_point.retain(|place| {
                let to = feet(self.0[place].to);
                stands(*place).is_some_and(|own| in_each_other(own, to)) || !is_taken(to, &goes)
            });
            if on_point.len() == before {
                break;
            }
        }
        let mut moved: Vec<Moved<P>> =
            on_point.iter().map(|&place| Moved { place, to: self.0[&place].to, aside: Aside::ON }).collect();
        let mut taken_now: Vec<Feet> = moved.iter().map(|one| feet(one.to)).collect();
        for (place, since, to) in due {
            let is_late = now.saturating_sub(since) >= WAITS_FOR_THE_POINT_MS;
            if on_point.contains(&place) || !is_late {
                continue;
            }
            let goes: Vec<usize> = moved.iter().map(|one| one.place).chain([place]).collect();
            let free = (1..=ASIDES).filter_map(Aside::new).find_map(|aside| {
                let at = beside(to, aside)?;
                let is_free = !is_taken(at, &goes) && !taken_now.iter().any(|&other| in_each_other(other, at));
                is_free.then_some((aside, at))
            });
            if let Some((aside, at)) = free {
                taken_now.push(at);
                moved.push(Moved { place, to, aside });
            }
        }
        for one in &moved {
            if let (Some(waiting), Some(from)) = (self.0.get_mut(&one.place), stands(one.place)) {
                waiting.stage = Stage::Landing { from, at: None };
            }
        }
        moved
    }

    /// Nothing waits any more: the run begins anew.
    pub fn clear(&mut self) {
        self.0.clear();
    }
}

#[cfg(test)]
mod tests;
