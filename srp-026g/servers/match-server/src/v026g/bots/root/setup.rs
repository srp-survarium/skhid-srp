//! What the match tells its bots before it begins and when a body changes what it carries: the places, the tiers, the gear by
//! place (speeds, pockets, weapons, armour), and the map's layers given before the map itself.

#[cfg(test)]
use std::sync::Arc;

use survarium::v026g::arms_race::Ladder;
use survarium::v026g::loadouts::BotTier;
use survarium::v026g::maps::{Sides, SpawnProtection};
use survarium::v026g::match_msgs::static_info::MatchProfile;
use survarium::v026g::twist::Armed;

use crate::v026g::registry::BotIdentity;

use super::super::bot_state::NextKit;
use super::super::counters::MatchCounts;
use super::super::features::MatchFeatures;
use super::super::guns::ArmError;
use super::super::layers::MapLayers;
#[cfg(test)]
use super::super::objective::Mode;
use super::super::objective::ModeRules;
use super::super::search::SearchMemory;
use super::super::side::Side;
use super::super::side_states::SideStates;
use super::super::signals::Skill;
use super::super::trace::Trace;
#[cfg(test)]
use super::super::tuning::Tuning;
use super::super::view::Place;
use super::super::view::Tracker;
use super::super::{Bot, Bots, accuracy, foliage, grass, hit_share, kin, live_grenades, recoil, reflex, routes, stock, tuning, view, zone_cost};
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
    /// `sides[place]`, `driven[place]` (a bot's place), `roles[place]` (a
    /// bot's role by its name, in the lowest tier's gear); `mode` and `level` the map's. For tests that name the mode by its id.
    #[cfg(test)]
    #[allow(clippy::too_many_arguments, reason = "a match's setup, named at each test's start")]
    pub(crate) fn new(
        match_id: u32,
        mode: survarium::v026g::maps::RuleMode,
        level: u8,
        sides: &[Side],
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
        Self::new_with(match_id, mode, level, sides, driven, &identities, tuning::CrewTunings::new(tuning), trace)
    }

    /// The bots of a match: `sides[place]`, `driven[place]` (a bot's place), `identities[place]` (who the bot there is); `rules`
    /// and `level` the map's (a test may give a mode alone); `tunings` what each crew plays by (the bench's one-sided runs give
    /// team 1 another).
    #[allow(clippy::too_many_arguments, reason = "a match's setup, named once by the server")]
    pub(crate) fn new_with(
        match_id: u32,
        rules: impl Into<ModeRules>,
        level: u8,
        sides: &[Side],
        driven: &[bool],
        identities: &[Option<BotIdentity>],
        tunings: tuning::CrewTunings,
        trace: Trace,
    ) -> Self {
        let rules = rules.into();
        let places: Vec<(Side, bool)> = sides.iter().copied().zip(driven.iter().copied()).collect();
        let states = SideStates::new(&places, tunings);
        let bots = sides
            .iter()
            .zip(driven)
            .enumerate()
            .map(|(place, (&side, &driven))| {
                let role = identities.get(place).copied().flatten().map(|bot| bot.role);
                driven.then(|| Bot::new(match_id, place, side, role, states.tuning_of(side)))
            })
            .collect();
        Self {
            level,
            mode: rules.mode(),
            container_teams: None,
            research_units: None,
            static_seed: crate::v026g::registry::static_id(match_id),
            tracker: Tracker::new(rules, sides, driven, Vec::new())
                .with_use_ray_m(states.match_wide().sense.use_ray_m)
                .with_kill_feed(view::KillFeed::of(states.shape(), states.match_wide().skill.kills_from_table)),
            #[cfg(feature = "jump-test")]
            jump_test: jump_test::JumpTest::from_env(match_id),
            #[cfg(feature = "client-test")]
            client_tests: client_tests::for_match(match_id, client_tests::group_of(level, rules.mode().id(), sides)),
            #[cfg(all(test, not(feature = "client-test")))]
            client_tests: None,
            polls: Default::default(),
            tactics: None,
            loading: None,
            load_stepped: false,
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
        let shape = self.sides.shape();
        for crew in self.sides.crews_mut() {
            crew.dial = Skill::new(&crew.tuning.skill, tier, shape);
        }
        for bot in self.bots.iter_mut().flatten() {
            bot.skill = self.sides.tuning_of(bot.side).skill.of_tier(tier).start;
        }
        self
    }

    /// The bots armed by who they are (`identities[place]`): their kits
    /// are their role's, of the tier and of the kit that tier's rusher wears
    /// (`Bots::new_with` gives the lowest tier's), and the skill starts at the
    /// match's tier ([`Bots::with_tier`]). Before play.
    pub(crate) fn with_tiers(mut self, identities: &[Option<BotIdentity>]) -> Self {
        for (bot, identity) in self.bots.iter_mut().zip(identities) {
            if let (Some(bot), Some(identity)) = (bot.as_mut(), identity) {
                bot.arm(identity.equipment);
            }
        }
        self.with_tier(tier_of(identities))
    }

    /// The bots armed by the kits the match issued them (`profiles[place]`, the ones the games were given), for a match that
    /// replaces the lobby's: 1 to 3 kits, whatever they hold. The skill starts at the tier of who they are
    /// (`identities[place]`), as in [`Self::with_tiers`]. Before play. An error is the first place that cannot be armed and why.
    pub(crate) fn with_issued_kits(
        mut self,
        identities: &[Option<BotIdentity>],
        profiles: &[MatchProfile],
    ) -> Result<Self, (Place, ArmError)> {
        for bot in self.bots.iter_mut().flatten() {
            let armed = profiles.get(bot.place).ok_or(ArmError::NoProfile).and_then(|profile| bot.arm_issued(profile));
            armed.map_err(|why| (bot.place, why))?;
            // Faction Wars as before the switch.
            if self.sides.shape() == Sides::Teams && !self.sides.match_wide().kit.issued {
                bot.gear.technical = technical_skills::Skills::default();
            }
        }
        Ok(self.with_tier(tier_of(identities)))
    }

    /// [Arms Race] The bots with every gun of the match's `ladder` they can come to hold ([`Bots::hold_rung`]), as `profiles`,
    /// armed with that ladder, name them. After [`Self::with_issued_kits`]; an error as there.
    pub(crate) fn with_ladder(mut self, ladder: &Ladder, profiles: &[MatchProfile]) -> Result<Self, (Place, ArmError)> {
        for bot in self.bots.iter_mut().flatten() {
            let armed = profiles.get(bot.place).ok_or(ArmError::NoProfile).and_then(|profile| bot.arm_ladder(profile, ladder));
            armed.map_err(|why| (bot.place, why))?;
        }
        Ok(self)
    }

    /// How the bots change kits in a match of `twist` (`None`: of no twist). One that deals everyone the same kits has a bot draw
    /// one of them for every life, as the players there do; a bot that kept the first until it was spent would hold one gun from
    /// the match's start to its end, and so would every other.
    pub(crate) fn with_twist(mut self, twist: Option<Armed>) -> Self {
        for bot in self.bots.iter_mut().flatten() {
            let kit = &self.sides.tuning_of(bot.side).kit;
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

    /// `weapon` as the others read it: by its sights where every player is alone, as a bot there reads its own
    /// ([`Bot::weapon`]); by its class alone in a match of two teams.
    fn to_the_others(&self, weapon: Option<reflex::WeaponKind>) -> Option<reflex::WeaponKind> {
        weapon.map(|kind| kind.read(self.sides.shape() == Sides::Own))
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

    /// [Gap 13] The mode's plain respawn delay, ms (no radio): an enemy's return as a player can know it.
    pub(crate) fn set_plain_respawn_ms(&mut self, ms: u32) {
        self.tracker.set_plain_respawn_ms(ms);
    }

    /// [Gap 6] How far a shot of the weapon a world shows in one place's hands is heard.
    pub(crate) fn set_shot_reach_of(&mut self, place: Place, reach: Option<f32>) {
        self.tracker.set_shot_reach_of(place, reach);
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
        self.layers.routes = table.for_map(self.level, self.mode.rules());
        self.layers.perches = table.perches_for(self.level);
        self.layers.perch_share = self.mode.objective().score().and_then(|score| table.perch_share(self.level, score));
    }

    /// The map's bushes (`bot-foliage.json`); before [`Self::map_ready`].
    pub(crate) fn set_foliage(&mut self, foliage: foliage::Foliage) {
        self.layers.foliage = foliage;
    }

    /// The map's grass (`bot-grass.json`); before [`Self::map_ready`].
    pub(crate) fn set_grass(&mut self, grass: grass::Grass) {
        self.layers.grass = grass;
    }

    /// A place added to the match (a late joiner: never a bot).
    pub(crate) fn push_place(&mut self, side: Side) {
        self.bots.push(None);
        self.tracker.push_place(side);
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
