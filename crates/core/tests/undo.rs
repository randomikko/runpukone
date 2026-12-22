//! Undoing and redoing edits to the project.

mod common;
use common::*;
use runpukone_core::Action::{self, *};
use runpukone_core::{Delay, Knob, NoteLength, Project, Reverb, Sends};

/// One of each kind of edit. Each can be heard in the beat of [`with_beat`].
fn edits() -> Vec<Action> {
    let mut edits = vec![
        ToggleStep {
            track: KICK,
            step: 0,
        },
        ToggleStep {
            track: SNARE,
            step: 5,
        },
        SetVelocity {
            track: KICK,
            step: 0,
            velocity: 30,
        },
        SetProbability {
            track: KICK,
            step: 0,
            probability: 0,
        },
        SetRatchet {
            track: KICK,
            step: 0,
            ratchet: 3,
        },
        SetTrackLength {
            track: KICK,
            length: 3,
        },
        SetTempo(171.0),
        SetSwing(66.0),
        SetDrive(66.0),
        ToggleMute { track: KICK },
        ToggleSolo { track: SNARE },
        SetSends {
            track: KICK,
            sends: SENDS,
        },
        SetReverb(Reverb {
            decay: 90.0,
            tone: 20.0,
        }),
        SetDelay(Delay {
            time: NoteLength::Eighth,
            feedback: 70.0,
            tone: 20.0,
        }),
    ];
    for track in 0..8 {
        for &knob in Knob::of(track) {
            let value = *knob.range().end();
            edits.push(SetKnob { track, knob, value });
        }
    }
    edits
}

const SENDS: Sends = Sends {
    reverb: 80.0,
    delay: 60.0,
};

/// Every voice can be heard, and both effects. The open hi-hat has a step to itself, because the
/// closed one would replace it.
fn with_beat() -> Rig {
    let mut rig = Rig::new(48_000.0);
    for track in 0..8 {
        rig.track_steps(track, if track == OPEN_HAT { &[2] } else { &[0, 1] });
    }
    rig.act(SetSends {
        track: SNARE,
        sends: SENDS,
    });
    rig
}

fn project(rig: &Rig) -> Project {
    rig.controller.state().project.clone()
}

/// What the project sounds like from its start.
fn sound(mut rig: Rig) -> (Vec<f64>, Vec<f64>) {
    rig.act(Play).render(48_000);
    (rig.left, rig.right)
}

#[test]
fn every_kind_of_edit_can_be_undone_and_redone() {
    let before = project(&with_beat());
    let sound_before = sound(with_beat());
    for edit in edits() {
        let edited = || {
            let mut rig = with_beat();
            rig.act(edit);
            rig
        };
        let after = project(&edited());
        assert_ne!(before, after, "{edit:?}");
        let sound_after = sound(edited());
        assert!(sound_before != sound_after, "{edit:?}");

        let mut rig = edited();
        rig.act(Undo);
        assert_eq!(project(&rig), before, "{edit:?}");
        assert!(sound(rig) == sound_before, "{edit:?}");

        let mut rig = edited();
        rig.act(Undo).act(Redo);
        assert_eq!(project(&rig), after, "{edit:?}");
        assert!(sound(rig) == sound_after, "{edit:?}");
    }
}

#[test]
fn edits_are_undone_and_redone_one_at_a_time_in_order() {
    let mut rig = Rig::new(48_000.0);
    let mut projects = vec![project(&rig)];
    for edit in edits() {
        rig.act(edit);
        projects.push(project(&rig));
    }
    for expected in projects.iter().rev().skip(1) {
        rig.act(Undo);
        assert_eq!(project(&rig), *expected);
    }
    // There is nothing before the start.
    rig.act(Undo);
    assert_eq!(project(&rig), projects[0]);

    for expected in &projects[1..] {
        rig.act(Redo);
        assert_eq!(project(&rig), *expected);
    }
    // Or after the end.
    rig.act(Redo);
    assert_eq!(project(&rig), *projects.last().unwrap());
}

#[test]
fn a_new_edit_after_an_undo_clears_what_could_be_redone() {
    let mut rig = Rig::new(48_000.0);
    rig.act(SetTempo(90.0)).act(SetTempo(100.0)).act(Undo);
    rig.act(SetSwing(60.0));
    let edited = project(&rig);
    rig.act(Redo);
    assert_eq!(project(&rig), edited);
    rig.act(Undo);
    assert_eq!((project(&rig).tempo, project(&rig).swing), (90.0, 50.0));
}

/// Actions that leave the project as it is, once the tempo is 90.
fn actions_without_effect() -> [Action; 9] {
    [
        Play,
        Stop,
        PlayVoice { track: KICK },
        SetTempo(90.0),
        SetTempo(f64::NAN),
        SetSwing(10.0),
        SetTrackLength {
            track: KICK,
            length: 99,
        },
        SetVelocity {
            track: KICK,
            step: 0,
            velocity: 100,
        },
        SetKnob {
            track: KICK,
            knob: Knob::Pan,
            value: 0.0,
        },
    ]
}

#[test]
fn actions_that_change_nothing_in_the_project_are_not_undo_steps() {
    for action in actions_without_effect() {
        let mut rig = Rig::new(48_000.0);
        rig.act(SetTempo(90.0)).act(action).act(Undo);
        assert_eq!(project(&rig).tempo, 120.0, "{action:?}");
    }
}

#[test]
fn actions_that_change_nothing_in_the_project_keep_what_can_be_redone() {
    for action in actions_without_effect() {
        let mut rig = Rig::new(48_000.0);
        rig.act(SetTempo(90.0)).act(SetSwing(60.0)).act(Undo);
        rig.act(action).act(Redo);
        assert_eq!(project(&rig).swing, 60.0, "{action:?}");
    }
}

/// Two edits that are not next to each other in the project, and whose second
/// one comes in several parts, as when dragging.
fn drag(rig: &mut Rig) {
    rig.act(BeginEdit)
        .act(ToggleStep {
            track: KICK,
            step: 0,
        })
        .act(SetTempo(130.0))
        .act(SetTempo(140.0))
        .act(SetTempo(150.0));
}

#[test]
fn everything_between_the_begin_and_end_of_an_edit_is_one_undo_step() {
    let mut rig = Rig::new(48_000.0);
    rig.act(SetTempo(90.0));
    let before = project(&rig);
    drag(&mut rig);
    rig.act(EndEdit);
    let after = project(&rig);
    // The next one is a step of its own.
    rig.act(SetTempo(160.0));

    rig.act(Undo);
    assert_eq!(project(&rig), after);
    rig.act(Undo);
    assert_eq!(project(&rig), before);
    rig.act(Redo);
    assert_eq!(project(&rig), after);
}

#[test]
fn an_edit_that_ends_where_it_began_is_not_an_undo_step() {
    let mut rig = Rig::new(48_000.0);
    rig.act(SetTempo(90.0)).act(SetSwing(60.0)).act(Undo);
    rig.act(BeginEdit)
        .act(SetTempo(140.0))
        .act(SetTempo(90.0))
        .act(EndEdit);
    rig.act(Redo);
    assert_eq!(project(&rig).swing, 60.0);
    rig.act(Undo).act(Undo);
    assert_eq!(project(&rig), Project::default());
}

#[test]
fn an_edit_whose_end_is_never_reported_ends_when_the_next_begins() {
    let mut rig = Rig::new(48_000.0);
    let before = project(&rig);
    drag(&mut rig);
    let after = project(&rig);
    rig.act(BeginEdit).act(SetSwing(60.0)).act(EndEdit);
    rig.act(Undo);
    assert_eq!(project(&rig), after);
    rig.act(Undo);
    assert_eq!(project(&rig), before);
}

#[test]
fn an_end_without_a_beginning_does_nothing() {
    let mut rig = Rig::new(48_000.0);
    rig.act(SetTempo(90.0)).act(SetTempo(100.0)).act(Undo);
    rig.act(EndEdit).act(EndEdit).act(Redo);
    assert_eq!(project(&rig).tempo, 100.0);
    rig.act(Undo).act(Undo);
    assert_eq!(project(&rig).tempo, 120.0);
}

#[test]
fn undo_in_the_middle_of_an_edit_takes_back_what_it_has_done_so_far() {
    let mut rig = Rig::new(48_000.0);
    rig.act(SetTempo(90.0));
    let before = project(&rig);
    drag(&mut rig);
    let halfway = project(&rig);
    rig.act(Undo);
    assert_eq!(project(&rig), before);
    rig.act(Redo);
    assert_eq!(project(&rig), halfway);

    // What comes after is one step too.
    rig.act(SetSwing(55.0)).act(SetSwing(60.0)).act(EndEdit);
    rig.act(Undo);
    assert_eq!(project(&rig), halfway);
    rig.act(Undo);
    assert_eq!(project(&rig), before);
    rig.act(Undo);
    assert_eq!(project(&rig), Project::default());
}

#[test]
fn redo_in_the_middle_of_an_edit_keeps_what_it_has_done_so_far() {
    let mut rig = Rig::new(48_000.0);
    rig.act(SetTempo(90.0)).act(Undo);
    drag(&mut rig);
    let halfway = project(&rig);
    rig.act(Redo).act(EndEdit);
    assert_eq!(project(&rig), halfway);
    rig.act(Undo);
    assert_eq!(project(&rig), Project::default());
}

#[test]
fn undo_does_not_interrupt_playback() {
    // At 120 BPM a step lasts 6000 samples. The edits come and go in the
    // middle of steps, while the voices ring.
    let play = |edit: bool| {
        let mut rig = with_beat();
        rig.act(ToggleStep {
            track: KICK,
            step: 8,
        });
        rig.act(Play).render(7000);
        if edit {
            rig.act(ToggleStep {
                track: KICK,
                step: 8,
            });
        }
        rig.render(4000);
        if edit {
            let playheads = rig.controller.state().playheads;
            rig.act(Undo);
            assert!(rig.controller.state().playing);
            assert_eq!(rig.controller.state().playheads, playheads);
        }
        rig.render(100_000);
        rig
    };
    let (undone, untouched) = (play(true), play(false));
    assert_eq!(undone.hits, untouched.hits);
    assert!(undone.left == untouched.left);
}

#[test]
fn stopping_and_playing_are_not_undone() {
    let mut rig = with_beat();
    rig.act(SetTempo(90.0)).act(Play).act(Undo);
    assert!(rig.controller.state().playing);
    rig.act(Stop).act(Redo);
    assert!(!rig.controller.state().playing);
}

#[test]
fn undo_changes_the_sound_in_full_however_much_there_is_to_change() {
    let mut rig = with_beat();
    // One edit that touches everything there is.
    rig.act(BeginEdit).all_steps();
    for edit in edits() {
        rig.act(edit);
    }
    for track in 0..8 {
        rig.act(ToggleMute { track })
            .act(ToggleSolo { track })
            .act(SetTrackLength { track, length: 5 });
        for step in 0..16 {
            rig.act(SetVelocity {
                track,
                step,
                velocity: 1,
            });
        }
    }
    rig.act(EndEdit);
    // Back and forth while the renderer isn't taking anything in, which fills
    // the queue to it many times over.
    for _ in 0..20 {
        rig.act(Undo).act(Redo);
    }
    rig.act(Undo);
    assert_eq!(project(&rig), project(&with_beat()));
    rig.render(10_000);
    (rig.left, rig.right) = (vec![], vec![]);
    assert!(sound(rig) == sound(with_beat()));
}

#[test]
fn opening_a_project_leaves_nothing_to_undo_or_redo() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("beat");
    let mut rig = Rig::new(48_000.0);
    rig.act(SetTempo(90.0)).act(SetTempo(100.0)).act(Undo);
    drag(&mut rig);
    let kept = project(&rig);
    // The same project, so that only the history can make a difference.
    rig.controller.save(&file).unwrap();
    rig.controller.open(&file).unwrap();
    for action in [Undo, Redo] {
        rig.act(action);
        assert_eq!(project(&rig), kept, "{action:?}");
    }
    // Later edits can be undone as usual, back to here.
    rig.act(EndEdit).act(SetTempo(70.0)).act(SetTempo(80.0));
    rig.act(Undo).act(Undo).act(Undo);
    assert_eq!(project(&rig), kept);
}

#[test]
fn the_latest_1000_edits_can_be_undone() {
    let mut rig = Rig::new(48_000.0);
    let tempo = |edit: usize| 100.0 + edit as f64 / 100.0;
    for edit in 0..=1100 {
        rig.act(SetTempo(tempo(edit)));
    }
    for _ in 0..1000 {
        rig.act(Undo);
    }
    assert_eq!(project(&rig).tempo, tempo(100));
    rig.act(Undo);
    assert_eq!(project(&rig).tempo, tempo(100));
}
