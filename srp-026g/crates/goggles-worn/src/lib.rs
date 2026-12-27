//! Where a pair of night-vision goggles sits on a man's head, by his face and what he wears there, and when the one who
//! plays sees it (`docs/notes/night_vision.md`). The places are measured offline against every head and every thing
//! worn on one; `table.rs` is that measure.

#![no_std]
#![forbid(unsafe_code)]

/// The goggles' closed bag on a man's back: one model, made in the space of the bone that it goes with, so that it needs
/// no place of its own. Its strap lies over his shoulder.
pub mod bag {
    use core::ffi::CStr;

    pub const BONE: &str = "Chest";
    pub const PATH: &CStr = c"props/mission/worn_goggles_bag";
}

mod table;

#[cfg(test)]
mod tests;

/// The model of the goggles themselves, the same for every man.
pub const TUBES: &core::ffi::CStr = c"props/mission/nvg_worn_tubes";

/// One way of having them on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seat {
    /// The number of the model that holds them there: the strap or the mount. It lies in the head bone's own space.
    harness: u16,
    /// Where the goggles' own space lies in the head bone: a turn as `[x, y, z, w]`, then a place.
    pub turn: [f32; 4],
    pub at: [f32; 3],
}

/// How they sit on one head with one thing on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    /// Held by a plate on a helmet, and gone with the helmet; else by straps round the head.
    pub mount: bool,
    /// How far before the eye bones the eyepieces stand when down, metres.
    shift: f32,
    pub down: Seat,
    /// None: the thing worn leaves no room to push them up, and a man who has them up shows none.
    pub up: Option<Seat>,
}

/// What a man wears on his head: the items' dictionary ids.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Headwear {
    pub helmet: Option<u16>,
    pub mask: Option<u16>,
}

fn row(face: u8, item: u16) -> Option<&'static Fit> {
    let at = table::FITS.binary_search_by_key(&(face, item), |&(face, item, _)| (face, item)).ok()?;
    table::FITS.get(at).map(|(_, _, fit)| fit)
}

/// How they sit on the man with this face who wears that. A helmet that has a mount holds them. Else they are strapped
/// over whichever of his hat and his mask stands out farther. A face or a thing that was never measured counts as the
/// first face, or as nothing worn; none only if there is no measure at all.
pub fn fit(face: u8, wears: Headwear) -> Option<&'static Fit> {
    // Moving faces (10..=17) share the exact geometry and NVG seat of their source 069d face.
    let face = match face {
        10 => 7, // 069d_head_06
        11 => 1, // 069d_head_default
        12 => 2, // 069d_head_01
        13 => 3, // 069d_head_02
        14 => 4, // 069d_head_03
        15 => 5, // 069d_head_04
        16 => 6, // 069d_head_05
        17 => 8, // 069d_head_07
        other => other,
    };
    let face = if row(face, 0).is_some() { face } else { 0 };
    let worn = |item: Option<u16>| item.and_then(|item| row(face, item));
    let (helmet, mask) = (worn(wears.helmet), worn(wears.mask));
    if let Some(mount) = helmet.filter(|fit| fit.mount) {
        return Some(mount);
    }
    let strapped = helmet.into_iter().chain(mask).max_by(|one, other| one.shift.total_cmp(&other.shift));
    strapped.or_else(|| row(face, 0))
}

impl Seat {
    /// The number that tells one model of a strap or mount from another.
    pub fn harness(&self) -> u16 {
        self.harness
    }

    /// The path of that model.
    pub fn harness_path(&self) -> &'static core::ffi::CStr {
        table::HARNESSES.get(usize::from(self.harness)).copied().unwrap_or(TUBES)
    }
}

/// What is to be seen of a man's goggles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Worn {
    pub seat: Seat,
    /// They went with what he wore on his head, which was shot off, and lie where it does.
    pub on_fallen_headwear: bool,
}

/// What is seen of the goggles on the man with this face who wears that, over his eyes (`down`) or pushed up, when
/// what he wore on his head is still there or `shot_off`; none: nothing is seen of them. A mount goes with its helmet,
/// while straps stay on his head, which is then bare.
pub fn worn(face: u8, wears: Headwear, down: bool, shot_off: bool) -> Option<Worn> {
    let mut found = fit(face, wears)?;
    if shot_off && !found.mount {
        found = fit(face, Headwear::default())?;
    }
    let seat = if down { found.down } else { found.up? };
    Some(Worn { seat, on_fallen_headwear: shot_off && found.mount })
}
