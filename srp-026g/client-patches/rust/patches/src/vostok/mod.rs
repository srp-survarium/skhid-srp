//! Vostok, the game's engine, as a safe typed API over `raw`, plus the hook
//! system and the runtime. The only `unsafe` of the patches lives here, each
//! block saying why it holds; a patch module uses `vostok` alone.
//!
//! - a handle ([`InputHandler`]) is a game object a hook was given, built by
//!   a generated shim from a hook's argument ([`Handle`]); it borrows the
//!   hook's [`Thread`], so a patch cannot keep it past the hook nor make one
//!   on another thread, and cannot conjure one (every way is `unsafe`,
//!   which a patch forbids);
//! - the game's values are enums and newtypes ([`Action`], [`ActionState`],
//!   [`ActionMask`]); a value the game gives that fits none is a typed
//!   refusal, never a panic;
//! - the hook system: a `call`/`splice` handler gets a generated `Original`
//!   to call the game's own function; a `lohook` handler gets a [`Context`]
//!   and returns a [`Flow`]; state shared between hooks is a [`GameCell`].
//!
//! - state shared between hooks on several of the game's threads (the
//!   draws, the bullets) is a [`Lock`], a value only its own thread may
//!   touch a [`ThreadBound`] in it; the ragdoll's world ([`world`]), the
//!   draw's sites ([`draw`]), the camera's ([`camera`]), a bullet's ray
//!   ([`bullet`]), the machine's clock ([`clock`]) and the opt-in
//!   diagnostics ([`trace`]) are patch 76's.
//!
//! It grows with what the patches need, and no further.

pub mod attachments;
mod metro_ammo;
pub mod mechanism;
pub mod flamethrower;
pub mod projectiles;
pub mod loop_audio;
pub mod reticle;
pub mod reload;
pub mod weapon_view;
pub mod weapon_animations;
pub mod back_buffer;
pub mod hdr;
pub(crate) mod glass_layer;
pub mod baker;
pub mod aim;
pub mod breadcrumbs;
pub mod bullet;
pub mod explosion;
pub mod files;
pub mod footstep;
pub mod sensors;
pub mod zones;
pub mod anomalies;
pub mod usables;
pub mod ammo_crate;
pub mod material;
pub mod freeze;
pub mod desync;
pub mod camera;
pub mod carry_runtime;
pub mod weapon_hide;
pub mod match_objects;
pub mod observer_turn;
pub mod carry_ground;
pub mod carry_flower;
mod cell;
pub mod clipboard;
pub mod clock;
pub mod command_line;
pub mod logic_pace;
pub mod console;
pub mod text_edit;
pub mod debug_lines;
pub mod shape;
pub mod contact;
pub mod console_view;
pub mod controller;
pub mod cpu;
pub mod crc32;
mod context;
pub mod draw;
pub mod headwear;
pub mod grenade_icons;
pub mod hit_marker;
pub mod world_event;
mod hook;
mod hud_input;
mod input;
pub mod inventory;
pub mod quick_keys;
mod keyboard;
pub mod keyboard_layout;
pub mod key_text;
pub mod language;
pub mod lobby;
pub mod lobby_camera;
pub mod desk_menu;
pub mod lobby_menu;
mod lobby_call;
pub use lobby_call::{LobbyCall, LobbyInventory, LobbyItem, Loadout, NotGiven, NotSent, WireName};
pub mod login;
pub mod scope_reticle;
pub mod openssl;
pub mod mouse;
pub mod mouse_device;
pub mod raw_mouse;
pub mod match_input;
pub mod game_log;
pub mod item_cook;
pub mod stale_sound;
pub mod log;
pub mod run_log;
pub mod melee;
pub mod battery;
pub mod battery_container;
pub mod battery_hit;
pub mod item;
pub mod supplies;
pub mod artefact_hunt;
pub mod arms_race;
pub mod catch_battery;
pub mod round_countdown;
pub mod memory;
pub mod cook_room;
pub mod file_tables;
pub mod memory_profile;
pub mod models_tree;
pub mod model_sort;
pub mod closest_points;
pub mod convex_cast;
pub mod ray_cast;
pub mod bodies;
pub mod contents;
pub mod making;
pub mod walker;
pub mod modifiers;
pub mod stamina;
pub mod saving;
pub mod spread;
pub mod body;
pub mod bullet_flight;
pub mod bullet_manager;
mod match_host;
mod match_setup;
pub mod medkit;
pub mod grenades;
pub mod loose;
pub mod oxygen_tank;
pub mod artefact_base;
pub mod artefact_container;
pub mod lifebone;
pub mod onyx;
pub mod spring;
mod protectors;
mod ticks;
pub mod physics_world;
pub mod questions;
pub mod shapes;
pub mod grass_tree;
pub mod particle;
pub(crate) mod particle_draw;
pub(crate) mod smoke_card;
mod options;
pub mod parse;
pub mod resources;
pub mod skin_cook;
pub mod renderer;
pub mod user_folder;
pub mod display;
pub mod render_stage;
pub mod gloss;
pub mod probe_tiers;
pub mod perf;
pub mod ssao;
pub mod effect_compile;
pub mod scaleform_staging;
pub mod scaleform_image;
pub mod material_effects;
pub mod names;
pub mod gun_cook;
pub mod pickup;
pub mod player_kit;
pub mod profile_kit;
pub mod use_prompt;
pub mod use_scan;
pub mod streaming;
pub mod tasks;
pub mod texture_pool;
pub mod occlusion;
pub mod motion_vectors;
pub mod frame_resolve;
pub mod emission;
pub mod sun_cascades;
pub mod shaders;
pub mod shadow_cache;
pub mod shadow_casters;
pub mod sun_shadow_mask;
pub mod light_products;
pub mod baked_ao;
pub mod baked_surface;
pub mod unpacking;
pub mod shadow_steps;
pub mod movers;
pub mod srp_modifiers;
pub mod sponge;
pub mod coil;
pub mod ray_test;
mod rt;
pub mod sound;
pub mod room_sound;
pub mod step;
pub mod system;
pub mod modules;
pub mod executable;
pub mod file_check;
pub mod module_watch;
pub(crate) mod input_report;
pub(crate) mod system_report;
pub mod voices;
pub mod voice;
pub mod settings;
mod sync;
pub mod trace;
pub mod trap;
pub use engine_math::trig;
pub mod types;
mod upgrades;
pub mod world;
mod roster;
mod world_load;
mod ui;
pub mod match_rules;
pub mod batteries;
pub mod deliveries;

/// The generated hook glue (link_026g.py from the patches' TOML): each
/// hook's `extern "C"` shim and its `Original`. Inside `vostok` so it reaches
/// the typed primitives the handles and `Original`s are built from.
mod generated {
    // which of these each hook uses depends on its kind; the shipped set is
    // one `call`, so some are unused until another kind ships.
    #[allow(unused_imports)]
    use super::context::{Context, Flow, Frame};
    #[allow(unused_imports)]
    use super::hook::{Handle, Only, Out, Thread};
    #[allow(unused_imports)]
    use super::input::{Action, InputHandler};
    #[allow(unused_imports)]
    use crate::raw;
    #[allow(unused_imports)]
    use super::{RenderVisual, ObjectLight, ObjectAmbientLight, ObjectParticleVisual, ObjectEnvironmentProbe, GameScene};
    #[allow(unused_imports)]
    use super::resources::{QueryResults, QueryTag};
    #[allow(unused_imports)]
    use super::console::{ConsoleArguments, ConsoleCommand};
    #[allow(unused_imports)]
    use super::desk_menu::DeskHandler;
    #[allow(unused_imports)]
    use super::battery::HearingBattery;
    #[allow(unused_imports)]
    use super::artefact_hunt::{HudState, HuntCook, HuntRule, RuleCore, RuleEvent, RuleQuery, RuleReader, RuleWriter, TickRule};
    #[allow(unused_imports)]
    use super::catch_battery::{CtbCook, CtbRule, CtbTickRule};
    #[allow(unused_imports)]
    use super::models_tree::{OctTree, TreeCallback, TreeCuboid, TreeObject, TreeResults, TreeTransform};
    #[allow(unused_imports)]
    use super::model_sort::ModelList;
    #[allow(unused_imports)]
    use super::lexemes::channels::ListenedPlayer;
    #[allow(unused_imports)]
    use super::closest_points::{DetectorInput, DetectorResult, PairDetector};
    #[allow(unused_imports)]
    use super::convex_cast::SweepHits;
    #[allow(unused_imports)]
    use super::ray_cast::RayHits;
    #[allow(unused_imports)]
    use super::controller::SteppedController;
    #[allow(unused_imports)]
    use super::physics_world::TickedWorld;
    #[allow(unused_imports)]
    use super::questions::{
        Answered, AskedWorld, FoundList, GamePlace, GamePoint, HeldShape, HitList, PlaceAnswer, RayAnswer, Requester,
    };
    #[allow(unused_imports)]
    use super::shapes::{Place, QueriedObject, QueriedPoint, QueriedShape, QueriedWorld};
    #[allow(unused_imports)]
    use super::gun_states::HearingState;
    #[allow(unused_imports)]
    use super::posture::{HearingMoves, HearingPart, HearingPosture};
    #[allow(unused_imports)]
    use super::reload::AnimationEvent;
    #[allow(unused_imports)]
    use super::footstep::MovementEffect;
    #[allow(unused_imports)]
    use super::particle::{EmitterInstance, Particle, Turbulence};
    #[allow(unused_imports)]
    use core::ffi::c_void;
    include!("../../../../hooks_026g.rs");
}

pub use cell::GameCell;
pub use sync::{Lock, ThreadBound, ThreadId, YieldingLock};
pub use context::{Context, Exit, Flag, Flow, NoExit, Reg, Ret};
pub use generated::*;
pub(crate) use hook::GateState;
pub use hook::{CallbackEntry, Handle, InstallRefused, OnDemand, Out, Regs, Thread};
pub use input::{Action, ActionMask, ActionState, InputChange, InputHandler, KeyAction, KeyboardAction, Rotation, UnknownActionState};
pub use keyboard::{Dik, GameWorldButton, GameWorldKey, GameWorldKeys, KeyEvents, KeyKind, KeyMoves, KeyName, TabTest};
pub use hud_input::{CursorMovie, Hud, HudCall, HudView, MenuChange, MenuClose};
pub use lobby::{Lobby, MuteChoice, Muted, NotConnected};
pub use options::{MapId, OptionsRead, PLACES, Places};
pub use world_load::{KeyFrame, SetTime, WorldLoad};
pub use upgrades::{AttachedPairs, CookQuery, FlashUpgrade, PreviewApply, PreviewChange, Records};
pub use rt::c_u32;
pub use ui::{DetachedTextInput, DisplayObject, Element, GameWorldUi, GfxArray, IconChanges, IconRow, IconRowState, Movie, NameVisibility};
pub use match_rules::MatchClock;

pub mod consumable;
pub mod drawable_image;
pub mod scaleform_filter;
pub use consumable::QuickSlotActivity;

pub mod config;
pub mod collection;

pub mod geometry;
pub mod presentation;

pub mod project;
pub use project::{RenderVisual, ObjectLight, ObjectAmbientLight, ObjectParticleVisual, ObjectEnvironmentProbe, GameScene};

pub mod history;
pub mod drug;
pub mod breath;
pub mod pose;
pub mod ik;
pub mod lexemes;
pub mod animation_resources;
pub mod animation_scene;
pub mod tracks;
pub mod lexeme_world;
pub mod lexeme_build;
pub mod clip_intervals;
pub mod gun;
pub mod gun_life;
pub mod gun_states;
mod hearing;
pub mod pace;
pub mod posture;
pub mod landing;
pub mod player_input;
pub mod player_tick;
pub mod player_events;
mod player_kept;
pub mod player_rows;
pub mod player_life;
pub mod player_state;
mod presence;
pub mod world_state;
pub mod world_step;
pub mod protection;
pub mod duplet;
mod artefact;
pub use artefact::{ArtefactPickup, Slots};
pub mod statistics;
pub mod match_statistics;
pub mod weapon_stats;
pub mod departed;
pub mod second_sight;
pub mod recoil;
pub mod wall_pierce;
pub mod rounds;
pub mod sight_view;
pub mod part_sets;
pub mod range_bench;
pub use game_core::statistics::{Cell, Event as ScoreEvent};
pub use statistics::{Band, Batteries, Battery, BatteryCarry, Delivery, Held, Life, Progress, Team, BATTERIES};

pub mod medical;
pub mod artefact_skills;
pub mod artefact_sense;
pub mod technical;
pub mod technical_sharp_ears;
pub mod weapon_death;
pub mod shot_sound;
pub mod technical_return_to_sender;
pub mod technical_dead_man;
pub mod offscreen_sounds;
pub mod technical_smoke;
pub mod keeper;
pub mod courier;
pub mod kit_preview;
pub mod effect;
pub mod animation_id;
pub mod bake_gpu;
pub mod bake_hold;
pub mod dispatch;
pub mod deserialize;
pub mod effect_presenter;
pub mod input_lists;
pub mod own_input;
// An input at change_input's test of its age, against the states a world keeps (patch 354).
pub mod input_age;

pub mod match_message;
pub mod packet_recovery;
pub mod exact_world;
pub mod match_close;
pub mod match_start;
pub mod seeding;

mod world_context;

pub mod replay_file;
pub mod replay_read;
pub mod side;
pub mod respawn;
pub use respawn::{Due, Point, PointIndex, RespawnSelect, Side, TwoTeams};
pub(crate) mod startup_arenas;
pub mod item_roll;
pub mod lobby_inventory;
pub mod kit_ammo;
pub mod lobby_dress;
pub mod decal_edit;
pub mod lobby_idle;

pub mod render_size;
pub mod surface_detail;
