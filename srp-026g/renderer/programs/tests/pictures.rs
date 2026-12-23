//! Reading pictures: answers worked out by hand, and a plain second way to filter beside the first.

use programs::code::At;
use programs::image::{
    Address, Filter, Format, Grid, Image, ImageError, Images, Placement, Settings,
};
use programs::number::Number;
use programs::textures::{Asker, Level, Load, Sample, Textures};
use programs::{Lane, Sampler, Texture, TextureKind};
use proptest::prelude::*;

const BY: Asker = Asker {
    at: At(0),
    pixel: 0,
};

fn grey(width: u32, height: u32, depth: u32, values: &[f32]) -> Grid {
    Grid {
        width,
        height,
        depth,
        texels: values.iter().map(|v| [*v; 4]).collect(),
    }
}

fn flat(levels: Vec<Grid>) -> Image {
    Image::new(TextureKind::Flat, Format::Float, 4, levels).unwrap()
}

/// One read of one image.
struct Read {
    image: Image,
    settings: Settings,
    placement: Placement,
    offset: [i8; 3],
    reference: Option<f32>,
}

impl Read {
    fn new(image: Image, settings: Settings) -> Self {
        Self {
            image,
            settings,
            placement: Placement::Ideal,
            offset: [0; 3],
            reference: None,
        }
    }

    fn card(self, fraction_bits: u32) -> Self {
        Self {
            placement: Placement::Card { fraction_bits },
            ..self
        }
    }

    fn at(&self, point: [f32; 3], level: Level) -> Number {
        let kind = self.image.kind();
        let mut images = Images::new(self.placement)
            .with_image("t", self.image.clone())
            .with_sampler("s", self.settings);
        let ask = Sample {
            by: BY,
            texture: &Texture {
                name: "t".into(),
                register: 0,
                kind,
            },
            sampler: &Sampler {
                name: "s".into(),
                register: 0,
                compares: self.reference.is_some(),
            },
            point: point.map(Number::exact),
            offset: self.offset,
            level,
            reference: self.reference.map(Number::exact),
        };
        images.sample(&ask).unwrap()[0]
    }

    fn finest(&self, point: [f32; 3]) -> Number {
        self.at(point, Level::Finest)
    }
}

#[track_caller]
fn sure(x: Number, wanted: f32) {
    assert!(
        x.sure().is_some_and(|x| x == wanted),
        "{x:?} should be {wanted}"
    );
}

#[track_caller]
fn near(x: Number, wanted: f64) {
    assert!(
        (f64::from(x.nominal()) - wanted).abs() < 1e-6,
        "{x:?} should be about {wanted}"
    );
}

fn numbered() -> Image {
    flat(vec![grey(2, 2, 1, &[0.0, 1.0, 2.0, 3.0])])
}

#[test]
fn between_four_texels() {
    let read = |address| {
        Read::new(
            numbered(),
            Settings {
                border: [10.0; 4],
                ..Settings::plain(Filter::Linear, address)
            },
        )
    };
    let clamp = read(Address::Clamp);
    sure(clamp.finest([0.5, 0.5, 0.0]), 1.5);
    // On a texel's centre, half way to the next, and on the edge.
    sure(clamp.finest([0.25, 0.25, 0.0]), 0.0);
    sure(clamp.finest([0.25, 0.5, 0.0]), 1.0);
    sure(clamp.finest([0.0, 0.25, 0.0]), 0.0);
    sure(read(Address::Wrap).finest([0.0, 0.25, 0.0]), 0.5);
    sure(read(Address::Wrap).finest([-3.0, 0.25, 0.0]), 0.5);
    sure(read(Address::Border).finest([0.0, 0.25, 0.0]), 5.0);
    sure(read(Address::Border).finest([7.0, 0.25, 0.0]), 10.0);
    // An infinity has no fraction, and a NaN is 0 in fixed point.
    sure(read(Address::Wrap).finest([f32::INFINITY, 0.25, 0.0]), 0.5);
    sure(clamp.finest([f32::NAN, 0.75, 0.0]), 2.0);
    // One texel to the right.
    sure(
        Read {
            offset: [1, 0, 0],
            ..clamp
        }
        .finest([0.25, 0.25, 0.0]),
        1.0,
    );
}

#[test]
fn the_nearest_texel() {
    let read = Read::new(numbered(), Settings::plain(Filter::Nearest, Address::Clamp));
    sure(read.finest([0.5, 0.0, 0.0]), 1.0);
    sure(read.finest([0.499, 0.9, 0.0]), 2.0);
    // Exactly between two texels, 0.6 of the last bit decides.
    let read = read.card(8);
    let edge = read.finest([0.5, 0.0, 0.0]);
    assert!(edge.nominal() == 1.0 && edge.may().hold(0.0), "{edge:?}");
    sure(read.finest([0.49, 0.1, 0.0]), 0.0);
}

#[test]
fn a_nan_among_the_texels() {
    let image = || flat(vec![grey(2, 1, 1, &[5.0, f32::NAN])]);
    // On the edge between the two a card may read either.
    let edge = Read::new(image(), Settings::plain(Filter::Nearest, Address::Clamp)).card(8);
    let read = edge.finest([0.4999, 0.5, 0.0]);
    assert!(read.nominal() == 5.0 && read.may().may_be_nan(), "{read:?}");
    sure(edge.finest([0.25, 0.5, 0.0]), 5.0);
    let mixed = Read::new(image(), Settings::plain(Filter::Linear, Address::Clamp));
    assert!(mixed.finest([0.5, 0.5, 0.0]).nominal().is_nan());
}

#[test]
fn between_levels() {
    let image = || {
        flat(vec![
            grey(4, 4, 1, &[0.0; 16]),
            grey(2, 2, 1, &[8.0; 4]),
            grey(1, 1, 1, &[16.0]),
        ])
    };
    let exact = Number::exact;
    let settings = Settings::plain(Filter::Linear, Address::Clamp);
    let read = Read::new(image(), settings);
    let at = |read: &Read, level| read.at([0.5; 3], Level::At(exact(level)));
    sure(at(&read, 0.25), 2.0);
    sure(at(&read, -3.0), 0.0);
    sure(at(&read, 9.0), 16.0);
    sure(
        at(
            &Read::new(
                image(),
                Settings {
                    bias: 1.0,
                    ..settings
                },
            ),
            0.25,
        ),
        10.0,
    );
    sure(
        at(
            &Read::new(
                image(),
                Settings {
                    greatest_level: 0.5,
                    ..settings
                },
            ),
            2.0,
        ),
        4.0,
    );
    let nearest = Read::new(
        image(),
        Settings {
            levels: Filter::Nearest,
            ..settings
        },
    );
    sure(at(&nearest, 0.5), 8.0);
    sure(at(&nearest, 0.49), 0.0);
    // The clamp to the last level drops a NaN.
    let lost = at(&read, f32::NAN);
    assert!(lost.nominal() == 16.0 && lost.may().hold(0.0), "{lost:?}");

    // Movements are given in texels here; the texture has four.
    let moved = |read: &Read, across: [f32; 2], down: [f32; 2], bias| {
        let way = |w: [f32; 2]| [exact(w[0] / 4.0), exact(w[1] / 4.0), exact(0.0)];
        read.at(
            [0.5; 3],
            Level::Gradients {
                across: way(across),
                down: way(down),
                bias: exact(bias),
            },
        )
    };
    sure(moved(&read, [2.0, 0.0], [0.0, 1.0], 0.0), 8.0);
    sure(moved(&read, [2.0, 0.0], [1.0, 0.0], 0.0), 8.0);
    sure(moved(&read, [0.0, 0.0], [0.0, 0.0], 0.0), 0.0);
    sure(moved(&read, [2.0, 0.0], [0.0, 1.0], 0.5), 12.0);
    // (1, 0) and (1, 1) span an ellipse whose long half axis is the golden ratio.
    let golden = (1.0 + 5_f64.sqrt()) / 2.0;
    near(
        moved(&read, [1.0, 0.0], [1.0, 1.0], 0.0),
        8.0 * golden.log2(),
    );
    // A card may take the longer of the two instead: the root of 2, which is half a level.
    let card = moved(&read.card(8), [1.0, 0.0], [1.0, 1.0], 0.0);
    assert!(
        card.may().hold(4.0) && !card.may().hold(3.9) && !card.may().hold(6.5),
        "{card:?}"
    );
}

#[test]
fn comparing_with_depths() {
    let depths = [0.2_f32, 0.4, 0.6, 0.8].map(|d| (d * 65535.0).round());
    let image = Image::new(
        TextureKind::Flat,
        Format::Unorm16,
        1,
        vec![grey(2, 2, 1, &depths)],
    )
    .unwrap();
    let settings = Settings {
        levels: Filter::Nearest,
        ..Settings::plain(Filter::Linear, Address::Clamp)
    };
    let read = |reference| Read {
        reference: Some(reference),
        ..Read::new(image.clone(), settings)
    };
    // 1 where the reference is not above the depth.
    sure(read(0.5).finest([0.5, 0.5, 0.0]), 0.5);
    sure(read(0.3).finest([0.5, 0.5, 0.0]), 0.75);
    sure(read(0.3).finest([0.25, 0.25, 0.0]), 0.0);
    // The reference is held to 0..1 and takes the depth's precision: a tenth of a step above still passes.
    sure(read(-5.0).finest([0.5, 0.5, 0.0]), 1.0);
    sure(
        read((depths[1] + 0.1) / 65535.0).finest([0.75, 0.25, 0.0]),
        1.0,
    );
    sure(
        read((depths[1] + 0.9) / 65535.0).finest([0.75, 0.25, 0.0]),
        0.0,
    );
    // Half a step above, cards differ.
    let open = read((depths[1] + 0.5) / 65535.0)
        .card(8)
        .finest([0.75, 0.25, 0.0]);
    assert!(open.may().hold(0.0) && open.may().hold(1.0), "{open:?}");
}

#[test]
fn stored_colours() {
    let image = |format, stored: f32| {
        Image::new(TextureKind::Flat, format, 4, vec![grey(1, 1, 1, &[stored])]).unwrap()
    };
    let settings = Settings::plain(Filter::Nearest, Address::Clamp);
    let read = |format, stored| Read::new(image(format, stored), settings);
    sure(read(Format::Unorm8, 51.0).finest([0.5; 3]), 0.2);
    // ((128 / 255 + 0.055) / 1.055) ^ 2.4 and, below the bend, 10 / 255 / 12.92.
    near(read(Format::Srgb8, 128.0).finest([0.5; 3]), 0.215_860_5);
    near(read(Format::Srgb8, 10.0).finest([0.5; 3]), 0.003_035_27);
    // A card may be half a step off, but not at the ends.
    let card = read(Format::Srgb8, 128.0).card(8).finest([0.5; 3]);
    let steps = |stored: f64| ((stored / 255.0 + 0.055) / 1.055).powf(2.4) as f32;
    assert!(
        card.may().hold(steps(128.49)) && !card.may().hold(steps(128.51)),
        "{card:?}"
    );
    sure(read(Format::Srgb8, 255.0).card(8).finest([0.5; 3]), 1.0);
}

#[test]
fn slices_and_layers() {
    let values: Vec<f32> = (0..8).map(|v| v as f32).collect();
    let volume = Image::new(
        TextureKind::Volume,
        Format::Float,
        4,
        vec![grey(2, 2, 2, &values)],
    )
    .unwrap();
    let read = Read::new(volume, Settings::plain(Filter::Linear, Address::Clamp));
    sure(read.finest([0.5, 0.5, 0.5]), 3.5);
    sure(read.finest([0.25, 0.25, 0.5]), 2.0);
    let layers = Image::new(
        TextureKind::Layers,
        Format::Float,
        4,
        vec![grey(2, 2, 2, &values)],
    )
    .unwrap();
    let read = Read::new(layers, Settings::plain(Filter::Linear, Address::Wrap));
    // To the nearest layer, half to the even one, and never beyond the last.
    sure(read.finest([0.25, 0.25, 0.5]), 0.0);
    sure(read.finest([0.25, 0.25, 0.6]), 4.0);
    sure(read.finest([0.25, 0.25, 9.0]), 4.0);
}

/// Faces of `size` texels a side whose value is a function of the direction to the texel's centre.
fn cube(size: u32, value: impl Fn([f32; 3]) -> f32) -> Image {
    // The direction of a place on each face, from the table of Direct3D's cube maps.
    let way = |face, u: f32, v: f32| match face {
        0 => [1.0, -v, -u],
        1 => [-1.0, -v, u],
        2 => [u, 1.0, v],
        3 => [u, -1.0, -v],
        4 => [u, -v, 1.0],
        _ => [-u, -v, -1.0],
    };
    let centre = |i: u32| (2 * i + 1) as f32 / size as f32 - 1.0;
    let mut values = Vec::new();
    for face in 0..6 {
        for y in 0..size {
            values.extend((0..size).map(|x| value(way(face, centre(x), centre(y)))));
        }
    }
    Image::new(
        TextureKind::Cube,
        Format::Float,
        4,
        vec![grey(size, size, 6, &values)],
    )
    .unwrap()
}

#[test]
fn the_faces_of_a_cube() {
    let read = |value: fn([f32; 3]) -> f32| {
        Read::new(
            cube(4, value),
            Settings::plain(Filter::Linear, Address::Clamp),
        )
    };
    // Each texel holds one component of its own direction, so a read gives that of the direction asked for.
    let directions = [
        [1.0, 0.3, -0.6],
        [-1.0, 0.3, -0.6],
        [0.3, 1.0, -0.6],
        [0.3, -1.0, -0.6],
        [0.3, -0.6, 1.0],
        [0.3, -0.6, -1.0],
    ];
    for way in directions {
        near(read(|w| w[0]).finest(way), f64::from(way[0]));
        near(
            read(|w| w[1]).finest(way.map(|c| c * 7.0)),
            f64::from(way[1]),
        );
        near(read(|w| w[2]).finest(way), f64::from(way[2]));
    }
    // A tie goes to z, then y.
    let faces = |way: [f32; 3]| {
        if way[2].abs() == 1.0 {
            3.0
        } else if way[1].abs() == 1.0 {
            2.0
        } else {
            1.0
        }
    };
    let nearest = Read::new(
        cube(4, faces),
        Settings::plain(Filter::Nearest, Address::Clamp),
    );
    sure(nearest.finest([1.0, 1.0, 1.0]), 3.0);
    sure(nearest.finest([1.0, 1.0, 0.1]), 2.0);
    sure(nearest.finest([1.0, 0.1, 0.1]), 1.0);
}

#[test]
fn the_corner_of_a_cube() {
    let faces = |way: [f32; 3]| {
        if way[2] == 1.0 {
            3.0
        } else if way[1] == 1.0 {
            6.0
        } else if way[0] == 1.0 {
            12.0
        } else {
            0.0
        }
    };
    let read = Read::new(
        cube(4, faces),
        Settings::plain(Filter::Linear, Address::Clamp),
    );
    // At the corner the own texel and its two neighbours have a quarter each, and the missing one is their mean.
    near(read.finest([1.0, 1.0, 1.0]), (3.0 + 6.0 + 12.0) / 3.0);
    // Shared between the two neighbours it counts as theirs: (3 + 6 + 12 + 9) / 4.
    let card = read.card(8).finest([1.0, 1.0, 1.0]);
    assert!(card.may().hold(7.5), "{card:?}");
}

#[test]
fn a_single_texel() {
    let mut images = Images::new(Placement::Ideal).with_image("t", numbered());
    let texture = Texture {
        name: "t".into(),
        register: 0,
        kind: TextureKind::Flat,
    };
    let mut load = |texel, level| {
        let texel = images
            .load(&Load {
                by: BY,
                texture: &texture,
                texel,
                level,
            })
            .unwrap();
        texel[0].sure().map(f32::from_bits)
    };
    assert_eq!(load([1, 1, 99], 0), Some(3.0));
    // Nothing outside.
    assert_eq!(
        [load([2, 1, 0], 0), load([-1, 1, 0], 0), load([1, 1, 0], 1)],
        [Some(0.0); 3]
    );
    let red = Image::new(
        TextureKind::Flat,
        Format::Unorm8,
        1,
        vec![grey(1, 1, 1, &[51.0])],
    )
    .unwrap();
    let mut images = Images::new(Placement::Ideal).with_image("t", red);
    let texel = images
        .load(&Load {
            by: BY,
            texture: &texture,
            texel: [0; 3],
            level: 0,
        })
        .unwrap();
    assert_eq!(
        texel.map(Lane::sure),
        [0.2_f32, 0.0, 0.0, 1.0].map(|x| Some(x.to_bits()))
    );
}

#[test]
fn wrong_pictures() {
    let build = |format, levels| Image::new(TextureKind::Flat, format, 4, levels).unwrap_err();
    let level = |width: u32| grey(width, 1, 1, &vec![0.0; width as usize]);
    assert_eq!(build(Format::Float, vec![]), ImageError::NoLevels);
    let wanted = ImageError::Extent {
        level: 1,
        given: [3, 1, 1],
        wanted: [2, 1, 1],
    };
    assert_eq!(build(Format::Float, vec![level(4), level(3)]), wanted);
    let wanted = ImageError::Value {
        level: 0,
        value: 256.0,
        format: Format::Unorm8,
    };
    assert_eq!(build(Format::Unorm8, vec![grey(1, 1, 1, &[256.0])]), wanted);
}

/// The plain second way: finds the four texels of one place, with coordinates cut to 8 bits, and mixes them in
/// 32-bit floats, as a card does it.
fn by_a_card(
    fraction_bits: u32,
    values: &[f32],
    size: [i64; 2],
    address: Address,
    point: [f32; 2],
) -> f32 {
    let steps = 1 << fraction_bits;
    let place = |axis: usize| {
        let texels = point[axis] * size[axis] as f32 - 0.5;
        let fixed = (texels * steps as f32).round() as i64;
        (
            fixed.div_euclid(steps),
            fixed.rem_euclid(steps) as f32 / steps as f32,
        )
    };
    let ((x, right), (y, below)) = (place(0), place(1));
    let texel = |x: i64, y: i64| {
        let [x, y] = [(x, size[0]), (y, size[1])].map(|(i, n)| match address {
            Address::Wrap => Some(i.rem_euclid(n)),
            Address::Clamp => Some(i.clamp(0, n - 1)),
            Address::Border => Some(i).filter(|i| (0..n).contains(i)),
        });
        x.zip(y)
            .map_or(-1.0, |(x, y)| values[(y * size[0] + x) as usize])
    };
    let four = [
        texel(x, y),
        texel(x + 1, y),
        texel(x, y + 1),
        texel(x + 1, y + 1),
    ];
    let [above, under] = [0, 2].map(|n| four[n] * (1.0 - right) + four[n + 1] * right);
    let mixed = above * (1.0 - below) + under * below;
    // Rounding may not leave the range of the texels (7.18.16.3).
    mixed.clamp(
        four.into_iter().fold(f32::MAX, f32::min),
        four.into_iter().fold(f32::MIN, f32::max),
    )
}

/// In the middle of a saddle the exact place hardly counts. What is left between texels that cancel is rounding,
/// and that goes by their size, not by the small result.
#[test]
fn texels_that_cancel() {
    for n in 0..100 {
        let x = 1.0 + n as f32 / 97.0;
        let values = [x, -1.001 * x, -1.0007 * x, 1.0002 * x];
        let settings = Settings::plain(Filter::Linear, Address::Clamp);
        let read = Read::new(flat(vec![grey(2, 2, 1, &values)]), settings).card(20);
        // One step of the fraction beside the middle.
        let point = [0.5 + 0.5_f32.powi(21); 2];
        let ours = read.finest([point[0], point[1], 0.0]);
        let card = by_a_card(20, &values, [2, 2], Address::Clamp, point);
        assert!(ours.may().hold(card), "{card} is not in {ours:?}");
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 5_000, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn a_card_with_eight_bits(
        values in prop::collection::vec(prop_oneof![-4.0_f32..4.0, Just(3.7), Just(-3.7)], 15),
        point in [-2.5_f32..2.5, -2.5_f32..2.5],
        address in prop::sample::select(vec![Address::Wrap, Address::Clamp, Address::Border]),
    ) {
        let settings = Settings { border: [-1.0; 4], ..Settings::plain(Filter::Linear, address) };
        let read = Read::new(flat(vec![grey(5, 3, 1, &values)]), settings).card(8);
        let ours = read.finest([point[0], point[1], 0.0]);
        let card = by_a_card(8, &values, [5, 3], address, point);
        prop_assert!(ours.may().hold(card), "{card} is not in {ours:?}");
        // 1/256 of a texel each way, between texels that differ by 8 at most.
        let within = ours.may().numbers().unwrap();
        prop_assert!(within.high() - within.low() < 0.1, "{ours:?}");
    }

    /// Read from either side of an edge, a cube gives the same.
    #[test]
    fn no_seam_along_an_edge(
        values in prop::collection::vec(0.0_f32..1.0, 54),
        along in -0.99_f32..0.99,
        signs in [any::<bool>(), any::<bool>()],
        axis in 0..3_usize,
    ) {
        let image = Image::new(TextureKind::Cube, Format::Float, 4, vec![grey(3, 3, 6, &values)]).unwrap();
        let read = Read::new(image, Settings::plain(Filter::Linear, Address::Clamp));
        let ends = signs.map(|minus| if minus { -1.0 } else { 1.0 });
        let at = |first: f32, second: f32| {
            let mut way = [0.0; 3];
            way[axis] = along;
            way[(axis + 1) % 3] = ends[0] * first;
            way[(axis + 2) % 3] = ends[1] * second;
            f64::from(read.finest(way).nominal())
        };
        let (one, other) = (at(1.0, 0.999_999), at(0.999_999, 1.0));
        prop_assert!((one - other).abs() < 1e-4, "{one} and {other}");
    }
}
