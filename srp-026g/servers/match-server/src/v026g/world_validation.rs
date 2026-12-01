//! Upload validation before a snapshot enters any server state or relay;
//! the same check of recorded worlds offline (`srp-world-check`,
//! [`super::world_check`]), so a release checks real worlds with the
//! server's own code.
use std::fmt;

use super::registry::Formed;
use srp_validate::{
    KITS, MAX_PLAYERS, Part, Refusal,
    world::{self, Context, Held, Inventory, Item, Objects, Profile},
};
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::item_params;
use survarium::v026g::maps::MatchMap;
use survarium::v026g::match_msgs::static_info::{KIT_USABLE, MatchProfile, WeaponLab};

/// The match a world is checked as: the server's own ([`Roster::of`]), or
/// the one a recording's 0xE4 gave its clients.
#[derive(Clone, Copy, Debug)]
pub struct Roster<'a> {
    pub map: MatchMap,
    /// Every place's profile known so far, by place.
    pub profiles: &'a [MatchProfile],
    /// The places of the first roster; the late joiners come after them.
    pub initial_players: usize,
    /// A lab match's worlds carry the version in force (exe patch 270).
    pub weapon_lab: WeaponLab,
}

impl<'a> Roster<'a> {
    pub(super) fn of(formed: &'a Formed) -> Self {
        Self {
            map: formed.played.match_map(),
            profiles: &formed.profiles,
            initial_players: formed.initial_players,
            weapon_lab: formed.weapon_lab,
        }
    }
}

/// A refused upload, with the match it was checked as: the clients take
/// the mode, batteries and respawn points from their own rule objects, so
/// a line naming them shows a server whose game data differs from theirs.
#[derive(Clone, Copy, Debug)]
pub struct Refused {
    refusal: Refusal,
    game_mode: u8,
    batteries: usize,
    respawn_points: usize,
    places: usize,
}

impl Refused {
    pub fn refusal(&self) -> &Refusal {
        &self.refusal
    }
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} (checked as mode {}, {} batteries, {} respawn points, {} places)",
            self.refusal, self.game_mode, self.batteries, self.respawn_points, self.places
        )
    }
}

/// Each place's kits as its game makes their objects
/// ([`MatchProfile::inventory`]), so that a player's state is read with them
/// to its exact end. An error names the first place whose kit holds an item
/// the game makes an object of that no one has traced: the match's states
/// are then read to their inventories only (the frame, the heads, the other
/// sections and the objects still exactly). That is a kit of the lobby's, not
/// the game data's (an item class the cook does not know stops the data at
/// start), so it is no reason to refuse every world of the match; the match
/// server says it once, at error level, when the place is formed
/// ([`unread_kits`]).
pub fn kits(profiles: &[MatchProfile]) -> Result<Vec<[Vec<Item<'static>>; KITS]>, String> {
    let dictionary = Dictionary::shared();
    profiles
        .iter()
        .take(MAX_PLAYERS)
        .enumerate()
        .map(|(place, profile)| place_kits(place, profile, dictionary))
        .collect()
}

/// Why the states of `profiles[from..]` would be read to their inventories
/// only ([`kits`]): what the match logs at error level as those places come.
pub(super) fn unread_kits(profiles: &[MatchProfile], from: usize) -> Option<String> {
    let dictionary = Dictionary::shared();
    profiles
        .iter()
        .take(MAX_PLAYERS)
        .enumerate()
        .skip(from)
        .find_map(|(place, profile)| place_kits(place, profile, dictionary).err())
}

/// The items dictionary's dict ids, rising (its items are by id): what a
/// weapon counted in a world's statistics is one of.
fn dict_ids() -> &'static [u16] {
    static IDS: std::sync::OnceLock<Vec<u16>> = std::sync::OnceLock::new();
    IDS.get_or_init(|| Dictionary::shared().items.iter().map(|item| item.dict_id).collect())
}

fn place_kits(
    place: usize,
    profile: &MatchProfile,
    dictionary: &Dictionary,
) -> Result<[Vec<Item<'static>>; KITS], String> {
    let kit = |kit| {
        profile
            .inventory(kit, dictionary)
            .map_err(|why| format!("place {place} kit {kit}: {why}"))
    };
    Ok([kit(0)?, kit(1)?, kit(2)?])
}

pub fn check(body: &[u8], time: u32, places: usize, roster: Roster) -> Result<(), Refused> {
    let map = roster.map.map();
    let refused = |refusal| Refused {
        refusal,
        game_mode: map.mode.rules().number(),
        batteries: map.victory_items_count as usize,
        respawn_points: map.respawn_points,
        places,
    };
    with_contexts(time, places, roster, |contexts| {
        let mut first = None;
        for context in contexts {
            match world::validate(body, context) {
                Ok(()) => return Ok(()),
                // Another count of installed places changes the game objects only.
                Err(refusal) if refusal.part == Part::Objects => {
                    first.get_or_insert(refusal);
                }
                Err(refusal) => return Err(refused(first.unwrap_or(refusal))),
            }
        }
        Err(refused(first.expect(
            "the first roster is no more than the known places",
        )))
    })
}

/// The contexts a world of `roster`'s match at `time` is read with, given
/// to `read`: one for each count of late joiners its game may have
/// installed, the most first. They differ in the game objects only.
///
/// The world's game objects begin with the grenades and traps of every
/// place its game has bound, the newest first (`world::objects`): the
/// first roster's from the start, then each late joiner's once that game
/// installed it, in the order they joined. Which of the late joiners the
/// uploading game has installed the server does not know, so a world is
/// one of a game that installed the first `bound` of them.
pub fn with_contexts<R>(
    time: u32,
    places: usize,
    roster: Roster,
    read: impl FnOnce(&[Context<'_>]) -> R,
) -> R {
    let mut profiles = [Profile::default(); MAX_PLAYERS];
    for (target, source) in profiles.iter_mut().zip(roster.profiles) {
        target.items = source.items.len();
        target.usable_kits = source
            .kits
            .iter()
            .take(KITS)
            .enumerate()
            .filter(|(_, kit)| kit.state == KIT_USABLE)
            .fold(0, |mask, (kit, _)| mask | 1 << kit);
    }
    let known = roster.profiles.len().min(MAX_PLAYERS);
    let map = roster.map.map();
    let built = kits(roster.profiles).ok();
    let kits: Option<Vec<[&[Item]; KITS]>> = built.as_ref().map(|built| {
        built
            .iter()
            .map(|[a, b, c]| [&a[..], &b[..], &c[..]])
            .collect()
    });
    let inventory = kits.as_ref().map(|kits| Inventory {
        kits,
        body_parts: item_params::body_parts(),
    });
    let bounds: Vec<usize> = (roster.initial_players.min(known)..=known).rev().collect();
    let held: Vec<Vec<Held>> = bounds
        .iter()
        .map(|bound| {
            roster.profiles[..*bound]
                .iter()
                .rev()
                .flat_map(|profile| profile.held())
                .collect()
        })
        .collect();
    let objects: Vec<Objects> = held
        .iter()
        .map(|held| Objects {
            held,
            map: map.world_objects,
        })
        .collect();
    let contexts: Vec<Context> = objects
        .iter()
        .map(|objects| Context {
            time,
            places,
            game_mode: map.mode.rules().number(),
            batteries: map.victory_items_count as usize,
            respawn_points: Some(map.respawn_points),
            team_2_points: Some(map.solo_respawn_points),
            profiles: Some(&profiles[..known]),
            // The artefacts table is the game's live one; the inventory's
            // artefact ids are bounded by its own check (patch 115).
            artefacts: None,
            objects: Some(objects),
            inventory: inventory.as_ref(),
            dict_ids: Some(dict_ids()),
            // The mode config's, as the game's rule reads them.
            artefact_hunt: map.artefact_hunt,
            // Any version: the server numbers them; a game refuses one it does not hold.
            weapon_lab: match roster.weapon_lab {
                WeaponLab::Off => world::WeaponLab::Off,
                WeaponLab::On => world::WeaponLab::On { held: None },
            },
        })
        .collect();
    read(&contexts)
}
