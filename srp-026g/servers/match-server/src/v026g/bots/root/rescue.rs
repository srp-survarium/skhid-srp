//! How a group of a mission comes to the fight of a friendly one: what it can hear and is told goes to the rule
//! (`camp_tactics::help`), and its men are sent where the rule says. The rule is the crate's; here the match is only read.

use std::collections::BTreeSet;

use camp_tactics::Spot;
use camp_tactics::help::{Ears, Hearing, Helper, Rescue, Role, Threat, Way};
use mapdata::Vec3;
use mission::words::Bark;

use super::super::Bots;
use super::super::side::Scope;
use super::super::think::alert::{Rally, spot};
use super::super::view::{Heard, MatchView, Place, SoundKind};

/// What has not been heard of for so long is forgotten, in milliseconds.
const FORGOTTEN_MS: u32 = 60_000;
/// Where a shot came from is made out no finer than this, metres.
const MADE_OUT_M: f32 = 10.0;

/// Who comes to whose fight, and what each knows of it.
#[derive(Debug, Default)]
pub(in super::super) struct Rescues {
    camps: Vec<(Scope, Friends)>,
    /// The groups that can tell of their fight over a radio.
    radios: Vec<Scope>,
    sounds: Heard,
    blasts: Heard,
}

/// A group that others come to help, and what is known of its fight.
#[derive(Debug, Default)]
struct Friends {
    calls: Vec<Call>,
    /// What the group hears of its own fight.
    ears: Ears,
    rescue: Rescue,
    /// Where it was when the shooting began.
    stands: Option<Vec3>,
    /// Who of its enemies has been heard to shoot, and where the last such shot came from, as near as ears tell.
    foes: BTreeSet<Place>,
    enemy: Option<Spot>,
    heard_ms: u32,
}

/// A group that may come.
#[derive(Debug)]
struct Call {
    helper: Scope,
    way: Way,
    after_ms: u32,
    hearing: Hearing,
    ears: Ears,
}

/// A group's men who live: each with where he stands.
type Men = Vec<(Place, Vec3)>;

fn middle_of(men: &Men) -> Option<Vec3> {
    let sum = men.iter().map(|&(_, at)| at).reduce(|one, other| one + other)?;
    Some(sum * (1.0 / men.len() as f32))
}

fn is_near(men: &Men, at: Vec3, far_m: f32) -> bool {
    men.iter().any(|&(_, stands)| stands.distance_xz(at) <= far_m)
}

fn made_out(at: Vec3) -> Spot {
    let to = |metres: f32| (metres / MADE_OUT_M).round() * MADE_OUT_M;
    Spot::new(to(at.x), to(at.z))
}

impl Bots {
    /// The group `helper` comes from now on to a fight of the group `helped` that it hears or is told of.
    pub(crate) fn comes_to_help(&mut self, helper: Scope, helped: Scope, way: Way, after_ms: u32, hearing: Hearing) {
        let camps = &mut self.rescues.camps;
        let at = camps.iter().position(|(scope, _)| *scope == helped).unwrap_or_else(|| {
            camps.push((helped, Friends::default()));
            camps.len() - 1
        });
        let calls = &mut camps[at].1.calls;
        calls.retain(|call| call.helper != helper);
        calls.push(Call { helper, way, after_ms, hearing, ears: Ears::default() });
    }

    /// Whether the group of the bot at `place` has a radio that works.
    pub(crate) fn has_radio(&mut self, place: Place, works: bool) {
        let Some(scope) = self.bots.get(place).and_then(Option::as_ref).map(|bot| bot.scope()) else {
            return;
        };
        self.rescues.radios.retain(|&has| has != scope);
        if works {
            self.rescues.radios.push(scope);
        }
    }

    fn men_of(&self, scope: Scope) -> Men {
        let bots = self.bots.iter().flatten().filter(|bot| bot.scope() == scope && self.tracker.is_alive(bot.place));
        bots.filter_map(|bot| Some((bot.place, bot.features.alert.on_watch()?.0))).collect()
    }

    /// Takes in the shooting and sends those who come to help. A step of every poll.
    pub(in super::super) fn others_come_to_help(&mut self, view: &MatchView) {
        if self.rescues.camps.is_empty() {
            return;
        }
        let shots: Vec<_> = self.rescues.sounds.take(&view.sounds).to_vec();
        let blasts: Vec<_> = self.rescues.blasts.take(&view.blasts).to_vec();
        let mut camps = std::mem::take(&mut self.rescues.camps);
        for &mut (helped, ref mut friends) in &mut camps {
            let theirs = self.men_of(helped);
            let side = helped.side();
            let is_foe = |place: Place| view.enemies_of(side).any(|foe| foe.place == place);
            let is_of_the_fight = |place: Place| is_foe(place) || theirs.iter().any(|&(mate, _)| mate == place);
            let crews: Vec<Men> = friends.calls.iter().map(|call| self.men_of(call.helper)).collect();
            let radio = self.rescues.radios.contains(&helped) && !theirs.is_empty();
            let loud = shots.iter().filter(|shot| shot.kind == SoundKind::Shot && !shot.is_quiet_shot());
            for shot in loud.filter(|shot| is_of_the_fight(shot.from)) {
                let mut is_heard = false;
                for (call, men) in friends.calls.iter_mut().zip(&crews) {
                    if is_near(men, shot.at, call.hearing.far_m) {
                        call.ears.hears_shot(shot.time);
                        is_heard = true;
                    }
                }
                if friends.calls.first().is_some_and(|call| is_near(&theirs, shot.at, call.hearing.far_m)) {
                    friends.ears.hears_shot(shot.time);
                    is_heard |= radio;
                }
                if is_heard {
                    friends.heard_ms = shot.time;
                    if is_foe(shot.from) {
                        friends.foes.insert(shot.from);
                        friends.enemy = Some(made_out(shot.at));
                    }
                }
            }
            for blast in &blasts {
                for (call, men) in friends.calls.iter_mut().zip(&crews) {
                    if is_near(men, blast.at, call.hearing.far_m) {
                        call.ears.hears_blast(blast.time);
                    }
                }
                friends.ears.hears_blast(blast.time);
            }
            self.send_help(view.clock, friends, &theirs, &crews, helped, radio);
        }
        self.rescues.camps = camps;
    }

    fn send_help(&mut self, now: u32, friends: &mut Friends, theirs: &Men, crews: &[Men], helped: Scope, radio: bool) {
        if now.saturating_sub(friends.heard_ms) > FORGOTTEN_MS {
            friends.foes.clear();
            (friends.enemy, friends.stands) = (None, None);
        } else if friends.stands.is_none() {
            friends.stands = middle_of(theirs);
        }
        let Some(stands) = friends.stands else {
            // Nothing has been heard: those who were out are let go.
            if friends.rescue != Rescue::default() {
                friends.rescue = Rescue::default();
                self.rallies(crews.iter().flatten(), None);
            }
            return;
        };
        let told = radio && friends.calls.first().is_some_and(|call| friends.ears.hears_a_fight(now, call.hearing));
        let mut helpers = Vec::new();
        for (id, (call, men)) in friends.calls.iter().zip(crews).enumerate() {
            let free: Men = men.iter().copied().filter(|&(place, _)| self.can_come(place)).collect();
            let Some(at) = middle_of(&free) else {
                continue;
            };
            let knows = told || call.ears.hears_a_fight(now, call.hearing);
            helpers.push(Helper { id, at: spot(at), men: free.len(), way: call.way, after_ms: call.after_ms, knows });
        }
        let haven = self.sides.of(helped).features.alert.as_ref().and_then(|watch| watch.falls_back_to());
        let threat = Threat { camp: spot(stands), enemy: friends.enemy, foes: friends.foes.len(), refuge: haven.map(spot) };
        let was: BTreeSet<usize> = helpers.iter().map(|helper| helper.id).collect();
        let (roles, set_out) = friends.rescue.step(now, threat, &helpers);
        let roles = roles.clone();
        let on_level = |at: Spot| Vec3::new(at.x, stands.y, at.z);
        for &id in &was {
            let rally = roles.get(&id).map(|&role| match role {
                Role::Goes { via, to } => Rally { via: via.map(on_level), to: on_level(to) },
                Role::Joins { refuge } => Rally { via: None, to: on_level(refuge) },
            });
            self.rallies(crews[id].iter(), rally);
        }
        for id in set_out {
            if let Some(&(place, _)) = crews[id].iter().find(|&&(place, _)| self.can_come(place)) {
                self.says(place, Bark::Pushes);
            }
        }
    }

    /// Whether the man at `place` is free to leave where he is for a friend's fight.
    fn can_come(&self, place: Place) -> bool {
        self.bots.get(place).and_then(Option::as_ref).is_some_and(|bot| bot.features.alert.can_come())
    }

    fn rallies<'a>(&mut self, men: impl Iterator<Item = &'a (Place, Vec3)>, rally: Option<Rally>) {
        for &(place, _) in men {
            let comes = self.can_come(place);
            if let Some(bot) = &mut self.bots[place] {
                bot.features.alert.rallies(rally.filter(|_| comes));
            }
        }
    }
}
