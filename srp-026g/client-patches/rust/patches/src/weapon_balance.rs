//! A common pivot for the lobby and the range. All points here are in the
//! unposed gun's mesh space. Only the lobby applies the idle animation later.
//! The dictionary holds the surface integral of each LOD0 mesh. A listed
//! weight wins. Otherwise estimate mass at the complete gun's kg per m².
#![forbid(unsafe_code)]

use core::ffi::CStr;
use weapon_modules::{Affine, DictId};

use crate::attachments::assembly::{LIMIT, Mesh, Plan};
use crate::vostok::config::ConfigTable;
use crate::vostok::log::{self, Piece::{Dec, Text}};
use crate::vostok::memory_profile::{self, Room};
use crate::vostok::pickup::GunBox;
use crate::vostok::{Lock, Thread};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Key {
    Gun(u16),
    Model([u8; 128]),
}

impl Key {
    fn model(path: &CStr) -> Option<Self> {
        let bytes = path.to_bytes();
        let mut name = [0; 128];
        if bytes.is_empty() { return None; }
        name.get_mut(..bytes.len())?.copy_from_slice(bytes);
        Some(Self::Model(name))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub bounds: GunBox,
    pub centre: [f32; 3],
}

impl Shape {
    /// Older data, or a new model with no measurements yet.
    pub fn from_box(bounds: GunBox) -> Self {
        Self { bounds, centre: core::array::from_fn(|i| (bounds.lo[i] + bounds.hi[i]) * 0.5) }
    }

    /// The depth either end needs when the lobby camera frames the turn.
    pub fn span(self) -> f32 {
        2. * (self.centre[2] - self.bounds.lo[2]).max(self.bounds.hi[2] - self.centre[2])
    }
}

#[derive(Clone, Copy)]
struct Measurement {
    shape: Shape,
    area: f32,
    weight: Option<f32>,
}

type Entry = (Key, Measurement);
type Catalogue = Room<Option<Entry>>;
static CATALOGUE: Lock<Option<Catalogue>> = Lock::new(None);

fn entry(row: ConfigTable<'_>) -> Option<Entry> {
    let point = |name| row.required(name).ok()?.vector().ok();
    let bounds = GunBox { lo: point(c"lo")?, hi: point(c"hi")? };
    let centre = point(c"centre")?;
    if !(0..3).all(|i| -4. <= bounds.lo[i] && bounds.lo[i] <= centre[i]
        && centre[i] <= bounds.hi[i] && bounds.hi[i] <= 4.) { return None; }
    let area = row.required(c"area").ok()?.number().ok()?;
    if !(0. < area && area <= 100.) { return None; }
    let weight = match row.get(c"weight").ok()? {
        Some(value) => {
            let kg = value.number().ok()?;
            if !(0. < kg && kg <= 100.) { return None; }
            Some(kg)
        }
        None => None,
    };
    let key = match (row.get(c"gun").ok()?, row.get(c"model").ok()?) {
        (Some(id), None) => {
            let id = DictId::new(u16::try_from(id.integer().ok()?).ok()?)?;
            weight?;
            Key::Gun(id.get())
        }
        (None, Some(value)) => Key::model(value.text().ok()?)?,
        _ => return None,
    };
    Some((key, Measurement { shape: Shape { bounds, centre }, area, weight }))
}

fn catalogue(thread: &Thread, root: &ConfigTable<'_>) -> Option<Catalogue> {
    let entries = root.get(c"srp_weapon_centres").ok()??.entries().ok()?;
    let mut room = memory_profile::reserve::<Option<Entry>>(thread, entries.len())?;
    let mut previous = None;
    for (slot, value) in room.items().iter_mut().zip(entries.iter()) {
        let row = entry(value.ok()?.table().ok()?)?;
        if previous.is_some_and(|key| key >= row.0) { return None; }
        previous = Some(row.0);
        *slot = Some(row);
    }
    log::line(&[Text("weapon inspection: "), Dec(entries.len() as u32), Text(" mesh measurements")]);
    Some(room)
}

pub fn load(thread: &Thread, root: Option<&ConfigTable<'_>>) {
    let new = root.and_then(|table| catalogue(thread, table));
    drop(CATALOGUE.with(thread, |rows| core::mem::replace(rows, new)));
    crate::weapon_bench::forget(thread);
}

fn lookup(rows: &[Option<Entry>], key: Key) -> Option<Measurement> {
    let i = rows.binary_search_by(|row| row.as_ref().map(|(k, _)| k).cmp(&Some(&key))).ok()?;
    Some(rows[i]?.1)
}

pub fn whole(thread: &Thread, gun: DictId) -> Option<Shape> {
    CATALOGUE.with(thread, |rows| Some(lookup(rows.as_mut()?.items(), Key::Gun(gun.get()))?.shape))
}

fn through(p: [f32; 3], frame: &Affine) -> [f32; 3] {
    Affine { t: p, ..Affine::IDENTITY }.then(frame).t
}

struct Balance {
    sum: [f32; 3],
    kg: f32,
    bounds: GunBox,
}

impl Balance {
    fn new() -> Self {
        Self { sum: [0.; 3], kg: 0., bounds: GunBox { lo: [f32::INFINITY; 3], hi: [f32::NEG_INFINITY; 3] } }
    }

    fn add(&mut self, measured: Measurement, frame: &Affine, density: f32) {
        let weight = measured.weight.unwrap_or(measured.area * density);
        self.kg += weight;
        let centre = through(measured.shape.centre, frame);
        for (sum, p) in self.sum.iter_mut().zip(centre) {
            *sum += weight * p;
        }
        // Transform extrema as well. A moved mount can change the framing while the
        // physical centre of its mesh and the model instance stay the same.
        let GunBox { lo, hi } = measured.shape.bounds;
        for bits in 0..8 {
            let corner = core::array::from_fn(|i| if bits & (1 << i) == 0 { lo[i] } else { hi[i] });
            for (i, p) in through(corner, frame).into_iter().enumerate() {
                self.bounds.lo[i] = self.bounds.lo[i].min(p);
                self.bounds.hi[i] = self.bounds.hi[i].max(p);
            }
        }
    }

    fn shape(self) -> Option<Shape> {
        let bounds = self.bounds;
        let centre = self.sum.map(|sum| sum / self.kg);
        ((0..3).all(|i| bounds.lo[i] < bounds.hi[i] && bounds.hi[i] - bounds.lo[i] <= 4.
            && bounds.lo[i] <= centre[i] && centre[i] <= bounds.hi[i])).then_some(Shape { bounds, centre })
    }
}

/// The body and only the parts currently mounted, each at the renderer's own
/// locator. Never average in the complete gun a second time.
pub fn fitted(thread: &Thread, plan: &Plan, frames: &[Affine; LIMIT]) -> Option<Shape> {
    CATALOGUE.with(thread, |rows| {
        let rows = rows.as_mut()?.items();
        let complete = lookup(rows, Key::Gun(plan.gun().get()))?;
        let density = complete.weight? / complete.area;
        let mut balance = Balance::new();
        for (layer, frame) in plan.layers().zip(frames) {
            let (Mesh::Body(name) | Mesh::Part(name)) = layer.mesh();
            balance.add(lookup(rows, Key::model(name)?)?, frame, density);
        }
        balance.shape()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(z: f32, area: f32, kg: Option<f32>) -> Measurement {
        Measurement {
            shape: Shape { centre: [0., 0., z],
                bounds: GunBox { lo: [-0.05, -0.05, z - 0.1], hi: [0.05, 0.05, z + 0.1] } },
            area, weight: kg,
        }
    }

    #[test]
    fn fitting_changes_the_pivot_by_the_modules_weight_at_its_locator() {
        let mut set = Balance::new();
        set.add(piece(0.1, 0.3, None), &Affine::IDENTITY, 10.);
        let at = Affine::translation(0.03, 0.1, 0.6);
        set.add(piece(0.1, 0.01, Some(0.6)), &Affine::HALF_TURN.then(&at), 10.);
        let fitted = set.shape().unwrap();
        for (p, expected) in fitted.centre.into_iter().zip([0.005, 0.1 / 6., 1. / 6.]) {
            assert!((p - expected).abs() < 0.00001);
        }
        assert!((fitted.bounds.hi[2] - 0.6).abs() < 0.00001);
        assert!(fitted.span() > 0.8);
    }

    #[test]
    fn a_zero_weight_accessory_still_has_geometry_and_a_missing_measurement_has_a_fallback() {
        let mut set = Balance::new();
        set.add(piece(0.10, 0.4, None), &Affine::IDENTITY, 8.);
        set.add(piece(0., 0.1, None), &Affine::translation(0., 0., 0.6), 8.);
        let shape = set.shape().unwrap();
        assert!((shape.centre[2] - 0.2).abs() < 0.00001);
        assert!((Shape::from_box(shape.bounds).centre[2] - 0.35).abs() < 0.00001);
    }
}
