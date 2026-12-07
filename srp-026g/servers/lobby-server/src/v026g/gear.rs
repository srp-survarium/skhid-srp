//! "Show player's information" outside the results screen (the owner's of
//! 2026-10-20: "you should be able to go to rankings and rmb to do the
//! same", "for every single player"): the game's own window of a player's
//! kits, asked for with the results screen's request (`3D`, a match id no
//! match has) and answered with its `93`, from the account as it is now.
//! Every account is in memory (loaded from srp.db at the start), so one
//! offline, one that never played since a restart and one with no match
//! are answered alike. Spec: `docs/notes/player_gear.md`.

use session::LockExt;
use session::v026g::{presets, quests, wire};
use survarium::v026g::lobby;

use super::core::{Core, Who};

/// The ranking pages a session keeps (`Player::ranked_shown`): its two tabs
/// and the pages it turned to last.
pub(super) const PAGES_KEPT: usize = 8;

impl Core<'_> {
    /// Rows of the ranking sent to the asker from index `from` (0 the
    /// first): their accounts, for a right-click on one of them later.
    pub(super) fn ranked_shown(&mut self, who: &Who, from: u32, accounts: Vec<u32>) {
        let Some(player) = self.player_mut(who.addr) else {
            return;
        };
        let end = from as usize + accounts.len();
        let shown = &mut player.ranked_shown;
        // A page this one covers is never looked at again (newest first).
        shown.retain(|(start, rows)| !(from <= *start && *start as usize + rows.len() <= end));
        shown.push((from, accounts));
        if shown.len() > PAGES_KEPT {
            shown.remove(0);
        }
    }

    /// `3D 00 <GEAR_BY_PLACE> <place>`: the kits of the player at that
    /// place of the ranking: the account the asker's newest page with that
    /// place showed there (the page may be a cached tab, and the ranking may
    /// have moved since), or, for a place no kept page has (a row from the
    /// sign-in's pushes), the ranking's now.
    pub(super) fn ranked_gear(&mut self, who: &Who, place: u32) {
        let index = usize::try_from(place)
            .ok()
            .and_then(|place| place.checked_sub(1));
        let shown = index.and_then(|index| {
            let player = self.player(who.addr)?;
            player
                .ranked_shown
                .iter()
                .rev()
                .find_map(|(from, rows)| rows.get(index.checked_sub(*from as usize)?).copied())
        });
        let account_id = shown.or_else(|| self.accounts.ranking().get(index?).map(|row| row.0));
        match account_id {
            Some(account_id) => self.send_gear(who, account_id, place),
            None => log::info!(
                "{} asked for the kits of ranking place {place}: no such place",
                who.name
            ),
        }
    }

    /// `93` with the kits of that account as it is now, after its skills and loadouts
    /// (`lobby::player_skills`); nothing for an account there is not (the client has no "nothing
    /// to show" answer: no window opens). The account is the one the asker's loadout
    /// tabs ask for from now on ([`Self::loadout_gear`]).
    pub(super) fn send_gear(&mut self, who: &Who, account_id: u32, id: u32) {
        if let Some(player) = self.player_mut(who.addr) {
            player.gear_shown = Some(account_id);
        }
        self.send_loadout(who, account_id, None, id);
    }

    /// `3D 00 <GEAR_LOADOUT> <loadout>`: that loadout of the player whose kits the asker was last
    /// sent ([`Self::send_gear`]), as its information window shows a loadout. Nothing for none
    /// sent, or a loadout it does not offer (`presets::tabs`).
    pub(super) fn loadout_gear(&mut self, who: &Who, loadout: u32) {
        let shown = self.player(who.addr).and_then(|player| player.gear_shown);
        match (shown, u8::try_from(loadout)) {
            (Some(account_id), Ok(loadout)) => self.send_loadout(who, account_id, Some(loadout), 0),
            _ => log::info!("{} asked for loadout {loadout} of no player shown", who.name),
        }
    }

    /// The window's messages for loadout `loadout` (none: the active one) of that account: its
    /// skills and the loadouts with the one shown, then its `93`.
    fn send_loadout(&mut self, who: &Who, account_id: u32, loadout: Option<u8>, id: u32) {
        let Some(account) = self.accounts.get(account_id) else {
            log::info!(
                "{} asked for the kits of account {account_id}: no such account",
                who.name
            );
            return;
        };
        let messages = {
            let account = account.locked();
            let number = loadout.unwrap_or(account.active_preset);
            let tabs: Vec<lobby::LoadoutTab> = presets::tabs(&account)
                .iter()
                .map(|tab| lobby::LoadoutTab {
                    loadout: tab.number,
                    build: tab.build.number(),
                    icon: tab.icon,
                })
                .collect();
            presets::shown(&account, number, quests::now()).map(|shown| {
                (
                    lobby::player_skills(shown.skills(), Some(number), &tabs),
                    wire::player_gear(&shown, id),
                )
            })
        };
        let Some((skills, gear)) = messages else {
            log::info!(
                "{} asked for loadout {loadout:?} of account {account_id}: not offered",
                who.name
            );
            return;
        };
        self.send_made(who.addr, skills);
        self.send_made(who.addr, gear);
    }

    /// The skill ranks of that account as it is now (`lobby::player_skills`), sent right before
    /// a results screen row's `93` (its kits as the match left them, so no loadouts): the
    /// window's Skills tab. Nothing for no such account (a bot): its window has no Skills tab.
    pub(super) fn send_skills_of(&mut self, who: &Who, account_id: u32) {
        let Some(account) = self.accounts.get(account_id) else {
            return;
        };
        let skills = lobby::player_skills(account.locked().skills(), None, &[]);
        self.send_made(who.addr, skills);
    }
}
