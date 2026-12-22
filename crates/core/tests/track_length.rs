//! Tracks that loop at their own length and drift against each other.

mod common;
use common::*;
use runpukone_core::Action::*;

#[test]
fn a_track_of_12_steps_starts_bar_2_on_its_fifth_step() {
    let mut rig = Rig::new(48_000.0);
    rig.all_steps()
        .act(SetTrackLength {
            track: CLOSED_HAT,
            length: 12,
        })
        .act(Play)
        .render(4 * 96_000);
    let step_at = |track, frame| {
        let hit = rig
            .hits
            .iter()
            .find(|h| h.track == track && h.frame == frame);
        hit.unwrap().step.unwrap()
    };
    // A bar lasts 96 000 samples. The steps are counted from 0, so the fifth
    // step is 4.
    let bar_starts = [0, 96_000, 192_000, 288_000];
    assert_eq!(bar_starts.map(|at| step_at(CLOSED_HAT, at)), [0, 4, 8, 0]);
    assert_eq!(bar_starts.map(|at| step_at(KICK, at)), [0; 4]);
    // Within bar 1 it loops after its twelfth step.
    assert_eq!(step_at(CLOSED_HAT, 66_000), 11);
    assert_eq!(step_at(CLOSED_HAT, 72_000), 0);
}

/// The (frame, step) of every hit on the kick track.
fn kicks(rig: &Rig) -> Vec<(u64, usize)> {
    let kicks = rig.hits.iter().filter(|h| h.track == KICK);
    kicks.map(|h| (h.frame, h.step.unwrap())).collect()
}

fn kick_length(length: usize) -> runpukone_core::Action {
    SetTrackLength {
        track: KICK,
        length,
    }
}

#[test]
fn steps_beyond_the_track_length_are_silent_but_kept() {
    let mut rig = Rig::with_block(48_000.0, 1000);
    rig.steps(&[1, 9])
        .act(kick_length(8))
        .act(Play)
        .render(96_000);
    assert_eq!(kicks(&rig), [(6000, 1), (54_000, 1)]);

    rig.act(kick_length(16)).act(Play).render(96_000);
    assert_eq!(kicks(&rig)[2..], [(102_000, 1), (150_000, 9)]);
}

#[test]
fn track_length_stays_between_1_and_16() {
    let mut rig = Rig::with_block(48_000.0, 1000);
    rig.steps(&[0]).act(kick_length(0));
    assert_eq!(
        rig.controller.state().project.pattern.tracks[KICK].length,
        1
    );
    rig.act(Play).render(18_000);
    assert_eq!(kicks(&rig), [(0, 0), (6000, 0), (12_000, 0)]);
    rig.act(kick_length(17));
    assert_eq!(
        rig.controller.state().project.pattern.tracks[KICK].length,
        16
    );
}

#[test]
fn every_track_has_its_own_playhead() {
    let mut rig = Rig::with_block(48_000.0, 1000);
    let lengths = [16, 12, 1, 7, 16, 5, 3, 15];
    for (track, length) in lengths.into_iter().enumerate() {
        rig.act(SetTrackLength { track, length });
    }
    // Into the fifth step of bar 2, the 21st since the start.
    rig.act(Play).render(121_000);
    assert_eq!(
        rig.controller.state().playheads,
        Some([4, 8, 0, 6, 4, 0, 2, 5])
    );
    // Playing again brings every track back to its first step.
    rig.act(Play).render(1000);
    assert_eq!(rig.controller.state().playheads, Some([0; 8]));
}

#[test]
fn changing_a_length_back_while_playing_leaves_the_track_in_time() {
    let mut rig = Rig::with_block(48_000.0, 1000);
    rig.steps(&[0]).act(Play).render(27_000);
    for length in (1..16).rev().chain(2..=16) {
        rig.act(kick_length(length)).render(1000);
    }
    rig.hits.clear();
    rig.render(100_000);
    assert_eq!(kicks(&rig), [(96_000, 0)]);
}

#[test]
fn a_closed_hi_hat_silences_an_open_one_that_falls_on_it_by_drifting() {
    let mut rig = Rig::new(48_000.0);
    rig.track_steps(OPEN_HAT, &[0])
        .track_steps(CLOSED_HAT, &[1])
        .act(SetTrackLength {
            track: OPEN_HAT,
            length: 3,
        })
        .act(SetTrackLength {
            track: CLOSED_HAT,
            length: 2,
        })
        .act(Play)
        .render(36_001);
    let hits: Vec<_> = rig.hits.iter().map(|h| (h.frame, h.track)).collect();
    assert_eq!(
        hits,
        [
            (0, OPEN_HAT),
            (6000, CLOSED_HAT),
            (18_000, CLOSED_HAT),
            (30_000, CLOSED_HAT),
            (36_000, OPEN_HAT),
        ]
    );
}
