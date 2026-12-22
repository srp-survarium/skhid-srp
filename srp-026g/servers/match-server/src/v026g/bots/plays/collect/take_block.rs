//! Why a battery lying about is no Collect candidate (`Ctx::take_block`, `Ctx::collect_block`): no way to its stand, no way
//! home from it, a crossing the bot cannot bear, the map's contract; and the notes of what changed (`take_blocks`).

use super::super::{Candidate, Ctx, Place, PlayKind, TargetRef, TeamKnowledge, Vec3};
use super::crossing::CrossingAsk;
use super::stand::{FIRST_PITCH_MAX_RAD, OLD_VIEW_STOP_RAD, USE_LINE_SLACK_M};
use super::take::ZONE_HURTS_TOO_MUCH;
use super::{battery_candidate, n, take_counts};
use crate::v026g::bots::curve::Input;
use crate::v026g::bots::view;

/// [F4] What the map's objective contract takes from the take (`mapdata::objective::ContractInputs`): the still eye standing
/// and crouched (`view::eye_height`) and the first press's steepest look down at the client's pitch stop (`pitch.rs`, 67.48
/// degrees, less the margin [`take_pitch_limits`] keeps). The client's pitch unit, not the tuning's: the contract is the
/// client's rules, built once a map before any tuning is read.
pub(crate) fn contract_inputs() -> mapdata::objective::ContractInputs {
    use crate::v026g::bots::pitch::Pitch;
    let stop = -Pitch::new(-1.0).elevation();
    mapdata::objective::ContractInputs {
        eye_standing: view::eye_height(false, 0.0, 0.0),
        eye_crouched: view::eye_height(true, 0.0, 0.0),
        look_down_max_rad: stop - (OLD_VIEW_STOP_RAD - FIRST_PITCH_MAX_RAD),
    }
}

/// [F4] A lying battery is at a spawner of the map's contract when its position is this near the spawner's item, metres
/// across and up or down: the worlds' positions are the item's own while it lies there untouched.
const CONTRACT_SPAWNER_M: f32 = 0.5;

/// [F4] Why the map's objective contract refuses a battery lying at `at` to the bot's team (`Tactics::contract`): a battery
/// at a spawner whose row's verdict is not `Ok`. Its reason is that row's: no take stand, no proven way in, no put stand, or
/// no carrier's way home. A way failed only for a link with no flown share (`WayFail::Unflown`) is the grid builder's gap,
/// not a client fact: not refused. Every row is logged once as the map's contract is built (`tactics::objective_contract`),
/// and the refusal once by the bot ([`take_blocks`]' note). None: no row (a battery away from every spawner, a dropped one:
/// F4's `rows_for` at rest is not read yet) or the row is Ok.
fn contract_refusal(cx: &Ctx, at: Vec3) -> Option<&'static str> {
    use mapdata::objective::{Verdict, Way, WayFail};
    let spawners = &cx.tactics.world.map.battery_spawners;
    let spawner = spawners
        .iter()
        .position(|s| s.item.distance_xz(at) <= CONTRACT_SPAWNER_M && (s.item.y - at.y).abs() <= CONTRACT_SPAWNER_M)?;
    let row = cx.tactics.contract().rows.iter().find(|r| r.spawner == Some(spawner) && cx.me.side.team().is_some_and(|team| r.team == team.index() as i32))?;
    let unflown = |w: &Way| matches!(w, Way::Fails { why: WayFail::Unflown, .. });
    match row.verdict {
        Verdict::Ok => None,
        Verdict::NoWayIn if unflown(&row.way_in) => None,
        Verdict::NoWayHome if unflown(&row.way_home) => None,
        Verdict::NoTakeStand => Some(CONTRACT_NO_TAKE_STAND),
        Verdict::NoWayIn => Some(CONTRACT_NO_WAY_IN),
        Verdict::NoPutStand => Some(CONTRACT_NO_PUT_STAND),
        Verdict::NoWayHome => Some(CONTRACT_NO_WAY_HOME),
    }
}

/// [F4] The contract's reasons ([`contract_refusal`]).
const CONTRACT_NO_TAKE_STAND: &str = "the map's contract: no stand its use ray meets it from";
const CONTRACT_NO_WAY_IN: &str = "the map's contract: no proven way in";
const CONTRACT_NO_PUT_STAND: &str = "the map's contract: no put stand at our container";
const CONTRACT_NO_WAY_HOME: &str = "the map's contract: no carrier's way home";

/// [OB1] Why a battery is no Collect candidate when the map keeps no way home for its carrier from where it lies
/// ([`Ctx::collect_block`]): the fetch would leave it at once ([`NO_WAY_HOME_FROM_IT`]).
pub(super) const NO_WAY_HOME_KEPT: &str = "no way home for its carrier over the floors open all match (kept for the map)";

/// [entry slices] Why a battery is no Collect candidate while its crossing's entry search is under way (`memo::Memo::entry_ask`).
pub(crate) const ENTRY_PENDING: &str = "its crossing is being worked out";

/// Why a battery is no Collect candidate when its stand is in a pocket
/// with no way out for a carrier (no standing jump, and no teammate got out
/// by one): whoever took it could not bring it home.
pub(crate) const POCKET_BLOCK: &str = "its stand is in a pocket a carrier cannot leave";

impl Ctx<'_> {
    /// Whether a battery lying at `at` may be taken: a floor to stand on
    /// for it (one on a shelf is taken from the floor beside it) that a way
    /// may lead to ([`Ctx::reachable`]), and no search of this bot or its
    /// team proved no way to it lately ([`Ctx::no_way_lately`]). A battery
    /// no way leads to now (inside a hazard) is left for later. Ambush
    /// asks it too: a battery nobody can take is not waited at. Nor is
    /// one the team keeps falling by ([`TeamKnowledge::fallen_at`]), nor
    /// one whose stand is in a pocket no carrier gets out of
    /// ([`POCKET_BLOCK`]).
    /// [take.zone_look] Where to look at a spawner's spot `item` from when its battery cannot be taken (a zone): a dry floor that
    /// sees it ([`memo::Memo::zone_look`]) the bot may walk to; `None` with the switch off.
    pub(super) fn zone_look_at(&self, item: Vec3) -> Option<Vec3> {
        let rule = self.tuning.take.zone_look;
        self.memo.zone_look(self.tactics, item, rule.within_m.get()).filter(|&spot| self.can_go(spot))
    }

    /// [row 9] Whether a battery lying at `at` is within the client's use ray of the bot's eye ([`Tactics::use_ray_m`], 1.80 m,
    /// `detect_usable_object` 0x2D84C0, cvar 0xA710D8) with nothing of the bullet mesh between (as [`view_ray_meets_at`]
    /// reads the line): a take from where it stands, whatever the routes say.
    pub(crate) fn in_use_reach(&self, at: Vec3) -> bool {
        let eye = self.me.eye();
        let to = at - eye;
        let len = to.length();
        len <= self.tactics.use_ray_m
            && (len <= USE_LINE_SLACK_M
                || crate::v026g::bots::rays::ray_cast(&self.tactics.world.sight, eye, to * (1.0 / len), len - USE_LINE_SLACK_M).is_none())
    }

    pub(crate) fn can_take(&self, at: Vec3) -> bool {
        self.take_block(at).is_none()
    }

    /// Why a battery lying at `at` may not be taken ([`Ctx::can_take`]),
    /// the first reason found; `None`: it may. Deduplicated within a bot's commander pass
    /// (`Memo::bot_take_scope`) across `collect` -> `ambush` -> `take_blocks`.
    pub(super) fn take_block(&self, at: Vec3) -> Option<&'static str> {
        self.memo.take_block_for(self.me.place, self.now, at, || self.take_block_uncached(at))
    }

    /// [OB1] Why a battery lying at `at` is no Collect candidate for this bot: [`Self::take_block`], else
    /// [`NO_WAY_HOME_KEPT`] when the map keeps no way home for its carrier ([`Self::no_way_home_kept`]). Only Collect asks it:
    /// an Ambush at the battery, a look at a spawner's spot and the objectives' weights go by [`Self::can_take`], since a
    /// battery our carrier cannot bring home is still one the enemy's may.
    pub(super) fn collect_block(&self, at: Vec3) -> Option<&'static str> {
        self.take_block(at).or_else(|| self.no_way_home_kept(at).then_some(NO_WAY_HOME_KEPT))
    }

    /// [OB1] Whether the map keeps no way home over the floors open all match for this bot's carrier of the battery lying at
    /// `at` (`Tactics::carrier_static_way`, kept for the stand's floor, our container's floor, the bot's side and the zones that
    /// never switch off): the answer the fetch's forecast would read and leave the battery by ([`NO_WAY_HOME_FROM_IT`]). Read,
    /// never searched: a way not kept yet leaves the battery a candidate, and the first fetch has the queue ahead make it (or it
    /// made it before, `carrier_ahead.rs`). Asked as the fetch asks it, from the plain stand (a crossing's edge and a zone take's walk
    /// in weigh the zones by their own rules, and the fetch asks no forecast for them). Only the static part: the zones'
    /// schedule looks 30 s and more ahead and stays out of the candidates (`carrier_home.rs`). The battery is offered again
    /// once it lies on another floor or the zones that never switch off change (another key), or the map's kept ways let this
    /// one go (`carrier_home::KEPT`).
    fn no_way_home_kept(&self, at: Vec3) -> bool {
        let Some(home) = self.view.container_of(self.me.side).map(|c| c.at) else {
            return false;
        };
        let Some(stand) = self.stand_to_take(at) else {
            return false;
        };
        let side = self.bot.map_side;
        // Not kept: no read, so the ways' line's misses stay the fetches' own. A read of a kept way counts there as an ask
        // served (`Tactics::carrier_ways_line`); `carry_way_read` counts these reads, so the fetches' asks served are the
        // difference.
        if !self.tactics.carrier_key(stand, home, side).is_some_and(|key| self.tactics.carrier_way_kept(key)) {
            return false;
        }
        take_counts::count(take_counts::Count::CarryWayRead);
        let refused = matches!(self.tactics.carrier_static_way(stand, home, side, false), Some(None)) && !self.needs_crossing(stand);
        if refused {
            take_counts::count(take_counts::Count::NoWayHomeKept);
        }
        refused
    }

    fn take_block_uncached(&self, at: Vec3) -> Option<&'static str> {
        // [F4] The map's objective contract: a spawner's battery no proven way in and out leads to is not offered.
        if let Some(why) = contract_refusal(self, at) {
            return Some(why);
        }
        let Some(stand) = self.stand_to_take(at) else {
            // No way is planned into a pocket the grid knows no way out of,
            // so none of its floors is a stand; a battery there is its.
            let grid = &self.tactics.world.grid;
            if grid
                .locate(at, 1.5)
                .is_some_and(|node| grid.in_shut_pocket(node))
            {
                return Some(POCKET_BLOCK);
            }
            return Some("no stand to take it from");
        };
        // Its stand in zones on all match: by a crossing's dry edge, if the
        // bot's health bears it.
        let stand = if self.needs_crossing(stand) {
            // [entry slices] Its crossing's entry search under way: not yet a candidate, as before the search.
            let asked = self.crossing_ask(at);
            if asked == CrossingAsk::Pending {
                return Some(ENTRY_PENDING);
            }
            let Some(crossing) = asked.answer() else {
                // [anomaly batteries] A stand in an energy core's zones that switch: by its own way in, if a rule lets it.
                if super::super::zone_take::in_core(self, at) {
                    return match super::super::zone_take::decide(self, at, false) {
                        Ok(plan) => self.take_block_from(at, self.tactics.world.grid.position(plan.way[0])),
                        Err(why) => Some(why),
                    };
                }
                return Some("no crossing to its zone");
            };
            let budget = self.budget();
            if !self.crossing_bears_now(&crossing, &budget, at) {
                // [owner-5] The term that refused it, against its limit, for the log (one line per battery and term).
                if let Some(term) = self.crossing_refusal(&crossing, &budget) {
                    let key = crate::v026g::bots::nav_log::key(("zone", (at.x * 4.0) as i32, (at.z * 4.0) as i32, term.split(':').next().unwrap_or("")));
                    // [cheapest entry] A routed crossing's entry and its walk inside, with the term.
                    let term = if crossing.routed {
                        format!("{term}; entry {} {:.1} m inside", crate::v026g::bots::nav_log::at(crossing.edge), crossing.walk_m)
                    } else {
                        term
                    };
                    self.lines.push(crate::v026g::bots::nav_log::Kind::Zone, Some(key), crate::v026g::bots::nav_log::zone_line(at, &term));
                }
                return Some(ZONE_HURTS_TOO_MUCH);
            }
            // [cheapest entry, zone start gate] A routed crossing borne: its entry, its price in the pools it takes, and the
            // body the old gate read (one line per battery and entry).
            if crossing.routed {
                let key = crate::v026g::bots::nav_log::key(("zone borne", (at.x * 4.0) as i32, (at.z * 4.0) as i32, (crossing.edge.x * 4.0) as i32, (crossing.edge.z * 4.0) as i32));
                let taken = budget.reserve.taken(crossing.cost());
                self.lines.push(
                    crate::v026g::bots::nav_log::Kind::Zone,
                    Some(key),
                    crate::v026g::bots::nav_log::zone_take_line(at, crossing.edge, crossing.walk_m, &taken, budget.health()),
                );
            }
            crossing.edge
        } else {
            // [zone errand] In zones shut for now: by the dry floor its fetch waits on.
            self.zone_wait(stand, false).map_or(stand, |wait| wait.edge)
        };
        self.take_block_from(at, stand)
    }

    /// [goal floor] The floor the drive plans to for a stand at `stand` ([`crate::v026g::bots::path::goal_floor`]), when it
    /// lies off the stand by more than the no-way marks' height ([`super::super::goals::NO_WAY_UP_M`]): a stand on no floor (a prop's
    /// top `held_floors` took) is searched to the floor 1-6 m under it, and its failed searches are marked there. On level_07
    /// six bots took Collect on one battery for 60 s, each search failing at the floor 1.9 m under its stand (a zone on).
    fn stand_goal_floor(&self, stand: Vec3) -> Option<Vec3> {
        let grid = &self.tactics.world.grid;
        let floor = grid.position(crate::v026g::bots::path::goal_floor(grid, stand)?);
        ((floor.y - stand.y).abs() > super::super::goals::NO_WAY_UP_M).then_some(floor)
    }

    /// [`Self::take_block`]'s tests past the zones, for the battery lying at `at` taken from `stand` (or a crossing's dry
    /// edge, or a zone take's entry).
    fn take_block_from(&self, at: Vec3, stand: Vec3) -> Option<&'static str> {
        let num = |number| self.num(number);
        // [row 9] Within the use's reach of the eye no way is needed: the client takes on the press with the ray on the box
        // (0x2D88B1, 0x2D84C0), from wherever the body stands. The route tests refused 28 batteries to bots 0-2 m from
        // them in the 16 own-play matches of 2026-11-18 ("no way to its stand lately").
        if !self.in_use_reach(at) {
            if !self.reachable(stand, false) {
                return Some("no way to its stand");
            }
            if self.no_way_lately(stand) || self.stand_goal_floor(stand).is_some_and(|floor| self.no_way_lately(floor)) {
                return Some("no way to its stand lately");
            }
        }
        // Its taker carries it out: a sprint jump is no way (Cologne CG-11,
        // pit A). No expiry: the pocket's ways out are the grid's, and a
        // teammate's escape there counts once made (`escape::way_out`).
        if self.in_pocket(stand) && !self.escape_known(stand, true) {
            return Some(POCKET_BLOCK);
        }
        self.team
            .fallen_at(
                at,
                self.now,
                num(n::FALLS_ASIDE) as usize,
                (num(n::FALLS_WINDOW_S) * 1000.0) as u32,
                (num(n::FALLS_ASIDE_S) * 1000.0) as u32,
            )
            .then_some("the team keeps falling by it")
    }
}

/// A bot's known lying batteries and why each is no Collect candidate
/// ([`take_blocks`]), for the notes.
pub(crate) struct TakeBlocks {
    now: u32,
    /// Battery, why it is not offered (`None`: it is), the bot's ground
    /// distance to it (m).
    pub(super) list: Vec<(usize, Option<&'static str>, f32)>,
}

/// Each battery the bot believes lies about, and why it is not offered a
/// Collect of it (`None`: it is): [`Ctx::take_block`], else set aside or
/// scored out. `offered`: the bot's candidates already made this pass; a
/// battery with a Collect of it is read, not asked again (empty: all
/// asked). Empty while it carries one.
pub(crate) fn take_blocks(cx: &Ctx, offered: &[Candidate]) -> TakeBlocks {
    let mut list = Vec::new();
    if cx.view.objective().has_items() && !cx.view.objective().carries(cx.me) {
        for battery in 0..cx.view.batteries.len() {
            let Some(at) = cx.battery_lying(battery) else {
                continue;
            };
            let target = TargetRef::Battery(battery);
            // Offered already this pass (`candidates`): no block.
            let offered = offered
                .iter()
                .any(|c| c.kind == PlayKind::Collect && c.target == target);
            let why = (!offered)
                .then(|| {
                    cx.collect_block(at).or_else(|| {
                        let aside = cx.set_aside(PlayKind::Collect, target);
                        battery_candidate(cx, battery).is_none().then(|| {
                            if aside {
                                "set aside"
                            } else {
                                scored_out(cx, target)
                            }
                        })
                    })
                })
                .flatten();
            list.push((battery, why, cx.me.feet.distance_xz(at)));
        }
    }
    TakeBlocks { now: cx.now, list }
}

/// Which of Collect's considerations scored `target` out (its first 0), for
/// the note: the way's length, the bot's health, or the enemies by it.
fn scored_out(cx: &Ctx, target: TargetRef) -> &'static str {
    let play = cx.play(PlayKind::Collect);
    let (_, why) = crate::v026g::bots::curve::score(&play.considerations, |input| {
        cx.input(input, PlayKind::Collect, target)
    });
    match why.parts.last().map(|&(input, _, _)| input) {
        Some(Input::PathDist) => "scored out: its way",
        Some(Input::Health) => "scored out: hurt",
        Some(Input::EnemiesNearTarget) => "scored out: enemies by it",
        _ => "scored out",
    }
}

/// The notes for bot `place`'s [`take_blocks`] where they changed since
/// the last (kept in [`TeamKnowledge::take_blocked`]): a battery that left
/// its candidates and why, or came back, with the bot's distance to it and
/// how long it was a candidate (or out) before. A battery no longer believed
/// to lie about is dropped without a note (the knowledge's own note says
/// why).
pub(crate) fn note_take_blocks(
    team: &mut TeamKnowledge,
    place: Place,
    blocks: &TakeBlocks,
) -> Vec<String> {
    let now = blocks.now;
    let was = |battery: usize| {
        team.taking.take_blocked
            .iter()
            .find(|&&(p, b, _, _)| p == place && b == battery)
            .map(|&(_, _, why, since)| (why, since))
    };
    let held_s = |since: u32| now.saturating_sub(since) as f32 / 1000.0;
    let mut notes = Vec::new();
    let mut rows = Vec::new();
    for &(battery, why, dist) in &blocks.list {
        let before = was(battery);
        let since = match (before, why) {
            (Some((before, since)), why) if before == why => since,
            (before, Some(why)) => {
                let for_s = match before {
                    Some((None, since)) => format!(", a candidate for {:.1} s", held_s(since)),
                    Some((Some(_), since)) => format!(", out for {:.1} s", held_s(since)),
                    None => String::new(),
                };
                notes.push(format!(
                    "battery {battery} is no Collect candidate: {why} ({dist:.0} m off{for_s})"
                ));
                // Out for another reason: still out since then.
                match before {
                    Some((Some(_), since)) => since,
                    _ => now,
                }
            }
            (Some((Some(_), since)), None) => {
                notes.push(format!(
                    "battery {battery} is a Collect candidate again ({dist:.0} m off, out for {:.1} s)",
                    held_s(since)
                ));
                now
            }
            (_, None) => now,
        };
        rows.push((place, battery, why, since));
    }
    team.taking.take_blocked.retain(|&(p, _, _, _)| p != place);
    team.taking.take_blocked.extend(rows);
    notes
}
