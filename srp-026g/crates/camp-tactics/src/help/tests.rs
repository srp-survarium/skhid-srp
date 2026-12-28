use super::*;

const CAMP: Spot = Spot { x: 0.0, z: 0.0 };
const ENEMY: Spot = Spot { x: 80.0, z: 0.0 };

fn threat() -> Threat {
    Threat { camp: CAMP, enemy: Some(ENEMY), foes: 2, refuge: None }
}

fn pair(id: usize, x: f32, z: f32) -> Helper {
    Helper { id, at: Spot::new(x, z), men: 2, way: Way::Flank, after_ms: 4_000, knows: true }
}

/// Plays the rescue from one time to another in steps of `step_ms`: the roles at the end, and who set out on the way.
fn play(rescue: &mut Rescue, helpers: &[Helper], threat: Threat, [from_ms, to_ms]: [u32; 2], step_ms: u32) -> (BTreeMap<usize, Role>, Vec<usize>) {
    let (mut roles, mut set_out) = (BTreeMap::new(), Vec::new());
    let mut now_ms = from_ms;
    while now_ms <= to_ms {
        let (new, fresh) = rescue.step(now_ms, threat, helpers);
        roles.clone_from(new);
        set_out.extend(fresh);
        now_ms += step_ms;
    }
    (roles, set_out)
}

fn flank_of(role: Role) -> Spot {
    match role {
        Role::Goes { to, .. } => to,
        Role::Joins { .. } => panic!("{role:?}"),
    }
}

#[test]
fn shooting_that_goes_on_is_a_fight_and_a_shot_or_two_is_not() {
    let of = |shots: &[u32], blast: bool, now_ms: u32| {
        let mut ears = Ears::default();
        shots.iter().for_each(|&at_ms| ears.hears_shot(at_ms));
        if blast {
            ears.hears_blast(1_000);
        }
        ears.hears_a_fight(now_ms, Hearing::default())
    };
    // A sniper whom nobody answers: a shot every half second for three seconds.
    let sustained: Vec<u32> = (0..7).map(|shot| 1_000 + shot * 500).collect();
    let one_burst: Vec<u32> = (0..10).map(|shot| 1_000 + shot * 100).collect();
    assert!(of(&sustained, false, 4_500));
    assert!(!of(&sustained[..2], false, 4_500));
    assert!(!of(&one_burst, false, 4_500), "one press of a trigger");
    assert!(!of(&sustained, false, 20_000), "long ago");
    assert!(of(&sustained[..1], true, 4_000) && !of(&[], true, 4_000));
}

#[test]
fn they_set_out_after_their_delay_and_two_groups_take_opposite_sides() {
    for step_ms in [25, 20] {
        let helpers = [pair(1, 40.0, 30.0), pair(2, 20.0, 40.0)];
        let mut rescue = Rescue::default();
        let (roles, set_out) = play(&mut rescue, &helpers, threat(), [0, 3_900], step_ms);
        assert!(roles.is_empty() && set_out.is_empty());
        let (roles, set_out) = play(&mut rescue, &helpers, threat(), [3_900, 6_000], step_ms);
        assert_eq!(set_out, [1, 2], "once each, steps of {step_ms} ms");
        let (one, two) = (flank_of(roles[&1]), flank_of(roles[&2]));
        assert!(one.z * two.z < 0.0, "{one:?} and {two:?}");
        // Neither goes at the enemy through the camp's line of fire: each by a point wide of its own side.
        let Role::Goes { via: Some(via), .. } = roles[&1] else { panic!("{roles:?}") };
        assert!(via.z > one.z.min(0.0));
    }
}

#[test]
fn a_third_group_watches_the_way_out_and_one_so_ordered_does() {
    let mut helpers = [pair(1, 40.0, 30.0), pair(2, 20.0, 40.0), pair(3, 0.0, 50.0)];
    helpers[0].way = Way::Watch;
    let (roles, _) = play(&mut Rescue::default(), &helpers, threat(), [0, 5_000], 25);
    let way_out = Spot::new(ENEMY.x + WAY_OUT_M, 0.0);
    assert_eq!(roles[&1], Role::Goes { via: None, to: way_out });
    assert!(flank_of(roles[&2]).z * flank_of(roles[&3]).z < 0.0);
}

#[test]
fn a_pair_against_three_stands_off() {
    let off = |foes| {
        let (roles, _) = play(&mut Rescue::default(), &[pair(1, 40.0, 30.0)], Threat { foes, ..threat() }, [0, 5_000], 25);
        flank_of(roles[&1]).z.abs()
    };
    assert_eq!([off(2), off(3)], [CLOSE_M, STANDS_OFF_M]);
}

#[test]
fn a_camp_that_falls_back_is_joined_from_behind_and_the_others_stay_at_the_enemys_back() {
    let refuge = Spot::new(-30.0, 0.0);
    let falling = Threat { refuge: Some(refuge), ..threat() };
    let helpers = [pair(1, -50.0, 10.0), pair(2, 60.0, 30.0)];
    let (roles, _) = play(&mut Rescue::default(), &helpers, falling, [0, 5_000], 25);
    assert_eq!(roles[&1], Role::Joins { refuge });
    assert_eq!(flank_of(roles[&2]).z, STANDS_OFF_M);
}

#[test]
fn nobody_comes_who_knows_of_nothing_and_they_go_home_when_it_has_been_quiet() {
    let mut deaf = [pair(1, 40.0, 30.0)];
    deaf[0].knows = false;
    let mut rescue = Rescue::default();
    assert!(play(&mut rescue, &deaf, threat(), [0, 20_000], 25).0.is_empty());
    let heard = [pair(1, 40.0, 30.0)];
    play(&mut rescue, &heard, threat(), [20_000, 30_000], 25);
    assert!(!play(&mut rescue, &deaf, threat(), [30_000, 80_000], 25).0.is_empty());
    assert!(play(&mut rescue, &deaf, threat(), [80_000, 95_000], 25).0.is_empty());
}
