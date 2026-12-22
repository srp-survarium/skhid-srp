//! Client-report kind 6: a match's performance summary (client patch 286,
//! `docs/notes/perf-readout.md`, "Collected"), sent by a game whose player
//! ticked the launcher's "Measure performance": cumulative, once a minute
//! while the match's link is up and once more at the match's close. A fixed
//! body of small bounded numbers; one that breaks any bound is refused whole.
//! The server keeps a connection's newest and logs it once.
//!
//! ```text
//! u8 version (2)  u8 moment (modules::Moment: a minute or ended)
//! u8 revision  u8 renderer  u8 preset (0..=10, FFh none)
//! u16 width  u16 height (both 0: unknown)
//! u8 anti-aliasing  u8 ambient occlusion  u8 shadows  u8 textures  u8 geometry  u8 decorations
//! u16 join seconds  u16 join's worst frame ms
//! u16 played seconds (0: none yet, and every field below 0)
//! u16 fps median  u16 fps 1 % low  u16 worst frame ms
//! u16 seconds by limit: frame limit, video memory, GPU, CPU game, CPU render, none
//! u16 drops
//! u32 frames  u32 frames over 33 ms  u32 over 50 ms  u32 over 100 ms
//! 5 x (u16 seconds, u16 fps median): 1-4, 5-8, 9-12, 13-16, 17-20 players present
//! u16 game thread CPU ms a frame, median  u16 its 90th percentile (tenths; FFFFh unknown)
//! u8 render thread's wait for the game thread, mean %  u8 its 90th percentile %
//! u16 rollbacks a second, mean  u16 worst minute  u16 re-run ticks a second, mean  u16 worst minute (tenths)
//! u16 capped seconds by render-busy share: 0-19, 20-39, 40-59, 60-79, 80-100 %
//! u16 capped seconds by GPU-wait share, the same five
//! ```
//! Little-endian. The join (the seconds before the match's first world and
//! the [`JOIN_TAIL_SECONDS`] after it) is kept apart: every played field is
//! of the seconds after it. The limits' seconds add up to the played seconds,
//! each capped histogram to the frame limit's seconds, the buckets to at most
//! the played seconds. Each setting is the game's own value (its render
//! options, the options menu's index), FFh unknown; a value outside its set
//! refuses the report. Version 1 (revisions 86 to 91, sent only at a close
//! that never left the game) is refused: the server ships with the exe that
//! sends version 2, and an older game cannot play on it.

pub use crate::input_report::When;
use crate::modules::Moment;

/// The body's bytes.
pub(crate) const SIZE: usize = 111;
/// This format's version.
pub const VERSION: u8 = 2;
/// A match's seconds at most, join and played (four hours).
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
/// The seconds after the first world's load still counted as the join: the
/// players' textures and weapons' camo bake then (`bake_async`), and the
/// worst frames of every short stint measured live were there.
pub const JOIN_TAIL_SECONDS: u16 = 10;
/// The game thread's CPU time a frame at most, tenths of a ms (a second).
pub const MAX_GAME_TENTHS: u16 = 10_000;
/// Rollbacks a second at most, tenths: one a move, a move a frame, frames at
/// most [`MAX_FPS`]. The game counts a higher rate as this one ("at least").
pub const MAX_ROLLBACK_TENTHS: u16 = 20_000;
/// Re-run ticks a second at most, tenths: 3000, a third of a ms each, past
/// any CPU (a 16-player tick costs 1 to 4 ms). The game counts a higher rate
/// as this one ("at least").
pub const MAX_RERUN_TENTHS: u16 = 30_000;
/// The players-present buckets: 1-4, 5-8, 9-12, 13-16, 17-20.
pub const BUCKETS: usize = 5;
/// The players a bucket spans.
pub const BUCKET_PLAYERS: u8 = 4;
/// The share histograms' bins: 0-19 %, 20-39 %, 40-59 %, 60-79 %, 80-100 %.
pub const SHARE_BINS: usize = 5;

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

    fn byte(self) -> u8 {
        match self {
            Renderer::DirectX11 => 0,
            Renderer::Vulkan => 1,
        }
    }

    fn of(byte: u8) -> Option<Renderer> {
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
    /// runs FXAA at 1 and temporal AA at 2 (0x1B22F1); client patch 439 adds
    /// SMAA 1x at 3 and SMAA T2x at 4.
    AntiAliasing { Off = 0 "off", Fxaa = 1 "fxaa", Taa = 2 "2xtaa", Smaa = 3 "smaa", SmaaT2x = 4 "smaa_t2x" }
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
    fn bytes(self) -> [u8; 6] {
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
    fn parse(bytes: [u8; 6]) -> Option<Settings> {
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


/// How many of the played seconds each limit held (the readout's limit of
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

/// The played seconds' frames: all of them, and those longer than 33, 50
/// and 100 ms (30, 20 and 10 fps; each count holds the next).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameCounts {
    pub frames: u32,
    pub over_33: u32,
    pub over_50: u32,
    pub over_100: u32,
}

impl FrameCounts {
    /// Ordered, and possible in `seconds`: no more frames than [`MAX_FPS`] a
    /// second, no more than 31, 20 and 10 a second over 33, 50, 100 ms.
    fn fits(self, seconds: u16) -> bool {
        let s = u64::from(seconds);
        let FrameCounts { frames, over_33, over_50, over_100 } = self;
        over_100 <= over_50
            && over_50 <= over_33
            && over_33 <= frames
            && u64::from(frames) <= s.saturating_mul(u64::from(MAX_FPS))
            && u64::from(over_33) <= s.saturating_mul(31)
            && u64::from(over_50) <= s.saturating_mul(20)
            && u64::from(over_100) <= s.saturating_mul(10)
    }
}

/// The played seconds with a number of players present (bots too), and their
/// median frame rate (0 with no second).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bucket {
    pub seconds: u16,
    pub fps_median: u16,
}

impl Bucket {
    /// The bucket of `players` present (1 to 20); none for 0 or more.
    pub fn of(players: u8) -> Option<usize> {
        let index = usize::from(players.checked_sub(1)? / BUCKET_PLAYERS);
        (index < BUCKETS).then_some(index)
    }

    /// Its players, as the log names it (`1-4`).
    pub fn players(index: usize) -> (u8, u8) {
        let first = (index as u8).saturating_mul(BUCKET_PLAYERS).saturating_add(1);
        (first, first.saturating_add(BUCKET_PLAYERS.saturating_sub(1)))
    }

    fn fits(self) -> bool {
        self.fps_median <= MAX_FPS && (self.seconds > 0 || self.fps_median == 0)
    }
}

/// The game (logic) thread: its CPU time a frame, median and 90th percentile
/// of the played seconds (tenths of a ms; None when no second counted a game
/// frame), and the render thread's wait for its frame, as a share of each
/// second, mean and 90th percentile.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GameThread {
    pub frame_tenths: Option<Centre>,
    pub wait_mean: u8,
    pub wait_p90: u8,
}

/// A median and a 90th percentile, the second no lower.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Centre {
    pub median: u16,
    pub p90: u16,
}

impl GameThread {
    fn fits(self) -> bool {
        let frame = self.frame_tenths.is_none_or(|c| c.median <= c.p90 && c.p90 <= MAX_GAME_TENTHS);
        frame && self.wait_mean <= 100 && self.wait_p90 <= 100
    }
}

/// A count a second over the played seconds, in tenths: its mean, and the
/// worst minute's (the played seconds in minutes, the last one partial).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rate {
    pub mean_tenths: u16,
    pub worst_minute_tenths: u16,
}

impl Rate {
    fn fits(self, most: u16) -> bool {
        self.mean_tenths <= most && self.worst_minute_tenths <= most
    }
}

/// The capped seconds (the frame limit's: the Settings' limit, vsync, an
/// outside limit) by how busy the render thread was and how long it waited
/// for the GPU, each in five bins of 20 %: the headroom a capped game had.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Capped {
    pub render: [u16; SHARE_BINS],
    pub gpu: [u16; SHARE_BINS],
}

impl Capped {
    /// The bin of a share (0 to 100 %).
    pub fn bin(share: u32) -> usize {
        (share as usize / 20).min(SHARE_BINS - 1)
    }

    fn fits(self, capped: u16) -> bool {
        let sum = |bins: [u16; SHARE_BINS]| bins.iter().map(|&s| u32::from(s)).sum::<u32>();
        sum(self.render) == u32::from(capped) && sum(self.gpu) == u32::from(capped)
    }
}

/// The seconds after the join, once there is one: everything measured of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Played {
    seconds: u16,
    fps_median: u16,
    fps_low: u16,
    worst_ms: u16,
    limits: LimitSeconds,
    drops: u16,
    frames: FrameCounts,
    buckets: [Bucket; BUCKETS],
    game: GameThread,
    rollbacks: Rate,
    reruns: Rate,
    capped: Capped,
}

/// The values of the played seconds, as the game gathers them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlayedValues {
    pub fps_median: u16,
    pub fps_low: u16,
    pub worst_ms: u16,
    pub limits: LimitSeconds,
    pub drops: u16,
    pub frames: FrameCounts,
    pub buckets: [Bucket; BUCKETS],
    pub game: GameThread,
    pub rollbacks: Rate,
    pub reruns: Rate,
    pub capped: Capped,
}

impl Played {
    /// These values, when they are played seconds: at least one, at most
    /// [`MAX_SECONDS`], every field within its bounds.
    pub fn new(values: PlayedValues) -> Option<Played> {
        let PlayedValues { fps_median, fps_low, worst_ms, limits, drops, frames, buckets, game, rollbacks, reruns, capped } =
            values;
        let seconds = u16::try_from(limits.total()).ok().filter(|&s| (1..=MAX_SECONDS).contains(&s))?;
        let bucketed: u32 = buckets.iter().map(|b| u32::from(b.seconds)).sum();
        let fine = fps_median <= MAX_FPS
            && fps_low <= fps_median
            && worst_ms <= MAX_WORST_MS
            && drops <= seconds
            && frames.fits(seconds)
            && buckets.iter().all(|b| b.fits())
            && bucketed <= u32::from(seconds)
            && game.fits()
            && rollbacks.fits(MAX_ROLLBACK_TENTHS)
            && reruns.fits(MAX_RERUN_TENTHS)
            && capped.fits(limits.frame_cap);
        fine.then_some(Played {
            seconds, fps_median, fps_low, worst_ms, limits, drops, frames, buckets, game, rollbacks, reruns, capped,
        })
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
    pub fn frames(&self) -> FrameCounts {
        self.frames
    }
    pub fn buckets(&self) -> [Bucket; BUCKETS] {
        self.buckets
    }
    pub fn game(&self) -> GameThread {
        self.game
    }
    pub fn rollbacks(&self) -> Rate {
        self.rollbacks
    }
    pub fn reruns(&self) -> Rate {
        self.reruns
    }
    pub fn capped(&self) -> Capped {
        self.capped
    }
}

/// The join: the seconds measured before the match's first world was in and
/// the [`JOIN_TAIL_SECONDS`] after, and their worst frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Join {
    pub seconds: u16,
    pub worst_ms: u16,
}

/// What a game says of its setup: the exe's revision, the renderer, the
/// resolution, the preset and the graphics settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Setup {
    pub revision: u8,
    pub renderer: Renderer,
    pub resolution: Option<Resolution>,
    pub preset: Option<Preset>,
    pub settings: Settings,
}

/// A match's summary at a moment: its setup, the join and the played seconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Summary {
    moment: When,
    setup: Setup,
    join: Join,
    played: Option<Played>,
}

impl Summary {
    /// A summary, when there is a second in it and the join and the played
    /// seconds fit [`MAX_SECONDS`] together.
    pub fn new(moment: When, setup: Setup, join: Join, played: Option<Played>) -> Option<Summary> {
        let played_seconds = played.map_or(0, |p| u32::from(p.seconds));
        let all = u32::from(join.seconds).saturating_add(played_seconds);
        let fine = (1..=u32::from(MAX_SECONDS)).contains(&all) && join.worst_ms <= MAX_WORST_MS;
        fine.then_some(Summary { moment, setup, join, played })
    }

    pub fn moment(&self) -> When {
        self.moment
    }
    pub fn setup(&self) -> Setup {
        self.setup
    }
    pub fn join(&self) -> Join {
        self.join
    }
    pub fn played(&self) -> Option<Played> {
        self.played
    }

    pub(crate) fn write(&self, body: &mut [u8]) -> Option<usize> {
        let out = body.get_mut(..SIZE)?;
        let mut w = Writer { out, at: 0 };
        let s = self.setup;
        let (width, height) = s.resolution.map_or((0, 0), |r| (r.width, r.height));
        w.bytes(&[VERSION, self.moment.wire().byte(), s.revision, s.renderer.byte(), s.preset.map_or(0xFF, Preset::get)]);
        w.u16s(&[width, height]);
        w.bytes(&s.settings.bytes());
        w.u16s(&[self.join.seconds, self.join.worst_ms]);
        let p = self.played.unwrap_or(Played::NONE);
        w.u16s(&[p.seconds, p.fps_median, p.fps_low, p.worst_ms]);
        w.u16s(&p.limits.all());
        w.u16s(&[p.drops]);
        w.u32s(&[p.frames.frames, p.frames.over_33, p.frames.over_50, p.frames.over_100]);
        for b in p.buckets {
            w.u16s(&[b.seconds, b.fps_median]);
        }
        let (median, p90) = p.game.frame_tenths.map_or((0xFFFF, 0xFFFF), |c| (c.median, c.p90));
        w.u16s(&[median, p90]);
        w.bytes(&[p.game.wait_mean, p.game.wait_p90]);
        w.u16s(&[p.rollbacks.mean_tenths, p.rollbacks.worst_minute_tenths, p.reruns.mean_tenths,
                 p.reruns.worst_minute_tenths]);
        w.u16s(&p.capped.render);
        w.u16s(&p.capped.gpu);
        (w.at == SIZE).then_some(SIZE)
    }

    /// Exactly a summary of this version, every field within its bounds.
    pub(crate) fn parse(body: &[u8]) -> Option<Summary> {
        let body: &[u8; SIZE] = body.try_into().ok()?;
        let mut r = Reader { bytes: body, at: 0 };
        let [version, moment, revision, renderer, preset] = r.bytes::<5>()?;
        if version != VERSION {
            return None;
        }
        let moment = match Moment::of(moment) {
            Moment::Minute(minute) => When::Minute(minute),
            Moment::Ended => When::Ended,
            Moment::Loaded => return None,
        };
        let (width, height) = (r.u16()?, r.u16()?);
        let resolution = match (width, height) {
            (0, 0) => None,
            _ => Some(Resolution::new(width, height)?),
        };
        let preset = match preset {
            0xFF => None,
            value => Some(Preset::new(value)?),
        };
        let settings = Settings::parse(r.bytes::<6>()?)?;
        let setup = Setup { revision, renderer: Renderer::of(renderer)?, resolution, preset, settings };
        let join = Join { seconds: r.u16()?, worst_ms: r.u16()? };
        let seconds = r.u16()?;
        let (fps_median, fps_low, worst_ms) = (r.u16()?, r.u16()?, r.u16()?);
        let limits = LimitSeconds {
            frame_cap: r.u16()?,
            video_memory: r.u16()?,
            gpu: r.u16()?,
            game_thread: r.u16()?,
            render_thread: r.u16()?,
            none: r.u16()?,
        };
        let drops = r.u16()?;
        let frames = FrameCounts { frames: r.u32()?, over_33: r.u32()?, over_50: r.u32()?, over_100: r.u32()? };
        let mut buckets = [Bucket::default(); BUCKETS];
        for b in &mut buckets {
            *b = Bucket { seconds: r.u16()?, fps_median: r.u16()? };
        }
        let frame_tenths = match (r.u16()?, r.u16()?) {
            (0xFFFF, 0xFFFF) => None,
            (median, p90) => Some(Centre { median, p90 }),
        };
        let [wait_mean, wait_p90] = r.bytes::<2>()?;
        let game = GameThread { frame_tenths, wait_mean, wait_p90 };
        let rollbacks = Rate { mean_tenths: r.u16()?, worst_minute_tenths: r.u16()? };
        let reruns = Rate { mean_tenths: r.u16()?, worst_minute_tenths: r.u16()? };
        let mut capped = Capped::default();
        for bin in capped.render.iter_mut().chain(capped.gpu.iter_mut()) {
            *bin = r.u16()?;
        }
        let values =
            PlayedValues { fps_median, fps_low, worst_ms, limits, drops, frames, buckets, game, rollbacks, reruns, capped };
        let played = match seconds {
            // none played yet: every field as an empty one writes it
            0 => (values == Played::NONE.values()).then_some(None)?,
            _ => Some(Played::new(values).filter(|p| p.seconds == seconds)?),
        };
        Summary::new(moment, setup, join, played)
    }
}

impl Played {
    /// What the wire holds while nothing is played: zeros, the game thread unknown.
    const NONE: Played = Played {
        seconds: 0,
        fps_median: 0,
        fps_low: 0,
        worst_ms: 0,
        limits: LimitSeconds { frame_cap: 0, video_memory: 0, gpu: 0, game_thread: 0, render_thread: 0, none: 0 },
        drops: 0,
        frames: FrameCounts { frames: 0, over_33: 0, over_50: 0, over_100: 0 },
        buckets: [Bucket { seconds: 0, fps_median: 0 }; BUCKETS],
        game: GameThread { frame_tenths: None, wait_mean: 0, wait_p90: 0 },
        rollbacks: Rate { mean_tenths: 0, worst_minute_tenths: 0 },
        reruns: Rate { mean_tenths: 0, worst_minute_tenths: 0 },
        capped: Capped { render: [0; SHARE_BINS], gpu: [0; SHARE_BINS] },
    };

    fn values(self) -> PlayedValues {
        let Played { seconds: _, fps_median, fps_low, worst_ms, limits, drops, frames, buckets, game, rollbacks, reruns,
                     capped } = self;
        PlayedValues { fps_median, fps_low, worst_ms, limits, drops, frames, buckets, game, rollbacks, reruns, capped }
    }
}

/// Little-endian fields written in order.
struct Writer<'a> {
    out: &'a mut [u8],
    at: usize,
}

impl Writer<'_> {
    fn bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            if let Some(slot) = self.out.get_mut(self.at) {
                *slot = b;
            }
            self.at = self.at.saturating_add(1);
        }
    }

    fn u16s(&mut self, words: &[u16]) {
        for w in words {
            self.bytes(&w.to_le_bytes());
        }
    }

    fn u32s(&mut self, words: &[u32]) {
        for w in words {
            self.bytes(&w.to_le_bytes());
        }
    }
}

/// Little-endian fields read in order.
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn bytes<const N: usize>(&mut self) -> Option<[u8; N]> {
        let end = self.at.checked_add(N)?;
        let out = self.bytes.get(self.at..end)?.try_into().ok()?;
        self.at = end;
        Some(out)
    }

    fn u16(&mut self) -> Option<u16> {
        self.bytes::<2>().map(u16::from_le_bytes)
    }

    fn u32(&mut self) -> Option<u32> {
        self.bytes::<4>().map(u32::from_le_bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::Minute;
    use crate::report::{Body, Carrier, MAX_SIZE, Report, carrier_len};
    use std::vec::Vec;

    fn setup() -> Setup {
        Setup {
            revision: 92,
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

    fn played() -> PlayedValues {
        PlayedValues {
            fps_median: 120,
            fps_low: 45,
            worst_ms: 85,
            limits: LimitSeconds { frame_cap: 10, video_memory: 0, gpu: 600, game_thread: 200, render_thread: 40, none: 50 },
            drops: 3,
            frames: FrameCounts { frames: 108_000, over_33: 40, over_50: 12, over_100: 2 },
            buckets: [
                Bucket { seconds: 60, fps_median: 160 },
                Bucket::default(),
                Bucket { seconds: 300, fps_median: 130 },
                Bucket { seconds: 500, fps_median: 110 },
                Bucket::default(),
            ],
            game: GameThread { frame_tenths: Some(Centre { median: 62, p90: 91 }), wait_mean: 21, wait_p90: 48 },
            rollbacks: Rate { mean_tenths: 512, worst_minute_tenths: 571 },
            reruns: Rate { mean_tenths: 1180, worst_minute_tenths: 1302 },
            capped: Capped { render: [0, 2, 5, 3, 0], gpu: [10, 0, 0, 0, 0] },
        }
    }

    fn summary(moment: When) -> Summary {
        Summary::new(moment, setup(), Join { seconds: 31, worst_ms: 2757 }, Played::new(played())).unwrap()
    }

    fn carrier_bytes(summary: Summary) -> Vec<u8> {
        let (bytes, len) = Report::Perf(summary).part(0x1234_5678, 0).unwrap();
        bytes[..len].to_vec()
    }

    /// The carrier's body (past the report's header).
    const BODY: usize = 15;

    #[test]
    fn a_summary_round_trips_in_one_carrier_with_its_moment_in_its_key() {
        for moment in [When::Minute(Minute::FIRST), When::Minute(Minute::LAST), When::Ended] {
            let summary = summary(moment);
            let bytes = carrier_bytes(summary);
            assert_eq!(bytes.len(), BODY + SIZE);
            assert!(bytes.len() <= MAX_SIZE);
            assert_eq!(carrier_len(&bytes), Some(bytes.len()));
            let carrier = Carrier::parse(&bytes).unwrap();
            assert_eq!((carrier.match_id, carrier.part, carrier.parts), (0x1234_5678, 0, 1));
            assert_eq!(carrier.body, Body::Perf(summary));
            assert_eq!(carrier.key(), (6, moment.wire().byte(), 0));
        }
        let s = summary(When::Ended);
        assert_eq!(s.played().unwrap().seconds(), 900);
        // the settings' bytes: the game's values in order
        assert_eq!(&carrier_bytes(s)[BODY + 9..BODY + 15], &[2, 2, 3, 2, 0, 0]);
        // unknown resolution, preset, settings and game thread; Vulkan
        let bare_setup = Setup { resolution: None, preset: None, settings: Settings::default(), renderer: Renderer::Vulkan, ..setup() };
        let bare_played = PlayedValues { game: GameThread::default(), ..played() };
        let bare = Summary::new(When::Ended, bare_setup, Join::default(), Played::new(bare_played)).unwrap();
        assert_eq!(Carrier::parse(&carrier_bytes(bare)).unwrap().body, Body::Perf(bare));
    }

    #[test]
    fn a_first_minute_still_in_the_join_has_no_played_seconds() {
        let joining = Summary::new(When::Minute(Minute::FIRST), setup(), Join { seconds: 60, worst_ms: 900 }, None).unwrap();
        let bytes = carrier_bytes(joining);
        assert_eq!(Carrier::parse(&bytes).unwrap().body, Body::Perf(joining));
        // nothing at all is no summary
        assert_eq!(Summary::new(When::Ended, setup(), Join::default(), None), None);
        // with no played second, any played field not 0 is refused
        let mut bad = bytes.clone();
        bad[BODY + 21] = 1; // fps median
        assert_eq!(Carrier::parse(&bad), None);
    }

    #[test]
    fn values_out_of_bounds_make_no_summary() {
        let p = played;
        let none = LimitSeconds::default();
        assert_eq!(Played::new(PlayedValues { limits: none, capped: Capped::default(), ..p() }), None);
        let long = LimitSeconds { gpu: MAX_SECONDS, none: 1, ..none };
        assert_eq!(Played::new(PlayedValues { limits: long, capped: Capped::default(), ..p() }), None);
        assert_eq!(Played::new(PlayedValues { fps_low: 121, ..p() }), None);
        assert_eq!(Played::new(PlayedValues { fps_median: MAX_FPS + 1, fps_low: 0, ..p() }), None);
        assert_eq!(Played::new(PlayedValues { worst_ms: MAX_WORST_MS + 1, ..p() }), None);
        assert_eq!(Played::new(PlayedValues { drops: 901, ..p() }), None);
        // frame counts out of order, or more than the seconds hold
        let f = p().frames;
        assert_eq!(Played::new(PlayedValues { frames: FrameCounts { over_50: 41, ..f }, ..p() }), None);
        assert_eq!(Played::new(PlayedValues { frames: FrameCounts { frames: 900 * 2000 + 1, ..f }, ..p() }), None);
        assert_eq!(Played::new(PlayedValues { frames: FrameCounts { over_100: 9001, over_50: 9001, over_33: 9001, ..f }, ..p() }), None);
        // more bucketed seconds than played, a median with no second
        let mut buckets = p().buckets;
        buckets[1] = Bucket { seconds: 41, fps_median: 100 };
        assert_eq!(Played::new(PlayedValues { buckets, ..p() }), None);
        buckets[1] = Bucket { seconds: 0, fps_median: 100 };
        assert_eq!(Played::new(PlayedValues { buckets, ..p() }), None);
        // the game thread's p90 under its median, a share past 100
        let g = p().game;
        assert_eq!(Played::new(PlayedValues { game: GameThread { frame_tenths: Some(Centre { median: 9, p90: 8 }), ..g }, ..p() }), None);
        assert_eq!(Played::new(PlayedValues { game: GameThread { wait_p90: 101, ..g }, ..p() }), None);
        // rates past their most
        assert_eq!(Played::new(PlayedValues { rollbacks: Rate { mean_tenths: MAX_ROLLBACK_TENTHS + 1, worst_minute_tenths: 0 }, ..p() }), None);
        assert_eq!(Played::new(PlayedValues { reruns: Rate { mean_tenths: 0, worst_minute_tenths: MAX_RERUN_TENTHS + 1 }, ..p() }), None);
        // the capped histograms not the capped seconds
        assert_eq!(Played::new(PlayedValues { capped: Capped { render: [0, 2, 5, 3, 1], ..p().capped }, ..p() }), None);
        // the join and the played seconds past four hours together
        let join = Join { seconds: MAX_SECONDS - 899, worst_ms: 1 };
        assert_eq!(Summary::new(When::Ended, setup(), join, Played::new(p())), None);
        assert_eq!(Summary::new(When::Ended, setup(), Join { seconds: 1, worst_ms: MAX_WORST_MS + 1 }, None), None);
        assert_eq!(Resolution::new(319, 1080), None);
        assert_eq!(Resolution::new(1920, MAX_SIDE + 1), None);
        assert_eq!(Preset::new(MAX_PRESET + 1), None);
        assert_eq!((Bucket::of(0), Bucket::of(1), Bucket::of(4), Bucket::of(5), Bucket::of(20), Bucket::of(21)),
                   (None, Some(0), Some(0), Some(1), Some(4), None));
        assert_eq!((Bucket::players(0), Bucket::players(4)), ((1, 4), (17, 20)));
        assert_eq!((Capped::bin(0), Capped::bin(19), Capped::bin(20), Capped::bin(99), Capped::bin(100)), (0, 0, 1, 4, 4));
    }

    #[test]
    fn a_malformed_carrier_is_refused_whole() {
        let good = carrier_bytes(summary(When::Ended));
        let refused = |what: &str, bytes: Vec<u8>| assert_eq!(Carrier::parse(&bytes), None, "{what}");
        let set = |at: usize, byte: u8| {
            let mut bad = good.clone();
            bad[at] = byte;
            bad
        };
        // version 1 (revisions 86 to 91) and any other, the loaded moment, an unknown renderer, a preset past the most
        refused("version 1", set(BODY, 1));
        refused("version 3", set(BODY, 3));
        refused("moment loaded", set(BODY + 1, 0));
        refused("renderer 2", set(BODY + 3, 2));
        refused("preset 11", set(BODY + 4, MAX_PRESET + 1));
        // a setting outside its set (FFh is unknown)
        refused("anti-aliasing 5", set(BODY + 9, 5));
        refused("decorations 3", set(BODY + 14, 3));
        assert!(Carrier::parse(&set(BODY + 14, 0xFF)).is_some());
        // half a resolution
        let mut half = good.clone();
        half[BODY + 5..BODY + 7].copy_from_slice(&0u16.to_le_bytes());
        refused("width 0", half);
        // the played seconds not the limits' sum
        refused("seconds", set(BODY + 19, 0x85));
        // the low over the median
        refused("low", set(BODY + 23, 200));
        // half a game thread unknown
        let mut half_game = good.clone();
        half_game[BODY + 77..BODY + 79].copy_from_slice(&0xFFFFu16.to_le_bytes());
        refused("game median unknown alone", half_game);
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
