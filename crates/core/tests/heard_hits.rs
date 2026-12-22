//! Which steps of the shown pattern have had a hit heard, and how long ago.
//! The interface lights them up.
//!
//! At 120 BPM and 48 kHz a step lasts 6000 samples and a bar 96 000.

mod common;
use common::*;
use runpukone_core::Action::*;

/// The steps with a hit that has been heard: track, step, and how many frames
/// ago that was.
fn heard(rig: &Rig) -> Vec<(usize, usize, u64)> {
    let all = (0..8).flat_map(|track| (0..16).map(move |step| (track, step)));
    all.filter_map(|(track, step)| {
        let hit = rig.controller.heard_hit(track, step)?;
        Some((track, step, hit.since))
    })
    .collect()
}

#[test]
fn a_hit_is_reported_once_it_is_heard_and_not_when_it_is_rendered() {
    for latency in [100, 500, 20_000] {
        let mut rig = Rig::with_block(48_000.0, 100);
        rig.latency = latency;
        rig.steps(&[0, 2]).act(Play).render(12_000 + latency - 100);
        assert_eq!(heard(&rig), [(KICK, 0, 11_900)], "latency {latency}");
        rig.render(100);
        let both = [(KICK, 0, 12_000), (KICK, 2, 0)];
        assert_eq!(heard(&rig), both, "latency {latency}");
    }
}

#[test]
fn a_track_that_cannot_be_heard_reports_nothing() {
    let mut rig = Rig::with_block(48_000.0, 100);
    for track in [KICK, SNARE, CLAP] {
        rig.track_steps(track, &[0, 1, 2, 3]);
    }
    rig.act(ToggleMute { track: SNARE }).act(Play).render(200);
    assert_eq!(heard(&rig), [(KICK, 0, 200), (CLAP, 0, 200)]);
    rig.act(ToggleMute { track: SNARE })
        .act(ToggleSolo { track: SNARE })
        .render(6000);
    assert_eq!(heard(&rig), [(SNARE, 1, 200)]);
    // Mute wins over solo.
    rig.act(ToggleMute { track: SNARE }).render(6000);
    assert_eq!(heard(&rig), []);
    // What was played in the meantime wasn't heard.
    rig.act(ToggleMute { track: SNARE })
        .act(ToggleSolo { track: SNARE });
    let expected = [(KICK, 0, 12_200), (SNARE, 1, 6200), (CLAP, 0, 12_200)];
    assert_eq!(heard(&rig), expected);
}

#[test]
fn unmuting_does_not_report_hits_that_were_rendered_while_muted() {
    let mut rig = Rig::with_block(48_000.0, 100);
    rig.latency = 10_000;
    rig.steps(&[0, 1, 2, 3])
        .act(Play)
        .render(7000)
        .act(ToggleMute { track: KICK })
        .render(6000)
        .act(ToggleMute { track: KICK })
        .render(16_000);
    let expected = [(KICK, 0, 19_000), (KICK, 1, 13_000), (KICK, 3, 1000)];
    assert_eq!(heard(&rig), expected);
}

#[test]
fn only_the_pattern_being_heard_has_hits() {
    let mut rig = Rig::with_block(48_000.0, 100);
    rig.latency = 1000;
    rig.act(ShowPattern(1))
        .steps(&[0, 15])
        .act(ShowPattern(0))
        .act(FollowPlayback)
        .steps(&[0, 15])
        .act(Play)
        .render(900)
        .act(ChoosePattern(1))
        .render(96_000);
    // Pattern 2 is being rendered but isn't heard yet.
    assert_eq!(heard(&rig), [(KICK, 0, 95_900), (KICK, 15, 5900)]);
    rig.act(ShowPattern(1));
    assert_eq!(heard(&rig), []);
    rig.act(FollowPlayback).render(200);
    assert_eq!(rig.controller.state().pattern, 1);
    assert_eq!(heard(&rig), [(KICK, 0, 100)]);
    assert_eq!(rig.controller.heard_hit(KICK, 0).unwrap().gap, None);
    rig.act(ShowPattern(0));
    assert_eq!(heard(&rig), []);
}

#[test]
fn stopping_and_starting_over_leave_nothing_behind() {
    let mut rig = Rig::with_block(48_000.0, 100);
    rig.latency = 1000;
    let on_the_way = |rig: &mut Rig| {
        rig.act(Play).render(6500);
        assert_eq!(heard(rig), [(KICK, 0, 5500)]);
    };
    rig.steps(&[0, 1]);
    on_the_way(&mut rig);
    rig.act(Stop);
    assert_eq!(heard(&rig), []);
    rig.render(2000);
    assert_eq!(heard(&rig), []);

    on_the_way(&mut rig);
    rig.act(Play);
    assert_eq!(heard(&rig), []);
    rig.render(900);
    assert_eq!(heard(&rig), []);

    rig.render(300);
    assert_eq!(heard(&rig), [(KICK, 0, 200)]);

    // Started over before the controller has been told about the hits.
    let (mut left, mut right) = ([0.0; 5000], [0.0; 5000]);
    rig.renderer.render(&mut left, &mut right);
    rig.act(Play);
    rig.controller.update(rig.left.len() as u64 + 5000);
    assert_eq!(heard(&rig), []);
}

#[test]
fn hits_of_a_project_that_was_replaced_are_forgotten() {
    let mut rig = Rig::with_block(48_000.0, 100);
    rig.latency = 1000;
    rig.steps(&[0, 1, 2, 3, 4]).act(Play).render(6500);
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("beat.runpukone");
    rig.controller.save(&file).unwrap();
    assert_eq!(heard(&rig), [(KICK, 0, 5500)]);
    // The hit of step 2 is still on its way, and is the old project's.
    rig.controller.open(&file).unwrap();
    assert_eq!(heard(&rig), []);
    rig.render(6000);
    assert_eq!(heard(&rig), []);

    // One that the controller hasn't been told about yet.
    rig.render(7500);
    assert_eq!(heard(&rig), [(KICK, 2, 7000), (KICK, 3, 1000)]);
    let (mut left, mut right) = ([0.0; 5000], [0.0; 5000]);
    rig.renderer.render(&mut left, &mut right);
    rig.controller.open(&file).unwrap();
    rig.controller.update(25_000);
    assert_eq!(heard(&rig), []);
}

#[test]
fn a_recorded_hit_is_reported_on_its_step_when_it_is_heard() {
    let mut rig = Rig::with_block(48_000.0, 100);
    rig.latency = 1000;
    // On step 2 of a track of 3 steps, played late.
    rig.act(SetTrackLength {
        track: SNARE,
        length: 3,
    })
    .act(ToggleRecording)
    .act(Play)
    .render(4 * 6000 + 3000);
    assert_eq!(heard(&rig), []);
    rig.act(PlayVoice { track: SNARE }).render(900);
    assert_eq!(heard(&rig), []);
    rig.render(200);
    assert_eq!(heard(&rig), [(SNARE, 1, 100)]);

    // On the next step, played early. It is silent when it starts, because the
    // hit has been heard already.
    rig.render(4 * 6000 + 400);
    rig.act(PlayVoice { track: KICK }).render(1100);
    let kick = |rig: &Rig| rig.controller.heard_hit(KICK, 9).unwrap().since;
    assert_eq!(kick(&rig), 100);
    rig.render(3000);
    assert_eq!(rig.controller.state().playheads.unwrap()[KICK], 9);
    assert_eq!(kick(&rig), 3100);
}

#[test]
fn hits_played_by_hand_without_recording_or_on_a_silent_track_belong_to_no_step() {
    let mut rig = Rig::with_block(48_000.0, 100);
    rig.latency = 100;
    rig.act(PlayVoice { track: KICK })
        .act(Play)
        .render(1000)
        .act(PlayVoice { track: KICK })
        .render(1000);
    assert_eq!(heard(&rig), []);
    rig.act(ToggleRecording)
        .act(ToggleMute { track: KICK })
        .act(PlayVoice { track: KICK })
        .act(PlayVoice { track: SNARE })
        .render(1000);
    assert_eq!(heard(&rig), [(SNARE, 0, 900)]);
}

#[test]
fn a_hit_recorded_early_on_a_coming_pattern_is_reported_when_that_is_heard() {
    let mut rig = Rig::with_block(48_000.0, 100);
    rig.latency = 100;
    rig.act(ToggleRecording)
        .act(Play)
        .render(1000)
        .act(ChoosePattern(1))
        .render(94_000)
        .act(PlayVoice { track: KICK })
        .render(1000);
    assert_eq!(rig.controller.state().pattern, 0);
    assert_eq!(heard(&rig), []);
    rig.render(600);
    assert_eq!(rig.controller.state().pattern, 1);
    assert_eq!(heard(&rig), [(KICK, 0, 1500)]);
}

#[test]
fn a_step_without_a_hit_is_not_reported() {
    let mut rig = Rig::with_block(48_000.0, 100);
    rig.latency = 100;
    rig.steps(&[0, 1]).act(Play).render(6500);
    // Turned off, and left outside the track.
    rig.steps(&[0]);
    assert_eq!(heard(&rig), [(KICK, 1, 400)]);
    rig.act(SetTrackLength {
        track: KICK,
        length: 1,
    });
    assert_eq!(heard(&rig), []);
}

#[test]
fn hits_that_were_left_out_are_not_reported() {
    // Every hit heard is a hit that the renderer played, also when probability
    // keeps steps silent and the closed hi-hat takes the place of the open one.
    let mut rig = Rig::with_block(48_000.0, 100);
    rig.latency = 100;
    rig.all_steps();
    for step in 0..16 {
        for track in 0..8 {
            rig.act(SetProbability {
                track,
                step,
                probability: 50,
            });
        }
    }
    rig.act(Play);
    let mut open_hats = 0;
    for step in 0..160 {
        rig.hits.clear();
        rig.render(6000);
        let played: Vec<_> = rig.hits.iter().map(|hit| (hit.track, step % 16)).collect();
        let new = heard(&rig).into_iter().filter(|hit| hit.2 < 6000);
        let new: Vec<_> = new.map(|(track, step, _)| (track, step)).collect();
        assert_eq!(new, played, "step {step}");
        assert!(played.len() < 8);
        open_hats += new.iter().filter(|hit| hit.0 == OPEN_HAT).count();
    }
    assert!((20..60).contains(&open_hats), "{open_hats}");
}

#[test]
fn each_hit_of_a_ratchet_is_reported_and_how_long_after_the_one_before() {
    let mut rig = Rig::with_block(48_000.0, 100);
    rig.latency = 100;
    rig.steps(&[0])
        .act(SetRatchet {
            track: KICK,
            step: 0,
            ratchet: 4,
        })
        .act(SetTrackLength {
            track: KICK,
            length: 2,
        })
        .act(Play);
    let mut seen = vec![];
    // Hits fall on 0, 1500, 3000 and 4500, and again from 12 000 on.
    for frames in [100, 1400, 100, 1500, 1500, 1500, 6000] {
        rig.render(frames);
        let hit = rig.controller.heard_hit(KICK, 0).unwrap();
        seen.push((hit.since, hit.gap));
    }
    let gap = Some(1500);
    let first = [(0, None), (1400, None), (0, gap), (0, gap), (0, gap)];
    assert_eq!(seen, [&first[..], &[(1500, gap), (0, Some(7500))]].concat());
}

#[test]
fn hits_are_reported_in_time_at_both_ends_of_the_tempo_range() {
    // A step lasts 72 000 samples at 10 BPM and 1800 at 400 BPM. The latency is
    // that of Bluetooth headphones, which is five steps at 400 BPM.
    for (bpm, step) in [(10.0, 72_000), (400.0, 1800)] {
        let mut rig = Rig::with_block(48_000.0, 50);
        rig.latency = 9600;
        for on in 0..16 {
            rig.steps(&[on]).act(SetRatchet {
                track: KICK,
                step: on,
                ratchet: 4,
            });
        }
        rig.act(SetTempo(bpm)).act(Play).render(9600);
        // Up to the last hit of step 3, and then on to the next bar.
        rig.render(2 * step + step / 4 * 3);
        let hit = |step| rig.controller.heard_hit(KICK, step);
        let quarter = step as u64 / 4;
        let since = [0, 1, 2, 3].map(|step| hit(step).map(|hit| hit.since));
        let expected = [Some(8 * quarter), Some(4 * quarter), Some(0), None];
        assert_eq!(since, expected, "{bpm} BPM");
        assert_eq!(hit(2).unwrap().gap, Some(quarter));
        rig.render(13 * step + step / 4);
        let first = rig.controller.heard_hit(KICK, 0).unwrap();
        assert_eq!((first.since, first.gap), (0, Some(61 * quarter)));
    }
}
