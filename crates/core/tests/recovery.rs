//! Autosave, and getting unsaved work back after a crash.

mod common;
use common::Rig;
use runpukone_core::Action::*;
use runpukone_core::{Action, Autosave, PATTERNS, Project};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant, SystemTime};

/// The app, as far as autosave is concerned: a core, the project's own file and
/// a folder for recovery files.
struct App {
    rig: Rig,
    path: Option<PathBuf>,
    autosave: Autosave,
}

impl App {
    fn launch(folder: &Path) -> Self {
        Self {
            rig: Rig::new(48_000.0),
            path: None,
            autosave: Autosave::start(folder, Duration::from_secs(2), || ()),
        }
    }

    fn act(&mut self, action: Action) -> &mut Self {
        self.rig.act(action);
        self.follow()
    }

    fn follow(&mut self) -> &mut Self {
        let path = self.path.as_deref();
        self.autosave.follow(&self.rig.controller, path);
        self
    }

    fn project(&self) -> &Project {
        &self.rig.controller.state().project
    }

    fn save(&mut self, path: &Path) -> &mut Self {
        self.rig.controller.save(path).unwrap();
        self.path = Some(path.to_owned());
        self.follow()
    }

    fn restore(&mut self) -> &mut Self {
        self.path = self.autosave.restore(&mut self.rig.controller);
        self.follow()
    }

    /// What a panic does. An app that is killed is tested further down.
    fn crash(self) {}

    fn quit(mut self) {
        self.autosave.finish();
    }
}

/// The tempo of the work that a new launch would offer.
fn offered(folder: &Path) -> Option<f64> {
    let app = App::launch(folder);
    Some(app.autosave.leftover()?.work.project.tempo)
}

#[test]
fn work_is_offered_after_a_crash_and_can_be_restored() {
    let folder = tempfile::tempdir().unwrap();
    // The folder is made when it is needed.
    let folder = &folder.path().join("Runpukone").join("Recovery");
    let mut app = App::launch(folder);
    assert!(app.autosave.leftover().is_none());
    app.act(SetTempo(133.7))
        .act(ToggleStep { track: 1, step: 2 })
        .act(ToggleMute { track: 3 })
        .act(SetProbability {
            track: 3,
            step: 4,
            probability: 55,
        })
        .act(SetRatchet {
            track: 3,
            step: 4,
            ratchet: 3,
        });
    for pattern in 1..PATTERNS {
        app.act(ChoosePattern(pattern)).act(ToggleStep {
            track: pattern % 8,
            step: pattern,
        });
    }
    let work = app.project().clone();
    app.crash();

    let mut app = App::launch(folder);
    assert_eq!(app.autosave.leftover().unwrap().work.project, work);
    app.restore();
    assert_eq!(*app.project(), work);
    assert_eq!(app.path, None);
    assert!(app.autosave.leftover().is_none());
    assert!(app.rig.controller.has_unsaved_changes());

    // It plays, and there is nothing to undo.
    app.act(Undo).act(Play).rig.render(30_000);
    assert_eq!(*app.project(), work);
    assert_eq!(app.rig.hits[0].track, 1);
}

#[test]
fn restored_work_belongs_to_the_users_file_which_changes_only_when_saved() {
    let folder = tempfile::tempdir().unwrap();
    let recovery = &folder.path().join("Recovery");
    let path = &folder.path().join("Päivän biitti.runpukone");
    let mut app = App::launch(recovery);
    app.act(SetTempo(90.0)).save(path);
    let saved = fs::read(path).unwrap();
    app.act(SetTempo(91.0));
    app.crash();
    assert_eq!(fs::read(path).unwrap(), saved);

    let mut app = App::launch(recovery);
    assert_eq!(app.project().tempo, 120.0, "only offered so far");
    let leftover = app.autosave.leftover().unwrap();
    assert!(leftover.work.path.as_ref() == Some(path) && !leftover.outdated);
    app.restore();
    assert_eq!(app.path.as_ref(), Some(path));
    assert!(app.rig.controller.has_unsaved_changes());
    app.act(SetTempo(92.0));
    assert_eq!(fs::read(path).unwrap(), saved);

    app.save(path);
    assert!(!app.rig.controller.has_unsaved_changes());
    assert_eq!(Project::read(path).unwrap().tempo, 92.0);
    app.crash();
    assert_eq!(offered(recovery), None);
}

#[test]
fn a_crash_in_the_middle_of_a_take_keeps_what_was_recorded() {
    let folder = tempfile::tempdir().unwrap();
    let mut app = App::launch(folder.path());
    app.act(SetDrive(40.0)).act(ToggleRecording).act(Play);
    app.rig.render(100);
    app.act(PlayAccent { track: 4 });
    app.crash();

    let mut app = App::launch(folder.path());
    app.restore();
    let step = app.project().patterns[0].tracks[4].steps[0];
    assert!(step.on && step.velocity == 127);
    assert_eq!(app.project().effects.drive, 40.0);
    let state = app.rig.controller.state();
    assert!(!state.recording && !state.playing);
}

#[test]
fn restored_work_survives_another_crash_before_anything_is_done_to_it() {
    let folder = tempfile::tempdir().unwrap();
    let mut app = App::launch(folder.path());
    app.act(SetTempo(99.0));
    app.crash();
    for _ in 0..3 {
        let mut app = App::launch(folder.path());
        app.restore();
        assert_eq!(app.project().tempo, 99.0);
        app.crash();
    }
}

#[test]
fn restored_work_is_unsaved_even_if_it_looks_like_a_new_project() {
    let folder = tempfile::tempdir().unwrap();
    let mut app = App::launch(folder.path());
    app.act(SetTempo(99.0))
        .save(&folder.path().join("Beat.runpukone"));
    app.act(SetTempo(120.0));
    assert_eq!(*app.project(), Project::default());
    app.crash();
    let mut app = App::launch(folder.path());
    app.restore();
    assert!(app.rig.controller.has_unsaved_changes());
}

#[test]
fn nothing_is_offered_after_a_normal_quit() {
    let folder = tempfile::tempdir().unwrap();
    let folder = folder.path();
    let path = &folder.join("Beat.runpukone");
    // Without changes, and with changes that the user chose not to save.
    App::launch(folder).quit();
    let mut app = App::launch(folder);
    app.act(SetTempo(99.0));
    app.quit();
    assert_eq!(offered(folder), None);
    // Even if the interface is drawn once more on the way out.
    let mut app = App::launch(folder);
    app.act(SetTempo(99.0)).autosave.finish();
    app.act(SetTempo(98.0));
    drop(app);
    assert_eq!(offered(folder), None);
    // After saving, taking the changes back, or starting a new project.
    let mut app = App::launch(folder);
    app.act(SetTempo(99.0)).save(path);
    app.crash();
    assert_eq!(offered(folder), None);
    let mut app = App::launch(folder);
    app.act(SetTempo(99.0)).act(Undo);
    app.crash();
    assert_eq!(offered(folder), None);
    let mut app = App::launch(folder);
    app.act(SetTempo(99.0)).rig.controller.new_project();
    app.follow();
    app.crash();
    assert_eq!(offered(folder), None);
    // And after quitting without saving restored work.
    let mut app = App::launch(folder);
    app.act(SetTempo(99.0));
    app.crash();
    let mut app = App::launch(folder);
    app.restore();
    app.quit();
    assert_eq!(offered(folder), None);
}

#[test]
fn work_is_offered_until_it_is_restored_or_discarded() {
    let folder = tempfile::tempdir().unwrap();
    let mut app = App::launch(folder.path());
    app.act(SetTempo(99.0));
    app.crash();
    // Quitting without an answer, and answering "later".
    App::launch(folder.path()).quit();
    let mut app = App::launch(folder.path());
    app.autosave.postpone();
    assert!(app.autosave.leftover().is_none());
    // Meanwhile other work is kept beside it.
    app.act(SetTempo(77.0));
    app.quit();
    assert_eq!(offered(folder.path()), Some(99.0));

    let mut app = App::launch(folder.path());
    app.autosave.discard();
    assert!(app.autosave.leftover().is_none());
    app.crash();
    assert_eq!(offered(folder.path()), None);
}

#[test]
fn two_copies_of_the_app_keep_out_of_each_others_way() {
    let folder = tempfile::tempdir().unwrap();
    let mut first = App::launch(folder.path());
    let mut second = App::launch(folder.path());
    first.act(SetTempo(71.0));
    second.act(SetTempo(72.0));
    wait_for_files(folder.path(), 2);
    // Work in a copy that is still running is not offered.
    assert_eq!(offered(folder.path()), None);

    first.crash();
    assert_eq!(offered(folder.path()), Some(71.0));
    // Only one copy gets to offer it.
    let third = App::launch(folder.path());
    assert!(third.autosave.leftover().is_some());
    assert_eq!(offered(folder.path()), None);
    drop(third);

    // When both have crashed, the latest comes first and the other after it.
    second.act(SetTempo(73.0));
    second.crash();
    let mut app = App::launch(folder.path());
    let tempo = |app: &App| Some(app.autosave.leftover()?.work.project.tempo);
    assert_eq!(tempo(&app), Some(73.0));
    app.autosave.discard();
    assert_eq!(tempo(&app), Some(71.0));
    app.autosave.discard();
    assert_eq!(tempo(&app), None);
}

#[test]
fn restoring_one_piece_of_work_keeps_the_others() {
    let folder = tempfile::tempdir().unwrap();
    let mut copies = [70.0, 71.0, 72.0].map(|tempo| (tempo, App::launch(folder.path())));
    for (tempo, app) in &mut copies {
        app.act(SetTempo(*tempo));
    }
    // Dropped in order, though each may have been written before that.
    drop(copies);
    let mut found = Vec::new();
    for _ in 0..3 {
        let mut app = App::launch(folder.path());
        app.restore();
        found.push(app.project().tempo);
        app.quit();
    }
    found.sort_by(f64::total_cmp);
    assert_eq!(found, [70.0, 71.0, 72.0]);
    assert_eq!(offered(folder.path()), None);
}

#[test]
fn a_damaged_recovery_file_is_set_aside() {
    let folder = tempfile::tempdir().unwrap();
    let mut app = App::launch(folder.path());
    app.act(SetTempo(99.0));
    app.crash();
    let file = recovery_files(folder.path()).remove(0);
    let good = fs::read_to_string(&file).unwrap();
    let bad_tempo = good.replace("99.0", "9999.0");
    assert_ne!(bad_tempo, good);
    for contents in [
        b"".as_slice(),
        b"\xff\x00",
        b"[]",
        br#"{"path": null}"#,
        &good.as_bytes()[..good.len() / 2],
        bad_tempo.as_bytes(),
    ] {
        fs::write(&file, contents).unwrap();
        let mut app = App::launch(folder.path());
        assert!(app.autosave.leftover().is_none());
        let message = app.autosave.take_lost().unwrap();
        assert!(message.contains("damaged"), "{message}");
        assert_eq!(app.autosave.take_lost(), None);
        // Autosave works all the same, and the user is told only once.
        app.act(SetTempo(88.0));
        app.crash();
        let mut app = App::launch(folder.path());
        assert_eq!(app.autosave.take_lost(), None);
        app.restore();
        assert_eq!(app.project().tempo, 88.0);
        app.quit();
    }
}

#[test]
fn damaged_work_does_not_hide_good_work() {
    let folder = tempfile::tempdir().unwrap();
    let mut good = App::launch(folder.path());
    good.act(SetTempo(99.0));
    wait_for_files(folder.path(), 1);
    fs::write(folder.path().join("7.recovery"), "{").unwrap();
    // Not ours, whatever it is.
    fs::write(folder.path().join("notes.recovery"), "{").unwrap();
    fs::create_dir(folder.path().join("8.recovery")).unwrap();
    good.crash();
    let mut app = App::launch(folder.path());
    app.restore();
    assert_eq!(app.project().tempo, 99.0);
    assert!(app.autosave.take_lost().is_some());
    app.crash();
    // Discarding the good work doesn't keep the user from hearing about it.
    fs::write(folder.path().join("7.recovery"), "{").unwrap();
    let mut app = App::launch(folder.path());
    app.autosave.discard();
    assert!(app.autosave.leftover().is_none());
    assert!(app.autosave.take_lost().is_some());
    assert!(folder.path().join("notes.recovery").exists());
}

#[test]
fn work_from_a_newer_version_is_left_for_that_version() {
    let folder = tempfile::tempdir().unwrap();
    let mut app = App::launch(folder.path());
    app.act(SetTempo(99.0));
    app.crash();
    let file = recovery_files(folder.path()).remove(0);
    let newer = fs::read_to_string(&file)
        .unwrap()
        .replace("\"version\": 1", "\"version\": 2");
    fs::write(&file, &newer).unwrap();
    let mut app = App::launch(folder.path());
    assert!(app.autosave.leftover().is_none() && app.autosave.take_lost().is_none());
    app.act(SetTempo(77.0));
    app.quit();
    assert_eq!(fs::read_to_string(&file).unwrap(), newer);
}

#[test]
fn work_that_the_users_file_already_has_is_not_offered() {
    // As if the app had crashed after saving, before deleting its copy.
    let folder = tempfile::tempdir().unwrap();
    let path = &folder.path().join("Beat.runpukone");
    let mut app = App::launch(folder.path());
    app.save(path).act(SetTempo(99.0));
    app.rig.controller.save(path).unwrap();
    app.crash();
    assert_eq!(recovery_files(folder.path()).len(), 1);
    assert_eq!(offered(folder.path()), None);
}

#[test]
fn work_older_than_the_users_file_says_so() {
    let folder = tempfile::tempdir().unwrap();
    let path = &folder.path().join("Beat.runpukone");
    let mut app = App::launch(folder.path());
    app.save(path).act(SetTempo(99.0));
    app.crash();
    let other = Project {
        tempo: 98.0,
        ..Project::default()
    };
    other.write(path).unwrap();
    let later = SystemTime::now() + Duration::from_secs(60);
    let file = fs::File::options().write(true).open(path).unwrap();
    file.set_modified(later).unwrap();
    let app = App::launch(folder.path());
    assert!(app.autosave.leftover().unwrap().outdated);

    // A file that has gone is no obstacle.
    fs::remove_file(path).unwrap();
    drop(app);
    let app = App::launch(folder.path());
    assert!(!app.autosave.leftover().unwrap().outdated);
}

#[test]
fn a_copy_that_cannot_be_written_is_reported_and_tried_again() {
    let folder = tempfile::tempdir().unwrap();
    let set_mode = |mode| {
        fs::set_permissions(folder.path(), fs::Permissions::from_mode(mode)).unwrap();
    };
    set_mode(0o555);
    let mut app = App::launch(folder.path());
    assert_eq!(app.autosave.problem(), None, "nothing to write yet");
    app.act(SetTempo(99.0));
    wait_until(|| app.autosave.problem().is_some());
    set_mode(0o755);
    // Without any further changes.
    wait_until(|| app.autosave.problem().is_none());

    // The previous copy stays if the next one can't be written.
    set_mode(0o555);
    app.act(SetTempo(98.0));
    wait_until(|| app.autosave.problem().is_some());
    app.crash();
    set_mode(0o755);
    assert_eq!(offered(folder.path()), Some(99.0));
}

#[test]
fn work_survives_when_the_app_is_killed() {
    const FOLDER: &str = "RUNPUKONE_TEST_FOLDER";
    if let Some(folder) = std::env::var_os(FOLDER) {
        // This is the app that is about to die.
        let folder = Path::new(&folder);
        let mut app = App::launch(folder);
        app.act(SetTempo(99.0));
        wait_for_files(folder, 1);
        // Another change, kept without anything further from the interface.
        app.act(SetTempo(98.0));
        wait_until(|| {
            let copy = fs::read_to_string(&recovery_files(folder)[0]).unwrap();
            copy.contains("98.0")
        });
        std::process::abort();
    }
    let folder = tempfile::tempdir().unwrap();
    let status = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "work_survives_when_the_app_is_killed"])
        .env(FOLDER, folder.path())
        .output()
        .unwrap()
        .status;
    assert!(!status.success());
    let mut app = App::launch(folder.path());
    app.restore();
    assert_eq!(app.project().tempo, 98.0);
}

fn recovery_files(folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).unwrap();
    let paths = entries.map(|entry| entry.unwrap().path());
    paths
        .filter(|path| path.extension().is_some_and(|end| end == "recovery"))
        .collect()
}

fn wait_for_files(folder: &Path, count: usize) {
    wait_until(|| recovery_files(folder).len() == count);
}

/// Files are written on another thread, normally within moments.
fn wait_until(condition: impl Fn() -> bool) {
    let start = Instant::now();
    while !condition() {
        assert!(start.elapsed() < Duration::from_secs(20), "waited too long");
        std::thread::sleep(Duration::from_millis(5));
    }
}
