//! What a light is made of: each knob of the sky that a mission's light sets, by the name an author writes, with its
//! range, the unit it travels in and how it goes from one light to the next.

/// How a knob goes from one light to the next over a fade.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fade {
    /// Evenly.
    Even,
    /// A direction in degrees: evenly, the shorter way round.
    Round,
    /// For an amount of light: even in the square root, so that the eye sees an even darkening and not most of it at
    /// the end.
    Root,
    /// The new value from the fade's first frame: what the engine reckons anew whenever it changes.
    AtOnce,
}

/// One knob. A row of a light keeps it as a whole number of `1 / per_one`, from `least` to `most` of them.
#[derive(Clone, Copy, Debug)]
pub struct Knob {
    pub name: &'static str,
    pub least: i16,
    pub most: i16,
    pub per_one: u16,
    pub fade: Fade,
}

const fn knob(name: &'static str, least: i16, most: i16, per_one: u16, fade: Fade) -> Knob {
    // The products are reckoned as the constants are compiled, where one that does not fit fails the build.
    Knob { name, least: least * per_one as i16, most: most * per_one as i16, per_one, fade }
}

macro_rules! knobs {
    ($($id:ident = $name:literal, $most:literal, $per_one:literal, $fade:ident $(, from $least:literal)?;)*) => {
        /// The place of each knob in a row.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Id { $($id,)* }

        impl Id {
            pub(crate) const ALL: [Id; KNOBS.len()] = [$(Id::$id),*];
        }

        /// All of them, in the order of a row. A knob more is another layout of the tables.
        pub const KNOBS: [Knob; [$(Id::$id),*].len()] = [$(knob($name, 0 $(+ $least)?, $most, $per_one, Fade::$fade),)*];
    };
}

knobs! {
    // The moon (by day the sun): where it stands, its colour as the sky has it, how strongly it lights.
    // Under the horizon the moon or sun is not seen, and its glow stands over the place where it is.
    MoonHeight = "moon-height", 90, 10, Even, from -30;
    MoonTurn = "moon-turn", 360, 10, Round;
    MoonRed = "moon-red", 2, 1000, Even;
    MoonGreen = "moon-green", 2, 1000, Even;
    MoonBlue = "moon-blue", 2, 1000, Even;
    MoonStrength = "moon-strength", 10, 100, Even;
    MoonSize = "moon-size", 10, 100, Even;
    MoonDisc = "moon-disc", 10, 100, Even;
    // The disc that the sky itself draws at the moon's or sun's place, apart from the moon's picture, in the light's
    // colour (the map's `sun_size`; 0.8 by day). At night it reads as a grey dot; under the horizon its glow is the
    // pale strip of a first light.
    MoonSky = "moon-sky", 8, 100, Even;
    Stars = "stars-bright", 4, 1000, Even;
    CloudRed = "clouds-red", 2, 1000, Even;
    CloudGreen = "clouds-green", 2, 1000, Even;
    CloudBlue = "clouds-blue", 2, 1000, Even;
    CloudMoonlight = "clouds-moonlight", 4, 1000, Even;
    CloudSkylight = "clouds-skylight", 4, 1000, Even;
    // A knob is named as a mission's files write it: the line and its named value.
    // The light from all around: the map's probes on matt and on shining things, and the lamps that have no shadow.
    Probes = "around-probes", 2, 1000, Root;
    Shine = "around-shine", 2, 1000, Root;
    Indoors = "around-indoors", 2, 1000, Root;
    FogRed = "fog-red", 1, 10000, Even;
    FogGreen = "fog-green", 1, 10000, Even;
    FogBlue = "fog-blue", 1, 10000, Even;
    FogDensity = "fog-density", 1, 1000, Even;
    FogNear = "fog-near", 6000, 1, Even;
    FogFar = "fog-far", 6000, 1, Even;
    Blueshift = "look-blueshift", 100, 10, Even;
    Bloom = "look-bloom", 2, 1000, Even;
    // The air's own scattering: of the moon and of the light around, fine (rayleigh) and coarse (mie).
    Air = "air-fine", 100, 100, AtOnce;
    AirAround = "air-fine-around", 100, 100, AtOnce;
    Haze = "air-coarse", 100, 100, AtOnce;
    HazeAround = "air-coarse-around", 100, 100, AtOnce;
    GodRays = "look-god-rays", 10, 100, Even;
}

const _: () = {
    let mut at = 0;
    while at < KNOBS.len() {
        assert!(KNOBS[at].per_one >= 1);
        at += 1;
    }
    // A row is one entry of the tables, whose length is a byte.
    assert!(KNOBS.len() * 2 <= u8::MAX as usize);
};
