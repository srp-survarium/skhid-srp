//! What the game draws of a map's surfaces, as data: made offline from its own programs (`surface-maker`), read by the
//! bake (`ao-bake`), which knows of a material nothing but this.
//!
//! A file holds a level's (`<level>.surfaces`): every surface of every model its projects place, with the sides it is drawn
//! from, where it has holes, and what leaves each of its triangles of the light on it. It names the game files it was made
//! from by their checksums, and one of other files is refused ([`SurfaceData::stale`]).

mod file;

pub use file::Fault;

/// One channel of a texture.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    width: u32,
    height: u32,
    texels: Vec<u8>,
}

impl Picture {
    /// `None` unless there are `width * height` texels, rows from the top, and at least one.
    pub fn new(width: u32, height: u32, texels: Vec<u8>) -> Option<Self> {
        (width > 0 && height > 0 && texels.len() == width as usize * height as usize).then_some(
            Self {
                width,
                height,
                texels,
            },
        )
    }

    /// What it holds at a texture coordinate; it repeats.
    pub fn at(&self, [u, v]: [f32; 2]) -> u8 {
        let texel = |coordinate: f32, side: u32| {
            (((coordinate - coordinate.floor()) * side as f32) as u32).min(side - 1)
        };
        self.texels[(texel(v, self.height) * self.width + texel(u, self.width)) as usize]
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn texels(&self) -> &[u8] {
        &self.texels
    }
}

/// A picture that a cut goes by, and how it lies on the surface's texture coordinate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layer {
    /// Its number among the file's pictures.
    pub picture: u32,
    /// Its own coordinates: `along[k]`'s first two times the surface's, and its third.
    pub along: [[f32; 3]; 2],
}

impl Layer {
    /// One that lies as the surface's coordinate does.
    pub fn plain(picture: u32) -> Self {
        Self {
            picture,
            along: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        }
    }

    pub fn at(&self, [u, v]: [f32; 2]) -> [f32; 2] {
        self.along.map(|[a, b, c]| a * u + b * v + c)
    }
}

/// Where a cut's pictures say one thing: at which painted weights the surface is there, and how much of a ray's light it
/// stops. A weight is a vertex colour's alpha, or the texture coordinate's u in a mesh with no colours, which runs past 1 and
/// under 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct There {
    /// It is there from `from` to `to`, both with it; when `to` is under `from`, from `from` on and up to `to`.
    pub from: f32,
    pub to: f32,
    pub stops: f32,
}

impl There {
    pub const NOWHERE: Self = Self {
        from: f32::INFINITY,
        to: f32::NEG_INFINITY,
        stops: 0.0,
    };

    /// At every weight.
    pub fn always(stops: f32) -> Self {
        Self {
            from: f32::NEG_INFINITY,
            to: f32::INFINITY,
            stops,
        }
    }

    /// What it stops where the painted weight is `weight`.
    pub fn at(&self, weight: f32) -> f32 {
        let (after, before) = (weight >= self.from, weight <= self.to);
        let there = if self.from <= self.to {
            after && before
        } else {
            after || before
        };
        if there { self.stops } else { 0.0 }
    }
}

/// Where a surface with holes is there.
#[derive(Clone, Debug, PartialEq)]
pub struct Cut {
    /// At most [`LAYERS`].
    pub layers: Vec<Layer>,
    /// For what the pictures say: one for none, 256 for one, 256 of the second for each of the first's for two.
    pub there: Vec<There>,
}

/// The most pictures a cut goes by.
pub const LAYERS: usize = 2;

impl Cut {
    /// How many entries a cut by so many pictures has.
    pub fn entries(layers: usize) -> usize {
        256usize.pow(layers as u32)
    }

    /// How much of a ray's light it stops at a texture coordinate, where the painted weight is `weight`: 0 to 1.
    pub fn stops(&self, pictures: &[Picture], weight: f32, uv: [f32; 2]) -> f32 {
        let entry = (self.layers.iter()).fold(0, |entry, layer| {
            entry * 256 + usize::from(pictures[layer.picture as usize].at(layer.at(uv)))
        });
        self.there[entry].at(weight)
    }
}

/// What leaves a triangle of the light on it, the mean over what is drawn of it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Leaves {
    /// The shares of the light on its one side that leave it: from that side, and from the other.
    pub back: f32,
    pub through: f32,
    /// The red, green and blue of what leaves, for a brightness of 1.
    pub tint: [f32; 3],
    /// Its mirror's share straight on, its roughness, and how much of the mirror the game shows.
    pub mirror: [f32; 3],
    /// The light it gives off by itself: red, green and blue.
    pub glow: [f32; 3],
}

/// How the game draws a surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drawn {
    /// After the light, over what is behind it (smoke, stains, blended glass): nothing is in light's way.
    After,
    Whole,
    /// With the holes of the file's cut of this number.
    Cut(u32),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Surface {
    /// The model as a placement asks for it (`<model>` or `<model>[<materials>]`), and the surface's name in it.
    pub model: String,
    pub surface: String,
    /// Its material's name, to be told when something is wrong.
    pub material: String,
    pub drawn: Drawn,
    /// Whether it is drawn from both sides.
    pub both_sides: bool,
    /// Whether it casts a shadow of the sun.
    pub casts: bool,
    /// Whether its material lets light through (leaves), be it nothing at some triangle.
    pub thin: bool,
    /// Its triangles in the mesh's order; none for one drawn after the light.
    pub leaves: Vec<Leaves>,
}

/// A game file the data was made from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    /// In lower case.
    pub path: String,
    /// Its size and its checksum as the game's archives hold them.
    pub size: u32,
    pub checksum: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SurfaceData {
    pub sources: Vec<Source>,
    pub pictures: Vec<Picture>,
    pub cuts: Vec<Cut>,
    pub surfaces: Vec<Surface>,
}

impl SurfaceData {
    /// The first of the files it was made from that is not as it was: `now` says a path's size and checksum, `None` for one
    /// that is not there.
    pub fn stale(&self, now: impl Fn(&str) -> Option<(u32, u32)>) -> Option<&Source> {
        self.sources
            .iter()
            .find(|source| now(&source.path) != Some((source.size, source.checksum)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cut_is_there_between_its_weights_and_stops_its_share() {
        // The first picture's left half is 0 and its right one 255; the second, twice as often, is 0 above and 9 below.
        let pictures = [
            Picture::new(2, 1, vec![0, 255]).unwrap(),
            Picture::new(1, 2, vec![0, 9]).unwrap(),
        ];
        let second = Layer {
            picture: 1,
            along: [[2.0, 0.0, 0.0], [0.0, 2.0, 0.0]],
        };
        let mut there = vec![There::NOWHERE; Cut::entries(2)];
        there[255 * 256] = There {
            from: 0.25,
            to: 0.75,
            stops: 1.0,
        };
        there[255 * 256 + 9] = There {
            from: 0.0,
            to: 1.0,
            stops: 0.3,
        };
        let cut = Cut {
            layers: vec![Layer::plain(0), second],
            there,
        };
        let at = |weight: f32, uv: [f32; 2]| cut.stops(&pictures, weight, uv);
        assert_eq!(at(0.5, [0.2, 0.1]), 0.0, "the first picture says nowhere");
        for (weight, stops) in [
            (0.24, 0.0),
            (0.25, 1.0),
            (0.5, 1.0),
            (0.75, 1.0),
            (0.76, 0.0),
        ] {
            assert_eq!(at(weight, [0.7, 0.1]), stops, "{weight}");
        }
        assert_eq!(at(1.0, [0.7, 0.4]), 0.3, "below, and it repeats");
        assert_eq!(at(1.0, [-0.3, -0.6]), 0.3);
        assert_eq!(at(1.1, [0.7, 0.4]), 0.0);
    }

    #[test]
    fn a_surface_is_there_between_two_weights_or_beyond_them() {
        let there = |from: f32, to: f32| There {
            from,
            to,
            stops: 0.7,
        };
        let at = |there: There| [-3.0, -0.5, 0.0, 0.5, 3.0].map(|weight| there.at(weight) > 0.0);
        assert_eq!(at(there(-0.5, 0.5)), [false, true, true, true, false]);
        assert_eq!(at(there(0.5, -0.5)), [true, true, false, true, true]);
        assert_eq!(
            at(there(0.5, f32::NEG_INFINITY)),
            [false, false, false, true, true]
        );
        assert_eq!(at(There::always(0.7)), [true; 5]);
        assert_eq!(at(There::NOWHERE), [false; 5]);
        assert_eq!(there(0.0, 1.0).at(0.5), 0.7);
    }

    #[test]
    fn a_picture_has_all_its_texels() {
        assert!(Picture::new(2, 2, vec![0; 3]).is_none());
        assert!(Picture::new(0, 2, Vec::new()).is_none());
    }

    #[test]
    fn data_of_another_file_is_stale() {
        let source = |path: &str, checksum| Source {
            path: path.into(),
            size: 4,
            checksum,
        };
        let data = SurfaceData {
            sources: vec![source("a", 1), source("b", 2)],
            ..SurfaceData::default()
        };
        assert_eq!(
            data.stale(|path| Some((4, u32::from(path == "b") + 1))),
            None
        );
        let gone = |path: &str| (path == "a").then_some((4, 1));
        assert_eq!(data.stale(gone), Some(&source("b", 2)));
        assert_eq!(data.stale(|_| Some((4, 1))), Some(&source("b", 2)));
        assert_eq!(data.stale(|_| Some((5, 1))), Some(&source("a", 1)));
    }
}
