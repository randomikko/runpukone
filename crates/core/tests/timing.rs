mod common;
use common::*;
use runpukone_core::Action::*;

#[test]
fn hits_start_on_the_exact_sample_at_120_bpm() {
    // A sixteenth note at 120 BPM lasts 0.125 s: 6000 samples at 48 kHz.
    let mut rig = Rig::new(48_000.0);
    rig.steps(&[0, 4, 15]).act(Play).render(96_001);
    assert_eq!(rig.hit_frames(), [0, 24_000, 90_000, 96_000]);
}

#[test]
fn every_track_plays_its_own_steps_on_the_exact_sample() {
    let mut rig = Rig::new(48_000.0);
    for (track, steps) in [
        (KICK, [0, 8]),
        (SNARE, [4, 12]),
        (CLAP, [4, 13]),
        (CLOSED_HAT, [0, 2]),
        (OPEN_HAT, [6, 14]),
        (TOM, [9, 10]),
        (RIMSHOT, [3, 11]),
        (COWBELL, [0, 15]),
    ] {
        rig.track_steps(track, &steps);
    }
    rig.act(Play).render(96_000);
    for (track, expected) in [
        (KICK, [0, 48_000]),
        (SNARE, [24_000, 72_000]),
        (CLAP, [24_000, 78_000]),
        (CLOSED_HAT, [0, 12_000]),
        (OPEN_HAT, [36_000, 84_000]),
        (TOM, [54_000, 60_000]),
        (RIMSHOT, [18_000, 66_000]),
        (COWBELL, [0, 90_000]),
    ] {
        let frames: Vec<_> = rig
            .hits
            .iter()
            .filter(|h| h.track == track)
            .map(|h| h.frame)
            .collect();
        assert_eq!(frames, expected, "track {track}");
    }
}

/// Tempo, sample rate, and where the first four steps must start.
#[test]
fn hits_start_on_the_exact_sample_at_other_tempos_and_sample_rates() {
    for (bpm, sample_rate, expected) in [
        // The slowest and the fastest there are.
        (10.0, 48_000.0, [0, 72_000, 144_000, 216_000]),
        (10.0, 192_000.0, [0, 288_000, 576_000, 864_000]),
        (400.0, 48_000.0, [0, 1800, 3600, 5400]),
        // 1653.75 samples per step.
        (400.0, 44_100.0, [0, 1654, 3308, 4961]),
        (125.0, 44_100.0, [0, 5_292, 10_584, 15_876]),
        // 5142.857… samples per step: each start is rounded on its own.
        (140.0, 48_000.0, [0, 5_143, 10_286, 15_429]),
        (240.0, 96_000.0, [0, 6_000, 12_000, 18_000]),
    ] {
        let mut rig = Rig::new(sample_rate);
        rig.steps(&[0, 1, 2, 3])
            .act(SetTempo(bpm))
            .act(Play)
            .render(expected[3] as usize + 1);
        assert_eq!(rig.hit_frames(), expected, "{bpm} BPM at {sample_rate} Hz");
    }
}

#[test]
fn timing_does_not_drift_over_minutes() {
    // At 140 BPM, 1400 steps last exactly 150 s.
    let mut rig = Rig::with_block(48_000.0, 4096);
    rig.steps(&[8])
        .act(SetTempo(140.0))
        .act(Play)
        .render(7_200_001);
    assert_eq!(rig.hits.last().unwrap().frame, 7_200_000);
}

#[test]
fn a_tempo_change_mid_step_keeps_the_place_within_the_step() {
    // Halfway through a 6000-sample step the tempo doubles, so the other half
    // takes 1500 samples and later steps 3000.
    let mut rig = Rig::with_block(48_000.0, 1000);
    rig.steps(&[0, 1, 2])
        .act(Play)
        .render(3000)
        .act(SetTempo(240.0))
        .render(6000);
    assert_eq!(rig.hit_frames(), [0, 4500, 7500]);
}

#[test]
fn sweeping_the_tempo_never_loses_or_repeats_a_step() {
    let mut rig = Rig::with_block(44_100.0, 64);
    rig.steps(&(0..16).collect::<Vec<_>>()).act(Play);
    for i in 0..4000 {
        rig.act(SetTempo(if i % 7 < 3 { 10.0 } else { 399.7 }))
            .render(64);
    }
    assert!(rig.hits.len() > 30);
    for (i, hit) in rig.hits.iter().enumerate() {
        assert_eq!(hit.step, Some(i % 16));
    }
}

#[test]
fn tempo_stays_between_10_and_400_bpm() {
    for (asked, step_frames) in [(1.0, 72_000), (1000.0, 1_800)] {
        let mut rig = Rig::new(48_000.0);
        rig.steps(&[0, 1])
            .act(SetTempo(asked))
            .act(SetTempo(f64::NAN))
            .act(Play)
            .render(72_001);
        assert_eq!(rig.hits[1].frame, step_frames);
        assert_eq!(
            rig.controller.state().project.tempo,
            asked.clamp(10.0, 400.0)
        );
    }
}

#[test]
fn stopping_silences_the_sequence_and_playing_again_starts_from_step_1() {
    let mut rig = Rig::with_block(48_000.0, 500);
    rig.steps(&[0, 2])
        .act(Play)
        .render(7000)
        .act(Stop)
        .render(20_000)
        .act(Play)
        .render(12_001);
    assert_eq!(rig.hit_frames(), [0, 27_000, 39_000]);
    assert_eq!(
        rig.hits.iter().map(|h| h.step).collect::<Vec<_>>(),
        [Some(0), Some(0), Some(2)]
    );
}

#[test]
fn steps_can_be_changed_while_playing() {
    let mut rig = Rig::with_block(48_000.0, 500);
    rig.steps(&[0, 2]).act(Play).render(3000);
    rig.steps(&[1, 2]); // step 1 on, step 2 off
    rig.render(93_001);
    assert_eq!(rig.hit_frames(), [0, 6000, 96_000]);
}

#[test]
fn the_playhead_follows_what_is_heard_rather_than_what_is_rendered() {
    let mut rig = Rig::with_block(48_000.0, 500);
    assert_eq!(rig.controller.state().playheads, None);
    rig.act(Play);
    // Render well ahead, as an audio device with latency does.
    let (mut left, mut right) = (vec![0.0; 20_000], vec![0.0; 20_000]);
    rig.renderer.render(&mut left, &mut right);
    for (heard, playhead) in [(0, 0), (5_999, 0), (6_000, 1), (12_500, 2)] {
        rig.controller.update(heard);
        assert_eq!(
            rig.controller.state().playheads,
            Some([playhead; 8]),
            "at frame {heard}"
        );
    }
    rig.act(Stop);
    assert!(!rig.controller.state().playing);
    assert_eq!(rig.controller.state().playheads, None);
}

#[test]
fn slowing_down_exactly_when_a_step_is_due_does_not_skip_it() {
    // At 240 BPM and 44.1 kHz step 3 is due at 5512.5, so it starts at 5513.
    let mut rig = Rig::with_block(44_100.0, 5513);
    rig.steps(&[2]).act(SetTempo(240.0)).act(Play).render(5513);
    assert!(rig.hits.is_empty());
    rig.act(SetTempo(40.0)).render(10);
    assert_eq!(rig.hit_frames(), [5513]);
}

#[test]
fn the_playhead_forgets_the_previous_run_when_restarted() {
    let mut rig = Rig::new(48_000.0);
    rig.act(Play);
    let (mut left, mut right) = (vec![0.0; 20_000], vec![0.0; 20_000]);
    rig.renderer.render(&mut left, &mut right);
    rig.act(Stop).act(Play);
    rig.controller.update(20_000);
    assert_eq!(rig.controller.state().playheads, None);
}
