//! What the match tells its bots before it begins and when a body changes what it carries: the places, the tiers, the gear by
//! place (speeds, pockets, weapons, armour), and the map's layers given before the map itself.

#[cfg(test)]
use std::sync::Arc;

use survarium::v026g::arms_race::Ladder;
use survarium::v026g::loadouts::BotTier;
use survarium::v026g::maps::{MapMode, Sides, SpawnProtection};
use survarium::v026g::match_msgs::static_info::MatchProfile;
use survarium::v026g::twist::Armed;

use crate::v026g::registry::BotIdentity;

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
use super::super::trace::Trace;
#[cfg(test)]
use super::super::tuning::Tuning;
use super::super::view::Place;
use super::super::view::Tracker;
use super::maker::BotMaker;
use super::super::{Bots, accuracy, hit_share, kin, leaves, live_grenades, recoil, reflex, routes, tuning, view, zone_cost};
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
        let mut states = SideStates::new(&places, tunings);
        states.set_dials(BotTier::default(), rules.mode().objective().dial_reads());
        let maker = BotMaker::new(match_id);
        let bots = sides
            .iter()
            .zip(driven)
            .enumerate()
            .map(|(place, (&side, &driven))| {
                let role = identities.get(place).copied().flatten().map(|bot| bot.role);
                driven.then(|| maker.make(place, states.slot_of(side), role, &states))
            })
            .collect();
        Self {
            level,
            rules,
            container_teams: None,
            research_units: None,
            artefact: None,
            static_seed: crate::v026g::registry::static_id(match_id),
            tracker: Tracker::new(rules, sides, driven, Vec::new())
                .with_use_ray_m(states.match_wide().sense.use_ray_m),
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
            coming_armours: Vec::new(),
            sides: states,
            maker,
            issued: None,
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
        self.maker.client_sway = sway;
        self.made_again()
    }

    /// The bots armed by the kits the match issued them (`profiles[place]`, the ones the games were given): 1 to 3 kits, whatever they
    /// hold. Each is made anew with them ([`BotMaker::make_armed`]), as is any made later ([`Self::come_back`]). The crews' skill starts at the tier of who they are
    /// (`identities[place]`: the highest among them, as the lobby gives a match's bots one; a match whose bots are told
    /// their tier sets it over this, [`Self::with_tier`]) and keeps above its floor ([`tuning::SkillTuning::of_tier`]);
    /// without this, the 4-5 tier. With Arms Race's `ladder`, the one the profiles were armed with,
    /// they have each gun of it they can come to hold too ([`Bots::hold_rung`]). A step of the building, before play and before the
    /// bots are told anything one by one (`set_*`): a bot made anew keeps none of it. An error is the first place that cannot be
    /// armed and why.
    pub(crate) fn with_issued_kits(
        mut self,
        identities: &[Option<BotIdentity>],
        profiles: &[MatchProfile],
        ladder: Option<&Ladder>,
    ) -> Result<Self, (Place, ArmError)> {
        // Before any bot is made: each takes its crew's skill.
        self.sides.set_dials(tier_of(identities), self.rules.mode().objective().dial_reads());
        self.maker.ladder = ladder.copied();
        self.issued = Some(profiles.to_vec());
        self.make_again()?;
        Ok(self)
    }

    /// The crews' skill starts at `tier`'s ([`tuning::SkillTuning::of_tier`]): the one the match's bots wear, also where none
    /// is in it yet. A step of the building, after [`Self::with_issued_kits`], over the tier of the bots of the start.
    pub(crate) fn with_tier(mut self, tier: BotTier) -> Self {
        self.sides.set_dials(tier, self.rules.mode().objective().dial_reads());
        self.made_again()
    }

    /// Every bot made anew with all the maker knows now, armed by its place's issued kits once the match has given them. A step
    /// of the building: a bot made anew keeps nothing told it one by one.
    fn make_again(&mut self) -> Result<(), (Place, ArmError)> {
        for (place, held) in self.bots.iter_mut().enumerate() {
            let Some(bot) = held else { continue };
            let (slot, role) = (self.sides.slot_of(bot.side), bot.role);
            *bot = match &self.issued {
                Some(profiles) => {
                    let profile = profiles.get(place).ok_or((place, ArmError::NoProfile))?;
                    self.maker.make_armed(place, slot, role, profile, &self.sides).map_err(|why| (place, why))?
                }
                None => self.maker.make(place, slot, role, &self.sides),
            };
        }
        Ok(())
    }

    /// [`Self::make_again`] where only what the maker writes beside the kits changed: a bot armed once is armed again from the
    /// same profile.
    fn made_again(mut self) -> Self {
        self.make_again().expect("every bot was armed by these kits before");
        self
    }

    /// How the bots change kits in a match of `twist` (`None`: of no twist; [`BotMaker::next_kit`]).
    pub(crate) fn with_twist(mut self, twist: Option<Armed>) -> Self {
        self.maker.twist = twist;
        self.made_again()
    }

    /// Whether the bot at `place` draws a kit for every life ([`Self::with_twist`]).
    #[cfg(test)]
    pub(crate) fn draws_its_kits(&self, place: Place) -> bool {
        let bot = self.bots[place].as_ref().expect("a bot's place");
        matches!(bot.gear.next_kit, super::super::bot_state::NextKit::Drawn { .. })
    }

    /// The speed level `place`'s profile gives
    /// (`survarium::v026g::bot_skills::profile_movement_level`): its body
    /// moves at it until a world shows a life's own.
    pub(crate) fn set_speed_level(&mut self, place: Place, level: Option<f32>) {
        self.tracker.set_prior_level(place, level);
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

    /// What `place`'s throw keys throw, for the live list
    /// ([`live_grenades`]).
    pub(crate) fn set_throws(&mut self, place: Place, throws: live_grenades::Throws) {
        self.tracker.set_throws(place, throws);
    }

    /// TEST ONLY: a bot's drugs, for one built by hand. A match's bot takes its profile's as it is armed (`Bot::arm_issued`).
    #[cfg(test)]
    pub(crate) fn set_pantry(&mut self, place: Place, pantry: super::super::stock::Pantry) {
        if let Some(Some(bot)) = self.bots.get_mut(place) {
            bot.features.stock.pantry = pantry;
        }
    }

    /// What a bot wears against a zone's hits (F2, `zone_cost.rs`), from its kit; it is read when
    /// `HazardTuning::zone_pools` says.
    pub(crate) fn set_zone_armour(&mut self, place: Place, armour: zone_cost::ZoneArmour) {
        if let Some(Some(bot)) = self.bots.get_mut(place) {
            bot.features.crossing.armour = std::sync::Arc::new(armour);
        }
    }

    /// `weapon` as the others read it: by its sights where every player is alone, as a bot there reads its own
    /// ([`Bot::weapon`]); by its class alone in a match of two teams.
    fn to_the_others(&self, weapon: Option<reflex::WeaponKind>) -> Option<reflex::WeaponKind> {
        weapon.map(|kind| kind.read(self.sides.shape() == Sides::Own))
    }

    /// The kind of one place's weapon (the matchup, play 11), to the others: its weapon 1's until [Gap 6] a world shows
    /// the hands'.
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

    /// [Gap 13] The mode's plain respawn delay, ms (no radio): an enemy's return as a player can know it.
    pub(crate) fn set_plain_respawn_ms(&mut self, ms: u32) {
        self.tracker.set_plain_respawn_ms(ms);
    }

    /// How far a shot of one place's weapon is heard (H1c, [`shot_reach`]), where known: its weapon 1's until [Gap 6] a
    /// world shows the hands'. The sense hears a shot that far when `SenseTuning::shots` says.
    pub(crate) fn set_shot_reach_of(&mut self, place: Place, reach: Option<f32>) {
        self.tracker.set_shot_reach_of(place, reach);
    }

    /// [FT1] One place's weapon and its ammunition (`reflex::EnemyShot`): its weapon 1 until a world shows the hands'.
    pub(crate) fn set_enemy_shot_of(&mut self, place: Place, shot: Option<reflex::EnemyShot>) {
        if self.features.shots.len() <= place {
            self.features.shots.resize(place + 1, None);
        }
        self.features.shots[place] = shot;
    }

    /// [crossing prewarm] The armours, by side, of the bots a match without one may get.
    pub(crate) fn set_coming_armours(&mut self, armours: Vec<(Side, zone_cost::ZoneArmour)>) {
        self.coming_armours = armours.into_iter().map(|(side, armour)| (side, std::sync::Arc::new(armour))).collect();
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

    /// A place added to the match, `player`'s, its kits `profile`'s: a late joiner's, or a new bot's, whose bot is made once
    /// every game has the place ([`Self::join`]).
    pub(crate) fn push_place(&mut self, side: Side, player: live_grenades::Player, profile: &MatchProfile) {
        self.bots.push(None);
        self.tracker.push_place(side, player);
        if let Some(issued) = &mut self.issued {
            issued.push(profile.clone());
        }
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
