//! Patch 294's runtime (`patches::lobby_inventory`, docs/notes/lobby-prediction.md, "One item,
//! one item's work"): the item a modification's choice changed, given the lobby movie alone, and
//! the lobby's movie calls timed while `SKHID_LOBBY_TIMING` is on.
//!
//! lobby_client::process_succeeded_inventory_action (0x275520) gives the movie the whole
//! inventory (fill_inventory_contents 0x288520: an object built for every item, then
//! root.setup_inventory_data) after `83 46 07`, `83 46 08` and `83 46 09`. After `83 46 08` the
//! one item whose modification it replaced is given instead, by the game's own
//! update_inventory_item (0x287CC0, the call `83 46 01` makes for an upgrade attached), with the
//! is_attached_to fill_inventory_contents would give it ([`chosen_alone`]).

use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, Ordering};

use weapon_kit::Kit;

use super::context::Context;
use super::hook::Thread;
use super::ui::{TEXT_LIMIT, c_string};
use super::upgrades::read;
use crate::raw;

/// Gives the movie `83 46 08`'s item alone (update_inventory_item with is_attached_to 0), when
/// that is what fill_inventory_contents would give it: the item is in the inventory, no item's
/// upgrade records hold it (0x2885C9 pairs each record's item with its host) and no weapon kit
/// names its dict id (patch 48's pairs, `weapon_kit.attached_pair`, mark an item of a dict a kit
/// names). Whether it was given; when not, the caller lets the whole inventory go.
pub fn chosen_alone(ctx: &Context<'_>) -> bool {
    use raw::site::lobby_inventory_choice_sent as site;
    // SAFETY: the site is the 83 46 08 case's own, on the lobby's thread: EBP the lobby client,
    // EBX the item id; the client's inventory vector, its records and their upgrade records live
    // for the case; the menu is the game's lobby menu (the case's own load of it, 0x2759CD).
    unsafe {
        let Some(client) = site::client(ctx) else { return false };
        let id = site::item(ctx);
        let inventory = client.inventory();
        let (Some(begin), Some(end)) = (inventory.begin(), inventory.end()) else { return false };
        let Some(count) = end.index_from(begin) else { return false };
        let mut chosen = None;
        let mut named = [0u16; 32];
        let mut names = 0;
        for record in (0..count).map(|i| begin.at(i)) {
            if *record.id() == id {
                chosen = Some(record);
            }
            // an item's records not readable: what fill_inventory_contents pairs is not known
            let Some(upgrades) = read(record.upgrades()) else { return false };
            for upgrade in upgrades.as_slice() {
                if upgrade.id == id {
                    return false;
                }
                match Kit::of(upgrade) {
                    Ok(Some(kit)) => {
                        for (_, dict) in kit.named() {
                            let Some(place) = named.get_mut(names) else { return false };
                            *place = dict.get();
                            names += 1;
                        }
                    }
                    Ok(None) => {}
                    Err(_) => return false,
                }
            }
        }
        let Some(record) = chosen else { return false };
        if named.get(..names).is_some_and(|dicts| dicts.contains(&*record.dict())) {
            return false;
        }
        let Some(menu) = client.game().and_then(|game| game.lobby_menu()) else { return false };
        raw::engine_update_inventory_item(Some(record), Some(menu), 0);
    }
    true
}

/// The timing's hooks are written (installed on demand at the start, [`start_timing`]).
static TIMING: AtomicBool = AtomicBool::new(false);
static STARTED: AtomicBool = AtomicBool::new(false);

/// Why [`start_timing`] wrote nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimingRefused {
    NotTheStart,
    Site(super::InstallRefused),
}

/// Writes the timing's hooks (`lobby_inventory.toml`'s on-demand sites: fill_inventory_contents'
/// start, Movie::Invoke's start and end), at memory.arenas_ready alone, once: there only the main
/// thread runs the game's code (vostok::memory_profile's start, whose check this is), so no
/// thread runs the sites while they are written.
pub fn start_timing(ctx: &Context<'_>) -> Result<(), TimingRefused> {
    if !super::memory_profile::at_start(ctx) || STARTED.swap(true, Ordering::AcqRel) {
        return Err(TimingRefused::NotTheStart);
    }
    let sites = super::lobby_inventory_on_demand();
    // SAFETY: checked above: inside allocate_region at the start, the main thread alone runs the
    // game's code until the jumps are written.
    let unlocked = unsafe { super::hook::unlock_on_demand(ctx.thread(), &sites) }.map_err(TimingRefused::Site)?;
    unlocked.write();
    TIMING.store(true, Ordering::Release);
    Ok(())
}

pub fn timing_on() -> bool {
    TIMING.load(Ordering::Acquire)
}

/// Movie::Invoke's method at `lobby_timing.invoke_start`, its path copied into `room` (cut at its
/// end): how many bytes. The path is the caller's, valid for the call only.
pub fn invoked_method(ctx: &Context<'_>, room: &mut [u8]) -> usize {
    // SAFETY: the site is Invoke's start: ESP+4 its first argument, the method's path, a C string
    // the caller keeps for the call (root.setup_inventory_data, a literal at 0xA0A458); copied here
    // before the call goes on.
    let method: Option<&CStr> = unsafe {
        raw::site::lobby_timing_invoke_start::frame(ctx).and_then(|frame| c_string(frame.method(), TEXT_LIMIT))
    };
    let bytes = method.map_or(&[][..], CStr::to_bytes);
    let len = bytes.len().min(room.len());
    if let (Some(to), Some(from)) = (room.get_mut(..len), bytes.get(..len)) {
        to.copy_from_slice(from);
    }
    len
}

/// Reads `SKHID_LOBBY_TIMING` (on or 1).
pub fn timing_asked(thread: &Thread) -> bool {
    let mut room = [0u8; 8];
    let len = super::renderer::get_environment(thread, c"SKHID_LOBBY_TIMING", &mut room);
    let value = room.get(..len).unwrap_or(&[]);
    value.eq_ignore_ascii_case(b"on") || value == b"1"
}
