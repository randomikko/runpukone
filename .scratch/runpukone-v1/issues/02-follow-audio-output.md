# 02: Follow the Mac's audio output

**Spec:** `../spec.md`

**What to build:** When I plug in or unplug headphones, or change the default output in macOS, the sound moves there without restarting the app.

**Blocked by:** 01 (Kick in steady time)

**Status:** resolved

- [x] Sound follows a change of default output during playback and while stopped
- [x] Tempo and pitch stay the same when the new output has a different sample rate
- [x] The project and playback state survive the change
- [x] If no output is available, the app stays usable and sound returns when one appears

## Comments

Seen while building ticket 01: the default output was a DisplayPort monitor, the display was asleep, and opening the output failed with "Failed to start audio unit: Illegal operation". A later attempt worked. The app currently tries only once at launch and then stays silent, so it needs to retry.

Built on the branch `worktree-agent-a9752d5ef71856cde`. A thread in the audio layer reopens the default output, at its own sample rate, whenever macOS reports a change. It tries again every second if that fails, and the beat keeps running silently in the meantime.

- Core tests cover tempo, pitch, steps and playback state across a change of sample rate, both playing and stopped.
- A silent run moved a playing core from the 48 kHz monitor to the 44.1 kHz Mac mini speakers and back. No step was lost, and the beat paused for about 50 ms at the first move. The changes were triggered by a temporary test, not by macOS, and so were two failed attempts to open the output, after which playback carried on.
- A sound that is still ringing when the sample rate changes is cut off.

To check by hand, with `cargo run --release`:

- Change the default output in System Settings while playing, and again while stopped, then press Space. Sound should come from the new output both times, at the same tempo and pitch.
- Plug in and unplug headphones while playing.
- Start the app with the monitor that is the default output asleep, then wake it. The message should go away and sound should start without a restart.

The user has checked on 2026-12-22 that the sound follows the output, while playing and while stopped. Starting with the monitor asleep was not part of that check: failed attempts to open the output have only been tried in the silent test above.
