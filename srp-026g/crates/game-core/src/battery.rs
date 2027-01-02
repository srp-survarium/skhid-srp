//! A battery: what who carries it does with it, one thing after another, who may take one, and what the containers of the
//! two teams give and take (0.26g `victory_item_core`, 0x300690 to 0x301DE0, its states, 0x338930 and 0x344730, and
//! `victory_items_container_core`, 0x31CB10). To strike with one is ours (patch 143, `docs/notes/battery-hit.md`).

use engine_math::Vec3;

/// A kind of strike. Who strikes again strikes in the other way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strike {
    /// Both arms push the battery out.
    Ram,
    /// The right arm shoves its right end forward about the left hand.
    Shove,
}

/// How far ahead of the eye a strike's battery lands, m: the ram's front at the end of its push, 0.045 s after its strike (at
/// the strike itself, the push's fastest moment, it is 5 cm short of that and 7 cm lower); the shove's reaches 0.6 m ahead.
const FACE: f32 = 0.7;

impl Strike {
    /// The first that a carrier strikes is the first.
    pub const ALL: [Strike; 2] = [Strike::Ram, Strike::Shove];

    fn next(self) -> Strike {
        match self {
            Strike::Ram => Strike::Shove,
            Strike::Shove => Strike::Ram,
        }
    }

    /// Where it may land on the plane square to the look [`FACE`] ahead, (right, up) m: 5 x 3 points over where its battery
    /// does, nearest the look first, left before right: a fixed order, so every game picks the same ray. Where the battery
    /// is on that plane, posed as the game mixes it (scripts/battery-hit/preview.py):
    /// - the ram's, at the end of its push: 0.38 m left to 0.27 m right, 0.06 to 0.35 m below the look: 0.6 m wide around
    ///   the look, from it down to the battery's lower edge;
    /// - the shove's right end, which lands: 0.30 to 0.42 m right of the look, its left end the pivot before the carrier's
    ///   left side, at the ram's height: the ram's grid one column to the right.
    const fn grid(self) -> [(f32, f32); 15] {
        match self {
            Strike::Ram => [
                (0.0, 0.0),
                (-0.15, 0.0),
                (0.15, 0.0),
                (0.0, -0.175),
                (-0.15, -0.175),
                (0.15, -0.175),
                (-0.3, 0.0),
                (0.3, 0.0),
                (-0.3, -0.175),
                (0.3, -0.175),
                (0.0, -0.35),
                (-0.15, -0.35),
                (0.15, -0.35),
                (-0.3, -0.35),
                (0.3, -0.35),
            ],
            Strike::Shove => [
                (0.0, 0.0),
                (-0.15, 0.0),
                (0.15, 0.0),
                (0.0, -0.175),
                (-0.15, -0.175),
                (0.15, -0.175),
                (0.3, 0.0),
                (0.3, -0.175),
                (0.0, -0.35),
                (-0.15, -0.35),
                (0.15, -0.35),
                (0.45, 0.0),
                (0.3, -0.35),
                (0.45, -0.175),
                (0.45, -0.35),
            ],
        }
    }

    /// Its rays from the eye whose rows are `right`, `up` and `forward` (unit): through each point of its grid, in its
    /// order, the first the look itself. Each is cast the bullet's own length (the gun's melee distance, 1.7 m: 1.0 m past
    /// the plane on the look), so the bullet reaches what its ray found.
    pub fn rays(self, right: [f32; 3], up: [f32; 3], forward: [f32; 3]) -> impl Iterator<Item = [f32; 3]> {
        self.grid().into_iter().map(move |(x, y)| {
            if (x, y) == (0.0, 0.0) {
                return forward;
            }
            let ray = [0, 1, 2].map(|i| forward[i] * FACE + right[i] * x + up[i] * y);
            let length = core::f32::math::sqrt(ray[0] * ray[0] + ray[1] * ray[1] + ray[2] * ray[2]);
            ray.map(|v| v / length)
        })
    }
}

/// What a battery's carrier does with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Take,
    /// Until they strike so, or take something else.
    Carry(Strike),
    Put,
    /// The clip up to the strike,
    Swing(Strike),
    /// and back from it.
    Recover(Strike),
}

/// What a carrier does with it, as the game's own three things: to strike with it is a way to carry it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Take,
    Carry,
    Put,
}

impl Kind {
    /// Whether something else can be in the hands now. `over` is whether its clip is.
    pub fn lets_go(self, over: bool, alive: bool) -> bool {
        match self {
            Kind::Take => false,
            Kind::Put => over,
            Kind::Carry => !alive,
        }
    }
}

/// The carrier, as the machine asks for them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Carrier {
    pub alive: bool,
    /// They want something else in their hands.
    pub switches: bool,
    /// They want to strike, and can.
    pub strikes: bool,
}

impl Action {
    /// In the order that a world counts them in.
    pub const ALL: [Action; 8] = [
        Action::Take,
        Action::Carry(Strike::Ram),
        Action::Put,
        Action::Swing(Strike::Ram),
        Action::Recover(Strike::Ram),
        Action::Carry(Strike::Shove),
        Action::Swing(Strike::Shove),
        Action::Recover(Strike::Shove),
    ];

    /// Whether it lasts as long as a clip.
    pub fn has_clip(self) -> bool {
        !matches!(self, Action::Carry(_))
    }

    pub fn kind(self) -> Kind {
        match self {
            Action::Take => Kind::Take,
            Action::Put => Kind::Put,
            Action::Carry(_) | Action::Swing(_) | Action::Recover(_) => Kind::Carry,
        }
    }

    /// Whether it goes on whatever its carrier is about: its clip is not over yet.
    pub fn waits(self, over: bool) -> bool {
        self.has_clip() && !over
    }

    /// What comes now, if this does not go on. `over` is whether its clip is.
    pub fn next(self, over: bool, carrier: Carrier) -> Option<Action> {
        if self.waits(over) {
            return None;
        }
        match self {
            Action::Take => Some(Action::Carry(Strike::Ram)),
            Action::Put => None,
            _ if carrier.alive && carrier.switches => Some(Action::Put),
            Action::Carry(strike) => (carrier.alive && carrier.strikes).then_some(Action::Swing(strike)),
            Action::Swing(strike) => Some(Action::Recover(strike)),
            Action::Recover(strike) => Some(Action::Carry(strike.next())),
        }
    }

    /// Whether the battery falls from the hands if it leaves them now.
    pub fn may_fall(self, alive: bool) -> bool {
        self == Action::Put || !alive
    }

    /// Whether something else can be in the hands now.
    pub fn lets_go(self, over: bool, alive: bool) -> bool {
        self.kind().lets_go(over, alive)
    }
}

/// Somebody who looks at a battery or a container.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hands {
    /// They carry a battery already.
    pub carry: bool,
    pub broken: bool,
    /// They sprint with what they hold.
    pub sprint: bool,
}

/// What a battery that lies somewhere is to them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lying {
    Free,
    /// They have one.
    OneIsEnough,
    BrokenArms,
    Sprinting,
}

pub fn lying(hands: Hands) -> Lying {
    match hands {
        Hands { carry: true, .. } => Lying::OneIsEnough,
        Hands { broken: true, .. } => Lying::BrokenArms,
        Hands { sprint: true, .. } => Lying::Sprinting,
        _ => Lying::Free,
    }
}

/// What a container is to them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stored {
    /// Their team's: they put theirs in.
    PutIn,
    /// The other team's: they steal one.
    Steal,
    BrokenArms,
    Nothing,
}

pub fn stored(own: bool, empty: bool, hands: Hands) -> Stored {
    match (own, hands) {
        (true, Hands { carry, .. }) => {
            if carry {
                Stored::PutIn
            } else {
                Stored::Nothing
            }
        }
        (false, Hands { carry: true, .. } | Hands { sprint: true, .. }) => Stored::Nothing,
        (false, _) if empty => Stored::Nothing,
        (false, Hands { broken: true, .. }) => Stored::BrokenArms,
        (false, _) => Stored::Steal,
    }
}

/// Whether what somebody uses is still at hand: their eyes were so far over their feet when they looked at this point.
/// `reach`: how far they may go from it, m. That is a setting of the game's (`usable_objects_detection_distance`), which
/// it reads when it asks: whoever calls hands in what the game has now, never a number of their own.
pub fn is_near(feet: Vec3, eyes: Vec3, point: Vec3, reach: f32) -> bool {
    let away = point - (eyes + feet);
    reach >= core::f32::math::sqrt(away.z * away.z + away.x * away.x + away.y * away.y)
}

/// Under this height a battery fell out of the map, m: it is back where it lay.
pub const BOTTOM: f32 = -128.0;

/// How much faster a battery flies out of a dead carrier's hands than they moved.
pub const THROWN: f32 = 10.0;

#[cfg(test)]
mod tests {
    use super::*;

    const WAITS: Carrier = Carrier { alive: true, switches: false, strikes: false };
    const SWITCHES: Carrier = Carrier { switches: true, strikes: true, ..WAITS };
    const STRIKES: Carrier = Carrier { strikes: true, ..WAITS };
    const DEAD: Carrier = Carrier { alive: false, ..SWITCHES };
    const EMPTY: Hands = Hands { carry: false, broken: false, sprint: false };

    #[test]
    fn nothing_ends_before_its_clip() {
        for action in Action::ALL.into_iter().filter(|action| action.has_clip()) {
            for carrier in [WAITS, SWITCHES, STRIKES, DEAD] {
                assert_eq!(action.next(false, carrier), None);
            }
        }
    }

    #[test]
    fn a_battery_is_taken_carried_and_put() {
        assert_eq!(Action::Take.next(true, SWITCHES), Some(Action::Carry(Strike::Ram)));
        for strike in Strike::ALL {
            assert_eq!(Action::Carry(strike).next(false, WAITS), None);
            assert_eq!(Action::Carry(strike).next(false, SWITCHES), Some(Action::Put));
            assert_eq!(Action::Carry(strike).next(false, DEAD), None);
        }
        assert_eq!(Action::Put.next(true, SWITCHES), None);
    }

    #[test]
    fn strikes_take_turns() {
        let mut action = Action::Carry(Strike::Ram);
        let mut did = Vec::new();
        for _ in 0..6 {
            action = action.next(true, STRIKES).unwrap();
            did.push(action);
        }
        use Strike::{Ram, Shove};
        let round = [Action::Swing(Ram), Action::Recover(Ram), Action::Carry(Shove), Action::Swing(Shove),
                     Action::Recover(Shove)];
        assert_eq!(did[..5], round);
        assert_eq!(did[5], Action::Carry(Ram));
        assert_eq!(Action::Swing(Shove).next(true, SWITCHES), Some(Action::Put));
        assert_eq!(Action::Recover(Shove).next(true, SWITCHES), Some(Action::Put));
        // a dead one's clip goes on to where nobody strikes
        assert_eq!(Action::Swing(Ram).next(true, DEAD), Some(Action::Recover(Ram)));
    }

    #[test]
    fn it_falls_out_of_dead_hands_or_when_it_is_put() {
        for action in Action::ALL {
            assert_eq!(action.may_fall(true), action == Action::Put);
            assert!(action.may_fall(false));
            assert!(!action.lets_go(false, true));
            assert_eq!(action.lets_go(true, true), action == Action::Put);
            assert_eq!(action.lets_go(false, false), !matches!(action, Action::Take | Action::Put));
        }
    }

    #[test]
    fn one_who_can_takes_it() {
        assert_eq!(lying(EMPTY), Lying::Free);
        assert_eq!(lying(Hands { sprint: true, ..EMPTY }), Lying::Sprinting);
        assert_eq!(lying(Hands { sprint: true, broken: true, ..EMPTY }), Lying::BrokenArms);
        assert_eq!(lying(Hands { sprint: true, broken: true, carry: true }), Lying::OneIsEnough);
    }

    #[test]
    fn a_container_takes_its_teams_and_loses_them_to_the_other() {
        let all = Hands { sprint: true, broken: true, carry: true };
        assert_eq!([stored(true, true, all), stored(true, false, EMPTY)], [Stored::PutIn, Stored::Nothing]);
        assert_eq!([stored(false, false, EMPTY), stored(false, true, EMPTY)], [Stored::Steal, Stored::Nothing]);
        assert_eq!(stored(false, false, Hands { carry: true, ..EMPTY }), Stored::Nothing);
        assert_eq!(stored(false, false, Hands { broken: true, ..EMPTY }), Stored::BrokenArms);
        assert_eq!(stored(false, false, Hands { broken: true, sprint: true, ..EMPTY }), Stored::Nothing);
    }

    #[test]
    fn two_metres_are_near() {
        let eyes = Vec3::new(0.0, 1.5, 0.0);
        assert!(is_near(Vec3::new(1.0, 0.0, 0.0), eyes, Vec3::new(3.0, 1.5, 0.0), 2.0));
        assert!(!is_near(Vec3::new(1.0, 0.0, 0.0), eyes, Vec3::new(3.01, 1.5, 0.0), 2.0));
        assert!(!is_near(Vec3::new(1.0, 0.0, 0.0), eyes, Vec3::new(3.0, 1.5, 0.0), 1.8));
        assert!(!is_near(Vec3::new(f32::NAN, 0.0, 0.0), eyes, eyes, 2.0));
    }

    #[test]
    fn a_strikes_rays_start_on_the_look_and_cover_its_grid() {
        let (right, up, forward) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
        for strike in Strike::ALL {
            let rays: Vec<[f32; 3]> = strike.rays(right, up, forward).collect();
            assert_eq!(rays.len(), 15);
            assert_eq!(rays[0], forward, "the look first, as the gun-stock hit");
            for ray in &rays {
                assert!((ray[0] * ray[0] + ray[1] * ray[1] + ray[2] * ray[2] - 1.0).abs() < 1e-6);
            }
            // each crosses the plane at its grid point
            for (ray, (x, y)) in rays.iter().zip(strike.grid()) {
                assert!((ray[0] / ray[2] * FACE - x).abs() < 1e-6 && (ray[1] / ray[2] * FACE - y).abs() < 1e-6);
            }
            assert!(rays.iter().all(|ray| ray[1] <= 0.0), "from the look down");
        }
    }

    #[test]
    fn a_strikes_grid_is_five_by_three_nearest_the_look_first() {
        let columns = |strike| match strike {
            Strike::Ram => [-0.3, -0.15, 0.0, 0.15, 0.3],
            Strike::Shove => [-0.15, 0.0, 0.15, 0.3, 0.45],
        };
        for strike in Strike::ALL {
            let grid = strike.grid();
            for x in columns(strike) {
                for y in [0.0, -0.175, -0.35] {
                    assert_eq!(grid.iter().filter(|point| **point == (x, y)).count(), 1, "{strike:?} ({x}, {y})");
                }
            }
            let far = |(x, y): (f32, f32)| x * x + y * y;
            for pair in grid.windows(2) {
                // nearer first; as near, left before right (a hair of tolerance)
                assert!(far(pair[0]) < far(pair[1]) + 1e-6, "{strike:?} {pair:?}");
                if (far(pair[0]) - far(pair[1])).abs() < 1e-6 {
                    assert!(pair[0].0 < pair[1].0, "{strike:?} {pair:?}");
                }
            }
        }
    }
}
