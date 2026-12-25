use super::*;

/// [own base] The Tarakanovsky Fort case: a defender 9 m from his container smokes a crossing 0.4 m from it, the cloud
/// at rest 4.1 m from it, against a shooter 14 m from it: refused, for the container and for a battery of ours lying
/// loose beside it. A cloud 20 m from the container stands; so does one against a shooter 30 m out, whoever is
/// nearer the container; 25 m out is refused.
#[test]
fn a_cloud_over_our_own_container_against_a_shooter_near_it_is_refused() {
    let shape = SmokeGrenade::RDG_M.cloud;
    let container = Vec3::new(0.0, 0.0, 0.0);
    let own = [(OwnSpot::Container, container), (OwnSpot::Battery(4), Vec3::new(6.0, 0.0, 0.0))];
    let thrower = Vec3::new(-9.0, 0.0, 0.0);
    let shooter = Vec3::new(14.0, 1.5, 0.0);
    let fort = OverOwnBase::of(&shape, Vec3::new(-4.1, 0.0, 0.0), shooter, thrower, &own, 25.0)
        .expect("the Fort case is refused");
    assert_eq!((fort.spot, fort.shooter_m, fort.thrower_m), (OwnSpot::Container, 14.0, 9.0));
    let battery_only = [own[1]];
    let loose = OverOwnBase::of(&shape, Vec3::new(4.0, 0.0, 0.0), shooter, thrower, &battery_only, 25.0)
        .expect("a battery of ours lying loose");
    assert_eq!(loose.spot, OwnSpot::Battery(4));
    // Far from the container: it stands.
    assert_eq!(OverOwnBase::of(&shape, Vec3::new(-20.0, 0.0, 0.0), shooter, thrower, &own, 25.0), None);
    // Over it, the shooter 30 m out and farther than the thrower: it stands.
    let far = Vec3::new(30.0, 1.5, 0.0);
    assert_eq!(OverOwnBase::of(&shape, Vec3::new(-4.1, 0.0, 0.0), far, thrower, &own[..1], 25.0), None);
    // The shooter 30 m out and nearer it than the thrower (40 m): it stands; only within `exposed_m` counts.
    let behind = Vec3::new(-40.0, 0.0, 0.0);
    assert_eq!(OverOwnBase::of(&shape, Vec3::new(-4.1, 0.0, 0.0), far, behind, &own[..1], 25.0), None);
    // At the edge: 25 m out is within it.
    let edge = Vec3::new(25.0, 1.5, 0.0);
    assert!(OverOwnBase::of(&shape, Vec3::new(-4.1, 0.0, 0.0), edge, thrower, &own[..1], 25.0).is_some());
    // A container on another floor, out of the cloud's height: it stands.
    let below = [(OwnSpot::Container, Vec3::new(0.0, -6.0, 0.0))];
    assert_eq!(OverOwnBase::of(&shape, Vec3::new(-4.1, 0.0, 0.0), shooter, thrower, &below, 25.0), None);
}

/// [own base] A run of thinks refusing the same plan counts once; another spot, shooter or rule, or a think with none
/// between, counts again.
#[test]
fn a_refusal_is_counted_once_a_run() {
    let mut refusals = OwnBaseRefusals::default();
    let fort = Some((SmokeRule::HeldLane, OwnSpot::Container, Some(0)));
    assert!(refusals.think(fort));
    assert!(!refusals.think(fort));
    assert!(refusals.think(Some((SmokeRule::HeldLane, OwnSpot::Battery(4), Some(0)))));
    assert!(!refusals.think(None));
    assert!(refusals.think(fort));
    assert!(refusals.think(Some((SmokeRule::AntiSniper, OwnSpot::Container, Some(0)))));
    assert_eq!(refusals.by_rule, [1, 0, 3, 0]);
    assert_eq!(OwnBaseRefusals::sum([&refusals, &refusals]), [2, 0, 6, 0]);
}
use crate::v026g::bots::tuning::SmokeTuning;

#[test]
fn a_sniper_the_kill_feed_showed_dead_is_smoked_against_no_more() {
    use crate::v026g::bots::view::Death;
    let death = |place, time| Death { place, at: Vec3::ZERO, time };
    // Sensed at 20 s, the window 5 s.
    assert!(died_since(&[death(7, 21_000)], 7, 20_000, 5_000), "dead since the sensing");
    assert!(died_since(&[death(7, 18_000)], 7, 20_000, 5_000), "dead within the sensing's lag");
    assert!(!died_since(&[death(7, 9_000)], 7, 20_000, 5_000), "an earlier life of his: sensed again since");
    assert!(!died_since(&[death(8, 21_000)], 7, 20_000, 5_000), "another player's death");
    assert!(!died_since(&[], 7, 20_000, 5_000));
}

fn cloud(at: Vec3) -> Cloud {
    SmokeThrow {
        by: 0,
        side: Side::FIRST,
        press: MatchMs(1_000),
        keys: 0,
        release: None,
        grenade: SmokeGrenade::RDG_M,
    }
    .cloud_at(at, |_| None)
}

/// [smoke.forming_client] A forming cloud hides from the client's 1.24 s after the blast, not the shape's 0.7 s;
/// once formed the two read alike.
#[test]
fn a_missions_smoke_forms_as_a_grenades_and_then_stays_full() {
    let cloud = Cloud::of_mission(0, Vec3::ZERO, MatchMs(1_000));
    let full = Some(SmokeGrenade::of_game_data().cloud.radius_m);
    assert_eq!(cloud.radius_at(MatchMs(1_000)), None, "not yet formed");
    assert_eq!(cloud.radius_at(MatchMs(6_000)), full);
    assert_eq!(cloud.radius_at(MatchMs(3_600_000)), full, "an hour later it is as it was");
    assert!(cloud.live_at(MatchMs(3_600_000)));
}

#[test]
fn with_the_client_forming_a_cloud_hides_from_its_client_time() {
    let c = cloud(Vec3::ZERO);
    let pours = c.pours.0;
    let at = |ms: u32| MatchMs(pours + ms);
    assert_eq!(c.radius_formed(at(1_000), Forming::OfShape), Some(8.0), "the shape's: formed at 0.7 s");
    assert_eq!(c.radius_formed(at(1_000), Forming::Client), None, "the client's: still forming");
    assert_eq!(c.radius_formed(at(CLIENT_FORMING_MS), Forming::Client), Some(8.0));
    assert_eq!(c.radius_formed(at(17_499), Forming::Client), c.radius_formed(at(17_499), Forming::OfShape));
    // A line through its middle 1 s after the blast: seen while forming, hidden once formed.
    let tuning = SmokeTuning::default();
    let clouds = Clouds::new(vec![c]);
    let (a, b) = (Vec3::new(-20.0, 1.5, 0.0), Vec3::new(20.0, 1.5, 0.0));
    assert!(!clouds.covers(pours + 1_000, &tuning, a, b));
    assert!(clouds.covers(pours + 1_300, &tuning, a, b));
}

#[test]
fn a_cloud_forms_holds_and_thins_away_from_its_blast() {
    let c = cloud(Vec3::ZERO);
    let s = c.shape;
    assert_eq!(c.pours, MatchMs(1_000 + 4_000), "the fuse from the press");
    assert_eq!(c.radius_at(MatchMs(1_000)), None, "in the air");
    let pours = c.pours.0;
    assert_eq!(c.radius_at(MatchMs(pours + 500)), None, "forming");
    assert_eq!(c.radius_at(MatchMs(pours + 700)), Some(8.0));
    assert_eq!(c.radius_at(MatchMs(pours + 17_499)), Some(8.0));
    let fading = c.radius_at(MatchMs(pours + (s.full_ms + s.gone_ms) / 2)).unwrap();
    assert!((fading - 4.0).abs() < 0.01, "{fading}");
    assert_eq!(c.radius_at(c.ends()), None);
    assert_eq!(c.ends(), MatchMs(1_000 + 4_000 + 26_000));
    assert!(c.live_at(MatchMs(1_000)) && !c.live_at(c.ends()));
}

#[test]
fn a_line_through_a_full_cloud_is_inside_it_for_its_width_and_a_graze_is_thin() {
    let c = cloud(Vec3::ZERO);
    let full = MatchMs(c.pours.0 + Forming::of(&SmokeTuning::default()).ms(&c.shape) + 100);
    let r = c.shape.radius_m;
    // Through the middle at eye height: the whole diameter.
    let m = c.inside_m(Vec3::new(-20.0, 1.6, 0.0), Vec3::new(20.0, 1.6, 0.0), full);
    assert!((m - 2.0 * r).abs() < 1e-3, "{m}");
    // Past it, and over its top: nothing.
    assert_eq!(c.inside_m(Vec3::new(-20.0, 1.6, r + 0.1), Vec3::new(20.0, 1.6, r + 0.1), full), 0.0);
    let over = c.shape.height_m + 0.5;
    assert_eq!(c.inside_m(Vec3::new(-20.0, over, 0.0), Vec3::new(20.0, over, 0.0), full), 0.0);
    // A line that ends inside: from the edge to the end.
    let m = c.inside_m(Vec3::new(-20.0, 1.6, 0.0), Vec3::new(0.0, 1.6, 0.0), full);
    assert!((m - r).abs() < 1e-3, "{m}");
    // A graze 0.01 m inside the edge is a 0.8 m chord: under thin_m, seen through.
    let tuning = SmokeTuning::default();
    let clouds = Clouds::new(vec![c]);
    let veil = clouds.veil(full.0, &tuning);
    let z = r - 0.01;
    assert!(!veil.hides(Vec3::new(-20.0, 1.6, z), Vec3::new(20.0, 1.6, z)));
    assert!(veil.hides(Vec3::new(-20.0, 1.6, 0.0), Vec3::new(20.0, 1.6, 0.0)));
}

#[test]
fn the_veil_is_clear_before_the_smoke_and_after_it() {
    let c = cloud(Vec3::ZERO);
    let clouds = Clouds::new(vec![c]);
    let on = SmokeTuning::default();
    let full = c.pours.0 + Forming::of(&on).ms(&c.shape);
    assert!(!clouds.veil(full, &on).is_clear());
    assert!(clouds.veil(c.thrown.0, &on).is_clear(), "still in the air");
    assert!(clouds.veil(c.ends().0, &on).is_clear(), "gone");
    assert!(Clouds::default().veil(full, &on).is_clear());
}

#[test]
fn a_bot_knows_the_clouds_it_sees_hears_or_is_told_of_and_watches_the_near_edge_of_one_not_its_teams() {
    let t = SmokeTuning::default();
    // Team 0's (`cloud`, thrown by place 0) 30 m ahead; team 1's 30 m aside, thrown by place 4.
    let enemy = cloud(Vec3::new(0.0, 0.0, 30.0));
    let mate = Cloud {
        side: Side::SECOND,
        by: 4,
        ..cloud(Vec3::new(30.0, 0.0, 0.0))
    };
    let clouds = Clouds::new(vec![enemy, mate]);
    let who = Watcher {
        me: 5,
        side: Side::SECOND,
        eye: Vec3::new(0.0, 1.6, 0.0),
    };
    let pop = enemy.pours.0;
    let update = |known: &mut KnownClouds, who: Watcher, seen: bool, at: u32| {
        known.update(who, &clouds, Veil::Clear, at, &t, |_| seen)
    };
    // Not seen, not near: nothing, its own team's neither before the callout.
    let mut known = KnownClouds::default();
    assert_eq!(update(&mut known, who, false, pop + t.told_ms - 50), [0, 0, 0]);
    // The callout: its mate's is told; the enemy's is not.
    assert_eq!(update(&mut known, who, false, pop + t.told_ms), [0, 0, 1]);
    assert_eq!(known.source(mate.key()), Some(CloudSource::Told));
    assert!(!known.knows(enemy.key()));
    // The thrower knows his own from the pop.
    let mut thrower = KnownClouds::default();
    update(&mut thrower, Watcher { me: 4, ..who }, false, pop);
    assert_eq!(thrower.source(mate.key()), Some(CloudSource::Told));
    // Before it smokes, nothing to see; seen: known.
    update(&mut known, who, true, pop - 100);
    assert!(!known.knows(enemy.key()));
    assert_eq!(update(&mut known, who, true, pop + 1_000), [1, 0, 0]);
    assert_eq!(known.source(enemy.key()), Some(CloudSource::Seen));
    // Heard: within `heard_m` while it begins to pour only; a 20 s old cloud near is not heard.
    let close = Clouds::new(vec![cloud(Vec3::new(0.0, 0.0, 12.0))]);
    let mut near = KnownClouds::default();
    near.update(who, &close, Veil::Clear, pop + t.heard_ms - 10, &t, |_| false);
    assert_eq!(near.source(close.all()[0].key()), Some(CloudSource::Heard));
    let mut late = KnownClouds::default();
    late.update(who, &close, Veil::Clear, pop + 20_000, &t, |_| false);
    assert!(!late.knows(close.all()[0].key()));
    // Seen only past the other clouds: a cloud between hides the one behind it.
    let behind = cloud(Vec3::new(0.0, 0.0, 40.0));
    let screen = Cloud {
        by: 3,
        ..cloud(Vec3::new(0.0, 0.0, 15.0))
    };
    let two = Clouds::new(vec![behind, screen]);
    let thin = SmokeTuning::default();
    let mut through = KnownClouds::default();
    let formed = pop + Forming::of(&thin).ms(&screen.shape) + 300;
    let learnt = through.update(who, &two, two.veil(formed, &thin), formed, &thin, |_| true);
    assert!(through.knows(screen.key()) && !through.knows(behind.key()), "{learnt:?}");
    // The enemy cloud's edge facing the bot, on its floor, 22 m off (8 m radius at 30 m), within the 40 m watch.
    let now = pop + 1_000;
    let watch = known.edge_to_watch(who, Vec3::ZERO, &clouds, now, &t).unwrap();
    assert_eq!(watch.key, enemy.key());
    assert!(watch.first && (watch.at - Vec3::new(0.0, 0.0, 22.0)).length() < 1e-3, "{watch:?}");
    // Again only after `watch_every_ms`, and no longer the first.
    assert_eq!(known.edge_to_watch(who, Vec3::ZERO, &clouds, now + 1_000, &t), None);
    let again = known.edge_to_watch(who, Vec3::ZERO, &clouds, now + t.watch_every_ms, &t).unwrap();
    assert!(!again.first);
    // A mate's cloud seen before the callout is of unknown side: watched; once told, never. (With the default
    // callout, 400 ms, a mate's cloud is told before it hides: forming takes 700 ms. A later one shows the rule.)
    let slow = SmokeTuning {
        told_ms: 3_000,
        ..SmokeTuning::default()
    };
    let mut early = KnownClouds::default();
    let mates = Clouds::new(vec![mate]);
    early.update(who, &mates, Veil::Clear, pop + 1_000, &slow, |_| true);
    assert_eq!(early.source(mate.key()), Some(CloudSource::Seen));
    let side = Vec3::new(10.0, 0.0, 0.0);
    assert!(early.edge_to_watch(who, side, &mates, pop + 1_000, &slow).is_some());
    assert_eq!(early.edge_to_watch(who, side, &mates, pop + 3_000 + slow.watch_every_ms, &slow), None);
    // Inside the cloud, or beyond the watch, nothing.
    let later = now + 3 * t.watch_every_ms;
    assert_eq!(known.edge_to_watch(who, Vec3::new(0.0, 0.0, 28.0), &clouds, later, &t), None);
    assert_eq!(known.edge_to_watch(who, Vec3::new(0.0, 0.0, -30.0), &clouds, later, &t), None);
    // Gone: forgotten.
    update(&mut known, who, true, enemy.ends().0);
    assert!(!known.knows(enemy.key()));
}
