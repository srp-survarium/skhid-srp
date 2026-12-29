//! Catch the Artifact: every hold of the artefact, and what came to pass round its holder ([`Holds`]). For the log's match-end line and
//! the bench's `lone sums`, which so count alike; no decision reads it. Of a match of Artifact Hunt, whose carries it counts the same way,
//! only how long the artefact lay with nobody sent ([`Lying`]) is read, by the bench's `hunt story`: the rest is about one who holds it
//! against all the others.
//!
//! Everything is read from the worlds (who has the artefact or where it lies, the bodies), the deaths' records (`death_log`), the
//! grenades the bots let go of and what each bot was told when it was asked to go for the artefact (`plays::grab::Answer`). Nothing is
//! read from the log's own lines, a part of which is held back.
//!
//! - **A hold** ([`Hold`]): from the world that first shows its holder to the first that shows it over.
//! - **A holder stays** by the rule the bots know him by ([`Trail`]).
//! - **On his floor** is within [`FLOOR_M`] of his height.
//! - **Round him** ([`Round`]): the yardstick that matches between people were read by, whose worlds come every 3 to 5 s: one world in
//!   [`LOOK_MS`], a death being a man alive in one of them and dead in the next.
//! - **It lies** ([`Lying`]), and for how long of that a bot lived within [`NEAR_ARTEFACT_M`] while no bot was offered it, in a match of two
//!   teams no bot of its team: a line in the log once a spell says which test refused each of them. A bot that would come too late for it is
//!   none that was left out.

use std::collections::BTreeMap;

use mapdata::Vec3;

use super::death_log::Death;
use super::know::Trail;
use super::plays::grab::{Answer, Refusal};
use super::side::Team;
use super::view::{ArtefactOnMap, LoneShown, MatchView, Place, Standing};
use super::{Bots, Note};

/// The start of the log's line on an artefact offered to nobody ([`Lying::world`]): the bench's decision digest leaves it out
/// (`tests/tallies/decisions.rs`).
pub(super) const PREFIX: &str = "the artefact: ";

/// The line (its text begins with [`PREFIX`]) as a log-only note ([`super::NoteKind::Log`]).
pub(super) fn note(time: u32, text: String) -> Note {
    Note::log(usize::MAX, time, text)
}

/// A body within this of another's height is on his floor, metres.
const FLOOR_M: f32 = 2.5;
/// A life this near the holder and on his floor came to him, metres ...
const CAME_M: f32 = 10.0;
/// ... if the worlds of his hold showed it alive for so long at least, ms.
const LIFE_MS: u32 = 2_000;
/// A grenade thrown at a place this near the holder is one at him, metres.
const GRENADE_M: f32 = 8.0;
/// The yardstick: one world in so many ms ([`Round`]), the next no later than [`LOOK_MOST_MS`].
const LOOK_MS: u32 = 4_400;
const LOOK_MOST_MS: u32 = 8_000;
/// A death this near the holder is one at his door, metres.
const DOOR_M: f32 = 15.0;
/// The ring round the holder in which the others' floors are counted, metres.
const RING_M: std::ops::Range<f32> = 10.0..20.0;
/// A bot this near the lying artefact could go for it, metres.
const NEAR_ARTEFACT_M: f32 = 30.0;
/// Offered to nobody for so long it is worth a line, ms: longer than the bots' commanders take to ask them all again.
const SAID_AFTER_MS: u32 = 3_000;

/// A player as a world shows him.
#[derive(Clone, Copy, Debug)]
struct Body {
    place: Place,
    /// A person, not a bot; the bench's stand-in counts as one.
    person: bool,
    alive: bool,
    /// His team; none where every player is alone.
    team: Option<Team>,
    feet: Vec3,
}

/// Whether `feet` is on the floor of a man at `his`.
fn on_floor(feet: Vec3, his: Vec3) -> bool {
    (feet.y - his.y).abs() < FLOOR_M
}

/// How a hold ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum End {
    /// By his death; `staying`: he stayed when he died.
    Death { staying: bool },
    /// Alive: he let go of it, or another had it a world later.
    LetGo,
    /// The match ended first.
    Match,
}

/// A hold that is over.
#[derive(Clone, Debug)]
struct Hold {
    by: Place,
    from: u32,
    until: u32,
    end: End,
    /// How long he stayed.
    stays_ms: u32,
    tally: Tally,
}

/// What came to pass in a hold.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Tally {
    /// His kills, and those of them in which he hit first.
    kills: u32,
    hit_first: u32,
    /// The lives that came to him ([`CAME_M`]), and those of them he ended.
    came: u32,
    came_ended: u32,
    /// The bots' grenades at him, and those of them while he stayed.
    grenades: u32,
    grenades_staying: u32,
}

/// Another's life within a hold.
#[derive(Clone, Copy, Debug)]
struct Life {
    from: u32,
    until: u32,
    /// The nearest it was to the holder on his floor, metres; infinite: it never was on it.
    nearest_m: f32,
}

impl Life {
    fn came(&self) -> bool {
        self.nearest_m <= CAME_M && self.until - self.from >= LIFE_MS
    }
}

/// The hold under way.
#[derive(Clone, Debug)]
struct Running {
    by: Place,
    from: u32,
    /// Its last world.
    until: u32,
    /// Where its last world had him.
    feet: Option<Vec3>,
    trail: Trail,
    stays_ms: u32,
    tally: Tally,
    /// The others' lives going on, by place.
    lives: BTreeMap<Place, Life>,
}

impl Running {
    fn new(by: Place, now: u32) -> Self {
        Self { by, from: now, until: now, feet: None, trail: Trail::default(), stays_ms: 0, tally: Tally::default(), lives: BTreeMap::new() }
    }

    fn world(&mut self, now: u32, bodies: &[Body]) {
        let Some(his) = bodies.iter().find(|body| body.place == self.by && body.alive).map(|body| body.feet) else {
            return;
        };
        self.feet = Some(his);
        self.trail.world(now, [his.x, his.z]);
        if self.trail.stays() {
            self.stays_ms += now - self.until;
        }
        self.until = now;
        let by = self.by;
        for body in bodies.iter().filter(|body| body.place != by) {
            if !body.alive {
                self.life_over(body.place);
                continue;
            }
            let life = self.lives.entry(body.place).or_insert(Life { from: now, until: now, nearest_m: f32::INFINITY });
            life.until = now;
            if on_floor(body.feet, his) {
                life.nearest_m = life.nearest_m.min((body.feet - his).length());
            }
        }
    }

    fn life_over(&mut self, place: Place) {
        self.tally.came += u32::from(self.lives.remove(&place).is_some_and(|life| life.came()));
    }

    /// `victim` died by his hand; `hit_first`: he opened the fight.
    fn killed(&mut self, victim: Place, hit_first: bool) {
        self.tally.kills += 1;
        self.tally.hit_first += u32::from(hit_first);
        self.tally.came_ended += u32::from(self.lives.get(&victim).is_some_and(Life::came));
    }

    fn over(mut self, until: u32, end: End) -> Hold {
        for place in self.lives.keys().copied().collect::<Vec<_>>() {
            self.life_over(place);
        }
        Hold { by: self.by, from: self.from, until, end, stays_ms: self.stays_ms, tally: self.tally }
    }
}

/// A time the artefact lay at one place, till somebody took it or it went to another place.
#[derive(Clone, Debug)]
struct Lying {
    at: Vec3,
    from: u32,
    until: u32,
    /// Who held it before, if anyone did, and who took it.
    left_by: Option<Place>,
    taken_by: Option<Place>,
    /// How long a bot lived within [`NEAR_ARTEFACT_M`] while nobody of its team, or nobody at all, was offered it.
    unoffered_ms: u32,
    /// How much of that zones kept each of those bots from it.
    for_zones_ms: u32,
    /// Whether a bot was ever offered it, and whether zones ever kept one from it.
    offered: bool,
    zones_kept_one: bool,
    /// What each living bot was last told, by place.
    told: BTreeMap<Place, Answer>,
    /// The log has its line.
    said: bool,
}

impl Lying {
    fn new(at: Vec3, now: u32, left_by: Option<Place>) -> Self {
        Self {
            at,
            from: now,
            until: now,
            left_by,
            taken_by: None,
            unoffered_ms: 0,
            for_zones_ms: 0,
            offered: false,
            zones_kept_one: false,
            told: BTreeMap::new(),
            said: false,
        }
    }

    /// The log's line, the first time nobody has been offered it for [`SAID_AFTER_MS`].
    fn world(&mut self, now: u32, bodies: &[Body]) -> Option<String> {
        let since_ms = now - self.until;
        self.until = now;
        self.told.retain(|place, _| bodies.iter().any(|body| body.place == *place && body.alive));
        let sends = |team| bodies.iter().any(|body| body.team == team && self.told.get(&body.place) == Some(&Answer::Offered));
        let refused = |body: &Body| match self.told.get(&body.place) {
            Some(Answer::Offered | Answer::Refused(Refusal::TooFar { .. })) | None => None,
            Some(Answer::Refused(why)) => {
                let away_m = (body.feet - self.at).length();
                (body.alive && !body.person && away_m <= NEAR_ARTEFACT_M).then_some((body.place, away_m, *why))
            }
        };
        let left_out = bodies.iter().find(|body| refused(body).is_some() && !sends(body.team))?;
        let of_team: Vec<(Place, f32, Refusal)> = bodies.iter().filter(|body| body.team == left_out.team).filter_map(refused).collect();
        self.unoffered_ms += since_ms;
        if of_team.iter().all(|(.., why)| why.for_zones()) {
            self.for_zones_ms += since_ms;
        }
        if self.said || self.unoffered_ms < SAID_AFTER_MS {
            return None;
        }
        self.said = true;
        let why: Vec<String> = of_team.iter().map(|(place, away_m, why)| format!("bot {place}, {away_m:.0} m off: {why}")).collect();
        let nobody = left_out.team.map_or("nobody".to_owned(), |team| format!("nobody of team {}", team.index()));
        let Vec3 { x, y, z } = self.at;
        Some(format!("{PREFIX}at ({x:.1}, {y:.1}, {z:.1}) it lies and is offered to {nobody}: {}", why.join("; ")))
    }
}

/// What the artefact is doing now, as everyone's map shows it.
#[derive(Clone, Debug, Default)]
enum Now {
    /// No world has shown it.
    #[default]
    Unknown,
    Lies(Lying),
    Held(Running),
}

/// What came to pass round one holder, all his holds together, by the yardstick of the people's matches.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Round {
    /// The time between looks at which he held it, and his deaths in it.
    held_ms: u32,
    his_deaths: u32,
    /// The others' living time and their deaths in it, those within [`DOOR_M`] of him apart.
    others_ms: u32,
    others_deaths: u32,
    door_deaths: u32,
    /// How often one of the others stood in the ring round him ([`RING_M`]), and how often on his floor there.
    ring: u32,
    ring_on_floor: u32,
}

/// Who lived where when the yardstick last looked, and somebody had the artefact.
#[derive(Clone, Debug)]
struct Scene {
    by: Place,
    feet: Vec3,
    others: Vec<(Place, Vec3)>,
}

/// The holds of a match with an artefact; empty in every other.
#[derive(Clone, Debug, Default)]
pub(super) struct Holds {
    now: Now,
    /// Those over, in order.
    holds: Vec<Hold>,
    lying: Vec<Lying>,
    rounds: BTreeMap<Place, Round>,
    /// When the yardstick last looked, and what it saw.
    looked: Option<(u32, Option<Scene>)>,
    /// The places of the people.
    people: Vec<Place>,
    /// The time of the last world.
    seen: Option<u32>,
}

impl Holds {
    /// The world of `now` shows `artefact` (none: on no map) and `bodies`, after the deaths it shows ([`Self::death`]). A line for the log,
    /// if it has one.
    /// A world no later than the last says nothing new.
    fn world(&mut self, now: u32, artefact: Option<ArtefactOnMap>, bodies: &[Body]) -> Option<String> {
        if self.seen.is_some_and(|seen| now <= seen) {
            return None;
        }
        self.seen = Some(now);
        self.people = bodies.iter().filter(|body| body.person).map(|body| body.place).collect();
        self.look(now, artefact, bodies);
        let goes_on = match (&self.now, artefact) {
            (Now::Unknown, None) => true,
            (Now::Lies(lying), Some(ArtefactOnMap::Lying { at, .. })) => lying.at == at,
            (Now::Held(running), Some(ArtefactOnMap::Carried { by })) => running.by == by,
            (Now::Unknown | Now::Lies(_) | Now::Held(_), _) => false,
        };
        if !goes_on {
            self.turn(now, artefact, bodies);
        }
        match &mut self.now {
            Now::Unknown => None,
            Now::Lies(lying) => lying.world(now, bodies),
            Now::Held(running) => {
                running.world(now, bodies);
                None
            }
        }
    }

    /// What it did till now is over: the world of `now` shows it do something else.
    fn turn(&mut self, now: u32, artefact: Option<ArtefactOnMap>, bodies: &[Body]) {
        let left_by = if let Now::Held(running) = &self.now { Some(running.by) } else { None };
        let (next, taken_by) = match artefact {
            None => (Now::Unknown, None),
            Some(ArtefactOnMap::Lying { at, .. }) => (Now::Lies(Lying::new(at, now, left_by)), None),
            Some(ArtefactOnMap::Carried { by }) => (Now::Held(Running::new(by, now)), Some(by)),
        };
        match std::mem::replace(&mut self.now, next) {
            Now::Unknown => {}
            Now::Lies(lying) => self.lying.push(Lying { until: now, taken_by, ..lying }),
            Now::Held(running) => {
                let lives = bodies.iter().any(|body| body.place == running.by && body.alive);
                let end = if lives { End::LetGo } else { End::Death { staying: running.trail.stays() } };
                self.holds.push(running.over(now, end));
            }
        }
    }

    /// The yardstick's look at the world of `now`, if it is time for one.
    fn look(&mut self, now: u32, artefact: Option<ArtefactOnMap>, bodies: &[Body]) {
        let since_ms = self.looked.as_ref().map(|&(at, _)| now - at);
        if since_ms.is_some_and(|since_ms| since_ms < LOOK_MS) {
            return;
        }
        let body = |place: Place| bodies.iter().find(|body| body.place == place && body.alive);
        if let (Some(since_ms), Some((_, Some(scene)))) = (since_ms, self.looked.take())
            && since_ms <= LOOK_MOST_MS
        {
            let round = self.rounds.entry(scene.by).or_default();
            round.held_ms += since_ms;
            round.his_deaths += u32::from(body(scene.by).is_none());
            for (place, feet) in scene.others {
                round.others_ms += since_ms;
                if body(place).is_none() {
                    round.others_deaths += 1;
                    round.door_deaths += u32::from((feet - scene.feet).length() <= DOOR_M);
                }
            }
        }
        let holder = artefact.and_then(ArtefactOnMap::carrier).and_then(body);
        let scene = holder.map(|holder| Scene {
            by: holder.place,
            feet: holder.feet,
            others: bodies.iter().filter(|body| body.alive && body.place != holder.place).map(|body| (body.place, body.feet)).collect(),
        });
        if let Some(scene) = &scene {
            let round = self.rounds.entry(scene.by).or_default();
            for (_, feet) in scene.others.iter().filter(|(_, feet)| RING_M.contains(&(*feet - scene.feet).length())) {
                round.ring += 1;
                round.ring_on_floor += u32::from(on_floor(*feet, scene.feet));
            }
        }
        self.looked = Some((now, scene));
    }

    /// A death, told before the world that shows it ([`Self::world`]).
    pub(super) fn death(&mut self, death: &Death) {
        if let Now::Held(running) = &mut self.now
            && let Some(killer) = &death.killer
            && killer.place == running.by
            && death.victim.place != running.by
        {
            running.killed(death.victim.place, death.killer_hit_first());
        }
    }

    /// The bot at `by` let go of a grenade thrown at `at`.
    pub(super) fn grenade(&mut self, by: Place, at: Vec3) {
        if let Now::Held(running) = &mut self.now
            && by != running.by
            && running.feet.is_some_and(|his| (at - his).length() <= GRENADE_M)
        {
            running.tally.grenades += 1;
            running.tally.grenades_staying += u32::from(running.trail.stays());
        }
    }

    /// What the bot at `place` was told when its commander asked it to go for the artefact.
    pub(super) fn asked(&mut self, place: Place, answer: Answer) {
        if let Now::Lies(lying) = &mut self.now
            && !self.people.contains(&place)
        {
            match answer {
                Answer::Offered => lying.offered = true,
                Answer::Refused(why) => lying.zones_kept_one |= why.for_zones(),
            }
            lying.told.insert(place, answer);
        }
    }

    /// The match so far, times in seconds; none where no world has shown the artefact.
    pub(super) fn json(&self) -> Option<serde_json::Value> {
        let (mut holds, mut lying) = (self.holds.clone(), self.lying.clone());
        match &self.now {
            Now::Unknown if holds.is_empty() && lying.is_empty() => return None,
            Now::Unknown => {}
            Now::Lies(last) => lying.push(last.clone()),
            Now::Held(last) => holds.push(last.clone().over(last.until, End::Match)),
        }
        let s = |ms: u32| f64::from(ms / 100) / 10.0;
        let m = |metres: f32| (f64::from(metres) * 10.0).round() / 10.0;
        let holds = holds.iter().map(|Hold { by, from, until, end, stays_ms, tally }| {
            let (end, staying) = match *end {
                End::Death { staying } => ("death", staying),
                End::LetGo => ("let go", false),
                End::Match => ("match", false),
            };
            let Tally { kills, hit_first, came, came_ended, grenades, grenades_staying } = *tally;
            serde_json::json!({
                "by": by, "from_s": s(*from), "s": s(until - from), "end": end, "died_staying": staying, "stays_s": s(*stays_ms),
                "kills": kills, "hit_first": hit_first, "came": came, "came_ended": came_ended,
                "grenades": grenades, "grenades_staying": grenades_staying,
            })
        });
        let lying = lying.iter().map(|lying| {
            serde_json::json!({
                "at": [m(lying.at.x), m(lying.at.y), m(lying.at.z)], "from_s": s(lying.from), "s": s(lying.until - lying.from),
                "left_by": lying.left_by, "taken_by": lying.taken_by, "unoffered_s": s(lying.unoffered_ms),
                "for_zones_s": s(lying.for_zones_ms),
                // No bot could ever have had it, and zones were why for one at least.
                "out_of_reach_for_zones": lying.zones_kept_one && !lying.offered,
            })
        });
        let round = self.rounds.iter().map(|(by, round)| {
            let Round { held_ms, his_deaths, others_ms, others_deaths, door_deaths, ring, ring_on_floor } = *round;
            serde_json::json!({
                "by": by, "held_s": s(held_ms), "his_deaths": his_deaths, "others_s": s(others_ms), "others_deaths": others_deaths,
                "door_deaths": door_deaths, "ring": ring, "ring_on_floor": ring_on_floor,
            })
        });
        Some(serde_json::json!({
            "people": self.people, "holds": holds.collect::<Vec<_>>(), "lying": lying.collect::<Vec<_>>(), "round": round.collect::<Vec<_>>(),
        }))
    }
}

impl Bots {
    /// The world of `time` as the bots have it now, to the match's holds; nothing in a match without the artefact.
    pub(super) fn artefact_shown(&mut self, view: &MatchView, time: u32, notes: &mut Vec<Note>) {
        if view.hunt.is_none() && !matches!(view.standing, Standing::Lone(LoneShown::Catch { .. })) {
            return;
        }
        // The tracker takes the bench's stand-ins for bots.
        #[cfg(test)]
        let stand_in = self.bench_camper.as_ref().map(super::tests::BenchCamper::place).or(self.bench_human);
        #[cfg(not(test))]
        let stand_in: Option<Place> = None;
        let bodies: Vec<Body> = view
            .places
            .iter()
            .filter(|body| body.present)
            .map(|body| Body {
                place: body.place,
                person: !body.bot || stand_in == Some(body.place),
                alive: body.alive,
                team: body.side.team(),
                feet: body.fix_feet.unwrap_or(body.feet),
            })
            .collect();
        notes.extend(self.features.holds.world(time, view.artefact(), &bodies).map(|text| note(time, text)));
    }

    /// The match-end line `the artefact's holds: ...` ([`Holds::json`]), as `scripts/bot-bench/lone_read.py` reads it too; none in a match
    /// without the artefact.
    pub(crate) fn holds_report(&self) -> Option<String> {
        self.features.holds.json().map(|holds| holds.to_string())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::v026g::bots::death_log::{Party, Senses};
    use crate::v026g::bots::view::{Killers, TakeRule};

    const HIS: Vec3 = Vec3::new(50.0, 0.0, 50.0);
    const HE: Place = 0;

    fn body(place: Place, feet: Vec3) -> Body {
        Body { place, person: place == HE, alive: true, team: None, feet }
    }

    fn dead(place: Place) -> Body {
        Body { alive: false, ..body(place, Vec3::ZERO) }
    }

    fn beside(metres: f32) -> Vec3 {
        HIS + Vec3::new(metres, 0.0, 0.0)
    }

    fn carried(by: Place) -> Option<ArtefactOnMap> {
        Some(ArtefactOnMap::Carried { by })
    }

    fn lies(at: Vec3) -> Option<ArtefactOnMap> {
        Some(ArtefactOnMap::Lying { at, until: 1_000_000, take: TakeRule::for_test() })
    }

    /// A world a second from `from_s` to `to_s`, both in it, of `bodies` by the second.
    fn worlds(holds: &mut Holds, (from_s, to_s): (u32, u32), artefact: Option<ArtefactOnMap>, bodies: impl Fn(u32) -> Vec<Body>) -> Vec<String> {
        (from_s..=to_s).filter_map(|s| holds.world(s * 1_000, artefact, &bodies(s))).collect()
    }

    fn party(place: Place, hits: &[u32]) -> Party {
        Party { place, bot: place != HE, at: Some(HIS), speed: None, crouched: false, sprint_key: false, weapon: None, hits: hits.to_vec() }
    }

    fn death(victim: (Place, &[u32]), killer: (Place, &[u32])) -> Death {
        Death {
            time: 0,
            victim: party(victim.0, victim.1),
            killer: Some(party(killer.0, killer.1)),
            killers: Killers::Places(vec![killer.0]),
            kind: None,
            senses: Senses::Unknown,
        }
    }

    /// Some of an object's values, in this order.
    fn values<const N: usize>(object: &Value, names: [&str; N]) -> Value {
        names.iter().map(|name| object[*name].clone()).collect()
    }

    /// A hold is as long as the worlds show it; its holder stays from the tenth second in one place on, and not once he walks.
    #[test]
    fn a_hold_and_how_long_its_holder_stays() {
        let mut holds = Holds::default();
        worlds(&mut holds, (0, 4), lies(HIS), |_| vec![body(HE, beside(20.0)), body(1, beside(40.0))]);
        worlds(&mut holds, (5, 35), carried(HE), |_| vec![body(HE, HIS), body(1, beside(40.0))]);
        // He walks 2 m a second for 10 s and is dead at 46 s.
        worlds(&mut holds, (36, 45), carried(HE), |s| vec![body(HE, beside((s - 35) as f32 * 2.0)), body(1, beside(40.0))]);
        worlds(&mut holds, (46, 50), lies(beside(20.0)), |_| vec![dead(HE), body(1, beside(40.0))]);
        worlds(&mut holds, (51, 60), carried(1), |_| vec![dead(HE), body(1, beside(20.0))]);
        let json = holds.json().expect("a match with the artefact");
        // He stays from the world of 15 s to that of 40 s, when his dot is 10 m on.
        assert_eq!(values(&json["holds"][0], ["by", "s", "end", "died_staying", "stays_s"]), json!([0, 41.0, "death", false, 26.0]));
        assert_eq!(values(&json["holds"][1], ["by", "s", "end"]), json!([1, 9.0, "match"]));
        let lying = [0, 1].map(|k| values(&json["lying"][k], ["s", "left_by", "taken_by"]));
        assert_eq!(lying, [json!([5.0, null, 0]), json!([5.0, 0, 1])]);
        assert_eq!(json["people"], json!([HE]));
    }

    /// The lives that came within 10 m on his floor, those he ended and in how many of his kills he hit first; one on the floor
    /// above and one that lived a second beside him did not come.
    #[test]
    fn who_came_to_him_and_what_became_of_them() {
        let mut holds = Holds::default();
        let round = |s: u32| {
            vec![
                body(HE, HIS),
                body(1, beside(6.0)),
                body(2, beside(6.0) + Vec3::new(0.0, 4.0, 0.0)),
                body(3, beside(9.0)),
                if s == 4 { body(4, beside(3.0)) } else { dead(4) },
            ]
        };
        worlds(&mut holds, (0, 4), carried(HE), round);
        holds.death(&death((1, &[4_100]), (HE, &[4_400])));
        holds.death(&death((2, &[4_500]), (HE, &[4_400])));
        // Another's kill is none of his, nor his own death.
        holds.death(&death((3, &[4_100]), (1, &[])));
        holds.death(&death((HE, &[4_100]), (1, &[])));
        holds.world(5_000, carried(HE), &[body(HE, HIS), dead(1), dead(2), dead(3), dead(4)]);
        let json = holds.json().expect("a match with the artefact");
        assert_eq!(values(&json["holds"][0], ["kills", "hit_first", "came", "came_ended"]), json!([2, 1, 2, 1]));
    }

    /// A grenade at his place counts, one far off and his own do not.
    #[test]
    fn a_grenade_at_the_holders_place() {
        let mut holds = Holds::default();
        holds.grenade(1, HIS);
        worlds(&mut holds, (0, 5), carried(HE), |_| vec![body(HE, HIS)]);
        holds.grenade(1, beside(7.0));
        worlds(&mut holds, (6, 12), carried(HE), |_| vec![body(HE, HIS)]);
        for (by, away_m) in [(1, 7.0), (1, 9.0), (HE, 7.0)] {
            holds.grenade(by, beside(away_m));
        }
        let json = holds.json().expect("a match with the artefact");
        assert_eq!(values(&json["holds"][0], ["grenades", "grenades_staying"]), json!([2, 1]));
    }

    /// The yardstick looks at one world in five: the living time and the deaths of the others, those near him apart, his own, and
    /// who of those in the ring is on his floor.
    #[test]
    fn round_him_by_one_world_in_five() {
        let mut holds = Holds::default();
        let up = Vec3::new(0.0, 5.0, 0.0);
        worlds(&mut holds, (0, 10), carried(HE), |s| {
            vec![
                body(HE, HIS),
                if s < 7 { body(1, beside(12.0)) } else { dead(1) },
                if s < 7 { body(2, beside(30.0)) } else { dead(2) },
                body(3, beside(12.0) + up),
            ]
        });
        holds.world(15_000, lies(HIS), &[dead(HE), dead(1), dead(2), body(3, beside(12.0))]);
        let json = holds.json().expect("a match with the artefact");
        let round = &json["round"][0];
        // Looks at 0, 5, 10 and 15 s: three others live at the first two, one at the third.
        assert_eq!(values(round, ["held_s", "his_deaths", "others_s"]), json!([15.0, 1, 35.0]));
        assert_eq!(values(round, ["others_deaths", "door_deaths", "ring", "ring_on_floor"]), json!([2, 1, 5, 2]));
    }

    /// Offered to nobody for 3 s with a bot within 30 m: one line, with what each was told; the time goes on being counted. Offered to
    /// one, or with nobody near, none of it. What the stand-in is told counts for nothing.
    #[test]
    fn an_artefact_nobody_is_offered_has_one_line() {
        let near = |_: u32| vec![body(HE, beside(5.0)), body(1, beside(12.0)), body(2, beside(80.0))];
        let refuse = |holds: &mut Holds| {
            holds.asked(HE, Answer::Offered);
            holds.asked(1, Answer::Refused(Refusal::NoStand));
            holds.asked(2, Answer::Refused(Refusal::SetAside));
        };
        let unoffered = |holds: &Holds| holds.json().expect("a match with the artefact")["lying"][0]["unoffered_s"].as_f64();
        let mut holds = Holds::default();
        assert!(worlds(&mut holds, (0, 5), lies(HIS), near).is_empty(), "nobody was asked");
        refuse(&mut holds);
        let said = worlds(&mut holds, (6, 15), lies(HIS), near);
        assert_eq!(said, ["the artefact: at (50.0, 0.0, 50.0) it lies and is offered to nobody: bot 1, 12 m off: no floor takes it"]);
        assert_eq!(unoffered(&holds), Some(10.0));
        holds.asked(2, Answer::Offered);
        worlds(&mut holds, (16, 20), lies(HIS), near);
        assert_eq!(unoffered(&holds), Some(10.0), "bot 2 goes for it");
        // Bot 2 dies: what it was told goes with it.
        worlds(&mut holds, (21, 22), lies(HIS), |_| vec![body(1, beside(12.0)), dead(2)]);
        assert_eq!(unoffered(&holds), Some(12.0));
        // It goes before bot 1 could be there: nobody is left out.
        holds.asked(1, Answer::Refused(Refusal::TooFar { walk_s: 5.0, left_s: 4.0 }));
        worlds(&mut holds, (23, 26), lies(HIS), |_| vec![body(1, beside(12.0)), dead(2)]);
        assert_eq!(unoffered(&holds), Some(12.0));
        // It lies elsewhere now, with nobody near: another spell.
        let far = worlds(&mut holds, (27, 34), lies(beside(200.0)), near);
        assert!(far.is_empty(), "{far:?}");
        assert_eq!(holds.json().expect("a match with the artefact")["lying"][1]["unoffered_s"], json!(0.0));
    }

    /// In a match of two teams each goes for it on its own: what one team is offered is nothing to the other.
    #[test]
    fn an_artefact_one_team_is_not_offered() {
        let of = |place: Place, team: Team, feet: Vec3| Body { team: Some(team), ..body(place, feet) };
        let teams = |_: u32| {
            vec![of(1, Team::First, beside(12.0)), of(2, Team::First, beside(80.0)), of(3, Team::Second, beside(20.0)), of(4, Team::Second, beside(25.0))]
        };
        let mut holds = Holds::default();
        worlds(&mut holds, (0, 0), lies(HIS), teams);
        for (place, answer) in [(1, Answer::Offered), (2, Answer::Offered), (3, Answer::Refused(Refusal::SetAside)), (4, Answer::Refused(Refusal::NoStand))] {
            holds.asked(place, answer);
        }
        let said = worlds(&mut holds, (1, 10), lies(HIS), teams);
        let [line] = &said[..] else { panic!("{said:?}") };
        assert!(line.contains("it lies and is offered to nobody of team 1: bot 3, 20 m off: "), "{line}");
        assert!(line.contains("; bot 4, 25 m off: no floor takes it"), "{line}");
        holds.asked(4, Answer::Offered);
        worlds(&mut holds, (11, 20), lies(HIS), teams);
        assert_eq!(holds.json().expect("a match with the artefact")["lying"][0]["unoffered_s"], json!(10.0));
    }

    /// What zones keep every bot near from is told apart: one that no zone keeps off and is not sent is no such time.
    #[test]
    fn zones_keep_the_bots_from_it() {
        let near = |_: u32| vec![body(1, beside(12.0)), body(2, beside(20.0))];
        let shut = Answer::Refused(Refusal::for_zones_for_test());
        let mut holds = Holds::default();
        worlds(&mut holds, (0, 0), lies(HIS), near);
        holds.asked(1, shut);
        holds.asked(2, shut);
        worlds(&mut holds, (1, 10), lies(HIS), near);
        holds.asked(2, Answer::Refused(Refusal::SetAside));
        worlds(&mut holds, (11, 15), lies(HIS), near);
        let json = holds.json().expect("a match with the artefact");
        assert_eq!(values(&json["lying"][0], ["unoffered_s", "for_zones_s"]), json!([15.0, 10.0]));
    }

    /// Out of reach for zones is what no bot was ever offered, zones having kept one from it: one offer to one bot, and it was in reach.
    #[test]
    fn zones_put_it_out_of_reach() {
        let out_of_reach = |answers: &[Answer]| {
            let mut holds = Holds::default();
            worlds(&mut holds, (0, 0), lies(HIS), |_| vec![body(1, beside(12.0))]);
            for &answer in answers {
                holds.asked(1, answer);
            }
            holds.json().expect("a match with the artefact")["lying"][0]["out_of_reach_for_zones"].clone()
        };
        let (zones, too_far) = (Answer::Refused(Refusal::for_zones_for_test()), Answer::Refused(Refusal::TooFar { walk_s: 5.0, left_s: 4.0 }));
        assert_eq!(out_of_reach(&[zones, too_far]), json!(true));
        assert_eq!(out_of_reach(&[zones, Answer::Offered, zones]), json!(false));
        assert_eq!(out_of_reach(&[too_far]), json!(false));
        assert_eq!(out_of_reach(&[]), json!(false));
    }

    /// A match without the artefact has no line.
    #[test]
    fn no_artefact_no_line() {
        let mut holds = Holds::default();
        assert_eq!(holds.json(), None);
        holds.world(1_000, None, &[body(1, HIS)]);
        assert_eq!(holds.json(), None);
    }
}
