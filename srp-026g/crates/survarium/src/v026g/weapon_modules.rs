//! A weapon's fitted modules, for srp's servers: the one owner of the
//! modules table and the one fit check (`docs/notes/attachments.md`).
//!
//! The table is game data (`gameplay/weapon_modules.srpm`, the
//! `weapon-modules` crate's format): which guns there are, which modules
//! each takes as a scope, a muzzle device or a grip, and how they stand on
//! it. The game draws by it; the servers ask it one thing, whether a weapon
//! may be fitted so, with the same `resolve` the game runs:
//!
//! - [`Modules::check`]: a weapon and what it would hold in its kit's slots
//!   3, 4, 5 and 6 ([`Fitted`]), to `Ok` or why not ([`Unfit`]). Every fit
//!   check (a scope's, a muzzle device's, a grip's, a second sight's; an
//!   attach, an account's load, a shop's list) calls this and nothing else;
//! - [`Modules::kinds`], [`Modules::takes`]: the kinds a module is fitted as
//!   on a weapon (an optic may be its scope and its second sight), each the
//!   slot its record goes in ([`slot_of`]);
//! - [`Modules::fits`]: what a weapon takes, for a list.
//!
//! A weapon item is a gun of the table, or a form of a part set of the
//! dictionary ([`super::dictionary::PartSet`]): its own record when the
//! table has one (a body with its part in it: the AK-74's paired magazine),
//! else its set's base gun, wearing those of its parts that gun takes as
//! parts worn (what its config names, `data/srp_gun` and `data/srp_parts`).
//! Every question above is asked of that gun with those parts on it.
//!
//! Game data without the table has no gun: nothing is fitted to anything
//! through it, whatever the server's code.

use std::sync::OnceLock;

use weapon_modules::{DictId, Gun, Look, Malformed, Table, Wanted, resolve};
pub use weapon_modules::{Kind, Refusal, Side};

use super::dictionary::Dictionary;

use super::game_data::{self, GameDataError, GameFiles};
use super::scopes::SCOPE_SLOT;
use super::weapon_kit::{self, GRIP_SLOT, MUZZLE_SLOT, SECOND_SIGHT_SLOT};

/// The table's file in the game data (the game asks for it under
/// `resources/`).
pub const TABLE_PATH: &str = "gameplay/weapon_modules.srpm";

/// The kit slot a module of `kind` is held in on a weapon
/// ([`super::weapon_kit`]).
pub fn slot_of(kind: Kind) -> u8 {
    match kind {
        Kind::Scope => SCOPE_SLOT,
        Kind::Muzzle => MUZZLE_SLOT,
        Kind::Grip => GRIP_SLOT,
        Kind::SecondSight => SECOND_SIGHT_SLOT,
    }
}

/// A second sight's side by its record's value (the kit's [`weapon_kit::Side`]);
/// None for a value that is no side.
pub fn side_of(value: u64) -> Option<Side> {
    weapon_kit::Side::of_value(value).map(|side| match side {
        weapon_kit::Side::Left => Side::Left,
        weapon_kit::Side::Right => Side::Right,
    })
}

/// A second sight's record value for `side`.
pub fn side_value(side: Side) -> u64 {
    match side {
        Side::Left => weapon_kit::Side::Left.value(),
        Side::Right => weapon_kit::Side::Right.value(),
    }
}

/// The kind a weapon's kit slot holds, for the four that hold a module.
pub fn kind_of_slot(slot: u8) -> Option<Kind> {
    Kind::ALL.into_iter().find(|&kind| slot_of(kind) == slot)
}

/// What a weapon holds, or would hold, in its kit's slots 3, 4, 5 and 6:
/// each a module's dict id (the record's own, what its item's modification
/// sets `srp_scope`, `srp_muzzle` or `srp_grip` to), and the second sight's
/// side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Fitted {
    pub scope: Option<u16>,
    pub muzzle: Option<u16>,
    pub grip: Option<u16>,
    pub second_sight: Option<(u16, Side)>,
}

impl Fitted {
    pub fn of(&self, kind: Kind) -> Option<u16> {
        match kind {
            Kind::Scope => self.scope,
            Kind::Muzzle => self.muzzle,
            Kind::Grip => self.grip,
            Kind::SecondSight => self.second_sight.map(|(module, _)| module),
        }
    }

    /// This, with `module` (or nothing) as its `kind`; a second sight keeps
    /// the side it had, the left one for a new one.
    pub fn with(mut self, kind: Kind, module: Option<u16>) -> Fitted {
        match kind {
            Kind::Scope => self.scope = module,
            Kind::Muzzle => self.muzzle = module,
            Kind::Grip => self.grip = module,
            Kind::SecondSight => {
                let side = self.second_sight.map_or(Side::Left, |(_, side)| side);
                self.second_sight = module.map(|module| (module, side));
            }
        }
        self
    }

    /// This, with its second sight (if any) on `side`.
    pub fn on_side(mut self, side: Side) -> Fitted {
        self.second_sight = self.second_sight.map(|(module, _)| (module, side));
        self
    }

    pub fn is_empty(&self) -> bool {
        *self == Fitted::default()
    }
}

/// Why a weapon may not be fitted so.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unfit {
    /// The weapon is no gun of the table (or the game data has no table):
    /// it takes nothing.
    NoGun,
    /// The gun's own rules refuse it (`weapon_modules::resolve`): no such
    /// fit of that kind, no slot for it, a slot another fitted module or
    /// its carrier takes.
    Refused(Refusal),
}

/// A form of a part set: the gun it is, and the parts it wears.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Worn {
    gun: u16,
    look: Look,
}

/// The modules table of a game data, or none, and the forms that wear parts.
#[derive(Clone, Copy)]
pub struct Modules {
    table: Option<Table<'static>>,
    /// By the form's dict id (sorted).
    worn: &'static [(u16, Worn)],
}

impl Modules {
    /// Game data without the table.
    pub const NONE: Modules = Modules { table: None, worn: &[] };

    /// The players' game data's ([`game_data::shared`]), read once. A table
    /// that does not parse stops the server: the game would refuse it too,
    /// and every fitted weapon would be drawn stock.
    pub fn shared() -> &'static Modules {
        static SHARED: OnceLock<Modules> = OnceLock::new();
        SHARED.get_or_init(|| {
            let modules = Modules::of(game_data::shared())
                .unwrap_or_else(|why| panic!("{TABLE_PATH} does not parse: {why:?}"))
                .with_forms(Dictionary::shared());
            match &modules.table {
                Some(table) => log::info!(
                    "weapon modules: {} gun(s) of {TABLE_PATH}",
                    table.guns().count()
                ),
                None => log::info!(
                    "weapon modules: the game data has no {TABLE_PATH}: nothing is fitted to any weapon"
                ),
            }
            modules
        })
    }

    /// The table of `data`; none when it has no such file.
    pub fn of<F: GameFiles + ?Sized>(data: &F) -> Result<Modules, Malformed> {
        match data.file(TABLE_PATH) {
            Some(bytes) => Modules::parse(bytes.to_vec()),
            None => Ok(Modules::NONE),
        }
    }

    /// The table in `bytes`, which are kept for the process's life (a table
    /// is read once a game data).
    pub fn parse(bytes: Vec<u8>) -> Result<Modules, Malformed> {
        let bytes: &'static [u8] = Box::leak(bytes.into_boxed_slice());
        Ok(Modules {
            table: Some(Table::parse(bytes)?),
            worn: &[],
        })
    }

    /// These, with the forms of `dictionary`'s part sets (kept for the
    /// process's life, as the table): each its own gun of the table when it
    /// has one (a body with its part in it: the AK-74's, the RPD's bipod),
    /// else its set's base, wearing the parts it holds that this gun takes
    /// as parts worn. A form of a table without that base wears nothing.
    pub fn with_forms(self, dictionary: &Dictionary) -> Modules {
        let mut worn = Vec::new();
        for set in &dictionary.part_sets {
            for &form in &set.forms[1..] {
                let gun = if self.own_gun(form).is_some() { form } else { set.base() };
                let Some(own) = self.own_gun(gun) else { continue };
                let parts = set.parts(form).into_iter().filter_map(|(_, part)| DictId::new(part));
                let look = Look::of(parts.filter(|&part| own.part(part).is_some()))
                    .expect("a set has fewer slots than a gun wears parts");
                worn.push((form, Worn { gun, look }));
            }
        }
        worn.sort_unstable_by_key(|(form, _)| *form);
        Modules { worn: Vec::leak(worn), ..self }
    }

    fn own_gun(&self, weapon: u16) -> Option<Gun<'_>> {
        self.table.as_ref()?.gun(DictId::new(weapon)?)
    }

    /// The gun `weapon` is and the parts it wears.
    fn gun(&self, weapon: u16) -> Option<(Gun<'_>, Look)> {
        match self.worn.binary_search_by_key(&weapon, |(form, _)| *form) {
            Ok(at) => Some((self.own_gun(self.worn[at].1.gun)?, self.worn[at].1.look)),
            Err(_) => Some((self.own_gun(weapon)?, Look::default())),
        }
    }

    /// Whether `weapon` is a gun of the table: one that may take anything.
    pub fn is_gun(&self, weapon: u16) -> bool {
        self.gun_fits(weapon).is_some()
    }

    /// The kinds `module` is fitted as on `weapon`, in [`Kind::ALL`]'s
    /// order; empty when the weapon takes no such module.
    pub fn kinds(&self, weapon: u16, module: u16) -> Vec<Kind> {
        let fits = self.gun_fits(weapon).unwrap_or_default();
        Kind::ALL.into_iter().filter(|kind| fits.contains(&(module, *kind))).collect()
    }

    /// Whether `weapon` takes `module` as a `kind`.
    pub fn takes(&self, weapon: u16, module: u16, kind: Kind) -> bool {
        self.gun_fits(weapon).is_some_and(|fits| fits.contains(&(module, kind)))
    }

    /// Whether some gun takes `module` (as any kind): an item of the
    /// modules, which the shop sells as one ([`super::prices`]).
    pub fn is_module(&self, module: u16) -> bool {
        self.table.as_ref().is_some_and(|table| {
            table
                .guns()
                .any(|gun| gun.fits().any(|fit| fit.dict().get() == module))
        })
    }

    /// Every module `weapon` takes, each with the kind it is fitted as, in
    /// the table's order; empty for a weapon that is no gun of it.
    pub fn fits(&self, weapon: u16) -> Vec<(u16, Kind)> {
        self.gun_fits(weapon).unwrap_or_default()
    }

    fn gun_fits(&self, weapon: u16) -> Option<Vec<(u16, Kind)>> {
        let (gun, _) = self.gun(weapon)?;
        Some(
            gun.fits()
                .filter_map(|module| match module.role() {
                    weapon_modules::Role::Fitted(kind) => Some((module.dict().get(), kind)),
                    _ => None,
                })
                .collect(),
        )
    }

    /// The one fit check: whether `weapon` may hold `fitted`, by the gun's
    /// own rules, with the parts it wears. Nothing fitted is always fine, on
    /// any weapon.
    pub fn check(&self, weapon: u16, fitted: Fitted) -> Result<(), Unfit> {
        if fitted.is_empty() {
            return Ok(());
        }
        let (gun, look) = self.gun(weapon).ok_or(Unfit::NoGun)?;
        // a dict id of 0 is no item's: no fit of its kind
        let mut wanted = Wanted { look, ..Wanted::default() };
        for kind in Kind::ALL {
            let Some(module) = fitted.of(kind) else { continue };
            let dict = DictId::new(module).ok_or(Unfit::Refused(Refusal::NoFit(kind)))?;
            match kind {
                Kind::Scope => wanted.scope = Some(dict),
                Kind::Muzzle => wanted.muzzle = Some(dict),
                Kind::Grip => wanted.grip = Some(dict),
                Kind::SecondSight => wanted.second_sight = fitted.second_sight.map(|(_, side)| (dict, side)),
            }
        }
        resolve(gun, wanted).map(|_| ()).map_err(Unfit::Refused)
    }
}

/// The lobby's `SecondSights.tsv` of the game's files (`flash/lobby_menu/movie.json`, `derived`;
/// `srp-lobby-tables`): a row `fits` a weapon and an optic it takes as its second sight, the sides it
/// goes on a mask (1 left, 2 right: the lobby's `SightPlace.bit`), each side one the one fit check
/// ([`Modules::check`]) lets the optic alone take. A weapon with no row has no second-sight slot; a
/// data without the table, no row.
pub fn lobby_second_sights<F: GameFiles + ?Sized>(
    files: &F,
) -> Result<(&'static str, String), GameDataError> {
    let dictionary = files
        .file(super::dictionary::PATH)
        .ok_or_else(|| GameDataError(format!("no {}", super::dictionary::PATH)))
        .and_then(|bytes| Dictionary::parse(bytes).map_err(|why| GameDataError(why.0)))?;
    let modules = Modules::of(files)
        .map_err(|why| GameDataError(format!("{TABLE_PATH} does not parse: {why:?}")))?
        .with_forms(&dictionary);
    let mut rows = Vec::new();
    let guns = modules.table.iter().flat_map(|table| table.guns()).map(|gun| gun.dict().get());
    for weapon in guns.chain(modules.worn.iter().map(|(form, _)| *form)) {
        for (optic, kind) in modules.fits(weapon) {
            if kind != Kind::SecondSight || rows.iter().any(|&(w, o, _)| (w, o) == (weapon, optic)) {
                continue;
            }
            let sides = [(Side::Left, 1), (Side::Right, 2)]
                .into_iter()
                .filter(|&(side, _)| {
                    let fitted = Fitted::default().with(Kind::SecondSight, Some(optic)).on_side(side);
                    modules.check(weapon, fitted).is_ok()
                })
                .fold(0, |mask, (_, bit)| mask | bit);
            if sides != 0 {
                rows.push((weapon, optic, sides));
            }
        }
    }
    rows.sort_unstable();
    let mut text = String::from("list\tweapon:int\toptic:int\tsides:int\n");
    for (weapon, optic, sides) in rows {
        text.push_str(&format!("fits\t{weapon}\t{optic}\t{sides}\n"));
    }
    Ok(("SecondSights.tsv", text))
}

/// The lobby's `PartSlots.tsv` and `PartForms.tsv` of the game's files (`flash/lobby_menu/movie.json`,
/// `derived`; `srp-lobby-tables`): the dictionary's part sets, each named by its base item. A row of
/// `slots` is a slot of a set in its order, its label and its parts (dict ids, comma-separated, in
/// their order: the choice n is the nth); a row of `forms` a form of a set, in the set's order
/// ([`super::dictionary::PartSet`]), so the movie knows what each form holds and which form a
/// part's change makes.
pub fn lobby_part_sets<F: GameFiles + ?Sized>(files: &F) -> Result<[(&'static str, String); 2], GameDataError> {
    let path = super::dictionary::PATH;
    let dictionary = files
        .file(path)
        .ok_or_else(|| GameDataError(format!("no {path}")))
        .and_then(|bytes| Dictionary::parse(bytes).map_err(|why| GameDataError(format!("{path}: {}", why.0))))?;
    let mut slots = String::from("list\tset:int\tslot:int\tlabel:String\tparts:String\n");
    let mut forms = String::from("list\tset:int\tform:int\n");
    for set in &dictionary.part_sets {
        for slot in &set.slots {
            let parts: Vec<String> = slot.parts.iter().map(u16::to_string).collect();
            slots.push_str(&format!("slots\t{}\t{}\t{}\t{}\n", set.base(), slot.slot as u8, slot.label, parts.join(",")));
        }
        for form in &set.forms {
            forms.push_str(&format!("forms\t{}\t{form}\n", set.base()));
        }
    }
    Ok([("PartSlots.tsv", slots), ("PartForms.tsv", forms)])
}

/// What of a weapon's kit a part of its set may stand in the way of: a module as its kind (a second
/// sight on a side) or a paint that is the weapon's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KitThing {
    Module(u16, Kind, Option<Side>),
    Paint(u16),
}

impl KitThing {
    fn dict(self) -> u16 {
        match self {
            Self::Module(dict, ..) | Self::Paint(dict) => dict,
        }
    }

    /// The upgrade slot it is in (the Attachments window's).
    fn slot(self) -> u8 {
        match self {
            Self::Module(_, kind, _) => slot_of(kind),
            Self::Paint(_) => super::modifications::WEAPON_CAMO_SLOT,
        }
    }
}

/// What a part does to one thing of the kit, on a form without the part and the form with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WithPart {
    /// Held on both.
    Kept,
    /// Held without the part only: the part does not go on while it is fitted, nor it while the
    /// part is worn.
    Excludes,
    /// Held with the part only: the part does not come off while it is fitted.
    Needs,
}

/// The lobby's `PartExcludes.tsv` of the game's files (`flash/lobby_menu/movie.json`, `derived`;
/// `srp-lobby-tables`): what keeps a part of a set off a weapon of the set as it stands, by the
/// server's rule (`session`'s `items_rules::form_holds`) one thing of the kit at a time, so the
/// Attachments window shows it before a player asks. A row of `excludes`: a set (its base item), a
/// part and a module or own paint in an upgrade slot (an optic may be a scope and a second sight)
/// that a form of the set holds without the part and not with it; of `needs`: one that a form holds
/// with the part only. Refused, with the reason, when the answer
/// depends on the set's other parts or a second sight's side, when two modules a form holds each
/// with the part do not go together with it, or when a set's forms take other paints or decals:
/// the table would not say what the server does.
pub fn lobby_part_excludes<F: GameFiles + ?Sized>(files: &F) -> Result<(&'static str, String), GameDataError> {
    let path = super::dictionary::PATH;
    let dictionary = files
        .file(path)
        .ok_or_else(|| GameDataError(format!("no {path}")))
        .and_then(|bytes| Dictionary::parse(bytes).map_err(|why| GameDataError(format!("{path}: {}", why.0))))?;
    let modules = Modules::of(files)
        .map_err(|why| GameDataError(format!("{TABLE_PATH} does not parse: {why:?}")))?
        .with_forms(&dictionary);
    let fitted = |things: &[KitThing]| {
        things.iter().fold(Fitted::default(), |fitted, thing| match *thing {
            KitThing::Module(module, kind, side) => {
                let fitted = fitted.with(kind, Some(module));
                side.map_or(fitted, |side| fitted.on_side(side))
            }
            KitThing::Paint(_) => fitted,
        })
    };
    let holds = |form: u16, thing: KitThing| match thing {
        KitThing::Module(module, kind, _) => modules.takes(form, module, kind) && modules.check(form, fitted(&[thing])).is_ok(),
        KitThing::Paint(paint) => dictionary.own_camouflages.goes_on(paint, form, true),
    };
    let paints_and_decals = |form: u16| -> Result<(bool, bool), GameDataError> {
        let cfg = dictionary.item(form).map(|item| item.cfg_name.as_str()).ok_or_else(|| GameDataError(format!("no item {form}")))?;
        let config = game_data::config(files, cfg)?.ok_or_else(|| GameDataError(format!("no {cfg}")))?;
        let mods = super::modifications::ItemMods::from_config(form, &config).map_err(|why| GameDataError(format!("{cfg}: {}", why.0)))?;
        Ok(mods.map_or((false, false), |mods| (mods.camo, mods.decal)))
    };
    let mut excludes = Vec::new();
    let mut needs = Vec::new();
    for set in &dictionary.part_sets {
        let base = set.base();
        let flags = paints_and_decals(base)?;
        for &form in &set.forms {
            if paints_and_decals(form)? != flags {
                return Err(GameDataError(format!("set {base}: form {form} takes other paints or decals than its base")));
            }
        }
        let mut things: Vec<KitThing> = Vec::new();
        for &form in &set.forms {
            for (module, kind) in modules.fits(form) {
                let sides: &[Option<Side>] = if kind == Kind::SecondSight { &[Some(Side::Left), Some(Side::Right)] } else { &[None] };
                things.extend(sides.iter().map(|&side| KitThing::Module(module, kind, side)));
            }
            things.extend(dictionary.own_camouflages.of(form).map(KitThing::Paint));
        }
        let mut unique = Vec::new();
        for thing in things {
            if !unique.contains(&thing) {
                unique.push(thing);
            }
        }
        let things = unique;
        // (part, thing's dict id, its slot): what the part does to it, the same from every form and side
        let mut seen: Vec<((u16, u16, u8), WithPart)> = Vec::new();
        for &without in &set.forms {
            for part in set.slots.iter().flat_map(|slot| slot.parts.iter().copied()) {
                let Some(with) = set.fit(without, part).map(|fit| fit.on).filter(|&on| on != without) else {
                    continue;
                };
                let mut kept = Vec::new();
                for &thing in &things {
                    let outcome = match (holds(without, thing), holds(with, thing)) {
                        (true, true) => WithPart::Kept,
                        (true, false) => WithPart::Excludes,
                        (false, true) => WithPart::Needs,
                        (false, false) => continue,
                    };
                    if outcome == WithPart::Kept && matches!(thing, KitThing::Module(..)) {
                        kept.push(thing);
                    }
                    let key = (part, thing.dict(), thing.slot());
                    match seen.iter().find(|(seen_key, _)| *seen_key == key) {
                        Some(&(_, earlier)) if earlier != outcome => {
                            return Err(GameDataError(format!(
                                "set {base}: part {part} and {} in slot {} are {earlier:?} on one form or side and {outcome:?} on another",
                                thing.dict(),
                                thing.slot()
                            )));
                        }
                        Some(_) => {}
                        None => seen.push((key, outcome)),
                    }
                }
                // two modules each kept with the part go together with it as they do without it
                for (i, &first) in kept.iter().enumerate() {
                    for &second in &kept[i + 1..] {
                        let (KitThing::Module(_, a, _), KitThing::Module(_, b, _)) = (first, second) else { continue };
                        let both = [first, second];
                        if a != b && modules.check(without, fitted(&both)).is_ok() && modules.check(with, fitted(&both)).is_err() {
                            return Err(GameDataError(format!(
                                "set {base}: part {part} keeps {} and {} each but not together",
                                first.dict(),
                                second.dict()
                            )));
                        }
                    }
                }
            }
        }
        for ((part, thing, slot), outcome) in seen {
            match outcome {
                WithPart::Kept => {}
                WithPart::Excludes => excludes.push((base, part, thing, slot)),
                WithPart::Needs => needs.push((base, part, thing, slot)),
            }
        }
    }
    excludes.sort_unstable();
    needs.sort_unstable();
    let mut text = String::from("list\tset:int\tpart:int\tthing:int\tslot:int\n");
    for (list, rows) in [("excludes", &excludes), ("needs", &needs)] {
        for (set, part, thing, slot) in rows {
            text.push_str(&format!("{list}\t{set}\t{part}\t{thing}\t{slot}\n"));
        }
    }
    Ok(("PartExcludes.tsv", text))
}

/// Tables made up for tests, this crate's and the crates' that use it.
#[cfg(any(test, feature = "fixtures"))]
pub mod fixtures {
    use weapon_modules::encode::{AttachSource, GunSource, ModuleSource, Source, encode};
    use weapon_modules::{Affine, AttachEye, HAND_LOCATORS, Role, SlotId};

    use super::{Kind, Modules};

    /// A table in which each `(weapon, module, kind)` is a fit: every gun
    /// has one slot a kind and nothing of its own, every module goes in its
    /// kind's slot. No pair is refused in it.
    pub fn modules(fits: &[(u16, u16, Kind)]) -> Modules {
        // a second sight on either side
        let slots = |kind| match kind {
            Kind::Scope => vec![SlotId::ScopeDovetail],
            Kind::Muzzle => vec![SlotId::M24x15Muzzle],
            Kind::Grip => vec![SlotId::PicatinnyGrip],
            Kind::SecondSight => vec![SlotId::AngledCollimShortL, SlotId::AngledCollimShortR],
        };
        let mut source = Source::default();
        for &(weapon, module, kind) in fits {
            let at = match source.modules.iter().position(|made| made.dict == module && made.role == Role::Fitted(kind)) {
                Some(at) => at,
                None => {
                    source.modules.push(ModuleSource {
                        dict: module,
                        role: Role::Fitted(kind),
                        model: format!("weapons/test/module_{module}"),
                        alt: None,
                        aimed: None,
                        attaches: slots(kind)
                            .into_iter()
                            .map(|slot| AttachSource {
                                eye: kind.sees().then_some(AttachEye::Own(Affine::IDENTITY)),
                                ..AttachSource::new(slot)
                            })
                            .collect(),
                        hand: (kind == Kind::Grip).then_some([Affine::IDENTITY; HAND_LOCATORS]),
                    });
                    source.modules.len() - 1
                }
            };
            let gun = match source.guns.iter().position(|made| made.dict == weapon) {
                Some(gun) => gun,
                None => {
                    source.guns.push(GunSource {
                        dict: weapon,
                        bones: 1,
                        aim_bone: 0,
                        bare: format!("weapons/test/gun_{weapon}_bare"),
                        slots: Kind::ALL.into_iter().flat_map(slots).map(|slot| (slot, 0, Affine::IDENTITY)).collect(),
                        pose: vec![(0, Affine::IDENTITY)],
                        ..GunSource::default()
                    });
                    source.guns.len() - 1
                }
            };
            source.guns[gun].fits.push(at);
        }
        Modules::parse(encode(&source).expect("the made-up table is one")).expect("and parses")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The `weapon-modules` crate's own sample (its guns and dict ids are
    /// 0.69d0's): the AK-74M 3, its premium 2079, the FN FNC 820, the HK416
    /// 763, the P90 1220; the DTK-3 1415, the MIKI grip 1438, the PSO-1
    /// 1755, the EOTech 1771, a P90 brake 1421 and flash hider 1395, the
    /// DeltaPoint Pro 2112 (the HK416's scope and second sight).
    fn sample() -> Modules {
        Modules::parse(include_bytes!("../../../weapon-modules/tests/sample-v5.srpm").to_vec()).unwrap()
    }

    const AK: u16 = 3;
    const P90: u16 = 1220;
    const HK416: u16 = 763;
    const DTK3: u16 = 1415;
    const MIKI: u16 = 1438;
    const PSO1: u16 = 1755;
    const DPPRO: u16 = 2112;

    #[test]
    fn a_module_goes_in_the_slot_of_its_kind() {
        let modules = sample();
        assert_eq!(modules.kinds(AK, DTK3), [Kind::Muzzle]);
        assert_eq!(modules.kinds(AK, MIKI), [Kind::Grip]);
        assert_eq!(modules.kinds(AK, PSO1), [Kind::Scope]);
        assert_eq!(modules.kinds(HK416, DPPRO), [Kind::Scope, Kind::SecondSight]);
        assert!(modules.takes(HK416, DPPRO, Kind::SecondSight) && !modules.takes(AK, DPPRO, Kind::SecondSight));
        assert!(modules.kinds(HK416, DTK3).is_empty());
        assert!(modules.kinds(999, DTK3).is_empty());
        assert_eq!(Kind::ALL.map(slot_of), [3, 4, 5, 6]);
        assert_eq!(kind_of_slot(6), Some(Kind::SecondSight));
        assert_eq!((side_of(1), side_of(0), side_of(2)), (Some(Side::Right), Some(Side::Left), None));
        assert_eq!(kind_of_slot(4), Some(Kind::Muzzle));
        assert_eq!(kind_of_slot(2), None);
        assert!(modules.fits(AK).contains(&(DTK3, Kind::Muzzle)));
        assert!(modules.fits(999).is_empty());
    }

    #[test]
    fn the_check_is_the_guns_own_rules() {
        let modules = sample();
        let all = Fitted { scope: Some(PSO1), muzzle: Some(DTK3), grip: Some(MIKI), second_sight: None };
        assert_eq!(modules.check(AK, all), Ok(()));
        assert_eq!(modules.check(AK, Fitted::default()), Ok(()));
        // nothing fitted is fine on anything; something on no gun is not
        assert_eq!(modules.check(999, Fitted::default()), Ok(()));
        assert_eq!(modules.check(999, all), Err(Unfit::NoGun));
        assert_eq!(
            modules.check(HK416, Fitted::default().with(Kind::Muzzle, Some(DTK3))),
            Err(Unfit::Refused(Refusal::NoFit(Kind::Muzzle)))
        );
        // a grip in the muzzle's slot
        assert_eq!(
            modules.check(AK, Fitted::default().with(Kind::Muzzle, Some(MIKI))),
            Err(Unfit::Refused(Refusal::NoFit(Kind::Muzzle)))
        );
        // the P90: a device of the barrel's own thread and a grip, whose
        // forend takes that thread, do not go together; each alone does
        let (hider, grip) = (Fitted::default().with(Kind::Muzzle, Some(1395)), Fitted::default().with(Kind::Grip, Some(MIKI)));
        assert_eq!(modules.check(P90, hider), Ok(()));
        assert_eq!(modules.check(P90, grip), Ok(()));
        assert!(matches!(
            modules.check(P90, hider.with(Kind::Grip, Some(MIKI))),
            Err(Unfit::Refused(Refusal::Taken(_)))
        ));
        assert_eq!(modules.check(AK, Fitted::default().with(Kind::Scope, Some(0))), Err(Unfit::Refused(Refusal::NoFit(Kind::Scope))));
    }

    /// The HK416 of the sample: a DeltaPoint Pro on its top rail, a second
    /// on the offset rail at either side, both at once; the AK-74M has no
    /// angled rail.
    #[test]
    fn a_second_sight_goes_on_either_side() {
        let modules = sample();
        let side = |side| Fitted::default().with(Kind::SecondSight, Some(DPPRO)).on_side(side);
        assert_eq!(modules.check(HK416, side(Side::Left)), Ok(()));
        assert_eq!(modules.check(HK416, side(Side::Right).with(Kind::Scope, Some(DPPRO))), Ok(()));
        assert_eq!(side(Side::Right).with(Kind::SecondSight, Some(DPPRO)).second_sight, Some((DPPRO, Side::Right)));
        assert_eq!(modules.check(AK, side(Side::Left)), Err(Unfit::Refused(Refusal::NoFit(Kind::SecondSight))));
        // a made-up table: a fit of each kind, the second sight on both sides
        let made = fixtures::modules(&[(63, 2112, Kind::Scope), (63, 2112, Kind::SecondSight)]);
        assert_eq!(made.kinds(63, 2112), [Kind::Scope, Kind::SecondSight]);
        assert_eq!(made.check(63, side(Side::Right).with(Kind::Scope, Some(2112))), Ok(()));
    }

    #[test]
    fn a_made_up_table_fits_what_it_is_told() {
        let modules = fixtures::modules(&[(63, 2601, Kind::Muzzle), (63, 2660, Kind::Grip), (3, 2101, Kind::Scope)]);
        assert_eq!(modules.kinds(63, 2601), [Kind::Muzzle]);
        assert_eq!(modules.check(63, Fitted { scope: None, muzzle: Some(2601), grip: Some(2660), second_sight: None }), Ok(()));
        assert!(modules.kinds(3, 2601).is_empty());
        assert!(modules.is_module(2101) && modules.is_module(2660) && !modules.is_module(63));
    }

    #[test]
    fn game_data_without_the_table_fits_nothing() {
        let none = Modules::NONE;
        assert!(!none.is_gun(AK));
        assert!(none.kinds(AK, DTK3).is_empty());
        assert_eq!(none.check(AK, Fitted::default().with(Kind::Muzzle, Some(DTK3))), Err(Unfit::NoGun));
        assert!(Modules::parse(b"SRPX".to_vec()).is_err());
        // the test archive has none: the shared one of tests is empty
        assert!(Modules::of(game_data::shared()).is_ok_and(|modules| modules.table.is_none()));
    }
}
