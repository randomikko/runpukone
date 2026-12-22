# 18: Wider tempo range

**Spec:** `../spec.md`

**What to build:** I can set the tempo from 10 to 400 BPM. The user asked for "10 BPM to at least 400" after trying v1, where the range was 40 to 240. User story 6 in the spec has been changed to match.

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [ ] Tempo can be set from 10 to 400 BPM, also during playback, and the ordinary tempos are still easy to set exactly
- [ ] Hits are on the exact expected sample at both ends of the range, also with swing and ratchets
- [ ] Echoes stay in time at every note length and tempo
- [ ] Fast ratchets don't click at 400 BPM
- [ ] Live recording snaps correctly at both ends
- [ ] Projects with the new tempos can be saved and opened, and older files still open
- [ ] An export too long for a WAV file is prevented or refused with a clear message, before anything is written
- [ ] Core tests cover all of this
