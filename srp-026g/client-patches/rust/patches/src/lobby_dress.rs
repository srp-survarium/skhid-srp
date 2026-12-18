//! Patch 300: the lobby's character draws the view (docs/notes/lobby-dress.md, the design
//! docs/notes/lobby-view.md, section 5). The owner, 2026-12-05: "I expect immediate results when
//! I switch armor"; "visual + pocket swaps happen immediately"; "an item that is not rendered
//! anywhere (medkit, other items) shouldn't affect anything".
//!
//! The stock lobby makes its character's player again for every kit the server sends
//! (setup_profile 0x284B10: a whole player, 0.5 to 2 s), and on_player_ready swaps the players:
//! the idle starts over. Here the character has one owner, [`Stage`], and one transition,
//! [`step`]:
//!
//! - **The target** is what the character is asked to show: the kit the lobby movie shows
//!   (`srp_shown_kit`, the movie's queue: the server's kit with every click still waiting), or the
//!   server's kit while the movie has said nothing of it. Of a kit only what is drawn counts
//!   ([`Look`], [`Hands`]): ammunition, pockets and a second weapon behind the first are not in it.
//! - **The same hands, another look**: its combined skin alone is made (or was kept) and goes on
//!   the player shown at the start of the character's next frame. The player, its animation
//!   player and its idle are never touched.
//! - **Other hands**: a whole player is made, the game's own way, and swapped in when it is still
//!   the one asked for.
//! - **Only the target is ever put on.** A skin that ends when another look is asked is kept, not
//!   shown; a player made for hands no longer asked is let go.
//! - An upgrade window open on the character (`Lent`): the game's own way, untouched.
//!
//! Every player of the character lives on a profile made for it at its birth
//! (`vostok::lobby_dress`: the revision 85 crash).
//!
//! With `SKHID_LOBBY_TIMING=on` the timing of each change is logged (`lobby timing:` lines in
//! srp_patches.log).
#![forbid(unsafe_code)]

use core::sync::atomic::{AtomicU64, Ordering};

use crate::faces;
use crate::vostok::clock::{counter, divide, frequency};
use weapon_kit::{Logical, Slot};

use crate::vostok::lobby_dress::{
    self as engine, ARMOUR, Appearance, Frame, KEEP, MODULES, NEAR, Near, NearModules, PLAYERS, PlayerAheadEnd, PreviewChange, Ready, Records,
    Setup, Sharp, SkinEnd, Target, ViewKit, Worn,
};
use crate::vostok::log::{self, Piece, line};
use crate::vostok::{
    Context, Flow, GameCell, LobbyCall, LobbyDressOnReadyExit, LobbyDressOnSetupExit, LobbyDressOnShownKitExit, Lock,
    NoExit, Reg, Thread, lobby_inventory,
};

/// What the character draws of a kit's armour, and the account's face.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    armour: [Option<Appearance>; ARMOUR],
    face: u8,
}

/// The weapon in the character's hands: slot 7's, else slot 10's (base_player::initialize
/// 0x2DADC6..0x2DAE05; mt_draw draws the held item alone).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hands(Option<Appearance>);

/// All the character draws of a kit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Drawn {
    look: Look,
    hands: Hands,
}

fn drawn(target: &Target) -> Drawn {
    let looks = |at: usize| target.worn.get(at).copied().flatten().map(|worn| worn.looks);
    let mut armour = [None; ARMOUR];
    for (at, place) in armour.iter_mut().enumerate() {
        *place = looks(at);
    }
    Drawn { look: Look { armour, face: target.face }, hands: Hands(looks(ARMOUR).or_else(|| looks(ARMOUR + 1))) }
}

/// A kit by its drawn items: which kit, each armour slot's item id and the held weapon's. What
/// the character's shown copy names (the game's upgrade windows and decal editor read it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Named {
    kit: engine::Kit,
    armour: [Option<u32>; ARMOUR],
    held: Option<u32>,
}

fn named(target: &Target) -> Named {
    let id = |at: usize| target.worn.get(at).copied().flatten().map(|worn| worn.id);
    let mut armour = [None; ARMOUR];
    for (at, place) in armour.iter_mut().enumerate() {
        *place = id(at);
    }
    Named { kit: target.kit, armour, held: id(ARMOUR).or_else(|| id(ARMOUR + 1)) }
}

/// What is on screen, as far as it is known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shown {
    /// No player, or one whose kit could not be read.
    Nothing,
    Player(Drawn),
}

/// The one skin query of ours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cook {
    Idle,
    /// The look asked for.
    Skin(Look),
    /// A look made ahead: the target with the piece `near` on.
    Ahead { look: Look, near: Option<Near> },
}

/// The player query of ours: a player made ahead, beside the character's own query (which a
/// click's player takes, never waiting for one made ahead).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PlayerAhead {
    Idle,
    /// Asked for: the kit it draws, and the weapon near it is made for (None: another kit of the
    /// account).
    Making { made: Target, near: Option<Near> },
}

/// `target` with the piece `near` in its place.
fn with(target: &Target, near: &Near) -> Target {
    let mut target = *target;
    if let Some(place) = target.worn.get_mut(usize::from(near.place)) {
        *place = Some(near.worn);
    }
    target
}

/// Whether looks are made ahead: not from a match's connect (its load needs the memory; the
/// lobby is still shown then, and hidden only when the load is over) until the lobby is back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lobby {
    Open,
    Leaving,
}

/// The upgrade window ("Attachments", patch 32's) on the character, as patch 300 sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Bench {
    Closed,
    Open(Open),
}

/// An open upgrade window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Open {
    /// The window's kit as setup_profile was last asked it, when it could be read.
    asked: Option<Target>,
    call: Call,
    /// The previous frame made no player: patch 45 has drawn the window's weapon at the bench
    /// (it puts it there only at such a frame), so a player may be made ahead now.
    quiet: bool,
    /// The modules the movie told (`srp_near_modules`).
    modules: Option<NearModules>,
    /// Which changes were made ahead (or found kept, or not makeable) for the kit shown.
    tried: Option<Tried>,
}

/// What became of the window's kit last asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Call {
    /// Shown, or given to the game to make.
    Given,
    /// Asked while a player was made: held ([`Action::Hold`]), shown or made once it is in.
    Held,
}

/// The changes made ahead for one kit shown: bit `n` of `done` the change [`Open::alternatives`]
/// gives as its `n`th.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Tried {
    base: Drawn,
    done: u64,
}

impl Open {
    const NEW: Open = Open { asked: None, call: Call::Given, quiet: false, modules: None, tried: None };

    /// Each change a click in the window could make to the kit asked, numbered: the modules told,
    /// put on (the nearest first), then each item the weapon holds, taken off.
    fn changes(&self) -> impl Iterator<Item = (usize, PreviewChange)> + '_ {
        let host = self.modules.map(|modules| modules.host);
        let puts = self.modules.into_iter().flat_map(|modules| modules.modules.into_iter().enumerate());
        let held = self.asked.zip(host).and_then(|(asked, host)| weapon_of(&asked, host)).map(|(_, worn)| worn.looks.upgrades);
        let offs = held
            .and_then(|records| Logical::unpack(records.as_slice()).ok())
            .into_iter()
            .flat_map(|logical| {
                let mut offs = [None; 7];
                for (slot, held) in logical.iter() {
                    if let (Some(room), weapon_kit::Held::Item { id, dict, .. }) = (offs.get_mut(usize::from(slot.byte())), held) {
                        *room = Some(PreviewChange::TakeOff { upgrade: id, dict });
                    }
                }
                offs.into_iter().enumerate().map(|(n, off)| (MODULES + n, off))
            });
        puts.chain(offs).filter_map(|(n, change)| change.map(|change| (n, change)))
    }

    /// A model can be removed without an upgrade record. Keep its reverse
    /// preview warm even with a different part category selected. Number
    /// these after the 24 nearest choices and seven ordinary removals.
    fn alternatives(&self) -> impl Iterator<Item = (usize, Target)> + '_ {
        let base = self.asked.zip(self.modules.map(|m| m.host));
        let models = base.into_iter().flat_map(|(target, host)| {
            weapon_of(&target, host).into_iter().flat_map(move |(place, worn)| {
                crate::weapon_kit::alternate_parts(worn.looks.dict, worn.looks.parts).enumerate().map(move |(n, parts)| {
                    let mut out = target;
                    out.worn[place] = Some(Worn { looks: Appearance { parts, ..worn.looks }, ..worn });
                    (MODULES + 7 + n, out)
                })
            })
        });
        models.chain(self.changes().filter_map(move |(n, change)| {
            let (target, host) = base?;
            changed(&target, host, change).map(|target| (n, target))
        }))
    }
}

/// The place (slot 7's or slot 10's) and the item of weapon `host` in `target`.
fn weapon_of(target: &Target, host: u32) -> Option<(usize, Worn)> {
    [ARMOUR, ARMOUR + 1].into_iter().find_map(|place| {
        let worn = target.worn.get(place).copied().flatten()?;
        (worn.id == host).then_some((place, worn))
    })
}

/// `target` with `change` made to weapon `host`'s records, as patch 48's apply makes it
/// (weapon_kit's `on_preview_apply`: on the logical slots, packed again).
fn changed(target: &Target, host: u32, change: PreviewChange) -> Option<Target> {
    let (place, worn) = weapon_of(target, host)?;
    if let Some(parts) = crate::weapon_kit::part_after(worn.looks.dict, worn.looks.parts, change) {
        let mut out = *target;
        *out.worn.get_mut(place)? = Some(Worn { looks: Appearance { parts, ..worn.looks }, ..worn });
        return Some(out);
    }
    let mut logical = Logical::unpack(worn.looks.upgrades.as_slice()).ok()?;
    match change {
        PreviewChange::Put { upgrade, dict, slot } => logical.put(Slot::from_byte(slot)?, upgrade, dict),
        PreviewChange::TakeOff { upgrade, dict } => logical.take_off(upgrade, dict),
    }
    let upgrades = Records::of(logical.pack().as_slice())?;
    let mut out = *target;
    *out.worn.get_mut(place)? = Some(Worn { looks: Appearance { upgrades, ..worn.looks }, ..worn });
    Some(out)
}

/// A look by a key of all it is made of (each armour piece's kind and upgrade records, the
/// face): what a kept skin is found by. 64 bits of FNV-1a; two looks of an account that share
/// one are not to be met.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LookKey(u64);

impl LookKey {
    fn of(look: &Look) -> LookKey {
        // FNV-1a's 64-bit offset basis and prime, made of 16-bit parts
        const OFFSET: u64 = 0xcbf2 << 48 | 0x9ce4 << 32 | 0x8422 << 16 | 0x2325;
        const PRIME: u64 = 1 << 40 | 0x1b3;
        let mut hash = OFFSET;
        let mut eat = |bytes: &[u8]| {
            for &byte in bytes {
                hash = (hash ^ u64::from(byte)).wrapping_mul(PRIME);
            }
        };
        eat(&[look.face]);
        for piece in &look.armour {
            match piece {
                None => eat(&[0]),
                Some(piece) => {
                    eat(&[1]);
                    eat(&piece.dict.to_le_bytes());
                    let records = piece.upgrades.as_slice();
                    eat(&[records.len() as u8]);
                    for record in records {
                        eat(&record.id.to_le_bytes());
                        eat(&record.dict.to_le_bytes());
                        eat(&record.value.to_le_bytes());
                        eat(&[record.slot]);
                    }
                }
            }
        }
        LookKey(hash)
    }
}

/// `look` with the armour piece `near` in its place (None: `near` is no armour piece).
fn look_with(look: &Look, near: &Near) -> Option<Look> {
    let mut out = *look;
    *out.armour.get_mut(usize::from(near.place))? = Some(near.worn.looks);
    Some(out)
}

/// A look whose skin is kept, and when it was (the oldest makes room).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Kept {
    key: LookKey,
    stamp: u32,
}

/// The lobby's own character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stage {
    shown: Shown,
    cook: Cook,
    /// The newest kit asked for.
    target: Option<Target>,
    /// The kit the movie shows, while it is the one the server's kit is of.
    view: Option<ViewKit>,
    kept: [Option<Kept>; KEEP],
    stamp: u32,
    /// The pieces the player is near, the nearest first: their looks are made ahead.
    near: [Option<Near>; NEAR],
    /// The players made ahead and kept, never shown: what each would draw.
    players: [Option<Drawn>; PLAYERS],
    /// The player made ahead now.
    player_ahead: PlayerAhead,
    /// The account's kits as the server has them: each one not shown is made ahead (a kit switch).
    kits: [Option<Target>; 3],
    /// The upgrade window.
    bench: Bench,
    lobby: Lobby,
    /// The kit the character's shown copy names, when it is known.
    copy: Option<Named>,
    /// The look that could not be made last, and how many times: left after two.
    failed: Option<(Look, u8)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Event {
    /// The movie shows this kit (`target`: with the account's records, when it has them all).
    View { view: ViewKit, target: Option<Target> },
    /// setup_profile with the account's kit; `view`: the movie's view of that kit, now.
    Server { server: Target, view: Option<Target>, kits: [Option<Target>; 3] },
    /// setup_profile for an open upgrade window: its kit; `making`: a player is being made.
    Window { asked: Option<Target>, making: bool },
    /// The window's kit could not be held, or a held kit was given to the game to make: the game
    /// has it.
    Given,
    /// The modules the open window would put on its weapon (the movie's `srp_near_modules`).
    Modules(NearModules),
    /// A change of the window's kit could not be made ahead.
    ChangeNotMade(usize),
    /// The pieces the player is near (the tests'; the game's movie writes them into the stage in
    /// place, `on_shown_kit`: the list is too large for an event).
    #[cfg(test)]
    Near([Option<Near>; NEAR]),
    /// The character's update begins.
    Frame(Frame),
    /// Our skin query ended.
    SkinMade,
    SkinFailed,
    /// A skin was asked for; a kept one was put on; the shown copy was made the target's kit.
    SkinAsked(Look),
    /// A look ahead was asked for, or could not be.
    /// `near`: the piece near it is made for; None, another kit of the account.
    AheadAsked { look: Look, near: Option<Near> },
    AheadNotMade(Near),
    /// A player ahead was asked for (by a query of ours): it draws `made`.
    PlayerAheadAsked { made: Target, near: Option<Near> },
    /// The player ahead was made (it waits to be kept), or not.
    PlayerAheadMade,
    PlayerAheadFailed,
    /// A kit's player could not be asked for ahead: that kit is not made ahead again until the
    /// server sends the kits again.
    KitNotMade(engine::Kit),
    /// The made player was kept at this place, or could not be; a kept one was shown.
    PlayerKept { place: usize, made: Target },
    PlayerShown { place: usize },
    /// The player kept at this place is no longer there (it could not be shown).
    PlayerGone { place: usize },
    Worn { place: usize, target: Target },
    Copied(Target),
    /// A cook or a wear of this look could not be started.
    NotMade(Look),
    /// on_player_ready with a player, made of `made`.
    PlayerMade { lent: bool, shows_player: bool, made: Option<Target> },
    /// on_player_ready for a player let go while it was made.
    PlayerCancelled,
    /// A match is connected to: its load begins, the lobby still shown.
    Leaving,
    /// The lobby menu is hidden (a match entered): its character stays.
    Hidden,
    /// The lobby is shown again, or the match closed before it was entered.
    Back,
    /// The lobby menu unloads (the game's exit).
    Unload,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    CookSkin(Target),
    /// The skin of the target with `near` on is made ahead, to be kept.
    CookAhead { target: Target, near: Option<Near> },
    /// The player of the target with the weapon `near` in its hands is made ahead, to be kept.
    /// `near`: the weapon near it is made for; None, another kit of the account.
    CookPlayerAhead { target: Target, near: Option<Near> },
    /// The made player is kept at this place, not shown.
    KeepPlayer { place: usize, made: Target },
    /// The player kept at this place is shown, the game's swap.
    ShowKept { place: usize, target: Target },
    CookPlayer(Target),
    /// The skin kept at `place` goes on the shown player, whose own skin takes the place.
    Wear { place: usize, target: Target },
    /// The made skin is kept at this place, or let go.
    Keep(Option<usize>),
    /// The shown copy takes the window's kit: the game makes nothing again.
    Mirror,
    /// The window's kit, asked while a player is made, is held until that player is in.
    Hold,
    /// The player kept at this place draws the window's kit asked: shown now.
    ShowAsked { place: usize },
    /// The player kept at this place draws the window's kit held: shown.
    ShowHeld { place: usize },
    /// The window's kit held is given to the game to make.
    CookHeld,
    /// The player shown draws the window's kit held: the shown copy takes it.
    MirrorHeld,
    /// The player of the window's kit with change `change` made (`target`; weapon `host`'s
    /// records then) is made ahead, to be kept.
    CookChange { change: usize, target: Target, host: u32 },
    /// The window closed: every player made ahead is let go.
    ForgetPlayers,
    /// The shown copy takes the target's kit: the shown player already draws it.
    Copy(Target),
    /// The made player is shown, the game's swap.
    Swap,
    /// The made player is let go.
    Drop,
}

impl Stage {
    const NEW: Stage = Stage {
        shown: Shown::Nothing,
        cook: Cook::Idle,
        target: None,
        view: None,
        kept: [None; KEEP],
        stamp: 0,
        near: [None; NEAR],
        players: [None; PLAYERS],
        player_ahead: PlayerAhead::Idle,
        kits: [None; 3],
        bench: Bench::Closed,
        lobby: Lobby::Open,
        copy: None,
        failed: None,
    };

    fn may_try(&self, look: &Look) -> bool {
        !matches!(self.failed, Some((failed, times)) if failed == *look && times >= 2)
    }

    fn fail(&mut self, look: Look) {
        self.failed = Some(match self.failed {
            Some((failed, times)) if failed == look => (look, times.saturating_add(1)),
            _ => (look, 1),
        });
    }

    /// The kept places of the target's looks with each piece near on, the nearest first: the
    /// order the kept skins are parked in (sharp first nearest the pointer).
    fn nearest_kept(&self) -> [Option<usize>; NEAR] {
        let mut order = [None; NEAR];
        if let Some(target) = self.target {
            let look = drawn(&target).look;
            for (room, near) in order.iter_mut().zip(self.near.iter()) {
                *room = near.and_then(|near| look_with(&look, &near)).and_then(|look| self.kept_look(&look));
            }
        }
        order
    }

    /// The place of the kept skin of `look`.
    fn kept_look(&self, look: &Look) -> Option<usize> {
        let key = LookKey::of(look);
        self.kept.iter().position(|kept| kept.is_some_and(|kept| kept.key == key))
    }

    /// The kept place a new skin takes: a free one, else the oldest look the player is not near,
    /// else (`any`) the oldest. None: every place holds a look the player is near.
    fn room(&self, any: bool) -> Option<usize> {
        let free = self.kept.iter().position(Option::is_none);
        let target = self.target.map(|target| drawn(&target).look);
        let age = |kept: &Kept| self.stamp.wrapping_sub(kept.stamp);
        let target_key = target.map(|target| LookKey::of(&target));
        let kits: [Option<LookKey>; 3] = self.kits.map(|kit| kit.map(|kit| LookKey::of(&drawn(&kit).look)));
        let kit = |key: LookKey| kits.contains(&Some(key));
        // the looks of the target with each piece near on, once
        let mut near_keys = [None; NEAR];
        if let Some(target) = target {
            for (room, near) in near_keys.iter_mut().zip(self.near.iter()) {
                *room = near.and_then(|near| look_with(&target, &near)).map(|look| LookKey::of(&look));
            }
        }
        let oldest = |far: bool| {
            let places = self.kept.iter().enumerate().filter_map(|(place, kept)| kept.map(|kept| (place, kept)));
            places
                .filter(|(_, kept)| !far || !(target_key == Some(kept.key) || near_keys.contains(&Some(kept.key)) || kit(kept.key)))
                .max_by_key(|(_, kept)| age(kept))
                .map(|(place, _)| place)
        };
        free.or_else(|| oldest(true)).or_else(|| if any { oldest(false) } else { None })
    }

    /// What is made ahead next: the account's other kits, then the pieces near, nearest the
    /// pointer first. An armour piece whose look is neither shown nor kept: its skin,
    /// while no skin cook runs and a kept place can take it. A first weapon that is not the one
    /// held, or a kit not shown, whose player is not kept: its player, while the game makes none
    /// and a place can take it.
    fn ahead(&self, target: &Target, shown: &Drawn, making_player: bool) -> Option<Action> {
        if self.lobby == Lobby::Leaving {
            return None;
        }
        let mut near = self.near.iter().flatten();
        let skin_room = self.cook == Cook::Idle && self.room(false).is_some();
        let piece = |near: &Near| {
            let ahead = with(target, near);
            let want = drawn(&ahead);
            if want.hands != shown.hands {
                (self.players_quiet(making_player) && self.kept_player(&want).is_none() && self.player_room(&want.hands).is_some())
                    .then_some(Action::CookPlayerAhead { target: ahead, near: Some(*near) })
            } else {
                (skin_room && want.look != shown.look && self.may_try(&want.look) && self.kept_look(&want.look).is_none())
                    .then_some(Action::CookAhead { target: ahead, near: Some(*near) })
            }
        };
        // a kit with the weapon shown: its look's skin (worn at the switch, the idle untouched); one
        // with another weapon: its player
        let kit = |kit: &Target| {
            let want = drawn(kit);
            if want.hands == shown.hands {
                (skin_room && want.look != shown.look && self.may_try(&want.look) && self.kept_look(&want.look).is_none())
                    .then_some(Action::CookAhead { target: *kit, near: None })
            } else {
                (self.players_quiet(making_player) && self.kept_player(&want).is_none() && self.kit_room().is_some())
                    .then_some(Action::CookPlayerAhead { target: *kit, near: None })
            }
        };
        let others = self.kits.iter().flatten().filter(|kit| kit.kit != target.kit);
        others.clone().find_map(kit).or_else(|| near.find_map(piece))
    }

    /// No player is made now, the click's nor one ahead: one ahead may be asked for.
    fn players_quiet(&self, making_player: bool) -> bool {
        !making_player && self.player_ahead == PlayerAhead::Idle
    }

    /// The hands the player made ahead now draws.
    fn ahead_hands(&self) -> Option<Hands> {
        match self.player_ahead {
            PlayerAhead::Making { made, .. } => Some(drawn(&made).hands),
            PlayerAhead::Idle => None,
        }
    }

    /// Where a made player not shown is kept: a place made ahead takes (`kit`: it draws a kit of
    /// the account), or, when it draws the hands now asked for, any place (it is shown at the
    /// next frame). None: it is let go.
    fn keep_made(&self, made: &Target) -> Option<Action> {
        let Shown::Player(shown) = self.shown else { return None };
        let made_drawn = drawn(made);
        if made_drawn == shown {
            return None;
        }
        let free = self.players.iter().position(Option::is_none);
        if self.bench != Bench::Closed {
            // the window's players made ahead are kept: one of the lobby's takes a free place
            return free.map(|place| Action::KeepPlayer { place, made: *made });
        }
        let kit = |kept: &Drawn| self.kits.iter().flatten().any(|kit| drawn(kit) == *kept);
        let room = if kit(&made_drawn) { self.kit_room() } else { self.player_room(&made_drawn.hands) };
        // the hands now asked for: shown at the next frame, in the place of the farthest weapon
        // that draws no kit, else any
        let asked = self.target.is_some_and(|target| drawn(&target).hands == made_drawn.hands);
        let farthest = || {
            let places = self.players.iter().enumerate().filter_map(|(place, kept)| kept.map(|kept| (place, kept)));
            places
                .filter(|(_, kept)| !kit(kept))
                .max_by_key(|(_, kept)| self.rank(&kept.hands).unwrap_or(usize::MAX))
                .map(|(place, _)| place)
                .or(Some(0))
        };
        let place = room.or_else(|| if asked { farthest() } else { None })?;
        Some(Action::KeepPlayer { place, made: *made })
    }

    /// The place of a kept player that draws `want`.
    fn kept_player(&self, want: &Drawn) -> Option<usize> {
        self.players.iter().position(|kept| *kept == Some(*want))
    }

    /// The place a kit's player made ahead takes: a free one, else one that draws no kit of the
    /// account and not the weapon nearest the pointer (a kit switch comes before the list's
    /// other weapons).
    fn kit_room(&self) -> Option<usize> {
        let pointed = self.near.iter().flatten().next().filter(|near| usize::from(near.place) == ARMOUR);
        let kit = |kept: &Drawn| self.kits.iter().flatten().any(|kit| drawn(kit) == *kept);
        let free = self.players.iter().position(Option::is_none);
        free.or_else(|| {
            self.players.iter().position(|kept| {
                kept.is_some_and(|kept| !kit(&kept) && pointed.is_none_or(|near| kept.hands.0 != Some(near.worn.looks)))
            })
        })
    }

    /// How near the pointer the weapon `hands` holds is: its place in the list of the pieces near
    /// (None: not near).
    fn rank(&self, hands: &Hands) -> Option<usize> {
        self.near.iter().flatten().position(|near| usize::from(near.place) == ARMOUR && hands.0 == Some(near.worn.looks))
    }

    /// The place the player of the weapon `hands` takes: a free one, else, of those that draw no
    /// kit of the account, the one whose weapon is farthest from the pointer (no longer near
    /// first) when it is farther than `hands`'s. So the players kept are those of the weapons
    /// nearest the pointer, whatever the length of the list.
    fn player_room(&self, hands: &Hands) -> Option<usize> {
        let kit = |kept: &Drawn| self.kits.iter().flatten().any(|kit| drawn(kit) == *kept);
        let far = |rank: Option<usize>| rank.unwrap_or(usize::MAX);
        let mine = far(self.rank(hands));
        let free = self.players.iter().position(Option::is_none);
        free.or_else(|| {
            let places = self.players.iter().enumerate().filter_map(|(place, kept)| kept.map(|kept| (place, kept)));
            places
                .filter(|(_, kept)| !kit(kept))
                .map(|(place, kept)| (place, far(self.rank(&kept.hands))))
                .filter(|&(_, rank)| rank > mine)
                .max_by_key(|&(_, rank)| rank)
                .map(|(place, _)| place)
        })
    }

    /// The open window, or a new one.
    fn open(&self) -> Open {
        match self.bench {
            Bench::Open(open) => open,
            Bench::Closed => Open::NEW,
        }
    }

    /// The place a player made ahead in the window takes: a free one, else one whose player draws
    /// no change the window could make now.
    fn bench_room(&self) -> Option<usize> {
        let open = self.open();
        let useful = |kept: &Drawn| open.alternatives().any(|(_, target)| drawn(&target) == *kept);
        self.players.iter().position(Option::is_none).or_else(|| self.players.iter().position(|kept| kept.is_some_and(|kept| !useful(&kept))))
    }

    /// A frame with the upgrade window open: a kit held while a player was made is shown or
    /// made once it is in; else, at a frame after one that made no player (the window's weapon
    /// at the bench), the next change of the window's kit whose player is neither shown nor kept
    /// is made ahead, the module nearest first, one at a time.
    fn bench_frame(&mut self, frame: Frame) -> Option<Action> {
        let mut open = self.open();
        let quiet = open.quiet;
        open.quiet = !frame.making_player;
        self.bench = Bench::Open(open);
        let (Some(asked), Shown::Player(shown)) = (open.asked, self.shown) else { return None };
        if frame.making_player {
            return None;
        }
        let want = drawn(&asked);
        if open.call == Call::Held {
            return Some(match self.kept_player(&want) {
                _ if want == shown => Action::MirrorHeld,
                Some(place) => Action::ShowHeld { place },
                None => Action::CookHeld,
            });
        }
        if !quiet || want != shown || self.lobby == Lobby::Leaving {
            return None;
        }
        let mut tried = open.tried.filter(|tried| tried.base == shown).unwrap_or(Tried { base: shown, done: 0 });
        let mut next = None;
        for (n, target) in open.alternatives() {
            if tried.done & (1 << n) != 0 {
                continue;
            }
            let look = drawn(&target);
            if look != shown && self.kept_player(&look).is_none() {
                next = Some((n, target));
                break;
            }
            // nothing to make: the same kit, kept already, or a change that cannot be made
            tried.done |= 1 << n;
        }
        let action = match (next, open.modules) {
            (Some((change, target)), Some(modules)) if self.bench_room().is_some() => {
                tried.done |= 1 << change;
                Some(Action::CookChange { change, target, host: modules.host })
            }
            _ => None,
        };
        open.tried = Some(tried);
        self.bench = Bench::Open(open);
        action
    }

    fn forget_near(&mut self, piece: &Near) {
        for near in self.near.iter_mut().filter(|near| **near == Some(*piece)) {
            *near = None;
        }
    }

    fn keep_at(&mut self, place: usize, look: Look) {
        self.stamp = self.stamp.wrapping_add(1);
        if let Some(room) = self.kept.get_mut(place) {
            *room = Some(Kept { key: LookKey::of(&look), stamp: self.stamp });
        }
    }
}

/// The one transition of the character: `stage` after `event`, and what is to be done for it.
/// In place: the looks kept and the pieces near make the state too large to copy at every event.
fn step(stage: &mut Stage, event: Event) -> Option<Action> {
    match event {
        Event::View { view, target } => {
            stage.view = Some(view);
            if target.is_some() {
                stage.target = target;
            }
            None
        }
        Event::Server { server, view, kits } => {
            if stage.view.is_some_and(|shown| shown.kit != server.kit) {
                stage.view = None;
            }
            stage.kits = kits;
            stage.target = Some(view.unwrap_or(server));
            None
        }
        Event::Window { asked, making } => {
            let mut open = stage.open();
            open.asked = asked;
            open.call = Call::Given;
            let kept = asked.and_then(|asked| stage.kept_player(&drawn(&asked)));
            let action = match (asked, stage.shown) {
                (Some(asked), Shown::Player(shown)) if drawn(&asked) == shown => {
                    stage.copy = Some(named(&asked));
                    Some(Action::Mirror)
                }
                (Some(_), _) if making => {
                    open.call = Call::Held;
                    Some(Action::Hold)
                }
                (Some(_), Shown::Player(_)) => kept.map(|place| Action::ShowAsked { place }),
                _ => None,
            };
            stage.bench = Bench::Open(open);
            action
        }
        Event::Given => {
            if let Bench::Open(open) = &mut stage.bench {
                open.call = Call::Given;
            }
            None
        }
        Event::Modules(modules) => {
            let mut open = stage.open();
            open.modules = Some(modules);
            open.tried = None;
            stage.bench = Bench::Open(open);
            None
        }
        Event::ChangeNotMade(change) => {
            if let Bench::Open(Open { tried: Some(tried), .. }) = &mut stage.bench {
                tried.done |= 1 << change;
            }
            None
        }
        #[cfg(test)]
        Event::Near(near) => {
            stage.near = near;
            None
        }
        Event::Frame(frame) => {
            if !frame.shows_player {
                stage.shown = Shown::Nothing;
                stage.copy = None;
            }
            if frame.lent {
                return stage.bench_frame(frame);
            }
            if stage.bench != Bench::Closed {
                // the window closed: what was made ahead for it draws its kit
                stage.bench = Bench::Closed;
                stage.players = [None; PLAYERS];
                return Some(Action::ForgetPlayers);
            }
            match stage.target {
                Some(target) => {
                    let want = drawn(&target);
                    match stage.shown {
                        Shown::Player(shown) if shown.hands == want.hands => {
                            let kept = stage.kept_look(&want.look);
                            match kept {
                                _ if shown.look == want.look && stage.copy == Some(named(&target)) => {
                                    stage.ahead(&target, &shown, frame.making_player)
                                }
                                _ if shown.look == want.look => stage.may_try(&want.look).then_some(Action::Copy(target)),
                                Some(place) if stage.may_try(&want.look) => Some(Action::Wear { place, target }),
                                // a player kept that draws it (another kit with the same weapon)
                                None if !frame.making_player && stage.kept_player(&want).is_some() => {
                                    stage.kept_player(&want).map(|place| Action::ShowKept { place, target })
                                }
                                None if stage.cook == Cook::Idle && stage.may_try(&want.look) => Some(Action::CookSkin(target)),
                                _ => None,
                            }
                        }
                        // other hands: a player kept for them is shown now (its look, if another,
                        // follows as a skin), else one is made
                        _ if !frame.making_player => {
                            let exact = stage.players.iter().position(|kept| *kept == Some(want));
                            let hands = || stage.players.iter().position(|kept| kept.is_some_and(|kept| kept.hands == want.hands));
                            match exact.or_else(hands) {
                                Some(place) if matches!(stage.shown, Shown::Player(_)) => Some(Action::ShowKept { place, target }),
                                // the player made ahead now has these hands: shown when it is in
                                _ if stage.ahead_hands() == Some(want.hands) => None,
                                _ => stage.may_try(&want.look).then_some(Action::CookPlayer(target)),
                            }
                        }
                        _ => None,
                    }
                }
                _ => None,
            }
        }
        Event::SkinAsked(look) => {
            stage.cook = Cook::Skin(look);
            None
        }
        Event::AheadAsked { look, near } => {
            stage.cook = Cook::Ahead { look, near };
            None
        }
        Event::AheadNotMade(near) => {
            stage.forget_near(&near);
            None
        }
        Event::KitNotMade(kit) => {
            for room in stage.kits.iter_mut().filter(|room| room.is_some_and(|room| room.kit == kit)) {
                *room = None;
            }
            None
        }
        Event::SkinMade => match stage.cook {
            Cook::Skin(look) | Cook::Ahead { look, .. } => {
                // a look asked for takes any place; one made ahead never a look the player is near
                let place = stage.room(matches!(stage.cook, Cook::Skin(_)));
                stage.cook = Cook::Idle;
                if let Some(place) = place {
                    stage.keep_at(place, look);
                }
                Some(Action::Keep(place))
            }
            Cook::Idle => Some(Action::Keep(None)),
        },
        Event::SkinFailed => {
            match stage.cook {
                Cook::Skin(look) => stage.fail(look),
                // a piece whose look cannot be made is no longer made ahead
                Cook::Ahead { near: Some(near), .. } => stage.forget_near(&near),
                Cook::Ahead { look, near: None } => stage.fail(look),
                Cook::Idle => {}
            }
            stage.cook = Cook::Idle;
            None
        }
        Event::Worn { place, target } => {
            let now = drawn(&target);
            match stage.shown {
                Shown::Player(before) => stage.keep_at(place, before.look),
                Shown::Nothing => {
                    if let Some(room) = stage.kept.get_mut(place) {
                        *room = None;
                    }
                }
            }
            stage.shown = Shown::Player(now);
            stage.copy = Some(named(&target));
            None
        }
        Event::Copied(target) => {
            stage.copy = Some(named(&target));
            None
        }
        Event::NotMade(look) => {
            stage.fail(look);
            None
        }
        Event::PlayerMade { lent, shows_player, made } => {
            let drawn_made = made.map(|made| drawn(&made));
            // a player is shown only for hands the shown one does not have: the same hands take a skin
            // in a window, the window's kit asked last (a player made ahead of a change is not)
            let window = match stage.bench {
                Bench::Open(Open { asked: Some(asked), .. }) if lent => Some(drawn(&asked)),
                _ => None,
            };
            let wanted = match (stage.shown, stage.target, drawn_made) {
                _ if !shows_player => true,
                (_, _, Some(made)) if window.is_some() => window == Some(made),
                _ if lent => true,
                (Shown::Nothing, ..) | (_, None, _) | (.., None) => true,
                (Shown::Player(shown), Some(target), Some(made)) => {
                    let want = drawn(&target).hands;
                    shown.hands != want && made.hands == want
                }
            };
            if wanted {
                stage.shown = drawn_made.map_or(Shown::Nothing, Shown::Player);
                stage.copy = made.map(|made| named(&made));
                Some(Action::Swap)
            } else if lent {
                // made ahead of a change in the window: kept, to be shown at that click
                match (made, stage.shown, stage.bench_room()) {
                    (Some(made), Shown::Player(shown), Some(place)) if drawn(&made) != shown => {
                        Some(Action::KeepPlayer { place, made })
                    }
                    _ => Some(Action::Drop),
                }
            } else {
                // a player not asked for now, other than the shown one: kept, to be shown at a
                // click on its weapon or a switch to its kit
                Some(made.and_then(|made| stage.keep_made(&made)).unwrap_or(Action::Drop))
            }
        }
        Event::PlayerAheadAsked { made, near } => {
            stage.player_ahead = PlayerAhead::Making { made, near };
            None
        }
        Event::PlayerAheadMade => match stage.player_ahead {
            PlayerAhead::Making { made, .. } => {
                stage.player_ahead = PlayerAhead::Idle;
                Some(stage.keep_made(&made).unwrap_or(Action::Drop))
            }
            PlayerAhead::Idle => Some(Action::Drop),
        },
        Event::PlayerAheadFailed => {
            match stage.player_ahead {
                // a weapon whose player cannot be made is no longer made ahead
                PlayerAhead::Making { near: Some(near), .. } => stage.forget_near(&near),
                PlayerAhead::Making { made, near: None } => {
                    for room in stage.kits.iter_mut().filter(|room| room.is_some_and(|room| room.kit == made.kit)) {
                        *room = None;
                    }
                }
                PlayerAhead::Idle => {}
            }
            stage.player_ahead = PlayerAhead::Idle;
            None
        }
        Event::PlayerKept { place, made } => {
            if let Some(room) = stage.players.get_mut(place) {
                *room = Some(drawn(&made));
            }
            None
        }
        Event::PlayerShown { place } => {
            if let Some(kept) = stage.players.get_mut(place).and_then(Option::take) {
                stage.shown = Shown::Player(kept);
                // the shown copy names the kept player's kit: said again at the next frame
                stage.copy = None;
            }
            None
        }
        Event::PlayerGone { place } => {
            if let Some(room) = stage.players.get_mut(place) {
                *room = None;
            }
            None
        }
        Event::PlayerCancelled => {
            stage.shown = Shown::Nothing;
            stage.copy = None;
            None
        }
        Event::Leaving | Event::Hidden => {
            stage.kept = [None; KEEP];
            stage.player_ahead = PlayerAhead::Idle;
            stage.players = [None; PLAYERS];
            if let Bench::Open(open) = &mut stage.bench {
                // the held kit goes with the players (`engine::leaving`)
                open.tried = None;
                open.call = Call::Given;
            }
            stage.cook = Cook::Idle;
            stage.lobby = Lobby::Leaving;
            None
        }
        Event::Back => {
            stage.lobby = Lobby::Open;
            None
        }
        Event::Unload => {
            *stage = Stage::NEW;
            None
        }
    }
}

static STAGE: Lock<Stage> = Lock::new(Stage::NEW);

/// `event` taken into the character's state: what is to be done for it.
fn take(thread: &Thread, event: Event) -> Option<Action> {
    STAGE.with(thread, |stage| step(stage, event))
}

/// `event` (a kit shown or sent) taken: the timing says when what the character is to draw
/// changed by it, and how (`what`).
fn retarget(thread: &Thread, event: Event, what: &str) {
    let asked = || STAGE.with(thread, |stage| stage.target.map(|target| drawn(&target)));
    let before = asked();
    take(thread, event);
    let after = asked();
    if before != after {
        let hands = before.map(|drawn| drawn.hands) != after.map(|drawn| drawn.hands);
        timing(thread, |t| t.said2(what, if hands { ": other hands asked for" } else { ": another look asked for" }));
    }
}

/// The lobby movie's methods: the kit its paper doll shows, and the pieces the player is near.
const METHOD: &[u8] = b"srp_shown_kit";
const NEAR_METHOD: &[u8] = b"srp_near_items";
const MODULES_METHOD: &[u8] = b"srp_near_modules";
/// The upgrade window's own calls (the game's handlers): a click, for the timing.
const WINDOW_CLICKS: [&[u8]; 2] = [b"relocate_upgrade_item", b"drop_upgrade_item"];

/// How looks are made ahead of a click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ahead {
    /// None is.
    Off,
    /// Made and kept out of the scene: its textures stay as small as they were loaded.
    Out,
    /// Made, kept and parked in the scene unseen, its textures streamed to this size.
    Parked(Sharp),
}

/// Looks are made ahead and parked at full size, unless `SKHID_LOBBY_AHEAD` says otherwise (the
/// bench's: off, out, full, half, quarter), read once at the start.
static AHEAD: GameCell<Ahead> = GameCell::new(Ahead::Parked(Sharp::Full));

fn ahead_asked(thread: &Thread) -> Option<Ahead> {
    let mut room = [0u8; 16];
    let len = crate::vostok::renderer::get_environment(thread, c"SKHID_LOBBY_AHEAD", &mut room);
    match room.get(..len)? {
        b"off" => Some(Ahead::Off),
        b"out" => Some(Ahead::Out),
        b"full" => Some(Ahead::Parked(Sharp::Full)),
        b"half" => Some(Ahead::Parked(Sharp::Half)),
        b"quarter" => Some(Ahead::Parked(Sharp::Quarter)),
        _ => None,
    }
}

/// lobby_menu::scaleform_callback's start: `srp_shown_kit` is the character's view, and
/// `srp_near_items` the pieces whose looks are made ahead.
pub fn on_shown_kit(ctx: &mut Context<'_>) -> Flow<LobbyDressOnShownKitExit> {
    {
        let Some(call) = LobbyCall::at(ctx) else { return Flow::Continue };
        let thread = call.thread();
        match call.method().to_bytes() {
            METHOD => match engine::viewed(&call, faces::own_face(thread)) {
                Some(viewed) => {
                    // another kit shown: a kit switch, a click for the timing
                    if STAGE.with(thread, |stage| stage.view.is_some_and(|view| view.kit != viewed.view.kit)) {
                        timing(thread, |t| t.click(thread));
                    }
                    retarget(thread, Event::View { view: viewed.view, target: viewed.target }, "the movie's kit")
                }
                None => log::refusal(thread, &[Piece::Text("lobby dress: srp_shown_kit not read (its kit or a slot)")]),
            },
            NEAR_METHOD if AHEAD.get(thread) == Ahead::Off => {}
            NEAR_METHOD => {
                if !STAGE.with(thread, |stage| engine::near_into(&call, &mut stage.near)) {
                    log::refusal(thread, &[Piece::Text("lobby dress: srp_near_items not read (a slot)")]);
                }
            }
            MODULES_METHOD => match engine::near_modules(&call) {
                Some(modules) if AHEAD.get(thread) != Ahead::Off => {
                    take(thread, Event::Modules(modules));
                }
                Some(_) => {}
                None => log::refusal(thread, &[Piece::Text("lobby dress: srp_near_modules not read (its weapon or a slot)")]),
            },
            method => {
                if WINDOW_CLICKS.contains(&method) {
                    timing(thread, |t| t.click(thread));
                }
                return Flow::Continue;
            }
        }
    }
    // the menu's own handlers answer al 1, handled (GFx's caller drops it)
    ctx.set_reg(Reg::Eax, 1);
    Flow::Exit(LobbyDressOnShownKitExit::Done)
}

/// setup_profile before it writes anything: the account's kit is the character's target and
/// makes no player here, but the first (no player shown, none being made: the game's own call
/// makes it, as early as it always did); a window's kit and our own call go on.
pub fn on_setup(ctx: &mut Context<'_>) -> Flow<LobbyDressOnSetupExit> {
    let thread = ctx.thread();
    let view = STAGE.with(thread, |stage| stage.view);
    match engine::setup(ctx, view.as_ref(), faces::own_face(thread)) {
        None | Some(Setup::Ours) => Flow::Continue,
        Some(Setup::Lent { asked, making, window }) => match take(thread, Event::Window { asked, making }) {
            // what is asked is shown: with a player being made, the game would make it after that
            // one (its early return waits for none), so nothing more is done
            Some(Action::Mirror) if window.mirror() && making => Flow::Exit(LobbyDressOnSetupExit::Skipped),
            Some(Action::Hold) if window.hold() => {
                timing(thread, |t| t.said("the window's kit held: a player is being made"));
                Flow::Exit(LobbyDressOnSetupExit::Skipped)
            }
            Some(Action::Hold) => {
                take(thread, Event::Given);
                Flow::Continue
            }
            Some(Action::ShowAsked { place }) => match window.show_kept(place) {
                Ok(()) => {
                    take(thread, Event::PlayerShown { place });
                    Flow::Exit(LobbyDressOnSetupExit::Skipped)
                }
                Err(why) => {
                    take(thread, Event::PlayerGone { place });
                    line(&[Piece::Text("lobby dress: a kept player not shown: "), Piece::Text(reason(why))]);
                    Flow::Continue
                }
            },
            _ => Flow::Continue,
        },
        Some(Setup::Server { server, view, first, kits }) => {
            retarget(thread, Event::Server { server, view, kits }, "the server's kit");
            if first { Flow::Continue } else { Flow::Exit(LobbyDressOnSetupExit::Skipped) }
        }
    }
}

/// setup_profile asked for a player.
pub fn on_query(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if engine::queried(ctx) {
        let thread = ctx.thread();
        timing(thread, |t| t.player_asked(thread));
    }
    Flow::Continue
}

/// on_player_ready's start: the made player is shown (on a profile of its own) or let go.
pub fn on_ready(ctx: &mut Context<'_>) -> Flow<LobbyDressOnReadyExit> {
    let thread = ctx.thread();
    match engine::ready(ctx, faces::own_face(thread)) {
        None => Flow::Continue,
        Some(Ready::Cancelled) => {
            take(thread, Event::PlayerCancelled);
            Flow::Continue
        }
        Some(Ready::Kept) => {
            timing(thread, |t| t.shown(thread, "a player made ahead shown"));
            Flow::Continue
        }
        Some(Ready::Made { lent, shows_player, made, player }) => {
            match take(thread, Event::PlayerMade { lent, shows_player, made }) {
                Some(Action::Drop) => {
                    player.let_go();
                    timing(thread, |t| t.said("a made player let go: its hands are no longer asked for"));
                    return Flow::Exit(LobbyDressOnReadyExit::Dropped);
                }
                Some(Action::KeepPlayer { place, made }) => {
                    if player.keep(place) {
                        take(thread, Event::PlayerKept { place, made });
                        timing(thread, |t| {
                            t.player_made(thread);
                            memory_line(thread, "at a player kept", true);
                        });
                        AFTER_MODEL.store(0, Ordering::Release);
                    }
                    return Flow::Exit(LobbyDressOnReadyExit::Dropped);
                }
                _ => {}
            }
            if !player.own(lent) {
                line(&[Piece::Text("lobby dress: no profile for a player (it stays on the character's)")]);
            }
            timing(thread, |t| {
                t.player_made(thread);
                t.shown(thread, "the players swapped");
            });
            AFTER_MODEL.store(0, Ordering::Release);
            Flow::Continue
        }
    }
}

/// lobby_character::update's start, the lobby's own character's: a frame. A skin of ours that
/// ended is kept; then what the target needs is done: a kept skin put on, a skin or a player
/// asked for.
pub fn on_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some((frame, character)) = engine::frame(ctx) else { return Flow::Continue };
    match engine::skin_end(thread) {
        Some(SkinEnd::Made(at)) => {
            if let Some(Action::Keep(place)) = take(thread, Event::SkinMade) {
                engine::keep(thread, place);
            }
            timing(thread, |t| t.skin_made(thread, at));
        }
        Some(SkinEnd::Failed) => {
            take(thread, Event::SkinFailed);
            line(&[Piece::Text("lobby dress: a skin was not made")]);
        }
        None => {}
    }
    match engine::ahead_player_end(thread) {
        Some(PlayerAheadEnd::Made(tenths)) => {
            let kept = match take(thread, Event::PlayerAheadMade) {
                Some(Action::KeepPlayer { place, made }) => {
                    engine::keep_ahead_player(thread, Some(place));
                    take(thread, Event::PlayerKept { place, made });
                    true
                }
                _ => {
                    engine::keep_ahead_player(thread, None);
                    false
                }
            };
            timing(thread, |_| {
                timed(if kept { "a player ahead made and kept" } else { "a player ahead made and let go" }, tenths, " after it was asked for");
                memory_line(thread, "at a player kept", kept);
            });
        }
        Some(PlayerAheadEnd::Failed) => {
            take(thread, Event::PlayerAheadFailed);
            line(&[Piece::Text("lobby dress: a player ahead was not made")]);
        }
        None => {}
    }
    // Finish any outstanding preparations above, but leave the sweep's
    // deliberately empty scene alone when it has released the lobby player.
    if crate::camera_sweep::empty_scene(thread) {
        return Flow::Continue;
    }
    let done = match take(thread, Event::Frame(frame)) {
        Some(Action::Wear { place, target }) => Some(match character.wear(place, &target) {
            Ok(seen) => {
                timing(thread, |t| {
                    t.shown(thread, "its skin put on the player shown");
                    line(&[
                        Piece::Text("lobby timing: the renderer last saw that skin at its frame "), Piece::Dec(seen.on),
                        Piece::Text(", the one taken off at "), Piece::Dec(seen.off),
                    ]);
                });
                Ok(Event::Worn { place, target })
            }
            Err(why) => Err((target, why)),
        }),
        Some(Action::CookSkin(target)) => Some(match character.cook_skin(&target) {
            Ok(()) => {
                timing(thread, |t| t.asked(thread, "a skin asked for"));
                Ok(Event::SkinAsked(drawn(&target).look))
            }
            Err(why) => Err((target, why)),
        }),
        Some(Action::CookAhead { target, near }) => {
            match character.cook_skin(&target) {
                Ok(()) => {
                    take(thread, Event::AheadAsked { look: drawn(&target).look, near });
                    timing(thread, |t| t.ahead(thread));
                }
                Err(why) => {
                    take(thread, near.map_or(Event::KitNotMade(target.kit), Event::AheadNotMade));
                    line(&[Piece::Text("lobby dress: not made ahead: "), Piece::Text(reason(why))]);
                }
            }
            None
        }
        Some(Action::CookPlayerAhead { target, near }) => {
            match character.cook_player_ahead(&target) {
                Ok(()) => {
                    take(thread, Event::PlayerAheadAsked { made: target, near });
                    timing(thread, |t| t.said(if near.is_some() { "a player ahead asked for" } else { "a kit's player ahead asked for" }));
                }
                Err(why) => {
                    take(thread, near.map_or(Event::KitNotMade(target.kit), Event::AheadNotMade));
                    line(&[Piece::Text("lobby dress: not made ahead: "), Piece::Text(reason(why))]);
                }
            }
            None
        }
        Some(Action::ShowKept { place, target }) => match character.show_kept(place, target.kit) {
            Ok(()) => Some(Ok(Event::PlayerShown { place })),
            Err(why) => {
                // the place is empty now or the game makes a player: a player is made instead
                take(thread, Event::PlayerGone { place });
                Some(Err((target, why)))
            }
        },
        Some(Action::CookChange { change, target, host }) => {
            let item = weapon_of(&target, host).map(|(_, worn)| worn.looks);
            match item.ok_or(engine::NotMade::NoItem).and_then(|looks| character.cook_module(target.kit, host, &looks)) {
                Ok(()) => timing(thread, |t| t.said("a player of a change in the window asked for")),
                Err(why) => {
                    take(thread, Event::ChangeNotMade(change));
                    line(&[Piece::Text("lobby dress: a change in the window not made ahead: "), Piece::Text(reason(why))]);
                }
            }
            None
        }
        Some(Action::ShowHeld { place }) => {
            match character.show_held(place) {
                Ok(()) => {
                    take(thread, Event::PlayerShown { place });
                    take(thread, Event::Given);
                }
                Err(why) => {
                    take(thread, Event::PlayerGone { place });
                    line(&[Piece::Text("lobby dress: a kept player not shown: "), Piece::Text(reason(why))]);
                }
            }
            None
        }
        Some(Action::CookHeld) => {
            if let Err(why) = character.cook_held() {
                line(&[Piece::Text("lobby dress: the window's kit not made: "), Piece::Text(reason(why))]);
            }
            take(thread, Event::Given);
            None
        }
        Some(Action::MirrorHeld) => {
            if let Err(why) = character.mirror_held() {
                line(&[Piece::Text("lobby dress: the window's kit not copied: "), Piece::Text(reason(why))]);
            }
            take(thread, Event::Given);
            None
        }
        Some(Action::ForgetPlayers) => {
            engine::forget_players(thread);
            timing(thread, |t| t.said("the window closed: the players made ahead let go"));
            None
        }
        Some(Action::CookPlayer(target)) => character.cook_player(&target).err().map(|why| Err((target, why))),
        Some(Action::Copy(target)) => Some(character.mirror(&target).map(|()| Event::Copied(target)).map_err(|why| (target, why))),
        _ => None,
    };
    match done {
        Some(Ok(event)) => {
            take(thread, event);
        }
        Some(Err((target, why))) => {
            take(thread, Event::NotMade(drawn(&target).look));
            line(&[Piece::Text("lobby dress: not made: "), Piece::Text(reason(why))]);
        }
        None => {}
    }
    // a kept look that was never drawn (one put on in this frame is no longer kept) waits in the
    // scene, unseen, where its textures are streamed as the shown player's are: one a frame
    if let Ahead::Parked(sharp) = AHEAD.get(thread)
        && STAGE.with(thread, |stage| stage.lobby) == Lobby::Open
    {
        // the lobby's own texture slots may be made for them (let go at a match's connect)
        crate::texture_pool::set_lobby(crate::texture_pool::Lobby::Grow);
        let nearest = STAGE.with(thread, |stage| stage.nearest_kept());
        character.park_fresh(sharp, &nearest);
    }
    timing(thread, |t| t.frame(thread));
    Flow::Continue
}

fn reason(why: engine::NotMade) -> &'static str {
    match why {
        engine::NotMade::NoLobby => "no lobby, player or scene",
        engine::NotMade::NoItem => "an item the account does not have",
        engine::NotMade::Full => "the profile's items are full",
        engine::NotMade::NoMemory => "no memory",
        engine::NotMade::NoQuery => "no query",
        engine::NotMade::NotOwn => "the shown player is on the character's own copy",
    }
}

/// The lobby menu's unload, after the game let the character's player go: nothing is kept.
pub fn on_unload(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if engine::unload(ctx) {
        let thread = ctx.thread();
        take(thread, Event::Unload);
        timing(thread, |t| t.said("the lobby menu unloaded: its player went, nothing is kept"));
    }
    Flow::Continue
}

/// A match is connected to (`unplayed.connect`, after patch 120's): its load begins while the
/// lobby is still shown. The kept looks are let go now, before the map is loaded, and none is
/// made until the lobby is back.
pub fn on_match_connect(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if TIMING.get(thread).is_some() {
        memory_line(thread, "at the match's connect", true);
    }
    engine::leaving(thread);
    // the lobby's texture slots go as their looks' textures leave them
    crate::texture_pool::set_lobby(crate::texture_pool::Lobby::Release);
    take(thread, Event::Leaving);
    timing(thread, |t| t.leaving = Some(counter(thread)));
    Flow::Continue
}

/// The lobby is shown again (`lobby_menu.activated`): looks are made ahead again.
pub fn on_back(ctx: &mut Context<'_>) -> Flow<NoExit> {
    take(ctx.thread(), Event::Back);
    Flow::Continue
}

/// The match closed (`match_recovery.close`), entered or not: looks are made ahead again.
pub fn on_match_closed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    take(ctx.thread(), Event::Back);
    Flow::Continue
}

/// The lobby menu hidden for a match: no skin is kept through it (the match needs the memory);
/// the character and what it is asked to show stay.
pub fn on_hidden(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if TIMING.get(thread).is_some() {
        memory_line(thread, "before the lobby is hidden", true);
    }
    if engine::hidden(ctx) {
        crate::texture_pool::set_lobby(crate::texture_pool::Lobby::Release);
        take(thread, Event::Hidden);
    }
    Flow::Continue
}

/// Every frame of the game: a player of ours whose query ended after the lobby let its players go
/// goes; with the timing, for 30 s from a match's connect, the streamed
/// textures' slots as they change, with the time since the looks were let go.
pub fn on_game_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    // a player of ours made after the lobby let its players go (a match, then hidden) goes here
    engine::sweep_orphans(thread);
    timing(thread, |t| {
        let Some(left) = t.leaving else { return };
        let ago = tenths(thread, counter(thread).wrapping_sub(left));
        if ago > 30 * 10_000 {
            t.leaving = None;
            return;
        }
        let now = textures(thread);
        if now != t.textures {
            t.textures = now;
            timed("the match connected to", ago, " ago:");
            textures_line("after it", now);
        }
    });
    Flow::Continue
}

/// memory.arenas_ready: the timing's hooks written when `SKHID_LOBBY_TIMING` is on.
pub fn on_start(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(ahead) = ahead_asked(ctx.thread()) {
        AHEAD.set(ctx.thread(), ahead);
    }
    if lobby_inventory::timing_asked(ctx.thread()) {
        // a refusal leaves the game's bytes: the timing stays off
        if engine::start_timing(ctx).is_ok() {
            TIMING.set(ctx.thread(), Some(Timing::NEW));
        }
    }
    Flow::Continue
}

/// relocate_item before `46 00` leaves (the timing's): the click.
pub fn on_asked(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    timing(thread, |t| t.click(thread));
    Flow::Continue
}

/// on_player_ready's end (the timing's): its own time.
pub fn on_shown(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if engine::shown_character(ctx) {
        let thread = ctx.thread();
        timing(thread, |t| t.since_shown(thread, "on_player_ready took"));
    }
    Flow::Continue
}

/// The counter at the lobby's last timed query (0 none): the cook's stages, on the resource
/// threads, are logged against it.
static QUERIED: AtomicU64 = AtomicU64::new(0);

fn cook_stage(ctx: &Context<'_>, what: &str) {
    cook_line(ctx, what, None);
}

fn cook_line(ctx: &Context<'_>, what: &str, other: Option<u32>) {
    let start = QUERIED.load(Ordering::Acquire);
    if start == 0 {
        return;
    }
    let thread = ctx.thread();
    let t = tenths(thread, counter(thread).wrapping_sub(start));
    if t > 10 * 10_000 {
        return; // ten seconds on: not this query's (a match's players)
    }
    line(&[
        Piece::Text("lobby timing: cook: "), Piece::Text(what), Piece::Text(" "), Piece::Dec(t / 10), Piece::Text("."),
        Piece::Dec(t % 10), Piece::Text(" ms after it was asked for, thread "), Piece::Dec(engine::thread_id(thread)),
        Piece::Text(", "), Piece::Dec(other.unwrap_or(0)),
    ]);
}

/// From the combined model's end to the skin query's end, and from a player's skin to the
/// player (its inventory's cooks): what the resources' threads do then is logged (at most this
/// many lines a skin or a player).
static AFTER_MODEL: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
const AFTER_MODEL_LINES: u32 = 300;
/// Whether a player of the character is in the making (the game's query, from setup_profile's
/// asking to on_player_ready).
static MAKING_PLAYER: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

fn after_model(ctx: &Context<'_>, what: &str, other: Option<u32>) {
    let left = AFTER_MODEL.load(Ordering::Acquire);
    if left != 0 && AFTER_MODEL.compare_exchange(left, left - 1, Ordering::AcqRel, Ordering::Acquire).is_ok() {
        cook_line(ctx, what, other);
    }
}

/// The engine's timed wait: the cooker thread's and the resources thread's waits between their
/// ticks are short while a cook of the character is hurried (`vostok::lobby_dress::hurry`).
pub fn on_timed_wait(ctx: &mut Context<'_>) -> Flow<NoExit> {
    engine::hurried_wait(ctx);
    Flow::Continue
}

pub fn on_translated(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let (class, saves) = engine::translated(ctx).unwrap_or((0, false));
    after_model(ctx, if saves { "a cook's query translated (to save), its class" } else { "a cook's query translated, its class" }, Some(class));
    Flow::Continue
}

pub fn on_player_config(ctx: &mut Context<'_>) -> Flow<NoExit> {
    cook_stage(ctx, "player config read");
    Flow::Continue
}

pub fn on_skin_configs(ctx: &mut Context<'_>) -> Flow<NoExit> {
    cook_stage(ctx, "kit items' configs read, the skin asked for");
    Flow::Continue
}

pub fn on_skin_query(ctx: &mut Context<'_>) -> Flow<NoExit> {
    cook_stage(ctx, "a combined skin made (not cached)");
    Flow::Continue
}

pub fn on_skin_parts(ctx: &mut Context<'_>) -> Flow<NoExit> {
    cook_stage(ctx, "the skin's part meshes read");
    Flow::Continue
}

pub fn on_skin_materials(ctx: &mut Context<'_>) -> Flow<NoExit> {
    cook_stage(ctx, "the skin's materials and textures loaded");
    Flow::Continue
}

pub fn on_skin_done(ctx: &mut Context<'_>) -> Flow<NoExit> {
    cook_stage(ctx, "the skin made (meshes and buffers)");
    AFTER_MODEL.store(AFTER_MODEL_LINES, Ordering::Release);
    Flow::Continue
}

pub fn on_skin_given(ctx: &mut Context<'_>) -> Flow<NoExit> {
    // a player's cook goes on with its inventory's: those cooks are said until the player is made
    let lines = if MAKING_PLAYER.load(Ordering::Acquire) { AFTER_MODEL_LINES } else { 0 };
    AFTER_MODEL.store(lines, Ordering::Release);
    cook_stage(ctx, "the skin given to its query, which ends");
    Flow::Continue
}

/// The streamed textures' pools as they stand: the bytes of the slots taken, and how many are
/// taken of the sizes whose longer side is 2048, 1024 and 512.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Textures {
    bytes: u64,
    big: [u32; 3],
}

fn textures(thread: &Thread) -> Textures {
    let mut all = Textures::default();
    crate::vostok::texture_pool::each_pool(thread, |pool| {
        let slot = crate::texture_pool::slot_bytes(pool.level, pool.format).unwrap_or(0);
        all.bytes += slot * u64::from(pool.occupied);
        let side = pool.level.width.max(pool.level.height);
        if let Some(count) = [2048, 1024, 512].iter().position(|&big| big == side).and_then(|at| all.big.get_mut(at)) {
            *count += pool.occupied;
        }
    });
    all
}

fn textures_line(what: &str, now: Textures) {
    let [a, b, c] = now.big;
    line(&[
        Piece::Text("lobby timing: textures "), Piece::Text(what), Piece::Text(": "), Piece::Dec((now.bytes >> 10) as u32),
        Piece::Text(" KiB in slots; 2048: "), Piece::Dec(a), Piece::Text(", 1024: "), Piece::Dec(b), Piece::Text(", 512: "),
        Piece::Dec(c),
    ]);
}

/// The memory the lobby holds, said with the timing at `what`: the looks kept, the geometry
/// pools, the streamed textures' slots; with `whole`, the address space and every arena too.
fn memory_line(thread: &Thread, what: &str, whole: bool) {
    use crate::vostok::memory::{self, GeometryKind, GeometryPool};
    let (kept, players) = STAGE.with(thread, |stage| (stage.kept.iter().flatten().count(), stage.players.iter().flatten().count()));
    let (kept, players) = (kept as u32, players as u32);
    let pool = |kind| match memory::geometry_pool(thread, kind) {
        GeometryPool::Read(used) => ((used.used >> 10) as u32, (used.bytes >> 10) as u32, used.unpooled >> 10),
        GeometryPool::Absent | GeometryPool::Torn => (0, 0, 0),
    };
    let (vertices, indices) = (pool(GeometryKind::Vertices), pool(GeometryKind::Indices));
    line(&[
        Piece::Text("lobby timing: memory "), Piece::Text(what), Piece::Text(": looks kept "), Piece::Dec(kept),
        Piece::Text("; vertices "), Piece::Dec(vertices.0), Piece::Text(" of "), Piece::Dec(vertices.1), Piece::Text(" KiB pooled, "),
        Piece::Dec(vertices.2), Piece::Text(" not; indices "), Piece::Dec(indices.0), Piece::Text(" of "), Piece::Dec(indices.1),
        Piece::Text(" KiB pooled, "), Piece::Dec(indices.2), Piece::Text(" not; players kept "), Piece::Dec(players),
    ]);
    textures_line(what, textures(thread));
    if !whole {
        return;
    }
    // each pool of the larger sizes that holds a texture, and what patch 182 added to the table
    let mut table = 0u64;
    crate::vostok::texture_pool::each_pool(thread, |pool| {
        let slot = crate::texture_pool::slot_bytes(pool.level, pool.format).unwrap_or(0);
        table += slot * u64::from(pool.slots);
        if pool.occupied != 0 && pool.level.width.max(pool.level.height) >= 256 {
            line(&[
                Piece::Text("lobby timing: memory "), Piece::Text(what), Piece::Text(": pool "), Piece::Dec(pool.level.width),
                Piece::Text("x"), Piece::Dec(pool.level.height), Piece::Text(" format "), Piece::Dec(pool.format), Piece::Text(": "),
                Piece::Dec(pool.occupied), Piece::Text(" of "), Piece::Dec(pool.slots), Piece::Text(" slots, "),
                Piece::Dec((slot >> 10) as u32), Piece::Text(" KiB each"),
            ]);
        }
    });
    line(&[
        Piece::Text("lobby timing: memory "), Piece::Text(what), Piece::Text(": every pool's slots "), Piece::Dec((table >> 10) as u32),
        Piece::Text(" KiB, of them made for requests "), Piece::Dec((crate::texture_pool::grown() >> 10) as u32),
        Piece::Text(" KiB and the lobby's own "), Piece::Dec((crate::texture_pool::lobby_grown() >> 10) as u32), Piece::Text(" KiB"),
    ]);
    let process = memory::process(thread);
    line(&[
        Piece::Text("lobby timing: memory "), Piece::Text(what), Piece::Text(": address space free "),
        Piece::Dec(process.free >> 10), Piece::Text(" KiB, largest free "), Piece::Dec(process.largest_free >> 10), Piece::Text(" KiB"),
    ]);
    for arena in memory::arenas(thread) {
        use srp_validate::memory::Usage;
        let used = match arena.usage {
            Usage::Unknown => continue,
            Usage::Counted { used } | Usage::Heap { used, .. } => used,
        };
        line(&[
            Piece::Text("lobby timing: memory "), Piece::Text(what), Piece::Text(": arena \""), Piece::Text(arena.name.as_str()),
            Piece::Text("\" "), Piece::Dec(used >> 10), Piece::Text(" of "), Piece::Dec(arena.size >> 10), Piece::Text(" KiB"),
        ]);
    }
}

/// A match's first world is in (the timing's): what it found of the lobby's memory.
pub fn on_world_loaded(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if TIMING.get(thread).is_some() {
        memory_line(thread, "at a match's first world", true);
    }
    Flow::Continue
}

/// The timing of one change, from the click to a second after the character showed it.
#[derive(Clone, Copy)]
struct Timing {
    click: Option<u64>,
    asked: Option<u64>,
    /// The counter when the player in the making was asked for (a click or a skin asked for
    /// while it is made is not its start).
    player: Option<u64>,
    shown: Option<u64>,
    last_frame: Option<u64>,
    longest: u64,
    /// The longest frame since a skin was asked for, while it is made.
    cooking: Option<u64>,
    /// The skins made since the timing began.
    made: u32,
    /// The streamed textures' slots as last said.
    textures: Textures,
    /// The counter at a match's connect, for 30 s.
    leaving: Option<u64>,
}

static TIMING: GameCell<Option<Timing>> = GameCell::new(None);

fn timing(thread: &Thread, f: impl FnOnce(&mut Timing)) {
    if let Some(mut t) = TIMING.get(thread) {
        f(&mut t);
        TIMING.set(thread, Some(t));
    }
}

/// `ticks` of the performance counter in tenths of a millisecond.
fn tenths(thread: &Thread, ticks: u64) -> u32 {
    let frequency = frequency(thread).max(1);
    u32::try_from(divide(ticks.saturating_mul(10_000), frequency)).unwrap_or(u32::MAX)
}

/// `what`, a time in ms with a tenth, `after`.
fn timed(what: &str, t: u32, after: &str) {
    line(&[
        Piece::Text("lobby timing: "), Piece::Text(what), Piece::Text(" "), Piece::Dec(t / 10), Piece::Text("."),
        Piece::Dec(t % 10), Piece::Text(" ms"), Piece::Text(after),
    ]);
}

impl Timing {
    const NEW: Timing = Timing {
        click: None,
        asked: None,
        player: None,
        shown: None,
        last_frame: None,
        longest: 0,
        cooking: None,
        made: 0,
        textures: Textures { bytes: 0, big: [0; 3] },
        leaving: None,
    };

    fn since(thread: &Thread, from: Option<u64>) -> u32 {
        from.map_or(0, |from| tenths(thread, counter(thread).wrapping_sub(from)))
    }

    fn click(&mut self, thread: &Thread) {
        *self = Timing { click: Some(counter(thread)), ..self.kept() };
        line(&[Piece::Text("lobby timing: click")]);
    }

    fn said(&mut self, what: &str) {
        self.said2(what, "");
    }

    fn said2(&mut self, what: &str, how: &str) {
        line(&[Piece::Text("lobby timing: "), Piece::Text(what), Piece::Text(how)]);
    }

    /// The timing with no change in it: what goes on from one change to the next.
    fn kept(&self) -> Timing {
        Timing {
            last_frame: self.last_frame,
            player: self.player,
            cooking: self.cooking,
            made: self.made,
            textures: self.textures,
            leaving: self.leaving,
            ..Timing::NEW
        }
    }

    fn asked(&mut self, thread: &Thread, what: &str) {
        let now = counter(thread);
        self.asked = Some(now);
        self.cooking = Some(0);
        QUERIED.store(now, Ordering::Release);
        timed(what, Timing::since(thread, self.click), " after the click");
    }

    /// The game asked for a player (setup_profile's query: a click's, or one made ahead).
    fn player_asked(&mut self, thread: &Thread) {
        self.asked(thread, "a player asked for");
        self.player = self.asked;
        MAKING_PLAYER.store(true, Ordering::Release);
    }

    /// A look ahead asked for: no click.
    fn ahead(&mut self, thread: &Thread) {
        let now = counter(thread);
        self.asked = Some(now);
        self.cooking = Some(0);
        QUERIED.store(now, Ordering::Release);
        self.said("a look ahead asked for");
    }

    fn skin_made(&mut self, thread: &Thread, at: u64) {
        let made = self.asked.map_or(0, |asked| tenths(thread, at.wrapping_sub(asked)));
        timed("the skin's callback", made, " after it was asked for");
        if let Some(longest) = self.cooking.take() {
            timed("the longest frame while it was made:", tenths(thread, longest), "");
        }
        self.made += 1;
        memory_line(thread, "at a skin made", self.made % 8 == 1);
    }

    fn shown(&mut self, thread: &Thread, how: &str) {
        self.shown = Some(counter(thread));
        timed(how, Timing::since(thread, self.click), " after the click");
    }

    fn player_made(&mut self, thread: &Thread) {
        timed("the player made", Timing::since(thread, self.player.take()), " after it was asked for");
        MAKING_PLAYER.store(false, Ordering::Release);
        if let Some(longest) = self.cooking.take() {
            timed("the longest frame while it was made:", tenths(thread, longest), "");
        }
    }

    fn since_shown(&mut self, thread: &Thread, what: &str) {
        timed(what, Timing::since(thread, self.shown), "");
    }

    fn frame(&mut self, thread: &Thread) {
        let now = counter(thread);
        let gap = self.last_frame.map(|last| now.wrapping_sub(last));
        self.last_frame = Some(now);
        let now_textures = textures(thread);
        if now_textures != self.textures {
            self.textures = now_textures;
            textures_line("now", now_textures);
        }
        let Some(gap) = gap else { return };
        if let Some(longest) = self.cooking.as_mut() {
            *longest = (*longest).max(gap);
        }
        let g = tenths(thread, gap);
        if g >= 500 {
            timed("frame of", g, "");
        }
        if self.click.is_none() {
            return;
        }
        self.longest = self.longest.max(gap);
        if let Some(shown) = self.shown
            && tenths(thread, now.wrapping_sub(shown)) >= 10_000
        {
            timed("longest frame from the click to 1 s after it showed:", tenths(thread, self.longest), "");
            *self = self.kept();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vostok::lobby_dress::{DRAWN, Kit, Records, Worn};

    const HELMET: usize = 0;
    const TORSO: usize = 2;
    const FIRST: usize = 7;
    const SECOND: usize = 8;

    /// A kit wearing item `id` (its kind `id / 10`) at each `(place, id)`, [`DRAWN`]'s places.
    fn kit(worn: &[(usize, u32)]) -> Target {
        let mut target = Target { kit: Kit::of(0).unwrap(), face: 0, worn: [None; DRAWN.len()] };
        for &(place, id) in worn {
            target.worn[place] = Some(Worn { id, looks: Appearance { dict: (id / 10) as u16, upgrades: Records::default(), parts: Default::default() } });
        }
        target
    }

    fn view(target: &Target) -> ViewKit {
        ViewKit { kit: target.kit, ids: target.worn.map(|worn| worn.map(|worn| worn.id)) }
    }

    const QUIET: Frame = Frame { lent: false, shows_player: true, making_player: false };

    /// A stage showing `shown`, asked for it.
    fn showing(shown: &Target) -> Stage {
        Stage { shown: Shown::Player(drawn(shown)), target: Some(*shown), copy: Some(named(shown)), ..Stage::NEW }
    }

    /// `events` in order: the stage after them and every action asked.
    fn run(mut stage: Stage, events: &[Event]) -> (Stage, Vec<Action>) {
        let mut actions = Vec::new();
        for &event in events {
            actions.extend(step(&mut stage, event));
        }
        (stage, actions)
    }

    #[test]
    fn what_is_not_drawn_is_not_in_what_is_compared() {
        let a = kit(&[(HELMET, 100), (TORSO, 200), (FIRST, 700), (SECOND, 800)]);
        // a second weapon behind the first is not drawn; another item of the same kind looks the same
        assert_eq!(drawn(&a), drawn(&kit(&[(HELMET, 100), (TORSO, 200), (FIRST, 700)])));
        assert_eq!(drawn(&a), drawn(&kit(&[(HELMET, 101), (TORSO, 200), (FIRST, 700), (SECOND, 810)])));
        assert_ne!(drawn(&a).look, drawn(&kit(&[(HELMET, 110), (TORSO, 200), (FIRST, 700)])).look);
        assert_ne!(drawn(&a).hands, drawn(&kit(&[(HELMET, 100), (TORSO, 200), (FIRST, 710)])).hands);
        // no first weapon: the second is in the hands
        assert_eq!(drawn(&kit(&[(SECOND, 800)])).hands, drawn(&kit(&[(FIRST, 801)])).hands);
        let mut other_face = a;
        other_face.face = 3;
        assert_ne!(drawn(&a).look, drawn(&other_face).look);
    }

    #[test]
    fn a_change_of_what_is_not_drawn_does_nothing() {
        let a = kit(&[(HELMET, 100), (FIRST, 700), (SECOND, 800)]);
        let b = kit(&[(HELMET, 100), (FIRST, 700), (SECOND, 810)]);
        let (stage, actions) = run(showing(&a), &[Event::Server { server: b, view: None, kits: [None; 3] }, Event::Frame(QUIET)]);
        assert_eq!(actions, []);
        assert_eq!(stage.shown, Shown::Player(drawn(&a)));
    }

    #[test]
    fn the_shown_copy_names_the_target_when_it_is_already_drawn() {
        let a = kit(&[(HELMET, 100), (FIRST, 700), (SECOND, 800)]);
        // another item that looks the same, and another kit wearing the same: no skin, no player,
        // the copy alone (the game's decal editor finds its item there)
        let twin = kit(&[(HELMET, 101), (FIRST, 700), (SECOND, 800)]);
        let (stage, actions) = run(showing(&a), &[Event::Server { server: twin, view: None, kits: [None; 3] }, Event::Frame(QUIET)]);
        assert_eq!(actions, [Action::Copy(twin)]);
        let (stage, actions) = run(stage, &[Event::Copied(twin), Event::Frame(QUIET)]);
        assert_eq!((stage.copy, actions), (Some(named(&twin)), vec![]));
        let mut other_kit = twin;
        other_kit.kit = Kit::of(2).unwrap();
        assert_eq!(run(stage, &[Event::Server { server: other_kit, view: None, kits: [None; 3] }, Event::Frame(QUIET)]).1, [Action::Copy(other_kit)]);
    }

    #[test]
    fn a_new_look_is_cooked_as_a_skin_kept_and_put_on_at_a_frame() {
        let a = kit(&[(HELMET, 100), (FIRST, 700)]);
        let b = kit(&[(HELMET, 110), (FIRST, 700)]);
        let (stage, actions) = run(showing(&a), &[Event::View { view: view(&b), target: Some(b) }, Event::Frame(QUIET)]);
        assert_eq!(actions, [Action::CookSkin(b)]);
        let (stage, actions) = run(stage, &[Event::SkinAsked(drawn(&b).look), Event::Frame(QUIET), Event::Frame(QUIET)]);
        assert_eq!(actions, [], "one cook at a time, and the old look stays meanwhile");
        let (stage, actions) = run(stage, &[Event::SkinMade, Event::Frame(QUIET)]);
        assert_eq!(actions, [Action::Keep(Some(0)), Action::Wear { place: 0, target: b }]);
        let (stage, actions) = run(stage, &[Event::Worn { place: 0, target: b }, Event::Frame(QUIET)]);
        assert_eq!(actions, []);
        assert_eq!(stage.shown, Shown::Player(drawn(&b)));
        // the look taken off is kept in its place: changing back is a wear at once
        let (_, actions) = run(stage, &[Event::View { view: view(&a), target: Some(a) }, Event::Frame(QUIET)]);
        assert_eq!(actions, [Action::Wear { place: 0, target: a }]);
    }

    #[test]
    fn only_the_newest_target_is_put_on() {
        let a = kit(&[(HELMET, 100), (FIRST, 700)]);
        let b = kit(&[(HELMET, 110), (FIRST, 700)]);
        let c = kit(&[(HELMET, 120), (FIRST, 700)]);
        let cooking = run(showing(&a), &[
            Event::View { view: view(&b), target: Some(b) },
            Event::Frame(QUIET),
            Event::SkinAsked(drawn(&b).look),
            Event::View { view: view(&c), target: Some(c) },
            Event::Frame(QUIET),
        ]);
        assert_eq!(cooking.1, [Action::CookSkin(b)], "the running cook is left to finish");
        // b's skin ends: kept, never shown; c's is asked for next
        let (stage, actions) = run(cooking.0, &[Event::SkinMade, Event::Frame(QUIET)]);
        assert_eq!(actions, [Action::Keep(Some(0)), Action::CookSkin(c)]);
        assert_eq!(stage.shown, Shown::Player(drawn(&a)));
        // back to a while c cooks: nothing to put on, and c's skin is only kept
        let (stage, actions) = run(stage, &[
            Event::SkinAsked(drawn(&c).look),
            Event::View { view: view(&a), target: Some(a) },
            Event::Frame(QUIET),
            Event::SkinMade,
            Event::Frame(QUIET),
        ]);
        assert_eq!(actions, [Action::Keep(Some(1))]);
        assert_eq!(stage.shown, Shown::Player(drawn(&a)));
    }

    #[test]
    fn the_players_are_swapped_only_for_other_hands() {
        let a = kit(&[(HELMET, 100), (TORSO, 200), (FIRST, 700)]);
        let gun = kit(&[(HELMET, 100), (TORSO, 200), (FIRST, 710)]);
        // every change that keeps the hands: never a player, never a swap
        for same_hands in [kit(&[(HELMET, 110), (TORSO, 200), (FIRST, 700)]), kit(&[(FIRST, 700)]),
                           kit(&[(HELMET, 100), (TORSO, 210), (FIRST, 701), (SECOND, 800)])] {
            let (_, actions) = run(showing(&a), &[Event::Server { server: same_hands, view: None, kits: [None; 3] }, Event::Frame(QUIET)]);
            assert_eq!(actions, [Action::CookSkin(same_hands)]);
        }
        // other hands: a player, once, and swapped when it is made
        let making = Frame { making_player: true, ..QUIET };
        let (stage, actions) = run(showing(&a), &[
            Event::View { view: view(&gun), target: Some(gun) },
            Event::Frame(QUIET),
            Event::Frame(making),
            Event::PlayerMade { lent: false, shows_player: true, made: Some(gun) },
        ]);
        assert_eq!(actions, [Action::CookPlayer(gun), Action::Swap]);
        assert_eq!(stage.shown, Shown::Player(drawn(&gun)));
    }

    #[test]
    fn a_player_no_longer_asked_for_is_kept_or_let_go() {
        let a = kit(&[(HELMET, 100), (FIRST, 700)]);
        let gun = kit(&[(HELMET, 100), (FIRST, 710)]);
        // the weapon changed and changed back while its player was made
        let (stage, actions) = run(showing(&a), &[
            Event::View { view: view(&gun), target: Some(gun) },
            Event::Frame(QUIET),
            Event::View { view: view(&a), target: Some(a) },
            Event::Frame(Frame { making_player: true, ..QUIET }),
            Event::PlayerMade { lent: false, shows_player: true, made: Some(gun) },
            Event::Frame(QUIET),
        ]);
        assert_eq!(actions, [Action::CookPlayer(gun), Action::KeepPlayer { place: 0, made: gun }], "kept for a later click");
        assert_eq!(stage.shown, Shown::Player(drawn(&a)));
        // a player of the shown hands (an older look's) is not swapped in either: the skin does it
        let helmet = kit(&[(HELMET, 110), (FIRST, 700)]);
        let (_, actions) = run(showing(&a), &[
            Event::Server { server: helmet, view: None, kits: [None; 3] },
            Event::PlayerMade { lent: false, shows_player: true, made: Some(a) },
        ]);
        assert_eq!(actions, [Action::Drop]);
    }

    #[test]
    fn the_first_player_and_a_windows_are_shown_as_the_game_makes_them() {
        let a = kit(&[(HELMET, 100), (FIRST, 700)]);
        let gun = kit(&[(HELMET, 100), (FIRST, 710)]);
        let nothing = Frame { shows_player: false, ..QUIET };
        let (stage, actions) = run(Stage::NEW, &[
            Event::Server { server: a, view: None, kits: [None; 3] },
            Event::Frame(nothing),
            Event::PlayerMade { lent: false, shows_player: false, made: Some(a) },
        ]);
        assert_eq!(actions, [Action::CookPlayer(a), Action::Swap]);
        assert_eq!(stage.shown, Shown::Player(drawn(&a)));
        // an upgrade window: its kit is the game's to make, whatever is asked; frames do nothing
        let lent = Frame { lent: true, ..QUIET };
        let (stage, actions) = run(stage, &[
            Event::Window { asked: Some(gun), making: false },
            Event::Frame(lent),
            Event::PlayerMade { lent: true, shows_player: true, made: Some(gun) },
            Event::Frame(lent),
        ]);
        assert_eq!(actions, [Action::Swap]);
        assert_eq!(stage.shown, Shown::Player(drawn(&gun)));
        // the window asks for what is shown: the shown copy takes it, nothing is made
        assert_eq!(run(stage, &[Event::Window { asked: Some(gun), making: false }]).1, [Action::Mirror]);
        // the window closed: what was made ahead for it goes, then the target (the account's kit)
        // is shown again, one player
        let (_, actions) = run(stage, &[Event::Frame(QUIET), Event::Frame(QUIET)]);
        assert_eq!(actions, [Action::ForgetPlayers, Action::CookPlayer(a)]);
    }

    #[test]
    fn the_movies_view_is_the_target_while_it_is_of_the_servers_kit() {
        let a = kit(&[(HELMET, 100), (FIRST, 700)]);
        let b = kit(&[(HELMET, 110), (FIRST, 700)]);
        let c = kit(&[(HELMET, 120), (FIRST, 700)]);
        // two clicks; the first's answer (the server's kit b) comes with the view at c
        let (stage, _) = run(showing(&a), &[
            Event::View { view: view(&b), target: Some(b) },
            Event::View { view: view(&c), target: Some(c) },
            Event::Server { server: b, view: Some(c), kits: [None; 3] },
        ]);
        assert_eq!(stage.target, Some(c));
        // an item the account does not have yet: the target stays until its answer
        let (stage, _) = run(stage, &[Event::View { view: view(&a), target: None }]);
        assert_eq!(stage.target, Some(c));
        // the server's kit is another kit than the one viewed: its own, and the view forgotten
        let mut other = a;
        other.kit = Kit::of(1).unwrap();
        let (stage, _) = run(stage, &[Event::Server { server: other, view: None, kits: [None; 3] }]);
        assert_eq!((stage.target, stage.view), (Some(other), None));
    }

    #[test]
    fn a_look_that_fails_twice_is_left_and_the_unload_forgets_everything() {
        let a = kit(&[(HELMET, 100), (FIRST, 700)]);
        let b = kit(&[(HELMET, 110), (FIRST, 700)]);
        let look = drawn(&b).look;
        let (stage, actions) = run(showing(&a), &[
            Event::Server { server: b, view: None, kits: [None; 3] },
            Event::Frame(QUIET),
            Event::SkinAsked(look),
            Event::SkinFailed,
            Event::Frame(QUIET),
            Event::NotMade(look),
            Event::Frame(QUIET),
        ]);
        assert_eq!(actions, [Action::CookSkin(b), Action::CookSkin(b)]);
        assert_eq!(stage.shown, Shown::Player(drawn(&a)));
        // a skin that ends with no cook of ours known is let go
        assert_eq!(run(Stage::NEW, &[Event::SkinMade]).1, [Action::Keep(None)]);
        // a match: the kept looks go and a skin being made is let go at its end; the character stays
        let (kept, _) = run(showing(&a), &[Event::SkinAsked(look), Event::SkinMade, Event::SkinAsked(drawn(&a).look), Event::Hidden]);
        assert_eq!((kept.kept, kept.shown, kept.target), ([None; KEEP], Shown::Player(drawn(&a)), Some(a)));
        assert_eq!(run(kept, &[Event::SkinMade]).1, [Action::Keep(None)]);
        assert_eq!(run(stage, &[Event::Unload]).0, Stage::NEW);
        assert_eq!(run(showing(&a), &[Event::PlayerCancelled]).0.shown, Shown::Nothing);
    }

    /// The pieces `ids` near, each at `place` (the nearest first).
    fn near(pieces: &[(usize, u32)]) -> Event {
        let mut list = [None; NEAR];
        for (room, &(place, id)) in list.iter_mut().zip(pieces) {
            let looks = Appearance { dict: (id / 10) as u16, upgrades: Records::default(), parts: Default::default() };
            *room = Some(Near { place: place as u8, worn: Worn { id, looks } });
        }
        Event::Near(list)
    }

    fn the_near(stage: &Stage, at: usize) -> Near {
        stage.near[at].unwrap()
    }

    #[test]
    fn the_looks_of_the_pieces_near_are_made_ahead_one_at_a_time_and_worn_at_the_click() {
        let a = kit(&[(HELMET, 100), (TORSO, 200), (FIRST, 700)]);
        let b = kit(&[(HELMET, 110), (TORSO, 200), (FIRST, 700)]);
        let c = kit(&[(HELMET, 100), (TORSO, 210), (FIRST, 700)]);
        // the worn helmet is near too (the list shows it): its look is the one shown, never made
        let (stage, actions) = run(showing(&a), &[near(&[(HELMET, 100), (HELMET, 110), (TORSO, 210)]), Event::Frame(QUIET)]);
        assert_eq!(actions, [Action::CookAhead { target: b, near: Some(the_near(&stage, 1)) }]);
        let asked = Event::AheadAsked { look: drawn(&b).look, near: Some(the_near(&stage, 1)) };
        let (stage, actions) = run(stage, &[asked, Event::Frame(QUIET), Event::Frame(QUIET)]);
        assert_eq!(actions, [], "one cook at a time");
        // its skin is kept, not shown; the next piece's look is made
        let (stage, actions) = run(stage, &[Event::SkinMade, Event::Frame(QUIET)]);
        assert_eq!(actions, [Action::Keep(Some(0)), Action::CookAhead { target: c, near: Some(the_near(&stage, 2)) }]);
        assert_eq!(stage.shown, Shown::Player(drawn(&a)));
        let asked = Event::AheadAsked { look: drawn(&c).look, near: Some(the_near(&stage, 2)) };
        let (stage, actions) = run(stage, &[asked, Event::SkinMade, Event::Frame(QUIET), Event::Frame(QUIET)]);
        assert_eq!(actions, [Action::Keep(Some(1))], "every piece near is kept: nothing more is made");
        // the click on the helmet: its look goes on at the next frame, no cook
        let (stage, actions) = run(stage, &[Event::View { view: view(&b), target: Some(b) }, Event::Frame(QUIET)]);
        assert_eq!(actions, [Action::Wear { place: 0, target: b }]);
        // then the looks near the new one are made: the old helmet's is the one taken off (kept
        // by the wear), the torso's is another look now
        let both = kit(&[(HELMET, 110), (TORSO, 210), (FIRST, 700)]);
        let (stage, actions) = run(stage, &[Event::Worn { place: 0, target: b }, Event::Frame(QUIET)]);
        assert_eq!(actions, [Action::CookAhead { target: both, near: Some(the_near(&stage, 2)) }]);
        assert_eq!(stage.shown, Shown::Player(drawn(&b)));
    }

    #[test]
    fn a_click_comes_before_the_looks_ahead_and_a_look_that_cannot_be_made_is_left() {
        let a = kit(&[(HELMET, 100), (FIRST, 700)]);
        let b = kit(&[(HELMET, 110), (FIRST, 700)]);
        let c = kit(&[(HELMET, 120), (FIRST, 700)]);
        // a click on a piece whose look is not kept: its skin, not the next one ahead
        let (_, actions) = run(showing(&a), &[
            near(&[(HELMET, 110), (HELMET, 120)]),
            Event::View { view: view(&c), target: Some(c) },
            Event::Frame(QUIET),
        ]);
        assert_eq!(actions, [Action::CookSkin(c)]);
        // a look ahead that fails, or cannot be asked for: its piece is near no more
        let (stage, actions) = run(showing(&a), &[near(&[(HELMET, 110), (HELMET, 120)]), Event::Frame(QUIET)]);
        assert_eq!(actions, [Action::CookAhead { target: b, near: Some(the_near(&stage, 0)) }]);
        let asked = Event::AheadAsked { look: drawn(&b).look, near: Some(the_near(&stage, 0)) };
        let (failed, actions) = run(stage, &[asked, Event::SkinFailed, Event::Frame(QUIET)]);
        assert_eq!(actions, [Action::CookAhead { target: c, near: Some(the_near(&failed, 1)) }]);
        let (refused, actions) = run(failed, &[Event::AheadNotMade(the_near(&failed, 1)), Event::Frame(QUIET)]);
        assert_eq!((refused.near, actions), ([None; NEAR], vec![]));
        // no look is made ahead for an upgrade window's character, or while the target is not shown
        let lent = Frame { lent: true, ..QUIET };
        assert_eq!(run(showing(&a), &[near(&[(HELMET, 110)]), Event::Frame(lent)]).1, []);
    }

    #[test]
    fn a_look_ahead_takes_a_free_place_or_one_of_a_look_no_longer_near() {
        let a = kit(&[(HELMET, 100), (TORSO, 200), (FIRST, 700)]);
        let helmets: Vec<(usize, u32)> = (0..KEEP as u32).map(|n| (HELMET, 110 + 10 * n)).collect();
        let mut stage = run(showing(&a), &[near(&helmets)]).0;
        for (n, &(_, id)) in helmets.iter().enumerate() {
            let look = drawn(&kit(&[(HELMET, id), (TORSO, 200), (FIRST, 700)])).look;
            let near = stage.near.get(n).copied().flatten();
            let (next, actions) = run(stage, &[Event::AheadAsked { look, near }, Event::SkinMade]);
            assert_eq!(actions, [Action::Keep(Some(n))]);
            stage = next;
        }
        // more looks are kept than pieces can be near: the places past the list's hold looks
        // no longer near, and the oldest of those makes room for one more piece near
        const { assert!(KEEP > NEAR) };
        let more: Vec<(usize, u32)> = helmets.iter().copied().take(NEAR - 1).chain([(TORSO, 210)]).collect();
        let (next, actions) = run(stage, &[near(&more), Event::Frame(QUIET)]);
        let ahead = kit(&[(HELMET, 100), (TORSO, 210), (FIRST, 700)]);
        assert_eq!(actions, [Action::CookAhead { target: ahead, near: Some(the_near(&next, NEAR - 1)) }]);
        let asked = Event::AheadAsked { look: drawn(&ahead).look, near: Some(the_near(&next, NEAR - 1)) };
        assert_eq!(run(next, &[asked, Event::SkinMade]).1, [Action::Keep(Some(NEAR - 1))]);
        let full = stage;
        // a look asked for (a click) takes the oldest place of a look not near
        let click = kit(&[(HELMET, 100), (TORSO, 220), (FIRST, 700)]);
        let (_, actions) = run(full, &[Event::SkinAsked(drawn(&click).look), Event::SkinMade]);
        assert_eq!(actions, [Action::Keep(Some(NEAR))]);
        // the list shows other pieces: the looks no longer near make room, the oldest first
        let (stage, actions) = run(full, &[near(&[(TORSO, 210)]), Event::Frame(QUIET)]);
        let ahead = kit(&[(HELMET, 100), (TORSO, 210), (FIRST, 700)]);
        assert_eq!(actions, [Action::CookAhead { target: ahead, near: Some(the_near(&stage, 0)) }]);
        let asked = Event::AheadAsked { look: drawn(&ahead).look, near: Some(the_near(&stage, 0)) };
        assert_eq!(run(stage, &[asked, Event::SkinMade]).1, [Action::Keep(Some(0))]);
    }

    #[test]
    fn a_match_connected_to_lets_the_looks_go_and_none_is_made_until_the_lobby_is_back() {
        let a = kit(&[(HELMET, 100), (FIRST, 700)]);
        let b = kit(&[(HELMET, 110), (FIRST, 700)]);
        let (stage, _) = run(showing(&a), &[near(&[(HELMET, 110)])]);
        let asked = Event::AheadAsked { look: drawn(&b).look, near: Some(the_near(&stage, 0)) };
        let (stage, actions) = run(stage, &[asked, Event::SkinMade, Event::Leaving, Event::Frame(QUIET), Event::Frame(QUIET)]);
        assert_eq!(actions, [Action::Keep(Some(0))], "the load's frames make no look ahead");
        assert_eq!((stage.kept, stage.shown), ([None; KEEP], Shown::Player(drawn(&a))));
        // a click during the load is still shown
        let (_, actions) = run(stage, &[Event::View { view: view(&b), target: Some(b) }, Event::Frame(QUIET)]);
        assert_eq!(actions, [Action::CookSkin(b)]);
        // the lobby hidden, then shown again: the looks are made ahead again
        let (stage, actions) = run(stage, &[Event::Hidden, Event::Frame(QUIET), Event::Back, Event::Frame(QUIET)]);
        assert_eq!(actions, [Action::CookAhead { target: b, near: Some(the_near(&stage, 0)) }]);
    }

    #[test]
    fn the_player_of_a_weapon_near_is_made_ahead_kept_and_shown_at_the_click() {
        let a = kit(&[(HELMET, 100), (FIRST, 700)]);
        let gun = kit(&[(HELMET, 100), (FIRST, 710)]);
        // the held weapon is near too (the list shows it): nothing to make for it
        let (stage, actions) = run(showing(&a), &[near(&[(FIRST, 700), (FIRST, 710)]), Event::Frame(QUIET)]);
        assert_eq!(actions, [Action::CookPlayerAhead { target: gun, near: Some(the_near(&stage, 1)) }]);
        // made: not asked for now, so kept and not shown
        let (stage, actions) = run(stage, &[Event::PlayerAheadAsked { made: gun, near: Some(the_near(&stage, 1)) }, Event::PlayerAheadMade]);
        assert_eq!(actions, [Action::KeepPlayer { place: 0, made: gun }]);
        let (stage, actions) = run(stage, &[Event::PlayerKept { place: 0, made: gun }, Event::Frame(QUIET), Event::Frame(QUIET)]);
        assert_eq!((stage.shown, actions), (Shown::Player(drawn(&a)), vec![]), "its weapon is kept: nothing more is made");
        // the click on the weapon: the kept player is shown at the next frame, no cook
        let (stage, actions) = run(stage, &[Event::View { view: view(&gun), target: Some(gun) }, Event::Frame(QUIET)]);
        assert_eq!(actions, [Action::ShowKept { place: 0, target: gun }]);
        let (stage, actions) = run(stage, &[Event::PlayerShown { place: 0 }, Event::Frame(QUIET)]);
        assert_eq!((stage.shown, stage.players), (Shown::Player(drawn(&gun)), [None; PLAYERS]));
        assert_eq!(actions, [Action::Copy(gun)], "the shown copy is made to name the kit shown");
        // then the old weapon, near, is made ahead in its turn
        let (stage, actions) = run(stage, &[Event::Copied(gun), Event::Frame(QUIET)]);
        assert_eq!(actions, [Action::CookPlayerAhead { target: a, near: Some(the_near(&stage, 0)) }]);
        // a kept player of the right weapon and an older look is shown too: its look follows as a skin
        let other = kit(&[(HELMET, 110), (FIRST, 700)]);
        let mut players = [None; PLAYERS];
        players[0] = Some(drawn(&a));
        let kept = Stage { players, ..stage };
        let (after, actions) = run(kept, &[Event::View { view: view(&other), target: Some(other) }, Event::Frame(QUIET), Event::PlayerShown { place: 0 }, Event::Frame(QUIET)]);
        assert_eq!(actions, [Action::ShowKept { place: 0, target: other }, Action::CookSkin(other)]);
        assert_eq!(after.shown, Shown::Player(drawn(&a)));
        // a match connected to: the kept players go
        assert_eq!(run(kept, &[Event::Leaving]).0.players, [None; PLAYERS]);
    }

    #[test]
    fn a_click_never_waits_for_a_player_made_ahead_of_other_hands() {
        let a = kit(&[(HELMET, 100), (FIRST, 700)]);
        let gun = kit(&[(HELMET, 100), (FIRST, 710)]);
        let other = kit(&[(HELMET, 100), (FIRST, 720)]);
        let (stage, _) = run(showing(&a), &[near(&[(FIRST, 710), (FIRST, 720)]), Event::Frame(QUIET)]);
        let pointed = the_near(&stage, 0);
        // the player of the weapon near is made ahead; the click asks for another weapon: its
        // player is asked for at the next frame, beside the one ahead
        let (stage, actions) = run(stage, &[
            Event::PlayerAheadAsked { made: gun, near: Some(pointed) },
            Event::View { view: view(&other), target: Some(other) },
            Event::Frame(QUIET),
        ]);
        assert_eq!(actions, [Action::CookPlayer(other)]);
        // the one ahead, made while the click's is made, is kept; the click's is shown
        let making = Frame { making_player: true, ..QUIET };
        let (stage, actions) = run(stage, &[Event::Frame(making), Event::PlayerAheadMade]);
        assert_eq!(actions, [Action::KeepPlayer { place: 0, made: gun }]);
        let (stage, actions) = run(stage, &[
            Event::PlayerKept { place: 0, made: gun },
            Event::PlayerMade { lent: false, shows_player: true, made: Some(other) },
        ]);
        assert_eq!((stage.shown, actions), (Shown::Player(drawn(&other)), vec![Action::Swap]));
        // a click on the weapon whose player is being made ahead waits for it, and shows it
        let (stage, _) = run(showing(&a), &[near(&[(FIRST, 710)]), Event::PlayerAheadAsked { made: gun, near: Some(pointed) }]);
        let (stage, actions) = run(stage, &[Event::View { view: view(&gun), target: Some(gun) }, Event::Frame(QUIET)]);
        assert_eq!(actions, [], "no second player of the same weapon");
        let (_, actions) = run(stage, &[Event::PlayerAheadMade, Event::PlayerKept { place: 0, made: gun }, Event::Frame(QUIET)]);
        assert_eq!(actions, [Action::KeepPlayer { place: 0, made: gun }, Action::ShowKept { place: 0, target: gun }]);
    }

    #[test]
    fn a_player_ahead_of_hands_now_asked_is_kept_whatever_the_room() {
        let a = kit(&[(HELMET, 100), (FIRST, 700)]);
        let gun = kit(&[(HELMET, 100), (FIRST, 710)]);
        let mut players = [None; PLAYERS];
        for (n, room) in players.iter_mut().enumerate() {
            *room = Some(drawn(&kit(&[(HELMET, 100), (FIRST, 800 + 10 * n as u32)])));
        }
        let mut near_all = Vec::new();
        for n in 0..PLAYERS as u32 {
            near_all.push((FIRST, 800 + 10 * n));
        }
        let (stage, _) = run(Stage { players, ..showing(&a) }, &[near(&near_all)]);
        assert_eq!(stage.player_room(&drawn(&gun).hands), None, "every place holds a weapon near");
        let (_, actions) = run(stage, &[
            Event::PlayerAheadAsked { made: gun, near: None },
            Event::View { view: view(&gun), target: Some(gun) },
            Event::PlayerAheadMade,
        ]);
        assert_eq!(actions, [Action::KeepPlayer { place: 19, made: gun }], "the place of the weapon farthest from the pointer");
        // with the attachments window open: a free place only, the window's players made ahead kept
        let lent = Stage { bench: Bench::Open(Open::NEW), ..stage };
        assert_eq!(lent.keep_made(&gun), None);
    }

    #[test]
    fn one_player_ahead_at_a_time_and_none_while_the_game_makes_one() {
        let a = kit(&[(HELMET, 100), (FIRST, 700)]);
        let gun = kit(&[(HELMET, 100), (FIRST, 710)]);
        let (stage, _) = run(showing(&a), &[near(&[(FIRST, 710), (FIRST, 720)])]);
        let making = Frame { making_player: true, ..QUIET };
        assert_eq!(run(stage, &[Event::Frame(making)]).1, [], "not while the game makes the character's player (a click's)");
        let (_, actions) = run(stage, &[Event::PlayerAheadAsked { made: gun, near: Some(the_near(&stage, 0)) }, Event::Frame(QUIET)]);
        assert_eq!(actions, [], "one player ahead at a time");
    }

    #[test]
    fn the_players_kept_are_those_of_the_weapons_nearest_the_pointer() {
        let a = kit(&[(HELMET, 100), (FIRST, 700)]);
        let weapon = |n: u32| (FIRST, 800 + 10 * n);
        let mut players = [None; PLAYERS];
        for (n, room) in players.iter_mut().enumerate() {
            *room = Some(drawn(&kit(&[(HELMET, 100), weapon(n as u32)])));
        }
        // a list of 30 weapons, the first 20 kept: the 21st has no place
        let list: Vec<_> = (0..30).map(weapon).collect();
        let (stage, actions) = run(Stage { players, ..showing(&a) }, &[near(&list), Event::Frame(QUIET)]);
        assert_eq!(actions, []);
        // the pointer on the 26th: it is the nearest now, and takes the place of the farthest kept
        let mut pointed = vec![weapon(25)];
        pointed.extend(list.iter().copied().filter(|&w| w != weapon(25)));
        let (stage, actions) = run(stage, &[near(&pointed), Event::Frame(QUIET)]);
        let gun = kit(&[(HELMET, 100), weapon(25)]);
        assert_eq!(actions, [Action::CookPlayerAhead { target: gun, near: Some(the_near(&stage, 0)) }]);
        assert_eq!(stage.player_room(&drawn(&gun).hands), Some(19), "the 20th weapon of the list, now the farthest kept");
    }

    #[test]
    fn a_player_ahead_that_fails_is_not_made_again() {
        let a = kit(&[(HELMET, 100), (FIRST, 700)]);
        let gun = kit(&[(HELMET, 100), (FIRST, 710)]);
        let (stage, _) = run(showing(&a), &[near(&[(FIRST, 710)])]);
        let pointed = the_near(&stage, 0);
        let (stage, actions) = run(stage, &[Event::PlayerAheadAsked { made: gun, near: Some(pointed) }, Event::PlayerAheadFailed, Event::Frame(QUIET)]);
        assert_eq!((stage.player_ahead, actions), (PlayerAhead::Idle, vec![]));
        // a match connected to: the player ahead is forgotten with the kept ones
        let (stage, _) = run(showing(&a), &[Event::PlayerAheadAsked { made: gun, near: None }, Event::Leaving]);
        assert_eq!(stage.player_ahead, PlayerAhead::Idle);
    }

    #[test]
    fn the_oldest_kept_look_makes_room() {
        let a = kit(&[(HELMET, 100), (FIRST, 700)]);
        let mut stage = showing(&a);
        for n in 0..KEEP as u32 + 1 {
            let look = drawn(&kit(&[(HELMET, 110 + 10 * n), (FIRST, 700)])).look;
            let (next, actions) = run(stage, &[Event::SkinAsked(look), Event::SkinMade]);
            assert_eq!(actions, [Action::Keep(Some(n as usize % KEEP))]);
            stage = next;
        }
        let first = drawn(&kit(&[(HELMET, 110), (FIRST, 700)])).look;
        assert!(stage.kept.iter().flatten().all(|kept| kept.key != LookKey::of(&first)));
    }

    #[test]
    fn the_accounts_other_kits_are_made_ahead_and_a_kit_switch_shows_one_at_once() {
        let a = kit(&[(HELMET, 100), (FIRST, 700)]);
        let mut b = kit(&[(HELMET, 110), (FIRST, 710)]);
        b.kit = Kit::of(1).unwrap();
        let mut c = kit(&[(HELMET, 120), (FIRST, 700)]);
        c.kit = Kit::of(2).unwrap();
        let making = Frame { making_player: true, ..QUIET };
        // the server's kits first (the shown one is not made): one with another weapon a player, one
        // with the weapon shown its look's skin (no player); then the weapon near
        let (stage, actions) = run(showing(&a), &[
            Event::Server { server: a, view: None, kits: [Some(a), Some(b), Some(c)] },
            near(&[(FIRST, 720)]),
            Event::Frame(QUIET),
            Event::Frame(making),
        ]);
        let gun = with(&a, &the_near(&stage, 0));
        assert_eq!(actions, [Action::CookPlayerAhead { target: b, near: None }, Action::CookAhead { target: c, near: None }]);
        let (stage, actions) = run(stage, &[
            Event::AheadAsked { look: drawn(&c).look, near: None },
            Event::SkinMade,
            Event::PlayerMade { lent: false, shows_player: true, made: Some(b) },
            Event::PlayerKept { place: 0, made: b },
            Event::Frame(QUIET),
        ]);
        assert_eq!(actions, [
            Action::Keep(Some(0)),
            Action::KeepPlayer { place: 0, made: b },
            Action::CookPlayerAhead { target: gun, near: Some(the_near(&stage, 0)) },
        ]);
        let (stage, actions) = run(stage, &[
            Event::PlayerMade { lent: false, shows_player: true, made: Some(gun) },
            Event::PlayerKept { place: 1, made: gun },
            Event::Frame(QUIET),
        ]);
        assert_eq!(actions, [Action::KeepPlayer { place: 1, made: gun }], "every kit and weapon made: nothing more");
        // the switch to kit b: its player shown at the next frame
        let (stage_b, actions) = run(stage, &[Event::View { view: view(&b), target: Some(b) }, Event::Frame(QUIET)]);
        assert_eq!(actions, [Action::ShowKept { place: 0, target: b }]);
        assert_eq!(run(stage_b, &[Event::PlayerShown { place: 0 }]).0.shown, Shown::Player(drawn(&b)));
        // to kit c, the same weapon as shown: its kept skin on the player shown, the idle untouched
        let (_, actions) = run(stage, &[Event::View { view: view(&c), target: Some(c) }, Event::Frame(QUIET)]);
        assert_eq!(actions, [Action::Wear { place: 0, target: c }]);
    }

    #[test]
    fn a_kit_takes_the_place_of_a_weapon_of_the_list_but_not_the_pointed_one() {
        let a = kit(&[(HELMET, 100), (FIRST, 700)]);
        let mut b = kit(&[(HELMET, 110), (FIRST, 790)]);
        b.kit = Kit::of(1).unwrap();
        // every place holds a weapon of the list, the pointed one first
        let guns: Vec<(usize, u32)> = (0..PLAYERS as u32).map(|n| (FIRST, 710 + 10 * n)).collect();
        let (mut stage, _) = run(showing(&a), &[near(&guns)]);
        for (place, &(_, id)) in guns.iter().enumerate() {
            stage.players[place] = Some(drawn(&with(&a, &Near { place: ARMOUR as u8, worn: a.worn[FIRST].map(|w| Worn { id, looks: Appearance { dict: (id / 10) as u16, ..w.looks } }).unwrap() })));
        }
        let (stage, actions) = run(stage, &[Event::Server { server: a, view: None, kits: [Some(a), Some(b), None] }, Event::Frame(QUIET)]);
        assert_eq!(actions, [Action::CookPlayerAhead { target: b, near: None }]);
        let (_, actions) = run(stage, &[Event::PlayerMade { lent: false, shows_player: true, made: Some(b) }]);
        assert_eq!(actions, [Action::KeepPlayer { place: 1, made: b }], "the list's second weapon makes room, not the pointed one");
    }

    /// The window's modules: a scope (dict 362) and a muzzle device (dict 401) of the account.
    fn modules(host: u32) -> NearModules {
        let mut modules = [None; MODULES];
        modules[0] = Some(PreviewChange::Put { upgrade: 3, dict: 362, slot: 3 });
        modules[1] = Some(PreviewChange::Put { upgrade: 4, dict: 401, slot: 4 });
        NearModules { host, modules }
    }

    /// On a thread with room for its stages: each step's is a value of its own in this one
    /// function, and a stage holds 320 looks and 256 pieces near.
    #[test]
    fn the_players_of_a_windows_modules_are_made_ahead_kept_and_shown_at_the_click() {
        std::thread::Builder::new().stack_size(64 << 20).spawn(a_windows_modules).unwrap().join().unwrap();
    }

    fn a_windows_modules() {
        let a = kit(&[(HELMET, 100), (FIRST, 700)]);
        let lent = Frame { lent: true, ..QUIET };
        let making = Frame { lent: true, making_player: true, ..QUIET };
        let open = Bench::Open(Open { asked: Some(a), modules: Some(modules(700)), ..Open::NEW });
        let scoped = changed(&a, 700, PreviewChange::Put { upgrade: 3, dict: 362, slot: 3 }).unwrap();
        let muzzled = changed(&a, 700, PreviewChange::Put { upgrade: 4, dict: 401, slot: 4 }).unwrap();
        assert_ne!(drawn(&scoped).hands, drawn(&a).hands, "a module is in the hands' look");
        // the first frame after the window's player is in makes nothing (patch 45 draws it at the
        // bench at a frame that makes no player); then the modules, one at a time, nearest first
        let (stage, actions) =
            run(Stage { bench: open, ..showing(&a) }, &[Event::Frame(lent), Event::Frame(lent), Event::Frame(making)]);
        assert_eq!(actions, [Action::CookChange { change: 0, target: scoped, host: 700 }]);
        // made: not the window's kit, so kept, not shown
        let (stage, actions) = run(stage, &[Event::PlayerMade { lent: true, shows_player: true, made: Some(scoped) }]);
        assert_eq!(actions, [Action::KeepPlayer { place: 0, made: scoped }]);
        let (stage, actions) =
            run(stage, &[Event::PlayerKept { place: 0, made: scoped }, Event::Frame(lent), Event::Frame(lent)]);
        assert_eq!(actions, [Action::CookChange { change: 1, target: muzzled, host: 700 }]);
        let (stage, actions) = run(stage, &[
            Event::Frame(making),
            Event::PlayerMade { lent: true, shows_player: true, made: Some(muzzled) },
            Event::PlayerKept { place: 1, made: muzzled },
            Event::Frame(lent),
            Event::Frame(lent),
        ]);
        assert_eq!(actions, [Action::KeepPlayer { place: 1, made: muzzled }], "every change made: nothing more");
        // the click on the scope: its player is shown at once, in setup_profile
        let (stage, actions) = run(stage, &[Event::Window { asked: Some(scoped), making: false }]);
        assert_eq!(actions, [Action::ShowAsked { place: 0 }]);
        let (stage, actions) = run(stage, &[Event::PlayerShown { place: 0 }, Event::Frame(lent)]);
        assert_eq!(stage.shown, Shown::Player(drawn(&scoped)));
        // from the scoped kit: the muzzle device on it is made, and the scope taken off
        let both = changed(&scoped, 700, PreviewChange::Put { upgrade: 4, dict: 401, slot: 4 }).unwrap();
        assert_eq!(actions, [Action::CookChange { change: 1, target: both, host: 700 }]);
        // the server's answer asks for what is shown: the copy takes it while a player is made
        let (stage, actions) = run(stage, &[Event::Frame(making), Event::Window { asked: Some(scoped), making: true }]);
        assert_eq!(actions, [Action::Mirror]);
        // a click on the muzzle device while that player is made: held, then the player made
        // (not the one held) kept, and the held one made the game's way
        let (stage, actions) = run(stage, &[Event::Window { asked: Some(both), making: true }]);
        assert_eq!(actions, [Action::Hold]);
        let (stage, actions) = run(stage, &[
            Event::PlayerMade { lent: true, shows_player: true, made: Some(both) },
        ]);
        assert_eq!(actions, [Action::Swap], "the player made is the one held: shown");
        let (stage, actions) = run(stage, &[Event::Frame(lent)]);
        assert_eq!(actions, [Action::MirrorHeld], "the held kit is shown: the copy takes it");
        let (stage, actions) = run(stage, &[Event::Given, Event::Window { asked: Some(muzzled), making: true }]);
        assert_eq!(actions, [Action::Hold]);
        let (stage, actions) = run(stage, &[Event::Frame(lent)]);
        assert_eq!(actions, [Action::ShowHeld { place: 1 }], "the held kit's player is kept");
        let (stage, actions) = run(stage, &[Event::PlayerShown { place: 1 }, Event::Given, Event::Frame(lent)]);
        assert_eq!(stage.shown, Shown::Player(drawn(&muzzled)));
        // the scope on it again (its player went with the swap that showed the muzzle device)
        assert_eq!(actions, [Action::CookChange { change: 0, target: both, host: 700 }]);
        // the window closed: every player made ahead goes
        let (stage, actions) = run(stage, &[Event::Frame(QUIET)]);
        assert_eq!((stage.bench, stage.players, actions), (Bench::Closed, [None; PLAYERS], vec![Action::ForgetPlayers]));
    }

    #[test]
    fn all_model_changes_are_kept_even_with_the_scope_filter_open() {
        crate::vostok::part_sets::kept_for_tests(crate::part_sets::stk2_and_rpd());
        let host = 22960;
        let target = kit(&[(FIRST, host)]);
        let open = Open { asked: Some(target), modules: Some(modules(host)), ..Open::NEW };
        let parts: Vec<_> = open.alternatives().take(4).map(|(n, t)| {
            let looks = t.worn[FIRST].unwrap().looks;
            assert_eq!(looks.dict, 2296);
            let id = crate::vostok::part_sets::with(|sets| {
                sets.fits(looks.dict).find(|&fit| looks.parts.has(fit)).unwrap().part
            });
            (n, id)
        }).collect();
        assert_eq!(parts, [(31, 2682), (32, 2683), (33, 2685), (34, 2686)]);
    }

    #[test]
    fn a_change_is_made_as_patch_48_makes_it() {
        let a = kit(&[(HELMET, 100), (FIRST, 700)]);
        let scoped = changed(&a, 700, PreviewChange::Put { upgrade: 3, dict: 362, slot: 3 }).unwrap();
        let held = scoped.worn[FIRST].unwrap().looks.upgrades;
        assert_eq!(held.as_slice().len(), 1);
        // put again: nothing changes; taken off: the weapon as it was
        assert_eq!(changed(&scoped, 700, PreviewChange::Put { upgrade: 3, dict: 362, slot: 3 }), Some(scoped));
        assert_eq!(changed(&scoped, 700, PreviewChange::TakeOff { upgrade: 3, dict: 362 }), Some(a));
        // another weapon than the window's: nothing
        assert_eq!(changed(&a, 710, PreviewChange::Put { upgrade: 3, dict: 362, slot: 3 }), None);
        // the window's changes: the modules told, then what the weapon holds, taken off
        let open = Open { asked: Some(scoped), modules: Some(modules(700)), ..Open::NEW };
        let changes: Vec<_> = open.changes().map(|(n, _)| n).collect();
        assert_eq!(changes, [0, 1, MODULES + 3]);
    }
}
