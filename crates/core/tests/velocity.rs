//! How hard each step is struck.

mod common;
use common::*;
use runpukone_core::Action::*;

fn peak(audio: &[f64]) -> f64 {
    audio.iter().fold(0.0, |peak, s| s.abs().max(peak))
}

#[test]
fn a_step_with_a_higher_velocity_is_louder_on_every_track() {
    for track in 0..8 {
        let mut rig = Rig::new(48_000.0);
        rig.track_steps(track, &[0, 8]);
        for (step, velocity) in [(0, 40), (8, 120)] {
            rig.act(SetVelocity {
                track,
                step,
                velocity,
            });
        }
        rig.act(Play).render(96_000);
        let (soft, loud) = (peak(&rig.left[..4800]), peak(&rig.left[48_000..52_800]));
        assert!(soft > 0.0, "track {track}");
        assert!(loud > 2.0 * soft, "track {track}: {soft} then {loud}");
        let velocities: Vec<_> = rig.hits.iter().map(|h| h.velocity).collect();
        assert_eq!(velocities, [40, 120]);
    }
}

/// Sets the velocity of a step on the kick track.
fn velocity(step: usize, velocity: u8) -> runpukone_core::Action {
    SetVelocity {
        track: KICK,
        step,
        velocity,
    }
}

#[test]
fn a_new_step_is_struck_like_a_voice_played_by_hand() {
    let mut programmed = Rig::new(48_000.0);
    programmed.steps(&[0]).act(Play).render(24_000);
    let mut by_hand = Rig::new(48_000.0);
    by_hand.act(PlayVoice { track: KICK }).render(24_000);
    assert!(programmed.left == by_hand.left);
    assert_eq!(programmed.hits[0].velocity, 100);
    assert_eq!(by_hand.hits[0].velocity, 100);
}

#[test]
fn velocity_stays_between_1_and_127() {
    let mut rig = Rig::new(48_000.0);
    rig.steps(&[0, 1])
        .act(velocity(0, 0))
        .act(velocity(1, 255))
        .act(Play)
        .render(12_000);
    let velocities: Vec<_> = rig.hits.iter().map(|h| h.velocity).collect();
    assert_eq!(velocities, [1, 127]);
    let steps = rig.controller.state().project.pattern.tracks[KICK].steps;
    assert_eq!((steps[0].velocity, steps[1].velocity), (1, 127));
}

#[test]
fn velocity_can_be_changed_while_playing() {
    let mut rig = Rig::with_block(48_000.0, 1000);
    rig.steps(&[0, 1])
        .act(Play)
        .render(3000)
        .act(velocity(1, 30))
        .render(6000);
    let velocities: Vec<_> = rig.hits.iter().map(|h| h.velocity).collect();
    assert_eq!(velocities, [100, 30]);
}

#[test]
fn a_step_keeps_its_velocity_while_it_is_off() {
    let mut rig = Rig::with_block(48_000.0, 1000);
    rig.steps(&[0]).act(velocity(0, 30)).steps(&[0]);
    rig.act(Play).render(1000);
    assert_eq!(rig.hits, [], "setting a velocity doesn't turn a step on");
    rig.steps(&[0]).act(Play).render(1000);
    assert_eq!(rig.hits[0].velocity, 30);
}

#[test]
fn a_quiet_hit_that_interrupts_a_loud_one_does_not_click() {
    let render = |loud: bool| {
        let mut rig = Rig::new(48_000.0);
        rig.steps(if loud { &[0, 1] } else { &[1] })
            .act(velocity(0, 127))
            .act(velocity(1, 1))
            .act(SetTempo(240.0))
            .act(Play)
            .render(6000);
        rig.left
    };
    // What the loud kick leaves behind once the quiet one starts, at 3000.
    let (with, without) = (render(true), render(false));
    let ringing: Vec<f64> = with.iter().zip(&without).map(|(a, b)| a - b).collect();
    let jump = ringing[2900..]
        .windows(2)
        .fold(0.0, |jump, w| (w[1] - w[0]).abs().max(jump));
    assert!(peak(&ringing[2900..3000]) > 0.1);
    assert!(jump < 0.03, "jumps by {jump}");
}
