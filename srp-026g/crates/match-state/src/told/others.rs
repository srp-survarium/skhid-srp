//! What the rows that other crates define say of a world.
//!
//! A row kept as its own crate's type (a rule's state, a player's pickup record) says the bytes that crate writes of it
//! into a world, or the fields it walks to write them: that is the crate's one definition of what of the row a world
//! has, and a value it does not write is no part of a world. The closed sets of `game-core` say which member they are.
//! What a match's setup holds of `game-core` says nothing: the setup is no part of a world, and no game asks its number.

use game_core::{anomaly, armour, batteries, body, breath, bullet, curve, grenade, gun, landing, medicine, pace};
use game_core::{posture, respawn, spread, stamina, tickets, time_limit, trap, zone};
use srp_validate::world as wire;
use world_frame::animation;

use super::{Sink, Tells};

macro_rules! its_bytes {
    ($($kind:ty => |$row:ident| $bytes:expr;)+) => {$(
        impl Tells for $kind {
            fn tell<S: Sink>(&self, to: &mut S) {
                let $row = self;
                to.bytes(&$bytes);
            }
        }
    )+};
}

its_bytes! {
    weapon_pickup::Record => |row| row.encode();
    artefact_carry::carry::Carry => |row| row.snapshot();
    second_sight::Record => |row| row.encode();
    range_desk::State => |row| row.encode();
    wire::freeze::FreezeTag => |row| row.bytes();
}

/// A rule that walks its fields in a world's order says each.
macro_rules! its_fields {
    ($($rule:ty: $values:ty { $($number:ident => $feed:ident),+ };)+) => {$(
        impl Tells for $rule {
            fn tell<S: Sink>(&self, to: &mut S) {
                type Value = $values;
                self.fields(&mut |field| match field.value {
                    $(Value::$number(value) => to.$feed(value),)+
                });
            }
        }
    )+};
}

its_fields! {
    artefact_hunt_rule::Rule: artefact_hunt_rule::Value { U8 => byte, U32 => word };
    catch_battery_rule::Rule: catch_battery_rule::Value { U8 => byte, U16 => half, U32 => word };
    srp_validate::arms_race_rule::Rule: srp_validate::arms_race_rule::Value { U8 => byte, U16 => half };
}

impl Tells for wire::LastSpawns {
    fn tell<S: Sink>(&self, to: &mut S) {
        // A point's index is below 255 (`SpawnPoint::new`), so 255 is no point.
        let point = |point: wire::SpawnPoint| point.index() as u8;
        let (latest, before) = match *self {
            wire::LastSpawns::None => (u8::MAX, u8::MAX),
            wire::LastSpawns::One(latest) => (point(latest), u8::MAX),
            wire::LastSpawns::Two(latest, before) => (point(latest), point(before)),
        };
        to.byte(latest);
        to.byte(before);
    }
}

impl Tells for wire::DictId {
    fn tell<S: Sink>(&self, to: &mut S) {
        to.half(self.get());
    }
}

macro_rules! which_member {
    ($($set:ty),+ $(,)?) => {$(
        impl Tells for $set {
            fn tell<S: Sink>(&self, to: &mut S) {
                to.byte(*self as u8);
            }
        }
    )+};
}

which_member!(animation::Fade, animation::Parts);

// `repr(u8)`, each: the number a world has of it.
super::a_set!(tickets::Side, posture::Leap, body::Affect);

impl Tells for animation::Head {
    fn tell<S: Sink>(&self, to: &mut S) {
        to.word(self.clock);
        to.byte(self.lexemes.get() as u8);
        self.second_object.tell(to);
        to.byte(self.fades.iter().fold(0u8, |fades, fade| fades | 1u8 << fade as u8));
    }
}

impl Tells for animation::Operand {
    fn tell<S: Sink>(&self, to: &mut S) {
        match *self {
            animation::Operand::Speed { fade, speed, at, since } => {
                to.byte(0);
                fade.tell(to);
                speed.tell(to);
                at.tell(to);
                to.word(since);
            }
            animation::Operand::Weight { fade, weight } => {
                to.byte(1);
                fade.tell(to);
                weight.tell(to);
            }
            animation::Operand::WeightChange { fade, starts } => {
                to.byte(2);
                fade.tell(to);
                to.word(starts);
            }
            animation::Operand::SpeedChange { fade, starts } => {
                to.byte(3);
                fade.tell(to);
                to.word(starts);
            }
        }
    }
}

macro_rules! of_the_setup {
    ($($kind:ty),+ $(,)?) => {$(
        impl Tells for $kind {
            fn tell<S: Sink>(&self, _: &mut S) {}
        }
    )+};
}

of_the_setup!(
    time_limit::Limits,
    batteries::Pace,
    grenade::Power,
    trap::Lives,
    trap::Needs,
    game_core::hit::HitKind,
    body::Regeneration,
    armour::Strength,
    gun::Make,
    spread::Gun,
    spread::Character,
    spread::Influence,
    breath::Gun,
    breath::Lungs,
    bullet::Barrel,
    bullet::Round,
    medicine::Times,
    stamina::Settings,
    pace::Speeds,
    landing::Falls,
    zone::Hurts,
    curve::Key,
    anomaly::Wants,
    anomaly::Turns,
    anomaly::Growth,
    respawn::Point,
);
