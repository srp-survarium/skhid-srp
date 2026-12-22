//! What the bots did over the match, for its log: the report lines and the counts behind them. The counters' lines are
//! [`Bots::drift_report`]'s (`counters.rs`).

use survarium::v026g::maps::Sides;

#[cfg(test)]
use super::super::{trap_react, traps};
use super::super::side::Crew;
#[cfg(any(test, feature = "client-test"))]
use super::super::trap_know;
use super::super::view::{Clock, PlaceView};
use super::super::{Bot, Bots, guns, reflex, smoke, stock, threat};

impl Bots {
    /// A count of every bot, summed by crew ([`super::super::side_states::SideStates::by_crew`]).
    pub(in super::super) fn by_crew<S: Default>(&self, mut add: impl FnMut(&mut S, &Bot)) -> [S; Crew::MOST] {
        self.sides.by_crew(self.bots.iter().flatten().map(|bot| (bot.side, bot)), |sum, bot| add(sum, bot))
    }

    /// The pantry counts by crew as the match-end log line (`the bots' pockets: ...`).
    pub(crate) fn pocket_report(&self) -> String {
        self.sides.crew_lines(&self.pantry_counts(), stock::PantryCounts::line)
    }

    /// [Gap 3] What the worlds did to the bots' gun ledgers, summed by crew, as the match-end log line
    /// (`the bots' guns: ...`, [`guns::GunReads::line`]).
    pub(crate) fn gun_report(&self) -> String {
        self.sides.crew_lines(&self.by_crew(|sum: &mut guns::GunReads, bot| *sum += bot.gun_reads()), guns::GunReads::line)
    }

    /// [range-fire] The bots' bursts summed by crew, as the match-end log line (`the bots' bursts: ...`,
    /// [`reflex::BurstStats::line`]).
    pub(crate) fn burst_report(&self) -> String {
        self.sides.crew_lines(&self.by_crew(|sum: &mut reflex::BurstStats, bot| sum.add(&bot.burst_stats())), reflex::BurstStats::line)
    }

    /// [G624] The bots' grenade throws summed by crew, as the match-end log line (`the bots' grenade landings:
    /// ...`, [`reflex::GrenadeStats::landing_line`]): the flown rest against the old roll's, the refusals by reason.
    pub(crate) fn landing_report(&self) -> String {
        self.sides.crew_lines(&self.by_crew(|sum: &mut reflex::GrenadeStats, bot| sum.add(&bot.grenade_stats())), reflex::GrenadeStats::landing_line)
    }

    /// What every bot's pantry has done, summed by crew ([`stock::PantryCounts`]).
    pub(crate) fn pantry_counts(&self) -> [stock::PantryCounts; Crew::MOST] {
        self.by_crew(|sum: &mut stock::PantryCounts, bot| *sum += bot.features.stock.pantry.counts())
    }

    /// [A391] The match-end line `the bots' Breaches: ...`, a part a team; none where every player is alone, since a Breach takes
    /// mates.
    pub(crate) fn breach_report(&self) -> Option<String> {
        if self.sides.shape() == Sides::Own {
            return None;
        }
        let line = |c: &threat::BreachCounts| {
            format!(
                "spawn-exit spots due {}, opened {}, went {}, throws asked {}; battery lines due {}, refused {}, took over a Flank {}, seen empty {}",
                c.spawn_exit_due, c.opened, c.went, c.throws_asked, c.battery_due, c.battery_refused, c.battery_takeovers, c.battery_cleared
            )
        };
        Some(self.sides.iter().map(|state| format!("{}: {}", state.side, line(&state.features.threat.breach_counts))).collect::<Vec<_>>().join("; "))
    }

    /// [own base] The match-end smoke line: by crew, the smoke keys seen, the clouds placed and those dropped (the
    /// tracker's [`smoke::SmokeCounts`]; a team's humans' too, a lone human's in no crew's), and the bots' plans refused for
    /// holding the team's own container or a battery of ours lying loose, by rule ([`smoke::SmokeRule`]).
    pub(crate) fn smoke_report(&self) -> String {
        let thrown = self.sides.by_crew(self.tracker.smokes(), |sum: &mut smoke::SmokeCounts, one| *sum += one);
        self.sides
            .crew_names()
            .zip(&thrown)
            .enumerate()
            .map(|(crew, (name, counts))| {
                let bots = || self.bots.iter().flatten().filter(|bot| self.sides.of(bot.side).crew.index() == crew);
                let refused = smoke::OwnBaseRefusals::sum(bots().map(|bot| &bot.smokes.own_base_smokes));
                let by_rule = smoke::SmokeRule::ALL
                    .iter()
                    .map(|rule| format!("{} {}", rule.name(), refused[rule.index()]))
                    .collect::<Vec<_>>()
                    .join(", ");
                let toxic_ends: u32 = bots().map(|bot| bot.reflex.toxic_hold_ends()).sum();
                format!(
                    "{name}: smoke keys {}, clouds {}, dropped {} (patch 180: held by Dense Smoke {}, toxic {}, Dead Man's Switch {}; cloud holds a toxic cloud ended {toxic_ends}), where placed: {} on their grenade at rest, {} on a last sighting moving ({} at rest later), {} by a blast after the predicted pour, {} with no grenade (dropped at the blast), {} dead-hand; plans refused over our own container or batteries [{by_rule}]",
                    counts.thrown,
                    counts.clouds,
                    counts.dropped,
                    counts.held,
                    counts.toxic,
                    counts.switch,
                    counts.bodies_seen,
                    counts.last_seen,
                    counts.last_rested,
                    counts.late_paired,
                    counts.no_grenade,
                    counts.dead_hand
                )
            })
            .collect::<Vec<_>>()
            .join("; ")
    }

    /// [item 4] The base rule's entries over the match as the match-end log line: added, and those that moved the spawn
    /// rule's end later, a world and a bot each.
    pub(crate) fn base_report(&self) -> String {
        format!(
            "added {}, ends moved later {}, protection ended by a shot {}",
            self.base_counts.0, self.base_counts.1, self.shot_ends
        )
    }

    /// [Gap 14] The bots' new last hits so far: those the worlds showed to be an enemy's, the others, and the bots' worlds
    /// with no statistics (read by the old rule).
    pub(crate) fn hit_kinds(&self) -> (u32, u32, u32) {
        self.bots.iter().flatten().fold((0, 0, 0), |(enemy, other, unread), bot| {
            (enemy + bot.hits.hit_kind.enemy, other + bot.hits.hit_kind.other, unread + bot.hits.hit_kind.unread)
        })
    }

    /// A match of single players: a line a human, for how hard the bots are to him (the first live week sets the dial's band by
    /// it): his place on the table by the mode's own count, his kills a minute of his time in the match (`in_match_ms`, by place),
    /// and where the dial has been. None in a match of two teams.
    pub(crate) fn human_lines(&self, now: u32, in_match_ms: &[u32]) -> Vec<String> {
        let clock = Clock { clock: now, time_left_s: 0.0, total_s: 0.0, playing: false };
        let view = self.tracker.view(&clock, &self.sides.match_wide().kin, None);
        let progress = |p: &PlaceView| view.objective().progress(&view, p.place);
        let dials: Vec<String> = self.sides.crews().map(|crew| crew.dial.line()).collect();
        let humans = view.places.iter().filter(|p| !p.bot);
        humans
            .filter_map(|p| {
                let his = progress(p)?;
                let ahead = view.places.iter().filter_map(progress).filter(|other| other.done > his.done).count();
                let minutes = in_match_ms.get(p.place).copied().unwrap_or_default() as f32 / 60_000.0;
                Some(format!(
                    "the human at place {} came {} of {} with {} of {}: {} kills and {} deaths, {:.2} kills a minute over {minutes:.1} min; the bots' dial {}",
                    p.place,
                    ahead + 1,
                    view.places.len(),
                    his.done,
                    his.goal,
                    p.kills,
                    p.deaths,
                    if minutes > 0.0 { p.kills as f32 / minutes } else { 0.0 },
                    dials.join(" and ")
                ))
            })
            .collect()
    }

    /// [accuracy] The match's end: the accuracy record into the trace (`{"t", "accuracy"}`), and its log line.
    pub(crate) fn accuracy_end(&mut self, now: u32) -> String {
        self.trace.line(serde_json::json!({ "t": now, "accuracy": self.accuracy.json() }));
        self.accuracy.line()
    }

    /// The match-end line of the hit share by shooter ([`hit_share::HitShare::line`]).
    pub(crate) fn hit_share_line(&self) -> String {
        self.hit_share.line(self.sides.crew_names())
    }

    /// How the teams' own traps went off (`trap_know.rs`).
    #[cfg(any(test, feature = "client-test"))]
    pub(crate) fn own_trap_counts(&self) -> trap_know::OwnTrapCounts {
        self.features.own_traps
    }

    /// What the bots' habit did, over all the bots and lives: traps placed, lives ended while placing
    /// (`traps.rs`).
    #[cfg(test)]
    pub(crate) fn place_counts(&self) -> traps::PlaceCounts {
        let mut sum = traps::PlaceCounts::default();
        for bot in self.bots.iter().flatten() {
            sum.add(&bot.features.traps.habit.counts());
        }
        sum
    }

    /// The counts of the bots' notice of traps and passes by them, over all
    /// the bots (`trap_react.rs`).
    #[cfg(test)]
    pub(crate) fn react_counts(&self) -> trap_react::ReactCounts {
        let mut sum = trap_react::ReactCounts::default();
        for bot in self.bots.iter().flatten() {
            sum.add(&bot.features.traps.react.counts());
        }
        sum
    }

    /// What the game data's weapon class changes for the bots now holding a
    /// weapon ([`ClassCounts`]): the same count with the switch off or on.
    #[cfg(test)]
    pub(crate) fn class_counts(&self) -> guns::ClassCounts {
        let mut counts = guns::ClassCounts::default();
        for bot in self.bots.iter().flatten() {
            let Some(arms) = bot.reflex.arms() else {
                continue;
            };
            let weapons = &self.features.weapons;
            let tuning = self.sides.tuning_of(bot.side);
            let kind = |by_data| bot.weapon_by(weapons, tuning, by_data);
            counts.add(arms.primary.0, kind(false) != kind(true));
        }
        counts
    }

    /// What the weapon mods did to the bots' reloads, over all the bots and
    /// lives (`guns.rs`), and which bots now hold a modded weapon, by what is
    /// modded and whether past what a player can have.
    #[cfg(test)]
    #[expect(dead_code, reason = "no line prints these counts yet")]
    fn mod_counts(&self) -> (guns::ModCounts, guns::HeldMods) {
        let mut sum = guns::ModCounts::default();
        let mut held = guns::HeldMods::default();
        for bot in self.bots.iter().flatten() {
            sum.add(&bot.features.weapon_mods.0);
            sum.add(&bot.reflex.mod_counts());
            if let Some(arms) = bot.reflex.arms() {
                held.add(arms.primary.0);
            }
        }
        (sum, held)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use survarium::v026g::maps::RuleMode;

    use super::super::super::side::Side;
    use super::super::super::trace::Trace;
    use super::super::super::tuning::Tuning;
    use super::super::super::view::WorldFacts;
    use super::*;

    /// The commanders' line has a part a team, or one of all the bots where every player is alone; a Breach's line is a team's alone.
    #[test]
    fn a_lone_match_has_one_part_of_plays_and_no_breaches() {
        let bots = |mode, sides: &[Side]| Bots::new(1, mode, 0, sides, &[true; 4], &[None; 4], Arc::new(Tuning::default()), Trace::none(0));
        let teams = bots(RuleMode::TeamDeathmatch, &[Side::FIRST, Side::FIRST, Side::SECOND, Side::SECOND]);
        let plays = teams.play_report();
        assert!(plays.starts_with("team 0: taken 0, ") && plays.contains("; team 1: taken 0, "), "{plays}");
        assert!(teams.breach_report().is_some_and(|line| line.starts_with("team 0: ") && line.contains("; team 1: ")));
        let alone = bots(RuleMode::FreeForAll, &(0..4).map(Side::Lone).collect::<Vec<_>>());
        let plays = alone.play_report();
        assert!(plays.starts_with("crew 0: taken 0, ") && plays.matches("taken ").count() == 1, "{plays}");
        assert_eq!(alone.breach_report(), None);
    }

    /// A line a human of a match of single players, his place by the mode's own count (a tie shares it); none of two teams.
    #[test]
    fn each_human_of_a_lone_match_gets_his_line() {
        let lines = |mode, sides: &[Side]| {
            let driven = [false, true, true, true];
            let mut bots = Bots::new(1, mode, 0, sides, &driven, &[None; 4], Arc::new(Tuning::default()), Trace::none(0));
            let stats = vec![(6, 3, 0), (8, 5, 0), (6, 2, 0), (2, 9, 0)];
            bots.facts(WorldFacts { time: 240_000, stats, ..WorldFacts::default() });
            bots.human_lines(250_000, &[240_000, 250_000, 250_000, 250_000])
        };
        let alone: Vec<Side> = (0..4).map(Side::Lone).collect();
        assert_eq!(
            lines(RuleMode::FreeForAll, &alone),
            ["the human at place 0 came 2 of 4 with 6 of 30: 6 kills and 3 deaths, 1.50 kills a minute over 4.0 min; the bots' dial \
              from 0.30 to 0.30 in 0 steps (lowest 0.30, highest 0.30)"]
        );
        assert!(lines(RuleMode::TeamDeathmatch, &[Side::FIRST, Side::FIRST, Side::SECOND, Side::SECOND]).is_empty());
    }
}
