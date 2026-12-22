//! Moving the sound to an output with another sample rate.

mod common;
use common::Rig;
use runpukone_core::Action::*;
use runpukone_core::{Delay, Knob, NoteLength, Reverb, Sends};

#[test]
fn the_beat_carries_on_in_tempo_from_the_middle_of_a_step() {
    // At 120 BPM a step lasts 6000 samples at 48 kHz and 12 000 at 96 kHz.
    // The switch comes halfway through step 2, which has 6000 left to run.
    let mut rig = Rig::with_block(48_000.0, 1000);
    rig.steps(&[0, 1, 2, 3]).act(Play).render(9000);
    rig.renderer.set_sample_rate(96_000.0);
    rig.render(18_001);
    assert_eq!(rig.hit_frames(), [0, 6000, 15_000, 27_000]);
}

#[test]
fn every_voice_sounds_the_same_as_if_the_core_had_started_at_the_new_rate() {
    for track in 0..8 {
        let mut moved = Rig::new(48_000.0);
        moved.track_steps(track, &[0]).render(1000);
        moved.renderer.set_sample_rate(44_100.0);
        moved.act(Play).render(20_000);

        let mut native = Rig::new(44_100.0);
        native.track_steps(track, &[0]).act(Play).render(20_000);

        assert!(moved.left[1000..] == native.left[..], "track {track}");
    }
}

#[test]
fn moving_to_an_output_with_the_same_sample_rate_changes_nothing() {
    let play = |rig: &mut Rig| {
        rig.steps(&[0, 1]).act(Play).render(7000);
    };
    let mut moved = Rig::new(48_000.0);
    play(&mut moved);
    moved.renderer.set_sample_rate(48_000.0);
    moved.render(20_000);

    let mut stayed = Rig::new(48_000.0);
    play(&mut stayed);
    stayed.render(20_000);

    assert!(moved.left == stayed.left);
    assert_eq!(moved.hits, stayed.hits);
}

#[test]
fn the_project_and_playback_state_survive_a_move() {
    let mut rig = Rig::with_block(48_000.0, 1000);
    rig.steps(&[0, 3])
        .act(SetTempo(240.0))
        .act(Play)
        .render(4000);
    let before = rig.controller.state().clone();
    assert_eq!((before.playing, before.playheads), (true, Some([1; 8])));

    rig.renderer.set_sample_rate(96_000.0);
    rig.render(1);
    assert_eq!(*rig.controller.state(), before);

    // And when stopped: the next run has the same steps and tempo, with 6000
    // samples to a step at 240 BPM and 96 kHz.
    rig.act(Stop).render(999);
    rig.renderer.set_sample_rate(48_000.0);
    rig.renderer.set_sample_rate(96_000.0);
    rig.hits.clear();
    rig.act(Play).render(18_001);
    assert_eq!(rig.hit_frames(), [5000, 23_000]);
}

#[test]
fn knobs_mutes_and_solos_survive_a_move() {
    // Every knob is turned away from its default, on a kit that has been moved
    // twice and on one that started at the final rate.
    let set_up = |rig: &mut Rig| {
        for track in 0..8 {
            for &knob in Knob::of(track) {
                let value = (knob.default() + *knob.range().end()) / 2.0;
                rig.act(SetKnob { track, knob, value });
            }
            if track != 1 {
                rig.act(ToggleSolo { track });
            }
        }
        rig.act(ToggleMute { track: 2 });
    };
    for track in 0..8 {
        let mut moved = Rig::new(48_000.0);
        set_up(&mut moved);
        moved.render(1000);
        let before = moved.controller.state().clone();
        moved.renderer.set_sample_rate(96_000.0);
        moved.renderer.set_sample_rate(44_100.0);
        moved.act(PlayVoice { track }).render(20_000);
        assert_eq!(*moved.controller.state(), before);

        let mut native = Rig::new(44_100.0);
        set_up(&mut native);
        native.act(PlayVoice { track }).render(20_000);

        assert!(moved.left[1000..] == native.left[..], "track {track}");
        assert!(moved.right[1000..] == native.right[..], "track {track}");
        let silent = native.left.iter().all(|&s| s == 0.0);
        assert_eq!(silent, track == 1 || track == 2, "track {track}");
    }
}

#[test]
fn effects_settings_survive_a_move() {
    // At 90 BPM, so that the tempo has to survive as well.
    let set_up = |rig: &mut Rig| {
        rig.act(SetTempo(90.0));
        for track in 0..8 {
            let sends = Sends {
                reverb: 10.0 * track as f64,
                delay: 80.0 - 10.0 * track as f64,
            };
            rig.act(SetSends { track, sends });
        }
        rig.act(SetReverb(Reverb {
            decay: 70.0,
            tone: 30.0,
        }))
        .act(SetDelay(Delay {
            time: NoteLength::Eighth,
            feedback: 60.0,
            tone: 70.0,
        }));
    };
    let play_all = |rig: &mut Rig| {
        for track in 0..8 {
            rig.act(PlayVoice { track });
        }
        rig.render(100_000);
    };
    let mut moved = Rig::new(48_000.0);
    set_up(&mut moved);
    // What rings at the time of the move is cut off, the effects included.
    play_all(&mut moved);
    let before = moved.controller.state().clone();
    moved.renderer.set_sample_rate(192_000.0);
    moved.render(1000);
    assert!(moved.left[100_000..].iter().all(|&s| s == 0.0));
    play_all(&mut moved);
    moved.renderer.set_sample_rate(44_100.0);
    play_all(&mut moved);
    assert_eq!(*moved.controller.state(), before);

    let mut native = Rig::new(44_100.0);
    set_up(&mut native);
    play_all(&mut native);
    assert!(moved.left[201_000..] == native.left[..]);
    assert!(moved.right[201_000..] == native.right[..]);
}

#[test]
fn velocity_track_length_and_swing_survive_a_move() {
    for playing in [false, true] {
        let mut rig = Rig::with_block(48_000.0, 1000);
        rig.steps(&[0, 1])
            .act(SetVelocity {
                track: 0,
                step: 1,
                velocity: 33,
            })
            .act(SetTrackLength {
                track: 0,
                length: 2,
            })
            .act(SetSwing(75.0));
        if playing {
            rig.act(Play);
        }
        rig.render(1000);
        let before = rig.controller.state().clone();
        rig.renderer.set_sample_rate(96_000.0);
        rig.render(1000);
        assert_eq!(*rig.controller.state(), before);

        rig.hits.clear();
        rig.act(Play).render(42_001);
        let hits: Vec<_> = rig.hits.iter().map(|h| (h.frame, h.velocity)).collect();
        assert_eq!(
            hits,
            [(2000, 100), (20_000, 33), (26_000, 100), (44_000, 33)]
        );
    }
}

#[test]
fn a_project_loaded_all_at_once_survives_a_move() {
    let mut moved = Rig::new(48_000.0);
    moved.controller.load_demo();
    moved.render(1000);
    let before = moved.controller.state().clone();
    moved.renderer.set_sample_rate(44_100.0);
    moved.act(Play).render(100_000);

    let mut native = Rig::new(44_100.0);
    native.controller.load_demo();
    native.act(Play).render(100_000);

    assert_eq!(moved.controller.state().project, before.project);
    assert!(moved.left[1000..] == native.left[..]);
    assert!(moved.right[1000..] == native.right[..]);
}

#[test]
fn undone_and_redone_edits_survive_a_move() {
    let mut rig = Rig::with_block(48_000.0, 1000);
    rig.steps(&[0, 1])
        .act(SetTempo(240.0))
        .act(SetTrackLength {
            track: 0,
            length: 2,
        })
        .act(SetTempo(60.0))
        .act(ToggleMute { track: 0 });
    rig.act(Undo).act(Undo).act(Undo).act(Redo).render(1000);
    let before = rig.controller.state().clone();
    rig.renderer.set_sample_rate(96_000.0);
    rig.act(Play).render(12_001);
    assert_eq!(rig.controller.state().project, before.project);
    // At 240 BPM and 96 kHz a step lasts 6000 samples.
    assert_eq!(rig.hit_frames(), [1000, 7000, 13_000]);

    // And the history itself is still there.
    rig.act(Redo).render(24_000);
    rig.act(Undo).act(Undo);
    assert_eq!(rig.controller.state().project.tempo, 240.0);
    assert_eq!(rig.controller.state().project.pattern.tracks[0].length, 16);
}
