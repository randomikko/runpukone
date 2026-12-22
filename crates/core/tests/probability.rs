//! Probability: how often a step plays when it comes up.
//!
//! At 120 BPM and 48 kHz a step lasts 6000 samples and a bar 96 000.

mod common;
use common::*;
use runpukone_core::Action::{self, *};
use runpukone_core::new_core;

fn probability(track: usize, step: usize, probability: u8) -> Action {
    SetProbability {
        track,
        step,
        probability,
    }
}

/// Every step of the kick track on with this probability, at 8 kHz, where a
/// step lasts 1000 samples.
fn kicks(seed: u64, percent: u8) -> Rig {
    let mut rig = Rig::with_seed(8000.0, 1000, seed);
    for step in 0..16 {
        rig.steps(&[step]).act(probability(KICK, step, percent));
    }
    rig
}

/// How many of 10 000 steps play.
fn played_of_10_000(seed: u64, percent: u8) -> usize {
    let mut rig = kicks(seed, percent);
    rig.act(Play).render(10_000_000);
    rig.hits.len()
}

#[test]
fn a_step_at_0_percent_never_plays_and_one_at_100_always_does() {
    for seed in [0, 1, u64::MAX] {
        assert_eq!(played_of_10_000(seed, 0), 0);
        assert_eq!(played_of_10_000(seed, 100), 10_000);
    }
}

#[test]
fn in_between_a_step_plays_about_as_often_as_its_probability_says() {
    for percent in [1, 25, 50, 75, 99] {
        let played = played_of_10_000(1, percent) as i64;
        let off = (played - i64::from(percent) * 100).abs();
        // Four standard deviations at most.
        assert!(off < 200, "{played} of 10 000 at {percent}%");
        assert!(played > 0 && played < 10_000, "{played} at {percent}%");
    }
}

#[test]
fn the_seed_decides_which_steps_play() {
    let play = |seed| {
        let mut rig = kicks(seed, 50);
        rig.act(Play).render(100_000);
        rig.hit_frames()
    };
    assert_eq!(play(1), play(1));
    assert_ne!(play(1), play(2));
}

#[test]
fn every_core_and_every_run_is_random_in_its_own_way() {
    // 200 steps, so two runs are alike once in 2 to the power of 200.
    let mut runs = Vec::new();
    for _ in 0..2 {
        let mut rig = kicks(1, 50);
        let project = rig.controller.state().project.clone();
        (rig.controller, rig.renderer) = new_core(8000.0);
        for step in 0..16 {
            rig.steps(&[step]).act(probability(KICK, step, 50));
        }
        assert_eq!(rig.controller.state().project, project);
        for _ in 0..2 {
            let start = rig.left.len() as u64;
            rig.act(Play).render(200_000);
            let hits = std::mem::take(&mut rig.hits);
            runs.push(hits.iter().map(|h| h.frame - start).collect::<Vec<_>>());
        }
    }
    for (i, run) in runs.iter().enumerate() {
        assert!(!runs[..i].contains(run), "run {i}");
    }
}

#[test]
fn steps_and_tracks_are_decided_apart_from_each_other() {
    let mut rig = Rig::with_seed(8000.0, 1000, 1);
    for track in [KICK, SNARE] {
        for step in [0, 1] {
            rig.track_steps(track, &[step]);
            rig.act(probability(track, step, 50));
        }
    }
    // 200 bars.
    rig.act(Play).render(3_200_000);
    // How often each mix of the four plays, which is about 200 / 16 times.
    let mut mixes = [0; 16];
    for bar in 0..200 {
        let mut mix = 0;
        for hit in rig.hits.iter().filter(|h| h.frame / 16_000 == bar) {
            mix |= 1 << (2 * hit.track + hit.step.unwrap());
        }
        mixes[mix] += 1;
    }
    assert!(mixes.iter().all(|&count| count > 0), "{mixes:?}");
}

#[test]
fn one_decision_covers_every_hit_of_a_ratchet() {
    let mut rig = kicks(1, 50);
    for step in 0..16 {
        rig.act(SetRatchet {
            track: KICK,
            step,
            ratchet: 4,
        });
    }
    rig.act(Play).render(1_000_000);
    let mut hits = [0; 1000];
    for hit in &rig.hits {
        hits[hit.frame as usize / 1000] += 1;
    }
    assert!(hits.iter().all(|&count| count == 0 || count == 4));
    assert!(hits.contains(&0) && hits.contains(&4));
}

#[test]
fn a_new_probability_waits_for_the_next_time_the_step_comes_up() {
    for (from, to, expected) in [
        (100, 0, vec![0, 1500, 3000, 4500]),
        (0, 100, vec![96_000, 97_500, 99_000, 100_500]),
    ] {
        let mut rig = Rig::with_block(48_000.0, 500);
        rig.steps(&[0]).act(probability(KICK, 0, from));
        rig.act(SetRatchet {
            track: KICK,
            step: 0,
            ratchet: 4,
        });
        rig.act(Play).render(2000).act(probability(KICK, 0, to));
        rig.render(100_000);
        assert_eq!(rig.hit_frames(), expected, "from {from}% to {to}%");
    }
}

#[test]
fn probability_is_100_until_it_is_set_and_never_above() {
    let mut rig = Rig::new(48_000.0);
    let of_step = |rig: &Rig, step: usize| {
        let track = &rig.controller.state().project.pattern.tracks[KICK];
        track.steps[step].probability
    };
    assert_eq!(of_step(&rig, 0), 100);
    rig.act(probability(KICK, 0, 101))
        .act(probability(KICK, 1, 0));
    assert_eq!((of_step(&rig, 0), of_step(&rig, 1)), (100, 0));
}

#[test]
fn a_step_keeps_its_probability_while_it_is_off() {
    let mut rig = Rig::new(48_000.0);
    rig.act(probability(KICK, 0, 0)).act(Play).render(6000);
    rig.steps(&[0]).act(Play).render(6000);
    assert_eq!(rig.hits, []);
    // It is about the step and not about the voice.
    rig.act(PlayVoice { track: KICK }).render(6000);
    assert_eq!(rig.hits.len(), 1);
}

#[test]
fn the_open_hi_hat_sounds_when_probability_keeps_the_closed_one_silent() {
    let mut rig = Rig::with_seed(8000.0, 1000, 1);
    for step in 0..16 {
        rig.track_steps(CLOSED_HAT, &[step])
            .track_steps(OPEN_HAT, &[step])
            .act(probability(CLOSED_HAT, step, 50));
    }
    rig.act(Play).render(1_000_000);
    // One or the other on every step.
    let frames: Vec<_> = (0..1000).map(|step| step * 1000).collect();
    assert_eq!(rig.hit_frames(), frames);
    for track in [CLOSED_HAT, OPEN_HAT] {
        assert!(rig.hits.iter().any(|h| h.track == track));
    }
}
