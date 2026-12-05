//! Client-report kind 6: a match's performance summary (client patch 286,
//! `docs/notes/perf-readout.md`, "Collected"), sent once at the match's end
//! by a game whose player ticked the launcher's "Measure performance". A
//! fixed body of small bounded numbers; one that breaks any bound is refused
//! whole. The server only logs it.
//!
//! ```text
//! u8 version (1)  u8 revision  u8 renderer  u8 preset (0..=10, FFh none)
//! u16 seconds  u16 fps median  u16 fps 1 % low  u16 worst frame ms
//! u16 seconds by limit: frame limit, video memory, GPU, CPU game, CPU render, none
//! u16 drops  u16 width  u16 height (both 0: unknown)
//! u8 anti-aliasing  u8 ambient occlusion  u8 shadows  u8 textures  u8 geometry  u8 decorations
//! ```
//! Little-endian. The limits' seconds add up to `seconds`. Each setting is
//! the game's own value (its render options, the options menu's index), FFh
//! unknown; a value outside its set refuses the report.

/// The body's bytes.
pub(crate) const SIZE: usize = 36;
/// This format's version.
pub const VERSION: u8 = 1;
/// A match's seconds at most (four hours).
pub const MAX_SECONDS: u16 = 4 * 3600;
/// A frame rate at most.
pub const MAX_FPS: u16 = 2000;
/// A worst frame at most, ms (a minute).
pub const MAX_WORST_MS: u16 = 60_000;
/// The graphics preset (`r_graphics_quality`) at most.
pub const MAX_PRESET: u8 = 10;
/// A side of the resolution, at least and at most.
pub const MIN_SIDE: u16 = 320;
pub const MAX_SIDE: u16 = 16_384;

/// The renderer the game ran.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Renderer {
    DirectX11,
    Vulkan,
}

impl Renderer {
    pub fn word(self) -> &'static str {
        match self {
            Renderer::DirectX11 => "dx11",
            Renderer::Vulkan => "vulkan",
        }
    }

    pub(crate) fn byte(self) -> u8 {
        match self {
            Renderer::DirectX11 => 0,
            Renderer::Vulkan => 1,
        }
    }

    pub(crate) fn of(byte: u8) -> Option<Renderer> {
        match byte {
            0 => Some(Renderer::DirectX11),
            1 => Some(Renderer::Vulkan),
            _ => None,
        }
    }
}

/// A graphics setting of the options menu: a closed set of the game's values
/// (the menu's index), its byte that value and its word the menu's label.
macro_rules! setting {
    ($(#[$doc:meta])* $name:ident { $($variant:ident = $byte:literal $word:literal),+ $(,)? }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $name {
            $($variant),+
        }

        impl $name {
            pub fn of(value: u32) -> Option<$name> {
                match value {
                    $($byte => Some($name::$variant),)+
                    _ => None,
                }
            }

            pub fn byte(self) -> u8 {
                match self {
                    $($name::$variant => $byte),+
                }
            }

            pub fn word(self) -> &'static str {
                match self {
                    $($name::$variant => $word),+
                }
            }
        }
    };
}

setting! {
    /// `r_antialiasing_method` (render options +F0h): stage_postprocess::execute
    /// runs FXAA at 1 and temporal AA at 2 (0x1B22F1).
    AntiAliasing { Off = 0 "off", Fxaa = 1 "fxaa", Taa = 2 "2xtaa" }
}

setting! {
    /// `r_ambient_occlusion_quality` (render options +ECh): 0 none; SSDO at 3
    /// with `r_ssdo`.
    AmbientOcclusion { Off = 0 "off", Ssao = 1 "ssao", Hbao = 2 "hbao", Ssdo = 3 "ssdo" }
}

setting! {
    /// `r_shadow_quality` (render options +9Ch): the sun's shadow maps' size
    /// and the shadow filter.
    Shadows { Low = 0 "low", Medium = 1 "medium", High = 2 "high", Ultra = 3 "ultra" }
}

setting! {
    /// `r_texture_quality` (render options +C8h).
    Textures { Low = 0 "low", Medium = 1 "medium", High = 2 "high" }
}

setting! {
    /// `r_geometry_quality` (render options +D4h): the models' detail with
    /// distance.
    Geometry { Medium = 0 "medium", High = 1 "high" }
}

setting! {
    /// `r_decorations_quality` (render options +F4h): the grass and
    /// decorations.
    Decorations { Low = 0 "low", Medium = 1 "medium", High = 2 "high" }
}

/// The graphics settings a match ran with, each None when unknown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    pub antialiasing: Option<AntiAliasing>,
    pub ambient_occlusion: Option<AmbientOcclusion>,
    pub shadows: Option<Shadows>,
    pub textures: Option<Textures>,
    pub geometry: Option<Geometry>,
    pub decorations: Option<Decorations>,
}

impl Settings {
    pub(crate) fn bytes(self) -> [u8; 6] {
        [
            self.antialiasing.map_or(0xFF, AntiAliasing::byte),
            self.ambient_occlusion.map_or(0xFF, AmbientOcclusion::byte),
            self.shadows.map_or(0xFF, Shadows::byte),
            self.textures.map_or(0xFF, Textures::byte),
            self.geometry.map_or(0xFF, Geometry::byte),
            self.decorations.map_or(0xFF, Decorations::byte),
        ]
    }

    /// FFh unknown, another value outside its set refused.
    pub(crate) fn parse(bytes: [u8; 6]) -> Option<Settings> {
        fn one<T>(byte: u8, of: fn(u32) -> Option<T>) -> Option<Option<T>> {
            match byte {
                0xFF => Some(None),
                value => of(u32::from(value)).map(Some),
            }
        }
        let [aa, ao, shadows, textures, geometry, decorations] = bytes;
        Some(Settings {
            antialiasing: one(aa, AntiAliasing::of)?,
            ambient_occlusion: one(ao, AmbientOcclusion::of)?,
            shadows: one(shadows, Shadows::of)?,
            textures: one(textures, Textures::of)?,
            geometry: one(geometry, Geometry::of)?,
            decorations: one(decorations, Decorations::of)?,
        })
    }
}

/// The game's resolution (its render options' `r_resolution_x` and `_y`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Resolution {
    width: u16,
    height: u16,
}

impl Resolution {
    pub fn new(width: u16, height: u16) -> Option<Resolution> {
        let side = MIN_SIDE..=MAX_SIDE;
        (side.contains(&width) && side.contains(&height)).then_some(Resolution { width, height })
    }

    pub fn width(self) -> u16 {
        self.width
    }

    pub fn height(self) -> u16 {
        self.height
    }
}

/// The graphics preset (its render options' `r_graphics_quality`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preset(u8);

impl Preset {
    pub fn new(value: u8) -> Option<Preset> {
        (value <= MAX_PRESET).then_some(Preset(value))
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

/// How many of the match's seconds each limit held (the readout's limit of
/// each second; "GPU or vertical sync" is the GPU's).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LimitSeconds {
    pub frame_cap: u16,
    pub video_memory: u16,
    pub gpu: u16,
    pub game_thread: u16,
    pub render_thread: u16,
    pub none: u16,
}

impl LimitSeconds {
    fn all(self) -> [u16; 6] {
        [self.frame_cap, self.video_memory, self.gpu, self.game_thread, self.render_thread, self.none]
    }

    fn total(self) -> u32 {
        self.all().iter().map(|&s| u32::from(s)).sum()
    }
}

/// A match's numbers: the frame rate's median and 1 % low (the second at the
/// 1st percentile of the seconds by frame rate), its worst frame, the
/// seconds by limit, the drops (the readout's rule), the renderer, the
/// resolution, the preset and the graphics settings, and the exe's revision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Summary {
    revision: u8,
    seconds: u16,
    fps_median: u16,
    fps_low: u16,
    worst_ms: u16,
    limits: LimitSeconds,
    drops: u16,
    renderer: Renderer,
    resolution: Option<Resolution>,
    preset: Option<Preset>,
    settings: Settings,
}

/// The values of a summary, as the game gathers them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Values {
    pub revision: u8,
    pub fps_median: u16,
    pub fps_low: u16,
    pub worst_ms: u16,
    pub limits: LimitSeconds,
    pub drops: u16,
    pub renderer: Renderer,
    pub resolution: Option<Resolution>,
    pub preset: Option<Preset>,
    pub settings: Settings,
}

impl Summary {
    /// The summary of these values, when they are one: at least a second, at
    /// most [`MAX_SECONDS`], the frame rates and the worst frame within their
    /// bounds, the low no more than the median, the drops no more than the
    /// seconds.
    pub fn new(values: Values) -> Option<Summary> {
        let Values { revision, fps_median, fps_low, worst_ms, limits, drops, renderer, resolution, preset, settings } = values;
        let seconds = u16::try_from(limits.total()).ok().filter(|&s| (1..=MAX_SECONDS).contains(&s))?;
        let fine = fps_median <= MAX_FPS && fps_low <= fps_median && worst_ms <= MAX_WORST_MS && drops <= seconds;
        fine.then_some(Summary {
            revision, seconds, fps_median, fps_low, worst_ms, limits, drops, renderer, resolution, preset, settings,
        })
    }

    pub fn revision(&self) -> u8 {
        self.revision
    }

    pub fn seconds(&self) -> u16 {
        self.seconds
    }

    pub fn fps_median(&self) -> u16 {
        self.fps_median
    }

    pub fn fps_low(&self) -> u16 {
        self.fps_low
    }

    pub fn worst_ms(&self) -> u16 {
        self.worst_ms
    }

    pub fn limits(&self) -> LimitSeconds {
        self.limits
    }

    pub fn drops(&self) -> u16 {
        self.drops
    }

    pub fn renderer(&self) -> Renderer {
        self.renderer
    }

    pub fn resolution(&self) -> Option<Resolution> {
        self.resolution
    }

    pub fn preset(&self) -> Option<Preset> {
        self.preset
    }

    pub fn settings(&self) -> Settings {
        self.settings
    }

    pub(crate) fn write(&self, body: &mut [u8]) -> Option<usize> {
        let out = body.get_mut(..SIZE)?;
        let (width, height) = self.resolution.map_or((0, 0), |r| (r.width, r.height));
        let head = [VERSION, self.revision, self.renderer.byte(), self.preset.map_or(0xFF, Preset::get)];
        let [frame_cap, video_memory, gpu, game_thread, render_thread, none] = self.limits.all();
        let words = [
            self.seconds, self.fps_median, self.fps_low, self.worst_ms,
            frame_cap, video_memory, gpu, game_thread, render_thread, none,
            self.drops, width, height,
        ];
        let bytes = head.into_iter().chain(words.into_iter().flat_map(u16::to_le_bytes)).chain(self.settings.bytes());
        for (slot, byte) in out.iter_mut().zip(bytes) {
            *slot = byte;
        }
        Some(SIZE)
    }

    /// Exactly a summary of this version, every field within its bounds.
    pub(crate) fn parse(body: &[u8]) -> Option<Summary> {
        let body: &[u8; SIZE] = body.try_into().ok()?;
        let (&[version, revision, renderer, preset], rest) = body.split_first_chunk::<4>()?;
        if version != VERSION {
            return None;
        }
        let (words, &settings) = rest.split_last_chunk::<6>()?;
        let settings = Settings::parse(settings)?;
        let mut words = words.chunks_exact(2).filter_map(|w| match *w {
            [low, high] => Some(u16::from_le_bytes([low, high])),
            _ => None,
        });
        let mut next = || words.next();
        let (seconds, fps_median, fps_low, worst_ms) = (next()?, next()?, next()?, next()?);
        let limits = LimitSeconds {
            frame_cap: next()?,
            video_memory: next()?,
            gpu: next()?,
            game_thread: next()?,
            render_thread: next()?,
            none: next()?,
        };
        let (drops, width, height) = (next()?, next()?, next()?);
        let resolution = match (width, height) {
            (0, 0) => None,
            _ => Some(Resolution::new(width, height)?),
        };
        let preset = match preset {
            0xFF => None,
            value => Some(Preset::new(value)?),
        };
        let summary = Summary::new(Values {
            revision,
            fps_median,
            fps_low,
            worst_ms,
            limits,
            drops,
            renderer: Renderer::of(renderer)?,
            resolution,
            preset,
            settings,
        })?;
        (summary.seconds == seconds).then_some(summary)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec::Vec;
    use crate::report::{Body, Carrier, MAX_SIZE, Report, carrier_len};

    fn values() -> Values {
        Values {
            revision: 85,
            fps_median: 120,
            fps_low: 45,
            worst_ms: 85,
            limits: LimitSeconds { frame_cap: 10, video_memory: 0, gpu: 600, game_thread: 200, render_thread: 40, none: 50 },
            drops: 3,
            renderer: Renderer::DirectX11,
            resolution: Resolution::new(2560, 1440),
            preset: Preset::new(3),
            settings: Settings {
                antialiasing: Some(AntiAliasing::Taa),
                ambient_occlusion: Some(AmbientOcclusion::Hbao),
                shadows: Some(Shadows::Ultra),
                textures: Some(Textures::High),
                geometry: Some(Geometry::Medium),
                decorations: Some(Decorations::Low),
            },
        }
    }

    fn carrier_bytes(summary: Summary) -> Vec<u8> {
        let (bytes, len) = Report::Perf(summary).part(0x1234_5678, 0).unwrap();
        bytes[..len].to_vec()
    }

    /// The carrier's body (past the report's header).
    const BODY: usize = 15;

    #[test]
    fn a_summary_round_trips_in_one_carrier() {
        let summary = Summary::new(values()).unwrap();
        assert_eq!(summary.seconds(), 900);
        let bytes = carrier_bytes(summary);
        assert!(bytes.len() <= MAX_SIZE);
        assert_eq!(carrier_len(&bytes), Some(bytes.len()));
        let carrier = Carrier::parse(&bytes).unwrap();
        assert_eq!((carrier.match_id, carrier.part, carrier.parts), (0x1234_5678, 0, 1));
        assert_eq!(carrier.body, Body::Perf(summary));
        assert_eq!(carrier.key(), (6, 0, 0));
        // unknown resolution, preset and settings, Vulkan
        let bare = Summary::new(Values {
            resolution: None,
            preset: None,
            settings: Settings::default(),
            renderer: Renderer::Vulkan,
            ..values()
        })
        .unwrap();
        assert_eq!(Carrier::parse(&carrier_bytes(bare)).unwrap().body, Body::Perf(bare));
        // the settings' bytes: the game's values in order
        assert_eq!(&carrier_bytes(summary)[BODY + 30..], &[2, 2, 3, 2, 0, 0]);
    }

    #[test]
    fn values_out_of_bounds_make_no_summary() {
        let none = LimitSeconds::default();
        assert_eq!(Summary::new(Values { limits: none, ..values() }), None);
        let long = LimitSeconds { gpu: MAX_SECONDS, none: 1, ..none };
        assert_eq!(Summary::new(Values { limits: long, ..values() }), None);
        assert_eq!(Summary::new(Values { fps_low: 121, ..values() }), None);
        assert_eq!(Summary::new(Values { fps_median: MAX_FPS + 1, fps_low: 0, ..values() }), None);
        assert_eq!(Summary::new(Values { worst_ms: MAX_WORST_MS + 1, ..values() }), None);
        assert_eq!(Summary::new(Values { drops: 901, ..values() }), None);
        assert_eq!(Resolution::new(319, 1080), None);
        assert_eq!(Resolution::new(1920, MAX_SIDE + 1), None);
        assert_eq!(Preset::new(MAX_PRESET + 1), None);
    }

    #[test]
    fn a_malformed_carrier_is_refused_whole() {
        let good = carrier_bytes(Summary::new(values()).unwrap());
        let refused = |what: &str, bytes: Vec<u8>| assert_eq!(Carrier::parse(&bytes), None, "{what}");
        let set = |at: usize, byte: u8| {
            let mut bad = good.clone();
            bad[at] = byte;
            bad
        };
        // another version of the format (a newer or older game), an unknown renderer, a preset past the most
        refused("version 2", set(BODY, 2));
        refused("version 0", set(BODY, 0));
        refused("renderer 2", set(BODY + 2, 2));
        refused("preset 11", set(BODY + 3, MAX_PRESET + 1));
        // a setting outside its set (FFh is unknown)
        refused("anti-aliasing 3", set(BODY + 30, 3));
        refused("ambient occlusion 4", set(BODY + 31, 4));
        refused("shadows 4", set(BODY + 32, 4));
        refused("textures 3", set(BODY + 33, 3));
        refused("geometry 2", set(BODY + 34, 2));
        refused("decorations 3", set(BODY + 35, 3));
        assert!(Carrier::parse(&set(BODY + 35, 0xFF)).is_some());
        // the seconds not the limits' sum
        refused("seconds", set(BODY + 4, 0x85));
        // the low over the median
        refused("low", set(BODY + 8, 200));
        // half a resolution, one too small
        let mut half = good.clone();
        half[BODY + 26..BODY + 28].copy_from_slice(&0u16.to_le_bytes());
        refused("width 0", half);
        let mut small = good.clone();
        small[BODY + 26..BODY + 28].copy_from_slice(&100u16.to_le_bytes());
        refused("width 100", small);
        // cut short, one byte more, more parts
        refused("short", good[..good.len() - 1].to_vec());
        let mut longer = good.clone();
        longer.push(0);
        refused("longer", longer);
        let mut parts = good.clone();
        parts[14] = 2;
        refused("two parts", parts);
        assert!((0..good.len()).all(|cut| carrier_len(&good[..cut]).is_none()));
    }
}
