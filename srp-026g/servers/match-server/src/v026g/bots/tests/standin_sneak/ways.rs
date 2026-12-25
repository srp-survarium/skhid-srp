//! The ways of the sneak table: what a player does before a man at his post. The spots are told as the man has them, ahead of him and
//! aside, so that a way reads as its name does.

use std::fmt;

use mapdata::Vec3;

use crate::v026g::drive::key;

/// Where the man stands: at the end of the lane beside the wall, 70 m of it before him. From every post he looks along x.
const LANE_END: Vec3 = Vec3::new(8.0, 0.0, 32.5);
/// The same lane, 40 m of it behind him.
const LANE_MIDDLE: Vec3 = Vec3::new(45.0, 0.0, 32.5);
/// The open half, 19 m to each side of him and 38 m before him.
const OPEN_HALF: Vec3 = Vec3::new(2.0, 0.0, 20.0);
/// The open half with 18 m of it behind him.
const OPEN_MIDDLE: Vec3 = Vec3::new(20.0, 0.0, 20.0);

/// The lane, so far short of the wall's end that `m` metres ahead of him one comes out from behind it, 8 to 9 m aside.
fn by_the_wall(m: f32) -> Vec3 {
    Vec3::new(42.0 - m, 0.0, 32.5)
}

/// How the walker moves.
#[derive(Clone, Copy)]
pub(super) enum Gait {
    Sprint,
    Walk,
    CrouchWalk,
}

impl Gait {
    const ALL: [Self; 3] = [Self::Sprint, Self::Walk, Self::CrouchWalk];

    pub(super) fn keys(self) -> u32 {
        match self {
            Self::Sprint => key::FORWARD | key::SPRINT,
            Self::Walk => key::FORWARD,
            Self::CrouchWalk => key::FORWARD | key::CROUCH,
        }
    }
}

impl fmt::Display for Gait {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Sprint => "sprints",
            Self::Walk => "walks",
            Self::CrouchWalk => "crouch-walks",
        })
    }
}

/// How the walker stays where he is.
#[derive(Clone, Copy)]
pub(super) enum Stance {
    Standing,
    Crouched,
}

impl Stance {
    const ALL: [Self; 2] = [Self::Standing, Self::Crouched];

    pub(super) fn keys(self) -> u32 {
        match self {
            Self::Standing => 0,
            Self::Crouched => key::CROUCH,
        }
    }
}

impl fmt::Display for Stance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Standing => "stands",
            Self::Crouched => "crouches",
        })
    }
}

/// What the walker does that is heard once.
#[derive(Clone, Copy)]
pub(super) enum Press {
    Reload,
    Use,
    SilencedShot,
}

impl Press {
    const ALL: [Self; 3] = [Self::Reload, Self::Use, Self::SilencedShot];

    pub(super) fn keys(self) -> u32 {
        match self {
            Self::Reload => key::RELOAD,
            Self::Use => key::USE,
            Self::SilencedShot => key::FIRE,
        }
    }
}

impl fmt::Display for Press {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Reload => "reloads",
            Self::Use => "presses use",
            Self::SilencedShot => "fires a silenced gun",
        })
    }
}

/// A place as the man at his post has it, metres: so far ahead of him, and so far aside.
#[derive(Clone, Copy)]
pub(super) struct Spot {
    ahead: f32,
    aside: f32,
}

impl Spot {
    const fn ahead(ahead: f32) -> Self {
        Self { ahead, aside: 0.0 }
    }

    /// On the field, for a man at `post`.
    pub(super) fn on_field(self, post: Vec3) -> Vec3 {
        post + Vec3::new(self.ahead, 0.0, self.aside)
    }
}

/// A part of a way.
#[derive(Clone, Copy)]
pub(super) enum Leg {
    /// Straight there, his eyes on it.
    To { spot: Spot, gait: Gait },
    /// He stays where he is, his eyes on the man.
    Stay { stance: Stance, ms: u32 },
    /// He turns away from the man, so that a shot hits nobody, and presses it for a tick.
    Press(Press),
    /// He turns to the spot and fires a shot at it.
    ShootAt(Spot),
}

/// What a player does before a man at his post.
pub(super) struct Way {
    pub(super) name: String,
    /// Where the man stands.
    pub(super) post: Vec3,
    from: Spot,
    pub(super) legs: Vec<Leg>,
    /// The share of the walker that leaves and grass hide.
    pub(super) hidden: f32,
}

impl Way {
    fn new(name: String, post: Vec3, from: Spot, legs: Vec<Leg>) -> Self {
        Self { name, post, from, legs, hidden: 0.0 }
    }

    /// Where the walker begins who is `on_m` metres on his way.
    pub(super) fn start(&self, on_m: f32) -> Vec3 {
        let from = self.from.on_field(self.post);
        match self.legs.first() {
            Some(Leg::To { spot, .. }) => {
                let way = spot.on_field(self.post) - from;
                from + way * (on_m / way.length())
            }
            _ => from,
        }
    }

    /// What the man at his post looks to.
    pub(super) fn look(&self) -> Vec3 {
        Spot::ahead(20.0).on_field(self.post)
    }

    /// From `from` straight to `to`.
    fn line(name: String, post: Vec3, [from, to]: [Spot; 2], gait: Gait) -> Self {
        Self::new(name, post, from, vec![Leg::To { spot: to, gait }])
    }

    /// The same, with leaves and grass that hide this share of the walker.
    fn behind_leaves(self, hidden: f32) -> Self {
        Self { name: format!("{}, {:.0} % behind leaves", self.name, hidden * 100.0), hidden, ..self }
    }
}

/// The ways of the table, in its order.
pub(super) fn ways() -> Vec<Way> {
    let mut ways = Vec::new();
    ways.extend(Gait::ALL.map(at_his_front));
    ways.extend([5.0, 10.0, 20.0].into_iter().flat_map(|m| Gait::ALL.map(|gait| across_his_view(gait, m))));
    ways.extend(Gait::ALL.map(out_from_the_wall));
    ways.extend([10.0, 20.0].into_iter().flat_map(|m| [Gait::Sprint, Gait::Walk].map(|gait| out_and_back(gait, m))));
    ways.extend(Gait::ALL.map(at_his_back));
    // Each is clear of the distances at which the three gaits begin to be heard.
    ways.extend([2.0, 5.0, 12.0].into_iter().flat_map(|m| Gait::ALL.map(|gait| up_beside_him(gait, m))));
    ways.extend([10.0, 20.0, 40.0, 60.0].into_iter().flat_map(|m| Stance::ALL.map(|stance| ahead_of_him(stance, m, 8_000))));
    for deg in [30.0, 50.0] {
        ways.extend([10.0, 20.0].into_iter().flat_map(|m| Stance::ALL.map(|stance| aside_of_him(stance, m, deg))));
    }
    for hidden in [0.5, 1.0] {
        let gaits = [Gait::Walk, Gait::CrouchWalk].map(|gait| across_his_view(gait, 10.0));
        // Wholly hidden he is noticed after 12 s.
        ways.extend(gaits.into_iter().chain([ahead_of_him(Stance::Crouched, 10.0, 16_000)]).map(|way| way.behind_leaves(hidden)));
    }
    ways.extend(Press::ALL.into_iter().flat_map(|press| [4.0, 8.0, 15.0].map(|m| heard_once(press, m))));
    ways
}

/// Straight at him, to a metre from him: there his body stops the walker.
fn at_his_front(gait: Gait) -> Way {
    Way::line(format!("{gait} at his front from 60 m"), LANE_END, [Spot::ahead(60.0), Spot::ahead(1.0)], gait)
}

/// He looks out from behind the wall for a second.
fn out_and_back(gait: Gait, m: f32) -> Way {
    let [behind, out] = [-13.5, -7.5].map(|aside| Spot { ahead: m, aside });
    let legs = vec![Leg::To { spot: out, gait }, Leg::Stay { stance: Stance::Standing, ms: 1_000 }, Leg::To { spot: behind, gait }];
    Way::new(format!("{gait} out for a second and back, {m} m ahead"), by_the_wall(m), behind, legs)
}

/// From behind him until they are level: there he hears him and does not see him.
fn up_beside_him(gait: Gait, m: f32) -> Way {
    Way::line(format!("{gait} up beside him, {m} m off"), OPEN_MIDDLE, [-15.0, 0.0].map(|ahead| Spot { ahead, aside: m }), gait)
}

fn at_his_back(gait: Gait) -> Way {
    Way::line(format!("{gait} at his back from 30 m"), LANE_MIDDLE, [Spot::ahead(-30.0), Spot::ahead(-1.0)], gait)
}

fn across_his_view(gait: Gait, m: f32) -> Way {
    Way::line(format!("{gait} across his view at {m} m"), OPEN_HALF, [-18.0, 18.0].map(|aside| Spot { ahead: m, aside }), gait)
}

fn out_from_the_wall(gait: Gait) -> Way {
    Way::line(format!("{gait} out from behind a wall, 10 m ahead"), by_the_wall(10.0), [-22.0, 6.0].map(|aside| Spot { ahead: 10.0, aside }), gait)
}

fn ahead_of_him(stance: Stance, m: f32, ms: u32) -> Way {
    Way::new(format!("{stance} {m} m ahead"), LANE_END, Spot::ahead(m), vec![Leg::Stay { stance, ms }])
}

/// `deg` degrees off the way he looks.
fn aside_of_him(stance: Stance, m: f32, deg: f32) -> Way {
    let (aside, ahead) = deg.to_radians().sin_cos();
    let from = Spot { ahead: ahead * m, aside: aside * m };
    Way::new(format!("{stance} {m} m off, {deg} degrees aside"), OPEN_HALF, from, vec![Leg::Stay { stance, ms: 8_000 }])
}

fn heard_once(press: Press, m: f32) -> Way {
    Way::new(format!("{press} {m} m behind him"), LANE_MIDDLE, Spot::ahead(-m), vec![Leg::Press(press)])
}

/// Where the man stands for the shots into the wall: it is 5 m ahead of him.
const BEFORE_THE_WALL: Vec3 = Vec3::new(35.0, 0.0, 12.0);

/// The ways that only a man on watch is asked about.
pub(super) fn watch_ways() -> Vec<Way> {
    // A sprint 14 m off is heard at a distance from which a grenade can be thrown.
    let mut ways = vec![up_beside_him(Gait::Sprint, 14.0)];
    // From 25 m behind him, past him into the wall ahead: so far beside him the bullet strikes it.
    ways.extend([(1.0, "passes him by 1 m"), (3.5, "strikes 6 m from him"), (7.0, "strikes 9 m from him"), (12.0, "strikes 13 m from him")].map(|(aside, what)| {
        let at = Spot { ahead: 5.0, aside };
        Way::new(format!("a silenced shot from 25 m behind him {what}"), BEFORE_THE_WALL, Spot::ahead(-25.0), vec![Leg::ShootAt(at)])
    }));
    ways
}
