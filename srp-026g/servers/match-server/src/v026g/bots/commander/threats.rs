//! Two stages of the commander pass (`commander.rs`): the threat spots kept up from what the side's bots sense, and, after the team's
//! jobs and Breaches on them (`threat_jobs.rs`), their picture for the plays and the routes, and the suspended plays whose bot died.

use super::super::{Arc, Bot, Note, Place, Vec3, know, plays, reflex, threat, tuning, view};
#[cfg(test)]
use super::super::Tuning;
use super::super::side::Side;
use super::CommanderPass;

impl CommanderPass<'_> {
    /// Where a shooter kills from (K1): the side's threat spots kept up from what its bots sense now, and the held ones handed to
    /// the stages after it (`held`).
    pub(super) fn stage_threat_spots(&mut self) {
        self.held = threat_spots(self);
    }

    /// The held spots as the plays and the routes read them, with the jobs and Breaches on them; and the suspended plays whose
    /// bot died.
    pub(super) fn stage_threat_picture(&mut self) {
        let Self { slot, view, .. } = *self;
        if let Some(held) = self.held.take() {
            threat_picture(self, held);
        }
        // [fix-team 2] A suspended play goes with its bot's life.
        self.sides.side_mut(slot).suspended.retain(|s| view.place(s.place).is_some_and(|p| p.alive && p.spawned <= s.at));
    }
}

/// The side's held spots in this pass, from the stage that keeps the spots up to those that read them.
pub(super) struct HeldNow {
    /// The held spots' lines.
    pub(super) held: Vec<threat::HeldLine>,
    /// [take.clear_first] A line of no lanes for each man held off from at a loose battery.
    pub(super) battery_lines: Vec<threat::HeldLine>,
    /// [threat.concede] The held lines whose shooter's area the side conceded or tried.
    concede: super::super::concede::Offers,
    /// [smoke: shot through] The enemies who kill through the side's smoke.
    sees_through: Vec<Place>,
}

/// A side's threat spots at its commander tick ([`threat`]): the
/// shooters its bots sense now, spots cleared where a bot sees them
/// empty, a held spot cast at, a note per spot event (F4). None: the
/// side has no spot, no job and no Breach, and its picture is empty.
fn threat_spots(pass: &mut CommanderPass<'_>) -> Option<HeldNow> {
    let CommanderPass { side, slot, now, view, tactics, tuning, .. } = *pass;
    let (bots, notes) = (&mut *pass.bots, &mut *pass.notes);
    let state = pass.sides.side_mut(slot);
    let weapons = &pass.features.weapons;
    let rules = threat::SpotRules::of(&tuning.threat);
    let kept = Kept::of(&tuning.threat);
    let threat = &mut state.features.threat;
    // [smoke: shot through] The enemies who kill through the team's smoke: no lane of theirs is one for a smoke, and a cloud
    // opens none of their lanes to the routes (below). Read before any early return, so a mark ends on time.
    let sees_through = threat.sees_through(now, tuning.threat.through_smoke);
    if state.knowledge.orders.sees_through_smoke != sees_through {
        for who in sees_through.iter().filter(|who| !state.knowledge.orders.sees_through_smoke.contains(who)) {
            notes.push(Note::decision(
                usize::MAX,
                now,
                format!("{side}: player {who} kills through smoke: no smoke against him, no way under a cloud in his lanes"),
            ));
        }
        state.knowledge.orders.sees_through_smoke = sees_through.clone();
    }
    // A sensed sniper is a spot (#25b's area memory).
    let sniper_spots = tuning.threat.sniper_memory.is_some();
    if !sniper_spots
        && threat.spots.is_empty()
        && threat.covered.is_none()
        && threat.jobs.is_empty()
        && threat.breaches.is_empty()
        && state.knowledge.taking.battery_holds.is_empty()
    {
        if !state.knowledge.orders.threat.held.is_empty() || !state.knowledge.orders.threat.jobs.is_empty() {
            state.knowledge.orders.threat = Arc::default();
        }
        if !state.knowledge.orders.breaches.is_empty() {
            state.knowledge.orders.breaches = Arc::default();
        }
        return None;
    }
    let eye = Vec3::new(0.0, view::eye_height(false, 0.0, 0.0), 0.0);
    // Who may see a spot empty: each teammate's eye and his view cone.
    let watchers: Vec<threat::Watcher> = view
        .team(side)
        .map(|p| threat::Watcher {
            eye: p.feet + eye,
            view: threat::View::Facing { yaw: p.yaw, view_deg: tuning.sense.view_deg },
        })
        .collect();
    // [threat.concede.keep_after_death] A shooter sensed back in an area whose tries his death kept takes them up.
    let keep = tuning.threat.concede.map(|c| c.rules()).filter(|r| r.keep_ms.is_some());
    let mut enemies = Vec::new();
    for bot in bots.iter().flatten().filter(|b| b.side == side) {
        for track in bot.memory.tracks() {
            if let Some((at, time)) = track.own
                && now.saturating_sub(time) <= threat::NOW_MS
            {
                enemies.push(at);
                threat.spots.shooter_sensed(track.who, at, time, rules);
                if let Some(keep) = &keep {
                    super::super::concede::shooter_sensed(threat, side, track.who, at, now, keep);
                }
                // [#1861] The kind the team knows of him (a sight, a heard shot).
                let kind = state.knowledge.enemies.weapons.kind(track.who);
                let in_hand = weapons.get(track.who).copied().flatten();
                if sniper_spots && kind.is_none() && in_hand.is_some_and(reflex::WeaponKind::is_snipers) {
                    log::debug!("{side}: player {} sensed, his weapon (a sniper's) not known to the team: no sniper spot", track.who);
                }
                if sniper_spots && kind.is_some_and(reflex::WeaponKind::is_snipers) {
                    let combat = &tuning.aim.combat;
                    let reach = combat.band(reflex::WeaponKind::Sniper).1 + combat.band_slack_m;
                    // How: the track's source when its last report is the own sense (else a cheat's or the HUD's came
                    // since, and the spot keeps how it knew him).
                    let how = (track.time == time).then(|| threat::Sense::of(track.source)).flatten();
                    threat.spots.sniper_sensed(track.who, at, time, how, reach, now, rules);
                }
            }
        }
    }
    // The lanes cast by the team's bullets (#705's cover rule).
    let eyes = threat::FireEyes { tactics, cover: Some(tuning.cover.rule()), leaves_s: tuning.sense.leaves_s };
    threat.spots.tick(now, &watchers, &enemies, &eyes, rules);
    // [take.clear_first] The men held off from at a loose battery (`know::keep_hold`): kept while each track lives, moved to a
    // newer sensing by the battery, dropped when he is dead or sensed elsewhere, cleared when the team sees his spot empty for
    // `CLEAR_MS` (the held spots' rule); each one not cleared a held line of no lanes for a Breach.
    if !state.knowledge.taking.battery_holds.is_empty() {
        let exposed_m = tuning.number(plays::collect::n::EXPOSED_M);
        let newest = |who: Place| {
            bots.iter()
                .flatten()
                .filter(|b| b.side == side)
                .flat_map(|b| b.memory.tracks().iter().filter(move |t| t.who == who).filter_map(|t| t.own))
                .max_by_key(|&(_, time)| time)
        };
        let on_m = rules.on_m();
        let mut cleared = 0;
        state.knowledge.taking.battery_holds.retain_mut(|h| {
            let alive = view.place(h.who).is_some_and(|p| p.alive && p.present);
            let empty = threat::seen_empty_now(h.at, on_m, &watchers, &enemies, &eyes);
            let was = h.look;
            let keep = know::keep_hold(h, alive, newest(h.who), empty, now, tuning.sense.drop_ms, exposed_m);
            if h.look == know::HoldLook::Cleared && was != know::HoldLook::Cleared {
                cleared += 1;
                log::debug!("{side} at {now} ms: player {}'s spot {:?} by battery {} seen empty: cleared", h.who, h.at, h.battery);
            }
            keep
        });
        threat.breach_counts.battery_cleared += cleared;
    }
    let battery_lines: Vec<threat::HeldLine> = state
        .knowledge
        .taking.battery_holds
        .iter()
        .filter(|h| h.look != know::HoldLook::Cleared)
        .map(threat::HeldLine::at_battery)
        .collect();
    // [smoke] The held lanes, for a smoke across one.
    let lanes: Arc<[threat::HeldLane]> =
        threat.spots.lanes_kept(now, kept.smoke).into_iter().filter(|l| !sees_through.contains(&l.shooter)).collect::<Vec<_>>().into();
    for bot in bots.iter_mut().flatten().filter(|b| b.side == side) {
        bot.dangers.lanes = lanes.clone();
    }
    for event in threat.spots.take_events() {
        notes.push(Note::decision(usize::MAX, event.time, format!("{side}: {event}")));
    }
    // The jobs (K2) and the picture the plays read, every tick (the bots
    // move).
    let held = threat.spots.held_lines(now, rules);
    // [threat.concede] The held lines whose shooter's area the team conceded or tried (design-p1c §3), by id, sorted; and
    // the memory's areas left open long enough forgotten.
    let concede = match tuning.threat.concede {
        Some(_) => {
            threat.spot_memory.forget_old(now);
            let memory = &threat.spot_memory;
            let mut offers = super::super::concede::Offers::default();
            for line in &held {
                match memory.area_at(line.at).map(|area| memory.offers(area, now)) {
                    Some(super::super::concede::Offer::None) => offers.conceded.push(line.id),
                    Some(super::super::concede::Offer::NotLike(last)) => offers.tried.push((line.id, last)),
                    Some(super::super::concede::Offer::Any) | None => {}
                }
            }
            offers.conceded.sort_unstable();
            offers.tried.sort_unstable_by_key(|&(id, _)| id);
            offers
        }
        None => super::super::concede::Offers::default(),
    };
    Some(HeldNow { held, battery_lines, concede, sees_through })
}

/// The picture of the side's held spots at its commander tick, and the
/// regions their lines cover told to its bots when they changed.
fn threat_picture(pass: &mut CommanderPass<'_>, found: HeldNow) {
    let CommanderPass { side, slot, now, view, tactics, tuning, .. } = *pass;
    let (bots, notes) = (&mut *pass.bots, &mut *pass.notes);
    let state = pass.sides.side_mut(slot);
    let kept = Kept::of(&tuning.threat);
    let threat = &mut state.features.threat;
    let HeldNow { held, battery_lines, concede, sees_through } = found;
    if *state.knowledge.orders.breaches != threat.breaches {
        state.knowledge.orders.breaches = Arc::new(threat.breaches.clone());
    }
    let sniper_regions = if tuning.threat.sniper_memory.is_some() { threat.spots.sniper_regions(now) } else { Vec::new() };
    // [take.clear_first] The plays read a battery's held line as any (a crosser's target, a pinner's spot).
    let held = held.into_iter().chain(battery_lines).collect();
    let picture = threat::Picture { held, jobs: threat.jobs.clone(), sniper_regions, snipers: Vec::new(), concede };
    if *state.knowledge.orders.threat != picture {
        state.knowledge.orders.threat = Arc::new(picture);
    }
    // [smoke] A region a cloud hides from the spot's shooter is not his while it stands: routes cross under it
    // (the detour weighs the lanes) and no lane smoke is planned for it.
    let planning = view.smoke.planning(now, side, super::super::smoke::Forming::of(&tuning.smoke));
    let mut regions = if !planning.is_empty() {
        let (grid, map) = (&tactics.world.grid, tactics.regions());
        let chest = Vec3::new(0.0, 1.3, 0.0);
        let (covered, opened) = threat.spots.covered_regions_smoked(now, threat::KeptOut::All, |at, shooter, r| {
            !sees_through.contains(&shooter)
                && planning.covers(now, &tuning.smoke, super::super::lane_ahead::camper_eye(at), grid.position(map.middle(r)) + chest)
        });
        // The regions opened are counted by the bench only (crossings under a cloud).
        #[cfg(test)]
        if !opened.is_empty() {
            under_cloud(bots, side, grid, map, &opened, tuning, now);
        }
        #[cfg(not(test))]
        let _ = opened;
        covered
    } else {
        threat.spots.covered_regions(now)
    };
    regions.sort_unstable();
    regions.dedup();
    // [threat.sniper_memory] The regions of the kill spots alone, for a consumer whose switch keeps the sensed snipers'
    // spots out of it (none with the memory off).
    let kills_regions = kept.any_kills_only().then(|| {
        let mut r = if !planning.is_empty() {
            let (grid, map) = (&tactics.world.grid, tactics.regions());
            let chest = Vec3::new(0.0, 1.3, 0.0);
            threat.spots.covered_regions_smoked(now, threat::KeptOut::KillsOnly, |at, shooter, r| {
                !sees_through.contains(&shooter)
                    && planning.covers(now, &tuning.smoke, super::super::lane_ahead::camper_eye(at), grid.position(map.middle(r)) + chest)
            }).0
        } else {
            threat.spots.covered_regions_kept(now, threat::KeptOut::KillsOnly)
        };
        r.sort_unstable();
        r.dedup();
        r
    });
    let same_as = |was: &Option<Arc<threat::Covered>>, regions: &[u32]| match was {
        Some(covered) => covered.regions() == regions,
        None => regions.is_empty(),
    };
    let kills_same = match &kills_regions {
        Some(r) => same_as(&threat.covered_kills, r),
        None => threat.covered_kills.is_none(),
    };
    if same_as(&threat.covered, &regions) && kills_same {
        return;
    }
    let build = |regions: Vec<u32>| {
        (!regions.is_empty()).then(|| Arc::new(threat::Covered::build(regions, tactics.regions().len(), tactics.region_lookup())))
    };
    if !kills_same {
        threat.covered_kills = kills_regions.and_then(build);
    }
    if same_as(&threat.covered, &regions) {
        kept.tell(bots, side, threat);
        return;
    }
    notes.push(Note::decision(
        usize::MAX,
        now,
        format!(
            "{side}: threat spots keep {} regions out of the routes ({} held)",
            regions.len(),
            threat.spots.held(now).count()
        ),
    ));
    threat.covered = build(regions);
    kept.tell(bots, side, threat);
}

/// [threat.sniper_memory] Which held spots each consumer of the covered regions reads (`SniperMemory`'s switches; all of
/// them with the memory off).
#[derive(Clone, Copy)]
struct Kept {
    routes: threat::KeptOut,
    sprint: threat::KeptOut,
    smoke: threat::KeptOut,
}

impl Kept {
    fn of(_t: &tuning::ThreatTuning) -> Self {
        Self { routes: threat::KeptOut::All, sprint: threat::KeptOut::All, smoke: threat::KeptOut::All }
    }

    fn any_kills_only(self) -> bool {
        [self.routes, self.sprint, self.smoke].contains(&threat::KeptOut::KillsOnly)
    }

    /// The team's bots told their covered regions, each consumer's.
    fn tell(self, bots: &mut [Option<Bot>], side: Side, threat: &threat::TeamThreat) {
        let pick = |kept| {
            match kept {
                threat::KeptOut::All => &threat.covered,
                threat::KeptOut::KillsOnly => &threat.covered_kills,
            }
            .clone()
            .unwrap_or_default()
        };
        let (routes, sprint, smoke) = (pick(self.routes), pick(self.sprint), pick(self.smoke));
        for bot in bots.iter_mut().flatten().filter(|b| b.side == side) {
            bot.dangers.threat = routes.clone();
            bot.dangers.sprint_threat = sprint.clone();
            bot.dangers.smoke_threat = smoke.clone();
        }
    }
}

/// [smoke.spot_rules, bench] The team's bots whose route ahead (`smoke.lane_ahead_m`, 2 m steps) enters a region a cloud
/// opened: crossings under an existing cloud, counted once a bot 10 s apart.
#[cfg(test)]
fn under_cloud(
    bots: &mut [Option<Bot>],
    side: Side,
    grid: &mapdata::WalkGrid,
    map: &mapdata::regions::Regions,
    opened: &[u32],
    tuning: &Tuning,
    now: u32,
) {
    for bot in bots.iter_mut().flatten().filter(|b| b.side == side) {
        let Some((route, _)) = bot.routing.route.as_ref() else {
            continue;
        };
        let heights = bot.motor.heights();
        let start = route.walked();
        let end = (start + tuning.smoke.lane_ahead_m.get()).min(route.length());
        let enters = (1..)
            .map(|k| start + k as f32 * 2.0)
            .take_while(|&s| s <= end)
            .filter_map(|s| grid.locate(route.at(s, heights), 1.5))
            .any(|n| opened.binary_search(&map.of(n)).is_ok());
        if enters {
            super::super::smoke::tally::under_cloud(bot.place, bot.side, now);
        }
    }
}
