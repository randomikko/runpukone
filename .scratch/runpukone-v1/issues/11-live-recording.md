# 11: Live recording

**Spec:** `../spec.md`

**What to build:** I turn on recording and tap in a beat on the keyboard while the pattern plays. My hits snap to the grid.

**Blocked by:** 04 (Velocity, track length and swing), 06 (Undo and redo)

**Status:** ready-for-agent

- [ ] Recording can be turned on and off during playback and is clearly visible
- [ ] A hit sounds the moment the key is pressed
- [ ] The hit is recorded on the nearest step of that track, following the track's own length
- [ ] A hit that snaps forward to a coming step does not sound a second time on that pass
- [ ] A normal hit has velocity 100, and Shift plus a voice key gives 127
- [ ] Recording onto a step that is already on replaces its velocity and keeps its other settings
- [ ] One recording take is one undo step
- [ ] With recording off, keys play voices without changing the pattern
- [ ] Core tests cover snapping in both directions, the end of a track's loop, swing and the doubled-hit case
