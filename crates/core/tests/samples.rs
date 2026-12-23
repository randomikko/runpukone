//! Tracks that play a sample from a WAV file.

mod common;
use common::{CLOSED_HAT, KICK, OPEN_HAT, Rig, SNARE, biggest_jump, loudness, peak};
use runpukone_core::Action::*;
use runpukone_core::{
    Autosave, Export, ExportSettings, Kit, Knob, LONGEST_SAMPLE, OpenError, Project, Sample,
    SampleError, TRACKS,
};
use std::f64::consts::TAU;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Int16,
    Int24,
    Int32,
    Float32,
    /// 24 bits, with the longer header that many programs write.
    Extensible,
}

const KINDS: [Kind; 5] = [
    Kind::Int16,
    Kind::Int24,
    Kind::Int32,
    Kind::Float32,
    Kind::Extensible,
];

fn chunk(name: &[u8; 4], contents: &[u8]) -> Vec<u8> {
    let mut chunk = name.to_vec();
    chunk.extend((contents.len() as u32).to_le_bytes());
    chunk.extend(contents);
    if contents.len() % 2 == 1 {
        chunk.push(0);
    }
    chunk
}

/// A WAV file with the same sound on every channel.
fn wav(kind: Kind, sample_rate: u32, channels: u16, audio: &[f64]) -> Vec<u8> {
    let (tag, bits) = match kind {
        Kind::Int16 => (1, 16),
        Kind::Int24 => (1, 24),
        Kind::Int32 => (1, 32),
        Kind::Float32 => (3, 32),
        Kind::Extensible => (0xfffe, 24),
    };
    header_and(tag, bits, sample_rate, channels, &{
        let mut bytes = Vec::new();
        for &x in audio {
            for _ in 0..channels {
                match kind {
                    Kind::Int16 => bytes.extend(((x * 32_767.0) as i16).to_le_bytes()),
                    Kind::Int24 | Kind::Extensible => {
                        bytes.extend(&((x * 8_388_607.0) as i32).to_le_bytes()[..3]);
                    }
                    Kind::Int32 => bytes.extend(((x * 2_147_483_647.0) as i32).to_le_bytes()),
                    Kind::Float32 => bytes.extend((x as f32).to_le_bytes()),
                }
            }
        }
        bytes
    })
}

fn header_and(tag: u16, bits: u16, sample_rate: u32, channels: u16, data: &[u8]) -> Vec<u8> {
    let frame = channels * bits / 8;
    let mut format = Vec::new();
    format.extend(tag.to_le_bytes());
    format.extend(channels.to_le_bytes());
    format.extend(sample_rate.to_le_bytes());
    format.extend((sample_rate * u32::from(frame)).to_le_bytes());
    format.extend(frame.to_le_bytes());
    format.extend(bits.to_le_bytes());
    if tag == 0xfffe {
        format.extend(22_u16.to_le_bytes());
        format.extend(bits.to_le_bytes());
        format.extend(0_u32.to_le_bytes());
        format.extend(1_u16.to_le_bytes());
        format.extend([0, 0, 0, 0, 16, 0, 128, 0, 0, 170, 0, 56, 155, 113]);
    }
    let mut chunks = b"WAVE".to_vec();
    chunks.extend(chunk(b"fmt ", &format));
    // One to pass over, of an odd length.
    chunks.extend(chunk(b"LIST", b"odd"));
    chunks.extend(chunk(b"data", data));
    chunk(b"RIFF", &chunks)
}

fn sine(hz: f64, sample_rate: u32, seconds: f64) -> Vec<f64> {
    let frames = (seconds * f64::from(sample_rate)).round() as usize;
    let phase = |i: usize| i as f64 * hz / f64::from(sample_rate) * TAU;
    (0..frames).map(|i| 0.5 * phase(i).sin()).collect()
}

struct Disk(tempfile::TempDir);

impl Disk {
    fn new() -> Self {
        Self(tempfile::tempdir().unwrap())
    }

    fn file(&self, name: &str, contents: &[u8]) -> PathBuf {
        let path = self.0.path().join(name);
        fs::write(&path, contents).unwrap();
        path
    }

    fn sine(&self, hz: f64, seconds: f64) -> PathBuf {
        let audio = sine(hz, 48_000, seconds);
        let name = format!("{hz} for {seconds}.wav");
        self.file(&name, &wav(Kind::Int24, 48_000, 1, &audio))
    }
}

/// A core whose kick plays the file, struck once and rendered for a while.
fn struck(sample_rate: f64, path: &Path, seconds: f64) -> Rig {
    let mut rig = Rig::new(sample_rate);
    rig.controller.load_sample(KICK, path).unwrap();
    rig.act(PlayVoice { track: KICK });
    rig.render((seconds * sample_rate) as usize);
    rig
}

/// Counts the cycles between the first and the last upward crossing of zero.
fn pitch(audio: &[f64], sample_rate: f64) -> f64 {
    let crossing = |(i, w): (usize, &[f64])| {
        (w[0] < 0.0 && w[1] >= 0.0).then(|| i as f64 + w[0] / (w[0] - w[1]))
    };
    let crossings: Vec<f64> = audio.windows(2).enumerate().filter_map(crossing).collect();
    let cycles = (crossings.len() - 1) as f64;
    cycles / (crossings.last().unwrap() - crossings[0]) * sample_rate
}

/// The seconds until the last frame that isn't silent.
fn length(audio: &[f64], sample_rate: f64) -> f64 {
    let last = audio.iter().rposition(|x| x.abs() > 1e-3);
    last.map_or(0.0, |last| (last + 1) as f64 / sample_rate)
}

fn kit(rig: &Rig) -> &Kit {
    &rig.controller.state().project.kit
}

#[test]
fn a_sample_takes_the_place_of_the_voice_from_the_exact_frame() {
    let disk = Disk::new();
    let audio = sine(500.0, 48_000, 0.1);
    let path = disk.file("Tick.wav", &wav(Kind::Int24, 48_000, 1, &audio));
    let mut rig = Rig::new(48_000.0);
    rig.controller.load_sample(KICK, &path).unwrap();
    assert_eq!(kit(&rig).sample(KICK).unwrap().name(), "Tick");
    // At 120 BPM a step is 6000 frames.
    rig.steps(&[1]).act(Play).render(24_000);
    assert_eq!(rig.hit_frames(), [6000]);
    assert_eq!(peak(&rig.left[..6000]), 0.0);
    // The file peaks at half of full scale, and all samples are made equally
    // loud: half of full scale at the normal level.
    for (heard, x) in rig.left[6000..].iter().zip(&audio) {
        assert!((heard - x).abs() < 1e-5, "{heard} instead of {x}");
    }
    assert_eq!(peak(&rig.left[6000 + audio.len()..]), 0.0);
    assert_eq!(rig.left, rig.right);
}

#[test]
fn every_kind_of_file_sounds_the_same() {
    let disk = Disk::new();
    let audio = sine(500.0, 48_000, 0.1);
    for kind in KINDS {
        for channels in [1, 2, 4] {
            let path = disk.file("a.wav", &wav(kind, 48_000, channels, &audio));
            let rig = struck(48_000.0, &path, 0.1);
            for (heard, x) in rig.left.iter().zip(&audio) {
                assert!((heard - x).abs() < 1e-4, "{kind:?} with {channels}");
            }
        }
    }
}

#[test]
fn a_quiet_file_is_as_loud_as_a_loud_one() {
    let disk = Disk::new();
    let quiet: Vec<f64> = sine(500.0, 48_000, 0.1).iter().map(|x| x / 50.0).collect();
    let path = disk.file("quiet.wav", &wav(Kind::Int24, 48_000, 1, &quiet));
    let rig = struck(48_000.0, &path, 0.1);
    assert!((peak(&rig.left) - 0.5).abs() < 1e-3);
}

#[test]
fn a_recording_that_starts_before_the_hit_is_not_heard_late() {
    let disk = Disk::new();
    // 50 ms of faint noise, 60 dB below the hit.
    let noise = (0..2400).map(|i| if i % 3 == 0 { 0.0005 } else { -0.0003 });
    let hit = sine(500.0, 48_000, 0.1);
    let audio: Vec<f64> = noise.chain(hit.iter().copied()).collect();
    let path = disk.file("a.wav", &wav(Kind::Int24, 48_000, 1, &audio));
    let rig = struck(48_000.0, &path, 0.2);
    // All of the hit is there, a millisecond after the strike.
    let start = rig.left.iter().position(|x| x.abs() > 0.02).unwrap();
    assert!(start < 60, "{start}");
    assert!((length(&rig.left, 48_000.0) - 0.101).abs() < 0.001);
    assert!(biggest_jump(&rig.left) < 1.1 * biggest_jump(&hit));
}

#[test]
fn a_file_that_was_never_finished_is_read_as_far_as_it_goes() {
    let disk = Disk::new();
    let audio = sine(500.0, 48_000, 0.1);
    let mut contents = wav(Kind::Int24, 48_000, 1, &audio);
    let size_at = contents.len() - audio.len() * 3 - 4;
    contents[size_at..size_at + 4].copy_from_slice(&u32::MAX.to_le_bytes());
    let path = disk.file("a.wav", &contents);
    let rig = struck(48_000.0, &path, 0.2);
    assert!((length(&rig.left, 48_000.0) - 0.1).abs() < 0.001);
}

#[test]
fn pitch_and_length_are_the_same_at_any_sample_rate() {
    let disk = Disk::new();
    for file_rate in [22_050, 44_100, 48_000, 96_000, 192_000] {
        let audio = sine(1000.0, file_rate, 0.5);
        let path = disk.file("a.wav", &wav(Kind::Int24, file_rate, 1, &audio));
        for rate in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
            let rig = struck(rate, &path, 0.7);
            let sounding = &rig.left[..(0.49 * rate) as usize];
            let hz = pitch(sounding, rate);
            assert!((hz - 1000.0).abs() < 0.1, "{hz} Hz, {file_rate} at {rate}");
            let seconds = length(&rig.left, rate);
            assert!((seconds - 0.5).abs() < 0.002, "{seconds} s");
            let loud = peak(sounding);
            assert!((loud - 0.5).abs() < 0.005, "{loud}");
        }
    }
}

/// What is left of a sine wave when it is taken away, compared with it, in dB.
fn noise_beside(audio: &[f64], hz: f64, sample_rate: f64) -> f64 {
    let wave = |i: usize| (i as f64 * hz / sample_rate * TAU).sin_cos();
    let (mut a, mut b) = (0.0, 0.0);
    for (i, x) in audio.iter().enumerate() {
        a += 2.0 * x * wave(i).0 / audio.len() as f64;
        b += 2.0 * x * wave(i).1 / audio.len() as f64;
    }
    let rest: Vec<f64> = audio
        .iter()
        .enumerate()
        .map(|(i, x)| x - a * wave(i).0 - b * wave(i).1)
        .collect();
    20.0 * (loudness(&rest) / loudness(audio)).log10()
}

#[test]
fn converting_adds_nothing_that_can_be_heard() {
    let disk = Disk::new();
    for hz in [1000.0, 5000.0, 10_000.0] {
        // Converted once when loaded, and again when played.
        let audio = sine(hz, 44_100, 0.5);
        let path = disk.file("a.wav", &wav(Kind::Float32, 44_100, 1, &audio));
        let rig = struck(44_100.0, &path, 0.5);
        let noise = noise_beside(&rig.left[2205..19_845], hz, 44_100.0);
        assert!(noise < -60.0, "{noise} dB beside {hz} Hz");
    }
}

#[test]
fn what_is_too_high_to_play_is_filtered_out() {
    let disk = Disk::new();
    // Would fold back to 8 kHz.
    let mut audio = sine(40_000.0, 96_000, 0.5);
    for (x, low) in audio.iter_mut().zip(sine(500.0, 96_000, 0.5)) {
        *x += low;
    }
    let path = disk.file("a.wav", &wav(Kind::Int24, 96_000, 1, &audio));
    let rig = struck(48_000.0, &path, 0.5);
    let noise = noise_beside(&rig.left[2400..21_600], 500.0, 48_000.0);
    assert!(noise < -60.0, "{noise} dB");
}

#[test]
fn tune_changes_pitch_and_length() {
    let disk = Disk::new();
    let path = disk.sine(1000.0, 0.4);
    for (semitones, times) in [(12.0, 2.0), (-12.0, 0.5)] {
        let mut rig = Rig::new(48_000.0);
        rig.controller.load_sample(KICK, &path).unwrap();
        rig.act(SetKnob {
            track: KICK,
            knob: Knob::Tune,
            value: semitones,
        });
        rig.act(PlayVoice { track: KICK }).render(48_000);
        let seconds = length(&rig.left, 48_000.0);
        assert!((seconds - 0.4 / times).abs() < 0.002, "{seconds} s");
        let hz = pitch(&rig.left[..(0.19 * 48_000.0) as usize], 48_000.0);
        assert!((hz - 1000.0 * times).abs() < 0.5, "{hz} Hz");
    }
}

#[test]
fn decay_plays_all_of_it_at_the_top_and_less_the_lower_it_is() {
    let disk = Disk::new();
    let path = disk.sine(1000.0, 1.0);
    let mut before = f64::INFINITY;
    for decay in [100.0, 75.0, 50.0, 25.0, 0.0] {
        let mut rig = Rig::new(48_000.0);
        rig.controller.load_sample(KICK, &path).unwrap();
        assert_eq!(kit(&rig).get(KICK, Knob::Decay), 100.0);
        rig.act(SetKnob {
            track: KICK,
            knob: Knob::Decay,
            value: decay,
        });
        rig.act(PlayVoice { track: KICK }).render(60_000);
        if decay == 100.0 {
            let (start, end) = (&rig.left[..4800], &rig.left[43_200..48_000]);
            assert!((loudness(start) - loudness(end)).abs() < 1e-3);
        }
        let now = rig.left.iter().map(|x| x * x).sum::<f64>();
        assert!(now < before * 0.95, "{decay}");
        before = now;
    }
}

#[test]
fn a_track_with_a_sample_has_knobs_of_its_own() {
    let disk = Disk::new();
    let path = disk.sine(500.0, 0.1);
    let mut rig = Rig::new(48_000.0);
    let turn = |knob, value| SetKnob {
        track: SNARE,
        knob,
        value,
    };
    rig.act(turn(Knob::Tune, 3.0))
        .act(turn(Knob::Snappiness, 80.0));
    let synthesized = kit(&rig).clone();

    rig.controller.load_sample(SNARE, &path).unwrap();
    let knobs = [Knob::Level, Knob::Pan, Knob::Tune, Knob::Decay];
    assert_eq!(kit(&rig).knobs(SNARE), knobs);
    for knob in knobs {
        let default = kit(&rig).default_of(SNARE, knob);
        assert_eq!(kit(&rig).get(SNARE, knob), default);
    }
    rig.act(turn(Knob::Tune, -5.0));

    // Another sample goes on with the same knobs, so that they can be compared.
    let other = disk.sine(700.0, 0.1);
    rig.controller.load_sample(SNARE, &other).unwrap();
    assert_eq!(kit(&rig).get(SNARE, Knob::Tune), -5.0);

    rig.act(RemoveSample { track: SNARE });
    assert_eq!(*kit(&rig), synthesized);
    assert_eq!(kit(&rig).knobs(SNARE), Knob::of(SNARE));
}

#[test]
fn going_back_to_the_synthesized_voice_sounds_as_before() {
    let disk = Disk::new();
    let path = disk.sine(500.0, 0.1);
    let mut plain = Rig::new(48_000.0);
    plain.act(PlayVoice { track: KICK }).render(24_000);
    let mut rig = Rig::new(48_000.0);
    rig.controller.load_sample(KICK, &path).unwrap();
    rig.act(RemoveSample { track: KICK });
    rig.act(PlayVoice { track: KICK }).render(24_000);
    assert_eq!(rig.left, plain.left);
}

#[test]
fn samples_follow_velocity_level_pan_and_mute() {
    let disk = Disk::new();
    let path = disk.sine(500.0, 0.1);
    let heard = |act: &dyn Fn(&mut Rig)| {
        let mut rig = Rig::new(48_000.0);
        rig.controller.load_sample(KICK, &path).unwrap();
        act(&mut rig);
        rig.act(PlayVoice { track: KICK }).render(4800);
        [peak(&rig.left), peak(&rig.right)]
    };
    let knob = |knob, value| SetKnob {
        track: KICK,
        knob,
        value,
    };
    let [normal, _] = heard(&|_| ());
    let [level, _] = heard(&|rig| _ = rig.act(knob(Knob::Level, 25.0)));
    assert!((level / normal - 0.5).abs() < 1e-3);
    let [left, right] = heard(&|rig| _ = rig.act(knob(Knob::Pan, -100.0)));
    assert!(left > normal && right == 0.0);
    assert_eq!(
        heard(&|rig| _ = rig.act(ToggleMute { track: KICK })),
        [0.0; 2]
    );

    let mut rig = Rig::new(48_000.0);
    rig.controller.load_sample(KICK, &path).unwrap();
    rig.steps(&[0]).act(SetVelocity {
        track: KICK,
        step: 0,
        velocity: 50,
    });
    rig.act(Play).render(4800);
    assert!((peak(&rig.left) / normal - 0.25).abs() < 1e-3);
}

#[test]
fn a_closed_hi_hat_cuts_off_an_open_one() {
    let disk = Disk::new();
    let path = disk.sine(500.0, 2.0);
    let mut rig = Rig::new(48_000.0);
    rig.controller.load_sample(OPEN_HAT, &path).unwrap();
    rig.track_steps(OPEN_HAT, &[0])
        .track_steps(CLOSED_HAT, &[2]);
    rig.act(SetKnob {
        track: CLOSED_HAT,
        knob: Knob::Level,
        value: 0.0,
    });
    rig.act(Play).render(24_000);
    assert!(peak(&rig.left[11_000..12_000]) > 0.4);
    assert!(peak(&rig.left[13_000..]) < 1e-4);
}

#[test]
fn changing_what_a_track_plays_ends_the_old_sound() {
    let disk = Disk::new();
    let (one, other) = (disk.sine(500.0, 5.0), disk.sine(700.0, 5.0));
    let quiet_soon_after = |rig: &mut Rig, change: &dyn Fn(&mut Rig)| {
        rig.act(PlayVoice { track: OPEN_HAT }).render(2400);
        assert!(peak(&rig.left[1200..]) > 0.01, "it rings");
        change(rig);
        rig.render(9600);
        // A fade takes 18 ms at most, which is 864 frames.
        assert!(peak(&rig.left[2400 + 1000..]) < 1e-4);
    };
    // From the synthesized voice, which rings for long with this decay.
    let mut rig = Rig::new(48_000.0);
    rig.act(SetKnob {
        track: OPEN_HAT,
        knob: Knob::Decay,
        value: 100.0,
    });
    quiet_soon_after(&mut rig, &|rig| {
        rig.controller.load_sample(OPEN_HAT, &one).unwrap();
    });
    let changes: [&dyn Fn(&mut Rig); 2] = [
        &|rig| rig.controller.load_sample(OPEN_HAT, &other).unwrap(),
        &|rig| _ = rig.act(RemoveSample { track: OPEN_HAT }),
    ];
    for change in changes {
        let mut rig = Rig::new(48_000.0);
        rig.controller.load_sample(OPEN_HAT, &one).unwrap();
        quiet_soon_after(&mut rig, change);
    }
}

#[test]
fn nothing_clicks_when_a_sample_is_cut_off_or_replaced() {
    let disk = Disk::new();
    // Its cosine starts at full level, which would be a click of its own, so
    // this one starts softly.
    let soft = |hz: f64| {
        let mut audio = sine(hz, 48_000, 2.0);
        for (i, x) in audio.iter_mut().take(4800).enumerate() {
            *x *= i as f64 / 4800.0;
        }
        disk.file(&format!("{hz}.wav"), &wav(Kind::Int24, 48_000, 1, &audio))
    };
    let (one, other) = (soft(100.0), soft(130.0));
    let start = |rig: &mut Rig| {
        rig.controller.load_sample(KICK, &one).unwrap();
        rig.act(PlayVoice { track: KICK }).render(10_100);
    };
    let smooth = {
        let mut rig = Rig::new(48_000.0);
        start(&mut rig);
        biggest_jump(&rig.left)
    };
    let changes: [&dyn Fn(&mut Rig); 5] = [
        &|rig| _ = rig.act(PlayVoice { track: KICK }),
        &|rig| rig.controller.load_sample(KICK, &other).unwrap(),
        &|rig| _ = rig.act(RemoveSample { track: KICK }),
        &|rig| rig.controller.new_project(),
        &|rig| {
            rig.act(SetKnob {
                track: KICK,
                knob: Knob::Tune,
                value: 7.0,
            });
        },
    ];
    for (i, change) in changes.iter().enumerate() {
        let mut rig = Rig::new(48_000.0);
        start(&mut rig);
        change(&mut rig);
        rig.render(10_000);
        let jump = biggest_jump(&rig.left);
        assert!(jump < 3.0 * smooth, "change {i}: {jump} beside {smooth}");
    }
}

#[test]
fn the_fastest_ratchet_of_a_long_sample_does_not_click() {
    let disk = Disk::new();
    let mut audio = sine(100.0, 48_000, 3.0);
    for (i, x) in audio.iter_mut().take(200).enumerate() {
        *x *= i as f64 / 200.0;
    }
    let path = disk.file("a.wav", &wav(Kind::Int24, 48_000, 1, &audio));
    let mut rig = Rig::new(48_000.0);
    rig.controller.load_sample(KICK, &path).unwrap();
    rig.act(SetTempo(400.0)).act(SetSwing(75.0));
    for step in 0..16 {
        rig.steps(&[step]).act(SetRatchet {
            track: KICK,
            step,
            ratchet: 4,
        });
    }
    rig.act(Play).render(48_000);
    assert!(
        biggest_jump(&rig.left) < 0.03,
        "{}",
        biggest_jump(&rig.left)
    );
}

#[test]
fn loading_and_going_back_can_be_undone() {
    let disk = Disk::new();
    let path = disk.sine(500.0, 0.1);
    let mut rig = Rig::new(48_000.0);
    let name = |rig: &Rig| kit(rig).sample(KICK).map(|sample| sample.name().to_owned());
    rig.controller.load_sample(KICK, &path).unwrap();
    let loaded = name(&rig);
    assert!(loaded.is_some() && rig.controller.has_unsaved_changes());
    rig.act(Undo);
    assert!(name(&rig).is_none() && !rig.controller.has_unsaved_changes());
    rig.act(Redo);
    assert_eq!(name(&rig), loaded);
    rig.act(PlayVoice { track: KICK }).render(4800);
    assert!((pitch(&rig.left, 48_000.0) - 500.0).abs() < 1.0);
    rig.act(RemoveSample { track: KICK });
    assert!(name(&rig).is_none());
    rig.act(Undo);
    assert_eq!(name(&rig), loaded);
}

fn names(rig: &Rig) -> [Option<String>; TRACKS] {
    std::array::from_fn(|track| kit(rig).sample(track).map(|sample| sample.name().into()))
}

#[test]
fn a_kit_replaces_the_sound_of_every_track_in_one_edit() {
    let disk = Disk::new();
    let path = disk.sine(500.0, 0.1);
    let contents = wav(Kind::Int24, 48_000, 1, &sine(800.0, 48_000, 0.1));
    let mut rig = Rig::new(48_000.0);
    // One on a track that the kit has a sample for, and one on another.
    rig.controller.load_sample(KICK, &path).unwrap();
    rig.controller.load_sample(SNARE, &path).unwrap();
    let before = names(&rig);
    let samples = std::array::from_fn(|track| {
        let sample = Sample::from_wav(format!("New {track}"), &contents);
        (track != SNARE).then(|| sample.unwrap())
    });
    rig.act(Play).controller.load_kit(samples);
    let after = names(&rig);
    for (track, name) in after.iter().enumerate() {
        let expected = (track != SNARE).then(|| format!("New {track}"));
        assert_eq!(*name, expected);
    }
    rig.act(Stop).act(PlayVoice { track: KICK }).render(4800);
    assert!((pitch(&rig.left, 48_000.0) - 800.0).abs() < 1.0);

    rig.act(Undo);
    assert_eq!(names(&rig), before);
    rig.act(Redo);
    assert_eq!(names(&rig), after);
}

#[test]
fn a_file_in_memory_is_read_as_one_on_the_disk_is() {
    let disk = Disk::new();
    let contents = wav(Kind::Int16, 44_100, 2, &sine(500.0, 44_100, 0.1));
    let path = disk.file("Boom.wav", &contents);
    let read = Sample::from_wav("Boom".into(), &contents).unwrap();
    assert!(read == Sample::read(&path).unwrap());
    let bad = Sample::from_wav("Boom".into(), b"404: Not Found");
    assert!(matches!(bad, Err(SampleError::NotWav)));
}

#[test]
fn another_project_has_another_number() {
    let mut rig = Rig::new(48_000.0);
    let first = rig.controller.project_number();
    rig.act(ToggleMute { track: KICK }).act(Undo);
    assert_eq!(rig.controller.project_number(), first);
    rig.controller.new_project();
    assert_ne!(rig.controller.project_number(), first);
}

#[test]
fn a_project_keeps_its_samples_without_their_files() {
    let disk = Disk::new();
    let project = disk.0.path().join("a.runpukone");
    let audio = sine(500.0, 44_100, 0.3);
    let path = disk.file("Boom.wav", &wav(Kind::Float32, 44_100, 2, &audio));
    let mut rig = Rig::new(48_000.0);
    let turn = |knob, value| SetKnob {
        track: KICK,
        knob,
        value,
    };
    rig.act(turn(Knob::Click, 80.0));
    rig.controller.load_sample(KICK, &path).unwrap();
    rig.act(turn(Knob::Tune, 2.5));
    rig.controller.save(&project).unwrap();
    assert!(!rig.controller.has_unsaved_changes());
    fs::remove_file(path).unwrap();

    let mut opened = Rig::new(48_000.0);
    opened.controller.open(&project).unwrap();
    assert_eq!(
        opened.controller.state().project,
        rig.controller.state().project
    );
    for rig in [&mut rig, &mut opened] {
        rig.act(PlayVoice { track: KICK }).render(24_000);
    }
    assert!(peak(&rig.left) > 0.1);
    assert_eq!(rig.left, opened.left);
    opened.act(RemoveSample { track: KICK });
    assert_eq!(kit(&opened).get(KICK, Knob::Click), 80.0);
}

fn json(path: &Path) -> serde_json::Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

#[test]
fn only_a_project_with_samples_needs_the_newer_version() {
    let disk = Disk::new();
    let project = disk.0.path().join("a.runpukone");
    let mut rig = Rig::new(48_000.0);
    rig.controller.save(&project).unwrap();
    assert_eq!(json(&project)["version"], 1);
    assert!(json(&project).get("samples").is_none());
    let path = disk.sine(500.0, 0.1);
    rig.controller.load_sample(KICK, &path).unwrap();
    rig.controller.save(&project).unwrap();
    assert_eq!(json(&project)["version"], 2);
}

#[test]
fn a_project_with_a_damaged_sample_is_refused() {
    let disk = Disk::new();
    let project = disk.0.path().join("a.runpukone");
    let mut rig = Rig::new(48_000.0);
    let path = disk.sine(500.0, 0.1);
    rig.controller.load_sample(KICK, &path).unwrap();
    rig.controller.save(&project).unwrap();
    let good = json(&project);
    let too_long = "AAAA".repeat(48_000 * LONGEST_SAMPLE as usize + 1);
    for (key, value) in [
        ("audio", "not Base64!".into()),
        ("audio", "".into()),
        ("audio", "AAA=".into()),
        ("audio", too_long.into()),
        ("knobs", serde_json::json!({ "click": 50.0 })),
        ("knobs", serde_json::json!({ "decay": 101.0 })),
    ] {
        let mut bad = good.clone();
        bad["samples"][0][key] = value;
        fs::write(&project, bad.to_string()).unwrap();
        let result = Project::read(&project);
        assert!(matches!(result, Err(OpenError::Damaged(_))), "{key}");
    }
}

#[test]
fn work_with_samples_survives_a_crash() {
    let disk = Disk::new();
    let folder = tempfile::tempdir().unwrap();
    let start = || Autosave::start(folder.path(), Duration::ZERO, || ());
    let mut rig = Rig::new(48_000.0);
    let mut autosave = start();
    let path = disk.sine(500.0, 0.1);
    rig.controller.load_sample(KICK, &path).unwrap();
    autosave.follow(&rig.controller, None);
    drop(autosave);
    let mut restored = Rig::new(48_000.0);
    let mut autosave = start();
    assert!(autosave.leftover().is_some());
    autosave.restore(&mut restored.controller);
    assert_eq!(kit(&restored), kit(&rig));
}

#[test]
fn an_export_has_the_sample_in_it() {
    let disk = Disk::new();
    let path = disk.sine(500.0, 0.1);
    let mut rig = Rig::new(48_000.0);
    rig.controller.load_sample(KICK, &path).unwrap();
    rig.steps(&[0]);
    let settings = ExportSettings {
        bars: 1,
        ..ExportSettings::default()
    };
    let project = rig.controller.state().project.clone();
    let (told, changes) = channel();
    let on_change = move || told.send(()).unwrap_or_default();
    let mut export = Export::start(project, settings, "Beat", disk.0.path(), on_change);
    let exported = loop {
        if let Some(result) = export.take_result() {
            break result.unwrap().path;
        }
        changes.recv().expect("the result is told as well");
    };
    let mut heard = Rig::new(48_000.0);
    heard.controller.load_sample(SNARE, &exported).unwrap();
    heard.act(PlayVoice { track: SNARE }).render(4800);
    assert!((pitch(&heard.left, 48_000.0) - 500.0).abs() < 1.0);
}

#[test]
fn a_file_that_cannot_be_used_changes_nothing() {
    let disk = Disk::new();
    let second = sine(500.0, 8000, 1.0);
    let longest = LONGEST_SAMPLE as usize * 8000;
    let mut not_numbers = second.clone();
    not_numbers[100] = f64::NAN;
    let good = wav(Kind::Int16, 8000, 1, &second);
    let format_end = 12 + 8 + 16;
    type Bad = (&'static str, Vec<u8>, fn(&SampleError) -> bool);
    let bad: Vec<Bad> = vec![
        ("empty", vec![], |e| matches!(e, SampleError::NotWav)),
        ("text", b"This is no WAV file.".to_vec(), |e| {
            matches!(e, SampleError::NotWav)
        }),
        ("cut off", good[..format_end].to_vec(), |e| {
            matches!(e, SampleError::Damaged(_))
        }),
        ("in header", good[..25].to_vec(), |e| {
            matches!(e, SampleError::Damaged(_))
        }),
        ("no channels", header_and(1, 16, 8000, 0, &[0; 8]), |e| {
            matches!(e, SampleError::Damaged(_))
        }),
        ("8 bits", header_and(1, 8, 8000, 1, &[9; 800]), |e| {
            matches!(e, SampleError::Unsupported)
        }),
        ("ADPCM", header_and(2, 4, 8000, 2, &[9; 800]), |e| {
            matches!(e, SampleError::Unsupported)
        }),
        ("no rate", header_and(1, 16, 0, 1, &[9; 800]), |e| {
            matches!(e, SampleError::Unsupported)
        }),
        ("silent", wav(Kind::Int16, 8000, 1, &[0.0; 800]), |e| {
            matches!(e, SampleError::Silent)
        }),
        ("no frames", wav(Kind::Int16, 8000, 1, &[]), |e| {
            matches!(e, SampleError::Silent)
        }),
        (
            "too long",
            wav(Kind::Int16, 8000, 1, &vec![0.1; longest + 1]),
            |e| matches!(e, SampleError::TooLong),
        ),
        ("NaN", wav(Kind::Float32, 8000, 1, &not_numbers), |e| {
            matches!(e, SampleError::Damaged(_))
        }),
    ];
    let mut rig = Rig::new(48_000.0);
    let before = rig.controller.state().clone();
    for (name, contents, expected) in bad {
        let path = disk.file(name, &contents);
        let error = rig.controller.load_sample(KICK, &path).unwrap_err();
        assert!(expected(&error), "{name}: {error:?}");
        assert_eq!(*rig.controller.state(), before);
    }
    let missing = rig.controller.load_sample(KICK, Path::new("/nowhere.wav"));
    assert!(matches!(missing, Err(SampleError::Unreadable(_))));
    let folder = rig.controller.load_sample(KICK, disk.0.path());
    assert!(matches!(folder, Err(SampleError::Unreadable(_))));
    // The longest one that fits.
    let path = disk.file("fits", &wav(Kind::Int16, 8000, 1, &vec![0.1; longest]));
    rig.controller.load_sample(KICK, &path).unwrap();
}
