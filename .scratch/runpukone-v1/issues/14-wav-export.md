# 14: WAV export

**Spec:** `../spec.md`

**What to build:** I export a pattern as WAV files, looped for as many bars as I choose, either as one stereo mix or as separate track files for a DAW.

**Blocked by:** 09 (16 patterns with live switching), 12 (Reverb and delay), 13 (Master drive and limiter)

**Status:** ready-for-agent

- [ ] I choose the pattern, the number of bars, and stereo mix or separate track files
- [ ] 24-bit is the default and 32-bit float is an option, both at 48 kHz
- [ ] The stereo mix contains all effects and matches what I hear
- [ ] Separate track files contain each track after level and pan, without reverb, delay, drive or limiter
- [ ] Mute and solo apply to export
- [ ] Separate track files start together and have the same length
- [ ] The tail of the last hits and effects is included
- [ ] A failed export gives a clear message and leaves no partial files that look finished
- [ ] The interface stays responsive during export
- [ ] Core tests cover length, alignment, format and tail
- [ ] The files open and line up in a DAW
