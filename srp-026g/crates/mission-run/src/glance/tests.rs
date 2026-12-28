use super::*;

/// When each look of a long wait begins and how long it lasts, in milliseconds.
fn looks(seed: u64, step_ms: usize) -> Vec<(u64, u64)> {
    let mut backward = Backward::default();
    let mut looks: Vec<(u64, u64)> = Vec::new();
    let mut looked = false;
    for ms in (0..60_000).step_by(step_ms) {
        let looks_now = backward.go_on(Duration::from_millis(ms), seed, Some(1)).is_some();
        match (looked, looks_now, looks.last_mut()) {
            (false, true, _) => looks.push((ms, 0)),
            (true, false, Some(look)) => look.1 = ms - look.0,
            _ => {}
        }
        looked = looks_now;
    }
    looks
}

#[test]
fn he_looks_back_shortly_and_on_no_beat_and_not_at_every_stop() {
    for step_ms in [25, 20] {
        let all: Vec<_> = (0..30).map(|seed| looks(seed, step_ms)).collect();
        assert!(all.iter().any(Vec::is_empty), "some stop has no look");
        let some = all.iter().find(|looks| !looks.is_empty()).unwrap();
        let (first, lasts) = some[0];
        assert!((1200..3500 + step_ms as u64).contains(&first), "{first} ms at a step of {step_ms} ms");
        assert!((600..1200 + step_ms as u64).contains(&lasts), "{lasts} ms at a step of {step_ms} ms");
        let apart: Vec<u64> = some.windows(2).map(|two| two[1].0 - two[0].0).collect();
        assert!(apart.iter().all(|&apart| apart >= 4900), "{apart:?}");
        assert!(apart.windows(2).any(|two| two[0].abs_diff(two[1]) > 100), "a beat: {apart:?}");
    }
}

#[test]
fn he_looks_at_nobody_while_he_does_not_wait() {
    let mut backward = Backward::default();
    assert_eq!(backward.go_on(Duration::ZERO, 1, None::<usize>), None);
    assert_eq!(backward.go_on(Duration::from_secs(30), 1, None::<usize>), None);
}
