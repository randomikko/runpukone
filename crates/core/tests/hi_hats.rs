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

/// The hits of a beat with both hi-hats on step 1, each with its ratchet.
fn both_on_step_1(closed: u8, open: u8) -> Rig {
    let mut rig = Rig::with_block(48_000.0, 500);
    for (track, ratchet) in [(CLOSED_HAT, closed), (OPEN_HAT, open)] {
        rig.track_steps(track, &[0]).act(SetRatchet {
            track,
            step: 0,
            ratchet,
        });
    }
    rig
}

fn hits(rig: &Rig) -> Vec<(u64, usize)> {
    rig.hits.iter().map(|h| (h.frame, h.track)).collect()
}

#[test]
fn a_closed_hi_hat_silences_every_hit_of_an_open_one_on_the_same_step() {
    let mut rig = both_on_step_1(1, 4);
    rig.act(Play).render(6000);
    assert_eq!(hits(&rig), [(0, CLOSED_HAT)]);
    let mut rig = both_on_step_1(2, 3);
    rig.act(Play).render(6000);
    assert_eq!(hits(&rig), [(0, CLOSED_HAT), (3000, CLOSED_HAT)]);
}

#[test]
fn only_one_hi_hat_sounds_at_a_time_when_the_closed_one_is_muted_during_a_ratchet() {
    let mut rig = both_on_step_1(4, 4);
    rig.act(Play).render(1000);
    rig.act(ToggleMute { track: CLOSED_HAT }).render(3000);
    rig.act(ToggleMute { track: CLOSED_HAT }).render(2000);
    let open: Vec<_> = rig.hits.iter().filter(|h| h.track == OPEN_HAT).collect();
    // While the closed one is muted, the open one takes over.
    let open: Vec<_> = open.iter().map(|h| h.frame).collect();
    assert_eq!(open, [1500, 3000]);
}
