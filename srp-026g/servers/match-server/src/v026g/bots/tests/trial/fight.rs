//! How a test player fights a group: he goes to the nearest of them until he sees one, stands, raises his sights and shoots while they are on
//! the man. A plain shot, who takes no cover and leads nobody: what he can win, a person can.

use std::collections::BTreeSet;

use mission::{Mission, Name};

use super::super::encode::Decision;
use super::super::pitch::Pitch;
use super::acted::Acted;
use super::eyes::{elevation_to, turn_to};
use super::player::Now;
use super::walk::Chase;
use super::*;

/// He shoots at nobody farther off, metres.
const SHOOTS_M: f32 = 60.0;
/// From the sight of a man to the first shot at him, ms.
const REACTS_MS: u32 = 500;
/// So far he turns in a tick at the most, radians: some 230 degrees a second.
const TURNS_RAD: f32 = 0.2;
/// He shoots while his sights are no farther than this from the middle of the man, metres.
const OFF_M: f32 = 0.3;

pub(super) struct Fight {
    group: Name,
    until: Until,
    /// After the nearest of them.
    chase: Chase,
    shooting: Shooting,
}

/// When the fight with a group is over.
enum Until {
    /// When none of them is left.
    NoneIsLeft,
    /// When so many of them have fallen in it.
    Fallen(Fallen),
}

/// The count of those who fall while the fight goes on: who lay dead as it began is none of them.
pub(super) struct Fallen {
    wanted: u8,
    /// Who was seen on his feet and is not yet counted.
    standing: BTreeSet<Place>,
    count: usize,
}

impl Fallen {
    pub(super) fn new(wanted: u8) -> Self {
        Self { wanted, standing: BTreeSet::new(), count: 0 }
    }

    /// Takes who of them lives and who lies dead now; true: enough have fallen.
    pub(super) fn is_enough(&mut self, alive: &[Place], dead: &[Place]) -> bool {
        self.count += dead.iter().filter(|man| self.standing.remove(man)).count();
        self.standing.extend(alive);
        self.count >= usize::from(self.wanted)
    }
}

/// His gun on whichever foe he sees.
#[derive(Default)]
pub(super) struct Shooting {
    /// The man he sees, and since when.
    sees: Option<(Place, u32)>,
}

impl Fight {
    pub(super) fn with(group: Name) -> Self {
        Self { group, until: Until::NoneIsLeft, chase: Chase::default(), shooting: Shooting::default() }
    }

    /// A fight that is broken off when `kill` more of them have fallen.
    pub(super) fn until_fallen(group: Name, kill: u8) -> Self {
        Self { until: Until::Fallen(Fallen::new(kill)), ..Self::with(group) }
    }

    pub(super) fn goes_on(&mut self, tick: u32, place: Place, mission: &Mission, sees: &Acted) -> Now {
        let bodies = &sees.game.bodies;
        let men = sees.places_of(mission, &self.group);
        let (alive, dead): (Vec<Place>, Vec<Place>) = men.into_iter().filter(|&man| bodies[man].spawned > 0).partition(|&man| bodies[man].alive);
        if let Until::Fallen(fallen) = &mut self.until
            && fallen.is_enough(&alive, &dead)
        {
            return Now::Done;
        }
        if alive.is_empty() {
            // They may come yet.
            return if dead.is_empty() { Now::Goes(Decision::default()) } else { Now::Done };
        }
        let body = &bodies[place];
        let far = |man: &Place| bodies[*man].feet.distance_xz(body.feet);
        let nearest = |men: &mut dyn Iterator<Item = Place>| men.min_by(|one, other| far(one).total_cmp(&far(other)));
        // Whoever else shoots at him he shoots at too.
        if let Some(shoots) = self.shooting.at_a_foe(tick, place, sees) {
            return Now::Goes(shoots);
        }
        let to = bodies[nearest(&mut alive.into_iter()).expect("one who lives")].feet;
        let goes = self.chase.goes_on(tick, &sees.game.world.grid, body, to);
        goes.map_or_else(|| Now::Fails(format!("no way leads from {:?} to the man at {to:?}", body.feet)), Now::Goes)
    }
}

impl Shooting {
    /// What he does to shoot the nearest foe whom he sees; None: he sees none.
    pub(super) fn at_a_foe(&mut self, tick: u32, place: Place, sees: &Acted) -> Option<Decision> {
        let bodies = &sees.game.bodies;
        let body = &bodies[place];
        let far = |man: &Place| bodies[*man].feet.distance_xz(body.feet);
        let is_seen = |man: &Place| far(man) <= SHOOTS_M && sees.game.world.sight.visible(Game::eye(body), Game::chest(&bodies[*man]));
        let foes = sees.enemies_of(place).into_iter().map(|foe| foe.place).filter(|&foe| bodies[foe].alive);
        let Some(man) = foes.filter(is_seen).min_by(|one, other| far(one).total_cmp(&far(other))) else {
            self.sees = None;
            return None;
        };
        Some(self.at(tick, man, body, &bodies[man]))
    }

    fn at(&mut self, tick: u32, man: Place, body: &Body, his: &Body) -> Decision {
        let since = self.sees.filter(|(seen, _)| *seen == man).map_or(tick, |(_, since)| since);
        self.sees = Some((man, since));
        let chest = Game::chest(his);
        // The gun's kick has taken his view up, and he draws it down again.
        let (view, wanted) = (body.view_elevation(), elevation_to(body, chest));
        let yaw = turn_to(body, chest);
        let off_m = yaw.hypot(wanted - view) * (chest - Game::eye(body)).length();
        let fires = off_m <= OFF_M && tick >= since + REACTS_MS;
        let turn = (yaw.clamp(-TURNS_RAD, TURNS_RAD), Pitch::of_elevation(wanted).units() - Pitch::of_elevation(view).units());
        Decision { keys: key::AIM | if fires { key::FIRE } else { 0 }, turn }
    }
}

#[test]
fn a_fight_is_broken_off_when_so_many_more_have_fallen() {
    let mut fallen = Fallen::new(2);
    // One who lay dead as the fight began is not counted.
    assert!(!fallen.is_enough(&[1, 2, 3], &[0]));
    assert!(!fallen.is_enough(&[1, 3], &[0, 2]));
    // One who is counted once is not counted again, and one who came later counts.
    assert!(!fallen.is_enough(&[1, 3, 4], &[0, 2]));
    assert!(fallen.is_enough(&[1, 3], &[0, 2, 4]));
}
