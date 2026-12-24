use std::ops::ControlFlow;

use super::ctx::{DriveCtx, aim_from};
use super::{Decision, Go, Pace, PlaceView, Vec3, carrier_strike, geom, key, kin, on_ground, plays, reflex};
use carrier_strike::Moving;

/// A body that comes to the last rung, or respawns on it, puts a gun away and takes the battery out for 0.5 s (`docs/notes/arms-race.md`,
/// "The battery in the hands"): before this the key would be the gun's stock, and hold the battery up. GUESS of the gun's clips.
const TAKEN_OUT_MS: u32 = 2_000;
/// The view comes onto a man in reach this fast, seconds ([`super::super::motor::Feel::turn_time_s`]'s measure).
const TURN_S: f32 = 0.08;
/// The strike goes along the view: no press with the view farther off him than this, radians.
const OFF_RAD: f32 = 0.45;
/// Nearer than this it stops: past him the view would swing round, metres.
const CLOSE_M: f32 = 0.9;
/// A man this far over or under it is on another floor, metres.
const STOREY_M: f32 = 2.0;
/// Running with its back to what it looks at a body is slow: a look farther than this off the way it goes is let go, radians.
const LOOK_BACK_RAD: f32 = 1.2;

/// A body whose rule is won by its strike (`ObjectiveMap::wins_by_strike`), whatever its play: at the nearest enemy it sees near, the
/// view on him, the key pressed when the strike lands. Of the reflex it keeps the look alone: it has no sights, no side step and no
/// peek to win by.
pub(super) fn run(ctx: &mut DriveCtx<'_>) -> ControlFlow<Decision> {
    let DriveCtx { ref mut bot, ref me, view, tactics, tuning, time, eye, ref mut intent, ref mut over, ref mut aim, .. } = *ctx;
    let rush_m = tuning.number(plays::strike::n::RUSH_M);
    if !view.objective().wins_by_strike(me) {
        bot.walking.strikes_since = None;
        return ControlFlow::Continue(());
    }
    let since = *bot.walking.strikes_since.get_or_insert(time);
    if !bot.control.reacts() || bot.control.holds_legs() || rush_m <= 0.0 {
        return ControlFlow::Continue(());
    }
    over.keys &= !(key::AIM | key::CROUCH);
    over.strafe = 0;
    over.legs = None;
    let no_ways = bot.routing.no_ways.no_ways_for_play(time);
    let near = bot
        .memory
        .all_seen(time, view.clock)
        .into_iter()
        .filter_map(|track| view.place(track.who()))
        .filter(|him| him.alive && him.present && view.is_foe(me.side, him) && !bot.reflex.unhurtable(him.place, time))
        .map(|him| (him, him.feet + reflex::lead(him, time, tuning.aim.combat.lead_most_ms)))
        .filter(|(_, at)| at.distance_xz(me.feet) <= rush_m && (at.y - me.feet.y).abs() < STOREY_M)
        .map(|(him, at)| (him, at, tactics.clear_line_for(me.feet, at, time, bot.map_side, true)))
        // In sight behind a fence or a window, and its own search found no way to him: the legs stay the play's.
        .filter(|&(_, at, clear)| clear || !plays::goals::no_way_near(&no_ways, at, time))
        .min_by(|a, b| a.1.distance_xz(me.feet).total_cmp(&b.1.distance_xz(me.feet)));
    let Some((him, at, clear)) = near else {
        if let (Some((yaw, _)), Go::To { at, .. }) = (*aim, intent.go)
            && kin::wrap(geom::yaw_to(me.feet, at) - yaw).abs() > LOOK_BACK_RAD
        {
            *aim = None;
            bot.motor.view.track = None;
        }
        return ControlFlow::Continue(());
    };
    let chest = at + (him.chest() - him.feet);
    *aim = Some(aim_from(eye, chest));
    bot.motor.view.track = Some(reflex::bearing_rate(me, chest, him.velocity));
    bot.motor.view.turn_time = Some(TURN_S);
    intent.go = Go::To { at, within_m: CLOSE_M };
    intent.straight = clear;
    intent.objective = true;
    intent.pace = Pace::Run;
    intent.crouch = false;
    let grounded = on_ground(bot) && bot.jumping.jump_hold == 0;
    let in_hands = time >= since.saturating_add(TAKEN_OUT_MS);
    // Down on the tick before: let go now, so that the next press is a change of the keys, which is when the game reads it.
    let let_go = bot.keying.sent_keys & key::MELEE != 0;
    if grounded && in_hands && !let_go && on_him(me, chest) && lands(me, eye, him, chest) && tactics.sees(eye, chest) {
        bot.keying.press |= key::MELEE;
        bot.measured.swings.pressed(time);
    }
    ControlFlow::Continue(())
}

/// Whether the view is on `chest`, as near as it comes there within the swing.
fn on_him(me: &PlaceView, chest: Vec3) -> bool {
    kin::wrap(geom::yaw_to(me.feet, chest) - me.yaw).abs() <= OFF_RAD
}

/// Whether a strike pressed now lands on `him`, whose chest is at `chest` ([`carrier_strike::lands`]). The reach is the farthest of
/// all guns, as for keeping off: every gun of the game data has the same 1.7 m, so the striker's own is not asked for.
fn lands(me: &PlaceView, eye: Vec3, him: &PlaceView, chest: Vec3) -> bool {
    let (eye, chest) = (Moving { at: eye, velocity: me.velocity }, Moving { at: chest, velocity: him.velocity });
    carrier_strike::lands(eye, chest, carrier_strike::melee_distance_m())
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, OnceLock};

    use super::super::super::World;
    use super::super::ctx::DriveShared;
    use super::super::tests::on_the_slab;
    use super::super::{Bot, DriveTick, Intent, MatchView, RouteProgressCache, Searching, Tactics, Tuning, body, lane_draw, motor, threat};
    use super::*;
    use crate::v026g::bots::body::Carried;
    use crate::v026g::bots::know::{Percept, Source};
    use crate::v026g::bots::objective::Mode;
    use crate::v026g::bots::side::Side;
    use crate::v026g::bots::side_states::SideState;

    const ELSEWHERE: Vec3 = Vec3 { x: 5.0, y: 0.0, z: 35.0 };

    /// The field, built once for all the rigs.
    fn field() -> Arc<World> {
        static FIELD: OnceLock<Arc<World>> = OnceLock::new();
        FIELD.get_or_init(crate::v026g::bots::tactics::tests::field).clone()
    }

    /// A body with the battery in its hands on the field's open ground, the enemies it sees, and its ticks.
    struct Rig {
        bot: Bot,
        me: PlaceView,
        men: Vec<PlaceView>,
        tactics: Tactics,
        tuning: Tuning,
        time: u32,
    }

    /// What a tick left: where the legs go, the view's aim, and whether the strike's key goes down.
    struct Ticked {
        go: Go,
        aim: Option<(f32, f32)>,
        pressed: bool,
    }

    impl Rig {
        /// It stands at (20, 30) and looks along +x; every place alone, on its last rung.
        fn new() -> Self {
            let tuning = Tuning::default();
            let me = PlaceView { side: Side::Lone(0), carried: Carried::Battery(0), feet: Vec3::new(20.0, 0.0, 30.0), ..on_the_slab(20.0, kin::yaw_of([1.0, 0.0]), 0.0) };
            let mut bot = Bot::new(1, 0, Side::Lone(0), None, &tuning);
            bot.walking.strikes_since = Some(40_000);
            Self {
                bot,
                me,
                men: Vec::new(),
                tactics: Tactics::new(field(), 1.0),
                tuning,
                time: 60_000,
            }
        }

        /// It sees an enemy who stands `x` metres ahead of it and `z` to the side.
        fn sees(&mut self, x: f32, z: f32) {
            let place = self.men.len() + 1;
            let feet = self.me.feet + Vec3::new(x, 0.0, z);
            self.men.push(PlaceView { place, side: Side::Lone(place), carried: Carried::Nothing, feet, ..self.me.clone() });
            self.look(self.time - 400);
        }

        /// It has the men in sight at `time`.
        fn look(&mut self, time: u32) {
            let seen = |him: &PlaceView| Percept { who: him.place, at: him.feet, error_m: 0.0, time, source: Source::Seen, busy: false };
            let seen: Vec<Percept> = self.men.iter().map(seen).collect();
            self.bot.memory.update(&seen, time, |_| 200, 3_000, 20_000);
        }

        fn tick(&mut self) -> Ticked {
            self.look(self.time);
            self.bot.playing.intent = Intent::to(ELSEWHERE, Pace::Run);
            let places = std::iter::once(self.me.clone()).chain(self.men.iter().cloned()).collect();
            let view = MatchView { mode: Mode::with_batteries(self.me.side), ..MatchView::for_test(self.time, places) };
            let mut searching = Searching::default();
            let (mut press, mut lanes, mut route_prog) = (body::PressMatch::default(), lane_draw::TeamLanes::default(), RouteProgressCache::default());
            let mut shared = DriveShared { searching: &mut searching, crew: SideState::fresh(self.me.side).crew, press: &mut press, lanes: &mut lanes };
            let threat = threat::Picture::default();
            let tick = DriveTick { me: &self.me, tactics: &self.tactics, tuning: &self.tuning, time: self.time };
            let mut ctx = DriveCtx::open(&mut self.bot, tick, &view, &mut shared, &threat, &mut route_prog);
            ctx.eye = ctx.me.eye();
            assert!(run(&mut ctx).is_continue());
            let (go, aim) = (ctx.intent.go, ctx.aim);
            let keys = std::mem::take(&mut self.bot.keying.press);
            self.bot.keying.sent_keys = keys;
            self.time += 50;
            Ticked { go, aim, pressed: keys & key::MELEE != 0 }
        }
    }

    fn goes_elsewhere(ticked: &Ticked) -> bool {
        matches!(ticked.go, Go::To { at, .. } if at == ELSEWHERE) && ticked.aim.is_none() && !ticked.pressed
    }

    #[test]
    fn it_runs_at_an_enemy_it_sees_near_and_strikes_when_he_is_in_reach() {
        let mut far = Rig::new();
        far.sees(8.0, 0.0);
        assert!(goes_elsewhere(&far.tick()), "farther than it runs at a man");
        let mut near = Rig::new();
        near.sees(4.0, 0.5);
        let ticked = near.tick();
        let him = near.men[0].feet;
        assert!(matches!(ticked.go, Go::To { at, .. } if at.distance_xz(him) < 0.01), "{:?}", ticked.go);
        assert!(ticked.aim.is_some() && !ticked.pressed, "at him, not yet in reach");
        let mut there = Rig::new();
        there.sees(1.5, 0.0);
        assert!(there.tick().pressed);
        assert_eq!(there.bot.measured.swings.count, 1);
    }

    /// The game reads the key as it goes down: it is let go on the tick after each press. A strike that did not kill him is followed by
    /// the next, for as long as he is there.
    #[test]
    fn it_lets_the_key_go_after_each_press_and_strikes_on() {
        let mut rig = Rig::new();
        rig.sees(1.5, 0.0);
        let pressed: Vec<bool> = (0..24).map(|_| rig.tick().pressed).collect();
        assert!(pressed.iter().enumerate().all(|(tick, &down)| down == (tick % 2 == 0)), "{pressed:?}");
        assert_eq!(rig.bot.measured.swings.count, 2, "one a swing's cycle");
    }

    #[test]
    fn no_strike_is_pressed_that_the_game_would_not_start_or_that_would_miss() {
        let pressed = |change: fn(&mut Rig)| {
            let mut rig = Rig::new();
            rig.sees(1.5, 0.0);
            change(&mut rig);
            rig.tick().pressed
        };
        assert!(pressed(|_| ()));
        assert!(!pressed(|rig| rig.bot.reckoning.footing = motor::Footing::Air), "in the air");
        assert!(!pressed(|rig| rig.bot.walking.strikes_since = None), "the battery is not out yet");
        assert!(!pressed(|rig| rig.bot.walking.strikes_since = Some(rig.time - 1_900)), "nor now");
        assert!(!pressed(|rig| rig.me.yaw = kin::yaw_of([0.0, 1.0])), "the view is not on him yet");
        assert!(!pressed(|rig| rig.men[0].velocity = [3.5, 0.0]), "he is out of reach when the swing ends");
        assert!(!pressed(|rig| rig.men[0].alive = false), "dead");
        let wall = crate::v026g::bots::body::tests::wall_x(20.7, 25.0, 35.0);
        let behind = Tactics::new(crate::v026g::bots::tactics::tests::field_with_solids(&wall, |_| {}), 1.0);
        let mut rig = Rig { tactics: behind, ..Rig::new() };
        rig.sees(1.5, 0.0);
        assert!(!rig.tick().pressed, "a wall between");
    }

    /// In sight and not to be got at, a wall between: once its own search found no way to him the legs are the play's again.
    #[test]
    fn a_man_no_way_leads_to_is_left_to_the_play() {
        let at_him = |ticked: &Ticked, rig: &Rig| matches!(ticked.go, Go::To { at, .. } if at.distance_xz(rig.men[0].feet) < 0.01);
        let wall = crate::v026g::bots::body::tests::wall_x(22.0, 25.0, 35.0);
        let behind = Tactics::new(crate::v026g::bots::tactics::tests::field_with_solids(&wall, |_| {}), 1.0);
        let mut rig = Rig { tactics: behind, ..Rig::new() };
        rig.sees(4.0, 0.0);
        assert!(at_him(&rig.tick(), &rig), "there may be a way round");
        rig.bot.routing.no_ways.mark_no_way(rig.men[0].feet, rig.time + 5_000);
        assert!(goes_elsewhere(&rig.tick()));
        let mut open = Rig::new();
        open.sees(4.0, 0.0);
        open.bot.routing.no_ways.mark_no_way(open.men[0].feet, open.time + 5_000);
        assert!(at_him(&open.tick(), &open), "straight over the open whatever a search said");
    }

    /// Only a body that wins by it: a team's carrier walks on with its battery, and so does everyone with the rush off.
    #[test]
    fn a_body_that_does_not_win_by_its_strike_is_left_alone() {
        let mut carrier = Rig::new();
        carrier.sees(1.5, 0.0);
        (carrier.me.side, carrier.men[0].side) = (Side::FIRST, Side::SECOND);
        assert!(goes_elsewhere(&carrier.tick()));
        let mut gunner = Rig::new();
        gunner.sees(1.5, 0.0);
        gunner.me.carried = Carried::Nothing;
        assert!(goes_elsewhere(&gunner.tick()));
        let mut off = Rig::new();
        off.sees(1.5, 0.0);
        let play = plays::PlayKind::Strike;
        off.tuning.plays.entry(play).or_insert_with(|| plays::default_tuning(play)).numbers.insert("rush_m".into(), 0.0);
        assert!(goes_elsewhere(&off.tick()));
    }
}
