# 13: Master drive and limiter

**Spec:** `../spec.md`

**What to build:** I make the whole beat dirtier with drive, and a limiter keeps loud beats from clipping.

**Blocked by:** 05 (Voice knobs, mute and solo), 07 (Save, open and new project)

**Status:** ready-for-agent

- [ ] Master drive ranges from clean to clearly distorted
- [ ] The limiter comes last, after drive, and the output never exceeds its ceiling
- [ ] Quiet beats pass through the limiter unchanged
- [ ] Changing drive during playback causes no clicks
- [ ] Drive is saved in the project file and undoable once undo exists
- [ ] Core tests cover the ceiling with all voices at full level and maximum drive
