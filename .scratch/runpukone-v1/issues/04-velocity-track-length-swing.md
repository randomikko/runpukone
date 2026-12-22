# 04: Velocity, track length and swing

**Spec:** `../spec.md`

**What to build:** Beats get dynamics and feel. I set a velocity for each step and a length for each track, and add swing to the whole project. Tracks of different lengths drift against each other.

**Blocked by:** 03 (All 8 voices and tracks)

**Status:** resolved

- [x] Velocity can be set from 1 to 127 per step, is visible on the grid and affects loudness
- [x] Track length can be set from 1 to 16 per track
- [x] Steps beyond the track length are kept and shown as inactive
- [x] A track carries on across the end of a bar: with a track length of 12, bar 2 starts on that track's fifth step
- [x] The playhead is correct on every track when lengths differ
- [x] Swing ranges from 50% (straight) to 75% and delays every second step
- [x] Core tests cover velocity, track lengths and exact hit positions with swing

## Comments

Press a step to turn it on and drag up or down to set its velocity. Track length is the number at the end of each row, and swing is next to the tempo.

- Core tests cover velocity, track lengths, a playhead per track, and exact hit positions with swing, including changes of tempo, swing and sample rate in the middle of a step. One test mixes thousands of random changes and checks that no step is lost, doubled or misplaced.
- New steps have velocity 100, which sounds exactly as steps did before: a 6-second render of all tracks was bit for bit the same. 127 is about 4 dB louder. A step keeps its velocity while it is off.
- A swing change takes effect from the next odd-numbered step of the bar, so a step never falls between its old place and its new one.
- A track's place depends only on the time since playback started. If its length is changed while playing it can jump to another step, but changing the length back puts it in time again.
- The interface was checked by rendering it off-screen with simulated clicks and drags. The real window has not been looked at.

To check by hand, with `cargo run --release`:

- Setting velocity by dragging feels right, and so does the difference in loudness.
- Swing and tracks of different lengths sound right by ear.
