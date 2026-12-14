//! A lab match's part of the match loop (`docs/notes/weapon-lab.md`): its
//! games' carriers in, the machine's ([`crate::v026g::weapon_lab::Lab`])
//! messages out. Nothing of it runs in a match that is not a lab match.

use super::*;
use crate::v026g::weapon_lab::{Event, Places};
use weapon_lab::wire::{Answer, Carrier, Message, Place, SAVE_MAGIC, Upload};

impl Game {
    /// A lab carrier (an E0 of [`SAVE_MAGIC`]) of this match: consumed,
    /// whatever it is, in a lab match; in any other, not taken (an E0 the
    /// client parse refuses).
    pub(super) fn accept_weapon_lab(&mut self, index: usize, message: u8, payload: &[u8]) -> bool {
        if self.lab.is_none() || message != survarium::v026g::match_msgs::id::LEAVE || !payload.starts_with(&SAVE_MAGIC) {
            return false;
        }
        let Some(carrier) = Carrier::parse(payload) else { return true };
        let (Some(place), Some(peer)) = (Place::new(index as u8), self.peers.get_mut(index).and_then(Option::as_mut)) else {
            return true;
        };
        if carrier.match_id != super::super::registry::static_id(self.id) || !peer.resources_loaded || peer.stage == Stage::Gone {
            return true;
        }
        let event = match carrier.upload {
            Upload::Holds(serial) => Event::Holds { place, serial },
            Upload::Reset(save) => {
                if !peer.lab_saves.take_reset(save) { return true }
                log::info!("Match {:#x}: player {index} reset the lab with a blank file", self.id);
                Event::Reset { place, save }
            }
            Upload::Save(part) => {
                let Some((save, table)) = peer.lab_saves.take(&part) else { return true };
                let dictionary = Dictionary::shared();
                let invalid = table.entries().iter().find(|entry| {
                    let id = entry.weapon();
                    let stat = entry.stat();
                    if let Some(index) = id.set_index() {
                        return survarium::v026g::armour_sets::ArmourSets::lab_sets().get(index)
                            .and_then(|set| set.base(stat)).is_none();
                    }
                    if stat.pattern() {
                        let bank = crate::v026g::weapon_lab::patterns();
                        let Some(profile) = weapon_lab::pattern::Profile::find(bank, id.get()) else { return true };
                        if stat.profile_value() && stat.profile_base(profile, entry.index()).is_none() {
                            return true;
                        }
                    }
                    !dictionary.item(id.get()).is_some_and(|item| {
                        (stat.for_gun() && item.cfg_name.starts_with("gameplay/items/weapons/wpn_"))
                            || (stat.for_armour() && item.cfg_name.starts_with("gameplay/items/armour/"))
                    })
                });
                if let Some(entry) = invalid {
                    let weapon = entry.weapon();
                    self.send_lab(place, &Message::Answer { save, answer: Answer::NotAWeapon(weapon) });
                    return true;
                }
                log::info!(
                    "Match {:#x}: player {index} saved weapon values ({} differ from the game data)",
                    self.id,
                    table.len()
                );
                // Record only parsed settings, capped even for a full table.
                // A version in force alone cannot tell whether an edit applied
                // to the chosen recoil mode.
                for entry in table.entries().iter().filter(|e| e.stat().for_gun() && e.weapon().set_index().is_none()).take(16) {
                    let mode = table.recoil_mode(entry.weapon());
                    log::info!(
                        "Match {:#x}: lab item {} {:?} {} index {} = {}{}",
                        self.id, entry.weapon().get(), mode, entry.stat().name(), entry.index(),
                        entry.value().map_or_else(|| "unbounded".to_owned(), |v| v.to_string()),
                        if mode.inactive(entry.stat()).is_some() { " (inactive in this mode)" } else { "" },
                    );
                }
                Event::Saved { place, save, table: Box::new(table) }
            }
        };
        self.step_lab(event);
        true
    }

    /// The games a change waits for: loaded, here, not a bot.
    fn lab_games(&self) -> Places {
        self.peers.iter().enumerate().fold(Places::default(), |games, (index, peer)| {
            match (Place::new(index as u8), peer) {
                (Some(place), Some(peer)) if peer.resources_loaded && peer.stage != Stage::Gone && !self.is_bot(index) => {
                    games.with(place)
                }
                _ => games,
            }
        })
    }

    pub(super) fn step_lab(&mut self, event: Event) {
        let games = self.lab_games();
        let Some(lab) = self.lab.as_mut() else { return };
        let before = lab.in_force().0;
        let sends = lab.step(event, games);
        let (after, live) = lab.in_force();
        if after != before {
            log::info!("Match {:#x}: weapon values version {} in force ({} shared overrides)", self.id, after.get(), live.len());
        }
        for send in sends {
            self.send_lab(send.to, &send.message);
        }
    }

    fn send_lab(&mut self, place: Place, message: &Message) {
        let match_id = super::super::registry::static_id(self.id);
        let Some(peer) = self.peers.get_mut(usize::from(place.get())).and_then(Option::as_mut) else { return };
        if peer.stage == Stage::Gone {
            return;
        }
        if let Some((bytes, len)) = message.encode(match_id) {
            let _ = peer.transport.send_kept(survarium::v026g::match_msgs::id::STATIC_INFO, &bytes[..len]);
        }
    }

    /// A game at `index` loaded the level, or left: the lab hears it.
    pub(super) fn lab_heard(&mut self, index: usize, loaded: bool) {
        if self.lab.is_none() || self.is_bot(index) {
            return;
        }
        let Some(place) = Place::new(index as u8) else { return };
        self.step_lab(if loaded { Event::Loaded { place } } else { Event::Left { place } });
    }

    /// Whether the profile input `value` of `index` may be relayed: the lab's
    /// switch only in a lab match, of the saver whose change every game holds.
    pub(super) fn lab_input_allowed(&self, index: usize, value: u8) -> bool {
        use technical_skills::dead_mans_switch::ProfileInput;
        if ProfileInput::parse(value) != ProfileInput::WeaponLab {
            return true;
        }
        let place = Place::new(index as u8);
        self.lab.as_ref().zip(place).is_some_and(|(lab, place)| lab.may_switch(place))
    }

    /// The lab's switch input of `index` was relayed for `time`.
    pub(super) fn lab_switched(&mut self, index: usize, value: u8, time: u32) {
        use technical_skills::dead_mans_switch::ProfileInput;
        if ProfileInput::parse(value) == ProfileInput::WeaponLab
            && let Some(place) = Place::new(index as u8)
        {
            self.step_lab(Event::Switched { place, at: time });
        }
    }
}
