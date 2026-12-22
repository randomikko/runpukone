//! The knobs that shape each voice.

mod common;
use common::*;
use runpukone_core::Action::*;
use runpukone_core::{Action, Knob};

const SAMPLE_RATE: usize = 48_000;

fn set(track: usize, knob: Knob, value: f64) -> Action {
    SetKnob { track, knob, value }
}

/// Eight seconds of a voice struck once with one knob turned.
fn strike(track: usize, knob: Knob, value: f64) -> Vec<f64> {
    let mut rig = Rig::new(SAMPLE_RATE as f64);
    rig.act(set(track, knob, value))
        .act(PlayVoice { track })
        .render(8 * SAMPLE_RATE);
    rig.left
}

fn ms(audio: &[f64], from: usize, to: usize) -> &[f64] {
    &audio[from * SAMPLE_RATE / 1000..to * SAMPLE_RATE / 1000]
}

fn peak(audio: &[f64]) -> f64 {
    audio.iter().fold(0.0, |peak, s| s.abs().max(peak))
}

fn loudness(audio: &[f64]) -> f64 {
    (audio.iter().map(|s| s * s).sum::<f64>() / audio.len() as f64).sqrt()
}

fn biggest_jump(audio: &[f64]) -> f64 {
    audio
        .windows(2)
        .fold(0.0, |jump, w| (w[1] - w[0]).abs().max(jump))
}

/// How often the wave crosses zero upwards, in hertz: the pitch of a tone, and
/// a measure of brightness for noise.
fn pitch(audio: &[f64]) -> f64 {
    let crossings = audio.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0);
    crossings.count() as f64 * SAMPLE_RATE as f64 / audio.len() as f64
}

/// Milliseconds until the voice stays 40 dB below its peak.
fn length_ms(audio: &[f64]) -> usize {
    let threshold = peak(audio) / 100.0;
    let last = audio.iter().rposition(|s| s.abs() > threshold).unwrap();
    last * 1000 / SAMPLE_RATE
}

#[test]
fn decay_makes_every_voice_shorter_or_longer() {
    for track in 0..8 {
        let length = |value| length_ms(&strike(track, Knob::Decay, value));
        let (short, normal, long) = (length(0.0), length(50.0), length(100.0));
        assert!(
            short * 3 < normal * 2 && normal * 3 < long * 2,
            "track {track}: {short}, {normal} and {long} ms"
        );
    }
}

/// How strongly the sound contains one frequency.
fn strength(audio: &[f64], hz: f64) -> f64 {
    let (mut re, mut im) = (0.0, 0.0);
    for (i, s) in audio.iter().enumerate() {
        let angle = std::f64::consts::TAU * hz * i as f64 / SAMPLE_RATE as f64;
        re += s * angle.cos();
        im += s * angle.sin();
    }
    re.hypot(im)
}

#[test]
fn tune_moves_every_voice_up_or_down_by_semitones() {
    // Settled parts of the voices with a clear pitch.
    for (track, from, to) in [(KICK, 200, 500), (TOM, 200, 500), (COWBELL, 20, 200)] {
        let pitch_at = |tune| pitch(ms(&strike(track, Knob::Tune, tune), from, to));
        let normal = pitch_at(0.0);
        for (tune, ratio) in [(-12.0, 0.5), (12.0, 2.0)] {
            let error = pitch_at(tune) / normal / ratio - 1.0;
            assert!(error.abs() < 0.1, "track {track}, {tune}: off by {error}");
        }
    }
    // One of the frequencies that each of these is known to be made of, or for
    // the hi-hats an overtone of one, is found an octave higher.
    for (track, hz) in [
        (SNARE, 185.0),
        (CLOSED_HAT, 6400.0),
        (OPEN_HAT, 6400.0),
        (RIMSHOT, 480.0),
    ] {
        let octave_up = |tune| strength(ms(&strike(track, Knob::Tune, tune), 5, 60), 2.0 * hz);
        let (normal, tuned) = (octave_up(0.0), octave_up(12.0));
        assert!(tuned > 2.0 * normal, "track {track}: {normal} to {tuned}");
    }
    let clap = |tune| pitch(ms(&strike(CLAP, Knob::Tune, tune), 0, 100));
    assert!(clap(-12.0) < 0.8 * clap(0.0) && clap(12.0) > 1.25 * clap(0.0));
}

/// Checks that something measured from the sound grows as the knob is turned
/// from the bottom through its default to the top, each time by a clear step.
fn assert_grows(track: usize, knob: Knob, measure: impl Fn(&[f64]) -> f64) {
    let [low, normal, high] = [0.0, 50.0, 100.0].map(|v| measure(&strike(track, knob, v)));
    assert!(
        1.15 * low < normal && 1.15 * normal < high,
        "{knob:?} on track {track}: {low}, {normal}, {high}"
    );
}

#[test]
fn kick_click_makes_the_attack_brighter() {
    assert_grows(KICK, Knob::Click, |kick| pitch(ms(kick, 0, 5)));
    let settled = |value| pitch(ms(&strike(KICK, Knob::Click, value), 100, 400));
    assert!((settled(100.0) - settled(0.0)).abs() < 5.0);
}

#[test]
fn kick_drive_adds_overtones_without_making_the_kick_peak_much_higher() {
    let drive = |value| strike(KICK, Knob::Drive, value);
    let overtones = |kick: &[f64]| {
        let body = ms(kick, 200, 400);
        strength(body, 150.0) / strength(body, 50.0)
    };
    let (clean, half, full) = (drive(0.0), drive(50.0), drive(100.0));
    assert!(overtones(&half) > 2.0 * overtones(&clean));
    assert!(overtones(&full) > 2.0 * overtones(&half));
    assert!(peak(&full) < 1.1 * peak(&clean));
}

#[test]
fn snare_snappiness_goes_from_a_bare_drum_to_a_loud_rattle() {
    assert_grows(SNARE, Knob::Snappiness, |snare| {
        loudness(ms(snare, 30, 150))
    });
    assert!(pitch(ms(&strike(SNARE, Knob::Snappiness, 0.0), 30, 100)) < 400.0);
}

#[test]
fn clap_spread_sets_the_time_between_the_hands() {
    // When the last of the four hands lands: the latest 2 ms that stand out.
    let last_hand = |spread| {
        let clap = strike(CLAP, Knob::Spread, spread);
        let slices: Vec<f64> = (0..50).map(|i| peak(ms(&clap, i * 2, i * 2 + 2))).collect();
        let hand = slices.windows(2).rposition(|w| w[1] > 2.0 * w[0]);
        hand.map_or(0, |i| (i + 1) * 2)
    };
    assert_eq!(last_hand(0.0), 0);
    assert!((28..=32).contains(&last_hand(50.0)));
    assert!((58..=62).contains(&last_hand(100.0)));
}

#[test]
fn tone_goes_from_dark_to_bright() {
    assert_grows(SNARE, Knob::Tone, |snare| pitch(ms(snare, 20, 120)));
    assert_grows(CLOSED_HAT, Knob::Tone, |hat| pitch(ms(hat, 0, 30)));
    assert_grows(OPEN_HAT, Knob::Tone, |hat| pitch(ms(hat, 0, 200)));
    // The higher of the rimshot's tones against the lower one, and an overtone
    // of the cowbell's lower note against the note itself.
    assert_grows(RIMSHOT, Knob::Tone, |rimshot| {
        strength(ms(rimshot, 0, 30), 1700.0) / strength(ms(rimshot, 0, 30), 480.0)
    });
    assert_grows(COWBELL, Knob::Tone, |bell| {
        strength(ms(bell, 20, 120), 1620.0) / strength(ms(bell, 20, 120), 540.0)
    });
}

#[test]
fn tom_sweep_sets_how_far_the_pitch_falls() {
    assert_grows(TOM, Knob::Sweep, |tom| pitch(ms(tom, 0, 60)));
    let fall = |value| {
        let tom = strike(TOM, Knob::Sweep, value);
        pitch(ms(&tom, 0, 100)) / pitch(ms(&tom, 200, 400))
    };
    assert!((fall(0.0) - 1.0).abs() < 0.15);
}

/// Every knob of every track.
fn all_knobs() -> impl Iterator<Item = (usize, Knob)> {
    (0..8).flat_map(|track| Knob::of(track).iter().map(move |&knob| (track, knob)))
}

#[test]
fn every_voice_has_the_shared_knobs_and_its_own() {
    use Knob::*;
    let own = [
        &[Click, Drive][..],
        &[Snappiness, Tone],
        &[Spread],
        &[Tone],
        &[Tone],
        &[Sweep],
        &[Tone],
        &[Tone],
    ];
    for (track, own) in own.into_iter().enumerate() {
        assert_eq!(Knob::of(track), [&[Level, Pan, Tune, Decay], own].concat());
    }
}

#[test]
fn a_knob_starts_at_its_default_and_stays_within_its_range() {
    let mut rig = Rig::new(48_000.0);
    for (track, knob) in all_knobs() {
        let get = |rig: &Rig| rig.controller.state().project.kit.get(track, knob);
        assert_eq!(get(&rig), knob.default());
        let range = knob.range();
        rig.act(set(track, knob, 1000.0));
        assert_eq!(get(&rig), *range.end());
        rig.act(set(track, knob, -1000.0));
        assert_eq!(get(&rig), *range.start());
        rig.act(set(track, knob, f64::NAN));
        assert_eq!(get(&rig), *range.start());
    }
}

#[test]
fn turning_a_knob_of_one_voice_leaves_the_others_alone() {
    let mut rig = Rig::new(48_000.0);
    for &knob in Knob::of(CLOSED_HAT) {
        rig.act(set(CLOSED_HAT, knob, *knob.range().start()));
    }
    rig.act(PlayVoice { track: OPEN_HAT }).render(48_000);
    let mut plain = Rig::new(48_000.0);
    plain.act(PlayVoice { track: OPEN_HAT }).render(48_000);
    assert!(rig.left == plain.left);
}

#[test]
fn output_is_valid_at_the_extremes_of_every_knob() {
    let check = |rig: &Rig, name: &str| {
        for channel in [&rig.left, &rig.right] {
            assert!(channel.iter().all(|s| s.is_finite()), "{name}");
            // Full level hard to one side is 2.8 times the normal peak.
            assert!(peak(channel) < 3.0, "{name}: {}", peak(channel));
        }
    };
    for sample_rate in [8_000, 44_100, 192_000] {
        // One at a time...
        for (track, knob) in all_knobs() {
            for value in [*knob.range().start(), *knob.range().end()] {
                let mut rig = Rig::new(sample_rate as f64);
                rig.act(set(track, knob, value))
                    .act(PlayVoice { track })
                    .render(sample_rate / 2);
                check(&rig, &format!("{knob:?} {value} on track {track}"));
                // The hi-hats have little left to give at 8 kHz.
                let audible = if sample_rate == 8_000 { 0.002 } else { 0.02 };
                let silent = knob == Knob::Level && value == 0.0;
                let peak = peak(&rig.left).max(peak(&rig.right));
                assert_eq!(
                    peak > audible,
                    !silent,
                    "{knob:?} {value} on {track}: {peak}"
                );
            }
        }
        // ...and in every combination.
        for track in 0..8 {
            let knobs = Knob::of(track);
            for combination in 0..1 << knobs.len() {
                let mut rig = Rig::new(sample_rate as f64);
                for (i, &knob) in knobs.iter().enumerate() {
                    let range = knob.range();
                    let top = combination >> i & 1 == 1;
                    rig.act(set(
                        track,
                        knob,
                        if top { *range.end() } else { *range.start() },
                    ));
                }
                rig.act(PlayVoice { track }).render(sample_rate / 4);
                check(&rig, &format!("combination {combination:b} on {track}"));
            }
        }
    }
}

#[test]
fn every_voice_ends_in_silence_even_with_the_longest_decay() {
    for track in 0..8 {
        let audio = strike(track, Knob::Decay, 100.0);
        assert_eq!(peak(ms(&audio, 7900, 8000)), 0.0, "track {track}");
    }
}

#[test]
fn turning_any_knob_while_its_voice_rings_changes_the_sound_without_a_click() {
    // The knob goes from one end to the other at once, which is worse than any
    // drag, at several moments while the voice is loud.
    let render = |track: usize, knob: Knob, from: f64, to: f64, moment: usize| {
        let mut rig = Rig::with_block(SAMPLE_RATE as f64, 48);
        rig.act(set(track, knob, from))
            .act(PlayVoice { track })
            .render(moment)
            .act(set(track, knob, to))
            .render(4800);
        rig.left
    };
    for (track, knob) in all_knobs() {
        let (low, high) = (*knob.range().start(), *knob.range().end());
        let still: Vec<_> = (0..=8)
            .map(|i| low + (high - low) * f64::from(i) / 8.0)
            .map(|value| render(track, knob, value, value, 480))
            .collect();
        for (from, to) in [(low, high), (high, low)] {
            for moment in [96, 240, 336, 480] {
                let name = format!("{knob:?} on track {track}, {from} to {to} at {moment}");
                let turned = render(track, knob, from, to, moment);
                let before = render(track, knob, from, from, moment);
                assert!(turned[..moment] == before[..moment], "{name}");
                // With no spread the hands have all landed already.
                if (knob, from) != (Knob::Spread, 0.0) {
                    assert!(turned != before, "{name}: not heard");
                }
                // A click is a jump that the voice doesn't have from here on
                // with the knob held still, anywhere that it passes through.
                let allowed = still
                    .iter()
                    .map(|audio| biggest_jump(&audio[moment - 1..]))
                    .fold(0.0, f64::max);
                let jump = biggest_jump(&turned[moment - 1..]);
                assert!(jump <= 1.1 * allowed, "{name}: {jump} over {allowed}");
            }
        }
    }
}

#[test]
fn a_knob_turned_in_silence_applies_fully_to_the_next_hit() {
    for (track, knob) in all_knobs() {
        let mut waited = Rig::with_block(SAMPLE_RATE as f64, 480);
        let value = *knob.range().end();
        waited
            .act(set(track, knob, value))
            .render(4800)
            .act(PlayVoice { track })
            .render(9600);
        let at_once = strike(track, knob, value);
        assert!(
            waited.left[4800..] == at_once[..9600],
            "{knob:?} on {track}"
        );
    }
}
