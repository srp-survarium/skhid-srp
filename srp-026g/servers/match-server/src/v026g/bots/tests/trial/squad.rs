//! What a test player is told of the squad's falls: to let himself be shot down, to help a mate up, to lie until a mate has, and
//! to vote to skip a short scene, and
//! to say that he is ready.

use mission_rule::Stance;

use super::super::encode::Decision;
use super::acted::Acted;
use super::eyes::looks_at;
use super::player::Now;
use super::walk::Chase;
use super::*;

/// So near he goes to a fallen mate before he holds the use key, metres.
const KNEELS_M: f32 = 1.4;
/// He looks at a fallen mate so high above his feet, metres.
const BODY_M: f32 = 0.5;

/// He walks up to the nearest foe and fires at nobody, until he lies.
#[derive(Default)]
pub(super) struct Fall {
    chase: Chase,
}

impl Fall {
    pub(super) fn goes_on(&mut self, tick: u32, place: Place, sees: &Acted) -> Now {
        if sees.stance(place) != Stance::Stands {
            return Now::Done;
        }
        let body = &sees.game.bodies[place];
        let foes = sees.enemies_of(place);
        let living = foes.iter().map(|foe| sees.game.bodies[foe.place].feet);
        let nearest = living.min_by(|one, other| one.distance_xz(body.feet).total_cmp(&other.distance_xz(body.feet)));
        // Nobody to walk up to yet: they may come.
        let Some(to) = nearest else { return Now::Goes(Decision::default()) };
        let goes = self.chase.goes_on(tick, &sees.game.world.grid, body, to);
        goes.map_or_else(|| Now::Fails(format!("no way leads from {:?} to the foe at {to:?}", body.feet)), Now::Goes)
    }
}

/// The help of the player at `fallen`: for him, to lie until he is up; for the others, to get him up.
pub(super) struct Help {
    fallen: Place,
    was_down: bool,
    chase: Chase,
}

impl Help {
    pub(super) fn of(fallen: Place) -> Self {
        Self { fallen, was_down: false, chase: Chase::default() }
    }

    pub(super) fn goes_on(&mut self, tick: u32, place: Place, sees: &Acted) -> Now {
        let stands = Now::Goes(Decision::default());
        let lies = &sees.game.bodies[self.fallen];
        match sees.stance(self.fallen) {
            Stance::Stands if self.was_down => Now::Done,
            // He has not fallen: for him there is nothing to wait for.
            Stance::Stands if place == self.fallen => Now::Done,
            Stance::Stands if lies.spawned > 0 && !lies.alive => Now::Fails("he is dead".into()),
            Stance::Stands => stands,
            Stance::Dying => Now::Fails("he dies".into()),
            Stance::Rising { .. } => {
                self.was_down = true;
                stands
            }
            Stance::Down { .. } => {
                self.was_down = true;
                if place == self.fallen {
                    return stands;
                }
                let body = &sees.game.bodies[place];
                if (body.feet - lies.feet).length() > KNEELS_M {
                    let goes = self.chase.goes_on(tick, &sees.game.world.grid, body, lies.feet);
                    return goes.map_or_else(|| Now::Fails(format!("no way leads to him from {:?}", body.feet)), Now::Goes);
                }
                let turn = looks_at(body, lies.feet + Vec3::new(0.0, BODY_M, 0.0), false);
                Now::Goes(Decision { keys: key::USE, turn })
            }
        }
    }
}

/// He votes to skip the short scene that runs, as his panel does when the use key is held.
#[derive(Default)]
pub(super) struct Skip {
    has_voted: bool,
}

impl Skip {
    pub(super) fn goes_on(&mut self, place: Place, sees: &Acted) -> Now {
        match sees.scene_to_skip(place) {
            // The scene is over, or his wish is counted.
            None if self.has_voted => Now::Done,
            Some(true) => Now::Done,
            Some(false) if !self.has_voted => {
                self.has_voted = true;
                Now::Says("X".into())
            }
            None | Some(false) => Now::Goes(Decision::default()),
        }
    }
}

/// He says that he is ready once his panel asks him, and waits until the card is gone.
#[derive(Default)]
pub(super) struct Ready {
    has_said: bool,
}

impl Ready {
    pub(super) fn goes_on(&mut self, place: Place, sees: &Acted) -> Now {
        let last = sees.panel(place).iter().rev().find(|line| ["J w ", "J c ", "J -|"].iter().any(|of| line.starts_with(of)));
        match last {
            // The squad has set out, with his word or without it.
            Some(line) if line.starts_with("J -|") => Now::Done,
            Some(_) if !self.has_said => {
                self.has_said = true;
                Now::Says("J 1".into())
            }
            _ => Now::Goes(Decision::default()),
        }
    }
}
