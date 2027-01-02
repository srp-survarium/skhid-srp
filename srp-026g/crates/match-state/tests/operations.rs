//! Each operation that changes which rows a table has, against the obvious slow model: a random
//! sequence of them on the table and on plain `Vec`s and maps, compared after every one.

use std::collections::BTreeMap;

use engine_math::GameTime;
use match_state::column::{Full, List, Range, Row};
use match_state::error::Refused;
use match_state::id::{Kit, Place, Slot, WeaponSlot};
use match_state::players::{head, items, rest};
use match_state::{Setup, World, anim, objects, places, rules, setup, statistics};
use world_frame::Section;
use world_frame::animation::{Fade, Head, Operand};

/// A xorshift: the same sequence every run.
struct Random(u32);

impl Random {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    fn below(&mut self, bound: usize) -> usize {
        self.next() as usize % bound.max(1)
    }
}

fn boxed_world() -> Box<World> {
    let mut room = Box::<World>::new_uninit();
    World::place(&mut room);
    // SAFETY: `World::place` wrote it.
    unsafe { room.assume_init() }
}

fn place(index: usize) -> Place {
    Place::new(index).expect("a place")
}

/// The held objects: a late joiner's come to the list's front, and what is out of its set is
/// found by its grenade or trap whatever rank that has now.
#[test]
fn held_objects_bound_thrown_and_laid() {
    #[derive(Clone, Copy, PartialEq)]
    struct Object {
        stable: u32,
        kind: objects::Bound,
    }
    let mut world = boxed_world();
    let state = &mut world.objects;
    let mut random = Random(0x1234_5678);
    let mut list: Vec<Object> = Vec::new();
    let mut made = 0u32;
    // What is out, by the object's stable number: a fuse's id, a body's speed, a cloud's time,
    // a trap's timer.
    let mut thrown: BTreeMap<u32, u32> = BTreeMap::new();
    let mut flights: BTreeMap<u32, f32> = BTreeMap::new();
    let mut toxic: BTreeMap<u32, u32> = BTreeMap::new();
    let mut laid: BTreeMap<u32, u32> = BTreeMap::new();
    let ranks = |list: &[Object], kind: objects::Bound| -> Vec<u32> {
        list.iter()
            .filter(|object| object.kind == kind)
            .map(|object| object.stable)
            .collect()
    };
    for step in 0..4000 {
        let grenades = ranks(&list, objects::Bound::Grenade);
        let traps = ranks(&list, objects::Bound::Trap);
        let grenade = random.below(grenades.len() + 2);
        let trap = random.below(traps.len() + 2);
        let grenade_id = objects::GrenadeIx::new(grenade).expect("below the bound");
        let trap_id = objects::TrapIx::new(trap).expect("below the bound");
        let mark = random.next();
        match random.below(12) {
            0 if list.len() < 300 => {
                let bound: Vec<objects::Bound> = (0..random.below(7))
                    .map(|_| {
                        if random.below(3) == 0 {
                            objects::Bound::Trap
                        } else {
                            objects::Bound::Grenade
                        }
                    })
                    .collect();
                state.bind(&bound).expect("room in the list");
                let new: Vec<Object> = bound
                    .iter()
                    .map(|kind| {
                        made += 1;
                        Object {
                            stable: made,
                            kind: *kind,
                        }
                    })
                    .collect();
                list.splice(0..0, new);
            }
            1 | 2 => {
                let fuse = objects::Fuse {
                    explodes: GameTime(step),
                    id: mark,
                };
                match grenades.get(grenade) {
                    Some(stable) => {
                        state.arm(grenade_id, fuse).expect("a grenade of the list");
                        thrown.insert(*stable, mark);
                    }
                    None => assert_eq!(state.arm(grenade_id, fuse), Err(Refused::Missing { table: "Grenades" })),
                }
            }
            3 => {
                let took = state.thrown.take(grenade_id).map(|row| row.fuse.id);
                assert_eq!(took, grenades.get(grenade).and_then(|stable| thrown.remove(stable)));
            }
            4 => {
                let body = objects::Body {
                    linear_velocity: engine_math::Vec3 {
                        x: mark as f32,
                        y: 0.0,
                        z: 0.0,
                    },
                    ..Row::EMPTY
                };
                if let Some(stable) = grenades.get(grenade) {
                    state.fly(grenade_id, body).expect("a grenade of the list");
                    flights.insert(*stable, mark as f32);
                }
            }
            5 => {
                let took = state.flights.take(grenade_id).map(|row| row.body.linear_velocity.x);
                assert_eq!(took, grenades.get(grenade).and_then(|stable| flights.remove(stable)));
            }
            6 => {
                if let Some(stable) = grenades.get(grenade) {
                    let cloud = objects::Toxic {
                        blast: GameTime(mark),
                        ..Row::EMPTY
                    };
                    state.poison(grenade_id, cloud).expect("a grenade of the list");
                    toxic.insert(*stable, mark);
                }
            }
            7 => {
                // A round's start: every third grenade's cloud goes.
                let went = state.toxic.take_where(|grenade| grenade.index() % 3 == 0);
                let before = toxic.len();
                for (rank, stable) in grenades.iter().enumerate() {
                    if rank % 3 == 0 {
                        toxic.remove(stable);
                    }
                }
                assert_eq!(went, before - toxic.len());
            }
            8 | 9 => {
                let placed = objects::Placed {
                    state_timer: mark,
                    ..Row::EMPTY
                };
                match traps.get(trap) {
                    Some(stable) => {
                        state
                            .lay(trap_id, objects::Stage::Disarmed, placed)
                            .expect("a trap of the list");
                        laid.insert(*stable, mark);
                    }
                    None => assert_eq!(
                        state.lay(trap_id, objects::Stage::Fired, placed),
                        Err(Refused::Missing { table: "the traps" })
                    ),
                }
            }
            10 => {
                let took = state.laid.take(trap_id).map(|row| row.placed.state_timer);
                assert_eq!(took, traps.get(trap).and_then(|stable| laid.remove(stable)));
            }
            _ => {}
        }
        // The list: each object's kind and its rank among its kind.
        let grenades = ranks(&list, objects::Bound::Grenade);
        let traps = ranks(&list, objects::Bound::Trap);
        assert_eq!(state.held.len(), list.len());
        assert_eq!(state.grenades.len(), grenades.len());
        assert_eq!(state.traps(), traps.len());
        let (mut next_grenade, mut next_trap) = (0, 0);
        for (what, object) in state.held.what.live().iter().zip(&list) {
            match (what, object.kind) {
                (objects::HeldKind::Grenade(rank), objects::Bound::Grenade) => {
                    assert_eq!(rank.index(), next_grenade);
                    next_grenade += 1;
                }
                (objects::HeldKind::Trap(rank), objects::Bound::Trap) => {
                    assert_eq!(rank.index(), next_trap);
                    next_trap += 1;
                }
                _ => panic!("step {step}: a held object of another kind than the model's"),
            }
        }
        // What is out: by rank, rising, each naming the object it named.
        let by_rank = |of: &[u32], out: &BTreeMap<u32, u32>| -> Vec<(usize, u32)> {
            of.iter()
                .enumerate()
                .filter_map(|(rank, stable)| Some((rank, *out.get(stable)?)))
                .collect()
        };
        let table: Vec<_> = state
            .thrown
            .of()
            .iter()
            .zip(state.thrown.fuse.live().iter())
            .map(|(of, fuse)| (of.index(), fuse.id))
            .collect();
        assert_eq!(table, by_rank(&grenades, &thrown), "step {step}: the thrown");
        let table: Vec<_> = state
            .toxic
            .of()
            .iter()
            .zip(state.toxic.cloud.live().iter())
            .map(|(of, cloud)| (of.index(), cloud.blast.0))
            .collect();
        assert_eq!(table, by_rank(&grenades, &toxic), "step {step}: the clouds");
        let table: Vec<_> = state
            .laid
            .of()
            .iter()
            .zip(state.laid.placed.live().iter())
            .map(|(of, placed)| (of.index(), placed.state_timer))
            .collect();
        assert_eq!(table, by_rank(&traps, &laid), "step {step}: the laid");
        let table: Vec<_> = state
            .flights
            .of()
            .iter()
            .zip(state.flights.body.live().iter())
            .map(|(of, body)| (of.index(), body.linear_velocity.x))
            .collect();
        let expected: Vec<_> = grenades
            .iter()
            .enumerate()
            .filter_map(|(rank, stable)| Some((rank, *flights.get(stable)?)))
            .collect();
        assert_eq!(table, expected, "step {step}: the flights");
    }
    // The state is one the format has bytes for: the writer's own walk of the order holds.
    let mut bytes = vec![0u8; 4 * world_frame::MAX_BODY];
    match_state::wire::encode_section(&world, Section::Objects, &mut bytes).expect("the objects are written");

    // A full table says so by its name, and holds what it held.
    let state = &mut world.objects;
    let more = vec![objects::Bound::Grenade; objects::MAX_OUT + 1 - state.grenades.len().min(objects::MAX_OUT)];
    state.bind(&more).expect("room in the list");
    state.thrown.take_where(|_| true);
    for rank in 0..objects::MAX_OUT {
        state
            .arm(objects::GrenadeIx::new(rank).expect("a rank"), Row::EMPTY)
            .expect("room below the bound");
    }
    let last = objects::GrenadeIx::new(objects::MAX_OUT).expect("a rank");
    assert_eq!(
        state.arm(last, Row::EMPTY),
        Err(Refused::Full(Full {
            table: "ThrownGrenades",
            capacity: objects::MAX_OUT
        }))
    );
    assert_eq!(state.thrown.len(), objects::MAX_OUT);
    let all = vec![objects::Bound::Trap; objects::MAX_HELD];
    assert_eq!(
        state.bind(&all),
        Err(Full {
            table: "HeldList",
            capacity: objects::MAX_HELD
        })
    );
}

/// The map's objects: an anomaly's states come and go in the middle of the groups and zones,
/// and what an artefact has beside its state is found by the artefact.
#[test]
fn anomalies_change_state_and_artefacts_are_found() {
    let mut world = boxed_world();
    let state = &mut world.objects;
    let mut random = Random(0x0BAD_5EED);
    // Each anomaly's current state: its groups, each a list of zones (a mark for one that is
    // on), and whether the group keeps all on.
    type Groups = Vec<(bool, Vec<Option<u32>>)>;
    let mut model: Vec<Option<Groups>> = Vec::new();
    for _ in 0..12 {
        let kinds = [objects::Kind::Sponge, objects::Kind::Onyx, objects::Kind::Sponge];
        state
            .add_anomaly(Row::EMPTY, Some((2, &kinds[..])))
            .expect("room for the map's anomalies");
        model.push(None);
    }
    assert_eq!(state.containers.len(), 24);
    assert_eq!(state.artefacts.len(), 36);
    let growth = state.anomalies.growth[objects::AnomalyIx::new(5).expect("an anomaly")].expect("it grows");
    assert_eq!(
        (
            growth.containers.first(),
            growth.artefacts.first(),
            growth.artefacts.len()
        ),
        (10, 15, 3)
    );

    let mut releases: BTreeMap<usize, u32> = BTreeMap::new();
    let mut flights: BTreeMap<usize, u32> = BTreeMap::new();
    let mut bursts: BTreeMap<usize, u32> = BTreeMap::new();
    let mut gases: BTreeMap<(usize, usize), u32> = BTreeMap::new();
    for step in 0..3000 {
        let anomaly = random.below(model.len());
        let id = objects::AnomalyIx::new(anomaly).expect("an anomaly");
        let artefact = random.below(40);
        let artefact_id = objects::ArtefactIx::new(artefact).expect("below the bound");
        let grown = artefact < 36;
        let mark = random.next();
        match random.below(10) {
            0..=2 => {
                let groups: Vec<objects::NewGroup> = (0..random.below(4))
                    .map(|_| {
                        let zones = random.below(5);
                        if random.below(2) == 0 {
                            objects::NewGroup::KeepAll { zones }
                        } else {
                            objects::NewGroup::Switched {
                                next_recharge: GameTime(mark),
                                zones,
                            }
                        }
                    })
                    .collect();
                let laid = state
                    .begin_state(id, step as u8, GameTime(mark), &groups)
                    .expect("room for a state");
                assert_eq!(laid.len(), groups.len());
                // The rule turns some zones on and off: in place.
                let mut new = Vec::new();
                for (group, made) in laid.ids().zip(&groups) {
                    let zones = state.groups.group[group].zones();
                    let keeps = matches!(made, objects::NewGroup::KeepAll { .. });
                    let mut marks = Vec::new();
                    for zone in zones.ids() {
                        assert_eq!(
                            state.zones.zone[zone].is_some(),
                            keeps,
                            "a new zone is on in a group that keeps all"
                        );
                        let on = keeps || random.below(2) == 0;
                        let mark = random.next() | 1;
                        state.zones.zone[zone] = on.then_some(objects::DamageZone {
                            last_hit: match_state::units::Moment::of_wire(mark & 0x7FFF_FFFF),
                            hitting: false,
                            spare: [0; 3],
                        });
                        marks.push(on.then_some(mark & 0x7FFF_FFFF));
                    }
                    new.push((keeps, marks));
                }
                model[anomaly] = Some(new);
            }
            3 => {
                state.end_state(id).expect("an anomaly of the map");
                model[anomaly] = None;
            }
            4 if grown => {
                state
                    .release(
                        artefact_id,
                        objects::Release {
                            released: GameTime(mark),
                            ..Row::EMPTY
                        },
                    )
                    .expect("room");
                releases.insert(artefact, mark);
            }
            4 => assert_eq!(
                state.release(artefact_id, Row::EMPTY),
                Err(Refused::Missing { table: "Artefacts" })
            ),
            5 => assert_eq!(
                state.releases.take(artefact_id).map(|row| row.release.released.0),
                releases.remove(&artefact)
            ),
            6 if grown => {
                if random.below(2) == 0 {
                    let body = objects::Body {
                        transform: [mark as f32; 16],
                        ..Row::EMPTY
                    };
                    state.sponge_flies(artefact_id, body).expect("room");
                    flights.insert(artefact, mark);
                } else {
                    let cloud = objects::Burst {
                        exploded: GameTime(mark),
                        ..Row::EMPTY
                    };
                    state
                        .sponge_bursts(artefact_id, cloud, Row::EMPTY, [0.0; 16])
                        .expect("room");
                    bursts.insert(artefact, mark);
                }
            }
            7 => {
                assert_eq!(
                    state
                        .sponge_flights
                        .take(artefact_id)
                        .map(|row| row.body.transform[3] as u32),
                    flights.remove(&artefact).map(|mark| mark as f32 as u32)
                );
                assert_eq!(
                    state.sponge_bursts.take(artefact_id).map(|row| row.cloud.exploded.0),
                    bursts.remove(&artefact)
                );
            }
            8 if grown => {
                let slot = random.below(objects::GAS_SLOTS);
                let at = objects::GasAt {
                    artefact: artefact_id,
                    slot: objects::GasSlot::new(slot).expect("a zone"),
                };
                if random.below(3) == 0 {
                    assert_eq!(
                        state.gases.take(at).map(|row| row.gas.started.0),
                        gases.remove(&(artefact, slot))
                    );
                } else if gases.len() < objects::MAX_GASES {
                    state
                        .leave_gas(
                            at,
                            objects::Gas {
                                started: GameTime(mark),
                                ..Row::EMPTY
                            },
                            Row::EMPTY,
                        )
                        .expect("room");
                    gases.insert((artefact, slot), mark);
                }
            }
            _ => {}
        }
        // Every anomaly's groups and every group's zones: one range each, each starting where
        // the one before ended, with the zones the model has.
        let (mut next_group, mut next_zone) = (0, 0);
        for (anomaly, expected) in model.iter().enumerate() {
            let current = state.anomalies.state[objects::AnomalyIx::new(anomaly).expect("an anomaly")];
            assert_eq!(current.is_some(), expected.is_some(), "step {step}: anomaly {anomaly}");
            let (Some(current), Some(expected)) = (current, expected) else {
                continue;
            };
            assert_eq!(
                (current.groups.first(), current.groups.len()),
                (next_group, expected.len())
            );
            next_group += expected.len();
            for (group, (keeps, marks)) in current.groups.ids().zip(expected) {
                let group = state.groups.group[group];
                assert_eq!(matches!(group, objects::Group::KeepAll { .. }), *keeps);
                assert_eq!((group.zones().first(), group.zones().len()), (next_zone, marks.len()));
                next_zone += marks.len();
                let zones: Vec<_> = state
                    .zones
                    .zone
                    .live()
                    .of(group.zones())
                    .iter()
                    .map(|zone| zone.and_then(|zone| zone.last_hit).map(|hit| hit.ms()))
                    .collect();
                assert_eq!(&zones, marks, "step {step}: the zones of anomaly {anomaly}");
            }
        }
        assert_eq!((state.groups.len(), state.zones.len()), (next_group, next_zone));
        let table: Vec<_> = state.releases.of().iter().map(|of| of.index()).collect();
        assert_eq!(table, releases.keys().copied().collect::<Vec<_>>());
        let table: Vec<_> = state.sponge_flights.of().iter().map(|of| of.index()).collect();
        assert_eq!(table, flights.keys().copied().collect::<Vec<_>>());
        let table: Vec<_> = state.sponge_bursts.of().iter().map(|of| of.index()).collect();
        assert_eq!(table, bursts.keys().copied().collect::<Vec<_>>());
        let table: Vec<_> = state
            .gases
            .at()
            .iter()
            .zip(state.gases.gas.live().iter())
            .map(|(at, gas)| ((at.artefact.index(), at.slot.index()), gas.started.0))
            .collect();
        assert_eq!(table, gases.iter().map(|(at, mark)| (*at, *mark)).collect::<Vec<_>>());
        let own = state.gases_of(artefact_id);
        assert_eq!(own.len(), gases.keys().filter(|(of, _)| *of == artefact).count());
    }
    // A state with more zones than the table has room for is refused, and nothing changes.
    let before = (world.objects.groups.len(), world.objects.zones.len());
    let wide = [objects::NewGroup::KeepAll {
        zones: objects::MAX_ZONES + 1,
    }];
    let first = objects::AnomalyIx::FIRST;
    assert_eq!(
        world.objects.begin_state(first, 0, GameTime(0), &wide),
        Err(Refused::Full(Full {
            table: "Zones",
            capacity: objects::MAX_ZONES
        }))
    );
    assert_eq!((world.objects.groups.len(), world.objects.zones.len()), before);
}

/// A body's lists: a part's affects and summed hits, a place's recent hits and turn samples,
/// each owner's rows together in the order they came.
#[test]
fn a_body_s_affects_hits_and_turns() {
    let mut world = boxed_world();
    let state = &mut world.rest;
    let mut random = Random(0xC0FF_EE11);
    type Owner = (usize, usize);
    let mut parts = [0usize; 4];
    let mut affects: BTreeMap<Owner, Vec<(rest::Affect, u32)>> = BTreeMap::new();
    let mut hits: BTreeMap<Owner, Vec<u32>> = BTreeMap::new();
    let mut recent: BTreeMap<usize, Vec<u32>> = BTreeMap::new();
    let mut turns: BTreeMap<usize, Vec<u32>> = BTreeMap::new();
    for step in 0..6000u32 {
        let at_place = random.below(parts.len());
        let at_part = random.below(4);
        let owner = rest::PartOf {
            place: place(at_place),
            part: rest::PartIx::new(at_part).expect("a part"),
        };
        let has_part = at_part < parts[at_place];
        let mark = random.next();
        match random.below(16) {
            0 => {
                let count = random.below(5);
                state
                    .set_parts(place(at_place), &vec![<rest::Pool as Row>::EMPTY; count])
                    .expect("parts within the bound");
                parts[at_place] = count;
                affects.retain(|(of, _), _| *of != at_place);
                hits.retain(|(of, _), _| *of != at_place);
                recent.remove(&at_place);
            }
            1..=3 => {
                let kind = rest::Affect::ALL[random.below(rest::Affect::ALL.len())];
                let list = affects.entry((at_place, at_part)).or_default();
                let result = state.begin_affect(owner, kind, GameTime(mark));
                if !has_part {
                    assert_eq!(result, Err(Refused::Missing { table: "Parts" }));
                } else if list.len() == rest::PART_AFFECTS {
                    assert_eq!(
                        result,
                        Err(Refused::Full(Full {
                            table: "a part's affects",
                            capacity: rest::PART_AFFECTS
                        }))
                    );
                } else {
                    result.expect("room in the part");
                    list.push((kind, mark));
                    let first = list.iter().position(|(of, _)| *of == kind).expect("it is there");
                    let found = state.affect_of(owner, kind).expect("the part has one of the kind");
                    assert_eq!(found.index(), state.affects.run(owner).first() + first);
                }
            }
            4 => {
                // One is cured: any row of the table.
                if !state.affects.is_empty() {
                    let nth = random.below(state.affects.len());
                    state.affects.remove(state.affects.id(nth).expect("a live row"));
                    let mut left = nth;
                    for list in affects.values_mut() {
                        if left < list.len() {
                            list.remove(left);
                            break;
                        }
                        left -= list.len();
                    }
                }
            }
            5 => {
                // Those whose time is over go.
                let went = state.affects.retain(|table, id| table.affect[id].ends.0 % 4 != 0);
                let before: usize = affects.values().map(Vec::len).sum();
                affects
                    .values_mut()
                    .for_each(|list| list.retain(|(_, ends)| ends % 4 != 0));
                assert_eq!(went, before - affects.values().map(Vec::len).sum::<usize>());
            }
            6..=9 => {
                // A part of the first place is hit until its 64 are full.
                let owner = rest::PartOf {
                    place: place(0),
                    part: owner.part,
                };
                let result = state.sum_hit(
                    owner,
                    rest::PartHit {
                        hit_id: mark,
                        damage: 1.0,
                    },
                );
                if at_part >= parts[0] {
                    assert_eq!(result, Err(Refused::Missing { table: "Parts" }));
                } else {
                    let list = hits.entry((0, at_part)).or_default();
                    let (_, went) = result.expect("room in the pool");
                    assert_eq!(went, list.len() == rest::PART_HITS);
                    if went {
                        list.remove(0);
                    }
                    list.push(mark);
                }
            }
            10 => {
                state.forget_hits(owner);
                hits.remove(&(at_place, at_part));
            }
            11 => {
                state
                    .recent_hits
                    .add(rest::Recent {
                        of: place(at_place),
                        hit: rest::RecentHit {
                            at: GameTime(mark),
                            stopping_speed: 0.0,
                        },
                    })
                    .expect("room in the pool");
                recent.entry(at_place).or_default().push(mark);
            }
            12 => {
                state.recent_hits.retain(|table, id| table.hit[id].at.0 % 3 != 0);
                recent.values_mut().for_each(|list| list.retain(|at| at % 3 != 0));
            }
            13 => {
                let list = turns.entry(at_place).or_default();
                // The expired ones go first, the oldest of the place.
                let expired = random.below(list.len() + 1).min(3);
                let run = state.turns.run(place(at_place));
                state
                    .turns
                    .remove_all(Range::new(run.first(), expired).expect("within the table"));
                list.drain(..expired);
                state
                    .sample_turn(
                        place(at_place),
                        rest::Turn {
                            at: GameTime(mark),
                            yaw: 0.0,
                        },
                    )
                    .expect("room for a sample");
                list.push(mark);
            }
            14 => {
                state.new_life(place(at_place));
                affects.retain(|(of, _), _| *of != at_place);
                hits.retain(|(of, _), _| *of != at_place);
                recent.remove(&at_place);
            }
            _ if step % 50 == 0 => {
                state.leave(place(at_place));
                parts[at_place] = 0;
                affects.retain(|(of, _), _| *of != at_place);
                hits.retain(|(of, _), _| *of != at_place);
                recent.remove(&at_place);
                turns.remove(&at_place);
            }
            _ => {}
        }
        let table: Vec<_> = state
            .affects
            .of()
            .iter()
            .zip(state.affects.affect.live().iter())
            .map(|(of, affect)| ((of.place.index(), of.part.index()), (affect.kind, affect.ends.0)))
            .collect();
        let expected: Vec<_> = affects
            .iter()
            .flat_map(|(of, list)| list.iter().map(|row| (*of, *row)))
            .collect();
        assert_eq!(table, expected, "step {step}: the affects");
        let table: Vec<_> = state
            .part_hits
            .of()
            .iter()
            .zip(state.part_hits.hit.live().iter())
            .map(|(of, hit)| ((of.place.index(), of.part.index()), hit.hit_id))
            .collect();
        let expected: Vec<_> = hits
            .iter()
            .flat_map(|(of, list)| list.iter().map(|row| (*of, *row)))
            .collect();
        assert_eq!(table, expected, "step {step}: the summed hits");
        let table: Vec<_> = state
            .recent_hits
            .of()
            .iter()
            .zip(state.recent_hits.hit.live().iter())
            .map(|(of, hit)| (of.index(), hit.at.0))
            .collect();
        let expected: Vec<_> = recent
            .iter()
            .flat_map(|(of, list)| list.iter().map(|row| (*of, *row)))
            .collect();
        assert_eq!(table, expected, "step {step}: the recent hits");
        let table: Vec<_> = state
            .turns
            .of()
            .iter()
            .zip(state.turns.turn.live().iter())
            .map(|(of, turn)| (of.index(), turn.at.0))
            .collect();
        let expected: Vec<_> = turns
            .iter()
            .flat_map(|(of, list)| list.iter().map(|row| (*of, *row)))
            .collect();
        assert_eq!(table, expected, "step {step}: the turn samples");
    }
    // A place has a sample a millisecond of the record's reach, and no more.
    let first = place(0);
    state.turns.remove_all(state.turns.run(first));
    for at in 0..rest::PLACE_TURNS as u32 {
        state
            .sample_turn(
                first,
                rest::Turn {
                    at: GameTime(at),
                    yaw: 0.0,
                },
            )
            .expect("room for a sample");
    }
    assert_eq!(
        state.sample_turn(first, Row::EMPTY),
        Err(Refused::Full(Full {
            table: "a place's turn samples",
            capacity: rest::PLACE_TURNS
        }))
    );
}

/// What a player has: an item put in a slot and taken out of it, with what only its class has.
#[test]
fn items_put_taken_used_and_held() {
    let mut world = boxed_world();
    let state = &mut world.items;
    let mut random = Random(0x5107_5107);
    #[derive(Clone, Copy, PartialEq, Debug)]
    enum Held {
        Plain,
        Medicine,
        Tank(u32),
        Gun(u32),
    }
    let mut slots: BTreeMap<(usize, usize), Held> = BTreeMap::new();
    let mut courses: BTreeMap<(usize, usize), (u32, usize)> = BTreeMap::new();
    let mut hands: [Option<WeaponSlot>; 3] = [None; 3];
    for step in 0..5000 {
        let (at_place, at_slot) = (random.below(3), random.below(23));
        let slot = items::SlotIx::of(place(at_place), Slot::new(at_slot).expect("a slot"));
        let weapon = WeaponSlot::of_wire(at_slot as u8);
        let mark = random.next();
        match random.below(10) {
            0..=3 => {
                let (put, held) = match random.below(4) {
                    0 => (items::Put::Plain, Held::Plain),
                    1 => (items::Put::Medicine, Held::Medicine),
                    2 => (
                        items::Put::OxygenTank(items::Tank {
                            amount_ms: mark,
                            ..Row::EMPTY
                        }),
                        Held::Tank(mark),
                    ),
                    _ => (
                        items::Put::Gun(items::Gun {
                            random: mark,
                            ..Row::EMPTY
                        }),
                        Held::Gun(mark),
                    ),
                };
                let result = state.put_item(slot, items::Left::Amount(3), put);
                if matches!(held, Held::Gun(_)) && weapon.is_none() {
                    assert_eq!(result, Err(Refused::Missing { table: "Guns" }));
                } else {
                    result.expect("an item the slot takes");
                    slots.insert((at_place, at_slot), held);
                    courses.remove(&(at_place, at_slot));
                    if weapon.is_some() && hands[at_place] == weapon {
                        hands[at_place] = None;
                    }
                }
            }
            4 => {
                state.take_item(slot);
                slots.remove(&(at_place, at_slot));
                courses.remove(&(at_place, at_slot));
                if weapon.is_some() && hands[at_place] == weapon {
                    hands[at_place] = None;
                }
            }
            5 | 6 => {
                let influences = random.below(8);
                let course = items::Course {
                    activity_ms: mark,
                    delay_ms: 0,
                };
                let result = state.start_course(slot, course, influences);
                if slots.get(&(at_place, at_slot)) == Some(&Held::Medicine) {
                    result.expect("a medicine's use");
                    courses.insert((at_place, at_slot), (mark, influences));
                } else {
                    assert_eq!(result, Err(Refused::Missing { table: "Slots" }));
                }
            }
            7 => {
                let took = state
                    .courses
                    .take(slot)
                    .map(|row| (row.course.activity_ms, row.applied.len()));
                assert_eq!(took, courses.remove(&(at_place, at_slot)));
            }
            8 => {
                let weapon = if random.below(2) == 0 {
                    WeaponSlot::First
                } else {
                    WeaponSlot::Second
                };
                let hand = items::InHands {
                    switch: Row::EMPTY,
                    recoil: items::Recoil {
                        seed: mark,
                        last_shot: None,
                    },
                    spread: Row::EMPTY,
                    aim: Row::EMPTY,
                    action: Row::EMPTY,
                    portable: Row::EMPTY,
                };
                let result = state.take_up(place(at_place), weapon, hand);
                if matches!(slots.get(&(at_place, weapon.slot().index())), Some(Held::Gun(_))) {
                    result.expect("a gun of the place");
                    hands[at_place] = Some(weapon);
                    assert_eq!(state.hands.recoil[place(at_place)].seed, mark);
                } else {
                    assert_eq!(result, Err(Refused::Missing { table: "Guns" }));
                }
            }
            _ if step % 40 == 0 => {
                state.clear(place(at_place));
                slots.retain(|(of, _), _| *of != at_place);
                courses.retain(|(of, _), _| *of != at_place);
                hands[at_place] = None;
            }
            _ => {
                state.put_away(place(at_place));
                hands[at_place] = None;
            }
        }
        for at_place in 0..3 {
            for at_slot in 0..23 {
                let slot = items::SlotIx::of(place(at_place), Slot::new(at_slot).expect("a slot"));
                let held = slots.get(&(at_place, at_slot)).copied();
                assert_eq!(state.slots.left[slot].is_some(), held.is_some(), "step {step}");
                let class = held.map(|held| match held {
                    Held::Plain => items::Class::Plain,
                    Held::Medicine => items::Class::Medicine,
                    Held::Tank(_) => items::Class::OxygenTank,
                    Held::Gun(_) => items::Class::Gun,
                });
                assert_eq!(held.is_some().then_some(state.slots.class[slot]), class);
                let tank = state.tank_of(slot).map(|id| state.tanks.tank[id].amount_ms);
                assert_eq!(tank.map(Held::Tank), held.filter(|held| matches!(held, Held::Tank(_))));
                if let Some(weapon) = WeaponSlot::of_wire(at_slot as u8) {
                    let gun = state.guns.gun[items::GunIx::of(place(at_place), weapon)].map(|gun| gun.random);
                    assert_eq!(gun.map(Held::Gun), held.filter(|held| matches!(held, Held::Gun(_))));
                }
            }
            assert_eq!(
                state.hands.held[place(at_place)],
                hands[at_place],
                "step {step}: the hands of {at_place}"
            );
            if hands[at_place].is_none() {
                assert_eq!(
                    state.hands.recoil[place(at_place)],
                    Row::EMPTY,
                    "empty hands hold nothing of a gun"
                );
            }
        }
        let table: Vec<_> = state
            .courses
            .slot()
            .iter()
            .zip(
                state
                    .courses
                    .course
                    .live()
                    .iter()
                    .zip(state.courses.applied.live().iter()),
            )
            .map(|(slot, (course, applied))| {
                (
                    (slot.place().index(), slot.slot().index()),
                    (course.activity_ms, applied.len()),
                )
            })
            .collect();
        assert_eq!(
            table,
            courses.iter().map(|(at, row)| (*at, *row)).collect::<Vec<_>>(),
            "step {step}: the courses"
        );
    }
}

/// A player's head: a battery in the hands, the artefacts of a kit, the profile's amounts.
#[test]
fn batteries_carried_and_artefacts_worn() {
    let mut world = boxed_world();
    let state = &mut world.heads;
    let mut random = Random(0x0A27_EFAC);
    let mut carried: BTreeMap<usize, u32> = BTreeMap::new();
    for _ in 0..2000 {
        let at = random.below(20);
        let mark = random.next();
        if random.below(2) == 0 {
            let battery = head::CarriedBattery {
                place: place(at),
                carrier: head::Carrier {
                    spotted: mark,
                    ..Row::EMPTY
                },
                action: Row::EMPTY,
                motion: Row::EMPTY,
                portable: Row::EMPTY,
            };
            state.carry(battery).expect("a row for each place");
            carried.insert(at, mark);
        } else {
            assert_eq!(
                state.carried.take(place(at)).map(|row| row.carrier.spotted),
                carried.remove(&at)
            );
        }
        let table: Vec<_> = state
            .carried
            .place()
            .iter()
            .zip(state.carried.carrier.live().iter())
            .map(|(of, carrier)| (of.index(), carrier.spotted))
            .collect();
        assert_eq!(table, carried.iter().map(|(at, mark)| (*at, *mark)).collect::<Vec<_>>());
        assert_eq!(state.battery_of(place(at)).is_some(), carried.contains_key(&at));
    }
    state.store(place(3), &[7, 8, 9]).expect("a profile's amounts");
    assert_eq!(state.stored[place(3)].left.live().as_slice(), &[7, 8, 9]);
    assert_eq!(
        state.store(place(3), &[0; head::MAX_STORED + 1]),
        Err(Full {
            table: "Stored",
            capacity: head::MAX_STORED
        })
    );
    state.leave(place(3));
    assert!(state.stored[place(3)].is_empty());

    // The slots of a kit against a plain list of them.
    for count in 1..=head::ARTEFACT_SLOTS {
        let begin = Slot::new(13).expect("a pocket");
        let mut slots = head::ArtefactSlots::new(begin, count).expect("one to six slots");
        let mut model: Vec<Option<usize>> = vec![None; count];
        for _ in 0..400 {
            let artefact = random.below(9);
            let id = head::ArtefactIx::new(artefact).expect("an artefact");
            match random.below(3) {
                0 => {
                    let nth = random.below(count + 1);
                    let empty = model.get(nth) == Some(&None);
                    assert_eq!(slots.put(nth, id), empty);
                    if empty {
                        model[nth] = Some(artefact);
                    }
                }
                1 if model.iter().all(Option::is_some) => {
                    let went = slots.put_after_all(id).map(|went| went.index());
                    assert_eq!(went, model.remove(0));
                    model.push(Some(artefact));
                }
                _ => {
                    let at = model.iter().position(|held| *held == Some(artefact));
                    assert_eq!(slots.take(id), at.is_some());
                    if let Some(at) = at {
                        model[at] = None;
                    }
                }
            }
            let held: Vec<_> = slots.held().map(|held| held.map(|id| id.index())).collect();
            assert_eq!(held, model);
        }
    }
    assert!(head::ArtefactSlots::new(Slot::FIRST, 0).is_none());
    assert!(head::ArtefactSlots::new(Slot::FIRST, head::ARTEFACT_SLOTS + 1).is_none());
}

/// The trees: one laid anew, lexemes taken out of one, one forgotten, and every other tree's
/// lexemes still have their operands.
#[test]
fn trees_laid_anew_and_lexemes_taken_out() {
    let mut world = boxed_world();
    let trees = &mut world.trees;
    let mut random = Random(0x7EE5_0001);
    // Each place's tree: its lexemes by a mark, each with its operands.
    type Lexemes = Vec<(f32, Vec<Operand>)>;
    let mut model: Vec<Option<Lexemes>> = vec![None; 6];
    for step in 0..2500 {
        let at = random.below(model.len());
        match random.below(6) {
            0..=2 => {
                let lexemes: Lexemes = (0..random.below(9))
                    .map(|_| {
                        let mark = random.next() as f32;
                        // Up to three operands at the top; one in three is a change, with what it changes from and
                        // to behind it, and one in three of those is a change again.
                        let mut operands = Vec::new();
                        for _ in 0..random.below(4) {
                            let mut to_come = 1;
                            while to_come > 0 {
                                to_come -= 1;
                                if operands.len() < 12 && random.below(3) == 0 {
                                    operands.push(Operand::WeightChange { fade: Fade::Slow, starts: random.next() });
                                    to_come += 2;
                                } else {
                                    operands.push(Operand::Weight { fade: Fade::Slow, weight: random.next() as f32 });
                                }
                            }
                        }
                        (mark, operands)
                    })
                    .collect();
                let needed: usize = lexemes.iter().map(|(_, operands)| operands.len()).sum();
                // The count may be over what is laid: the rest is given back.
                let asked = needed + random.below(3);
                let mut laying = trees
                    .lay(place(at), Head::default(), [0.0; 12], asked)
                    .expect("room for a tree");
                for (mark, operands) in &lexemes {
                    let lexeme = anim::Laid {
                        playing: anim::Playing {
                            seconds: *mark,
                            ..Row::EMPTY
                        },
                        clip_due: None,
                        weight_due: None,
                        moved: [0.0; 3],
                        shape: Row::EMPTY,
                    };
                    laying.lexeme(lexeme, operands).expect("room for the lexeme");
                }
                drop(laying);
                model[at] = Some(lexemes);
            }
            3 | 4 => {
                let went = trees.take_out(place(at), |lexemes, id| {
                    (lexemes.playing[id].seconds as u32).is_multiple_of(3)
                });
                let before = model[at].as_ref().map_or(0, Vec::len);
                if let Some(lexemes) = &mut model[at] {
                    lexemes.retain(|(mark, _)| !(*mark as u32).is_multiple_of(3));
                }
                assert_eq!(went, before - model[at].as_ref().map_or(0, Vec::len));
            }
            _ => {
                trees.forget(place(at));
                model[at] = None;
            }
        }
        let mut all = 0;
        for (at, expected) in model.iter().enumerate() {
            let tree = &trees.of[place(at)];
            assert_eq!(
                tree.head.get().is_some(),
                expected.is_some(),
                "step {step}: the tree of {at}"
            );
            let expected = expected.as_deref().unwrap_or_default();
            assert_eq!(tree.lexemes.len(), expected.len());
            assert_eq!(trees.operands_of(place(at)).first(), all);
            for (id, (mark, operands)) in tree.lexemes.ids().zip(expected) {
                assert_eq!(tree.lexemes.playing[id].seconds, *mark);
                // What a world's bits say: the operands at the top, not the records.
                assert_eq!(Some(tree.lexemes.shape[id].operand_count), anim::top_operands(operands));
                assert!(tree.lexemes.shape[id].operand_count <= anim::TOP_OPERANDS);
                assert_eq!(usize::from(tree.lexemes.operands[id].count), operands.len());
                let own = trees.operands_of_lexeme(place(at), id);
                assert_eq!(
                    trees.operands.operand.live().of(own),
                    operands.as_slice(),
                    "step {step}: a lexeme of {at}"
                );
                all += operands.len();
            }
            assert_eq!(
                tree.operand_count(),
                expected.iter().map(|(_, operands)| operands.len()).sum::<usize>()
            );
        }
        assert_eq!(trees.operands.len(), all, "step {step}: no operand of no tree");
    }
    // More operands than the table has room for: the laying is refused and the tree stays.
    let before = trees.of[place(0)].lexemes.len();
    assert!(
        trees
            .lay(place(0), Head::default(), [0.0; 12], anim::MAX_OPERANDS + 1)
            .is_err()
    );
    assert_eq!(trees.of[place(0)].lexemes.len(), before);
}

/// The batteries of the gather rule: each in the hands, in one container or on the ground.
#[test]
fn batteries_moved_between_hands_containers_and_ground() {
    let mut world = boxed_world();
    let state = &mut world.rules;
    let mut random = Random(0xBA77_E121);
    #[derive(Clone, Copy, PartialEq, Debug)]
    enum At {
        Hands,
        Container(usize),
        Ground(u32),
    }
    let mut model: Vec<At> = Vec::new();
    let mut containers: [Vec<usize>; 2] = [Vec::new(), Vec::new()];
    for step in 0..3000 {
        let mark = random.next();
        let (to, at) = match random.below(3) {
            0 => (rules::BatteryTo::Hands, At::Hands),
            1 => {
                let container = random.below(2);
                let id = rules::ContainerIx::new(container).expect("a container");
                (
                    rules::BatteryTo::Container {
                        container: id,
                        spotted: mark,
                    },
                    At::Container(container),
                )
            }
            _ => (
                rules::BatteryTo::Ground {
                    spotted: mark,
                    motion: Row::EMPTY,
                    safe: [mark as f32; 16],
                },
                At::Ground(mark),
            ),
        };
        let battery = if random.below(8) == 0 {
            let result = state.add_battery(to);
            if model.len() == rules::MAX_BATTERIES {
                assert_eq!(
                    result,
                    Err(Refused::Full(Full {
                        table: "Batteries",
                        capacity: rules::MAX_BATTERIES
                    }))
                );
                continue;
            }
            model.push(At::Hands);
            result.expect("room for a battery").index()
        } else {
            let battery = random.below(model.len() + 1);
            let Some(id) = rules::BatteryIx::new(battery) else {
                continue;
            };
            let result = state.move_battery(id, to);
            if battery >= model.len() {
                assert_eq!(result, Err(Refused::Missing { table: "Batteries" }));
                continue;
            }
            result.expect("a battery that is there");
            battery
        };
        if let At::Container(was) = model[battery] {
            containers[was].retain(|held| *held != battery);
        }
        if let At::Container(now) = at {
            containers[now].push(battery);
        }
        model[battery] = at;

        for (battery, at) in model.iter().enumerate() {
            let id = rules::BatteryIx::new(battery).expect("a number");
            let body = state.lying_body(id).map(|body| state.lying.safe[body][0]);
            match (state.batteries.at[id], at) {
                (rules::BatteryAt::Carried, At::Hands) => assert_eq!(body, None),
                (rules::BatteryAt::InContainer { container, .. }, At::Container(expected)) => {
                    assert_eq!((container.index(), body), (*expected, None));
                }
                (rules::BatteryAt::Lying { spotted }, At::Ground(mark)) => {
                    assert_eq!((spotted, body), (*mark, Some(*mark as f32)));
                }
                (other, expected) => {
                    panic!("step {step}: battery {battery} is {other:?}, not {expected:?}")
                }
            }
        }
        for (container, expected) in containers.iter().enumerate() {
            let id = rules::ContainerIx::new(container).expect("a container");
            let held: Vec<_> = state.containers.items[id]
                .iter()
                .map(|battery| battery.index())
                .collect();
            assert_eq!(&held, expected, "step {step}: container {container}");
        }
        let lying: Vec<_> = state.lying.battery().iter().map(|battery| battery.index()).collect();
        let expected: Vec<_> = model
            .iter()
            .enumerate()
            .filter(|(_, at)| matches!(at, At::Ground(_)))
            .map(|(battery, _)| battery)
            .collect();
        assert_eq!(lying, expected);
    }
}

/// A place's weapons are counted as the rule counts them, and the notes are found by place.
#[test]
fn weapons_counted_and_notes_kept() {
    use srp_validate::world::{DictId, PlaceWeapons};
    let mut world = boxed_world();
    let mut random = Random(0x0165_0425);
    for _ in 0..40 {
        let weapons = &mut world.statistics.weapons[place(0)];
        weapons.take_where(|_| true);
        let mut rule = PlaceWeapons::NONE;
        for _ in 0..120 {
            let weapon = match random.below(24) {
                0 => None,
                id => DictId::new(id as u16 * 7),
            };
            let row = weapons.entry(weapon).expect("the table is never full");
            let mut counted = None;
            rule.count(weapon, |counts| counted = Some(counts.weapon()));
            assert_eq!(Some(weapons.weapon()[row]), counted);
            let table: Vec<_> = weapons.weapon().iter().copied().collect();
            let expected: Vec<_> = rule.counts().iter().map(|counts| counts.weapon()).collect();
            assert_eq!(table, expected);
        }
    }
    let state = &mut world.statistics;
    let mut notes: BTreeMap<usize, u32> = BTreeMap::new();
    for _ in 0..600 {
        let at = random.below(20);
        let mark = random.next();
        if random.below(2) == 0 {
            let mut stored = <List<u32, { statistics::MAX_ITEMS }> as Row>::EMPTY;
            stored.push(mark, "a note's stored items").expect("room for an item");
            let left = statistics::Left {
                kit: Kit::FIRST,
                record: weapon_pickup::Record::EMPTY,
            };
            state.note(place(at), left, stored).expect("a note for each place");
            notes.insert(at, mark);
        } else {
            assert_eq!(
                state.notes.take(place(at)).map(|note| note.stored.as_slice()[0]),
                notes.remove(&at)
            );
        }
        let table: Vec<_> = state.notes.place().iter().map(|of| of.index()).collect();
        assert_eq!(table, notes.keys().copied().collect::<Vec<_>>());
    }
}

/// A place that leaves has nothing left, and the others have what they had.
#[test]
fn a_place_comes_and_leaves() {
    let mut world = boxed_world();
    let mut other = boxed_world();
    for at in [2, 5] {
        places::come(place(at), &mut world.places);
        world
            .rest
            .set_parts(place(at), &[<rest::Pool as Row>::EMPTY; 3])
            .expect("parts");
        let owner = rest::PartOf {
            place: place(at),
            part: rest::PartIx::FIRST,
        };
        world
            .rest
            .begin_affect(owner, rest::Affect::Bleeding, GameTime(9))
            .expect("room");
        world.rest.sample_turn(place(at), Row::EMPTY).expect("room");
        world.heads.store(place(at), &[1, 2]).expect("amounts");
        let slot = items::SlotIx::of(place(at), Slot::new(3).expect("the back"));
        world
            .items
            .put_item(slot, items::Left::Condition(1.0), items::Put::OxygenTank(Row::EMPTY))
            .expect("a tank");
        let mut laying = world.trees.lay(place(at), Head::default(), [0.0; 12], 1).expect("room");
        let lexeme = anim::Laid {
            playing: Row::EMPTY,
            clip_due: None,
            weight_due: None,
            moved: [0.0; 3],
            shape: Row::EMPTY,
        };
        laying
            .lexeme(
                lexeme,
                &[Operand::Weight {
                    fade: Fade::AtOnce,
                    weight: at as f32,
                }],
            )
            .expect("room");
    }
    let World {
        places,
        heads,
        items,
        rest,
        trees,
        ..
    } = &mut *world;
    places::leave(place(2), places, heads, items, rest, trees);
    places::leave(place(5), places, heads, items, rest, trees);
    assert!(*world == *other, "a world all have left is the empty world");
    places::come(place(7), &mut other.places);
    assert!(*world != *other);
}

/// The setup: whose a held object is, whatever a world of before a late joiner lists; and an
/// anomaly's states, groups and zones, each a range of the next table.
#[test]
fn the_setup_names_held_objects_and_lays_states() {
    let mut room = Box::<Setup>::new_uninit();
    let setup: &mut Setup = Setup::place(&mut room);
    let mut world = boxed_world();
    let mut random = Random(0x5E70_0001);
    // The list as the world has it: the newest bound place's objects first.
    let mut list: Vec<setup::Owned> = Vec::new();
    let mut joins = Vec::new();
    for at in 0..8 {
        let owners: Vec<setup::Owned> = (0..random.below(6))
            .map(|unit| setup::Owned {
                place: place(at),
                kit: Kit::FIRST,
                slot: Slot::new(13).expect("a pocket"),
                unit: unit as u8,
            })
            .collect();
        setup.bind(&owners).expect("room for a place's objects");
        world
            .objects
            .bind(&vec![objects::Bound::Grenade; owners.len()])
            .expect("room in the list");
        list.splice(0..0, owners);
        joins.push(list.clone());
    }
    // Every world of the match, the ones kept before a join too, finds each object's owner.
    for listed in &joins {
        for (rank, owner) in listed.iter().enumerate() {
            let held = objects::HeldIx::new(rank).expect("a rank");
            assert_eq!(setup.owner_of(held, listed.len()), Some(*owner));
        }
        assert_eq!(
            setup.owner_of(objects::HeldIx::new(listed.len()).expect("a rank"), listed.len()),
            None
        );
    }
    assert_eq!(world.objects.held.len(), list.len());

    let mut expected = Vec::new();
    setup
        .add_lone_zone(setup::ZoneMake {
            hurts: Row::EMPTY,
            damage: Row::EMPTY,
            by_place: Range::NONE,
            by_speed: Range::NONE,
        })
        .expect("room");
    for _ in 0..10 {
        let anomaly = setup.add_anomaly(Row::EMPTY, None).expect("room");
        let mut states = Vec::new();
        for _ in 0..random.below(5) {
            setup.add_state(Row::EMPTY, Row::EMPTY).expect("room");
            let mut groups = Vec::new();
            for _ in 0..random.below(4) {
                setup.add_group(game_core::anomaly::Turns::Together).expect("room");
                let zones = random.below(4);
                for _ in 0..zones {
                    setup
                        .add_zone(setup::ZoneMake {
                            hurts: Row::EMPTY,
                            damage: Row::EMPTY,
                            by_place: Range::NONE,
                            by_speed: Range::NONE,
                        })
                        .expect("room");
                }
                groups.push(zones);
            }
            states.push(groups);
        }
        expected.push((anomaly, states));
    }
    assert!(
        setup
            .add_lone_zone(setup::ZoneMake {
                hurts: Row::EMPTY,
                damage: Row::EMPTY,
                by_place: Range::NONE,
                by_speed: Range::NONE
            })
            .is_err()
    );
    let (mut next_state, mut next_group, mut next_zone) = (0, 0, 1);
    for (anomaly, states) in &expected {
        let range = setup.anomalies.states[*anomaly];
        assert_eq!((range.first(), range.len()), (next_state, states.len()));
        next_state += states.len();
        for (index, groups) in states.iter().enumerate() {
            let state = setup.state_of(*anomaly, index as u8).expect("a state of the anomaly");
            let laid: Vec<_> = setup.groups_of(state).collect();
            assert_eq!(laid.len(), groups.len());
            for ((group, zones, keeps), expected) in laid.iter().zip(groups) {
                assert_eq!((group.index(), *zones, *keeps), (next_group, *expected, true));
                assert_eq!(setup.groups.zones[*group].first(), next_zone);
                next_group += 1;
                next_zone += zones;
            }
        }
        assert_eq!(setup.state_of(*anomaly, states.len() as u8), None);
    }
    eprintln!("a setup's room: {} B", Setup::BYTES);
    let mut bytes = 0;
    Setup::columns(&mut |column| {
        assert!(
            column.row_align <= 4,
            "{}.{} aligns to {}",
            column.table,
            column.column,
            column.row_align
        );
        bytes += column.row_size * column.capacity;
        eprintln!(
            "{:<22} {:<26} {:>4} B  align {}  x {:>5} = {:>7} B",
            column.table,
            column.column,
            column.row_size,
            column.row_align,
            column.capacity,
            column.row_size * column.capacity
        );
    });
    assert!(bytes <= Setup::BYTES);
}

/// A short list inside a row against a `Vec`.
#[test]
fn a_list_in_a_row() {
    let mut random = Random(0x115700);
    let mut list = <List<u32, 5> as Row>::EMPTY;
    let mut model: Vec<u32> = Vec::new();
    for _ in 0..2000 {
        let thing = random.below(7) as u32;
        match random.below(4) {
            0 | 1 => {
                let result = list.push(thing, "a list");
                if model.len() == 5 {
                    assert_eq!(
                        result,
                        Err(Full {
                            table: "a list",
                            capacity: 5
                        })
                    );
                } else {
                    result.expect("room");
                    model.push(thing);
                }
            }
            2 => {
                let at = model.iter().position(|each| *each == thing);
                assert_eq!(list.take(&thing), at.is_some());
                if let Some(at) = at {
                    model.remove(at);
                }
            }
            _ => {
                let at = random.below(6);
                let expected = (at < model.len()).then(|| model.remove(at));
                assert_eq!(list.remove(at), expected);
            }
        }
        assert_eq!(list.as_slice(), model.as_slice());
        assert_eq!(list.contains(&thing), model.contains(&thing));
    }
}
