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
use crate::vostok::lobby_dress::{
    self as engine, ARMOUR, Appearance, Frame, KEEP, NEAR, Near, PLAYERS, Ready, Setup, Sharp, SkinEnd, Target, ViewKit,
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
    /// The account's kits as the server has them: each one not shown is made ahead (a kit switch).
    kits: [Option<Target>; 3],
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
    /// setup_profile for an open upgrade window.
    Window(Option<Target>),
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
    /// A kit's player could not be asked for ahead: that kit is not made ahead again until the
    /// server sends the kits again.
    KitNotMade(engine::Kit),
    /// The made player was kept at this place, or could not be; a kept one was shown.
    PlayerKept { place: usize, made: Target },
    PlayerShown { place: usize },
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
        kits: [None; 3],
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
                (!making_player && self.kept_player(&want).is_none() && self.player_room().is_some())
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
                (!making_player && self.kept_player(&want).is_none() && self.kit_room().is_some())
                    .then_some(Action::CookPlayerAhead { target: *kit, near: None })
            }
        };
        let others = self.kits.iter().flatten().filter(|kit| kit.kit != target.kit);
        others.clone().find_map(kit).or_else(|| near.find_map(piece))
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

    /// The place a player made ahead takes: a free one, else one whose weapon the player is no
    /// longer near and that draws no kit of the account.
    fn player_room(&self) -> Option<usize> {
        let near = |hands: &Hands| self.near.iter().flatten().any(|near| usize::from(near.place) == ARMOUR && hands.0 == Some(near.worn.looks));
        let kit = |kept: &Drawn| self.kits.iter().flatten().any(|kit| drawn(kit) == *kept);
        self.players.iter().position(|kept| kept.is_none_or(|kept| !near(&kept.hands) && !kit(&kept)))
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
        Event::Window(asked) => match (asked, stage.shown) {
            (Some(asked), Shown::Player(shown)) if drawn(&asked) == shown => {
                stage.copy = Some(named(&asked));
                Some(Action::Mirror)
            }
            _ => None,
        },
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
            match stage.target {
                Some(target) if !frame.lent => {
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
            let wanted = match (stage.shown, stage.target, drawn_made) {
                _ if lent || !shows_player => true,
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
            } else {
                // a player not asked for now, other than the shown one: kept, to be shown at a
                // click on its weapon or a switch to its kit
                let is_kit = drawn_made.is_some_and(|made| stage.kits.iter().flatten().any(|kit| drawn(kit) == made));
                let room = if is_kit { stage.kit_room() } else { stage.player_room() };
                match (made, stage.shown, room) {
                    (Some(made), Shown::Player(shown), Some(place)) if drawn(&made) != shown => {
                        Some(Action::KeepPlayer { place, made })
                    }
                    _ => Some(Action::Drop),
                }
            }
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
        Event::PlayerCancelled => {
            stage.shown = Shown::Nothing;
            stage.copy = None;
            None
        }
        Event::Leaving | Event::Hidden => {
            stage.kept = [None; KEEP];
            stage.players = [None; PLAYERS];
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
            _ => return Flow::Continue,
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
        Some(Setup::Lent { asked, window }) => {
            if take(thread, Event::Window(asked)) == Some(Action::Mirror) {
                window.mirror();
            }
            Flow::Continue
        }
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
        timing(thread, |t| t.asked(thread, "a player asked for"));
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
            match character.cook_player(&target) {
                Ok(()) => timing(thread, |t| t.said(if near.is_some() { "a player ahead asked for" } else { "a kit's player ahead asked for" })),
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
                STAGE.with(thread, |stage| {
                    if let Some(room) = stage.players.get_mut(place) {
                        *room = None;
                    }
                });
                Some(Err((target, why)))
            }
        },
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

/// Every frame of the game (the timing's): for 30 s from a match's connect, the streamed
/// textures' slots as they change, with the time since the looks were let go.
pub fn on_game_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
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

/// From the combined model's end to the skin query's end: what the resources' threads do then is
/// logged (at most this many lines a skin).
static AFTER_MODEL: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
const AFTER_MODEL_LINES: u32 = 300;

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
    AFTER_MODEL.store(0, Ordering::Release);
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
        timed("the player made", Timing::since(thread, self.asked), " after it was asked for");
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
            target.worn[place] = Some(Worn { id, looks: Appearance { dict: (id / 10) as u16, upgrades: Records::default() } });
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
            Event::Window(Some(gun)),
            Event::Frame(lent),
            Event::PlayerMade { lent: true, shows_player: true, made: Some(gun) },
            Event::Frame(lent),
        ]);
        assert_eq!(actions, [Action::Swap]);
        assert_eq!(stage.shown, Shown::Player(drawn(&gun)));
        // the window asks for what is shown: the shown copy takes it, nothing is made
        assert_eq!(run(stage, &[Event::Window(Some(gun))]).1, [Action::Mirror]);
        // the window closed: the target (the account's kit) is shown again, one player
        let (_, actions) = run(stage, &[Event::Frame(QUIET)]);
        assert_eq!(actions, [Action::CookPlayer(a)]);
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
            let looks = Appearance { dict: (id / 10) as u16, upgrades: Records::default() };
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
        let making = Frame { making_player: true, ..QUIET };
        // the held weapon is near too (the list shows it): nothing to make for it
        let (stage, actions) = run(showing(&a), &[near(&[(FIRST, 700), (FIRST, 710)]), Event::Frame(QUIET), Event::Frame(making)]);
        assert_eq!(actions, [Action::CookPlayerAhead { target: gun, near: Some(the_near(&stage, 1)) }], "one player at a time");
        // made: not asked for now, so kept and not shown
        let (stage, actions) = run(stage, &[Event::PlayerMade { lent: false, shows_player: true, made: Some(gun) }]);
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
}
