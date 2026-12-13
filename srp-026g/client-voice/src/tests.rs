use super::*;
use wire::{Channel, Message};
fn tone(frame: usize, freq: f32, amplitude: f32) -> [i16; FRAME] {
    std::array::from_fn(|i| {
        ((2. * std::f32::consts::PI * freq * (frame * FRAME + i) as f32 / RATE as f32).sin()
            * amplitude) as i16
    })
}
fn encoded(n: usize) -> Vec<Vec<u8>> {
    let mut encoder = Encoder::new().unwrap();
    (0..n)
        .map(|i| encoder.encode(&tone(i, 500., 8000.)).unwrap())
        .collect()
}
fn packet_on(channel: Channel, seq: u16, frames: &[Vec<u8>]) -> Message {
    Message::RelayAudio {
        slot: 3,
        utt: 1,
        channel,
        seq,
        frames: frames.to_vec(),
    }
}
/// Slot 3's nearby voice.
fn packet(seq: u16, frames: &[Vec<u8>]) -> Message {
    packet_on(Channel::Near, seq, frames)
}
/// A frame mixed with every slot heard on both channels, its nearby voice as
/// decoded: both ears alike, the mono mix of before.
fn mix(core: &mut Core, now: u32) -> [i16; FRAME] {
    let stereo = core.mix(1., &Hearing::UNITY, now);
    assert!(stereo.iter().all(|[left, right]| left == right));
    stereo.map(|[left, _]| left)
}
fn feed_on(core: &mut Core, channel: Channel, frames: &[Vec<u8>]) {
    for (seq, pair) in frames.chunks(2).enumerate() {
        core.receive(&packet_on(channel, seq as u16, pair), 0);
    }
}
fn feed(core: &mut Core, frames: &[Vec<u8>]) {
    feed_on(core, Channel::Near, frames);
}
#[test]
fn opus_round_trip_preserves_tone() {
    let frames = encoded(12);
    let mut decoder = Decoder::new().unwrap();
    let mut samples = Vec::new();
    for frame in frames {
        samples.extend(decoder.decode(Some(&frame)).unwrap());
    }
    let samples = &samples[FRAME * 3..];
    let energy = samples.iter().map(|x| x * x).sum::<f32>() / samples.len() as f32;
    assert!((0.01..0.08).contains(&energy));
    let mut re = 0.;
    let mut im = 0.;
    for (i, x) in samples.iter().enumerate() {
        let phase = 2. * std::f32::consts::PI * 500. * i as f32 / RATE as f32;
        re += x * phase.cos();
        im += x * phase.sin();
    }
    let spectral = 2. * (re * re + im * im) / (samples.len() * samples.len()) as f32;
    assert!(spectral / energy > 0.8);
}
#[test]
fn sender_flushes_odd_frame_and_wraps_utterance() {
    let mut sender = Sender::new(123, u16::MAX);
    assert!(matches!(
        wire::parse(&sender.start(9, Channel::Radio)),
        Ok(Message::Start { utt: u16::MAX, channel: Channel::Radio, .. })
    ));
    assert!(sender.frame(&[0x48, 2]).is_none());
    assert!(
        matches!(wire::parse(&sender.flush().unwrap()),Ok(Message::Audio{seq:0,channel:Channel::Radio,frames,..})if frames==vec![vec![0x48,2]])
    );
    assert!(matches!(
        wire::parse(&sender.end().unwrap()),
        Ok(Message::End { frames: 1, .. })
    ));
    assert!(sender.end().is_none());
    assert!(sender.frame(&[0x48]).is_none());
    assert!(matches!(
        wire::parse(&sender.start(10, Channel::Near)),
        Ok(Message::Start { utt: 0, channel: Channel::Near, .. })
    ));
}
#[test]
fn reorder_before_playout_and_packet_loss() {
    let frames = encoded(10);
    let mut core = Core::new().unwrap();
    core.receive(&packet(1, &frames[2..4]), 0);
    core.receive(&packet(0, &frames[..2]), 0);
    core.receive(&packet(3, &frames[6..8]), 0);
    core.receive(&packet(4, &frames[8..]), 0);
    core.receive(
        &Message::RelayEnd {
            slot: 3,
            utt: 1,
            reason: 0,
        },
        0,
    );
    for t in 0..10 {
        mix(&mut core, t * 20);
    }
    // Of the datagram that did not come, the second frame is played from
    // the next frame's copy of it; the first has none to come from.
    assert_eq!(core.stats().decoded, 8);
    assert_eq!(core.stats().recovered, 1);
    assert_eq!(core.stats().concealed, 1);
    assert_eq!(core.stats().closed, 1);
    core.receive(&packet(1, &frames[2..4]), 300);
    assert_eq!(core.stats().late, 2);
    assert_eq!(core.talking(&Hearing::UNITY, 300), 0);
}
#[test]
fn late_frame_does_not_overwrite_unplayed_ring_cell() {
    let frames = encoded(8);
    let mut core = Core::new().unwrap();
    feed(&mut core, &frames);
    for t in 0..4 {
        mix(&mut core, t * 20);
    }
    core.receive(&packet(0, &frames[..2]), 80);
    for t in 4..8 {
        mix(&mut core, t * 20);
    }
    assert_eq!(core.stats().decoded, 8);
    assert_eq!(core.stats().late, 2);
}
#[test]
fn silence_closes_and_muting_cuts_audio_and_effects() {
    let frames = encoded(12);
    let mut core = Core::new().unwrap();
    feed_on(&mut core, Channel::Radio, &frames);
    for t in 0..55 {
        mix(&mut core, t * 20);
    }
    assert_eq!(core.stats().timeouts, 1);
    assert_eq!(core.stats().squelch_in, 1);
    assert_eq!(core.stats().squelch_out, 1);
    core.reset();
    feed_on(&mut core, Channel::Radio, &frames);
    mix(&mut core, 0);
    core.mute(1 << 3);
    assert_eq!(mix(&mut core, 20), [0; FRAME]);
    assert_eq!(core.talking(&Hearing::UNITY, 20), 0);
    core.receive(&packet_on(Channel::Radio, 5, &frames[10..]), 40);
    assert_eq!(core.talking(&Hearing::UNITY, 40), 0);
}
#[test]
fn the_radios_squelch_delays_its_words_the_10_m_voice_has_none() {
    let frames = encoded(12);
    for (channel, delay) in [(Channel::Near, 0), (Channel::Radio, 8)] {
        let far = channel == Channel::Radio;
        let mut core = Core::new().unwrap();
        feed_on(&mut core, channel, &frames);
        core.receive(
            &Message::RelayEnd {
                slot: 3,
                utt: 1,
                reason: 0,
            },
            0,
        );
        for tick in 0..delay {
            let pcm = mix(&mut core, tick * 20);
            assert_eq!(core.stats().decoded, 0);
            let squelch = &sounds::SQUELCH_IN[tick as usize * FRAME..(tick as usize + 1) * FRAME];
            // The squelch alone, as the mix finishes any sound: centred.
            let expected = receiver::centred(&std::array::from_fn(|i| f32::from(squelch[i]) / 32768.));
            for (got, [want, _]) in pcm.iter().zip(expected) {
                assert!((i32::from(*got) - i32::from(want)).abs() <= 1);
            }
        }
        mix(&mut core, delay * 20);
        assert_eq!(core.stats().decoded, 1);
        for tick in 1..13 {
            mix(&mut core, (delay + tick) * 20);
        }
        assert_eq!(core.stats().squelch_in, u32::from(far));
        assert_eq!(core.stats().squelch_out, u32::from(far));
    }
}
#[test]
fn a_key_let_go_for_the_other_has_the_squelch_of_the_radio_alone() {
    // Slot 3 talks on one key and at once on the other, the first utterance
    // still playing: the squelch that ends an utterance is the radio's, never
    // the nearby voice's, whatever the next one is.
    let frames = encoded(8);
    for (first, then, squelch_out) in [(Channel::Near, Channel::Radio, 0), (Channel::Radio, Channel::Near, 1)] {
        let mut core = Core::new().unwrap();
        feed_on(&mut core, first, &frames);
        // Past the radio's lead-in, into its words.
        for tick in 0..12 {
            mix(&mut core, tick * 20);
        }
        core.receive(&Message::RelayStart { slot: 3, utt: 2, channel: then, ms: 0 }, 240);
        for tick in 12..16 {
            mix(&mut core, tick * 20);
        }
        assert_eq!(core.stats().squelch_out, squelch_out, "{first:?} then {then:?}");
    }
}
/// A steady tone from slot 3 on `channel`, mixed frame by frame as
/// `heard(tick)` says: each frame's left and right.
fn heard_tone(ticks: u32, channel: Channel, heard: impl Fn(u32) -> Heard) -> Vec<Stereo> {
    let mut encoder = Encoder::new().unwrap();
    // Quiet enough that, mixed at unity, it stays under the limiter's knee.
    let frames: Vec<Vec<u8>> = (0..ticks as usize + 4)
        .map(|i| encoder.encode(&tone(i, 500., 4000.)).unwrap())
        .collect();
    let mut core = Core::new().unwrap();
    feed_on(&mut core, channel, &frames);
    (0..ticks)
        .map(|tick| {
            let mut hearing = Hearing::UNITY;
            hearing.set(3, heard(tick));
            core.mix(1., &hearing, tick * 20)
        })
        .collect()
}
fn ear_sums(frames: &[Stereo]) -> [f64; 2] {
    let mut ears = [0f64; 2];
    for [left, right] in frames.iter().flatten() {
        ears[0] += f64::from(*left).abs();
        ears[1] += f64::from(*right).abs();
    }
    ears
}
/// Heard near only, by these ears (a place whose radio is not heard).
fn near(ears: Ears) -> Heard {
    Heard { near: ears, muffle: Muffle::NONE, radio: OnRadio::Silent }
}
#[test]
fn the_10_m_voice_is_mixed_by_the_gains_it_is_given() {
    // To the right (the engine's pan of a sound at the side: nothing in the
    // far ear): the left is silent.
    let right = heard_tone(8, Channel::Near, |_| near(Ears::new(0., 1.)));
    let ears = ear_sums(&right);
    assert!(ears[1] > 0. && ears[0] == 0., "{ears:?}");
    // Half as loud in both ears: half the samples of unity.
    let unity = heard_tone(8, Channel::Near, |_| near(Ears::UNITY));
    let half = heard_tone(8, Channel::Near, |_| near(Ears::new(0.5, 0.5)));
    for ([whole, _], [halved, _]) in unity[2..].iter().flatten().zip(half[2..].iter().flatten()) {
        assert!((i32::from(*whole) - 2 * i32::from(*halved)).abs() <= 2);
    }
    // Silent in both: nothing, and the utterance still plays out.
    let silent = heard_tone(8, Channel::Near, |_| Heard::SILENT);
    assert!(silent.iter().flatten().all(|ears| *ears == [0, 0]));
}
#[test]
fn a_voice_behind_a_wall_is_quieter_and_dull() {
    // A low tone and a high one from slot 3, heard in the open, half behind
    // a wall and wholly: the wall takes 10 dB of both and the high one's
    // rest (700 Hz and up, 12 dB an octave).
    let level = |hz: f32, muffle: Muffle| {
        let mut encoder = Encoder::new().unwrap();
        let frames: Vec<Vec<u8>> = (0..24).map(|i| encoder.encode(&tone(i, hz, 2000.)).unwrap()).collect();
        let mut core = Core::new().unwrap();
        feed(&mut core, &frames);
        let mut hearing = Hearing::UNITY;
        hearing.set(3, Heard { near: Ears::UNITY, muffle, radio: OnRadio::Silent });
        let played: Vec<Stereo> = (0..20).map(|tick| core.mix(0.25, &hearing, tick * 20)).collect();
        let sums = ear_sums(&played[10..]);
        assert_eq!(sums[0], sums[1]);
        sums[0]
    };
    let half = Muffle::new(0.5);
    let (low, high) = (level(200., Muffle::NONE), level(2800., Muffle::NONE));
    let behind = level(200., Muffle::WHOLE);
    assert!((0.28..0.34).contains(&(behind / low)), "{behind} {low}");
    assert!(level(2800., Muffle::WHOLE) < high * 0.03, "{} {high}", level(2800., Muffle::WHOLE));
    // Half a wall: half of the 10 dB.
    assert!((0.5..0.62).contains(&(level(200., half) / low)), "{} {low}", level(200., half));
}
#[test]
fn a_wall_comes_and_goes_over_a_third_of_a_second() {
    // A steady low tone; the game says "behind a wall" from the tenth frame
    // and "in the open" from the fortieth. The level falls and comes back
    // evenly over fifteen frames each, no frame more than a dB from the
    // last; an utterance that begins behind a wall is there at once.
    let mut encoder = Encoder::new().unwrap();
    let frames: Vec<Vec<u8>> = (0..70).map(|i| encoder.encode(&tone(i, 200., 2000.)).unwrap()).collect();
    let play = |walls: &dyn Fn(u32) -> Muffle| {
        let mut core = Core::new().unwrap();
        (0..66u32)
            .map(|tick| {
                // (fed as they come: a ring holds 32 frames)
                if tick % 2 == 0 {
                    let at = tick as usize;
                    core.receive(&packet((tick / 2) as u16, &frames[at..at + 2]), tick * 20);
                }
                let mut hearing = Hearing::UNITY;
                hearing.set(3, Heard { near: Ears::UNITY, muffle: walls(tick), radio: OnRadio::Silent });
                let frame = core.mix(0.25, &hearing, tick * 20);
                20. * (frame.iter().map(|ears| f64::from(ears[0]).powi(2)).sum::<f64>() / FRAME as f64).sqrt().max(1e-9).log10()
            })
            .collect::<Vec<f64>>()
    };
    let open = play(&|_| Muffle::NONE);
    let walled = play(&|tick| if (10..40).contains(&tick) { Muffle::WHOLE } else { Muffle::NONE });
    let down: Vec<f64> = walled.iter().zip(&open).map(|(w, o)| w - o).collect();
    assert!(down[4..10].iter().all(|d| d.abs() < 0.1), "{down:?}");
    assert!(down[26..40].iter().all(|d| (-10.6..-9.4).contains(d)), "{down:?}");
    assert!(down[56..].iter().all(|d| d.abs() < 0.1), "{down:?}");
    for pair in down[4..].windows(2) {
        assert!((pair[1] - pair[0]).abs() < 1.0, "{down:?}");
    }
    // Half way after half the time, in dB.
    assert!((-6.2..-3.8).contains(&down[17]) && (-6.2..-3.8).contains(&down[47]), "{} {}", down[17], down[47]);
    let from_the_start = play(&|_| Muffle::WHOLE);
    assert!(from_the_start[4..].iter().zip(&open[4..]).all(|(w, o)| (-10.6..-9.4).contains(&(w - o))), "{from_the_start:?}");
}
#[test]
fn an_utterance_is_heard_by_its_own_channel_alone() {
    let right = Ears::new(0., 1.);
    let mate = Heard { near: right, muffle: Muffle::NONE, radio: OnRadio::TeamAndAll };
    let voice = ear_sums(&heard_tone(12, Channel::Near, |_| mate)[9..]);
    let radio = ear_sums(&heard_tone(12, Channel::Radio, |_| mate)[9..]);
    // The nearby voice from its side; the radio centred.
    assert!(voice[0] == 0. && voice[1] > 0. && radio[0] > 0. && radio[0] == radio[1], "{voice:?} {radio:?}");
    // An opponent's radio is never heard, nor the nearby voice of a mate far
    // away or dead: no words, no static, no squelch.
    let far = Heard { near: Ears::SILENT, muffle: Muffle::NONE, radio: OnRadio::TeamAndAll };
    assert_eq!(ear_sums(&heard_tone(12, Channel::Radio, |_| near(right))), [0., 0.]);
    assert_eq!(ear_sums(&heard_tone(12, Channel::Near, |_| far)), [0., 0.]);
    // And the talking list has a slot only while it is heard.
    let mut core = Core::new().unwrap();
    core.receive(&packet_on(Channel::Radio, 0, &encoded(2)), 0);
    let mut hearing = Hearing::UNITY;
    hearing.set(3, near(right));
    assert_eq!(core.talking(&hearing, 0), 0);
    hearing.set(3, far);
    assert_eq!(core.talking(&hearing, 0), 1 << 3);
}
#[test]
fn a_call_to_all_is_the_radio_of_mates_and_opponents_alike() {
    // A call to all through the radio, centred, with its squelch at both
    // ends: of a mate (its team radio heard too) and of an opponent (its
    // calls to all only) the same, near or far.
    let right = Ears::new(0., 1.);
    let opponent = Heard { near: right, muffle: Muffle::NONE, radio: OnRadio::ToAll };
    let mate = Heard { radio: OnRadio::TeamAndAll, ..opponent };
    let radio = ear_sums(&heard_tone(12, Channel::Radio, |_| mate)[9..]);
    for heard in [mate, opponent, Heard { near: Ears::SILENT, ..opponent }] {
        let all = ear_sums(&heard_tone(12, Channel::All, |_| heard)[9..]);
        assert!(all[0] > 0. && all[0] == all[1], "{heard:?} {all:?}");
        assert!((all[0] - radio[0]).abs() <= radio[0] * 0.01, "{heard:?} {all:?} {radio:?}");
    }
    // An opponent's team radio stays silent beside it.
    assert_eq!(ear_sums(&heard_tone(12, Channel::Radio, |_| opponent)), [0., 0.]);
    // A place heard on no radio (the own, nobody's, before the first frame):
    // nothing of its call, neither words nor static nor squelch.
    assert_eq!(ear_sums(&heard_tone(12, Channel::All, |_| near(right))), [0., 0.]);
    // Its squelch: in and out, as the team radio's.
    let frames = encoded(12);
    let mut core = Core::new().unwrap();
    feed_on(&mut core, Channel::All, &frames);
    let mut hearing = Hearing::UNITY;
    hearing.set(3, opponent);
    for tick in 0..55 {
        core.mix(1., &hearing, tick * 20);
    }
    assert_eq!((core.stats().squelch_in, core.stats().squelch_out), (1, 1));
    // And the talking list has the opponent while its call is heard.
    let mut core = Core::new().unwrap();
    core.receive(&packet_on(Channel::All, 0, &encoded(2)), 0);
    assert_eq!(core.talking(&hearing, 0), 1 << 3);
    hearing.set(3, near(right));
    assert_eq!(core.talking(&hearing, 0), 0);
}
#[test]
fn a_call_to_all_let_go_for_the_nearby_voice_ends_with_its_squelch() {
    // Slot 3, an opponent, calls all, then at once talks nearby: the call's
    // squelch ends it (its channel's, heard of an opponent), as a mate's
    // team radio's would.
    let frames = encoded(8);
    let mut core = Core::new().unwrap();
    feed_on(&mut core, Channel::All, &frames);
    let mut hearing = Hearing::UNITY;
    hearing.set(3, Heard { near: Ears::UNITY, muffle: Muffle::NONE, radio: OnRadio::ToAll });
    for tick in 0..12 {
        core.mix(1., &hearing, tick * 20);
    }
    core.receive(&Message::RelayStart { slot: 3, utt: 2, channel: Channel::Near, ms: 0 }, 240);
    for tick in 12..16 {
        core.mix(1., &hearing, tick * 20);
    }
    assert_eq!(core.stats().squelch_out, 1);
}
#[test]
fn the_microphone_tests_playback_plays_under_a_voice_heard_in_the_world() {
    // The test's playback (a steady level) while slot 3 talks from the right:
    // the left ear has the playback alone, as it plays with no voice
    // (`centred`); the right has the voice over it.
    // (The voice quiet enough that the mix's limiter, which turns both ears
    // down alike, stays at rest.)
    let mut encoder = Encoder::new().unwrap();
    let frames: Vec<Vec<u8>> = (0..12).map(|i| encoder.encode(&tone(i, 500., 4000.)).unwrap()).collect();
    let mut core = Core::new().unwrap();
    feed(&mut core, &frames);
    let under = [0.1_f32; FRAME];
    let alone = receiver::centred(&under);
    let mut hearing = Hearing::UNITY;
    hearing.set(3, near(Ears::new(0., 1.)));
    let mixed: Vec<Stereo> = (0..8).map(|tick| core.mix_over(Some(&under), 1., &hearing, tick * 20)).collect();
    assert!(mixed.iter().flatten().all(|[left, _]| *left == alone[0][0]));
    let over = mixed[2..].iter().flatten().filter(|[_, right]| *right != alone[0][1]).count();
    assert!(over > 4 * FRAME, "{over}");
    // On the radio instead: both ears alike, over the playback.
    let mut core = Core::new().unwrap();
    feed_on(&mut core, Channel::Radio, &frames);
    let hearing = Hearing::UNITY;
    let radio: Vec<Stereo> = (0..8).map(|tick| core.mix_over(Some(&under), 1., &hearing, tick * 20)).collect();
    assert!(radio.iter().flatten().all(|[left, right]| left == right));
    assert!(radio[6..].iter().flatten().any(|[left, _]| *left != alone[0][0]));
}
#[test]
fn utterance_order_wrap_and_reset() {
    let frames = encoded(4);
    let mut core = Core::new().unwrap();
    let mut message = packet(0, &frames[..2]);
    if let Message::RelayAudio { utt, .. } = &mut message {
        *utt = u16::MAX;
    }
    core.receive(&message, 0);
    core.receive(
        &Message::RelayStart {
            slot: 3,
            utt: 0,
            channel: Channel::Near,
            ms: 10,
        },
        10,
    );
    assert_eq!(core.stats().closed, 1);
    core.receive(&message, 20);
    assert_eq!(core.stats().late, 2);
    core.reset();
    core.receive(&message, 30);
    assert_eq!(core.talking(&Hearing::UNITY, 30), 1 << 3);
}
fn sine_gain(freq: f32) -> f32 {
    let mut radio = Radio::new(0);
    let mut signal: Vec<f32> = (0..RATE)
        .map(|i| 0.0001 * (2. * std::f32::consts::PI * freq * i as f32 / RATE as f32).sin())
        .collect();
    radio.process(&mut signal, 0.);
    let energy = signal[RATE / 2..].iter().map(|v| v * v).sum::<f32>() / (RATE / 2) as f32;
    10. * (energy / (0.0001 * 0.0001 / 2.)).log10()
}
#[test]
fn radio_matches_retail_response_and_static_level() {
    let centres = [
        400., 500., 630., 800., 1000., 1250., 1600., 2000., 2500., 3150., 4000., 5000., 6300.,
    ];
    let retail = [
        -1.7, 7.2, 6., 1.1, -6.5, -2.1, 0., 3., -1.8, -6.6, 7.7, 9.7, 3.7,
    ];
    let gains = centres.map(sine_gain);
    let middle = gains[1..10].iter().sum::<f32>() / 9.;
    for i in 0..centres.len() {
        assert!(
            (gains[i] - middle - retail[i]).abs() < 4.5,
            "{} Hz: {} vs {}",
            centres[i],
            gains[i] - middle,
            retail[i]
        );
    }
    assert!(sine_gain(125.) - middle < -40.);
    assert!(sine_gain(250.) - middle < -25.);
    let mut radio = Radio::new(1);
    let mut silence = vec![0.; RATE];
    radio.process(&mut silence, 1.);
    let db = 10. * (silence.iter().map(|x| x * x).sum::<f32>() / RATE as f32).log10();
    assert!((-46.0..-42.0).contains(&db));
}
/// Speech-like input: a voice of gliding pitch with eight harmonics, in
/// syllables of 200 ms and pauses of 100 ms.
fn syllables(frame: usize, amplitude: f32) -> [i16; FRAME] {
    voiced(frame, amplitude, 8)
}
/// As [`syllables`], with `harmonics` harmonics falling 6 dB an octave (45:
/// up to 7.6 kHz, a wide-band voice).
pub(crate) fn voiced(frame: usize, amplitude: f32, harmonics: usize) -> [i16; FRAME] {
    std::array::from_fn(|i| {
        let t = (frame * FRAME + i) as f32 / RATE as f32;
        if (t * 1000.) as u32 % 300 >= 200 {
            return 0;
        }
        let phase = 2.
            * std::f32::consts::PI
            * (150. * t - 20. / 6. * (6. * t).cos() / std::f32::consts::PI);
        let v: f32 = (1..=harmonics)
            .map(|h| (phase * h as f32).sin() / h as f32)
            .sum();
        (v * amplitude) as i16
    })
}
/// How loud a sound is, its loudness summed over critical bands as Zwicker
/// sums it (each third-octave band's power, 100 Hz to 6.3 kHz, to the 0.23,
/// over blocks of 50 ms; no threshold or masking), given in dB: 20 log10 of
/// a gain moves it as much, so a difference is the gain that makes up for it.
fn loudness_db(samples: &[f32]) -> f32 {
    let block = RATE / 20;
    let blocks = samples.len() / block;
    let mut sum = 0.;
    let bands: Vec<Vec<f32>> = (0..19)
        .map(|k| {
            // RBJ band-pass, 0 dB at its centre, a third of an octave wide.
            let w = 2. * std::f32::consts::PI * 100. * 2f32.powf(k as f32 / 3.) / RATE as f32;
            let alpha = w.sin() / (2. * 4.318);
            let (b0, a1, a2) = (alpha, -2. * w.cos(), 1. - alpha);
            let a0 = 1. + alpha;
            let mut z = [0f32; 2];
            samples
                .iter()
                .map(|&x| {
                    let y = b0 / a0 * x + z[0];
                    z[0] = -a1 / a0 * y + z[1];
                    z[1] = -b0 / a0 * x - a2 / a0 * y;
                    y
                })
                .collect()
        })
        .collect();
    for b in 0..blocks {
        for band in &bands {
            let power = band[b * block..(b + 1) * block]
                .iter()
                .map(|v| v * v)
                .sum::<f32>()
                / block as f32;
            sum += power.powf(0.23);
        }
    }
    10. / 0.23 * (sum / blocks as f32).log10()
}
#[test]
fn a_radio_voice_is_as_loud_as_a_direct_one() {
    // 10 s of a voice through the automatic gain at the default sensitivity,
    // its words as the mix plays them near (as decoded) and far (through the
    // radio, its static apart): the last 5 s as loud within 2 dB, for a
    // narrow voice (to 1.3 kHz) and a wide one (to 7.6 kHz). Measured
    // 2026-11-13: the radio's words without `radio::VOICE` were 2.9 and 1.7
    // dB quieter (at the highest sensitivity 3.9 and 3.1).
    for harmonics in [8, 45] {
        let mut pre = Preprocessor::new().unwrap();
        let mut encoder = Encoder::new().unwrap();
        let mut decoder = Decoder::new().unwrap();
        let mut direct = Vec::new();
        for f in 0..500 {
            let mut pcm = voiced(f, 8000., harmonics);
            pre.run(&mut pcm);
            let frame = encoder.encode(&pcm).unwrap();
            direct.extend(decoder.decode(Some(&frame)).unwrap());
        }
        let direct = &direct[RATE * 5..];
        let mut radio = direct.to_vec();
        Radio::new(0).process(&mut radio, 0.);
        let (near, far) = (loudness_db(direct), loudness_db(&radio));
        assert!((near - far).abs() < 2., "{harmonics}: {near} {far}");
    }
}
/// The level (dB of full scale) the preprocessor gives a speaker of this
/// amplitude, over the last of 4 s.
fn processed_db(amplitude: f32) -> f32 {
    let mut pre = Preprocessor::new().unwrap();
    let seconds = 4 * RATE / FRAME;
    let last = RATE / FRAME;
    let mut sum = 0.;
    for frame in 0..seconds {
        let mut pcm = syllables(frame, amplitude);
        pre.run(&mut pcm);
        if frame >= seconds - last {
            sum += pcm
                .iter()
                .map(|&x| (f32::from(x) / 32768.).powi(2))
                .sum::<f32>();
        }
    }
    10. * (sum / RATE as f32).log10()
}
#[test]
fn automatic_gain_levels_quiet_and_loud_microphones() {
    // Speakers from -60 to -13 dB of full scale (amplitudes 50..10000) all
    // come out at one level (-29 dB measured), within 3 dB (the quietest was
    // 8 dB under the others while the gain stopped at 30 dB).
    let levels = [50., 150., 600., 2500., 10000.].map(processed_db);
    let (low, high) = levels
        .iter()
        .fold((f32::MAX, f32::MIN), |(l, h), &x| (l.min(x), h.max(x)));
    assert!(high - low < 3., "{levels:?}");
    assert!((-32.0..-26.0).contains(&low), "{levels:?}");
}
#[test]
fn roster_replacement_resets_only_departed_speaker() {
    let frames = encoded(4);
    let mut core = Core::new().unwrap();
    core.receive(
        &Message::RelayAudio {
            slot: 3,
            utt: 100,
            channel: Channel::Near,
            seq: 0,
            frames: frames.clone(),
        },
        0,
    );
    core.receive(
        &Message::RelayStart {
            slot: 4,
            utt: 80,
            channel: Channel::Near,
            ms: 0,
        },
        0,
    );
    core.reset_slot(3);
    assert_eq!(core.talking(&Hearing::UNITY, 20), 1 << 4);
    core.receive(&packet(0, &frames[..2]), 20);
    assert_eq!(core.talking(&Hearing::UNITY, 20), (1 << 3) | (1 << 4));
    core.mute(1 << 3);
    core.reset_slot(3);
    core.receive(&packet(1, &frames[2..]), 40);
    assert_eq!(core.talking(&Hearing::UNITY, 40), 1 << 4);
}
/// One well-formed datagram of each type the relay sends.
fn relayed() -> Vec<Vec<u8>> {
    [
        Message::Welcome { slot: 4 },
        Message::Roster {
            entries: vec![(0, 7), (4, 9)],
        },
        Message::RelayStart {
            slot: 4,
            utt: 2,
            channel: Channel::Near,
            ms: 9,
        },
        packet(0, &encoded(2)),
        Message::RelayEnd {
            slot: 4,
            utt: 2,
            reason: 0,
        },
    ]
    .iter()
    .map(|message| message.encode().unwrap())
    .collect()
}
#[test]
fn truncated_or_extended_datagrams_are_malformed() {
    use wire::Malformed;
    for bytes in relayed() {
        assert!(wire::parse(&bytes).is_ok());
        for len in 0..bytes.len() {
            assert!(wire::parse(&bytes[..len]).is_err(), "{:?}", &bytes[..len]);
        }
        let mut longer = bytes.clone();
        longer.push(0);
        assert!(wire::parse(&longer).is_err(), "{longer:?}");
    }
    assert_eq!(wire::parse(&[]), Err(Malformed::Short));
    assert_eq!(wire::parse(&[0x56, wire::VERSION]), Err(Malformed::Short));
    assert_eq!(wire::parse(&[0x56, wire::VERSION, 0x81]), Err(Malformed::Length));
    assert_eq!(wire::parse(&[0x56, wire::VERSION, 0x81, 3, 0]), Err(Malformed::Length));
}
#[test]
fn oversize_bad_version_type_and_slot_are_malformed() {
    use wire::Malformed;
    let mut large = relayed().swap_remove(3);
    large.resize(wire::MAX_DATAGRAM + 1, 0);
    assert_eq!(wire::parse(&large), Err(Malformed::TooLarge));
    assert_eq!(wire::parse(&[0x57, 1, 0x81, 0]), Err(Malformed::NotVoice));
    assert_eq!(wire::parse(&[0x56, 1, 0x81, 0]), Err(Malformed::Version(1)));
    for kind in [0x00, 0x05, 0x85, 0x8F, 0xFF] {
        assert_eq!(wire::parse(&[0x56, wire::VERSION, kind, 0]), Err(Malformed::Kind(kind)));
    }
    // Every relayed type's slot, out of range.
    for mut bytes in relayed() {
        let at = if bytes[2] == 0x90 { 4 } else { 3 };
        for slot in [SLOTS as u8, 31, 32, u8::MAX] {
            bytes[at] = slot;
            assert_eq!(wire::parse(&bytes), Err(Malformed::Slot(slot)));
        }
    }
    let roster = |entries: &[u8]| {
        let mut bytes = vec![0x56, wire::VERSION, 0x90, (entries.len() / 5) as u8];
        bytes.extend_from_slice(entries);
        bytes
    };
    assert_eq!(
        wire::parse(&roster(&[3, 1, 0, 0, 0, 3, 2, 0, 0, 0])),
        Err(Malformed::Roster)
    );
    let mut many = roster(&[]);
    many[3] = SLOTS as u8 + 1;
    assert_eq!(wire::parse(&many), Err(Malformed::Length));
    // A slot out of range that reached the core anyway is ignored.
    let mut core = Core::new().unwrap();
    for slot in [SLOTS as u8, u8::MAX] {
        core.receive(
            &Message::RelayStart {
                slot,
                utt: 1,
                channel: Channel::Near,
                ms: 0,
            },
            0,
        );
        core.receive(
            &Message::RelayAudio {
                slot,
                utt: 1,
                channel: Channel::Near,
                seq: 0,
                frames: encoded(2),
            },
            0,
        );
    }
    assert_eq!(core.talking(&Hearing::UNITY, 0), 0);
}
#[test]
fn audio_frames_must_be_our_encoders() {
    use wire::Malformed;
    let audio = |frames: &[&[u8]]| {
        let mut bytes = vec![0x56, wire::VERSION, 0x83, 3, 1, 0, 0, 0, 0, frames.len() as u8];
        for frame in frames {
            bytes.push(frame.len() as u8);
            bytes.extend_from_slice(frame);
        }
        bytes
    };
    let frame: &[u8] = &[0x48, 1, 2];
    assert!(wire::parse(&audio(&[frame])).is_ok());
    assert!(wire::parse(&audio(&[frame; wire::MAX_FRAMES])).is_ok());
    assert_eq!(wire::parse(&audio(&[])), Err(Malformed::Frames));
    // Three frames: more than the sender sends and the receiver plays.
    assert_eq!(
        wire::parse(&audio(&[frame; wire::MAX_FRAMES + 1])),
        Err(Malformed::Frames)
    );
    assert_eq!(wire::parse(&audio(&[&[]])), Err(Malformed::NotOpus));
    // SILK narrow, medium and wide band 20 ms, mono, code 0: taken.
    for toc in wire::FRAME_TOCS {
        assert!(wire::parse(&audio(&[&[toc, 1]])).is_ok());
    }
    // 20 ms all, but not the encoder's: stereo, code 1 (two of 10 ms), code
    // 3 (one, padded), hybrid, CELT; and 10 ms SILK, 60 ms SILK.
    for toc in [0x4C, 0x01, 0x4B, 0x68, 0xF8, 0x00, 0x18] {
        assert_eq!(
            wire::parse(&audio(&[&[toc, 1, 1]])),
            Err(Malformed::NotOpus)
        );
    }
    // The longest frame the encoder may make, and one byte more.
    let longest = [0x48; wire::MAX_FRAME_BYTES];
    assert!(wire::parse(&audio(&[&longest, &longest])).is_ok());
    let longer = [0x48; wire::MAX_FRAME_BYTES + 1];
    assert_eq!(wire::parse(&audio(&[&longer])), Err(Malformed::NotOpus));
    // The encoder's frames are its own, and the sender refuses others.
    assert!(encoded(4).iter().all(|frame| wire::our_frame(frame)));
    let mut sender = Sender::new(1, 1);
    sender.start(0, Channel::Radio);
    assert!(sender.frame(&[0x00, 1]).is_none());
    assert!(sender.frame(&longer).is_none());
    assert_eq!(sender.end().map(|bytes| bytes[9]), Some(0));
}
#[test]
fn the_encoder_makes_only_what_the_relay_takes() {
    // Speech, and what no microphone after automatic gain gives: full-scale
    // noise, square waves and a sweep, with and without the preprocessor.
    let mut random = 0x1234_5678u32;
    let mut noise = move || {
        random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (random >> 16) as i16
    };
    let square = |period: usize| {
        move |n: usize| {
            if (n / period).is_multiple_of(2) {
                i16::MAX
            } else {
                i16::MIN
            }
        }
    };
    let signals: [&mut dyn FnMut(usize) -> i16; 6] = [
        &mut |_| noise(),
        &mut square(80),
        &mut square(8),
        &mut square(3),
        &mut |n| {
            let t = n as f32 / RATE as f32;
            ((2. * std::f32::consts::PI * (100. * t + 400. * t * t)).sin() * 32767.) as i16
        },
        &mut |n| syllables(n / FRAME, 16000.)[n % FRAME],
    ];
    let mut largest = 0;
    for signal in signals {
        for preprocessed in [false, true] {
            let mut encoder = Encoder::new().unwrap();
            let mut pre = Preprocessor::new().unwrap();
            for f in 0..250 {
                let mut pcm: [i16; FRAME] = std::array::from_fn(|i| signal(f * FRAME + i));
                if preprocessed {
                    pre.run(&mut pcm);
                }
                let frame = encoder.encode(&pcm).unwrap();
                assert!(wire::our_frame(&frame), "{frame:x?}");
                // (An encoder out of room gives a frame of two bytes, which
                // plays as a lost one.)
                assert!(frame.len() > 2, "{frame:x?}");
                largest = largest.max(frame.len());
            }
        }
    }
    // Its frames are under the cap, the room it is given (114 bytes
    // measured at most, on full-scale noise), so it never ran out of it: the
    // cap never takes a frame of a game that has not changed its encoder.
    assert!(largest < wire::MAX_FRAME_BYTES, "{largest}");
}
#[test]
fn opus_check_agrees_with_the_decoder() {
    let mut decoder = Decoder::new().unwrap();
    for toc in 0..=255u8 {
        // The shortest well-formed packet of each frame-count code (RFC 6716
        // 3.2): frames of no bytes, which the decoder conceals.
        let packets: Vec<Vec<u8>> = match toc & 3 {
            0 | 1 => vec![vec![toc]],
            2 => vec![vec![toc, 0]],
            _ => (0..=4).map(|count| vec![toc, count]).collect(),
        };
        for packet in packets {
            // What is taken is decoded; most of the rest would be too.
            if wire::our_frame(&packet) {
                assert!(decoder.decode(Some(&packet)).is_ok(), "{packet:?}");
            }
            assert_eq!(
                wire::our_frame(&packet),
                wire::FRAME_TOCS.contains(&toc),
                "{packet:?}"
            );
            decoder.reset();
        }
    }
}
#[test]
fn undecodable_opus_is_concealed_and_does_not_stop_another_speaker() {
    // 20 ms by its TOC, but code 3 with padding and no padding length: not
    // taken off the wire any more; were it to reach the decoder, concealed.
    let garbage = vec![0x4B, 0x41];
    assert!(!wire::our_frame(&garbage));
    assert!(Decoder::new().unwrap().decode(Some(&garbage)).is_err());
    let good = encoded(20);
    let mut core = Core::new().unwrap();
    for seq in 0..10u16 {
        let at = usize::from(seq) * 2;
        core.receive(&packet(seq, &good[at..at + 2]), 0);
        core.receive(
            &Message::RelayAudio {
                slot: 5,
                utt: 1,
                channel: Channel::Near,
                seq,
                frames: vec![garbage.clone(); 2],
            },
            0,
        );
    }
    for slot in [3, 5] {
        core.receive(
            &Message::RelayEnd {
                slot,
                utt: 1,
                reason: 0,
            },
            0,
        );
    }
    let mut energy = 0.;
    for tick in 0..24 {
        let pcm = mix(&mut core, tick * 20);
        energy += pcm.iter().map(|&x| f32::from(x).powi(2)).sum::<f32>();
    }
    assert_eq!(core.stats().decoded, 20);
    assert_eq!(core.stats().undecodable, 20);
    assert!(energy > 0.);
    assert_eq!(core.talking(&Hearing::UNITY, 1000), 0);
}
#[test]
fn a_flood_of_random_datagrams_does_not_delay_a_good_speaker() {
    let good = encoded(20);
    let mut core = Core::new().unwrap();
    let mut random = 0x2468_ace1u32;
    let mut next = move || {
        random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        random
    };
    for seq in 0..10u16 {
        // A thousand datagrams of junk between each of the good ones: some
        // pure noise, most of a valid header, any of them well formed.
        for _ in 0..1000 {
            let len = (next() % 480) as usize;
            let mut bytes: Vec<u8> = (0..len).map(|_| next() as u8).collect();
            if next() % 4 != 0 && len >= 3 {
                bytes[0] = 0x56;
                bytes[1] = 1;
                bytes[2] = [0x81, 0x82, 0x83, 0x84, 0x90][(next() % 5) as usize];
            }
            if let Ok(message) = wire::parse(&bytes) {
                // Junk that parses as another speaker's is that speaker's.
                let speaker = match &message {
                    Message::RelayStart { slot, .. }
                    | Message::RelayAudio { slot, .. }
                    | Message::RelayEnd { slot, .. } => Some(*slot),
                    _ => None,
                };
                if speaker != Some(3) {
                    core.receive(&message, 0);
                }
            }
        }
        let at = usize::from(seq) * 2;
        core.receive(&packet(seq, &good[at..at + 2]), 0);
    }
    core.receive(
        &Message::RelayEnd {
            slot: 3,
            utt: 1,
            reason: 0,
        },
        0,
    );
    let before = core.stats().decoded;
    for tick in 0..24 {
        mix(&mut core, tick * 20);
    }
    // All twenty of the good speaker's frames played (others' may add).
    assert!(core.stats().decoded - before >= 20, "{:?}", core.stats());
}
#[test]
fn the_drop_log_is_one_line_at_most_every_ten_seconds() {
    use wire::Malformed;
    let mut log = runtime::DropLog::default();
    assert_eq!(log.line(0, 0), None);
    log.drop(Some(Malformed::Short));
    for _ in 0..9_999 {
        log.drop(Some(Malformed::Kind(0x40)));
    }
    assert_eq!(
        log.line(5, 0).as_deref(),
        Some("dropped 10000 datagrams (the first: truncated header)")
    );
    log.drop(None);
    assert_eq!(log.line(5 + runtime::DROP_LOG_MS - 1, 3), None);
    assert_eq!(
        log.line(5 + runtime::DROP_LOG_MS, 3).as_deref(),
        Some("dropped 1 datagrams (the first: a receive error); 3 frames the decoder refused")
    );
    // Nothing new: nothing written, however long.
    assert_eq!(log.line(100_000, 3), None);
    // The millisecond clock wraps.
    log.drop(Some(Malformed::NotOpus));
    assert!(log.line(u32::MAX, 3).is_some());
    log.drop(Some(Malformed::NotOpus));
    assert_eq!(log.line(5, 3), None);
    assert!(log.line(runtime::DROP_LOG_MS, 3).is_some());
}
#[test]
fn the_host_argument_is_read_no_further_than_its_bound() {
    use std::ffi::c_char;
    // SAFETY: each pointer is null or to a buffer of MAX_HOST + 1 bytes or
    // more, or NUL-terminated within it.
    unsafe {
        assert_eq!(runtime::host_arg(std::ptr::null()), None);
        assert_eq!(runtime::host_arg(c"127.0.0.1".as_ptr()), Some("127.0.0.1"));
        assert_eq!(runtime::host_arg(c"".as_ptr()), None);
        assert_eq!(runtime::host_arg(c"\xFF\xFE".as_ptr()), None);
        let mut longest = [b'a' as c_char; runtime::MAX_HOST + 1];
        longest[runtime::MAX_HOST] = 0;
        assert_eq!(
            runtime::host_arg(longest.as_ptr()).map(str::len),
            Some(runtime::MAX_HOST)
        );
        // No NUL in the first MAX_HOST + 1 bytes: refused, nothing past them read.
        let unterminated = [b'a' as c_char; runtime::MAX_HOST + 1];
        assert_eq!(runtime::host_arg(unterminated.as_ptr()), None);
    }
    // The game's settings: NaN and infinities are bounded.
    assert_eq!(radio::unit(f32::NAN), 0.);
    assert_eq!(radio::unit(f32::INFINITY), 1.);
    assert_eq!(radio::unit(f32::NEG_INFINITY), 0.);
}
/// Each frame's level as slot 3's nearby voice plays `frames`, at a "Voice
/// chat" volume low enough that the mix's own limiter stays at rest: the
/// speaker's level alone.
fn played(frames: &[Vec<u8>]) -> (Vec<f32>, Core) {
    let mut core = Core::new().unwrap();
    let mut levels = Vec::new();
    let mut now = 0;
    for (seq, pair) in frames.chunks(2).enumerate() {
        core.receive(&packet(seq as u16, pair), now);
        for _ in 0..2 {
            let pcm = core.mix(0.25, &Hearing::UNITY, now).map(|[left, _]| left);
            let power = pcm
                .iter()
                .map(|&x| (f32::from(x) / 32768.).powi(2))
                .sum::<f32>();
            levels.push(10. * (power / FRAME as f32).max(1e-12).log10());
            now += 20;
        }
    }
    (levels, core)
}
#[test]
fn speech_through_the_automatic_gain_is_never_held() {
    // Voices from -50 to 0 dB of full scale, and a quiet voice that
    // suddenly shouts: the automatic gain keeps all of them under the
    // ceiling.
    let mut random = 0x2468_ace1u32;
    let mut hiss = move || {
        random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (random >> 16) as i16 / 512
    };
    for (before, after) in [(150., 150.), (2500., 2500.), (32000., 32000.), (600., 20000.)] {
        let mut pre = Preprocessor::new().unwrap();
        let mut encoder = Encoder::new().unwrap();
        let frames: Vec<Vec<u8>> = (0..500)
            .map(|f| {
                let mut pcm = syllables(f, if f < 250 { before } else { after });
                for sample in &mut pcm {
                    *sample = sample.saturating_add(hiss());
                }
                pre.run(&mut pcm);
                encoder.encode(&pcm).unwrap()
            })
            .collect();
        let (levels, core) = played(&frames);
        // (The sudden shout: its first frames, raised as the quiet voice
        // before it was, are held until the levels catch up.)
        let most = if after > before { 4 } else { 0 };
        assert!(core.stats().limited <= most, "{before} {after}: {}", core.stats().limited);
        assert!(levels.iter().any(|&db| db > -30.));
    }
}
#[test]
fn a_stream_that_skipped_the_automatic_gain_is_held_at_the_ceiling() {
    // A voice under the ceiling, played as decoded: what the mix adds to a
    // speaker's level (the volume and any gain of its own).
    let mut encoder = Encoder::new().unwrap();
    let voice: Vec<Vec<u8>> = (0..100)
        .map(|f| encoder.encode(&tone(f, 300., 4634.)).unwrap())
        .collect();
    let mean_db = |levels: &[f32]| {
        let power = levels.iter().map(|db| 10f32.powf(db / 10.)).sum::<f32>();
        10. * (power / levels.len() as f32).log10()
    };
    let mut decoder = Decoder::new().unwrap();
    let decoded: Vec<f32> = voice
        .iter()
        .map(|frame| {
            let pcm = decoder.decode(Some(frame)).unwrap();
            10. * (pcm.iter().map(|x| x * x).sum::<f32>() / FRAME as f32).log10()
        })
        .collect();
    // (A tone at the leveller's own level, so that it plays as decoded.)
    let (alone, core) = played(&voice);
    assert_eq!(core.stats().limited, 0);
    let mix_gain = mean_db(&alone[20..]) - mean_db(&decoded[10..]);
    // A modified game's full-scale square wave: -0.3 dBFS decoded, held at
    // the ceiling (-12 dBFS) from its first frame on.
    let mut encoder = Encoder::new().unwrap();
    let frames: Vec<Vec<u8>> = (0..100)
        .map(|f| {
            let pcm = std::array::from_fn(|i| {
                if ((f * FRAME + i) / 8).is_multiple_of(2) {
                    i16::MAX
                } else {
                    i16::MIN
                }
            });
            encoder.encode(&pcm).unwrap()
        })
        .collect();
    let (levels, core) = played(&frames);
    let loudest = levels.iter().copied().fold(f32::MIN, f32::max) - mix_gain;
    assert!((-12.6..=-11.9).contains(&loudest), "{mix_gain} {levels:?}");
    // Its first frames are held there; then the leveller, which has learnt
    // how loud it is, turns it down as far as it turns anyone (12 dB), and
    // the ceiling has nothing left to hold.
    assert!((3..=10).contains(&core.stats().limited), "{:?}", core.stats().limited);
    assert!(levels[20..].iter().all(|&db| db - mix_gain < -12.), "{levels:?}");
}
#[test]
fn a_new_utterance_is_not_held_by_the_last_ones_ceiling() {
    // A loud utterance held at the ceiling, then a quiet one: the quiet one
    // is not played at the gain the ceiling left the loud one at (it would
    // come back 0.5 dB a frame, 5 dB over these ten frames): the ceiling
    // holds none of it, and it does not swell.
    let mut encoder = Encoder::new().unwrap();
    let loud: Vec<Vec<u8>> = (0..4)
        .map(|f| {
            let pcm = std::array::from_fn(|i| {
                if ((f * FRAME + i) / 8).is_multiple_of(2) {
                    i16::MAX
                } else {
                    i16::MIN
                }
            });
            encoder.encode(&pcm).unwrap()
        })
        .collect();
    let mut encoder = Encoder::new().unwrap();
    let quiet: Vec<Vec<u8>> = (0..20)
        .map(|f| encoder.encode(&tone(f, 300., 6000.)).unwrap())
        .collect();
    let mut core = Core::new().unwrap();
    let mut now = 0;
    let mut held = 0;
    for (utt, frames) in [(1, &loud), (2, &quiet)] {
        let mut levels = Vec::new();
        for (seq, pair) in frames.chunks(2).enumerate() {
            core.receive(
                &Message::RelayAudio {
                    slot: 3,
                    utt,
                    channel: Channel::Near,
                    seq: seq as u16,
                    frames: pair.to_vec(),
                },
                now,
            );
            for _ in 0..2 {
                let pcm = core.mix(0.25, &Hearing::UNITY, now).map(|[left, _]| left);
                let power = pcm
                    .iter()
                    .map(|&x| (f32::from(x) / 32768.).powi(2))
                    .sum::<f32>();
                levels.push(10. * (power / FRAME as f32).max(1e-12).log10());
                now += 20;
            }
        }
        core.receive(
            &Message::RelayEnd {
                slot: 3,
                utt,
                reason: 0,
            },
            now,
        );
        for _ in 0..10 {
            mix(&mut core, now);
            now += 20;
        }
        if utt == 1 {
            held = core.stats().limited;
            assert!(held >= 3, "{held}");
        } else {
            // (Its first played frame comes in from silence.)
            let played: Vec<f32> = levels.into_iter().filter(|&db| db > -100.).skip(1).collect();
            assert!(played.len() >= 10);
            let (low, high) = played[..10].iter().fold((f32::MAX, f32::MIN), |(l, h), &db| (l.min(db), h.max(db)));
            assert!(high - low < 0.5, "{played:?}");
            assert_eq!(core.stats().limited, held);
        }
    }
}
#[test]
fn every_speaker_is_played_at_one_loudness() {
    // The same voice from three microphones 12 dB apart (as the talkers'
    // sensitivity or their microphones leave them), each its own speaker:
    // once each was heard for a moment, all play within 1 dB of the level.
    let play = |amplitude: f32, noise: i16| {
        let mut encoder = Encoder::new().unwrap();
        let mut voice = receiver::Direct::new().unwrap();
        let mut random = 7u32;
        let mut power = 0f32;
        for f in 0..200 {
            let mut pcm = voiced(f, amplitude, 8);
            for sample in &mut pcm {
                random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                *sample += ((random >> 16) as i16 >> 8) * noise / 128;
            }
            let played = voice.frame(&encoder.encode(&pcm).unwrap()).unwrap();
            if f >= 100 {
                power += played.iter().map(|x| x * x).sum::<f32>();
            }
        }
        10. * (power / (100 * FRAME) as f32).log10()
    };
    let levels = [1000., 4000., 16000.].map(|amplitude| play(amplitude, 0));
    let (low, high) = levels.iter().fold((f32::MAX, f32::MIN), |(l, h), &db| (l.min(db), h.max(db)));
    assert!(high - low < 1., "{levels:?}");
    // The pauses' room (a hiss 30 dB under the voice) does not move it: the
    // leveller goes by the loudest third of the frames.
    assert!((play(4000., 100) - levels[1]).abs() < 1., "{} {levels:?}", play(4000., 100));
}
#[test]
fn what_is_learnt_of_a_speaker_stays_and_goes_with_its_slot() {
    // A quiet speaker's second utterance is raised from its first frame;
    // after another player takes the slot, nothing of it is left.
    let mut encoder = Encoder::new().unwrap();
    let frames: Vec<Vec<u8>> = (0..20).map(|f| encoder.encode(&tone(f, 300., 500.)).unwrap()).collect();
    let utterance = |core: &mut Core, utt: u16, now: &mut u32| {
        let mut levels = Vec::new();
        for (seq, pair) in frames.chunks(2).enumerate() {
            core.receive(&Message::RelayAudio { slot: 3, utt, channel: Channel::Near, seq: seq as u16, frames: pair.to_vec() }, *now);
            for _ in 0..2 {
                let pcm = core.mix(0.25, &Hearing::UNITY, *now);
                levels.push(10. * (pcm.iter().map(|s| (f32::from(s[0]) / 32768.).powi(2)).sum::<f32>() / FRAME as f32).max(1e-12).log10());
                *now += 20;
            }
        }
        core.receive(&Message::RelayEnd { slot: 3, utt, reason: 0 }, *now);
        for _ in 0..10 {
            core.mix(0.25, &Hearing::UNITY, *now);
            *now += 20;
        }
        levels.into_iter().filter(|&db| db > -100.).collect::<Vec<_>>()
    };
    let mut core = Core::new().unwrap();
    let mut now = 0;
    let first = utterance(&mut core, 1, &mut now);
    let second = utterance(&mut core, 2, &mut now);
    // The first begins as decoded and is raised as it goes (6 dB a second);
    // the second begins where the first ended.
    assert!(first[first.len() - 1] - first[1] > 1.5, "{first:?}");
    assert!((second[1] - first[first.len() - 1]).abs() < 1., "{first:?} {second:?}");
    core.reset_slot(3);
    let other = utterance(&mut core, 1, &mut now);
    assert!((other[1] - first[1]).abs() < 1., "{first:?} {other:?}");
}
#[test]
fn a_mix_past_its_ceiling_is_turned_down_and_not_bent() {
    // Six speakers with the same steady tone, each at the leveller's level:
    // together the mix would play them at more than twice full scale.
    let mut encoder = Encoder::new().unwrap();
    let frames: Vec<Vec<u8>> = (0..30).map(|i| encoder.encode(&tone(i, 500., 10000.)).unwrap()).collect();
    let play = |volume: f32| {
        let mut core = Core::new().unwrap();
        for (seq, pair) in frames.chunks(2).enumerate() {
            for slot in 3..9 {
                core.receive(&Message::RelayAudio { slot, utt: 1, channel: Channel::Near, seq: seq as u16, frames: pair.to_vec() }, 0);
            }
        }
        (0..30).flat_map(|tick| core.mix(volume, &Hearing::UNITY, tick * 20)).map(|[left, _]| f32::from(left)).collect::<Vec<_>>()
    };
    // At an eighth of the volume the limiter is at rest: the sum itself.
    let sum: Vec<f32> = play(0.125).iter().map(|s| s * 8.).collect();
    let played = play(1.);
    let peak = |s: &[f32]| s.iter().fold(0f32, |m, x| m.max(x.abs()));
    assert!(peak(&sum) > 1.5 * 32767., "{}", peak(&sum));
    // Never past the ceiling.
    assert!(peak(&played) <= 0.9 * 32767. + 1., "{}", peak(&played));
    // Turned down, not bent: over any 2 ms the tone played is the sum times
    // one gain, to 30 dB under it (the curve there was before bent a tone
    // this loud to 15 dB under it).
    let (mut bent, mut all) = (0f32, 0f32);
    for (sum, played) in sum[10 * FRAME..25 * FRAME].chunks(32).zip(played[10 * FRAME..25 * FRAME].chunks(32)) {
        let (sp, ss) = sum.iter().zip(played).fold((0f32, 0f32), |(sp, ss), (s, p)| (sp + s * p, ss + s * s));
        let gain = sp / ss;
        assert!(gain < 0.6, "{gain}");
        bent += sum.iter().zip(played).map(|(s, p)| (p - gain * s).powi(2)).sum::<f32>();
        all += played.iter().map(|p| p * p).sum::<f32>();
    }
    assert!(bent < all / 1000., "{} dB", 10. * (bent / all).log10());
    // A mix under the ceiling is played as it is summed.
    let quiet: Vec<Vec<u8>> = (0..20).map(|i| encoder.encode(&tone(i, 500., 2000.)).unwrap()).collect();
    let mut core = Core::new().unwrap();
    feed(&mut core, &quiet);
    let (mut whole, mut eighth) = (Vec::new(), Vec::new());
    for tick in 0..20 {
        whole.extend(core.mix(1., &Hearing::UNITY, tick * 20));
    }
    let mut core = Core::new().unwrap();
    feed(&mut core, &quiet);
    for tick in 0..20 {
        eighth.extend(core.mix(0.125, &Hearing::UNITY, tick * 20));
    }
    assert!(whole.iter().zip(&eighth).all(|(w, e)| (i32::from(w[0]) - 8 * i32::from(e[0])).abs() <= 8));
}
#[test]
fn a_loud_speaker_turns_itself_down_and_not_the_others() {
    // Slot 4: sharp pulses, a millisecond of full scale every frame, which
    // pass the ceiling a speaker's level is held to (their energy is small)
    // and would play at three times full scale. Slot 3: a quiet tone.
    let mut encoder = Encoder::new().unwrap();
    let pulses: Vec<Vec<u8>> = (0..30)
        .map(|_| encoder.encode(&std::array::from_fn(|i| if i < 16 { i16::MAX } else { 0 })).unwrap())
        .collect();
    let mut encoder = Encoder::new().unwrap();
    let quiet: Vec<Vec<u8>> = (0..30).map(|i| encoder.encode(&tone(i, 525., 1500.)).unwrap()).collect();
    // How much of the tone is in the mix (its frequency lies between the pulses' harmonics).
    let tone_in = |with_pulses: bool| {
        let mut core = Core::new().unwrap();
        for (seq, (tone, pulse)) in quiet.chunks(2).zip(pulses.chunks(2)).enumerate() {
            core.receive(&packet(seq as u16, tone), 0);
            if with_pulses {
                core.receive(&Message::RelayAudio { slot: 4, utt: 1, channel: Channel::Near, seq: seq as u16, frames: pulse.to_vec() }, 0);
            }
        }
        let played: Vec<f32> = (0..30).flat_map(|tick| core.mix(1., &Hearing::UNITY, tick * 20)).map(|[left, _]| f32::from(left)).collect();
        let (mut re, mut im) = (0f32, 0f32);
        for (n, s) in played[10 * FRAME..25 * FRAME].iter().enumerate() {
            let phase = 2. * std::f32::consts::PI * 525. * n as f32 / RATE as f32;
            re += s * phase.cos();
            im += s * phase.sin();
        }
        (re * re + im * im).sqrt()
    };
    let (alone, beside) = (tone_in(false), tone_in(true));
    // Within 2 dB of itself alone (one gain for the whole mix had it 10 dB down).
    assert!(beside > alone * 0.8 && beside < alone * 1.1, "{alone} {beside}");
}
#[test]
fn the_mix_comes_back_after_a_loud_moment() {
    // A loud second, then a quiet voice: within a second it plays as alone.
    let mut master = receiver::Master::new();
    let loud = [0.9_f32; FRAME];
    let quiet = [0.1_f32; FRAME];
    for _ in 0..50 {
        master.centred(&loud);
    }
    let alone = receiver::centred(&quiet);
    let mut last = master.centred(&quiet);
    assert!(i32::from(last[FRAME - 1][0]) < i32::from(alone[0][0]) * 6 / 10, "{:?}", last[FRAME - 1]);
    for _ in 0..50 {
        last = master.centred(&quiet);
    }
    assert_eq!(last, alone);
}
#[test]
fn a_frame_that_did_not_come_is_played_from_the_next_ones_copy() {
    // Silence, then a voice: the voice's first frame is lost. Concealment has
    // only the silence before it to go on; the next frame's copy has the voice.
    let mut encoder = Encoder::new().unwrap();
    let sound = |f: usize| if f < 20 { [0; FRAME] } else { voiced(f + 10, 8000., 8) };
    let frames: Vec<Vec<u8>> = (0..30).map(|f| encoder.encode(&sound(f)).unwrap()).collect();
    let energy = |pcm: [f32; FRAME]| pcm.iter().map(|x| x * x).sum::<f32>();
    let decoded_to = |lost: usize| {
        let mut decoder = Decoder::new().unwrap();
        for frame in &frames[..lost] {
            decoder.decode(Some(frame)).unwrap();
        }
        decoder
    };
    let lost = 20;
    let whole = energy(decoded_to(lost).decode(Some(&frames[lost])).unwrap());
    let concealed = energy(decoded_to(lost).decode(None).unwrap());
    let recovered = energy(decoded_to(lost).recover(&frames[lost + 1]).unwrap());
    assert!(recovered > whole / 4. && concealed < whole / 4., "{whole} {recovered} {concealed}");
    // Without the copy (an encoder told to expect no loss) there is only concealment.
    let mut plain = Encoder::with(BITRATE, 0).unwrap();
    let next = (0..=lost + 1).map(|f| plain.encode(&sound(f)).unwrap()).last().unwrap();
    assert!(energy(decoded_to(lost).recover(&next).unwrap()) < whole / 4.);
}
/// A speaker's leveller given frames of these levels (dB of full scale,
/// white noise of that RMS): the gain each frame ended at, dB.
fn levelled(leveller: &mut receiver::Leveller, levels: impl IntoIterator<Item = f32>) -> Vec<f32> {
    let mut random = 0x1357_9bdfu32;
    levels
        .into_iter()
        .map(|db| {
            // Uniform noise of amplitude a has an RMS of a / sqrt(3).
            let amplitude = 10f32.powf(db / 20.) * 3f32.sqrt();
            let mut pcm: [f32; FRAME] = std::array::from_fn(|_| {
                random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                ((random >> 8) as f32 / 8_388_608. - 1.) * amplitude
            });
            leveller.apply(&mut pcm);
            leveller.gain_db()
        })
        .collect()
}
/// The gain that brings a voice of this level to the leveller's.
fn level_gain(db: f32) -> f32 {
    receiver::LEVEL_TARGET_DB - db
}
#[test]
fn a_room_before_the_first_word_is_hardly_raised_and_the_word_is_not_too_loud() {
    // The key down half a second before the word, the room over the gate
    // (the review of #2111: it was raised 20 dB at once, and the word after
    // it came 14 dB over its level until the ceiling ducked it).
    let mut leveller = receiver::Leveller::NEW;
    let room = levelled(&mut leveller, [-54.; 25]);
    assert!(room.iter().all(|&gain| (0.0..=3.1).contains(&gain)), "{room:?}");
    let word = levelled(&mut leveller, [-26.; 50]);
    // Never over what the word needs but for its first frames, and those by 3 dB.
    assert!(word[..3].iter().all(|&gain| gain <= level_gain(-26.) + 0.1 && gain <= 3.4), "{word:?}");
    assert!(word[3..].iter().all(|&gain| gain <= level_gain(-26.) + 0.1), "{word:?}");
    // And it gets there: 6 dB up within a second.
    assert!((word[49] - level_gain(-26.)).abs() < 0.5, "{word:?}");
}
#[test]
fn a_key_held_without_a_word_does_not_make_the_room_the_voice() {
    // Three seconds of a voice, five of its room 20 dB under it, the voice
    // again: the gain stays the voice's (it went to the room's, 16 dB up).
    let mut leveller = receiver::Leveller::NEW;
    let voice = levelled(&mut leveller, [-24.; 150]);
    let settled = voice[149];
    assert!((settled - level_gain(-24.)).abs() < 0.5, "{settled}");
    let room = levelled(&mut leveller, [-44.; 250]);
    assert!(room.iter().all(|&gain| (gain - settled).abs() < 0.1), "{room:?}");
    let again = levelled(&mut leveller, [-24.; 25]);
    assert!(again.iter().all(|&gain| (gain - settled).abs() < 0.3), "{again:?}");
    // A speaker who has really become that much quieter is learnt again,
    // in its time: raised as far as anyone is after half a minute of
    // nothing louder.
    let quieter = levelled(&mut leveller, [-44.; 1500]);
    assert!(quieter[1499] > 11.9, "{}", quieter[1499]);
}
#[test]
fn a_voice_whose_own_gain_is_still_coming_up_is_not_raised_past_its_level() {
    // A quiet microphone's first utterance of a match: the talker's gain
    // brings it from -52 to -26 dB at 24 dB a second, then it is steady.
    // The leveller, which heard it quiet, must not still be raising it when
    // it arrives (it was 8 dB too loud for half a second).
    let mut leveller = receiver::Leveller::NEW;
    let levels: Vec<f32> = (0..150).map(|frame| (-52. + 0.48 * frame as f32).min(-26.)).collect();
    let gains = levelled(&mut leveller, levels.iter().copied());
    for (frame, (&gain, &db)) in gains.iter().zip(&levels).enumerate() {
        // (Its level is that of a quarter of its newest frames: 3 behind a rise.)
        assert!(gain <= level_gain(db).max(0.) + 2., "frame {frame}: {gain} at {db}");
    }
    assert!((gains[149] - level_gain(-26.)).abs() < 0.5, "{}", gains[149]);
}
#[test]
fn a_thump_does_not_keep_a_speaker_quiet() {
    // 80 ms at full scale as a speaker's first frames, then its voice: at
    // its own gain within half a second (it took 3 s and more).
    let mut leveller = receiver::Leveller::NEW;
    levelled(&mut leveller, [-1.; 4]);
    let voice = levelled(&mut leveller, [-18.; 50]);
    assert!(voice[..12].iter().all(|&gain| gain <= level_gain(-18.) + 0.1), "{voice:?}");
    assert!(voice[25..].iter().all(|&gain| (gain - level_gain(-18.)).abs() < 0.5), "{voice:?}");
    // And one in the middle of a known voice: down for its moment only.
    let mut leveller = receiver::Leveller::NEW;
    let settled = levelled(&mut leveller, [-18.; 100])[99];
    levelled(&mut leveller, [-1.; 4]);
    let after = levelled(&mut leveller, [-18.; 25]);
    assert!(after[12..].iter().all(|&gain| (gain - settled).abs() < 0.5), "{after:?}");
}
