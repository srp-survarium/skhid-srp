//! Research's units as the HUD shows them ([`UnitsShown`]): made once a world, at the boundary, from the world's rule
//! the way the game's own HUD is (`research_arena`'s `research_update`, the hud movie's `ResearchUnits.as` and
//! `ResearchAlert.as`; `docs/notes/research_mode.md`, "The exe" and "Research markers and aiming"). The view holds this
//! and never the rule's counts or the other team's roster, so no layer above can read more of the units than a player
//! of either team sees.

use std::num::NonZeroU16;

use research_rule::{self as rr, MAX_CAPTURE, MAX_ZONES, Params};
use survarium::v026g::match_msgs::snapshot::Research;

use super::super::side::Team;

/// A unit's ring: the capture of `team`, in thousandths (the HUD's progress, a tenth of a percent), drawn while the
/// team taking it is below full.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Ring {
    pub(crate) team: Team,
    pub(crate) permille: u16,
}

/// What the HUD shows over and under a unit besides its owner and ring.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shown {
    /// No overlay and no timer: nobody inside, or a capture that cannot move (a team inside its own full unit).
    Nothing,
    /// One team alone inside, its capture or neutralisation running: its time left, whole seconds rounded up (the
    /// timer under the unit); the HUD draws the "!" over it for the other team.
    Advancing { by: Team, left_s: NonZeroU16 },
    /// Both teams inside: the swords, and nothing moves.
    Contested,
}

/// One unit on the HUD.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct UnitShown {
    /// The unit's letter (`capture_zones[].cp_id`: 0 A, 1 B, 2 C).
    pub(crate) cp_id: u32,
    /// Its fill: the owner's colour, grey for nobody.
    pub(crate) owner: Option<Team>,
    pub(crate) ring: Option<Ring>,
    pub(crate) shown: Shown,
    /// By [`Team::index`], its own players inside, as a mask by place: the HUD's larger circle for the player inside and the
    /// teammates' markers. A team reads its own ([`Self::own_inside`]).
    inside: [u32; 2],
}

impl UnitShown {
    /// The places of `team` inside the unit (its HUD and its teammates' markers show them).
    pub(crate) fn own_inside(&self, team: Team) -> u32 {
        self.inside[team.index()]
    }
}

/// The capture time for 1, 2, 3 ... players inside (`capture_time_in_s`, ms): the mode's rule, which every player
/// knows, for reading the timer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CaptureTimes {
    ms: [u32; MAX_CAPTURE],
    len: u8,
}

impl CaptureTimes {
    fn of(params: &Params) -> Self {
        let len = (params.capture_count as usize).min(MAX_CAPTURE);
        Self { ms: params.capture_ms, len: len as u8 }
    }

    /// The whole capture with `n` players inside (the last time for more players than the table has), ms.
    pub(crate) fn with(self, n: usize) -> Option<u32> {
        let len = usize::from(self.len);
        (n > 0 && len > 0).then(|| self.ms[n.min(len) - 1])
    }
}

/// What the HUD shows of Research: the teams' scores and the units, in the config's order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct UnitsShown {
    /// The scores under the bars, whole points, by [`Team::index`].
    pub(crate) scores: [u16; 2],
    pub(crate) units: Vec<UnitShown>,
    pub(crate) captures: CaptureTimes,
}

impl UnitsShown {
    /// What the HUD shows of `rule` with the map's `params`, as the game makes it from its own rule state (the world's
    /// rule read back as the game reads a world); `None` when the rule is not one of these parameters (another unit
    /// count, a goal they do not have).
    pub(crate) fn of(rule: &Research, params: &Params) -> Option<Self> {
        let mut bytes = Vec::with_capacity(Research::len_of(rule.units.len()));
        rule.write(&mut bytes);
        let mut state = rr::State::ZERO;
        rr::read(&mut state, params, &bytes)?;
        Some(Self::of_state(&state, params))
    }

    /// What the HUD shows of the rule's own `state` with `params`: [`Self::of`] once the world's rule is read, and the
    /// bench's stand-in, which runs the rule itself.
    pub(crate) fn of_state(state: &rr::State, params: &Params) -> Self {
        let zones = (state.zone_count as usize).min(MAX_ZONES);
        let units = state
            .zones
            .iter()
            .zip(&params.zones)
            .take(zones)
            .enumerate()
            .map(|(z, (zone, def))| {
                let permille = (zone.progress / (rr::FULL / 1000)) as u16;
                let ring = zone
                    .capturing
                    .filter(|&team| permille > 0 && !(zone.owner == Some(team) && permille >= 1000))
                    .map(|team| Ring { team: team_of(team), permille });
                let [first, second] = zone.count;
                let shown = if first > 0 && second > 0 {
                    Shown::Contested
                } else {
                    let by = if first > 0 { Some(Team::First) } else if second > 0 { Some(Team::Second) } else { None };
                    let left = rr::ms_left(state, params, z).div_ceil(1000);
                    match (by, NonZeroU16::new(left.min(u32::from(u16::MAX)) as u16)) {
                        (Some(by), Some(left_s)) => Shown::Advancing { by, left_s },
                        _ => Shown::Nothing,
                    }
                };
                UnitShown {
                    cp_id: def.cp_id,
                    owner: zone.owner.map(team_of),
                    ring,
                    shown,
                    inside: [zone.present[0].0, zone.present[1].0],
                }
            })
            .collect();
        Self { scores: state.score, units, captures: CaptureTimes::of(params) }
    }
}

/// The rule's team as the bots' sides say it.
fn team_of(team: rr::Team) -> Team {
    match team {
        rr::Team::Zero => Team::First,
        rr::Team::One => Team::Second,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use survarium::v026g::match_msgs::snapshot::ResearchUnit;

    /// The shipped config's numbers: 20 / 18 / 15 ... s, three units.
    pub(crate) fn params() -> Params {
        let mut p = Params::ZERO;
        p.capture_count = 8;
        p.capture_ms = [20000, 18000, 15000, 14900, 14800, 14700, 14600, 14500];
        p.owned_count = 3;
        p.points_rate = [375, 750, 1750];
        p.target = 100 * rr::MICRO;
        p.award = 100;
        p.reach = 0.38;
        p.half_height = 0.9;
        p.zone_count = 3;
        for (z, def) in p.zones.iter_mut().enumerate().take(3) {
            def.cp_id = z as u32;
            def.shape_count = 1;
            def.shapes[0].half = [5.0, 1.8, 5.0];
            def.shapes[0].axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        }
        assert!(rr::prepare(&mut p, 500));
        p
    }

    /// A rule of three units, nobody's and empty, with `points` (millionths).
    pub(crate) fn rule(points: [u32; 2]) -> Research {
        Research {
            points,
            scores: points.map(|p| (p / rr::MICRO) as u16),
            end: None,
            entered: 0,
            units: vec![ResearchUnit::default(); 3],
        }
    }

    /// `n` players of `team` inside unit `z`, at places from `first`.
    pub(crate) fn inside(rule: &mut Research, z: usize, team: usize, first: u32, n: u8) {
        let unit = &mut rule.units[z];
        unit.counts[team] = n;
        unit.inside[team] = ((1u32 << n) - 1) << first;
        rule.entered |= unit.inside[team];
    }

    #[test]
    fn an_empty_unit_shows_its_owner_and_no_ring() {
        let mut r = rule([0, 0]);
        r.units[1].owner = 1;
        r.units[1].taking = 1;
        r.units[1].progress = rr::FULL;
        let shown = UnitsShown::of(&r, &params()).unwrap();
        assert_eq!(shown.units.len(), 3);
        let b = shown.units[1];
        assert_eq!((b.cp_id, b.owner, b.ring, b.shown), (1, Some(Team::Second), None, Shown::Nothing));
        assert_eq!(shown.units[0].owner, None);
    }

    /// One player capturing a neutral unit from nothing: no ring yet, the timer the whole 20 s; one tick on, a ring of
    /// a thousandth and 20 s still (rounded up); half way, 10 s.
    #[test]
    fn a_capture_shows_its_ring_and_time_left() {
        let mut r = rule([0, 0]);
        inside(&mut r, 0, 0, 0, 1);
        r.units[0].taking = 0;
        let start = UnitsShown::of(&r, &params()).unwrap().units[0];
        assert_eq!(start.ring, None);
        assert_eq!(start.shown, Shown::Advancing { by: Team::First, left_s: NonZeroU16::new(20).unwrap() });
        r.units[0].progress = rr::FULL / 2;
        let half = UnitsShown::of(&r, &params()).unwrap().units[0];
        assert_eq!(half.ring, Some(Ring { team: Team::First, permille: 500 }));
        assert_eq!(half.shown, Shown::Advancing { by: Team::First, left_s: NonZeroU16::new(10).unwrap() });
        assert_eq!(half.own_inside(Team::First), 1);
        assert_eq!(half.own_inside(Team::Second), 0);
    }

    /// An enemy neutralising our unit: the ring is ours, draining; the timer the time to neutral.
    #[test]
    fn a_neutralisation_shows_the_owners_ring_draining() {
        let mut r = rule([0, 0]);
        r.units[2].owner = 0;
        r.units[2].taking = 0;
        r.units[2].progress = rr::FULL * 3 / 10;
        inside(&mut r, 2, 1, 4, 2);
        let c = UnitsShown::of(&r, &params()).unwrap().units[2];
        assert_eq!(c.ring, Some(Ring { team: Team::First, permille: 300 }));
        // 30 % of an 18 s capture: 5.4 s, shown 6.
        assert_eq!(c.shown, Shown::Advancing { by: Team::Second, left_s: NonZeroU16::new(6).unwrap() });
    }

    /// Both teams inside: the swords and no timer; a team inside its own full unit: nothing.
    #[test]
    fn swords_when_both_inside_and_nothing_at_a_full_own_unit() {
        let mut r = rule([0, 0]);
        inside(&mut r, 0, 0, 0, 1);
        inside(&mut r, 0, 1, 1, 1);
        r.units[0].taking = 0;
        r.units[0].progress = rr::FULL / 4;
        assert_eq!(UnitsShown::of(&r, &params()).unwrap().units[0].shown, Shown::Contested);
        let mut r = rule([0, 0]);
        r.units[1].owner = 1;
        r.units[1].taking = 1;
        r.units[1].progress = rr::FULL;
        inside(&mut r, 1, 1, 2, 3);
        let b = UnitsShown::of(&r, &params()).unwrap().units[1];
        assert_eq!((b.ring, b.shown), (None, Shown::Nothing));
    }

    /// Fairness: two rules that differ only in how many enemies are inside, and where, at the same displayed ring and
    /// time, show the same thing but the team's own roster.
    #[test]
    fn the_enemy_count_and_roster_reach_no_one_but_by_the_timer() {
        let make = |n: u8, first: u32| {
            let mut r = rule([0, 0]);
            r.units[0].owner = 1;
            r.units[0].taking = 1;
            inside(&mut r, 0, 0, first, n);
            r
        };
        // Five and six of team 0 neutralise at 14.8 and 14.7 s a capture: at a full unit both show 15 s (the rates are
        // whole millionths a ms, so three at 15.0 s show 16).
        let mut five = make(5, 0);
        let mut six = make(6, 5);
        five.units[0].progress = rr::FULL;
        six.units[0].progress = rr::FULL;
        let (a, b) = (UnitsShown::of(&five, &params()).unwrap(), UnitsShown::of(&six, &params()).unwrap());
        assert_eq!(a.units[0].shown, Shown::Advancing { by: Team::First, left_s: NonZeroU16::new(15).unwrap() });
        assert_eq!((a.units[0].owner, a.units[0].ring, a.units[0].shown), (b.units[0].owner, b.units[0].ring, b.units[0].shown));
        assert_eq!(a.units[0].own_inside(Team::Second), b.units[0].own_inside(Team::Second));
        assert_ne!(a.units[0].own_inside(Team::First), b.units[0].own_inside(Team::First));
    }

    /// The scores are the rule's shown ones, and a rule of other parameters (two units) is none of the map's.
    #[test]
    fn the_scores_and_a_rule_of_other_parameters() {
        let r = rule([42 * rr::MICRO, 7 * rr::MICRO]);
        assert_eq!(UnitsShown::of(&r, &params()).unwrap().scores, [42, 7]);
        let mut two = rule([0, 0]);
        two.units.pop();
        assert_eq!(UnitsShown::of(&two, &params()), None);
        let captures = CaptureTimes::of(&params());
        assert_eq!((captures.with(0), captures.with(1), captures.with(2), captures.with(20)), (None, Some(20000), Some(18000), Some(14500)));
    }
}
