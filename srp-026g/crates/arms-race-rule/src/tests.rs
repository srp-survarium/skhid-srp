//! The spec's bullets (`docs/notes/arms-race.md`, "Rules").

use super::*;

fn place(raw: u8) -> Place {
    Place::new(raw).unwrap()
}

fn gun(raw: u8) -> Gun {
    Gun::new(raw).unwrap()
}

fn kill(rule: &Rule, killer: u8, victim: u8, weapon: Weapon) -> (Rule, Option<Action>) {
    rule.step(Event::Kill { killer: place(killer), victim: place(victim), weapon })
}

/// The kills with each rung's own weapon that take a place from the start to `rung`.
fn climbed(to: u8) -> Rule {
    let mut rule = Rule::NEW;
    for _ in 0..to {
        let weapon = match rule.rung(place(0)) {
            Rung::Gun { gun, .. } => Weapon::Ladder(gun),
            Rung::Battery => Weapon::BatteryStrike,
        };
        rule = kill(&rule, 0, 1, weapon).0;
    }
    rule
}

#[test]
fn every_place_starts_on_the_first_gun() {
    for place in Place::all() {
        assert_eq!(Rule::NEW.rung(place), Rung::FIRST);
        assert_eq!(Rule::NEW.rung(place).number(), 1);
        assert_eq!(Rule::NEW.rung(place).kills_to_go(), 2);
    }
    assert_eq!(Rule::NEW.outcome(), Outcome::Playing);
}

#[test]
fn two_kills_with_the_gun_move_to_the_next_at_once() {
    let (one, action) = kill(&Rule::NEW, 3, 7, Weapon::Ladder(Gun::FIRST));
    assert_eq!(one.rung(place(3)), Rung::Gun { gun: Gun::FIRST, kills: GunKills::One });
    assert_eq!(action, None);
    let (two, action) = kill(&one, 3, 8, Weapon::Ladder(Gun::FIRST));
    let next = Rung::Gun { gun: gun(1), kills: GunKills::None };
    assert_eq!(two.rung(place(3)), next);
    assert_eq!(action, Some(Action::Arm { place: place(3), rung: next }));
    assert_eq!(next.number(), 2);
    // Nobody else moved.
    assert!(Place::all().filter(|&p| p != place(3)).all(|p| two.rung(p) == Rung::FIRST));
}

#[test]
fn only_the_rungs_own_weapon_counts() {
    let on_third = climbed(4);
    assert_eq!(on_third.rung(place(0)), Rung::Gun { gun: gun(2), kills: GunKills::None });
    // A grenade, another ladder gun (a bullet of the last gun still flying), the battery's strike.
    for weapon in [Weapon::Other, Weapon::Ladder(gun(1)), Weapon::Ladder(gun(3)), Weapon::BatteryStrike] {
        assert_eq!(kill(&on_third, 0, 5, weapon), (on_third, None), "{weapon:?}");
    }
}

#[test]
fn suicides_and_deaths_change_nothing() {
    let rule = climbed(5);
    assert_eq!(kill(&rule, 0, 0, Weapon::Ladder(gun(2))), (rule, None));
    // Being killed changes nothing of the victim's rung (no demotion).
    let (after, _) = kill(&rule, 4, 0, Weapon::Ladder(Gun::FIRST));
    assert_eq!(after.rung(place(0)), rule.rung(place(0)));
}

#[test]
fn the_last_guns_second_kill_gives_the_battery() {
    let rule = climbed(29);
    assert_eq!(rule.rung(place(0)), Rung::Gun { gun: Gun::LAST, kills: GunKills::One });
    let (battery, action) = kill(&rule, 0, 2, Weapon::Ladder(Gun::LAST));
    assert_eq!(battery.rung(place(0)), Rung::Battery);
    assert_eq!(action, Some(Action::Arm { place: place(0), rung: Rung::Battery }));
    assert_eq!(Rung::Battery.number(), 16);
    assert_eq!(Rung::Battery.kills_to_go(), 1);
}

#[test]
fn one_battery_strike_wins_and_nothing_counts_after() {
    let rule = climbed(30);
    // On the battery a gun's kill does not count.
    assert_eq!(kill(&rule, 0, 2, Weapon::Ladder(Gun::LAST)), (rule, None));
    let (won, action) = kill(&rule, 0, 2, Weapon::BatteryStrike);
    assert_eq!(won.outcome(), Outcome::Won(place(0)));
    assert_eq!(action, Some(Action::Won { place: place(0) }));
    assert_eq!(won.leaders(16).collect::<heapless_vec::V>(), heapless_vec::of(&[0]));
    // Kills after the end change nothing.
    assert_eq!(kill(&won, 1, 2, Weapon::Ladder(Gun::FIRST)), (won, None));
}

#[test]
fn at_the_time_limit_the_most_progress_leads_ties_share() {
    let mut rule = Rule::NEW;
    assert_eq!(rule.leaders(4).count(), 0, "no ladder kill, no leader");
    for (killer, kills) in [(1u8, 3u8), (2, 3), (3, 2)] {
        for _ in 0..kills {
            let Rung::Gun { gun, .. } = rule.rung(place(killer)) else { unreachable!() };
            rule = kill(&rule, killer, 0, Weapon::Ladder(gun)).0;
        }
    }
    assert_eq!(rule.leaders(4).collect::<heapless_vec::V>(), heapless_vec::of(&[1, 2]));
    // A place outside the match does not lead.
    assert_eq!(rule.leaders(2).collect::<heapless_vec::V>(), heapless_vec::of(&[1]));
}

#[test]
fn the_wire_reads_back_what_it_wrote() {
    let mut rule = climbed(30);
    rule = kill(&rule, 5, 1, Weapon::Ladder(Gun::FIRST)).0;
    rule = kill(&rule, 0, 1, Weapon::BatteryStrike).0;
    let mut bytes = [0u8; 64];
    let mut len = 3; // some rule's bytes before
    rule.fields(&mut |field| match field.value {
        Value::U8(byte) => {
            bytes[len] = byte;
            len += 1;
        }
        Value::U16(_) => unreachable!(),
    });
    assert_eq!(len - 3, BYTES);
    bytes[len..len + 2].copy_from_slice(&(BYTES as u16).to_le_bytes());
    len += 2;
    let back = Rule::read_back(&bytes[..len]).unwrap();
    assert_eq!((back.at, back.rule), (3, rule));
    assert!(back.rule.untouched_from(6));
    assert!(!back.rule.untouched_from(5));
}

#[test]
fn the_wire_refuses_what_no_match_makes() {
    let mut bytes = [0u8; BYTES + 2];
    bytes[BYTES..].copy_from_slice(&(BYTES as u16).to_le_bytes());
    assert!(Rule::read_back(&bytes).is_ok());
    let refused = |at: usize, byte: u8| {
        let mut bad = bytes;
        bad[at] = byte;
        Rule::read_back(&bad).unwrap_err()
    };
    assert_eq!(refused(4, 31), WireError::Rung);
    // A winner past the places, or one not on the battery.
    assert_eq!(refused(PLACES, 21), WireError::Winner);
    assert_eq!(refused(PLACES, 1), WireError::Winner);
    let mut won = bytes;
    won[0] = 30;
    won[PLACES] = 1;
    assert_eq!(Rule::read_back(&won).unwrap().rule.outcome(), Outcome::Won(place(0)));
    // A size that is not the rule's.
    let mut sized = [0u8; BYTES + 3];
    sized[BYTES + 1..].copy_from_slice(&(BYTES as u16 + 1).to_le_bytes());
    assert_eq!(Rule::read_back(&sized).unwrap_err(), WireError::Size);
    assert_eq!(Rule::read_back(&bytes[..5]).unwrap_err(), WireError::Short);
}

#[test]
fn every_rung_has_one_byte() {
    let mut seen = 0;
    for byte in 0..=u8::MAX {
        if let Some(rung) = Rung::of_byte(byte) {
            assert_eq!(rung.byte(), byte);
            seen += 1;
        }
    }
    assert_eq!(seen, usize::from(GUNS as u8 * KILLS_A_GUN) + 1);
}

/// A fixed list of places, the crate being `no_std`.
mod heapless_vec {
    use super::Place;

    #[derive(Debug, Default, PartialEq, Eq)]
    pub struct V {
        places: [u8; super::PLACES],
        len: usize,
    }

    impl FromIterator<Place> for V {
        fn from_iter<I: IntoIterator<Item = Place>>(iter: I) -> Self {
            let mut v = V::default();
            for place in iter {
                v.places[v.len] = place.get();
                v.len += 1;
            }
            v
        }
    }

    pub fn of(places: &[u8]) -> V {
        places.iter().map(|&p| Place::new(p).unwrap()).collect()
    }
}

#[test]
fn a_ladders_entry_reads_back_and_refuses_shared_items() {
    let guns = core::array::from_fn(|at| LadderGun {
        gun: 100 + at as u16,
        ammo: 500 + (at as u16 % 4),
        gun_item: at as u8,
        ammo_item: GUNS as u8 + (at as u8 % 4),
    });
    let ladder = Ladder::new(guns).unwrap();
    let bytes = ladder.bytes();
    assert_eq!(Ladder::parse(&bytes), Ok(ladder));
    assert_eq!(ladder.of_dict_id(103), Some(gun(3)));
    assert_eq!(ladder.of_dict_id(99), None);
    assert_eq!(Ladder::parse(&bytes[1..]), Err(LadderError::Shape));
    let mut shared = guns;
    shared[2].gun_item = 1;
    assert_eq!(Ladder::new(shared), Err(LadderError::Shared));
    let mut past = guns;
    past[0].ammo_item = MAX_ITEMS;
    assert_eq!(Ladder::new(past), Err(LadderError::Item));
}
