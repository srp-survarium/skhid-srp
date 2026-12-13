//! `cargo run -p weapon-modules --example sight_records -- <weapon_modules.srpm>`
//!
//! What the game is handed for every sight of every gun of the table, as this
//! crate resolves it and the client writes it (`attachments::EYE`, the gun's
//! aimed idle pose): one JSON line per gun and fitted scope, and per gun,
//! second sight and side, with the eye's record, the frame the sight's aimed
//! model is drawn at and the poses of their bones. For
//! scripts/sight-alignment's `survey`, which puts the reticle of each aimed
//! model through the game's alignment.
use weapon_modules::{EyeAnchor, Gun, Kind, Loadout, Placement, Role, Side, Table, Wanted, resolve};

fn place(gun: &Gun<'_>, p: &Placement) -> Result<String, String> {
    let pose = gun.pose(p.bone).ok_or(format!("gun {}: no pose of bone {}", gun.dict().get(), p.bone.0))?;
    Ok(format!("{{\"offset\": {:?}, \"pose\": {:?}}}", p.offset.floats(), pose.floats()))
}

fn line(gun: &Gun<'_>, kind: &str, dict: u16, aimed: Option<&std::ffi::CStr>, at: &Placement, eye: &Placement) -> Result<String, String> {
    Ok(format!(
        "{{\"gun\": {}, \"kind\": {kind:?}, \"sight\": {dict}, \"aimed\": {:?}, \"at\": {}, \"eye\": {}}}",
        gun.dict().get(),
        aimed.map_or(String::new(), |a| a.to_string_lossy().into_owned()),
        place(gun, at)?,
        place(gun, eye)?,
    ))
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let [_, table] = args.as_slice() else { return Err("sight_records <weapon_modules.srpm>".into()) };
    let bytes = std::fs::read(table).map_err(|e| format!("{table}: {e}"))?;
    let table = Table::parse(&bytes).map_err(|e| format!("{e:?}"))?;
    for gun in table.guns() {
        for module in gun.fits() {
            let dict = module.dict();
            let wanted: Vec<(&str, Wanted)> = match module.role() {
                Role::Fitted(Kind::Scope) => vec![("scope", Wanted { scope: Some(dict), ..Wanted::default() })],
                Role::Fitted(Kind::SecondSight) => [("second left", Side::Left), ("second right", Side::Right)]
                    .into_iter()
                    .map(|(kind, side)| (kind, Wanted { second_sight: Some((dict, side)), ..Wanted::default() }))
                    .collect(),
                _ => continue,
            };
            for (kind, wanted) in wanted {
                // a side the gun has no rail for is refused, as the server refuses it
                let Ok(Loadout::Bare(bare)) = resolve(gun, wanted) else { continue };
                let out = match (bare.optic, bare.eye, bare.second) {
                    (Some(optic), Some(eye), _) => {
                        line(&gun, kind, dict.get(), optic.module.aimed(), &optic.frame, &eye.placed(EyeAnchor::GunIdle))?
                    }
                    (_, _, Some(second)) => {
                        line(&gun, kind, dict.get(), second.module.aimed(), &second.at, &second.eye.placed(EyeAnchor::GunIdle))?
                    }
                    _ => return Err(format!("gun {}: sight {} gives no eye", gun.dict().get(), dict.get())),
                };
                println!("{out}");
            }
        }
    }
    Ok(())
}
