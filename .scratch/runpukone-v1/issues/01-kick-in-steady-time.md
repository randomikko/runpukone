# 01: Kick in steady time

**Spec:** `../spec.md`

**What to build:** A window opens with one 16-step kick track. I click steps on and off, press Space to play and stop, and change the tempo while it plays. A playhead shows the current step. The kick is synthesized and keeps exact time. This ticket also establishes the split described in the spec: a core that runs without a window or sound card, a thin audio output and a thin interface, with tests that drive the core through actions.

**Blocked by:** None (can start immediately)

**Status:** ready-for-human

- [x] Clicking a step turns it on or off, and the change is heard while playing
- [x] Space starts playback from step 1 and stops it, and the last kick rings out without a click
- [x] Tempo can be set from 40 to 240 BPM during playback
- [x] The playhead matches what is heard
- [x] Core tests confirm that hits start on the exact expected sample at several tempos and sample rates
- [x] Core tests confirm that the output is the same at any audio buffer size and never NaN or infinite
- [x] The engine uses 64-bit float until output (ADR 0002)
- [x] The audio callback does not allocate memory, wait for locks or access files
- [x] The core depends on neither egui nor the sound card
- [ ] No audible clicks or dropouts during a few minutes of playback while using the window

## Comments

Built on the branch `01-kick-in-steady-time`. Only the last criterion is open: it needs someone to listen. Start the app with `cargo run --release`.

- Core tests cover timing, tempo changes, the playhead, the kick, buffer sizes and allocation-free rendering.
- A silent 40-second run on the real output gave 320 of 320 steps, no dropouts and a playhead within 1.5 ms.
- The interface was checked by rendering it off-screen with simulated clicks and keys, because the Mac was locked. The real window has not been looked at.
- The window opened 864 points wide while the display was asleep, although 960 was asked for. The cause is unknown, so check it with the display on.
