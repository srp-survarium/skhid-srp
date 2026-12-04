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
//! ```
//! Little-endian. The limits' seconds add up to `seconds`.

/// The body's bytes.
pub(crate) const SIZE: usize = 30;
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

/// The game's resolution (user.cfg's `r_resolution`).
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

/// The graphics preset (user.cfg's `r_graphics_quality`).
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
/// resolution and the preset, and the exe's revision.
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
}

impl Summary {
    /// The summary of these values, when they are one: at least a second, at
    /// most [`MAX_SECONDS`], the frame rates and the worst frame within their
    /// bounds, the low no more than the median, the drops no more than the
    /// seconds.
    pub fn new(values: Values) -> Option<Summary> {
        let Values { revision, fps_median, fps_low, worst_ms, limits, drops, renderer, resolution, preset } = values;
        let seconds = u16::try_from(limits.total()).ok().filter(|&s| (1..=MAX_SECONDS).contains(&s))?;
        let fine = fps_median <= MAX_FPS && fps_low <= fps_median && worst_ms <= MAX_WORST_MS && drops <= seconds;
        fine.then_some(Summary { revision, seconds, fps_median, fps_low, worst_ms, limits, drops, renderer, resolution, preset })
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

    pub(crate) fn write(&self, body: &mut [u8]) -> Option<usize> {
        let out = body.get_mut(..SIZE)?;
        let (width, height) = self.resolution.map_or((0, 0), |r| (r.width, r.height));
        out[..4].copy_from_slice(&[VERSION, self.revision, self.renderer.byte(), self.preset.map_or(0xFF, Preset::get)]);
        let (head, limits, tail) =
            ([self.seconds, self.fps_median, self.fps_low, self.worst_ms], self.limits.all(), [self.drops, width, height]);
        for (slot, word) in out[4..].chunks_exact_mut(2).zip(head.iter().chain(&limits).chain(&tail)) {
            slot.copy_from_slice(&word.to_le_bytes());
        }
        Some(SIZE)
    }

    /// Exactly a summary of this version, every field within its bounds.
    pub(crate) fn parse(body: &[u8]) -> Option<Summary> {
        let body: &[u8; SIZE] = body.try_into().ok()?;
        let [version, revision, renderer, preset] = [body[0], body[1], body[2], body[3]];
        if version != VERSION {
            return None;
        }
        let mut words = body[4..].chunks_exact(2).map(|w| u16::from_le_bytes([w[0], w[1]]));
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
        // unknown resolution and preset, Vulkan
        let bare = Summary::new(Values { resolution: None, preset: None, renderer: Renderer::Vulkan, ..values() }).unwrap();
        assert_eq!(Carrier::parse(&carrier_bytes(bare)).unwrap().body, Body::Perf(bare));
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
