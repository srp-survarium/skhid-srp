//! The match's dead links: a jump or drop of the grid that bodies failed [`DeadLinksTuning::after`] times, whichever bots
//! (`unstick.dead_links`, owner-14 report row 3).
//!
//! A bot that fails a link remembers it alone and for a while: a jump the motor gave up for `motor::TRY_KEPT_S`, a drop it
//! was held at the top of for `unstick.drop_shut.kept_ms` (45 s, [`super::stuck::Stuck::failed_jump`],
//! [`super::stuck::Stuck::failed_drop`]). The owner's 14 matches (2026-11-11, PROVEN from the recordings and the server's
//! logs): one drop off Vector Laboratory's raised spawn platform failed 95 times out of 95, by 18 different bots, in three
//! matches; each bot learned it again alone. A link no body of this match got through twice is a fact about the map and the
//! client, not about one body: here it is shut to every search of every bot (of a team with the switch on) for the rest of
//! the match, and written to the log as the map's dead-link list for the grid builder's owner.
//!
//! Its safety: a search that finds no way with the dead links shut searches once more without them
//! (`unstick.drop_shut_last_resort`, [`super::stuck::Stuck::last_resort`]): where a dead link is the only way, the bot takes it
//! again, as it did before.
//!
//! [A351 change, `unstick.link_made`] No link is dead on the model's word when a world shows a body up it: a jump the motor
//! gave up ("short", judged on the model) whose watched world then shows the body on the top's floors (`motor::on_top`,
//! A387's judge) is a link the client makes. The match hears it as made ([`DeadLinks::made`]): a link it knew failed is
//! made for the rest of the match: a shut one is opened again, and no later failure shuts it. The owner-14 review's 12 dead
//! links held 2 the client makes (the model's wrong "short").
//!
//! [ledge siblings] A link shut for the match takes its ledge's parallel links with it ([`ledge_siblings`],
//! [`DeadLinks::shut_siblings`]): the grid's links of the same kind off the same take-off edge (its floors joined by walks,
//! each with such a link, within [`SIBLING_REACH_M`]), with the same rise within [`TAKE_OFF_UP_M`], the same way across within
//! [`SIBLING_ACROSS_COS`], and landings on the landing's floor strip. The match's list is per link ([`FailedLink::same`]): the
//! rev-75 owner test's Vector Laboratory ledge (-57.7, 17.8, -4.5..-3.3) -> (-58.2, 19.4), a 1.57 m rise, holds 6 parallel
//! links, shut one by one in two matches (28 tries, 12 failures). A link a world shows a body up opens its ledge again
//! ([`DeadLinks::made`]).
//!
//! [NV3, a stop-gap] The map's dead jumps across matches ([`MapDeadLinks`], kept for the map by the server's store,
//! `maps::Cache::dead_links`, and handed to every base it makes for the map, so it outlives a base the store drops): a jump
//! link shut by its own failures in a match goes on the map's list; at a later match's start ([`DeadLinks::attach_map`]) each
//! listed link counts [`CARRIED_FAILURES`] failure already, so its first failure in that match shuts it instead of its second.
//! Nothing is shut before a failure in the match itself, and a listed link adds no cost to a search before then. A link a world
//! shows a body up leaves the map's list ([`DeadLinks::made`]); drops and walks are not listed, as nothing tells a match one was
//! made. The list lives in memory only: a server restart, a new map file or grid clears it. The live hunt of 2026-12-04
//! (`level_06_day_2`: 15 links failed in both matches, 2-4 times in each) is what it saves. It covers for the root causes,
//! which are the builder's links and the motor's presses (NV4), and it never removes a link.

use std::sync::{Arc, Mutex, PoisonError};

use mapdata::{LinkKind, NodeId, Vec3, WalkGrid};

use super::stuck::{LANDING_SHUT_M, Shut, ShutKind};

/// What kind of link failed ([`FailedLink`]): a jump the motor gave up, a drop the body was held at the top of, or [held
/// fail-fast] a walk the body was held at (its reckoning held with a walk key down, `drive::held_watch`). A jump's and a
/// drop's are shut by their landing ([`Shut`]); a walk's by its step, one way (`mapdata::regions::ShutWalks`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FailedKind {
    Jump,
    Drop,
    Walk,
}

impl FailedKind {
    /// The landing shut of a jump's or a drop's ([`ShutKind`]); none for a walk's (its step is shut, not its landing).
    fn landing_shut(self) -> Option<ShutKind> {
        match self {
            Self::Jump => Some(ShutKind::Jump),
            Self::Drop => Some(ShutKind::Drop),
            Self::Walk => None,
        }
    }
}
use super::tuning::DeadLinksTuning;

/// A link a bot failed: what it was, where its take-off and its landing are ([`super::stuck::Stuck::tell_failed_links`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct FailedLink {
    pub(super) kind: FailedKind,
    pub(super) take_off: Vec3,
    pub(super) landing: Vec3,
}

impl FailedLink {
    /// Whether `other` is the same link: the same kind, the landings within [`LANDING_SHUT_M`] across and
    /// [`TAKE_OFF_UP_M`] up or down (as a body's own shut takes a landing, `Shut::covers`), the take-offs within
    /// [`TAKE_OFF_M`] (a ledge's drops land side by side; the same landing from another top is another link).
    ///
    /// [held link] Two walks ([`FailedKind::Walk`], steps of the grid's lattice 0.25 m apart) are the same only as one step: both
    /// ends within [`WALK_SAME_M`]. Within [`LANDING_SHUT_M`] the diagonal step out of the same floor was the same walk as the
    /// straight one: its failures counted on the straight step's entry, which alone was shut, and it was never a sibling.
    pub(super) fn same(&self, other: &Self) -> bool {
        if self.kind == FailedKind::Walk && other.kind == FailedKind::Walk {
            return (self.take_off - other.take_off).length() < WALK_SAME_M && (self.landing - other.landing).length() < WALK_SAME_M;
        }
        self.kind == other.kind
            && self.landing.distance_xz(other.landing) < LANDING_SHUT_M
            && (self.landing.y - other.landing.y).abs() < TAKE_OFF_UP_M
            && self.take_off.distance_xz(other.take_off) < TAKE_OFF_M
            && (self.take_off.y - other.take_off.y).abs() < TAKE_OFF_UP_M
    }
}

/// The start of the log's dead-link line (`commander.rs`): the log's, not a decision (the bench's decision digest leaves it
/// out, as `nav_log`'s lines; it is written with the switch off too).
pub(super) const PREFIX: &str = "dead link on map ";

/// [S3] A dead-link line (its text begins with [`PREFIX`]) as a log-only note ([`super::NoteKind::Log`]).
pub(super) fn note(place: usize, time: u32, text: String) -> super::Note {
    super::Note::log(place, time, text)
}

/// Two take-offs this near across are one link's, metres: a stuck spot's reach (`stuck::SPOT_M`) is where the body was
/// held, and the motor presses a jump up to a cell from its waypoint.
const TAKE_OFF_M: f32 = 1.0;

/// Two take-offs or landings this near up or down are one link's, metres: under a step.
const TAKE_OFF_UP_M: f32 = 0.3;

/// [held link] Two walk steps are one when both their ends are this near, metres: under half the lattice's 0.25 m cell.
const WALK_SAME_M: f32 = 0.1;

/// [ledge siblings] A parallel link's take-off and landing this far across from the shut link's at most, metres: widens
/// ledge grouping so 6-9 m ledges shut together instead of burning multiple dead-link cycles.
const SIBLING_REACH_M: f32 = 5.0;

/// [ledge siblings] A parallel link's way across (take-off to landing on the ground plane) is within 30 degrees of the shut
/// link's: off the same edge, not round its corner.
const SIBLING_ACROSS_COS: f32 = 0.866;

/// [ledge siblings] A parallel link's length across is within this of the shut link's, metres: a ledge's links side by side are as
/// long (the Vector Laboratory ledge's: 0.5 m each, off-mesh links up 1.6 m); the links of other lengths from one edge are other
/// crossings (the 96-match bench of #2847, Batteries map 3: a gap's 0.71, 2.55 and 3.33 m jumps shut with its 1.41 m one, its
/// searches up to 78 % more floors).
const SIBLING_LENGTH_M: f32 = 0.5;

/// [ledge siblings] The siblings one shut link takes with it, at most (the nearest first).
const SIBLINGS_MAX: usize = 16;

/// [held link] The walks ([`FailedKind::Walk`]) among the match's links at most, half of [`DEAD_LINKS_MAX`]: past it the oldest
/// walk leaves, so walks never take the room of jumps' and drops' failures (`make_room`).
const DEAD_WALKS_MAX: usize = DEAD_LINKS_MAX / 2;

/// [held link] The human ways the match keeps (two worlds of one life, [`DeadLinks::humans_seen`]), at most: past it the oldest
/// leaves. A walk a kept way crossed is never shut ([`DeadLinks::learn`]).
const HUMAN_WAYS_MAX: usize = 4_096;

/// [held link] A human way counts when its two worlds are at most this far apart, ms (the crossings' rule, `MAX_DT`).
const HUMAN_WAY_MS: u32 = 1_500;

/// [held link] ... and its speed across at most this, m/s: faster is a respawn or a teleport (the crossings' `MAX_SPEED`).
const HUMAN_WAY_SPEED: f32 = 9.0;

/// [held link] A human way crosses a walk step when it passes the step's middle within this, flat, m: a human walks any line,
/// and the lattice's steps are 0.25 m apart, so the steps beside the one taken are taken too.
const HUMAN_WAY_M: f32 = 0.3;

/// [held link] ... at the way's height there within this of the middle's, m: worlds 0.25-1 s apart up stairs and ramps.
const HUMAN_WAY_UP_M: f32 = 0.6;

/// [human lane] A human way passing a walk step's middle within this, flat, m, is on the step itself; past it (within
/// [`HUMAN_WAY_M`]) it is in a lane beside it ([`DeadLinks::made_walks`]). Under half the lattice's spacing (`mapdata::CELL`,
/// 0.25 m), so no way is on the step of two neighbouring lanes at once: at `stuck::WALK_PASSED_M` (0.15 m) a way 0.10-0.15 m off
/// was on the step into a post and on its neighbour's both.
const HUMAN_ON_STEP_M: f32 = mapdata::CELL * 0.48;

/// [held link] ... heading within 60 degrees of the step (a way that curves between its worlds is a chord of the curve).
const HUMAN_WAY_COS: f32 = 0.5;

/// The active `Failing`/`Shut` links the match keeps, at most: a live `Shut` link is never evicted (links proven `Made` live
/// in [`DeadLinks::made_first`], capped at [`MADE_FIRST_MAX`]); when full, the oldest stale 1-failure `Failing` link
/// (unfailed for at least [`FAILING_STALE_MS`]) is evicted to make room. If all slots hold live entries, the new link is
/// dropped and counted (`cap_drops`).
const DEAD_LINKS_MAX: usize = 128;

/// The distinct links made before any failure (`made_first`, `[unstick.link_made]`) kept at most: past it the oldest
/// entry is evicted FIFO and counted (`made_first_evictions`).
const MADE_FIRST_MAX: usize = 512;

/// A single-failure `Failing` entry older than this, ms, may be evicted when [`DEAD_LINKS_MAX`] is reached.
const FAILING_STALE_MS: u32 = 60_000;

/// [NV3] The failures a link on the map's list ([`MapDeadLinks`]) counts at a match's start: one, so its first failure in the
/// match shuts it (with `unstick.dead_links.after` at its default of 2) and it is never shut before a failure in the match.
/// Never more than `after - 1`.
const CARRIED_FAILURES: u8 = 1;

/// [NV3] The links the map's list keeps at most, the match's own cap ([`DEAD_LINKS_MAX`]) again; past it the one dead longest
/// ago leaves. The lists are in memory: one for each map the server's store has made (`maps::Cache::dead_links`, at most 72
/// maps of 128 entries).
const MAP_DEAD_LINKS_MAX: usize = DEAD_LINKS_MAX;

/// [NV3] The carried links a match-start line names at most ([`DeadLinks::attach_map`]); the rest are counted.
const CARRIED_NAMED: usize = 8;

/// [NV3] A link the map's list holds: shut by its own failures in `matches` matches on the map since the list began, and made
/// in none since.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct KnownDead {
    pub(super) link: FailedLink,
    pub(super) matches: u32,
}

/// [NV3] The map's dead links across its matches, oldest death first ([`DeadLinks::attach_map`]).
#[derive(Debug, Default)]
pub(crate) struct MapDeadLinks {
    links: Vec<KnownDead>,
    /// The entries that left at [`MAP_DEAD_LINKS_MAX`].
    evictions: u32,
}

/// [NV3] The map's list as the server's store keeps it for the map (`maps::Cache::dead_links`, by the tactics' key: a new map
/// file, grid or marking starts an empty one), handed to each base made for it (`TacticsBase::dead_links`) and shared by its
/// matches, however often the store drops and makes the base again.
pub(super) type MapList = Arc<Mutex<MapDeadLinks>>;

impl MapDeadLinks {
    /// `link` was shut by its own failures in a match: it counts one match more, and moves to the newest end. Only jump links
    /// (`FailedKind::Jump`: every pressed link) go on the list: a jump leaves it when a world shows a body up it
    /// ([`Self::made`], `Stuck::link_made`), and nothing tells a match a drop or a walk made, so one on the list would stay
    /// there for the server's life.
    fn died(&mut self, link: FailedLink) {
        if link.kind != FailedKind::Jump {
            return;
        }
        let matches = match self.links.iter().position(|known| known.link.same(&link)) {
            Some(i) => self.links.remove(i).matches + 1,
            None => 1,
        };
        if self.links.len() >= MAP_DEAD_LINKS_MAX {
            let gone = self.links.remove(0);
            self.evictions += 1;
            log::debug!(
                "the map's dead links full ({MAP_DEAD_LINKS_MAX}): {} left for {} (evictions {})",
                ends(&gone.link),
                ends(&link),
                self.evictions
            );
        }
        self.links.push(KnownDead { link, matches });
    }

    /// A world showed a body up `link`: it leaves the list. Gives whether it was there.
    fn made(&mut self, link: &FailedLink) -> bool {
        let before = self.links.len();
        self.links.retain(|known| !known.link.same(link));
        self.links.len() != before
    }

    /// The links on the list now.
    #[cfg(test)]
    pub(super) fn known(&self) -> &[KnownDead] {
        &self.links
    }
}

/// [NV3] The map's list a match took at its start ([`DeadLinks::attach_map`]): the list to write to, and what it held then.
#[derive(Clone, Debug)]
struct Carry {
    map: MapList,
    known: Vec<KnownDead>,
    /// The map and mode, for the log's lines (`map 6 (Batteries)`, as the commander's dead-link lines name it).
    label: String,
}

/// A link failed in this match, and by whom.
#[derive(Clone, Debug)]
struct Link {
    link: FailedLink,
    /// The places of the bots that failed it, one entry a failure; [held link] a walk's, one entry a bot.
    by: Vec<usize>,
    /// [NV3] The earlier matches on the map it was dead in, when it was on the map's list at this match's start: it counts
    /// [`CARRIED_FAILURES`] more.
    known_from: Option<u32>,
    /// Match time of the latest failure on this entry, ms (for stale `Failing` eviction when full).
    last_at: u32,
    state: LinkState,
    /// [ledge siblings] The link whose shut shut this one too, its ledge's ([`DeadLinks::shut_siblings`]).
    sibling_of: Option<FailedLink>,
}

/// What the match holds of a link it knew failed (links proven made live in [`DeadLinks::made_first`]).
#[derive(Clone, Copy, Debug, PartialEq)]
enum LinkState {
    /// Failed, fewer than `after` times so far.
    Failing,
    /// [keep off] Shut for the match since this time, ms, at one bot's word ([`DeadLinks::at_word`]), failed fewer than `after` times: its
    /// ledge's other links are open and the map's list does not have it.
    AtWord { at: u32 },
    /// Shut for the match since this time, ms.
    Shut { at: u32 },
}

impl LinkState {
    /// Since when it is shut for the match, ms, if it is.
    fn shut_since(self) -> Option<u32> {
        match self {
            Self::Failing => None,
            Self::AtWord { at } | Self::Shut { at } => Some(at),
        }
    }
}

/// The match's links failed, for every bot of the match ([`Self::learn`], [`Self::shut`]).
#[derive(Clone, Debug, Default)]
pub(super) struct DeadLinks {
    links: Vec<Link>,
    /// [`unstick.link_made`] Links a world showed a body up: (the link, when, by whom). Both links made before any failure
    /// and previously failed/shut links (plus their `ledge_opened` siblings) live here so made links never occupy
    /// [`DEAD_LINKS_MAX`] slots. Capped at [`MADE_FIRST_MAX`] (past it the oldest entry is evicted FIFO and counted in
    /// `made_first_evictions`).
    made_first: Vec<(FailedLink, u32, usize)>,
    /// Stale 1-failure `Failing` entries evicted at [`DEAD_LINKS_MAX`] to make room for newer failures/siblings.
    cap_evictions: u32,
    /// Entries dropped because all [`DEAD_LINKS_MAX`] slots held `Shut` or fresh `Failing` entries.
    cap_drops: u32,
    /// Oldest `made_first` entries evicted FIFO when [`MADE_FIRST_MAX`] was reached.
    made_first_evictions: u32,
    /// [NV3] The map's list, once the match has its map ([`Self::attach_map`]).
    carry: Option<Carry>,
    /// [held link] Each human body's last world ([`Self::humans_seen`]): its place, its life's spawn time, the world's time, its feet.
    humans: Vec<(usize, u32, u32, Vec3)>,
    /// [held link] The human ways of the match, oldest first, at most [`HUMAN_WAYS_MAX`]: (the earlier world's feet, the later's).
    human_ways: std::collections::VecDeque<(Vec3, Vec3)>,
    /// [human lane] The walks of `made_first` a human way made from a lane beside them only (past [`HUMAN_ON_STEP_M`] of the
    /// step's middle, within [`HUMAN_WAY_M`]): never shut for the match, but no bot's own shut of them is lifted ([`Self::made_walks`]).
    lane_made: Vec<FailedLink>,
    /// [human lane] [`Self::made_walks`] as last worked out, until `made_first` or `lane_made` changes.
    made_walks_cache: Option<Vec<(NodeId, NodeId)>>,
}

/// A link just shut for the match, for the log ([`DeadLinks::learn`]).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct NewlyDead {
    pub(super) link: FailedLink,
    pub(super) by: Vec<usize>,
}

/// A link the match knew failed that a world showed a body up, for the log ([`DeadLinks::made`]).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct NewlyMade {
    pub(super) link: FailedLink,
    /// Its failures so far, by place.
    pub(super) failed_by: Vec<usize>,
    /// It was shut for the match since then, ms: opened now.
    pub(super) was_shut: Option<u32>,
    /// [ledge siblings] The links of its ledge shut with it (its siblings, or the link that shut it and that one's other
    /// siblings), opened with it.
    pub(super) ledge_opened: Vec<FailedLink>,
}

impl DeadLinks {
    /// [NV3] The match has its map: it takes the map's list of links dead in earlier matches (each counts
    /// [`CARRIED_FAILURES`] at its first failure here) and writes its own deaths and made links to it from now on. Gives how
    /// many links the list held, for the match-start line. `label` names the map for the log (`map 6 (Batteries)`).
    pub(super) fn attach_map(&mut self, map: MapList, label: String) -> usize {
        let known = map.lock().unwrap_or_else(PoisonError::into_inner).links.clone();
        let count = known.len();
        if count > 0 {
            let named: Vec<String> =
                known.iter().take(CARRIED_NAMED).map(|known| format!("{} (dead in {})", ends(&known.link), known.matches)).collect();
            let more = count.saturating_sub(CARRIED_NAMED);
            log::info!(
                "{label}: dead links carried from earlier matches on the map: {count}: {}{}",
                named.join("; "),
                if more > 0 { format!("; and {more} more") } else { String::new() }
            );
        }
        self.carry = Some(Carry { map, known, label });
        count
    }

    /// [NV3] The earlier matches `link` was dead in, when the map's list held it at this match's start.
    fn known_from(&self, link: &FailedLink) -> Option<u32> {
        self.carry.as_ref()?.known.iter().find(|known| known.link.same(link)).map(|known| known.matches)
    }

    /// Ensures room for one new entry below [`DEAD_LINKS_MAX`]. When full, evicts the oldest stale 1-failure `Failing`
    /// entry (`time - last_at >= FAILING_STALE_MS`), else [held link] the oldest walk (failing before shut); never evicts `Made`,
    /// or `Shut` and fresh `Failing` jumps and drops.
    ///
    /// [held link] A new walk past [`DEAD_WALKS_MAX`] walks first evicts the oldest walk (failing before shut), so the walks never
    /// hold more than half the list: about 7-10 held spots' shuts filled it, and a full list dropped jumps' and drops' failures.
    fn make_room(&mut self, time: u32, incoming: &FailedLink, why: &str) -> bool {
        let oldest_walk = |links: &[Link]| {
            links
                .iter()
                .enumerate()
                .filter(|(_, l)| l.link.kind == FailedKind::Walk)
                .min_by_key(|(_, l)| (l.state.shut_since().is_some(), l.last_at))
                .map(|(i, _)| i)
        };
        if incoming.kind == FailedKind::Walk
            && self.links.iter().filter(|l| l.link.kind == FailedKind::Walk).count() >= DEAD_WALKS_MAX
            && let Some(i) = oldest_walk(&self.links)
        {
            let evicted = self.links.remove(i);
            self.cap_evictions += 1;
            #[cfg(test)]
            tally::count(tally::CAP_EVICTIONS);
            log::debug!("dead walks cap ({DEAD_WALKS_MAX}) at {time} ms: evicted {} for {why} {}", ends(&evicted.link), ends(incoming));
            return true;
        }
        if self.links.len() < DEAD_LINKS_MAX {
            return true;
        }
        let stale = self
            .links
            .iter()
            .enumerate()
            .filter(|(_, l)| {
                l.state == LinkState::Failing
                    && l.by.len() <= 1
                    && time.saturating_sub(l.last_at) >= FAILING_STALE_MS
            })
            .min_by_key(|(_, l)| l.last_at)
            .map(|(i, _)| i)
            // [held link] Else the oldest walk: a jump's or a drop's failure is not dropped for walks.
            .or_else(|| oldest_walk(&self.links));
        if let Some(i) = stale {
            let evicted = self.links.remove(i);
            self.cap_evictions += 1;
            #[cfg(test)]
            tally::count(tally::CAP_EVICTIONS);
            log::debug!(
                "dead links cap ({DEAD_LINKS_MAX}) at {time} ms: evicted stale 1-failure {} (last at {} ms) for {why} {} (evictions {})",
                ends(&evicted.link),
                evicted.last_at,
                ends(incoming),
                self.cap_evictions
            );
            true
        } else {
            self.cap_drops += 1;
            #[cfg(test)]
            tally::count(tally::CAP_DROPS);
            if self.cap_drops == 1 {
                let shut = self.links.iter().filter(|l| l.state.shut_since().is_some()).count();
                let failing = self.links.len() - shut;
                log::warn!(
                    "dead links cap ({DEAD_LINKS_MAX}) saturated at {time} ms (shut {shut}, failing {failing}, made {}): dropped {why} {}",
                    self.made_first.len(),
                    ends(incoming)
                );
            } else {
                log::debug!(
                    "dead links cap ({DEAD_LINKS_MAX}) saturated at {time} ms: dropped {why} {} (drops {})",
                    ends(incoming),
                    self.cap_drops
                );
            }
            false
        }
    }

    /// Records `link` in [`Self::made_first`] (FIFO-evicting past [`MADE_FIRST_MAX`]).
    fn record_made(&mut self, time: u32, place: usize, link: FailedLink, log_first: bool) {
        if self.made_first.iter().any(|(made, _, _)| made.same(&link)) {
            return;
        }
        if self.made_first.len() >= MADE_FIRST_MAX {
            let (evicted, at, _) = self.made_first.remove(0);
            self.made_walks_cache = None;
            // [human lane] An evicted walk is no longer made: nor made from a lane.
            self.lane_made.retain(|lane| !lane.same(&evicted));
            self.made_first_evictions += 1;
            if self.made_first_evictions == 1 {
                log::warn!(
                    "made_first cap ({MADE_FIRST_MAX}) reached at {time} ms: evicted oldest {} (made at {at} ms) for {}",
                    ends(&evicted),
                    ends(&link)
                );
            } else {
                log::debug!(
                    "made_first cap ({MADE_FIRST_MAX}) reached at {time} ms: evicted oldest {} (made at {at} ms) for {} (evictions {})",
                    ends(&evicted),
                    ends(&link),
                    self.made_first_evictions
                );
            }
        }
        if log_first {
            log::debug!(
                "link made first: {:?} ({:.1}, {:.1}, {:.1}) -> ({:.1}, {:.1}, {:.1}) by player {place} at {time} ms, before any failure: never shut",
                link.kind,
                link.take_off.x,
                link.take_off.y,
                link.take_off.z,
                link.landing.x,
                link.landing.y,
                link.landing.z
            );
        }
        self.made_first.push((link, time, place));
        self.made_walks_cache = None;
    }

    /// The links bot `place` failed since it last told ([`super::stuck::Stuck::tell_failed_links`]) at `time`: the ones
    /// failed `tuning.after` times now are shut for the match, and returned.
    ///
    /// [held link] A walk ([`FailedKind::Walk`]) counts once a bot: `tuning.after` different bots shut it, so one bot never shuts
    /// a walk for the match (its own give-ups shut it for itself, `Stuck::shut_walk_on_give_up`). A walk a kept human way crossed
    /// ([`Self::humans_seen`]) is made, never shut: a link humans use is taught, not cut.
    pub(super) fn learn(&mut self, time: u32, place: usize, failed: &[FailedLink], tuning: &DeadLinksTuning) -> Vec<NewlyDead> {
        let mut dead = Vec::new();
        for link in failed {
            if link.kind == FailedKind::Walk
                && !self.made_first.iter().any(|(made, _, _)| made.same(link))
                && let Some(on_step) = self.human_way_across(link)
            {
                self.record_made(time, place, *link, true);
                if !on_step {
                    self.lane_made.push(*link);
                }
            }
            // A made link is never shut (`unstick.link_made`): keep it in `made_first` instead of occupying `links`.
            if self.made_first.iter().any(|(made, _, _)| made.same(link)) {
                #[cfg(test)]
                tally::count(tally::TOLD);
                continue;
            }
            let known = match self.links.iter_mut().position(|known| known.link.same(link)) {
                Some(i) => &mut self.links[i],
                None if self.make_room(time, link, "failed") => {
                    let known_from = self.known_from(link);
                    self.links.push(Link { link: *link, by: Vec::new(), known_from, last_at: time, state: LinkState::Failing, sibling_of: None });
                    self.links.last_mut().expect("just pushed")
                }
                None => continue,
            };
            known.last_at = time;
            if known.link.kind == FailedKind::Walk && known.by.contains(&place) {
                continue;
            }
            known.by.push(place);
            #[cfg(test)]
            tally::count(tally::TOLD);
            // [NV3] A link dead in earlier matches on the map counts its carried failure, never enough to shut it unfailed here.
            let carried = known.known_from.map_or(0, |_| CARRIED_FAILURES.min(tuning.after.saturating_sub(1)));
            let dead_already = matches!(known.state, LinkState::Shut { .. });
            if !dead_already && known.by.len() + usize::from(carried) >= usize::from(tuning.after) {
                #[cfg(test)]
                if known.state == LinkState::Failing {
                    tally::count(tally::SHUT);
                }
                known.state = LinkState::Shut { at: known.state.shut_since().unwrap_or(time) };
                dead.push(NewlyDead { link: known.link, by: known.by.clone() });
            }
        }
        // [NV3] The map's list hears the links that died here (their ledge siblings are not its: they die with them again).
        if let Some(carry) = &self.carry
            && !dead.is_empty()
        {
            let mut map = carry.map.lock().unwrap_or_else(PoisonError::into_inner);
            for newly in &dead {
                map.died(newly.link);
            }
        }
        dead
    }

    /// [keep off] The `links` a bot calls at fault at `time`, each heard failed before ([`Self::learn`]): one not shut yet is shut for the
    /// match at that one word, and returned. It alone: the ledge's other links ([`Self::shut_siblings`]) and the map's list wait for
    /// `after` failures as ever. The next bot at the very link gave it up 55 times and got up 7 (354 team matches); at a parallel link of
    /// the ledge 9 gave up and 6 got up.
    pub(super) fn at_word(&mut self, time: u32, links: &[FailedLink]) -> Vec<NewlyDead> {
        let mut dead = Vec::new();
        for link in links {
            // None known: made before (`unstick.link_made`), or no room for it.
            if let Some(known) = self.links.iter_mut().find(|known| known.link.same(link))
                && known.state == LinkState::Failing
            {
                known.state = LinkState::AtWord { at: time };
                #[cfg(test)]
                tally::count(tally::SHUT);
                dead.push(NewlyDead { link: known.link, by: known.by.clone() });
            }
        }
        dead
    }

    /// [`unstick.link_made`] A world at `time` showed bot `place` up `link` (`motor::on_top`): a link the match knew failed is
    /// moved out of [`Self::links`] into [`Self::made_first`] (opened again if it was shut; no later failure shuts it), and
    /// returned for the log. A link the match never heard failed is kept in [`Self::made_first`] and gives none, as one already
    /// made.
    pub(super) fn made(&mut self, time: u32, place: usize, link: &FailedLink) -> Option<NewlyMade> {
        // [human lane] Made on the step itself: not by a lane beside it only.
        if self.lane_made.iter().any(|lane| lane.same(link)) {
            self.lane_made.retain(|lane| !lane.same(link));
            self.made_walks_cache = None;
            log::info!("dead links: {} made from a lane beside it, crossed by player {place} at {time} ms: no bot keeps it shut", ends(link));
        }
        // [NV3] A link the client makes leaves the map's list, and counts nothing carried in this match.
        if let Some(carry) = &mut self.carry {
            carry.known.retain(|known| !known.link.same(link));
            if carry.map.lock().unwrap_or_else(PoisonError::into_inner).made(link) {
                log::info!("{}: dead link made at {time} ms by player {place}: {} leaves the map's list", carry.label, ends(link));
            }
        }
        let Some(pos) = self.links.iter().position(|known| known.link.same(link)) else {
            self.record_made(time, place, *link, true);
            return None;
        };
        let known = self.links.remove(pos);
        let was_shut = known.state.shut_since();
        let (made, failed_by, root) = (known.link, known.by, known.sibling_of.unwrap_or(known.link));
        self.record_made(time, place, made, false);
        #[cfg(test)]
        tally::count(if was_shut.is_some() { tally::OPENED } else { tally::MADE });
        // [ledge siblings] A body up one link of a ledge is the client making that ledge: the links shut with it are opened
        // and moved to `made_first` too.
        let mut ledge_opened = Vec::new();
        let mut i = 0;
        while i < self.links.len() {
            let other = &self.links[i];
            let of_ledge = other.link.same(&root) || other.sibling_of.is_some_and(|of| of.same(&root));
            if of_ledge && !other.link.same(&made) && other.state.shut_since().is_some() {
                ledge_opened.push(self.links.remove(i).link);
            } else {
                i += 1;
            }
        }
        for &opened in &ledge_opened {
            self.record_made(time, place, opened, false);
        }
        Some(NewlyMade { link: made, failed_by, was_shut, ledge_opened })
    }

    /// [held link] The worlds of the match's living human bodies (`seen`: place, its life's spawn time, the world's time, its feet
    /// then, the world's own): the way between two worlds of one life ([`HUMAN_WAY_MS`] apart at most, at most
    /// [`HUMAN_WAY_SPEED`]) is kept ([`HUMAN_WAYS_MAX`]); a walk the match failed or shut that it crosses ([`human_crossed`]) is
    /// made for the match, as a bot's body across it makes it ([`Self::made`]), and a walk it crossed is never shut later
    /// ([`Self::learn`]): a walk humans take is never kept shut, and the bots take it again. Gives the links made, with the place
    /// that made each, for the log.
    pub(super) fn humans_seen(&mut self, seen: &[(usize, u32, u32, Vec3)]) -> Vec<(usize, NewlyMade)> {
        let mut made = Vec::new();
        for &(place, life, at, feet) in seen {
            let before = match self.humans.iter_mut().find(|h| h.0 == place) {
                Some(h) if h.1 == life && h.2 == at => continue,
                Some(h) => {
                    let before = (h.1 == life && at > h.2 && at - h.2 <= HUMAN_WAY_MS).then_some((h.2, h.3));
                    *h = (place, life, at, feet);
                    before
                }
                None => {
                    self.humans.push((place, life, at, feet));
                    None
                }
            };
            let Some((then, before)) = before else {
                continue;
            };
            if before.distance_xz(feet) * 1_000.0 > HUMAN_WAY_SPEED * (at - then) as f32 {
                continue;
            }
            if self.human_ways.len() >= HUMAN_WAYS_MAX {
                self.human_ways.pop_front();
            }
            self.human_ways.push_back((before, feet));
            let crossed: Vec<(FailedLink, bool)> = self
                .links
                .iter()
                .filter(|known| known.link.kind == FailedKind::Walk)
                .filter(|known| human_crossed(known.link.take_off, known.link.landing, before, feet))
                .map(|known| {
                    let on_step = human_crossed_within(known.link.take_off, known.link.landing, before, feet, HUMAN_ON_STEP_M);
                    (known.link, on_step)
                })
                .collect();
            // [human lane] A walk made from a lane beside it before, now crossed on the step itself.
            let on_step_now: Vec<FailedLink> = self
                .lane_made
                .iter()
                .filter(|lane| human_crossed_within(lane.take_off, lane.landing, before, feet, HUMAN_ON_STEP_M))
                .copied()
                .collect();
            for lifted in &on_step_now {
                self.lane_made.retain(|lane| !lane.same(lifted));
                self.made_walks_cache = None;
                log::info!("dead links: {} made from a lane beside it, crossed on the step by human player {place} at {at} ms: no bot keeps it shut", ends(lifted));
            }
            for (link, on_step) in crossed {
                let newly = self.made(at, place, &link);
                if !on_step {
                    self.lane_made.push(link);
                    self.made_walks_cache = None;
                }
                if let Some(newly) = newly {
                    made.push((place, newly));
                }
            }
        }
        made
    }

    /// [ledge siblings] `of` was just shut for the match at `time` ([`Self::learn`]): its ledge's parallel links on `grid`
    /// ([`ledge_siblings`]) are shut with it, each marked with `of`, and returned for the log. A sibling made
    /// (`unstick.link_made`) stays open, one shut already stays as it is; past [`DEAD_LINKS_MAX`] a new one is not kept.
    pub(super) fn shut_siblings(&mut self, time: u32, of: &FailedLink, grid: &WalkGrid) -> Vec<FailedLink> {
        let mut shut = Vec::new();
        for sibling in ledge_siblings(grid, of) {
            match self.links.iter().position(|known| known.link.same(&sibling)) {
                Some(i) if !matches!(self.links[i].state, LinkState::Shut { .. }) => {
                    self.links[i].state = LinkState::Shut { at: time };
                    self.links[i].last_at = time;
                    self.links[i].sibling_of = Some(*of);
                }
                Some(_) => continue,
                None if self.made_first.iter().any(|(made, _, _)| made.same(&sibling)) => continue,
                None if self.make_room(time, &sibling, "sibling") => {
                    self.links.push(Link {
                        link: sibling,
                        by: Vec::new(),
                        known_from: None,
                        last_at: time,
                        state: LinkState::Shut { at: time },
                        sibling_of: Some(*of),
                    });
                }
                None => break,
            }
            #[cfg(test)]
            tally::count(tally::SIBLINGS);
            shut.push(sibling);
        }
        shut
    }

    /// The landings of the links shut for the match, for every search of a bot ([`super::stuck::Stuck::share_dead`]).
    pub(super) fn shut(&self) -> Vec<Shut> {
        self.links
            .iter()
            .filter(|link| link.state.shut_since().is_some())
            .filter_map(|link| Some(Shut::for_match(link.link.kind.landing_shut()?, link.link.landing)))
            .collect()
    }

    /// The landings of once-failed (`LinkState::Failing`) links for this match: `(x, y, z)`, used as a soft
    /// additive penalty in `LinkBias` so bots prefer clean detours before a second failure shuts the link.
    pub(super) fn failing_landings(&self) -> Vec<(f32, f32, f32)> {
        self.links
            .iter()
            .filter(|link| link.state == LinkState::Failing)
            .map(|link| {
                let p = link.link.landing;
                (p.x, p.y, p.z)
            })
            .collect()
    }

    /// [held fail-fast] The steps of the walks shut for the match, one way, on `grid`: each walk link's take-off floor to its landing
    /// floor (a walk link's ends are its floors' places, `FailedLink`). Every search of a bot keeps off them (`Stuck::share_dead_walks`).
    pub(super) fn shut_walks(&self, grid: &WalkGrid) -> Vec<(NodeId, NodeId)> {
        self.links
            .iter()
            .filter(|link| link.link.kind == FailedKind::Walk && matches!(link.state, LinkState::Shut { .. }))
            .filter_map(|link| Some((grid.locate(link.link.take_off, 0.05)?, grid.locate(link.link.landing, 0.05)?)))
            .collect()
    }

    /// [held link] The walks a world showed a body across (`made_first`, a bot's or a human's), as steps on `grid`: never shut to a
    /// bot by its own give-ups (`Stuck::share_made_walks`). [human lane] Not those a human way made from a lane beside them only
    /// (`lane_made`): a human walking past a post 0.25 m off the step into it, the next lattice line, is no proof the step itself
    /// is walked, and lifting every bot's own shut of it put the bots there back on the 10 s give-up loop. Kept until `made_first`
    /// or `lane_made` changes (the commander asks every poll).
    pub(super) fn made_walks(&mut self, grid: &WalkGrid) -> Vec<(NodeId, NodeId)> {
        if let Some(cached) = &self.made_walks_cache {
            return cached.clone();
        }
        let walks: Vec<(NodeId, NodeId)> = self
            .made_first
            .iter()
            .filter(|(made, _, _)| made.kind == FailedKind::Walk && !self.lane_made.iter().any(|lane| lane.same(made)))
            .filter_map(|(made, _, _)| Some((grid.locate(made.take_off, 0.05)?, grid.locate(made.landing, 0.05)?)))
            .collect();
        self.made_walks_cache = Some(walks.clone());
        walks
    }

    /// [human lane] Whether a kept human way crossed the walk `link` ([`human_crossed`]): none if none did, else whether one did on
    /// the step itself (within [`HUMAN_ON_STEP_M`] of its middle) rather than from a lane beside it only.
    fn human_way_across(&self, link: &FailedLink) -> Option<bool> {
        let mut across = None;
        for &(before, feet) in &self.human_ways {
            if human_crossed_within(link.take_off, link.landing, before, feet, HUMAN_ON_STEP_M) {
                return Some(true);
            }
            if human_crossed(link.take_off, link.landing, before, feet) {
                across = Some(false);
            }
        }
        across
    }

    /// The links shut for the match, as the log's list: each with when, its kind, its ends and its failures.
    pub(super) fn list(&self) -> String {
        let shut: Vec<String> = self
            .links
            .iter()
            .filter_map(|link| {
                let at = link.state.shut_since()?;
                let (from, to) = (link.link.take_off, link.link.landing);
                let sibling = link.sibling_of.map_or(String::new(), |of| format!(" (ledge of {})", ends(&of)));
                let known = link.known_from.map_or(String::new(), |n| format!(" (known from {n} earlier matches on this map)"));
                Some(format!(
                    "{:?} ({:.1}, {:.1}, {:.1}) -> ({:.1}, {:.1}, {:.1}) shut at {at} ms, failed {} times{known}{sibling}",
                    link.link.kind,
                    from.x,
                    from.y,
                    from.z,
                    to.x,
                    to.y,
                    to.z,
                    link.by.len()
                ))
            })
            .collect();
        let mut stats = Vec::new();
        if self.cap_evictions > 0 || self.cap_drops > 0 {
            stats.push(format!("cap evictions {}, drops {}", self.cap_evictions, self.cap_drops));
        }
        if self.made_first_evictions > 0 {
            stats.push(format!("made_first evictions {}", self.made_first_evictions));
        }
        if stats.is_empty() {
            format!("{} [{}]", shut.len(), shut.join("; "))
        } else {
            format!("{} [{}] ({})", shut.len(), shut.join("; "), stats.join("; "))
        }
    }

    /// How many links are shut for the match.
    #[cfg(test)]
    fn count(&self) -> usize {
        self.links.iter().filter(|link| link.state.shut_since().is_some()).count()
    }

    /// How many stale 1-failure entries were evicted at the cap, and how many new entries were dropped at saturation.
    #[cfg(test)]
    fn cap_stats(&self) -> (u32, u32) {
        (self.cap_evictions, self.cap_drops)
    }

    /// How many oldest `made_first` entries were evicted FIFO at [`MADE_FIRST_MAX`].
    #[cfg(test)]
    fn made_first_evictions(&self) -> u32 {
        self.made_first_evictions
    }
}

/// A link's kind and ends for the log: `Jump (x, y, z) -> (x, y, z)`.
pub(super) fn ends(link: &FailedLink) -> String {
    let (a, b) = (link.take_off, link.landing);
    format!("{:?} ({:.1}, {:.1}, {:.1}) -> ({:.1}, {:.1}, {:.1})", link.kind, a.x, a.y, a.z, b.x, b.y, b.z)
}

/// [held link] Whether a human seen at `before`, then at `feet` (two worlds of one life, [`DeadLinks::humans_seen`]) crossed the
/// walk step `p` -> `q`: heading within [`HUMAN_WAY_COS`] of it, from at most its middle to its landing along it
/// (`stuck::WALK_REACHED_M`), passing its middle within [`HUMAN_WAY_M`] flat at a height (the way's, between its two worlds)
/// within [`HUMAN_WAY_UP_M`] of the middle's. Looser than a bot's own test (`stuck::walk_crossed`): worlds come 0.25-1 s apart, a
/// human walks any line, up stairs and ramps and round curves.
fn human_crossed(p: Vec3, q: Vec3, before: Vec3, feet: Vec3) -> bool {
    human_crossed_within(p, q, before, feet, HUMAN_WAY_M)
}

/// [human lane] [`human_crossed`] with the way passing the step's middle within `within_m` flat.
fn human_crossed_within(p: Vec3, q: Vec3, before: Vec3, feet: Vec3, within_m: f32) -> bool {
    let (sx, sz) = (q.x - p.x, q.z - p.z);
    let step = sx.hypot(sz);
    let (mx, mz) = (feet.x - before.x, feet.z - before.z);
    let way = mx.hypot(mz);
    if step < 1e-3 || way < 1e-3 || (mx * sx + mz * sz) / (step * way) < HUMAN_WAY_COS {
        return false;
    }
    let along = |at: Vec3| ((at.x - p.x) * sx + (at.z - p.z) * sz) / step;
    if along(before) > step * 0.5 || along(feet) < step - super::stuck::WALK_REACHED_M {
        return false;
    }
    let middle = (p + q) * 0.5;
    let t = (((middle.x - before.x) * mx + (middle.z - before.z) * mz) / (way * way)).clamp(0.0, 1.0);
    let at = before + (feet - before) * t;
    at.distance_xz(middle) <= within_m && (at.y - middle.y).abs() <= HUMAN_WAY_UP_M
}

/// [ledge siblings] The grid's links parallel to `link` off the same ledge, nearest take-off first, at most [`SIBLINGS_MAX`]:
/// - `link` is the grid's: the nearest link of `grid` [`FailedLink::same`] as it gives its kind (Jump, GapJump, Drop or
///   GapDrop) and its two floors; with none, no siblings;
/// - the take-off edge: the floors joined to its take-off floor by walk links, within [`TAKE_OFF_UP_M`] up or down and
///   [`SIBLING_REACH_M`] across of the take-off, each with a sibling link (a run of the ledge's links, not the floor beyond);
///   [held link] a walk ([`FailedKind::Walk`]) has no siblings;
/// - a sibling: of that kind, its rise within [`TAKE_OFF_UP_M`] of `link`'s, its way across within [`SIBLING_ACROSS_COS`] of
///   `link`'s and its length across within [`SIBLING_LENGTH_M`], its landing on the landing's floor strip (the floors joined to the landing floor by walk links within
///   [`TAKE_OFF_UP_M`] up or down and [`SIBLING_REACH_M`] across), and none [`FailedLink::same`] as `link` or as a sibling kept
///   before it.
pub(super) fn ledge_siblings(grid: &WalkGrid, link: &FailedLink) -> Vec<FailedLink> {
    // [held link] A walk has none: the steps a held body pushes across are each told (`drive::crossing_steps`), and a fan round
    // the told one took in steps at right angles to the body's way (along the face that held it).
    if link.kind == FailedKind::Walk {
        return Vec::new();
    }
    let wanted = |kind: LinkKind| match link.kind {
        FailedKind::Jump => matches!(kind, LinkKind::Jump | LinkKind::GapJump),
        FailedKind::Drop => matches!(kind, LinkKind::Drop | LinkKind::GapDrop),
        FailedKind::Walk => kind == LinkKind::Walk,
    };
    let at_link = |a: NodeId, b: NodeId| FailedLink { kind: link.kind, take_off: grid.position(a), landing: grid.position(b) };
    let off_by = |a: NodeId, b: NodeId| grid.position(a).distance_xz(link.take_off) + grid.position(b).distance_xz(link.landing);
    let t = link.take_off;
    let Some((from, to, kind)) = grid
        .floors_in([t.x - TAKE_OFF_M, t.z - TAKE_OFF_M, t.x + TAKE_OFF_M, t.z + TAKE_OFF_M])
        .flat_map(|a| grid.links(a).filter(|&(_, k)| wanted(k)).map(move |(b, k)| (a, b, k)))
        .filter(|&(a, b, _)| link.same(&at_link(a, b)))
        .min_by(|&(a, b, _), &(c, d, _)| off_by(a, b).total_cmp(&off_by(c, d)))
    else {
        return Vec::new();
    };
    let (top, bottom) = (grid.position(from), grid.position(to));
    let rise = bottom.y - top.y;
    let across = |p: Vec3, q: Vec3| {
        let (x, z) = (q.x - p.x, q.z - p.z);
        let len = (x * x + z * z).sqrt();
        (len > 0.0).then(|| (x / len, z / len, len))
    };
    let Some(way) = across(top, bottom) else {
        return Vec::new();
    };
    // The floors joined to `start` by walk links near `at`'s height and across, each `open`.
    let strip = |start: NodeId, at: Vec3, open: &dyn Fn(NodeId) -> bool| {
        let mut seen = vec![start];
        let mut i = 0;
        while i < seen.len() {
            let n = seen[i];
            i += 1;
            for (m, k) in grid.links(n) {
                let p = grid.position(m);
                if k == LinkKind::Walk
                    && p.distance_xz(at) <= SIBLING_REACH_M
                    && (p.y - at.y).abs() < TAKE_OFF_UP_M
                    && !seen.contains(&m)
                    && open(m)
                {
                    seen.push(m);
                }
            }
        }
        seen
    };
    let landings = strip(to, bottom, &|_| true);
    let parallel = |a: NodeId, b: NodeId, k: LinkKind| {
        let (p, q) = (grid.position(a), grid.position(b));
        k == kind
            && ((q.y - p.y) - rise).abs() < TAKE_OFF_UP_M
            && across(p, q).is_some_and(|(x, z, len)| x * way.0 + z * way.1 >= SIBLING_ACROSS_COS && (len - way.2).abs() <= SIBLING_LENGTH_M)
            && landings.contains(&b)
    };
    let edge = strip(from, top, &|a| grid.links(a).any(|(b, k)| parallel(a, b, k)));
    let mut found: Vec<FailedLink> = edge
        .iter()
        .flat_map(|&a| grid.links(a).filter(move |&(b, k)| parallel(a, b, k)).map(move |(b, _)| at_link(a, b)))
        .collect();
    found.sort_by(|x, y| x.take_off.distance_xz(top).total_cmp(&y.take_off.distance_xz(top)));
    let mut kept: Vec<FailedLink> = Vec::new();
    for sibling in found {
        if kept.len() == SIBLINGS_MAX {
            break;
        }
        if !link.same(&sibling) && !kept.iter().any(|k| k.same(&sibling)) {
            kept.push(sibling);
        }
    }
    kept
}

/// The bench's counts: the failed links told to the match, the links shut for it, and (`unstick.link_made`) the failing
/// links a world showed made, and the shut ones opened so.
#[cfg(test)]
pub(super) mod tally {
    use std::sync::atomic::{AtomicU64, Ordering};

    pub(super) const TOLD: usize = 0;
    pub(super) const SHUT: usize = 1;
    pub(super) const MADE: usize = 2;
    pub(super) const OPENED: usize = 3;
    /// [jump loop] A last resort that kept a dead link shut for a body whose motor gave the jump up (`Stuck::last_resort`).
    pub(crate) const KEPT_SPENT: usize = 4;
    /// [jump loop v2] A no-way taken as proof with a dead link shut over a jump the body's motor gave up (`Stuck::no_way_is_proof`).
    pub(crate) const PROOF_SPENT: usize = 5;
    /// [ledge siblings] A parallel link shut with a link shut for the match (`DeadLinks::shut_siblings`).
    pub(super) const SIBLINGS: usize = 6;
    /// [held link] An entry evicted at the list's cap ([`super::DEAD_LINKS_MAX`], [`super::DEAD_WALKS_MAX`]).
    pub(super) const CAP_EVICTIONS: usize = 7;
    /// [held link] A failure dropped at the full list.
    pub(super) const CAP_DROPS: usize = 8;

    static COUNTS: [AtomicU64; 9] = [const { AtomicU64::new(0) }; 9];

    pub(crate) fn count(kind: usize) {
        COUNTS[kind].fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn counts() -> [u64; 9] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drop(take_off: Vec3, landing: Vec3) -> FailedLink {
        FailedLink { kind: FailedKind::Drop, take_off, landing }
    }

    /// The owner's worst link (Vector Laboratory's spawn platform, (81.8, 25.2, -30.8) -> (80.8, 20.8, -30.8)): the first
    /// failure shuts nothing for the match, the second (another bot, the take-off 0.4 m off, the landing 0.2 m off) shuts it
    /// for all; a third adds a failure and shuts nothing new. Another top's drop to the same ground is another link, a
    /// jump to the same landing too.
    #[test]
    fn a_link_failed_twice_is_shut_for_the_match() {
        let tuning = DeadLinksTuning::default();
        let mut links = DeadLinks::default();
        let top = Vec3::new(81.8, 25.2, -30.8);
        let ground = Vec3::new(80.8, 20.8, -30.8);
        assert!(links.learn(1_000, 3, &[drop(top, ground)], &tuning).is_empty());
        assert!(links.shut().is_empty());
        let dead = links.learn(
            50_000,
            5,
            &[drop(top + Vec3::new(0.4, 0.0, 0.0), ground + Vec3::new(0.0, 0.0, 0.2))],
            &tuning,
        );
        assert_eq!(dead, vec![NewlyDead { link: drop(top, ground), by: vec![3, 5] }]);
        assert_eq!(links.shut(), vec![Shut::for_match(ShutKind::Drop, ground)]);
        assert!(links.learn(90_000, 7, &[drop(top, ground)], &tuning).is_empty());
        assert_eq!(links.count(), 1);
        assert!(links.list().starts_with("1 [Drop (81.8, 25.2, -30.8) -> (80.8, 20.8, -30.8) shut at 50000 ms, failed 3 times"));
        // Another top over the same ground, and a jump to that landing: other links, one failure each.
        assert!(links.learn(91_000, 7, &[drop(Vec3::new(78.0, 25.2, -30.8), ground)], &tuning).is_empty());
        let jump = FailedLink { kind: FailedKind::Jump, take_off: top, landing: ground };
        assert!(links.learn(92_000, 7, &[jump], &tuning).is_empty());
        assert_eq!(links.count(), 1);
    }

    /// [NV3] Two matches on one map ([`Tactics::of`] on one base, as the map store gives them): the first match's dead link is on
    /// the map's list at the second's start; there nothing is shut before a failure and the link adds no cost to a search, and
    /// its first failure shuts it, written in the list with its earlier match. A link failed once in the first match, a link
    /// another match never killed, still needs two failures. A new base (a new map file) starts with none.
    #[test]
    fn a_link_dead_in_an_earlier_match_is_shut_at_its_first_failure() {
        use crate::v026g::bots::tactics::{Tactics, TacticsBase, tests::field_with};
        use survarium::v026g::maps::Sides;
        let tuning = DeadLinksTuning::default();
        let base = Arc::new(TacticsBase::build(field_with(|_| {}), 1.0));
        let jump = |take_off: Vec3, landing: Vec3| FailedLink { kind: FailedKind::Jump, take_off, landing };
        let link = jump(Vec3::new(80.8, 20.8, -30.8), Vec3::new(81.8, 22.0, -30.8));
        let once = jump(Vec3::new(10.0, 2.0, 1.0), Vec3::new(10.0, 3.0, 0.0));
        let down = drop(Vec3::new(30.0, 5.0, 0.0), Vec3::new(30.0, 2.0, 1.0));
        let mut first = DeadLinks::default();
        assert_eq!(first.attach_map(Tactics::of(base.clone(), Sides::Teams).dead_links_known(), "map 1 (Test)".into()), 0);
        first.learn(1_000, 3, &[link, once, down], &tuning);
        assert_eq!(first.learn(2_000, 4, &[link, down], &tuning).len(), 2);
        assert_eq!(base_known(&Tactics::of(base.clone(), Sides::Teams)), vec![KnownDead { link, matches: 1 }], "only jumps go on the list");

        let mut second = DeadLinks::default();
        assert_eq!(second.attach_map(Tactics::of(base.clone(), Sides::Teams).dead_links_known(), "map 1 (Test)".into()), 1);
        assert!(second.shut().is_empty() && second.failing_landings().is_empty(), "nothing before a failure here");
        let dead = second.learn(5_000, 7, &[link], &tuning);
        assert_eq!(dead, vec![NewlyDead { link, by: vec![7] }], "its first failure here shuts it");
        assert_eq!(second.shut(), vec![Shut::for_match(ShutKind::Jump, link.landing)]);
        assert!(
            second.list().starts_with("1 [Jump (80.8, 20.8, -30.8) -> (81.8, 22.0, -30.8) shut at 5000 ms, failed 1 times (known from 1 earlier matches on this map)"),
            "{}",
            second.list()
        );
        assert!(second.learn(6_000, 7, &[once], &tuning).is_empty(), "failed once before, never dead: two failures here");
        assert!(second.learn(6_500, 7, &[down], &tuning).is_empty(), "a drop is not carried: two failures here");
        assert_eq!(base_known(&Tactics::of(base.clone(), Sides::Teams)), vec![KnownDead { link, matches: 2 }]);

        // With `after` 3 the carried failure is one: two failures here; with `after` 1 the first failure shut it anyway.
        let mut third = DeadLinks::default();
        third.attach_map(Tactics::of(base.clone(), Sides::Teams).dead_links_known(), String::new());
        let three = DeadLinksTuning { after: 3 };
        assert!(third.learn(7_000, 2, &[link], &three).is_empty());
        assert_eq!(third.learn(8_000, 5, &[link], &three).len(), 1);
        let mut fourth = DeadLinks::default();
        fourth.attach_map(Tactics::of(base.clone(), Sides::Teams).dead_links_known(), String::new());
        assert_eq!(fourth.learn(9_000, 2, &[once], &DeadLinksTuning { after: 1 }).len(), 1);

        let fresh = Arc::new(TacticsBase::build(field_with(|_| {}), 1.0));
        assert_eq!(DeadLinks::default().attach_map(Tactics::of(fresh, Sides::Teams).dead_links_known(), String::new()), 0, "another base: none");
    }

    /// The map's list as a match on `tactics` would take it.
    fn base_known(tactics: &crate::v026g::bots::tactics::Tactics) -> Vec<KnownDead> {
        tactics.dead_links_known().lock().unwrap().known().to_vec()
    }

    /// [NV3] A link a world shows a body up leaves the map's list: shut in one match and made later in it, or made in the next
    /// match before any failure; a match after that counts no carried failure for it. Without the map's list (no
    /// [`DeadLinks::attach_map`]) a match learns as before.
    #[test]
    fn a_made_link_leaves_the_maps_list() {
        let tuning = DeadLinksTuning::default();
        let map = MapList::default();
        let jump = |take_off: Vec3, landing: Vec3| FailedLink { kind: FailedKind::Jump, take_off, landing };
        let (a, b) = (jump(Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 1.2, 0.0)), jump(Vec3::new(20.0, 0.0, 0.0), Vec3::new(21.0, 1.2, 0.0)));
        let mut first = DeadLinks::default();
        first.attach_map(map.clone(), String::new());
        assert_eq!(first.learn(1_000, 1, &[a, b, a, b], &tuning).len(), 2);
        assert!(first.made(2_000, 2, &a).is_some(), "shut, then made in the same match");
        assert_eq!(map.lock().unwrap().known(), &[KnownDead { link: b, matches: 1 }]);

        let mut second = DeadLinks::default();
        assert_eq!(second.attach_map(map.clone(), String::new()), 1);
        assert!(second.made(3_000, 4, &b).is_none(), "made before any failure here");
        assert!(map.lock().unwrap().known().is_empty());
        assert!(second.learn(4_000, 4, &[b], &tuning).is_empty());

        let mut third = DeadLinks::default();
        assert_eq!(third.attach_map(map, String::new()), 0);
        assert!(third.learn(5_000, 1, &[a], &tuning).is_empty(), "made: off the list, two failures again");
        let mut alone = DeadLinks::default();
        assert!(alone.learn(6_000, 1, &[a], &tuning).is_empty());
        assert_eq!(alone.learn(7_000, 2, &[a], &tuning).len(), 1);
        assert!(!alone.list().contains("known from"), "{}", alone.list());
    }

    /// [NV3] The map's list keeps the links shut by their own failures, not their ledge siblings (they die with them again), and
    /// at most [`MAP_DEAD_LINKS_MAX`]: past it the one dead longest ago leaves; a link dying again moves to the newest end.
    #[test]
    fn the_maps_list_keeps_own_deaths_and_is_bounded() {
        let grid = two_decks();
        let tuning = DeadLinksTuning::default();
        let map = MapList::default();
        let link = jump_near(&grid, Vec3::new(9.9, 0.0, 5.0));
        let mut ledge = DeadLinks::default();
        ledge.attach_map(map.clone(), String::new());
        ledge.learn(1_000, 3, &[link, link], &tuning);
        assert!(!ledge.shut_siblings(1_000, &link, &grid).is_empty());
        assert_eq!(map.lock().unwrap().known(), &[KnownDead { link, matches: 1 }], "siblings are not the map's");

        let at = |i: usize| FailedLink { kind: FailedKind::Jump, take_off: Vec3::new(i as f32 * 3.0, 50.0, 0.0), landing: Vec3::new(i as f32 * 3.0, 51.0, 1.0) };
        let mut many = DeadLinks::default();
        many.attach_map(map.clone(), String::new());
        for i in 0..MAP_DEAD_LINKS_MAX {
            many.learn(2_000 + i as u32, 1, &[at(i), at(i)], &tuning);
        }
        let known = map.lock().unwrap().known().to_vec();
        assert_eq!(known.len(), MAP_DEAD_LINKS_MAX);
        assert!(!known.iter().any(|k| k.link.same(&link)), "the oldest left");
        assert!(known.last().is_some_and(|k| k.link.same(&at(MAP_DEAD_LINKS_MAX - 1))));
        assert_eq!(map.lock().unwrap().evictions, 1);
    }

    /// The same bot failing a link twice (its own shut ended, it took it again) shuts it too: any bot, twice.
    #[test]
    fn one_bot_twice_is_twice() {
        let tuning = DeadLinksTuning::default();
        let mut links = DeadLinks::default();
        let link = drop(Vec3::new(0.0, 5.0, 0.0), Vec3::new(1.0, 2.0, 0.0));
        assert!(links.learn(1_000, 2, &[link], &tuning).is_empty());
        assert_eq!(links.learn(47_000, 2, &[link], &tuning).len(), 1);
    }

    /// [unstick.link_made] A shut link a world showed a body up is opened for the match and never shut again by later
    /// failures; a failing one made is never shut; one never failed, or made already, gives nothing.
    #[test]
    fn a_link_a_world_showed_made_is_never_dead() {
        let tuning = DeadLinksTuning::default();
        let mut links = DeadLinks::default();
        let jump = |take_off: Vec3, landing: Vec3| FailedLink { kind: FailedKind::Jump, take_off, landing };
        let (top, ground) = (Vec3::new(10.0, 1.2, 0.0), Vec3::new(9.0, 0.0, 0.0));
        let link = jump(ground, top);
        links.learn(1_000, 3, &[link], &tuning);
        assert_eq!(links.learn(2_000, 4, &[link], &tuning).len(), 1);
        assert_eq!(links.count(), 1);
        let made = links.made(3_000, 5, &jump(ground + Vec3::new(0.3, 0.0, 0.0), top)).expect("made");
        assert_eq!(made, NewlyMade { link, failed_by: vec![3, 4], was_shut: Some(2_000), ledge_opened: Vec::new() });
        assert_eq!((links.count(), links.shut()), (0, Vec::new()), "opened");
        assert!(links.learn(4_000, 6, &[link, link], &tuning).is_empty(), "never shut again");
        assert_eq!(links.count(), 0);
        assert!(links.made(5_000, 6, &link).is_none(), "made already");
        // Failing once, then made: never shut.
        let other = jump(Vec3::new(0.0, 0.0, 20.0), Vec3::new(0.0, 1.0, 21.0));
        links.learn(6_000, 2, &[other], &tuning);
        assert_eq!(links.made(7_000, 2, &other).map(|m| m.was_shut), Some(None));
        assert!(links.learn(8_000, 3, &[other], &tuning).is_empty());
        // Made before any failure: nothing to log, and its later failures never shut it.
        let first = jump(Vec3::new(40.0, 0.0, 0.0), Vec3::new(41.0, 1.0, 0.0));
        assert!(links.made(9_000, 1, &first).is_none());
        assert!(links.learn(10_000, 2, &[first], &tuning).is_empty());
        assert!(links.learn(11_000, 3, &[first], &tuning).is_empty(), "made first: never shut");
        assert!(links.made(12_000, 4, &first).is_none(), "made already");
        assert_eq!(links.count(), 0);
    }

    /// A ground at 0 (x 0-10, z 0-20), deck A 1.0 m up beside it (x 10-20, z 0-10), deck B 1.6 m up (x 10-20, z 10-20): the
    /// ground's edge at x 10 holds a run of parallel jumps up to A, and others up to B.
    fn two_decks() -> WalkGrid {
        use crate::v026g::bots::body::tests::floor;
        let mut tris = floor(0.0, 0.0, 10.0, 20.0, 0.0).to_vec();
        tris.extend(floor(10.0, 0.0, 20.0, 10.0, 1.0));
        tris.extend(floor(10.0, 10.0, 20.0, 20.0, 1.6));
        WalkGrid::build(&tris, [0.0, 0.0, 20.0, 20.0], 0.25, mapdata::Body::client())
    }

    /// The grid's jump up to deck A nearest `at` (a plain Jump or the rim jumps' flown GapJump, both `FailedKind::Jump`), as a failed link.
    fn jump_near(grid: &WalkGrid, at: Vec3) -> FailedLink {
        grid.floors_in([at.x - 1.0, at.z - 1.0, at.x + 1.0, at.z + 1.0])
            .flat_map(|a| grid.links(a).map(move |(b, k)| (a, b, k)))
            .filter(|&(a, b, k)| matches!(k, LinkKind::Jump | LinkKind::GapJump) && (grid.position(b).y - grid.position(a).y - 1.0).abs() < 0.1)
            .map(|(a, b, _)| FailedLink { kind: FailedKind::Jump, take_off: grid.position(a), landing: grid.position(b) })
            .min_by(|x, y| x.take_off.distance_xz(at).total_cmp(&y.take_off.distance_xz(at)))
            .expect("a jump up to deck A")
    }

    /// [ledge siblings] A jump of the ground's edge up to deck A has the edge's parallel jumps as siblings: the same rise, the
    /// same way across, within the reach, each another link; the jumps up to deck B (another rise and floor) are none.
    #[test]
    fn a_ledge_has_its_parallel_links_as_siblings() {
        let grid = two_decks();
        // The jump straight across the edge (the rim jumps' flown presses leave it at many ways and lengths: a slanted one has
        // fewer parallels).
        let link = grid
            .floors_in([8.9, 4.0, 10.9, 6.0])
            .flat_map(|a| grid.links(a).map(move |(b, k)| (a, b, k)))
            .filter(|&(a, b, k)| {
                let (p, q) = (grid.position(a), grid.position(b));
                matches!(k, LinkKind::Jump | LinkKind::GapJump) && (q.y - p.y - 1.0).abs() < 0.1 && (q.z - p.z).abs() < 0.01
            })
            .map(|(a, b, _)| FailedLink { kind: FailedKind::Jump, take_off: grid.position(a), landing: grid.position(b) })
            .min_by(|x, y| x.take_off.distance_xz(Vec3::new(9.9, 0.0, 5.0)).total_cmp(&y.take_off.distance_xz(Vec3::new(9.9, 0.0, 5.0))))
            .expect("a jump straight up to deck A");
        let siblings = ledge_siblings(&grid, &link);
        assert!(siblings.len() >= 6, "the edge's run: {siblings:?}");
        assert!(siblings.len() <= SIBLINGS_MAX);
        for s in &siblings {
            assert!(!s.same(&link), "another link: {s:?}");
            assert!(((s.landing.y - s.take_off.y) - (link.landing.y - link.take_off.y)).abs() < TAKE_OFF_UP_M, "{s:?}");
            assert!(s.take_off.distance_xz(link.take_off) <= SIBLING_REACH_M + 0.01, "{s:?}");
            assert!(s.landing.z < 10.0 && (s.landing.y - 1.0).abs() < 0.1, "deck A only: {s:?}");
            assert!(s.landing.x > s.take_off.x, "the same way across: {s:?}");
        }
        for (i, a) in siblings.iter().enumerate() {
            assert!(!siblings[i + 1..].iter().any(|b| b.same(a)), "each once: {a:?}");
        }
        // A link the grid does not have (no jump there): no siblings.
        let none = FailedLink { kind: FailedKind::Jump, take_off: Vec3::new(3.0, 0.0, 3.0), landing: Vec3::new(4.0, 1.0, 3.0) };
        assert!(ledge_siblings(&grid, &none).is_empty());
        // A drop is not a jump's sibling.
        assert!(ledge_siblings(&grid, &FailedLink { kind: FailedKind::Drop, ..link }).is_empty());
        // Every sibling is as long across as the link (a ledge's jumps side by side).
        let len = |l: &FailedLink| l.take_off.distance_xz(l.landing);
        assert!(siblings.iter().all(|s| (len(s) - len(&link)).abs() <= SIBLING_LENGTH_M), "{siblings:?}");
    }

    /// [ledge siblings] A gap jump's siblings are its gap's jumps as long across ([`SIBLING_LENGTH_M`]): its gap's longer and shorter
    /// jumps from the same edge are other crossings (#2847's bench, Batteries map 3). A floor across a 1.5 m gap at the same height.
    #[test]
    fn a_gap_links_siblings_are_as_long() {
        use crate::v026g::bots::body::tests::floor;
        let mut tris = floor(0.0, 0.0, 10.0, 10.0, 0.0).to_vec();
        tris.extend(floor(11.5, 0.0, 20.0, 10.0, 0.0));
        let grid = WalkGrid::build(&tris, [0.0, 0.0, 20.0, 10.0], 0.25, mapdata::Body::client());
        let gap = grid
            .floors_in([9.0, 4.0, 10.0, 6.0])
            .flat_map(|a| grid.links(a).map(move |(b, k)| (a, b, k)))
            .find(|&(_, _, k)| k == LinkKind::GapJump);
        let (a, b, _) = gap.expect("a gap jump across the 1.5 m gap");
        let link = FailedLink { kind: FailedKind::Jump, take_off: grid.position(a), landing: grid.position(b) };
        let len = |l: &FailedLink| l.take_off.distance_xz(l.landing);
        let longer = grid
            .links(a)
            .filter(|&(_, k)| k == LinkKind::GapJump)
            .any(|(c, _)| (grid.position(c).distance_xz(grid.position(a)) - len(&link)).abs() > SIBLING_LENGTH_M);
        assert!(longer, "the gap's edge has jumps of other lengths");
        let siblings = ledge_siblings(&grid, &link);
        assert!(siblings.iter().all(|s| (len(s) - len(&link)).abs() <= SIBLING_LENGTH_M), "{siblings:?}");
    }

    /// [keep off] One bot's word shuts its link for every bot, and no other: the ledge's parallel links and the map's list wait for the
    /// second bot's failure. A link made before is not shut at a word.
    #[test]
    fn a_word_shuts_one_link_and_the_second_failure_its_ledge() {
        let grid = two_decks();
        let tuning = DeadLinksTuning::default();
        let (mut links, map) = (DeadLinks::default(), MapList::default());
        links.attach_map(map.clone(), "map a".into());
        let link = jump_near(&grid, Vec3::new(9.9, 0.0, 5.0));
        assert!(links.at_word(500, &[link]).is_empty(), "a word on a link nobody failed");
        assert!(links.learn(1_000, 3, &[link], &tuning).is_empty());
        assert_eq!(links.at_word(1_000, &[link]), [NewlyDead { link, by: vec![3] }]);
        assert_eq!(links.shut().len(), 1, "the link alone");
        assert!(links.at_word(1_500, &[link]).is_empty(), "shut once");
        assert!(map.lock().unwrap().known().is_empty(), "not for later matches");
        assert_eq!(links.learn(2_000, 4, &[link], &tuning).len(), 1, "the second failure is told");
        let siblings = links.shut_siblings(2_000, &link, &grid);
        assert!(!siblings.is_empty());
        assert_eq!(links.shut().len(), 1 + siblings.len());
        assert!(links.list().contains("shut at 1000 ms, failed 2 times"), "{}", links.list());
        assert_eq!(map.lock().unwrap().known().len(), 1);
        // Made: open, for good.
        links.made(3_000, 5, &link);
        links.learn(4_000, 3, &[link], &tuning);
        assert!(links.at_word(4_000, &[link]).is_empty() && links.shut().is_empty(), "{}", links.list());
    }

    /// [ledge siblings] A link shut for the match shuts its siblings, each marked with it in the list; a world showing a body
    /// up one of them opens the whole ledge, the link that shut them too.
    #[test]
    fn a_shut_link_takes_its_ledge_and_a_made_sibling_opens_it() {
        let grid = two_decks();
        let tuning = DeadLinksTuning::default();
        let mut links = DeadLinks::default();
        let link = jump_near(&grid, Vec3::new(9.9, 0.0, 5.0));
        links.learn(1_000, 3, &[link], &tuning);
        let dead = links.learn(2_000, 4, &[link], &tuning);
        assert_eq!(dead.len(), 1);
        let before = tally::counts()[tally::SIBLINGS];
        let siblings = links.shut_siblings(2_000, &link, &grid);
        assert_eq!(siblings, ledge_siblings(&grid, &link));
        assert!(tally::counts()[tally::SIBLINGS] - before >= siblings.len() as u64);
        assert_eq!(links.count(), 1 + siblings.len());
        assert_eq!(links.shut().len(), 1 + siblings.len());
        assert!(links.list().contains(&format!(" (ledge of {})", ends(&link))), "{}", links.list());
        // Shutting it again shuts nothing new.
        assert!(links.shut_siblings(2_500, &link, &grid).is_empty());
        // A sibling's own failures shut nothing new.
        assert!(links.learn(3_000, 5, &[siblings[0], siblings[0]], &tuning).is_empty());
        let made = links.made(4_000, 6, &siblings[0]).expect("made");
        assert_eq!(made.was_shut, Some(2_000));
        assert_eq!(made.ledge_opened.len(), siblings.len(), "the link that shut it and the other siblings");
        assert!(made.ledge_opened.iter().any(|l| l.same(&link)));
        assert_eq!(links.count(), 0, "the ledge open");
        assert!(links.learn(5_000, 7, &[link, link], &tuning).is_empty(), "made: never shut again");
    }

    /// [held fail-fast] A walk failed twice is shut for the match as a step one way (`DeadLinks::shut_walks`), never as a landing
    /// (`DeadLinks::shut`: a walk's landing is floor others walk on); a world showing a body past it opens it.
    #[test]
    fn a_dead_walk_is_a_step_shut_one_way() {
        use crate::v026g::bots::body::tests::floor;
        let mut tris = floor(0.0, 0.0, 10.0, 10.0, 0.0).to_vec();
        tris.extend(floor(10.0, 0.0, 20.0, 10.0, 0.3));
        let grid = WalkGrid::build(&tris, [0.0, 0.0, 20.0, 10.0], 0.25, mapdata::Body::client());
        let (a, b) = grid
            .floors_in([9.5, 4.5, 10.0, 5.5])
            .flat_map(|a| grid.links(a).map(move |(b, k)| (a, b, k)))
            .find(|&(a, b, k)| k == LinkKind::Walk && grid.position(b).x > 10.0 && grid.position(a).x < 10.0)
            .map(|(a, b, _)| (a, b))
            .expect("a walk up the step");
        let walk = FailedLink { kind: FailedKind::Walk, take_off: grid.position(a), landing: grid.position(b) };
        let tuning = DeadLinksTuning::default();
        let mut links = DeadLinks::default();
        links.learn(1_000, 3, &[walk], &tuning);
        assert!(links.shut_walks(&grid).is_empty(), "once: not dead");
        assert_eq!(links.learn(2_000, 4, &[walk], &tuning).len(), 1);
        assert_eq!(links.shut_walks(&grid), vec![(a, b)], "its step, one way");
        assert!(links.shut().is_empty(), "no landing shut for a walk");
        assert!(links.list().starts_with("1 [Walk ("), "{}", links.list());
        assert!(links.made(3_000, 5, &walk).is_some());
        assert!(links.shut_walks(&grid).is_empty(), "made: opened");

        // [held link] A walk has no siblings.
        assert!(ledge_siblings(&grid, &walk).is_empty());

        // [held link] One bot's failures of a walk count once: one bot never shuts it for the match; a second bot does.
        let mut one = DeadLinks::default();
        assert!(one.learn(1_000, 3, &[walk, walk], &tuning).is_empty(), "one bot, told twice at once");
        assert!(one.learn(9_000, 3, &[walk], &tuning).is_empty(), "one bot, told again later");
        assert!(one.shut_walks(&grid).is_empty());
        assert_eq!(one.learn(12_000, 4, &[walk], &tuning)[0].by, vec![3, 4], "two bots");

        // [held link] A human's body across a shut walk opens it; one that did not cross it, or whose worlds are of two lives,
        // opens nothing.
        let mut links = DeadLinks::default();
        links.learn(1_000, 3, &[walk], &tuning);
        links.learn(1_000, 4, &[walk], &tuning);
        assert_eq!(links.shut_walks(&grid), vec![(a, b)]);
        let (p, q) = (grid.position(a), grid.position(b));
        let (before, after) = (p - Vec3::new(0.6, 0.0, 0.0), q + Vec3::new(0.6, 0.0, 0.0));
        assert!(links.humans_seen(&[(9, 100, 4_000, before)]).is_empty(), "a first world: nothing to compare");
        assert!(links.humans_seen(&[(9, 100, 5_000, before + Vec3::new(0.0, 0.0, 1.0))]).is_empty(), "no crossing");
        assert!(links.humans_seen(&[(9, 200, 6_000, after)]).is_empty(), "a new life: not a way between two worlds");
        assert!(links.humans_seen(&[(9, 200, 7_000, before)]).is_empty(), "back down: not its way");
        assert!(links.humans_seen(&[(9, 200, 9_000, after)]).is_empty(), "worlds 2 s apart: not a way");
        assert!(links.humans_seen(&[(9, 200, 9_500, before)]).is_empty());
        let made = links.humans_seen(&[(9, 200, 10_500, after + Vec3::new(0.0, 0.0, 0.2))]);
        assert_eq!(made.len(), 1, "up across it, 0.1 m off its middle");
        assert_eq!((made[0].0, made[0].1.was_shut), (9, Some(1_000)));
        assert!(links.shut_walks(&grid).is_empty(), "a walk humans take is not kept shut");
        assert!(links.learn(11_000, 5, &[walk], &tuning).is_empty() && links.learn(11_000, 6, &[walk], &tuning).is_empty(), "made");

        // [held link] A walk a human was seen across before any bot failed it is never shut.
        let mut taught = DeadLinks::default();
        taught.humans_seen(&[(9, 100, 1_000, before)]);
        taught.humans_seen(&[(9, 100, 1_500, after)]);
        taught.learn(2_000, 3, &[walk], &tuning);
        assert!(taught.learn(2_000, 4, &[walk], &tuning).is_empty());
        assert!(taught.shut_walks(&grid).is_empty(), "taught, not cut");
    }

    /// [human lane] A human way 0.25 m beside a walk step (the next lattice line, past a post) keeps the step from being shut for
    /// the match but lifts no bot's own shut of it ([`DeadLinks::made_walks`]); a way on the step itself does, and so does a bot's.
    #[test]
    fn a_human_in_the_lane_beside_a_step_does_not_open_it_for_the_bots() {
        use crate::v026g::bots::body::tests::floor;
        let mut tris = floor(0.0, 0.0, 10.0, 10.0, 0.0).to_vec();
        tris.extend(floor(10.0, 0.0, 20.0, 10.0, 0.3));
        let grid = WalkGrid::build(&tris, [0.0, 0.0, 20.0, 10.0], 0.25, mapdata::Body::client());
        let (a, b) = grid
            .floors_in([9.5, 4.5, 10.0, 5.5])
            .flat_map(|a| grid.links(a).map(move |(b, k)| (a, b, k)))
            .find(|&(a, b, k)| k == LinkKind::Walk && grid.position(b).x > 10.0 && grid.position(a).x < 10.0 && (grid.position(b).z - grid.position(a).z).abs() < 1e-3)
            .map(|(a, b, _)| (a, b))
            .expect("a straight walk up the step");
        let walk = FailedLink { kind: FailedKind::Walk, take_off: grid.position(a), landing: grid.position(b) };
        let tuning = DeadLinksTuning::default();
        let (p, q) = (grid.position(a), grid.position(b));
        let (before, after) = (p - Vec3::new(0.6, 0.0, 0.0), q + Vec3::new(0.6, 0.0, 0.0));
        let lane = Vec3::new(0.0, 0.0, 0.25);

        let mut links = DeadLinks::default();
        links.learn(1_000, 3, &[walk], &tuning);
        assert!(links.humans_seen(&[(9, 100, 2_000, before + lane)]).is_empty());
        assert_eq!(links.humans_seen(&[(9, 100, 2_500, after + lane)]).len(), 1, "made for the match from the lane");
        assert!(links.learn(3_000, 4, &[walk], &tuning).is_empty(), "never shut for the match");
        assert!(links.made_walks(&grid).is_empty(), "no bot's own shut lifted");
        links.humans_seen(&[(9, 100, 3_000, before)]);
        links.humans_seen(&[(9, 100, 3_500, after)]);
        assert_eq!(links.made_walks(&grid), vec![(a, b)], "a human on the step itself");

        // [human lane] A lane-made walk evicted from the made list (past `MADE_FIRST_MAX`) leaves the lane list with it.
        let mut full = DeadLinks::default();
        full.learn(1_000, 3, &[walk], &tuning);
        full.humans_seen(&[(9, 100, 2_000, before + lane)]);
        full.humans_seen(&[(9, 100, 2_500, after + lane)]);
        assert!(full.lane_made.iter().any(|l| l.same(&walk)));
        for i in 0..MADE_FIRST_MAX {
            let other = FailedLink { kind: FailedKind::Jump, take_off: Vec3::new(i as f32 * 3.0, 0.0, 80.0), landing: Vec3::new(i as f32 * 3.0, 2.0, 81.0) };
            full.made(3_000, 5, &other);
        }
        assert!(!full.made_first.iter().any(|(m, _, _)| m.same(&walk)), "evicted");
        assert!(full.lane_made.is_empty(), "and out of the lane list");

        // [human lane] On the step is under half the lattice's spacing: a way 0.13 m off is in the lane, 0.10 m off on the step.
        for (off, on_step) in [(0.13, false), (0.10, true)] {
            let lane = Vec3::new(0.0, 0.0, off);
            let mut near = DeadLinks::default();
            near.learn(1_000, 3, &[walk], &tuning);
            near.humans_seen(&[(9, 100, 2_000, before + lane)]);
            assert_eq!(near.humans_seen(&[(9, 100, 2_500, after + lane)]).len(), 1, "{off} m off: made for the match");
            assert_eq!(near.made_walks(&grid).contains(&(a, b)), on_step, "{off} m off");
        }

        // A lane way kept before any bot failed the step: never shut, not made for the bots' own shuts; a bot across it makes it.
        let mut taught = DeadLinks::default();
        taught.humans_seen(&[(9, 100, 1_000, before + lane)]);
        taught.humans_seen(&[(9, 100, 1_500, after + lane)]);
        taught.learn(2_000, 3, &[walk], &tuning);
        assert!(taught.learn(2_000, 4, &[walk], &tuning).is_empty(), "taught, not cut");
        assert!(taught.made_walks(&grid).is_empty());
        taught.made(3_000, 5, &walk);
        assert_eq!(taught.made_walks(&grid), vec![(a, b)], "a bot across it");
    }

    /// [held link] A human way crosses a step up stairs (worlds a metre apart, the way rising 0.5 m) and a little off its line;
    /// not along it, nor short of its landing.
    #[test]
    fn a_human_way_crosses_a_step_up_stairs() {
        let (p, q) = (Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.25, 1.2, 0.0));
        assert!(human_crossed(p, q, Vec3::new(-0.5, 0.8, 0.2), Vec3::new(0.7, 1.3, 0.0)), "up the stairs, 0.2 m off");
        assert!(!human_crossed(p, q, Vec3::new(0.12, 1.1, -1.0), Vec3::new(0.14, 1.1, 1.0)), "along the face");
        assert!(!human_crossed(p, q, Vec3::new(-0.5, 1.0, 0.0), Vec3::new(0.2, 1.1, 0.0)), "short of the landing");
        assert!(!human_crossed(p, q, Vec3::new(-0.5, 2.5, 0.0), Vec3::new(0.7, 2.6, 0.0)), "a floor above");
        assert!(!human_crossed(p, q, Vec3::new(0.7, 1.3, 0.0), Vec3::new(-0.5, 0.8, 0.0)), "the other way");
    }

    /// [ledge siblings] A sibling a world showed made first stays open when its ledge is shut.
    #[test]
    fn a_made_sibling_stays_open() {
        let grid = two_decks();
        let tuning = DeadLinksTuning::default();
        let mut links = DeadLinks::default();
        let link = jump_near(&grid, Vec3::new(9.9, 0.0, 5.0));
        let all = ledge_siblings(&grid, &link);
        let first = all[0];
        assert!(links.made(500, 2, &first).is_none());
        links.learn(1_000, 3, &[link, link], &tuning);
        let siblings = links.shut_siblings(1_000, &link, &grid);
        assert_eq!(siblings.len(), all.len() - 1);
        assert!(!siblings.contains(&first), "made first: not shut");
    }

    /// Past [`DEAD_LINKS_MAX`] links a fresh entry is not evicted (new ones dropped and counted); once a 1-failure
    /// `Failing` entry is stale (`FAILING_STALE_MS`), it is evicted to make room, while `Shut` and `Made` entries are
    /// never evicted ([held link] a walk's `Shut` entry is, for a jump's or a drop's failure or past [`DEAD_WALKS_MAX`]).
    #[test]
    fn the_list_is_bounded() {
        let tuning = DeadLinksTuning::default();
        let mut links = DeadLinks::default();
        for i in 0..DEAD_LINKS_MAX + 5 {
            let link = drop(Vec3::new(i as f32 * 3.0, 5.0, 0.0), Vec3::new(i as f32 * 3.0, 2.0, 1.0));
            links.learn(1_000, 1, &[link], &tuning);
        }
        assert_eq!(links.links.len(), DEAD_LINKS_MAX);
        assert_eq!(links.cap_stats(), (0, 5));
        let first = drop(Vec3::new(0.0, 5.0, 0.0), Vec3::new(0.0, 2.0, 1.0));
        assert_eq!(links.learn(2_000, 2, &[first], &tuning).len(), 1);
        // After FAILING_STALE_MS, stale 1-failure entries are evicted, never the Shut `first`.
        let newer = drop(Vec3::new(500.0, 5.0, 0.0), Vec3::new(500.0, 2.0, 1.0));
        links.learn(1_000 + FAILING_STALE_MS, 3, &[newer], &tuning);
        assert_eq!(links.links.len(), DEAD_LINKS_MAX);
        assert_eq!(links.cap_stats(), (1, 5));
        assert!(links.links.iter().any(|l| l.link.same(&first) && matches!(l.state, LinkState::Shut { .. })), "Shut link must never be evicted");
        assert!(links.links.iter().any(|l| l.link.same(&newer)), "new link kept after evicting stale Failing");

        // [held link] The walks hold half the list at most: past it the oldest walk leaves (failing before shut), and a full list
        // of shut jumps and walks still takes a jump's failure in place of a walk.
        let mut walks = DeadLinks::default();
        let walk = |i: usize| FailedLink { kind: FailedKind::Walk, take_off: Vec3::new(i as f32, 0.0, 0.0), landing: Vec3::new(i as f32 + 0.25, 0.0, 0.0) };
        for i in 0..DEAD_WALKS_MAX {
            walks.learn(1_000 + i as u32, 1, &[walk(i)], &tuning);
            walks.learn(1_000 + i as u32, 2, &[walk(i)], &tuning);
        }
        assert_eq!(walks.count(), DEAD_WALKS_MAX, "all shut");
        walks.learn(5_000, 1, &[walk(1_000)], &tuning);
        assert_eq!(walks.links.len(), DEAD_WALKS_MAX);
        assert!(!walks.links.iter().any(|l| l.link.same(&walk(0))), "the oldest walk left");
        let jump = |i: usize| FailedLink { kind: FailedKind::Jump, take_off: Vec3::new(i as f32 * 3.0, 0.0, 50.0), landing: Vec3::new(i as f32 * 3.0, 2.0, 51.0) };
        for i in 0..DEAD_LINKS_MAX - DEAD_WALKS_MAX {
            walks.learn(6_000, 1, &[jump(i), jump(i)], &tuning);
        }
        assert_eq!(walks.links.len(), DEAD_LINKS_MAX);
        walks.learn(7_000, 1, &[jump(500)], &tuning);
        assert!(walks.links.iter().any(|l| l.link.same(&jump(500))), "a jump's failure is kept");
        assert_eq!(walks.cap_stats().1, 0, "nothing dropped");
    }

    /// More than [`DEAD_LINKS_MAX`] distinct made links are kept (up to [`MADE_FIRST_MAX`]), so `[unstick.link_made]`
    /// protection is preserved in large matches; past [`MADE_FIRST_MAX`], the oldest entries are evicted FIFO and counted.
    #[test]
    fn made_first_keeps_over_64_distinct_links_and_evicts_fifo_past_cap() {
        let tuning = DeadLinksTuning::default();
        let jump_i = |i: usize| FailedLink {
            kind: FailedKind::Jump,
            take_off: Vec3::new(i as f32 * 3.0, 0.0, 0.0),
            landing: Vec3::new(i as f32 * 3.0, 1.0, 1.0),
        };

        // 100 distinct links (> DEAD_LINKS_MAX = 64) are all retained and protected against shutting.
        let mut links = DeadLinks::default();
        for i in 0..100 {
            assert!(links.made(1_000 + i as u32, 1, &jump_i(i)).is_none());
        }
        assert_eq!(links.made_first.len(), 100);
        assert_eq!(links.made_first_evictions(), 0);
        assert!(!links.list().contains("made_first evictions"));
        for idx in [0, 64, 99] {
            let link = jump_i(idx);
            assert!(
                links.learn(5_000, 2, &[link, link], &tuning).is_empty(),
                "made link #{idx} must never be shut"
            );
        }
        assert_eq!(links.count(), 0);

        // Exceeding MADE_FIRST_MAX evicts oldest entries FIFO and reports telemetry.
        let mut full = DeadLinks::default();
        for i in 0..MADE_FIRST_MAX + 3 {
            assert!(full.made(1_000 + i as u32, 1, &jump_i(i)).is_none());
        }
        assert_eq!(full.made_first.len(), MADE_FIRST_MAX);
        assert_eq!(full.made_first_evictions(), 3);
        assert!(full.list().contains("made_first evictions 3"), "{}", full.list());
        // Oldest entry (#0) was evicted, so failing it twice now shuts it.
        assert_eq!(full.learn(10_000, 2, &[jump_i(0), jump_i(0)], &tuning).len(), 1);
        // Oldest surviving (#3) and newest (#MADE_FIRST_MAX + 2) stay protected.
        assert!(full.learn(11_000, 2, &[jump_i(3), jump_i(3)], &tuning).is_empty());
        assert!(full.learn(12_000, 2, &[jump_i(MADE_FIRST_MAX + 2), jump_i(MADE_FIRST_MAX + 2)], &tuning).is_empty());
    }

    /// `Made` entries (including `ledge_opened` siblings) move into `made_first` instead of occupying `links`,
    /// `DEAD_LINKS_MAX == 128`, `SIBLING_REACH_M == 5.0`, and `failing_landings()` surfaces 1-failure links only.
    #[test]
    fn made_entries_free_links_slots_and_failing_landings_tracks_once_failed() {
        assert_eq!(DEAD_LINKS_MAX, 128);
        assert_eq!(SIBLING_REACH_M, 5.0);
        let grid = two_decks();
        let tuning = DeadLinksTuning::default();
        let mut links = DeadLinks::default();
        let link = jump_near(&grid, Vec3::new(9.9, 0.0, 5.0));

        // 1 failure: surfaced in failing_landings(), not shut yet.
        assert!(links.learn(1_000, 1, &[link], &tuning).is_empty());
        let failing = links.failing_landings();
        assert_eq!(failing.len(), 1);
        assert!((failing[0].0 - link.landing.x).abs() < 1e-3 && (failing[0].2 - link.landing.z).abs() < 1e-3);

        // 2nd failure shuts link and siblings -> no longer in failing_landings().
        assert_eq!(links.learn(2_000, 2, &[link], &tuning).len(), 1);
        let siblings = links.shut_siblings(2_000, &link, &grid);
        assert!(!siblings.is_empty());
        assert!(links.failing_landings().is_empty());
        assert_eq!(links.links.len(), 1 + siblings.len());

        // Marking one sibling made moves it and every ledge_opened sibling out of `links` into `made_first`.
        let made = links.made(3_000, 3, &siblings[0]).expect("made");
        assert_eq!(made.ledge_opened.len(), siblings.len());
        assert!(links.links.is_empty(), "made and ledge_opened must leave links empty: {:?}", links.links);
        assert_eq!(links.made_first.len(), 1 + siblings.len());

        // Later failures on made links never re-enter `links`.
        assert!(links.learn(4_000, 4, &[link, siblings[0]], &tuning).is_empty());
        assert!(links.links.is_empty(), "made links must never re-occupy links slots");
    }
}
