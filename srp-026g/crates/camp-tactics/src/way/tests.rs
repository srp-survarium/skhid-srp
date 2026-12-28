use super::*;

/// A wall on a made-up ground, from one end to the other.
type Wall = [Spot; 2];

fn crosses([a, b]: [Spot; 2], [c, d]: [Spot; 2]) -> bool {
    let side = |p: Spot, q: Spot, r: Spot| (q.x - p.x) * (r.z - p.z) - (q.z - p.z) * (r.x - p.x);
    side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0
}

/// How many metres of the straight way from `a` to `b` the shooter sees.
fn seen_m(shooter: Spot, a: Spot, b: Spot, walls: &[Wall]) -> f32 {
    let steps = (a.metres_to(b).ceil() as u32).max(1);
    let each = a.metres_to(b) / steps as f32;
    let seen = (0..steps).filter(|&step| {
        let part = (step as f32 + 0.5) / steps as f32;
        let at = Spot::new(a.x + (b.x - a.x) * part, a.z + (b.z - a.z) * part);
        !walls.iter().any(|&wall| crosses([shooter, at], wall))
    });
    seen.count() as f32 * each
}

/// The way of one man from the start to the goal: by covers, or straight. Metres in sight and the longest of them in one
/// stretch; None: he finds no way and holds.
fn way(shooter: Spot, goal: Spot, walls: &[Wall], covers: &[Spot]) -> Option<(f32, f32)> {
    let (mut at, mut seen, mut longest) = (Spot::new(0.0, 0.0), 0.0, 0.0_f32);
    while at.metres_to(goal) > 1.0 {
        let spots = covers.iter().copied().chain([goal]);
        let stretches = spots.map(|to| Stretch { to, seen_m: seen_m(shooter, at, to, walls) });
        let next = next_bound(at, goal, stretches)?;
        let open = seen_m(shooter, at, next, walls);
        (at, seen, longest) = (next, seen + open, longest.max(open));
    }
    Some((seen, longest))
}

/// The share who arrive against a steady shooter: a model, not the game. A second in sight kills with a chance that falls
/// with the distance.
fn arrive(seen_m: f32, distance_m: f32) -> f32 {
    const RUN_MPS: f32 = 5.0;
    (-(20.0 / distance_m) * seen_m / RUN_MPS).exp()
}

#[test]
fn the_covered_way_is_seen_less_than_the_shortest_and_more_arrive_by_it() {
    let goal = Spot::new(48.0, 0.0);
    // Walls between a shooter to the north and men who go east, with gaps between them.
    let walls: Vec<Wall> = (0..5).map(|i| {
        let x = i as f32 * 11.0;
        [Spot::new(x - 3.0, 4.0), Spot::new(x + 4.0, 4.0)]
    })
    .collect();
    let covers: Vec<Spot> = (0..49).map(|x| Spot::new(x as f32, 2.0)).collect();
    for distance_m in [40.0, 80.0, 120.0] {
        let shooter = Spot::new(24.0, distance_m);
        let straight = seen_m(shooter, Spot::new(0.0, 0.0), goal, &[]);
        let (seen, longest) = way(shooter, goal, &walls, &covers).expect("a covered way");
        assert!(longest <= OPEN_M && seen < straight * 0.7, "{distance_m} m: {seen} and {longest} of {straight}");
        assert!(arrive(seen, distance_m) > arrive(straight, distance_m));
        assert!(arrive(seen, distance_m) < 1.0 || seen == 0.0);
        println!(
            "{distance_m} m: in sight {:.1} s against {:.1} s, longest open {longest:.1} m, arrive {:.0} % against {:.0} %",
            seen / 5.0,
            straight / 5.0,
            100.0 * arrive(seen, distance_m),
            100.0 * arrive(straight, distance_m)
        );
    }
}

#[test]
fn over_open_ground_with_no_cover_they_hold_and_behind_a_smoke_they_go() {
    let goal = Spot::new(12.0, 0.0);
    let at = Spot::new(0.0, 0.0);
    assert_eq!(next_bound(at, goal, [Stretch { to: goal, seen_m: 12.0 }]), None);
    assert_eq!(next_bound(at, goal, [Stretch { to: goal, seen_m: 2.0 }]), Some(goal));
}

#[test]
fn a_smoke_is_thrown_only_where_it_is_of_use() {
    assert!(throws_smoke(10.0, true, false, true, false));
    assert!(throws_smoke(10.0, false, true, true, false), "a hurt man must cross");
    assert!(!throws_smoke(10.0, false, false, true, false), "no fire");
    assert!(!throws_smoke(2.0, true, true, true, false), "a covered way");
    assert!(!throws_smoke(10.0, true, false, false, false), "none left");
    assert!(!throws_smoke(10.0, true, false, true, true), "one stands already");
}

#[test]
fn half_move_while_half_cover_and_then_they_change_the_hurt_first() {
    let man = |id, is_hurt, from_m, is_resting| Bounder { id, is_hurt, from_m, is_resting };
    for step_ms in [25, 20] {
        let mut turns = Turns::default();
        let running = [man(1, false, 30.0, false), man(2, false, 60.0, false), man(3, true, 20.0, false), man(4, false, 40.0, false)];
        let first: BTreeSet<usize> = turns.step(0, &running).clone();
        assert_eq!(first, BTreeSet::from([2, 3]));
        let mut now_ms = 0;
        while now_ms < 4_000 {
            now_ms += step_ms;
            assert_eq!(*turns.step(now_ms, &running), first, "they still run");
        }
        let rested = running.map(|one| Bounder { is_resting: true, ..one });
        assert_eq!(*turns.step(now_ms + step_ms, &rested), BTreeSet::from([1, 4]));
        assert_eq!(*turns.step(now_ms + 2 * step_ms, &rested), BTreeSet::from([1, 4]), "covered for a while");
    }
    assert_eq!(*Turns::default().step(0, &[man(9, false, 10.0, false)]), BTreeSet::from([9]));
}
