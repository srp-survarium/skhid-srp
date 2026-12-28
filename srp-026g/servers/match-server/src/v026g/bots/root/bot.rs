//! One bot's own state: made ([`Bot::new`]), given its kits, armed and worn, its ammunition and the next kit, its play's end,
//! the arming of an unstick replay, and what a new life starts from.

use crate::v026g::drive::key;
use mapdata::Vec3;
use survarium::v026g::arms_race::{Gun as RungGun, Ladder};
use survarium::v026g::loadouts::BotEquipment;
use survarium::v026g::loadouts::BotRole;
use survarium::v026g::loadouts::BotTier;
use survarium::v026g::loadouts::RusherKits;
use survarium::v026g::match_msgs::static_info::{MAX_KITS, MatchProfile};
use survarium::v026g::skills::{MODIFIERS, modifier_index};

use super::super::alert::Gun;
use super::super::bot_state::{KitArms, LadderArms, NextKit};
use super::super::control::Driver;
use super::super::encode::Encoder;
use super::super::features::BotFeatures;
use super::super::features::Life;
use super::super::know::{Memory, Track};
use super::super::motor::Motor;
#[cfg(test)]
use super::super::plays::Go;
use super::super::plays::Intent;
use super::super::plays::PlayKind;
use super::super::reflex::Reflex;
use super::super::rng::Rng;
use super::super::route_end::RouteEnd;
use super::super::side::{Part, Scope};
use super::super::side_states::scope_bots;
use super::super::signals::LifeSkill;
use super::super::stuck::Stuck;
use super::super::tactics::Tactics;
use super::super::tuning::Tuning;
use super::super::view::{Place, PlayNow};
use super::super::{Bot, Bots, Note, Unstick, UnstickKind, UnstickPress, bot_state, guns, reflex, stamina, stuck, traps, tuning};
#[cfg(test)]
use super::super::{bench_probe, hold_trace, tests};

/// What a kit's `modifiers` make of a fall's damage.
fn fall_scale(modifiers: &[f32; MODIFIERS]) -> f32 {
    (1.0 + modifiers[modifier_index("fall_damage").expect("a modifier of the 68")]).max(0.0)
}

impl Bots {
    /// `scope`'s bots, in place order.
    pub(in super::super) fn bots_of(&self, scope: Scope) -> impl Iterator<Item = &Bot> {
        scope_bots(&self.bots, scope)
    }

    /// The kit bot `index` picks for its next life, if it picks one now ([`Bot::pick_kit`]): noted, and kept for the games
    /// ([`Bots::take_kit_choices`]). A step of every poll. While play is off none: before the go the games would respawn the bot in
    /// it at once, where it stands (their patch 31), not at its next life.
    pub(in super::super) fn next_kit(&mut self, index: usize, play: PlayNow, now: u32, notes: &mut Vec<Note>) {
        let Some(bot) = self.bots[index].as_mut().filter(|bot| bot.may_act(play) && bot.life.entered.is_some()) else { return };
        let Some((kit, left, other)) = bot.pick_kit() else { return };
        let (worn, picked) = (bot.gear.kit + 1, kit + 1);
        let text = format!("picks kit {picked} for its next life: kit {worn} has {left} rounds left, kit {picked} {other}");
        bot.note(notes, now, text);
        self.features.kit_choices.push((bot.place, kit as u8));
    }
}

impl Bot {
    /// Whom it shares what it knows with.
    pub(in super::super) fn scope(&self) -> Scope {
        Scope::of(self.side, self.part)
    }

    /// The enemies it knows of, as its mates know of them too. A man of a mission's group keeps them to himself until he has told.
    pub(in super::super) fn told(&self) -> &[Track] {
        if self.features.alert.has_told() { self.memory.tracks() } else { &[] }
    }

    /// What it does with its gun now. The word that a man goes calmly no more takes its ticks to the games: until then nobody there sees his
    /// gun up.
    pub(in super::super) fn gun_now(&self) -> Gun {
        let is_shown_calm = self.reckoning.reckoned.is_some_and(|(body, _)| body.is_calm());
        match self.features.alert.gun() {
            Gun::Free if is_shown_calm => Gun::ComesUp,
            gun => gun,
        }
    }

    /// Whether it may think, drive and choose a kit now. The one place for what stops one bot alone; what stops them all is in
    /// [`PlayNow`].
    pub(in super::super) fn may_act(&self, play: PlayNow) -> bool {
        play == PlayNow::On
    }

    pub(crate) fn new(match_id: u32, place: Place, scope: impl Into<Scope>, role: Option<BotRole>, tuning: &Tuning) -> Self {
        let scope = scope.into();
        let mut rng = Rng::for_bot(match_id, place);
        let motor = Motor::new(tuning.feel.clone(), &mut rng);
        // The personality of its role (play 14: the lobby gave it that
        // role's gear, `survarium::v026g::loadouts::BotRole`), else one
        // drawn by the shares.
        let mut pick = rng.unit();
        let personality = role
            .and_then(|role| tuning.personalities.iter().position(|p| p.name == role.name()))
            .unwrap_or_else(|| {
                tuning
                    .personalities
                    .iter()
                    .position(|p| {
                        pick -= p.share;
                        pick < 0.0
                    })
                    .unwrap_or(0)
            });
        // What it carries: its role's gear (the lowest tier's until
        // the match arms it, `Self::arm_issued`), else its personality's name as
        // a role (the tests' bots), else the fallback.
        let kits = Self::kits_of(role, BotEquipment::of(BotTier::Low, RusherKits::default()));
        let arms = role.map(BotRole::name).and_then(guns::Arms::of_role).or_else(|| {
            tuning
                .personalities
                .get(personality)
                .and_then(|p| guns::Arms::of_role(&p.name))
        });
        let life_carried = kits[0].map(|kit| kit.arms).or(arms).map_or(0, |arms| arms.primary.1);
        let skill = LifeSkill::even(tuning.skill.of_tier(BotTier::default()).start);
        Self {
            place,
            side: scope.side(),
            part: scope.part(),
            rng,
            encoder: Encoder::default(),
            motor,
            reflex: Reflex::armed(arms),
            memory: Memory::default(),
            stuck: Stuck::default(),
            personality,
            skill: skill.aim,
            tactics_skill: skill.tactics,
            map_side: None,
            control: Driver::Own,
            role,
            smokes: bot_state::BotSmokes::new(),
            sensing: bot_state::BotSensing::new(),
            effort: bot_state::BotEffort::new(),
            keying: bot_state::BotKeys::new(),
            lips: bot_state::BotLips::new(),
            walking: bot_state::BotWalking::new(),
            freeing: bot_state::BotFreeing::new(),
            dangers: bot_state::BotDangers::new(),
            life: bot_state::BotLife::new(),
            hits: bot_state::BotHits::new(),
            playing: bot_state::BotPlaying::new(),
            routing: bot_state::BotRouting::new(),
            reckoning: bot_state::BotReckoning::new(),
            jumping: bot_state::BotJumping::new(),
            gear: bot_state::BotGear::new(kits, life_carried),
            measured: bot_state::BotMeasured::new(),
            logs: bot_state::BotLogs::new(),
            clocks: bot_state::BotClocks::new(),
            #[cfg(test)]
            bench: bench_probe::Probe::new(),
            #[cfg(any(test, feature = "client-test"))]
            legs_seen: None,
            features: BotFeatures::default(),
        }
    }

    /// What a bot of `role` holds until a match arms it: its role's kits with `equipment`, each with its whole storage and the light
    /// kit's stamina rates; none for no role. (Every role has the arms of all its kits, so the list's order is their numbers.)
    fn kits_of(role: Option<BotRole>, equipment: BotEquipment) -> [Option<KitArms>; MAX_KITS] {
        let mut kits = [None; MAX_KITS];
        let arms = role.map(|role| guns::Arms::kits_of(equipment, role)).unwrap_or_default();
        for (kit, arms) in kits.iter_mut().zip(arms) {
            *kit = Some(KitArms { arms, left: arms.reserve, stacks: None, rates: stamina::Rates::LIGHT });
        }
        kits
    }

    /// Its kits are those the match issued its place (`registry::Equipment::arm`), by their numbers there, each full; its first
    /// life is in the lowest the match loads, on each rung of Arms Race's `ladder` too, if the match has one. Its role still makes
    /// its personality. For a bot made before its life begins.
    pub(super) fn arm_issued(&mut self, profile: &MatchProfile, ladder: Option<&Ladder>) -> Result<(), guns::ArmError> {
        // The bench's upgrades for one team only (`SRP_BENCH_UPGRADES_ONLY`): the team that has none gets its arms as if they were off.
        #[cfg(test)]
        let _kit = tests::team_kit_scope(self.side);
        let mut kits = [None; MAX_KITS];
        for number in guns::loaded_kits(profile) {
            kits[number] = Some(KitArms::issued(profile, number)?);
        }
        let first = guns::first_kit(profile).ok_or(guns::ArmError::NoKit)?;
        self.gear.ladder = ladder.map(|ladder| LadderArms::issued(profile, first, ladder)).transpose()?;
        let modifiers = &profile.kits[first].modifiers;
        self.gear.technical = technical_skills::Skills::parse(modifiers[technical_skills::MODIFIER]).unwrap_or_default();
        self.hits.fall_scale = Some(fall_scale(modifiers));
        // A man of a mission's group lays none: the mission has traps of its own, and a player is told of those.
        self.features.traps.habit = match self.scope().part() {
            Part::Whole => traps::Habit::issued(profile),
            Part::Group(_) => traps::Habit::default(),
        };
        self.start_in(first, kits);
        Ok(())
    }

    /// `kits` are its own, and its first life is in kit `first` of them.
    fn start_in(&mut self, first: usize, kits: [Option<KitArms>; MAX_KITS]) {
        let Some(KitArms { arms, left, .. }) = kits[first] else { return };
        self.gear.kits = kits;
        self.gear.kit = first;
        self.gear.kit_chosen = first;
        self.gear.life_carried = left.min(arms.primary.1);
        self.features.weapon_mods.0.add(&self.reflex.mod_counts());
        self.measured.new_life(&self.reflex);
        self.reflex = Reflex::armed_carrying(Some(arms), self.gear.life_carried);
    }

    /// [Gap 15] This life is in kit `kit` (the world's kit in use), not the one it counts on: its arms and this life's
    /// ammo become that kit's, as at a spawn in it (0x2FCB70: the slot's rounds, at most what the storage has). The kit it
    /// counted on keeps its storage whole (this life fired none of it). Whether it moved: not for its present kit, nor
    /// for a kit it has no arms of.
    pub(super) fn wear(&mut self, kit: usize) -> bool {
        if kit == self.gear.kit {
            return false;
        }
        let Some(&Some(KitArms { arms, left, .. })) = self.gear.kits.get(kit) else {
            return false;
        };
        self.gear.kit = kit;
        self.features.traps.habit.wear(kit);
        self.gear.life_carried = left.min(arms.primary.1);
        self.reflex.rearm(arms, self.gear.life_carried);
        self.gear.worn_kit_moves += 1;
        true
    }

    /// It has its kit of this number for as long as it is there, and no other to change to.
    pub(super) fn keeps_to(&mut self, kit: usize) {
        self.wear(kit);
        self.gear.kit_chosen = kit;
        for (_, other) in self.gear.kits.iter_mut().enumerate().filter(|&(number, _)| number != kit) {
            *other = None;
        }
    }

    /// [Arms Race] A world shows the gun of rung `gun` of the ladder as its weapon 1: the client put it in its hands with
    /// `carried` rounds in all (`None`: the world does not say, a life's whole count). Its kit is the one with that gun from
    /// here on, the next lives' too. Whether it moved: not for the rung it has, nor in a match with no ladder.
    pub(super) fn hold_rung(&mut self, gun: RungGun, carried: Option<u32>) -> bool {
        let Some(ladder) = self.gear.ladder.as_mut().filter(|ladder| ladder.held() != gun) else {
            return false;
        };
        let kit = ladder.hold(gun);
        self.gear.kits[self.gear.kit] = Some(kit);
        self.gear.life_carried = carried.unwrap_or(kit.arms.primary.1).min(kit.left);
        self.reflex.rearm(kit.arms, self.gear.life_carried);
        true
    }

    /// [A277] [measure] Its reloads at an emptying shot's clip end in the match (`CombatTuning::empty_reload`).
    #[cfg(test)]
    pub(crate) fn empty_reloads(&self) -> reflex::EmptyReloads {
        let mut all = self.measured.empty_reloads;
        all += self.reflex.empty_reloads();
        all
    }

    /// [Gap 15] [measure] Lives it was put in the world's kit in use, not the one it counted on.
    #[cfg(test)]
    pub(crate) fn worn_kit_moves(&self) -> u32 {
        self.gear.worn_kit_moves
    }

    /// [G624] [measure] Its grenade logic's counts in the match, every life's ([`reflex::GrenadeStats`]).
    pub(super) fn grenade_stats(&self) -> reflex::GrenadeStats {
        let mut all = self.measured.grenade_stats;
        all.add(&self.reflex.grenade_stats());
        all
    }

    /// [measure] [range-fire] Its bursts begun in the match: the lives before this one's and this one's.
    pub(super) fn burst_stats(&self) -> reflex::BurstStats {
        let mut all = self.measured.burst_stats;
        all.add(&self.reflex.burst_stats());
        all
    }

    /// [Gap 3] [measure] What the worlds did to its gun ledger in the match (`CombatTuning::gun_from_world`).
    pub(super) fn gun_reads(&self) -> guns::GunReads {
        let mut all = self.measured.gun_reads;
        all += self.reflex.gun_reads();
        all
    }

    /// [faster hands] What its hands take where a play holds them: its kit's weapon 1 put away and its technical skills; the
    /// longest holster of the game data for a bot of no role ([`guns::HandTimes::default`]).
    pub(crate) fn hand_times(&self) -> guns::HandTimes {
        match self.gear.worn() {
            Some(kit) => guns::HandTimes { holster_ms: kit.arms.primary.0.hide_ms, technical: self.gear.technical },
            None => guns::HandTimes::default(),
        }
    }

    /// Whether it has all that it came with: nobody has hurt it, and it has fired, thrown and used nothing. A new life in its
    /// body would be no different.
    pub(super) fn is_as_it_came(&self) -> bool {
        let is_whole = self.features.stock.pools.is_none_or(|pools| pools.is_full()) && self.hits.hurt.last_hit_ms.is_none();
        let has_fired_nothing = self.gear.worn().is_none_or(|kit| self.kit_left(self.gear.kit) >= kit.left);
        let has_used_nothing = self.features.stock.pantry.counts().pressed.iter().all(|&presses| presses == 0);
        is_whole && has_fired_nothing && has_used_nothing && self.reflex.thrown() == 0
    }

    /// Its weapon 1's ammo and what a resupply could bring it to; none for
    /// a bot of no role.
    pub(crate) fn ammo(&self) -> guns::Ammo {
        let Some(&KitArms { arms, .. }) = self.gear.worn() else {
            return guns::Ammo::default();
        };
        let have = self.reflex.left();
        guns::Ammo {
            have,
            whole: arms.primary.1,
            storage: self.kit_left(self.gear.kit).saturating_sub(have),
        }
    }

    /// A resupply zone's top-up came: the rounds go from the kit's storage
    /// to the stack (what the kit has for the match is the same), and how
    /// many.
    pub(crate) fn top_up(&mut self) -> u32 {
        let take = self.ammo().missing();
        if take > 0 {
            self.reflex.top_up(take);
            self.gear.life_carried += take;
        }
        take
    }

    /// The rounds kit `i` has left for the match: the storage of the
    /// present kit, and of one on the same stacks, less what this life
    /// fired.
    pub(crate) fn kit_left(&self, i: usize) -> u32 {
        let Some(Some(kit)) = self.gear.kits.get(i) else {
            return 0;
        };
        if i == self.gear.kit || self.gear.worn().is_some_and(|worn| worn.shares_rounds(kit)) {
            kit.left.saturating_sub(self.gear.life_carried.saturating_sub(self.reflex.left()))
        } else {
            kit.left
        }
    }

    /// The kit for its next life, when it changes ([`NextKit`]). A choice is not made again while it stands. Its index, and the
    /// rounds left in the present kit and in it.
    pub(crate) fn pick_kit(&mut self) -> Option<(usize, u32, u32)> {
        let next = match self.gear.next_kit {
            NextKit::WhenSpent => self.fullest_when_spent(),
            NextKit::Drawn { drawn: true, .. } => None,
            NextKit::Drawn { shares, drawn: false } => {
                self.gear.next_kit = NextKit::Drawn { shares, drawn: true };
                self.draw_kit(shares)
            }
        }
        .filter(|&next| next != self.gear.kit_chosen)?;
        self.gear.kit_chosen = next;
        Some((next, self.kit_left(self.gear.kit), self.kit_left(next)))
    }

    /// A kit by its share of `shares`, of those with a round left; `None` with none.
    fn draw_kit(&mut self, shares: [f32; MAX_KITS]) -> Option<usize> {
        let shares: [f32; MAX_KITS] = std::array::from_fn(|i| if self.kit_left(i) > 0 { shares[i] } else { 0.0 });
        let mut pick = self.rng.unit() * shares.iter().sum::<f32>();
        shares.iter().position(|share| {
            pick -= share;
            pick < 0.0
        })
    }

    /// Another kit, with its own ammo, when the present one is spent (the owner's words, 2026-10-16 and 2026-10-23). Only when
    /// the present kit has less than a magazine left for the match: the kit of the others with the most rounds; when every other
    /// has less than a magazine too, that one only if it has more rounds than the present one; none with no round. Ties go to
    /// the lower index.
    fn fullest_when_spent(&self) -> Option<usize> {
        let low = |bot: &Self, i: usize| bot.gear.kits[i].is_some_and(|kit| bot.kit_left(i) < kit.arms.primary.0.magazine);
        if !low(self, self.gear.kit) {
            return None;
        }
        let present = self.kit_left(self.gear.kit);
        let mut best: Option<usize> = None;
        for i in (0..self.gear.kits.len()).filter(|&i| i != self.gear.kit && self.kit_left(i) > 0) {
            if best.is_none_or(|b| self.kit_left(i) > self.kit_left(b)) {
                best = Some(i);
            }
        }
        let best = best?;
        (!low(self, best) || self.kit_left(best) > present).then_some(best)
    }

    pub(crate) fn note(&self, notes: &mut Vec<Note>, time: u32, text: String) {
        notes.push(Note::decision(self.place, time, text));
    }

    pub(crate) fn personality<'t>(&self, tuning: &'t Tuning) -> &'t tuning::Personality {
        &tuning.personalities[self.personality.min(tuning.personalities.len() - 1)]
    }

    /// The kind of its weapon 1: the one the match gave its place
    /// (`weapons`, the kit it wears: an SMG rusher is an SMG), else its
    /// personality's name as a role (the tests' bots, whose place has none).
    /// With `weapon_class_by_data` on, the kind of the weapon it holds, by
    /// the game data's class (it follows a change of kit), and by its sights
    /// for a bot that plays alone (`combat.band_by_sights` for a team's).
    pub(crate) fn weapon(
        &self,
        weapons: &[Option<reflex::WeaponKind>],
        tuning: &Tuning,
    ) -> Option<reflex::WeaponKind> {
        self.weapon_by(weapons, tuning, true)
    }

    /// [`Self::weapon`] with the choice made: `by_data` or not.
    pub(super) fn weapon_by(
        &self,
        weapons: &[Option<reflex::WeaponKind>],
        tuning: &Tuning,
        by_data: bool,
    ) -> Option<reflex::WeaponKind> {
        let held = if by_data {
            let by_sights = self.side.shape().by_newer_rules() || tuning.aim.combat.band_by_sights;
            self.reflex.arms().map(|_| reflex::WeaponKind::of_gun(self.reflex.held_gun()).read(by_sights))
        } else {
            None
        };
        held.or_else(|| weapons.get(self.place).copied().flatten())
            .or_else(|| reflex::WeaponKind::of_role(&self.personality(tuning).name))
    }

    /// The commander gave it play `next`: the running play stops, and its
    /// cooldown counts from now. A switch to another target of the same
    /// play goes on with it, so the cooldown counts from the play's own end
    /// instead: stamped at the switch, it zeroed the new run's candidate at
    /// the next poll and the run was dropped within the second (Crossfire
    /// to Crossfire 88-93 % of the time in the owner's matches 4-7 of
    /// 2026-10-24, Cut to Cut 70-89 %).
    pub(crate) fn give_way(&mut self, next: PlayKind, now: u32) {
        if let Some(running) = self.playing.running.take()
            && running.kind() != next
        {
            let kind = running.kind();
            self.playing.last_ran.retain(|(k, _)| *k != kind);
            self.playing.last_ran.push((kind, now));
        }
    }

    /// Its play ended: remembered, and the commander asked again.
    pub(crate) fn end_play(&mut self, now: u32, why: &str, notes: &mut Vec<Note>) {
        #[cfg(test)]
        if let Some(a) = self.playing.assignment.as_ref() {
            let dist = match self.playing.intent.go {
                Go::To { at, .. } => Some(hold_trace::feet().distance_xz(at)),
                _ => None,
            };
            hold_trace::ended(a.kind, a.target, now.saturating_sub(a.since), why, dist);
        }
        if let Some(running) = self.playing.running.take() {
            let kind = running.kind();
            self.playing.last_ran.retain(|(k, _)| *k != kind);
            self.playing.last_ran.push((kind, now));
            self.note(notes, now, format!("ends {kind:?}: {why}"));
        }
        self.playing.assignment = None;
        self.playing.held_choke = None;
        // [take.press_on_meet] The play's presses end with it.
        self.playing.use_pressed = None;
        self.end_route(RouteEnd::EndPlay, now);
        self.set_intent(Intent::stay());
    }

    /// Arms an unstick replay. Refuses `keys == 0` or `ticks == 0` so a failed escape lookup
    /// never freezes the bot or suppresses combat via `reflex.skipped_tick`.
    pub(crate) fn arm_unstick(&mut self, keys: u32, ticks: u32, start: Vec3, kind: UnstickKind) -> bool {
        if keys == 0 || ticks == 0 {
            log::debug!(
                "bot {} skipped zero-key unstick arm (keys={:#x}, ticks={ticks}) at ({:.2}, {:.2}, {:.2})",
                self.place,
                keys,
                start.x,
                start.y,
                start.z
            );
            self.freeing.unstick = None;
            return false;
        }
        self.freeing.unstick = Some(Unstick { keys, ticks, start, kind, press: UnstickPress::Now });
        true
    }

    /// [NV1] Arm the ladder's hop along `yaw`: a turn to it within `turn_ticks`, then [`stuck::HOP_KEYS`] and the jump, held
    /// `ticks`.
    pub(crate) fn arm_hop(&mut self, yaw: f32, turn_ticks: u32, ticks: u32, start: Vec3, kind: UnstickKind) {
        self.freeing.unstick = Some(Unstick {
            keys: stuck::HOP_KEYS | key::JUMP,
            ticks,
            start,
            kind,
            press: UnstickPress::Facing { yaw, turn_ticks },
        });
    }

    /// [NV1] Arm the ladder's step: the hop along `hop`'s yaw, with its turn's ticks, where there is one; else the keys.
    pub(crate) fn arm_step(&mut self, keys: u32, hop: Option<(f32, u32)>, ticks: u32, start: Vec3, kind: UnstickKind) {
        match hop {
            Some((yaw, turn_ticks)) => self.arm_hop(yaw, turn_ticks, ticks, start, kind),
            None => {
                self.arm_unstick(keys, ticks, start, kind);
            }
        }
    }

    /// The life from here on is played at `skill`: the one place it is given.
    pub(crate) fn take_skill(&mut self, skill: LifeSkill) {
        (self.skill, self.tactics_skill) = (skill.aim, skill.tactics);
    }

    /// A new life: a fresh start with the team's present skill (it changes
    /// only at a spawn, play 23). The radio needs no key: it shortens the
    /// respawn by being carried (owner's word; being checked in the
    /// client's code).
    pub(crate) fn new_life(&mut self, skill: LifeSkill, tactics: Option<&Tactics>, feet: Vec3) {
        if self.motor.new_life() {
            log::debug!("bot {} new_life cleared active motor stay/walk_off state", self.place);
        }
        self.stuck.reset();
        // What each sub-state has of a life goes, and what it keeps is named there (`bot_state.rs`): none reads another,
        // logs or draws.
        self.smokes.new_life();
        self.sensing.new_life();
        self.effort.new_life();
        self.keying.new_life();
        self.lips.new_life();
        self.walking.new_life();
        self.freeing.new_life();
        self.dangers.new_life();
        self.life.new_life(feet);
        self.hits.new_life();
        self.playing.new_life();
        self.routing.new_life();
        self.reckoning.new_life();
        self.jumping.new_life();
        self.logs.new_life();
        self.clocks.new_life();
        // From here the order counts: the last life's reflex says what that life used, and the next one is made of the kit
        // the life starts in.
        let left = self.kit_left(self.gear.kit);
        self.gear.new_life(left);
        self.features.weapon_mods.0.add(&self.reflex.mod_counts());
        self.measured.new_life(&self.reflex);
        self.reflex = match self.gear.worn() {
            Some(kit) => Reflex::armed_carrying(Some(kit.arms), self.gear.life_carried),
            None => Reflex::armed(self.reflex.arms()),
        };
        self.memory = Memory::default();
        self.take_skill(skill);
        self.features.new_life(&Life { kit: self.gear.kit });
        if let Some(tactics) = tactics {
            self.learn_map_side(tactics, feet);
        }
    }

    /// He has been set down elsewhere with the life he has: where he was going, what he saw there and what he did about it
    /// are gone. His kit, his wounds and his rounds are his still.
    pub(crate) fn set_down(&mut self) {
        self.motor.new_life();
        self.stuck.reset();
        self.sensing.new_life();
        self.walking.new_life();
        self.freeing.new_life();
        self.dangers.new_life();
        self.playing.new_life();
        self.routing.new_life();
        self.reckoning.new_life();
        self.jumping.new_life();
        self.memory = Memory::default();
    }

    /// The map came after its first spawn: its side from where that life began. Whether it was read now.
    pub(super) fn side_from_first_life(&mut self, tactics: &Tactics) -> bool {
        if self.map_side.is_some() {
            return false;
        }
        if let Some(feet) = self.life.first_feet {
            self.learn_map_side(tactics, feet);
        }
        self.map_side.is_some()
    }

    /// The side of the map it plays from, if it has none yet: that of the spawn point nearest `feet`, where a life of it began. A
    /// side without a base has none, whatever team that point is of.
    fn learn_map_side(&mut self, tactics: &Tactics, feet: Vec3) {
        if self.map_side.is_none() && self.side.has_base() {
            self.map_side = tactics.spawns.side_at(feet);
        }
    }

    /// Puts `intent` in place, made for the play it has now.
    pub(crate) fn set_intent(&mut self, intent: Intent) {
        self.playing.set_intent(intent);
    }

    /// Whether its intent was made for the play it has now: not when the commander has given it a play since.
    pub(crate) fn intent_is_current(&self) -> bool {
        self.playing.intent_for == self.playing.plays_given
    }
}
