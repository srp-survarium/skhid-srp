//! `cargo run --release -p weapon-modules --example same_fits -- <old.srpm> <new.srpm> [<old>=<new>[+<part>...]...]`
//!
//! Whether every gun of the old table takes in the new one exactly what it took: the same scopes,
//! muzzle devices, grips and second sights, and every kit of them (one or none of each kind, a second
//! sight on either side) the same way, taken or refused, with no part worn. For a new version of
//! the modules pack whose guns changed their own parts (weapon-modules@80's guns that wear parts):
//! a kit the new table refuses would be taken off at a player's next load (`make_safe`).
//!
//! With pairs, those guns alone, each old gun against the new one wearing the parts named: a gun
//! that is another's form now (weapon-modules@82: the PPSh-41 "Drum" as the PPSh wearing the drum,
//! `2295=106+2740`, and the PPSh, `106=106`).
use weapon_modules::{DictId, Gun, Kind, Look, Role, Side, Table, Wanted, iron_sights, resolve};

fn fits(gun: &Gun<'_>) -> Vec<(u16, Kind)> {
    let mut fits: Vec<(u16, Kind)> = gun
        .fits()
        .filter_map(|module| match module.role() {
            Role::Fitted(kind) => Some((module.dict().get(), kind)),
            _ => None,
        })
        .collect();
    fits.sort_unstable_by_key(|&(dict, kind)| (dict, kind as u8));
    fits.dedup();
    fits
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let [_, old, new, pairs @ ..] = args.as_slice() else {
        return Err("same_fits <old.srpm> <new.srpm> [<old>=<new>[+<part>...]...]".into());
    };
    let id = |text: &str| text.parse().ok().and_then(DictId::new).ok_or_else(|| format!("{text}: no dict id"));
    let pairs: Vec<(DictId, DictId, Look)> = pairs
        .iter()
        .map(|pair| {
            let (before, after) = pair.split_once('=').ok_or_else(|| format!("{pair}: no <old>=<new>"))?;
            let mut after = after.split('+');
            let gun = id(after.next().unwrap_or_default())?;
            let parts = after.map(id).collect::<Result<Vec<_>, _>>()?;
            Ok((id(before)?, gun, Look::of(parts).ok_or_else(|| format!("{pair}: too many parts"))?))
        })
        .collect::<Result<_, String>>()?;
    let read = |path: &String| std::fs::read(path).map_err(|e| format!("{path}: {e}"));
    let (old_bytes, new_bytes) = (read(old)?, read(new)?);
    let old = Table::parse(&old_bytes).map_err(|e| format!("{old}: {e:?}"))?;
    let new = Table::parse(&new_bytes).map_err(|e| format!("{new}: {e:?}"))?;
    let (mut guns, mut kits, mut differ) = (0, 0u64, 0u64);
    let named = !pairs.is_empty();
    let compared: Vec<(DictId, DictId, Look)> = if pairs.is_empty() {
        old.guns().map(|gun| (gun.dict(), gun.dict(), Look::default())).collect()
    } else {
        pairs
    };
    for (dict, as_dict, look) in compared {
        let Some(before) = old.guns().find(|gun| gun.dict() == dict) else {
            return Err(format!("gun {}: not in the old table", dict.get()));
        };
        let Some(after) = new.guns().find(|gun| gun.dict() == as_dict) else {
            println!("gun {}: not in the new table", as_dict.get());
            differ += 1;
            continue;
        };
        guns += 1;
        if named {
            println!("gun {} as {}: iron sights {:?} then {:?}", dict.get(), as_dict.get(), iron_sights(before), iron_sights(after));
        }
        let taken = fits(&before);
        if taken != fits(&after) {
            println!("gun {}: other fits: {taken:?} then {:?}", dict.get(), fits(&after));
            differ += 1;
            continue;
        }
        let of = |kind: Kind| -> Vec<Option<DictId>> {
            std::iter::once(None)
                .chain(taken.iter().filter(|&&(_, k)| k == kind).map(|&(module, _)| DictId::new(module)))
                .collect()
        };
        let seconds: Vec<Option<(DictId, Side)>> = std::iter::once(None)
            .chain(
                taken
                    .iter()
                    .filter(|&&(_, k)| k == Kind::SecondSight)
                    .filter_map(|&(module, _)| DictId::new(module))
                    .flat_map(|module| [Some((module, Side::Left)), Some((module, Side::Right))]),
            )
            .collect();
        let mut shown = 0;
        for &scope in &of(Kind::Scope) {
            for &muzzle in &of(Kind::Muzzle) {
                for &grip in &of(Kind::Grip) {
                    for &second_sight in &seconds {
                        let wanted = Wanted { scope, muzzle, grip, second_sight, ..Wanted::default() };
                        kits += 1;
                        let (was, is) = (resolve(before, wanted), resolve(after, Wanted { look, ..wanted }));
                        if was.is_ok() != is.is_ok() {
                            differ += 1;
                            if shown < 5 {
                                shown += 1;
                                println!("gun {}: {wanted:?}: {:?} then {:?}", dict.get(), was.err(), is.err());
                            }
                        }
                    }
                }
            }
        }
    }
    println!("{guns} guns, {kits} kits: {differ} differ");
    if differ > 0 { Err(format!("{differ} differ")) } else { Ok(()) }
}
