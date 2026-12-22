//! Recording hits onto the grid while the pattern plays.
//!
//! At 120 BPM and 48 kHz a step lasts 6000 samples.

mod common;
use common::*;
use runpukone_core::Action::*;
use runpukone_core::{Controller, Project};

/// A pattern that has been playing and recording for `frames`.
fn recording(frames: usize) -> Rig {
    let mut rig = Rig::with_block(48_000.0, 100);
    rig.act(ToggleRecording).act(Play).render(frames);
    rig
}

/// The steps that are on, and their velocities.
fn steps_on(rig: &Rig, track: usize) -> Vec<(usize, u8)> {
    let steps = rig.controller.state().shown_pattern().tracks[track].steps;
    let steps = steps.iter().enumerate();
    steps
        .filter(|(_, step)| step.on)
        .map(|(number, step)| (number, step.velocity))
        .collect()
}

#[test]
fn a_hit_is_recorded_on_the_nearest_step() {
    for (played_at, step) in [
        (100, 0),
        (2900, 0),
        (3100, 1),
        (5900, 1),
        (6100, 1),
        (8900, 1),
        (9100, 2),
    ] {
        let mut rig = recording(played_at);
        rig.act(PlayVoice { track: SNARE });
        assert_eq!(steps_on(&rig, SNARE), [(step, 100)], "at {played_at}");
        assert_eq!(steps_on(&rig, KICK), [], "at {played_at}");
    }
}

/// The frames of a track's hits and the steps that held them.
fn hits_on(rig: &Rig, track: usize) -> Vec<(u64, Option<usize>)> {
    let hits = rig.hits.iter().filter(|hit| hit.track == track);
    hits.map(|hit| (hit.frame, hit.step)).collect()
}

#[test]
fn a_hit_that_snaps_forward_sounds_at_once_and_not_again_on_that_pass() {
    let mut rig = recording(5000);
    rig.act(PlayVoice { track: SNARE }).render(200_000);
    let expected = [(5000, None), (102_000, Some(1)), (198_000, Some(1))];
    assert_eq!(hits_on(&rig, SNARE), expected);
}

#[test]
fn a_hit_that_snaps_back_sounds_at_once_and_again_on_the_next_pass() {
    let mut rig = recording(7000);
    rig.act(PlayVoice { track: SNARE }).render(100_000);
    let expected = [(7000, None), (102_000, Some(1))];
    assert_eq!(hits_on(&rig, SNARE), expected);
}

#[test]
fn a_recorded_closed_hi_hat_replaces_the_open_one_on_its_step_from_the_start() {
    let mut rig = Rig::with_block(48_000.0, 100);
    rig.track_steps(OPEN_HAT, &[1]).act(ToggleRecording);
    rig.act(Play).render(5000);
    rig.act(PlayVoice { track: CLOSED_HAT }).render(100_000);
    assert_eq!(hits_on(&rig, OPEN_HAT), []);
}

/// A pattern that has been rendered up to frame 7000 and heard up to 5000, so
/// that step 2, on frame 6000, has been rendered but not heard.
fn recording_ahead_of_what_is_heard() -> Rig {
    let mut rig = Rig::with_block(48_000.0, 100);
    rig.latency = 2000;
    rig.act(ToggleRecording).act(Play).render(7000);
    rig
}

#[test]
fn a_hit_snaps_to_what_was_heard_and_not_to_what_was_rendered() {
    // The heard frame, and what has been rendered by then. A long latency puts
    // the renderer several steps ahead.
    for (heard, latency, step) in [
        (2900, 1000, 0),
        (3100, 1000, 1),
        (2900, 20_000, 0),
        (3100, 20_000, 1),
        (6100, 20_000, 1),
        (9100, 20_000, 2),
    ] {
        let mut rig = Rig::with_block(48_000.0, 100);
        rig.latency = latency;
        rig.act(ToggleRecording).act(Play).render(heard + latency);
        rig.act(PlayVoice { track: SNARE });
        let name = format!("{heard} heard with a latency of {latency}");
        assert_eq!(steps_on(&rig, SNARE), [(step, 100)], "{name}");
    }
}

#[test]
fn a_hit_before_the_first_step_is_heard_is_recorded_on_it() {
    // First with nothing rendered since play, and then with step 1 rendered
    // but not heard. Only in the first case can step 1 be kept from sounding.
    let mut rig = Rig::with_block(48_000.0, 100);
    rig.latency = 1000;
    rig.act(ToggleRecording).render(5000).act(Play);
    rig.act(PlayVoice { track: SNARE }).render(100);
    rig.act(PlayVoice { track: TOM }).render(100_000);
    assert_eq!(steps_on(&rig, SNARE), [(0, 100)]);
    assert_eq!(steps_on(&rig, TOM), [(0, 100)]);
    assert_eq!(hits_on(&rig, SNARE), [(5000, None), (101_000, Some(0))]);
    assert_eq!(hits_on(&rig, TOM), [(5100, None), (101_000, Some(0))]);
}

#[test]
fn a_hit_on_a_coming_step_that_is_already_rendered_is_not_left_out_later() {
    let mut rig = recording_ahead_of_what_is_heard();
    rig.act(PlayVoice { track: SNARE }).render(191_100);
    assert_eq!(steps_on(&rig, SNARE), [(1, 100)]);
    let expected = [(7000, None), (102_000, Some(1)), (198_000, Some(1))];
    assert_eq!(hits_on(&rig, SNARE), expected);

    // Nor on the very next step, when that is the track's next pass.
    let mut rig = recording_ahead_of_what_is_heard();
    let length = 1;
    rig.act(SetTrackLength {
        track: SNARE,
        length,
    });
    rig.act(PlayVoice { track: SNARE }).render(12_000);
    let expected = [(7000, None), (12_000, Some(0)), (18_000, Some(0))];
    assert_eq!(hits_on(&rig, SNARE), expected);
}

#[test]
fn a_hit_on_a_coming_step_that_starts_before_the_change_arrives_is_not_left_out_later() {
    // The renderer has gone past step 2, on frame 6000, and the controller
    // doesn't know it yet.
    let mut rig = recording(5900);
    rig.renderer.render(&mut [0.0; 300], &mut [0.0; 300]);
    rig.act(PlayVoice { track: SNARE });
    assert_eq!(steps_on(&rig, SNARE), [(1, 100)]);
    rig.render(100_000);
    let expected = [(6200, None), (102_000, Some(1))];
    assert_eq!(hits_on(&rig, SNARE), expected);

    // And here the queue to the renderer is full when the key is pressed.
    let mut rig = recording(5950);
    for _ in 0..2000 {
        rig.act(SetTempo(120.0));
    }
    rig.act(PlayVoice { track: SNARE }).render(100_000);
    let expected = [(6050, None), (102_000, Some(1))];
    assert_eq!(hits_on(&rig, SNARE), expected);
}

#[test]
fn playing_from_the_start_forgets_a_step_that_was_to_be_left_out() {
    let mut rig = recording(5000);
    rig.act(PlayVoice { track: SNARE }).render(100);
    rig.act(Play).render(6500);
    let expected = [(5000, None), (11_100, Some(1))];
    assert_eq!(hits_on(&rig, SNARE), expected);
}

#[test]
fn nearest_is_measured_in_time_when_swing_makes_steps_uneven() {
    // At 75% the first four steps start on frames 0, 9000, 12 000 and 21 000,
    // so the halfway points are 4500, 10 500 and 16 500.
    for (played_at, step) in [
        (4400, 0),
        (4600, 1),
        (10_400, 1),
        (10_600, 2),
        (16_400, 2),
        (16_600, 3),
    ] {
        for latency in [0, 1000, 10_000] {
            let mut rig = Rig::with_block(48_000.0, 100);
            rig.latency = latency;
            rig.act(SetSwing(75.0)).act(ToggleRecording).act(Play);
            rig.render(played_at + latency);
            rig.act(PlayVoice { track: SNARE });
            let name = format!("at {played_at} with a latency of {latency}");
            assert_eq!(steps_on(&rig, SNARE), [(step, 100)], "{name}");
        }
    }
}

#[test]
fn a_hit_snaps_as_exactly_at_the_slowest_and_the_fastest_tempo() {
    // With 75% swing the second step starts three quarters of the way to the
    // third: on 108 000 of 144 000 frames at 10 BPM, and 2700 of 3600 at 400.
    for (tempo, played_at, step) in [
        (10.0, 53_900, 0),
        (10.0, 54_100, 1),
        (10.0, 125_900, 1),
        (10.0, 126_100, 2),
        (400.0, 1300, 0),
        (400.0, 1400, 1),
        (400.0, 3100, 1),
        (400.0, 3200, 2),
        (400.0, 4900, 2),
        (400.0, 5000, 3),
    ] {
        // The longest is many steps at 400 BPM.
        for latency in [0, 1000, 20_000] {
            let mut rig = Rig::with_block(48_000.0, 100);
            rig.latency = latency;
            rig.act(SetTempo(tempo)).act(SetSwing(75.0));
            rig.act(ToggleRecording).act(Play);
            rig.render(played_at + latency);
            rig.act(PlayVoice { track: SNARE });
            let name = format!("at {played_at}, {tempo} BPM, latency {latency}");
            assert_eq!(steps_on(&rig, SNARE), [(step, 100)], "{name}");
        }
    }
}

#[test]
fn a_hit_that_snaps_forward_sounds_once_at_the_slowest_and_the_fastest_tempo() {
    // Just before step 2, and then the same step a bar later.
    for (tempo, played_at, bar) in [(10.0, 71_000, 1_152_000), (400.0, 1500, 28_800)] {
        let mut rig = Rig::with_block(48_000.0, 100);
        rig.act(SetTempo(tempo)).act(ToggleRecording).act(Play);
        rig.render(played_at).act(PlayVoice { track: SNARE });
        rig.render(bar + 2000);
        let step_2 = bar as u64 / 16 + bar as u64;
        let expected = [(played_at as u64, None), (step_2, Some(1))];
        assert_eq!(hits_on(&rig, SNARE), expected, "{tempo} BPM");
    }
}

#[test]
fn a_hit_follows_the_track_s_own_length() {
    // With 3 steps, the fifth step of the bar is the track's second. The kick
    // still has 16.
    let mut rig = Rig::with_block(48_000.0, 100);
    rig.act(SetTrackLength {
        track: SNARE,
        length: 3,
    });
    rig.act(ToggleRecording).act(Play).render(24_100);
    rig.act(PlayVoice { track: SNARE });
    rig.act(PlayVoice { track: KICK });
    assert_eq!(steps_on(&rig, SNARE), [(1, 100)]);
    assert_eq!(steps_on(&rig, KICK), [(4, 100)]);
}

#[test]
fn a_hit_just_before_a_track_loops_is_recorded_on_its_first_step() {
    for length in [16, 5] {
        // 4000 frames early is still nearer to the last step.
        for (early, step) in [(1000, 0), (4000, length - 1)] {
            let mut rig = Rig::with_block(48_000.0, 100);
            rig.act(SetTrackLength {
                track: SNARE,
                length,
            });
            let pass = 6000 * length;
            rig.act(ToggleRecording).act(Play).render(pass - early);
            rig.act(PlayVoice { track: SNARE }).render(pass + early);
            let name = format!("{early} before the end of {length} steps");
            assert_eq!(steps_on(&rig, SNARE), [(step, 100)], "{name}");
            let by_hand = ((pass - early) as u64, None);
            // The start of the second pass is silent, and so is its end so far.
            let next = (2 * pass - if step == 0 { 0 } else { 6000 }) as u64;
            rig.render(1);
            let expected = [by_hand, (next, Some(step))];
            assert_eq!(hits_on(&rig, SNARE), expected, "{name}");
        }
    }
}

#[test]
fn a_hit_after_the_length_was_changed_lands_on_a_step_that_plays() {
    let mut rig = recording(42_100);
    // The step being heard is the eighth, which the track no longer has.
    rig.act(SetTrackLength {
        track: SNARE,
        length: 5,
    });
    rig.act(PlayVoice { track: SNARE }).render(30_000);
    assert_eq!(steps_on(&rig, SNARE), [(2, 100)]);
    assert_eq!(hits_on(&rig, SNARE), [(42_100, None), (72_000, Some(2))]);
}

#[test]
fn nearest_follows_a_change_of_tempo_in_the_middle_of_a_step() {
    for (tempo, played_at, step) in [
        // A third of step 1 has passed. The rest takes 2000 frames, so step 2
        // starts on 4000.
        (240.0, 2100, 1),
        // It takes 8000, so step 2 starts on 10 000.
        (60.0, 4900, 0),
        (60.0, 5100, 1),
    ] {
        let mut rig = recording(2000);
        rig.act(SetTempo(tempo)).render(played_at - 2000);
        rig.act(PlayVoice { track: SNARE });
        let name = format!("at {played_at} after a change to {tempo} BPM");
        assert_eq!(steps_on(&rig, SNARE), [(step, 100)], "{name}");
    }
}

#[test]
fn a_normal_hit_has_velocity_100_and_an_accent_127() {
    let mut rig = recording(100);
    rig.act(PlayVoice { track: SNARE });
    rig.act(PlayAccent { track: TOM }).render(96_000);
    assert_eq!(steps_on(&rig, SNARE), [(0, 100)]);
    assert_eq!(steps_on(&rig, TOM), [(0, 127)]);
    // By hand, and then from the pattern.
    let velocities = |track| {
        let hits = rig.hits.iter().filter(|hit| hit.track == track);
        hits.map(|hit| hit.velocity).collect::<Vec<_>>()
    };
    assert_eq!(velocities(SNARE), [100, 100]);
    assert_eq!(velocities(TOM), [127, 127]);
}

#[test]
fn recording_onto_a_step_that_is_on_replaces_its_velocity() {
    let mut rig = Rig::with_block(48_000.0, 100);
    rig.track_steps(SNARE, &[1, 2]);
    for step in [1, 2] {
        rig.act(SetVelocity {
            track: SNARE,
            step,
            velocity: 30,
        });
    }
    rig.act(ToggleRecording).act(Play).render(5000);
    rig.act(PlayAccent { track: SNARE }).render(98_000);
    assert_eq!(steps_on(&rig, SNARE), [(1, 127), (2, 30)]);
    // The hit takes the place of the old one on this pass.
    let hits: Vec<_> = rig.hits.iter().map(|h| (h.frame, h.velocity)).collect();
    assert_eq!(hits, [(5000, 127), (12_000, 30), (102_000, 127)]);
}

#[test]
fn without_recording_the_keys_only_play() {
    for playing in [false, true] {
        let mut rig = Rig::with_block(48_000.0, 100);
        if playing {
            rig.act(Play);
        } else {
            // Armed, but there is no beat to record along with.
            rig.act(ToggleRecording);
        }
        rig.render(5000);
        let before = rig.controller.state().project.clone();
        rig.act(PlayVoice { track: SNARE });
        rig.act(PlayAccent { track: SNARE }).render(100_000);
        assert_eq!(rig.controller.state().project, before);
        let hits: Vec<_> = rig.hits.iter().map(|h| (h.frame, h.velocity)).collect();
        assert_eq!(hits, [(5000, 100), (5000, 127)]);
    }
}

#[test]
fn recording_is_turned_on_and_off_during_playback() {
    let mut rig = Rig::with_block(48_000.0, 100);
    rig.act(Play).render(100);
    for track in [SNARE, TOM, CLAP] {
        rig.act(PlayVoice { track }).act(ToggleRecording);
        rig.render(6000);
    }
    assert!(rig.controller.state().recording);
    assert_eq!(steps_on(&rig, SNARE), []);
    assert_eq!(steps_on(&rig, TOM), [(1, 100)]);
    assert_eq!(steps_on(&rig, CLAP), []);
}

#[test]
fn stopping_turns_recording_off() {
    let mut rig = recording(100);
    assert!(rig.controller.state().recording);
    rig.act(Stop);
    assert!(!rig.controller.state().recording);
}

/// Plays a voice the way the interface does, which wraps every frame in an
/// edit of its own.
fn tap(rig: &mut Rig, track: usize) {
    rig.act(BeginEdit)
        .act(PlayVoice { track })
        .act(EndEdit)
        .render(6000);
}

fn project(rig: &Rig) -> Project {
    rig.controller.state().project.clone()
}

/// Undoes everything, and returns the projects on the way, latest first.
fn undo_all(rig: &mut Rig) -> Vec<Project> {
    let mut projects = vec![project(rig)];
    loop {
        rig.act(Undo);
        if projects.last() == Some(&project(rig)) {
            return projects;
        }
        projects.push(project(rig));
    }
}

#[test]
fn a_take_is_one_undo_step() {
    let mut rig = recording(0);
    let empty = project(&rig);
    // Long enough for the take to go round the pattern twice.
    for hit in 0..32 {
        tap(&mut rig, [KICK, SNARE, TOM][hit % 3]);
    }
    rig.act(ToggleRecording);
    let after = project(&rig);
    rig.act(SetTempo(90.0));
    let later = project(&rig);
    assert_eq!(undo_all(&mut rig), [later, after.clone(), empty]);
    rig.act(Redo);
    assert_eq!(project(&rig), after);
}

#[test]
fn each_take_is_a_step_of_its_own_however_it_ends() {
    let mut rig = recording(100);
    let mut projects = vec![project(&rig)];
    for (track, end) in [(KICK, ToggleRecording), (SNARE, Stop), (TOM, Stop)] {
        tap(&mut rig, track);
        tap(&mut rig, track);
        projects.insert(0, project(&rig));
        rig.act(end).act(ToggleRecording);
        if !rig.controller.state().playing {
            rig.act(Play).render(100);
        }
    }
    assert_eq!(undo_all(&mut rig), projects);
}

#[test]
fn a_take_without_hits_is_not_an_undo_step() {
    let mut rig = Rig::new(48_000.0);
    rig.act(SetTempo(90.0)).act(Undo);
    rig.act(ToggleRecording).act(Play).render(10_000).act(Stop);
    rig.act(Redo);
    assert_eq!(project(&rig).tempo, 90.0);
}

#[test]
fn other_edits_during_a_take_are_part_of_it() {
    let mut rig = Rig::new(48_000.0);
    rig.act(SetTempo(90.0));
    // Recording is on, but the take starts with playback.
    rig.act(ToggleRecording).act(SetTempo(100.0));
    let before = project(&rig);
    rig.act(Play).render(100);
    tap(&mut rig, KICK);
    rig.act(BeginEdit)
        .act(SetSwing(55.0))
        .act(SetSwing(60.0))
        .act(EndEdit);
    rig.act(ToggleMute { track: TOM });
    tap(&mut rig, SNARE);
    rig.act(Stop);
    let after = project(&rig);
    let undone = undo_all(&mut rig);
    assert_eq!(undone[..2], [after, before]);
    // Before the take, every edit is a step of its own.
    let tempos: Vec<_> = undone[1..].iter().map(|project| project.tempo).collect();
    assert_eq!(tempos, [100.0, 90.0, 120.0]);
}

#[test]
fn undo_during_a_take_takes_back_what_it_has_so_far_and_recording_goes_on() {
    let mut rig = Rig::with_block(48_000.0, 100);
    rig.act(SetTempo(120.0)).act(SetSwing(51.0));
    let before = project(&rig);
    rig.act(ToggleRecording).act(Play).render(100);
    tap(&mut rig, KICK);
    tap(&mut rig, KICK);
    let so_far = project(&rig);
    rig.act(BeginEdit).act(Undo).act(EndEdit);
    assert_eq!(project(&rig), before);
    assert!(rig.controller.state().recording && rig.controller.state().playing);
    // It can be brought back.
    rig.act(Redo);
    assert_eq!(project(&rig), so_far);
    rig.act(Undo);

    // What is recorded from here on is one step.
    tap(&mut rig, SNARE);
    tap(&mut rig, SNARE);
    rig.act(Stop);
    let after = project(&rig);
    assert_eq!(steps_on(&rig, KICK), []);
    assert_eq!(undo_all(&mut rig), [after, before, Project::default()]);
}

#[test]
fn a_drag_across_the_start_or_end_of_a_take_is_split_there_and_nowhere_else() {
    let mut rig = Rig::new(48_000.0);
    rig.act(Play).render(100);
    rig.act(BeginEdit)
        .act(SetTempo(121.0))
        .act(SetTempo(122.0))
        .act(ToggleRecording)
        .act(SetTempo(123.0))
        .act(EndEdit)
        .act(BeginEdit)
        .act(SetTempo(124.0))
        .act(ToggleRecording)
        .act(SetTempo(125.0))
        .act(SetTempo(126.0))
        .act(EndEdit)
        .act(SetTempo(127.0));
    let tempos: Vec<_> = undo_all(&mut rig).iter().map(|p| p.tempo).collect();
    assert_eq!(tempos, [127.0, 126.0, 124.0, 122.0, 120.0]);
}

#[test]
fn opening_or_creating_a_project_ends_the_take() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("beat");
    recording(0).controller.save(&file).unwrap();
    type Replace<'a> = &'a dyn Fn(&mut Controller);
    let ways: [Replace; 3] = [
        &|controller| controller.new_project(),
        &|controller| controller.load_demo(),
        &|controller| controller.open(&file).unwrap(),
    ];
    for replace in ways {
        let mut rig = recording(100);
        tap(&mut rig, KICK);
        replace(&mut rig.controller);
        let opened = project(&rig);
        // The beat plays on, but hits are no longer recorded.
        assert!(rig.controller.state().playing);
        assert!(!rig.controller.state().recording);
        tap(&mut rig, SNARE);
        assert_eq!(undo_all(&mut rig), std::slice::from_ref(&opened));
        assert!(!rig.controller.has_unsaved_changes());

        // Edits are undone one by one again, and so is a new take.
        rig.act(SetTempo(90.0)).act(SetTempo(91.0));
        let before = project(&rig);
        rig.act(ToggleRecording);
        tap(&mut rig, COWBELL);
        tap(&mut rig, COWBELL);
        let undone = undo_all(&mut rig);
        assert_eq!(undone.len(), 4);
        assert_eq!((&undone[1], &undone[3]), (&before, &opened));
    }
}

#[test]
fn a_project_that_cannot_be_opened_leaves_the_take_going() {
    let mut rig = recording(100);
    tap(&mut rig, KICK);
    let missing = std::path::Path::new("/no/such/beat");
    assert!(rig.controller.open(missing).is_err());
    tap(&mut rig, KICK);
    let after = project(&rig);
    assert!(rig.controller.state().recording);
    assert_eq!(undo_all(&mut rig), [after, Project::default()]);
}

#[test]
fn recording_onto_a_step_that_is_on_keeps_its_ratchet() {
    // Snapping forward to step 2 and back to it.
    for (played_at, on_this_pass) in [(5000, vec![]), (6100, vec![6000, 8000, 10_000])] {
        let mut rig = Rig::with_block(48_000.0, 100);
        rig.track_steps(SNARE, &[1]).act(SetRatchet {
            track: SNARE,
            step: 1,
            ratchet: 3,
        });
        let mut expected = project(&rig);
        expected.patterns[0].tracks[SNARE].steps[1].velocity = 127;
        rig.act(ToggleRecording).act(Play).render(played_at);
        rig.act(PlayAccent { track: SNARE }).render(110_000);
        assert_eq!(project(&rig), expected);
        let hits = hits_on(&rig, SNARE).into_iter();
        let from_pattern: Vec<_> = hits.filter(|hit| hit.1.is_some()).map(|h| h.0).collect();
        // A step that the hit takes the place of loses its whole ratchet.
        let next_pass = [102_000, 104_000, 106_000];
        assert_eq!(from_pattern, [&on_this_pass[..], &next_pass].concat());
    }
}

#[test]
fn recording_onto_a_step_that_is_on_keeps_its_probability() {
    let mut rig = Rig::with_block(48_000.0, 100);
    rig.track_steps(SNARE, &[1]).act(SetProbability {
        track: SNARE,
        step: 1,
        probability: 0,
    });
    let mut expected = project(&rig);
    expected.patterns[0].tracks[SNARE].steps[1].velocity = 127;
    rig.act(ToggleRecording).act(Play).render(5000);
    rig.act(PlayAccent { track: SNARE }).render(110_000);
    assert_eq!(project(&rig), expected);
    assert_eq!(hits_on(&rig, SNARE), [(5000, None)]);
}

/// The snare's second step, off, with settings from when it was on.
fn set_up_hidden_step(rig: &mut Rig) {
    let (track, step) = (SNARE, 1);
    rig.track_steps(track, &[step])
        .act(SetVelocity {
            track,
            step,
            velocity: 30,
        })
        .act(SetProbability {
            track,
            step,
            probability: 0,
        })
        .act(SetRatchet {
            track,
            step,
            ratchet: 4,
        })
        .track_steps(track, &[step]);
}

#[test]
fn recording_onto_a_step_that_is_off_makes_it_a_single_hit_that_always_plays() {
    // Snapping forward to step 2 and back to it, with and without a latency
    // that puts the renderer ahead.
    for (played_at, latency) in [(5000, 0), (6100, 0), (5000, 2000), (6100, 20_000)] {
        let mut rig = Rig::with_block(48_000.0, 100);
        rig.latency = latency;
        set_up_hidden_step(&mut rig);
        let before = project(&rig);
        rig.act(ToggleRecording).act(Play);
        rig.render(played_at + latency);
        let start = rig.left.len() as u64;
        rig.act(PlayAccent { track: SNARE });
        let name = format!("at {played_at} with a latency of {latency}");
        let step = project(&rig).patterns[0].tracks[SNARE].steps[1];
        let settings = (step.on, step.velocity, step.probability, step.ratchet);
        assert_eq!(settings, (true, 127, 100, 1), "{name}");

        // Once by hand, and once on every later pass. The step lights up each
        // time.
        let lit = |rig: &Rig| rig.controller.heard_hit(SNARE, 1).unwrap().since;
        rig.render(latency + 100);
        assert_eq!(lit(&rig), 100, "{name}");
        rig.render(102_000 + latency + 100 - rig.left.len());
        assert_eq!(lit(&rig), 100, "{name}");
        rig.render(100_000);
        let expected = [(start, None), (102_000, Some(1)), (198_000, Some(1))];
        assert_eq!(hits_on(&rig, SNARE), expected, "{name}");

        // A take is one edit, and undoing it brings all the settings back.
        let after = project(&rig);
        rig.act(Stop).act(Undo);
        assert_eq!(project(&rig), before, "{name}");
        rig.act(Redo);
        assert_eq!(project(&rig), after, "{name}");
    }
}

#[test]
fn recording_onto_a_step_turned_off_while_it_plays_does_not_bring_back_its_ratchet() {
    // The kick has one step, so with the latency that step has come round again
    // by the time it is recorded on.
    for latency in [0, 6500] {
        let mut rig = Rig::with_block(48_000.0, 100);
        rig.latency = latency;
        rig.steps(&[0]).act(SetRatchet {
            track: KICK,
            step: 0,
            ratchet: 4,
        });
        rig.act(SetTrackLength {
            track: KICK,
            length: 1,
        });
        rig.act(ToggleRecording).act(Play).render(1000 + latency);
        rig.steps(&[0]).render(100);
        let by_hand = rig.left.len() as u64;
        rig.hits.clear();
        rig.act(PlayVoice { track: KICK }).render(12_000);
        let step = by_hand.next_multiple_of(6000);
        let expected = [(by_hand, None), (step, Some(0)), (step + 6000, Some(0))];
        assert_eq!(hits_on(&rig, KICK), expected, "latency {latency}");
    }
}

#[test]
fn turning_a_step_on_by_hand_keeps_its_settings_also_while_recording() {
    let mut rig = Rig::with_block(48_000.0, 100);
    set_up_hidden_step(&mut rig);
    rig.act(ToggleRecording).act(Play).render(5000);
    rig.track_steps(SNARE, &[1]);
    let step = project(&rig).patterns[0].tracks[SNARE].steps[1];
    let settings = (step.on, step.velocity, step.probability, step.ratchet);
    assert_eq!(settings, (true, 30, 0, 4));
}

#[test]
fn a_recorded_closed_hi_hat_replaces_the_open_one_on_this_pass_whatever_its_probability() {
    // It has been heard, by hand, though the pattern might have left it out.
    let mut rig = Rig::with_block(48_000.0, 100);
    for track in [OPEN_HAT, CLOSED_HAT] {
        rig.track_steps(track, &[1]);
    }
    rig.act(SetProbability {
        track: CLOSED_HAT,
        step: 1,
        probability: 0,
    });
    rig.act(ToggleRecording).act(Play).render(5000);
    rig.act(PlayVoice { track: CLOSED_HAT }).render(100_000);
    // On the next pass the closed one stays silent and the open one sounds.
    assert_eq!(hits_on(&rig, OPEN_HAT), [(102_000, Some(1))]);
}

/// Two patterns, recording since the start of the first, with the second one
/// queued. It has a snare on its third step.
fn recording_with_a_switch_queued(frames: usize, latency: usize) -> Rig {
    let mut rig = Rig::with_block(48_000.0, 100);
    rig.latency = latency;
    rig.act(ChoosePattern(1)).track_steps(SNARE, &[2]);
    rig.act(SetTrackLength {
        track: SNARE,
        length: 7,
    });
    rig.act(ChoosePattern(0)).act(ToggleRecording).act(Play);
    rig.render(1000).act(ChoosePattern(1));
    rig.render(frames + latency - 1000);
    rig
}

/// The steps that are on in a pattern, whether or not it is shown.
fn steps_in(rig: &Rig, pattern: usize, track: usize) -> Vec<usize> {
    let track = rig.controller.state().project.patterns[pattern].tracks[track];
    (0..16).filter(|&step| track.steps[step].on).collect()
}

#[test]
fn a_hit_that_snaps_forward_over_a_switch_goes_to_step_1_of_the_coming_pattern() {
    // The switch comes on frame 96 000. With the longer latencies it has been
    // rendered already, which is too late to leave anything out.
    for latency in [0, 500, 2000, 20_000] {
        let mut rig = recording_with_a_switch_queued(95_000, latency);
        rig.act(PlayVoice { track: SNARE });
        assert_eq!(rig.controller.state().pattern, 0, "not heard yet");
        assert_eq!(steps_in(&rig, 0, SNARE), [0; 0]);
        assert_eq!(steps_in(&rig, 1, SNARE), [0, 2]);
        rig.render(150_000 - 95_000 - latency);
        let mut expected = [
            (95_000 + latency as u64, None),
            // Not on 96 000. Then the third step, and the start of the track's
            // second pass.
            (108_000, Some(2)),
            (138_000, Some(0)),
        ];
        expected.sort();
        assert_eq!(hits_on(&rig, SNARE), expected, "latency {latency}");
    }
}

#[test]
fn any_other_hit_near_a_switch_goes_to_the_pattern_being_heard() {
    for latency in [0, 500, 20_000] {
        // Nearer to the last step of the old pattern.
        let mut rig = recording_with_a_switch_queued(92_000, latency);
        rig.act(PlayVoice { track: TOM });
        assert_eq!(steps_in(&rig, 0, TOM), [15]);
        assert_eq!(steps_in(&rig, 1, TOM), [0; 0]);
        // Just after the switch, and well into the new pattern, where the
        // snare's eighth step is its first.
        rig.render(6000).act(PlayVoice { track: TOM });
        assert_eq!(rig.controller.state().pattern, 1);
        rig.render(41_000).act(PlayVoice { track: SNARE });
        assert_eq!(steps_in(&rig, 0, TOM), [15]);
        assert_eq!(steps_in(&rig, 1, TOM), [0]);
        assert_eq!(steps_in(&rig, 1, SNARE), [0, 2]);
        assert_eq!(steps_in(&rig, 0, SNARE), [0; 0]);
    }
}

#[test]
fn a_hit_before_the_bar_line_stays_in_the_pattern_when_no_switch_is_coming() {
    for cancelled in [false, true] {
        let mut rig = recording(1000);
        if cancelled {
            rig.act(ChoosePattern(1)).render(1000).act(ChoosePattern(0));
        }
        rig.render(95_000 - rig.left.len());
        rig.act(PlayVoice { track: SNARE });
        assert_eq!(steps_in(&rig, 0, SNARE), [0]);
        assert_eq!(steps_in(&rig, 1, SNARE), [0; 0]);
        rig.render(100_000);
        assert_eq!(hits_on(&rig, SNARE), [(95_000, None), (192_000, Some(0))]);
    }
}

#[test]
fn a_hit_leaves_out_nothing_in_a_pattern_that_it_was_not_recorded_in() {
    // The snare is on the first step of both patterns. After a hit that snaps
    // forward to it, the other pattern is chosen, so its snare still sounds.
    for (queued, then) in [(0, 1), (1, 0)] {
        let mut rig = Rig::with_block(48_000.0, 100);
        for pattern in [1, 0] {
            rig.act(ChoosePattern(pattern)).track_steps(SNARE, &[0]);
        }
        rig.act(ToggleRecording).act(Play).render(1000);
        rig.act(ChoosePattern(queued)).render(94_000);
        rig.act(PlayAccent { track: SNARE });
        assert_eq!(
            rig.controller.state().queued,
            Some(1).filter(|&p| p == queued)
        );
        rig.act(ChoosePattern(then)).render(2000);
        let hits = [(0, Some(0)), (95_000, None), (96_000, Some(0))];
        assert_eq!(hits_on(&rig, SNARE), hits);
        assert_eq!(rig.controller.state().pattern, then);
    }
}

#[test]
fn a_take_goes_on_across_a_switch_and_is_one_undo_step() {
    let mut rig = Rig::with_block(48_000.0, 100);
    rig.act(SetTempo(120.5)).act(SetTempo(120.0));
    let before = project(&rig);
    rig.act(ToggleRecording).act(Play).render(100);
    tap(&mut rig, KICK);
    rig.act(ChoosePattern(4));
    // Up to the middle of the second bar.
    for _ in 0..24 {
        tap(&mut rig, SNARE);
    }
    assert!(rig.controller.state().recording);
    assert_eq!(rig.controller.state().pattern, 4);
    assert_eq!(steps_in(&rig, 0, KICK), [0]);
    assert_eq!(steps_in(&rig, 0, SNARE), (1..16).collect::<Vec<_>>());
    assert_eq!(steps_in(&rig, 4, SNARE), (0..9).collect::<Vec<_>>());
    let after = project(&rig);

    rig.act(Undo);
    assert_eq!(project(&rig), before);
    // The user is told about the pattern that isn't shown.
    assert_eq!(rig.controller.take_changed_unseen(), [0]);
    rig.act(Redo).act(Stop);
    assert_eq!(project(&rig), after);
    // Stopped, there are changes in the shown pattern, so it stays.
    rig.act(Undo);
    assert_eq!(rig.controller.state().pattern, 4);
    assert_eq!(project(&rig), before);
}

#[test]
fn hits_near_a_switch_never_double_or_get_lost_at_any_latency() {
    // Every frame of the last step and the first one of the bar, in steps, and
    // with a choice made only just before the hit.
    for latency in [0, 700, 6500] {
        for played_at in (90_500..102_000).step_by(300) {
            let mut rig = Rig::with_block(48_000.0, 100);
            rig.latency = latency;
            rig.act(ToggleRecording).act(Play);
            rig.render(played_at + latency - 100);
            rig.act(ChoosePattern(1)).render(100);
            rig.act(PlayVoice { track: SNARE }).render(300_000);
            let recorded: Vec<_> = (0..2)
                .flat_map(|pattern| {
                    steps_in(&rig, pattern, SNARE)
                        .into_iter()
                        .map(move |s| (pattern, s))
                })
                .collect();
            assert_eq!(recorded.len(), 1, "at {played_at}, latency {latency}");
            // The first pass after the hit is on the next pass of that step,
            // more than half a bar later.
            let hits = hits_on(&rig, SNARE);
            let by_hand = hits[0].0;
            assert_eq!(hits[0].1, None);
            for hit in &hits[1..] {
                assert!(hit.0 > by_hand + 48_000, "{hits:?}, latency {latency}");
            }
        }
    }
}

#[test]
fn a_hit_that_takes_the_place_of_a_ratchet_in_the_coming_pattern_leaves_out_all_of_it_once() {
    let mut rig = Rig::with_block(48_000.0, 100);
    // The last step of the first pattern has a ratchet too, which goes on.
    for (pattern, step) in [(1, 0), (0, 15)] {
        rig.act(ChoosePattern(pattern)).track_steps(SNARE, &[step]);
        rig.act(SetRatchet {
            track: SNARE,
            step,
            ratchet: 2,
        });
    }
    rig.act(ToggleRecording).act(Play).render(1000);
    rig.act(ChoosePattern(1)).render(93_100 - 1000 + 100);
    rig.act(PlayVoice { track: SNARE }).render(103_000);
    let expected = [
        (90_000, Some(15)),
        (93_000, Some(15)),
        (93_200, None),
        (192_000, Some(0)),
        (195_000, Some(0)),
    ];
    assert_eq!(hits_on(&rig, SNARE), expected);
}
