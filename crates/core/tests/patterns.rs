//! 16 patterns, and switching between them live.
//!
//! At 120 BPM and 48 kHz a step lasts 6000 samples and a bar 96 000.

mod common;
use common::*;
use runpukone_core::Action::*;
use runpukone_core::{Knob, PATTERNS, Project};

fn project(rig: &Rig) -> Project {
    rig.controller.state().project.clone()
}

/// The pattern that is shown, and the one that is queued.
fn patterns(rig: &Rig) -> (usize, Option<usize>) {
    let state = rig.controller.state();
    (state.pattern, state.queued)
}

/// The (frame, step) of every hit on a track.
fn hits_on(rig: &Rig, track: usize) -> Vec<(u64, usize)> {
    let hits = rig.hits.iter().filter(|hit| hit.track == track);
    hits.map(|hit| (hit.frame, hit.step.unwrap())).collect()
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

/// Which track played at the start of each bar.
fn bars(rig: &Rig) -> Vec<(u64, usize)> {
    rig.hits.iter().map(|hit| (hit.frame, hit.track)).collect()
}

#[test]
fn each_pattern_has_its_own_steps_and_track_lengths() {
    let mut rig = Rig::new(48_000.0);
    for pattern in 0..PATTERNS {
        rig.act(ChoosePattern(pattern));
        assert_eq!(patterns(&rig), (pattern, None));
        rig.steps(&[pattern])
            .act(SetVelocity {
                track: KICK,
                step: pattern,
                velocity: 1 + pattern as u8,
            })
            .act(SetTrackLength {
                track: SNARE,
                length: 1 + pattern,
            });
    }
    for pattern in 0..PATTERNS {
        rig.act(ChoosePattern(pattern));
        let shown = rig.controller.state().shown_pattern();
        let kicks = shown.tracks[KICK].steps.iter().enumerate();
        let on: Vec<_> = kicks
            .filter(|(_, step)| step.on)
            .map(|(at, step)| (at, step.velocity))
            .collect();
        assert_eq!(on, [(pattern, 1 + pattern as u8)]);
        assert_eq!(shown.tracks[SNARE].length, 1 + pattern);
    }
}

#[test]
fn a_pattern_chosen_while_stopped_is_the_one_that_plays() {
    let mut rig = one_voice_each();
    rig.act(ChoosePattern(SNARE)).act(Play).render(97_000);
    assert_eq!(bars(&rig), [(0, SNARE), (96_000, SNARE)]);
    // Also when chosen after playing and stopping.
    rig.act(Stop).act(ChoosePattern(TOM)).act(Play);
    rig.hits.clear();
    rig.render(1000);
    assert_eq!(bars(&rig), [(97_000, TOM)]);
}

#[test]
fn a_pattern_chosen_during_playback_starts_at_the_end_of_the_bar() {
    // Right after the bar has started, in the middle, and just before the end.
    for chosen_at in [1000, 40_000, 95_000, 96_000] {
        let mut rig = one_voice_each();
        rig.act(Play).render(chosen_at);
        rig.act(ChoosePattern(SNARE));
        assert_eq!(patterns(&rig), (KICK, Some(SNARE)));
        rig.render(96_000 - chosen_at);
        assert_eq!(patterns(&rig), (KICK, Some(SNARE)));
        rig.render(1000);
        assert_eq!(patterns(&rig), (SNARE, None));
        rig.render(96_000);
        let expected = [(0, KICK), (96_000, SNARE), (192_000, SNARE)];
        assert_eq!(bars(&rig), expected, "chosen at {chosen_at}");
    }
    // Too late for this bar.
    let mut rig = one_voice_each();
    rig.act(Play).render(97_000).act(ChoosePattern(SNARE));
    rig.render(96_000);
    assert_eq!(bars(&rig), [(0, KICK), (96_000, KICK), (192_000, SNARE)]);
}

#[test]
fn every_track_restarts_from_step_1_whatever_the_track_lengths() {
    let mut rig = Rig::new(48_000.0);
    let lengths = [[16, 12, 5, 7, 1, 3, 11, 15], [5, 16, 7, 12, 9, 1, 13, 2]];
    for (pattern, lengths) in lengths.into_iter().enumerate() {
        rig.act(ChoosePattern(pattern));
        for (track, length) in lengths.into_iter().enumerate() {
            rig.act(SetTrackLength { track, length });
        }
        // No open hi-hat, which the closed one would replace.
        for track in [0, 1, 2, 3, 5, 6, 7] {
            rig.track_steps(track, &(0..16).collect::<Vec<_>>());
        }
    }
    // Two bars of pattern 1, two of pattern 2, and back.
    rig.act(ChoosePattern(0)).act(Play).render(100_000);
    rig.act(ChoosePattern(1)).render(192_000);
    rig.act(ChoosePattern(0)).render(160_000);
    let bar = 96_000;
    let step_at = |track, frame| {
        let mut hits = hits_on(&rig, track).into_iter();
        hits.find(|hit| hit.0 == frame).expect("a hit").1
    };
    let steps_at = |frame| [0, 1, 2, 3, 5, 6, 7].map(|track| step_at(track, frame));
    assert_eq!(steps_at(bar), [0, 4, 1, 2, 1, 5, 1]);
    // The last steps before the switch, and the first after it.
    assert_eq!(steps_at(2 * bar - 6000), [15, 7, 1, 3, 1, 9, 1]);
    assert_eq!(steps_at(2 * bar), [0; 7]);
    // Pattern 2 carries on over its own bar line.
    assert_eq!(steps_at(3 * bar), [1, 0, 2, 4, 0, 3, 0]);
    assert_eq!(steps_at(4 * bar), [0; 7]);
    assert_eq!(steps_at(4 * bar + 6 * 6000), [6, 6, 1, 6, 0, 6, 6]);
    for track in [0, 1, 2, 3, 5, 6, 7] {
        let frames: Vec<_> = hits_on(&rig, track).iter().map(|hit| hit.0).collect();
        let steps = (rig.left.len() as u64).div_ceil(6000);
        let expected: Vec<_> = (0..steps).map(|step| step * 6000).collect();
        assert_eq!(frames, expected, "no step lost or doubled");
    }
}

#[test]
fn playheads_show_the_new_pattern_from_its_first_step() {
    let mut rig = Rig::with_block(48_000.0, 1000);
    let track = KICK;
    rig.act(SetTrackLength { track, length: 7 });
    rig.act(ChoosePattern(1));
    rig.act(SetTrackLength { track, length: 3 });
    rig.act(ChoosePattern(0)).act(Play).render(97_000);
    rig.act(ChoosePattern(1));
    let playhead = |rig: &Rig| rig.controller.state().playheads.unwrap()[KICK];
    // The 17th step since the start, and then the 32nd.
    assert_eq!(playhead(&rig), 2);
    rig.render(94_000);
    assert_eq!((patterns(&rig), playhead(&rig)), ((0, Some(1)), 3));
    rig.render(2000);
    assert_eq!((patterns(&rig), playhead(&rig)), ((1, None), 0));
    rig.render(24_000);
    assert_eq!((patterns(&rig), playhead(&rig)), ((1, None), 1));
}

#[test]
fn choosing_again_before_the_end_of_the_bar_replaces_the_queued_pattern() {
    let mut rig = one_voice_each();
    rig.act(Play).render(50_000);
    for pattern in [SNARE, TOM, CLAP, CLAP] {
        rig.act(ChoosePattern(pattern)).render(1000);
        assert_eq!(patterns(&rig), (KICK, Some(pattern)));
    }
    rig.render(96_000);
    assert_eq!(bars(&rig), [(0, KICK), (96_000, CLAP)]);
}

#[test]
fn choosing_the_playing_pattern_cancels_the_queued_one() {
    let mut rig = one_voice_each();
    rig.act(Play).render(50_000);
    rig.act(ChoosePattern(SNARE)).render(1000);
    rig.act(ChoosePattern(KICK));
    assert_eq!(patterns(&rig), (KICK, None));
    rig.render(96_000);
    assert_eq!(bars(&rig), [(0, KICK), (96_000, KICK)]);
}

#[test]
fn choosing_the_playing_pattern_again_changes_nothing() {
    let play = |choose: bool| {
        let mut rig = Rig::with_block(48_000.0, 1000);
        rig.all_steps().act(SetTrackLength {
            track: SNARE,
            length: 7,
        });
        rig.act(Play).render(50_000);
        if choose {
            rig.act(ChoosePattern(0));
        }
        rig.render(100_000);
        rig
    };
    // A track that doesn't fit the bar goes on across it.
    let (chosen, left_alone) = (play(true), play(false));
    assert_eq!(chosen.hits, left_alone.hits);
    assert_eq!(chosen.controller.state(), left_alone.controller.state());
}

#[test]
fn the_shown_pattern_is_the_one_being_heard_and_not_the_one_being_rendered() {
    let mut rig = one_voice_each();
    rig.latency = 10_000;
    rig.act(Play).render(90_000).act(ChoosePattern(SNARE));
    // The switch, on frame 96 000, has been rendered but not heard.
    rig.render(15_000);
    assert_eq!(patterns(&rig), (KICK, Some(SNARE)));
    // An edit goes to the pattern that is shown.
    rig.track_steps(COWBELL, &[5]);
    assert!(project(&rig).patterns[KICK].tracks[COWBELL].steps[5].on);

    // Too late to take the switch back, so the pattern chosen comes after it.
    rig.act(ChoosePattern(KICK));
    assert_eq!(patterns(&rig), (KICK, Some(SNARE)));
    rig.render(1000);
    assert_eq!(patterns(&rig), (SNARE, Some(KICK)));
    rig.render(97_000);
    assert_eq!(patterns(&rig), (KICK, None));
    let first_steps: Vec<_> = bars(&rig).into_iter().filter(|hit| hit.1 != 7).collect();
    let expected = [(0, KICK), (96_000, SNARE), (192_000, KICK)];
    assert_eq!(first_steps, expected);
}

#[test]
fn a_pattern_chosen_right_after_play_waits_for_the_end_of_the_bar_too() {
    let mut rig = one_voice_each();
    rig.act(Play).act(ChoosePattern(SNARE));
    assert_eq!(patterns(&rig), (KICK, Some(SNARE)));
    rig.render(97_000);
    assert_eq!(bars(&rig), [(0, KICK), (96_000, SNARE)]);
}

#[test]
fn a_choice_too_late_for_the_bar_line_comes_after_the_switch_that_is_on_its_way() {
    // From built-in speakers to longer than a bar.
    for latency in [500, 9600, 100_000] {
        for (chosen, then) in [(TOM, Some(TOM)), (KICK, Some(KICK)), (SNARE, None)] {
            let mut rig = one_voice_each();
            rig.latency = latency;
            rig.act(Play).render(90_000).act(ChoosePattern(SNARE));
            // The bar line, on frame 96 000, is heard 200 frames from now.
            rig.render(95_800 + latency - 90_000);
            rig.act(ChoosePattern(chosen));
            let name = format!("{chosen} chosen with a latency of {latency}");
            assert_eq!(patterns(&rig), (KICK, Some(SNARE)), "{name}");
            rig.render(1000);
            assert_eq!(patterns(&rig), (SNARE, then), "{name}");
        }
    }
}

#[test]
fn a_choice_counts_a_switch_that_was_rendered_a_moment_ago() {
    let mut rig = one_voice_each();
    rig.latency = 1000;
    rig.act(Play).render(95_000).act(ChoosePattern(SNARE));
    // The interface hasn't been told of this yet.
    rig.renderer.render(&mut [0.0; 1500], &mut [0.0; 1500]);
    rig.act(ChoosePattern(TOM));
    assert_eq!(patterns(&rig), (KICK, Some(SNARE)));
}

/// Checks at every moment from now on that the state says what is really heard,
/// and what is heard after it. Every step of pattern 1 must have a kick, of
/// pattern 2 a snare, and so on.
fn assert_state_is_true(rig: &mut Rig, name: &str) {
    let mut states = vec![];
    // Far enough for whatever is queued to be heard.
    let mut state_now = |rig: &Rig| {
        let state = rig.controller.state();
        let heard = rig.left.len().saturating_sub(rig.latency) as u64;
        states.push((heard, state.playing_pattern.unwrap(), state.queued));
    };
    state_now(rig);
    for _ in 0..(rig.latency + 4 * 28_800) / 500 {
        rig.render(500);
        state_now(rig);
    }
    let heard = bars(rig);
    for (now, playing, queued) in states {
        let coming = heard.partition_point(|hit| hit.0 <= now);
        // Until the first hit is heard, that is the one being waited for.
        let (first, after) = heard[coming.saturating_sub(1)..].split_first().unwrap();
        let next = after
            .iter()
            .map(|hit| hit.1)
            .find(|&track| track != first.1);
        assert_eq!((playing, queued), (first.1, next), "{name}, {now} heard");
    }
}

#[test]
fn what_plays_and_what_is_queued_are_always_what_is_really_heard() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("beat");
    let new_rig = |latency| {
        let mut rig = Rig::with_block(48_000.0, 500);
        rig.latency = latency;
        for track in 0..8 {
            rig.act(ChoosePattern(track));
            rig.track_steps(track, &(0..16).collect::<Vec<_>>());
        }
        // The fastest tempo, at which a bar lasts 28 800 frames.
        rig.act(SetTempo(400.0)).act(ChoosePattern(0));
        rig
    };
    new_rig(0).controller.save(&path).unwrap();
    let mut random = 1u32;
    let mut roll = |sides: usize| {
        random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (random >> 16) as usize % sides
    };
    for round in 0..200 {
        let latency = [100, 480, 9600, 40_000][round % 4];
        let mut rig = new_rig(latency);
        rig.act(Play);
        let mut name = format!("round {round}, latency {latency}");
        for _ in 0..1 + roll(6) {
            // Some choices are made in the same moment.
            if roll(3) > 0 {
                rig.render(500 * roll(80));
            }
            let action = match roll(12) {
                0 => Play,
                1 => Stop,
                2 => ShowPattern(roll(8)),
                3 => FollowPlayback,
                4 => {
                    rig.controller.open(&path).unwrap();
                    // What is still to be heard of the old one is left out.
                    rig.hits.clear();
                    name += ", Open";
                    continue;
                }
                _ => ChoosePattern(roll(3)),
            };
            name += &format!(", {} {action:?}", rig.left.len());
            rig.act(action);
            if matches!(action, Stop) {
                let state = rig.controller.state();
                assert_eq!((state.playing_pattern, state.queued), (None, None));
                rig.act(Play);
            }
            if matches!(action, Play | Stop) {
                rig.hits.clear();
            }
        }
        assert_state_is_true(&mut rig, &name);
    }
}

#[test]
fn stopping_or_playing_from_the_start_goes_to_the_queued_pattern_at_once() {
    // Whether or not the switch has been rendered by then.
    for latency in [0, 10_000] {
        for restart in [false, true] {
            let mut rig = one_voice_each();
            rig.latency = latency;
            rig.act(Play).render(90_000).act(ChoosePattern(SNARE));
            rig.render(5000 + latency);
            assert_eq!(patterns(&rig), (KICK, Some(SNARE)));
            if !restart {
                rig.act(Stop);
                assert_eq!(patterns(&rig), (SNARE, None));
                rig.render(1000);
            }
            rig.hits.clear();
            let start = rig.left.len() as u64;
            rig.act(Play);
            assert_eq!(patterns(&rig), (SNARE, None));
            rig.render(100_000);
            assert_eq!(patterns(&rig), (SNARE, None));
            let expected = [(start, SNARE), (start + 96_000, SNARE)];
            assert_eq!(bars(&rig), expected);
        }
    }
}

#[test]
fn a_switch_lands_exactly_on_the_bar_line_with_swing() {
    let play = |block| {
        let mut rig = Rig::with_block(44_100.0, block);
        rig.act(SetTempo(133.0)).act(SetSwing(67.0));
        for pattern in 0..2 {
            rig.act(ChoosePattern(pattern)).steps(&[0, 15]);
        }
        rig.act(ChoosePattern(0)).act(Play).render(70_000);
        rig.act(ChoosePattern(1)).render(100_000);
        hits_on(&rig, KICK)
    };
    // A step lasts 44 100 * 60 / 133 / 4 = 4973.684 samples. Step 16 is swung,
    // so it starts 14 + 2 * 0.67 steps into the bar.
    let expected = [
        (0, 0),
        (76_296, 15),
        (79_579, 0),
        (155_875, 15),
        (159_158, 0),
    ];
    for block in [1, 7, 256, 1000, 70_000] {
        assert_eq!(play(block), expected, "blocks of {block}");
    }
}

/// Plays with changes of tempo, swing and sample rate on the way, and patterns
/// chosen in some of the bars. The patterns have the same steps.
fn play_with_changes(switch: bool, block: usize) -> Rig {
    let mut rig = Rig::with_block(48_000.0, block);
    for pattern in 0..PATTERNS {
        rig.act(ChoosePattern(pattern)).all_steps();
    }
    rig.act(ChoosePattern(0)).act(Play);
    for i in 0..60 {
        match i % 6 {
            0 => rig.act(SetTempo(97.3 + 2.0 * i as f64)),
            2 => rig.act(SetSwing(50.0 + (i * 7 % 26) as f64)),
            4 => {
                let rates = [44_100.0, 48_000.0, 96_000.0];
                rig.renderer.set_sample_rate(rates[i / 6 % 3]);
                &mut rig
            }
            _ if switch => rig.act(ChoosePattern(i * 5 % PATTERNS)),
            _ => &mut rig,
        };
        rig.render(17_000);
    }
    rig
}

#[test]
fn a_switch_moves_no_step_and_cuts_off_no_sound() {
    for block in [100, 1000, 17_000] {
        let switched = play_with_changes(true, block);
        assert_ne!(switched.controller.state().pattern, 0);
        let stayed = play_with_changes(false, block);
        assert_eq!(switched.hits, stayed.hits);
        assert!(switched.left == stayed.left && switched.right == stayed.right);
    }
}

#[test]
fn the_kit_tempo_swing_and_silencing_are_the_same_in_every_pattern() {
    let mut rig = Rig::new(48_000.0);
    rig.act(SetTempo(99.0))
        .act(SetSwing(60.0))
        .act(ToggleMute { track: SNARE })
        .act(SetKnob {
            track: KICK,
            knob: Knob::Tune,
            value: 5.0,
        });
    let before = project(&rig);
    rig.act(ChoosePattern(9));
    assert_eq!(project(&rig), before);
}

#[test]
#[should_panic(expected = "no pattern 16")]
fn there_is_no_pattern_beyond_the_last() {
    Rig::new(48_000.0).act(ChoosePattern(PATTERNS));
}

#[test]
fn choosing_a_pattern_is_neither_an_edit_nor_an_undo_step() {
    let mut rig = Rig::with_block(48_000.0, 1000);
    rig.steps(&[0]).act(Undo);
    rig.act(ChoosePattern(3)).act(Play).act(ChoosePattern(4));
    rig.render(97_000).act(Stop);
    assert_eq!(patterns(&rig), (4, None));
    assert!(!rig.controller.has_unsaved_changes());
    // What was undone can still be redone.
    rig.act(Redo);
    assert!(project(&rig).patterns[0].tracks[KICK].steps[0].on);
}

#[test]
fn undo_while_stopped_shows_the_pattern_that_it_changes() {
    let mut rig = Rig::new(48_000.0);
    rig.act(ChoosePattern(2)).steps(&[0]);
    rig.act(ChoosePattern(5)).steps(&[0]).act(SetTempo(90.0));
    rig.act(ChoosePattern(7));
    // The tempo is no pattern's own, so there is nowhere to go.
    for (action, shown) in [
        (Undo, 7),
        (Undo, 5),
        (Undo, 2),
        (Undo, 2),
        (Redo, 2),
        (Redo, 5),
        (Redo, 5),
    ] {
        rig.act(action);
        assert_eq!(patterns(&rig), (shown, None), "{action:?}");
        assert_eq!(rig.controller.take_changed_unseen(), [0; 0]);
    }
}

#[test]
fn undo_during_playback_says_which_other_pattern_it_changes() {
    let mut rig = one_voice_each();
    rig.act(Play).render(1000);
    rig.act(ChoosePattern(3)).act(Undo);
    // It took back the cowbell in pattern 8.
    assert_eq!(patterns(&rig), (0, Some(3)));
    assert_eq!(rig.controller.take_changed_unseen(), [7]);
    assert_eq!(rig.controller.take_changed_unseen(), [0; 0]);
    rig.act(Redo);
    assert_eq!(rig.controller.take_changed_unseen(), [7]);
    // What is shown needs no telling.
    rig.steps(&[4]).act(Undo);
    assert_eq!(rig.controller.take_changed_unseen(), [0; 0]);
    // And the change is heard once its pattern plays.
    rig.act(Undo).act(ChoosePattern(COWBELL)).render(100_000);
    assert_eq!(patterns(&rig), (COWBELL, None));
    assert_eq!(bars(&rig), [(0, KICK)]);
}

/// A file with a full project: every step of every track in all patterns, but
/// in each pattern a track of its own is left out. Everything else is changed
/// too, except the tempo.
fn save_full_project(path: &std::path::Path) -> Project {
    let mut rig = Rig::new(48_000.0);
    for pattern in 0..PATTERNS {
        rig.act(ChoosePattern(pattern)).all_steps();
        let track = pattern % 8;
        rig.track_steps(track, &(0..16).collect::<Vec<_>>());
        for track in 0..8 {
            let length = 1 + (pattern + track) % 16;
            rig.act(SetTrackLength { track, length });
            for step in 0..16 {
                let velocity = (1 + 7 * step + pattern) as u8;
                rig.act(SetVelocity {
                    track,
                    step,
                    velocity,
                });
            }
        }
    }
    for track in 0..8 {
        for &knob in Knob::of(track) {
            let value = (knob.default() + *knob.range().end()) / 2.0;
            rig.act(SetKnob { track, knob, value });
        }
        // Heard all the same, because every track is soloed.
        rig.act(ToggleMute { track }).act(ToggleSolo { track });
        rig.act(ToggleMute { track });
    }
    rig.controller.save(path).unwrap();
    project(&rig)
}

#[test]
fn a_full_project_opened_during_playback_takes_over_all_at_once_and_in_full() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("full");
    let full = save_full_project(&path);
    // The queue to the renderer is filled further and further first, by less at
    // a time than what the project takes, until the project no longer fits, and
    // then a few times more, until nothing does.
    let mut waits = 0;
    for waiting in (0..).step_by(20) {
        let mut rig = Rig::with_block(48_000.0, 500);
        rig.act(ChoosePattern(6))
            .steps(&(0..16).collect::<Vec<_>>());
        // A step starts in the first block after the opening.
        rig.act(Play).render(29_800).act(ChoosePattern(9));
        for _ in 0..waiting {
            rig.act(PlayVoice { track: COWBELL });
        }
        rig.controller.open(&path).unwrap();
        assert!(rig.controller.state().playing);
        assert_eq!(patterns(&rig), (0, None));
        rig.render(7000);
        // Every step so far was wholly of the one project or of the other.
        let mut had_to_wait = false;
        for step in 0..=6 {
            let hits = rig.hits.iter().filter(|hit| hit.frame == 6000 * step);
            let from_pattern = hits.filter(|hit| hit.step.is_some());
            let tracks: Vec<_> = from_pattern.map(|hit| hit.track).collect();
            // No kick, and no open hi-hat because of the closed one.
            let new = tracks == [1, 2, 3, 5, 6, 7];
            let old = tracks == [KICK];
            let expected = match step {
                0..5 => old,
                5 => old || new,
                _ => new,
            };
            assert!(expected, "{waiting} waiting, step {step}: {tracks:?}");
            had_to_wait |= step == 5 && old;
        }
        waits += u32::from(had_to_wait);
        match waits {
            1 => {}
            6 => return,
            _ => continue,
        }
        assert!(waiting > 0, "an empty queue has room for it");

        // From here on it plays like the same project opened in peace.
        let mut peaceful = Rig::with_block(48_000.0, 500);
        peaceful.controller.open(&path).unwrap();
        peaceful.render(36_800);
        for rig in [&mut rig, &mut peaceful] {
            assert_eq!(project(rig), full);
            rig.act(Stop).render(1000);
            rig.hits.clear();
            rig.act(SetTempo(240.0)).act(Play);
            for pattern in 0..PATTERNS {
                rig.act(ChoosePattern(pattern)).render(48_000);
            }
        }
        assert_eq!(rig.hits, peaceful.hits);
    }
}

#[test]
fn a_project_opened_or_started_shows_its_first_pattern() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("beat");
    one_voice_each().controller.save(&path).unwrap();
    for playing in [false, true] {
        // How far the renderer is ahead: not at all, or past a switch that
        // nobody has heard.
        for latency in [0, 20_000] {
            let mut rig = one_voice_each();
            rig.latency = latency;
            rig.act(ChoosePattern(4));
            if playing {
                rig.act(Play).render(90_000).act(ChoosePattern(5));
                rig.render(10_000);
            }
            // The controller doesn't know of this step yet.
            rig.renderer.render(&mut [0.0; 3000], &mut [0.0; 3000]);
            rig.controller.open(&path).unwrap();
            rig.hits.clear();
            for _ in 0..50 {
                assert_eq!(patterns(&rig), (0, None));
                rig.render(1000);
            }
            if playing {
                // The place in the bar is kept, and patterns switch as usual.
                rig.render(40_000).act(ChoosePattern(SNARE)).render(120_000);
                assert_eq!(patterns(&rig), (SNARE, None));
                let since: Vec<_> = bars(&rig)
                    .into_iter()
                    .filter(|hit| hit.0 > 100_000)
                    .collect();
                assert_eq!(since, [(192_000, KICK), (288_000, SNARE)]);
            }
        }
    }
}

#[test]
fn a_pattern_of_more_edits_than_the_queue_holds_arrives_in_full() {
    let mut rig = Rig::with_block(48_000.0, 1000);
    for pattern in 0..PATTERNS {
        rig.act(ChoosePattern(pattern)).all_steps();
    }
    for _ in 0..16 * 8 * PATTERNS {
        rig.act(Undo);
    }
    // Only the latest 1000 edits can be undone, so some steps are left.
    let left = project(&rig).patterns.map(|pattern| {
        let steps = pattern.tracks.iter().flat_map(|track| track.steps);
        steps.filter(|step| step.on).count()
    });
    assert_eq!(left.iter().sum::<usize>(), 16 * 8 * PATTERNS - 1000);
    for (pattern, left) in left.into_iter().enumerate() {
        rig.act(ChoosePattern(pattern)).act(Play);
        rig.hits.clear();
        rig.render(96_000).act(Stop).render(1000);
        // An open hi-hat doesn't sound together with a closed one.
        let steps = project(&rig).patterns[pattern].tracks;
        let both = (0..16).filter(|&step| steps[3].steps[step].on && steps[4].steps[step].on);
        assert_eq!(rig.hits.len(), left - both.count(), "pattern {pattern}");
    }
}

/// Turns on a step with this ratchet and velocity in the shown pattern.
fn ratchet_step(rig: &mut Rig, track: usize, step: usize, ratchet: u8, velocity: u8) {
    rig.track_steps(track, &[step])
        .act(SetRatchet {
            track,
            step,
            ratchet,
        })
        .act(SetVelocity {
            track,
            step,
            velocity,
        });
}

#[test]
fn a_ratchet_on_the_last_step_before_a_switch_ends_and_the_new_pattern_starts_in_time() {
    // The other pattern's step with the same place is off, or has another
    // ratchet and velocity, in both directions.
    for others_on in [false, true] {
        for block in [1, 256, 1000] {
            let mut rig = Rig::with_block(48_000.0, block);
            ratchet_step(&mut rig, KICK, 15, 4, 40);
            rig.act(ChoosePattern(1));
            ratchet_step(&mut rig, KICK, 0, 3, 90);
            if others_on {
                ratchet_step(&mut rig, KICK, 15, 2, 91);
                rig.act(ChoosePattern(0));
                ratchet_step(&mut rig, KICK, 0, 1, 41);
            }
            rig.act(ChoosePattern(0)).act(Play).render(90_100);
            rig.act(ChoosePattern(1)).render(20_000);
            let hits: Vec<_> = rig.hits.iter().map(|h| (h.frame, h.velocity)).collect();
            let mut expected = vec![
                (90_000, 40),
                (91_500, 40),
                (93_000, 40),
                (94_500, 40),
                (96_000, 90),
                (98_000, 90),
                (100_000, 90),
            ];
            if others_on {
                expected.insert(0, (0, 41));
            }
            assert_eq!(hits, expected, "blocks of {block}");
        }
    }
}

#[test]
fn a_swung_ratchet_before_a_switch_ends_on_the_bar_line() {
    let mut rig = Rig::with_block(48_000.0, 100);
    ratchet_step(&mut rig, KICK, 15, 3, 40);
    rig.act(ChoosePattern(1));
    ratchet_step(&mut rig, KICK, 0, 2, 90);
    rig.act(ChoosePattern(0)).act(SetSwing(75.0));
    rig.act(Play).render(1000).act(ChoosePattern(1));
    rig.render(110_000);
    // Step 16 starts half a step late and is half as long as others, and step 1
    // is one and a half times as long.
    let expected = [93_000, 94_000, 95_000, 96_000, 100_500];
    assert_eq!(rig.hit_frames(), expected);
}

#[test]
fn an_edit_to_the_pattern_still_being_heard_leaves_the_new_one_s_ratchet_alone() {
    let mut rig = Rig::with_block(48_000.0, 100);
    rig.latency = 3000;
    for pattern in [1, 0] {
        rig.act(ChoosePattern(pattern));
        ratchet_step(&mut rig, KICK, 0, 4, 90);
    }
    rig.act(Play).render(1000).act(ChoosePattern(1));
    // Rendered to the middle of the new pattern's first ratchet.
    rig.render(97_100 - 1000);
    assert_eq!(patterns(&rig), (0, Some(1)));
    rig.steps(&[0]).render(10_000);
    let after = rig.hit_frames().split_off(4);
    assert_eq!(after, [96_000, 97_500, 99_000, 100_500]);
}

#[test]
fn hi_hats_on_either_side_of_a_switch_do_not_silence_each_other() {
    // A closed hi-hat on the last step, and an open one on the first.
    let mut rig = Rig::with_block(48_000.0, 100);
    ratchet_step(&mut rig, CLOSED_HAT, 15, 2, 40);
    rig.act(ChoosePattern(1));
    ratchet_step(&mut rig, OPEN_HAT, 0, 2, 90);
    rig.act(ChoosePattern(0)).act(Play).render(1000);
    rig.act(ChoosePattern(1)).render(110_000);
    let expected = [
        (90_000, CLOSED_HAT),
        (93_000, CLOSED_HAT),
        (96_000, OPEN_HAT),
        (99_000, OPEN_HAT),
    ];
    assert_eq!(bars(&rig), expected);
}

#[test]
fn a_ratchet_ends_when_another_project_is_opened() {
    let mut rig = Rig::with_block(48_000.0, 100);
    ratchet_step(&mut rig, KICK, 0, 4, 40);
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("beat");
    rig.controller.save(&path).unwrap();
    rig.act(Play).render(2000);
    rig.controller.open(&path).unwrap();
    rig.render(100_000);
    // Two of four, and then the new project's on the next pass.
    let expected = [0, 1500, 96_000, 97_500, 99_000, 100_500];
    assert_eq!(rig.hit_frames(), expected);
}

#[test]
fn each_pattern_has_its_own_probabilities() {
    let mut rig = Rig::with_block(48_000.0, 1000);
    for (pattern, probability) in [(1, 0), (0, 100)] {
        rig.act(ChoosePattern(pattern)).steps(&[0, 15]);
        for step in [0, 15] {
            rig.act(SetProbability {
                track: KICK,
                step,
                probability,
            });
        }
    }
    rig.act(Play).render(1000);
    rig.act(ChoosePattern(1)).render(96_000);
    rig.act(ChoosePattern(0)).render(96_000);
    assert_eq!(rig.hit_frames(), [0, 90_000, 192_000]);
}
