# 03: All 8 voices and tracks

**Spec:** `../spec.md`

**What to build:** The grid grows to 8 tracks, each with its own synthesized voice, in this order: kick, snare, clap, closed hi-hat, open hi-hat, tom, rimshot, cowbell. The style is 808/909-inspired. I can also play the voices from the computer keyboard.

**Blocked by:** 01 (Kick in steady time)

**Status:** ready-for-agent

- [ ] All 8 tracks can be programmed and play together
- [ ] A S D F G H J K play the voices in track order, both while stopped and during playback
- [ ] Holding a key down does not retrigger the voice
- [ ] A closed hi-hat cuts off a ringing open hi-hat without a click
- [ ] If both hi-hats fall on the same step, only the closed one sounds
- [ ] Core tests cover hit timing on all tracks, the hi-hat cut-off and valid output from every voice
- [ ] The user has listened to the voices and accepted them as a starting point
