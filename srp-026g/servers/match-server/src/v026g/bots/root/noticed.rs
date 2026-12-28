//! Whether anybody has noticed a man who lies in wait: a bot by its own gauge, a player by the same gauge run with him
//! as the one who looks. The server cannot know what a player saw, so it reckons it from his eye and his view.

use mission::words::Alert;

use super::super::Bots;
use super::super::aimpoint::{self, Part};
use super::super::alert::{Eyes, Kind};
use super::super::know::noticing::{self, GivenAway, Look, Open};
use super::super::sense::{self, Senses};
use super::super::tuning::Positive;
use super::super::view::{MatchView, Place};

impl Bots {
    /// Whether a living foe of the man at `man` has noticed him by `now` of the match's clock. It has to be asked at every
    /// look at the mission: the players' gauges fill from one to the next.
    pub(crate) fn is_noticed(&mut self, man: Place, view: &MatchView, now: u32) -> bool {
        let Some((him, side)) = view.place(man).map(|him| (him, him.side)) else {
            return false;
        };
        let (Some(tactics), Some(own)) = (self.tactics.as_ref(), self.bots.get(man).and_then(Option::as_ref)) else {
            return false;
        };
        let tuning = self.sides.tuning_of(own.scope());
        // A player looks as a calm man of no particular kind does.
        let Some(eyes) = Eyes::of(Alert::Calm, &Kind::ANY_MAN, Positive::of(1.0), &tuning.alert.eyes) else {
            return false;
        };
        let senses = Senses::unalarmed(&eyes, &tuning.alert, &tuning.sense);
        let veil = view.smoke.veil(view.clock, &tuning.smoke);
        let mut is_noticed = false;
        for foe in view.enemies_of(side).filter(|foe| foe.alive) {
            if foe.bot {
                let bot = self.bots.get(foe.place).and_then(Option::as_ref);
                is_noticed |= bot.is_some_and(|bot| bot.memory.seen(man, now, view.clock).is_some());
                continue;
            }
            let Some(far) = senses.far(foe, him) else {
                continue;
            };
            let eye = foe.eye();
            let shows = [Part::Head, Part::Chest].iter().any(|part| {
                let at = him.feet + mapdata::Vec3::new(0.0, part.height(him.crouched()), 0.0);
                !veil.hides(eye, at) && aimpoint::sight_line(&tactics.world.sight, eye, at)
            });
            if !shows {
                continue;
            }
            let is_near = (him.feet - foe.feet).length() <= noticing::NEAR_M;
            let look = Look {
                who: man,
                at: him.feet,
                time: view.clock,
                hidden: tactics.leaves.hidden(eye, him.feet, him.crouched()),
                open: Open::unseen(eyes.sure_after(far, sense::figure(him, false, &tuning.sense), &tuning.alert.eyes)),
                given_away: if is_near { GivenAway::Plainly } else { GivenAway::Not },
                expected: false,
                fired: None,
            };
            let gauge = self.players_eyes.entry(foe.place).or_default();
            is_noticed |= gauge.look(&look, false, tuning.sense.leaves_s);
        }
        is_noticed
    }
}
