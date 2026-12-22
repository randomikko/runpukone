# 02: Follow the Mac's audio output

**Spec:** `../spec.md`

**What to build:** When I plug in or unplug headphones, or change the default output in macOS, the sound moves there without restarting the app.

**Blocked by:** 01 (Kick in steady time)

**Status:** ready-for-agent

- [ ] Sound follows a change of default output during playback and while stopped
- [ ] Tempo and pitch stay the same when the new output has a different sample rate
- [ ] The project and playback state survive the change
- [ ] If no output is available, the app stays usable and sound returns when one appears
