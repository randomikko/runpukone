//! An app that is killed.
//!
//! This test is alone in its file, and so in its process. While it starts
//! another process, that one briefly holds a copy of every file that is open in
//! this one. A recovery file's lock would then still be held after its app in
//! another test has let go of it.

mod common;
use common::app::App;
use runpukone_core::Action::*;
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::Command;

#[test]
fn work_survives_when_the_app_is_killed() {
    const FOLDER: &str = "RUNPUKONE_TEST_FOLDER";
    const SIGABRT: i32 = 6;
    if let Some(folder) = std::env::var_os(FOLDER) {
        // This is the app that is about to die.
        let folder = Path::new(&folder);
        let mut app = App::launch(folder);
        // Both are kept without anything further from the interface.
        app.act_and_wait_for_copy(SetTempo(99.0));
        app.act_and_wait_for_copy(SetTempo(98.0));
        std::process::abort();
    }
    let folder = tempfile::tempdir().unwrap();
    let status = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "work_survives_when_the_app_is_killed"])
        .env(FOLDER, folder.path())
        .output()
        .unwrap()
        .status;
    // And not by a panic, after which autosave still gets to finish.
    assert_eq!(status.signal(), Some(SIGABRT));
    let mut app = App::launch(folder.path());
    app.restore();
    assert_eq!(app.project().tempo, 98.0);
}
