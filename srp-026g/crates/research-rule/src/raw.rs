//! The mode config's values as its readers find them, and their conversion into [`Params`]: the server
//! (`survarium::v026g::maps`, from the server data's copy of the config) fills a [`RawParams`] and calls
//! [`Params::parse`], whose arithmetic is the client glue's (`client-patches/research_arena`'s `read_params`, from the
//! game's config tree), so the server holds the numbers every game plays (`docs/notes/research_mode.md`, "Data"). The
//! glue keeps its own copy until a client revision switches it to this one.

use crate::{MAX_CAPTURE, MAX_OWNED, MAX_SHAPES, MAX_ZONES, MICRO, Params, RATE_MS, Shape, ShapeKind, ZoneDef, prepare};

/// The award shared at a capture when the config names none (0.27d's `capture_the_point`: 100).
pub const DEFAULT_AWARD: u32 = 100;
/// A player's capsule radius when the config names none, m (`default.player`'s 0.76 m wide).
pub const DEFAULT_REACH: f32 = 0.38;
/// Half a standing capsule's height when the config names none, m (1.8 m tall).
pub const DEFAULT_HALF_HEIGHT: f32 = 0.9;

/// A list of the config as its reader found it: its first entries, up to `N`, and how many the config has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RawList<T, const N: usize> {
    items: [T; N],
    len: usize,
}

impl<T: Copy, const N: usize> RawList<T, N> {
    /// A list of `len` entries, its first `N` read by `item` (by index); `fill` stands in the slots past them.
    pub fn read(len: usize, fill: T, mut item: impl FnMut(usize) -> T) -> Self {
        let mut items = [fill; N];
        for (index, slot) in items.iter_mut().enumerate().take(len) {
            *slot = item(index);
        }
        RawList { items, len }
    }

    /// How many entries the config has.
    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The entries read: the first `N` at most.
    pub fn read_ones(&self) -> &[T] {
        &self.items[..self.len.min(N)]
    }
}

/// A shape of a unit as the config has it (`capture_zones[].shapes[]`): `type` a number (0 sphere, 1 box, 2
/// cylinder), the centre and the three local axes in world space, the half extents.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RawShape {
    pub kind: f32,
    pub position: [f32; 3],
    pub axes: [[f32; 3]; 3],
    pub half: [f32; 3],
}

impl RawShape {
    /// A slot past a list's end.
    pub const NONE: RawShape = RawShape { kind: 0.0, position: [0.0; 3], axes: [[0.0; 3]; 3], half: [0.0; 3] };
}

/// A unit as the config has it (`capture_zones[]`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RawZone {
    pub cp_id: f32,
    /// The unit's object (hud, minimap).
    pub position: [f32; 3],
    pub shapes: RawList<RawShape, MAX_SHAPES>,
}

impl RawZone {
    /// A slot past a list's end.
    pub const NONE: RawZone =
        RawZone { cp_id: 0.0, position: [0.0; 3], shapes: RawList { items: [RawShape::NONE; MAX_SHAPES], len: 0 } };
}

/// `mode.parameters` of a Research config as the game's config reader gives its numbers: a float as it is, an int as
/// a float (the glue's `number`). The keys `capture_award`, `capture_reach` and `capture_half_height` are srp's and
/// optional.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RawParams {
    /// `capture_time_in_s`: a whole capture by 1, 2, ... players, seconds; entries past [`MAX_CAPTURE`] are not played.
    pub capture_time_in_s: RawList<f32, MAX_CAPTURE>,
    /// `resource_per_s`: points a second for 1, 2, 3 units owned; entries past [`MAX_OWNED`] are not played.
    pub resource_per_s: RawList<f32, MAX_OWNED>,
    pub resources_count: f32,
    pub restore_multiplier: f32,
    pub capture_award: Option<f32>,
    pub capture_reach: Option<f32>,
    pub capture_half_height: Option<f32>,
    /// `capture_zones`: 1 to [`MAX_ZONES`] units of 1 to [`MAX_SHAPES`] shapes each.
    pub capture_zones: RawList<RawZone, MAX_ZONES>,
}

/// Why a config's values cannot be played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParamError {
    /// `capture_zones` has no unit, or more than [`MAX_ZONES`].
    Zones,
    /// A unit's `shapes` has none, or more than [`MAX_SHAPES`].
    Shapes { zone: u8 },
    /// A shape's `type` is none of 0, 1, 2.
    ShapeKind { zone: u8, shape: u8 },
    /// The numbers cannot be played ([`prepare`]): no capture time, one out of 0.1 s..1 h, no points rate, a rate of 0
    /// or over the goal, no goal, or a restore multiplier over 1.
    Values,
}

/// `value` cut to a whole number as the game's C did it (the glue's `c_u32`: through a 64-bit integer, 0 out of its
/// range and for NaN), so the server and every game get the same bits.
fn whole(value: f32) -> u32 {
    const LIMIT: f32 = 9_223_372_036_854_775_808.0; // 2^63
    if value > -LIMIT && value < LIMIT { value as i64 as u32 } else { 0 }
}

/// `value` rounded to a whole number (half up), 0 for none above 0.
fn rounded(value: f32) -> u32 {
    if value <= 0.0 { 0 } else { whole(value + 0.5) }
}

impl Params {
    /// The parameters of `raw`, [`prepare`]d. The conversions are the first build's: a capture time's seconds x 1000
    /// cut to whole ms (0.27d), a points rate x 1000 x [`RATE_MS`] rounded (millionths a [`RATE_MS`] ms: 0.09375 is 375),
    /// the goal's whole points in millionths, the restore multiplier in thousandths, rounded.
    pub fn parse(raw: &RawParams) -> Result<Params, ParamError> {
        let mut params = Params::ZERO;
        let times = raw.capture_time_in_s.read_ones();
        params.capture_count = times.len() as u32;
        for (ms, &seconds) in params.capture_ms.iter_mut().zip(times) {
            *ms = whole(seconds * 1000.0);
        }
        let rates = raw.resource_per_s.read_ones();
        params.owned_count = rates.len() as u32;
        for (rate, &per_s) in params.points_rate.iter_mut().zip(rates) {
            *rate = rounded(per_s * (1000.0 * RATE_MS as f32));
        }
        params.target = whole(raw.resources_count).wrapping_mul(MICRO);
        let restore = rounded(raw.restore_multiplier * 1000.0);
        params.award = raw.capture_award.map_or(DEFAULT_AWARD, whole);
        params.reach = raw.capture_reach.unwrap_or(DEFAULT_REACH);
        params.half_height = raw.capture_half_height.unwrap_or(DEFAULT_HALF_HEIGHT);
        let zones = &raw.capture_zones;
        if zones.is_empty() || zones.len() > MAX_ZONES {
            return Err(ParamError::Zones);
        }
        params.zone_count = zones.len() as u32;
        for (z, (def, zone)) in params.zones.iter_mut().zip(zones.read_ones()).enumerate() {
            let shapes = &zone.shapes;
            if shapes.is_empty() || shapes.len() > MAX_SHAPES {
                return Err(ParamError::Shapes { zone: z as u8 });
            }
            *def = ZoneDef { cp_id: whole(zone.cp_id), shape_count: shapes.len() as u32, position: zone.position, ..*def };
            for (s, (out, shape)) in def.shapes.iter_mut().zip(shapes.read_ones()).enumerate() {
                let kind = ShapeKind::from_raw(whole(shape.kind))
                    .ok_or(ParamError::ShapeKind { zone: z as u8, shape: s as u8 })?;
                *out = Shape { kind, centre: shape.position, axes: shape.axes, half: shape.half };
            }
        }
        if prepare(&mut params, restore) { Ok(params) } else { Err(ParamError::Values) }
    }
}
