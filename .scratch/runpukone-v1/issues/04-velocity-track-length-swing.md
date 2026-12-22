# 04: Velocity, track length and swing

**Spec:** `../spec.md`

**What to build:** Beats get dynamics and feel. I set a velocity for each step and a length for each track, and add swing to the whole project. Tracks of different lengths drift against each other.

**Blocked by:** 03 (All 8 voices and tracks)

**Status:** ready-for-agent

- [ ] Velocity can be set from 1 to 127 per step, is visible on the grid and affects loudness
- [ ] Track length can be set from 1 to 16 per track
- [ ] Steps beyond the track length are kept and shown as inactive
- [ ] A track carries on across the end of a bar: with a track length of 12, bar 2 starts on that track's fifth step
- [ ] The playhead is correct on every track when lengths differ
- [ ] Swing ranges from 50% (straight) to 75% and delays every second step
- [ ] Core tests cover velocity, track lengths and exact hit positions with swing
