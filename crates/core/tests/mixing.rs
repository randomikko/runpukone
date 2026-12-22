//! Level, pan, mute and solo.

mod common;
use common::*;
use runpukone_core::Action::*;
use runpukone_core::Knob;

fn peak(audio: &[f64]) -> f64 {
    audio.iter().fold(0.0, |peak, s| s.abs().max(peak))
}

fn energy(audio: &[f64]) -> f64 {
    audio.iter().map(|s| s * s).sum()
}

fn set(track: usize, knob: Knob, value: f64) -> runpukone_core::Action {
    SetKnob { track, knob, value }
}

/// One second of a voice struck once, after some actions.
fn strike_after(track: usize, actions: &[runpukone_core::Action]) -> Rig {
    let mut rig = Rig::new(48_000.0);
    for &action in actions {
        rig.act(action);
    }
    rig.act(PlayVoice { track }).render(48_000);
    rig
}

#[test]
fn level_goes_from_silence_through_the_normal_level_to_twice_as_loud() {
    for track in 0..8 {
        // Soft hits, so that not even the loudest reaches the limiter.
        let peak_at = |level| {
            let mut rig = Rig::new(48_000.0);
            rig.track_steps(track, &[0])
                .act(SetVelocity {
                    track,
                    step: 0,
                    velocity: 60,
                })
                .act(set(track, Knob::Level, level))
                .act(Play)
                .render(48_000);
            peak(&rig.left)
        };
        let normal = peak_at(Knob::Level.default());
        assert!(normal > 0.0, "track {track}");
        assert_eq!(peak_at(0.0), 0.0, "track {track}");
        assert!((peak_at(25.0) / normal - 0.5).abs() < 1e-9);
        assert!((peak_at(100.0) / normal - 2.0).abs() < 1e-9);
    }
}

#[test]
fn pan_places_a_track_between_left_and_right_without_changing_its_loudness() {
    let centred = strike_after(SNARE, &[]);
    assert!(centred.left == centred.right);
    let total = |rig: &Rig| energy(&rig.left) + energy(&rig.right);

    let left = strike_after(SNARE, &[set(SNARE, Knob::Pan, -100.0)]);
    assert_eq!(peak(&left.right), 0.0);
    let right = strike_after(SNARE, &[set(SNARE, Knob::Pan, 100.0)]);
    assert_eq!(peak(&right.left), 0.0);
    let halfway = strike_after(SNARE, &[set(SNARE, Knob::Pan, 50.0)]);
    assert!(energy(&halfway.right) > 2.0 * energy(&halfway.left));
    assert!(energy(&halfway.left) > 0.0);

    for rig in [left, right, halfway] {
        assert!((total(&rig) / total(&centred) - 1.0).abs() < 1e-9);
    }
}

/// Which tracks are heard when each is played by hand after some actions.
fn heard_after(actions: &[runpukone_core::Action]) -> Vec<usize> {
    (0..8)
        .filter(|&track| peak(&strike_after(track, actions).left) > 0.0)
        .collect()
}

#[test]
fn any_number_of_tracks_can_be_muted() {
    let mute = |track| ToggleMute { track };
    assert_eq!(heard_after(&[mute(KICK), mute(TOM)]), [1, 2, 3, 4, 6, 7]);
    let all: Vec<_> = (0..8).map(mute).collect();
    assert!(heard_after(&all).is_empty());
    assert_eq!(heard_after(&[mute(KICK), mute(KICK)]).len(), 8);
}

#[test]
fn only_soloed_tracks_are_heard_once_any_are_soloed() {
    let solo = |track| ToggleSolo { track };
    assert_eq!(heard_after(&[solo(CLAP)]), [CLAP]);
    assert_eq!(heard_after(&[solo(CLAP), solo(COWBELL)]), [CLAP, COWBELL]);
    assert_eq!(heard_after(&[solo(CLAP), solo(CLAP)]).len(), 8);
    // Mute wins when a track has both.
    let mute = ToggleMute { track: CLAP };
    assert_eq!(heard_after(&[solo(CLAP), solo(COWBELL), mute]), [COWBELL]);
}

#[test]
fn turning_level_or_pan_or_muting_while_a_voice_rings_does_not_click() {
    // A kick, with a change 50 ms in while it is still loud. What the change
    // adds to the sound must not jump.
    let render = |change: Option<runpukone_core::Action>| {
        let mut rig = Rig::with_block(48_000.0, 480);
        rig.act(PlayVoice { track: KICK }).render(2400);
        if let Some(change) = change {
            rig.act(change);
        }
        rig.render(2400);
        rig
    };
    let plain = render(None);
    for change in [
        set(KICK, Knob::Level, 0.0),
        set(KICK, Knob::Level, 100.0),
        set(KICK, Knob::Pan, -100.0),
        set(KICK, Knob::Pan, 100.0),
        ToggleMute { track: KICK },
        ToggleSolo { track: SNARE },
    ] {
        let changed = render(Some(change));
        for (with, without) in [(&changed.left, &plain.left), (&changed.right, &plain.right)] {
            let difference: Vec<f64> = with.iter().zip(without).map(|(a, b)| a - b).collect();
            // It takes effect...
            assert!(peak(&difference[2400..]) > 0.05, "{change:?}");
            // ...but gradually.
            let jump = difference
                .windows(2)
                .fold(0.0, |jump, w| (w[1] - w[0]).abs().max(jump));
            assert!(jump < 0.005, "{change:?} jumps by {jump}");
        }
    }
    // A muted voice falls completely silent.
    let muted = render(Some(ToggleMute { track: KICK }));
    assert_eq!(peak(&muted.left[3400..]), 0.0);
}

#[test]
fn a_track_unmuted_while_its_voice_rings_comes_back_in() {
    let mut rig = Rig::with_block(48_000.0, 480);
    rig.act(ToggleMute { track: OPEN_HAT })
        .act(PlayVoice { track: OPEN_HAT })
        .render(4800)
        .act(ToggleMute { track: OPEN_HAT })
        .render(4800);
    assert_eq!(peak(&rig.left[..4800]), 0.0);
    assert!(peak(&rig.left[4800..]) > 0.02);
}

#[test]
fn a_silenced_closed_hi_hat_leaves_the_open_one_alone() {
    // Both on the same step, and a closed one while the open one rings.
    let render = |closed: &[usize], silence: Option<runpukone_core::Action>| {
        let mut rig = Rig::new(48_000.0);
        rig.track_steps(OPEN_HAT, &[0, 4])
            .track_steps(CLOSED_HAT, closed);
        if let Some(action) = silence {
            rig.act(action);
        }
        rig.act(Play).render(48_000);
        rig.left
    };
    let open_alone = render(&[], None);
    let mute = ToggleMute { track: CLOSED_HAT };
    let solo = ToggleSolo { track: OPEN_HAT };
    assert!(render(&[1, 4], None) != open_alone);
    assert!(render(&[1, 4], Some(mute)) == open_alone);
    assert!(render(&[1, 4], Some(solo)) == open_alone);
}

#[test]
fn velocity_and_level_work_together() {
    // One second of a step at a velocity, with the kick's level knob turned.
    let render = |velocity: u8, level: f64| {
        let mut rig = Rig::new(48_000.0);
        rig.steps(&[0])
            .act(SetVelocity {
                track: KICK,
                step: 0,
                velocity,
            })
            .act(set(KICK, Knob::Level, level))
            .act(Play)
            .render(48_000);
        rig.left
    };
    let is_louder_by = |ratio: f64, a: &[f64], b: &[f64]| {
        a.iter().zip(b).all(|(a, b)| (a - ratio * b).abs() < 1e-12)
    };
    // Not so hard that the limiter turns it down.
    let (hard, soft) = (render(85, 50.0), render(40, 50.0));
    assert!(peak(&hard) > 2.0 * peak(&soft));
    // The level knob scales hard and soft hits alike...
    assert!(is_louder_by(2.0, &render(85, 100.0), &hard));
    assert!(is_louder_by(2.0, &render(40, 100.0), &soft));
    assert!(is_louder_by(0.5, &render(40, 25.0), &soft));
    assert_eq!(peak(&render(85, 0.0)), 0.0);

    // ...also when it is turned while a soft hit rings.
    let mut turned = Rig::with_block(48_000.0, 480);
    turned
        .steps(&[0])
        .act(SetVelocity {
            track: KICK,
            step: 0,
            velocity: 40,
        })
        .act(Play)
        .render(1920)
        .act(set(KICK, Knob::Level, 100.0))
        .render(4000);
    assert!(is_louder_by(1.0, &turned.left[..1920], &soft[..1920]));
    assert!(is_louder_by(2.0, &turned.left[2900..], &soft[2900..5920]));
}
