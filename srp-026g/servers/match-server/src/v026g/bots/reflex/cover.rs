//! Out of his sight (play 7): the hide and the peek from another angle, the reload in cover, the heal's walk to cover.

use mapdata::Vec3;

use super::super::geom::yaw_to;
use super::super::kin::{forward, wrap};
use super::super::know::Source;
use super::super::plays::heal::Wish as HealWish;
use super::super::rng::Rng;
use super::super::tactics::SpotQuery;
use super::super::tuning::CombatTuning;
use super::super::view::{Place, PlaceView, still_eye};
use super::{CombatTempo, Override, Reflex, Situation, ThinkView};

/// The floors a cover, hide or peek search weighs: off the leash the ring's samples, on it the unit's nearest stands.
const SPOT_SAMPLES: usize = 48;
use super::stats::hit_marks;

/// Fast cover dwell during a committed push/strike or paired duel on the same target: halves the
/// passive `(1000, 2000) ms` hide to `(450, 900) ms` while keeping `repeek_min_deg = 15°`.
const URGENT_HIDE_WAIT_MS: (u32, u32) = (450, 900);
/// Very short cover dwell when pressing a fair enemy vulnerability cue (`Reload`/`Use`/`PinPull`/`Switch`).
const VULN_HIDE_WAIT_MS: (u32, u32) = (200, 450);

pub(super) fn hide_wait_range(c: &CombatTuning, tempo: CombatTempo) -> (u32, u32) {
    if tempo.target_vulnerable {
        (
            c.hide_wait_ms.0.min(VULN_HIDE_WAIT_MS.0),
            c.hide_wait_ms.1.min(VULN_HIDE_WAIT_MS.1),
        )
    } else if tempo.in_push_commit || tempo.mate_fighting_same || tempo.target_flushed {
        (
            c.hide_wait_ms.0.min(URGENT_HIDE_WAIT_MS.0),
            c.hide_wait_ms.1.min(URGENT_HIDE_WAIT_MS.1),
        )
    } else {
        c.hide_wait_ms
    }
}

/// Deterministic-varied anti-pre-aim crouch-peek duration in `[450, 700]` ms for first contact
/// against an active `HeldLine` shooter (zero extra RNG draws).
pub(super) fn anti_preaim_duration_ms(me: Place, target: Place, now: u32) -> u32 {
    let hash = (me as u32)
        .wrapping_mul(2_654_435_761)
        ^ (target as u32).wrapping_mul(2_246_822_519)
        ^ (now / 500);
    450 + (hash % 251)
}

/// What [`Reflex::break_sight`] came to (the heal's cover walk counts the reasons it did not walk).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sought {
    /// A spot was found and the bot hides there.
    Began,
    /// Already hiding.
    Hiding,
    /// A push at an enemy's reload is on.
    Pushing,
    /// Not in a duel (no target and no hit within `duel_ms`).
    NotDuel,
    NoTactics,
    /// A carrier, or `hit_cover` off.
    Declined,
    /// No enemy it fights to hide from.
    NoEnemy,
    /// The ring of the search holds no spot hidden from him.
    NoSpot,
}

/// Why a heal press did or did not owe a cover walk, for the bench's counts (nothing decides by it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HealWhy {
    Walked,
    /// The think came more than `HEAL_WALK_LATE_MS` after the press.
    Late,
    Carrier,
    Throwing,
    /// The item's delay allows a walk shorter than the search's near edge.
    ShortReach,
    /// A known enemy within the wish's `enemy_m`.
    EnemyNear,
    Hiding,
    Pushing,
    NotDuel,
    NoTactics,
    NoEnemy,
    NoSpot,
}

/// The note of a heal press's walk: when the think made it, why, the nearest known enemy and the cover found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct HealNote {
    pub(crate) at: u32,
    pub(crate) why: HealWhy,
    /// The nearest known enemy (any track), m.
    pub(crate) enemy_m: Option<f32>,
    /// The distance to the spot walked to, m.
    pub(crate) cover_m: Option<f32>,
}

/// [reload in cover] A tactical reload due while a known enemy has a line of fire to the bot
/// ([`CombatTuning::reload_in_cover`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum ReloadCover {
    /// None is due in a line, or the think has not come to it yet: the reload waits while a known enemy has the line.
    #[default]
    Free,
    /// On the way to a spot out of their fire, from this enemy's place: the reload begins there, or as soon as neither that
    /// place nor a known enemy's has the line. The place stays known on the way whatever its track's age (the way ends at
    /// the spot or with `hide_give_up_ms`).
    Going { who: Place, at: Vec3 },
    /// No spot, a carrier or a push: where it stands, as before.
    Here,
}

/// Play 7's steps.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Cover {
    #[default]
    Open,
    Hiding {
        at: Vec3,
        enemy: Vec3,
        started: u32,
        arrived: Option<u32>,
        wait_ms: u32,
        /// Back at another angle after the wait (else only the wait).
        repeek: bool,
    },
    Peeking {
        at: Vec3,
        until: u32,
    },
}

/// A heal cover walk counts as on for this long after it begins, ms (the
/// bench's situation bit).
#[cfg(test)]
const HEAL_WALKING_MS: u32 = 1_600;

/// A heal press owes its cover walk only if the think comes within this, ms
/// (a late walk would not use the item's delay).
const HEAL_WALK_LATE_MS: u32 = 600;

/// Play 7: whether a peek from `spot` is another angle on `enemy` than the
/// last one, from `last`.
pub(super) fn another_angle(enemy: Vec3, last: Vec3, spot: Vec3, c: &CombatTuning) -> bool {
    wrap(yaw_to(enemy, spot) - yaw_to(enemy, last)).abs() >= c.repeek_min_deg.to_radians()
        || spot.distance_xz(last) >= c.repeek_min_m
}

impl Reflex {
    /// Where play 7 (the hide from an outranging enemy) is: "open", "hiding" (walking to the spot or waiting at it) or
    /// "peeking" (back at another angle). For the bench's tallies.
    pub(crate) fn cover_state(&self) -> &'static str {
        match self.maneuver.cover {
            Cover::Open => "open",
            Cover::Hiding { .. } => "hiding",
            Cover::Peeking { .. } => "peeking",
        }
    }

    /// [A302 camper calibration, bench only] The hide a hit began is dropped (`SRP_BENCH_CAMPER_HOLD_FIRE`).
    #[cfg(test)]
    pub(crate) fn bench_open_cover(&mut self) {
        if matches!(self.maneuver.cover, Cover::Hiding { .. }) {
            self.maneuver.cover = Cover::Open;
        }
    }

    /// [measure] The bot's own gates before its tick: the play allows no
    /// fire; a jump is held (by the source [`Self::jumped`] noted).
    /// The heal habit's word for this tick (`None`: nothing to press).
    pub(crate) fn set_heal(&mut self, wish: Option<HealWish>) {
        self.heal.heal_wish = wish;
    }

    /// A heal cover walk begun within the last 1.6 s of the last tick (the
    /// bench's situation bit).
    #[cfg(test)]
    pub(crate) fn heal_walking(&self) -> bool {
        matches!((self.heal.heal_walk_at, self.moment.last_tick), (Some(at), Some(now)) if now < at + HEAL_WALKING_MS)
    }

    /// Play 7: hit in a duel: to a spot near by hidden from the enemy
    /// (`hit`: from the hit's threat, if it has one), then back at another
    /// angle if `repeek`. Hit from a marker's direction alone: to a spot
    /// with cover that way, and only the wait.
    pub(super) fn break_sight(
        &mut self,
        look: ThinkView<'_, '_>,
        hit: bool,
        repeek: bool,
        hide_m: (f32, f32),
        c: &CombatTuning,
        rng: &mut Rng,
    ) -> Sought {
        let ThinkView { me, sit, memory, now } = look;
        if matches!(self.maneuver.cover, Cover::Hiding { .. }) {
            return Sought::Hiding;
        }
        if self.maneuver.push.is_some_and(|p| now < p.until) {
            return Sought::Pushing;
        }
        if now >= self.maneuver.duel_until {
            return Sought::NotDuel;
        }
        let Some(tactics) = sit.tactics else {
            return Sought::NoTactics;
        };
        let still_wait =
            |rng: &mut Rng| rng.range(c.still_wait_ms.0 as f32, c.still_wait_ms.1 as f32) as u32;
        if let Some(threat) = self.looks.threat.filter(|t| hit && t.hit && now < t.until)
            && let Some(toward) = threat.bearing
        {
            // A carrier keeps its way home.
            if sit.view.objective().keeps_way(me) {
                hit_marks::add(me.side, hit_marks::Mark::CoverDeclined);
                return Sought::Declined;
            }
            let spread = c.hit_bearing_error_deg.to_radians();
            let covered = |at: Vec3| {
                let eye = still_eye(at, false);
                [-spread, 0.0, spread].iter().all(|k| {
                    let [fx, fz] = forward(toward + k);
                    let dir = Vec3::new(fx, 0.0, fz);
                    // Cover is what stops the shooter's bullet on that bearing: the bullet from `hit_cover_m` out along it
                    // does not keep the share over the rule's by the time it reaches the eye.
                    match sit.cover {
                        Some(rule) => !tactics.shot_reaches(Some(rule), eye + dir * c.hit_cover_m, eye),
                        None => super::super::rays::ray_hits(&tactics.world.sight, eye, dir, c.hit_cover_m),
                    }
                })
            };
            let spot = match sit.leashed {
                // On a leash: the unit's stands, nearest first.
                Some(leashed) => leashed.stands(tactics, me.feet, now, SPOT_SAMPLES).into_iter().find(|&at| covered(at)),
                None => {
                    let query = SpotQuery {
                        side: sit.side,
                        samples: SPOT_SAMPLES,
                        ..SpotQuery::ring(me.feet, hide_m.0, hide_m.1)
                    };
                    // Every floor sampled, nearest first (no rays in `spots`
                    // without a sight test: the cover rays are these).
                    tactics.spots(&query, now, query.samples, rng).into_iter().map(|spot| spot.at).find(|&at| covered(at))
                }
            };
            let Some(spot) = spot else {
                hit_marks::add(me.side, hit_marks::Mark::CoverNoSpot);
                return Sought::NoSpot;
            };
            hit_marks::add(me.side, hit_marks::Mark::CoverBegan);
            self.maneuver.cover = Cover::Hiding {
                at: spot,
                enemy: threat.at,
                started: now,
                arrived: None,
                wait_ms: still_wait(rng),
                repeek: false,
            };
            return Sought::Began;
        }
        // One with free hands keeps its way before the enemy it fights too, for it shoots back.
        if sit.view.objective().keeps_way(me) && !me.carried.hands_full() {
            return Sought::Declined;
        }
        // The enemy it fights: hit, the threat that shot it (not the
        // target it sees); else the target, else the last one seen.
        let threat = self
            .looks.threat
            .filter(|t| hit && t.hit && now < t.until)
            .map(|t| t.at);
        let enemy = threat
            .or_else(|| {
                self.engage.target
                    .and_then(|target| memory.seen(target, now, sit.view.clock))
                    .map(|t| t.at())
            })
            .or_else(|| {
                memory
                    .tracks()
                    .iter()
                    .filter(|t| t.source == Source::Seen)
                    .max_by_key(|t| t.time)
                    .map(|t| t.at)
            });
        let Some(enemy) = enemy else {
            return Sought::NoEnemy;
        };
        let spot = match sit.leashed {
            // On a leash: the nearest of the unit's stands out of his fire.
            Some(leashed) => leashed
                .stands(tactics, me.feet, now, SPOT_SAMPLES)
                .into_iter()
                .find(|&at| !tactics.shot_reaches(sit.cover, still_eye(enemy, false), still_eye(at, false))),
            None => {
                let query = SpotQuery {
                    out_of_fire_of: Some(enemy),
                    cover: sit.cover,
                    side: sit.side,
                    samples: SPOT_SAMPLES,
                    ..SpotQuery::ring(me.feet, hide_m.0, hide_m.1)
                };
                tactics.spots(&query, now, 1, rng).first().map(|spot| spot.at)
            }
        };
        if let Some(spot) = spot {
            self.maneuver.last_peek = Some(me.feet);
            let wait_ms = if repeek {
                let mut tempo = sit.tempo;
                if me.health < 0.45 || self.dry() {
                    tempo.target_vulnerable = false;
                }
                let (lo, hi) = hide_wait_range(c, tempo);
                rng.range(lo as f32, hi as f32) as u32
            } else {
                still_wait(rng)
            };
            self.maneuver.cover = Cover::Hiding {
                at: spot,
                enemy,
                started: now,
                arrived: None,
                wait_ms,
                repeek,
            };
            return Sought::Began;
        }
        Sought::NoSpot
    }

    /// [reload in cover] At a think: the known enemy whose place has a line of fire to the bot, and a tactical reload due in
    /// such a line sent to cover ([`CombatTuning::reload_in_cover`]).
    pub(super) fn reload_in_cover(&mut self, look: ThinkView<'_, '_>, c: &CombatTuning, rng: &mut Rng) {
        let ThinkView { me, sit, memory, now } = look;
        self.cover_reload.known_line = None;
        let Some(tactics) = sit.tactics else {
            return;
        };
        // The enemies its own or its team's senses placed within the duel's length whose place has a line of fire to it (the
        // hide's own test, from his eye to its own), the nearest first.
        let eye = still_eye(me.feet, me.crouched());
        let mut lines: Vec<(Place, Vec3)> = memory
            .tracks()
            .iter()
            .filter_map(|track| track.own.filter(|&(_, time)| now.saturating_sub(time) <= c.duel_ms).map(|(at, _)| (track.who, at)))
            .filter(|&(_, at)| tactics.shot_reaches(sit.cover, still_eye(at, false), eye))
            .collect();
        lines.sort_by(|a, b| a.1.distance_xz(me.feet).total_cmp(&b.1.distance_xz(me.feet)));
        self.cover_reload.known_line = lines.first().copied();
        // On the way to cover the place it goes from counts while it has the line, whatever its track's age.
        if let ReloadCover::Going { who, at } = self.cover_reload.reload_cover
            && self.cover_reload.known_line.is_none()
            && tactics.shot_reaches(sit.cover, still_eye(at, false), eye)
        {
            self.cover_reload.known_line = Some((who, at));
        }
        // A tactical reload is due (as `Self::reload` asks): rounds in the weapon and to load, its share fired, nobody seen
        // for the idle time, the hands free.
        let last_seen = self.engage.last_seen;
        let busy_until = self.gun.busy_until;
        let held = self.hands().held();
        let fired = held.gun.magazine - held.rounds;
        let some = ((held.gun.magazine as f32 * c.reload_some_share).ceil() as u32).max(1);
        let due = held.rounds > 0 && held.loadable() > 0 && fired >= some && now >= busy_until && now >= last_seen + c.reload_idle_ms;
        if !due {
            self.cover_reload.reload_cover = ReloadCover::Free;
            return;
        }
        if self.cover_reload.reload_cover != ReloadCover::Free {
            return;
        }
        let Some((who, at)) = self.cover_reload.known_line else {
            return;
        };
        let off_m = at.distance_xz(me.feet);
        // A carrier keeps its way home, a push its way: where it stands, as before.
        if sit.view.objective().keeps_way(me) || self.maneuver.push.is_some_and(|p| now < p.until) {
            self.cover_reload.reload_cover = ReloadCover::Here;
            self.cover_reload.reload_cover_stats.kept_way += 1;
            return;
        }
        // A hide under way is the cover.
        if matches!(self.maneuver.cover, Cover::Hiding { .. }) {
            self.cover_reload.reload_cover = ReloadCover::Going { who, at };
            return;
        }
        // The spot is out of the fire of each of them.
        let out_of_fire = |spot: Vec3, from: &[(Place, Vec3)]| {
            let to = still_eye(spot, false);
            from.iter().all(|&(_, other)| !tactics.shot_reaches(sit.cover, still_eye(other, false), to))
        };
        let spot = match sit.leashed {
            // On a leash: the nearest of the unit's stands out of the known line's fire and each other's.
            Some(leashed) => leashed
                .stands(tactics, me.feet, now, SPOT_SAMPLES)
                .into_iter()
                .find(|&spot| out_of_fire(spot, &[(who, at)]) && out_of_fire(spot, &lines)),
            None => {
                let query = SpotQuery {
                    out_of_fire_of: Some(at),
                    cover: sit.cover,
                    side: sit.side,
                    samples: SPOT_SAMPLES,
                    ..SpotQuery::ring(me.feet, c.hide_m.0, c.hide_m.1)
                };
                // Every floor sampled, the nearest first (the query's own test is the first one's).
                let others = lines.get(1..).unwrap_or_default();
                tactics.spots(&query, now, query.samples, rng).into_iter().map(|spot| spot.at).find(|&spot| out_of_fire(spot, others))
            }
        };
        match spot {
            Some(spot) => {
                self.maneuver.last_peek = Some(me.feet);
                self.maneuver.cover = Cover::Hiding {
                    at: spot,
                    enemy: at,
                    started: now,
                    arrived: None,
                    wait_ms: rng.range(c.hide_wait_ms.0 as f32, c.hide_wait_ms.1 as f32) as u32,
                    repeek: true,
                };
                self.cover_reload.reload_cover = ReloadCover::Going { who, at };
                self.cover_reload.reload_cover_stats.went += 1;
                self.worth.worth_notes.push(format!(
                    "goes to cover to reload: enemy {who}, known {off_m:.1} m off, has a line of fire to it ({} known with one); the spot is {:.1} m off",
                    lines.len(),
                    spot.distance_xz(me.feet)
                ));
            }
            None => {
                self.cover_reload.reload_cover = ReloadCover::Here;
                self.cover_reload.reload_cover_stats.no_spot += 1;
                self.worth.worth_notes.push(format!(
                    "reloads where it stands: no spot within {:.0} m out of the fire of enemy {who}, known {off_m:.1} m off ({} known with a line)",
                    c.hide_m.1,
                    lines.len()
                ));
            }
        }
    }

    /// [reload in cover] The bot runs for the cover of its reload with the view on its way, sights down: counted and noted
    /// once a hide.
    pub(super) fn ran_for_cover(&mut self) {
        if let Cover::Hiding { started, .. } = self.maneuver.cover
            && self.cover_reload.ran_hide != Some(started)
        {
            self.cover_reload.ran_hide = Some(started);
            self.cover_reload.reload_cover_stats.ran += 1;
            self.worth.worth_notes.push("runs for cover looking where it goes, sights down".to_owned());
        }
    }

    /// Play 7 on: there, waited, then back at another angle.
    pub(super) fn cover_steps(
        &mut self,
        me: &PlaceView,
        sit: &Situation,
        now: u32,
        c: &CombatTuning,
        rng: &mut Rng,
    ) {
        match self.maneuver.cover {
            Cover::Open => {}
            Cover::Hiding {
                at,
                enemy,
                started,
                arrived,
                wait_ms,
                repeek,
            } => match arrived {
                None if me.feet.distance_xz(at) <= 1.2 => {
                    log::trace!(
                        "reflex: arrived at Cover::Hiding spot ({:.1}, {:.1}) at {now} ms",
                        at.x,
                        at.z
                    );
                    self.maneuver.cover = Cover::Hiding {
                        at,
                        enemy,
                        started,
                        arrived: Some(now),
                        wait_ms,
                        repeek,
                    };
                }
                None if now >= started + c.hide_give_up_ms => self.maneuver.cover = Cover::Open,
                None => {}
                // [reload in cover] The wait lasts while the reload runs: the peek's spot is chosen to see the enemy.
                Some(arrived)
                    if now >= arrived + wait_ms
                        && self.gun.reload_note.is_some_and(|note| note.at <= now && now < note.until) =>
                {
                    let reload_at = self.gun.reload_note.map(|note| note.at);
                    if self.cover_reload.held_reload != reload_at {
                        self.cover_reload.held_reload = reload_at;
                        self.cover_reload.reload_cover_stats.held += 1;
                        self.worth.worth_notes.push("its hide lasts for its reload: no peek with the weapon not loaded".to_owned());
                    }
                }
                Some(arrived) if now >= arrived + wait_ms => {
                    self.maneuver.cover = Cover::Open;
                    // Dry: nothing to peek for; only the wait asked.
                    if self.dry() || !repeek {
                        return;
                    }
                    let Some(tactics) = sit.tactics else {
                        return;
                    };
                    let last = self.maneuver.last_peek;
                    let another = |spot: Vec3| last.is_none_or(|last| another_angle(enemy, last, spot, c));
                    let spot = match sit.leashed {
                        // On a leash: the nearest of the unit's stands that sees him, at another angle.
                        Some(leashed) => leashed.stands(tactics, at, now, SPOT_SAMPLES).into_iter().find(|&spot| {
                            another(spot) && tactics.sees(still_eye(spot, true), enemy + Vec3::new(0.0, 1.0, 0.0))
                        }),
                        None => {
                            let query = SpotQuery {
                                sight_to: Some(enemy),
                                side: sit.side,
                                samples: SPOT_SAMPLES,
                                ..SpotQuery::ring(at, c.peek_m.0, c.peek_m.1)
                            };
                            tactics.spots(&query, now, 8, rng).into_iter().map(|spot| spot.at).find(|&spot| another(spot))
                        }
                    };
                    if let Some(spot) = spot {
                        self.maneuver.last_peek = Some(spot);
                        self.maneuver.cover = Cover::Peeking {
                            at: spot,
                            until: now + c.peek_ms,
                        };
                    }
                }
                Some(_) => {}
            },
            Cover::Peeking { at, until } => {
                if now >= until || me.feet.distance_xz(at) <= 1.0 {
                    self.maneuver.cover = Cover::Open;
                }
            }
        }
    }

    pub(super) fn heal_press(&mut self, over: &mut Override, me: &PlaceView, now: u32) {
        let Some(wish) = self.heal.heal_wish.take() else {
            return;
        };
        if me.carried.hands_full() || self.grenades.throw.is_some() || self.smoke.smoke_throw.is_some() {
            log::trace!(
                "reflex: heal_press held off (carrying={}, throw={}, smoke_throw={})",
                me.carried.hands_full(),
                self.grenades.throw.is_some(),
                self.smoke.smoke_throw.is_some()
            );
            return;
        }
        over.keys |= wish.key;
        self.heal.heal_presses += 1;
        self.heal.heal_walk = Some((wish, now));
    }

    /// The walk owed to a heal press: in a duel, hidden from the enemy it
    /// fights, within the item's delay of walking (the reflex's own cover
    /// search, [`Self::break_sight`]); not with a known enemy within the
    /// wish's `enemy_m`, not a carrier, not while it already hides, and
    /// gone if the think came too late to use the delay.
    pub(super) fn heal_cover(&mut self, wish: HealWish, pressed_at: u32, look: ThinkView<'_, '_>, c: &CombatTuning, rng: &mut Rng) {
        let ThinkView { me, sit, memory, now } = look;
        let enemy_m = memory
            .tracks()
            .iter()
            .map(|t| t.at.distance_xz(me.feet))
            .min_by(f32::total_cmp);
        let mut note = HealNote {
            at: now,
            why: HealWhy::Walked,
            enemy_m,
            cover_m: None,
        };
        let refused = if now > pressed_at + HEAL_WALK_LATE_MS {
            Some(HealWhy::Late)
        } else if me.carried.hands_full() || sit.view.objective().keeps_way(me) {
            Some(HealWhy::Carrier)
        } else if self.grenades.throw.is_some() {
            Some(HealWhy::Throwing)
        } else if wish.reach_m < c.hide_m.0 {
            Some(HealWhy::ShortReach)
        } else if enemy_m.is_some_and(|m| m <= wish.enemy_m) {
            Some(HealWhy::EnemyNear)
        } else {
            None
        };
        if let Some(why) = refused {
            note.why = why;
            self.heal.heal_note = Some(note);
            return;
        }
        let sought =
            self.break_sight(look, false, false, (c.hide_m.0, wish.reach_m), c, rng);
        note.why = match sought {
            Sought::Began => HealWhy::Walked,
            Sought::Hiding => HealWhy::Hiding,
            Sought::Pushing => HealWhy::Pushing,
            Sought::NotDuel => HealWhy::NotDuel,
            Sought::NoTactics => HealWhy::NoTactics,
            Sought::Declined => HealWhy::Carrier,
            Sought::NoEnemy => HealWhy::NoEnemy,
            Sought::NoSpot => HealWhy::NoSpot,
        };
        if let (Sought::Began, Cover::Hiding { at, .. }) = (sought, self.maneuver.cover) {
            note.cover_m = Some(at.distance_xz(me.feet));
            self.heal.heal_walks += 1;
            self.heal.heal_walk_at = Some(now);
        }
        self.heal.heal_note = Some(note);
    }

    /// The last heal press's walk note (the bench reads it; nothing decides by it).
    #[cfg(test)]
    pub(crate) fn heal_note(&self) -> Option<HealNote> {
        self.heal.heal_note
    }
}
