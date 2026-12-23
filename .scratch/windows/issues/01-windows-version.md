# 01: Windows version

**What to build:** Runpukone as a single `.exe` for 64-bit Windows, with everything that the Mac app has.

**Blocked by:** None (can start immediately)

**Status:** ready-for-human

- [x] What the Mac and Windows do differently is in one module, `platform`
- [x] It compiles for Windows without warnings, and the Mac tests still pass
- [x] The tests pass on Windows
- [x] The app starts on Windows, and its window fits on a small screen
- [ ] Sound plays, and moves along when the default output changes
- [ ] Shortcuts work with Ctrl
- [ ] Opening, saving and exporting work
- [ ] Dropping a WAV file on a track loads it there

## Comments

- v1 left Windows out of scope. The user asked for it on 2026-12-23.
- GitHub's Windows computers have no sound output, so sound has to be checked by hand.
- When the user signs out of Windows with unsaved changes, the app doesn't get to ask about them. The next start offers them back, as after a crash.
- Released as 0.1.1. What is left has to be checked by hand on a Windows computer.
- Windows are dragged on the thread that draws them, so the window lagged behind the pointer, also when stopped. Nothing is drawn now while it is moved. `measure-drag.ps1` in this folder measures the lag: on GitHub's computers 28 to 31 px (median) in 0.2.0, and 0 px since. The user confirmed on 2026-12-23 that dragging works.
- The user found 0.2.0 slow to open on Windows. At every start it loaded Vulkan, DirectX 12 and OpenGL, and opened all graphics cards twice. Since 0.2.2 it uses DirectX 12 only, and opens them once. The user confirmed on 2026-12-23 that it opens fast. GitHub's computers have no graphics card, and `measure-start.ps1` in this folder shows no difference there.
