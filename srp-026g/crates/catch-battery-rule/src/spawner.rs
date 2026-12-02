//! Where a map's batteries appear when its battery search mode has
//! spawners (the owner, 2026-12-02: "if the map has spawns for batteries from
//! battery search mode, those spawns should be used instead"): the config's
//! `mode.catch_battery.spawners[] {position, rotation}`, each a Protective
//! device spawner's `spawned_item`, parsed once. A map without them plays
//! Free for all's points ([`crate::Point`]).

use core::f32::consts::TAU;

use crate::place::Point;

/// The most spawners a config lists (the stock maps have 22 to 51).
pub const MAX_SPAWNERS: usize = 64;

/// How near a living player or another lying battery keeps a spawner from
/// being drawn, m: Free for all's points' enemy radius on every map.
pub const SPAWNER_CLEAR_M: f32 = 20.0;

/// The farthest coordinate of a map's point, m (Artifact Hunt's bound).
const FAR: f32 = 100_000.0;

/// A spawner as the config has it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RawSpawner {
    pub position: [f32; 3],
    /// Angles, radians: the engine's `create_rotation` (0x725E0) order.
    pub rotation: [f32; 3],
}

/// A spawner the rule puts a battery at: as the native spawner does, its
/// rotation then its position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spawner {
    position: [f32; 3],
    rotation: [f32; 3],
}

impl Spawner {
    pub fn position(&self) -> [f32; 3] {
        self.position
    }

    pub fn rotation(&self) -> [f32; 3] {
        self.rotation
    }

    /// The point it is drawn as ([`crate::choose`]).
    pub fn point(&self) -> Point {
        Point { position: self.position, radius: SPAWNER_CLEAR_M }
    }
}

/// Why a config's spawners are none the rule takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpawnerError {
    /// None, or more than [`MAX_SPAWNERS`].
    Count,
    /// A coordinate not a number or past [`FAR`].
    Position,
    /// An angle not a number or past a whole turn.
    Rotation,
}

/// A map's spawners: 1 to [`MAX_SPAWNERS`], in the config's order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spawners {
    count: u8,
    list: [Spawner; MAX_SPAWNERS],
}

impl Spawners {
    pub fn parse(raw: &[RawSpawner]) -> Result<Spawners, SpawnerError> {
        if raw.is_empty() || raw.len() > MAX_SPAWNERS {
            return Err(SpawnerError::Count);
        }
        let mut list = [Spawner { position: [0.0; 3], rotation: [0.0; 3] }; MAX_SPAWNERS];
        for (out, spawner) in list.iter_mut().zip(raw) {
            // A not-a-number fails the comparisons too.
            if !spawner.position.iter().all(|value| (-FAR..=FAR).contains(value)) {
                return Err(SpawnerError::Position);
            }
            if !spawner.rotation.iter().all(|value| (-TAU..=TAU).contains(value)) {
                return Err(SpawnerError::Rotation);
            }
            *out = Spawner { position: spawner.position, rotation: spawner.rotation };
        }
        Ok(Spawners { count: raw.len() as u8, list })
    }

    pub fn as_slice(&self) -> &[Spawner] {
        &self.list[..usize::from(self.count)]
    }
}
