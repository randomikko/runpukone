mod common;
use common::*;
use runpukone_core::Action::*;

fn peak(audio: &[f64]) -> f64 {
    audio.iter().fold(0.0, |peak, s| s.abs().max(peak))
}

/// The biggest jump between two neighbouring samples.
fn biggest_jump(audio: &[f64]) -> f64 {
    audio
        .windows(2)
        .fold(0.0, |jump, w| (w[1] - w[0]).abs().max(jump))
}

#[test]
fn nothing_sounds_until_a_kick_starts_on_its_exact_sample() {
    let mut rig = Rig::new(48_000.0);
    rig.steps(&[1]).act(Play).render(12_000);
    assert_eq!(peak(&rig.left[..6000]), 0.0);
    // Sounding within a tenth of a millisecond, and properly loud soon after.
    assert!(peak(&rig.left[6000..6005]) > 0.001);
    assert!(peak(&rig.left[6000..8000]) > 0.5);
    assert_eq!(rig.left, rig.right);
}

#[test]
fn a_kick_is_low_pitched_and_dies_away() {
    let mut rig = Rig::new(48_000.0);
    rig.steps(&[0])
        .act(Play)
        .render(4000)
        .act(Stop)
        .render(92_000);
    // Rising zero crossings between 100 and 300 ms give the pitch of the body.
    let body = &rig.left[4800..14_400];
    let cycles = body
        .windows(2)
        .filter(|w| w[0] < 0.0 && w[1] >= 0.0)
        .count();
    assert!((8..=14).contains(&cycles), "{} Hz", cycles * 5);
    assert_eq!(peak(&rig.left[90_000..]), 0.0);
}

#[test]
fn the_last_kick_rings_out_after_stop() {
    let mut stopped = Rig::new(48_000.0);
    stopped
        .steps(&[0])
        .act(Play)
        .render(2048)
        .act(Stop)
        .render(40_000);
    let mut playing = Rig::new(48_000.0);
    playing.steps(&[0]).act(Play).render(42_048);
    assert_eq!(stopped.left, playing.left);
}

#[test]
fn a_kick_that_interrupts_another_does_not_click() {
    let mut single = Rig::new(48_000.0);
    single.steps(&[0]).act(Play).render(48_000);
    let mut rolling = Rig::new(48_000.0);
    rolling
        .steps(&(0..16).collect::<Vec<_>>())
        .act(SetTempo(233.0))
        .act(Play)
        .render(96_000);
    // Overlapping kicks may add up a little but must not jump.
    assert!(biggest_jump(&rolling.left) < 1.3 * biggest_jump(&single.left));
}

#[test]
fn the_sound_is_the_same_at_any_buffer_size() {
    let render = |block| {
        let mut rig = Rig::with_block(44_100.0, block);
        rig.steps(&[0, 3, 6, 7, 15])
            .track_steps(SNARE, &[4, 5, 12])
            .track_steps(CLAP, &[4])
            .track_steps(CLOSED_HAT, &[0, 2, 3, 8])
            .track_steps(OPEN_HAT, &[1, 6, 7])
            .track_steps(TOM, &[9, 10])
            .track_steps(RIMSHOT, &[3, 11])
            .track_steps(COWBELL, &[0, 1])
            .act(SetVelocity {
                track: SNARE,
                step: 5,
                velocity: 40,
            })
            .act(SetTrackLength {
                track: TOM,
                length: 11,
            })
            .act(SetSwing(58.0))
            .act(SetTempo(173.0))
            .act(Play)
            .render(100_000);
        (rig.left, rig.hits)
    };
    let expected = render(512);
    for block in [1, 17, 64, 1023, 100_000] {
        assert!(render(block) == expected, "block size {block}");
    }
}

#[test]
fn a_busy_beat_does_not_clip() {
    for sample_rate in [44_100.0, 48_000.0, 192_000.0] {
        let mut rig = Rig::new(sample_rate);
        rig.steps(&[0, 7, 10])
            .track_steps(SNARE, &[4, 12])
            .track_steps(CLAP, &[4, 12])
            .track_steps(CLOSED_HAT, &[0, 2, 4, 8, 10, 12, 14])
            .track_steps(OPEN_HAT, &[6])
            .track_steps(TOM, &[13, 15])
            .track_steps(RIMSHOT, &[3, 11])
            .track_steps(COWBELL, &[0, 5])
            .act(Play)
            .render(sample_rate as usize * 8);
        assert!(peak(&rig.left) > 0.5);
        assert!(peak(&rig.left) <= 1.0, "{sample_rate} Hz");
    }
}

#[test]
fn the_output_is_always_a_valid_number() {
    for sample_rate in [8_000.0, 44_100.0, 192_000.0] {
        let mut rig = Rig::new(sample_rate);
        rig.all_steps()
            .act(SetTempo(240.0))
            .act(Play)
            .render(sample_rate as usize * 2);
        assert!(rig.left.iter().all(|s| s.is_finite()), "{sample_rate} Hz");
    }
}
