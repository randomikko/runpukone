//! The two hi-hats are one pair of cymbals: only one of them can sound.

mod common;
use common::*;
use runpukone_core::Action::*;

fn peak(audio: &[f64]) -> f64 {
    audio.iter().fold(0.0, |peak, s| s.abs().max(peak))
}

#[test]
fn only_the_closed_hi_hat_sounds_when_both_fall_on_the_same_step() {
    let mut both = Rig::new(48_000.0);
    both.track_steps(OPEN_HAT, &[0, 4])
        .track_steps(CLOSED_HAT, &[4])
        .act(Play)
        .render(48_000);
    let hits: Vec<_> = both.hits.iter().map(|h| (h.frame, h.track)).collect();
    assert_eq!(hits, [(0, OPEN_HAT), (24_000, CLOSED_HAT)]);
}

#[test]
fn a_closed_hi_hat_cuts_off_a_ringing_open_one_without_a_click() {
    let render = |open: bool| {
        let mut rig = Rig::with_block(48_000.0, 480);
        if open {
            rig.act(PlayVoice { track: OPEN_HAT });
        }
        rig.render(4800)
            .act(PlayVoice { track: CLOSED_HAT })
            .render(24_000);
        rig.left
    };
    // What the open hi-hat adds to the sound of the closed one alone.
    let (with, without) = (render(true), render(false));
    let open: Vec<f64> = with.iter().zip(&without).map(|(a, b)| a - b).collect();

    let ringing = peak(&open[4320..4800]);
    assert!(ringing > 0.02);
    // It is faded over a moment rather than chopped, which would click...
    assert!(peak(&open[4800..4824]) > 0.5 * ringing);
    // ...and is gone within 20 ms.
    assert!(peak(&open[5760..]) < 0.001 * ringing);
}

#[test]
fn an_open_hi_hat_rings_freely_after_a_closed_one() {
    let mut rig = Rig::with_block(48_000.0, 480);
    rig.act(PlayVoice { track: CLOSED_HAT })
        .render(480)
        .act(PlayVoice { track: OPEN_HAT })
        .render(9600);
    assert!(peak(&rig.left[7200..9600]) > 0.02);
}
