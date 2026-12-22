//! Showing and editing one pattern while another plays.
//!
//! At 120 BPM and 48 kHz a step lasts 6000 samples and a bar 96 000.

mod common;
use common::*;
use runpukone_core::Action::*;
use runpukone_core::State;

fn state(rig: &Rig) -> &State {
    rig.controller.state()
}

/// The patterns that are shown, playing and queued.
fn patterns(rig: &Rig) -> (usize, Option<usize>, Option<usize>) {
    let state = state(rig);
    (state.pattern, state.playing_pattern, state.queued)
}

/// Pattern 1 has a kick on its first step, pattern 2 a snare, and so on.
fn one_voice_each() -> Rig {
    let mut rig = Rig::with_block(48_000.0, 1000);
    for track in 0..8 {
        rig.act(ChoosePattern(track)).track_steps(track, &[0]);
    }
    rig.act(ChoosePattern(0));
    rig
}

/// Which track played when.
fn bars(rig: &Rig) -> Vec<(u64, usize)> {
    rig.hits.iter().map(|hit| (hit.frame, hit.track)).collect()
}

#[test]
fn another_pattern_can_be_shown_and_edited_without_changing_what_is_heard() {
    let play = |edit: bool| {
        let mut rig = one_voice_each();
        rig.act(Play).render(50_000);
        if edit {
            rig.act(ShowPattern(SNARE)).track_steps(KICK, &[9, 10]);
            rig.act(SetTrackLength {
                track: KICK,
                length: 3,
            });
            assert_eq!(patterns(&rig), (SNARE, Some(KICK), None));
        }
        rig.render(150_000);
        rig
    };
    let (edited, left_alone) = (play(true), play(false));
    assert_eq!(edited.hits, left_alone.hits);
    assert!(edited.left == left_alone.left && edited.right == left_alone.right);
    let kick = |pattern: usize| state(&edited).project.patterns[pattern].tracks[KICK];
    assert!(kick(SNARE).steps[9].on && kick(SNARE).steps[10].on);
    assert_eq!(kick(SNARE).length, 3);
    assert_eq!(
        kick(KICK),
        state(&left_alone).project.patterns[KICK].tracks[KICK]
    );
}

#[test]
fn the_grid_stays_when_the_playing_pattern_changes_until_told_to_follow() {
    for latency in [0, 10_000] {
        let mut rig = one_voice_each();
        rig.latency = latency;
        rig.act(Play).render(50_000 + latency);
        assert!(state(&rig).following);
        rig.act(ShowPattern(TOM)).act(ChoosePattern(SNARE));
        assert!(!state(&rig).following);
        assert_eq!(patterns(&rig), (TOM, Some(KICK), Some(SNARE)));
        rig.render(50_000);
        assert_eq!(patterns(&rig), (TOM, Some(SNARE), None));
        // Following shows the playing pattern at once, and each later one.
        rig.act(FollowPlayback);
        assert!(state(&rig).following);
        assert_eq!(patterns(&rig), (SNARE, Some(SNARE), None));
        rig.act(ChoosePattern(CLAP)).render(96_000);
        assert_eq!(patterns(&rig), (CLAP, Some(CLAP), None));
        let expected = [(0, KICK), (96_000, SNARE), (192_000, CLAP)];
        assert_eq!(bars(&rig), expected);
    }
}

#[test]
fn the_grid_stays_on_the_playing_pattern_too_if_that_was_asked_for() {
    let mut rig = one_voice_each();
    rig.act(Play).render(50_000);
    rig.act(ShowPattern(KICK)).act(ChoosePattern(SNARE));
    assert_eq!(patterns(&rig), (KICK, Some(KICK), Some(SNARE)));
    rig.render(50_000);
    assert_eq!(patterns(&rig), (KICK, Some(SNARE), None));
}

#[test]
fn showing_the_queued_pattern_leaves_it_queued() {
    let mut rig = one_voice_each();
    rig.act(Play).render(50_000).act(ChoosePattern(SNARE));
    rig.act(ShowPattern(SNARE));
    assert_eq!(patterns(&rig), (SNARE, Some(KICK), Some(SNARE)));
    // What is edited meanwhile is heard once it plays.
    rig.track_steps(TOM, &[1]).render(60_000);
    assert_eq!(patterns(&rig), (SNARE, Some(SNARE), None));
    assert_eq!(bars(&rig), [(0, KICK), (96_000, SNARE), (102_000, TOM)]);
}

#[test]
fn playheads_are_only_on_the_pattern_being_heard() {
    let mut rig = one_voice_each();
    rig.act(Play).render(50_000);
    assert_eq!(state(&rig).playheads, Some([8; 8]));
    rig.act(ShowPattern(SNARE));
    assert_eq!(state(&rig).playheads, None);
    rig.render(6000);
    assert_eq!(state(&rig).playheads, None);
    // Back without waiting for the next step, either way.
    rig.act(ShowPattern(KICK));
    assert_eq!(state(&rig).playheads, Some([9; 8]));
    rig.act(ShowPattern(SNARE)).act(FollowPlayback);
    assert_eq!(state(&rig).playheads, Some([9; 8]));
    // They come to the shown pattern when it starts to play, and leave it.
    rig.act(ShowPattern(SNARE)).act(ChoosePattern(SNARE));
    rig.render(41_000);
    assert_eq!(patterns(&rig), (SNARE, Some(SNARE), None));
    assert_eq!(state(&rig).playheads, Some([0; 8]));
    rig.act(ChoosePattern(TOM)).render(96_000);
    assert_eq!(patterns(&rig), (SNARE, Some(TOM), None));
    assert_eq!(state(&rig).playheads, None);
}

#[test]
fn stopping_stays_on_the_shown_pattern_and_that_is_what_plays_next() {
    for shown in [KICK, TOM] {
        let mut rig = one_voice_each();
        rig.act(Play).render(50_000).act(ChoosePattern(SNARE));
        rig.act(ShowPattern(shown)).act(Stop);
        assert_eq!(patterns(&rig), (shown, None, None));
        rig.render(1000);
        rig.hits.clear();
        rig.act(Play);
        assert_eq!(patterns(&rig), (shown, Some(shown), None));
        rig.render(96_000 + 1000);
        assert_eq!(bars(&rig), [(51_000, shown), (147_000, shown)]);
    }
}

#[test]
fn playing_from_the_start_again_leaves_the_shown_pattern_alone() {
    let mut rig = one_voice_each();
    rig.act(Play).render(50_000).act(ChoosePattern(SNARE));
    rig.act(ShowPattern(TOM)).act(Play);
    assert_eq!(patterns(&rig), (TOM, Some(SNARE), None));
    rig.render(1000);
    assert_eq!(bars(&rig), [(0, KICK), (50_000, SNARE)]);
}

#[test]
fn a_pattern_shown_while_stopped_is_the_one_that_plays() {
    let mut rig = one_voice_each();
    rig.act(ShowPattern(SNARE));
    assert_eq!(patterns(&rig), (SNARE, None, None));
    rig.act(Play).render(1000);
    assert_eq!(patterns(&rig), (SNARE, Some(SNARE), None));
    assert_eq!(bars(&rig), [(0, SNARE)]);
    // The grid still stays where it was put, also after choosing while stopped.
    rig.act(Stop).act(ChoosePattern(TOM)).act(Play).render(1000);
    rig.act(ChoosePattern(CLAP)).render(96_000);
    assert_eq!(patterns(&rig), (TOM, Some(CLAP), None));
}

/// The steps that are on in a pattern, as (track, step).
fn steps_on(rig: &Rig, pattern: usize) -> Vec<(usize, usize)> {
    let tracks = state(rig).project.patterns[pattern].tracks;
    let steps = (0..8).flat_map(|track| (0..16).map(move |step| (track, step)));
    steps.filter(|&(t, s)| tracks[t].steps[s].on).collect()
}

#[test]
fn recorded_hits_go_to_the_pattern_being_heard() {
    let mut rig = one_voice_each();
    rig.act(ToggleRecording).act(Play).act(ShowPattern(TOM));
    // Before the first step is heard, on time, and just before the next step.
    rig.act(PlayVoice { track: CLAP }).render(48_000);
    rig.act(PlayVoice { track: CLAP }).render(5000);
    rig.act(PlayVoice { track: COWBELL }).render(2000);
    assert_eq!(steps_on(&rig, TOM), [(TOM, 0)]);
    let recorded = [(KICK, 0), (CLAP, 0), (CLAP, 8), (COWBELL, 9)];
    assert_eq!(steps_on(&rig, KICK), recorded);
    // One that snaps forward over a switch goes to the coming pattern.
    rig.act(ChoosePattern(SNARE)).render(39_000);
    rig.act(PlayVoice { track: CLAP }).render(10_000);
    assert_eq!(steps_on(&rig, KICK), recorded);
    assert_eq!(steps_on(&rig, SNARE), [(SNARE, 0), (CLAP, 0)]);
    assert_eq!(patterns(&rig), (TOM, Some(SNARE), None));
    let claps: Vec<_> = rig.hits.iter().filter(|hit| hit.track == CLAP).collect();
    assert_eq!(claps.len(), 3, "none sounds twice");
}

#[test]
fn edits_to_another_pattern_can_be_undone_and_redone() {
    let mut rig = one_voice_each();
    rig.act(Play).render(1000).act(ShowPattern(TOM));
    // One edit made of several actions, as a drag is, across a switch.
    rig.act(ChoosePattern(SNARE)).act(BeginEdit);
    for velocity in [50, 60, 70] {
        rig.act(SetVelocity {
            track: TOM,
            step: 0,
            velocity,
        });
        rig.render(40_000);
    }
    rig.act(EndEdit).track_steps(KICK, &[4]);
    let velocity = |rig: &Rig| state(rig).project.patterns[TOM].tracks[TOM].steps[0].velocity;
    rig.act(Undo);
    assert_eq!((steps_on(&rig, TOM), velocity(&rig)), (vec![(TOM, 0)], 70));
    rig.act(Undo);
    assert_eq!(velocity(&rig), 100);
    rig.act(Redo).act(Redo);
    assert_eq!(velocity(&rig), 70);
    assert_eq!(steps_on(&rig, TOM), [(KICK, 4), (TOM, 0)]);
    // All of it was in sight.
    assert_eq!(patterns(&rig), (TOM, Some(SNARE), None));
    assert_eq!(rig.controller.take_changed_unseen(), [0; 0]);
}

#[test]
fn undo_shows_the_pattern_it_changes_unless_the_grid_follows_playback() {
    let mut rig = one_voice_each();
    rig.act(Play).render(1000).act(ChoosePattern(SNARE));
    rig.act(ShowPattern(TOM)).track_steps(KICK, &[4]);
    rig.act(ShowPattern(CLAP)).act(Undo);
    // What plays and what is queued stay.
    assert_eq!(patterns(&rig), (TOM, Some(KICK), Some(SNARE)));
    assert_eq!(rig.controller.take_changed_unseen(), [0; 0]);
    // While following, the grid stays and the user has to be told.
    rig.act(FollowPlayback).act(Redo);
    assert_eq!(patterns(&rig), (KICK, Some(KICK), Some(SNARE)));
    assert_eq!(rig.controller.take_changed_unseen(), [TOM]);
}

#[test]
fn undoing_a_take_tells_of_the_recorded_pattern_if_another_is_shown() {
    let mut rig = one_voice_each();
    rig.act(ToggleRecording).act(Play).render(12_000);
    rig.act(ShowPattern(TOM)).track_steps(KICK, &[4]);
    rig.act(PlayVoice { track: CLAP }).act(Undo);
    assert_eq!(steps_on(&rig, KICK), [(KICK, 0)]);
    assert_eq!(steps_on(&rig, TOM), [(TOM, 0)]);
    assert_eq!(patterns(&rig), (TOM, Some(KICK), None));
    assert_eq!(rig.controller.take_changed_unseen(), [KICK]);
    // A take of recorded hits alone has only one place to show.
    rig.act(PlayVoice { track: CLAP }).act(Undo);
    assert_eq!(patterns(&rig), (KICK, Some(KICK), None));
    assert_eq!(rig.controller.take_changed_unseen(), [0; 0]);
}

#[test]
fn another_project_is_shown_from_its_first_pattern_and_followed() {
    for playing in [false, true] {
        let mut rig = one_voice_each();
        if playing {
            rig.act(ChoosePattern(SNARE)).act(Play).render(50_000);
        }
        rig.act(ShowPattern(TOM));
        rig.controller.new_project();
        assert!(state(&rig).following);
        let heard = playing.then_some(0);
        assert_eq!(patterns(&rig), (0, heard, None));
        assert_eq!(state(&rig).playheads, playing.then_some([8; 8]));
        rig.render(1000);
        assert_eq!(patterns(&rig), (0, heard, None));
    }
}

#[test]
fn choosing_what_to_show_is_neither_an_edit_nor_an_undo_step() {
    let mut rig = Rig::with_block(48_000.0, 1000);
    rig.steps(&[0]).act(Undo);
    rig.act(Play).act(ShowPattern(3)).render(1000);
    rig.act(FollowPlayback);
    assert!(!rig.controller.has_unsaved_changes());
    rig.act(Redo);
    assert_eq!(steps_on(&rig, 0), [(KICK, 0)]);
}

#[test]
#[should_panic(expected = "no pattern 16")]
fn there_is_no_pattern_beyond_the_last_to_show() {
    Rig::new(48_000.0).act(ShowPattern(16));
}
