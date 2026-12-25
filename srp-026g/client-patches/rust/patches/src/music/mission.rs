//! A mission's music: the server's steps say what every game hears (the crate mission-rule keeps it in the
//! world), and the music's machine plays it as it plays the menus' themes. A game that comes in late hears
//! the track from where it is.

use core::ffi::CStr;

use mission_rule::{Cue, Track};

use super::{Fade, Told, tell};
use crate::mission_rule::with_rule;
use crate::this_match::ThisMatch;
use crate::vostok::world::{GameWorld, Playback};
use crate::vostok::{Context, Flow, GameCell, NoExit};

/// The resource of each track that a mission can name, in the order of the tracks' numbers
/// (`mission_rule::Track`).
const PATHS: [&CStr; Track::COUNT] = [
    c"music/main_theme",
    c"music/lobby_theme",
    c"music/level_01_loading",
    c"music/level_02_loading",
    c"music/level_03_loading",
    c"music/level_04_loading",
    c"music/level_05_loading",
    c"music/level_06_loading",
    c"music/level_07_loading",
    c"music/level_08_loading",
    c"music/level_09_loading",
    c"music/pve_01/pve_01_outdoor_ambient",
    c"music/pve_01/pve_01_laboratory",
    c"music/pve_01/pve_01_battle",
];
/// So fast a cue that is taken back (a restart, a world from before it) falls silent.
const TAKEN_BACK_MS: u32 = 500;

pub(super) fn path(track: Track) -> &'static CStr {
    PATHS[usize::from(track.number())]
}

/// What the server said last, and since when in the world's ms.
pub(super) type Said = Option<(Cue, u32)>;

/// What the machine is to be told when the world's cue changes from `before` to `said`, at the world's `now`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Heard {
    Nothing,
    /// The track, begun so many ms ago, comes up in the time of `fade`.
    Track { track: Track, ago_ms: u32, fade: Fade },
    /// The mission's track falls silent.
    Silence(Fade),
}

pub(super) fn heard(before: Said, said: Said, now: u32) -> Heard {
    if before == said {
        return Heard::Nothing;
    }
    match said {
        Some((Cue { track: Some(track), fading }, since)) => {
            Heard::Track { track, ago_ms: now.saturating_sub(since), fade: Fade::InOver(fading.ms()) }
        }
        Some((Cue { track: None, fading }, _)) => Heard::Silence(Fade::OutOver(fading.ms())),
        None => Heard::Silence(Fade::OutOver(TAKEN_BACK_MS)),
    }
}

/// The cue that the music of this match was last told.
static HEARD: GameCell<ThisMatch<Said>> = GameCell::new(ThisMatch::NONE);

/// Every frame after the simulation's move: what the world says of the music. A replay has none.
pub fn on_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let ctx = &*ctx;
    let thread = ctx.thread();
    let Some(world) = GameWorld::at_after_move(ctx) else { return Flow::Continue };
    let (Playback::Match, Some(now)) = (world.playback(), world.newest_time()) else { return Flow::Continue };
    let Some(said) = with_rule(thread, |rule, _| rule.music()) else { return Flow::Continue };
    let before = HEARD.get(thread).of(thread).unwrap_or_default();
    HEARD.set(thread, ThisMatch::now(thread, said));
    match heard(before, said, now.0) {
        Heard::Nothing => {}
        Heard::Track { track, ago_ms, fade } => tell(thread, Told::Mission { track, ago_ms, fade }),
        Heard::Silence(fade) => tell(thread, Told::Silence(fade)),
    }
    Flow::Continue
}
