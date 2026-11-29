//! Kit presets (`docs/notes/presets.md`): the lobby's side of
//! `session::v026g::presets` and of its wire
//! (`survarium::v026g::lobby::presets`, `lobby.md` §2.16.4). The Character
//! panel's title lists the presets and chooses the active one; a room
//! join may choose one first ("Switch and enter", `rooms`). The active
//! preset is the kits, so every kit change is already its own: nothing
//! here saves.
//!
//! Choosing changes the kits the way a move does: the client is sent the
//! inventory and the account ([`Core::push_account`]), as after `46 00`,
//! and squad mates see the new kits. So does a kit's perk slot taken or declined (Artifact
//! Container's container, Deep Pockets' or Supply Pocket's pocket; `artefact-skills.md`), on the
//! same wire.

use session::LockExt;
use session::v026g::account::{PerkSlot, SlotPerk};
use session::v026g::presets::{self, Applied, PresetError};
use session::v026g::quests;
use session::v026g::rules;
use survarium::v026g::lobby::presets::{
    self as wire, PresetDone, PresetList, PresetRequest, PresetRow,
};
use survarium::v026g::skills::SkillsTree;

use super::core::{Core, Who};

impl Core<'_> {
    /// A presets request (`3B` at a presets start): answered with the list.
    pub(super) fn preset_request(&mut self, who: &Who, request: PresetRequest) {
        let (done, preset) = match request {
            PresetRequest::List => (PresetDone::Listed, 0),
            PresetRequest::Choose { preset } => match self.preset_choose(who, preset) {
                Ok(_) => (PresetDone::Chosen, preset),
                Err(_) => (PresetDone::Refused, preset),
            },
            // The list answers the click by name (its request in `preset`), set or refused, its
            // `K` row what the kits are now: the movie takes no other list for it.
            PresetRequest::Perk { kit, perk, slot } => {
                let named = request.perk_request().unwrap_or(0);
                match self.perk_slot(who, kit, perk, slot) {
                    true => (PresetDone::PerkSet, named),
                    false => (PresetDone::PerkRefused, named),
                }
            }
            PresetRequest::QuickKeys { kit, order } => match self.quick_keys(who, kit, order) {
                true => (PresetDone::QuickKeysSet, kit + 1),
                false => (PresetDone::QuickKeysRefused, kit + 1),
            },
        };
        self.send_presets(who, done, preset);
    }

    /// Preset `preset` the asker's active one (`presets::choose`), not while
    /// it is in a match or on its way to one. Done: the client gets the
    /// inventory and the account, and squad mates the kits.
    pub(super) fn preset_choose(&mut self, who: &Who, preset: u8) -> Result<Applied, PresetError> {
        let free = self
            .player(who.addr)
            .is_some_and(|player| player.in_match.is_none() && player.connect.is_none());
        let chosen = if free {
            presets::choose(&mut who.account.locked(), preset, quests::now())
        } else {
            Err(PresetError::Busy)
        };
        match chosen {
            Ok(applied) => {
                log::info!(
                    "{}: preset {preset} active, {} slots left empty",
                    who.name,
                    applied.empty
                );
                self.push_account(who);
                self.squads_dirty = true;
            }
            Err(error) => log::info!("{}: choose preset {preset}: refused ({error})", who.name),
        }
        chosen
    }

    /// Why the asker may enter no room now (`P2;L`'s `<blocks>`, the
    /// reasons table of `presets.md`): the kit a match would take can not
    /// play (`rules::kits_play_blocks`, which the entries refuse with code
    /// 15), the maintenance rule (`maintenance_is_near`, code 9). The same
    /// functions as the doors', so the movie's greying and the server agree.
    pub(super) fn entry_blocks(&self, who: &Who) -> u8 {
        let mut blocks = rules::kits_play_blocks(&who.account.locked(), quests::now());
        if self.maintenance_is_near() {
            blocks |= wire::BLOCK_MAINTENANCE;
        }
        blocks
    }

    /// The asker's presets (`P2;L`), with what its request did, and the
    /// items they use. A slot left empty by a choice is said in the log
    /// only (the owner's of 2026-10-23: no notice).
    pub(super) fn send_presets(&mut self, who: &Who, done: PresetDone, preset: u8) {
        let minutes = self.store.minutes_to_maintenance();
        let blocks = self.entry_blocks(who);
        let (rows, active, uses, perks, quick_keys) = {
            let account = who.account.locked();
            let levels = presets::levels(&account, quests::now());
            let rows: Vec<PresetRow> = (1..=presets::PRESETS as u8)
                .zip(levels)
                .map(|(number, level)| PresetRow {
                    saved: presets::preset(&account, number).is_ok_and(|saved| saved.is_some()),
                    level,
                })
                .collect();
            let held = SlotPerk::ALL.map(|perk| account.has_perk(perk));
            let perks: Vec<(u32, [Option<PerkSlot>; 2])> = account
                .kits
                .iter()
                .map(|kit| {
                    let choice = |perk: SlotPerk| held[perk.index()].then_some(kit.perks.get(perk));
                    (kit.id, SlotPerk::ALL.map(choice))
                })
                .collect();
            let uses = presets::uses(&account);
            let quick_keys: Vec<(u32, quick_order::Order)> =
                account.kits.iter().map(|kit| (kit.id, kit.quick_order)).collect();
            (rows, account.active_preset, uses, perks, quick_keys)
        };
        let list = PresetList {
            done,
            preset,
            active,
            blocks,
            minutes,
            rows: &rows,
            perks: &perks,
            quick_keys: &quick_keys,
            uses: &uses,
        };
        self.send_made(who.addr, wire::preset_list(&list));
    }

    /// The asker's kit at `kit` gets the quick keys `order` (`Account::set_quick_order`), not
    /// while it is in a match or on its way to one (the match has the kit as it went). Nothing else
    /// is sent: the list says it.
    fn quick_keys(&mut self, who: &Who, kit: u8, order: quick_order::Order) -> bool {
        let free = self
            .player(who.addr)
            .is_some_and(|player| player.in_match.is_none() && player.connect.is_none());
        if !free {
            log::info!("{}: kit {kit}'s quick keys: refused, busy", who.name);
            return false;
        }
        match who.account.locked().set_quick_order(usize::from(kit), order) {
            Some(changed) => {
                if changed {
                    log::info!("{}: kit {kit}'s quick keys {}", who.name, order.code());
                    self.accounts.mark_dirty(who.account_id);
                }
                true
            }
            None => {
                log::info!("{}: kit {kit}'s quick keys: refused, no such kit", who.name);
                false
            }
        }
    }

    /// The asker's kit at `kit` takes or declines `perk`'s slot (`Account::set_perk_slot`),
    /// not while it is in a match or on its way to one, as a
    /// preset choice. Changed: the client gets the inventory and the account (the kit's pockets
    /// and containers), and squad mates the kits.
    fn perk_slot(&mut self, who: &Who, kit: u8, perk: SlotPerk, slot: PerkSlot) -> bool {
        let free = self
            .player(who.addr)
            .is_some_and(|player| player.in_match.is_none() && player.connect.is_none());
        if !free {
            log::info!("{}: kit {kit}'s {perk:?} {slot:?}: refused, busy", who.name);
            return false;
        }
        let changed = who
            .account
            .locked()
            .set_perk_slot(usize::from(kit), perk, slot, SkillsTree::shared());
        match changed {
            Ok(true) => {
                log::info!("{}: kit {kit}'s {perk:?} {slot:?}", who.name);
                self.push_account(who);
                self.squads_dirty = true;
                true
            }
            Ok(false) => true,
            Err(error) => {
                log::info!("{}: kit {kit}'s {perk:?} {slot:?}: refused ({error})", who.name);
                false
            }
        }
    }
}
