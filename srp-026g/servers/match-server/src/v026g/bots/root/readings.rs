//! A trusted world's word on one place: its hurts, hands, legs and protection, its kit, gun and pockets, its pools and drugs,
//! and the hits its statistics show. The word on where the body is goes through [`Bots::fixed`] (`fixed/`).

use survarium::v026g::arms_race::Gun as RungGun;

use super::super::motor::Hurt;
use super::super::pools::{LimbMax, Pools};
use super::super::side::{Side, Team};
use super::super::side_states::SideSlot;
use super::super::view::Place;
use super::super::{Bots, FallSave, Note, accuracy, body, guns, hands, hit_share, legs, pockets, protection, reflex, sprint_gates, stamina, stock};

impl Bots {
    /// A trusted world's word on one place's hurts (with its body's,
    /// [`Self::fixed`]): what its jumps may do ([`Hurt::may_jump`]).
    pub(crate) fn hurt(&mut self, place: Place, hurt: Hurt) {
        self.tracker.set_legs(place, Some(hurt.legs_factor()));
        self.tracker.set_leg_damage(place, hurt.leg_damage);
        if let Some(Some(bot)) = self.bots.get_mut(place) {
            bot.hits.hurt = hurt;
            // [A217] A hit after a drug's press stops it (patch 84): the pantry keeps the first one.
            if let Some(hit) = hurt.last_hit_ms {
                bot.features.stock.pantry.hit(hit);
            }
        }
    }

    /// [S6] A trusted world's word on what may stop a lethal fall's hit for one place ([`FallSave`]).
    pub(crate) fn fall_save(&mut self, place: Place, second_chance: Option<bool>) {
        if let Some(Some(bot)) = self.bots.get_mut(place) {
            bot.hits.fall_save = match second_chance {
                None => FallSave::Unread,
                Some(true) => FallSave::SecondChance,
                Some(false) => FallSave::Nothing,
            };
        }
    }

    /// [Gap 8] A trusted world's spawn protection of one place (its damage model's end and fade).
    pub(crate) fn protection(&mut self, place: Place, end: Option<u32>, fade: u32) {
        self.tracker.set_protection(place, end, fade);
    }

    /// [Gap 8] Each bot's enemies that cannot be hurt and until when, by its team's rule (`combat.spawn_protection`,
    /// `cheats.enemy_protection_exact`): after a world.
    /// Returns each base entry that added an enemy to a bot's list or moved his end later (bot, enemy, his base's team,
    /// until), for the log; counted for the match's end ([`Self::base_report`]).
    pub(crate) fn share_protection(&mut self) -> Vec<(Place, Place, Team, u32)> {
        let mut changes = Vec::new();
        for bot in self.bots.iter_mut().flatten() {
            let mut list = self.tracker.protected_enemies(bot.side, false);
            // [item 4] An enemy its own senses (or its team's word) last put inside his team's base is protected for the
            // base's duration after that: the fair rule.
            for track in bot.memory.tracks() {
                let Some((at, time)) = track.own else {
                    continue;
                };
                let Some(team) = self.tracker.living_side(track.who).filter(|&side| side != bot.side).and_then(Side::team) else {
                    continue;
                };
                let Some(until) = protection::base_until(&self.bases, team, at, time) else {
                    continue;
                };
                match list.iter_mut().find(|(place, _)| *place == track.who) {
                    Some((_, was)) if *was >= until => {}
                    Some((_, was)) => {
                        *was = until;
                        self.base_counts.1 += 1;
                        changes.push((bot.place, track.who, team, until));
                    }
                    None => {
                        list.push((track.who, until));
                        self.base_counts.0 += 1;
                        changes.push((bot.place, track.who, team, until));
                    }
                }
            }
            // [patch 179] An enemy it heard or saw fire a gun in his present life is protected no more, the base's entry
            // too (the exact rule's world end is already none after his shot).
            #[cfg(test)]
            let rule_off = protection::held::SHOT_RULE_OFF.load(std::sync::atomic::Ordering::Relaxed);
            #[cfg(not(test))]
            let rule_off = false;
            if !rule_off {
                self.shot_ends += bot.sensing.shots_known.end_protection(&mut list, |who| self.tracker.spawned_at(who));
            }
            #[cfg(test)]
            bot.reflex.set_shooters(list.iter().map(|&(who, _)| who).filter(|&who| self.tracker.fired_this_life(who)).collect());
            bot.reflex.set_protected(list);
        }
        changes
    }

    /// [Gap 7] A trusted world's hand wounds of one place: a bot's own weapon is gated as the client gates it
    /// ([`hands::Hands`], `combat.hands_from_world`).
    pub(crate) fn hands(&mut self, place: Place, hands: hands::Hands) {
        let Some(Some(bot)) = self.bots.get_mut(place) else {
            return;
        };
        bot.reflex.set_hands(hands);
    }

    /// [Gap 7] The hands' regeneration delay of the body at `place`: a bot's from its Metabolism.
    pub(crate) fn hand_delay_ms(&self, place: Place) -> u32 {
        let sooner = self.bots.get(place).and_then(Option::as_ref).map_or(0, |bot| bot.features.stock.pantry.factors().regeneration_sooner_ms);
        hands::regeneration_delay_ms(sooner)
    }

    /// [Gap 15] A trusted world's kit in use (`current_index`) of a living place: a bot whose life is in another kit than
    /// the one it counts on is put in that kit ([`Bot::wear`], `combat.worn_kit_from_world`): the client spawns a body in
    /// its own list's kit, which a game that loaded a world mid-match keeps over the bot's choice (F56). A note when it
    /// moves.
    pub(crate) fn worn_kit(&mut self, place: Place, kit: u8, time: u32) -> Vec<Note> {
        let mut notes = Vec::new();
        let Some(Some(bot)) = self.bots.get_mut(place) else {
            return notes;
        };
        let was = bot.gear.kit;
        if !bot.wear(usize::from(kit)) {
            return notes;
        }
        // Keep the bot's drug pantry in sync with the world's worn kit so subsequent
        // world course/stock updates apply to the active kit.
        bot.features.stock.pantry.new_life(bot.gear.kit);
        // The bar's rates of the kit this life is in, as at a spawn in it.
        bot.effort.stamina.set_rates(bot.gear.rates());
        log::debug!("bot place {place} synced worn kit {} (was {}) and pantry", bot.gear.kit + 1, was + 1);
        bot.note(&mut notes, time, format!("wears kit {} (the world's), not kit {}", bot.gear.kit + 1, was + 1));
        notes
    }

    /// [Arms Race] A trusted world shows a living place with the gun of rung `gun` of the ladder in weapon 1's slot, and
    /// `carried` rounds of it where it says: a bot with another rung's gun has that one from here on ([`Bot::hold_rung`]). The
    /// client changes the gun by itself, at the kill that ends a rung. A note when it moves.
    pub(crate) fn hold_rung(&mut self, place: Place, gun: RungGun, carried: Option<u32>, time: u32) -> Vec<Note> {
        let mut notes = Vec::new();
        if let Some(Some(bot)) = self.bots.get_mut(place)
            && bot.hold_rung(gun, carried)
        {
            // Another gun, another weight.
            bot.effort.stamina.set_rates(bot.gear.rates());
            let held = bot.reflex.held_gun().item;
            bot.note(&mut notes, time, format!("has gun {} of the ladder: {held}", gun.get() + 1));
        }
        notes
    }

    /// [Gap 11] A trusted world made at `time` shows a bot's own pockets of the kit in use (`world`): its grenade and
    /// smoke pockets ([`view::Tracker::own_stacks`]) and its trap pocket ([`traps::Habit::read`]) hold the world's units
    /// (`combat.stacks_from_world`).
    pub(crate) fn own_stacks(&mut self, place: Place, time: u32, world: &pockets::WorldPockets) {
        let Some(Some(bot)) = self.bots.get_mut(place) else {
            return;
        };
        let trap = survarium::v026g::loadouts::BOT_TRAP.name;
        if let Some((_, stack)) = world.slots.iter().flatten().find(|(name, _)| *name == trap) {
            bot.features.traps.habit.read(time, stack.in_hand);
        }
        self.tracker.own_stacks(place, world.kit, time, world.slots.map(|slot| slot.map(|(_, stack)| stack)));
    }

    /// [Gap 3] A trusted world made at `at` shows a bot's weapon reloading with the reload clip `clip`
    /// ([`guns::ReloadClip`]): its ledger's reload ends at the clip's end
    /// ([`reflex::Reflex::reload_clip`]). Returns the ledger's end before and after when it moved, for the log.
    pub(crate) fn reload_clip(&mut self, place: Place, at: u32, clip: guns::ReloadClip) -> Option<(u32, u32)> {
        let Some(Some(bot)) = self.bots.get_mut(place) else {
            return None;
        };
        bot.reflex.reload_clip(at, clip)
    }

    /// [Gap 3, F7] A trusted world's word on one place's weapon in hands ([`guns::GunWorld`]): a bot's own ledger is laid
    /// against it ([`reflex::Reflex::gun_world`], `combat.gun_from_world`), when the world's kit in use is the one its
    /// arms are of.
    pub(crate) fn own_gun(&mut self, place: Place, gun: guns::GunWorld) {
        let Some(Some(bot)) = self.bots.get_mut(place) else {
            return;
        };
        if usize::from(gun.kit) != bot.gear.kit {
            return;
        }
        bot.reflex.gun_world(gun);
    }

    /// [F1] A trusted world's saved stamina record of one place (`srp_validate::world::Stamina`): a bot's own bar is the
    /// record's at the world's time, its ticks since played again on it ([`stamina::Reckoning::saved`]); a human's low-stamina
    /// flag is propagated to the tracker's body so its sprint gate stays accurate between worlds.
    pub(crate) fn stamina(&mut self, place: Place, saved: stamina::Saved) {
        if let Some(Some(bot)) = self.bots.get_mut(place) {
            bot.effort.stamina.saved(saved);
        } else {
            self.tracker.set_low_stamina(place, saved.low);
        }
    }

    /// [F12] The leg regeneration delay of the body at `place` (its wounds are held this long after the leg's last hit): a
    /// bot's from its Metabolism, any other body's the game data's alone.
    pub(crate) fn wound_delay_ms(&self, place: Place) -> u32 {
        let sooner = self.bots.get(place).and_then(Option::as_ref).map_or(0, |bot| bot.features.stock.pantry.factors().regeneration_sooner_ms);
        legs::regeneration_delay_ms(sooner)
    }

    /// [2e] A trusted world's recent hits on one place (`m_recent_hits`: the world's ms, each hit's stopping speed): the
    /// stagger of its reckoned body ([`kin::SprintGates`], [`kin::SpeedTerms::LegsStagger`]).
    pub(crate) fn hits(&mut self, place: Place, hits: &[(u32, f32)]) {
        self.tracker.set_hits(place, hits);
        self.hits_taken(place, hits.iter().map(|&(at, _)| at));
    }

    /// [fix-team logging] The hits of this life, for the death record (`death_log`) alone: a new life starts the list.
    pub(crate) fn hits_taken(&mut self, place: Place, hits: impl IntoIterator<Item = u32>) {
        let life = self.tracker.body(place).and_then(|body| body.fix()).map_or(0, |fix| fix.inserted);
        if self.life_hits.len() <= place {
            self.life_hits.resize(place + 1, (0, Vec::new()));
        }
        let (start, times) = &mut self.life_hits[place];
        if *start != life {
            *start = life;
            times.clear();
        }
        for at in hits {
            if at >= life && !times.contains(&at) {
                times.push(at);
            }
        }
        times.sort_unstable();
    }

    /// [F42] A world's crouch selector state for `place`'s body, made at `at` ([`body::Creep`]).
    pub(crate) fn creep(&mut self, place: Place, at: u32, creep: body::Creep) {
        self.tracker.set_creep(place, at, creep);
    }

    /// [A388 (e) gap 5] A world's word on `place`'s reload, any body's: under way at `at`, its reload clip as the world's mixing
    /// tree has it (`None`: its end not read). The body's reckoned sights and sprint are refused until the clip's end.
    pub(crate) fn world_reload(&mut self, place: Place, at: u32, clip: Option<guns::ReloadClip>) {
        match clip {
            Some(guns::ReloadClip::Ends(until) | guns::ReloadClip::Foretold(until)) => sprint_gates::world_reloads::read(self.tracker.world_reload(place, at, until)),
            Some(guns::ReloadClip::Cancelled) | None => sprint_gates::world_reloads::not_read(),
        }
    }

    /// [A388 (e)] A world's word on `place`'s tube reload loop, every world of every place: `under_way` while its gun in hands is
    /// in it. The sights and sprint are refused from the first such world until a world shows it over.
    pub(crate) fn world_tube_reload(&mut self, place: Place, at: u32, under_way: bool) {
        if under_way {
            sprint_gates::world_reloads::tube();
        }
        self.tracker.world_tube_reload(place, at, under_way);
    }

    /// A trusted world's word on one place's health pools, its `part_health` (with its body's, [`Self::fixed`]): the
    /// consumables' need. A bot's limbs hold what its own medical skills give them (Strong Bones,
    /// [`super::super::stock::DrugFactors`]); a world without the pools changes nothing.
    pub(crate) fn pools(&mut self, place: Place, part_health: &[f32]) {
        if let Some(pools) = Pools::of_world(part_health, self.limb_max(place)) {
            self.seen_pools(place, pools);
        }
    }

    /// [Strong Bones] What a whole arm or leg of `place`'s body holds: its bot's own medical skills
    /// ([`super::super::stock::DrugFactors`]), the native most for a place with no bot.
    pub(crate) fn limb_max(&self, place: Place) -> LimbMax {
        match self.bots.get(place) {
            Some(Some(bot)) => bot.features.stock.pantry.factors().limb_max,
            _ => LimbMax::NATIVE,
        }
    }

    /// The bench stand-in's word on one place's pools, as its own model has them (fixed limb pools: it has no Strong
    /// Bones).
    #[cfg(test)]
    pub(crate) fn stand_in_pools(&mut self, place: Place, pools: Pools) {
        self.seen_pools(place, pools);
    }

    fn seen_pools(&mut self, place: Place, pools: Pools) {
        if let Some(Some(bot)) = self.bots.get_mut(place) {
            bot.features.stock.pools = Some(pools);
        }
        // A client test reads the human's pools (the owner's): the bots have their own.
        #[cfg(any(test, feature = "client-test"))]
        if !self.is_bot(place)
            && let Some(link) = self.client_tests.as_mut()
        {
            link.note_pools(pools);
        }
    }

    /// [Gap 14] A trusted world's received damage from enemies by place (statistics `received_damage`, summed over the
    /// kits and inflictors; `None`: the world carried no statistics). Read before the bodies ([`Self::hit_kind`]).
    pub(crate) fn received_damage(&mut self, sums: Option<Vec<f32>>) {
        self.received = sums;
    }

    /// [Gap 14] After the world's body of `place` ([`Self::hurt`]), made at `time`: whether its new last hit was an
    /// enemy's ([`hit_kind::HitKind::world`]), and the last hit its fight decisions go by. A world with no statistics for
    /// the place (an empty statistics section: the client had no statistics object) says nothing of the kind: for that
    /// world the last hit is any hit, as with the switch off, and the world is counted ([`hit_kind::HitKind::unread`]).
    pub(crate) fn hit_kind(&mut self, place: Place, time: u32) {
        let received = self.received.as_ref().and_then(|sums| sums.get(place).copied());
        let Some(Some(bot)) = self.bots.get_mut(place) else {
            return;
        };
        let had_baseline = bot.hits.hit_kind.has_reading();
        (bot.hits.fight_hit_ms, bot.hits.fight_hit_source) = match received {
            Some(received) => {
                bot.hits.hit_kind.world(time, bot.hits.hurt.last_hit_ms, received);
                let enemy_hit_ms = bot.hits.hit_kind.enemy_hit_ms();
                let source = if had_baseline {
                    reflex::HitSource::EnemyOnly { enemy_hit_ms }
                } else {
                    reflex::HitSource::HealthFallback
                };
                (enemy_hit_ms, source)
            }
            None => {
                bot.hits.hit_kind.unread += 1;
                (bot.hits.hurt.last_hit_ms, reflex::HitSource::HealthFallback)
            }
        };
    }

    /// [Gap 9] A trusted world's enemy-hit counts by place (statistics event 23): a bot whose count rose since the world
    /// before hit an enemy in between (its hit marker).
    pub(crate) fn hit_markers(&mut self, hits: &[u32]) {
        self.hit_marked = hits
            .iter()
            .enumerate()
            .map(|(place, &now)| now > self.hit_counts.get(place).copied().unwrap_or(now))
            .collect();
        self.hit_counts = hits.to_vec();
    }

    /// A trusted world's bullets fired and hits by place (statistics events 22 and 23, over the kits), for the match's hit share
    /// by shooter ([`hit_share`]): a bot at its life's skill, any other place a human's.
    pub(crate) fn shot_counts(&mut self, counts: &[(u32, u32)]) {
        let (bots, sides) = (&self.bots, &self.sides);
        self.hit_share.world(counts, |place| {
            Some(match bots.get(place).and_then(Option::as_ref) {
                Some(bot) => hit_share::Shooter::Bot { crew: sides.of(bot.scope()).crew, skill: bot.skill },
                None => hit_share::Shooter::Human,
            })
        });
    }

    /// [accuracy] A trusted world's counts by place ([`accuracy::PlaceCounts`]) at its time `world_ms`: each bot's rounds
    /// pressed up to that time and not taken before, by its targets' kind, and the world's rises go to the match's accuracy
    /// counts.
    pub(crate) fn accuracy_world(&mut self, counts: &[accuracy::PlaceCounts], world_ms: u32) {
        let is_bot: Vec<bool> = self.bots.iter().map(Option::is_some).collect();
        let who: Vec<accuracy::Occupant> = self
            .bots
            .iter_mut()
            .map(|bot| match bot {
                Some(bot) => {
                    let mut aimed = accuracy::Aimed::default();
                    for (target, rounds) in bot.reflex.take_rounds_at(world_ms) {
                        if is_bot.get(target).copied().unwrap_or(false) {
                            aimed.bots += rounds;
                        } else {
                            aimed.humans += rounds;
                        }
                    }
                    accuracy::Occupant::Bot(accuracy::BotNow {
                        side: bot.side,
                        skill: bot.skill,
                        held: bot.reflex.held_gun().class,
                        aimed,
                    })
                }
                None => accuracy::Occupant::Other,
            })
            .collect();
        self.accuracy.world(counts, &who);
    }

    /// A trusted world's word on one place's last bullet hit, made at the world's time `hit_ms` (`m_last_hit_time_ms`;
    /// 0: none). A new one on an enemy of a team is a hit its bot saw land if the bot fired at him within that team's
    /// `worth.credit_ms` before it: a hit marker and a puff of blood, not a read of his pools (a zone, a fall or
    /// bleeding is no bullet; a teammate human's bullet is not its bot's). The weapon's nominal damage is the share
    /// ([`worth::Wounds::landed`]); the bot that fired last before the hit gets it.
    pub(crate) fn bullet_hit(&mut self, victim: Place, hit_ms: u32) {
        if self.seen_hits.len() <= victim {
            self.seen_hits.resize(victim + 1, 0);
        }
        if hit_ms == 0 || hit_ms <= self.seen_hits[victim] {
            return;
        }
        self.seen_hits[victim] = hit_ms;
        let life = self
            .tracker
            .body(victim)
            .and_then(|body| body.fix())
            .map_or(0, |fix| fix.inserted);
        // Per side of bots: the bot that fired at him last, within its tuning's window, and the weapon's nominal damage.
        let mut best: Vec<(SideSlot, u32, Place, f32)> = Vec::new();
        for bot in self.bots.iter().flatten() {
            let slot = self.sides.slot_of(bot.scope());
            let window = self.sides.tuning(slot).aim.combat.worth.credit_ms;
            // [Gap 9] Its own hit marker went in the interval.
            let marked = self.hit_marked.get(bot.place).copied().unwrap_or(false);
            if marked
                && let Some((at, share)) = bot.reflex.shot_landed(victim, hit_ms, window)
            {
                match best.iter_mut().find(|(side, ..)| *side == slot) {
                    Some(shot) if at > shot.1 => *shot = (slot, at, bot.place, share),
                    Some(_) => {}
                    None => best.push((slot, at, bot.place, share)),
                }
            }
        }
        for slot in self.sides.slots() {
            if let Some(&(_, _, by, share)) = best.iter().find(|(side, ..)| *side == slot) {
                self.sides.state_mut(slot).knowledge.enemies.wounds.landed(victim, life, share, by, hit_ms);
            }
        }
    }

    /// [Gap 11] A trusted world made at `time` shows a bot's kit in use `kit` with the drug courses `shown`
    /// ([`stock::world_courses`]): its presses take them (`heal.course_from_world`, [`stock::Pantry::courses`]).
    /// Returns the presses whose course changed ([`stock::Pantry::courses`]), for the log.
    pub(crate) fn courses(
        &mut self,
        place: Place,
        time: u32,
        kit: usize,
        shown: &[stock::ShownDrug],
    ) -> Vec<stock::CourseChange> {
        let Some(Some(bot)) = self.bots.get_mut(place) else {
            return Vec::new();
        };
        bot.features.stock.pantry.courses(time, kit, shown)
    }

    /// A trusted world's word on what one place's kits hold of drugs
    /// ([`stock::readings`], from `players::Supplies`): the bot's own count
    /// follows it.
    pub(crate) fn stock(&mut self, place: Place, time: u32, readings: &stock::Readings) {
        if let Some(Some(bot)) = self.bots.get_mut(place) {
            bot.features.stock.pantry.read(time, readings);
        }
    }
}
