//! What each voice sounds like, in terms a listener would recognise.

mod common;
use common::*;
use runpukone_core::Action::*;

const SAMPLE_RATE: usize = 48_000;

/// Three seconds of a voice struck once.
fn strike(track: usize) -> Vec<f64> {
    let mut rig = Rig::new(SAMPLE_RATE as f64);
    rig.act(PlayVoice { track }).render(3 * SAMPLE_RATE);
    rig.left
}

fn ms(audio: &[f64], from: usize, to: usize) -> &[f64] {
    &audio[from * SAMPLE_RATE / 1000..to * SAMPLE_RATE / 1000]
}

fn peak(audio: &[f64]) -> f64 {
    audio.iter().fold(0.0, |peak, s| s.abs().max(peak))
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
fn every_voice_is_heard_at_a_valid_level_and_ends_in_silence() {
    for track in 0..8 {
        for sample_rate in [44_100, 48_000, 192_000] {
            let mut rig = Rig::new(sample_rate as f64);
            rig.act(PlayVoice { track }).render(3 * sample_rate);
            let name = format!("track {track} at {sample_rate} Hz");
            assert!(rig.left.iter().all(|s| s.is_finite()), "{name}");
            assert!((0.05..=1.0).contains(&peak(&rig.left)), "{name}");
            assert_eq!(peak(&rig.left[sample_rate * 5 / 2..]), 0.0, "{name}");
        }
    }
}

#[test]
fn a_snare_is_a_short_drum_with_a_noisy_rattle() {
    let snare = strike(SNARE);
    assert!(pitch(ms(&snare, 20, 120)) > 1500.0);
    assert!((100..500).contains(&length_ms(&snare)));
}

#[test]
fn a_clap_is_several_hands_in_quick_succession() {
    let clap = strike(CLAP);
    // Loudness in 2 ms slices: each hand stands out from the gap before it.
    let slices: Vec<f64> = (0..20).map(|i| peak(ms(&clap, i * 2, i * 2 + 2))).collect();
    let hands = 1 + slices.windows(2).filter(|w| w[1] > 2.0 * w[0]).count();
    assert!((3..=5).contains(&hands), "{hands} hands: {slices:.2?}");
    assert!((100..500).contains(&length_ms(&clap)));
}

#[test]
fn a_closed_hi_hat_is_a_very_short_bright_tick() {
    let hat = strike(CLOSED_HAT);
    assert!(pitch(ms(&hat, 0, 30)) > 5000.0);
    assert!((15..150).contains(&length_ms(&hat)));
}

#[test]
fn an_open_hi_hat_is_as_bright_as_a_closed_one_but_rings_far_longer() {
    let open = strike(OPEN_HAT);
    assert!(pitch(ms(&open, 0, 200)) > 5000.0);
    assert!(length_ms(&open) > 4 * length_ms(&strike(CLOSED_HAT)));
    assert!(length_ms(&open) < 1500);
}

#[test]
fn a_tom_is_a_falling_tone_above_the_kick() {
    let tom = strike(TOM);
    let (start, end) = (pitch(ms(&tom, 0, 60)), pitch(ms(&tom, 100, 300)));
    assert!((90.0..160.0).contains(&end), "{end} Hz");
    assert!(start > 1.15 * end, "{start} Hz falling to {end} Hz");
    assert!((200..900).contains(&length_ms(&tom)));
}

#[test]
fn a_rimshot_is_a_dry_knock() {
    let rimshot = strike(RIMSHOT);
    assert!((400.0..2500.0).contains(&pitch(ms(&rimshot, 0, 20))));
    assert!((10..100).contains(&length_ms(&rimshot)));
}

#[test]
fn a_cowbell_holds_two_clashing_notes() {
    let bell = strike(COWBELL);
    // How strongly the bell contains one note.
    let strength = |hz: f64| {
        let (mut re, mut im) = (0.0, 0.0);
        for (i, s) in ms(&bell, 20, 120).iter().enumerate() {
            let angle = std::f64::consts::TAU * hz * i as f64 / SAMPLE_RATE as f64;
            re += s * angle.cos();
            im += s * angle.sin();
        }
        re.hypot(im)
    };
    // The 808's cowbell plays 540 and 800 Hz.
    for note in [540.0, 800.0] {
        assert!(strength(note) > 5.0 * strength(670.0), "{note} Hz");
    }
    assert!((150..900).contains(&length_ms(&bell)));
}

#[test]
fn every_voice_is_equally_loud_at_any_sample_rate() {
    // Mean loudness over the first 100 ms, averaged over 20 strikes because
    // noise varies, and counting only what can be heard (below 16 kHz or so).
    let loudness = |track, sample_rate: usize| {
        let mut rig = Rig::new(sample_rate as f64);
        let mut energy = 0.0;
        for _ in 0..20 {
            let start = rig.left.len();
            rig.act(PlayVoice { track }).render(sample_rate / 2);
            let group = sample_rate / 48_000;
            energy += rig.left[start..start + sample_rate / 10]
                .chunks(group)
                .map(|c| (c.iter().sum::<f64>() / group as f64).powi(2))
                .sum::<f64>()
                / (sample_rate / 10 / group) as f64;
        }
        (energy / 20.0).sqrt()
    };
    for track in 0..8 {
        let ratio = loudness(track, 192_000) / loudness(track, 48_000);
        assert!((0.8..1.25).contains(&ratio), "track {track}: {ratio:.2}");
    }
}
