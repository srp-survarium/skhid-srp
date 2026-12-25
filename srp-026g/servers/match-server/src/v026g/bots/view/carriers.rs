//! Who carries a battery: a world says one is carried, not by whom. The uses pressed near it ([`UsePress`]) make the candidates, and
//! the believed carrier changes when his put-ins fail or he dies ([`Carry`]; the parent's documentation, "Carriers").

use mapdata::Vec3;

use super::{ArtefactOnMap, Place, Tracker};
use super::moment::BatteryState;
use super::super::body::Carried;
use super::super::side::{Side, Team};

/// The carriers' numbers. Each is a GUESS unless it says otherwise;
/// measured on the battery bench (`real_bot_cost`) and the whole-match
/// soaks, which check the belief against the stand-in's truth (`carry:`
/// lines), and on the audit's match 0x4da3b51d.
///
/// A use this near a battery (feet, metres), this recently (ms), makes the
/// user a candidate for its carrier.
const CARRIER_USE_M: f32 = 4.0;
const CARRIER_USE_MS: u32 = 6_000;
/// The uses kept of each place.
const USES_KEPT: usize = 4;
/// A container's use box's middle over its place (`plays::Look::use_box`), metres. A lying battery's place is its box's
/// centre already (`docs/notes/using_the_world.md`): its use point is the place itself.
const USE_BOX_UP_M: f32 = 1.0;
/// A candidate's cost, metres: how far its use's ray passed the battery,
/// and this share of how far its feet were from it (the ray tells most:
/// a take passes within a fifth of a metre, a put-in at a container a
/// metre or more off a battery lying beside it)...
const CARRIER_FEET_SHARE: f32 = 0.25;
/// ... this more for a use pressed this long before the last world that
/// showed the battery lying (a take is instant on the key)...
const CARRIER_STALE_MS: u32 = 1_000;
const CARRIER_STALE_COST: f32 = 1.0;
/// ... and for a player who pressed no use within this of it, this more
/// than his distance (the old rule's nearest within 6 m).
const CARRIER_NEAR_M: f32 = 6.0;
const CARRIER_UNPRESSED_COST: f32 = 3.0;
/// The other candidates kept, likeliest first.
const CARRIER_OTHERS: usize = 4;
/// The believed carrier's uses at his own container (feet within this of
/// it, metres): after this many, each followed by a world this long after
/// it still showing the battery carried, he does not carry it, if another
/// candidate whose own use met the battery may (a put-in is a use on the
/// key; the PutIn play presses two a play, and is taken again).
/// The wait covers the put (`states[2].put_time` 0.6 s; the battery goes
/// in at its end) and the world's lag: at 1.5 s, in the owner's Cologne
/// match of 2026-10-24 the belief moved off the real carrier 1 s before
/// each of 3 put-ins went in, once to a bot 8 m off that had pressed
/// nothing (GUESS, 0.6 s + 2 s + slack).
const PUT_IN_NEAR_M: f32 = 2.5;
const PUT_IN_FAILS: usize = 3;
const PUT_IN_SEEN_MS: u32 = 3_000;
/// A believed carrier died, and the battery stayed carried this long
/// after: another candidate has it (the drop shows in the world after the
/// death's, about a second on).
const DEAD_CARRY_MS: u32 = 2_500;
/// A battery that fell this far from its believed carrier was not his
/// (a note), metres.
const FELL_OFF_M: f32 = 4.0;

/// A use pressed: when, where the feet were, and its ray (the eye and the
/// view's way).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct UsePress {
    pub(super) time: u32,
    pub(super) feet: Vec3,
    pub(super) eye: Vec3,
    pub(super) dir: Vec3,
}

impl UsePress {
    /// How far the use's ray, `ray_m` long, passes `point`, metres.
    fn miss(&self, point: Vec3, ray_m: f32) -> f32 {
        let along = (point - self.eye).dot(self.dir).clamp(0.0, ray_m);
        (self.eye + self.dir * along - point).length()
    }

    /// Whether `point` lies past the end of the use's ray: its length (`ray_m`) decides the miss.
    fn ends_short_of(&self, point: Vec3, ray_m: f32) -> bool {
        (point - self.eye).dot(self.dir) > ray_m
    }
}

/// What the view believes of a carried battery's carrier.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Carry {
    pub(super) carrier: Option<Place>,
    /// Who else may have it, likeliest first, and whether their own use
    /// met it (else only near it).
    others: Vec<(Place, bool)>,
    /// Who it is not with: their put-ins failed, or they died and it
    /// stayed carried.
    not_with: Vec<Place>,
    /// The believed carrier's uses at his own container, ms.
    put_ins: Vec<u32>,
    /// Its believed carrier died, at the world's time.
    died: Option<u32>,
}

/// A candidate for a carrier: its cost, and its use's ray's miss and its
/// distance.
#[derive(Clone, Copy, Debug)]
pub(super) struct Candidate {
    place: Place,
    cost: f32,
    miss: Option<f32>,
    distance: f32,
}

impl Tracker {
    /// A use of `place`: kept, and if he is believed to carry a battery
    /// and stands at his own container, a put-in of it.
    pub(super) fn used(&mut self, place: Place, press: UsePress) {
        let Some(state) = self.places.get_mut(place) else {
            return;
        };
        if state.uses.len() >= USES_KEPT {
            state.uses.pop_front();
        }
        state.uses.push_back(press);
        let side = state.side;
        let home = self
            .containers
            .iter()
            .any(|&(team, at)| Side::Team(team) == side && at.distance_xz(press.feet) <= PUT_IN_NEAR_M);
        if !home {
            return;
        }
        for (carry, battery) in self.carries.iter_mut().zip(&self.batteries) {
            if carry.carrier == Some(place) && matches!(battery, BatteryState::Carried(_)) {
                carry.put_ins.push(press.time);
            }
        }
    }

    /// Who is believed to carry `battery` (a soak checks it against its
    /// stand-in's truth).
    pub(crate) fn carrier(&self, battery: usize) -> Option<Place> {
        self.carries.get(battery).and_then(|carry| carry.carrier)
    }

    /// Who has a mission's thing in both hands from now on; none: nobody.
    pub(crate) fn thing_is_in_hands(&mut self, place: Option<Place>) {
        self.thing_in_hands = place;
    }

    /// What `place` has taken up: the artefact, if everyone's maps name him, a mission's thing, which is the game's battery, or
    /// else the battery he is believed to carry.
    pub(super) fn carried_by(&self, place: Place) -> Carried {
        if self.thing_in_hands == Some(place) {
            return Carried::Battery(0);
        }
        let carrier = self.hunt.and_then(|hunt| hunt.round.artefact()).and_then(ArtefactOnMap::carrier);
        if carrier == Some(place) { Carried::Artefact } else { self.believed_carry(place).into() }
    }

    /// The battery `place` is believed to carry, by its number.
    fn believed_carry(&self, place: Place) -> Option<usize> {
        self.carries.iter().position(|carry| carry.carrier == Some(place))
    }

    /// The carriers, from a world's batteries (`self.batteries` is still
    /// the world before's) and, by place, who the world names carrying one (`holders`, [`WorldFacts::holders`]).
    pub(super) fn carriers_seen(&mut self, batteries: &[BatteryState], holders: &[Option<Carried>], time: u32) {
        let holds = |place: Place| Some(holders.get(place).copied().flatten()?.battery().is_some());
        self.carries.resize_with(batteries.len(), Carry::default);
        // Batteries no longer carried; and their carriers' deaths.
        for (battery, state) in batteries.iter().enumerate() {
            let before = self.batteries.get(battery).copied();
            if !matches!(state, BatteryState::Carried(_)) {
                if let (BatteryState::Free(at), Some(BatteryState::Carried(_))) = (state, before)
                    && let Some(carrier) = self.carries[battery].carrier
                    && let Some(feet) = self.feet(carrier)
                    && feet.distance_xz(*at) > FELL_OFF_M
                {
                    self.notes.push(format!(
                        "battery {battery} fell {:.1} m from player {carrier}, believed its carrier",
                        feet.distance_xz(*at)
                    ));
                }
                self.carries[battery] = Carry::default();
                continue;
            }
            let carry = &mut self.carries[battery];
            if let Some(carrier) = carry.carrier
                && !self.places[carrier].lives_since(self.batteries_time)
            {
                // A carrier who died has dropped it (the next world says
                // where), unless it was not his.
                carry.carrier = None;
                carry.not_with.push(carrier);
                carry.died = Some(time);
            }
        }
        // Batteries picked up since the world before.
        let mut picked = Vec::new();
        for (battery, state) in batteries.iter().enumerate() {
            if !matches!(state, BatteryState::Carried(_)) {
                continue;
            }
            let (point, thieves_of) = match self.batteries.get(battery).copied() {
                Some(BatteryState::Free(at)) => (at, None),
                Some(BatteryState::Home(id)) => match self.containers.get(usize::from(id)) {
                    Some(&(team, at)) => (at + Vec3::new(0.0, USE_BOX_UP_M, 0.0), Some(team)),
                    None => continue,
                },
                _ => continue,
            };
            let mut candidates = self.candidates(point, thieves_of, holders, time);
            let carry = &mut self.carries[battery];
            *carry = Carry::default();
            if candidates.is_empty() {
                self.notes.push(format!(
                    "battery {battery} picked up by nobody known near it"
                ));
                continue;
            }
            let best = candidates.remove(0);
            carry.carrier = Some(best.place);
            picked.push((battery, best.place));
            carry.others = candidates
                .iter()
                .map(|c| (c.place, c.miss.is_some()))
                .take(CARRIER_OTHERS)
                .collect();
            let others: Vec<String> = candidates
                .iter()
                .take(CARRIER_OTHERS)
                .map(|c| format!("{} ({:.1})", c.place, c.cost))
                .collect();
            self.notes.push(format!(
                "battery {battery} picked up by {}: {}, {:.1} m away; the others near: {}",
                best.place,
                best.miss
                    .map_or("pressed no use".to_string(), |miss| format!(
                        "its use's ray {miss:.2} m off it"
                    )),
                best.distance,
                if others.is_empty() {
                    "none".to_string()
                } else {
                    others.join(", ")
                },
            ));
        }
        // One who picked up a battery did not have another (the game
        // gives a battery only to a player carrying nothing:
        // `victory_item_core::can_use` 0x300710): he is no other candidate
        // for any other carry, even once he has put his own in. In
        // 0x1b8ee975 one world showed batteries 6 and 8 picked up by bots
        // 6 and 4 side by side; bot 4 put 8 in, bot 6's put-ins failed, and
        // battery 6 was believed bot 4's for 35 s while bot 6 carried it.
        for &(battery, place) in &picked {
            for (other, carry) in self.carries.iter_mut().enumerate() {
                if other != battery {
                    carry.others.retain(|&(p, _)| p != place);
                }
            }
        }
        // [Gap 2] Beliefs the world rules out: every world names who carries a battery (`m_carried_item`), not which one
        // (the rule writes a carried battery with no carrier). A believed carrier the world shows carrying nothing does
        // not have it: the battery goes to one who carries and is believed to carry nothing, its own candidates first,
        // else the only such place; with two or more and none among its candidates, nobody known.
        for (battery, state) in batteries.iter().enumerate() {
            if !matches!(state, BatteryState::Carried(_)) {
                continue;
            }
            let carry = &self.carries[battery];
            let Some(was) = carry.carrier.filter(|&place| holds(place) == Some(false)) else {
                continue;
            };
            let free = |place: Place| {
                holds(place) == Some(true) && !self.carries.iter().any(|c| c.carrier == Some(place))
            };
            let unclaimed: Vec<Place> = (0..self.places.len()).filter(|&place| free(place)).collect();
            let next = carry
                .others
                .iter()
                .map(|&(place, _)| place)
                .find(|&place| free(place))
                .or_else(|| (unclaimed.len() == 1).then(|| unclaimed[0]));
            let carry = &mut self.carries[battery];
            carry.not_with.push(was);
            carry.carrier = next;
            carry.put_ins.clear();
            self.notes.push(format!(
                "player {was} no longer believed to carry battery {battery} (the world shows him carrying none); now {}",
                next.map_or_else(
                    || format!("nobody known ({} carry and are believed to carry none)", unclaimed.len()),
                    |place| format!("player {place}")
                )
            ));
        }
        // [Gap 2] A carried battery with no believed carrier, and one place the world shows carrying that is believed to
        // carry nothing: he has it.
        let unclaimed: Vec<Place> = (0..self.places.len())
            .filter(|&place| holds(place) == Some(true) && !self.carries.iter().any(|c| c.carrier == Some(place)))
            .collect();
        let orphans: Vec<usize> = batteries
            .iter()
            .enumerate()
            .filter(|(battery, state)| matches!(state, BatteryState::Carried(_)) && self.carries[*battery].carrier.is_none())
            .map(|(battery, _)| battery)
            .collect();
        if let ([battery], [place]) = (&orphans[..], &unclaimed[..]) {
            self.carries[*battery].carrier = Some(*place);
            self.notes.push(format!("battery {battery} carried by player {place}, the only one the world shows carrying"));
        }
        // Beliefs the batteries' staying carried rule out.
        for (battery, state) in batteries.iter().enumerate() {
            if !matches!(state, BatteryState::Carried(_)) {
                continue;
            }
            let carry = &self.carries[battery];
            // Failed put-ins tell only that it is not his: another takes the
            // belief only if his own use met it. A death with it still
            // carried tells someone has it: the likeliest.
            let (why, pressed_only) = match (carry.carrier, carry.died) {
                (Some(_), _)
                    if carry
                        .put_ins
                        .iter()
                        .filter(|&&t| t + PUT_IN_SEEN_MS <= time)
                        .count()
                        >= PUT_IN_FAILS =>
                {
                    (
                        format!(
                            "{} uses at his container put nothing in",
                            carry.put_ins.len()
                        ),
                        true,
                    )
                }
                (None, Some(died)) if died + DEAD_CARRY_MS <= time => {
                    ("he died and it stayed carried".to_string(), false)
                }
                _ => continue,
            };
            let was = carry.carrier.or(carry.not_with.last().copied());
            let next = carry.others.iter().copied().find_map(|(place, pressed)| {
                (!carry.not_with.contains(&place)
                    && (pressed || !pressed_only)
                    && Some(place) != carry.carrier
                    && self.places.get(place).is_some_and(|s| s.alive)
                    && !self.carries.iter().any(|c| c.carrier == Some(place)))
                .then_some(place)
            });
            let carry = &mut self.carries[battery];
            carry.put_ins.clear();
            carry.died = None;
            match (next, carry.carrier) {
                (Some(next), Some(was)) => {
                    carry.not_with.push(was);
                    carry.carrier = Some(next);
                }
                (Some(next), None) => carry.carrier = Some(next),
                // No one else: the belief stays.
                (None, _) => {}
            }
            self.notes.push(format!(
                "player {} no longer believed to carry battery {battery} ({why}); now {}",
                was.map_or("nobody".to_string(), |p| p.to_string()),
                match (next, carry.carrier) {
                    (Some(next), _) => format!("player {next}"),
                    (None, Some(still)) => format!(
                        "still player {still}, no one else {}",
                        if pressed_only {
                            "whose use met it"
                        } else {
                            "near it"
                        }
                    ),
                    (None, None) => "nobody known".to_string(),
                }
            ));
        }
    }

    /// [Gap 2] Each carrier's battery as the world names it: a holder's carried id is the rule's battery number. Checked
    /// on every world first, as a one-to-one match of holders and carried batteries: the holders' numbers distinct, each
    /// under the battery count and that battery carried, and as many carried as holders (a battery in a container has no
    /// carrier). A place whose state was not read names nothing; with the match one-to-one no carried battery is left to
    /// it. Where the check holds the world's carriers replace the beliefs ([`Self::carriers_seen`]'s); where it fails the
    /// beliefs stand, and, with every place read, a note says so.
    pub(super) fn carriers_named(&mut self, batteries: &[BatteryState], holders: &[Option<Carried>]) {
        if holders.is_empty() || batteries.is_empty() {
            return;
        }
        let carried = batteries.iter().filter(|b| matches!(b, BatteryState::Carried(_))).count();
        let named: Vec<(usize, Place)> =
            holders.iter().enumerate().filter_map(|(place, carried)| Some(((*carried)?.battery()?, place))).collect();
        let distinct = named.iter().enumerate().all(|(i, &(battery, _))| named[..i].iter().all(|&(other, _)| other != battery));
        let one_to_one = distinct
            && named.len() == carried
            && named.iter().all(|&(battery, _)| matches!(batteries.get(battery), Some(BatteryState::Carried(_))));
        if !one_to_one {
            if holders.iter().all(Option::is_some) {
                self.notes.push(format!(
                    "the world's carried ids do not name its {carried} carried batteries one to one: the carriers stay believed"
                ));
            }
            return;
        }
        for (battery, place) in named {
            let carry = &mut self.carries[battery];
            if carry.carrier != Some(place) {
                self.notes.push(format!(
                    "battery {battery} carried by player {place}, as the world names it (believed {})",
                    carry.carrier.map_or("nobody".to_string(), |p| format!("player {p}"))
                ));
                carry.carrier = Some(place);
                carry.put_ins.clear();
                carry.died = None;
            }
        }
    }

    /// The feet of `place` as last reckoned.
    fn feet(&self, place: Place) -> Option<Vec3> {
        Some(self.places.get(place)?.body.estimate()?.feet)
    }

    /// Who may have picked up a battery at `point` by the world at `time`,
    /// likeliest first: the living, near it, not believed to carry another
    /// battery, and for one taken from a container of `thieves_of`'s, not
    /// of that team; [Gap 2] never one the world shows carrying nothing (`holders`, [`WorldFacts::holders`]).
    pub(super) fn candidates(&self, point: Vec3, thieves_of: Option<Team>, holders: &[Option<Carried>], time: u32) -> Vec<Candidate> {
        let lying_seen = self.batteries_time;
        let mut candidates: Vec<Candidate> = self
            .places
            .iter()
            .enumerate()
            .filter(|(place, state)| {
                state.alive
                    && thieves_of.is_none_or(|team| Side::Team(team) != state.side)
                    && !self.carries.iter().any(|c| c.carrier == Some(*place))
                    && holders.get(*place).copied().flatten() != Some(Carried::Nothing)
            })
            .filter_map(|(place, state)| {
                let used = state
                    .uses
                    .iter()
                    .filter(|u| {
                        u.time + CARRIER_USE_MS >= time && u.feet.distance_xz(point) < CARRIER_USE_M
                    })
                    .map(|u| {
                        let miss = u.miss(point, self.use_ray_m);
                        state.count_activity(|a| {
                            a.use_judged += 1;
                            a.use_short += u64::from(u.ends_short_of(point, self.use_ray_m));
                        });
                        let distance = u.feet.distance_xz(point);
                        let stale = if u.time + CARRIER_STALE_MS < lying_seen {
                            CARRIER_STALE_COST
                        } else {
                            0.0
                        };
                        Candidate {
                            place,
                            cost: miss + CARRIER_FEET_SHARE * distance + stale,
                            miss: Some(miss),
                            distance,
                        }
                    })
                    .min_by(|a, b| a.cost.total_cmp(&b.cost));
                used.or_else(|| {
                    let distance = state.body.estimate()?.feet.distance_xz(point);
                    (distance < CARRIER_NEAR_M).then_some(Candidate {
                        place,
                        cost: CARRIER_UNPRESSED_COST + distance,
                        miss: None,
                        distance,
                    })
                })
            })
            .collect();
        candidates.sort_by(|a, b| a.cost.total_cmp(&b.cost));
        candidates
    }
}
