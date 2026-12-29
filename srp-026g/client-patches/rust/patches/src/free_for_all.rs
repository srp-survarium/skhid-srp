//! Patch 142: a free-for-all, each player his own side (the owner, 2026-11-01
//! and 2026-11-11; docs/notes/ffa.md). srp gives each player of a
//! free-for-all a team of his own (4 + his place); the game's team code knows
//! two teams, and its hud two sides, so:
//!
//! - **Respawn:** a player of his own side respawns alone, at a point of the
//!   map's team-2 group (0.31's free-for-all points, content edit ffa-1).
//!   Every point that passes the game's own clear test (no living player
//!   inside the enemy radius, 20 m) and has no point given
//!   earlier at this tick inside that radius is eligible. Closer when few
//!   (the owner, 2026-11-15): the eligible points, nearest to a living
//!   player first (those 30 m away or more before nearer ones, 2026-11-23),
//!   are cut to their nearest max(3, ceil(eligible x players / 10)),
//!   players the places in the match (the world core's); a match of
//!   10 or more, or one with nobody living, keeps them all. A deterministic
//!   integer mix of match time and player place chooses from those.
//!   With no safe point, choose among the five best-separated points from
//!   the nearest living or newly spawned player. A player never takes one
//!   of the two points he last spawned at (the owner, 2026-11-15), in the
//!   pool or the fallback, unless the map has no other. No unsynchronized
//!   randomness: the one retained state, each place's last two points, is
//!   the world's ([`SpawnHistory`], saved after the respawn rule's bytes
//!   and loaded with them), so clients, late joiners and replays choose
//!   from the same world's inputs. The choice is the crate `ffa-spawn`'s
//!   ([`plan`]), which the match server's bench is to run too; this patch
//!   gives it the game's own clear test.
//! - **Catch the Battery** (tag 10 `{10, 1, 1}` in srp's block, in place of
//!   tag 3): a match of own sides with no kill target. Its spawns, their
//!   history and the voice are this patch's as a free-for-all's; the kill
//!   freeze, the progress and the messages are tag 3's alone (patch 270,
//!   `catch_battery`, has its own).
//! - **The kill target:** srp's block after the match's options holds tag 3,
//!   `kills_to_win` (u16), in a free-for-all only. The hud movie is told
//!   `root.set_ffa_progress(own, top, target)`: the kills of the place the
//!   hud shows (the network client's player: the local one, in a replay the
//!   one watched), the most kills of any place, and the target; at each
//!   change, and again after the hud's game type is set.
//! - **The messages:** the welcome text at the match's start (`mode_welcome`)
//!   (`st_start_match_welcome_message_8`, with the target), and at its end
//!   (the target reached, or the exact time limit) the victory or defeat text.
//! - **Completion:** the native KD death handler counts the winning kill
//!   and its victim's death, then ignores subsequent death events. At the
//!   time limit it ignores events from the deadline onward. The serialized
//!   counters own the terminal standing; loading an earlier world restores
//!   scoring without a second process-local completion flag.
//!
//! A match of teams 0 and 1 is untouched: every hook passes it on.

#![forbid(unsafe_code)]

use core::ffi::CStr;
use core::num::NonZeroU16;

use ffa_spawn::{plan, MAX_DUE, MAX_POINTS};
use srp_validate::arms_race_rule::Ladder;
use srp_validate::world::SpawnHistory;

use crate::vostok::parse::Reader;
use crate::vostok::types::Place;
use crate::vostok::world::Places;
use crate::vostok::{
    respawn, Context, Due, Flow, FreeForAllOnKillEventExit, FreeForAllOnSelectExit, GameCell, GameWorldUi,
    MatchClock, NoExit, OptionsRead, Point, RespawnSelect, Side, Thread,
};
use crate::mode_welcome::{MESSAGE_MS, Welcome};

/// The living players a selection measures from.
const MAX_LIVING: usize = Place::COUNT;

/// The tick puts a due player into his team's vector: one of his own side
/// into the first.
pub fn on_due_team(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Side::Own(_) = respawn::due_side(ctx) {
        respawn::into_first_vector(ctx);
    }
    Flow::Continue
}

/// The tick's selection for a vector: one of players of their own sides (a
/// free-for-all's) is ours, any other the game's.
pub fn on_select(ctx: &mut Context<'_>) -> Flow<FreeForAllOnSelectExit> {
    let thread = ctx.thread();
    let Match::FreeForAll(mut game) = MATCH.get(thread) else { return Flow::Continue };
    let Some(mut select) = RespawnSelect::at(ctx) else { return Flow::Continue };
    let mut due = [Due { place: 0, side: Side::Own(0) }; MAX_DUE];
    let mut due_count = 0;
    for (slot, player) in due.iter_mut().zip(select.due()) {
        *slot = player;
        due_count += 1;
    }
    if !matches!(due[..due_count].first(), Some(Due { side: Side::Own(_), .. })) {
        return Flow::Continue;
    }
    let mut points = [Point { position: [0.0; 3], enemy_radius: 0.0 }; MAX_POINTS];
    let mut point_count = 0;
    for (slot, index) in points.iter_mut().zip(0..select.point_count()) {
        let Some((_, point)) = select.point(index) else { break };
        *slot = point;
        point_count += 1;
    }
    let mut living = [[0.0; 3]; MAX_LIVING];
    let mut living_count = 0;
    for (slot, position) in living.iter_mut().zip(select.living()) {
        *slot = position;
        living_count += 1;
    }
    let mut chosen = [0; MAX_DUE];
    let count = plan(
        &due[..due_count],
        &points[..point_count],
        &living[..living_count],
        // The match's players; the tick's own without a core (none in a match).
        select.places_in_match().map_or(due_count + living_count, Places::count),
        select.time(),
        |j, side| select.point(j).is_some_and(|(at, _)| select.is_clear(at, side)),
        &mut game.spawns,
        &mut chosen,
    );
    // The tick spawns each due player at his chosen point, in order.
    for &j in &chosen[..count] {
        if let Some((at, _)) = select.point(j) {
            select.choose(at);
        }
    }
    MATCH.set(thread, Match::FreeForAll(game));
    Flow::Exit(FreeForAllOnSelectExit::Done)
}

/// The respawn rule's bytes saved: the spawn history after them, in a
/// free-for-all (srp-validate's `SpawnHistory`, which the server and
/// patch 87 read there).
pub fn on_spawns_save(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Match::FreeForAll(game) = MATCH.get(ctx.thread()) {
        respawn::save(ctx, &game.spawns.bytes());
    }
    Flow::Continue
}

/// The respawn rule's bytes loaded (a late join, a resync, a rollback, a
/// replay's seek): the spawn history after them is the world's. A world
/// without one is refused before its load (patch 87, the server).
pub fn on_spawns_load(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Match::FreeForAll(game) = MATCH.get(thread) else { return Flow::Continue };
    let spawns = respawn::load::<{ SpawnHistory::LEN }>(ctx)
        .and_then(|bytes| SpawnHistory::read(&bytes))
        .unwrap_or(SpawnHistory::EMPTY);
    MATCH.set(thread, Match::FreeForAll(FreeForAll { spawns, ..game }));
    Flow::Continue
}

/// A place entered the match (at a tick, in every game alike): whoever it
/// is starts with no last spawns.
pub fn on_entered(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if let (Match::FreeForAll(mut game), Some(place)) = (MATCH.get(thread), respawn::entered(ctx)) {
        game.spawns.entered(place);
        MATCH.set(thread, Match::FreeForAll(game));
    }
    Flow::Continue
}

/// srp's block after the options: its magic, then `{u8 tag, u8 len, bytes}`
/// (patch 65 reads its tag 2).
const SRPX: [u8; 4] = *b"SRPX";
/// The free-for-all entry: `kills_to_win`, a u16.
const TAG_KILLS_TO_WIN: u8 = 3;
/// Catch the Battery's entry, `{10, 1, 1}`: each place its own side, no
/// kill target (docs/notes/catch-the-battery.md, "Free for all's part").
const TAG_CATCH_THE_BATTERY: u8 = 10;

/// The kill target srp's block gives: its magic, then entries; an entry of
/// another tag or length is stepped over, a cut one ends the block. None
/// without the entry (not a free-for-all) or with a target of no kills.
fn kills_to_win_in(mut rest: Reader) -> Option<NonZeroU16> {
    if rest.array::<4>() != Some(SRPX) {
        return None;
    }
    let mut target = None;
    while let (Some(tag), Some(len)) = (rest.u8(), rest.u8()) {
        let Some(entry) = rest.take(usize::from(len)) else { break };
        if let (TAG_KILLS_TO_WIN, &[low, high]) = (tag, entry) {
            target = NonZeroU16::new(u16::from_le_bytes([low, high]));
        }
    }
    target
}

/// Arms Race's entry `{11, 91, the ladder}` (`arms_race_rule::Ladder`): the ladder, if the block has
/// it and it parses.
fn ladder_in(mut rest: Reader) -> Option<Ladder> {
    if rest.array::<4>() != Some(SRPX) {
        return None;
    }
    let mut found = None;
    while let (Some(tag), Some(len)) = (rest.u8(), rest.u8()) {
        let Some(entry) = rest.take(usize::from(len)) else { break };
        if tag == Ladder::TAG {
            found = Ladder::parse(entry).ok();
        }
    }
    found
}

/// Whether srp's block has Catch the Battery's entry (stepped over as the
/// kill target's).
fn catch_the_battery_in(mut rest: Reader) -> bool {
    if rest.array::<4>() != Some(SRPX) {
        return false;
    }
    let mut found = false;
    while let (Some(tag), Some(len)) = (rest.u8(), rest.u8()) {
        let Some(entry) = rest.take(usize::from(len)) else { break };
        found |= (tag, entry) == (TAG_CATCH_THE_BATTERY, &[1][..]);
    }
    found
}

/// What decides a match of own sides: Free for all's kills, or Catch the
/// Battery's held time (its own patch's rule; this patch gives it the
/// spawns, their history and the voice, nothing of the kills).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Goal {
    Kills(NonZeroU16),
    Holding,
    /// Arms Race (patch 279, `arms_race`): the options' ladder; no kill target, the kd rule's
    /// kills frozen once a battery strike won.
    Ladder(Ladder),
}

/// What the hud movie shows of the standing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Progress {
    /// The kills of the place the hud shows; 0 while it shows none.
    own: u16,
    /// The most kills of any place.
    top: u16,
}

/// The standing the hud state holds: the viewed place's kills (None while
/// the hud shows no place) and the most of the match's places.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Standing {
    own: Option<u16>,
    top: u16,
}

impl Standing {
    fn of(ui: &GameWorldUi<'_>, places: u8) -> Standing {
        let top = Place::all().take(usize::from(places)).map(|place| ui.kills(place)).max().unwrap_or(0);
        let own = ui.viewed_place().filter(|place| place.get() < places).map(|place| ui.kills(place));
        Standing { own, top }
    }

    fn progress(self) -> Progress {
        Progress { own: self.own.unwrap_or(0), top: self.top }
    }
}

/// Where the match is, by what the hud state showed so far.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// Not seen in play yet: before the start, or a game that came when the
    /// match was over.
    Before,
    Playing,
    /// Over, and its message shown.
    Ended,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verdict {
    Won,
    Lost,
}

impl Verdict {
    fn key(self) -> &'static CStr {
        match self {
            Verdict::Won => c"st_finish_match_mode_08_winner_message",
            Verdict::Lost => c"st_finish_match_mode_08_loser_message",
        }
    }
}

/// The phase after a frame's hud state, and the message its end owes the
/// viewed place: the match is over when a place has the target or the time
/// rule has reached its exact deadline; the winners are those with the most kills, at
/// least one (srp's `ffa_top_kills`).
fn step(phase: Phase, clock: MatchClock, standing: Standing, target: NonZeroU16) -> (Phase, Option<Verdict>) {
    let over = match clock {
        MatchClock::Pregame => return (Phase::Before, None),
        MatchClock::Playing { .. } => standing.top >= target.get(),
        MatchClock::Finished => true,
    };
    match (phase, over) {
        (_, false) => (Phase::Playing, None),
        (Phase::Playing, true) => {
            let verdict =
                standing.own.map(|own| if own == standing.top && own > 0 { Verdict::Won } else { Verdict::Lost });
            (Phase::Ended, verdict)
        }
        (Phase::Before, true) => (Phase::Before, None),
        (Phase::Ended, true) => (Phase::Ended, None),
    }
}

/// Kill/death records are the terminal standings themselves. Once the
/// target is reached, later death events cannot change them. They already
/// serialize with the world, so rollback, a late join and replay need no
/// second, unsaved winner flag. The death which reaches the target still
/// runs the complete native handler (both the death and the kill).
pub fn on_kill_event(ctx: &mut Context) -> Flow<FreeForAllOnKillEventExit> {
    if let Match::FreeForAll(FreeForAll { goal: Goal::Ladder(_), .. }) = MATCH.get(ctx.thread()) {
        // Arms Race: the kill that wins is counted (its kd event comes before the rule hears it), none
        // after.
        return match crate::arms_race::won(ctx.thread()) {
            true => Flow::Exit(FreeForAllOnKillEventExit::Done),
            false => Flow::Continue,
        };
    }
    let Match::FreeForAll(FreeForAll { goal: Goal::Kills(target), .. }) = MATCH.get(ctx.thread()) else {
        return Flow::Continue;
    };
    let Some(event) = crate::vostok::match_rules::KillEvent::at(ctx) else { return Flow::Continue };
    let Some((clock, top)) = event.standing() else { return Flow::Continue };
    if matches!(clock, MatchClock::Playing { .. }) && top < target.get() {
        Flow::Continue
    } else {
        Flow::Exit(FreeForAllOnKillEventExit::Done)
    }
}

/// A free-for-all match, from its options' read to the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FreeForAll {
    goal: Goal,
    /// Each place's last two spawn points: the world's (saved and loaded
    /// with the respawn rule), empty at the options' read.
    spawns: SpawnHistory,
    phase: Phase,
    /// What a hud movie was last told, and which movie (a new match's may
    /// have the last one's address: the options' read and the hud's
    /// initialize_match forget it).
    told: Option<(usize, Progress)>,
}

/// The match the options last read (a match's or a replay's) are of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Match {
    Other,
    FreeForAll(FreeForAll),
}

static MATCH: GameCell<Match> = GameCell::new(Match::Other);

/// The ladder of the match the options last read, if it is Arms Race's (patch 279 hands it
/// the rule of class 482: `arms_race::Rule482`).
pub fn ladder(thread: &Thread) -> Option<Ladder> {
    match MATCH.get(thread) {
        Match::FreeForAll(FreeForAll { goal: Goal::Ladder(ladder), .. }) => Some(ladder),
        _ => None,
    }
}

/// The match the options last read is one of own sides, a free-for-all or
/// Catch the Battery (patch 66: its voice reaches every player of it).
pub fn running(thread: &Thread) -> bool {
    matches!(MATCH.get(thread), Match::FreeForAll(_))
}

fn options_read(thread: &Thread, read: Option<OptionsRead>) -> Flow<NoExit> {
    let game = read.and_then(|read| {
        let goal = match kills_to_win_in(read.rest()) {
            Some(target) => Goal::Kills(target),
            None if catch_the_battery_in(read.rest()) => Goal::Holding,
            None => match ladder_in(read.rest()) {
                Some(ladder) => Goal::Ladder(ladder),
                None => return None,
            },
        };
        Some(FreeForAll { goal, spawns: SpawnHistory::EMPTY, phase: Phase::Before, told: None })
    });
    MATCH.set(thread, game.map_or(Match::Other, Match::FreeForAll));
    Flow::Continue
}

/// process_static_match_info after its deserialize (0x27B92D).
pub fn on_static_info(ctx: &mut Context) -> Flow<NoExit> {
    options_read(ctx.thread(), OptionsRead::at_static_info(ctx))
}

/// A replay's chunk 1 after its deserialize (0x1F0971).
pub fn on_replay_options(ctx: &mut Context) -> Flow<NoExit> {
    options_read(ctx.thread(), OptionsRead::at_replay(ctx))
}

/// initialize_match's start (0x234880), before it sets the hud's game type:
/// the movie is told the standing again at the next frame.
pub fn on_initialize_match(ctx: &mut Context) -> Flow<NoExit> {
    MATCH.update(ctx.thread(), |game| match game {
        Match::FreeForAll(game) => Match::FreeForAll(FreeForAll { told: None, ..game }),
        Match::Other => Match::Other,
    });
    Flow::Continue
}

/// The start line of a match of this mode to a kill target (`mode_welcome`;
/// the game has no text for this mode).
pub fn welcome(thread: &Thread) -> Option<Welcome> {
    match MATCH.get(thread) {
        Match::FreeForAll(FreeForAll { goal: Goal::Kills(kills), .. }) => Some(Welcome::FreeForAll { kills }),
        Match::FreeForAll(_) | Match::Other => None,
    }
}

/// update_player_icons' start (0x23AA10), every frame of a match, after the
/// rules filled the hud state: the movie told the standing when it changed,
/// and the match's end its message.
pub fn on_update_icons(ctx: &mut Context) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Match::FreeForAll(mut game) = MATCH.get(thread) else { return Flow::Continue };
    let Goal::Kills(target) = game.goal else { return Flow::Continue };
    let Some(ui) = GameWorldUi::at_update_icons(ctx) else { return Flow::Continue };
    let Some(movie) = ui.hud_movie() else { return Flow::Continue };
    let Some(places) = ui.places() else { return Flow::Continue };
    let Some(clock) = ui.clock() else { return Flow::Continue };
    let standing = Standing::of(&ui, places);
    let now = (movie.id(), standing.progress());
    let numbers = [u32::from(now.1.own), u32::from(now.1.top), u32::from(target.get())];
    if game.told != Some(now) && movie.invoke_uints(c"root.set_ffa_progress", &numbers) {
        game.told = Some(now);
    }
    let (phase, verdict) = step(game.phase, clock, standing, target);
    // A message the movie does not take is owed at the next frame.
    let shown = verdict.is_none_or(|verdict| {
        let mut text = [0; 0x200];
        movie.show_message(ui.translate(verdict.key(), &mut text), MESSAGE_MS)
    });
    if shown {
        game.phase = phase;
    }
    MATCH.set(thread, Match::FreeForAll(game));
    Flow::Continue
}

/// The optional millisecond duration is parsed once while the point loads.
pub fn on_protection_read(ctx: &mut Context<'_>) -> Flow<crate::vostok::FreeForAllOnProtectionReadExit> {
    match respawn::apply_protection_override(ctx) {
        respawn::ProtectionLoad::Legacy => Flow::Continue,
        respawn::ProtectionLoad::Overridden => Flow::Exit(crate::vostok::FreeForAllOnProtectionReadExit::Applied),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(bytes: &[u8]) -> Option<u16> {
        kills_to_win_in(Reader::new(bytes)).map(NonZeroU16::get)
    }

    #[test]
    fn the_blocks_kill_target() {
        assert_eq!(target(b"SRPX\x03\x02\x1e\x00"), Some(30));
        assert_eq!(target(b"SRPX\x03\x02\x2c\x01"), Some(300));
        assert_eq!(target(b"SRPX\x01\x0c\0\0\x40\x40\x8f\xc2\x2b\x3f\0\0\0\x40\x03\x02\x1e\x00"), Some(30));
        assert_eq!(target(b"SRPX\x03\x02\x1e\x00\x09\x03xyz"), Some(30));
        assert_eq!(target(b""), None);
        assert_eq!(target(b"SRPX"), None);
        assert_eq!(target(b"SRPX\x02\x01\x01"), None);
        assert_eq!(target(b"SRPX\x03\x02\x00\x00"), None);
        assert_eq!(target(b"SRPX\x03\x01\x1e"), None);
        assert_eq!(target(b"SRPX\x03\x02\x1e"), None);
        assert_eq!(target(b"SRPY\x03\x02\x1e\x00"), None);
        assert!(catch_the_battery_in(Reader::new(b"SRPX\x04\x02\x58\x02\x0a\x01\x01")));
        assert!(!catch_the_battery_in(Reader::new(b"SRPX\x0a\x01\x00")));
        assert!(!catch_the_battery_in(Reader::new(b"SRPX\x03\x02\x1e\x00")));
    }

    const TARGET: NonZeroU16 = NonZeroU16::new(30).unwrap();

    fn standing(own: Option<u16>, top: u16) -> Standing {
        Standing { own, top }
    }

    #[test]
    fn the_match_ends_once_at_the_target_or_the_time() {
        let playing = MatchClock::Playing { remaining_ms: core::num::NonZeroU32::new(400_000).unwrap() };
        let last = MatchClock::Finished;
        // Before the start, and a hud state no rule filled yet (no pregame, no second): nothing.
        assert_eq!(step(Phase::Before, MatchClock::Pregame, standing(Some(0), 0), TARGET), (Phase::Before, None));
        assert_eq!(step(Phase::Before, last, standing(Some(0), 0), TARGET), (Phase::Before, None));
        assert_eq!(step(Phase::Before, playing, standing(Some(0), 0), TARGET), (Phase::Playing, None));
        assert_eq!(step(Phase::Playing, playing, standing(Some(29), 29), TARGET), (Phase::Playing, None));
        // The target: the leader won, the others lost; told once.
        assert_eq!(step(Phase::Playing, playing, standing(Some(30), 30), TARGET), (Phase::Ended, Some(Verdict::Won)));
        assert_eq!(step(Phase::Playing, playing, standing(Some(12), 30), TARGET), (Phase::Ended, Some(Verdict::Lost)));
        assert_eq!(step(Phase::Ended, playing, standing(Some(30), 30), TARGET), (Phase::Ended, None));
        // The time: the most kills win, ties share, nobody wins without a kill.
        assert_eq!(step(Phase::Playing, last, standing(Some(7), 7), TARGET), (Phase::Ended, Some(Verdict::Won)));
        assert_eq!(step(Phase::Playing, last, standing(Some(6), 7), TARGET), (Phase::Ended, Some(Verdict::Lost)));
        assert_eq!(step(Phase::Playing, last, standing(Some(0), 0), TARGET), (Phase::Ended, Some(Verdict::Lost)));
        // A hud that shows no place: the end without a message.
        assert_eq!(step(Phase::Playing, last, standing(None, 7), TARGET), (Phase::Ended, None));
        // A game that came when the match was over is told nothing; a replay wound back plays on.
        assert_eq!(step(Phase::Before, playing, standing(Some(1), 30), TARGET), (Phase::Before, None));
        assert_eq!(step(Phase::Ended, playing, standing(Some(3), 9), TARGET), (Phase::Playing, None));
        assert_eq!(step(Phase::Ended, MatchClock::Pregame, standing(Some(0), 0), TARGET), (Phase::Before, None));
    }

    #[test]
    fn the_standing_shown_without_a_place_is_zero() {
        assert_eq!(standing(None, 9).progress(), Progress { own: 0, top: 9 });
        assert_eq!(standing(Some(4), 9).progress(), Progress { own: 4, top: 9 });
    }
}
