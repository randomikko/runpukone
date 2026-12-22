//! The interface stops reading reports while its window can't be seen, for
//! longer than there is room for them. When it comes back, everything has to be
//! as if it had been there all the time.

mod common;
use common::*;
use runpukone_core::Action::*;
use runpukone_core::HeardHit;

/// At 48 kHz and 400 BPM.
const STEP: usize = 1800;
const LONG: usize = 1000 * STEP;

/// As many reports as there can be: every step strikes every voice four times.
/// The tracks have different lengths, so that their playheads differ.
fn busy(latency: usize) -> Rig {
    let mut rig = Rig::new(48_000.0);
    rig.latency = latency;
    rig.all_steps();
    for track in 0..8 {
        rig.act(SetTrackLength {
            track,
            length: 16 - track,
        });
        for step in 0..16 {
            rig.act(SetRatchet {
                track,
                step,
                ratchet: 4,
            });
        }
    }
    rig.act(SetTempo(400.0));
    rig
}

/// Renders with nobody reading the reports.
fn render_unseen(rig: &mut Rig, frames: usize) {
    let (mut left, mut right) = (vec![0.0; 256], vec![0.0; 256]);
    let mut remaining = frames;
    while remaining > 0 {
        let some = remaining.min(256);
        rig.renderer.render(&mut left[..some], &mut right[..some]);
        remaining -= some;
    }
    let end = rig.left.len() + frames;
    rig.left.resize(end, 0.0);
    rig.right.resize(end, 0.0);
}

/// The first look after being away, and the first audio after it.
fn come_back(rig: &mut Rig) {
    let heard = rig.left.len().saturating_sub(rig.latency);
    rig.controller.update(heard as u64);
    rig.render(64);
    rig.hits.clear();
}

/// Two beats that are the same, except that nobody saw a long part of the
/// second one.
fn seen_and_unseen(latency: usize) -> [Rig; 2] {
    let [mut seen, mut unseen] = [busy(latency), busy(latency)];
    for rig in [&mut seen, &mut unseen] {
        rig.act(Play).render(10 * STEP);
    }
    seen.render(LONG);
    render_unseen(&mut unseen, LONG);
    [seen, unseen]
}

fn lights(rig: &Rig) -> Vec<Option<HeardHit>> {
    let places = (0..8).flat_map(|track| (0..16).map(move |step| (track, step)));
    places
        .map(|(track, step)| rig.controller.heard_hit(track, step))
        .collect()
}

fn assert_same_for_a_while(seen: &mut Rig, unseen: &mut Rig) {
    for _ in 0..200 {
        assert_eq!(unseen.controller.state(), seen.controller.state());
        assert_eq!(lights(unseen), lights(seen));
        assert_eq!(unseen.hits, seen.hits);
        seen.render(500);
        unseen.render(500);
    }
}

#[test]
fn the_playheads_are_right_before_the_next_step_starts() {
    let mut rig = busy(0);
    rig.act(Play);
    render_unseen(&mut rig, 1000 * STEP + 100);
    come_back(&mut rig);
    // Step 1000 of the beat, on tracks of 16, 15, 14... steps.
    let playheads = rig.controller.state().playheads;
    assert_eq!(playheads, Some([8, 10, 6, 12, 4, 10, 0, 1]));
}

#[test]
fn playheads_and_lights_go_on_as_if_seen_all_the_time() {
    // The last one is two seconds, as with AirPlay.
    for latency in [0, 9_600, 96_000] {
        let [mut seen, mut unseen] = seen_and_unseen(latency);
        come_back(&mut seen);
        come_back(&mut unseen);
        assert_same_for_a_while(&mut seen, &mut unseen);
    }
}

#[test]
fn a_hit_is_recorded_on_the_right_step_after_coming_back() {
    for latency in [0, 9_600] {
        // Early and late in a step, which is nearer to the one after it.
        for into_step in [100, 1_500] {
            let [mut seen, mut unseen] = seen_and_unseen(latency);
            for rig in [&mut seen, &mut unseen] {
                // An empty kick track shows where the hit goes.
                rig.track_steps(KICK, &(0..16).collect::<Vec<_>>());
            }
            seen.render(into_step);
            render_unseen(&mut unseen, into_step);
            come_back(&mut seen);
            come_back(&mut unseen);
            for rig in [&mut seen, &mut unseen] {
                rig.act(ToggleRecording).act(PlayVoice { track: KICK });
            }
            let on = |rig: &Rig| {
                let steps = rig.controller.state().shown_pattern().tracks[KICK].steps;
                (0..16).filter(|&step| steps[step].on).collect::<Vec<_>>()
            };
            // With no latency, step 1010 of the beat or the one after it.
            if latency == 0 {
                assert_eq!(on(&unseen), [if into_step == 100 { 2 } else { 3 }]);
            }
            assert_eq!(on(&unseen), on(&seen));
            assert_same_for_a_while(&mut seen, &mut unseen);
        }
    }
}

#[test]
fn a_pattern_queued_before_leaving_is_playing_after_coming_back() {
    let mut rig = busy(9_600);
    rig.act(Play).render(10 * STEP).act(ChoosePattern(1));
    assert_eq!(rig.controller.state().queued, Some(1));
    render_unseen(&mut rig, LONG);
    // The new pattern is empty, so there are fewer reports.
    render_unseen(&mut rig, 4 * LONG);
    come_back(&mut rig);
    let state = rig.controller.state();
    assert_eq!((state.playing_pattern, state.queued), (Some(1), None));
    assert!(state.playheads.is_some());
}

#[test]
fn starting_over_right_after_coming_back_forgets_the_old_run() {
    let [mut seen, mut unseen] = seen_and_unseen(9_600);
    for rig in [&mut seen, &mut unseen] {
        rig.controller.update(rig.left.len() as u64 - 9_600);
        rig.act(Play).render(64).hits.clear();
        assert!(lights(rig).iter().all(|light| light.is_none()));
    }
    assert_same_for_a_while(&mut seen, &mut unseen);
}

#[test]
fn the_output_can_change_while_nobody_looks() {
    let [mut seen, mut unseen] = seen_and_unseen(9_600);
    for rig in [&mut seen, &mut unseen] {
        rig.renderer.set_sample_rate(96_000.0);
    }
    // Not for long enough to replace all that was reported at the old rate.
    seen.render(30 * STEP);
    render_unseen(&mut unseen, 30 * STEP);
    come_back(&mut seen);
    come_back(&mut unseen);
    assert_same_for_a_while(&mut seen, &mut unseen);
}

#[test]
fn commands_that_did_not_fit_before_leaving_arrive_after_coming_back() {
    let mut rig = busy(0);
    rig.act(Play).render(10 * STEP);
    // Far more than the queue to the renderer holds, ending with only the last
    // step of the kick.
    for _ in 0..501 {
        rig.all_steps();
    }
    rig.act(ToggleStep {
        track: KICK,
        step: 15,
    });
    render_unseen(&mut rig, LONG);
    come_back(&mut rig);
    // The queue is emptied once in every callback.
    rig.render(100 * 256).hits.clear();
    rig.render(16 * STEP);
    let struck: Vec<_> = rig.hits.iter().map(|hit| (hit.track, hit.step)).collect();
    assert_eq!(struck, [(KICK, Some(15)); 4]);
}
