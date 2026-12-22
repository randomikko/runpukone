//! Saving, opening and starting projects.

mod common;
use common::{KICK, Rig, SNARE};
use runpukone_core::Action::*;
use runpukone_core::{Delay, Knob, NoteLength, PATTERNS, Pattern, Project, Reverb, Sends};
use serde_json::{Value, json};
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use tempfile::TempDir;

/// A folder of its own for a test, removed at the end, and a file name in it.
fn new_file() -> (TempDir, PathBuf) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("Beat.runpukone");
    (folder, path)
}

/// Moves everything in a project away from its default.
fn change_everything(rig: &mut Rig) {
    rig.act(SetTempo(133.7))
        .act(SetSwing(61.3))
        .act(SetDrive(100.0 / 3.0));
    for pattern in 1..PATTERNS {
        rig.act(ChoosePattern(pattern));
        rig.track_steps(pattern % 8, &[pattern]);
        rig.act(SetTrackLength {
            track: 7 - pattern % 8,
            length: pattern,
        });
    }
    rig.act(ChoosePattern(0));
    for track in 0..8 {
        rig.track_steps(track, &[track, 15 - track, 8]);
        rig.act(SetTrackLength {
            track,
            length: 16 - track,
        });
        for step in 0..16 {
            let velocity = (1 + 7 * step + track) as u8;
            rig.act(SetVelocity {
                track,
                step,
                velocity,
            });
            let probability = (99 - 6 * step - track) as u8;
            rig.act(SetProbability {
                track,
                step,
                probability,
            });
            let ratchet = (1 + (step + track) % 4) as u8;
            rig.act(SetRatchet {
                track,
                step,
                ratchet,
            });
        }
        for (i, &knob) in Knob::of(track).iter().enumerate() {
            // Thirds have no exact decimal form.
            let (low, high) = knob.range().into_inner();
            let value = low + (high - low) * (1 + track + i) as f64 / 15.0;
            rig.act(SetKnob { track, knob, value });
        }
        let sends = Sends {
            reverb: 100.0 / (track + 3) as f64,
            delay: 200.0 / (track + 3) as f64,
        };
        rig.act(SetSends { track, sends });
    }
    rig.act(SetReverb(Reverb {
        decay: 100.0 / 3.0,
        tone: 200.0 / 3.0,
    }))
    .act(SetDelay(Delay {
        time: NoteLength::EighthTriplet,
        feedback: 100.0 / 3.0,
        tone: 200.0 / 3.0,
    }));
    rig.act(ToggleMute { track: 2 })
        .act(ToggleMute { track: 5 })
        .act(ToggleSolo { track: 0 })
        .act(ToggleSolo { track: 2 })
        .act(ToggleSolo { track: 4 });
}

#[test]
fn a_reopened_project_is_the_same_and_sounds_the_same() {
    let (_folder, path) = new_file();
    let mut original = Rig::new(48_000.0);
    change_everything(&mut original);
    original.controller.save(&path).unwrap();

    let mut reopened = Rig::new(48_000.0);
    reopened.controller.open(&path).unwrap();
    let project = |rig: &Rig| rig.controller.state().project.clone();
    assert_eq!(project(&reopened), project(&original));

    for rig in [&mut original, &mut reopened] {
        rig.act(Play);
        for pattern in 0..PATTERNS {
            rig.act(ChoosePattern(pattern)).render(100_000);
        }
    }
    assert_eq!(reopened.hits, original.hits);
    assert!(reopened.left == original.left && reopened.right == original.right);
    assert!(original.left.iter().any(|&s| s != 0.0));
}

#[test]
fn the_file_is_json_with_a_version_number() {
    let (_folder, path) = new_file();
    let mut rig = Rig::new(48_000.0);
    rig.act(SetTempo(97.5));
    rig.controller.save(&path).unwrap();
    let json: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(json["version"], 1);
    assert_eq!(json["tempo"], 97.5);
}

#[test]
fn the_slowest_and_the_fastest_tempo_survive_saving_and_opening() {
    for (tempo, second_step) in [(10.0, 72_000), (400.0, 1800)] {
        let (_folder, path) = new_file();
        let mut rig = Rig::new(48_000.0);
        rig.steps(&[0, 1]).act(SetTempo(tempo));
        rig.controller.save(&path).unwrap();

        let mut reopened = Rig::new(48_000.0);
        reopened.controller.open(&path).unwrap();
        assert_eq!(reopened.controller.state().project.tempo, tempo);
        reopened.act(Play).render(second_step + 1);
        assert_eq!(reopened.hit_frames(), [0, second_step as u64]);
    }
}

#[test]
fn a_file_from_before_there_were_16_patterns_opens_with_the_rest_empty() {
    let (_folder, path) = new_file();
    let mut original = Rig::new(48_000.0);
    original.steps(&[3]).controller.save(&path).unwrap();
    let mut json: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let patterns = json["patterns"].as_array_mut().unwrap();
    assert_eq!(patterns.len(), PATTERNS);
    patterns.truncate(1);
    fs::write(&path, serde_json::to_vec(&json).unwrap()).unwrap();

    let mut reopened = Rig::new(48_000.0);
    reopened.controller.open(&path).unwrap();
    let patterns: [Pattern; PATTERNS] = reopened.controller.state().project.patterns;
    assert_eq!(patterns, original.controller.state().project.patterns);
}

/// Tries to open a file with these contents while a beat plays, checks that
/// nothing changes, and returns the message.
fn refused(contents: &[u8]) -> String {
    let (_folder, path) = new_file();
    fs::write(&path, contents).unwrap();
    let mut rig = Rig::new(48_000.0);
    let mut undisturbed = Rig::new(48_000.0);
    for rig in [&mut rig, &mut undisturbed] {
        change_everything(rig);
        rig.act(Play).render(10_000);
    }
    let error = rig.controller.open(&path).expect_err("should be refused");
    assert_eq!(rig.controller.state(), undisturbed.controller.state());
    rig.render(10_000);
    undisturbed.render(10_000);
    assert!(rig.left == undisturbed.left && rig.right == undisturbed.right);
    error.to_string()
}

/// The contents of a good file, after `change`.
fn altered(change: impl FnOnce(&mut Value)) -> Vec<u8> {
    let (_folder, path) = new_file();
    Rig::new(48_000.0).controller.save(&path).unwrap();
    let mut json = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    change(&mut json);
    serde_json::to_vec(&json).unwrap()
}

#[test]
fn a_file_with_a_value_out_of_range_is_refused() {
    for (place, value) in [
        ("/tempo", json!(9.9)),
        ("/tempo", json!(400.1)),
        ("/tempo", json!(1e300)),
        ("/swing", json!(76)),
        ("/effects/drive", json!(-0.1)),
        ("/effects/drive", json!(100.1)),
        ("/kit/0/drive", json!(-1)),
        ("/kit/7/tune", json!(12.5)),
        ("/effects/sends/0/reverb", json!(-1)),
        ("/effects/sends/7/delay", json!(101)),
        ("/effects/reverb/decay", json!(101)),
        ("/effects/reverb/tone", json!(-1)),
        ("/effects/delay/time", json!("whole")),
        ("/effects/delay/feedback", json!(91)),
        ("/effects/delay/tone", json!(1e300)),
        ("/patterns/0/tracks/3/length", json!(0)),
        ("/patterns/0/tracks/3/length", json!(17)),
        ("/patterns/0/tracks/3/steps/5/velocity", json!(0)),
        ("/patterns/0/tracks/3/steps/5/velocity", json!(128)),
        ("/patterns/0/tracks/3/steps/5/velocity", json!(1000)),
        ("/patterns/0/tracks/3/steps/5/probability", json!(101)),
        ("/patterns/0/tracks/3/steps/5/probability", json!(-1)),
        ("/patterns/0/tracks/3/steps/5/ratchet", json!(0)),
        ("/patterns/0/tracks/3/steps/5/ratchet", json!(5)),
        ("/patterns/15/tracks/7/steps/15/velocity", json!(0)),
        ("/patterns/15/tracks/7/length", json!(0)),
    ] {
        let good = altered(|_| {});
        assert!(
            serde_json::from_slice::<Value>(&good)
                .unwrap()
                .pointer(place)
                .is_some()
        );
        let message = refused(&altered(|json| *json.pointer_mut(place).unwrap() = value));
        assert!(message.contains("damaged"), "{place}: {message}");
    }
}

#[test]
fn a_file_from_before_steps_had_a_probability_and_a_ratchet_plays_as_it_did() {
    let (_folder, path) = new_file();
    let old = altered(|json| {
        for track in json["patterns"][0]["tracks"].as_array_mut().unwrap() {
            for step in track["steps"].as_array_mut().unwrap() {
                let step = step.as_object_mut().unwrap();
                step.remove("probability").unwrap();
                step.remove("ratchet").unwrap();
            }
        }
    });
    fs::write(&path, old).unwrap();
    let mut rig = Rig::new(48_000.0);
    rig.controller.open(&path).unwrap();
    let project = &rig.controller.state().project;
    assert_eq!(*project, runpukone_core::Project::default());
}

#[test]
fn a_damaged_file_is_refused() {
    let good = altered(|_| {});
    let text = String::from_utf8(good.clone()).unwrap();
    let too_big = text.replacen("120.0", "1e999", 1);
    let not_a_number = text.replacen("120.0", "NaN", 1);
    assert!(too_big != text && not_a_number != text);
    let remove = |place: &'static str, key: &'static str| {
        altered(|json| {
            let object = json.pointer_mut(place).unwrap().as_object_mut().unwrap();
            object.remove(key).unwrap();
        })
    };
    for (what, contents) in [
        ("empty", vec![]),
        ("cut short", good[..good.len() / 2].to_vec()),
        ("not text", vec![0xff, 0x00, 0xfe]),
        ("another kind of JSON", b"[1, 2, 3]".to_vec()),
        ("infinite tempo", too_big.into_bytes()),
        ("tempo that is not a number", not_a_number.into_bytes()),
        ("no tempo", remove("", "tempo")),
        ("no version", remove("", "version")),
        ("version 0", altered(|json| json["version"] = json!(0))),
        ("no patterns", altered(|json| json["patterns"] = json!([]))),
        (
            "17 patterns",
            altered(|json| {
                let patterns = json["patterns"].as_array_mut().unwrap();
                patterns.push(patterns[0].clone());
            }),
        ),
        (
            "7 tracks",
            altered(|json| {
                json["patterns"][0]["tracks"].as_array_mut().unwrap().pop();
            }),
        ),
        (
            "a knob that the voice doesn't have",
            altered(|json| json["kit"][0]["spread"] = json!(10.0)),
        ),
    ] {
        let message = refused(&contents);
        assert!(message.contains("damaged"), "{what}: {message}");
    }
}

#[test]
fn a_file_from_before_there_were_effects_opens_without_any() {
    let (_folder, path) = new_file();
    let old = altered(|json| {
        json.as_object_mut().unwrap().remove("effects").unwrap();
    });
    fs::write(&path, old).unwrap();
    let mut rig = Rig::new(48_000.0);
    rig.act(SetDrive(50.0)).controller.open(&path).unwrap();
    assert_eq!(rig.controller.state().project, Project::default());
}

#[test]
fn a_file_from_a_newer_version_is_refused_with_its_own_message() {
    // Whatever else has changed in it.
    let message = refused(br#"{"version": 2, "tempo": "fast"}"#);
    assert!(message.contains("newer version"), "{message}");
}

#[test]
fn a_file_that_cannot_be_read_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let mut rig = Rig::new(48_000.0);
    change_everything(&mut rig);
    let before = rig.controller.state().clone();
    for path in [folder.path().join("missing"), folder.path().to_owned()] {
        assert!(rig.controller.open(&path).is_err());
        assert_eq!(*rig.controller.state(), before);
    }
}

/// Files that users have already saved use these names.
#[test]
fn a_file_has_the_knobs_of_each_track_by_these_names() {
    let (_folder, path) = new_file();
    Rig::new(48_000.0).controller.save(&path).unwrap();
    let json: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let own = [
        &["click", "drive"][..],
        &["snappiness", "tone"],
        &["spread"],
        &["tone"],
        &["tone"],
        &["sweep"],
        &["tone"],
        &["tone"],
    ];
    for (track, own) in own.into_iter().enumerate() {
        let mut expected = [&["level", "pan", "tune", "decay"], own].concat();
        expected.sort();
        let knobs = json["kit"][track].as_object().unwrap();
        assert!(knobs.keys().eq(&expected), "track {track}: {knobs:?}");
    }
}

#[test]
fn a_new_project_is_as_empty_as_at_the_start() {
    let mut rig = Rig::new(48_000.0);
    change_everything(&mut rig);
    rig.controller.new_project();
    let mut fresh = Rig::new(48_000.0);
    assert_eq!(rig.controller.state(), fresh.controller.state());

    // Silent, until steps are added: then it sounds like any new project.
    rig.act(Play).render(100_000);
    assert_eq!(rig.hits, []);
    fresh.act(Play).render(100_000);
    for rig in [&mut rig, &mut fresh] {
        rig.all_steps().render(100_000);
    }
    assert!(rig.left == fresh.left && rig.right == fresh.right);
}

#[test]
fn the_demo_beat_plays_and_has_nothing_to_save() {
    let mut rig = Rig::new(48_000.0);
    rig.controller.load_demo();
    assert!(!rig.controller.has_unsaved_changes());
    let bar = (4.0 * 60.0 / rig.controller.state().project.tempo * 48_000.0) as usize;
    rig.act(Play).render(bar);
    let mut tracks: Vec<_> = rig.hits.iter().map(|hit| hit.track).collect();
    tracks.sort();
    tracks.dedup();
    assert!(tracks.len() >= 4, "a full beat, not only {tracks:?}");
    assert_eq!(rig.hits[0].frame, 0, "heard right away");
    let peak = rig.left.iter().chain(&rig.right).map(|s| s.abs());
    let peak = peak.fold(0.0, f64::max);
    assert!((0.3..1.0).contains(&peak), "loud but not clipping: {peak}");
}

#[test]
fn changes_are_unsaved_until_they_are_saved_or_taken_back() {
    let (_folder, path) = new_file();
    let mut rig = Rig::new(48_000.0);
    assert!(!rig.controller.has_unsaved_changes());
    for edit in [
        ToggleStep { track: 1, step: 2 },
        SetVelocity {
            track: 1,
            step: 3,
            velocity: 9,
        },
        SetProbability {
            track: 1,
            step: 3,
            probability: 9,
        },
        SetRatchet {
            track: 1,
            step: 3,
            ratchet: 2,
        },
        SetTrackLength {
            track: 1,
            length: 9,
        },
        SetTempo(99.0),
        SetSwing(66.0),
        SetDrive(66.0),
        SetKnob {
            track: 1,
            knob: Knob::Tone,
            value: 9.0,
        },
        ToggleMute { track: 1 },
        ToggleSolo { track: 1 },
        SetSends {
            track: 1,
            sends: Sends {
                reverb: 9.0,
                delay: 0.0,
            },
        },
        SetReverb(Reverb {
            decay: 9.0,
            ..Reverb::default()
        }),
        SetDelay(Delay {
            time: NoteLength::Half,
            ..Delay::default()
        }),
    ] {
        rig.act(edit);
        assert!(rig.controller.has_unsaved_changes(), "{edit:?}");
        rig.controller.save(&path).unwrap();
        assert!(!rig.controller.has_unsaved_changes(), "{edit:?}");
    }
    // Playing is not a change.
    rig.act(Play).act(PlayVoice { track: 0 }).render(10_000);
    assert!(!rig.controller.has_unsaved_changes());

    rig.act(ToggleMute { track: 2 });
    assert!(rig.controller.has_unsaved_changes());
    rig.act(ToggleMute { track: 2 });
    assert!(!rig.controller.has_unsaved_changes());
}

#[test]
fn only_a_successful_open_or_a_new_project_drops_unsaved_changes() {
    let (_folder, path) = new_file();
    let mut rig = Rig::new(48_000.0);
    rig.steps(&[0]).controller.save(&path).unwrap();
    rig.steps(&[1]);
    assert!(rig.controller.open(&path.with_extension("nope")).is_err());
    assert!(rig.controller.has_unsaved_changes());
    rig.controller.open(&path).unwrap();
    assert!(!rig.controller.has_unsaved_changes());
    rig.steps(&[1]);
    rig.controller.new_project();
    assert!(!rig.controller.has_unsaved_changes());
}

#[test]
fn a_playing_beat_carries_on_in_time_when_another_project_is_opened() {
    // At 120 BPM a step lasts 6000 samples. The other project has other steps
    // and arrives in the middle of step 2.
    let (_folder, path) = new_file();
    let mut other = Rig::new(48_000.0);
    other.track_steps(SNARE, &[2, 3, 5]);
    other.controller.save(&path).unwrap();

    let mut rig = Rig::with_block(48_000.0, 1000);
    rig.steps(&[0, 1, 2, 3, 4, 5]).act(Play).render(15_000);
    rig.controller.open(&path).unwrap();
    rig.render(20_000);
    assert!(rig.controller.state().playing);
    let hits: Vec<_> = rig.hits.iter().map(|hit| (hit.track, hit.frame)).collect();
    assert_eq!(
        hits,
        [
            (KICK, 0),
            (KICK, 6000),
            (KICK, 12_000),
            (SNARE, 18_000),
            (SNARE, 30_000)
        ]
    );
}

#[test]
fn a_project_opened_while_the_sound_is_away_arrives_in_full() {
    // Nothing is rendered meanwhile, so more waits than fits in the queue.
    let (_folder, path) = new_file();
    let mut original = Rig::new(48_000.0);
    change_everything(&mut original);
    original.controller.save(&path).unwrap();

    let mut rig = Rig::new(48_000.0);
    for _ in 0..10 {
        rig.controller.new_project();
        rig.controller.open(&path).unwrap();
    }
    rig.render(1000);
    rig.left.clear();
    rig.right.clear();
    rig.hits.clear();
    rig.act(Play).render(50_000);

    original.render(1000);
    original.left.clear();
    original.right.clear();
    original.act(Play).render(50_000);
    assert_eq!(rig.hits, original.hits);
    assert!(rig.left == original.left && rig.right == original.right);
}

#[test]
fn saving_puts_a_whole_new_file_in_place_of_the_old_one() {
    let (folder, path) = new_file();
    let mut rig = Rig::new(48_000.0);
    rig.controller.save(&path).unwrap();
    let old = fs::read(&path).unwrap();
    // Another name for the same file on disk. If saving wrote into that file,
    // a crash halfway would leave it damaged.
    let same_file = folder.path().join("same file");
    fs::hard_link(&path, &same_file).unwrap();

    rig.act(SetTempo(99.0)).controller.save(&path).unwrap();
    assert_eq!(fs::read(&same_file).unwrap(), old);
    assert_ne!(fs::read(&path).unwrap(), old);
    let files = fs::read_dir(folder.path()).unwrap().count();
    assert_eq!(files, 2, "nothing else is left behind");
}

#[test]
fn a_failed_save_leaves_the_old_file_and_the_changes_unsaved() {
    let (folder, path) = new_file();
    let mut rig = Rig::new(48_000.0);
    rig.controller.save(&path).unwrap();
    let old = fs::read(&path).unwrap();
    rig.act(SetTempo(99.0));

    let set_mode = |path: &Path, mode| {
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    };
    // A folder that no file can be added to, and a file that is locked.
    for (locked, mode, open_mode) in [(folder.path(), 0o555, 0o755), (&path, 0o444, 0o644)] {
        set_mode(locked, mode);
        let result = rig.controller.save(&path);
        set_mode(locked, open_mode);
        assert!(result.is_err());
        assert!(rig.controller.has_unsaved_changes());
        assert_eq!(fs::read(&path).unwrap(), old);
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
    }

    let nowhere = folder.path().join("missing folder").join("Beat.runpukone");
    assert!(rig.controller.save(&nowhere).is_err());
    assert!(rig.controller.has_unsaved_changes());
}

#[test]
fn saving_keeps_the_permissions_of_the_file_and_follows_links() {
    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    let (folder, path) = new_file();
    let mut rig = Rig::new(48_000.0);
    rig.controller.save(&path).unwrap();
    let ordinary = folder.path().join("ordinary");
    fs::write(&ordinary, "").unwrap();
    assert_eq!(mode(&path), mode(&ordinary));

    fs::set_permissions(&path, fs::Permissions::from_mode(0o664)).unwrap();
    let link = folder.path().join("link");
    symlink(&path, &link).unwrap();
    rig.act(SetTempo(99.0)).controller.save(&link).unwrap();
    assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
    assert_eq!(mode(&path), 0o664);
    let mut reopened = Rig::new(48_000.0);
    reopened.controller.open(&path).unwrap();
    assert_eq!(reopened.controller.state().project.tempo, 99.0);
}

#[test]
fn undo_cannot_go_back_into_the_previous_project() {
    let (_folder, path) = new_file();
    let mut other = Rig::new(48_000.0);
    other.act(SetTempo(99.0)).controller.save(&path).unwrap();

    let replace: [fn(&mut Rig, &Path); 3] = [
        |rig, _| rig.controller.new_project(),
        |rig, _| rig.controller.load_demo(),
        |rig, path| rig.controller.open(path).unwrap(),
    ];
    for replace in replace {
        let mut rig = Rig::new(48_000.0);
        change_everything(&mut rig);
        rig.act(Undo).act(BeginEdit).act(SetTempo(77.0));
        replace(&mut rig, &path);
        let project = rig.controller.state().project.clone();
        for action in [EndEdit, Undo, Redo] {
            rig.act(action);
            assert_eq!(rig.controller.state().project, project, "{action:?}");
        }
        // And edits to the new project can be undone.
        rig.act(ToggleMute { track: 0 }).act(Undo).act(Undo);
        assert_eq!(rig.controller.state().project, project);
    }

    // Neither a save nor a failed open forgets anything.
    let mut rig = Rig::new(48_000.0);
    rig.act(SetTempo(77.0)).controller.save(&path).unwrap();
    assert!(rig.controller.open(&path.with_extension("nope")).is_err());
    rig.act(Undo);
    assert_eq!(rig.controller.state().project.tempo, 120.0);
}

#[test]
fn undoing_back_to_the_saved_project_leaves_nothing_to_save() {
    let (_folder, path) = new_file();
    let mut rig = Rig::new(48_000.0);
    rig.steps(&[0]).controller.save(&path).unwrap();
    rig.steps(&[1]).act(Undo);
    assert!(!rig.controller.has_unsaved_changes());
    rig.act(Undo);
    assert!(rig.controller.has_unsaved_changes());
    rig.act(Redo);
    assert!(!rig.controller.has_unsaved_changes());
}
