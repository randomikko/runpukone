//! Ratchet: several hits on one step.

mod common;
use common::*;
use runpukone_core::Action::{self, *};

/// Sets the ratchet of a step on the kick track.
fn ratchet(step: usize, ratchet: u8) -> Action {
    SetRatchet {
        track: KICK,
        step,
        ratchet,
    }
}

/// Swing, ratchet, and where every hit of steps 1 and 2 must start.
#[test]
fn hits_are_spaced_evenly_within_the_step_on_the_exact_sample() {
    // At 120 BPM and 48 kHz two steps last 12 000 samples, and swing is the
    // first one's share.
    for (swing, hits, expected) in [
        (50.0, 1, vec![0, 6000]),
        (50.0, 2, vec![0, 3000, 6000, 9000]),
        (50.0, 3, vec![0, 2000, 4000, 6000, 8000, 10_000]),
        (50.0, 4, vec![0, 1500, 3000, 4500, 6000, 7500, 9000, 10_500]),
        (75.0, 2, vec![0, 4500, 9000, 10_500]),
        (75.0, 3, vec![0, 3000, 6000, 9000, 10_000, 11_000]),
        (
            75.0,
            4,
            vec![0, 2250, 4500, 6750, 9000, 9750, 10_500, 11_250],
        ),
    ] {
        let mut rig = Rig::new(48_000.0);
        rig.steps(&[0, 1])
            .act(ratchet(0, hits))
            .act(ratchet(1, hits))
            .act(SetSwing(swing))
            .act(Play)
            .render(90_000);
        assert_eq!(rig.hit_frames(), expected, "{hits} hits at {swing}%");
    }
}

/// Tempo, swing, and where every hit of two 4-hit steps must start.
#[test]
fn hits_are_as_exact_at_the_slowest_and_the_fastest_tempo() {
    for (tempo, swing, expected) in [
        (
            10.0,
            75.0,
            [
                0, 27_000, 54_000, 81_000, 108_000, 117_000, 126_000, 135_000,
            ],
        ),
        (400.0, 50.0, [0, 450, 900, 1350, 1800, 2250, 2700, 3150]),
        (400.0, 75.0, [0, 675, 1350, 2025, 2700, 2925, 3150, 3375]),
    ] {
        // The largest block holds all of the fast hits.
        for block in [64, 4096] {
            let mut rig = Rig::with_block(48_000.0, block);
            rig.steps(&[0, 1]).act(ratchet(0, 4)).act(ratchet(1, 4));
            rig.act(SetTempo(tempo)).act(SetSwing(swing)).act(Play);
            rig.render(144_000);
            let name = format!("{tempo} BPM, {swing}%, blocks of {block}");
            assert_eq!(rig.hit_frames()[..8], expected, "{name}");
        }
    }
}

/// A 4-hit ratchet on every step of the kick track, in blocks of 500 frames.
fn every_step_ratcheted() -> Rig {
    let mut rig = Rig::with_block(48_000.0, 500);
    for step in 0..16 {
        rig.steps(&[step]).act(ratchet(step, 4));
    }
    rig
}

#[test]
fn hits_are_as_exact_when_the_step_is_not_a_whole_number_of_samples() {
    // At 140 BPM a step lasts 5142.857… samples: each hit is rounded on its own.
    let mut rig = Rig::new(48_000.0);
    rig.steps(&[1])
        .act(ratchet(1, 3))
        .act(SetTempo(140.0))
        .act(Play)
        .render(20_000);
    assert_eq!(rig.hit_frames(), [5143, 6857, 8571]);
}

#[test]
fn every_hit_has_the_velocity_and_the_place_of_its_step() {
    let mut rig = Rig::new(48_000.0);
    rig.steps(&[1]).act(ratchet(1, 3)).act(SetVelocity {
        track: KICK,
        step: 1,
        velocity: 70,
    });
    rig.act(Play).render(20_000);
    let hits: Vec<_> = rig.hits.iter().map(|h| (h.step, h.velocity)).collect();
    assert_eq!(hits, [(Some(1), 70); 3]);
}

#[test]
fn tracks_have_ratchets_of_their_own() {
    let mut rig = Rig::new(48_000.0);
    for (track, ratchet) in [(KICK, 2), (SNARE, 3), (TOM, 1)] {
        rig.track_steps(track, &[0]).act(SetRatchet {
            track,
            step: 0,
            ratchet,
        });
    }
    rig.act(Play).render(12_000);
    let hits: Vec<_> = rig.hits.iter().map(|h| (h.frame, h.track)).collect();
    let expected = [
        (0, KICK),
        (0, SNARE),
        (0, TOM),
        (2000, SNARE),
        (3000, KICK),
        (4000, SNARE),
    ];
    assert_eq!(hits, expected);
}

#[test]
fn ratchet_stays_between_1_and_4() {
    let mut rig = Rig::new(48_000.0);
    assert_eq!(ratchets(&rig)[..2], [1, 1]);
    rig.steps(&[0, 1]).act(ratchet(0, 0)).act(ratchet(1, 9));
    assert_eq!(ratchets(&rig)[..2], [1, 4]);
    rig.act(Play).render(12_000);
    assert_eq!(rig.hit_frames(), [0, 6000, 7500, 9000, 10_500]);
}

/// The ratchets of the kick track's steps.
fn ratchets(rig: &Rig) -> [u8; 16] {
    let track = &rig.controller.state().shown_pattern().tracks[KICK];
    track.steps.map(|step| step.ratchet)
}

#[test]
fn a_step_keeps_its_ratchet_while_it_is_off() {
    let mut rig = Rig::new(48_000.0);
    rig.act(ratchet(0, 2)).act(Play).render(6000);
    assert_eq!(rig.hits, [], "setting a ratchet doesn't turn a step on");
    rig.steps(&[0]).act(Play).render(6000);
    assert_eq!(rig.hit_frames(), [6000, 9000]);
}

#[test]
fn hits_stay_evenly_spaced_when_timing_changes_in_the_middle_of_the_step() {
    // Halfway through step 1, just before its third hit.
    let change = |change: &dyn Fn(&mut Rig)| {
        let mut rig = every_step_ratcheted();
        rig.act(Play).render(3000);
        change(&mut rig);
        rig.render(30_000);
        rig.hit_frames()[..10].to_vec()
    };
    let tempo = change(&|rig| {
        rig.act(SetTempo(240.0));
    });
    let expected = [0, 1500, 3000, 3750, 4500, 5250, 6000, 6750, 7500, 8250];
    assert_eq!(tempo, expected);

    let rate = change(&|rig| rig.renderer.set_sample_rate(96_000.0));
    let expected = [
        0, 1500, 3000, 6000, 9000, 12_000, 15_000, 18_000, 21_000, 24_000,
    ];
    assert_eq!(rate, expected);

    // Swing changes from step 3, which then lasts 9000 samples.
    let swing = change(&|rig| {
        rig.act(SetSwing(75.0));
    });
    let expected = [
        0, 1500, 3000, 4500, 6000, 7500, 9000, 10_500, 12_000, 14_250,
    ];
    assert_eq!(swing, expected);
}

#[test]
fn no_mix_of_changes_loses_doubles_or_misplaces_a_hit() {
    const RATES: [f64; 3] = [44_100.0, 48_000.0, 96_000.0];
    let mut rig = Rig::with_block(RATES[0], 1000);
    // Ratchets of 1, 2, 3, 4, 1, 2 and so on.
    for step in 0..16 {
        rig.steps(&[step]).act(ratchet(step, 1 + step as u8 % 4));
    }
    rig.act(Play);
    let (mut rate, mut bpm, mut swing) = (RATES[0], 120.0, 50.0);
    let mut step_frames = rate * 15.0 / bpm;
    // Steps since the start as a metronome without swing would count them.
    let mut elapsed = 0.0;
    let mut pair_swing = swing;
    // The step and the hit within it that should come next.
    let (mut step, mut nth) = (0, 0);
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
            assert_eq!(hit.step, Some(step % 16));
            let (begins, lasts) = if step % 2 == 0 {
                if nth == 0 {
                    pair_swing = swing;
                }
                (step as f64, pair_swing / 50.0)
            } else {
                let first = pair_swing / 50.0;
                ((step - 1) as f64 + first, 2.0 - first)
            };
            let hits = 1 + step % 4;
            let expected = begins + lasts * nth as f64 / hits as f64;
            let played = elapsed + (hit.frame - start as u64) as f64 / step_frames;
            // Rounding to a sample, possibly at the pace before a change.
            let off = (played - expected).abs() * step_frames.min(before);
            assert!(off < 1.5, "hit {nth} of step {step} is off by {off}");
            nth += 1;
            if nth == hits {
                (step, nth) = (step + 1, 0);
            }
        }
        elapsed += frames as f64 / step_frames;
    }
    assert!(step > 1000);
    assert!((elapsed - step as f64).abs() < 2.0);
}

#[test]
fn the_audio_buffer_size_does_not_matter() {
    let play = |tempo, block| {
        let mut rig = Rig::with_block(44_100.0, block);
        for step in 0..16 {
            rig.steps(&[step]).act(ratchet(step, 1 + step as u8 % 4));
        }
        rig.act(SetSwing(63.0)).act(SetTempo(tempo));
        rig.act(Play).render(100_000);
        (rig.hits, rig.left)
    };
    for tempo in [137.0, 400.0] {
        let expected = play(tempo, 256);
        for block in [1, 77, 4096] {
            let same = play(tempo, block) == expected;
            assert!(same, "{tempo} BPM in blocks of {block}");
        }
    }
}

#[test]
fn stopping_in_the_middle_silences_the_hits_that_are_left() {
    let mut rig = every_step_ratcheted();
    rig.act(Play).render(2000).act(Stop).render(10_000);
    assert_eq!(rig.hit_frames(), [0, 1500]);
    // And playing again starts with a whole step.
    rig.act(Play).render(5000);
    let expected = [0, 1500, 12_000, 13_500, 15_000, 16_500];
    assert_eq!(rig.hit_frames(), expected);
}

#[test]
fn turning_a_step_off_in_the_middle_silences_the_hits_that_are_left() {
    let mut rig = every_step_ratcheted();
    rig.act(Play).render(2000).steps(&[0]).render(5000);
    assert_eq!(rig.hit_frames(), [0, 1500, 6000]);

    // Taking that back in time brings back the hits still to come.
    let mut rig = every_step_ratcheted();
    rig.act(Play).render(2000).steps(&[0]).render(1500);
    rig.act(Undo).render(3000);
    assert_eq!(rig.hit_frames(), [0, 1500, 4500, 6000]);
}

#[test]
fn a_step_turned_on_in_the_middle_waits_for_its_next_turn() {
    let mut rig = Rig::with_block(48_000.0, 500);
    rig.act(ratchet(0, 4)).act(Play).render(2000);
    rig.steps(&[0]).render(96_000);
    assert_eq!(rig.hit_frames(), [96_000, 97_500]);
}

#[test]
fn a_new_ratchet_waits_for_the_next_turn_so_that_the_hits_stay_even() {
    for (from, to, expected) in [
        (4, 3, [0, 1500, 3000, 4500, 12_000, 14_000, 16_000]),
        (3, 4, [0, 2000, 4000, 12_000, 13_500, 15_000, 16_500]),
    ] {
        let mut rig = Rig::with_block(48_000.0, 500);
        rig.act(SetTrackLength {
            track: KICK,
            length: 2,
        });
        rig.steps(&[0]).act(ratchet(0, from)).act(Play).render(2500);
        rig.act(ratchet(0, to)).render(15_000);
        assert_eq!(rig.hit_frames(), expected, "from {from} to {to}");
    }
}

#[test]
fn a_new_velocity_is_heard_in_the_hits_that_are_left() {
    let mut rig = every_step_ratcheted();
    rig.act(Play).render(2000).act(SetVelocity {
        track: KICK,
        step: 0,
        velocity: 20,
    });
    rig.render(4000);
    let velocities: Vec<_> = rig.hits.iter().map(|h| h.velocity).collect();
    assert_eq!(velocities, [100, 100, 20, 20]);
}

#[test]
fn a_track_shortened_past_the_step_silences_the_hits_that_are_left() {
    let mut rig = every_step_ratcheted();
    rig.act(Play).render(8000).act(SetTrackLength {
        track: KICK,
        length: 1,
    });
    rig.render(6000);
    let expected = [0, 1500, 3000, 4500, 6000, 7500, 12_000, 13_500];
    assert_eq!(rig.hit_frames(), expected);
}

#[test]
fn the_fastest_ratchet_does_not_click() {
    // Hits come every 225 samples, before the earlier ones have faded.
    let jump = |audio: &[f64]| {
        let jumps = audio.windows(2).map(|w| (w[1] - w[0]).abs());
        jumps.fold(0.0, f64::max)
    };
    // The others are mostly noise, in which a click can't be told apart.
    for track in [KICK, TOM, RIMSHOT, COWBELL] {
        let mut rig = Rig::with_block(48_000.0, 500);
        for step in 0..16 {
            rig.track_steps(track, &[step]).act(SetRatchet {
                track,
                step,
                ratchet: 4,
            });
        }
        rig.act(SetTempo(400.0)).act(SetSwing(75.0)).act(Play);
        rig.render(24_000);
        let mut single = Rig::new(48_000.0);
        single.act(PlayVoice { track }).render(24_000);
        let (ratcheted, single) = (jump(&rig.left), jump(&single.left));
        assert!(
            ratcheted < 1.5 * single,
            "track {track} jumps by {ratcheted}, not {single}"
        );
    }
}

#[test]
fn a_loud_hit_fades_away_whole_under_a_fast_ratchet() {
    // A loud step, and then four hits too quiet to hide it if it were cut off.
    let mut rig = Rig::new(48_000.0);
    rig.steps(&[0, 1]).act(ratchet(1, 4));
    for (step, velocity) in [(0, 127), (1, 1)] {
        rig.act(SetVelocity {
            track: KICK,
            step,
            velocity,
        });
    }
    rig.act(SetTempo(400.0)).act(SetSwing(75.0)).act(Play);
    rig.render(3600);
    let jumps = rig.left.windows(2).map(|w| (w[1] - w[0]).abs());
    let jumps: Vec<_> = jumps.collect();
    let biggest = |jumps: &[f64]| jumps.iter().copied().fold(0.0, f64::max);
    // The last two hits come on 3150 and 3375. By the last one, the loud hit
    // has 4 ms left to fade.
    let [last_but_one, last] = [3150, 3375].map(|hit| biggest(&jumps[hit - 1..hit + 1]));
    assert!(
        last < 1.5 * last_but_one,
        "jumps by {last}, not {last_but_one}"
    );
}
