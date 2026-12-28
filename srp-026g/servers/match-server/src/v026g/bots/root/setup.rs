//! What the match tells its bots before it begins and when a body changes what it carries: the places, the tiers, the gear by
//! place (speeds, pockets, weapons, armour), and the map's layers given before the map itself.

#[cfg(test)]
use std::sync::Arc;
use std::time::Duration;

use mapdata::Vec3;
use mission_rule::MotionRow;

use survarium::v026g::arms_race::Ladder;
use survarium::v026g::loadouts::BotTier;
use survarium::v026g::maps::{MapMode, SpawnProtection};
use survarium::v026g::match_msgs::static_info::MatchProfile;
use survarium::v026g::twist::Armed;

use crate::v026g::registry::BotIdentity;

use super::super::alert::{Ease, Kind, Numbers, Posing};
use super::super::rng::Rng;
use super::super::bot_state::NextKit;
use super::super::counters::MatchCounts;
use super::super::features::MatchFeatures;
use super::super::guns::ArmError;
use super::super::know::Source;
use super::super::layers::MapLayers;
#[cfg(test)]
use super::super::objective::Mode;
use super::super::objective::ModeRules;
use super::super::plays::Running;
use super::super::plays::duty::Duty;
use super::super::search::SearchMemory;
use super::super::side::{BadSide, Part, Relations, Scope, Side, Treated};
use super::super::side_states::SideStates;
use super::super::think::alert::Watch;
use super::super::tuning::LevelTimes;
use super::super::trace::Trace;
#[cfg(test)]
use super::super::tuning::Tuning;
use super::super::view::Place;
use super::super::view::{SparedThing, ThingStrike, Tracker};
use super::super::{Bot, Bots, Seated, accuracy, hit_share, kin, leaves, live_grenades, recoil, reflex, routes, stock, tuning, view, zone_cost};
#[cfg(feature = "client-test")]
use super::super::client_tests;
#[cfg(feature = "jump-test")]
use super::super::jump_test;
#[cfg(test)]
use super::super::tests;

/// The tier a match's bots start from: the highest among them (the lobby gives a match's bots one); the lowest without a bot
/// that has one.
fn tier_of(identities: &[Option<BotIdentity>]) -> BotTier {
    identities.iter().flatten().map(|bot| bot.equipment.tier).max().unwrap_or_default()
}

impl Bots {
    /// `scopes[place]`, `driven[place]` (a bot's place), `roles[place]` (a
    /// bot's role by its name, in the lowest tier's gear); `mode` and `level` the map's. For tests that name the mode by its id.
    #[cfg(test)]
    #[allow(clippy::too_many_arguments, reason = "a match's setup, named at each test's start")]
    pub(crate) fn new(
        match_id: u32,
        mode: survarium::v026g::maps::RuleMode,
        level: u8,
        scopes: &[impl Into<Scope> + Copy],
        driven: &[bool],
        roles: &[Option<&str>],
        tuning: Arc<Tuning>,
        trace: Trace,
    ) -> Self {
        use survarium::v026g::loadouts::{BotEquipment, BotRole, RusherKits};
        let mode = Mode::of_rules(mode).expect("a test names a mode the bots play");
        let equipment = BotEquipment::of(BotTier::Low, RusherKits::default());
        let role = |name| BotRole::ALL.into_iter().find(|role| role.name() == name).expect("a test names a role");
        let identities: Vec<_> = roles.iter().map(|name| name.map(|name| BotIdentity { equipment, role: role(name) })).collect();
        Self::new_with(match_id, mode, level, scopes, driven, &identities, tuning::CrewTunings::new(tuning), trace)
    }

    /// The bots of a match: `scopes[place]` (a side is one whole scope), `driven[place]` (a bot's place), `identities[place]` (who the bot
    /// there is); `rules` and `level` the map's (a test may give a mode alone); `tunings` what each crew plays by (the bench's one-sided runs give
    /// team 1 another).
    #[allow(clippy::too_many_arguments, reason = "a match's setup, named once by the server")]
    pub(crate) fn new_with(
        match_id: u32,
        rules: impl Into<ModeRules>,
        level: u8,
        scopes: &[impl Into<Scope> + Copy],
        driven: &[bool],
        identities: &[Option<BotIdentity>],
        tunings: tuning::CrewTunings,
        trace: Trace,
    ) -> Self {
        let rules = rules.into();
        let scopes: Vec<Scope> = scopes.iter().map(|&scope| scope.into()).collect();
        let places: Vec<(Scope, bool)> = scopes.iter().copied().zip(driven.iter().copied()).collect();
        let mut states = SideStates::new(&places, tunings);
        states.set_dials(BotTier::default(), rules.mode().objective().dial_reads());
        let bots = scopes
            .iter()
            .zip(driven)
            .enumerate()
            .map(|(place, (&scope, &driven))| {
                let role = identities.get(place).copied().flatten().map(|bot| bot.role);
                driven.then(|| Bot::new(match_id, place, scope, role, states.tuning_of(scope)))
            })
            .collect();
        Self {
            level,
            rules,
            container_teams: None,
            research_units: None,
            artefact: None,
            static_seed: crate::v026g::registry::static_id(match_id),
            tracker: Tracker::new(rules, &scopes, driven, Vec::new())
                .with_use_ray_m(states.match_wide().sense.use_ray_m),
            #[cfg(feature = "jump-test")]
            jump_test: jump_test::JumpTest::from_env(match_id),
            #[cfg(feature = "client-test")]
            client_tests: {
                let sides: Vec<Side> = scopes.iter().map(|scope| scope.side()).collect();
                client_tests::for_match(match_id, client_tests::group_of(level, rules.mode().id(), &sides))
            },
            #[cfg(all(test, not(feature = "client-test")))]
            client_tests: None,
            polls: Default::default(),
            tactics: None,
            loading: None,
            players_eyes: Default::default(),
            rescues: Default::default(),
            heard_shouts: Vec::new(),
            orders_back_given: Vec::new(),
            load_stepped: false,
            held_by_the_story: false,
            carrier_ahead: None,
            bases: Vec::new(),
            base_counts: (0, 0),
            shot_ends: 0,
            memo: Default::default(),
            kit_armours: Vec::new(),
            sides: states,
            bots,
            trace,
            #[cfg(test)]
            bench_human: None,
            #[cfg(test)]
            bench_human_takes: crate::v026g::bots::PlayKind::Raid,
            #[cfg(test)]
            bench_human_dial: false,
            #[cfg(test)]
            bench_enemy_lanes: tests::EnemyLanes::Off,
            opening_pass: false,
            #[cfg(test)]
            bench_camper: None,
            #[cfg(test)]
            bench_route_hash: [0; 2],
            layers: MapLayers::default(),
            features: MatchFeatures::default(),
            seen_hits: Vec::new(),
            kill_kinds: Vec::new(),
            life_hits: Vec::new(),
            hit_counts: Vec::new(),
            hit_marked: Vec::new(),
            hit_share: hit_share::HitShare::default(),
            accuracy: accuracy::Accuracy::default(),
            received: None,
            counts: MatchCounts::new(),
            _search_memory: SearchMemory::hold(),
        }
    }

    /// The map's battery containers' teams by container id, as the
    /// server's game data has them (`MapMode::container_teams`): they win
    /// over the built map's, which may be of other data.
    pub(crate) fn with_container_teams(mut self, teams: Option<[u8; 2]>) -> Self {
        self.container_teams = teams;
        self
    }

    /// [A241] Whether the clients sway the bots' aimed automatic shots ([`recoil::ClientSway`]): the live server's do; without
    /// it none, and the bots' counter holds.
    pub(crate) fn with_client_sway(mut self, sway: recoil::ClientSway) -> Self {
        for bot in self.bots.iter_mut().flatten() {
            bot.gear.client_sway = sway;
        }
        self
    }

    /// The bots' tier (the equipment band of the kits the lobby gave
    /// them): each crew's skill starts at the tier's and keeps above its
    /// floor ([`tuning::SkillTuning::of_tier`]). Without it, the 4-5 tier.
    fn with_tier(mut self, tier: BotTier) -> Self {
        self.sides.set_dials(tier, self.rules.mode().objective().dial_reads());
        for bot in self.bots.iter_mut().flatten() {
            bot.take_skill(self.sides.crew_of(self.sides.slot_of(bot.scope())).life_skill());
        }
        self
    }

    /// The bots armed by the kits the match issued them (`profiles[place]`, the ones the games were given): 1 to 3 kits, whatever they
    /// hold. The skill starts at the tier of who they are (`identities[place]`, [`Bots::with_tier`]). With Arms Race's `ladder`, the one
    /// the profiles were armed with, they have each gun of it they can come to hold too ([`Bots::hold_rung`]). Before play. An error is
    /// the first place that cannot be armed and why.
    pub(crate) fn with_issued_kits(
        mut self,
        identities: &[Option<BotIdentity>],
        profiles: &[MatchProfile],
        ladder: Option<&Ladder>,
    ) -> Result<Self, (Place, ArmError)> {
        for bot in self.bots.iter_mut().flatten() {
            let armed = profiles.get(bot.place).ok_or(ArmError::NoProfile).and_then(|profile| bot.arm_issued(profile, ladder));
            armed.map_err(|why| (bot.place, why))?;
        }
        Ok(self.with_tier(tier_of(identities)))
    }

    /// This man of a mission has the body at `place` from now on: a bot of its own, calm, of whom nothing is left that another man of the
    /// place was or knew. This is the one place where the bots learn who a man is. Or why he cannot be armed.
    pub(crate) fn seat(&mut self, place: Place, him: Seated) -> Result<(), ArmError> {
        let Seated { scope, kind, treated, hides_gun, profile, identity, kit, seed } = him;
        let slot = self.sides.slot_of(scope);
        let mut bot = Bot::new(seed, place, scope, identity.map(|bot| bot.role), self.sides.tuning(slot));
        bot.arm_issued(profile, None)?;
        bot.keeps_to(kit);
        bot.gear.client_sway = recoil::ClientSway::Live;
        bot.features.stock.pantry = stock::Pantry::of_profile(profile);
        self.tracker.belongs_to(place, scope);
        if hides_gun {
            bot.features.alert.sees_gun(false);
        }
        self.bots[place] = Some(bot);
        self.joins_his_group(place);
        self.set_kind(place, kind);
        self.treat(place, treated);
        Ok(())
    }

    /// The man at `place` is of the group of `scope` from now on: what he has seen and where he stands stay his, and he
    /// goes by that group's alarm, calls and plan.
    pub(crate) fn moves_to_group(&mut self, place: Place, scope: Scope) {
        let Some(bot) = &mut self.bots[place] else {
            return;
        };
        let left = self.sides.slot_of(bot.scope());
        (bot.side, bot.part) = (scope.side(), scope.part());
        bot.features.alert.leaves_his_group();
        if let Some(watch) = self.sides.state_mut(left).features.alert.as_mut() {
            watch.lets_go(place);
        }
        self.tracker.belongs_to(place, scope);
        self.joins_his_group(place);
    }

    /// The bot at `place`, a man of a mission's group, goes by the alarm of his group, or by the players' fight if his group has none. One
    /// without a gun takes no part in his group's alarm, and his mates do not count on him.
    pub(super) fn joins_his_group(&mut self, place: Place) {
        let Some(bot) = &mut self.bots[place] else {
            return;
        };
        let slot = self.sides.slot_of(bot.scope());
        // How long a friend of the players stays wary after a fight of theirs, his own draw.
        let tuning = &self.sides.tuning(slot).alert;
        let (soonest, latest) = (tuning.calm_again_soonest_s.get(), tuning.calm_again_latest_s.get());
        let rest = Rng::for_bot(self.static_seed, place).fork().range(soonest, latest);
        match self.sides.state_mut(slot).features.alert.as_mut() {
            Some(_) if bot.features.alert.is_unarmed() => bot.features.alert.stands_aside(),
            Some(watch) => {
                bot.features.alert.stands_guard();
                watch.is_joined_by(place);
            }
            None => bot.features.alert.goes_with_the_players(Ease::resting(Duration::from_secs_f32(rest))),
        }
    }

    /// The man at `place` comes in now. A man who is posted on guard has his whole group on guard from then on.
    pub(crate) fn enters(&mut self, place: Place) {
        let Some(bot) = self.bots[place].as_ref().filter(|bot| bot.features.alert.kind().starts_wary) else {
            return;
        };
        let slot = self.sides.slot_of(bot.scope());
        if let Some(watch) = self.sides.state_mut(slot).features.alert.as_mut() {
            watch.stands_guard();
        }
    }

    /// The body of the dead man at `place` goes: whoever has not found him yet never will, and the next man of the place is another one to
    /// everybody.
    pub(crate) fn takes_away(&mut self, place: Place) {
        for slot in self.sides.slots() {
            if let Some(watch) = self.sides.state_mut(slot).features.alert.as_mut() {
                watch.has_no_more(place);
            }
        }
        for bot in self.bots.iter_mut().flatten() {
            bot.features.alert.knows_no_more_of(place);
        }
    }

    /// The match has bots of these scopes too, though none of them is there as it begins.
    pub(crate) fn with_scopes(mut self, scopes: impl IntoIterator<Item = Scope>) -> Self {
        for scope in scopes {
            self.sides.have(scope);
        }
        self
    }

    /// How the bots change kits in a match of `twist` (`None`: of no twist). One that deals everyone the same kits has a bot draw
    /// one of them for every life, as the players there do; a bot that kept the first until it was spent would hold one gun from
    /// the match's start to its end, and so would every other.
    pub(crate) fn with_twist(mut self, twist: Option<Armed>) -> Self {
        for bot in self.bots.iter_mut().flatten() {
            let kit = &self.sides.tuning_of(bot.scope()).kit;
            bot.gear.next_kit = match twist {
                Some(Armed::Roulette(_)) => NextKit::Drawn { shares: kit.roulette_shares, drawn: false },
                Some(Armed::Pistols(_)) => NextKit::Drawn { shares: kit.pistols_shares, drawn: false },
                Some(Armed::Racket(_) | Armed::Cowboy(_)) | None => NextKit::WhenSpent,
            };
        }
        self
    }

    /// Whether the bot at `place` draws a kit for every life ([`Self::with_twist`]).
    #[cfg(test)]
    pub(crate) fn draws_its_kits(&self, place: Place) -> bool {
        let bot = self.bots[place].as_ref().expect("a bot's place");
        matches!(bot.gear.next_kit, NextKit::Drawn { .. })
    }

    /// The speed level each place's profile gives, by place
    /// (`survarium::v026g::bot_skills::profile_movement_level`): the bodies
    /// move at it until a world shows a life's own.
    pub(crate) fn set_speed_levels(&mut self, levels: &[Option<f32>]) {
        self.tracker.set_prior_levels(levels);
    }

    /// [A331] `place`'s kit in use's computed speed factors, for each weapon it could have in hands, the primary's first
    /// (`survarium::v026g::bot_skills::profile_movement_candidates`; `BodyTrack::set_speed_candidates`).
    pub(crate) fn set_speed_candidates(&mut self, place: Place, candidates: Vec<f32>) {
        self.tracker.set_speed_candidates(place, candidates);
    }

    /// `place`'s active kit empty-hands speed factor (`KitSpeeds::none`; [`BodyTrack::set_none_speed_level`]).
    pub(crate) fn set_none_speed_level(&mut self, place: Place, level: Option<f32>) {
        self.tracker.set_none_speed_level(place, level);
    }

    /// Per-place rev 76-78 movement bonuses (`aim_sum`, `crouch_speed`, `backpedal_speed`) of `place`'s active kit.
    pub(crate) fn set_speed_bonuses(&mut self, place: Place, bonuses: kin::SpeedBonuses) {
        self.tracker.set_speed_bonuses(place, bonuses);
    }

    /// Active kit's `srp_quiet_steps_modifier` (`#2937`), clamped `0.0..=0.5`.
    pub(crate) fn set_quiet_steps(&mut self, place: Place, quiet_steps: f32) {
        self.tracker.set_quiet_steps(place, quiet_steps);
    }

    /// What every place's throw keys throw, for the live list
    /// ([`live_grenades`]).
    pub(crate) fn set_throws(&mut self, throws: Vec<live_grenades::Throws>) {
        self.tracker.set_throws(throws);
    }

    /// Every bot's drugs as its own profile has them ([`stock::Pantry::of_profile`]): the store the profile was built
    /// with is the prior of the count, until a world says.
    pub(crate) fn set_pantries(&mut self, pantries: Vec<stock::Pantry>) {
        for (place, pantry) in pantries.into_iter().enumerate() {
            if let Some(Some(bot)) = self.bots.get_mut(place) {
                bot.features.stock.pantry = pantry;
            }
        }
    }

    /// Every place's weapon 1's shot reach (H1c, [`shot_reach`]), where
    /// known: the sense hears a shot that far when `SenseTuning::shots` says.
    pub(crate) fn set_shot_reach(&mut self, reach: Vec<Option<f32>>) {
        self.tracker.set_shot_reach(reach);
    }

    /// What a bot wears against a zone's hits (F2, `zone_cost.rs`), from its kit; it is read when
    /// `HazardTuning::zone_pools` says.
    pub(crate) fn set_zone_armour(&mut self, place: Place, armour: zone_cost::ZoneArmour) {
        if let Some(Some(bot)) = self.bots.get_mut(place) {
            bot.features.crossing.armour = std::sync::Arc::new(armour);
        }
    }

    /// Every place's weapon 1 kind (the matchup, play 11), to the others as [`Self::set_weapon`] has it.
    pub(crate) fn set_weapons(&mut self, weapons: Vec<Option<reflex::WeaponKind>>) {
        self.features.weapons = weapons.into_iter().map(|weapon| self.to_the_others(weapon)).collect();
    }

    /// `weapon` as the others read it: by its class alone in a match of two teams, else by its sights, as a bot there reads its own
    /// ([`Bot::weapon`]).
    fn to_the_others(&self, weapon: Option<reflex::WeaponKind>) -> Option<reflex::WeaponKind> {
        weapon.map(|kind| kind.read(self.sides.shape().by_newer_rules()))
    }

    /// [Gap 6] The kind of the weapon a world shows in one place's hands, to the others.
    pub(crate) fn set_weapon(&mut self, place: Place, weapon: Option<reflex::WeaponKind>) {
        if self.features.weapons.len() <= place {
            self.features.weapons.resize(place + 1, None);
        }
        self.features.weapons[place] = self.to_the_others(weapon);
    }

    /// Research's units of the match's map (`MapMode::research`): the map's load makes their stands and watch spots
    /// (`unit_spots.rs`). Before the map is ready.
    pub(crate) fn set_research_units(&mut self, units: Option<&research_rule::Params>) {
        self.research_units = units.copied();
    }

    /// What the match's `map` says of the mode's artefact: the rule that takes it, by which the map's load makes the stands at its places and
    /// at the teams' bases (`plays/press.rs`), and Artifact Hunt's numbers. Before the map is ready.
    pub(crate) fn set_artefact_of(&mut self, map: &MapMode) {
        self.artefact = view::TakeRule::of_map(map);
        if let Some(hunt) = view::HuntMap::of_map(map) {
            self.tracker.set_hunt(hunt);
        }
    }

    /// The sides stand to each other so from now on. Where two are foes no longer, the men of each forget those of the other,
    /// as a player who has left the match is forgotten: nobody is to be hunted where he stood.
    pub(crate) fn set_relations(&mut self, relations: Relations) {
        let before = self.tracker.set_relations(relations);
        let places: Vec<(Place, Side)> = self.tracker.sides_of_places().collect();
        let relations = self.tracker.relations();
        let made_peace = |mine: Side, his: Side| before.foes(mine, his) && !relations.foes(mine, his);
        for bot in self.bots.iter_mut().flatten() {
            for &(place, _) in places.iter().filter(|&&(_, side)| made_peace(bot.side, side)) {
                bot.memory.forget(place);
            }
        }
        for state in self.sides.iter_mut() {
            let mine = state.side();
            for &(place, _) in places.iter().filter(|&&(_, side)| made_peace(mine, side)) {
                state.knowledge.forget(place);
            }
        }
    }

    /// Nobody fights anybody from now on ([`Relations::end_the_fight`]).
    pub(crate) fn end_the_fight(&mut self) {
        self.tracker.end_the_fight();
    }

    /// [Gap 13] The mode's plain respawn delay, ms (no radio): an enemy's return as a player can know it.
    pub(crate) fn set_plain_respawn_ms(&mut self, ms: u32) {
        self.tracker.set_plain_respawn_ms(ms);
    }

    /// [Gap 6] How far a shot of the weapon a world shows in one place's hands is heard.
    pub(crate) fn set_shot_reach_of(&mut self, place: Place, reach: Option<f32>) {
        self.tracker.set_shot_reach_of(place, reach);
    }

    /// Stores the active kit's weapon 1 (slot 7) and weapon 2 (slot 10) shot reaches for immediate swap updates.
    pub(crate) fn set_slot_shot_reach_of(&mut self, place: Place, primary: Option<f32>, secondary: Option<f32>) {
        self.tracker.set_slot_shot_reach_of(place, primary, secondary);
    }

    /// [FT1] Every place's weapon 1 and its ammunition (`reflex::EnemyShot`), by place.
    pub(crate) fn set_enemy_shots(&mut self, shots: Vec<Option<reflex::EnemyShot>>) {
        self.features.shots = shots;
    }

    /// [FT1] The weapon a world shows in one place's hands and its ammunition.
    pub(crate) fn set_enemy_shot_of(&mut self, place: Place, shot: Option<reflex::EnemyShot>) {
        if self.features.shots.len() <= place {
            self.features.shots.resize(place + 1, None);
        }
        self.features.shots[place] = shot;
    }

    /// [crossing prewarm] Every armour a place's kits wear against zones (the profile's kits, in order): a bot changes kit only
    /// among these (`Bot::pick_kit`), so its crossings are asked with one of them or its present armour.
    pub(crate) fn set_kit_armours(&mut self, place: Place, armours: Vec<zone_cost::ZoneArmour>) {
        if self.kit_armours.len() <= place {
            self.kit_armours.resize(place + 1, Vec::new());
        }
        self.kit_armours[place] = armours.into_iter().map(std::sync::Arc::new).collect();
    }

    /// The human routes of the match's map and mode (play 17), from
    /// `SRP_BOT_ROUTES`; before [`Self::map_ready`].
    pub(crate) fn set_routes(&mut self, table: &routes::RouteTable) {
        self.layers.routes = table.for_map(self.level, self.rules.mode().routes_of());
        self.layers.perches = table.perches_for(self.level);
        self.layers.perch_share = self.rules.mode().objective().score().and_then(|score| table.perch_share(self.level, score));
    }

    /// What hides a man on the map (`bot-leaves.bin`, `bot-grass.json`); before [`Self::map_ready`].
    pub(crate) fn set_leaves(&mut self, leaves: leaves::Leaves) {
        self.layers.leaves = leaves;
    }

    /// The men of every group go by an alarm from now on (`alert.rs`), each calm at first, by these times of the mission's level; those of
    /// the players' side go by the players' fight. Or why no man can go by them.
    pub(crate) fn keep_watch(&mut self, level: &LevelTimes) -> Result<(), String> {
        let players: Vec<Side> = self.tracker.scopes().filter(|scope| scope.part() == Part::Whole).map(|scope| scope.side()).collect();
        for (number, slot) in self.sides.slots().enumerate() {
            let scope = self.sides.state(slot).scope;
            if scope.part() == Part::Whole || players.contains(&scope.side()) {
                continue;
            }
            let numbers = Numbers::of(&self.sides.tuning(slot).alert, level)?;
            // A stream of the match's own for each group, begun by its first man; of one who has nobody yet, by a number that is no place.
            let first = self.bots.iter().flatten().find(|bot| bot.scope() == scope).map(|bot| bot.place);
            let draws = Rng::for_bot(self.static_seed, first.unwrap_or(self.bots.len() + number)).fork();
            self.sides.state_mut(slot).features.alert = Some(Watch::new([], numbers, draws));
        }
        for place in 0..self.bots.len() {
            if self.bots[place].as_ref().is_some_and(|bot| bot.scope().part() != Part::Whole) {
                self.joins_his_group(place);
            }
        }
        Ok(())
    }

    /// The kind of man that the bot at `place` is, as his mission's author has him.
    pub(in super::super) fn set_kind(&mut self, place: Place, kind: Kind) {
        if let Some(bot) = &mut self.bots[place] {
            bot.features.alert.is_of(kind);
            let slot = self.sides.slot_of(bot.scope());
            bot.take_skill(self.sides.crew_of(slot).life_skill_of(kind.skill));
        }
    }

    /// Whether the man at `place` sees in the dark from now on.
    pub(crate) fn sees_in_dark(&mut self, place: Place, sees: bool) {
        if let Some(bot) = &mut self.bots[place] {
            bot.features.alert.sees_in_dark(sees);
        }
    }

    /// How his enemies treat the man at `place` from now on.
    pub(crate) fn treat(&mut self, place: Place, treated: Treated) {
        self.tracker.treat(place, treated);
    }

    #[cfg(test)]
    pub(crate) fn is_chosen_last(&self, place: Place) -> bool {
        self.tracker.is_chosen_last(place)
    }

    /// The things that stand now and that the bots of their own sides spare ([`SparedThing`]).
    pub(crate) fn spare_things(&mut self, things: Vec<SparedThing>) {
        self.tracker.spare_things(things);
    }

    /// Fire has reached these things of the mission: the bots by them can hear it ([`ThingStrike`]).
    pub(crate) fn things_struck(&mut self, strikes: impl IntoIterator<Item = ThingStrike>) {
        self.tracker.things_struck(strikes);
    }

    /// The duty that the bot at `place` has from now on; none takes it from him.
    pub(crate) fn give_duty(&mut self, place: Place, duty: Option<Duty>) {
        if let Some(bot) = &mut self.bots[place] {
            // what he did about the pose of the post that he had says nothing of another one
            if bot.playing.duty != duty {
                bot.features.alert.posing = Posing::No;
            }
            bot.features.alert.takes_up(duty.as_ref());
            bot.playing.duty = duty;
        }
    }

    /// Where the bot at `place` last had `man` by what it sensed or was told, and when, match ms. None: it knows nothing of him.
    pub(crate) fn last_knows(&self, place: Place, man: Place) -> Option<(Vec3, u32)> {
        let bot = self.bots.get(place)?.as_ref()?;
        let track = bot.memory.tracks().iter().find(|track| track.who == man && !matches!(track.source, Source::Cheat(_)))?;
        Some((track.at, track.time))
    }

    /// Who has the mission's thing in both hands from now on. A bot that has it neither fires nor runs, as with a battery.
    pub(crate) fn thing_is_in_hands(&mut self, place: Option<Place>) {
        self.tracker.thing_is_in_hands(place);
    }

    /// Whether the bot at `place` has been at the thing where its duty has it for as long as that takes, at `now` of the match's
    /// clock.
    pub(crate) fn has_done_with_the_thing(&self, place: Place, now: u32) -> bool {
        let Some(bot) = self.bots.get(place).and_then(Option::as_ref).filter(|_| self.tracker.is_alive(place)) else {
            return false;
        };
        match (&bot.playing.running, &bot.playing.duty) {
            (Some(Running::Carry(state)), Some(Duty::Carry(carry))) => state.has_done_it(carry, now),
            _ => false,
        }
    }

    /// The row of the motion that the hands of the bot at `place` are in at `now`, as it takes the thing or puts it down.
    pub(crate) fn hands_move(&self, place: Place, now: u32) -> Option<MotionRow> {
        let bot = self.bots.get(place).and_then(Option::as_ref).filter(|_| self.tracker.is_alive(place))?;
        match &bot.playing.running {
            Some(Running::Carry(state)) => state.moves_at(now),
            _ => None,
        }
    }

    /// Whether the bot at `place` has found that it cannot walk a piece of the player's way that its duty has it go to the
    /// thing by.
    pub(crate) fn has_lost_his_way(&self, place: Place) -> bool {
        let Some(bot) = self.bots.get(place).and_then(Option::as_ref).filter(|_| self.tracker.is_alive(place)) else {
            return false;
        };
        match (&bot.playing.running, &bot.playing.duty) {
            (Some(Running::Carry(state)), Some(Duty::Carry(carry))) => state.has_lost_his_way(carry),
            _ => false,
        }
    }

    /// The bot at `place` takes part in a change of guard from this time of the match's clock on; None: in none.
    pub(crate) fn expect_relief(&mut self, place: Place, from: Option<u32>) {
        if let Some(bot) = &mut self.bots[place] {
            bot.playing.relieved_from = from;
        }
    }

    /// Whether a change of guard takes the bot at `place` from what its duty says, within so long after `now` of the
    /// match's clock: what it does then cannot be told ahead.
    pub(crate) fn is_relieved_soon(&self, place: Place, within_ms: u32, now: u32) -> bool {
        let from = self.bots.get(place).and_then(Option::as_ref).and_then(|bot| bot.playing.relieved_from);
        from.is_some_and(|from| now.saturating_add(within_ms) >= from)
    }

    /// The mates that the bot at `place` walks or sits with on its duty from now on: it misses one who is silent.
    pub(crate) fn put_beside(&mut self, place: Place, mates: Vec<Place>) {
        if let Some(bot) = &mut self.bots[place] {
            bot.playing.beside = mates;
        }
    }

    /// A place added to the match, whose roster has the team byte `team` (a late joiner: never a bot).
    pub(crate) fn push_place(&mut self, team: u8) -> Result<(), BadSide> {
        let side = Side::of(self.sides.shape(), self.bots.len(), team)?;
        self.bots.push(None);
        self.tracker.push_place(side);
        Ok(())
    }

    /// [`Tracker::protect_players`].
    pub(crate) fn protect_players(&mut self, players: &[usize], ms: u32) {
        self.tracker.protect_players(players, ms);
    }

    /// [Gap 8] The map's spawn protection (its respawn points' time).
    pub(crate) fn set_spawn_protection(&mut self, protection: SpawnProtection) {
        self.tracker.set_spawn_protection(protection);
    }

    /// Timed batteries: the stations in play, as the minimap shows them from the match's start (the game's own draw from
    /// the match id: `mapdata::stations::draw`).
    pub(crate) fn set_stations_in_play(&mut self, in_play: view::StationsInPlay) {
        self.tracker.set_stations_in_play(in_play);
    }
}
