# 19: Steps light up when they play

**Spec:** `../spec.md`

**What to build:** Each step lights up as its hit is heard and then fades, so that the grid moves with the beat. The user asked for this after seeing the final look (ticket 15). The colours stay as they are.

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [ ] A step lights up when its hit is heard, in time with the sound also when the output has a long latency, and then fades
- [ ] Only hits that sound light up: not steps skipped by their probability, and not tracks that can't be heard because of mute or solo
- [ ] Velocity, probability, ratchet and the playheads can still be read while steps light up, also in a dense pattern
- [ ] It is calm to look at at 400 BPM and with ratchets, without strobing, and follows the Mac's Reduce motion setting
- [ ] Nothing lights up in a pattern that is shown but isn't playing, and nothing stays lit after stopping
- [ ] The audio callback still doesn't allocate, wait for locks or touch files
- [ ] Core tests cover which hits are reported as heard, and when
