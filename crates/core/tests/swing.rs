//! Swing: every second step comes late.

mod common;
use common::Rig;
use runpukone_core::Action::*;

/// Every step of the kick track on, at 48 kHz.
fn every_step() -> Rig {
    let mut rig = Rig::with_block(48_000.0, 500);
    rig.steps(&(0..16).collect::<Vec<_>>());
    rig
}

/// Swing, tempo, sample rate, and where the first four steps must start.
#[test]
fn every_second_step_is_late_by_an_exact_number_of_samples() {
    for (swing, bpm, sample_rate, expected) in [
        // Two steps last 12 000 samples, and swing is the first one's share.
        (50.0, 120.0, 48_000.0, [0, 6000, 12_000, 18_000]),
        (60.0, 120.0, 48_000.0, [0, 7200, 12_000, 19_200]),
        (75.0, 120.0, 48_000.0, [0, 9000, 12_000, 21_000]),
        (75.0, 40.0, 96_000.0, [0, 54_000, 72_000, 126_000]),
        // The slowest and the fastest tempo.
        (75.0, 10.0, 48_000.0, [0, 108_000, 144_000, 252_000]),
        (75.0, 400.0, 48_000.0, [0, 2700, 3600, 6300]),
        // Two steps last 10 285.714… samples: each start is rounded on its own.
        (62.5, 140.0, 48_000.0, [0, 6429, 10_286, 16_714]),
    ] {
        let mut rig = Rig::new(sample_rate);
        rig.steps(&[0, 1, 2, 3])
            .act(SetTempo(bpm))
            .act(SetSwing(swing))
            .act(Play)
            .render(expected[3] as usize + 1);
        let name = format!("{swing}% at {bpm} BPM and {sample_rate} Hz");
        assert_eq!(rig.hit_frames(), expected, "{name}");
    }
}

#[test]
fn swing_stays_between_50_and_75_percent() {
    assert_eq!(Rig::new(48_000.0).controller.state().project.swing, 50.0);
    for (asked, swing, second_step) in [(0.0, 50.0, 6000), (99.0, 75.0, 9000)] {
        let mut rig = every_step();
        rig.act(SetSwing(asked)).act(SetSwing(f64::NAN)).act(Play);
        rig.render(12_000);
        assert_eq!(rig.controller.state().project.swing, swing);
        assert_eq!(rig.hit_frames(), [0, second_step]);
    }
}

#[test]
fn swing_follows_the_beat_and_not_the_places_in_a_short_track() {
    // With 3 steps, the track's first step falls on the beat only every
    // other time round.
    let mut rig = Rig::new(48_000.0);
    rig.steps(&[0])
        .act(SetTrackLength {
            track: 0,
            length: 3,
        })
        .act(SetSwing(75.0))
        .act(Play)
        .render(60_000);
    assert_eq!(rig.hit_frames(), [0, 21_000, 36_000, 57_000]);
}

#[test]
fn a_tempo_change_mid_step_keeps_the_place_within_a_swung_step() {
    // The tempo doubles. At 75% the steps last 9000 and 3000 samples before,
    // and 4500 and 1500 after.
    for (change_at, expected) in [
        // A third of the way through the long step 1.
        (3000, [0, 6000, 7500, 12_000]),
        // Halfway through the short step 2.
        (10_500, [0, 9000, 11_250, 15_750]),
    ] {
        let mut rig = every_step();
        rig.act(SetSwing(75.0)).act(Play).render(change_at);
        rig.act(SetTempo(240.0)).render(20_000);
        assert_eq!(rig.hit_frames()[..4], expected, "changed at {change_at}");
    }
}

#[test]
fn a_sample_rate_change_mid_step_keeps_the_place_within_a_swung_step() {
    for (change_at, expected) in [
        (3000, [0, 15_000, 21_000, 39_000]),
        (10_500, [0, 9000, 13_500, 31_500]),
    ] {
        let mut rig = every_step();
        rig.act(SetSwing(75.0)).act(Play).render(change_at);
        rig.renderer.set_sample_rate(96_000.0);
        rig.render(40_000);
        assert_eq!(rig.hit_frames()[..4], expected, "changed at {change_at}");
    }
}

#[test]
fn a_swing_change_takes_effect_from_the_next_step_on_the_beat() {
    for (from, to, change_at, expected) in [
        // Step 2 is still to come and stays where it was going to be, even
        // if its new place has already passed.
        (50.0, 75.0, 3000, [0, 6000, 12_000, 21_000]),
        (75.0, 50.0, 3000, [0, 9000, 12_000, 18_000]),
        (75.0, 50.0, 7000, [0, 9000, 12_000, 18_000]),
        // Step 2 has already sounded, and its new place is still to come.
        (50.0, 75.0, 6500, [0, 6000, 12_000, 21_000]),
        (75.0, 50.0, 10_000, [0, 9000, 12_000, 18_000]),
    ] {
        let mut rig = every_step();
        rig.act(SetSwing(from)).act(Play).render(change_at);
        rig.act(SetSwing(to)).render(22_000 - change_at);
        let name = format!("from {from}% to {to}% at {change_at}");
        assert_eq!(rig.hit_frames(), expected, "{name}");
    }
}

#[test]
fn no_mix_of_changes_loses_doubles_or_misplaces_a_step() {
    const RATES: [f64; 3] = [44_100.0, 48_000.0, 96_000.0];
    let mut rig = Rig::with_block(RATES[0], 1000);
    rig.steps(&(0..16).collect::<Vec<_>>()).act(Play);
    let (mut rate, mut bpm, mut swing) = (RATES[0], 120.0, 50.0);
    let mut step_frames = rate * 15.0 / bpm;
    // Steps since the start as a metronome without swing would count them.
    let mut elapsed = 0.0;
    let mut pair_swing = swing;
    let mut count = 0;
    let mut random = 1u32;
    let mut pick = |choices: u32| {
        random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (random >> 16) % choices
    };
    for _ in 0..20_000 {
        match pick(6) {
            0 => {
                bpm = 10.0 + f64::from(pick(3901)) / 10.0;
                rig.act(SetTempo(bpm));
            }
            1 => {
                swing = 50.0 + f64::from(pick(251)) / 10.0;
                rig.act(SetSwing(swing));
            }
            2 => {
                rate = RATES[pick(3) as usize];
                rig.renderer.set_sample_rate(rate);
            }
            _ => {}
        }
        let before = std::mem::replace(&mut step_frames, rate * 15.0 / bpm);
        let (start, frames) = (rig.left.len(), 1 + pick(900) as usize);
        rig.render(frames);
        for hit in rig.hits.drain(..) {
            assert_eq!(hit.step, Some(count % 16));
            let expected = if count % 2 == 0 {
                pair_swing = swing;
                count as f64
            } else {
                (count - 1) as f64 + pair_swing / 50.0
            };
            let played = elapsed + (hit.frame - start as u64) as f64 / step_frames;
            // Rounding to a sample, possibly at the pace before a change.
            let off = (played - expected).abs() * step_frames.min(before);
            assert!(off < 1.5, "step {count} is off by {off} samples");
            count += 1;
        }
        elapsed += frames as f64 / step_frames;
    }
    assert!(count > 1000);
    assert!((elapsed - count as f64).abs() < 2.0);
}
