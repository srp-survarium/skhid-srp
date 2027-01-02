//! The effects section of a world: the game effect player's clock and the effects it plays
//! that every game must play alike (`srp_validate::world::Effects`).
//!
//! | kind | most | rows | read by |
//! |---|---|---|---|
//! | the section's head | 1 | `head` 16 | the effect player's step (its clock) |
//! | effect | 1 | `playing` 28, `made` 32 | the effect player's step reads `playing` of each; `made` when one starts or ends |
//!
//! One effect is the format's bound, not a guess: its reader takes a section of no effect or
//! of one (`Effects::read`; the most any recorded world has) and the check refuses any other.
//! A second effect is a change of the format first, then of [`MAX_EFFECTS`].
//!
//! A player's own effects (its state's `serializable_effects_count` and its hit presenter's)
//! have no column: the check holds every state to none of either
//! (`srp_validate::world::PlayerState`'s walk with the kits, 269,438 recorded states), and
//! their writer writes both counts as 0. When they are played in Rust, a player's effect is
//! this module's [`Playing`] and [`Made`].

use engine_math::GameTime;
use srp_validate::world as wire;
use srp_validate::world::{Context, Frame};
use srp_validate::writer::Writer;

use crate::column::Cell;
use crate::error::{DecodeFault, EncodeFault};
use crate::{group, index, row, state_row, table};

/// The effects a world's section holds at most (the module's doc).
pub const MAX_EFFECTS: usize = 1;

index! {
    /// An effect of the world: its rank in the section.
    pub struct EffectIx(u8) < MAX_EFFECTS;
}

/// `node->activation_status`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Activation {
    /// Made, not activated yet.
    Created,
    Active,
    Stopped,
}

/// `node->playback_type`: what becomes of an effect at its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Playback {
    RemoveAtEnd,
    ManualRemove,
}

/// `node->serialization_mode`: whose writer saves the effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum SavedBy {
    /// The world's: every game plays it.
    World,
    /// The client's own.
    Client,
}

state_row! {
    Activation[size 1, align 1] = Activation::Created;
    Playback[size 1, align 1] = Playback::RemoveAtEnd;
    SavedBy[size 1, align 1] = SavedBy::World;
}

row! {
    /// Where an effect is in its playing (`node->state`, `node->previous_time`).
    pub struct Playing[size 28, align 4] {
        /// `state.start_time_in_ms`.
        pub started: GameTime = GameTime(0),
        /// An index into the root's intervals.
        pub interval: u32 = 0,
        pub interval_time: f32 = 0.0,
        pub time: f32 = 0.0,
        pub previous_interval: u32 = 0,
        pub previous_interval_time: f32 = 0.0,
        pub activation: Activation = Activation::Created,
        /// `previous_time.effect_ended`.
        pub ended: bool = false,
        pub spare: [u8; 2] = [0; 2],
    }

    /// What an effect was made as: set when it is made, read when it starts and ends.
    pub struct Made[size 32, align 4] {
        /// `effect->length()`.
        pub length: f32 = 0.0,
        pub creation_seed: u32 = 0,
        /// What the root writes of itself: the section's opening id in every recorded world.
        pub root_id: u32 = 0,
        /// The root's one child: its creation seed, start time and length, and the root's
        /// `m_seeds[0]` for it.
        pub child_creation_seed: u32 = 0,
        pub child_start_time: f32 = 0.0,
        pub child_length: f32 = 0.0,
        pub child_seed: u32 = 0,
        pub playback: Playback = Playback::RemoveAtEnd,
        pub saved_by: SavedBy = SavedBy::World,
        pub spare: [u8; 2] = [0; 2],
    }

    /// The effect player's own state.
    pub struct Head[size 16, align 4] {
        /// The id the section opens with (`[core+0x19030]`'s four bytes).
        pub opening: u32 = 0,
        /// `game_effect_player::m_current_time_in_ms`.
        pub time: GameTime = GameTime(0),
        /// The section's closing part (`[[core+0x19034]+4]`'s eight bytes): an f32 1.0 and a
        /// u32 0 in every world. What they are is not traced, so they are held as they come.
        pub closing: [u8; 8] = [0; 8],
    }
}

table! {
    /// The effects every game plays alike.
    pub struct Effects[EffectIx; MAX_EFFECTS] of Effect {
        hot playing: Playing,
        cold made: Made,
    }
}

group! {
    /// The effects section of a world.
    pub struct State {
        pub head: Cell<Head> = Cell::EMPTY,
        pub effects: Effects = Effects::EMPTY,
    }
}

/// The rows of an effect a world says.
fn effect_of(effect: &wire::Effect) -> Effect {
    Effect {
        playing: Playing {
            started: GameTime(effect.start_time_ms()),
            interval: effect.current_interval_id(),
            interval_time: effect.current_interval_time().get(),
            time: effect.current_time().get(),
            previous_interval: effect.previous_interval_id(),
            previous_interval_time: effect.previous_interval_time().get(),
            activation: match effect.activation_status() {
                wire::ActivationStatus::Created => Activation::Created,
                wire::ActivationStatus::Active => Activation::Active,
                wire::ActivationStatus::Stopped => Activation::Stopped,
            },
            ended: effect.effect_ended(),
            spare: [0; 2],
        },
        made: Made {
            length: effect.length().get(),
            creation_seed: effect.creation_seed(),
            root_id: effect.root_id(),
            child_creation_seed: effect.child_creation_seed(),
            child_start_time: effect.child_start_time().get(),
            child_length: effect.child_length().get(),
            child_seed: effect.child_seed(),
            playback: match effect.playback_type() {
                wire::PlaybackType::RemoveAtEnd => Playback::RemoveAtEnd,
                wire::PlaybackType::ManualRemove => Playback::ManualRemove,
            },
            saved_by: match effect.serialization_mode() {
                wire::SerializationMode::World => SavedBy::World,
                wire::SerializationMode::Client => SavedBy::Client,
            },
            spare: [0; 2],
        },
    }
}

/// What the format's writer takes of an effect's rows.
fn effect_fields(Effect { playing, made }: &Effect) -> wire::EffectFields {
    wire::EffectFields {
        activation_status: match playing.activation {
            Activation::Created => wire::ActivationStatus::Created,
            Activation::Active => wire::ActivationStatus::Active,
            Activation::Stopped => wire::ActivationStatus::Stopped,
        },
        start_time_ms: playing.started.0,
        playback_type: match made.playback {
            Playback::RemoveAtEnd => wire::PlaybackType::RemoveAtEnd,
            Playback::ManualRemove => wire::PlaybackType::ManualRemove,
        },
        serialization_mode: match made.saved_by {
            SavedBy::World => wire::SerializationMode::World,
            SavedBy::Client => wire::SerializationMode::Client,
        },
        length: made.length,
        creation_seed: made.creation_seed,
        current_interval_id: playing.interval,
        current_interval_time: playing.interval_time,
        current_time: playing.time,
        previous_interval_id: playing.previous_interval,
        previous_interval_time: playing.previous_interval_time,
        effect_ended: playing.ended,
        root_id: made.root_id,
        child_creation_seed: made.child_creation_seed,
        child_start_time: made.child_start_time,
        child_length: made.child_length,
        child_seed: made.child_seed,
    }
}

pub(crate) fn decode(frame: &Frame<'_>, _: &Context<'_>, into: &mut State) -> Result<(), DecodeFault> {
    let read = wire::Effects::read(&frame.effects()).map_err(|_| DecodeFault::Unchecked)?;
    into.head.set(Head { opening: read.opening(), time: GameTime(read.time()), closing: read.closing() });
    into.effects.clear();
    if let Some(effect) = read.effect() {
        into.effects.push(effect_of(&effect))?;
    }
    Ok(())
}

pub(crate) fn encode(from: &State, out: &mut Writer<'_>) -> Result<(), EncodeFault> {
    let head = from.head.get();
    wire::Effects::write_head(out, head.opening, head.time.0, from.effects.len() as u32)?;
    for id in from.effects.ids() {
        effect_fields(&from.effects.row(id)).write(out)?;
    }
    wire::Effects::write_closing(out, head.closing)?;
    Ok(())
}

// What each of these says of a world, for its number (`crate::told`).

crate::told::a_set!(Activation, Playback, SavedBy);
