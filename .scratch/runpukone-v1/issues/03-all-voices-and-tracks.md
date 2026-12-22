# 03: All 8 voices and tracks

**Spec:** `../spec.md`

**What to build:** The grid grows to 8 tracks, each with its own synthesized voice, in this order: kick, snare, clap, closed hi-hat, open hi-hat, tom, rimshot, cowbell. The style is 808/909-inspired. I can also play the voices from the computer keyboard.

**Blocked by:** 01 (Kick in steady time)

**Status:** resolved

- [x] All 8 tracks can be programmed and play together
- [x] A S D F G H J K play the voices in track order, both while stopped and during playback
- [x] Holding a key down does not retrigger the voice
- [x] A closed hi-hat cuts off a ringing open hi-hat without a click
- [x] If both hi-hats fall on the same step, only the closed one sounds
- [x] Core tests cover hit timing on all tracks, the hi-hat cut-off and valid output from every voice
- [x] The user has listened to the voices and accepted them as a starting point

## Comments

Built on the branch `03-all-voices-and-tracks`. The user accepted the voices as a starting point.

- Core tests cover hit timing on all tracks, playing by hand, the hi-hat rules, the character of each voice, and equal loudness at different sample rates.
- The voice keys, including holding one down, were checked with a temporary interface test that was not kept, because tests go only through the core.
- A busy beat peaks just under 1.0. Every track on every step reaches about 1.6 and will clip until the limiter in ticket 13.
- The window opened at the full 960 points with the display on, so the narrow window noted in ticket 01 did not recur.
