//! What a player's create window starts with: the settings of the last
//! room it made by hand, kept with its account across restarts (the
//! owner's of 2026-10-20: "when you set up your room with the specific
//! levels, specific maps and game modes is for it to persist next time").
//! Its PIN too, typed in the window's field (the owner's of 2026-11-19:
//! "remember your last pin and have it pretyped"). One room is kept, the
//! last, with bots or without (with bots since 2026-12-23; until then one
//! with bots kept nothing): the window opens as that one. A room Play made is
//! not one made by hand: it keeps nothing.
//!
//! The window chooses its pool by tile (a map and a weather, every mode of
//! it) and by mode; an entry of the pool is in when both are. What is kept
//! is how the choice differs from the window's defaults, by map, weather
//! and mode rather than by entry, so the pool may change between two
//! rooms: a tile or a mode no longer offered is dropped, one offered later
//! starts as the defaults have it (in; an experimental map out). The
//! sliders' values are fitted to today's ranges, and a max level to the
//! player's equipment now (never under it), when the window asks
//! ([`form`]).

use survarium::v026g::lobby::rooms::{Entry, PoolEntry, PrivateKind, RoomForm, RoomSpec, rules};
use survarium::v026g::maps::MapId;

use super::match_kind::BotsFrom;
use super::pvb;

/// A map (`maps::MapMode::level`) and a weather: a tile of the window.
pub type Tile = (u8, u8);

/// The settings of an account's last room made by hand.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomSettings {
    /// Each side's players.
    pub size: u8,
    /// The players a side it needs before its vote begins.
    pub min_side: u8,
    /// The highest equipment level let in; 0: any.
    pub max_level: u8,
    /// The wait, seconds (the vote's 15 s not counted).
    pub wait: u8,
    /// Tiles of the match pool it left out.
    pub tiles_off: Vec<Tile>,
    /// Experimental tiles it put in.
    pub tiles_on: Vec<Tile>,
    /// The modes it left out.
    pub modes_off: Vec<u8>,
    /// Its PIN, 0 to `PIN_MAX`; none for a room without one.
    pub pin: Option<u16>,
    /// Who played its matches: with bots, their team size and the
    /// free-for-all's version chosen. [`Self::size`] is the window's for an
    /// open room, whoever plays.
    pub kind: PrivateKind,
}

fn tile(entry: &PoolEntry) -> Tile {
    (entry.level, entry.weather)
}

/// The tiles of `entries`, each once in the order they come, and whether
/// it is an experimental one: as its first entry is, as the window has it.
fn tiles(entries: &[PoolEntry]) -> Vec<(Tile, bool)> {
    let mut tiles: Vec<(Tile, bool)> = Vec::new();
    for entry in entries {
        if !tiles.iter().any(|&(tile_, _)| tile_ == tile(entry)) {
            tiles.push((tile(entry), entry.extra));
        }
    }
    tiles
}

/// Those of `entries` a room of `kind` may hold: with bots, what they play.
fn of_kind(kind: PrivateKind, entries: &[PoolEntry]) -> Vec<PoolEntry> {
    let holds = |entry: &&PoolEntry| match kind {
        PrivateKind::Players => true,
        PrivateKind::WithBots { .. } => entry.bots,
    };
    entries.iter().filter(holds).copied().collect()
}

/// The modes of `entries`, each once in the order they come.
fn modes(entries: &[PoolEntry]) -> Vec<u8> {
    let mut modes: Vec<u8> = Vec::new();
    for entry in entries {
        if !modes.contains(&entry.mode) {
            modes.push(entry.mode);
        }
    }
    modes
}

impl RoomSettings {
    /// What a room made by hand is kept as: its settings, its PIN and its
    /// pool (`maps_dict` ids) as the pool offered now (`entries`) names them.
    /// A tile is in when an entry of it is, a mode when an entry of it is:
    /// the same tiles and modes give the same pool back. A tile or a mode a
    /// room of its kind cannot hold was not left out by its maker.
    pub fn of_room(spec: RoomSpec, kind: PrivateKind, pin: Option<u16>, pool: &[MapId], entries: &[PoolEntry]) -> Self {
        let entries = &of_kind(kind, entries)[..];
        let chosen: Vec<&PoolEntry> = entries
            .iter()
            .filter(|entry| pool.contains(&entry.map_id))
            .collect();
        let mut tiles_off = Vec::new();
        let mut tiles_on = Vec::new();
        for (tile_, extra) in tiles(entries) {
            let on = chosen.iter().any(|entry| tile(entry) == tile_);
            match (extra, on) {
                (false, false) => tiles_off.push(tile_),
                (true, true) => tiles_on.push(tile_),
                _ => {}
            }
        }
        let modes_off = modes(entries)
            .into_iter()
            .filter(|&mode| !chosen.iter().any(|entry| entry.mode == mode))
            .collect();
        Self {
            size: spec.size,
            min_side: spec.min_side,
            max_level: spec.max_level,
            wait: spec.wait,
            tiles_off,
            tiles_on,
            modes_off,
            pin,
            kind,
        }
    }
}

/// The window's defaults for the pool offered now: the rules' (`RoomRules::default`), the
/// match pool without the experimental maps, every mode (Blackout too, when the server offers it).
pub fn defaults(entries: &[PoolEntry]) -> RoomForm {
    let tiles = tiles(entries);
    let default = rules().default;
    RoomForm {
        saved: false,
        size: default.size,
        min_side: default.min_side,
        max_level: default.max_level,
        wait: default.wait,
        tiles_on: entries
            .iter()
            .map(|entry| {
                tiles
                    .iter()
                    .any(|&(tile_, extra)| tile_ == tile(entry) && !extra)
            })
            .collect(),
        modes_off: Vec::new(),
        pin: None,
        kind: PrivateKind::Players,
    }
}

/// What the create window starts with, for an account that kept `saved`
/// (none: the defaults), whose equipment level is `gear` now, the pool
/// offered being `entries` and the team sizes with bots `bot_sizes`. Its
/// values are within today's ranges (the
/// nearest wait and team size with bots; a max level under `gear` raised to
/// it). A choice that leaves no entry in (what it had is no longer offered)
/// gives the default pool, its settings kept. A room with bots while the
/// server's bots play no map is one of players alone.
pub fn form(saved: Option<&RoomSettings>, entries: &[PoolEntry], bot_sizes: &[u8], gear: u8) -> RoomForm {
    let defaults = defaults(entries);
    let Some(saved) = saved else {
        return defaults;
    };
    let kind = kind_now(saved.kind, entries, bot_sizes);
    let tiles = tiles(entries);
    let tile_on = |entry: &PoolEntry| {
        let tile_ = tile(entry);
        let extra = tiles.iter().any(|&(other, extra)| other == tile_ && extra);
        if extra {
            saved.tiles_on.contains(&tile_)
        } else {
            !saved.tiles_off.contains(&tile_)
        }
    };
    let tiles_on: Vec<bool> = entries.iter().map(tile_on).collect();
    let modes_off: Vec<u8> = modes(entries)
        .into_iter()
        .filter(|mode| saved.modes_off.contains(mode))
        .collect();
    let held = of_kind(kind, entries);
    let any = entries
        .iter()
        .zip(&tiles_on)
        .any(|(entry, &on)| on && !modes_off.contains(&entry.mode) && held.contains(entry));
    let (tiles_on, modes_off) = if any {
        (tiles_on, modes_off)
    } else {
        (defaults.tiles_on, defaults.modes_off)
    };
    RoomForm {
        saved: true,
        size: saved.size.clamp(*rules().sizes.start(), *rules().sizes.end()),
        min_side: saved.min_side.clamp(*rules().min_sides.start(), *rules().min_sides.end()),
        max_level: max_level(saved.max_level, gear),
        wait: nearest_wait(saved.wait),
        tiles_on,
        modes_off,
        pin: saved.pin,
        kind,
    }
}

/// `saved` as a room may be made now: the team size offered nearest its own, its version while the bots play it.
fn kind_now(saved: PrivateKind, entries: &[PoolEntry], bot_sizes: &[u8]) -> PrivateKind {
    let PrivateKind::WithBots { size, version } = saved else {
        return PrivateKind::Players;
    };
    let nearest = bot_sizes.iter().copied().min_by_key(|&each| each.abs_diff(size));
    let Some(size) = nearest.filter(|_| entries.iter().any(|entry| entry.bots)) else {
        return PrivateKind::Players;
    };
    let from = BotsFrom::Room(Entry::Pin);
    PrivateKind::WithBots { size, version: version.filter(|pick| pvb::offers(pvb::What::Lone(pick.version()), from)) }
}

/// A max level within the rules: at most `level_most`; one under the
/// player's equipment (a room it could not make) raised to it; 0 (any)
/// stays.
fn max_level(saved: u8, gear: u8) -> u8 {
    let most = rules().level_most;
    match saved.min(most) {
        0 => 0,
        level => level.max(gear.min(most)),
    }
}

/// The rules' wait nearest `wait`.
fn nearest_wait(wait: u8) -> u8 {
    let waits = &rules().waits;
    waits.iter().copied().min_by_key(|&each| each.abs_diff(wait)).unwrap_or(rules().default.wait)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(map_id: u16, level: u8, weather: u8, mode: u8, extra: bool) -> PoolEntry {
        PoolEntry {
            map_id: MapId::new(map_id),
            level,
            weather,
            mode,
            extra,
            bots: false,
        }
    }

    /// Two maps with two weathers and two modes, and an experimental map.
    fn pool() -> Vec<PoolEntry> {
        vec![
            entry(10, 1, 1, 2, false),
            entry(11, 1, 1, 4, false),
            entry(12, 1, 3, 2, false),
            entry(20, 2, 1, 2, false),
            entry(21, 2, 1, 4, false),
            entry(30, 9, 1, 2, true),
        ]
    }

    fn spec(size: u8, min_side: u8, max_level: u8, wait: u8) -> RoomSpec {
        RoomSpec { size, max_level, wait, min_side }
    }

    fn ids(ids: &[u16]) -> Vec<MapId> {
        ids.iter().copied().map(MapId::new).collect()
    }

    /// The entries a form puts in: tile in, mode not out.
    fn chosen(form: &RoomForm, entries: &[PoolEntry]) -> Vec<u16> {
        entries
            .iter()
            .zip(&form.tiles_on)
            .filter(|(entry, on)| **on && !form.modes_off.contains(&entry.mode))
            .map(|(entry, _)| entry.map_id.get())
            .collect()
    }

    #[test]
    fn blackout_is_in_the_defaults_and_its_maker_may_leave_it_out() {
        let mut entries = pool();
        entries.push(entry(
            255,
            1,
            1,
            survarium::v026g::maps::GameMode::Blackout.lobby_number(),
            false,
        ));
        let form = form(None, &entries, &[], 4);
        assert!(form.modes_off.is_empty());
        assert!(chosen(&form, &entries).contains(&255));
        // Left out once, kept out: a room made without it gives that back.
        let kept = RoomSettings::of_room(spec(8, 1, 0, 30), PrivateKind::Players, None, &ids(&[10, 11, 12, 20, 21]), &entries);
        assert_eq!(
            kept.modes_off,
            vec![survarium::v026g::maps::GameMode::Blackout.lobby_number()]
        );
        let again = super::form(Some(&kept), &entries, &[], 4);
        assert!(!chosen(&again, &entries).contains(&255));
        // Settings kept before Blackout was offered: it is in, as any mode
        // added later (no schema step needed).
        let before = RoomSettings::of_room(spec(8, 1, 0, 30), PrivateKind::Players, None, &ids(&[10, 11, 12, 20, 21]), &pool());
        let now = super::form(Some(&before), &entries, &[], 4);
        assert!(chosen(&now, &entries).contains(&255));
    }

    #[test]
    fn nothing_kept_gives_the_defaults() {
        let entries = pool();
        let form = form(None, &entries, &[], 4);
        assert_eq!(
            form,
            RoomForm {
                saved: false,
                size: 8,
                min_side: 1,
                max_level: 0,
                wait: 30,
                tiles_on: vec![true, true, true, true, true, false],
                modes_off: Vec::new(),
                pin: None,
                kind: PrivateKind::Players,
            }
        );
    }

    #[test]
    fn a_room_comes_back_as_it_was_made() {
        let entries = pool();
        // School (2) left out, the experimental map put in, deathmatch (4)
        // out: Rudnya by day and evening, the experimental map, in mode 2;
        // its PIN 0042.
        let kept = RoomSettings::of_room(spec(9, 2, 6, 45), PrivateKind::Players, Some(42), &ids(&[10, 12, 30]), &entries);
        assert_eq!(kept.tiles_off, [(2, 1)]);
        assert_eq!(kept.tiles_on, [(9, 1)]);
        assert_eq!(kept.modes_off, [4]);
        let form = form(Some(&kept), &entries, &[], 3);
        assert_eq!(
            (
                form.saved,
                form.size,
                form.min_side,
                form.max_level,
                form.wait,
                form.pin
            ),
            (true, 9, 2, 6, 45, Some(42))
        );
        assert_eq!(form.tiles_on, [true, true, true, false, false, true]);
        assert_eq!(chosen(&form, &entries), [10, 12, 30]);
        // Every mode and the whole pool: nothing differs from the defaults.
        let all =
            RoomSettings::of_room(spec(8, 1, 0, 30), PrivateKind::Players, None, &ids(&[10, 11, 12, 20, 21, 30]), &entries);
        assert_eq!(
            (all.tiles_off.len(), all.tiles_on.len(), all.modes_off.len()),
            (0, 1, 0)
        );
        assert_eq!(
            chosen(&form_of(&all, &entries), &entries),
            [10, 11, 12, 20, 21, 30]
        );
        // A room without a PIN: the field starts empty.
        assert_eq!(form_of(&all, &entries).pin, None);
    }

    fn form_of(kept: &RoomSettings, entries: &[PoolEntry]) -> RoomForm {
        form(Some(kept), entries, &[], 0)
    }

    #[test]
    fn a_map_no_longer_offered_is_dropped_and_a_new_one_starts_as_the_defaults() {
        let entries = pool();
        // School left out, the experimental map in.
        let kept = RoomSettings::of_room(spec(8, 1, 0, 30), PrivateKind::Players, None, &ids(&[10, 11, 12, 30]), &entries);
        // Later: the experimental map gone, Rudnya's evening gone; a new map
        // (3) and a new experimental one (10) offered.
        let later = vec![
            entry(10, 1, 1, 2, false),
            entry(11, 1, 1, 4, false),
            entry(20, 2, 1, 2, false),
            entry(21, 2, 1, 4, false),
            entry(40, 3, 1, 2, false),
            entry(50, 10, 1, 4, true),
        ];
        let form = form_of(&kept, &later);
        assert_eq!(form.tiles_on, [true, true, false, false, true, false]);
        assert_eq!(chosen(&form, &later), [10, 11, 40]);
        // A mode no longer offered is dropped too.
        let only_deathmatch = vec![entry(11, 1, 1, 4, false), entry(21, 2, 1, 4, false)];
        let no_tdm = RoomSettings::of_room(spec(8, 1, 0, 30), PrivateKind::Players, None, &ids(&[10, 12, 20]), &entries);
        assert_eq!(no_tdm.modes_off, [4]);
        let left = vec![entry(10, 1, 1, 2, false), entry(20, 2, 1, 2, false)];
        assert_eq!(form_of(&no_tdm, &left).modes_off, Vec::<u8>::new());
        // Nothing of the choice left: the default pool, the rest kept.
        let form = form_of(&no_tdm, &only_deathmatch);
        assert_eq!(chosen(&form, &only_deathmatch), [11, 21]);
        assert_eq!(form.modes_off, Vec::<u8>::new());
        assert!(form.saved);
    }

    /// The last room was one with bots: the window opens as it, its size and its version with it. The maps and modes its
    /// bots do not play are not left out by its maker: a room of players alone from there has them.
    #[test]
    fn a_room_with_bots_comes_back_as_it_was_made() {
        use survarium::v026g::twist::Pick;
        let mut entries = pool();
        // They play mode 2 everywhere but on the experimental map, and no deathmatch (4).
        for entry in &mut entries {
            entry.bots = entry.mode == 2 && !entry.extra;
        }
        let kind = PrivateKind::WithBots { size: 10, version: Some(Pick::Racket) };
        let kept = RoomSettings::of_room(spec(8, 1, 0, 30), kind, None, &ids(&[10, 12]), &entries);
        assert_eq!((&kept.tiles_off[..], &kept.modes_off[..]), (&[(2, 1)][..], &[][..]));
        let form = super::form(Some(&kept), &entries, &[6, 8, 10], 0);
        assert_eq!((form.saved, form.size, form.kind), (true, 8, kind));
        assert_eq!(chosen(&form, &entries), [10, 11, 12]);
        // 10 a side no longer offered: the nearest.
        let form = super::form(Some(&kept), &entries, &[6, 8], 0);
        assert_eq!(form.kind, PrivateKind::WithBots { size: 8, version: Some(Pick::Racket) });
        // Its bots play none of what it had: every map again.
        for entry in &mut entries {
            entry.bots &= entry.level == 2;
        }
        let form = super::form(Some(&kept), &entries, &[6, 8, 10], 0);
        assert_eq!((form.kind, chosen(&form, &entries)), (kind, vec![10, 11, 12, 20, 21]));
        // No bots now.
        for entry in &mut entries {
            entry.bots = false;
        }
        assert_eq!(super::form(Some(&kept), &entries, &[6, 8, 10], 0).kind, PrivateKind::Players);
    }

    /// The lobby movie's create window opens with every mode and the pool
    /// without the experimental maps while it has no form yet (a first-time
    /// player's form is them), so nothing changes when the form is in. It
    /// asks for the form as the lobby comes up (`RoomsWindow`), not as the
    /// window opens (the owner's of 2026-10-25: no settings applied after
    /// the window is drawn). Its create is one request, which keeps the defaults (no settings of
    /// its own in a private room's window). Its bots are the form's too, the server's first size
    /// with none.
    #[test]
    fn the_movie_opens_with_the_same_defaults_and_has_the_form_before() {
        let create =
            include_str!("../../../../flash/lobby_menu/src/survarium/rooms/RoomsCreate.as");
        let window =
            include_str!("../../../../flash/lobby_menu/src/survarium/rooms/RoomsWindow.as");
        // New room opens from the window's copy; `start` takes the copy, or
        // with none every default.
        let on_new = function(create, "internal function onNew(");
        assert!(on_new.contains("start(win._form);"), "{on_new}");
        let start = function(create, "private function start(form:Object)");
        let (none, copy) = start
            .split_once("return;")
            .expect("start: the defaults, then the copy");
        assert!(none.contains("if (form == null)"), "{start}");
        for line in ["_modesOff = {};", "_makePinText = \"\";", "_botSize = win.botSize();", "defaultPool();"] {
            assert!(none.contains(line), "{line}: {start}");
        }
        for line in [
            "_off = copy(form.off);",
            "_modesOff = copy(form.modesOff);",
            "_makePinText = form.pin;",
            "_botSize = form.botSize;",
            "_version = form.version;",
        ] {
            assert!(copy.contains(line), "{line}: {start}");
        }
        // The window asks; New room never does.
        assert!(window.contains("ask(RoomsWire.SETTINGS, 1);"));
        assert!(!create.contains("RoomsWire.SETTINGS"));
        let on_create = function(create, "private function onCreate(");
        assert!(
            on_create.contains(
                "send(e, kept(typedPin), RoomsWire.createText(typedPin, _botSize != NO_BOTS, _botSize, roomVersion(), picked));"
            ),
            "{on_create}"
        );
    }

    /// The body of the ActionScript function whose declaration starts with
    /// `head`, up to its closing brace at its own indentation.
    fn function<'a>(source: &'a str, head: &str) -> &'a str {
        let start = source.find(head).unwrap_or_else(|| panic!("{head}"));
        let line_start = source[..start].rfind('\n').map_or(0, |at| at + 1);
        let indent = &source[line_start..start];
        let close = format!("\n{indent}}}\n");
        let end = source[start..]
            .find(&close)
            .unwrap_or_else(|| panic!("{head}: its end"));
        &source[start..start + end]
    }
}
