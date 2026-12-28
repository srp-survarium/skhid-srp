//! A hit damage_model::hit_body_part (0x2E5080) is dealing, at `medical.hit`
//! (0x2E50C7): its damage is the hit's (+34h) times the victim's
//! invulnerability, and goes next to the zone's armour and its pools
//! (body_part_parameters::hit_by_type 0x329FF0). Every game runs it for
//! every hit of every player in its simulation, so what is decided there is
//! decided alike everywhere (patch 108, docs/notes/hand-kill.md). Every field
//! is fields_026g.tsv's.

use super::context::Context;
use super::drug::HitType;
use super::types::Place;
use super::world::read;
use crate::raw;
use crate::srp_modifiers::Struck;

/// The hit at `medical.hit`, before armour.
pub struct DealingHit {
    kind: Option<HitType>,
    victim: raw::Player,
    attacker: Option<Place>,
    frame: raw::MedicalDamageFrame,
    hit: raw::MedicalHit,
}

impl DealingHit {
    pub fn at(ctx: &Context<'_>) -> Option<DealingHit> {
        use raw::site::medical_hit as site;
        // SAFETY: the context is this site's: hit_body_part's damage model
        // (its owner the victim, alive: hit_impl returned at 0x2D9BA3
        // otherwise), its hit_info and the frame holding the damage, on the
        // thread running the hit.
        unsafe {
            let (hit, frame) = (site::hit(ctx)?, site::frame(ctx)?);
            let victim = site::model(ctx)?.owner()?;
            // 0FFh, no attacker, is past the places.
            let own = read(victim.place());
            let attacker = Place::new(u32::from(read(hit.attacker()))).filter(|at| at.get() != own);
            Some(DealingHit { kind: HitType::parse(read(hit.kind())), victim, attacker, frame, hit })
        }
    }

    pub fn kind(&self) -> Option<HitType> {
        self.kind
    }

    /// The other player who dealt it, at his place: the hit's attacker (+44h,
    /// the place kill credit and the kill feed name; hit_info::hit_info
    /// 0x32BA52 stores the attacker object's +4 byte there). None for a hit
    /// with no attacker (0FFh: a damage zone's own) and for the victim's own
    /// (a fall, his own grenade).
    pub fn attacker(&self) -> Option<Place> {
        self.attacker
    }

    /// True when the attacker wears `dog_blind_body` (CoP blind dog).
    pub fn attacker_is_dog(&self, thread: &super::Thread) -> bool {
        let Some(place) = self.attacker else { return false };
        // SAFETY: victim is alive on this thread during hit_body_part; walk victim -> game_world -> network_client -> attacker.
        unsafe {
            let Some(client) = self.victim.game_world().and_then(|world| world.game()?.network_client()) else {
                return false;
            };
            let client = super::world::NetworkClient::of(client, thread);
            client
                .player(u32::from(place.get()))
                .and_then(|player| player.back_piece())
                .is_some_and(|id| u32::from(id.get()) == ::cop_dog::DOG_SUIT_DICT_ID)
        }
    }

    /// The player it hits.
    pub(super) fn victim(&self) -> raw::Player {
        self.victim
    }

    /// Whether it lands on the head or elsewhere, by its part's name.
    pub(super) fn struck(&self) -> Struck {
        // A part's name has at most 15 bytes and a NUL.
        let mut name = [0u8; 16];
        let mut length = 0;
        // SAFETY: the live hit's part name, terminated; read no further than its terminator.
        unsafe {
            let text = self.hit.name().cast_const();
            while !text.is_null() && length < name.len() {
                let byte = *text.add(length);
                if byte == 0 {
                    break;
                }
                name[length] = byte;
                length += 1;
            }
        }
        Struck::of(name.get(..length).unwrap_or_default())
    }

    /// The damage the zone's armour and pools would be dealt from here.
    pub fn damage(&self) -> f32 {
        // SAFETY: the frame's local, written at 0x2E50B7 before the site.
        unsafe { read(self.frame.amount()) }
    }

    /// The damage the zone's armour and pools are dealt from here.
    pub fn set_damage(&mut self, damage: f32) {
        // SAFETY: the frame's local, hit_body_part's own (0x2E50B7), read
        // next by hit_by_type at 0x2E50D4.
        unsafe { *self.frame.amount() = damage }
    }
}
