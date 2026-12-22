//! Drive and the limiter, which the whole beat goes through last.

mod common;
use common::*;
use runpukone_core::Action::*;
use runpukone_core::{Knob, LIMITER_CEILING};

fn peak(audio: &[f64]) -> f64 {
    audio.iter().fold(0.0, |peak, s| s.abs().max(peak))
}

/// Every step of every track at full velocity, with every level knob at the
/// top.
fn as_loud_as_possible(rig: &mut Rig) {
    rig.all_steps();
    for track in 0..8 {
        rig.act(SetKnob {
            track,
            knob: Knob::Level,
            value: 100.0,
        });
        for step in 0..16 {
            rig.act(SetVelocity {
                track,
                step,
                velocity: 127,
            });
        }
    }
}

#[test]
fn the_output_never_exceeds_the_ceiling() {
    for sample_rate in [8_000.0, 44_100.0, 48_000.0, 192_000.0] {
        for drive in [0.0, 50.0, 100.0] {
            let mut rig = Rig::new(sample_rate);
            as_loud_as_possible(&mut rig);
            rig.act(SetDrive(drive))
                .act(Play)
                .render(sample_rate as usize * 2);
            for channel in [&rig.left, &rig.right] {
                assert!(channel.iter().all(|s| s.abs() <= LIMITER_CEILING));
                assert!(peak(channel) > 0.3, "still loud");
            }
        }
    }
}

#[test]
fn a_beat_below_the_ceiling_passes_through_unchanged() {
    let steps: [&[usize]; 8] = [
        &[0, 7, 10],
        &[4, 12],
        &[4],
        &[0, 2, 4, 8],
        // Closed hi-hats would cut it off.
        &[],
        &[13, 15],
        &[3, 11],
        &[5],
    ];
    let render = |tracks: std::ops::Range<usize>| {
        let mut rig = Rig::new(48_000.0);
        for track in tracks {
            rig.track_steps(track, steps[track]);
        }
        rig.act(Play).render(192_000);
        rig.left
    };
    let together = render(0..8);
    assert!(peak(&together) > 0.5);
    // The same as each track by itself, added up afterwards.
    let mut sum = vec![0.0; 192_000];
    for track in 0..8 {
        for (sum, sample) in sum.iter_mut().zip(render(track..track + 1)) {
            *sum += sample;
        }
    }
    assert!(together == sum);
}

#[test]
fn the_limiter_lets_go_after_a_loud_moment() {
    // A quiet cowbell long after a kick, which is loud enough for the limiter
    // or not there at all.
    let render = |kick_level: f64| {
        let mut rig = Rig::new(48_000.0);
        rig.steps(&[0])
            .track_steps(COWBELL, &[12])
            .act(SetKnob {
                track: KICK,
                knob: Knob::Level,
                value: kick_level,
            })
            .act(SetTempo(60.0))
            .act(Play)
            .render(180_000);
        rig.left
    };
    let (loud, without) = (render(100.0), render(0.0));
    assert!(peak(&loud) > 0.98, "the limiter is at work");
    assert!(peak(&without) > 0.0);
    assert!(loud[144_000..] == without[144_000..]);
}

/// How much of a sound is something other than the clean one, 0 to 1.
fn dirt(sound: &[f64], clean: &[f64]) -> f64 {
    let product = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
    1.0 - product(sound, clean).powi(2) / (product(sound, sound) * product(clean, clean))
}

fn loudness(audio: &[f64]) -> f64 {
    (audio.iter().map(|s| s * s).sum::<f64>() / audio.len() as f64).sqrt()
}

#[test]
fn drive_goes_from_clean_to_clearly_distorted() {
    let render = |drive: f64| {
        let mut rig = Rig::new(48_000.0);
        rig.steps(&[0, 6])
            .track_steps(TOM, &[3, 10])
            .act(SetDrive(drive))
            .act(Play)
            .render(96_000);
        rig.left
    };
    let clean = render(0.0);
    let amounts = [1.0, 25.0, 50.0, 75.0, 100.0].map(|drive| dirt(&render(drive), &clean));
    assert!(amounts[0] < 0.01, "it starts gently: {amounts:.4?}");
    assert!(amounts.is_sorted_by(|a, b| a < b), "{amounts:.4?}");
    assert!(amounts[4] > 0.15, "{amounts:.4?}");
}

#[test]
fn drive_makes_the_beat_dirtier_rather_than_louder() {
    let render = |drive: f64| {
        let mut rig = Rig::new(48_000.0);
        rig.controller.load_demo();
        rig.act(SetDrive(drive)).act(Play).render(200_000);
        rig.left
    };
    let clean = loudness(&render(0.0));
    for drive in [10.0, 25.0, 50.0, 75.0, 90.0, 100.0] {
        // Within 2 dB.
        let change = loudness(&render(drive)) / clean;
        assert!(
            (0.8..1.26).contains(&change),
            "{change:.2} times at {drive}"
        );
    }
}

#[test]
fn a_driven_hit_still_starts_on_its_exact_sample() {
    let mut rig = Rig::new(48_000.0);
    rig.steps(&[1])
        .act(SetDrive(100.0))
        .act(Play)
        .render(12_000);
    assert_eq!(rig.hit_frames(), [6000]);
    assert_eq!(peak(&rig.left[..6000]), 0.0);
    assert!(peak(&rig.left[6000..6005]) > 0.001);
}

#[test]
fn changing_drive_while_a_voice_rings_does_not_click() {
    let biggest_jump = |audio: &[f64]| {
        let jumps = audio.windows(2).map(|w| (w[1] - w[0]).abs());
        jumps.fold(0.0, f64::max)
    };
    // A kick, from 50 ms on: a low, smooth wave, still loud.
    let render = |from: f64, to: f64, moment: usize| {
        let mut rig = Rig::with_block(48_000.0, 60);
        rig.act(SetDrive(from))
            .act(PlayVoice { track: KICK })
            .render(moment)
            .act(SetDrive(to))
            .render(7200 - moment);
        rig.left.split_off(2400)
    };
    for (from, to) in [
        (0.0, 100.0),
        (100.0, 0.0),
        (0.0, 40.0),
        (40.0, 0.0),
        (30.0, 100.0),
        (100.0, 30.0),
        (0.0, 0.1),
    ] {
        let steady = [render(from, from, 2700), render(to, to, 2700)];
        let allowed = steady.iter().map(|audio| biggest_jump(audio));
        let allowed = 1.05 * allowed.fold(0.0, f64::max);
        // Moments all over a wave of the kick, which lasts about 20 ms.
        for moment in (2700..3900).step_by(60) {
            let changed = render(from, to, moment);
            assert!(changed != steady[0]);
            // By the end it sounds as if it had always been so.
            let mut end = changed[3600..].iter().zip(&steady[1][3600..]);
            assert!(end.all(|(a, b)| (a - b).abs() < 1e-6));
            let jump = biggest_jump(&changed);
            assert!(
                jump <= allowed,
                "{from} to {to} at {moment}: jumps by {jump:.4}, not {allowed:.4}"
            );
        }
    }
}
