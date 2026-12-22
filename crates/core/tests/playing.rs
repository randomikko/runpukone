//! Playing the voices by hand.

mod common;
use common::*;
use runpukone_core::Action::*;
use runpukone_core::Hit;
use runpukone_core::Knob;

#[test]
fn a_voice_played_while_stopped_sounds_at_once() {
    let mut rig = Rig::with_block(48_000.0, 500);
    rig.render(1000)
        .act(PlayVoice { track: SNARE })
        .render(1000);
    let hit = Hit {
        frame: 1000,
        track: SNARE,
        step: None,
        velocity: 100,
    };
    assert_eq!(rig.hits, [hit]);
    assert!(rig.left[..1000].iter().all(|&s| s == 0.0));
    assert!(rig.left[1000..1050].iter().any(|s| s.abs() > 0.01));
    assert!(!rig.controller.state().playing);
}

#[test]
fn a_voice_played_during_playback_joins_the_pattern_without_disturbing_it() {
    let mut rig = Rig::with_block(48_000.0, 500);
    rig.steps(&[0, 1, 2])
        .act(Play)
        .render(7000)
        .act(PlayVoice { track: COWBELL })
        .render(6000);
    let hits: Vec<_> = rig.hits.iter().map(|h| (h.frame, h.track)).collect();
    assert_eq!(
        hits,
        [(0, KICK), (6000, KICK), (7000, COWBELL), (12_000, KICK)]
    );
    // Playing along is not programming: the steps stay as they were.
    let cowbell = rig.controller.state().project.pattern.tracks[COWBELL];
    assert!(cowbell.steps.iter().all(|step| !step.on));
}

/// The biggest jump between two neighbouring samples.
fn biggest_jump(audio: &[f64]) -> f64 {
    audio
        .windows(2)
        .fold(0.0, |jump, w| (w[1] - w[0]).abs().max(jump))
}

#[test]
fn playing_a_voice_on_or_just_before_its_own_step_does_not_click() {
    // Step 2 falls on frame 6000, while the kick of step 1 may still ring.
    let render = |steps: &[usize], early: usize| {
        let mut rig = Rig::with_block(48_000.0, 10);
        // Quiet enough that two at once don't reach the limiter.
        let (track, knob, value) = (KICK, Knob::Level, 25.0);
        rig.steps(steps)
            .act(SetKnob { track, knob, value })
            .act(Play)
            .render(6000 - early)
            .act(PlayVoice { track: KICK })
            .render(6000);
        rig.left
    };
    for early in [0, 20, 50, 100, 200, 400] {
        // What the ringing kick adds to the two that interrupt it.
        let (with, without) = (render(&[0, 1], early), render(&[1], early));
        let ringing: Vec<f64> = with.iter().zip(&without).map(|(a, b)| a - b).collect();
        let ringing = &ringing[5000..];
        assert!(ringing[0].abs() > 0.0);
        assert!(
            biggest_jump(ringing) < 0.01,
            "{early} frames early: jumps by {}",
            biggest_jump(ringing)
        );
    }
}

#[test]
fn a_voice_played_exactly_on_its_own_step_sounds_once() {
    let render = |by_hand: bool| {
        let mut rig = Rig::new(48_000.0);
        rig.steps(&[0]).act(Play);
        if by_hand {
            rig.act(PlayVoice { track: KICK });
        }
        rig.render(9600);
        rig.left
    };
    assert!(render(true) == render(false));
}
