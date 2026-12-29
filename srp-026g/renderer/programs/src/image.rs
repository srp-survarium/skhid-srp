//! Pictures, and how Direct3D reads them (7.18): the plain and slow way, one texel at a time.
//!
//! Left out, because no shipped sampler or program asks for it: anisotropic filtering, for which the documents
//! give no exact answer anyway, the mirroring address modes, and separate filters for a texture seen from near
//! and from afar.

use std::collections::HashMap;

use thiserror::Error;

use crate::lane::Lane;
use crate::number::Number;
use crate::textures::{Level, Load, Measure, Point, Sample, Size, TextureFault, Textures};
use crate::{Sampler, Texture, TextureKind};

/// How the numbers of a texel are stored. It decides how exactly a card must filter them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// 32 or 16 bits of float: filtered by the rules for floats.
    Float,
    /// 8 bits from 0 to 1, block-compressed colours among them.
    Unorm8,
    /// The same on the sRGB curve, with a plain fourth component.
    Srgb8,
    /// 16 bits from 0 to 1.
    Unorm16,
}

/// One level of detail: `depth` slices, layers or faces of `width` x `height` texels, x first, then y.
#[derive(Clone, Debug)]
pub struct Grid {
    pub width: u32,
    pub height: u32,
    pub depth: u32,
    /// Floats as they are; the fixed formats as their stored whole numbers.
    pub texels: Vec<[f32; 4]>,
}

/// A texture with all its levels. Each level is full, at least one texel wide, half its parent (rounded down),
/// and there is at least one.
#[derive(Clone, Debug)]
pub struct Image {
    kind: TextureKind,
    format: Format,
    /// How many components the format has; the others read as 0, 0, 1.
    components: usize,
    levels: Vec<Grid>,
}

#[derive(Debug, Error, PartialEq)]
pub enum ImageError {
    #[error("a texture needs 1 to 4 components, not {0}")]
    Components(usize),
    #[error("a texture needs at least one level")]
    NoLevels,
    #[error("level {level} is {given:?} and should be {wanted:?}")]
    Extent {
        level: usize,
        given: [u32; 3],
        wanted: [u32; 3],
    },
    #[error("level {level} has {given} texels and should have {wanted}")]
    Texels {
        level: usize,
        given: usize,
        wanted: usize,
    },
    #[error("a cube needs six square faces, not {0:?}")]
    Cube([u32; 3]),
    #[error("a buffer has one row and one level")]
    Buffer,
    #[error("level {level} holds {value}, which the format {format:?} does not have")]
    Value {
        level: usize,
        value: f32,
        format: Format,
    },
}

impl Format {
    /// The greatest stored number of a fixed format.
    fn greatest(self) -> Option<f64> {
        match self {
            Self::Float => None,
            Self::Unorm8 | Self::Srgb8 => Some(255.0),
            Self::Unorm16 => Some(65535.0),
        }
    }
}

impl Image {
    pub fn new(
        kind: TextureKind,
        format: Format,
        components: usize,
        levels: Vec<Grid>,
    ) -> Result<Self, ImageError> {
        if !(1..=4).contains(&components) {
            return Err(ImageError::Components(components));
        }
        let first = levels.first().ok_or(ImageError::NoLevels)?;
        let extent = [first.width, first.height, first.depth];
        match kind {
            TextureKind::Cube if first.width != first.height || first.depth != 6 => {
                return Err(ImageError::Cube(extent));
            }
            TextureKind::Buffer if extent[1..] != [1, 1] || levels.len() != 1 => {
                return Err(ImageError::Buffer);
            }
            _ => {}
        }
        for (level, grid) in levels.iter().enumerate() {
            let halved = extent.map(|n| (n >> level.min(31)).max(1));
            let depth = if kind == TextureKind::Volume {
                halved[2]
            } else {
                extent[2]
            };
            let (given, wanted) = (
                [grid.width, grid.height, grid.depth],
                [halved[0], halved[1], depth],
            );
            if given != wanted || given.contains(&0) {
                return Err(ImageError::Extent {
                    level,
                    given,
                    wanted,
                });
            }
            let wanted = given.map(|n| n as usize).iter().product();
            if grid.texels.len() != wanted {
                return Err(ImageError::Texels {
                    level,
                    given: grid.texels.len(),
                    wanted,
                });
            }
            if let Some(greatest) = format.greatest() {
                let stored = |v: f32| v.fract() == 0.0 && (0.0..=greatest).contains(&f64::from(v));
                if let Some(value) = grid
                    .texels
                    .iter()
                    .flat_map(|t| &t[..components])
                    .copied()
                    .find(|v| !stored(*v))
                {
                    return Err(ImageError::Value {
                        level,
                        value,
                        format,
                    });
                }
            }
        }
        Ok(Self {
            kind,
            format,
            components,
            levels,
        })
    }

    pub fn kind(&self) -> TextureKind {
        self.kind
    }
}

/// How exactly the card is taken to place a point between texels and levels, and to filter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    /// Without any rounding.
    Ideal,
    /// As any card the documents allow, with this many bits of a texel's and a level's fraction. They ask for
    /// at least 8 (7.18.16.1).
    Card { fraction_bits: u32 },
}

impl Placement {
    /// How far a number of this size may move when it becomes a fixed-point one: 0.6 of its last bit (3.2.4.1),
    /// after two roundings as a float.
    fn error(self, size: f64) -> f64 {
        match self {
            Self::Ideal => 0.0,
            Self::Card { fraction_bits } => {
                0.6 / f64::from(fraction_bits).exp2() + size.abs() / f64::from(1 << 23)
            }
        }
    }

    fn is_card(self) -> bool {
        matches!(self, Self::Card { .. })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    Nearest,
    Linear,
}

/// What lies beyond the edge of a texture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Address {
    Wrap,
    Clamp,
    /// The sampler's border colour.
    Border,
}

/// A sampler's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub texels: Filter,
    pub levels: Filter,
    pub address: [Address; 3],
    pub border: [f32; 4],
    pub bias: f32,
    /// The level is held between these; the least wins.
    pub least_level: f32,
    pub greatest_level: f32,
}

impl Settings {
    /// The same filter and address in every direction, all levels, no bias.
    pub fn plain(filter: Filter, address: Address) -> Self {
        Self {
            texels: filter,
            levels: filter,
            address: [address; 3],
            border: [0.0; 4],
            bias: 0.0,
            least_level: 0.0,
            greatest_level: f32::MAX,
        }
    }
}

/// Pictures and samplers by the names the program has for them.
#[derive(Debug)]
pub struct Images {
    placement: Placement,
    images: HashMap<String, Image>,
    samplers: HashMap<String, Settings>,
}

impl Images {
    pub fn new(placement: Placement) -> Self {
        Self {
            placement,
            images: HashMap::new(),
            samplers: HashMap::new(),
        }
    }

    pub fn with_image(mut self, name: &str, image: Image) -> Self {
        self.images.insert(name.to_owned(), image);
        self
    }

    /// Comparing samplers compare `reference <= texel`, as every shipped one does.
    pub fn with_sampler(mut self, name: &str, settings: Settings) -> Self {
        self.samplers.insert(name.to_owned(), settings);
        self
    }

    fn image(&self, texture: &Texture) -> Result<&Image, TextureFault> {
        let image = self
            .images
            .get(&texture.name)
            .ok_or_else(|| TextureFault::NoTexture(texture.name.clone()))?;
        if image.kind != texture.kind {
            let (given, wanted) = (image.kind.name(), texture.kind.name());
            return Err(TextureFault::WrongKind {
                name: texture.name.clone(),
                given,
                wanted,
            });
        }
        Ok(image)
    }

    fn settings(&self, sampler: &Sampler) -> Result<&Settings, TextureFault> {
        self.samplers
            .get(&sampler.name)
            .ok_or_else(|| TextureFault::NoSampler(sampler.name.clone()))
    }
}

impl Textures for Images {
    fn sample(&mut self, ask: &Sample) -> Result<[Number; 4], TextureFault> {
        let read = Reading {
            image: self.image(ask.texture)?,
            with: self.settings(ask.sampler)?,
            placement: self.placement,
            offset: ask.offset,
            reference: ask.reference,
        };
        Ok(read.answer(&ask.point, &ask.level))
    }

    fn load(&mut self, ask: &Load) -> Result<[Lane; 4], TextureFault> {
        let image = self.image(ask.texture)?;
        let grid = image.levels.get(ask.level as usize);
        let texel = grid.and_then(|grid| {
            let [x, y, z] = ask.texel.map(u32::try_from);
            let used = |n, unused| if unused { Some(0) } else { n };
            let (flat, buffer) = (
                image.kind == TextureKind::Flat,
                image.kind == TextureKind::Buffer,
            );
            Some((
                grid,
                [
                    x.ok()?,
                    used(y.ok(), buffer)?,
                    used(z.ok(), flat || buffer)?,
                ],
            ))
        });
        let texel = texel.and_then(|(grid, [x, y, z])| grid.texel(x, y, z));
        Ok(std::array::from_fn(|c| match texel {
            _ if c >= image.components => Lane::float(MISSING[c]),
            None => Lane::float(0.0),
            // A load moves a float's bits as they are.
            Some(texel) if image.format == Format::Float => Lane::float(texel[c]),
            Some(texel) => Lane::from(image.stored(texel, c, self.placement).value.number()),
        }))
    }

    fn size(&mut self, ask: &Measure) -> Result<Size, TextureFault> {
        let image = self.image(ask.texture)?;
        let extent = image.levels.get(ask.level as usize).map_or([0; 3], |grid| {
            let depth = if matches!(image.kind, TextureKind::Volume | TextureKind::Layers) {
                grid.depth
            } else {
                0
            };
            [grid.width, grid.height, depth]
        });
        Ok(Size {
            extent,
            levels: image.levels.len() as u32,
        })
    }
}

/// What a component reads as that a format does not have.
const MISSING: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

/// A number with the ends of what a card may have in its place: `low <= nominal <= high`, or all three NaN.
#[derive(Clone, Copy, Debug)]
struct Span {
    nominal: f64,
    low: f64,
    high: f64,
}

impl Span {
    fn exact(x: f64) -> Self {
        Self {
            nominal: x,
            low: x,
            high: x,
        }
    }

    /// A coordinate. A NaN becomes 0 in fixed point (3.2.4.1).
    fn of(x: Number) -> Self {
        let nominal = if x.nominal().is_nan() {
            0.0
        } else {
            f64::from(x.nominal())
        };
        let mut span = Self::exact(nominal);
        if let Some(n) = x.may().numbers() {
            span = span.hull(Self {
                nominal,
                low: f64::from(n.low()),
                high: f64::from(n.high()),
            });
        }
        if x.may().may_be_nan() {
            span.hull(Self::exact(0.0))
        } else {
            span
        }
    }

    /// Both, with this one's nominal value.
    fn hull(self, other: Self) -> Self {
        Self {
            nominal: self.nominal,
            low: self.low.min(other.low),
            high: self.high.max(other.high),
        }
    }

    /// Through a function that never falls.
    fn map(self, f: impl Fn(f64) -> f64) -> Self {
        Self {
            nominal: f(self.nominal),
            low: f(self.low),
            high: f(self.high),
        }
    }

    fn widened(self, error: f64) -> Self {
        Self {
            nominal: self.nominal,
            low: self.low - error,
            high: self.high + error,
        }
    }

    fn largest(self) -> f64 {
        self.low.abs().max(self.high.abs())
    }

    /// The least size of any number in it.
    fn smallest(self) -> f64 {
        if self.low <= 0.0 && self.high >= 0.0 {
            0.0
        } else {
            self.low.abs().min(self.high.abs())
        }
    }

    fn number(self) -> Number {
        Number::between(self.nominal as f32, self.low as f32, self.high as f32)
    }
}

/// One component of a texel, or of a mix of texels.
#[derive(Clone, Copy, Debug)]
struct Shade {
    /// All numbers for a NaN, whose nominal value it then is.
    value: Span,
    /// The size of the greatest texel in it, which the rounding of a mix goes by.
    greatest: f64,
}

type Colour = [Shade; 4];

impl Shade {
    fn of(value: Span) -> Self {
        Self {
            value,
            greatest: value.largest(),
        }
    }

    fn exact(x: f64) -> Self {
        Self::of(if x.is_nan() {
            Span {
                nominal: x,
                low: f64::NEG_INFINITY,
                high: f64::INFINITY,
            }
        } else {
            Span::exact(x)
        })
    }

    /// `self * (1 - weight) + other * weight`, for a weight from 0 to 1.
    fn mix(self, other: Self, weight: f64) -> Self {
        let mix = |a: f64, b: f64| {
            if weight == 0.0 {
                a
            } else if weight == 1.0 {
                b
            } else {
                a * (1.0 - weight) + b * weight
            }
        };
        let (a, b) = (self.value, other.value);
        Self {
            value: Span {
                nominal: mix(a.nominal, b.nominal),
                low: mix(a.low, b.low),
                high: mix(a.high, b.high),
            },
            greatest: self.greatest.max(other.greatest),
        }
    }

    /// Both, with this one's nominal value.
    fn hull(self, other: Self) -> Self {
        Self {
            value: self.value.hull(other.value),
            greatest: self.greatest.max(other.greatest),
        }
    }
}

/// Both, with the nominal values of the first.
fn hull(all: Colour, more: Colour) -> Colour {
    std::array::from_fn(|c| all[c].hull(more[c]))
}

impl Grid {
    fn texel(&self, x: u32, y: u32, z: u32) -> Option<[f32; 4]> {
        let inside = x < self.width && y < self.height && z < self.depth;
        let at =
            (z as usize * self.height as usize + y as usize) * self.width as usize + x as usize;
        inside.then(|| self.texels[at])
    }
}

impl Image {
    /// Component `c` of a stored texel as a number from 0 to 1, or the float it is.
    fn stored(&self, texel: [f32; 4], c: usize, placement: Placement) -> Shade {
        if c >= self.components {
            return Shade::exact(f64::from(MISSING[c]));
        }
        let x = f64::from(texel[c]);
        let Some(greatest) = self.format.greatest() else {
            return Shade::exact(x);
        };
        if self.format != Format::Srgb8 || c == 3 {
            return Shade::exact(x / greatest);
        }
        let linear = |stored: f64| {
            let c = stored / greatest;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        // Half a step on the sRGB side, but exact at both ends (3.2.3.7).
        let between = x > 0.0 && x < greatest;
        let error = if placement.is_card() && between {
            0.5
        } else {
            0.0
        };
        Shade::of(Span::exact(x).widened(error).map(linear))
    }
}

/// A place along one axis: between texel `first` and the next, `weight` of the way.
#[derive(Clone, Copy, Debug)]
struct Tap {
    first: i64,
    weight: f64,
}

/// The places along one axis whose results enclose those of every other place a card may choose.
struct Taps {
    nominal: Tap,
    all: Vec<Tap>,
}

impl Taps {
    fn one(first: i64) -> Self {
        let tap = Tap { first, weight: 0.0 };
        Self {
            nominal: tap,
            all: vec![tap],
        }
    }

    /// `at` is in texels from the start of the axis, which has `count` of them. Filtering is linear between two
    /// texel centres, so its extremes lie at the ends of `at` and at the centres between them.
    fn new(at: Span, count: u32, filter: Filter) -> Self {
        let at = match filter {
            Filter::Nearest => at.map(f64::floor),
            Filter::Linear => at.map(|x| x - 0.5),
        };
        let tap = |x: f64| Tap {
            first: x.floor() as i64,
            weight: x - x.floor(),
        };
        let mut all = vec![tap(at.nominal), tap(at.low), tap(at.high)];
        // One turn of the texture meets every texel; `count + 1` of them also an edge.
        let between = (at.low.ceil() as i64..=at.high.floor() as i64).take(count as usize + 2);
        all.extend(between.map(|first| Tap { first, weight: 0.0 }));
        Self {
            nominal: tap(at.nominal),
            all,
        }
    }
}

/// One sample of one image.
struct Reading<'i> {
    image: &'i Image,
    with: &'i Settings,
    placement: Placement,
    offset: [i8; 3],
    reference: Option<Number>,
}

/// The two axes of a cube's face, in its order of faces: +x, −x, +y, −y, +z, −z (5.3.8). Each is an axis of
/// space and a sign.
const FACES: [[(usize, f64); 2]; 6] = [
    [(2, -1.0), (1, -1.0)],
    [(2, 1.0), (1, -1.0)],
    [(0, 1.0), (2, 1.0)],
    [(0, 1.0), (2, -1.0)],
    [(0, 1.0), (1, -1.0)],
    [(0, -1.0), (1, -1.0)],
];

fn axis_and_sign(face: usize) -> (usize, f64) {
    (face / 2, if face.is_multiple_of(2) { 1.0 } else { -1.0 })
}

impl Reading<'_> {
    fn answer(&self, point: &Point, level: &Level) -> [Number; 4] {
        let levels = self.levels(point, level);
        let last = self.image.levels.len() as i64 - 1;
        let read = |tap: Tap| {
            line(tap, |level| {
                self.at_level(point, level.clamp(0, last) as usize)
            })
        };
        let nominal = read(levels.nominal);
        let colour = levels
            .all
            .into_iter()
            .fold(nominal, |all, tap| hull(all, read(tap)));
        colour.map(|shade| self.rounded(shade))
    }

    /// The arithmetic of the filter: each of at most four mixes may round, to the precision of the format.
    fn rounded(&self, Shade { value, greatest }: Shade) -> Number {
        if value.low == value.high {
            return value.number();
        }
        if !greatest.is_finite() {
            // Whether an infinity or a NaN counts at a weight of 0 is left open (7.18.16.2).
            return Number::anything(value.nominal as f32);
        }
        let filtered = self.with.texels == Filter::Linear || self.with.levels == Filter::Linear;
        if !self.placement.is_card() || !filtered {
            return value.number();
        }
        const MIXES: f64 = 4.0;
        let (step, most) = match self.image.format.greatest() {
            Some(greatest) => (0.5 / greatest, 1.0),
            // Two products and their sum.
            None => (3.0 * greatest / f64::from(1 << 24), f64::INFINITY),
        };
        // The result lies between the texels it is made of (7.18.16.3), so its sign is theirs.
        let least = if value.low >= 0.0 {
            0.0
        } else {
            f64::NEG_INFINITY
        };
        let rounded = value.widened(MIXES * step);
        rounded.map(|x| x.clamp(least, most)).number()
    }

    /// The levels of detail to read (7.18.10 and 7.18.11).
    fn levels(&self, point: &Point, level: &Level) -> Taps {
        let last = self.image.levels.len() as f64 - 1.0;
        let wanted = match level {
            Level::Finest => return Taps::one(0),
            Level::Any => Span {
                nominal: 0.0,
                low: 0.0,
                high: last,
            },
            Level::At(level) => level_number(*level),
            Level::Gradients { across, down, bias } => {
                let bias = level_number(*bias);
                let level = self.level_of(point, across, down);
                Span {
                    nominal: level.nominal + bias.nominal,
                    low: level.low + bias.low,
                    high: level.high + bias.high,
                }
            }
        };
        let held = |level: f64| {
            let level = level + f64::from(self.with.bias);
            level
                .min(f64::from(self.with.greatest_level))
                .max(f64::from(self.with.least_level))
                .clamp(0.0, last)
        };
        let level = wanted.widened(self.placement.error(0.0)).map(held);
        // A place in `Taps` counts from a texel's edge, half before its centre.
        Taps::new(level.map(|l| l + 0.5), last as u32 + 1, self.with.levels)
    }

    /// The level from the two movements across the screen: the long axis of the ellipse they span. A card may
    /// come nearer to the longer of the two, which is never above it.
    fn level_of(&self, point: &Point, across: &Point, down: &Point) -> Span {
        let finest = &self.image.levels[0];
        let scale = [finest.width, finest.height, finest.depth].map(f64::from);
        let axes = if self.image.kind == TextureKind::Volume {
            3
        } else {
            2
        };
        if across
            .iter()
            .chain(down)
            .any(|step| step.may().may_be_nan())
        {
            // The greater of two lengths drops one NaN and keeps two, and the clamp then gives the last level.
            return Span {
                nominal: f64::INFINITY,
                low: f64::NEG_INFINITY,
                high: f64::INFINITY,
            };
        }
        let texels = |way: &Point| -> [Span; 3] {
            let way = match self.image.kind {
                TextureKind::Cube => self.on_face(point, way).map(|s| s.map(|x| x * 0.5)),
                _ => way.map(Span::of),
            };
            std::array::from_fn(|n| {
                if n < axes {
                    way[n].map(|x| x * scale[n])
                } else {
                    Span::exact(0.0)
                }
            })
        };
        let (x, y) = (texels(across), texels(down));
        let squared = |way: &[Span; 3]| Span {
            nominal: way.iter().map(|s| s.nominal * s.nominal).sum(),
            low: way.iter().map(|s| s.smallest().powi(2)).sum(),
            high: way.iter().map(|s| s.largest().powi(2)).sum(),
        };
        let (xx, yy) = (squared(&x), squared(&y));
        let xy: f64 = x.iter().zip(&y).map(|(a, b)| a.nominal * b.nominal).sum();
        let area = xx.nominal * yy.nominal - xy * xy;
        let sum = xx.nominal + yy.nominal;
        // Without a transformation where the two are parallel or perpendicular, or one is nothing.
        let ellipse = 0.5 * (sum + (sum * sum - 4.0 * area).max(0.0).sqrt());
        let longer = xx.nominal.max(yy.nominal);
        let nominal = if area > 0.0 && xy != 0.0 && ellipse.is_finite() {
            ellipse.max(longer)
        } else {
            longer
        };
        let sure = xx.low == xx.high && yy.low == yy.high && !self.placement.is_card();
        let squared = if sure {
            Span::exact(nominal)
        } else {
            Span {
                nominal,
                low: xx.low.max(yy.low),
                high: xx.high + yy.high,
            }
        };
        squared.map(|squared| 0.5 * squared.log2())
    }

    /// A movement of a direction as one on the face of the cube it points at (7.18.11). A cube's level is only
    /// computed for a face that is certain; across an edge every level is possible.
    fn on_face(&self, point: &Point, way: &Point) -> [Span; 3] {
        let everything = Span {
            nominal: 0.0,
            low: f64::NEG_INFINITY,
            high: f64::INFINITY,
        };
        let nominal: [f64; 3] = point.map(|n| Span::of(n).nominal);
        let face = face_of(nominal);
        let (axis, sign) = axis_and_sign(face);
        let major = nominal[axis].abs();
        let step = |(from, turn): (usize, f64)| {
            let (place, moved) = (nominal[from] * turn, f64::from(way[from].nominal()) * turn);
            (major * moved - place * f64::from(way[axis].nominal()) * sign) / (major * major)
        };
        let [u, v] = FACES[face].map(step);
        let known = |n: &Number| n.sure().is_some_and(f32::is_finite);
        if major > 0.0 && point.iter().all(known) && way.iter().all(known) {
            // Four roundings of each float operation above, taken together.
            let error = if self.placement.is_card() {
                8.0 / f64::from(1 << 24)
            } else {
                0.0
            };
            let largest = way
                .iter()
                .map(|w| f64::from(w.nominal()).abs())
                .fold(0.0, f64::max)
                / major
                * 2.0;
            [
                Span::exact(u).widened(error * largest),
                Span::exact(v).widened(error * largest),
                Span::exact(0.0),
            ]
        } else {
            let or_zero = |x: f64| if x.is_finite() { x } else { 0.0 };
            [
                Span {
                    nominal: or_zero(u),
                    ..everything
                },
                Span {
                    nominal: or_zero(v),
                    ..everything
                },
                Span::exact(0.0),
            ]
        }
    }

    fn at_level(&self, point: &Point, level: usize) -> Colour {
        let grid = &self.image.levels[level];
        let along = |axis: usize, count: u32| {
            let at = Span::of(point[axis]);
            let size = f64::from(count);
            // Beyond ten turns of a clamped or bordered texture nothing changes (7.18.6); a wrapped one keeps
            // the fraction, and that of an infinity is a NaN, which becomes 0.
            let texels = match self.with.address[axis] {
                Address::Wrap if at.nominal.is_infinite() && at.low == at.high => Span::exact(0.0),
                Address::Wrap if at.nominal.is_infinite() => Span {
                    nominal: 0.0,
                    low: 0.0,
                    high: size,
                },
                Address::Wrap
                    if !at.low.is_finite() || !at.high.is_finite() || at.high - at.low >= 1.0 =>
                {
                    let nominal = at.nominal.rem_euclid(1.0) * size;
                    Span {
                        nominal,
                        low: nominal - size,
                        high: nominal + size,
                    }
                }
                Address::Wrap => at.map(|x| (x - at.nominal.floor()) * size),
                Address::Clamp | Address::Border => at.map(|x| x.clamp(-10.0, 10.0) * size),
            };
            let texels = texels.widened(self.placement.error(texels.largest()));
            let moved = texels.map(|x| x + f64::from(self.offset[axis]));
            let held = match self.with.address[axis] {
                Address::Wrap => moved,
                // From one texel beyond the edge on, nothing changes.
                Address::Clamp | Address::Border => moved.map(|x| x.clamp(-0.5, size + 0.5)),
            };
            Taps::new(held, count, self.with.texels)
        };
        let third = match self.image.kind {
            TextureKind::Cube => return self.cube(point, grid),
            TextureKind::Volume => along(2, grid.depth),
            TextureKind::Layers => {
                let last = f64::from(grid.depth) - 1.0;
                let layer = Span::of(point[2]).map(|z| z.round_ties_even().clamp(0.0, last));
                Taps::new(layer, grid.depth, Filter::Nearest)
            }
            TextureKind::Flat | TextureKind::Buffer => Taps::one(0),
        };
        self.mixed(
            &[along(0, grid.width), along(1, grid.height), third],
            |at| self.addressed(grid, at),
        )
    }

    /// Mixes texels by their weights at every combination of the taps, and encloses the results.
    fn mixed(&self, axes: &[Taps; 3], texel: impl Fn([i64; 3]) -> Colour) -> Colour {
        let one = |x: Tap, y: Tap, z: Tap| line(z, |k| line(y, |j| line(x, |i| texel([i, j, k]))));
        let [xs, ys, zs] = axes;
        let nominal = one(xs.nominal, ys.nominal, zs.nominal);
        let mut all = nominal;
        for x in &xs.all {
            for y in &ys.all {
                for z in &zs.all {
                    all = hull(all, one(*x, *y, *z));
                }
            }
        }
        all
    }

    /// The texel at a place that may lie outside (7.18.9).
    fn addressed(&self, grid: &Grid, at: [i64; 3]) -> Colour {
        let mut inside = [0; 3];
        for (axis, count) in [grid.width, grid.height, grid.depth]
            .into_iter()
            .enumerate()
        {
            let last = i64::from(count) - 1;
            let mode = if axis == 2 && self.image.kind != TextureKind::Volume {
                Address::Clamp
            } else {
                self.with.address[axis]
            };
            inside[axis] = match mode {
                Address::Border if !(0..=last).contains(&at[axis]) => return self.border(),
                Address::Wrap => at[axis].rem_euclid(last + 1) as u32,
                Address::Clamp | Address::Border => at[axis].clamp(0, last) as u32,
            };
        }
        self.texel(grid, inside)
    }

    fn texel(&self, grid: &Grid, [x, y, z]: [u32; 3]) -> Colour {
        // Every caller has brought the place inside.
        let texel = grid.texel(x, y, z).expect("the texel is inside the grid");
        self.compared(std::array::from_fn(|c| {
            self.image.stored(texel, c, self.placement)
        }))
    }

    /// The border colour in the format's range and with its components (7.18.9.1).
    fn border(&self) -> Colour {
        self.compared(std::array::from_fn(|c| {
            if c >= self.image.components {
                return Shade::exact(f64::from(MISSING[c]));
            }
            let colour = f64::from(self.with.border[c]);
            let Some(greatest) = self.image.format.greatest() else {
                return Shade::exact(colour);
            };
            // Snapped to the precision the card filters at, which is the format's or a finer one.
            let held = colour.clamp(0.0, 1.0);
            let snapped = (held * greatest).round() / greatest;
            Shade::of(Span::exact(held).hull(Span::exact(snapped)))
        }))
    }

    /// For a comparing sample, 1 where `reference <= texel` and 0 elsewhere, before any filter (7.18.15).
    fn compared(&self, texel: Colour) -> Colour {
        let Some(reference) = self.reference else {
            return texel;
        };
        let passes = |reference: Span, texel: f64| {
            let one = |reference: f64| if reference <= texel { 1.0 } else { 0.0 };
            Span {
                nominal: one(reference.nominal),
                low: one(reference.high),
                high: one(reference.low),
            }
        };
        let texel = texel[0].value.nominal;
        let Some(greatest) = self.image.format.greatest() else {
            let mut result = passes(Span::of(reference), texel);
            // No comparison with a NaN holds.
            if reference.may().may_be_nan() {
                result.low = 0.0;
            }
            if reference.nominal().is_nan() {
                result.nominal = 0.0;
            }
            return [Shade::of(result); 4];
        };
        // The reference takes the format's precision first; 0.6 of a step is allowed for it (3.2.3.6).
        let steps = Span::of(reference).map(|x| x.clamp(0.0, 1.0) * greatest);
        let stored = if self.placement.is_card() {
            Span {
                nominal: steps.nominal.round(),
                low: (steps.low - 0.6).ceil(),
                high: (steps.high + 0.6).floor(),
            }
        } else {
            steps.map(f64::round)
        };
        [Shade::of(passes(stored, (texel * greatest).round())); 4]
    }

    /// Every face that a card may read for this direction (7.18.7).
    fn cube(&self, point: &Point, grid: &Grid) -> Colour {
        let way = point.map(Span::of);
        let nominal = way.map(|w| w.nominal);
        let nominal_face = face_of(nominal);
        // The projection and the choice of a face are float maths: three roundings.
        let error = if self.placement.is_card() {
            3.0 / f64::from(1 << 23)
        } else {
            0.0
        };
        let mut all: Option<Colour> = None;
        // The nominal face first: the others only widen its answer.
        for face in [nominal_face]
            .into_iter()
            .chain((0..6).filter(|f| *f != nominal_face))
        {
            let (axis, sign) = axis_and_sign(face);
            let ends = [way[axis].low * sign, way[axis].high * sign];
            let major = [ends[0].min(ends[1]), ends[0].max(ends[1])];
            let possible = major[1] > 0.0
                && (0..3).all(|other| {
                    other == axis || way[other].smallest() <= major[1] * (1.0 + error)
                });
            // On an edge the documents name the face, and only an unsure direction can choose another.
            let certain = way.iter().all(|w| w.low == w.high) && !self.placement.is_card();
            if face != nominal_face && (!possible || certain) {
                continue;
            }
            let place = |(from, turn): (usize, f64)| {
                let ends = [way[from].low * turn, way[from].high * turn];
                let (low, high) = (ends[0].min(ends[1]), ends[0].max(ends[1]));
                let over = |x: f64, by: f64| if x == 0.0 { 0.0 } else { x / by };
                let low = over(
                    low,
                    if low < 0.0 {
                        major[0].max(0.0)
                    } else {
                        major[1]
                    },
                )
                .max(-1.0);
                let high = over(
                    high,
                    if high > 0.0 {
                        major[0].max(0.0)
                    } else {
                        major[1]
                    },
                )
                .min(1.0);
                let middle = over(nominal[from] * turn, nominal[axis].abs());
                let middle = if middle.is_finite() && face == nominal_face {
                    middle
                } else {
                    low.min(1.0)
                };
                Span {
                    nominal: middle,
                    low: low.min(middle),
                    high: high.max(middle),
                }
            };
            let axes = FACES[face].map(|axis| {
                let texels = place(axis).map(|x| (x * 0.5 + 0.5) * f64::from(grid.width));
                let texels = texels.widened(self.placement.error(f64::from(grid.width)));
                // A point on the edge itself still belongs to the last texel.
                let inside = f64::from(grid.width).next_down();
                let texels = if self.with.texels == Filter::Nearest {
                    texels.map(|x| x.clamp(0.0, inside))
                } else {
                    texels
                };
                Taps::new(texels, grid.width, self.with.texels)
            });
            let colour = self.face(grid, face, axes);
            all = Some(all.map_or(colour, |all| hull(all, colour)));
        }
        all.expect("the nominal face is always read")
    }

    /// Reads one face, spilling over its edges to the neighbours (7.18.12).
    fn face(&self, grid: &Grid, face: usize, [u, v]: [Taps; 2]) -> Colour {
        let last = i64::from(grid.width) - 1;
        let texel = |[i, j, _]: [i64; 3]| match beyond_edge(grid.width, face, i, j) {
            Some((face, x, y)) => self.texel(grid, [x, y, face as u32]),
            None => {
                // Three texels meet at a corner. The missing fourth is shared out evenly among them, or among
                // the two that touch it, as if it had their mean.
                let (x, y) = (i.clamp(0, last), j.clamp(0, last));
                let around = [(x, y), (i, y), (x, j)];
                let three = around.map(|(x, y)| {
                    let (face, x, y) =
                        beyond_edge(grid.width, face, x, y).expect("only one side is crossed");
                    self.texel(grid, [x, y, face as u32])
                });
                std::array::from_fn(|c| {
                    let [own, a, b] = three.map(|t| t[c]);
                    let ideal = own.mix(a, 1.0 / 2.0).mix(b, 1.0 / 3.0);
                    if self.placement.is_card() {
                        ideal.hull(a.mix(b, 0.5))
                    } else {
                        ideal
                    }
                })
            }
        };
        self.mixed(&[u, v, Taps::one(0)], texel)
    }
}

/// A level as an operand gives it. The clamp to the last level drops a NaN (7.18.11); a card that makes it a
/// fixed-point number first has 0 (3.2.4.1).
fn level_number(x: Number) -> Span {
    let mut level = Span::of(x);
    if x.nominal().is_nan() {
        level.nominal = f64::INFINITY;
    }
    if x.may().may_be_nan() {
        level.high = f64::INFINITY;
    }
    level
}

/// Mixes along one axis.
fn line(tap: Tap, texel: impl Fn(i64) -> Colour) -> Colour {
    let here = texel(tap.first);
    if tap.weight == 0.0 {
        return here;
    }
    let next = texel(tap.first + 1);
    std::array::from_fn(|c| here[c].mix(next[c], tap.weight))
}

/// The face a direction points at: that of its greatest component, z before y before x.
fn face_of(way: [f64; 3]) -> usize {
    let [x, y, z] = way.map(f64::abs);
    let axis = if z >= x && z >= y {
        2
    } else if y >= x {
        1
    } else {
        0
    };
    2 * axis + usize::from(way[axis] < 0.0)
}

/// The face and texel at (`i`, `j`), which may be one step beyond one edge of `face`; nothing beyond two.
fn beyond_edge(width: u32, face: usize, i: i64, j: i64) -> Option<(usize, u32, u32)> {
    let size = i64::from(width);
    let inside = |i: i64| (0..size).contains(&i);
    if inside(i) && inside(j) {
        return Some((face, i as u32, j as u32));
    }
    if !inside(i) && !inside(j) {
        return None;
    }
    // The centre of the texel in space, in half texels, on a cube that reaches from −size to size; beyond the
    // edge the face folds over, one half texel down the next side.
    let (axis, sign) = axis_and_sign(face);
    let mut place = [0.0; 3];
    place[axis] = sign * width as f64;
    for ((to, turn), step) in FACES[face].into_iter().zip([i, j]) {
        let centre = (2 * step + 1 - size) as f64;
        if inside(step) {
            place[to] = centre * turn;
        } else {
            place[to] = f64::from(width) * centre.signum() * turn;
            place[axis] = sign * (f64::from(width) - 1.0);
        }
    }
    let next = face_of(place);
    let (axis, _) = axis_and_sign(next);
    let index = |(from, turn): (usize, f64)| {
        ((place[from] * turn / place[axis].abs() + 1.0) * 0.5 * f64::from(width)).floor()
    };
    let [x, y] = FACES[next].map(index);
    let held = |x: f64| x.clamp(0.0, f64::from(width) - 1.0) as u32;
    Some((next, held(x), held(y)))
}
