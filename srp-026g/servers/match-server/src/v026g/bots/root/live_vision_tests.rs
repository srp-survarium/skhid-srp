//! What a trusted world says of humans and kits reaches the bots: a human's low stamina, a human's trap, the world's worn kit.

use std::sync::Arc;

use mapdata::Vec3;

use super::super::trace::Trace;
use super::super::tuning::Tuning;
use super::super::{Bots, body, stamina, stock, trap_know, view};
use crate::v026g::bots::side::{Scope, Side};
use crate::v026g::drive::key;

fn objects_with_trap(at: Vec3, state: u8, placed_ms: u32) -> Vec<u8> {
    let mut b = vec![0u8; 12];
    b.push(state);
    b.extend_from_slice(&u32::MAX.to_le_bytes());
    let rows: [f32; 16] = [
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, at.x, at.y, at.z, 1.0,
    ];
    for f in rows {
        b.extend_from_slice(&f.to_le_bytes());
    }
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&placed_ms.to_le_bytes());
    b.extend_from_slice(&[0u8; 9]);
    b
}

fn alive_fix(time: u32, feet: Vec3) -> body::Fix {
    body::Fix {
        time,
        alive: true,
        inserted: 10,
        feet: Some(feet),
        yaw: 0.0,
        pitch: 0.0,
        keys: 0,
        speed: Some(0.0),
        fall: None,
        controller: None,
        gates: None,
        jump: None,
        carried: None,
    }
}

#[test]
fn bots_stamina_propagates_low_stamina_to_human_tracker() {
    let tuning = Tuning::default();
    let run = |low: bool| {
        let mut bots = Bots::new(
            0x9001,
            survarium::v026g::maps::RuleMode::Batteries,
            0,
            &[Side::FIRST, Side::SECOND],
            &[true, false],
            &[Some("flanker"), None],
            Arc::new(tuning.clone()),
            Trace::none(0),
        );
        bots.entered(1, true, 0);
        bots.stamina(1, stamina::Saved::of(1_000, if low { 0.0 } else { 100.0 }, low, 1_000, 950, 0.0));
        bots.fixed(1, alive_fix(1_000, Vec3::ZERO), Some(1.0));
        bots.tracker
            .input(1, 1_050, key::FORWARD | key::SPRINT, (0.0, 0.0), 0.0, &tuning.kin, None);
        let clock = view::Clock::running(2_550, 600.0, 900.0);
        bots.tracker.view(&clock, &tuning.kin, None).place(1).unwrap().feet.z
    };
    let sprinting_z = run(false);
    let low_z = run(true);
    assert!(
        sprinting_z > low_z + 1.0,
        "Bots::stamina should propagate human low stamina into tracker: sprinting={sprinting_z}, low={low_z}"
    );
}

#[test]
fn human_teammate_bear_trap_is_attributed_to_human_team() {
    let mut bots = Bots::new(
        0x9002,
        survarium::v026g::maps::RuleMode::TeamDeathmatch,
        0,
        &[Side::FIRST, Side::FIRST, Side::SECOND],
        &[true, false, true],
        &[Some("flanker"), None, Some("flanker")],
        Arc::new(Tuning::default()),
        Trace::none(0),
    );
    // Place 1 is an alive human on team 0 at (10, 0, 10).
    bots.entered(1, true, 0);
    bots.fixed(1, alive_fix(5_000, Vec3::new(10.0, 0.0, 10.0)), Some(1.0));
    // Newly appeared armed trap 1.2 m from the human on the same floor: attributed to team 0.
    let trap_pos = Vec3::new(11.2, 0.0, 10.0);
    bots.traps_from_world(&objects_with_trap(trap_pos, 1, 4_800), 5_200);
    let team0 = bots.sides.of(Scope::FIRST).knowledge.trapping.traps.all();
    assert_eq!(team0.len(), 1, "expected trap recorded on human's team: {team0:?}");
    assert_eq!((team0[0].by, team0[0].phase, team0[0].placed_ms), (1, trap_know::Phase::Armed, 4_800));
    assert!(bots.sides.of(Scope::SECOND).knowledge.trapping.traps.all().is_empty(), "enemy team must not claim human's trap");

    // An armed trap far away (> DEPLOY_M) or on a different floor is NOT attributed.
    let far_pos = Vec3::new(30.0, 0.0, 10.0);
    bots.traps_from_world(&objects_with_trap(far_pos, 1, 5_500), 6_000);
    assert!(bots.sides.of(Scope::FIRST).knowledge.trapping.traps.all().is_empty(), "old trap gone, far trap not attributed");
    assert!(bots.sides.of(Scope::SECOND).knowledge.trapping.traps.all().is_empty());

    // An armed trap on another floor (|dy| >= 1.5 m) is NOT attributed.
    let upper_pos = Vec3::new(10.5, 2.0, 10.0);
    bots.traps_from_world(&objects_with_trap(upper_pos, 1, 6_500), 7_000);
    assert!(bots.sides.of(Scope::FIRST).knowledge.trapping.traps.all().is_empty(), "different floor trap must not be attributed");
}

/// A mission's trap spares the first side: only the other one has it to notice, to shoot and to disarm.
#[test]
fn a_trap_that_spares_a_side_is_nothing_to_its_bots() {
    let mut bots = Bots::new(
        0x9004,
        survarium::v026g::maps::RuleMode::TeamDeathmatch,
        0,
        &[Side::FIRST, Side::SECOND],
        &[true, true],
        &[Some("flanker"), Some("flanker")],
        Arc::new(Tuning::default()),
        Trace::none(0),
    );
    let at = Vec3::new(10.0, 0.0, 10.0);
    bots.trap_spares(Side::FIRST, at);
    bots.traps_from_world(&objects_with_trap(at, 1, 4_800), 5_200);
    let noticed_by = |scope: Scope| bots.sides.of(scope).features.traps.world_traps.len();
    assert_eq!([noticed_by(Scope::FIRST), noticed_by(Scope::SECOND)], [0, 1]);
}

#[test]
fn worn_kit_syncs_pantry_to_new_kit() {
    let mut bots = Bots::new(
        0x9003,
        survarium::v026g::maps::RuleMode::Batteries,
        0,
        &[Side::FIRST],
        &[true],
        &[Some("flanker")],
        Arc::new(Tuning::default()),
        Trace::none(0),
    );
    // Build a profile with kit 0 having a medkit and kit 1 having bandages so the active pantry differs per kit.
    let dictionary = survarium::v026g::dictionary::Dictionary::shared();
    let k0 = survarium::v026g::loadouts::Loadout::from_names(
        dictionary,
        [(survarium::v026g::loadouts::POCKET_SLOTS[0], "medkit")],
    )
    .expect("kit 0");
    let k1 = survarium::v026g::loadouts::Loadout::from_names(
        dictionary,
        [(survarium::v026g::loadouts::POCKET_SLOTS[0], "bandages")],
    )
    .expect("kit 1");
    let profile = survarium::v026g::match_msgs::static_info::MatchProfile::from_loadouts(
        "bot",
        0,
        &[&k0, &k1],
        [0.0; survarium::v026g::skills::MODIFIERS],
        dictionary,
        1,
    );
    bots.set_pantries(vec![stock::Pantry::of_profile(&profile)]);
    assert!(bots.pantry_of(0).unwrap().in_hand(stock::Drug::Medkit) > 0);
    assert_eq!(bots.pantry_of(0).unwrap().in_hand(stock::Drug::Bandages), 0);

    let notes = bots.worn_kit(0, 1, 1_000);
    assert_eq!(notes.len(), 1, "{notes:?}");
    let pantry = bots.pantry_of(0).unwrap();
    assert_eq!(pantry.in_hand(stock::Drug::Medkit), 0);
    assert!(pantry.in_hand(stock::Drug::Bandages) > 0);
}
