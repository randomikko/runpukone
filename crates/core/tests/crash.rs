//! An app that is killed.
//!
//! This test is alone in its file, and so in its process. While it starts
//! another process, that one briefly holds a copy of every file that is open in
//! this one. A recovery file's lock would then still be held after its app in
//! another test has let go of it.

mod common;
use common::app::App;
use runpukone_core::Action::*;
use std::path::Path;
use std::process::{Command, ExitStatus};

#[test]
fn work_survives_when_the_app_is_killed() {
    const FOLDER: &str = "RUNPUKONE_TEST_FOLDER";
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
    let output = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "work_survives_when_the_app_is_killed"])
        .env(FOLDER, folder.path())
        .output()
        .unwrap();
    // And not by a panic, after which autosave still gets to finish.
    let said = String::from_utf8_lossy(&output.stdout) + String::from_utf8_lossy(&output.stderr);
    assert!(was_aborted(output.status), "{}\n{said}", output.status);
    let mut app = App::launch(folder.path());
    app.restore();
    assert_eq!(app.project().tempo, 98.0);
}

#[cfg(unix)]
fn was_aborted(status: ExitStatus) -> bool {
    use std::os::unix::process::ExitStatusExt;
    const SIGABRT: i32 = 6;
    status.signal() == Some(SIGABRT)
}

#[cfg(windows)]
fn was_aborted(status: ExitStatus) -> bool {
    /// What Windows gives for any program that ends itself at once.
    const STATUS_STACK_BUFFER_OVERRUN: u32 = 0xC000_0409;
    status.code() == Some(STATUS_STACK_BUFFER_OVERRUN.cast_signed())
}
