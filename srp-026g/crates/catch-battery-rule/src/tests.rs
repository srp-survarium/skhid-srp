use crate::*;

fn params() -> Params {
    Params::new(RawParams { seconds_to_win: 120, victory_items_count: 3, players_per_battery: 7, return_after_s: 60 }).unwrap()
}

fn tick(now: u32, players: usize, carriers: Carriers, batteries: [BatteryNow; MAX_BATTERIES]) -> Tick {
    Tick { now: Time::from_ms(now), dt: 50, play: Play::Playing, players, carriers, batteries }
}

fn bytes(rule: &Rule, mask: u16, records: &[u8]) -> ([u8; 256], usize) {
    let mut out = [0u8; 256];
    let mut len = 0;
    let mut put = |field: Field| {
        let mut write = |b: &[u8]| {
            out[len..len + b.len()].copy_from_slice(b);
            len += b.len();
        };
        match field.value {
            Value::U8(v) => write(&[v]),
            Value::U16(v) => write(&v.to_le_bytes()),
            Value::U32(v) => write(&v.to_le_bytes()),
        }
    };
    rule.fields(mask, &mut put);
    let head = len;
    out[len..len + records.len()].copy_from_slice(records);
    len += records.len();
    let size = (head + records.len()) as u16;
    out[len..len + 2].copy_from_slice(&size.to_le_bytes());
    (out, len + 2)
}

#[test]
fn the_start_puts_the_batteries_the_players_want() {
    let mut rule = Rule::NEW;
    let actions = rule.step(&params(), &tick(1000, 15, Carriers::NONE, [BatteryNow::Lying; 3]));
    assert_eq!(rule.batteries(), 3);
    assert_eq!(actions.iter().filter(|a| matches!(a, Action::Place { .. })).count(), 3);
    let mut before = Rule::NEW;
    let mut waiting = tick(1000, 15, Carriers::NONE, [BatteryNow::Lying; 3]);
    waiting.play = Play::Before;
    assert_eq!(before.step(&params(), &waiting).iter().count(), 0);
    assert_eq!(before.batteries(), 0);
}

#[test]
fn a_carrier_holds_to_the_goal_and_scores_every_ten_seconds() {
    let mut rule = Rule::NEW;
    rule.step(&params(), &tick(0, 2, Carriers::NONE, [BatteryNow::Lying; 3]));
    let mut marks = 0;
    for step in 1..=2600u32 {
        let actions = rule.step(&params(), &tick(step * 50, 2, Carriers::NONE.with(1), [BatteryNow::Held; 3]));
        marks += actions.iter().map(|a| if let Action::Score { marks, .. } = a { u32::from(marks) } else { 0 }).sum::<u32>();
    }
    assert_eq!(rule.held(1).ms(), 120_000);
    assert_eq!(marks, 12);
    assert!(rule.reached(params().limits()));
    assert_eq!(rule.winners(), 1 << 1);
}

#[test]
fn a_battery_untouched_for_a_minute_returns() {
    let mut rule = Rule::NEW;
    rule.step(&params(), &tick(0, 2, Carriers::NONE, [BatteryNow::Lying; 3]));
    let late = rule.step(&params(), &tick(60_000, 2, Carriers::NONE, [BatteryNow::Lying; 3]));
    assert_eq!(late.iter().next(), Some(Action::Return { battery: 0 }));
    rule.step(&params(), &tick(70_000, 2, Carriers::NONE, [BatteryNow::Held; 3]));
    assert_eq!(rule.step(&params(), &tick(129_000, 2, Carriers::NONE, [BatteryNow::Lying; 3])).iter().count(), 0);
}

#[test]
fn the_wire_reads_back_what_it_wrote() {
    let mut rule = Rule::NEW;
    rule.step(&params(), &tick(0, 9, Carriers::NONE, [BatteryNow::Lying; 3]));
    rule.step(&params(), &tick(50, 9, Carriers::NONE.with(4), [BatteryNow::Held, BatteryNow::Lying, BatteryNow::Lying]));
    let (out, len) = bytes(&rule, 0b10, &[7, 7, 7]);
    let mut section = [0u8; 300];
    section[..5].copy_from_slice(&[1, 2, 3, 4, 5]);
    section[5..5 + len].copy_from_slice(&out[..len]);
    let back = Rule::read_back(params().limits(), &section[..5 + len]).unwrap();
    assert_eq!((back.at, back.rule, back.mask, back.records), (5, rule, 0b10, &[7u8, 7, 7][..]));
    let (lying_past, len) = bytes(&rule, 0b100, &[1]);
    assert_eq!(Rule::read_back(params().limits(), &lying_past[..len]), Err(WireError::Mask));
}

#[test]
fn a_point_with_nobody_near_is_drawn() {
    let points = [Point { position: [0.0; 3], radius: 20.0 }, Point { position: [100.0, 0.0, 0.0], radius: 20.0 }];
    for now in 0..50 {
        assert_eq!(choose(&points, &[[5.0, 0.0, 0.0]], 7, Time::from_ms(now * 50), 0), Some(1));
    }
    assert!(choose(&points, &[[0.0; 3], [100.0, 0.0, 0.0]], 7, Time::from_ms(0), 0).is_some());
    assert_eq!(choose(&[], &[], 7, Time::from_ms(0), 0), None);
}
