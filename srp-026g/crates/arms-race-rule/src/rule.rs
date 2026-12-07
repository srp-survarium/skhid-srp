//! Arms Race (mode 20, "FFA: Arms Race"; `docs/notes/arms-race.md`): the rule, apart from the
//! game. Every place climbs the match's ladder of [`GUNS`] guns, strongest first: [`KILLS_A_GUN`]
//! kills with its gun move it to the next, the last gun's second kill puts the battery in its hands,
//! and one kill by the battery's strike wins the match.
//!
//! The game's side (exe patch `arms_race`) turns each kill into an [`Event`], acts on the
//! [`Action`]s (the next gun, the battery, the end), and writes the state into the world
//! ([`Rule::fields`]); srp and the world check read it back ([`Rule::read_back`]). No pointer into
//! the game, no static storage, no allocation: every game computes the same.
//!
//! This one file is the rule: srp-validate compiles it in by path (`srp_validate::arms_race_rule`),
//! so it names nothing outside itself and `core`.

use core::ffi::CStr;

/// The roster places a world keeps.
pub const PLACES: usize = 20;
/// The guns of a ladder.
pub const GUNS: usize = 15;
/// The kills a gun of the ladder takes (the owner, 2026-12-03: "with each they have to make 2
/// kills").
pub const KILLS_A_GUN: u8 = 2;
/// The ladder kills that reach the battery: every gun's.
pub const BATTERY_PROGRESS: u8 = (GUNS as u8).wrapping_mul(KILLS_A_GUN);
/// The rungs of the ladder: each gun, then the battery.
pub const RUNGS: u8 = GUNS as u8 + 1;

/// The kills that win: two with each gun, one with the battery.
pub const LADDER_KILLS: u8 = BATTERY_PROGRESS + 1;

/// A roster place, 0..20.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Place(u8);

impl Place {
    pub const fn new(raw: u8) -> Option<Place> {
        if (raw as usize) < PLACES { Some(Place(raw)) } else { None }
    }

    pub const fn get(self) -> u8 {
        self.0
    }

    pub const fn index(self) -> usize {
        self.0 as usize
    }

    /// Every place, 0 first.
    pub fn all() -> impl Iterator<Item = Place> {
        (0..PLACES as u8).map(Place)
    }
}

/// A gun of the ladder: its place on it, 0 the first (the strongest) to 14 the last.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Gun(u8);

impl Gun {
    pub const FIRST: Gun = Gun(0);
    pub const LAST: Gun = Gun(GUNS as u8 - 1);

    pub const fn new(raw: u8) -> Option<Gun> {
        if (raw as usize) < GUNS { Some(Gun(raw)) } else { None }
    }

    pub const fn get(self) -> u8 {
        self.0
    }

    pub const fn index(self) -> usize {
        self.0 as usize
    }

    /// The gun after it; none after the last.
    pub const fn next(self) -> Option<Gun> {
        Gun::new(self.0.wrapping_add(1))
    }
}

/// The kills a place has made with its gun of the ladder, fewer than [`KILLS_A_GUN`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GunKills {
    None,
    One,
}

impl GunKills {
    pub const fn count(self) -> u8 {
        match self {
            GunKills::None => 0,
            GunKills::One => 1,
        }
    }
}

/// Where a place is on the ladder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Rung {
    /// Its gun, and the kills made with it.
    Gun { gun: Gun, kills: GunKills },
    /// The battery in its hands: one kill by its strike wins.
    Battery,
}

impl Rung {
    /// Where every place starts, a late joiner too.
    pub const FIRST: Rung = Rung::Gun { gun: Gun::FIRST, kills: GunKills::None };

    /// Its number, 1 (the first gun) to [`RUNGS`] (the battery): what Tab shows.
    pub const fn number(self) -> u8 {
        match self {
            Rung::Gun { gun, .. } => gun.0.wrapping_add(1),
            Rung::Battery => RUNGS,
        }
    }

    /// The kills it still takes to leave it (the battery's one wins).
    pub const fn kills_to_go(self) -> u8 {
        match self {
            Rung::Gun { kills, .. } => KILLS_A_GUN.saturating_sub(kills.count()),
            Rung::Battery => 1,
        }
    }

    /// How far up the ladder it is: the ladder kills made to reach it, 0 to `GUNS x KILLS_A_GUN`.
    /// The standing orders places by it.
    pub const fn progress(self) -> u8 {
        match self {
            Rung::Gun { gun, kills } => gun.0.wrapping_mul(KILLS_A_GUN).wrapping_add(kills.count()),
            Rung::Battery => BATTERY_PROGRESS,
        }
    }

    /// The rung after one more ladder kill on it; none on the battery (that kill wins).
    const fn after_kill(self) -> Option<Rung> {
        match self {
            Rung::Gun { gun, kills: GunKills::None } => Some(Rung::Gun { gun, kills: GunKills::One }),
            Rung::Gun { gun, kills: GunKills::One } => match gun.next() {
                Some(next) => Some(Rung::Gun { gun: next, kills: GunKills::None }),
                None => Some(Rung::Battery),
            },
            Rung::Battery => None,
        }
    }

    /// Its byte in the world: the progress (0..=30).
    pub const fn byte(self) -> u8 {
        self.progress()
    }

    /// The rung of a world's byte.
    pub const fn of_byte(byte: u8) -> Option<Rung> {
        if byte == BATTERY_PROGRESS {
            return Some(Rung::Battery);
        }
        let Some(gun) = Gun::new(byte / KILLS_A_GUN) else { return None };
        let kills = if byte.is_multiple_of(KILLS_A_GUN) { GunKills::None } else { GunKills::One };
        Some(Rung::Gun { gun, kills })
    }
}

/// What made a kill, as the game tells it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Weapon {
    /// A shot or a stock strike of the ladder's gun `Gun` (by its kind, whoever's copy it is).
    Ladder(Gun),
    /// The battery's strike (patch 143).
    BatteryStrike,
    /// Anything else: a grenade, a trap, an anomaly, a fall, a gun of no ladder.
    Other,
}

/// What the match has come to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Outcome {
    Playing,
    /// A place's battery strike killed: the match is over, its standing kept.
    Won(Place),
}

/// What the rule is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Event {
    /// `killer` killed `victim` with `weapon` (in play: the time rule's "in play" alone).
    Kill { killer: Place, victim: Place, weapon: Weapon },
}

/// What the game does after an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    /// `place` is on a new gun or the battery: its hands take it at once.
    Arm { place: Place, rung: Rung },
    /// `place` won: the match ends.
    Won { place: Place },
}

/// The rule's state: each place's rung and the outcome.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rule {
    rungs: [Rung; PLACES],
    outcome: Outcome,
}

impl Default for Rule {
    fn default() -> Self {
        Rule::NEW
    }
}

impl Rule {
    /// A match's start: every place on the first gun, nobody won.
    pub const NEW: Rule = Rule { rungs: [Rung::FIRST; PLACES], outcome: Outcome::Playing };

    pub fn rung(&self, place: Place) -> Rung {
        // A place is under PLACES: always there.
        self.rungs.get(place.index()).copied().unwrap_or(Rung::FIRST)
    }

    pub const fn outcome(&self) -> Outcome {
        self.outcome
    }

    /// The kills `place` made that counted for the ladder: two a gun climbed, one more on its gun,
    /// the battery's strike that won the 31st ([`LADDER_KILLS`]). What Tab and the results show (the
    /// owner, 2026-12-03: "enough to just show number of kills"), and what they rank by.
    pub fn ladder_kills(&self, place: Place) -> u8 {
        match self.outcome {
            Outcome::Won(winner) if winner == place => LADDER_KILLS,
            _ => self.rung(place).progress(),
        }
    }

    /// The state after `event`, and what the game is to do. A kill counts for the ladder when it is
    /// another place's, made with the killer's own rung's weapon (its gun of the ladder, or on the
    /// battery the strike), while nobody has won; any other changes nothing.
    pub fn step(&self, event: Event) -> (Rule, Option<Action>) {
        let unchanged = (*self, None);
        let Outcome::Playing = self.outcome else { return unchanged };
        match event {
            Event::Kill { killer, victim, weapon } => {
                if killer == victim {
                    return unchanged;
                }
                let rung = self.rung(killer);
                let counts = match (rung, weapon) {
                    (Rung::Gun { gun, .. }, Weapon::Ladder(used)) => gun == used,
                    (Rung::Battery, Weapon::BatteryStrike) => true,
                    _ => false,
                };
                if !counts {
                    return unchanged;
                }
                let mut next = *self;
                match rung.after_kill() {
                    None => {
                        next.outcome = Outcome::Won(killer);
                        (next, Some(Action::Won { place: killer }))
                    }
                    Some(after) => {
                        if let Some(rung) = next.rungs.get_mut(killer.index()) {
                            *rung = after;
                        }
                        let armed = match (rung, after) {
                            (Rung::Gun { gun, .. }, Rung::Gun { gun: now, .. }) if gun == now => None,
                            _ => Some(Action::Arm { place: killer, rung: after }),
                        };
                        (next, armed)
                    }
                }
            }
        }
    }

    /// The places of the first `places` with the most progress, at least one ladder kill: the
    /// winners when the time runs out (ties share); a won match's winner alone.
    pub fn leaders(&self, places: u8) -> impl Iterator<Item = Place> + '_ {
        let count = usize::from(places).min(PLACES);
        let top = self.rungs.iter().take(count).map(|rung| rung.progress()).max().unwrap_or(0);
        let outcome = self.outcome;
        Place::all().take(count).filter(move |&place| match outcome {
            Outcome::Won(winner) => place == winner,
            Outcome::Playing => top > 0 && self.rung(place).progress() == top,
        })
    }

    /// Whether every place from `places` on is where a match starts (no such place has played).
    pub fn untouched_from(&self, places: u8) -> bool {
        self.rungs.iter().skip(usize::from(places)).all(|&rung| rung == Rung::FIRST)
    }
}

/// A field's value as the game's writers take it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Value {
    U8(u8),
    U16(u16),
}

/// A field of the state in the wire's order: its name for the game's hash-mismatch dump, and its
/// value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Field {
    pub name: &'static CStr,
    pub value: Value,
}

/// Why bytes are no state of the rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WireError {
    Short,
    /// A rung's byte past the battery's.
    Rung,
    /// A winner past the places, or one not on the battery.
    Winner,
    /// `m_size` is not the rule's.
    Size,
}

/// The rule read back from the end of the bytes before the kd stats.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadBack {
    /// Where the rule starts in the bytes.
    pub at: usize,
    pub rule: Rule,
}

const RUNG: [&CStr; PLACES] = [
    c"m_rung[0]",
    c"m_rung[1]",
    c"m_rung[2]",
    c"m_rung[3]",
    c"m_rung[4]",
    c"m_rung[5]",
    c"m_rung[6]",
    c"m_rung[7]",
    c"m_rung[8]",
    c"m_rung[9]",
    c"m_rung[10]",
    c"m_rung[11]",
    c"m_rung[12]",
    c"m_rung[13]",
    c"m_rung[14]",
    c"m_rung[15]",
    c"m_rung[16]",
    c"m_rung[17]",
    c"m_rung[18]",
    c"m_rung[19]",
];

/// The bytes of the state before `m_size`: a rung each place, the winner.
pub const BYTES: usize = PLACES + 1;

/// The state's bytes in a world: the rules blob, between the respawn rule (with Free for all's
/// spawn history) and the kd stats.
///
/// | size | field | domain |
/// |---|---|---|
/// | u8 x 20 | `m_rung[place]`: the ladder kills made to reach it ([`Rung::progress`]) | 0 to 30 (the battery) |
/// | u8 | `m_winner`: 0 none, else the winner's place + 1 | 0 to 20, a winner on the battery |
/// | u16 | `m_size`: the bytes before it of this rule (21) | |
impl Rule {
    /// The fields before `m_size`, in order.
    pub fn fields(&self, field: &mut impl FnMut(Field)) {
        for (&name, rung) in RUNG.iter().zip(self.rungs) {
            field(Field { name, value: Value::U8(rung.byte()) });
        }
        let winner = match self.outcome {
            Outcome::Playing => 0,
            Outcome::Won(place) => place.get().wrapping_add(1),
        };
        field(Field { name: c"m_winner", value: Value::U8(winner) });
    }

    /// The last field: the rule's bytes before it.
    pub fn size_field(size: u16) -> Field {
        Field { name: c"m_size", value: Value::U16(size) }
    }

    /// The state from the start of `bytes` (before `m_size`): the state and the bytes it took.
    pub fn read_head(bytes: &[u8]) -> Result<(Rule, usize), WireError> {
        let own = bytes.get(..BYTES).ok_or(WireError::Short)?;
        let mut rule = Rule::NEW;
        for (rung, &byte) in rule.rungs.iter_mut().zip(own) {
            *rung = Rung::of_byte(byte).ok_or(WireError::Rung)?;
        }
        rule.outcome = match own.get(PLACES).copied().ok_or(WireError::Short)? {
            0 => Outcome::Playing,
            byte => {
                let winner = Place::new(byte.wrapping_sub(1)).ok_or(WireError::Winner)?;
                if rule.rung(winner) != Rung::Battery {
                    return Err(WireError::Winner);
                }
                Outcome::Won(winner)
            }
        };
        Ok((rule, BYTES))
    }

    /// The rule that ends `bytes` (the rules section's bytes before the kd stats), by its last
    /// field.
    pub fn read_back(bytes: &[u8]) -> Result<ReadBack, WireError> {
        let trailer = bytes.len().checked_sub(2).ok_or(WireError::Short)?;
        let size = bytes.get(trailer..).and_then(|b| b.first_chunk::<2>()).ok_or(WireError::Short)?;
        let size = usize::from(u16::from_le_bytes(*size));
        let at = trailer.checked_sub(size).ok_or(WireError::Size)?;
        let own = bytes.get(at..trailer).ok_or(WireError::Size)?;
        let (rule, used) = Rule::read_head(own)?;
        if used != own.len() {
            return Err(WireError::Size);
        }
        Ok(ReadBack { at, rule })
    }
}

/// The options' srp entry of an Arms Race match (tag [`Ladder::TAG`]): the match's ladder, which
/// the match server draws and writes, and the exe and the world check parse once.
///
/// | size | field | domain |
/// |---|---|---|
/// | u8 | version | 1 |
/// | 15 x (u16, u16, u8, u8) | each gun of the ladder, the first first: its dict id, its ammunition's dict id, the gun's item and the ammunition's item in every profile | items under [`MAX_ITEMS`], each gun its own item, no gun's item an ammunition's |
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Ladder {
    rungs: [LadderGun; GUNS],
}

/// A gun of the ladder as the profiles hold it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LadderGun {
    /// The gun's dict id.
    pub gun: u16,
    /// Its ammunition's dict id.
    pub ammo: u16,
    /// The gun's item in every profile of the match.
    pub gun_item: u8,
    /// The ammunition's item in every profile of the match.
    pub ammo_item: u8,
}

/// The items a profile holds at most (the game's table, unchecked by it: `static_info.md`).
pub const MAX_ITEMS: u8 = 69;

/// Why an entry is no ladder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LadderError {
    /// Not the entry's length or version.
    Shape,
    /// An item past a profile's.
    Item,
    /// Two guns on one item, or a gun on an ammunition's item.
    Shared,
}

impl Ladder {
    /// The entry's tag in srp's block after the options.
    pub const TAG: u8 = 11;
    pub const VERSION: u8 = 1;
    /// The entry's length.
    pub const LEN: usize = 1 + GUNS * 6;

    /// A ladder of `guns`, the first first, if its items are a ladder's.
    pub fn new(guns: [LadderGun; GUNS]) -> Result<Ladder, LadderError> {
        for (at, gun) in guns.iter().enumerate() {
            if gun.gun_item >= MAX_ITEMS || gun.ammo_item >= MAX_ITEMS {
                return Err(LadderError::Item);
            }
            let shared = guns.iter().enumerate().any(|(other_at, other)| {
                (other_at != at && other.gun_item == gun.gun_item) || other.ammo_item == gun.gun_item
            });
            if shared {
                return Err(LadderError::Shared);
            }
        }
        Ok(Ladder { rungs: guns })
    }

    pub fn gun(&self, gun: Gun) -> LadderGun {
        // A gun is under GUNS: always there.
        self.rungs.get(gun.index()).copied().unwrap_or(LadderGun { gun: 0, ammo: 0, gun_item: 0, ammo_item: 0 })
    }

    pub fn guns(&self) -> impl Iterator<Item = (Gun, LadderGun)> + '_ {
        self.rungs.iter().enumerate().filter_map(|(at, &rung)| Some((Gun::new(at as u8)?, rung)))
    }

    /// The gun of the ladder whose dict id is `dict_id`, if any.
    pub fn of_dict_id(&self, dict_id: u16) -> Option<Gun> {
        self.guns().find(|(_, rung)| rung.gun == dict_id).map(|(gun, _)| gun)
    }

    /// The entry's bytes (after its tag and length).
    pub fn bytes(&self) -> [u8; Ladder::LEN] {
        let mut out = [0u8; Ladder::LEN];
        let Some((version, rest)) = out.split_first_mut() else { return out };
        *version = Ladder::VERSION;
        for (chunk, rung) in rest.chunks_exact_mut(6).zip(&self.rungs) {
            if let [g0, g1, a0, a1, gun_item, ammo_item] = chunk {
                [*g0, *g1] = rung.gun.to_le_bytes();
                [*a0, *a1] = rung.ammo.to_le_bytes();
                *gun_item = rung.gun_item;
                *ammo_item = rung.ammo_item;
            }
        }
        out
    }

    /// The ladder of an entry's bytes (after its tag and length).
    pub fn parse(bytes: &[u8]) -> Result<Ladder, LadderError> {
        let Some((&version, rest)) = bytes.split_first() else { return Err(LadderError::Shape) };
        if bytes.len() != Ladder::LEN || version != Ladder::VERSION {
            return Err(LadderError::Shape);
        }
        let mut guns = [LadderGun { gun: 0, ammo: 0, gun_item: 0, ammo_item: 0 }; GUNS];
        for (gun, chunk) in guns.iter_mut().zip(rest.chunks_exact(6)) {
            if let &[g0, g1, a0, a1, gun_item, ammo_item] = chunk {
                *gun = LadderGun { gun: u16::from_le_bytes([g0, g1]), ammo: u16::from_le_bytes([a0, a1]), gun_item, ammo_item };
            }
        }
        Ladder::new(guns)
    }
}
