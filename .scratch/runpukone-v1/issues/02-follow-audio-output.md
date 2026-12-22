# 02: Follow the Mac's audio output

**Spec:** `../spec.md`

**What to build:** When I plug in or unplug headphones, or change the default output in macOS, the sound moves there without restarting the app.

**Blocked by:** 01 (Kick in steady time)

**Status:** ready-for-agent

- [ ] Sound follows a change of default output during playback and while stopped
- [ ] Tempo and pitch stay the same when the new output has a different sample rate
- [ ] The project and playback state survive the change
- [ ] If no output is available, the app stays usable and sound returns when one appears

## Comments

Seen while building ticket 01: the default output was a DisplayPort monitor, the display was asleep, and opening the output failed with "Failed to start audio unit: Illegal operation". A later attempt worked. The app currently tries only once at launch and then stays silent, so it needs to retry.
