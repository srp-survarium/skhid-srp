//! The jumps and drops a body gave up: their landings shut to its searches ([`Shut`], [`Stuck::failed_jump`],
//! [`Stuck::failed_drop`]), the match's dead ones with them, and what its last resort may still take ([`Stuck::last_resort`]).

use mapdata::grid::LinkKind;
use mapdata::{NodeId, Vec3, WalkGrid};

use super::super::dead_links::FailedKind;
use super::Stuck;
#[cfg(test)]
use super::counts::drop_shuts;
use super::{SPOT_M, near};

/// The landing of a jump the motor gave up shuts to the body's searches for
/// this long, ms (`motor::TRY_KEPT_S`): a route over it would end on its first
/// tick, every tick (the Rudnya probe: 146 times in 8 s). The motor refuses the
/// jump for longer: its tries at the link are kept for the match
/// (`motor::LinkTries`, A387), so the last resort keeps the match's dead link over
/// it shut ([`Stuck::last_resort`]).
pub(crate) const JUMP_SHUT_MS: u32 = (super::super::motor::TRY_KEPT_S * 1000.0) as u32;

/// A floor within this of a shut landing is shut too (across), metres: the
/// motor takes a jump 0.3 m from the one it gave up as the same one.
pub(crate) const LANDING_SHUT_M: f32 = 0.35;

/// … and within this up or down, metres.
pub(crate) const LANDING_SHUT_UP_M: f32 = 0.3;

/// [unreached take-off] Where a body stands against a route jump's take-off when the jump is given up, from the grid alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Footing {
    /// The grid floor under the feet is the take-off's.
    OnTakeOff,
    /// A floor the take-off is walked to from in a straight line ([`mapdata::WalkGrid::walks_straight`]) over no marked walk
    /// ([`mapdata::WalkGrid::walk_marked`]): the take-off's floor, as a body lining up a press's lead behind it stands.
    WalksOn,
    /// Any other floor: the take-off is no straight walk from it, or only over a walk the walk check found the client does not
    /// walk.
    Off,
}

impl Footing {
    /// The footing of a body on floor `on` against take-off `to`: `walks`, whether the take-off is a straight walk from `on` over
    /// no marked walk.
    pub(super) fn of(on: mapdata::NodeId, to: mapdata::NodeId, walks: bool) -> Self {
        match (on == to, walks) {
            (true, _) => Self::OnTakeOff,
            (false, true) => Self::WalksOn,
            (false, false) => Self::Off,
        }
    }
}

/// [unreached take-off] Whether a body whose feet are at `feet` when its route's jump from `take_off` is given up never got onto
/// the take-off's floor ([`Stuck::unreached_take_off`]): the grid floor under its feet ([`mapdata::WalkGrid::locate`]) is not
/// the take-off's, nor one it walks to the take-off from in a straight line over no marked walk ([`Footing::Off`]). No floor
/// under the feet, or none at the take-off, says nothing. v70's census of the one-link test before it: 256 of its 380 firings
/// had the feet within 0.3 m of the take-off's height, 0.5-1 m back on its floor.
pub(crate) fn take_off_unreached(grid: &mapdata::WalkGrid, feet: Vec3, take_off: Vec3) -> bool {
    let (Some(on), Some(to)) = (grid.locate(feet, 1.5), grid.locate(take_off, 1.5)) else {
        return false;
    };
    // The line's floors in order, each against the one before; the take-off itself is let through by `walks_straight`
    // unasked, so its link in is looked at after.
    let before = std::cell::Cell::new(on);
    let straight = on != to && grid.walks_straight(on, to, f32::INFINITY, |n| !grid.walk_marked(before.replace(n), n));
    let walks = straight && !grid.walk_marked(before.get(), to);
    Footing::of(on, to, walks) == Footing::Off
}

/// What a landing was shut for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ShutKind {
    /// A jump the motor gave up ([`Stuck::failed_jump`]).
    Jump,
    /// A ledge sibling of a jump the motor just gave up ([`Stuck::shut_jump_siblings`]): shut for this bot's search
    /// and lifted on [`Stuck::last_resort`] if no detour exists.
    JumpSibling,
    /// A drop the body was held at the top of ([`Stuck::failed_drop`]).
    Drop,
    /// [A386] A sprint link the client refuses this body now ([`Stuck::refused_jump`]): shut as a jump given up, but not a
    /// given-up landing ([A390] a zone's way out by any way keeps it shut, `RouteFilter::landings_opened`).
    Refused,
}

/// A landing every search of a body keeps off, and for how long.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Shut {
    pub(crate) kind: ShutKind,
    pub(crate) landing: Vec3,
    pub(crate) lasts: Lasts,
}

/// How long a landing is shut ([`Shut`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lasts {
    /// The body's own, till this time, ms ([`Stuck::failed_jump`], [`Stuck::failed_drop`]).
    Until(u32),
    /// The match's dead link (`dead_links.rs`): for the rest of the match.
    Match,
}

impl Lasts {
    /// Whether it is shut at `time`.
    pub(crate) fn at(self, time: u32) -> bool {
        match self {
            Self::Until(until) => until > time,
            Self::Match => true,
        }
    }

    /// The longer of the two.
    fn longer(self, other: Self) -> Self {
        match (self, other) {
            (Self::Until(a), Self::Until(b)) => Self::Until(a.max(b)),
            _ => Self::Match,
        }
    }
}

impl Shut {
    /// A jump's landing shut for good, for the tests.
    #[cfg(test)]
    pub(crate) fn jump(landing: Vec3) -> Self {
        Self { kind: ShutKind::Jump, landing, lasts: Lasts::Match }
    }

    /// The match's dead link's landing (`DeadLinks::shut`).
    pub(crate) fn for_match(kind: ShutKind, landing: Vec3) -> Self {
        Self { kind, landing, lasts: Lasts::Match }
    }

    /// Whether floor `point` is on the landing ([`on_landing`]).
    pub(crate) fn covers(&self, point: Vec3) -> bool {
        on_landing(self.landing, point)
    }
}

/// Whether feet at `feet` stand less than [`DROP_SHUT_BELOW_M`] over a drop shut's landing: A251's height test.
fn below_landing(shut: &Shut, feet: Vec3) -> bool {
    shut.kind == ShutKind::Drop && feet.y - shut.landing.y < DROP_SHUT_BELOW_M
}

/// Whether [`Stuck::shut_landings_from`]'s lift takes `shut` out for a search from `feet`: a drop's landing the body stands at
/// or under ([`below_landing`]); a match's dead drop ([`Lasts::Match`]) only while the feet are on the landing itself.
fn lifted_from(shut: &Shut, feet: Vec3) -> bool {
    below_landing(shut, feet) && (shut.lasts != Lasts::Match || shut.covers(feet))
}

/// [jump loop v2] Whether `shut` is a jump's landing among `spent` (`Stuck::spent_landings`): [`Stuck::is_spent`] for a filter
/// made apart from the body.
pub(crate) fn spent_covers(spent: &[Vec3], shut: &Shut) -> bool {
    shut.kind == ShutKind::Jump && spent.iter().any(|&at| on_landing(at, shut.landing))
}

/// Whether floor `point` is on `landing`: within [`LANDING_SHUT_M`] across (the motor takes a jump or a drop 0.3 m from the
/// one it gave up as the same one) and [`LANDING_SHUT_UP_M`] up or down.
fn on_landing(landing: Vec3, point: Vec3) -> bool {
    landing.distance_xz(point) < LANDING_SHUT_M && (landing.y - point.y).abs() < LANDING_SHUT_UP_M
}

/// The landings of the drops off where a body stands (`feet`): every Drop and GapDrop link of the floors within
/// `near_m` across and [`DROP_TOP_M`] up or down of the feet that goes [`mapdata::grid::LIP_DROP_M`] or more down.
/// The drop the route took is among them, and those beside it that end on the same ground (a ledge's drops land
/// side by side, a cell apart).
pub(crate) fn drops_off(grid: &mapdata::grid::WalkGrid, feet: Vec3, near_m: f32) -> Vec<Vec3> {
    let mut landings: Vec<Vec3> = Vec::new();
    for node in grid.floors_in([feet.x - near_m, feet.z - near_m, feet.x + near_m, feet.z + near_m]) {
        let top = grid.position(node);
        if top.distance_xz(feet) > near_m || (top.y - feet.y).abs() > DROP_TOP_M {
            continue;
        }
        for (to, kind) in grid.links(node) {
            let landing = grid.position(to);
            if matches!(kind, mapdata::grid::LinkKind::Drop | mapdata::grid::LinkKind::GapDrop)
                && top.y - landing.y >= mapdata::grid::LIP_DROP_M
                && !landings.contains(&landing)
            {
                landings.push(landing);
            }
        }
    }
    landings
}

/// Two jumps are one link to the motor with both ends this near, metres (`motor::LinkTries`).
const SAME_LINK_M: f32 = 0.3;

/// [keep off] A jump the body's motor gave up for the match ([`Stuck::keep_failed_jump`]).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct GivenUp {
    take_off: Vec3,
    landing: Vec3,
    /// The grid's links the motor takes for it.
    links: Vec<(NodeId, NodeId)>,
}

impl GivenUp {
    fn new(grid: &WalkGrid, take_off: Vec3, landing: Vec3) -> Self {
        let mut jump = Self { take_off, landing, links: Vec::new() };
        let near = [take_off.x - SAME_LINK_M, take_off.z - SAME_LINK_M, take_off.x + SAME_LINK_M, take_off.z + SAME_LINK_M];
        jump.links = grid
            .floors_in(near)
            .flat_map(|a| grid.links(a).map(move |(b, kind)| (a, b, kind)))
            .filter(|&(a, b, kind)| pressed(kind) && jump.is(grid.position(a), grid.position(b)))
            .map(|(a, b, _)| (a, b))
            .collect();
        jump
    }

    /// Whether the jump from `take_off` to `landing` is this one to the motor.
    fn is(&self, take_off: Vec3, landing: Vec3) -> bool {
        (self.take_off - take_off).length() < SAME_LINK_M && (self.landing - landing).length() < SAME_LINK_M
    }
}

/// Whether a body presses the jump key for a link of `kind`.
fn pressed(kind: LinkKind) -> bool {
    match kind {
        LinkKind::Jump | LinkKind::GapJump | LinkKind::GapDrop => true,
        LinkKind::Walk | LinkKind::Drop => false,
    }
}

/// [keep off] The landings of the jumps off the ground at a stuck `spot`: of every link its body presses ([`pressed`]) from the floors
/// near the spot ([`near`]) and within a step of its height. The ways down off it are none of them.
pub(crate) fn jumps_off(grid: &WalkGrid, spot: Vec3) -> Vec<NodeId> {
    let step = grid.body().step;
    let ground = |&node: &NodeId| {
        let at = grid.position(node);
        near(spot, at) && (at.y - spot.y).abs() <= step
    };
    grid.floors_in([spot.x - SPOT_M, spot.z - SPOT_M, spot.x + SPOT_M, spot.z + SPOT_M])
        .filter(ground)
        .flat_map(|node| grid.links(node))
        .filter(|&(_, kind)| pressed(kind))
        .map(|(landing, _)| landing)
        .collect()
}

/// A floor this far up or down of the feet is the one they stand on, for [`drops_off`], metres: a step.
const DROP_TOP_M: f32 = 0.8;

/// A drop shut off a top ([`drops_off`]) lands a lip's drop under its top, and the top is within [`DROP_TOP_M`] of the feet: a
/// body at that top stands at least this high over the landing, metres ([`Stuck::shut_landings_from`]).
const DROP_SHUT_BELOW_M: f32 = mapdata::grid::LIP_DROP_M - DROP_TOP_M;

impl Stuck {
    /// A jump of its route from `at` (the take-off) that did not get the
    /// body up in its tries (`motor::JUMP_TRIES`): the spot is avoided from
    /// the first time, as a fall's ([`Self::fell`]; where it is the only
    /// way, the bot takes it anyway). The grid's jumps of 0.9-1.05 m are at
    /// the client's reach: some it never makes (`player_bots_stuck.md`
    /// §8.9).
    ///
    /// Its `landing` (when the route says) is also shut to every search of
    /// this body for [`JUMP_SHUT_MS`] ([`Self::shut_landings`]): the motor
    /// will not make that jump again before then, and a search that found
    /// no other way was handed the same route every tick.
    pub(crate) fn failed_jump(&mut self, time: u32, at: Vec3, landing: Option<Vec3>) {
        self.mark_failed_link(time, at, false);
        if let Some(landing) = landing {
            self.shut(Shut { kind: ShutKind::Jump, landing, lasts: Lasts::Until(time + JUMP_SHUT_MS) }, time);
            let link = super::super::dead_links::FailedLink { kind: FailedKind::Jump, take_off: at, landing };
            self.failed_links.push(link);
            self.keep_fail(time, link);
            if !self.spent.iter().any(|&old| on_landing(old, landing)) {
                self.spent.push(landing);
            }
        }
    }

    /// [keep off] A jump just given up ([`Self::failed_jump`]) stays shut to this body for longer than [`JUMP_SHUT_MS`]. The motor refuses
    /// the link until a world shows the body up there ([`Self::link_made`]), so the searches keep off it as long
    /// ([`Self::given_up_jumps`]): with the landing alone shut, for 10 s, the way over it was handed out again, walked to and refused
    /// at the take-off. The link is shut, not the floor it lands on: a way on foot over the end of a plank stays open.
    pub(crate) fn keep_failed_jump(&mut self, grid: &WalkGrid, take_off: Vec3, landing: Vec3) {
        if !self.given_up.iter().any(|jump| jump.is(take_off, landing)) {
            self.given_up.push(GivenUp::new(grid, take_off, landing));
        }
    }

    /// [keep off] The links of the jumps its motor gave up, one way, for every search of this body (`RouteFilter::shutting_jumps`).
    pub(crate) fn given_up_jumps(&self) -> Option<std::sync::Arc<mapdata::regions::ShutWalks>> {
        let links: Vec<(NodeId, NodeId)> = self.given_up.iter().flat_map(|jump| jump.links.iter().copied()).collect();
        (!links.is_empty()).then(|| std::sync::Arc::new(mapdata::regions::ShutWalks::shut_walks_of(links)))
    }

    /// [keep off] The jump just given up is the link's fault (`motor::Motor::no_press_lands`): the match shuts it at this word
    /// ([`super::super::dead_links::DeadLinks::at_word`]), as no other body finds a press there either. Told only by a body that jumps as
    /// the others do (`drive::route_walk`).
    pub(crate) fn tell_link_at_fault(&mut self, take_off: Vec3, landing: Vec3) {
        self.links_at_fault.push(super::super::dead_links::FailedLink { kind: FailedKind::Jump, take_off, landing });
    }

    /// The links it called at fault since the match last heard, each told as failed too ([`Self::tell_failed_links`], heard first).
    pub(crate) fn tell_links_at_fault(&mut self) -> Vec<super::super::dead_links::FailedLink> {
        std::mem::take(&mut self.links_at_fault)
    }

    /// Shuts the ledge siblings of a jump this bot just failed (`dead_links::ledge_siblings`) for [`JUMP_SHUT_MS`] on this
    /// bot alone, without marking them spent or reporting them to the match: prevents bouncing 0.7 m sideways onto a parallel
    /// jump on the same ledge while keeping [`Self::last_resort`] safety if no walk detour exists.
    pub(crate) fn shut_jump_siblings(&mut self, time: u32, siblings: &[super::super::dead_links::FailedLink]) {
        for sibling in siblings {
            if !self.spent.iter().any(|&old| on_landing(old, sibling.landing)) {
                self.shut(
                    Shut { kind: ShutKind::JumpSibling, landing: sibling.landing, lasts: Lasts::Until(time + JUMP_SHUT_MS) },
                    time,
                );
            }
        }
    }

    /// [unreached take-off] A jump of its route given up ([`Self::failed_jump`]) while the body stands under its take-off's floor
    /// ([`take_off_unreached`]): the walk onto the take-off failed with it, so the take-off's floor is shut to this body's
    /// searches for [`JUMP_SHUT_MS`] too, as the jump's landing is. This body's try only: nothing is told to the match's dead links
    /// and nothing is spent, so another body (and this one, once the shut ends) may walk onto it and jump. Level 5 day 2's
    /// take-off (6.63, 6.58, 11.16), v65 C batt-m5-s4 place 7: the body slid off that narrow top onto the slope north of it
    /// ((6.6, 6.09, 11.6)), lined up from there up a slope no client walks, gave the jump up, and the next search handed back the
    /// same take-off (72 s there).
    pub(crate) fn unreached_take_off(&mut self, time: u32, take_off: Vec3) {
        self.shut(Shut { kind: ShutKind::Jump, landing: take_off, lasts: Lasts::Until(time + JUMP_SHUT_MS) }, time);
    }

    /// [A386] A sprint link the client refuses this body now (`motor::Walked::JumpRefused`): its `landing` is shut to this body's
    /// searches for `ms` (its longest think: the refusal is asked again at least that often), as a jump given up is, but the spot
    /// is no fall and the link is no failed one: the link is the client's when the sprint is.
    pub(crate) fn refused_jump(&mut self, time: u32, landing: Vec3, ms: u32) {
        self.shut(Shut { kind: ShutKind::Refused, landing, lasts: Lasts::Until(time + ms) }, time);
    }

    /// A body held at the top of its route's drop down (the stuck ladder fired there while the route goes on below):
    /// the drops off where it stands (`landings`, [`drops_off`]) are shut to every search of this body for `kept_ms`, as
    /// a jump it gave up ([`Self::failed_jump`]), and the spot is a fall's for it and its team ([`Self::fell`]). The
    /// grid's drop takes the landing's ceiling at the cell's centre only, so a drop whose body does not fit over its
    /// landing at the top's height is a link the client never takes (Chemical Plant's spawn ledge, A199: a slot of
    /// 0.2-0.3 m under the platform's edge, 9 live bots held 1-9 minutes, each search handing back the same drop).
    ///
    /// `taken`: the drop its route went down (its take-off and landing waypoints), told to the match as a link it failed
    /// (`dead_links.rs`); the others beside it are shut for this body only.
    pub(crate) fn failed_drop(&mut self, time: u32, at: Vec3, landings: &[Vec3], kept_ms: u32, taken: Option<(Vec3, Vec3)>) {
        self.mark_failed_link(time, at, true);
        for &landing in landings {
            self.shut(Shut { kind: ShutKind::Drop, landing, lasts: Lasts::Until(time + kept_ms) }, time);
        }
        if let Some((take_off, landing)) = taken {
            let link = super::super::dead_links::FailedLink { kind: FailedKind::Drop, take_off, landing };
            self.failed_links.push(link);
            self.keep_fail(time, link);
        }
        #[cfg(test)]
        {
            drop_shuts::count(drop_shuts::FIRES);
            drop_shuts::add(drop_shuts::LANDINGS, landings.len() as u64);
            self.drop_watch = Some((time, at));
        }
    }

    /// Keeps `shut` (a landing within an earlier one of its kind lengthens that one) and lets the ended ones go.
    fn shut(&mut self, shut: Shut, time: u32) {
        self.shut_landings.retain(|old| old.lasts.at(time));
        match self.shut_landings.iter_mut().find(|old| old.kind == shut.kind && old.covers(shut.landing)) {
            Some(old) => old.lasts = old.lasts.longer(shut.lasts),
            None => self.shut_landings.push(shut),
        }
    }

    /// The links it failed since the match last heard, for `DeadLinks::learn`.
    pub(crate) fn tell_failed_links(&mut self) -> Vec<super::super::dead_links::FailedLink> {
        std::mem::take(&mut self.failed_links)
    }

    /// [unstick.link_made] A world showed this body up its route jump from `take_off` to `landing` (`motor::on_top`, A387's
    /// judge): a failure of it the motor declared on the model's word ([`Self::failed_jump`]) is taken back: the landing's
    /// jump shut to this body's searches is lifted, and the failure not yet told to the match is dropped. The link is told to
    /// the match as made ([`Self::tell_made_links`], `DeadLinks::made`). Gives whether a shut or a failure was taken back.
    /// The fall spot [`Self::failed_jump`] set stays (a cost, not a shut).
    pub(crate) fn link_made(&mut self, take_off: Vec3, landing: Vec3) -> bool {
        let link = super::super::dead_links::FailedLink { kind: FailedKind::Jump, take_off, landing };
        let before = (self.shut_landings.len(), self.failed_links.len());
        self.shut_landings
            .retain(|shut| !(matches!(shut.kind, ShutKind::Jump | ShutKind::JumpSibling) && shut.covers(landing)));
        self.spent.retain(|&old| !on_landing(old, landing));
        self.given_up.retain(|jump| !jump.is(take_off, landing));
        self.failed_links.retain(|failed| !failed.same(&link));
        self.links_at_fault.retain(|failed| !failed.same(&link));
        self.fails.retain(|(_, failed)| !failed.same(&link));
        if !self.made_links.iter().any(|made| made.same(&link)) {
            self.made_links.push(link);
        }
        before != (self.shut_landings.len(), self.failed_links.len())
    }

    /// The route jumps a world showed it up since the match last heard, for `DeadLinks::made`.
    pub(crate) fn tell_made_links(&mut self) -> Vec<super::super::dead_links::FailedLink> {
        std::mem::take(&mut self.made_links)
    }

    /// The match's dead links (`DeadLinks::shut`; none while its team's `unstick.dead_links` is off): every search of this
    /// body keeps off them as off its own shut landings, for the match.
    pub(crate) fn share_dead(&mut self, dead: Vec<Shut>) {
        self.dead = dead;
    }

    /// The match's once-failed landings (`DeadLinks::failing_landings`): soft-penalised via runtime `LinkBias`.
    pub(crate) fn share_failing_landings(&mut self, landings: std::sync::Arc<[(f32, f32, f32)]>) {
        self.failing_landings = (!landings.is_empty()).then_some(landings);
    }

    /// Shared once-failed landings for this body's route filters.
    pub(crate) fn failing_landings(&self) -> Option<std::sync::Arc<[(f32, f32, f32)]>> {
        self.failing_landings.clone()
    }

    /// Whether a search of this body that finds no way at `time` proves the goal has none (`Bot::no_ways`, which its
    /// team learns for [`super::search::TEAM_NO_WAY_KEEP_MS`]): not while it holds a drop it shut ([`Self::failed_drop`]),
    /// as the search failed for this body's own landings, not for the goal (A199: 47 of the ON side's 95 Collect "no way
    /// to it" ends came within 45 s after that bot's own shut, 1.2 m from its spot at the median). A jump's shut keeps
    /// today's rule.
    ///
    /// Nor while the match's dead links are shut to it (`dead_links.rs`): the search failed for links that may be its only
    /// way, and the search without them (`unstick.drop_shut_last_resort`, [`Self::last_resort`]) is what proves it, as for its
    /// own drops. The first bench of the switch counted them as proof: "no way" 1,738 -> 3,062 over 8 cells (z +1.3), as
    /// a search whose last resort went on to the next polls was taken for proof meanwhile.
    ///
    /// [jump loop v2] A dead link over a jump this body's motor gave up ([`Self::is_spent`]) is no such link: the last resort keeps
    /// it shut for this body, so it is no way for this body as its own jump's shut is, and the search is the proof. #2501 kept
    /// them shut with no proof: the body's last resort gave none, its no-way proved nothing, and it searched the same goal every
    /// think (the confirm bench of 2026-11-23, its leave-one-out: no way 2,524 against 258 without it in batt-m3-s2, 3,242
    /// against 1,620 in tdm-m6-s2).
    pub(crate) fn no_way_is_proof(&self, time: u32) -> bool {
        let proof = !self
            .shut_landings(time)
            .any(|shut| matches!(shut.kind, ShutKind::Drop | ShutKind::JumpSibling) || (shut.lasts == Lasts::Match && !self.is_spent(&shut)));
        #[cfg(test)]
        if proof && self.shut_landings(time).any(|shut| shut.lasts == Lasts::Match && self.is_spent(&shut)) {
            super::super::dead_links::tally::count(super::super::dead_links::tally::PROOF_SPENT);
        }
        // [held fail-fast] Nor while walk steps are shut to it: the search failed for steps that may be its only way, and the last
        // resort without them proves it.
        proof && self.shut_walks(time).is_none()
    }

    /// [jump loop] Whether `shut` is a jump's landing this body's motor gave up ([`Self::spent`]): a route over it ends at once. [keep off]
    /// Not where the jump's link is shut itself ([`Self::given_up_jumps`]): any other way there is as good as a mate's.
    fn is_spent(&self, shut: &Shut) -> bool {
        shut.kind == ShutKind::Jump && self.spent.iter().any(|&at| on_landing(at, shut.landing)) && !self.link_shut_to(shut.landing)
    }

    /// Whether the jump given up onto `landing` is shut by its link.
    fn link_shut_to(&self, landing: Vec3) -> bool {
        self.given_up.iter().any(|jump| !jump.links.is_empty() && on_landing(jump.landing, landing))
    }

    /// [jump loop v2] The landings of the jumps this body's motor gave up ([`Self::spent`]), for a filter made apart from it
    /// (a zone's way out, `RouteFilter::landings_opened`).
    pub(crate) fn spent_landings(&self) -> Vec<Vec3> {
        self.spent.iter().copied().filter(|&landing| !self.link_shut_to(landing)).collect()
    }

    /// The landings given up that every search keeps off at `time`: its own, then the match's dead links.
    pub(crate) fn shut_landings(&self, time: u32) -> impl Iterator<Item = Shut> + '_ {
        self.shut_landings.iter().chain(&self.dead).copied().filter(move |shut| shut.lasts.at(time))
    }

    /// The shut `landings` a search keeps off with the drops' and the match's dead links taken out
    /// (`unstick.drop_shut_last_resort`): the search that found no way with them all is made again with these, so a dead link
    /// that is the only way is taken again (`dead_links.rs`'s safety). `None` when none is either: that search would be the
    /// same one.
    ///
    /// [jump loop] A dead link over a jump this body's motor gave up ([`Self::spent`]) stays shut: the motor fails a route
    /// over it at once, with no press, and the route was handed to it again each time its own shut ended
    /// ([`JUMP_SHUT_MS`]). The combined checks of 2026-11-23 (level_06 TDM, seed 3, traced): two bots in one pit, every
    /// search "no way", 80 routes ended "jump failed" within 500 ms of being given, one bot every 10-13 s for 120 s.
    pub(crate) fn last_resort(&self, landings: &[Shut]) -> Option<Vec<Shut>> {
        let lifted = |shut: &Shut| {
            matches!(shut.kind, ShutKind::Drop | ShutKind::JumpSibling) || (shut.lasts == Lasts::Match && !self.is_spent(shut))
        };
        #[cfg(test)]
        if landings.iter().any(|shut| shut.lasts == Lasts::Match && self.is_spent(shut)) {
            super::super::dead_links::tally::count(super::super::dead_links::tally::KEPT_SPENT);
        }
        landings.iter().any(lifted).then(|| landings.iter().copied().filter(|shut| !lifted(shut)).collect())
    }

    /// [`Self::shut_landings`] for a search from `feet`; with `from_top` (`unstick.drop_shut_from_top`) a drop's
    /// landing only while the body stands over it by more than [`DROP_SHUT_BELOW_M`]: the drop was shut at its top, and a
    /// body that got down to its landing's height anyway walks on those floors (A251: Vector Laboratory, a body at 11.6 with
    /// the landings of the drops it had shut at 11.59, each new shut lengthening them, had no way for 63 s).
    ///
    /// [dead drops kept] The lift is for this body's own drop shuts. A drop the match shut as dead (`Lasts::Match`,
    /// `dead_links.rs`) stays shut for a body below or level with its landing ([`lifted_from`]): its failures are at its top,
    /// whichever way a body comes, and a body planning from lower ground reaches the top by the way up (rev-75 owner test,
    /// Vector Laboratory, the drop (31.4, 22.0, -14.1) -> (32.0, 21.0, -14.5) shut for the match at 118,808 ms: a mate at
    /// feet 20.8 had it lifted, went up and onto it again, 50 s stuck in two episodes, and another bot 9 s). Only a body on the
    /// landing's own floor ([`Shut::covers`]) has it lifted, as A251's body stood on its own landings; where the dead drop is
    /// the only way, the last resort ([`Self::last_resort`]) takes it again.
    pub(crate) fn shut_landings_from(&self, time: u32, feet: Vec3, from_top: bool) -> impl Iterator<Item = Shut> + '_ {
        self.shut_landings(time).filter(move |shut| {
            let lifted = from_top && lifted_from(shut, feet);
            #[cfg(test)]
            if lifted {
                drop_shuts::count(drop_shuts::LIFTED);
            }
            !lifted
        })
    }

    /// [dead drops kept] The match's dead drops [`Self::shut_landings_from`] keeps shut for a search from `feet` that A251's
    /// lift took out before (a body at or under the landing's height, off the landing), for the bot's line (`drive/route_rules.rs`).
    pub(crate) fn dead_drops_kept_from(&self, time: u32, feet: Vec3, from_top: bool) -> impl Iterator<Item = Shut> + '_ {
        self.dead
            .iter()
            .copied()
            .filter(move |shut| from_top && shut.lasts.at(time) && below_landing(shut, feet) && !lifted_from(shut, feet))
    }

    /// The bench's watch of a drop shut ([`drop_shuts`]): a world at `time` showed the body at `feet`, `stuck` if the
    /// ladder fired on it. Stuck again at the spot within [`drop_shuts::AGAIN_MS`], or off it (gone down, or
    /// [`SPOT_M`] away), or neither within [`drop_shuts::WATCH_MS`].
    #[cfg(test)]
    pub(crate) fn watch_drop(&mut self, time: u32, feet: Vec3, stuck: bool) {
        let Some((since, at)) = self.drop_watch else {
            return;
        };
        let outcome = if stuck && near(at, feet) && time <= since + drop_shuts::AGAIN_MS && time > since {
            drop_shuts::AGAIN
        } else if feet.distance_xz(at) > SPOT_M || feet.y < at.y - mapdata::grid::LIP_DROP_M {
            drop_shuts::LEFT
        } else if time > since + drop_shuts::WATCH_MS {
            drop_shuts::STILL
        } else {
            return;
        };
        drop_shuts::count(outcome);
        self.drop_watch = None;
    }

    /// The bench's watch of a drop shut: the bot killed itself first.
    #[cfg(test)]
    pub(crate) fn drop_watch_self_kill(&mut self) {
        if self.drop_watch.take().is_some() {
            drop_shuts::count(drop_shuts::SELF_KILL);
        }
    }
}
