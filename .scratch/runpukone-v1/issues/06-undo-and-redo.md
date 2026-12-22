# 06: Undo and redo

**Spec:** `../spec.md`

**What to build:** I can experiment freely, because every edit to the project can be undone and redone.

**Blocked by:** 04 (Velocity, track length and swing), 05 (Voice knobs, mute and solo)

**Status:** ready-for-agent

- [ ] Cmd+Z undoes and Shift+Cmd+Z redoes
- [ ] Steps, velocity, track length, tempo, swing, knobs, mute and solo are all covered
- [ ] One knob drag is one undo step
- [ ] A new edit after an undo clears the redo history
- [ ] Playing and stopping are not undoable, and undo does not interrupt playback
- [ ] Edits added by later tickets are covered without separate undo code for each one
- [ ] Core tests cover undo and redo of each kind of edit
