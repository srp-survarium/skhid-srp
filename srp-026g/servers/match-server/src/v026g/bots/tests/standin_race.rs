//! Arms Race (mode 20) as the stand-in plays it: the rule's own state machine (`survarium::v026g::arms_race::Rule`) stepped at each kill,
//! as the exe patch steps it (`docs/notes/arms-race.md`). A body's client takes the gun of its rung at the kill that ends the one before,
//! so after that gun's draw (the old one's holster is left out) it fires it, whatever its bot takes it to hold; the bot learns it from
//! the next world, as every other bot does ([`tell`]). After the last gun it holds the battery: no shot from the rung's first tick on,
//! and from when it is held up the speed of a battery's carrier and no sprint (`Body::holds_battery`). One strike that lands wins the
//! match.
//!
//! The strike is a **model** of the battery's (exe patch 143, `docs/notes/battery-hit.md`): the melee key, [`STRIKE_MS`] to the hit, one
//! victim, dead at once. Whom it meets is a cone about the look in place of the patch's fifteen rays, against a body's middle in place
//! of its boxes, and the battery is out [`TAKEN_OUT_MS`] after the rung or the respawn that puts it in the hands.

use mapdata::{RayTree, Vec3};
use srp_validate::arms_race_rule::{
    Action, Event, Gun as RungGun, LADDER_KILLS, Ladder, Outcome, PLACES, Place as RulePlace, Rule, Rung, Weapon,
};
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::match_msgs::static_info::MatchProfile;

use super::super::guns::{self, Arms, Gun};
use super::super::reflex::{EnemyShot, WeaponKind};
use super::super::shot_reach;
use super::super::view::{LoneShown, Place};
use super::standin::{Game, Kill, KillWith};
use super::standin_ffa::{Goal, LoneRule};
use super::{Bots, Note, key};

/// From the melee key to the hit, ms, and from one swing's start to the next's (`battery-hit.md`, "How the game times the states").
const STRIKE_MS: u32 = 200;
const SWING_MS: u32 = 550;
/// From the last gun's second kill, or a respawn on the battery's rung, to the battery held up: the gun put away (about a second), and
/// the battery's own 0.5 s, ms.
const TAKEN_OUT_MS: u32 = 1_500;
/// How far from the striker's eye a body's middle can be, m: the rays' 1.7 m to its surface, and half a body.
const REACH_M: f32 = 1.7 + 0.3;
/// How far aside of the look it can be: half the fan of the patch's rays (0.6 m wide 0.7 m ahead), and half a body, m.
const FAN: f32 = 0.3 / 0.7;
const HALF_BODY_M: f32 = 0.25;

/// The last swing of a body: when it began, and whether it has met its moment to hit.
#[derive(Clone, Copy, Debug)]
struct Swing {
    began: u32,
    over: bool,
}

/// Why a swing met nobody: what kept it from the body nearest the striker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Miss {
    /// Past the reach.
    Far,
    /// Within the reach and outside the cone about the look.
    Aside,
    /// Something of the sight mesh between.
    Wall,
    /// He was met, and his spawn protects him.
    Protected,
    /// The striker died in the swing.
    Died,
}

impl Miss {
    pub(crate) const ALL: [Self; 5] = [Self::Far, Self::Aside, Self::Wall, Self::Protected, Self::Died];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Far => "far",
            Self::Aside => "aside",
            Self::Wall => "wall",
            Self::Protected => "protected",
            Self::Died => "died",
        }
    }
}

/// A life with the battery: whose, from when (the rung's kill, or the spawn on it), and what ended it when, if anything did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BatteryLife {
    pub(crate) place: Place,
    pub(crate) from: u32,
    pub(crate) ended: Option<(u32, BatteryLifeEnd)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BatteryLifeEnd {
    /// Its strike killed: the match.
    Won,
    /// Another killed it with a gun, a blast or a strike.
    Died(KillWith),
    /// It died by nobody else's hand: its own grenade, a zone, a life given up. No kill of the rule's.
    Alone,
}

/// What a place's client has done of the rule.
#[derive(Clone, Debug)]
struct Climber {
    /// What it is armed with on each rung, by [`RungGun::index`], and how far a shot of it is heard.
    arms: Vec<(&'static Arms, Option<f32>)>,
    /// The gun in its kit now.
    held: RungGun,
    /// Since when it has the battery (the rung's kill, or the respawn on it).
    battery_since: Option<u32>,
    swing: Option<Swing>,
    /// The gun the bots were last told it has.
    told: RungGun,
}

/// What the bench counts of the rule, by place.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Climbed {
    /// Swings begun: a key held down begins one every [`SWING_MS`], a press before the battery is held up none.
    pub(crate) strikes_pressed: u32,
    /// Swings that killed. The first wins the match, so there is at most one in it.
    pub(crate) strikes_landed: u32,
    /// The swings that killed nobody, by [`Miss::ALL`].
    pub(crate) strikes_missed: [u32; Miss::ALL.len()],
    pub(crate) battery_rung_deaths: u32,
    /// Ticks with the fire key down while its bot took it to hold another gun than it did.
    pub(crate) stale_gun_ticks: u32,
}

/// The rule of a match.
#[derive(Clone, Debug)]
pub(crate) struct RaceRule {
    ladder: Ladder,
    rule: Rule,
    climbers: Vec<Climber>,
    /// Every change of a gun: when, whose, to which.
    changes: Vec<(u32, Place, RungGun)>,
    pub(crate) climbed: Vec<Climbed>,
    /// When the first body had the battery.
    pub(crate) battery_rung_at: Option<u32>,
    pub(crate) battery_lives: Vec<BatteryLife>,
}

fn rule_place(place: Place) -> RulePlace {
    u8::try_from(place).ok().and_then(RulePlace::new).expect("a place of the match")
}

impl RaceRule {
    /// The rule of a match whose `profiles` were armed with `ladder` (`arms_race::arm`).
    pub(crate) fn new(ladder: Ladder, profiles: &[MatchProfile]) -> Self {
        assert!(profiles.len() <= PLACES, "{} places", profiles.len());
        let climber = |profile: &MatchProfile| {
            let kit = guns::first_kit(profile).expect("the kit of the match");
            let held = |rung| guns::on_rung(profile, kit, &rung).expect("the kit of the match");
            let on = |rung| {
                let held = held(rung);
                (Arms::issued(&held, kit).expect("a gun of the ladder"), shot_reach::of_profile(&held, kit, 7))
            };
            let arms = ladder.guns().map(|(_, rung)| on(rung)).collect();
            Climber { arms, held: RungGun::FIRST, battery_since: None, swing: None, told: RungGun::FIRST }
        };
        Self {
            ladder,
            rule: Rule::NEW,
            climbers: profiles.iter().map(climber).collect(),
            changes: Vec::new(),
            climbed: vec![Climbed::default(); profiles.len()],
            battery_rung_at: None,
            battery_lives: Vec::new(),
        }
    }

    /// The match as it is when everyone has made `kills` of the ladder's, before its first tick (`SRP_BENCH_RACE_KILLS`).
    pub(crate) fn after_kills(mut self, kills: u32) -> Self {
        assert!(kills < Self::GOAL - 1, "{kills} ladder kills: the battery's rung is a match's own");
        for place in 0..self.climbers.len() {
            let victim = (place + 1) % self.climbers.len();
            for _ in 0..kills {
                self.kill(place, victim, KillWith::Gun, 0);
            }
        }
        self
    }

    /// `place` has the battery from `tick` on.
    fn battery_life(&mut self, place: Place, tick: u32) {
        self.climbers[place].battery_since = Some(tick);
        self.battery_lives.push(BatteryLife { place, from: tick, ended: None });
    }

    /// `place`'s life with the battery is over, if it has one.
    fn end_battery_life(&mut self, place: Place, tick: u32, end: BatteryLifeEnd) {
        if let Some(life) = self.battery_lives.iter_mut().rev().find(|life| life.place == place && life.ended.is_none()) {
            life.ended = Some((tick, end));
        }
    }

    /// What `place`'s client has armed it with.
    pub(crate) fn arms_of(&self, place: Place) -> &'static Arms {
        let climber = &self.climbers[place];
        climber.arms[climber.held.index()].0
    }

    /// Whether `place` is on the battery's rung: it fires no gun.
    pub(crate) fn has_battery(&self, place: Place) -> bool {
        self.rule.rung(rule_place(place)) == Rung::Battery
    }

    /// `place` spawns at `tick`: with the gun of its rung, or on the battery's with the kit's own gun, put away for the battery.
    pub(crate) fn spawned(&mut self, place: Place, tick: u32) {
        if self.has_battery(place) {
            self.battery_life(place, tick);
            self.hold(place, RungGun::FIRST, tick);
        }
        self.climbers[place].swing = None;
    }

    fn hold(&mut self, place: Place, gun: RungGun, tick: u32) {
        if self.climbers[place].held != gun {
            self.climbers[place].held = gun;
            self.changes.push((tick, place, gun));
        }
    }

    /// `place` died at `tick`, `end` says by what: a death on the battery's rung is counted.
    fn died(&mut self, place: Place, tick: u32, end: BatteryLifeEnd) {
        if self.has_battery(place) {
            self.climbed[place].battery_rung_deaths += 1;
            self.end_battery_life(place, tick, end);
        }
    }

    /// `killer` killed `victim` at `tick` `with` what. The winner, once there is one.
    pub(crate) fn kill(&mut self, killer: Place, victim: Place, with: KillWith, tick: u32) -> Option<Place> {
        self.died(victim, tick, BatteryLifeEnd::Died(with));
        let weapon = match with {
            KillWith::Gun => Weapon::Ladder(self.climbers[killer].held),
            KillWith::Strike => Weapon::BatteryStrike,
            KillWith::Blast => Weapon::Other,
        };
        let (rule, action) = self.rule.step(Event::Kill { killer: rule_place(killer), victim: rule_place(victim), weapon });
        self.rule = rule;
        match action {
            Some(Action::Arm { rung: Rung::Gun { gun, .. }, .. }) => self.hold(killer, gun, tick),
            Some(Action::Arm { rung: Rung::Battery, .. }) => {
                self.battery_life(killer, tick);
                self.battery_rung_at.get_or_insert(tick);
            }
            Some(Action::Won { .. }) => self.end_battery_life(killer, tick, BatteryLifeEnd::Won),
            None => {}
        }
        match self.rule.outcome() {
            Outcome::Playing => None,
            Outcome::Won(place) => Some(place.index()),
        }
    }

    /// Whether `place` holds the battery up at `tick`.
    fn holds_up(&self, place: Place, tick: u32) -> bool {
        self.has_battery(place) && self.climbers[place].battery_since.is_some_and(|since| tick >= since + TAKEN_OUT_MS)
    }

    /// `place` has the melee key down at `tick`, on the ground: a swing of the battery begins when it is held up and none is under way.
    fn melee_key(&mut self, place: Place, tick: u32) {
        let held_up = self.holds_up(place, tick);
        let climber = &mut self.climbers[place];
        if held_up && climber.swing.is_none_or(|swing| tick >= swing.began + SWING_MS) {
            climber.swing = Some(Swing { began: tick, over: false });
            self.climbed[place].strikes_pressed += 1;
        }
    }

    /// Whether `place`'s swing comes to its hit at `tick`: once a swing.
    fn hits_now(&mut self, place: Place, tick: u32) -> bool {
        match self.climbers[place].swing.as_mut() {
            Some(swing) if !swing.over && tick >= swing.began + STRIKE_MS => {
                swing.over = true;
                true
            }
            Some(_) | None => false,
        }
    }

    /// The gun in `place`'s kit in a world of `tick`.
    pub(crate) fn gun_at(&self, place: Place, tick: u32) -> RungGun {
        let last = self.changes.iter().rev().find(|&&(at, whose, _)| whose == place && at <= tick);
        last.map_or(RungGun::FIRST, |&(.., gun)| gun)
    }

    /// What every player's HUD shows of it, as a world tells the bots.
    pub(crate) fn shown(&self) -> LoneShown {
        LoneShown::of_race(&self.rule)
    }

    /// The kills that counted for `place`'s ladder.
    pub(crate) fn ladder_kills(&self, place: Place) -> u8 {
        self.rule.ladder_kills(rule_place(place))
    }

    /// `place` has `keys` down with `gun`, as its bot takes it to hold: a tick of fire with another in its client's hands is counted.
    pub(crate) fn count_stale_gun(&mut self, place: Place, keys: u32, gun: &Gun) {
        let stale = !self.has_battery(place) && gun.item != self.arms_of(place).primary.0.item;
        self.climbed[place].stale_gun_ticks += u32::from(stale && keys & key::FIRE != 0);
    }

    /// The ladder kills that win: every gun's, and the strike's.
    pub(crate) const GOAL: u32 = LADDER_KILLS as u32;
}

/// Whom a strike from `eye` along the look `dir` meets of `others`, each a place and its body's middle: the one nearest the look,
/// within reach and with nothing of `sight` between. Else what kept it from the nearest of them.
fn struck(eye: Vec3, dir: Vec3, others: impl Iterator<Item = (Place, Vec3)>, sight: &RayTree) -> Result<Place, Miss> {
    let aside_of = |middle: Vec3| {
        let to = middle - eye;
        let (far, along) = (to.length(), to.dot(dir));
        let aside = (to - dir * along).length();
        if far > REACH_M {
            Err(Miss::Far)
        } else if along <= 0.0 || aside > along * FAN + HALF_BODY_M {
            Err(Miss::Aside)
        } else if sight.ray_cast(eye, to * (1.0 / far), far).is_some() {
            Err(Miss::Wall)
        } else {
            Ok(aside)
        }
    };
    let mut nearest = (f32::INFINITY, Miss::Far);
    let mut met: Option<(f32, Place)> = None;
    for (place, middle) in others {
        match aside_of(middle) {
            Ok(aside) if met.is_none_or(|(least, _)| aside < least) => met = Some((aside, place)),
            Ok(_) => {}
            Err(miss) if (middle - eye).length() < nearest.0 => nearest = ((middle - eye).length(), miss),
            Err(_) => {}
        }
    }
    met.map(|(_, place)| place).ok_or(nearest.1)
}

/// The rule in the stand-in's tick; nothing in a match of another.
impl Game {
    fn race(&mut self) -> Option<&mut RaceRule> {
        match self.lone.as_mut() {
            Some(LoneRule { goal: Goal::Race(rule), .. }) => Some(rule),
            Some(_) | None => None,
        }
    }

    /// Before the inputs: each body's kit is the one with the gun its client has put in it, or it holds the battery up.
    pub(super) fn race_kits(&mut self) {
        let Self { ref lone, ref mut kits, ref mut bodies, tick, .. } = *self;
        if let Some(LoneRule { goal: Goal::Race(rule), .. }) = lone {
            for (place, (kit, body)) in kits.iter_mut().zip(bodies).enumerate() {
                *kit = Some(rule.arms_of(place));
                body.rung_battery = Some(body.alive && rule.holds_up(place, tick));
            }
        }
    }

    /// Whether `place` is on the battery's rung, held up or not yet: no gun fires.
    pub(super) fn battery_in_hands(&self, place: Place) -> bool {
        matches!(&self.lone, Some(LoneRule { goal: Goal::Race(rule), .. }) if rule.has_battery(place))
    }

    /// `place` died at this tick by nobody else's hand: the rule hears of no kill.
    pub(super) fn race_died_alone(&mut self, place: Place) {
        let tick = self.tick;
        if let Some(rule) = self.race() {
            rule.died(place, tick, BatteryLifeEnd::Alone);
        }
    }

    /// `place` lives again at this tick.
    pub(super) fn race_spawned(&mut self, place: Place) {
        let tick = self.tick;
        if let Some(rule) = self.race() {
            rule.spawned(place, tick);
        }
    }

    /// The strikes of this tick: the keys that begin one, and those that come to their hit. A blow meets where the bodies are at
    /// its end, one victim, dead at once unless his spawn protects him.
    pub(super) fn strikes(&mut self, tick: u32) {
        if self.race().is_none() {
            return;
        }
        for place in 0..self.bodies.len() {
            let body = &self.bodies[place];
            let (alive, on_ground) = (body.alive, !body.in_air(tick));
            let melee = body.keys & key::MELEE != 0;
            let (eye, dir) = (Self::eye(body), Self::use_dir(body));
            let rule = self.race().expect("asked above");
            if alive && on_ground && melee {
                rule.melee_key(place, tick);
            }
            if !rule.hits_now(place, tick) {
                continue;
            }
            let others = self.bodies.iter().enumerate().filter(|&(other, body)| other != place && body.alive);
            let met = if alive {
                struck(eye, dir, others.map(|(other, body)| (other, Self::chest(body))), &self.world.sight)
            } else {
                Err(Miss::Died)
            };
            let met = met.and_then(|victim| self.protected_scale(victim, tick).map(|_| victim).ok_or(Miss::Protected));
            let climbed = &mut self.race().expect("asked above").climbed[place];
            match met {
                Ok(victim) => {
                    climbed.strikes_landed += 1;
                    self.kill_with = KillWith::Strike;
                    self.kill(victim, place, Kill::Enemy, tick);
                    self.kill_with = KillWith::Gun;
                }
                Err(miss) => climbed.strikes_missed[miss as usize] += 1,
            }
        }
    }
}

/// The world of `world_tick` tells the bots each living place's gun of the ladder, as the server reads it from a world's pickup record
/// (`game/driven.rs`): its own bot has it from here on, and the others take it for that weapon.
pub(crate) fn tell(game: &mut Game, bots: &mut Bots, world_tick: u32) -> Vec<Note> {
    let carried: Vec<(bool, u32)> = game.bodies.iter().map(|body| (body.alive, body.stock.load.rounds + body.stock.load.spare)).collect();
    let Some(rule) = game.race() else {
        return Vec::new();
    };
    let mut notes = Vec::new();
    for (place, (alive, carried)) in carried.into_iter().enumerate() {
        let gun = rule.gun_at(place, world_tick);
        if !alive || gun == rule.climbers[place].told {
            continue;
        }
        rule.climbers[place].told = gun;
        notes.extend(bots.hold_rung(place, gun, Some(carried), world_tick));
        let (rung, (arms, shot_reach_m)) = (rule.ladder.gun(gun), rule.climbers[place].arms[gun.index()]);
        let dictionary = Dictionary::shared();
        let ammo = dictionary.item(rung.ammo).map(|ammo| ammo.name.as_str());
        bots.set_weapon(place, Some(WeaponKind::of_gun(arms.primary.0)));
        bots.set_shot_reach_of(place, shot_reach_m);
        bots.set_enemy_shot_of(place, ammo.and_then(|ammo| EnemyShot::named(dictionary.item(rung.gun)?.name.as_str(), ammo)));
    }
    notes
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A strike meets the body nearest the look, within reach and in the cone, and nobody behind the wall or past the reach.
    #[test]
    fn a_strike_meets_one_body_in_front_within_reach() {
        let open = RayTree::from_corners([]);
        let eye = Vec3::new(0.0, 1.6, 0.0);
        let look = Vec3::new(1.0, 0.0, 0.0);
        let at = |x: f32, z: f32| Vec3::new(x, 1.3, z);
        let meets = |others: &[(Place, Vec3)]| struck(eye, look, others.iter().copied(), &open);
        assert_eq!(meets(&[(3, at(1.6, 0.1))]), Ok(3));
        assert_eq!(meets(&[(3, at(1.6, 0.6)), (4, at(1.5, 0.1))]), Ok(4), "the one nearest the look");
        assert_eq!(meets(&[(3, at(2.2, 0.0))]), Err(Miss::Far), "past the reach");
        assert_eq!(meets(&[(3, at(2.2, 0.0)), (4, at(1.0, 0.9))]), Err(Miss::Aside), "the nearer is beside it");
        assert_eq!(meets(&[(3, at(-1.0, 0.0))]), Err(Miss::Aside), "behind it");
        assert_eq!(meets(&[]), Err(Miss::Far), "nobody");
        let [low, high, far_low, far_high] = [(0.0, -3.0), (4.0, -3.0), (0.0, 3.0), (4.0, 3.0)].map(|(y, z)| Vec3::new(0.8, y, z));
        let wall = RayTree::from_corners([[low, high, far_low], [high, far_high, far_low]]);
        assert_eq!(struck(eye, look, [(3, at(1.6, 0.1))].into_iter(), &wall), Err(Miss::Wall), "a wall between");
    }

    /// On the last rung a body goes as a battery's carrier from when it holds the battery up: 5 % slower, and no sprint for its key. Until
    /// then, and on a gun's rung, it goes as ever.
    #[test]
    fn a_body_with_the_last_rungs_battery_goes_as_its_carrier() {
        use super::super::seats::Seat;
        use super::super::{Rng, bench_equipment, bench_roster, lone_field};
        use super::super::super::tuning::{CrewTunings, Tuning};
        use survarium::v026g::arms_race::{self, Race, Tier};
        use survarium::v026g::lobby::rooms::RoomSize;
        let world = lone_field();
        let tunings = CrewTunings::new(std::sync::Arc::new(Tuning::default()));
        let seats = Seat::of_room(RoomSize::InAll(3), &tunings);
        let mut profiles = bench_roster(&seats, bench_equipment(), &tunings).profiles;
        let mut rng = Rng::new(7);
        let race = Race::draw(Tier::Full, &mut |n| rng.below(n)).expect("the game data has a ladder");
        profiles.iter_mut().for_each(|profile| arms_race::arm(profile, &race));
        let mut rule = RaceRule::new(*race.ladder(), &profiles);
        while !rule.has_battery(0) {
            assert_eq!(rule.kill(0, 2, KillWith::Gun, 0), None);
        }
        let lone = LoneRule::new(&world.map, 3, Goal::Race(rule), 1);
        let mut game = Game::seated(world.clone(), &seats, 1, None, None, Some(lone));
        // Two lanes along the field, the battery's and a gun's; the metres each goes in a second under `keys`.
        for (place, z) in [(0, 8.0), (1, 14.0), (2, 35.0)] {
            let body = &mut game.bodies[place];
            (body.feet, body.yaw) = (Vec3::new(5.0, 0.0, z), super::super::super::kin::yaw_of([1.0, 0.0]));
            body.node = world.grid.locate(body.feet, 1.0);
        }
        let second = |game: &mut Game, keys: u32| -> [f32; 2] {
            let from = [game.bodies[0].feet, game.bodies[1].feet];
            for _ in 0..1_000 / survarium::v026g::match_msgs::TICK_MS {
                let tick = game.tick + survarium::v026g::match_msgs::TICK_MS;
                for place in [0, 1] {
                    let gun = game.bodies[place].gun;
                    game.inputs[place].push_back((tick, keys, (0.0, 0.0), None, gun));
                }
                game.step();
            }
            [0, 1].map(|place| game.bodies[place].feet.distance_xz(from[place]))
        };
        let [before, gun] = second(&mut game, key::FORWARD);
        assert!((before - gun).abs() < 1e-3 && gun > 1.0, "not held up yet: {before} and {gun} m");
        second(&mut game, 0);
        assert_eq!([0, 1].map(|place| game.bodies[place].holds_battery()), [true, false]);
        // At speed first.
        second(&mut game, key::FORWARD);
        let [battery, gun] = second(&mut game, key::FORWARD);
        assert!((battery / gun - 0.95).abs() < 0.01, "{battery} and {gun} m");
        let [battery_sprint, gun_sprint] = second(&mut game, key::FORWARD | key::SPRINT);
        assert!(battery_sprint < 1.02 * battery && gun_sprint > 1.2 * gun, "{battery_sprint} and {gun_sprint} m");
    }
}
