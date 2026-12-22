//! Moving the sound to an output with another sample rate.

mod common;
use common::Rig;
use runpukone_core::Action::*;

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
    assert_eq!((before.playing, before.playhead), (true, Some(1)));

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
