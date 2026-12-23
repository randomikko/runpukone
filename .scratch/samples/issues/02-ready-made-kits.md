# 02: Ready-made kits

**Spec:** `../spec.md`

**What to build:** I choose one of six kits from the Sample menu, and the app downloads it and puts a sample on each track.

**Blocked by:** 01

**Status:** ready-for-human

- [x] The menu has five electronic kits and an acoustic one, with their sizes
- [x] A kit is loaded as one edit, and undo brings back the sounds from before
- [x] Tracks that a kit has no sample for play their synthesized voices
- [x] The download shows how far it is, and can be cancelled
- [x] If it fails, a message says why and the tracks stay as they were
- [x] A kit asked for in one project never ends up in another
- [x] It compiles for Windows without warnings
- [ ] A kit can be downloaded on Windows
- [ ] The user is happy with how the kits sound

## Comments

- `cargo test --release -p runpukone -- --ignored` downloads every file of every kit and loads it. Run it if the list changes.
- The window was run with scripted clicks: loading, undo, cancelling, another project during the download, and no connection.
