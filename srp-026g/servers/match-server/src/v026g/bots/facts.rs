use super::{
    BatteryState, Bot, Bots, Clock, DangerSpot, Duel, LookSpot, Loss, MatchView, Note, Place, Source, Vec3, WorldFacts,
    death_log, know, plays, threat, view,
};
use super::alert::Shot;
use super::objective::DialReads;
use super::side::Scope;
use super::signals::Gain;
use super::think::alert::Fallen;
use super::view::{ArtefactOnMap, Sound, SoundKind};

/// A dead enemy carrier's look spot is made only from a sense of him this
/// recent, ms.
const LOOK_SENSED_MS: u32 = 30_000;

/// After a theft whose thief dropped the battery alive ([`Bots::theft_drop`]):
/// the team looks round its container at this many spots this far off it
/// (each looked at within `battery_near_m`, 3 m: the ring 1-7 m off),
/// while the theft is this recent (ms); the looks go after
/// [`THEFT_LOOK_KEEP_MS`].
const THEFT_RING_POINTS: usize = 6;

const THEFT_RING_M: f32 = 4.0;

const THEFT_RING_MS: u32 = 20_000;

const THEFT_LOOK_KEEP_MS: u32 = 30_000;

/// Whoever dies to a gun does so at most this long after its shot, ms.
const SHOT_KILLS_WITHIN_MS: u32 = 1_000;

/// What everybody could hear of a death at this time at the hands of `killers`.
fn shot_heard(killers: &[Place], died: u32, view: &MatchView) -> Shot {
    let is_of_it = |sound: &&Sound| {
        sound.kind == SoundKind::Shot && killers.contains(&sound.from) && died.checked_sub(sound.time).is_some_and(|ago| ago <= SHOT_KILLS_WITHIN_MS)
    };
    if view.sounds.iter().filter(is_of_it).any(|sound| !sound.is_quiet_shot()) { Shot::Loud } else { Shot::Quiet }
}

impl Bots {
    /// The rest of a trusted world: deaths become danger spots and duels,
    /// a battery of ours carried off is a theft.
    ///
    /// A lying battery's position is taken as the world gives it: the
    /// worlds are in the map's frame (PROVEN, 0x4da3b51d: the batteries at
    /// 50 s lie on level_08's spawner spots to 0.01 m). The bots once
    /// guessed a mirrored z until a battery far from z = 0 voted otherwise;
    /// on level_05, whose spawners lie at z -0.5 to -1, they took the mirror
    /// image all match and never took those batteries.
    /// [fix-team logging] The record of the death of `dead` at the hands of `killers` between the views `(before, after)` of this
    /// world, the kills by kind it shows `kinds` against the last world's, the kill feed's `death` (where it was last alive), at `time`.
    fn death_record(
        &self,
        dead: &view::PlaceView,
        killers: view::Killers,
        (before, after): (&view::MatchView, &view::MatchView),
        kinds: &[death_log::KillCounts],
        death: Option<&view::Death>,
        time: u32,
    ) -> death_log::Death {
        let victim = dead.place;
        let weapon = |place: Place| self.features.weapons.get(place).copied().flatten();
        let hits = |place: Place, from: u32| -> Vec<u32> {
            self.life_hits.get(place).map_or_else(Vec::new, |(_, times)| times.iter().copied().filter(|&t| t >= from && t <= time).collect())
        };
        let life = |place: Place| self.tracker.body(place).and_then(|body| body.fix()).map_or(0, |fix| fix.inserted);
        // [TR1] Each side's speed from its body, not the view: the world showing the death has the victim dead and its
        // reckoning gone, so the view's velocity is zero; the body keeps the speed of its last alive world.
        let speed = |place: Place| self.tracker.body(place).and_then(|body| body.alive_speed());
        // A side's spot: the view's feet while it lives, else where it was last reckoned alive (a killer that died in the
        // same world has no feet in the view; its range was measured from the map's origin).
        let at = |p: &view::PlaceView| if p.alive { Some(p.feet) } else { self.tracker.body(p.place).and_then(|body| body.last_alive()).map(|(_, at)| at) };
        let victim_view = before.place(victim).or_else(|| after.place(victim));
        let killer = match *killers.places() {
            [killer] => before.place(killer).or_else(|| after.place(killer)).map(|k| (killer, k)),
            _ => None,
        };
        // Both alive from the later of their lives' starts: the hits each took since.
        let both = life(victim).max(killer.map_or(0, |(k, _)| life(k)));
        // The victim's spot is the kill feed's (where it was last reckoned alive) when the feed has the death.
        let victim_at = death.map(|d| d.at).or_else(|| victim_view.and_then(at));
        let victim_side = victim_view.map_or_else(
            || death_log::Party {
                place: victim,
                bot: false,
                at: victim_at,
                speed: speed(victim),
                crouched: false,
                sprint_key: false,
                weapon: weapon(victim),
                hits: hits(victim, both),
            },
            |p| death_log::Party::of(p, (victim_at, speed(victim)), weapon(victim), hits(victim, both)),
        );
        // No kinds in the world (no statistics, the bench's stand-in): the kind is not read.
        let kind = killer.filter(|_| !kinds.is_empty()).map(|(k, p)| {
            if p.side == dead.side {
                return death_log::KillKind::Teammate;
            }
            let now = kinds.get(k).copied().unwrap_or_default();
            let was = self.kill_kinds.get(k).copied().unwrap_or(now);
            death_log::KillKind::of([0, 1, 2, 3].map(|i| now[i] > was[i]))
        });
        let senses = match self.bots.get(victim).and_then(Option::as_ref) {
            None => death_log::Senses::Human,
            Some(bot) => match killer.and_then(|(k, _)| bot.memory.tracks().iter().find(|t| t.who == k).copied()) {
                Some(track) => death_log::Senses::Track { time: track.time, source: track.source, sight_since: track.sight_since },
                None => death_log::Senses::Unknown,
            },
        };
        death_log::Death {
            time,
            victim: victim_side,
            killer: killer.map(|(k, p)| death_log::Party::of(p, (at(p), speed(k)), weapon(k), hits(k, both))),
            killers,
            kind,
            senses,
        }
    }

    /// The player at `dead` died at the hands of `killers`: whoever knows it looks for him no more. A whole side reads it in the kill feed.
    /// In a group those know it who did it or had him in sight, and the mates within the shout of one of them who can tell.
    fn forget_the_dead(&mut self, dead: Place, killers: &[Place], after: &MatchView) {
        for slot in self.sides.slots() {
            let state = self.sides.state_mut(slot);
            let (scope, reads) = (state.scope, state.knowledge.reads_of_deaths());
            let bots = || self.bots.iter().flatten().filter(|bot| bot.scope() == scope);
            let stands = |bot: &Bot| after.place(bot.place).filter(|me| me.alive).map(|me| me.feet);
            let saw = |bot: &&Bot| killers.contains(&bot.place) || bot.memory.has_in_sight(dead);
            let witnesses: Vec<(Place, Vec3, bool)> =
                bots().filter(saw).filter_map(|bot| Some((bot.place, stands(bot)?, bot.features.alert.has_told()))).collect();
            let is_told = |bot: &Bot| {
                stands(bot).is_some_and(|me| witnesses.iter().any(|&(_, at, tells)| tells && state.knowledge.reach(know::Word::Call, at).reaches(me)))
            };
            let knows = |bot: &&Bot| reads || witnesses.iter().any(|&(place, ..)| place == bot.place) || is_told(bot);
            let who_know: Vec<Place> = bots().filter(knows).map(|bot| bot.place).collect();
            for &place in &who_know {
                if let Some(bot) = &mut self.bots[place] {
                    bot.memory.forget(dead);
                }
            }
            if !reads && who_know.is_empty() {
                continue;
            }
            // Nor do the team's callouts of him bring him back (match 0x5402a730: 115 of 125 bot lines 1.5-5 s after a death still knew the
            // dead enemy, told), nor is his weapon known any more: his next life may bring another kit.
            state.knowledge.forget_callouts(dead);
            if let Some(kind) = state.knowledge.enemies.weapons.forget(dead) {
                log::debug!("{}: player {dead} died: his weapon ({kind:?}) forgotten", state.side());
            }
        }
    }

    pub(crate) fn facts(&mut self, mut facts: WorldFacts) -> Vec<Note> {
        let mut notes = Vec::new();
        let time = facts.time;
        let now = Clock::of_bodies(time);
        let before = self.tracker.view(&now, &self.sides.match_wide().kin, None);
        // [fix-team logging] The kills by kind this world shows, against the last one's, for the death record.
        let kill_kinds = std::mem::take(&mut facts.kill_kinds);
        let view::News { deaths: new_deaths, kills } = self.tracker.facts(facts);
        // Who the view believes carries the batteries, and why (`view`).
        for text in self.tracker.take_notes() {
            notes.push(Note::decision(usize::MAX, time, text));
        }
        let after = self.tracker.view(&now, &self.sides.match_wide().kin, None);
        // A bot to the self-balancing: the tracker's word, but for the bench's stand-in human when it asks
        // (`bench_human_dial`).
        #[cfg(test)]
        let dial_human = self.bench_human.filter(|_| self.bench_human_dial);
        #[cfg(not(test))]
        let dial_human: Option<Place> = None;
        let is_bot = |p: &view::PlaceView| p.bot && dial_human != Some(p.place);
        for (a, b) in after.places.iter().zip(&before.places) {
            if a.deaths <= b.deaths {
                continue;
            }
            let side = a.side;
            // The dead's side's state: none for a lone human, who keeps nothing. What the death tells his enemies goes to
            // `told`: two teams, the other team's.
            let team = self.sides.slot(a.scope());
            // The same if the kill feed tells its bots of the death: what they know of their dead and of who killed them is from there.
            let team_told = team.filter(|&team| self.sides.state(team).knowledge.reach(know::Word::Death, a.feet) == know::Reach::Scope);
            // Whose hands he died at (the kill feed): the record names a teammate's too; what follows reads his enemies' alone.
            let hands = view::killers_of(&kills, a.place);
            // A mission's group does not have it from the feed: his mates have to hear or see it.
            if let Some(team) = team
                && let Some(watch) = self.sides.state_mut(team).features.alert.as_mut()
                && let Some(death) = new_deaths.iter().find(|d| d.place == a.place)
            {
                let fallen = Fallen { man: a.place, at: death.at, by: hands.places().first().copied() };
                watch.falls(fallen, death.time, shot_heard(hands.places(), death.time, &after));
            }
            let foe = |killer: &Place| after.place(*killer).is_some_and(|p| after.is_foe(side, p));
            let killers: Vec<Place> = hands.places().iter().copied().filter(foe).collect();
            let hands_of: Vec<Scope> = killers.iter().filter_map(|&killer| after.place(killer)).map(view::PlaceView::scope).collect();
            let told = self.sides.that_learn_of_a_death(side, &hands_of, &after.relations);
            let killer = match killers[..] {
                [killer] => Some(killer),
                _ => None,
            };
            // [fix-team logging] The death's record, for the match log and the bot trace (`death_log.rs`): logging only.
            let record = self.death_record(a, hands.clone(), (&before, &after), &kill_kinds, new_deaths.iter().find(|d| d.place == a.place), time);
            self.trace.line(record.json());
            self.features.holds.death(&record);
            notes.push(super::death_log::note(usize::MAX, time, record.line()));
            // The kill feed's spot: where the body was last reckoned alive
            // (the world showing the death has it without feet, and was
            // fixed first: `before` has none). A body never placed gives
            // no spot.
            if let Some(team) = team_told
                && let Some(death) = new_deaths.iter().find(|d| d.place == a.place)
            {
                self.sides.state_mut(team).knowledge.combat.danger.push(DangerSpot {
                    at: death.at,
                    time,
                    victim: a.place,
                });
                // And a loss for the spawners' search: the spot the bot
                // was sent to look at, if it was.
                let spawner = self
                    .bots
                    .iter()
                    .flatten()
                    .find(|b| b.place == a.place)
                    .and_then(|b| b.playing.assignment.as_ref())
                    .and_then(|a| match (a.kind, a.target) {
                        (plays::PlayKind::Collect, plays::TargetRef::Spawner(i)) => Some(i),
                        _ => None,
                    });
                self.sides.state_mut(team).knowledge.combat.losses.push(Loss {
                    at: death.at,
                    time,
                    spawner,
                });
            }
            // Threat spots (K1): the killer the team sensed lately, if the
            // kill feed gave one enemy, is where this death adds to a spot;
            // a dead shooter's spots keep half.
            for &other in &told {
                self.sides.state_mut(other).features.threat.spots.shooter_died(a.place, time);
                // [threat.breach] The killing team's kill feed: the enemy it killed, and its killer when it names one.
                let winners = self.sides.tuning(other);
                if winners.threat.breach.is_some() {
                    let kills = &mut self.sides.state_mut(other).features.threat.kills;
                    kills.retain(|k| time.saturating_sub(k.time) <= threat::DEATH_KEPT_MS);
                    kills.push(super::breach::OurKill {
                        victim: a.place,
                        killer,
                        time,
                    });
                }
                // [threat.concede] His death opens his areas in the enemies' memory of their tries (design-p1c §3).
                if let Some(concede) = self.sides.tuning(other).threat.concede {
                    let enemy = self.sides.state(other).side();
                    super::concede::shooter_died(&mut self.sides.state_mut(other).features.threat, enemy, a.place, time, &concede.rules());
                }
            }
            if let Some(team) = team_told {
                let deaths = &mut self.sides.state_mut(team).features.threat.deaths;
                deaths.retain(|d| time.saturating_sub(d.time) <= threat::DEATH_KEPT_MS);
                deaths.push(threat::Death {
                    victim: a.place,
                    killer,
                    time,
                });
                if let Some(killer) = killer
                    && let Some(death) = new_deaths.iter().find(|d| d.place == a.place)
                    && let Some((_, sensed, at)) = self.last_sensed(killer, a.scope(), &[])
                    && sensed + threat::SENSED_MS >= time
                {
                    // [smoke: shot through] A mate the kill feed gives to one enemy, whom the team's own smoke hid from the
                    // mate's eyes where the team last sensed him: he killed through it.
                    if after
                        .smoke
                        .veil(time, &self.sides.tuning(team).smoke)
                        .hides(view::still_eye(death.at, false), at + Vec3::new(0.0, view::CHEST, 0.0))
                    {
                        self.sides.state_mut(team).features.threat.through_smoke.push((killer, time));
                        threat::count(threat::Count::ThroughSmokeKill);
                    }
                    // [threat.concede] Whether his spot here was a hold before this death (the K2 jobs' kills): only then
                    // is the death a failed try on his area (`camper-decision-map.md` §2).
                    let threat_tuning = &self.sides.tuning(team).threat;
                    let held = threat_tuning.concede.is_some()
                        && self.sides.state(team).features.threat.spots.held_of(killer, time, threat_tuning.job_kills as usize).iter().any(|s| s.distance_xz(at) <= threat::AREA_M);
                    let rules = threat::SpotRules::of(threat_tuning);
                    self.sides.state_mut(team).features.threat.spots.died(death.at, killer, at, sensed, time, rules);
                    // [threat.concede] And a failed try on his area (design-p1c §3, item 11): what the bot was doing on him.
                    if let Some(concede) = self.sides.tuning(team).threat.concede {
                        if held {
                            super::concede::died(&mut self.sides.state_mut(team).features.threat, side, a.place, death.at, killer, at, super::concede::TryKind::Peek, time, &concede.rules());
                        } else {
                            super::concede::found(&mut self.sides.state_mut(team).features.threat, side, death.at, killer, at, time, &concede.rules());
                        }
                    }
                }
            }
            // An enemy known to carry a battery died: his team's HUD shows
            // where it fell, ours does not. The team looks where it last
            // sensed him itself (never the thief cheat's place).
            for &other in &told {
                if !self.sides.tuning(other).cheats.batteries {
                    let enemies = self.sides.state(other).scope;
                    self.lost_carrier(a.place, enemies, &killers, (&before, &after), time, &mut notes);
                }
            }
            // Self-balancing counts duels between bots and humans.
            // [A392 `skill.duel_by_killer`] Only when the death's killer is the other side: the enemies the kill feed names are all
            // humans for a bot's death, all bots for a human's.
            let killers: Vec<(Place, bool)> = killers.iter().filter_map(|&k| after.place(k)).map(|p| (p.place, is_bot(p))).collect();
            let killed_by = |bots: bool| !killers.is_empty() && killers.iter().all(|&(_, bot)| bot == bots);
            if is_bot(a) {
                // A man of a mission who was not fighting when he was killed lost no duel: a guard who saw nobody never had a
                // chance, and a squad that sneaks past must not meet better shots for it.
                let fought = self.bots[a.place].as_ref().is_none_or(|bot| bot.features.alert.fights());
                let booked = killed_by(false) && fought;
                if booked && let Some(team) = team {
                    self.sides.crew_of_mut(team).dial.duel(Duel {
                        time,
                        bot_won: false,
                    });
                }
                log::debug!(
                    "{side} at {time} ms: bot {} died, killers {:?}: duel {}",
                    a.place,
                    killers,
                    if booked { "booked (a human killed it)" } else if fought { "not booked" } else { "not booked (it was not fighting)" }
                );
            } else {
                // Booked once for each crew whose bots killed him (the dial is a crew's): two teams, the other team's.
                let booked = killed_by(true);
                let mut crews = Vec::new();
                for &other in &told {
                    let (enemy, crew) = (self.sides.state(other).side(), self.sides.state(other).crew);
                    let theirs = booked && killers.iter().any(|&(k, _)| after.place(k).is_some_and(|p| p.side == enemy));
                    if theirs && !crews.contains(&crew) {
                        crews.push(crew);
                        self.sides.crew_of_mut(other).dial.duel(Duel {
                            time,
                            bot_won: true,
                        });
                    }
                    log::debug!(
                        "{enemy} at {time} ms: human {} died, killers {:?}: duel {}",
                        a.place,
                        killers,
                        if theirs { "booked (a bot killed him)" } else { "not booked" }
                    );
                }
            }
            self.forget_the_dead(a.place, hands.places(), &after);
        }
        // Research: what each team's HUD shows of the units.
        if let Some(shown) = &after.research {
            for state in self.sides.iter_mut() {
                if let Some(team) = state.side().team() {
                    state.knowledge.units.read(team, shown, time);
                }
            }
        }
        // The man on every map with the mode's artefact, to each side, its bot alive or dead.
        for state in self.sides.iter_mut() {
            state.knowledge.mark(state.side(), before.artefact(), &after, time);
            if let Some(tactics) = &self.tactics {
                state.knowledge.mark_way_home(time, |who, at| self.memo.way_home_m(tactics, &after, who, at));
            }
        }
        // What becomes of the artefact changes the jobs of a side that goes for it together: its commander gives them at its next poll,
        // not at its own tick. A player alone has no such jobs, and his turn comes as ever.
        if ArtefactOnMap::news(before.artefact(), after.artefact()) {
            for slot in self.sides.slots() {
                if after.objective().jobs(&after, self.sides.state(slot).scope, &self.sides.tuning(slot).hunt.jobs).is_some() {
                    self.sides.state_mut(slot).decide_by(time);
                }
            }
        }
        // With the battery cheat off, what each team's HUD shows of the
        // batteries.
        for slot in self.sides.slots() {
            let side = self.sides.state(slot).side();
            if self.sides.tuning(slot).cheats.batteries {
                continue;
            }
            let rule = self.sides.tuning(slot).take.drop_impossible;
            let grid = self.tactics.as_ref().map(|t| &t.world.grid);
            // [take.drop_impossible] A floor holds a battery lying at `at`: some floor within `box_m` across lies no more than
            // `below_m` above it.
            let on_floor = grid.map(|grid| {
                move |at: Vec3| {
                    let b = rule.box_m.get();
                    grid.floors_in([at.x - b, at.z - b, at.x + b, at.z + b])
                        .map(|node| grid.position(node).y)
                        .reduce(f32::min)
                        .is_some_and(|lowest| at.y >= lowest - rule.below_m.get())
                }
            });
            let knowledge = &mut self.sides.state_mut(slot).knowledge;
            knowledge.hud_update_on(side, &before, &after, time, on_floor.as_ref().map(|f| f as &dyn Fn(Vec3) -> bool));
            knowledge.settle_looks(side, &after);
            for text in knowledge.loose.battery_notes.drain(..) {
                let text = format!("{side}: {text}");
                notes.push(Note::decision(usize::MAX, time, text));
            }
        }
        // A battery of ours taken from home.
        for (battery, (now, then)) in after.batteries.iter().zip(&before.batteries).enumerate() {
            if let (BatteryState::Carried(thief), BatteryState::Home(id)) = (now, then)
                && let Some(container) = after.containers.iter().find(|c| c.id == *id)
            {
                let owner = Scope::of_team(container.team);
                self.sides.of_mut(owner).knowledge.record_theft(battery, container.at, time, *thief);
                notes.push(Note::decision(usize::MAX, time, format!("{}'s battery {battery} is stolen", owner.side())));
            }
        }
        // A battery of ours stolen and dropped by its thief alive, or (in
        // one world) taken from home and dropped: the team looks for it.
        for (battery, (now, then)) in after.batteries.iter().zip(&before.batteries).enumerate()
        {
            if !matches!(now, BatteryState::Free(_)) {
                continue;
            }
            match *then {
                BatteryState::Carried(Some(thief))
                    if after.place(thief).is_some_and(|p| p.alive && before.place(thief).is_some_and(|was| was.deaths == p.deaths)) =>
                {
                    // Stolen from the other team's container: a lone thief steals from no one's.
                    let Some(owner) = after.place(thief).and_then(|p| p.side.team()).map(|team| Scope::of_team(team.other())) else {
                        continue;
                    };
                    let Some(theft) = self.sides.of(owner)
                        .knowledge
                        .stolen.thefts
                        .iter()
                        .rev()
                        .find(|t| t.battery == battery && t.thief.is_none_or(|p| p == thief))
                        .copied()
                    else {
                        continue;
                    };
                    self.theft_drop(
                        owner,
                        battery,
                        theft.at,
                        theft.time,
                        Some(thief),
                        time,
                        &mut notes,
                    );
                }
                BatteryState::Home(id) => {
                    let Some(container) = after.containers.iter().find(|c| c.id == id) else {
                        continue;
                    };
                    // [own battery] Taken from home and dropped between two worlds is a theft too, its thief unseen: the
                    // team knows the battery for its own (`TeamKnowledge::thefts`), as when a world showed it carried.
                    let owner = Scope::of_team(container.team);
                    self.sides.of_mut(owner).knowledge.record_theft(battery, container.at, time, None);
                    self.theft_drop(owner, battery, container.at, time, None, time, &mut notes);
                }
                _ => {}
            }
        }
        // The held time gained since the last world, for the dial of a mode that is won by it, and whether a person leads by it.
        if after.objective().dial_reads() == Some(DialReads::HeldTime) {
            let held_ms = |view: &MatchView, place| view.objective().progress(view, place).map_or(0, |progress| progress.done);
            let longest = |bot: bool| {
                let here = after.places.iter().filter(|body| body.present && is_bot(body) == bot);
                here.map(|body| held_ms(&after, body.place)).max()
            };
            let person_leads = longest(false) > longest(true);
            self.sides.crews_mut().for_each(|crew| crew.dial.person_leads = person_leads);
            for body in &after.places {
                let ms = held_ms(&after, body.place).saturating_sub(held_ms(&before, body.place));
                if ms > 0 {
                    let gain = Gain { time, place: body.place, bot: is_bot(body), ms };
                    self.sides.crews_mut().for_each(|crew| crew.dial.held(gain));
                }
            }
        }
        self.artefact_shown(&after, time, &mut notes);
        // Last: what this world told of the round before goes with the rest of it.
        if let (Some(was), Some(is)) = (&before.hunt, &after.hunt)
            && was.round.placed_anew_by(&is.round)
        {
            self.round_began(&after, &mut notes);
        }
        // [fix-team logging] The kills by kind of this world: the next one's deaths are told against them.
        if !kill_kinds.is_empty() {
            self.kill_kinds = kill_kinds;
        }
        notes
    }

    /// Everyone was put at a spawn point for a new round, as the world of `view` shows. What the sides knew of each other goes with the round
    /// before, and so do its deaths; while the players are held in the countdown each side opens again, from where its bots stand now. The bots
    /// themselves have started afresh: the game took every body out and spawned it in the fade ([`Self::fixed`]).
    fn round_began(&mut self, view: &MatchView, notes: &mut Vec<Note>) {
        let now = view.clock;
        let opens = view.play_now(true).opens();
        self.tracker.round_began();
        for state in self.sides.iter_mut() {
            state.round_began();
            if opens {
                state.clock.open_again(now);
            }
        }
        notes.push(Note::decision(usize::MAX, now, "a new round: the sides forget the one before".to_owned()));
    }

    /// The enemy at `who` died (at the hands of `killers`), and `scope` (his enemies) knew he
    /// carried a battery: it stole from us (the HUD's theft), or a bot of
    /// the team saw him carrying it. The battery fell where he died, shown
    /// on his team's HUD only (`TeamKnowledge::hud_update`), and a nook may
    /// hide it from sight (match 0x15aa5b99: 126 s 3.6 m from our
    /// container). The team gets a spot to look at: where it last sensed
    /// him itself, the killer's own sight first, else the newest sight,
    /// hearing or callout of him (never the thief cheat's place).
    fn lost_carrier(
        &mut self,
        who: Place,
        scope: Scope,
        killers: &[Place],
        (before, after): (&MatchView, &MatchView),
        time: u32,
        notes: &mut Vec<Note>,
    ) {
        let side = scope.side();
        let team = self.sides.slot_of(scope);
        let knowledge = &self.sides.state(team).knowledge;
        // His battery: carried by him, or (a world showed him dead first,
        // and the carrier went with it) one carried by nobody known that
        // he was known to carry, lying now or still carried.
        let battery = (0..after.batteries.len()).find(|&b| {
            let was = before.batteries.get(b).copied();
            let carried = was == Some(BatteryState::Carried(Some(who)));
            let fell = was == Some(BatteryState::Carried(None))
                && matches!(
                    after.batteries[b],
                    BatteryState::Free(_) | BatteryState::Carried(None)
                );
            (carried || fell) && knowledge.knew_carrying(who, b)
        });
        let Some(battery) = battery else {
            return;
        };
        if knowledge.battery(battery).is_some() {
            return;
        }
        let ours: Vec<Place> = killers.iter().copied().filter(|&k| after.place(k).is_some_and(|p| p.scope() == scope)).collect();
        let Some((killer, sensed, at)) = self.last_sensed(who, scope, &ours) else {
            return;
        };
        if sensed + LOOK_SENSED_MS < time {
            return;
        }
        self.sides.state_mut(team).knowledge.add_look(LookSpot {
            battery,
            at,
            time,
            until: time + know::LOOK_KEEP_MS,
            theft: false,
        });
        notes.push(Note::decision(
            usize::MAX,
            time,
            format!(
                "{side} looks for battery {battery} where its carrier died ({}, {:.1} s before)",
                if killer { "the killer's sight" } else { "last sensed" },
                time.saturating_sub(sensed) as f32 / 1000.0
            ),
        ));
    }

    /// Where `scope`'s bots last sensed the enemy at `who` themselves: the sight
    /// of one of `killers` first, else the newest sight, hearing or
    /// callout of him (never the thief cheat's place). (Whether a killer's
    /// sight, when, where.)
    fn last_sensed(&self, who: Place, scope: Scope, killers: &[Place]) -> Option<(bool, u32, Vec3)> {
        let knowledge = &self.sides.of(scope).knowledge;
        // (the killer's sight, when, where)
        let mut best: Option<(bool, u32, Vec3)> = None;
        let mut take = |killer: bool, sensed: u32, at: Vec3| {
            if best.is_none_or(|(k, t, _)| (killer, sensed) > (k, t)) {
                best = Some((killer, sensed, at));
            }
        };
        for bot in self.bots_of(scope) {
            if let Some(track) = bot.told().iter().find(|t| t.who == who)
                && let Some((at, sensed)) = track.own
            {
                let killer = killers.contains(&bot.place) && track.source == Source::Seen;
                take(killer, sensed, at);
            }
        }
        for seen in knowledge.carriers.carriers_seen.iter().filter(|s| s.who == who) {
            take(false, seen.time, seen.at);
        }
        best
    }

    /// F2 of the analysis of the owner's matches 0x652d/0x1a09 of
    /// 2026-10-16: a battery of `owner`'s stolen at `theft_time` from its
    /// container at `container` lies now, and its thief (`thief`, if the
    /// team can tell) lives: he dropped it (the owner took batteries out
    /// and dropped them 2-5 m off; they lay unknown 23-40 s). The HUD gave
    /// the theft and the container's count; the drop is on his team's HUD
    /// only. Unless the team knows where it lies, it looks round its
    /// container (a ring of [`THEFT_RING_POINTS`] spots [`THEFT_RING_M`]
    /// off it, while the theft is [`THEFT_RING_MS`] recent) and where it
    /// last sensed him itself, if that is off the ring; one bot does it
    /// (Collect), and the spots go after [`THEFT_LOOK_KEEP_MS`].
    #[allow(clippy::too_many_arguments, reason = "one theft as the HUD tells it")]
    fn theft_drop(
        &mut self,
        owner: Scope,
        battery: usize,
        container: Vec3,
        theft_time: u32,
        thief: Option<Place>,
        time: u32,
        notes: &mut Vec<Note>,
    ) {
        let side = owner.side();
        let team = self.sides.slot_of(owner);
        if self.sides.tuning(team).cheats.batteries || self.sides.state(team).knowledge.battery(battery).is_some() {
            return;
        }
        let mut spots = Vec::new();
        let ring = time.saturating_sub(theft_time) <= THEFT_RING_MS;
        if ring {
            spots.extend((0..THEFT_RING_POINTS).map(|i| {
                let angle = i as f32 * std::f32::consts::TAU / THEFT_RING_POINTS as f32;
                container + Vec3::new(angle.cos(), 0.0, angle.sin()) * THEFT_RING_M
            }));
        }
        let sensed = thief
            .and_then(|who| self.last_sensed(who, owner, &[]))
            .filter(|&(_, sensed, _)| sensed + LOOK_SENSED_MS >= time)
            .map(|(_, sensed, at)| (sensed, at));
        let far = THEFT_RING_M + self.sides.tuning(team).sense.battery_near_m;
        if let Some((_, at)) = sensed
            && (!ring || at.distance_xz(container) > far)
        {
            spots.push(at);
        }
        if spots.is_empty() {
            return;
        }
        self.sides.state_mut(team).knowledge.add_theft_looks(
            battery,
            &spots,
            time,
            time + THEFT_LOOK_KEEP_MS,
        );
        notes.push(Note::decision(
            usize::MAX,
            time,
            format!(
                "{side} looks for battery {battery}, stolen {:.1} s before, its thief no longer carrying it ({}{})",
                time.saturating_sub(theft_time) as f32 / 1000.0,
                if ring { "round the container" } else { "" },
                match sensed {
                    Some((sensed, _)) if spots.len() > THEFT_RING_POINTS || !ring => format!(
                        "{}where last sensed {:.1} s before",
                        if ring { ", " } else { "" },
                        time.saturating_sub(sensed) as f32 / 1000.0
                    ),
                    _ => String::new(),
                }
            ),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::super::signals::Balance;
    use super::super::body::Carried;
    use super::super::side::{Party, Side};
    use super::super::tests::kill_feed::table_of;
    use super::super::{Arc, Fix, Trace, Tuning};
    use super::*;

    /// Two bots of either team, entered, and their bodies' worlds: alive at `x` with the world's speed, or dead.
    fn two_bots() -> Bots {
        let mut bots = Bots::new(
            0x7A1,
            survarium::v026g::maps::RuleMode::Batteries,
            0,
            &[Side::FIRST, Side::SECOND],
            &[true, true],
            &[None; 2],
            Arc::new(Tuning::default()),
            Trace::none(0),
        );
        for place in 0..2 {
            bots.entered(place, true, 100);
        }
        bots
    }

    fn body(time: u32, x: f32, speed: f32, alive: bool) -> Fix {
        Fix {
            fall: None,
            controller: None,
            gates: None,
            jump: None,
            carried: None,
            time,
            alive,
            inserted: 100,
            feet: alive.then(|| Vec3::new(x, 0.0, 0.0)),
            yaw: 0.0,
            pitch: 0.0,
            keys: 0,
            speed: Some(speed),
        }
    }

    fn stats(time: u32, stats: Vec<(u32, u32, u32)>) -> WorldFacts {
        WorldFacts { time, stats, ..WorldFacts::default() }
    }

    fn death_line(notes: &[Note], victim: Place) -> String {
        let head = format!("death: bot {victim} killed");
        notes.iter().find(|n| n.text.starts_with(&head)).map(|n| n.text.clone()).unwrap_or_else(|| panic!("no death of {victim}: {notes:?}"))
    }

    /// [TR1] A bot shot while running (4.2 m/s in its last alive world): the record says 4.2 m/s, not the 0.0 of the world that
    /// shows it dead (live, 1,230 of 1,274 bot deaths read 0.0 while a move key was down in 88 %), and the range is from where
    /// it was last reckoned alive.
    #[test]
    fn a_running_victims_record_carries_its_last_alive_worlds_speed() {
        let mut bots = two_bots();
        bots.fixed(0, body(1_000, 5.0, 4.2, true), Some(1.0));
        bots.fixed(1, body(1_000, 25.0, 1.5, true), Some(1.0));
        bots.facts(stats(1_000, vec![(0, 0, 0), (0, 0, 0)]));
        bots.fixed(0, body(1_500, 5.0, 0.0, false), Some(0.0));
        bots.fixed(1, body(1_500, 25.0, 0.5, true), Some(1.0));
        let kills = Some(table_of(2, &[(0, Some(1))]));
        let line = death_line(&bots.facts(WorldFacts { kills, ..stats(1_500, vec![(0, 1, 0), (1, 0, 1)]) }), 0);
        assert!(line.starts_with("death: bot 0 killed by bot 1 at 20.0 m, "), "{line}");
        assert!(line.contains("victim standing, 4.2 m/s, "), "{line}");
        assert!(line.contains("killer standing, 0.5 m/s, "), "{line}");
    }

    /// A mission's fallen player is not alive to the bots, and alive again once helped up, without a new entry: a second
    /// fall is a death of its own.
    #[test]
    fn a_man_who_falls_twice_in_one_life_is_booked_twice() {
        let mut bots = two_bots();
        let mut world = |time, alive, deaths: &[(Place, Option<Place>)]| {
            bots.fixed(0, body(time, 5.0, 0.0, true), Some(1.0));
            bots.fixed(1, body(time, 25.0, 0.0, alive), Some(1.0));
            let fallen = u32::try_from(deaths.len()).expect("few");
            let kills = Some(table_of(2, deaths));
            bots.facts(WorldFacts { kills, ..stats(time, vec![(fallen, 0, 0), (0, fallen, 0)]) })
        };
        let once = [(1, Some(0))];
        let twice = [(1, Some(0)); 2];
        world(1_000, true, &[]);
        death_line(&world(2_000, false, &once), 1);
        world(3_000, true, &once);
        death_line(&world(4_000, false, &twice), 1);
    }

    /// [TR1] A killer that died in the world that shows its kill (live, 74 records in nine matches): its spot and speed are
    /// those of its last alive world, so the range is the real 20 m, not the 5 m from the victim to the map's origin.
    #[test]
    fn a_killer_dead_in_the_same_world_keeps_its_spot_and_speed() {
        let mut bots = two_bots();
        bots.fixed(0, body(1_000, 5.0, 4.2, true), Some(1.0));
        bots.fixed(1, body(1_000, 25.0, 1.5, true), Some(1.0));
        bots.facts(stats(1_000, vec![(0, 0, 0), (0, 0, 0)]));
        bots.fixed(0, body(1_500, 5.0, 0.0, false), Some(0.0));
        bots.fixed(1, body(1_500, 25.0, 0.0, false), Some(0.0));
        let kills = Some(table_of(2, &[(0, Some(1)), (1, None)]));
        let line = death_line(&bots.facts(WorldFacts { kills, ..stats(1_500, vec![(0, 1, 0), (1, 1, 0)]) }), 0);
        assert!(line.starts_with("death: bot 0 killed by bot 1 at 20.0 m, "), "{line}");
        assert!(line.contains("killer standing, 1.5 m/s, "), "{line}");
    }

    /// A thief who drops our battery alive has us look for it; one who died with it and came back between two worlds dropped it
    /// where he fell, not alive.
    #[test]
    fn a_thief_who_came_back_between_two_worlds_dropped_nothing_alive() {
        use super::super::side::Team;
        let looks = |died: bool| {
            let mut bots = two_bots();
            bots.tracker.set_containers(vec![(Team::First, Vec3::ZERO)]);
            let mut world = |time: u32, inserted: u32, deaths: u32, battery: BatteryState| {
                bots.fixed(0, body(time, 5.0, 0.0, true), Some(1.0));
                bots.fixed(1, Fix { inserted, ..body(time, 2.0, 0.0, true) }, Some(1.0));
                let holds = if matches!(battery, BatteryState::Carried(_)) { Carried::Battery(0) } else { Carried::Nothing };
                bots.facts(WorldFacts { batteries: vec![battery], holders: vec![Some(Carried::Nothing), Some(holds)], ..stats(time, vec![(0, 0, 0), (0, deaths, 0)]) })
            };
            world(1_000, 100, 0, BatteryState::Home(0));
            world(2_000, 100, 0, BatteryState::Carried(None));
            let (inserted, deaths) = if died { (2_800, 1) } else { (100, 0) };
            let notes = world(3_000, inserted, deaths, BatteryState::Free(Vec3::new(3.0, 0.0, 0.0)));
            notes.iter().any(|n| n.text.contains("its thief no longer carrying it"))
        };
        assert!(looks(false));
        assert!(!looks(true));
    }

    /// What becomes of Artifact Hunt's artefact wakes both teams' commanders at once: it appears, is taken, falls, is gone. A world that shows
    /// nothing new of it wakes nobody.
    #[test]
    fn the_artefacts_news_wakes_both_commanders() {
        use super::super::view::{HuntArtefact, HuntShown, RoundShown, TakeRule};
        let sides = [Side::FIRST, Side::SECOND];
        let mode = survarium::v026g::maps::RuleMode::ArtefactHunt;
        let mut bots = Bots::new(0x7A1, mode, 0, &sides, &[true; 2], &[None; 2], Arc::new(Tuning::default()), Trace::none(0));
        for place in 0..2 {
            bots.entered(place, true, 100);
        }
        let bases = [Vec3::ZERO, Vec3::new(50.0, 0.0, 0.0)];
        let HuntShown { map, mut round } = HuntShown::awaited_for_test(1_000, bases);
        bots.tracker.set_hunt(map);
        // When each commander's pass is due after the world of `time`, which shows `of`: at 100 s if that world wakes it not.
        let mut due_after = |time: u32, of: HuntArtefact| {
            for slot in bots.sides.slots() {
                bots.sides.state_mut(slot).clock.next = 100_000;
            }
            let RoundShown::Play { of: shown, .. } = &mut round else { panic!("a round is played") };
            *shown = of;
            bots.facts(WorldFacts { hunt: Some(round), ..stats(time, vec![(0, 0, 0); 2]) });
            bots.sides.iter().map(|state| state.clock.next).collect::<Vec<u32>>()
        };
        let at = Vec3::new(25.0, 0.13, 0.0);
        let lies = HuntArtefact::OnMap(ArtefactOnMap::Lying { at, until: 60_000, take: TakeRule::hunt_for_test(0.3, &[at], bases) });
        let taken = HuntArtefact::OnMap(ArtefactOnMap::Carried { by: 0 });
        for (time, of, wakes) in [
            (1_000, HuntArtefact::Awaited, false),
            (2_000, lies, true),
            (3_000, lies, false),
            (4_000, taken, true),
            (5_000, taken, false),
            (6_000, lies, true),
            (7_000, HuntArtefact::Awaited, true),
        ] {
            assert_eq!(due_after(time, of), [if wakes { time } else { 100_000 }; 2], "{of:?}");
        }
    }

    /// A match of `scopes`, place 0 a human's, all alive at 1 s; then the world at 1.5 s with `deaths`, each `(victim, killer)`: its
    /// notes. `table`: the worlds say who killed whom.
    fn after_deaths(scopes: &[impl Into<Scope> + Copy], deaths: &[(Place, Option<Place>)], table: bool) -> (Bots, Vec<Note>) {
        let n = scopes.len();
        let sides: Vec<Side> = scopes.iter().map(|&scope| scope.into().side()).collect();
        let driven: Vec<bool> = (0..n).map(|place| place != 0).collect();
        let mode = match sides[0] {
            Side::Team(_) | Side::Party(_) => survarium::v026g::maps::RuleMode::Batteries,
            Side::Lone(_) => survarium::v026g::maps::RuleMode::FreeForAll,
        };
        let mut bots = Bots::new(0x7A1, mode, 0, scopes, &driven, &vec![None; n], Arc::new(Tuning::default()), Trace::none(0));
        for place in 0..n {
            bots.entered(place, true, 100);
            bots.fixed(place, body(1_000, 10.0 * place as f32, 1.0, true), Some(1.0));
        }
        let world = |time, deaths: &[(Place, Option<Place>)]| {
            let mut told = vec![(0, 0, 0); n];
            for &(victim, by) in deaths {
                told[victim].1 += 1;
                if let Some(by) = by.filter(|&by| sides[by] != sides[victim]) {
                    told[by].0 += 1;
                }
            }
            // No kind of kill rose: the record says plain, or a teammate's.
            let kills = table.then(|| table_of(n, deaths));
            WorldFacts { kills, kill_kinds: vec![[0; 4]; n], ..stats(time, told) }
        };
        bots.facts(world(1_000, &[]));
        for &(victim, _) in deaths {
            bots.fixed(victim, body(1_500, 0.0, 0.0, false), Some(0.0));
        }
        let notes = bots.facts(world(1_500, deaths));
        (bots, notes)
    }

    fn duels(bots: &Bots, side: Side) -> usize {
        bots.sides.crew_of(bots.sides.slot_of(Scope::whole(side))).dial.duels_kept()
    }

    const LONE: [Side; 4] = [Side::Lone(0), Side::Lone(1), Side::Lone(2), Side::Lone(3)];
    const TEAMS: [Side; 4] = [Side::FIRST, Side::FIRST, Side::SECOND, Side::SECOND];

    /// Every player alone: a human killed by a bot books the duel once, in the bots' one crew, not once for each of his three
    /// enemy sides. His own side keeps nothing.
    #[test]
    fn a_lone_human_killed_by_a_bot_books_one_duel() {
        let (bots, _) = after_deaths(&LONE, &[(0, Some(1))], true);
        assert_eq!(bots.sides.crews().count(), 1);
        assert_eq!(duels(&bots, Side::Lone(1)), 1);
        assert_eq!(bots.sides.slot(Scope::whole(Side::Lone(0))), None, "a human's side has no state");
    }

    /// Every player alone: the human kills a bot while a bot kills another, in one world. The table gives each death its own killer, so
    /// the human's kill is booked and each dead bot's side has his killer.
    #[test]
    fn two_kills_in_one_world_of_single_players_are_told_apart() {
        let (bots, _) = after_deaths(&LONE, &[(1, Some(0)), (2, Some(3))], true);
        assert_eq!(duels(&bots, Side::Lone(1)), 1, "the human's kill; the bot's of a bot is none");
        let killer = |side: Side| bots.sides.of(Scope::whole(side)).features.threat.deaths.iter().map(|d| d.killer).collect::<Vec<_>>();
        assert_eq!((killer(Side::Lone(1)), killer(Side::Lone(2)), killer(Side::Lone(3))), (vec![Some(0)], vec![Some(3)], vec![]));
    }

    /// Two teams, two kills by one team in one world: the table gives each death its own killer too, and the human's kill is a duel.
    #[test]
    fn two_kills_in_one_world_of_two_teams_are_told_apart() {
        let (bots, _) = after_deaths(&TEAMS, &[(2, Some(0)), (3, Some(1))], true);
        let threat = |side: Side| &bots.sides.of(Scope::whole(side)).features.threat;
        assert_eq!(threat(Side::SECOND).deaths.iter().map(|d| d.killer).collect::<Vec<_>>(), [Some(0), Some(1)]);
        assert_eq!(threat(Side::FIRST).kills.iter().map(|k| k.killer).collect::<Vec<_>>(), [Some(0), Some(1)]);
        assert_eq!(duels(&bots, Side::SECOND), 1);
    }

    /// A player falls to a pair on the road: the camp of the same party has not heard of it.
    #[test]
    fn a_group_knows_of_the_kills_of_its_own_men_alone() {
        let [camp, pair] = [1, 2].map(|group| Scope::of_group(Party::numbered(1), group));
        let (bots, _) = after_deaths(&[Scope::whole(Side::party(0)), camp, pair], &[(0, Some(2))], true);
        let kills = |scope| bots.sides.of(scope).features.threat.kills.iter().map(|kill| kill.killer).collect::<Vec<_>>();
        assert_eq!((kills(camp), kills(pair)), (vec![], vec![Some(2)]));
    }

    /// Men of a group do not know that a mate is dead, nor who killed him, until one of them sees it: the kill feed tells them nothing.
    #[test]
    fn the_kill_feed_tells_a_group_nothing_of_its_dead() {
        let camp = Scope::of_group(Party::numbered(1), 1);
        for (places, known) in [(TEAMS.map(Scope::whole), 1), ([Scope::whole(Side::party(0)), camp, camp, camp], 0)] {
            let (bots, _) = after_deaths(&places, &[(2, Some(0))], true);
            let state = bots.sides.of(places[2]);
            let (combat, threat) = (&state.knowledge.combat, &state.features.threat);
            assert_eq!([combat.danger.len(), combat.losses.len(), threat.deaths.len()], [known; 3], "{}", places[2]);
        }
    }

    /// Every side knows how long the man with the artefact has stayed, its bot dead or alive through it, but his own.
    #[test]
    fn every_side_but_his_own_knows_where_the_artefacts_holder_stays() {
        use crate::v026g::bots::view::{ArtefactOnMap, LoneShown, TakeRule};
        let mode = survarium::v026g::maps::RuleMode::CatchTheBattery;
        let mut bots = Bots::new(0x7A1, mode, 0, &LONE, &[true; 4], &[None; 4], Arc::new(Tuning::default()), Trace::none(0));
        let taken = Vec3::new(10.0, 2.0, 0.0);
        for s in 1..=13 {
            for place in 0..4 {
                bots.entered(place, true, 100);
                bots.fixed(place, body(s * 1_000, 10.0 * place as f32, 0.0, place != 3 || s < 5), Some(1.0));
            }
            let lies = Some(ArtefactOnMap::Lying { at: taken, until: 60_000, take: TakeRule::for_test() });
            let artefact = if s < 2 { lies } else { Some(ArtefactOnMap::Carried { by: 1 }) };
            let lone = Some(LoneShown::catch_for_test(artefact, &[]));
            bots.facts(WorldFacts { time: s * 1_000, lone, ..WorldFacts::default() });
        }
        let told = LONE.map(|side| bots.sides.of(Scope::whole(side)).knowledge.stays(1, 13_000, 0, 0.0));
        assert_eq!(told, [Some(taken), None, Some(taken), Some(taken)]);
    }

    /// A teammate's kill is no enemy's: no duel, no killer for the threat spots or the breach; the death's record names him.
    #[test]
    fn a_teammates_kill_is_no_enemys() {
        let (bots, notes) = after_deaths(&TEAMS, &[(1, Some(0))], true);
        assert_eq!((duels(&bots, Side::FIRST), duels(&bots, Side::SECOND)), (0, 0));
        assert_eq!(bots.sides.of(Scope::FIRST).features.threat.deaths.iter().map(|d| d.killer).collect::<Vec<_>>(), [None]);
        assert_eq!(bots.sides.of(Scope::SECOND).features.threat.kills.iter().map(|k| k.killer).collect::<Vec<_>>(), [None]);
        let line = death_line(&notes, 1);
        assert!(line.starts_with("death: bot 1 killed by human 0 at 10.0 m, teammate kill"), "{line}");
    }

    /// A death the table gives to no other player is told from one no table tells of: in the record alone, neither has a killer.
    #[test]
    fn a_death_by_the_world_says_so() {
        for sides in [&LONE, &TEAMS] {
            let (bots, notes) = after_deaths(sides, &[(2, None)], true);
            assert_eq!(bots.sides.of(Scope::whole(sides[2])).features.threat.deaths.iter().map(|d| d.killer).collect::<Vec<_>>(), [None]);
            assert_eq!(duels(&bots, sides[2]), 0);
            let line = death_line(&notes, 2);
            assert!(line.starts_with("death: bot 2 killed by the world or its own hand; victim "), "{line}");
        }
    }

    /// Catch the Artifact's dial has every second a player's held time grew by, a bot's and a human's told apart, and no kill.
    #[test]
    fn the_held_time_is_booked_where_the_match_is_won_by_it() {
        use crate::v026g::bots::view::LoneShown;
        let dial_after = |mode| {
            let mut bots = Bots::new(0x7A1, mode, 0, &LONE, &[false, true, true, true], &[None; 4], Arc::new(Tuning::default()), Trace::none(0));
            for place in 0..4 {
                bots.entered(place, true, 100);
            }
            for (time, held) in [(1_000, [0, 0]), (2_000, [1, 0]), (60_000, [21, 0]), (100_000, [21, 42])] {
                for place in 0..4 {
                    bots.fixed(place, body(time, 10.0 * place as f32, 0.0, place != 0 || time != 60_000), Some(1.0));
                }
                let lone = LoneShown::catch_for_test(None, &[(0, held[0]), (2, held[1])]);
                let kills = Some(table_of(4, if time < 60_000 { &[] } else { &[(0, Some(1))] }));
                bots.facts(WorldFacts { kills, lone: Some(lone), ..stats(time, vec![(0, u32::from(time >= 60_000), 0), (0, 0, 0), (0, 0, 0), (0, 0, 0)]) });
            }
            let tuning = Tuning::default().skill;
            let look = bots.sides.crew_of_mut(bots.sides.slot_of(Scope::whole(LONE[1]))).dial.balance(120_000, &tuning);
            (look, duels(&bots, LONE[1]))
        };
        let (look, duels) = dial_after(survarium::v026g::maps::RuleMode::CatchTheBattery);
        assert!(matches!(look, Some(Balance::Stepped { read: 2.0, new_events: 3, .. })), "{look:?}");
        assert_eq!(duels, 0);
        assert_eq!(dial_after(survarium::v026g::maps::RuleMode::FreeForAll), (None, 1), "one kill is too little to go by");
    }

    /// A person leads while he has held longer than every bot in the match so far. One who has left does not count, nor does a match
    /// won by kills.
    #[test]
    fn a_person_leads_by_the_whole_matchs_held_time() {
        use crate::v026g::bots::view::LoneShown;
        let mut bots = Bots::new(0x7A1, survarium::v026g::maps::RuleMode::CatchTheBattery, 0, &LONE, &[false, false, true, true], &[None; 4], Arc::new(Tuning::default()), Trace::none(0));
        for place in 0..4 {
            bots.entered(place, true, 100);
        }
        let leads = |bots: &mut Bots, time, held: [u32; 4]| {
            for place in 0..4 {
                bots.fixed(place, body(time, 10.0 * place as f32, 0.0, true), Some(1.0));
            }
            let held: Vec<_> = held.into_iter().enumerate().collect();
            bots.facts(WorldFacts { lone: Some(LoneShown::catch_for_test(None, &held)), ..stats(time, vec![(0, 0, 0); 4]) });
            bots.sides.crew_of_mut(bots.sides.slot_of(Scope::whole(LONE[2]))).dial.person_leads
        };
        assert!(!leads(&mut bots, 1_000, [0, 0, 0, 0]), "nobody held it");
        assert!(leads(&mut bots, 60_000, [5, 40, 39, 0]));
        assert!(leads(&mut bots, 500_000, [5, 40, 39, 39]), "whenever it was");
        assert!(!leads(&mut bots, 510_000, [5, 40, 40, 39]), "level is no lead");
        assert!(leads(&mut bots, 520_000, [5, 41, 40, 39]));
        bots.entered(1, false, 520_100);
        assert!(!leads(&mut bots, 521_000, [5, 41, 40, 39]), "the one who led has left");
    }

    /// A world without the table: its deaths are counted (each side's danger spot), with no killer.
    #[test]
    fn a_world_without_the_table_names_no_killer() {
        for sides in [&LONE, &TEAMS] {
            let (bots, notes) = after_deaths(sides, &[(2, Some(0))], false);
            let state = bots.sides.of(Scope::whole(sides[2]));
            assert_eq!(state.knowledge.combat.danger.len(), 1);
            assert_eq!(state.features.threat.deaths.iter().map(|d| d.killer).collect::<Vec<_>>(), [None]);
            assert_eq!(duels(&bots, sides[2]), 0);
            assert!(notes.iter().any(|n| n.text.starts_with("death: bot 2 killed, no paired killer")), "{notes:?}");
        }
    }
}
