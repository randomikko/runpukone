# 19: Steps light up when they play

**Spec:** `../spec.md`

**What to build:** Each step lights up as its hit is heard and then fades, so that the grid moves with the beat. The user asked for this after seeing the final look (ticket 15). The colours stay as they are.

**Blocked by:** None (can start immediately)

**Status:** resolved

- [x] A step lights up when its hit is heard, in time with the sound also when the output has a long latency, and then fades
- [x] Only hits that sound light up: not steps skipped by their probability, and not tracks that can't be heard because of mute or solo
- [x] Velocity, probability, ratchet and the playheads can still be read while steps light up, also in a dense pattern
- [x] It is calm to look at at 400 BPM and with ratchets, without strobing, and follows the Mac's Reduce motion setting
- [x] Nothing lights up in a pattern that is shown but isn't playing, and nothing stays lit after stopping
- [x] The audio callback still doesn't allocate, wait for locks or touch files
- [x] Core tests cover which hits are reported as heard, and when

## Comments

The core says which steps have had a hit heard and how long ago (`Controller::heard_hit`), and the grid draws the light from that.

These are choices that can be changed:

- A lit step goes from orange to a pale orange and fades in 0.35 seconds. Its empty part gets brighter as well, so soft hits light up too and the velocity can still be read. A glow around the step was too faint in a dense pattern, and a light edge looked like a playhead.
- Steps hit more than three times a second, by a ratchet or on a very short track, stay partly lit between the hits. The faster they are hit, the steadier the light.
- With Reduce motion on, steps don't light up at all. The playheads still show the beat.
- A hit played by hand lights up a step only when it is recorded, on the step where it is recorded.
- Muting a track, turning a step off and stopping put the light out at once, even if a long latency means that the hit is still to be heard.
- A track whose Level is 0 still lights up. Only mute and solo make a track one that can't be heard, as with its grey steps.

What was checked:

- Core tests cover latency, mute, solo, probability, the open hi-hat replaced by the closed one, ratchets, track lengths, both ends of the tempo range, recording, pattern switches, stopping and starting over, opening a project while playing, and moving to an output with another sample rate and a longer latency. Breaking each of the rules for leaving hits out makes a test fail.
- The window was run off-screen, and its pictures looked at: the demo beat just after a hit and during the fade, a dense pattern at 120 and 400 BPM, a muted track, another pattern shown, recording, and Reduce motion on. After stopping, the app asked for no more repaints.
- The light of one step was measured over 10 seconds in 15 combinations of tempo, track length and ratchet. At 400 BPM a step of a 16-step track lights up 1.7 times a second, also with a ratchet of 4. On tracks of 4 steps or fewer, at the same tempo, its light varies by about a tenth.

To check by hand, with `cargo run --release`:

- Is it calm to look at on a real screen, at an ordinary tempo and at 400 BPM with ratchets? Then tick the open box.
- Turn on Reduce motion in System Settings, under Accessibility, while the beat plays. The lights should stop. The app reads the setting, but only its off state has been seen on the real Mac.
- The light and the sound come together, also with Bluetooth headphones.

The user approved the lights on 2026-12-22. Turning on Reduce motion on the real Mac was not part of that check.
