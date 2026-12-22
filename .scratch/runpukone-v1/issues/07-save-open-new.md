# 07: Save, open and new project

**Spec:** `../spec.md`

**What to build:** I save my beat as an ordinary file and reopen it later exactly as it was. At first launch a demo beat is ready to play, and New project gives me an empty grid.

**Blocked by:** 04 (Velocity, track length and swing), 05 (Voice knobs, mute and solo)

**Status:** ready-for-human

- [ ] Cmd+S, Cmd+O and Cmd+N save, open and create a project
- [x] The file is JSON with a format version number
- [x] A reopened project has the same steps, track lengths, kit, mute, solo, tempo and swing
- [x] A demo beat is loaded at first launch, and pressing Space plays it
- [x] I am warned before unsaved changes are lost, including when I quit
- [x] A damaged file, or one from a newer format version, gives a clear message and leaves the current project untouched
- [x] Saving and opening do not cause audio dropouts
- [x] Core tests cover saving and reopening, damaged files and newer versions

## Comments

Everything is built. The first box is open only because the Mac's own file dialogs have never been shown: they would have appeared on the user's screen. Tick it after the first hand check below.

Cmd+S asks for a file the first time and then saves to it. Shift+Cmd+S, which the ticket didn't ask for, saves to another file, because otherwise a project whose folder has gone could not be saved at all. The window's title shows the project's name and whether it has been edited.

- Core tests save and reopen a project with every setting changed, and check that it is the same and sounds the same. They also cover damaged files, values out of range, newer versions, failed saves, the demo beat, unsaved changes, undo, and opening while a beat plays.
- Nothing in a file is corrected: one bad value and the whole file is refused, with a message that says what is wrong. Only a knob that is missing gets its default.
- Saving writes a new file and then puts it in place of the old one, so a failed save leaves the old file whole. Finder tags on the old file are lost.
- A playing beat carries on when a project is opened or created. The new steps and tempo take over at once.
- The demo beat is there at every launch, not only the first.
- Cmd+Q, Quit in the Dock and logging out go past egui and winit, so `quit.rs` gives winit's application delegate an answer. Logging out with unsaved changes is therefore cancelled, and the app asks about them.
- Quitting was checked in a real window placed outside the screen, by asking macOS to quit with and without changes, and by closing the window. The rest of the interface was run off-screen with simulated keys and clicks, and a stand-in for the file dialogs.
- A silent run on the real output opened and saved 826 projects in 20 seconds without a dropout.

For later tickets:

- A new project setting goes into `File` in `project_file.rs`, and is checked in `from_json`. Fields of `Step`, `Track`, `Pattern` and `Silencing` are saved as they are, so a new one only needs its check. Until v1 is released the version number can stay at 1, and `#[serde(default)]` keeps older files opening.
- Autosave (08): `Controller::has_unsaved_changes` tells when there is something to write, and `Project::write` and `Project::read` use the same format at any path without counting as a save. `Controller::open` counts what it opens as saved, so recovered work needs a way of its own. `App::on_exit` is called on every normal quit, including Cmd+Q, after which `main` doesn't return.

To check by hand, with `cargo run --release`:

- Save with Cmd+S, change something, and open the file again with Cmd+O. The dialogs should slide down from the window, and the beat should keep playing meanwhile.
- Quit with Cmd+Q, and with Quit in the Dock while the window is hidden or minimized, after changing something. The app should come forward and ask.
- The demo beat sounds good.

The user has tried saving in the real window and says that it works. Opening hasn't been reported on yet.
