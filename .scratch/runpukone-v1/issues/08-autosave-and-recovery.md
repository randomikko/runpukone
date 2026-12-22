# 08: Autosave and crash recovery

**Spec:** `../spec.md`

**What to build:** If the app crashes, I am offered my work back at the next launch. Autosave never changes the file I saved myself.

**Blocked by:** 07 (Save, open and new project)

**Status:** resolved

- [x] Unsaved changes are regularly written to a separate recovery file
- [x] After a crash, the next launch offers to restore the work
- [x] After a normal quit, nothing is offered
- [x] My own project file changes only when I save
- [x] A damaged recovery file does not prevent the app from starting
- [x] Autosave does not cause audio dropouts
- [x] Core tests cover restoring and the untouched project file

## Comments

Unsaved work is copied to a recovery file at the first change, and then at most every 2 seconds. The file is deleted when the work is saved, taken back or given up, and on every normal quit. If the app crashes, the next launch asks: Restore, Discard or Later. Return restores. Escape means Later, which keeps the work for the next launch, as does quitting without answering.

- Restored work counts as unsaved until it is saved, and Cmd+S goes to the user's own file if there was one. If that file has been saved again since the crash, the question says so. Undo doesn't reach back past the crash.
- Recovery files are in `~/Library/Application Support/Runpukone/Recovery`. Set `RUNPUKONE_RECOVERY_FOLDER` to use another folder when trying things out.
- Copies of the app that run at once each have a recovery file of their own, locked while they run. Only work that no running copy holds is offered. If several have crashed, the latest is offered first. The others come after Discard, or at the next launch.
- If a copy can't be written, the top row says that autosave isn't working, the last good copy stays, and the app tries again every 2 seconds.
- A damaged recovery file is renamed to `.damaged`, and the user is told once. One from a newer version is left alone without a message.
- Files are written on a thread of their own. In 20 seconds of silent playback on the real output, with a change every 8 ms, there were no dropouts, and autosave never held up the interface for more than 0.04 ms.

Core tests cover all of this except the messages, including an app that is killed. The questions and messages were checked off-screen with simulated clicks and keys. Killing, a panic, Cmd+Q and closing the window were checked in a real window placed outside the screen, and a full disk with a small disk image.

For later tickets: a new project setting needs nothing here, because the recovery file holds the same data as a project file. Anything that isn't in `Project` is not recovered.

To check by hand, if you like: change something, force the app to quit (Option+Cmd+Esc), and start it again.
