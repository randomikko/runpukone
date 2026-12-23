# 01: Windows version

**What to build:** Runpukone as a single `.exe` for 64-bit Windows, with everything that the Mac app has.

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [x] What the Mac and Windows do differently is in one module, `platform`
- [x] It compiles for Windows without warnings, and the Mac tests still pass
- [ ] The tests pass on Windows
- [ ] The app starts on Windows, and its window fits on a small screen
- [ ] Sound plays, and moves along when the default output changes
- [ ] Shortcuts work with Ctrl
- [ ] Opening, saving and exporting work
- [ ] Dropping a WAV file on a track loads it there

## Comments

- v1 left Windows out of scope. The user asked for it on 2026-12-23.
- GitHub's Windows computers have no sound output, so sound has to be checked by hand.
- When the user signs out of Windows with unsaved changes, the app doesn't get to ask about them. The next start offers them back, as after a crash.
