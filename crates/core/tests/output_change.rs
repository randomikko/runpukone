//! Moving the sound to an output with another sample rate.

mod common;
use common::Rig;
use runpukone_core::Action::*;
use runpukone_core::{Autosave, Delay, Knob, LIMITER_CEILING, NoteLength, Reverb, Sends};
use std::time::Duration;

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
    assert_eq!(rig.controller.state().shown_pattern().tracks[0].length, 16);
}

#[test]
fn drive_survives_a_move() {
    let mut moved = Rig::new(48_000.0);
    moved.all_steps().act(SetDrive(70.0)).render(1000);
    moved.renderer.set_sample_rate(96_000.0);
    moved.renderer.set_sample_rate(44_100.0);
    moved.act(Play).render(50_000);
    assert_eq!(moved.controller.state().project.effects.drive, 70.0);

    let mut native = Rig::new(44_100.0);
    native.all_steps().act(SetDrive(70.0));
    native.act(Play).render(50_000);
    assert!(moved.left[1000..] == native.left[..]);
}

#[test]
fn a_loud_beat_stays_below_the_ceiling_through_a_move() {
    for drive in [0.0, 100.0] {
        let mut rig = Rig::new(48_000.0);
        rig.all_steps().act(SetDrive(drive));
        for track in 0..8 {
            let (knob, value) = (Knob::Level, 100.0);
            rig.act(SetKnob { track, knob, value });
        }
        rig.act(Play);
        for sample_rate in [44_100.0, 192_000.0, 8_000.0, 48_000.0] {
            // In the middle of a loud moment.
            rig.render(6100);
            rig.renderer.set_sample_rate(sample_rate);
        }
        rig.render(20_000);
        assert!(rig.left.iter().all(|s| s.abs() <= LIMITER_CEILING));
    }
}

#[test]
fn recording_carries_on_across_a_move() {
    // Step 2 starts on frame 6000 at 48 kHz. At the move 1000 frames before it
    // are left, which become 2000, so it starts on 7000 instead, and step 3 on
    // 19 000. The hit before the move snaps forward to step 2.
    let mut rig = Rig::with_block(48_000.0, 100);
    rig.act(ToggleRecording).act(Play).render(5000);
    rig.act(PlayVoice { track: 1 });
    rig.renderer.set_sample_rate(96_000.0);
    rig.render(7900);
    assert!(rig.controller.state().recording);
    // Now 5900 after step 2, and then 6100 after it.
    rig.act(PlayVoice { track: 2 }).render(200);
    rig.act(PlayVoice { track: 5 }).render(200_000);
    let steps_on = |track: usize| {
        let steps = rig.controller.state().shown_pattern().tracks[track].steps;
        (0..16).filter(|&s| steps[s].on).collect::<Vec<_>>()
    };
    assert_eq!([steps_on(1), steps_on(2), steps_on(5)], [[1], [1], [2]]);
    let hits: Vec<_> = rig.hits.iter().map(|h| (h.frame, h.track)).collect();
    let expected = [
        (5000, 1),
        (12_900, 2),
        (13_100, 5),
        // The next pass, 192 000 frames later.
        (199_000, 1),
        (199_000, 2),
        (211_000, 5),
    ];
    assert_eq!(hits, expected);
}

#[test]
fn probability_and_ratchet_survive_a_move() {
    let play = |at_96_khz_from: usize| {
        let mut rig = Rig::with_block(48_000.0, 500);
        for step in 0..16 {
            rig.steps(&[step])
                .act(SetProbability {
                    track: 0,
                    step,
                    probability: 50,
                })
                .act(SetRatchet {
                    track: 0,
                    step,
                    ratchet: 3,
                });
        }
        rig.render(at_96_khz_from);
        let before = rig.controller.state().clone();
        rig.renderer.set_sample_rate(96_000.0);
        rig.render(1000);
        assert_eq!(*rig.controller.state(), before);
        rig.hits.clear();
        // 100 steps of 12 000 frames each.
        let start = rig.left.len() as u64;
        rig.act(Play).render(1_200_000);
        let hits = rig.hits.iter().map(|h| h.frame - start);
        hits.collect::<Vec<_>>()
    };
    let hits = play(1000);
    // The random numbers carry on as they would have too.
    assert_eq!(hits, play(0));
    assert!(hits.len() > 90 && hits.len() < 210);
    for ratchet in hits.chunks(3) {
        assert_eq!(ratchet[0] % 12_000, 0);
        assert_eq!(ratchet[1..], [ratchet[0] + 4000, ratchet[0] + 8000]);
    }
}

#[test]
fn patterns_and_the_queued_one_survive_a_move() {
    let mut rig = Rig::with_block(48_000.0, 1000);
    let track = 0;
    // Pattern 2 plays from bar 2 on, with a track of 7 steps. Halfway through
    // that bar the output changes with pattern 3 queued.
    rig.steps(&[0]).act(ChoosePattern(1)).steps(&[1]);
    rig.act(SetTrackLength { track, length: 7 });
    rig.act(ChoosePattern(2)).steps(&[2, 15]);
    rig.act(ChoosePattern(0)).act(Play).render(1000);
    rig.act(ChoosePattern(1)).render(143_000);
    rig.act(ChoosePattern(2)).render(1000);
    let before = rig.controller.state().clone();
    assert_eq!((before.pattern, before.queued), (1, Some(2)));
    rig.renderer.set_sample_rate(96_000.0);
    rig.render(1);
    assert_eq!(*rig.controller.state(), before);
    rig.render(300_000);
    // The remaining 47 000 frames of the bar become 94 000, so pattern 3 starts
    // on frame 239 000.
    assert_eq!(
        rig.hit_frames(),
        // Steps 2 and 9 of bar 2 at the old rate, and 16 at the new one.
        [0, 102_000, 144_000, 227_000, 263_000, 419_000]
    );
    assert_eq!(rig.controller.state().pattern, 2);
}

#[test]
fn another_pattern_being_edited_survives_a_move() {
    let mut rig = Rig::with_block(48_000.0, 1000);
    rig.steps(&[0]).act(Play).render(47_000);
    // Pattern 3 is queued and pattern 5 edited, on both sides of the move.
    rig.act(ChoosePattern(2)).act(ShowPattern(2)).steps(&[1]);
    rig.act(ShowPattern(4)).steps(&[4]).render(1000);
    let before = rig.controller.state().clone();
    rig.renderer.set_sample_rate(96_000.0);
    rig.render(1);
    assert_eq!(*rig.controller.state(), before);
    rig.steps(&[8]).render(110_000);
    let state = rig.controller.state();
    assert_eq!((state.pattern, state.playing_pattern), (4, Some(2)));
    assert_eq!(state.playheads, None);
    // The 48 000 frames left of the bar become 96 000, and a step 12 000.
    assert_eq!(rig.hit_frames(), [0, 156_000]);
    let start = rig.left.len() as u64;
    rig.hits.clear();
    rig.act(Stop).act(Play).render(97_000);
    assert_eq!(rig.hit_frames(), [start + 48_000, start + 96_000]);
}

#[test]
fn work_restored_after_a_crash_survives_a_move() {
    let folder = tempfile::tempdir().unwrap();
    let mut crashed = Rig::new(48_000.0);
    crashed
        .steps(&[0, 1])
        .act(SetTempo(240.0))
        .act(SetTrackLength {
            track: 0,
            length: 2,
        });
    Autosave::start(folder.path(), Duration::ZERO, || ()).follow(&crashed.controller, None);

    // As at launch: restored first, and then the output turns out to have
    // another rate.
    let mut rig = Rig::with_block(48_000.0, 1000);
    Autosave::start(folder.path(), Duration::ZERO, || ()).restore(&mut rig.controller);
    rig.renderer.set_sample_rate(96_000.0);
    rig.act(Play).render(12_001);
    assert_eq!(rig.hit_frames(), [0, 6000, 12_000]);
    let project = |rig: &Rig| rig.controller.state().project.clone();
    assert_eq!(project(&rig), project(&crashed));
}

#[test]
fn heard_hits_go_on_being_reported_after_a_move_to_another_output() {
    // Another sample rate halfway through step 2, and a longer latency, so that
    // what is heard falls back by 4000 frames.
    let heard = |rig: &Rig| {
        let hits = (0..3).filter_map(|step| rig.controller.heard_hit(0, step));
        hits.map(|hit| hit.since).collect::<Vec<_>>()
    };
    let mut rig = Rig::with_block(48_000.0, 100);
    rig.latency = 100;
    rig.steps(&[0, 1, 2]).act(Play).render(9100);
    assert_eq!(heard(&rig), [9000, 3000]);
    rig.renderer.set_sample_rate(96_000.0);
    rig.latency = 4100;
    // No hit is taken back, heard anew or older than it was before.
    rig.render(100);
    assert_eq!(heard(&rig), [9000, 3000]);
    rig.render(5000);
    assert_eq!(heard(&rig), [14_000, 8000]);
    // Of step 2, 2900 frames were left at 48 kHz, which makes 5800 at 96 kHz.
    rig.render(4800);
    assert_eq!(heard(&rig), [18_800, 12_800, 0]);
}

#[test]
fn the_longest_echo_fits_after_a_move() {
    // A half note at the slowest tempo lasts 12 seconds.
    let set_up = |rig: &mut Rig| {
        let sends = Sends {
            reverb: 0.0,
            delay: 100.0,
        };
        rig.act(SetTempo(10.0))
            .act(SetSends { track: 6, sends })
            .act(SetDelay(Delay {
                time: NoteLength::Half,
                ..Delay::default()
            }));
    };
    let mut moved = Rig::new(48_000.0);
    set_up(&mut moved);
    moved.render(1000);
    moved.renderer.set_sample_rate(96_000.0);
    moved.act(PlayVoice { track: 6 }).render(1_160_000);

    let mut native = Rig::new(96_000.0);
    set_up(&mut native);
    native.act(PlayVoice { track: 6 }).render(1_160_000);

    assert!(moved.left[1000..] == native.left[..]);
    assert!(native.left[1_152_000..].iter().any(|s| s.abs() > 0.01));
}
