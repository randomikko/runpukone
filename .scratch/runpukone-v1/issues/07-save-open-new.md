# 07: Save, open and new project

**Spec:** `../spec.md`

**What to build:** I save my beat as an ordinary file and reopen it later exactly as it was. At first launch a demo beat is ready to play, and New project gives me an empty grid.

**Blocked by:** 04 (Velocity, track length and swing), 05 (Voice knobs, mute and solo)

**Status:** ready-for-agent

- [ ] Cmd+S, Cmd+O and Cmd+N save, open and create a project
- [ ] The file is JSON with a format version number
- [ ] A reopened project has the same steps, track lengths, kit, mute, solo, tempo and swing
- [ ] A demo beat is loaded at first launch, and pressing Space plays it
- [ ] I am warned before unsaved changes are lost, including when I quit
- [ ] A damaged file, or one from a newer format version, gives a clear message and leaves the current project untouched
- [ ] Saving and opening do not cause audio dropouts
- [ ] Core tests cover saving and reopening, damaged files and newer versions
