//! Exporting a pattern as WAV files.

mod common;
use common::*;
use runpukone_core::Action::*;
use runpukone_core::{
    Delay, Export, ExportError, ExportSettings, Exported, Knob, LIMITER_CEILING, NoteLength,
    Project, SampleFormat, Sends, WhichFiles,
};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::mpsc::{Receiver, channel};

const MIX: ExportSettings = ExportSettings {
    pattern: 0,
    bars: 1,
    files: WhichFiles::Mix,
    format: SampleFormat::Float32,
};

fn project(set_up: impl FnOnce(&mut Rig)) -> Project {
    let mut rig = Rig::new(48_000.0);
    set_up(&mut rig);
    rig.controller.state().project.clone()
}

fn one_kick() -> Project {
    project(|rig| {
        rig.steps(&[0]);
    })
}

fn every_step() -> Project {
    project(|rig| {
        rig.all_steps();
    })
}

fn export(
    project: &Project,
    settings: ExportSettings,
    folder: &Path,
) -> Result<Exported, ExportError> {
    Exporting::start(project, settings, "Beat", folder).result()
}

/// An export under way, and what it tells about its progress.
struct Exporting {
    export: Export,
    changes: Receiver<()>,
}

impl Exporting {
    fn start(project: &Project, settings: ExportSettings, name: &str, folder: &Path) -> Self {
        let (told, changes) = channel();
        let on_change = move || told.send(()).unwrap_or_default();
        Self {
            export: Export::start(project.clone(), settings, name, folder, on_change),
            changes,
        }
    }

    fn wait_for_change(&self) {
        self.changes.recv().expect("the result is told as well");
    }

    fn result(&mut self) -> Result<Exported, ExportError> {
        loop {
            self.wait_for_change();
            if let Some(result) = self.export.take_result() {
                return result;
            }
        }
    }
}

/// A WAV file, read by the book: a list of chunks, any of which may be unknown.
struct Wav {
    /// 1 is integers and 3 is floats.
    tag: u16,
    channels: u16,
    sample_rate: u32,
    bits: u16,
    frames: Vec<[f64; 2]>,
}

fn read(path: &Path) -> Wav {
    let bytes = fs::read(path).unwrap();
    let u16_at = |at: usize| u16::from_le_bytes(bytes[at..at + 2].try_into().unwrap());
    let u32_at = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
    assert_eq!((&bytes[..4], &bytes[8..12]), (&b"RIFF"[..], &b"WAVE"[..]));
    assert_eq!(u32_at(4) as usize, bytes.len() - 8);
    let mut wav = Wav {
        tag: 0,
        channels: 0,
        sample_rate: 0,
        bits: 0,
        frames: vec![],
    };
    let mut at = 12;
    while at < bytes.len() {
        let (body, length) = (at + 8, u32_at(at + 4) as usize);
        match &bytes[at..at + 4] {
            b"fmt " => {
                wav.tag = u16_at(body);
                wav.channels = u16_at(body + 2);
                wav.sample_rate = u32_at(body + 4);
                wav.bits = u16_at(body + 14);
                let frame_bytes = wav.channels * wav.bits / 8;
                assert_eq!(u16_at(body + 12), frame_bytes);
                let bytes_a_second = wav.sample_rate * u32::from(frame_bytes);
                assert_eq!(u32_at(body + 8), bytes_a_second);
            }
            b"data" => {
                let size = usize::from(wav.bits / 8);
                let samples = bytes[body..body + length].chunks_exact(size);
                let samples: Vec<f64> = samples
                    .map(|sample| match *sample {
                        [a, b, c] => f64::from(i32::from_le_bytes([0, a, b, c]) >> 8) / 8_388_608.0,
                        [a, b, c, d] => f32::from_le_bytes([a, b, c, d]).into(),
                        _ => panic!("{size} bytes to a sample"),
                    })
                    .collect();
                wav.frames = samples.chunks_exact(2).map(|s| [s[0], s[1]]).collect();
                assert_eq!(wav.frames.len() * 2 * size, length);
            }
            _ => {}
        }
        at = body + length.next_multiple_of(2);
    }
    wav
}

fn names(folder: &Path) -> Vec<String> {
    let entries = fs::read_dir(folder).unwrap();
    let mut names: Vec<_> = entries
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

/// Everything that could be set wrongly at the start of a file.
fn busy_beat(rig: &mut Rig) {
    rig.controller.load_demo();
    rig.act(SetTempo(133.0))
        .act(SetSwing(61.0))
        .act(SetDrive(40.0))
        .act(SetSends {
            track: KICK,
            sends: Sends {
                reverb: 60.0,
                delay: 70.0,
            },
        })
        .act(ToggleMute { track: SNARE })
        .act(SetKnob {
            track: KICK,
            knob: Knob::Pan,
            value: -50.0,
        });
}

#[test]
fn the_stereo_mix_is_what_is_heard_from_its_first_sample_on() {
    let folder = tempfile::tempdir().unwrap();
    let project = project(busy_beat);
    let settings = ExportSettings { bars: 2, ..MIX };
    let exported = export(&project, settings, folder.path()).unwrap();
    let wav = read(&exported.path);

    let mut rig = Rig::new(48_000.0);
    busy_beat(&mut rig);
    // Long enough for the settings to settle, without a sound.
    rig.render(48_000).act(Play);
    let start = rig.left.len();
    // 32 steps of 48000 * 60 / 133 / 4 frames.
    let end = 173_233;
    rig.render(end)
        .act(Stop)
        .render(wav.frames.len() - end + 1000);

    for (i, &frame) in wav.frames.iter().enumerate() {
        let heard = [rig.left[start + i], rig.right[start + i]].map(|side| f64::from(side as f32));
        assert!(frame == heard, "frame {i}: {frame:?} and not {heard:?}");
    }
    // And there is nothing more to hear.
    let rest = &rig.left[start + wav.frames.len()..];
    assert_eq!(rest.len(), 1000);
    assert!(rest.iter().all(|sample| sample.abs() < 1e-9));
}

/// Exports separate tracks and reads them, by file name.
fn export_tracks(project: &Project, settings: ExportSettings) -> (Exported, Vec<(String, Wav)>) {
    let folder = tempfile::tempdir().unwrap();
    let settings = ExportSettings {
        files: WhichFiles::Tracks,
        ..settings
    };
    let exported = export(project, settings, folder.path()).unwrap();
    let files = names(&exported.path).into_iter().map(|name| {
        let wav = read(&exported.path.join(&name));
        (name, wav)
    });
    let files = files.collect();
    (exported, files)
}

fn export_mix(project: &Project, settings: ExportSettings) -> (Exported, Wav) {
    let folder = tempfile::tempdir().unwrap();
    let exported = export(project, settings, folder.path()).unwrap();
    let wav = read(&exported.path);
    (exported, wav)
}

fn peak(frames: &[[f64; 2]]) -> f64 {
    let sides = frames.iter().flatten();
    sides.fold(0.0, |peak, side| peak.max(side.abs()))
}

fn sends(track: usize, reverb: f64, delay: f64) -> runpukone_core::Action {
    let sends = Sends { reverb, delay };
    SetSends { track, sends }
}

#[test]
fn separate_tracks_add_up_to_a_mix_without_effects() {
    let quiet_demo = project(|rig| {
        rig.controller.load_demo();
        for track in 0..8 {
            let (knob, value) = (Knob::Level, 20.0);
            rig.act(SetKnob { track, knob, value });
        }
    });
    let (_, mix) = export_mix(&quiet_demo, MIX);
    let (_, tracks) = export_tracks(&quiet_demo, MIX);
    assert_eq!(tracks.len(), 7, "the cowbell has no steps");
    let sum = |i: usize, side: usize| {
        tracks
            .iter()
            .map(|(_, wav)| wav.frames[i][side])
            .sum::<f64>()
    };
    for i in 0..tracks[0].1.frames.len() {
        for side in 0..2 {
            assert!(
                (sum(i, side) - mix.frames[i][side]).abs() < 1e-6,
                "frame {i}"
            );
        }
    }
}

#[test]
fn separate_tracks_have_no_reverb_delay_drive_or_limiter() {
    let loud = |rig: &mut Rig| {
        rig.all_steps();
        for track in 0..8 {
            let (knob, value) = (Knob::Level, 100.0);
            rig.act(SetKnob { track, knob, value });
        }
    };
    let (_, clean) = export_tracks(&project(loud), MIX);
    let with_effects = project(|rig| {
        loud(rig);
        rig.act(SetDrive(100.0));
        for track in 0..8 {
            rig.act(sends(track, 100.0, 100.0));
        }
    });
    let (_, tracks) = export_tracks(&with_effects, MIX);
    for ((name, clean), (_, wav)) in clean.iter().zip(&tracks) {
        assert!(clean.frames == wav.frames, "{name}");
    }
    assert!(peak(&clean[0].1.frames) > 1.0, "the limiter would act");
}

#[test]
fn separate_tracks_have_the_same_length_and_start_together() {
    // A long tom at the very end, and a short closed hat at the start.
    let beat = project(|rig| {
        rig.track_steps(TOM, &[15]).track_steps(CLOSED_HAT, &[0]);
    });
    let (_, tracks) = export_tracks(&beat, ExportSettings { bars: 3, ..MIX });
    let [(hat_name, hat), (tom_name, tom)] = &tracks[..] else {
        panic!("{} files", tracks.len());
    };
    assert_eq!(
        (&hat_name[..], &tom_name[..]),
        ("4 Closed hat.wav", "6 Tom.wav")
    );
    assert_eq!(hat.frames.len(), tom.frames.len());
    let first_sound = |wav: &Wav| wav.frames.iter().position(|frame| *frame != [0.0; 2]);
    // At 120 BPM a step lasts 6000 frames. A wave may start from zero.
    assert!(first_sound(hat).unwrap() < 10);
    assert!((90_000..90_010).contains(&first_sound(tom).unwrap()));
}

#[test]
fn the_length_is_the_bars_and_then_the_tail() {
    let beat = project(|rig| {
        rig.track_steps(CLOSED_HAT, &[0]);
    });
    for bars in [1, 2, 5] {
        // The last hat is long over when the last bar ends, and the next bar's
        // first one must not be there.
        let (_, tracks) = export_tracks(&beat, ExportSettings { bars, ..MIX });
        let frames = &tracks[0].1.frames;
        assert_eq!(frames.len(), 96_000 * bars as usize);
        let hits = frames
            .chunks(96_000)
            .filter(|bar| peak(&bar[..1000]) > 0.01);
        assert_eq!(hits.count(), bars as usize);
    }
}

#[test]
fn the_tail_holds_the_last_hit_to_its_end() {
    let beat = |step: usize| {
        project(|rig| {
            rig.track_steps(OPEN_HAT, &[step]);
        })
    };
    let (_, first) = export_tracks(&beat(0), MIX);
    let (_, last) = export_tracks(&beat(15), MIX);
    let (first, last) = (&first[0].1.frames, &last[0].1.frames);
    assert!(last.len() > 96_000);
    let ringing = last.len() - 90_000;
    assert!(first[..ringing] == last[90_000..]);
    assert!(peak(&first[ringing..]) == 0.0, "nothing is left out");
}

#[test]
fn the_tail_of_the_mix_holds_the_reverb_and_every_echo() {
    let without = project(|rig| {
        rig.track_steps(RIMSHOT, &[15]);
    });
    let (_, without) = export_mix(&without, MIX);
    for (reverb, delay) in [(100.0, 0.0), (0.0, 100.0)] {
        let with_sends = project(|rig| {
            rig.track_steps(RIMSHOT, &[15])
                .act(sends(RIMSHOT, reverb, delay));
        });
        let (exported, wav) = export_mix(&with_sends, MIX);
        assert!(!exported.faded_out);
        assert!(wav.frames.len() > without.frames.len() + 48_000);
        assert!(peak(&wav.frames[without.frames.len()..]) > 0.001);
        // It has died away, instead of being cut off.
        assert!(peak(&wav.frames[wav.frames.len() - 100..]) < 1e-5);
    }
}

#[test]
fn echoes_that_go_on_for_minutes_fade_out_after_one() {
    let beat = project(|rig| {
        let delay = Delay {
            time: NoteLength::Half,
            feedback: 90.0,
            tone: 100.0,
        };
        rig.track_steps(RIMSHOT, &[0])
            .act(SetTempo(40.0))
            .act(sends(RIMSHOT, 0.0, 100.0))
            .act(SetDelay(delay));
    });
    let (exported, wav) = export_mix(&beat, MIX);
    assert!(exported.faded_out);
    let (bar, second) = (288_000, 48_000);
    assert_eq!(wav.frames.len(), bar + 60 * second);
    // An echo every 3 seconds, the last ones quieter and quieter.
    let echo = |number: usize| peak(&wav.frames[number * 3 * second..][..second / 10]);
    assert!(echo(17) > 0.01, "{}", echo(17));
    assert!(echo(21) < echo(17) / 4.0, "{} {}", echo(21), echo(17));
    assert!(peak(&wav.frames[wav.frames.len() - 100..]) < 1e-5);
}

#[test]
fn only_tracks_that_are_heard_and_have_something_to_play_get_a_file() {
    let names = |set_up: &dyn Fn(&mut Rig)| {
        let beat = project(|rig| {
            rig.steps(&[0])
                .track_steps(SNARE, &[4])
                .track_steps(TOM, &[8]);
            set_up(rig);
        });
        let (_, tracks) = export_tracks(&beat, MIX);
        tracks.into_iter().map(|(name, _)| name).collect::<Vec<_>>()
    };
    let (kick, snare, tom) = ("1 Kick.wav", "2 Snare.wav", "6 Tom.wav");
    assert_eq!(names(&|_| ()), [kick, snare, tom]);
    let muted = |rig: &mut Rig| {
        rig.act(ToggleMute { track: KICK });
    };
    assert_eq!(names(&muted), [snare, tom]);
    let soloed = |rig: &mut Rig| {
        rig.act(ToggleSolo { track: SNARE });
    };
    assert_eq!(names(&soloed), [snare]);
    let outside = |rig: &mut Rig| {
        let (track, length) = (TOM, 8);
        rig.act(SetTrackLength { track, length });
    };
    assert_eq!(names(&outside), [kick, snare]);
}

#[test]
fn a_muted_track_is_not_in_the_mix() {
    let with_snare = |rig: &mut Rig| {
        rig.steps(&[0]).track_steps(SNARE, &[15]);
        rig.act(ToggleMute { track: SNARE });
    };
    let (_, muted) = export_mix(&project(with_snare), MIX);
    let (_, without) = export_mix(&one_kick(), MIX);
    assert!(muted.frames == without.frames);
}

#[test]
fn separate_tracks_come_from_the_same_performance_and_each_export_from_a_new_one() {
    // The open hat sounds just where the closed one doesn't happen to.
    let beat = project(|rig| {
        rig.all_steps();
        for step in 0..16 {
            rig.act(SetProbability {
                track: CLOSED_HAT,
                step,
                probability: 50,
            });
        }
        for track in [KICK, SNARE, CLAP, TOM, RIMSHOT, COWBELL] {
            rig.act(ToggleMute { track });
        }
    });
    for format in [SampleFormat::Int24, SampleFormat::Float32] {
        let settings = ExportSettings {
            bars: 8,
            format,
            ..MIX
        };
        let closed_steps = || {
            let (_, tracks) = export_tracks(&beat, settings);
            let struck = |wav: &Wav, step: usize| {
                // An open hat that is cut off fades for a moment.
                let (before, after) = (step * 6000, step * 6000 + 1500);
                peak(&wav.frames[before + 1000..after]) > 0.001
            };
            let steps = 0..8 * 16;
            let closed: Vec<_> = steps.map(|step| struck(&tracks[0].1, step)).collect();
            for (step, &closed) in closed.iter().enumerate() {
                assert_ne!(closed, struck(&tracks[1].1, step), "step {step}");
            }
            closed
        };
        assert_ne!(closed_steps(), closed_steps());
    }
}

#[test]
fn the_format_is_24_bit_integers_or_32_bit_floats_at_48_khz() {
    let beat = one_kick();
    for (format, tag, bits) in [(SampleFormat::Int24, 1, 24), (SampleFormat::Float32, 3, 32)] {
        let settings = ExportSettings { format, ..MIX };
        let (_, mix) = export_mix(&beat, settings);
        let (_, mut tracks) = export_tracks(&beat, settings);
        for wav in [mix, tracks.remove(0).1] {
            assert_eq!((wav.tag, wav.bits), (tag, bits));
            assert_eq!((wav.channels, wav.sample_rate), (2, 48_000));
        }
    }
    let default = ExportSettings::default();
    assert_eq!(default.format, SampleFormat::Int24);
}

#[test]
fn both_formats_hold_the_same_sound() {
    let beat = project(busy_beat);
    let (_, floats) = export_mix(&beat, MIX);
    let format = SampleFormat::Int24;
    let (_, integers) = export_mix(&beat, ExportSettings { format, ..MIX });
    assert_eq!(floats.frames.len(), integers.frames.len());
    for (float, integer) in floats.frames.iter().zip(&integers.frames) {
        for side in 0..2 {
            let error = (float[side] - integer[side]).abs();
            // Half a step of 24 bits, and what 32-bit floats themselves lose.
            assert!(error <= 0.5 / 8_388_608.0 + 3e-8, "{error}");
        }
    }
    assert!(peak(&integers.frames) <= LIMITER_CEILING);
}

#[test]
fn tracks_too_loud_for_24_bits_are_all_turned_down_by_the_same_amount() {
    let beat = project(|rig| {
        rig.steps(&[0]).track_steps(CLOSED_HAT, &[0, 4]);
        rig.act(SetVelocity {
            track: KICK,
            step: 0,
            velocity: 127,
        });
        for (knob, value) in [(Knob::Level, 100.0), (Knob::Pan, -100.0)] {
            rig.act(SetKnob {
                track: KICK,
                knob,
                value,
            });
        }
    });
    let (as_floats, floats) = export_tracks(&beat, MIX);
    assert_eq!(as_floats.turned_down, 0.0);
    let loudest = peak(&floats[0].1.frames);
    assert!(loudest > 1.5, "{loudest}");

    let format = SampleFormat::Int24;
    let (exported, integers) = export_tracks(&beat, ExportSettings { format, ..MIX });
    let gain = 10_f64.powf(-exported.turned_down / 20.0);
    // As little as possible, in tenths of a decibel.
    assert!((0.98..1.0).contains(&(loudest * gain)));
    assert_eq!(
        exported.turned_down,
        (exported.turned_down * 10.0).round() / 10.0
    );
    for ((name, floats), (_, integers)) in floats.iter().zip(&integers) {
        assert_eq!(floats.frames.len(), integers.frames.len());
        for (float, integer) in floats.frames.iter().zip(&integers.frames) {
            for side in 0..2 {
                assert!((float[side] * gain - integer[side]).abs() < 2e-7, "{name}");
            }
        }
    }
}

#[test]
fn tracks_are_turned_down_for_the_hits_that_really_play() {
    let beat = project(|rig| {
        // A loud hit that may or may not come, and a soft one that always does.
        rig.steps(&[0, 8]);
        for (step, velocity, probability) in [(0, 127, 50), (8, 40, 100)] {
            let track = KICK;
            rig.act(SetVelocity {
                track,
                step,
                velocity,
            })
            .act(SetProbability {
                track,
                step,
                probability,
            });
        }
        for (knob, value) in [(Knob::Level, 100.0), (Knob::Pan, -100.0)] {
            rig.act(SetKnob {
                track: KICK,
                knob,
                value,
            });
        }
    });
    let format = SampleFormat::Int24;
    for _ in 0..20 {
        let (exported, tracks) = export_tracks(&beat, ExportSettings { format, ..MIX });
        let loud = peak(&tracks[0].1.frames[..6000]) > 0.0;
        assert_eq!(exported.turned_down > 0.0, loud);
    }
}

#[test]
fn the_chosen_pattern_is_exported() {
    let beat = project(|rig| {
        rig.steps(&[0]).act(ChoosePattern(6));
        rig.track_steps(COWBELL, &[0]).act(ChoosePattern(0));
    });
    let settings = ExportSettings { pattern: 6, ..MIX };
    let (exported, tracks) = export_tracks(&beat, settings);
    assert_eq!(exported.path.file_name().unwrap(), "Beat pattern 7 tracks");
    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].0, "8 Cowbell.wav");
}

#[test]
fn files_that_are_there_already_are_never_replaced() {
    let folder = tempfile::tempdir().unwrap();
    let beat = one_kick();
    let mine = folder.path().join("Beat pattern 1.wav");
    fs::write(&mine, "mine").unwrap();
    let my_tracks = folder.path().join("Beat pattern 1 tracks");
    fs::create_dir(&my_tracks).unwrap();

    let tracks = ExportSettings {
        files: WhichFiles::Tracks,
        ..MIX
    };
    for settings in [MIX, MIX, tracks, tracks] {
        export(&beat, settings, folder.path()).unwrap();
    }
    let expected = [
        "Beat pattern 1 (2).wav",
        "Beat pattern 1 (3).wav",
        "Beat pattern 1 tracks",
        "Beat pattern 1 tracks (2)",
        "Beat pattern 1 tracks (3)",
        "Beat pattern 1.wav",
    ];
    assert_eq!(names(folder.path()), expected);
    assert_eq!(fs::read(&mine).unwrap(), b"mine");
    assert_eq!(names(&my_tracks), [""; 0]);
}

#[test]
fn a_project_name_that_no_file_could_have_still_works() {
    let folder = tempfile::tempdir().unwrap();
    let beat = one_kick();
    for name in ["", "../a/b:c", &"ä".repeat(200)] {
        let mut exporting = Exporting::start(&beat, MIX, name, folder.path());
        let exported = exporting.result().unwrap();
        assert_eq!(exported.path.parent().unwrap(), folder.path());
        assert!(exported.path.is_file());
    }
}

#[test]
fn an_export_that_is_cancelled_or_dropped_leaves_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let beat = every_step();
    for files in [WhichFiles::Mix, WhichFiles::Tracks] {
        // Far longer than this test may take.
        let settings = ExportSettings {
            bars: 999,
            files,
            format: SampleFormat::Float32,
            ..MIX
        };
        let start = || {
            let mut exporting = Exporting::start(&beat, settings, "Beat", folder.path());
            while exporting.export.percent() < 1 {
                exporting.wait_for_change();
                assert!(exporting.export.take_result().is_none());
            }
            // What is there meanwhile is hidden, and says what it is.
            let [unfinished] = &names(folder.path())[..] else {
                panic!("one folder");
            };
            assert!(unfinished.starts_with(".runpukone-unfinished-"));
            exporting
        };
        let mut exporting = start();
        exporting.export.cancel();
        let result = exporting.result();
        assert!(matches!(result, Err(ExportError::Cancelled)));
        assert_eq!(names(folder.path()), [""; 0]);

        // As when the app quits.
        drop(start());
        assert_eq!(names(folder.path()), [""; 0]);
    }
}

#[test]
fn an_export_that_fails_says_why_and_leaves_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let beat = one_kick();
    let message = |beat: &Project, folder: &Path| {
        [WhichFiles::Mix, WhichFiles::Tracks].map(|files| {
            let settings = ExportSettings { files, ..MIX };
            export(beat, settings, folder).unwrap_err().to_string()
        })
    };

    let gone = folder.path().join("gone");
    assert_eq!(message(&beat, &gone), ["The folder is no longer there."; 2]);
    assert!(!gone.exists());

    let locked = folder.path().join("locked");
    fs::create_dir(&locked).unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o555)).unwrap();
    let denied = "Runpukone isn't allowed to write to that folder.";
    assert_eq!(message(&beat, &locked), [denied; 2]);

    let muted = project(|rig| {
        rig.steps(&[0]).act(ToggleMute { track: KICK });
    });
    let empty = folder.path().join("empty");
    fs::create_dir(&empty).unwrap();
    for silent in [&Project::default(), &muted] {
        for message in message(silent, &empty) {
            assert!(message.starts_with("The pattern has nothing to play."));
        }
    }
    assert_eq!(names(&empty), [""; 0]);
}

/// WAV files give their sizes in 32 bits. At 48 kHz that is 715 827 876 frames
/// of 24-bit stereo, or 536 870 905 of 32-bit float. The longest tail takes
/// 2 880 000 of them. A bar takes 1 152 000 at 10 BPM and 576 000 at 20.
#[test]
fn an_export_too_long_for_a_wav_file_is_refused_before_anything_is_written() {
    let settings = |bars, files, format| ExportSettings {
        bars,
        files,
        format,
        ..MIX
    };
    for (tempo, format, fits, too_long) in [
        (10.0, SampleFormat::Int24, 618, Some(619)),
        (10.0, SampleFormat::Float32, 463, Some(464)),
        (20.0, SampleFormat::Float32, 927, Some(928)),
        (20.0, SampleFormat::Int24, 999, None),
        (400.0, SampleFormat::Float32, 999, None),
    ] {
        let beat = project(|rig| {
            rig.steps(&[0]).act(SetTempo(tempo));
        });
        for files in [WhichFiles::Mix, WhichFiles::Tracks] {
            let good = settings(fits, files, format);
            assert!(good.check_length(tempo).is_ok(), "{fits} at {tempo} BPM");
            let Some(bars) = too_long else { continue };

            let long = settings(bars, files, format);
            assert!(long.check_length(tempo).is_err(), "{bars} at {tempo} BPM");
            // The folder doesn't exist, so trying to write gives another error.
            let gone = Path::new("/gone");
            let message = export(&beat, long, gone).unwrap_err().to_string();
            assert!(
                message.contains(&format!("at most {fits} bars")),
                "{message}"
            );
            let message = export(&beat, good, gone).unwrap_err().to_string();
            assert_eq!(message, "The folder is no longer there.");
        }
    }
}

#[test]
fn the_length_of_an_export_follows_from_its_bars_and_the_tempo() {
    for (bars, tempo, seconds) in [(1, 120.0, 2), (4, 10.0, 96), (999, 400.0, 599)] {
        let settings = ExportSettings { bars, ..MIX };
        assert_eq!(settings.length(tempo).as_secs(), seconds);
    }
}

#[test]
fn progress_goes_from_0_to_100_and_every_change_is_told() {
    let folder = tempfile::tempdir().unwrap();
    let beat = every_step();
    let settings = ExportSettings {
        bars: 50,
        files: WhichFiles::Tracks,
        format: SampleFormat::Int24,
        ..MIX
    };
    let mut exporting = Exporting::start(&beat, settings, "Beat", folder.path());
    let mut seen = vec![0];
    let result = loop {
        exporting.wait_for_change();
        seen.push(exporting.export.percent());
        if let Some(result) = exporting.export.take_result() {
            break result;
        }
    };
    result.unwrap();
    assert!(seen.is_sorted());
    assert_eq!(seen.last(), Some(&100));
    assert!(seen.len() > 50);
}
