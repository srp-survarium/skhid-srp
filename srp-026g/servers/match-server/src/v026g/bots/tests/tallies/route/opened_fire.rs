//! Whether a bot opens fire at a man leaves hide, by how much of him they hide: the curve a live match's people are measured by.
//!
//! Once a world (1 s), each bot that has not fired for a second and each living enemy within [`FAR_M`] in front of it
//! ([`WITHIN_DEG`] of its view) whose chest a clear line leads to (no wall, no smoke) are a case. It opened fire if the next
//! enemy it fires at within the second after is this one. The cases go by crew, by whether the line had just opened to a man
//! silent for [`SILENT_MS`] (then the bot had to find him by eye), by the share of him hidden ([`BANDS`]) and by his distance: far men are
//! fired at less anyway, so a hidden man is held against an open one at the same distance (`open_fire_read.py`).
//!
//! Counted from the stand-in's bodies between the polls: nothing here is a bot's work, its rays or its time.

use std::collections::BTreeMap;

use super::*;
use crate::v026g::bots::smoke::Clouds;

/// The farthest man counted, metres; and the widest off the bot's view, degrees.
const FAR_M: f32 = 120.0;
const WITHIN_DEG: f32 = 35.0;
/// A bot that fired within this has its fight already, ms.
const RESTED_MS: u32 = 1_000;
/// A man who has not fired for this long gives nothing away by it, ms.
const SILENT_MS: u32 = 5_000;
/// Where each band of the hidden share begins; the first is a man in the open.
const BANDS: [f32; 7] = [0.0, 0.05, 0.10, 0.25, 0.50, 0.70, 0.85];
/// The bands of distance, metres.
const STEP_M: f32 = 10.0;

/// What a case is held against the others by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Kind {
    crew: usize,
    /// The line had just opened and he had been silent.
    fresh: bool,
    band: usize,
    /// His distance in steps of [`STEP_M`].
    steps: usize,
}

/// A bot as the last ticks showed it.
#[derive(Clone, Debug, Default)]
struct Shooter {
    /// Its last shot at anybody, and the first man it has fired at since the last world.
    fired: Option<(Place, u32)>,
    first: Option<Place>,
    /// The cases of the last world, and the enemies it had a clear line to then.
    cases: Vec<(Place, Kind)>,
    lines: Vec<Place>,
}

#[derive(Default)]
pub(super) struct OpenedFire {
    shooters: Vec<Shooter>,
    /// By kind, the cases and those of them fired at.
    counts: BTreeMap<Kind, (u32, u32)>,
}

impl OpenedFire {
    pub(super) fn new(bodies: usize) -> Self {
        Self { shooters: vec![Shooter::default(); bodies], ..Self::default() }
    }

    fn fired(&mut self, place: Place, last: Option<(Place, u32)>) {
        let shooter = &mut self.shooters[place];
        if last != shooter.fired {
            shooter.fired = last;
            shooter.first = shooter.first.or(last.map(|(who, _)| who));
        }
    }

    /// Whether `place` has not fired in the `ms` before `now`.
    fn silent(&self, place: Place, now: u32, ms: u32) -> bool {
        self.shooters[place].fired.is_none_or(|(_, at)| now.saturating_sub(at) > ms)
    }

    /// The last world's cases of `place` are settled.
    fn settle(&mut self, place: Place) {
        let shooter = &mut self.shooters[place];
        let first = shooter.first.take();
        for (who, kind) in std::mem::take(&mut shooter.cases) {
            let (cases, opened) = self.counts.entry(kind).or_default();
            *cases += 1;
            *opened += u32::from(first == Some(who));
        }
    }

    /// A clear line of this world from `place` to `who`, `off_m` away; `hidden` asks how much of him leaves hide, `ahead` says
    /// whether he is in the bot's view.
    fn line_to(&mut self, (place, crew): (Place, usize), who: Place, off_m: f32, now: u32, ahead: bool, hidden: impl FnOnce() -> f32) {
        let opened = !self.shooters[place].lines.contains(&who);
        if ahead && self.silent(place, now, RESTED_MS) {
            let share = hidden();
            let kind = Kind {
                crew,
                fresh: opened && self.silent(who, now, SILENT_MS),
                band: BANDS.iter().rposition(|&from| share >= from).unwrap_or(0),
                steps: (off_m / STEP_M) as usize,
            };
            self.shooters[place].cases.push((who, kind));
        }
    }
}

impl RouteTopic for OpenedFire {
    fn tick(&mut self, _run: &RouteRun, at: &TickAt<'_>) {
        if let Some(bot) = at.bots.bots[at.place].as_ref() {
            self.fired(at.place, bot.reflex.last_fired());
        }
    }

    fn world(&mut self, _run: &RouteRun, game: &Game, bots: &Bots) {
        let (Some(tactics), now) = (bots.tactics.as_ref(), game.tick) else {
            return;
        };
        let clouds = Clouds::new(bots.tracker.clouds().to_vec());
        for (place, body) in game.bodies.iter().enumerate() {
            self.settle(place);
            let mut lines = Vec::new();
            let (eye, look) = (Game::eye(body), Game::use_dir(body));
            for (who, him) in game.bodies.iter().enumerate() {
                let (to, off_m) = (Game::chest(him) - eye, him.feet.distance_xz(body.feet));
                if bots.bots[place].is_none() || !body.alive || !him.alive || him.side == body.side || off_m >= FAR_M {
                    continue;
                }
                let veil = clouds.veil(now, &bots.sides.tuning_of(Scope::whole(body.side)).smoke);
                if veil.hides(eye, Game::chest(him)) || !tactics.world.sight.visible(eye, Game::chest(him)) {
                    continue;
                }
                lines.push(who);
                let ahead = to.dot(look) >= to.length() * WITHIN_DEG.to_radians().cos();
                self.line_to((place, body.crew.index()), who, off_m, now, ahead, || {
                    tactics.leaves.hidden(eye, him.feet, him.keys & key::CROUCH != 0)
                });
            }
            self.shooters[place].lines = lines;
        }
    }

    /// A line of its own, and none in a match whose leaves hid nobody: `[crew, just opened, band, steps, cases, opened]` a row.
    fn line(&mut self, _run: &RouteRun, _line: &mut Line) {
        if self.counts.keys().all(|kind| kind.band == 0) {
            return;
        }
        let rows: Vec<serde_json::Value> = self
            .counts
            .iter()
            .map(|(kind, (cases, opened))| {
                serde_json::json!([kind.crew, u8::from(kind.fresh), kind.band, kind.steps, cases, opened])
            })
            .collect();
        let bands = BANDS.map(|from| (from * 100.0).round() as u32);
        eprintln!("  opened fire by hidden share: {}", serde_json::json!({ "bands": bands, "rows": rows }));
    }
}

/// A man behind leaves is held apart from one in the open, a line that has just opened to a silent man from one open before, and only
/// the first man fired at within the second counts as opened at.
#[test]
fn opened_fire_goes_by_the_hidden_share_and_the_line() {
    let kind = |fresh: bool, band: usize| Kind { crew: 1, fresh, band, steps: 2 };
    let mut topic = OpenedFire::new(3);
    let bot = (0, 1);
    // The first world: two men, both lines new; it fires at the second, who is half hidden, and then at the first.
    topic.line_to(bot, 1, 21.0, 1_000, true, || 0.0);
    topic.line_to(bot, 2, 29.0, 1_000, true, || 0.6);
    topic.shooters[0].lines = vec![1, 2];
    topic.fired(0, Some((2, 1_200)));
    topic.fired(0, Some((1, 1_900)));
    topic.settle(0);
    // The next: it has just fired, so there is no case; a man out of its view is none either.
    topic.line_to(bot, 1, 21.0, 2_000, true, || 0.0);
    topic.line_to(bot, 2, 29.0, 9_000, false, || panic!("asked of a man out of view"));
    topic.settle(0);
    // A line open before, and one just opened to a man who fired two seconds ago.
    topic.line_to(bot, 1, 21.0, 10_000, true, || 0.9);
    topic.shooters[0].lines.clear();
    topic.fired(2, Some((0, 8_000)));
    topic.line_to(bot, 2, 29.0, 10_000, true, || 0.04);
    topic.settle(0);
    let counts: Vec<(Kind, (u32, u32))> = topic.counts.into_iter().collect();
    assert_eq!(
        counts,
        [(kind(false, 0), (1, 0)), (kind(false, 6), (1, 0)), (kind(true, 0), (1, 0)), (kind(true, 4), (1, 1))]
    );
}
