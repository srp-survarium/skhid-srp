//! A mission's rule: what the world of a mission match holds of it ([`State`]) and how the match
//! server's commands are played ([`State::step`] over the profile-input values it sends, [`Value`]).
//!
//! The server tells the story and commands the games; the rule keeps what a game needs of it to
//! compute the same world as the others: where and as whom each body's next life begins, whose
//! body stays dead, who walks calmly, which of the mission's own traps are laid, which motion a calm man
//! plays, which sounds play, what light its sky has, who speaks which recorded line, how its doors stand, which things of the world are turned from how they began, where the thing is that is carried, how it ended, whether the players are held and what they see then, the
//! command each lane is in the middle of, where the players begin and how often the run has begun anew, and how hurt a man was who left the match and may come back; and, beside what the server commands, which player has fallen
//! and who helps him up, which the games decide among themselves ([`State::step_squad`]). All of it is in
//! the world, so a game that is set right, rolls back or comes back misses nothing.
//!
//! No body comes into the match without a whole life ([`State::entry`]): a value that got lost on the
//! way to one game would else put another body into it than into the rest.
//!
//! Which places are bodies, what a life's two rows mean, where and as whom, and what each trap is,
//! stands in the match's
//! tables ([`Tables`]), which its options carry.
//!
//! Pure Rust, no engine pointers and no allocation: the exe patch, srp-validate, the match server
//! and the stand-in game share it, so a game, the world's check and the server's mirror step alike.

#![cfg_attr(not(any(test, feature = "runs")), no_std)]
#![forbid(unsafe_code)]

mod blasts;
mod blow;
pub mod calm_eyes;
mod command;
mod death_men;
mod directed;
mod doors;
mod ease;
mod film;
mod friendly;
mod health;
mod held;
mod hit_boxes;
mod hits;
mod kept;
mod light;
mod motions;
mod music;
mod names;
mod night;
mod places;
mod restart;
#[cfg(any(test, feature = "runs"))]
pub mod runs;
mod scenery;
mod shots;
mod sides;
mod sounds;
mod squad;
mod state;
mod sum;
mod teleport;
pub mod tables;
mod thing;
mod value;
mod voices;
mod wire;

pub use blow::Blow;
pub use command::{BLASTS, BlastRow, CalmPace, CharacterRow, Comes, Command, DOORS, DoorRow, Life, PointRow, SCENERY, SOUNDS, SceneryRow, SoundRow, TRAPS, TrapRow, Verdict};
pub use death_men::DeathMen;
pub use directed::{ACTORS, Aim, Direction, Gaze};
pub use film::{Breath, Ease, Film, Focus, Lamp, LampAt, Mix, Soft, Tenths};
pub use kept::{Along, STEP_M, Stood};
pub use ease::{EASE_MS, EASE_REACH_M, EASE_TURN_RAD, Eased, Off, Spot, runs_into};
pub use doors::{Door, DoorWord, Leaf, LeafModel, Swing, doors};
pub use friendly::{Friendly, PAIN_UNITS, Pain};
pub use restart::BACK_SAFE_MS;
pub use health::{Health, POOLS};
pub use held::{FADE_MS, Lasts, Men, Showing, View};
pub use hit_boxes::{BulletWay, StandingBox};
pub use hits::{HIT_THINGS, SHOOTERS, Sums};
pub use light::{Around, Black, DAY_LEVEL, Fade, LEAST_PROBES, MOST_SHINE_BY_NIGHT, black_fault, mist_colour, sheet_colour, water_light, DANGER_LEAST, SHEET_LIFT, SheetKind, KNOBS, Knob, LIGHTS, HEARTH_REACH_M, LightIndex, LightRow, LightSource, LightThere, MOONLIT_LEVEL, MapLight, SWITCH_REACH_M, Relight, Sky, sky_level};
pub use motions::{
    CLIPS, ClipSlot, ClipSlots, During, Grip, HAND_EASE_MS, HandThing, HandTimes, InHand, LeftHand, MOTIONS, Motion, MotionRow, Part, Played, Playing, RowGun, TABLE,
};
pub use music::{Cue, Fading, Track};
pub use night::{GOGGLES_GAP_MS, GogglesBook, OnHead};
pub use night_vision::Issue;
pub use names::{NAME_BYTES, NAMES, NameRow, ShownName};
pub use places::Places;
pub use scenery::{HitBox, Scenery, SceneryKind, scenery_rows};
pub use shots::{Beside, Eye, Height, Lens, Look, SHOTS, Shot, ShotRow, Way};
pub use sides::{Side, Sides};
pub use blasts::{Blast, Harm, Splash, blasts};
pub use sounds::{SOUND_FADE_MS, Sound, SoundKind, Stroke, faded, sounds};
pub use squad::{
    Act, Actions, Alive, DOWN_MS, SquadClip, HELP_MS, Help, MEDKITS, Medkit, Member, REACH_M, Stance, in_reach,
    looks_past, Engaged, HelperStep, helper_step, room_probes,
};
pub use state::{Entry, Fault, State, Stepped};
pub use sum::grown;
pub use tables::{RANKED_PLAYERS, TAG, Tables};
pub use teleport::{ASIDES, Aside, BLACKOUT_MS, Landing};
pub use thing::{Moved, ThingTo};
pub use value::{Bits, Code, Value};
pub use voices::{Heard, LATE_MS, LINES, Line, Speaker, TAKES, Take, Utterance, VoiceKind};
pub use wire::Layout;
pub use match_place::{PLACES, Place};
pub mod twins;
mod unarmed;
pub use unarmed::{REST_CLIP, rest_clip};

#[cfg(test)]
mod tests;
