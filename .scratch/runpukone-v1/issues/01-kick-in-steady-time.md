# 01: Kick in steady time

**Spec:** `../spec.md`

**What to build:** A window opens with one 16-step kick track. I click steps on and off, press Space to play and stop, and change the tempo while it plays. A playhead shows the current step. The kick is synthesized and keeps exact time. This ticket also establishes the split described in the spec: a core that runs without a window or sound card, a thin audio output and a thin interface, with tests that drive the core through actions.

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [ ] Clicking a step turns it on or off, and the change is heard while playing
- [ ] Space starts playback from step 1 and stops it, and the last kick rings out without a click
- [ ] Tempo can be set from 40 to 240 BPM during playback
- [ ] The playhead matches what is heard
- [ ] Core tests confirm that hits start on the exact expected sample at several tempos and sample rates
- [ ] Core tests confirm that the output is the same at any audio buffer size and never NaN or infinite
- [ ] The engine uses 64-bit float until output (ADR 0002)
- [ ] The audio callback does not allocate memory, wait for locks or access files
- [ ] The core depends on neither egui nor the sound card
- [ ] No audible clicks or dropouts during a few minutes of playback while using the window
