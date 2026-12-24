//! What srp serves the 0.26g client (`docs/notes/`).

// The game data (`data.md`, `modes_maps.md`).
pub mod animation_registry;
pub mod armour;
pub mod armour_sets;
pub mod artefacts;
pub mod awards;
pub mod bot_skills;
pub mod arms_race;
pub mod catch_battery;
pub mod clothes;
pub mod damage;
pub mod cowboy;
pub mod dictionary;
pub mod faces;
pub mod faction_wars;
pub mod drops;
pub mod equipment_level;
pub mod game_data;
pub mod item_params;
pub mod keeper;
pub mod loadouts;
pub mod localization;
pub mod maps;
pub mod modifications;
pub mod new_account;
pub mod outfit;
pub mod prices;
pub mod quests;
pub mod pistols;
pub mod racket;
pub mod retired_items;
pub mod retired_rolls;
pub mod reticles;
pub mod roulette;
pub mod rounds;
pub mod scopes;
pub mod shooting_range;
pub mod shop_offers;
pub mod shot_reach;
pub mod set_skill_points;
pub mod skills;
pub mod sounds;
pub mod tables;
pub mod twist;
pub mod ui_properties;
pub mod weapon;
pub mod weapon_kit;
pub mod weapons;
pub mod weapon_modules;

// Wire helpers.
pub mod lzma2;

// The lobby's messages (`lobby.md`, `lobby_requests.md`, `social.md`).
pub mod lobby;

// The match's messages and rules (`match.md`, `static_info.md`).
pub mod match_msgs;
