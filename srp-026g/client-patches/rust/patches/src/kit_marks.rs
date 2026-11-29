//! Player modifier 37 (`use_artefact`, additive in table 0x927E08; no 0.26g code reads it, no stock
//! config sets it) carries two of srp's marks in one kit sum: its whole units the Artifact-master
//! booster's (built-in 1350, 1 while it is in a pocket; one booster a type), its fraction the
//! trousers' crouch-walk speed (1380-1384, +0.04..+0.12; one pair of trousers). Both readers take
//! the sum through [`UseArtefact::parse`].
#![forbid(unsafe_code)]

pub const USE_ARTEFACT: u32 = 37;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UseArtefact {
    pub artefact_master: bool,
    /// The crouch states' speeds take 1 + it (patch 228).
    pub crouch_speed: f32,
}

impl UseArtefact {
    pub fn parse(sum: f32) -> Self {
        let sum = sum.max(0.0);
        let whole = sum as u32;
        Self { artefact_master: whole >= 1, crouch_speed: sum - whole as f32 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_booster_and_the_trousers_share_the_sum() {
        let both = UseArtefact::parse(1.0 + 0.12);
        assert!(both.artefact_master && (both.crouch_speed - 0.12).abs() < 1e-6);
        assert_eq!(UseArtefact::parse(1.0), UseArtefact { artefact_master: true, crouch_speed: 0.0 });
        let trousers = UseArtefact::parse(0.12);
        assert!(!trousers.artefact_master && (trousers.crouch_speed - 0.12).abs() < 1e-6);
        assert_eq!(UseArtefact::parse(0.0), UseArtefact { artefact_master: false, crouch_speed: 0.0 });
    }
}
