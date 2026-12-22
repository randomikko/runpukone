# 12: Reverb and delay

**Spec:** `../spec.md`

**What to build:** I send any track to a shared reverb and a shared delay whose echoes stay in time with the beat.

**Blocked by:** 05 (Voice knobs, mute and solo), 07 (Save, open and new project)

**Status:** ready-for-agent

- [ ] Every track has its own send amounts for reverb and delay
- [ ] The delay time is a note length and follows the tempo
- [ ] Changing tempo or effect settings during playback causes no clicks
- [ ] Reverb and delay ring out naturally after stopping
- [ ] A muted track sends nothing new to the effects
- [ ] Effects settings and send amounts are saved in the project file and undoable once undo exists
- [ ] Core tests cover delay timing at several tempos, a send amount of zero and valid output at extreme settings
