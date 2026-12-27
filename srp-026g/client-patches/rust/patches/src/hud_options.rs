//! Patch 83: the Settings' "HUD:" group (docs/notes/hide-hit-markers-scores.md):
//! five settings of the match hud kept in user.cfg, the hit marker list (All hit
//! markers, Kill marker only, Hidden hit markers), "Hide player scores", "Names on
//! map", "Names on minimap" and the crosshair list's "Hidden crosshair"; and the
//! Graphics tab's Renderer list and its Vulkan options
//! (docs/notes/dxvk-option.md), which the next start reads. The hooks are
//! `hud_options.toml`'s, each a `lohook` after another patch's at the same site:
//!
//! - on_configs_loaded before user.cfg (`configs.start`, after patch 79):
//!   the console variables `srp_hide_scores`, `srp_map_names`, `srp_minimap_names`, `srp_hide_crosshair`
//!   and `srp_dxvk`, the Graphics tab's `srp_borderless` (patch 275's), and the
//!   Gameplay tab's `srp_tank_autostart` (patch 252 reads it), the Graphics tab's `srp_perf_readout` (patch 285's), saved in user.cfg, off by default, the hit marker list's
//!   `srp_hide_hit_markers` (`off`, `hits`, `on`: [`HitMarkers`]),
//!   the frame rate limit `srp_dxvk_frame_limit` (either renderer: [`own_frame_limit`]),
//!   "Occlusion culling" `srp_occlusion` (`accurate`, `fast`: [`Occlusion`], patch 392's),
//!   the Extra effects' "Shade" `srp_shade` (`baked`, `original`: [`Shade`], patch 446's),
//!   "Reduce input lag" `srp_dxvk_low_latency` (either renderer: patch 349, low_latency.rs),
//!   and the Vulkan options' `srp_dxvk_tear_free`, `srp_dxvk_dedicated_gpu` (on by default) and `srp_dxvk_overlay`;
//! - the Settings' call (`options.callback`, after patch 79): a setting's
//!   name answers the main menu with `root.srp_check_option(name, label,
//!   saved)`, and with "1" or "0" (a list: its index) saves that first
//!   (user.cfg at once); the Renderer and the Vulkan options answer what this
//!   process runs too, a list its choices' texts (the hit marker list no
//!   label, its saved index as the running one); `uro_fov` (the Gameplay
//!   tab's field of view, patch 22's variable) answers
//!   `root.srp_slider_option(name, label, degrees, least, most)`, setting
//!   whole degrees within the range first;
//!   `srp_hud_texts` answers the group's own texts (`root.srp_hud_texts`:
//!   the heading, "Hide quests", the crosshair list's three choices,
//!   "Static minimap");
//! - each frame's player icons update (`player_icons.update_start`, after
//!   patch 65): the hud movie is told the five settings
//!   (`root.srp_hud_options(hit markers, hide scores, hide crosshair,
//!   map names, minimap names)`, as numbers: [`HudView::arguments`]),
//!   once for each change of the movie or of a setting;
//! - the process's start (`memory.allocate_arenas`, the engine's first
//!   memory set-up, before the VRAM check's Direct3DCreate9 0xE9C3F and the
//!   render device; every Direct3D DLL is a delayed import, so none has run
//!   yet): `srp_borderless` handed to patch 275 (this run's fullscreen) and
//!   the renderer chosen ([`step`]). With Vulkan/DXVK picked in
//!   user.cfg, the four DLLs it loads in `dxvk\`, no marker left and a Vulkan 1.4
//!   device, DXVK's DLLs are loaded from `dxvk\` by their full paths, after
//!   the marker `dxvk.pending` is written and `DXVK_CONFIG` set from the
//!   Vulkan options user.cfg has ([`VulkanOptions`]), and the game's delayed d3d9, dxgi
//!   and d3d11 bound to them (their module slots: Windows' dxgi.dll, which
//!   the Vulkan loader loads, may be loaded under the same name). A marker
//!   left is a start with DXVK that never showed its login screen: plain
//!   DirectX, and the setting goes off;
//! - every Present of the game's swap chain, right before it
//!   (`render_output.present`, on the window's own thread): with DXVK, a window
//!   DXGI refuses (`WindowStyles::dxgi_takes`: topmost with no frame style,
//!   as DXVK's fullscreen and the game's set_size leave it) gets WS_POPUP, so
//!   the Vulkan swap chain AMD's driver makes through DXGI on it is made
//!   (docs/notes/dxvk-option.md, "The fullscreen window");
//! - the game's fullscreen swap chain made fullscreen again when the focus
//!   comes back (`render_output.fullscreen_back`, the engine's tick, with
//!   either renderer): the shell's taskbar told the window is fullscreen
//!   (ITaskbarList2::MarkFullscreenWindow), so it goes under the game
//!   whenever the game is in front, also when Windows activated the window
//!   before it covered the monitor again (Alt+Tab back,
//!   docs/notes/dxvk-option.md "The taskbar after Alt+Tab");
//! - the engine's DirectDraw probe of the video memory, its number read
//!   (`video_memory.ddraw_probed`, with either renderer): the DirectDraw
//!   object it made and never releases is released, so the GPU's own
//!   Direct3D driver DirectDrawCreate loaded (nvd3dum.dll, amdxn32.dll) does
//!   not stay mapped for the whole game (docs/notes/dxvk-option.md, "The
//!   address space (SRP-3)");
//! - the login screen shown (`login_menu.activated`, after patch 88): the
//!   renderer works, the marker goes; after a failed DXVK start the setting
//!   is turned off there (user.cfg has run by then) and saved;
//! - a match's options read (`static_info.options_read`,
//!   `replay.options_read`, after patch 65): a new match, whose hud may be
//!   another at the last one's address, is told again.
//!
//! What the hud does with them is the hud's (HUD.as): the crosshair's hit
//! markers, all, the kill's only or none; a Tab list of names only; no crosshair; the Tab map's names
//! shown unless Alt is held (patch 82 tells it Alt). Nothing a match
//! computes: the interface only.

#![forbid(unsafe_code)]

use core::ffi::CStr;

use crate::vostok::console::{self, Command, ConsoleArguments, ConsoleCommand};
use crate::vostok::language::ConsoleString;
use crate::vostok::log::{Piece, Piece::*, line, line_of};
use crate::vostok::renderer::{DelayedImport, Gpu, GpuKind, Gpus, Manifests, OutputWindow, ProbeDirectDraw, Taskbar,
                              Vulkan, VulkanVersion, WindowStyles, best_version, bind_delayed_import,
                              clear_environment, dxvk_first, dxvk_pick, environment_set, exists_beside_exe,
                              get_environment, is_loaded, load_beside_exe, look, look_drivers, set_environment,
                              with_user_cfg};
use crate::vostok::settings::{ConsoleBool, FieldOfView, OptionsCall, SliderSteps, create_file, delete_file, file_exists,
                              save_user_config};
use crate::vostok::{Context, Flow, GameCell, GameWorldUi, HudOptionsOnOptionsCallExit, Lock, NoExit, OrigCcDelegateExecute,
                    Thread, hud_options_methods_vtable_handle};

/// A Settings checkbox kept in user.cfg as `<name> on|off`: the Settings ask
/// for it by the same name; its label is a dictionary key. Off until the
/// file says otherwise, or on for one made `with` true.
pub struct Setting {
    pub name: &'static CStr,
    pub label: &'static CStr,
    value: ConsoleBool,
}

impl Setting {
    const fn new(name: &'static CStr, label: &'static CStr) -> Setting {
        Setting::with(name, label, false)
    }

    const fn with(name: &'static CStr, label: &'static CStr, default: bool) -> Setting {
        Setting { name, label, value: ConsoleBool::with(default) }
    }

    pub fn on(&self, thread: &Thread) -> bool {
        self.value.get(thread)
    }

    /// Its value in user.cfg's text as the console would set it: its line's
    /// `on` or `off`, otherwise (no line, another word) its default.
    pub fn of_user_cfg(&self, text: &[u8]) -> bool {
        match user_cfg_word(text, self.name) {
            Some(b"on") => true,
            Some(b"off") => false,
            _ => self.value.initial(),
        }
    }
}

/// The value of the first line of user.cfg's text that sets `name`: its first
/// word (the game writes one line of each, `<name> <value>`).
fn user_cfg_word<'t>(text: &'t [u8], name: &CStr) -> Option<&'t [u8]> {
    let rest = text.split(|&b| b == b'\n').find_map(|line| {
        let rest = line.strip_prefix(name.to_bytes())?;
        matches!(rest.first(), Some(b' ' | b'\t')).then_some(rest)
    })?;
    rest.split(|&b| b <= b' ').find(|w| !w.is_empty())
}

pub static HIDE_SCORES: Setting = Setting::new(c"srp_hide_scores", c"st_srp_hide_scores_option");
/// The Tab map's player names always shown, Alt hiding them (patch 82's Alt
/// reversed; docs/notes/tab-map-names.md).
pub static MAP_NAMES: Setting = Setting::new(c"srp_map_names", c"st_srp_map_names_option");
/// The corner minimap's player names shown, as the Tab map shows them
/// (docs/notes/tab-map-names.md); Alt does not change them.
pub static MINIMAP_NAMES: Setting = Setting::new(c"srp_minimap_names", c"st_srp_minimap_names_option");
/// The crosshair list's third choice, "Hidden crosshair" (Dynamic and Static
/// are the stock static crosshair setting's two states).
pub static HIDE_CROSSHAIR: Setting = Setting::new(c"srp_hide_crosshair", c"st_srp_crosshair_hidden");
/// The Gameplay tab's "Start oxygen tank on respawn": the oxygen tank switched on at each spawn (patch 252,
/// tank_autostart.rs: the player's own game presses its key).
pub static TANK_AUTOSTART: Setting = Setting::new(c"srp_tank_autostart", c"st_srp_tank_autostart_option");
/// The Graphics tab's "Performance readout": the match hud shows patch 285's readout of what limits the frame
/// rate (perf_readout.rs), at once.
pub static PERF_READOUT: Setting = Setting::new(c"srp_perf_readout", c"st_srp_perf_readout_option");
/// Short contact shadows in the sun shadow mask, off by default. Only the
/// UI thread reads the console storage. Publish the choice when user.cfg
/// finishes and whenever Apply changes it.
static SUN_CONTACT: Setting = Setting::new(c"srp_sun_contact", c"st_srp_sun_contact_option");
static CONTACT_ENABLED: Lock<bool> = Lock::new(false);

fn publish_sun_contact(thread: &Thread) {
    let saved = SUN_CONTACT.on(thread);
    CONTACT_ENABLED.with(thread, |enabled| *enabled = saved);
}

pub fn sun_contact(thread: &Thread) -> bool {
    CONTACT_ENABLED.with(thread, |enabled| *enabled)
}

/// The render thread only reads the published choice, seeded at
/// process start and updated when the player applies this checkbox.
static SPECULAR_AA: Setting = Setting::new(c"srp_specular_aa", c"st_srp_specular_aa_option");
static RUNNING_SPECULAR_AA: Lock<bool> = Lock::new(false);

pub fn specular_aa(thread: &Thread) -> bool {
    RUNNING_SPECULAR_AA.with(thread, |enabled| *enabled)
}

/// The Extra effects' "Shade", kept in user.cfg as `srp_shade <word>`: what shades the corners of a map that has a
/// bake (patch 446, baked_ao.rs). A map without one has the original whatever it says.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Shade {
    Baked,
    /// The occlusion made from the picture (patch 240, ao_contact.rs).
    Original,
}

const SHADE: &CStr = c"srp_shade";
static SHADE_SAVED: ConsoleString<16> = ConsoleString::new();
static SHADE_RUNNING: Lock<Shade> = Lock::new(Shade::Baked);

impl ListChoice for Shade {
    const ALL: &'static [Self] = &[Self::Baked, Self::Original];

    fn word(self) -> &'static CStr {
        match self {
            Self::Baked => c"baked",
            Self::Original => c"original",
        }
    }

    fn text(self) -> ChoiceText {
        ChoiceText::Key(match self {
            Self::Baked => c"st_srp_shade_baked",
            Self::Original => c"st_srp_shade_original",
        })
    }
}

impl Shade {
    fn saved(thread: &Thread) -> Shade {
        Shade::of_word(Some(SHADE_SAVED.get(thread)))
    }

    /// The render thread's.
    fn running(thread: &Thread) -> Shade {
        SHADE_RUNNING.with(thread, |shade| *shade)
    }

    /// Drawn from the next frame, and written by the game's next save of user.cfg.
    fn choose(self, thread: &Thread) {
        SHADE_SAVED.set(thread, self.word().to_bytes());
        SHADE_RUNNING.with(thread, |shade| *shade = self);
    }
}

/// Whether a baked map's occlusion is drawn.
pub fn baked_ao(thread: &Thread) -> bool {
    Shade::running(thread) == Shade::Baked
}

/// The console's `srp_baked_ao on|off`: "Shade" on Baked or Original, to compare without the Settings.
static BAKED_AO: Command = Command::new();

/// The console executes `srp_baked_ao`: switched by `on` or `off`; the line says which it is.
pub fn on_execute(_: &OrigCcDelegateExecute, command: &mut ConsoleCommand<'_>, arguments: &ConsoleArguments<'_>) {
    let thread = command.thread();
    match arguments.text().map(|text| text.to_bytes().trim_ascii()) {
        Some(b"on") => Shade::Baked.choose(thread),
        Some(b"off") => Shade::Original.choose(thread),
        _ => {}
    }
    console::game_line(thread, if baked_ao(thread) { c"srp_baked_ao is on" } else { c"srp_baked_ao is off" });
}

/// The render thread only reads the published choice, seeded at
/// process start and updated when the player applies this checkbox.
static WIDE_BLOOM: Setting = Setting::new(c"srp_wide_bloom", c"st_srp_wide_bloom_option");
static RUNNING_WIDE_BLOOM: Lock<bool> = Lock::new(false);

pub fn wide_bloom(thread: &Thread) -> bool {
    RUNNING_WIDE_BLOOM.with(thread, |enabled| *enabled)
}

/// The render thread only reads the published choice, seeded at
/// process start and updated when the player applies this checkbox.
static SMOOTH_REFLECTIONS: Setting = Setting::new(c"srp_smooth_reflections", c"st_srp_smooth_reflections_option");
static RUNNING_SMOOTH_REFLECTIONS: Lock<bool> = Lock::new(false);

pub fn smooth_reflections(thread: &Thread) -> bool {
    RUNNING_SMOOTH_REFLECTIONS.with(thread, |enabled| *enabled)
}

/// The launcher's "Measure performance" (its settings gear's menu writes the line): every match's seconds
/// to a file in `game\logs` and its summary to the server (patch 286, perf_collect.rs). No Settings row.
pub static PERF_COLLECT: Setting = Setting::new(c"srp_perf_collect", c"st_srp_perf_collect_option");

/// The Graphics tab's Renderer list, on Vulkan/DXVK: the next process start
/// reads it from user.cfg itself (before the console exists), and turns it
/// off after a failed DXVK start ([`step`]).
pub static DXVK: Setting = Setting::new(c"srp_dxvk", c"st_srp_renderer_option");

/// The Graphics tab's "Borderless" by Fullscreen: the next start reads it from
/// user.cfg with the Renderer, and patch 275 makes that run's fullscreen a
/// borderless window (docs/notes/borderless.md).
pub static BORDERLESS: Setting = Setting::new(c"srp_borderless", c"st_srp_borderless_option");

// The Vulkan options under it (docs/notes/dxvk-option.md, "Vulkan options"):
// the next start with DXVK gives them to it ([`VulkanOptions`]).
/// "Reduce input lag": DXVK's latency sleep at the next start with DXVK, and patch 349's logic pace
/// (low_latency.rs) with either renderer, at once.
pub static LOW_LATENCY: Setting = Setting::new(c"srp_dxvk_low_latency", c"st_srp_vulkan_low_latency");
pub static TEAR_FREE: Setting = Setting::new(c"srp_dxvk_tear_free", c"st_srp_vulkan_tear_free");
/// On by default: a user.cfg without its line prefers the dedicated GPU.
pub static DEDICATED_GPU: Setting = Setting::with(c"srp_dxvk_dedicated_gpu", c"st_srp_vulkan_dedicated_gpu", true);
mod render_size;
pub(crate) use crate::vostok::surface_detail::Surfaces;
pub(crate) use render_size::{sampling, scaled_depth, show_at_window, surfaces_begin, Sampling};
pub use render_size::{on_depth_texture, on_output_set, on_output_setup, on_present_stage, on_pixel_sampler, on_scene_dimensions, on_streaming_size, on_targets_size, on_ui_scene, on_ui_window};
/// The scale the console was given, as Apply chooses one: a capture's script
/// (capture.rs) has the console alone. Nothing where it is the chosen one.
pub(crate) fn render_scale_of_console(thread: &Thread) {
    render_size::choose(thread, render_size::Scale::of_word(Some(RENDER_SCALE_SAVED.get(thread))));
}

const RENDER_SCALE: &CStr = c"srp_render_scale";
static RENDER_SCALE_SAVED: ConsoleString<8> = ConsoleString::new();

const TONE_MAPPING: &CStr = c"srp_tone_mapping";
static TONE_SAVED: ConsoleString<8> = ConsoleString::new();
static TONE_RUNNING: Lock<Tone> = Lock::new(Tone::Classic);

/// Startup seeds the choice. Only Apply publishes a new value. The
/// renderer holds one choice across each frame's meter and blend.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Tone {
    Classic,
    Filmic,
}

impl ListChoice for Tone {
    const ALL: &'static [Self] = &[Self::Classic, Self::Filmic];

    fn word(self) -> &'static CStr {
        match self {
            Self::Classic => c"classic",
            Self::Filmic => c"filmic",
        }
    }

    fn text(self) -> ChoiceText {
        ChoiceText::Key(match self {
            Self::Classic => c"st_srp_tone_mapping_classic",
            Self::Filmic => c"st_srp_tone_mapping_filmic",
        })
    }
}

pub(crate) fn tone(thread: &Thread) -> Tone {
    TONE_RUNNING.with(thread, |choice| *choice)
}


use crate::hdr_output::{Choice as Hdr, White};

const HDR_OUTPUT: &CStr = c"srp_hdr_output";
static HDR_SAVED: ConsoleString<8> = ConsoleString::new();
static HDR_LAUNCH: Lock<Hdr> = Lock::new(Hdr::Off);

impl ListChoice for Hdr {
    const ALL: &'static [Self] = &[Self::Off, Self::On(White::Low), Self::On(White::Standard), Self::On(White::High)];

    fn word(self) -> &'static CStr {
        match self {
            Self::Off => c"off",
            Self::On(White::Low) => c"100",
            Self::On(White::Standard) => c"200",
            Self::On(White::High) => c"300",
        }
    }

    fn text(self) -> ChoiceText {
        match self {
            Self::Off => OFF,
            Self::On(White::Low) => ChoiceText::Plain(c"100 cd/m²"),
            Self::On(White::Standard) => ChoiceText::Plain(c"200 cd/m²"),
            Self::On(White::High) => ChoiceText::Plain(c"300 cd/m²"),
        }
    }
}

pub(crate) fn hdr_choice(thread: &Thread) -> Hdr {
    HDR_LAUNCH.with(thread, |choice| *choice)
}

static FRAME_LIMIT_SAVED: ConsoleString<8> = ConsoleString::new();
static OVERLAY_SAVED: ConsoleString<16> = ConsoleString::new();

/// A list choice's text: a dictionary key, or the text itself (a number).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChoiceText {
    Key(&'static CStr),
    Plain(&'static CStr),
}

const OFF: ChoiceText = ChoiceText::Key(c"st_srp_vulkan_off");

/// A list's choices: each one's word in user.cfg and its text. The first is
/// the default (no line, another word).
pub trait ListChoice: Copy + Eq + 'static {
    /// In the list's order.
    const ALL: &'static [Self];

    fn word(self) -> &'static CStr;

    fn text(self) -> ChoiceText;

    fn of_word(word: Option<&[u8]>) -> Self {
        Self::ALL.iter().copied().find(|c| Some(c.word().to_bytes()) == word).unwrap_or(Self::ALL[0])
    }

    /// Its place in the list.
    fn index(self) -> usize {
        Self::ALL.iter().position(|&c| c == self).unwrap_or(0)
    }

    /// The choice at the Settings' index ("0", "1", ...).
    fn of_index(text: &CStr) -> Option<Self> {
        match text.to_bytes() {
            [digit @ b'0'..=b'9'] => Self::ALL.get(usize::from(digit - b'0')).copied(),
            _ => None,
        }
    }
}

/// The frame rate limit: with DXVK its own limiter (`dxvk.maxFrameRate`, given
/// at the start), with DirectX 11 patch 255's ([`own_frame_limit`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameLimit {
    Off,
    Fps60,
    Fps120,
    Fps144,
    Fps165,
    Fps240,
}

impl ListChoice for FrameLimit {
    const ALL: &'static [FrameLimit] =
        &[FrameLimit::Off, FrameLimit::Fps60, FrameLimit::Fps120, FrameLimit::Fps144, FrameLimit::Fps165, FrameLimit::Fps240];

    fn word(self) -> &'static CStr {
        match self {
            FrameLimit::Off => c"0",
            FrameLimit::Fps60 => c"60",
            FrameLimit::Fps120 => c"120",
            FrameLimit::Fps144 => c"144",
            FrameLimit::Fps165 => c"165",
            FrameLimit::Fps240 => c"240",
        }
    }

    fn text(self) -> ChoiceText {
        match self {
            FrameLimit::Off => OFF,
            limit => ChoiceText::Plain(limit.word()),
        }
    }
}

impl FrameLimit {
    /// Its frames a second; None when off.
    pub fn per_second(self) -> Option<u32> {
        match self {
            FrameLimit::Off => None,
            FrameLimit::Fps60 => Some(60),
            FrameLimit::Fps120 => Some(120),
            FrameLimit::Fps144 => Some(144),
            FrameLimit::Fps165 => Some(165),
            FrameLimit::Fps240 => Some(240),
        }
    }
}

/// The limit patch 255 holds the presents to: the saved one, at once (the
/// Settings' Apply), unless DXVK runs, whose own limiter has the one of the start.
pub fn own_frame_limit(thread: &Thread) -> FrameLimit {
    match renderer(thread) {
        Renderer::Dxvk(_) => FrameLimit::Off,
        _ => FrameLimit::of_word(Some(FRAME_LIMIT_SAVED.get(thread))),
    }
}

/// The frame rate limit this process holds the frames to: DXVK's of the
/// start, else patch 255's (the saved one).
pub fn running_frame_limit(thread: &Thread) -> FrameLimit {
    VulkanOptions::running(thread).frame_limit
}

/// The performance overlay (`dxvk.hud`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overlay {
    Off,
    Fps,
    FrameTimes,
    Full,
}

impl ListChoice for Overlay {
    const ALL: &'static [Overlay] = &[Overlay::Off, Overlay::Fps, Overlay::FrameTimes, Overlay::Full];

    fn word(self) -> &'static CStr {
        match self {
            Overlay::Off => c"off",
            Overlay::Fps => c"fps",
            Overlay::FrameTimes => c"frametimes",
            Overlay::Full => c"full",
        }
    }

    fn text(self) -> ChoiceText {
        match self {
            Overlay::Off => OFF,
            Overlay::Fps => ChoiceText::Key(c"st_srp_vulkan_overlay_fps"),
            Overlay::FrameTimes => ChoiceText::Key(c"st_srp_vulkan_overlay_frametimes"),
            Overlay::Full => ChoiceText::Key(c"st_srp_vulkan_overlay_full"),
        }
    }
}

/// The HUD group's hit marker list, kept in user.cfg as `srp_hide_hit_markers
/// <word>`: the checkbox it was ("Hide hit markers") wrote `off` and `on`,
/// which stay All and Hidden.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitMarkers {
    /// The stock markers: a hit's bars, a kill's mark.
    All,
    /// The kill marker only (white and red, as stock): a hit that does not kill shows nothing.
    KillOnly,
    Hidden,
}

impl ListChoice for HitMarkers {
    const ALL: &'static [HitMarkers] = &[HitMarkers::All, HitMarkers::KillOnly, HitMarkers::Hidden];

    fn word(self) -> &'static CStr {
        match self {
            HitMarkers::All => c"off",
            HitMarkers::KillOnly => c"hits",
            HitMarkers::Hidden => c"on",
        }
    }

    fn text(self) -> ChoiceText {
        match self {
            HitMarkers::All => ChoiceText::Key(c"st_srp_hit_markers_all"),
            HitMarkers::KillOnly => ChoiceText::Key(c"st_srp_hit_markers_kill"),
            HitMarkers::Hidden => ChoiceText::Key(c"st_srp_hit_markers_hidden"),
        }
    }
}

pub const HIT_MARKERS: &CStr = c"srp_hide_hit_markers";
static HIT_MARKERS_SAVED: ConsoleString<8> = ConsoleString::new();

/// The Graphics tab's "Occlusion culling" list, kept in user.cfg as `srp_occlusion <word>`: how long a
/// world surface the hi-Z answered hidden stays left out (patch 392, model_occlusion.rs;
/// renderer-026g.md 5.7). The render thread reads it at each of its hooks: a pick applies at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Occlusion {
    /// While the camera's step from the answer's camera is one the answer holds for: what was
    /// behind a corner is drawn the frame the player steps out to see it.
    Accurate,
    /// Whatever the camera's step (revision 100's way): less drawn while moving; what was behind a
    /// corner can show a few frames late as the player steps out.
    Fast,
}

impl ListChoice for Occlusion {
    const ALL: &'static [Occlusion] = &[Occlusion::Accurate, Occlusion::Fast];

    fn word(self) -> &'static CStr {
        match self {
            Occlusion::Accurate => c"accurate",
            Occlusion::Fast => c"fast",
        }
    }

    fn text(self) -> ChoiceText {
        match self {
            Occlusion::Accurate => ChoiceText::Key(c"st_srp_occlusion_accurate"),
            Occlusion::Fast => ChoiceText::Key(c"st_srp_occlusion_fast"),
        }
    }
}

const OCCLUSION: &CStr = c"srp_occlusion";
static OCCLUSION_SAVED: ConsoleString<16> = ConsoleString::new();

impl Occlusion {
    /// The saved choice: the one the game runs.
    pub fn saved(thread: &Thread) -> Occlusion {
        Occlusion::of_word(Some(OCCLUSION_SAVED.get(thread)))
    }
}

impl HitMarkers {
    fn saved(thread: &Thread) -> HitMarkers {
        HitMarkers::of_word(Some(HIT_MARKERS_SAVED.get(thread)))
    }

    /// The hud's number for it (Crosshair.as: ALL, KILL_ONLY, HIDDEN).
    pub fn hud(self) -> u32 {
        match self {
            HitMarkers::All => 0,
            HitMarkers::KillOnly => 1,
            HitMarkers::Hidden => 2,
        }
    }
}

/// The Vulkan options' two lists, kept in user.cfg as `<name> <word>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VulkanList {
    FrameLimit,
    Overlay,
}

impl VulkanList {
    pub const ALL: [VulkanList; 2] = [VulkanList::FrameLimit, VulkanList::Overlay];

    pub fn name(self) -> &'static CStr {
        match self {
            VulkanList::FrameLimit => c"srp_dxvk_frame_limit",
            VulkanList::Overlay => c"srp_dxvk_overlay",
        }
    }

    pub fn label(self) -> &'static CStr {
        match self {
            VulkanList::FrameLimit => c"st_srp_vulkan_frame_limit",
            VulkanList::Overlay => c"st_srp_vulkan_overlay",
        }
    }

    fn named(name: &CStr) -> Option<VulkanList> {
        VulkanList::ALL.into_iter().find(|list| list.name() == name)
    }

    fn register(self, thread: &Thread) {
        match self {
            VulkanList::FrameLimit => FRAME_LIMIT_SAVED.register(thread, self.name()),
            VulkanList::Overlay => OVERLAY_SAVED.register(thread, self.name()),
        }
    }

    /// The choice at the Settings' index saved; whether there is one.
    fn set(self, thread: &Thread, index: &CStr) -> bool {
        match self {
            VulkanList::FrameLimit => {
                FrameLimit::of_index(index).map(|c| FRAME_LIMIT_SAVED.set(thread, c.word().to_bytes())).is_some()
            }
            VulkanList::Overlay => Overlay::of_index(index).map(|c| OVERLAY_SAVED.set(thread, c.word().to_bytes())).is_some(),
        }
    }

    /// Its choices' texts, in the list's order (at most [`MAX_CHOICES`]).
    fn texts(self) -> impl Iterator<Item = ChoiceText> {
        let (limits, overlays): (&[FrameLimit], &[Overlay]) = match self {
            VulkanList::FrameLimit => (FrameLimit::ALL, &[]),
            VulkanList::Overlay => (&[], Overlay::ALL),
        };
        limits.iter().map(|c| c.text()).chain(overlays.iter().map(|c| c.text()))
    }
}

/// The longest list's choices.
const MAX_CHOICES: usize = 6;

/// The Gameplay tab's field of view slider: the engine's `uro_fov` (patch
/// 22), which the Settings name by it; its label "World FOV" (srp's key: the
/// world's, beside patch 219's weapon view; the video options' own
/// `st_fov_option` stays their dead option 7's).
pub const FIELD_OF_VIEW: &CStr = c"uro_fov";
const FIELD_OF_VIEW_LABEL: &CStr = c"st_srp_world_fov_option";

/// The nearest whole degrees to the variable's value (user.cfg may hold a
/// fraction).
fn whole_degrees(degrees: f32) -> SliderSteps {
    SliderSteps::nearest(degrees, 1.0, SliderSteps::new(0), SliderSteps::new(u16::MAX))
}

/// The Vulkan options, read once: at the process's start from user.cfg's
/// text (a start with DXVK gives them to it), in the Settings from the
/// console's variables.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VulkanOptions {
    pub frame_limit: FrameLimit,
    pub low_latency: bool,
    pub tear_free: bool,
    pub dedicated_gpu: bool,
    pub overlay: Overlay,
}

/// The Settings' digits: a checkbox's "1" or "0", a list's index.
const DIGITS: [&CStr; 10] = [c"0", c"1", c"2", c"3", c"4", c"5", c"6", c"7", c"8", c"9"];

impl VulkanOptions {
    pub fn of_user_cfg(text: &[u8]) -> VulkanOptions {
        VulkanOptions {
            frame_limit: FrameLimit::of_word(user_cfg_word(text, VulkanList::FrameLimit.name())),
            low_latency: LOW_LATENCY.of_user_cfg(text),
            tear_free: TEAR_FREE.of_user_cfg(text),
            dedicated_gpu: DEDICATED_GPU.of_user_cfg(text),
            overlay: Overlay::of_word(user_cfg_word(text, VulkanList::Overlay.name())),
        }
    }

    /// As the console's variables have them (the Settings' saved ones).
    fn saved(thread: &Thread) -> VulkanOptions {
        VulkanOptions {
            frame_limit: FrameLimit::of_word(Some(FRAME_LIMIT_SAVED.get(thread))),
            low_latency: LOW_LATENCY.on(thread),
            tear_free: TEAR_FREE.on(thread),
            dedicated_gpu: DEDICATED_GPU.on(thread),
            overlay: Overlay::of_word(Some(OVERLAY_SAVED.get(thread))),
        }
    }

    /// What this process runs: the options DXVK was given at its start, or,
    /// without DXVK, the saved ones (nothing to restart for but the Renderer
    /// itself; the frame rate limit is patch 255's, at once).
    fn running(thread: &Thread) -> VulkanOptions {
        match renderer(thread) {
            Renderer::Dxvk(options) => options,
            _ => VulkanOptions::saved(thread),
        }
    }

    /// An option's value as the Settings show it, by its name: a checkbox's
    /// "1" or "0", a list's index; None for another name.
    fn shown(&self, name: &CStr) -> Option<&'static CStr> {
        let checked = |on: bool| Some(DIGITS[usize::from(on)]);
        match name {
            n if n == LOW_LATENCY.name => checked(self.low_latency),
            n if n == TEAR_FREE.name => checked(self.tear_free),
            n if n == DEDICATED_GPU.name => checked(self.dedicated_gpu),
            n => VulkanList::named(n).map(|list| DIGITS[self.index(list)]),
        }
    }

    /// A list's choice, as its index.
    fn index(&self, list: VulkanList) -> usize {
        match list {
            VulkanList::FrameLimit => self.frame_limit.index(),
            VulkanList::Overlay => self.overlay.index(),
        }
    }

    /// DXVK's options (`DXVK_CONFIG`: `key = value`, split by `;`); one off
    /// is DXVK's default, not named. Prefer the dedicated GPU is
    /// `dxvk.hideIntegratedGraphics`, which DXVK 3.1.1 applies only when it
    /// finds both a dedicated GPU and an integrated one (dxvk_instance.cpp):
    /// a PC with an integrated GPU alone keeps it.
    pub fn config(&self) -> DxvkConfig {
        let mut config = DxvkConfig { bytes: [0; DxvkConfig::ROOM], len: 0, left_out: 0 };
        if self.frame_limit != FrameLimit::Off {
            config.option("dxvk.maxFrameRate", self.frame_limit.word());
        }
        if self.low_latency {
            config.option("dxvk.latencySleep", c"True");
        }
        if self.tear_free {
            config.option("dxvk.tearFree", c"True");
        }
        if self.dedicated_gpu {
            config.option("dxvk.hideIntegratedGraphics", c"True");
        }
        let hud = match self.overlay {
            Overlay::Off => None,
            Overlay::Fps => Some(c"fps"),
            Overlay::FrameTimes => Some(c"fps,frametimes"),
            Overlay::Full => Some(c"fps,frametimes,gpuload,compiler,memory"),
        };
        if let Some(hud) = hud {
            config.option("dxvk.hud", hud);
        }
        config
    }
}

/// `DXVK_CONFIG`'s value, built in place, NUL-terminated (ASCII).
pub struct DxvkConfig {
    bytes: [u8; DxvkConfig::ROOM],
    len: usize,
    left_out: u32,
}

impl DxvkConfig {
    /// Below DXVK's MAX_PATH (260 with the NUL), past which it reads none;
    /// every option at once fits (a test).
    const ROOM: usize = 256;

    /// An option whole, or (no room for it with its NUL) none of it: then
    /// counted as left out.
    fn option(&mut self, key: &str, value: &CStr) {
        let separator: &[u8] = if self.len == 0 { b"" } else { b"; " };
        let parts = [separator, key.as_bytes(), b" = ", value.to_bytes()];
        let end = self.len + parts.iter().map(|part| part.len()).sum::<usize>();
        if end >= Self::ROOM {
            self.left_out += 1;
            return;
        }
        for part in parts {
            self.bytes[self.len..self.len + part.len()].copy_from_slice(part);
            self.len += part.len();
        }
    }

    /// The options that did not fit (none: every option at once fits, a test).
    pub fn left_out(&self) -> u32 {
        self.left_out
    }

    pub fn as_c_str(&self) -> &CStr {
        CStr::from_bytes_until_nul(&self.bytes).unwrap_or(c"")
    }

    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.bytes[..self.len]).unwrap_or("")
    }

    /// What the driver of DXVK's GPU needs besides the player's options: on
    /// AMD's (Windows has only its own), no descriptor heap, as DXVK after
    /// 3.1.1 decides by itself (doitsujin/dxvk 076922bd2, its #5837: DXVK 3
    /// crashed on start on an RX 7900 XTX with it). Whether it was added.
    pub fn for_gpu(&mut self, gpu: Option<Gpu>) -> bool {
        if gpu.is_some_and(|gpu| gpu.vendor == VENDOR_AMD) {
            let before = self.left_out;
            self.option("dxvk.enableDescriptorHeap", c"False");
            return self.left_out == before;
        }
        false
    }
}

/// PCI vendors (`vendorID`).
const VENDOR_AMD: u32 = 0x1002;
const VENDOR_NVIDIA: u32 = 0x10DE;
const VENDOR_INTEL: u32 = 0x8086;

/// The Vulkan loader's driver manifests of a vendor's Windows drivers, by
/// their file names (`VK_LOADER_DRIVERS_SELECT`'s globs): AMD's
/// `amd-vulkan32.json` (and an older package's `amdvlk32.json`), NVIDIA's
/// `nv-vk32.json`, Intel's `igvk32.json`. A name not matched is caught by the
/// look that follows ([`look_for_dxvk`]).
pub fn drivers_of(vendor: u32) -> Option<&'static CStr> {
    match vendor {
        VENDOR_AMD => Some(c"amd*"),
        VENDOR_NVIDIA => Some(c"nv*"),
        VENDOR_INTEL => Some(c"igvk*"),
        _ => None,
    }
}

/// `DXVK_FILTER_DEVICE_NAME` as the player set it (DXVK reads it; empty for
/// none), the name part DXVK's GPU must have.
struct DeviceFilter {
    room: [u8; 128],
    len: usize,
}

impl DeviceFilter {
    fn of_environment(thread: &Thread) -> DeviceFilter {
        let mut filter = DeviceFilter { room: [0; 128], len: 0 };
        filter.len = get_environment(thread, c"DXVK_FILTER_DEVICE_NAME", &mut filter.room);
        filter
    }

    fn bytes(&self) -> &[u8] {
        &self.room[..self.len]
    }
}

/// The vendors whose drivers are looked at one by one, in this order, the
/// look stopping at the first discrete GPU. NVIDIA's after AMD's: NVIDIA's
/// driver (`nvoglv32.dll` and `nvgpucomp32.dll`, 111 MiB) stays mapped after
/// its look's instance is destroyed and the loader let go, AMD's goes
/// (measured on an RTX 5090 beside a Radeon iGPU). So an
/// RTX beside a Radeon iGPU costs AMD's look only, and a Radeon dGPU beside an
/// RTX never loads NVIDIA's driver; an Intel iGPU's is looked at last, after
/// an RTX of an Optimus laptop has stopped the look. Two discrete GPUs of AMD
/// and NVIDIA: AMD's.
const VENDORS: [u32; 3] = [VENDOR_AMD, VENDOR_NVIDIA, VENDOR_INTEL];

/// A vendor's look that found a GPU DXVK takes: that GPU, how many of the
/// look's devices are it (more than one: two of the vendor's drivers give it)
/// and the manifests of the drivers the look loaded.
pub struct VendorPick {
    pub gpu: Gpu,
    pub copies: u32,
    pub manifests: Manifests,
}

/// DXVK's GPU over the vendors' picks, in their order ([`dxvk_first`]): the
/// pick that has it. None when no vendor's look found one.
pub fn pick_across(picks: &[Option<VendorPick>]) -> Option<&VendorPick> {
    dxvk_first(picks.iter().flatten(), |pick| pick.gpu.kind)
}

/// The GPU DXVK takes and the drivers asked for, from the start's look.
static DXVK_GPU: Lock<Option<Gpu>> = Lock::new(None);

/// The start's Vulkan look. The loader loads every driver it knows when an
/// instance is made, and AMD's stays loaded after (its own D3D12 driver too,
/// once it presents): on a PC of two vendors' GPUs both drivers took room in
/// the game's 4 GiB of address space, which DXVK ran out of (SRP-3: 237 MiB
/// on an AMD iGPU beside an RTX). So each vendor's drivers are looked at alone
/// (`VK_LOADER_DRIVERS_SELECT`, a glob of their manifests' names), AMD's,
/// NVIDIA's, Intel's ([`VENDORS`]), until one has a discrete GPU DXVK takes: the variable then
/// stays set to that vendor's, and DXVK's instance loads those alone. With no
/// discrete GPU, the first vendor's integrated one. When the loader takes no
/// such variable (an elevated process, where it ignores it) or no vendor's
/// drivers found a GPU, the variable is deleted and every driver looked at,
/// as before. A player's own `VK_LOADER_DRIVERS_SELECT` or `_DISABLE` is
/// kept. A vendor whose look makes no instance (no driver of its here) has no
/// say. Each look, and DXVK's instance after, has the other vendors' implicit
/// layers turned off ([`LAYER_SWITCHES`]): those load their vendor's driver
/// DLL whatever drivers the loader takes. The best version found is the
/// look's answer (Vulkan 1.4 or not).
fn look_for_dxvk(thread: &Thread) -> Vulkan {
    let filter = DeviceFilter::of_environment(thread);
    let everything = |thread: &Thread, why: &str| {
        let all = look(thread);
        let gpu = all.as_ref().ok().and_then(|gpus| dxvk_pick(gpus, VULKAN_NEEDED, filter.bytes()));
        DXVK_GPU.with(thread, |kept| *kept = gpu);
        line(&[Text("dxvk: Vulkan drivers: all ("), Text(why), Text(")")]);
        all.map_or_else(|failed| failed, |gpus| best_version(&gpus))
    };
    if environment_set(thread, c"VK_LOADER_DRIVERS_SELECT") || environment_set(thread, c"VK_LOADER_DRIVERS_DISABLE") {
        return everything(thread, "the player's own VK_LOADER_DRIVERS_SELECT or _DISABLE kept");
    }
    if environment_set(thread, c"VK_DRIVER_FILES") || environment_set(thread, c"VK_ICD_FILENAMES") {
        return everything(thread, "the player's own VK_DRIVER_FILES or VK_ICD_FILENAMES kept");
    }
    let players = LayerSwitches::of_environment(thread);
    // each vendor's pick, in the vendors' order (none for a vendor without drivers here or a GPU DXVK takes)
    let mut picks: [Option<VendorPick>; VENDORS.len()] = [None, None, None];
    let mut best: Option<VulkanVersion> = None;
    for (slot, vendor) in picks.iter_mut().zip(VENDORS) {
        let Some(drivers) = drivers_of(vendor) else { continue };
        if !set_environment(thread, c"VK_LOADER_DRIVERS_SELECT", drivers) {
            clear_environment(thread, c"VK_LOADER_DRIVERS_SELECT");
            // an earlier vendor's look may have turned layers off
            players.only(thread, None);
            return everything(thread, "VK_LOADER_DRIVERS_SELECT not set");
        }
        // the look sees what DXVK's instance would: the other vendors' layers off
        players.only(thread, Some(vendor));
        let mut manifests = Manifests::default();
        let gpus = match look_drivers(thread, &mut manifests) {
            Ok(gpus) => gpus,
            // no loader: none for any vendor
            Err(Vulkan::NoLoader) => {
                clear_environment(thread, c"VK_LOADER_DRIVERS_SELECT");
                players.only(thread, None);
                return Vulkan::NoLoader;
            }
            // no driver of this vendor here (the loader makes no instance without one)
            Err(_) => continue,
        };
        // another vendor's GPU (a CPU driver's device is none): the loader takes no such variable here
        if gpus.list.iter().flatten().any(|gpu| gpu.kind != GpuKind::Cpu && gpu.vendor != vendor) {
            clear_environment(thread, c"VK_LOADER_DRIVERS_SELECT");
            players.only(thread, None);
            return everything(thread, "the loader ignores VK_LOADER_DRIVERS_SELECT here: an elevated game?");
        }
        if let Vulkan::Device(version) = best_version(&gpus) {
            best = best.max(Some(version));
        }
        let Some(gpu) = dxvk_pick(&gpus, VULKAN_NEEDED, filter.bytes()) else { continue };
        *slot = Some(VendorPick { gpu, copies: copies_of(&gpus, &gpu), manifests });
        if gpu.kind == GpuKind::Discrete {
            break;
        }
    }
    let Some(winner) = pick_across(&picks) else {
        clear_environment(thread, c"VK_LOADER_DRIVERS_SELECT");
        players.only(thread, None);
        return everything(thread, "no vendor's drivers alone found a GPU DXVK would take");
    };
    let gpu = winner.gpu;
    let drivers = drivers_of(gpu.vendor).unwrap_or(c"*");
    set_environment(thread, c"VK_LOADER_DRIVERS_SELECT", drivers);
    let off = players.only(thread, Some(gpu.vendor));
    DXVK_GPU.with(thread, |kept| *kept = Some(gpu));
    line(&[Text("dxvk: Vulkan drivers: \""), Text(drivers.to_str().unwrap_or("?")),
           Text("\" only (VK_LOADER_DRIVERS_SELECT), DXVK's GPU "), Text(gpu.name())]);
    if !off.is_empty() {
        line(&[Text("dxvk: other vendors' Vulkan layers off: "), Text(off.names())]);
    }
    one_driver(thread, OneDriver { gpu, copies: winner.copies, manifests: &winner.manifests, players, drivers,
                                   filter: filter.bytes() });
    best.map_or(Vulkan::NoDevice, Vulkan::Device)
}

/// How many of `gpus` are `gpu`'s GPU, whatever driver gives each.
fn copies_of(gpus: &Gpus, gpu: &Gpu) -> u32 {
    gpus.list.iter().flatten().filter(|other| other.same_gpu(gpu)).count() as u32
}

/// What [`one_driver`] works from: DXVK's GPU, its vendor's look (how many
/// of its devices are that GPU, the manifests of the drivers it loaded), the
/// player's layer switches, the vendor's drivers' glob,
/// `DXVK_FILTER_DEVICE_NAME`.
struct OneDriver<'a> {
    gpu: Gpu,
    copies: u32,
    manifests: &'a Manifests,
    players: LayerSwitches,
    drivers: &'static CStr,
    filter: &'a [u8],
}

/// DXVK's GPU given by more than one driver of its vendor (two driver
/// packages: a player's AMD 32.0.21045 and 32.0.32015, 85 and 93 MiB, both
/// mapped): the vendor's glob takes both, so the one whose manifest alone
/// gives DXVK's GPU as the look saw it (its driver version: the driver DXVK
/// takes now) is the loader's only driver (`VK_DRIVER_FILES`, the glob
/// deleted), and the vendor's own layers go off too (the loader keeps one of
/// two same-named layers, which may be in the other driver's DLL). A last look
/// with exactly that must give DXVK the same GPU, else all is as before.
/// The same when the glob loaded another driver of the vendor that gives no
/// device (SRP-3: a player's RX with a stale `amdvlk.inf` package's
/// `amdvlk32.dll`, 102 MiB, mapped beside the display driver's 85 MiB one;
/// 38 MiB of the address space left in a load): it gives DXVK nothing and
/// takes its room all the same.
/// Nothing when the loader ignores `VK_DRIVER_FILES` (an elevated game: one
/// manifest gives every copy) or no manifest alone gives the GPU.
fn one_driver(thread: &Thread, of: OneDriver<'_>) {
    let OneDriver { gpu, copies: drivers_of_gpu, manifests, players, drivers, filter } = of;
    let loaded = manifests.drivers;
    if drivers_of_gpu < 2 && loaded < 2 {
        return;
    }
    // what the lines say: the GPU's copies, or the drivers loaded when only one gives it
    let head = |line_end: &[Piece]| {
        if drivers_of_gpu >= 2 {
            line_of(&[&[Text("dxvk: DXVK's GPU has "), Dec(drivers_of_gpu), Text(" drivers")], line_end]);
        } else {
            line_of(&[&[Text("dxvk: "), Dec(loaded), Text(" Vulkan drivers of DXVK's GPU's vendor loaded, one gives it")],
                      line_end]);
        }
    };
    let copies = |list: &Gpus| copies_of(list, &gpu);
    let as_before = |thread: &Thread, why: &str| {
        clear_environment(thread, c"VK_DRIVER_FILES");
        set_environment(thread, c"VK_LOADER_DRIVERS_SELECT", drivers);
        players.only(thread, Some(gpu.vendor));
        head(&[Text(", all kept ("), Text(why), Text(")")]);
    };
    clear_environment(thread, c"VK_LOADER_DRIVERS_SELECT");
    let mut chosen = None;
    for manifest in manifests.list.iter().flatten() {
        if !set_environment(thread, c"VK_DRIVER_FILES", manifest.c()) {
            break;
        }
        let Ok(alone) = look(thread) else { continue };
        // one driver gives it twice: two such GPUs, or the loader took every driver (it ignores the variable in
        // an elevated process)
        if copies(&alone) > 1 {
            return as_before(thread, "one manifest gives it twice: two such GPUs, or an elevated game");
        }
        if alone.list.iter().flatten().any(|other| *other == gpu) {
            chosen = Some(manifest);
            break;
        }
    }
    let Some(manifest) = chosen else {
        return as_before(thread, "no driver's manifest alone gives it");
    };
    set_environment(thread, c"VK_DRIVER_FILES", manifest.c());
    players.all_off(thread);
    let last = look(thread);
    let same = last.as_ref().is_ok_and(|last| copies(last) == 1 && dxvk_pick(last, VULKAN_NEEDED, filter) == Some(gpu));
    if !same {
        return as_before(thread, "the last look with one gave DXVK another GPU");
    }
    head(&[Text(": "), Text(manifest.as_str()), Text(" only (VK_DRIVER_FILES), its layers off")]);
}

/// The implicit Vulkan layers a GPU vendor's driver manifest declares, each
/// in that vendor's driver DLL, and the variable that turns it off (its
/// manifest's `disable_environment`). The loader loads them whatever drivers
/// it is told to take: AMD's `amdvlk32.dll` (85 MiB) for
/// `VK_LAYER_AMD_switchable_graphics` beside an RTX DXVK runs on, NVIDIA's
/// `nvoglv32.dll` (25 MiB) for `VK_LAYER_NV_optimus` and `_present` beside a
/// Radeon. Like the drivers' filter, the loader ignores them in an elevated
/// process.
const LAYER_SWITCHES: [(u32, &CStr); 3] = [
    (VENDOR_AMD, c"DISABLE_LAYER_AMD_SWITCHABLE_GRAPHICS_1"),
    (VENDOR_NVIDIA, c"DISABLE_LAYER_NV_OPTIMUS_1"),
    (VENDOR_NVIDIA, c"DISABLE_LAYER_NV_PRESENT_1"),
];

/// Which of [`LAYER_SWITCHES`] the player had set before the start's look:
/// those are kept as they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LayerSwitches {
    players: [bool; LAYER_SWITCHES.len()],
}

/// The switches set by [`LayerSwitches::only`], for its log line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LayersOff([bool; LAYER_SWITCHES.len()]);

impl LayersOff {
    fn is_empty(self) -> bool {
        !self.0.contains(&true)
    }

    /// The switches set, by name, for the log line.
    fn names(self) -> &'static str {
        match self.0 {
            [true, false, false] => "DISABLE_LAYER_AMD_SWITCHABLE_GRAPHICS_1 (AMD's)",
            [false, true, true] => "DISABLE_LAYER_NV_OPTIMUS_1, DISABLE_LAYER_NV_PRESENT_1 (NVIDIA's)",
            [false, true, false] => "DISABLE_LAYER_NV_OPTIMUS_1 (NVIDIA's)",
            [false, false, true] => "DISABLE_LAYER_NV_PRESENT_1 (NVIDIA's)",
            _ => "AMD's and NVIDIA's",
        }
    }
}

impl LayerSwitches {
    fn of_environment(thread: &Thread) -> LayerSwitches {
        LayerSwitches { players: LAYER_SWITCHES.map(|(_, variable)| environment_set(thread, variable)) }
    }

    /// Every vendor's layers but `vendor`'s turned off (None: none, as the
    /// player had them); the player's own switches untouched. The ones set.
    fn only(self, thread: &Thread, vendor: Option<u32>) -> LayersOff {
        self.switch(thread, |of| layer_off(vendor, of))
    }

    /// Every vendor's layers turned off, the player's own switches untouched.
    fn all_off(self, thread: &Thread) -> LayersOff {
        self.switch(thread, |_| true)
    }

    fn switch(self, thread: &Thread, off_for: impl Fn(u32) -> bool) -> LayersOff {
        let mut off = [false; LAYER_SWITCHES.len()];
        for (i, &(of, variable)) in LAYER_SWITCHES.iter().enumerate() {
            if self.players[i] {
                continue;
            }
            if off_for(of) {
                off[i] = set_environment(thread, variable, c"1");
            } else {
                clear_environment(thread, variable);
            }
        }
        LayersOff(off)
    }
}

/// Whether a layer of `of`'s is turned off when DXVK's GPU is `vendor`'s:
/// another vendor's, never with no vendor chosen.
pub fn layer_off(vendor: Option<u32>, of: u32) -> bool {
    vendor.is_some_and(|vendor| vendor != of)
}

/// The marker of a start with DXVK that has not shown its login screen yet,
/// in the game's working folder (`binaries\x86`).
pub const DXVK_MARKER: &CStr = c"dxvk.pending";
/// A DLL of DXVK's: its file and the game's delayed import it serves.
pub struct DxvkDll {
    pub file: &'static CStr,
    pub serves: Option<DelayedImport>,
}

/// DXVK's DLLs the start loads, of the five `make_client_026g.py` ships
/// (`DXVK_DLLS`, `winetricks dxvk`'s set), in their load order: each one's
/// imports by name are of those before it (d3d11 imports dxgi, d3d10core
/// d3d11). Not d3d8.dll: the game imports no Direct3D 8, and DXVK's took 1.6
/// MiB of address space for nothing.
pub const DXVK_DLLS: [DxvkDll; 4] = [
    DxvkDll { file: c"dxvk\\dxgi.dll", serves: Some(DelayedImport::Dxgi) },
    DxvkDll { file: c"dxvk\\d3d11.dll", serves: Some(DelayedImport::D3d11) },
    DxvkDll { file: c"dxvk\\d3d10core.dll", serves: None },
    DxvkDll { file: c"dxvk\\d3d9.dll", serves: Some(DelayedImport::D3d9) },
];
/// What DXVK 3 needs of a device.
const VULKAN_NEEDED: VulkanVersion = VulkanVersion::new(1, 4, 0);

/// The Renderer list's choice as user.cfg keeps it: `srp_dxvk on` is
/// Vulkan, with the Vulkan options.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    DirectX,
    Vulkan(VulkanOptions),
}

impl Choice {
    pub fn of_user_cfg(text: &[u8]) -> Choice {
        if DXVK.of_user_cfg(text) { Choice::Vulkan(VulkanOptions::of_user_cfg(text)) } else { Choice::DirectX }
    }
}

/// The renderer of this process.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Renderer {
    /// Before the process's start hook.
    Undecided,
    /// Vulkan picked: its marker written, the Vulkan look asked.
    Checking(VulkanOptions),
    /// Windows' own Direct3D.
    DirectX,
    /// DXVK's DLLs loaded with these options (all, or as many as loaded: the
    /// marker covers a crash); the login screen takes the marker.
    Dxvk(VulkanOptions),
    /// The last start with DXVK never showed its login screen: Windows' own,
    /// and the setting goes off at the login screen.
    TurnOff,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// The process's start: user.cfg's choice, whether all of `dxvk\` is
    /// there, whether a marker is left.
    Started { choice: Choice, files: bool, marker: bool },
    /// What the Vulkan look found.
    Looked(Vulkan),
    /// The login screen shown.
    LoginShown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Nothing,
    /// Write the marker, then look at Vulkan.
    MarkAndLook,
    /// Give DXVK these options (`DXVK_CONFIG`), then load its DLLs in order
    /// (the marker stays).
    Load(VulkanOptions),
    /// Delete the marker.
    Unmark,
    /// The setting off, user.cfg saved, the marker deleted.
    TurnOff,
}

/// The one transition of the renderer's choice.
pub fn step(state: Renderer, event: Event) -> (Renderer, Action) {
    match (state, event) {
        (Renderer::Undecided, Event::Started { choice: Choice::Vulkan(_), marker: true, .. }) => {
            (Renderer::TurnOff, Action::Unmark)
        }
        (Renderer::Undecided, Event::Started { choice: Choice::Vulkan(options), files: true, marker: false }) => {
            (Renderer::Checking(options), Action::MarkAndLook)
        }
        (Renderer::Undecided, Event::Started { .. }) => (Renderer::DirectX, Action::Unmark),
        (Renderer::Checking(options), Event::Looked(Vulkan::Device(version))) if version >= VULKAN_NEEDED => {
            (Renderer::Dxvk(options), Action::Load(options))
        }
        (Renderer::Checking(_), Event::Looked(_)) => (Renderer::DirectX, Action::Unmark),
        (Renderer::TurnOff, Event::LoginShown) => (Renderer::DirectX, Action::TurnOff),
        (state, Event::LoginShown) => (state, Action::Unmark),
        (state, _) => (state, Action::Nothing),
    }
}

/// A lock, by way of defence: `on_present` reads it at each Present. The
/// report's stack shows Present on the game's main thread, the one that
/// pumps the window's messages and then ticks the engine (engine_world::run
/// 0x18B30), where the start and the login screen run too; no second thread
/// is shown.
static RENDERER: Lock<Renderer> = Lock::new(Renderer::Undecided);

/// The last window styles DXGI refused that `on_present` made a popup.
static REFUSED: Lock<Option<WindowStyles>> = Lock::new(None);

fn renderer(thread: &Thread) -> Renderer {
    RENDERER.with(thread, |state| *state)
}

/// DXVK's DLLs were loaded at this process's start.
pub fn dxvk_loaded(thread: &Thread) -> bool {
    matches!(renderer(thread), Renderer::Dxvk(_))
}

/// `event` through [`step`], its action done; an action that finds something
/// (the Vulkan look) goes on with it.
fn drive(thread: &Thread, event: Event) {
    let mut event = Some(event);
    while let Some(now) = event.take() {
        let (next, action) = RENDERER.with(thread, |state| {
            let (next, action) = step(*state, now);
            *state = next;
            (next, action)
        });
        match action {
            Action::Nothing => {}
            Action::Unmark => delete_file(thread, DXVK_MARKER),
            Action::MarkAndLook => {
                // first: a driver that crashes in the look leaves it
                create_file(thread, DXVK_MARKER);
                event = Some(Event::Looked(look_for_dxvk(thread)));
            }
            Action::Load(options) => {
                // the GPU DXVK will take, as the start's look found it
                let gpu = DXVK_GPU.with(thread, |kept| *kept);
                // before DXVK's DLLs: DXVK reads it when the game makes its first device
                let mut config = options.config();
                let players = config.as_str().len();
                let for_gpu = config.for_gpu(gpu);
                if set_environment(thread, c"DXVK_CONFIG", config.as_c_str()) {
                    // the player's options on the line (it holds them all), the GPU's own on the next
                    let options = &config.as_str()[..players];
                    if config.left_out() == 0 {
                        line(&[Text("dxvk: DXVK_CONFIG \""), Text(options), Text("\"")]);
                    } else {
                        line(&[Text("dxvk: DXVK_CONFIG \""), Text(options), Text("\" ("), Dec(config.left_out()),
                               Text(" option(s) left out: no room)")]);
                    }
                    if for_gpu {
                        line(&[Text("dxvk: DXVK_CONFIG adds \"dxvk.enableDescriptorHeap = False\": DXVK's GPU is AMD's, ")
                               , Text(gpu.as_ref().map_or("?", Gpu::name))]);
                    }
                } else {
                    line(&[Text("dxvk: DXVK_CONFIG not set")]);
                }

                if is_loaded(thread, c"dxgi.dll") {
                    line(&[Text("dxvk: another dxgi.dll is loaded already")]);
                }
                match load_dxvk(thread) {
                    Ok(()) => line(&[Text("dxvk: DXVK loaded from dxvk\\, the game's d3d9, dxgi and d3d11 bound to it")]),
                    Err(Unloaded(i)) => line(&[Text("dxvk: loading DXVK stopped at DLL "), Dec(i as u32),
                                               Text(" of dxgi, d3d11, d3d10core, d3d9 (from 0)")]),
                    Err(Called(i)) => line(&[Text("dxvk: the game had called DLL "), Dec(i as u32),
                                             Text(" of dxgi, d3d11, d3d10core, d3d9 (from 0) already: not bound")]),
                }
            }
            Action::TurnOff => {
                DXVK.value.set(thread, false);
                save_user_config(thread);
                delete_file(thread, DXVK_MARKER);
                line(&[Text("dxvk: the last start with DXVK never showed its login screen: DirectX 11 again")]);
            }
        }
        if let (Renderer::Checking(_), Some(Event::Looked(found))) = (next, event)
            && !matches!(found, Vulkan::Device(version) if version >= VULKAN_NEEDED)
        {
            line(&[Text("dxvk: Vulkan/DXVK picked, but no Vulkan 1.4 device: DirectX 11")]);
        }
    }
}

/// Why DXVK's loads stopped: the DLL of that index did not load, or the
/// game's import it serves was bound already.
enum Stopped {
    Unloaded(usize),
    Called(usize),
}
use Stopped::*;

/// DXVK's DLLs loaded in order, each delayed import of the game bound to its
/// DLL as it loads.
fn load_dxvk(thread: &Thread) -> Result<(), Stopped> {
    for (i, dll) in DXVK_DLLS.iter().enumerate() {
        let module = load_beside_exe(thread, dll.file).ok_or(Unloaded(i))?;
        if let Some(import) = dll.serves
            && !bind_delayed_import(thread, import, module)
        {
            return Err(Called(i));
        }
    }
    Ok(())
}

/// Every setting of this patch, as the Settings call them.
pub static SETTINGS: [&Setting; 16] = [&HIDE_SCORES, &MAP_NAMES, &MINIMAP_NAMES, &HIDE_CROSSHAIR, &DXVK, &LOW_LATENCY,
                                       &TEAR_FREE, &DEDICATED_GPU, &TANK_AUTOSTART, &BORDERLESS, &PERF_READOUT,
                                       &PERF_COLLECT, &SUN_CONTACT, &SPECULAR_AA, &WIDE_BLOOM, &SMOOTH_REFLECTIONS];

/// The Settings' "HUD:" group's own texts (dictionary keys), in the order
/// `root.srp_hud_texts` gives them: the heading, the stock quest progress
/// checkbox's label as the group shows it (inverted), the crosshair list's
/// three choices, the stock fixed minimap checkbox's label; then the
/// Graphics tab's Renderer list's two choices, its note (the Language
/// choice's "Applies after restart."), the Vulkan options' button, the
/// frame rate limit's hint, the overlay's, Reduce input lag's (a row of the
/// tab), Tear-free's and the dedicated GPU's; then the Controls tab's "Key
/// bindings" button and window (the main menu's SrpKeysWindow) and the
/// window's five kinds of action; then the Borderless and Vertical sync hints;
/// then the other Graphics rows' hints (the main menu's `SrpVideoTab.HINTED`,
/// then Renderer, Performance readout, 3D render scale and Occlusion culling).
pub const TEXTS: [&CStr; 59] = [c"st_srp_options_hud", c"st_srp_hide_quests_option", c"st_srp_crosshair_dynamic",
                                c"st_srp_crosshair_static", c"st_srp_crosshair_hidden", c"st_srp_static_minimap_option",
                                c"st_srp_renderer_dx11", c"st_srp_renderer_dxvk", c"st_srp_language_restart",
                                c"st_srp_vulkan_options", c"st_srp_vulkan_frame_limit_hint", c"st_srp_vulkan_overlay_hint",
                                c"st_srp_vulkan_low_latency_hint", c"st_srp_vulkan_tear_free_hint",
                                c"st_srp_vulkan_dedicated_gpu_hint", c"st_srp_key_bindings",
                                c"st_srp_keys_movement", c"st_srp_keys_combat", c"st_srp_keys_items",
                                c"st_srp_keys_talk", c"st_srp_keys_interface", c"st_srp_borderless_hint", c"st_srp_vsync_hint",
                                c"st_srp_resolution_hint", c"st_srp_fullscreen_hint", c"st_srp_antialiasing_hint",
                                c"st_srp_graphics_preset_hint", c"st_srp_shadow_quality_hint",
                                c"st_srp_lighting_quality_hint", c"st_srp_shading_quality_hint",
                                c"st_srp_post_process_quality_hint", c"st_srp_ao_quality_hint",
                                c"st_srp_particles_quality_hint",
                                c"st_srp_motion_blur_quality_hint", c"st_srp_distance_detail_hint",
                                c"st_srp_texture_filtering_hint", c"st_srp_renderer_hint",
                                c"st_srp_perf_readout_hint", c"st_srp_render_scale_hint", c"st_srp_occlusion_hint",
                                c"st_srp_sun_contact_hint",
                                c"st_srp_specular_aa_hint",
                                c"st_srp_wide_bloom_hint",
                                c"st_srp_smooth_reflections_hint",
                                c"st_srp_shade_hint",
                                c"st_srp_tone_mapping_hint",
                                c"st_srp_hdr_output_hint",
                                c"st_srp_effects_button", c"st_srp_effects_back",
                                c"st_options_off", c"st_options_on", c"st_srp_effects_apply", c"st_srp_effects_apply", c"st_srp_effects_apply", c"st_srp_effects_apply", c"st_srp_effects_apply", c"st_srp_effects_apply", c"st_srp_language_restart", c"st_srp_needs"];

/// Room for the Antialiasing row's hint: its line and its five choices' (each
/// under 200h bytes), a newline before each choice's, and the zero.
const ANTIALIASING_HINT: usize = 6 * 0x200;

/// The Antialiasing row's hint: `line`, then each choice's line
/// in the row's order (`smaa::CHOICE_HINTS`), one text for the movie's tip.
fn antialiasing_hint<'r>(call: &OptionsCall<'_>, line: &CStr, room: &'r mut [u8; ANTIALIASING_HINT]) -> &'r CStr {
    let mut end = 0;
    let mut push = |bytes: &[u8]| {
        room[end..end + bytes.len()].copy_from_slice(bytes);
        end += bytes.len();
    };
    push(line.to_bytes());
    for key in crate::smaa::CHOICE_HINTS {
        let mut text = [0; 0x200];
        push(b"\n");
        push(call.translate(key, &mut text).to_bytes());
    }
    room[end] = 0;
    CStr::from_bytes_until_nul(&room[..]).expect("the hint ends in its zero")
}

/// The setting the Settings' call names.
pub fn setting(name: &CStr) -> Option<&'static Setting> {
    SETTINGS.iter().copied().find(|s| s.name == name)
}

/// The Settings' value of a checkbox: "1" checked, "0" not.
fn choice(text: &CStr) -> Option<bool> {
    match text.to_bytes() {
        b"1" => Some(true),
        b"0" => Some(false),
        _ => None,
    }
}

/// What the hud is told: the five settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HudView {
    pub hit_markers: HitMarkers,
    pub scores_hidden: bool,
    pub crosshair_hidden: bool,
    pub map_names: bool,
    pub minimap_names: bool,
}

impl HudView {
    fn now(thread: &Thread) -> HudView {
        HudView {
            hit_markers: HitMarkers::saved(thread),
            scores_hidden: HIDE_SCORES.on(thread),
            crosshair_hidden: HIDE_CROSSHAIR.on(thread),
            map_names: MAP_NAMES.on(thread),
            minimap_names: MINIMAP_NAMES.on(thread),
        }
    }

    /// `root.srp_hud_options`' numbers: the hit markers' [`HitMarkers::hud`],
    /// then 1 or 0 for each other setting.
    pub fn arguments(self) -> [u32; 5] {
        [self.hit_markers.hud(), u32::from(self.scores_hidden), u32::from(self.crosshair_hidden),
         u32::from(self.map_names), u32::from(self.minimap_names)]
    }
}

/// The hud movie last told and what it was told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Told {
    movie: usize,
    view: HudView,
}

/// None until a hud movie took the settings.
static TOLD: GameCell<Option<Told>> = GameCell::new(None);

pub fn on_configs(ctx: &mut Context<'_>) -> Flow<NoExit> {
    for setting in SETTINGS {
        setting.value.register(ctx.thread(), setting.name);
    }
    for list in VulkanList::ALL {
        list.register(ctx.thread());
    }
    RENDER_SCALE_SAVED.register(ctx.thread(), RENDER_SCALE);
    TONE_SAVED.register(ctx.thread(), TONE_MAPPING);
    SHADE_SAVED.register(ctx.thread(), SHADE);
    HDR_SAVED.register(ctx.thread(), HDR_OUTPUT);
    HIT_MARKERS_SAVED.register(ctx.thread(), HIT_MARKERS);
    OCCLUSION_SAVED.register(ctx.thread(), OCCLUSION);
    Flow::Continue
}

/// After user.cfg, including the first start without a file. `srp_baked_ao` is registered only now: a file from
/// when it was a setting has its line, which would overrule `srp_shade` (the game's next save leaves it out).
pub fn on_configs_texts(ctx: &mut Context<'_>) -> Flow<NoExit> {
    publish_sun_contact(ctx.thread());
    Shade::saved(ctx.thread()).choose(ctx.thread());
    BAKED_AO.register(ctx.thread(), c"srp_baked_ao", hud_options_methods_vtable_handle());
    Flow::Continue
}

/// The process's start (memory::platform::allocate_arenas 0xE9580, once):
/// the renderer chosen from user.cfg, `dxvk\` and the marker.
pub fn on_process_start(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let (choice, borderless, scale, specular, wide, reflections, tone, hdr) = with_user_cfg(thread, |text| {
        (Choice::of_user_cfg(text), BORDERLESS.of_user_cfg(text),
         render_size::Scale::of_word(user_cfg_word(text, RENDER_SCALE)),
         SPECULAR_AA.of_user_cfg(text), WIDE_BLOOM.of_user_cfg(text),
         SMOOTH_REFLECTIONS.of_user_cfg(text), Tone::of_word(user_cfg_word(text, TONE_MAPPING)),
         Hdr::of_word(user_cfg_word(text, HDR_OUTPUT)))
    }).unwrap_or((Choice::DirectX, false, render_size::Scale::Native, false, false, false, Tone::Classic, Hdr::Off));
    RUNNING_SPECULAR_AA.with(thread, |v| *v = specular);
    RUNNING_WIDE_BLOOM.with(thread, |v| *v = wide);
    RUNNING_SMOOTH_REFLECTIONS.with(thread, |v| *v = reflections);
    TONE_RUNNING.with(thread, |v| *v = tone);
    HDR_LAUNCH.with(thread, |v| *v = hdr);
    crate::borderless::start(thread, borderless);
    render_size::start(thread, scale);
    let files = DXVK_DLLS.iter().all(|dll| exists_beside_exe(thread, dll.file));
    let marker = file_exists(thread, DXVK_MARKER);
    drive(thread, Event::Started { choice, files, marker });
    Flow::Continue
}

/// The Settings' calls: a setting's name answers its label and saved state
/// (`root.srp_check_option`), saving a "1" or "0" (a list's index) first;
/// the hit marker list answers no label, its saved choice twice and its texts;
/// the Renderer and the Vulkan options answer the value this process runs
/// after it (for their note), a list its choices' texts after that.
/// `srp_hud_texts` answers the groups' texts (`root.srp_hud_texts`).
pub fn on_options_call(ctx: &mut Context<'_>) -> Flow<HudOptionsOnOptionsCallExit> {
    let Some(call) = OptionsCall::at(ctx) else { return Flow::Continue };
    let thread = ctx.thread();
    let method = call.method();
    // Apply and Cancel, heard for the holds the Bindings window changed (the game then acts on them)
    crate::hold_keys::on_settings(thread, method);
    // the Bindings window's calls, then the hold time slider's
    if crate::key_bindings::on_call(&call, method) || crate::hold_keys::on_time_call(&call, method) {
        return Flow::Exit(HudOptionsOnOptionsCallExit::Done);
    }
    if method == c"srp_hud_texts" {
        let mut rooms = [[0; 0x200]; TEXTS.len()];
        let mut texts: [&CStr; TEXTS.len()] = [c""; TEXTS.len()];
        for ((text, room), key) in texts.iter_mut().zip(rooms.iter_mut()).zip(TEXTS) {
            *text = call.translate(key, room);
        }
        let mut hint = [0; ANTIALIASING_HINT];
        let at = TEXTS.iter().position(|&key| key == c"st_srp_antialiasing_hint").expect("the Antialiasing row's hint");
        texts[at] = antialiasing_hint(&call, texts[at], &mut hint);
        call.answer(c"root.srp_hud_texts", &texts);
        return Flow::Exit(HudOptionsOnOptionsCallExit::Done);
    }
    let mut label = [0; 0x200];
    if method == FIELD_OF_VIEW {
        let Some(now) = FieldOfView::now(thread) else { return Flow::Continue };
        // whole degrees: the slider's snap (the stock option's 1)
        if let Some(degrees) = call.string_argument(0).and_then(SliderSteps::parse)
            && FieldOfView::set(thread, f32::from(degrees.get()))
        {
            save_user_config(thread);
        }
        let saved = FieldOfView::now(thread).map_or(now.degrees, |then| then.degrees);
        let (mut value, mut least, mut most) = ([0; 8], [0; 8], [0; 8]);
        let values = [FIELD_OF_VIEW, call.translate(FIELD_OF_VIEW_LABEL, &mut label),
                      whole_degrees(saved).text(&mut value), whole_degrees(now.least).text(&mut least),
                      whole_degrees(now.most).text(&mut most)];
        call.answer(c"root.srp_slider_option", &values);
        return Flow::Exit(HudOptionsOnOptionsCallExit::Done);
    }
    if let Some(setting) = setting(method) {
        if let Some(on) = call.string_argument(0).and_then(choice) {
            setting.value.set(thread, on);
            if core::ptr::eq(setting, &SPECULAR_AA) {
                RUNNING_SPECULAR_AA.with(thread, |value| *value = on);
            }
            if core::ptr::eq(setting, &SMOOTH_REFLECTIONS) {
                RUNNING_SMOOTH_REFLECTIONS.with(thread, |value| *value = on);
            }
            if core::ptr::eq(setting, &WIDE_BLOOM) {
                RUNNING_WIDE_BLOOM.with(thread, |value| *value = on);
            }
            if core::ptr::eq(setting, &SUN_CONTACT) {
                publish_sun_contact(thread);
            }
            save_user_config(thread);
        }
        let label = call.translate(setting.label, &mut label);
        let saved = DIGITS[usize::from(setting.on(thread))];
        // the renderer this process runs ("1": DXVK loaded at its start), or the option's value it runs
        let running = if core::ptr::eq(setting, &WIDE_BLOOM) || core::ptr::eq(setting, &SMOOTH_REFLECTIONS) || core::ptr::eq(setting, &SPECULAR_AA) {
            Some(saved)
        } else if core::ptr::eq(setting, &DXVK) {
            Some(DIGITS[usize::from(dxvk_loaded(thread))])
        } else if core::ptr::eq(setting, &BORDERLESS) {
            Some(DIGITS[usize::from(crate::borderless::requested_borderless(thread))])
        } else {
            VulkanOptions::running(thread).shown(setting.name)
        };
        match running {
            Some(running) => call.answer(c"root.srp_check_option", &[setting.name, label, saved, running]),
            None => call.answer(c"root.srp_check_option", &[setting.name, label, saved]),
        };
        return Flow::Exit(HudOptionsOnOptionsCallExit::Done);
    }
    if method == TONE_MAPPING {
        if let Some(value) = call.string_argument(0).and_then(Tone::of_index) {
            TONE_SAVED.set(thread, value.word().to_bytes());
            TONE_RUNNING.with(thread, |choice| *choice = value);
            save_user_config(thread);
        }
        let saved = Tone::of_word(Some(TONE_SAVED.get(thread)));
        let label = call.translate(c"st_srp_tone_mapping", &mut label);
        answer_list(&call, TONE_MAPPING, label, saved.index(), tone(thread).index(),
                    Tone::ALL.iter().map(|choice| choice.text()));
        return Flow::Exit(HudOptionsOnOptionsCallExit::Done);
    }
    if method == SHADE {
        if let Some(shade) = call.string_argument(0).and_then(Shade::of_index) {
            shade.choose(thread);
            save_user_config(thread);
        }
        let label = call.translate(c"st_srp_shade", &mut label);
        answer_list(&call, SHADE, label, Shade::saved(thread).index(), Shade::running(thread).index(),
                    Shade::ALL.iter().map(|shade| shade.text()));
        return Flow::Exit(HudOptionsOnOptionsCallExit::Done);
    }
    if method == HDR_OUTPUT {
        if let Some(running) = crate::hdr_output::offered(thread) {
            if let Some(value) = call.string_argument(0).and_then(Hdr::of_index) {
                HDR_SAVED.set(thread, value.word().to_bytes());
                save_user_config(thread);
            }
            let saved = Hdr::of_word(Some(HDR_SAVED.get(thread)));
            let label = call.translate(c"st_srp_hdr_output", &mut label);
            answer_list(&call, HDR_OUTPUT, label, saved.index(), running.index(), Hdr::ALL.iter().map(|c| c.text()));
        } else {
            // Clear a stale list after a monitor change.
            call.answer(c"root.srp_check_option", &[HDR_OUTPUT, c"", c"0", c"0"]);
        }
        return Flow::Exit(HudOptionsOnOptionsCallExit::Done);
    }
    if method == RENDER_SCALE {
        use render_size::Scale;
        if let Some(value) = call.string_argument(0).and_then(Scale::of_index) {
            RENDER_SCALE_SAVED.set(thread, value.word().to_bytes());
            save_user_config(thread);
            // the next frame draws at it: the answer says it runs
            render_size::choose(thread, value);
        }
        let saved = Scale::of_word(Some(RENDER_SCALE_SAVED.get(thread)));
        let label = call.translate(c"st_srp_render_scale", &mut label);
        answer_list(&call, RENDER_SCALE, label, saved.index(), render_size::running(thread).index(),
                    Scale::ALL.iter().map(|scale| scale.text()));
        return Flow::Exit(HudOptionsOnOptionsCallExit::Done);
    }
    if method == HIT_MARKERS {
        if let Some(choice) = call.string_argument(0).and_then(HitMarkers::of_index) {
            HIT_MARKERS_SAVED.set(thread, choice.word().to_bytes());
            save_user_config(thread);
        }
        // it applies at once: what runs is the saved one
        let saved = HitMarkers::saved(thread).index();
        answer_list(&call, HIT_MARKERS, c"", saved, saved, HitMarkers::ALL.iter().map(|c| c.text()));
        return Flow::Exit(HudOptionsOnOptionsCallExit::Done);
    }
    if method == OCCLUSION {
        if let Some(choice) = call.string_argument(0).and_then(Occlusion::of_index) {
            OCCLUSION_SAVED.set(thread, choice.word().to_bytes());
            save_user_config(thread);
        }
        // it applies at once: what runs is the saved one
        let saved = Occlusion::saved(thread).index();
        let label = call.translate(c"st_srp_occlusion", &mut label);
        answer_list(&call, OCCLUSION, label, saved, saved, Occlusion::ALL.iter().map(|c| c.text()));
        return Flow::Exit(HudOptionsOnOptionsCallExit::Done);
    }
    let Some(list) = VulkanList::named(method) else { return Flow::Continue };
    if call.string_argument(0).is_some_and(|index| list.set(thread, index)) {
        save_user_config(thread);
    }
    let label = call.translate(list.label(), &mut label);
    answer_list(&call, list.name(), label, VulkanOptions::saved(thread).index(list),
                VulkanOptions::running(thread).index(list), list.texts());
    Flow::Exit(HudOptionsOnOptionsCallExit::Done)
}

/// A list's answer (`root.srp_check_option`): its name, label, saved and
/// running choices' indexes, then its choices' texts (at most [`MAX_CHOICES`]).
fn answer_list(call: &OptionsCall<'_>, name: &CStr, label: &CStr, saved: usize, running: usize,
               texts: impl Iterator<Item = ChoiceText>) {
    let mut values: [&CStr; 4 + MAX_CHOICES] = [c""; 4 + MAX_CHOICES];
    let mut rooms = [[0; 0x200]; MAX_CHOICES];
    values[..4].copy_from_slice(&[name, label, DIGITS[saved], DIGITS[running]]);
    let mut count = 4;
    for (text, room) in texts.zip(rooms.iter_mut()) {
        values[count] = match text {
            ChoiceText::Key(key) => call.translate(key, room),
            ChoiceText::Plain(plain) => plain,
        };
        count += 1;
    }
    call.answer(c"root.srp_check_option", &values[..count]);
}

/// The login screen shown (login_menu::on_activate 0x21EAC8): the renderer
/// works, with DXVK or not; the marker goes, and after a failed DXVK start
/// the setting goes off (user.cfg has run by now).
pub fn on_login(ctx: &mut Context<'_>) -> Flow<NoExit> {
    drive(ctx.thread(), Event::LoginShown);
    Flow::Continue
}

/// res_render_output::present right before the game's IDXGISwapChain::Present
/// (0x3CF8FF), on the window's own thread: DXVK makes its Vulkan swap chain
/// inside a Present (its first, and again after a resize or a fullscreen change), and
/// AMD's Windows driver makes a DXGI swap chain on the game's window for it,
/// which DXGI refuses for a topmost window with no frame style: DXVK's
/// fullscreen takes WS_OVERLAPPEDWINDOW's styles away and makes it topmost
/// (a start in fullscreen, the 2026-11-08 report), the game's set_size sets
/// style 0 (Settings to fullscreen). So under DXVK such a window gets WS_POPUP
/// first, once for each refused state (a style Windows does not take is not
/// set and said again at every Present); any other window, and every window
/// without DXVK, is left as it is.
pub fn on_present(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if !matches!(renderer(thread), Renderer::Dxvk(_)) {
        return Flow::Continue;
    }
    let Some(window) = OutputWindow::at_present(ctx) else { return Flow::Continue };
    let before = window.styles(thread);
    let refused = before.for_dxgi();
    // a window DXGI takes ends a refused state: the same styles later are a new one
    let last = REFUSED.with(thread, |last| core::mem::replace(last, refused.map(|_| before)));
    if let Some(style) = refused
        && last != Some(before)
    {
        window.set_style(thread, style);
        let after = window.styles(thread);
        if after.dxgi_takes() {
            // the refused state ended here: the same styles again are a new one
            REFUSED.with(thread, |last| *last = None);
        }
        line(&[Text("dxvk: the window DXGI refuses (style "), Hex(before.style), Text(", extended "),
               Hex(before.extended), Text(") made a popup: style "), Hex(after.style),
               Text(if after.dxgi_takes() { ", DXGI takes it" } else { ", DXGI still refuses it" })]);
    }
    Flow::Continue
}

/// The shell's taskbar list, made at the first return to a fullscreen game.
enum TaskbarList {
    Unasked,
    Made(Taskbar),
    /// COM or the shell refused it (said once): never asked again.
    Refused,
}

static TASKBAR: Lock<TaskbarList> = Lock::new(TaskbarList::Unasked);

/// res_render_output::goto_fullscreen after its SetFullscreenState succeeded
/// (0x3CFE77): the focus is back on a fullscreen game (minimize cleared the
/// state at the focus loss) and its swap chain is fullscreen again. Windows'
/// taskbar goes under a window that covers its monitor only when it sees
/// that window activated so; after Alt+Tab the game is activated first and
/// made fullscreen in a later tick, so the taskbar stayed over it. The window
/// is marked fullscreen for the taskbar (MarkFullscreenWindow), which puts
/// the taskbar under it now and at every later activation; a windowed
/// output is left alone.
pub fn on_fullscreen_back(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some(window) = OutputWindow::at_fullscreen_back(ctx) else { return Flow::Continue };
    TASKBAR.with(thread, |list| {
        if matches!(list, TaskbarList::Unasked) {
            *list = match Taskbar::make(thread) {
                Ok(taskbar) => TaskbarList::Made(taskbar),
                Err(code) => {
                    line(&[Text("fullscreen: no taskbar list (HRESULT "), Hex(code), Text("): the taskbar is not told")]);
                    TaskbarList::Refused
                }
            };
        }
        if let TaskbarList::Made(taskbar) = list {
            match taskbar.mark_fullscreen(thread, window) {
                Ok(()) => line(&[Text("fullscreen: back in front, the taskbar told the window is fullscreen")]),
                Err(code) => line(&[Text("fullscreen: back in front, the taskbar refused the window (HRESULT "),
                                    Hex(code), Text(")")]),
            }
        }
    });
    Flow::Continue
}

/// The engine's DirectDraw probe of the video memory (0x105DB0, the DirectX
/// SDK's GetVideoMemoryViaDirectDraw) with its number read, before it
/// releases the IDirectDraw7 it asked for: it never releases the DirectDraw
/// object, which keeps the GPU's own Direct3D driver DirectDrawCreate loaded
/// mapped for the life of the process (NVIDIA's nvd3dum.dll, 43 MiB; AMD's
/// amdxn32.dll, 35 MiB), with either renderer: neither draws with it. Its
/// reference is let go here, and said; the probe's release of the
/// IDirectDraw7 then frees the object, while ddraw.dll is still loaded (its
/// FreeLibrary next unloads the object's code). An object without an
/// IDirectDraw7 (none since DirectX 7) leaks as before.
pub fn on_ddraw_probed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(ddraw) = ProbeDirectDraw::at_probed(ctx) else { return Flow::Continue };
    let left = ddraw.release(ctx.thread());
    line(&[Text("video memory: the DirectDraw object of the engine's probe released, references left "), Dec(left)]);
    Flow::Continue
}

/// A new match (process_static_match_info 0x27B92D, a replay's chunk 1
/// 0x1F0971): its hud movie can be made at the last match's address, a new
/// root that was not told, so it is told again (as patch 65 tells its own).
fn new_match(thread: &Thread) -> Flow<NoExit> {
    TOLD.set(thread, None);
    Flow::Continue
}

pub fn on_static_info(ctx: &mut Context<'_>) -> Flow<NoExit> {
    new_match(ctx.thread())
}

pub fn on_replay_options(ctx: &mut Context<'_>) -> Flow<NoExit> {
    new_match(ctx.thread())
}

/// update_player_icons' start (0x23AA10), every frame of a match: the hud
/// told the settings when it is another movie or they changed.
pub fn on_update_icons(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(ui) = GameWorldUi::at_update_icons(ctx) else { return Flow::Continue };
    let Some(movie) = ui.hud_movie() else { return Flow::Continue };
    let thread = ctx.thread();
    let now = Told { movie: movie.id(), view: HudView::now(thread) };
    if TOLD.get(thread) != Some(now)
        && movie.invoke_uints(c"root.srp_hud_options", &now.view.arguments())
    {
        TOLD.set(thread, Some(now));
    }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filmic_is_opt_in() {
        assert_eq!(Tone::of_word(None), Tone::Classic);
        assert_eq!(Tone::of_word(Some(b"on")), Tone::Classic);
        assert_eq!(Tone::of_word(Some(b"filmic")), Tone::Filmic);
        for &choice in Tone::ALL {
            assert_eq!(Tone::of_word(Some(choice.word().to_bytes())), choice);
        }
    }

    #[test]
    fn hdr_is_opt_in() {
        assert_eq!(Hdr::of_word(None), Hdr::Off);
        assert_eq!(Hdr::of_word(Some(b"on")), Hdr::Off);
        for &choice in Hdr::ALL {
            assert_eq!(Hdr::of_word(Some(choice.word().to_bytes())), choice);
        }
    }

    #[test]
    fn the_settings_value_is_one_or_zero() {
        assert_eq!(choice(c"1"), Some(true));
        assert_eq!(choice(c"0"), Some(false));
        assert_eq!(choice(c"on"), None);
        assert_eq!(choice(c""), None);
    }

    #[test]
    fn a_setting_is_found_by_its_name_only() {
        assert!(setting(HIT_MARKERS).is_none());
        assert!(core::ptr::eq(setting(c"srp_hide_scores").unwrap(), &HIDE_SCORES));
        assert!(core::ptr::eq(setting(c"srp_map_names").unwrap(), &MAP_NAMES));
        assert!(core::ptr::eq(setting(c"srp_minimap_names").unwrap(), &MINIMAP_NAMES));
        assert!(core::ptr::eq(setting(c"srp_dxvk").unwrap(), &DXVK));
        assert!(setting(c"srp_language").is_none());
        assert!(setting(c"srp_hide").is_none());
    }

    /// A user.cfg without the Vulkan options' lines.
    const DEFAULTS: VulkanOptions = VulkanOptions {
        frame_limit: FrameLimit::Off,
        low_latency: false,
        tear_free: false,
        dedicated_gpu: true,
        overlay: Overlay::Off,
    };
    const VULKAN: Choice = Choice::Vulkan(DEFAULTS);

    #[test]
    fn user_cfg_picks_vulkan_with_on_only() {
        assert_eq!(Choice::of_user_cfg(b"localization russian\r\nsrp_dxvk on\r\nr_fullscreen on\r\n"), VULKAN);
        assert_eq!(Choice::of_user_cfg(b"srp_dxvk\ton"), VULKAN);
        for text in [&b"srp_dxvk off\r\n"[..], b"srp_dxvk 1", b"srp_dxvk\r\n", b"srp_dxvk_old on\r\n# srp_dxvk on", b"",
                     b"srp_dxvk_low_latency on\r\nsrp_dxvk_frame_limit 144\r\n"] {
            assert_eq!(Choice::of_user_cfg(text), Choice::DirectX, "{text:?}");
        }
    }

    #[test]
    fn user_cfg_gives_the_vulkan_options_with_dxvk() {
        let text = b"srp_dxvk on\r\nsrp_dxvk_dedicated_gpu off\r\nsrp_dxvk_frame_limit 144\r\nsrp_dxvk_low_latency on\r\n\
                     srp_dxvk_overlay frametimes\r\nsrp_dxvk_tear_free on\r\n";
        let all = VulkanOptions {
            frame_limit: FrameLimit::Fps144,
            low_latency: true,
            tear_free: true,
            dedicated_gpu: false,
            overlay: Overlay::FrameTimes,
        };
        assert_eq!(Choice::of_user_cfg(text), Choice::Vulkan(all));
        // a word the lists do not have, or none, is the first choice; a checkbox's other word its default
        let odd = b"srp_dxvk on\r\nsrp_dxvk_frame_limit 100\r\nsrp_dxvk_overlay \r\nsrp_dxvk_dedicated_gpu 0\r\nsrp_dxvk_tear_free yes\r\n";
        assert_eq!(Choice::of_user_cfg(odd), VULKAN);
        for limit in FrameLimit::ALL {
            let text = [b"srp_dxvk on\r\nsrp_dxvk_frame_limit ", limit.word().to_bytes(), b"\r\n"].concat();
            assert_eq!(Choice::of_user_cfg(&text), Choice::Vulkan(VulkanOptions { frame_limit: *limit, ..DEFAULTS }));
        }
        for overlay in Overlay::ALL {
            let text = [b"srp_dxvk on\r\nsrp_dxvk_overlay ", overlay.word().to_bytes(), b"\r\n"].concat();
            assert_eq!(Choice::of_user_cfg(&text), Choice::Vulkan(VulkanOptions { overlay: *overlay, ..DEFAULTS }));
        }
    }

    #[test]
    fn the_defaults_prefer_the_dedicated_gpu_only() {
        assert_eq!(DEFAULTS.config().as_str(), "dxvk.hideIntegratedGraphics = True");
        let none = VulkanOptions { dedicated_gpu: false, ..DEFAULTS };
        assert_eq!(none.config().as_str(), "");
        assert_eq!(none.config().as_c_str(), c"");
    }

    #[test]
    fn every_option_on_is_one_dxvk_config_line_that_fits() {
        let all = VulkanOptions {
            frame_limit: FrameLimit::Fps240,
            low_latency: true,
            tear_free: true,
            dedicated_gpu: true,
            overlay: Overlay::Full,
        };
        let config = all.config();
        assert_eq!(config.as_str(), "dxvk.maxFrameRate = 240; dxvk.latencySleep = True; dxvk.tearFree = True; \
                                     dxvk.hideIntegratedGraphics = True; dxvk.hud = fps,frametimes,gpuload,compiler,memory");
        assert_eq!(config.as_c_str().to_bytes(), config.as_str().as_bytes());
        // below DXVK's MAX_PATH, and the log's line (its 200 bytes) holds it with its words
        assert!(config.as_str().len() < 259 && config.as_str().len() + "dxvk: DXVK_CONFIG \"\"".len() <= 200);
        let each = [(FrameLimit::Fps60, Overlay::Fps, "dxvk.maxFrameRate = 60; dxvk.hud = fps"),
                    (FrameLimit::Fps165, Overlay::FrameTimes, "dxvk.maxFrameRate = 165; dxvk.hud = fps,frametimes")];
        for (frame_limit, overlay, want) in each {
            let options = VulkanOptions { frame_limit, overlay, dedicated_gpu: false, ..DEFAULTS };
            assert_eq!(options.config().as_str(), want);
        }
    }

    #[test]
    fn an_amd_gpu_gets_no_descriptor_heap_and_every_option_still_fits() {
        let all = VulkanOptions {
            frame_limit: FrameLimit::Fps240,
            low_latency: true,
            tear_free: true,
            dedicated_gpu: true,
            overlay: Overlay::Full,
        };
        let gpu = |vendor| Some(Gpu { vendor, device: 0, driver: 0, kind: GpuKind::Discrete, version: Some(VULKAN_NEEDED),
                                      name: [0; crate::vostok::renderer::GPU_NAME] });
        let mut config = all.config();
        let players = config.as_str().len();
        assert!(config.for_gpu(gpu(VENDOR_AMD)));
        assert_eq!(&config.as_str()[players..], "; dxvk.enableDescriptorHeap = False");
        assert_eq!(config.left_out(), 0);
        assert!(config.as_str().len() < 259, "below DXVK's MAX_PATH");
        for other in [Some(VENDOR_NVIDIA), Some(VENDOR_INTEL), None] {
            let mut config = all.config();
            assert!(!config.for_gpu(other.and_then(gpu)));
            assert_eq!(config.as_str().len(), players);
        }
        let mut none = VulkanOptions { dedicated_gpu: false, ..DEFAULTS }.config();
        assert!(none.for_gpu(gpu(VENDOR_AMD)));
        assert_eq!(none.as_str(), "dxvk.enableDescriptorHeap = False");
    }

    #[test]
    fn the_vendors_picks_give_dxvk_s_choice() {
        use GpuKind::{Discrete, Integrated};
        let pick = |vendor, kind| {
            let gpu = Gpu { vendor, device: 0, driver: 0, kind, version: Some(VULKAN_NEEDED),
                            name: [0; crate::vostok::renderer::GPU_NAME] };
            Some(VendorPick { gpu, copies: 1, manifests: Manifests::default() })
        };
        let across = |picks: &[Option<VendorPick>]| pick_across(picks).map(|pick| pick.gpu.vendor);
        // AMD's look first: its drivers go with its instance, NVIDIA's stay (VENDORS)
        assert_eq!(VENDORS, [VENDOR_AMD, VENDOR_NVIDIA, VENDOR_INTEL]);
        // an AMD iGPU beside an RTX: AMD's look finds the iGPU, NVIDIA's the RTX, a discrete GPU, the end
        assert_eq!(across(&[pick(VENDOR_AMD, Integrated), pick(VENDOR_NVIDIA, Discrete), None]), Some(VENDOR_NVIDIA));
        // an Intel iGPU beside an RTX (no AMD driver: AMD's look made no instance and has no pick)
        assert_eq!(across(&[None, pick(VENDOR_NVIDIA, Discrete), None]), Some(VENDOR_NVIDIA));
        // an RX: AMD's look, a discrete GPU, the end (NVIDIA's driver never loaded)
        assert_eq!(across(&[pick(VENDOR_AMD, Discrete), None, None]), Some(VENDOR_AMD));
        // integrated GPUs alone (NVIDIA's a Vulkan 1.3 GPU, no pick): the first vendor's
        assert_eq!(across(&[pick(VENDOR_AMD, Integrated), None, pick(VENDOR_INTEL, Integrated)]), Some(VENDOR_AMD));
        // a discrete GPU after an integrated one is still DXVK's
        assert_eq!(across(&[pick(VENDOR_AMD, Integrated), None, pick(VENDOR_INTEL, Discrete)]), Some(VENDOR_INTEL));
        assert_eq!(across(&[None, None, None]), None);
    }

    #[test]
    fn only_other_vendors_layers_go_off() {
        // DXVK on an RTX: AMD's layer off, NVIDIA's kept
        assert!(layer_off(Some(VENDOR_NVIDIA), VENDOR_AMD) && !layer_off(Some(VENDOR_NVIDIA), VENDOR_NVIDIA));
        // DXVK on a Radeon: NVIDIA's off, AMD's kept
        assert!(layer_off(Some(VENDOR_AMD), VENDOR_NVIDIA) && !layer_off(Some(VENDOR_AMD), VENDOR_AMD));
        // every driver looked at: every layer as the player has it
        assert!(!layer_off(None, VENDOR_AMD) && !layer_off(None, VENDOR_NVIDIA));
    }

    #[test]
    fn each_vendor_has_its_drivers_glob() {
        assert_eq!(drivers_of(VENDOR_AMD), Some(c"amd*"));
        assert_eq!(drivers_of(VENDOR_NVIDIA), Some(c"nv*"));
        assert_eq!(drivers_of(VENDOR_INTEL), Some(c"igvk*"));
        assert_eq!(drivers_of(0x5143), None, "Qualcomm's: not known, all drivers");
    }

    #[test]
    fn an_option_that_does_not_fit_is_left_out_whole() {
        let mut config = DxvkConfig { bytes: [0; DxvkConfig::ROOM], len: 0, left_out: 0 };
        for _ in 0..10 {
            config.option("dxvk.hud", c"fps,frametimes,gpuload,compiler,memory");
        }
        let text = config.as_str();
        // only whole options, each `key = value`, and the NUL in its room
        assert!(text.len() < DxvkConfig::ROOM && config.left_out() > 0);
        assert!(text.split("; ").all(|option| option == "dxvk.hud = fps,frametimes,gpuload,compiler,memory"));
        assert_eq!(text.split("; ").count() as u32 + config.left_out(), 10);
        assert_eq!(config.as_c_str().to_bytes(), text.as_bytes());
    }

    #[test]
    fn a_settings_default_is_its_console_variables() {
        assert!(DEDICATED_GPU.of_user_cfg(b"") && !LOW_LATENCY.of_user_cfg(b""));
        assert!(DEDICATED_GPU.value.initial() && !TEAR_FREE.value.initial());
    }

    #[test]
    fn the_settings_index_is_the_lists_order() {
        assert_eq!(FrameLimit::of_index(c"0"), Some(FrameLimit::Off));
        assert_eq!(FrameLimit::of_index(c"3"), Some(FrameLimit::Fps144));
        assert_eq!(FrameLimit::of_index(c"5"), Some(FrameLimit::Fps240));
        assert_eq!(FrameLimit::of_index(c"6"), None);
        assert_eq!(Overlay::of_index(c"3"), Some(Overlay::Full));
        assert_eq!(Overlay::of_index(c"4"), None);
        for text in [c"", c"-1", c"10", c"fps"] {
            assert_eq!(Overlay::of_index(text), None);
        }
        for list in VulkanList::ALL {
            assert!(list.texts().count() <= MAX_CHOICES && list.texts().next() == Some(OFF));
            assert_eq!(VulkanList::named(list.name()), Some(list));
        }
        assert_eq!(VulkanList::FrameLimit.texts().nth(3), Some(ChoiceText::Plain(c"144")));
        assert!(HitMarkers::of_index(c"1") == Some(HitMarkers::KillOnly) && HitMarkers::of_index(c"3").is_none());
        assert!(DEFAULTS.shown(c"srp_dxvk_dedicated_gpu") == Some(c"1") && DEFAULTS.shown(c"srp_dxvk_tear_free") == Some(c"0"));
        let options = VulkanOptions { frame_limit: FrameLimit::Fps165, overlay: Overlay::FrameTimes, ..DEFAULTS };
        assert!(options.shown(c"srp_dxvk_frame_limit") == Some(c"4") && options.shown(c"srp_dxvk_overlay") == Some(c"2"));
        assert!(options.shown(c"srp_dxvk").is_none() && options.shown(c"srp_hide_scores").is_none());
    }

    #[test]
    fn the_field_of_view_is_whole_degrees() {
        assert_eq!(SliderSteps::parse(c"50"), Some(SliderSteps::new(50)));
        assert_eq!(SliderSteps::parse(c"100"), Some(SliderSteps::new(100)));
        for text in [c"", c"-5", c"65.5", c"10000", c"fov"] {
            assert_eq!(SliderSteps::parse(text), None, "{text:?}");
        }
        assert_eq!(whole_degrees(74.5), SliderSteps::new(75));
        assert_eq!(whole_degrees(65.0), SliderSteps::new(65));
        let mut room = [0; 8];
        assert_eq!(SliderSteps::new(100).text(&mut room), c"100");
        assert_eq!(SliderSteps::new(7).text(&mut room), c"7");
        assert!(setting(FIELD_OF_VIEW).is_none() && VulkanList::named(FIELD_OF_VIEW).is_none());
    }

    const ENOUGH: Vulkan = Vulkan::Device(VulkanVersion::new(1, 4, 303));

    fn started(choice: Choice, files: bool, marker: bool) -> Event {
        Event::Started { choice, files, marker }
    }

    #[test]
    fn directx_picked_is_directx_and_a_stale_marker_goes() {
        for (files, marker) in [(false, false), (true, false), (true, true), (false, true)] {
            assert_eq!(step(Renderer::Undecided, started(Choice::DirectX, files, marker)), (Renderer::DirectX, Action::Unmark));
        }
        assert_eq!(step(Renderer::DirectX, Event::LoginShown), (Renderer::DirectX, Action::Unmark));
    }

    #[test]
    fn vulkan_picked_with_its_files_marks_looks_and_loads() {
        let options = VulkanOptions { frame_limit: FrameLimit::Fps144, ..DEFAULTS };
        let (state, action) = step(Renderer::Undecided, started(Choice::Vulkan(options), true, false));
        assert_eq!((state, action), (Renderer::Checking(options), Action::MarkAndLook));
        // DXVK given the options user.cfg had at the start, and running with them
        assert_eq!(step(state, Event::Looked(ENOUGH)), (Renderer::Dxvk(options), Action::Load(options)));
        // the login screen shown: the start worked, the marker goes, DXVK stays
        assert_eq!(step(Renderer::Dxvk(options), Event::LoginShown), (Renderer::Dxvk(options), Action::Unmark));
    }

    #[test]
    fn vulkan_picked_without_a_vulkan_1_4_device_is_directx() {
        for found in [Vulkan::Device(VulkanVersion::new(1, 3, 280)), Vulkan::NoLoader, Vulkan::NoInstance, Vulkan::NoDevice] {
            assert_eq!(step(Renderer::Checking(DEFAULTS), Event::Looked(found)), (Renderer::DirectX, Action::Unmark), "{found:?}");
        }
    }

    #[test]
    fn vulkan_picked_without_all_of_dxvk_is_directx() {
        assert_eq!(step(Renderer::Undecided, started(VULKAN, false, false)), (Renderer::DirectX, Action::Unmark));
    }

    #[test]
    fn a_marker_left_is_a_failed_start_turned_off_at_the_login_screen() {
        for files in [true, false] {
            assert_eq!(step(Renderer::Undecided, started(VULKAN, files, true)), (Renderer::TurnOff, Action::Unmark));
        }
        assert_eq!(step(Renderer::TurnOff, Event::LoginShown), (Renderer::DirectX, Action::TurnOff));
        // once: the next login screen of the process only takes a marker
        assert_eq!(step(Renderer::DirectX, Event::LoginShown), (Renderer::DirectX, Action::Unmark));
    }

    #[test]
    fn nothing_but_its_start_decides() {
        for state in [Renderer::Checking(DEFAULTS), Renderer::DirectX, Renderer::Dxvk(DEFAULTS), Renderer::TurnOff] {
            assert_eq!(step(state, started(VULKAN, true, false)), (state, Action::Nothing));
        }
        for state in [Renderer::Undecided, Renderer::DirectX, Renderer::Dxvk(DEFAULTS), Renderer::TurnOff] {
            assert_eq!(step(state, Event::Looked(ENOUGH)), (state, Action::Nothing));
        }
    }

    #[test]
    fn dxvk_loads_dxgi_first_and_no_d3d8() {
        let at = |name: &str| DXVK_DLLS.iter().position(|dll| dll.file.to_bytes() == name.as_bytes());
        assert_eq!(at("dxvk\\dxgi.dll"), Some(0));
        assert!(at("dxvk\\dxgi.dll") < at("dxvk\\d3d11.dll") && at("dxvk\\d3d11.dll") < at("dxvk\\d3d10core.dll"));
        assert!(at("dxvk\\d3d9.dll").is_some() && at("dxvk\\d3d8.dll").is_none());
    }

    #[test]
    fn each_delayed_import_of_the_game_is_bound_to_its_own_dll() {
        let serving = |import| DXVK_DLLS.iter().filter(|dll| dll.serves == Some(import)).map(|dll| dll.file.to_bytes()).collect::<Vec<_>>();
        assert_eq!(serving(DelayedImport::Dxgi), [b"dxvk\\dxgi.dll"]);
        assert_eq!(serving(DelayedImport::D3d11), [b"dxvk\\d3d11.dll"]);
        assert_eq!(serving(DelayedImport::D3d9), [b"dxvk\\d3d9.dll"]);
    }

    #[test]
    fn names_and_labels_are_distinct_and_fit() {
        for (i, a) in SETTINGS.iter().enumerate() {
            assert!(a.name.count_bytes() < 64 && a.label.to_bytes().starts_with(b"st_srp_"));
            for b in &SETTINGS[i + 1..] {
                assert!(a.name != b.name && a.label != b.label);
            }
        }
        // read by their places: the switches' words and a row with no text of its own repeat
        assert!(TEXTS.iter().all(|key| [&b"st_srp_"[..], b"st_options_"].iter().any(|of| key.to_bytes().starts_with(of))));
        assert!(setting(c"srp_hud_texts").is_none());
        for list in VulkanList::ALL {
            assert!(setting(list.name()).is_none() && list.label().to_bytes().starts_with(b"st_srp_"));
            assert!(SETTINGS.iter().all(|s| s.label != list.label()));
        }
        // the lists' words fit their console variables (with the NUL)
        assert!(FrameLimit::ALL.iter().all(|c| c.word().count_bytes() < 8));
        assert!(Overlay::ALL.iter().all(|c| c.word().count_bytes() < 16));
        assert!(HitMarkers::ALL.iter().all(|c| c.word().count_bytes() < 8) && HitMarkers::ALL.len() <= MAX_CHOICES);
        assert!(VulkanList::named(HIT_MARKERS).is_none());
        assert!(Occlusion::ALL.iter().all(|c| c.word().count_bytes() < 16) && Occlusion::ALL.len() <= MAX_CHOICES);
        assert!(setting(OCCLUSION).is_none() && VulkanList::named(OCCLUSION).is_none());
        assert!(Shade::ALL.iter().all(|c| c.word().count_bytes() < 16) && Shade::ALL.len() <= MAX_CHOICES);
    }

    /// No line, or another word, is Accurate: the game as it was before the list.
    #[test]
    fn sun_contacts_are_opt_in() {
        let option = setting(c"srp_sun_contact").unwrap();
        assert!(!option.of_user_cfg(b""));
        assert!(!option.of_user_cfg(b"srp_sun_contact off\r\n"));
        assert!(!option.of_user_cfg(b"srp_sun_contact only\r\n"));
        assert!(option.of_user_cfg(b"srp_sun_contact on\r\n"));
    }

    #[test]
    fn specular_aa_is_opt_in() {
        let option = setting(c"srp_specular_aa").unwrap();
        assert!(!option.of_user_cfg(b""));
        assert!(!option.of_user_cfg(b"srp_specular_aa off\r\n"));
        assert!(!option.of_user_cfg(b"srp_specular_aa only\r\n"));
        assert!(option.of_user_cfg(b"srp_specular_aa on\r\n"));
    }

    #[test]
    fn wide_bloom_is_opt_in() {
        let option = setting(c"srp_wide_bloom").unwrap();
        assert!(!option.of_user_cfg(b""));
        assert!(!option.of_user_cfg(b"srp_wide_bloom off\r\n"));
        assert!(!option.of_user_cfg(b"srp_wide_bloom only\r\n"));
        assert!(option.of_user_cfg(b"srp_wide_bloom on\r\n"));
    }

    #[test]
    fn smooth_reflections_is_opt_in() {
        let option = setting(c"srp_smooth_reflections").unwrap();
        assert!(!option.of_user_cfg(b""));
        assert!(!option.of_user_cfg(b"srp_smooth_reflections off\r\n"));
        assert!(!option.of_user_cfg(b"srp_smooth_reflections only\r\n"));
        assert!(option.of_user_cfg(b"srp_smooth_reflections on\r\n"));
    }

    #[test]
    fn the_shade_is_baked_unless_user_cfg_says_original() {
        let of = |text: &[u8]| Shade::of_word(user_cfg_word(text, SHADE));
        assert_eq!(of(b"srp_shade original\r\n"), Shade::Original);
        assert_eq!(of(b"srp_shade baked\r\n"), Shade::Baked);
        assert_eq!(of(b"srp_baked_ao off\r\n"), Shade::Baked);
        assert_eq!(of(b""), Shade::Baked);
    }

    #[test]
    fn occlusion_culling_is_accurate_unless_user_cfg_says_fast() {
        let of = |text: &[u8]| Occlusion::of_word(user_cfg_word(text, OCCLUSION));
        assert_eq!(of(b"srp_occlusion fast\r\n"), Occlusion::Fast);
        assert_eq!(of(b"srp_occlusion accurate\r\n"), Occlusion::Accurate);
        assert_eq!(of(b"srp_occlusion faster\r\n"), Occlusion::Accurate);
        assert_eq!(of(b""), Occlusion::Accurate);
        assert!(Occlusion::of_index(c"1") == Some(Occlusion::Fast) && Occlusion::of_index(c"2").is_none());
    }

    /// The checkbox's `on` and `off` lines keep their meaning; no line, or
    /// another word, is the stock markers.
    #[test]
    fn the_hit_marker_list_reads_the_checkbox_it_was() {
        let of = |text: &[u8]| HitMarkers::of_word(user_cfg_word(text, HIT_MARKERS));
        assert_eq!(of(b"srp_hide_hit_markers on\n"), HitMarkers::Hidden);
        assert_eq!(of(b"srp_hide_hit_markers off\n"), HitMarkers::All);
        assert_eq!(of(b"srp_hide_hit_markers hits\n"), HitMarkers::KillOnly);
        assert_eq!(of(b"srp_hide_hit_markers \n"), HitMarkers::All);
        assert_eq!(of(b""), HitMarkers::All);
        let view = HudView { hit_markers: HitMarkers::KillOnly, scores_hidden: true, crosshair_hidden: false,
                             map_names: true, minimap_names: false };
        assert_eq!(view.arguments(), [1, 1, 0, 1, 0]);
        assert_eq!(HudView { minimap_names: true, ..view }.arguments(), [1, 1, 0, 1, 1]);
        assert!(HitMarkers::ALL.iter().map(|c| c.hud()).eq([0, 1, 2]));
    }
}
