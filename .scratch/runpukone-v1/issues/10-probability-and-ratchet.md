# 10: Probability and ratchet

**Spec:** `../spec.md`

**What to build:** I make a loop vary by giving steps a probability, and make rolls by giving steps several hits.

**Blocked by:** 04 (Velocity, track length and swing), 07 (Save, open and new project)

**Status:** resolved

- [x] Probability can be set from 0 to 100% per step
- [x] Ratchet can be set from 1 to 4 hits per step
- [x] Both are visible on the grid
- [x] Probability is decided once each time the step comes up and applies to all its ratchet hits
- [x] Ratchet hits are spaced evenly within the step, including with swing
- [x] Both are saved in the project file
- [x] Core tests cover 0%, 100%, a fixed random seed for values in between, and exact ratchet positions

## Comments

Three buttons above the grid, Velocity, Probability and Ratchet, choose what dragging a step up or down sets. Velocity is chosen at launch, and a click still only turns a step on or off. A ratchet cuts the step into as many slices as it has hits, and a probability below 100% is written on the step.

- Core tests cover 0% and 100%, how often steps play in between with a fixed seed, one decision for all hits of a ratchet, and exact ratchet positions, including with swing and with changes of tempo, swing and sample rate in the middle of a step. One test mixes thousands of random changes and checks that no hit is lost, doubled or misplaced.
- Probability and ratchet are settled when the step starts, so a change to either is heard the next time the step comes up. Turning the step off, shortening the track past it, or stopping silences the hits that are left. A new velocity is heard in them at once.
- With both hi-hats on a step, the open one is silent for the whole step if the closed one plays in it, whatever their ratchets. If the closed one is muted, or its probability keeps it silent, the open one sounds.
- Recording onto a step that is on keeps both. A step that a recorded hit takes the place of loses its whole ratchet on that pass. A closed hi-hat recorded that way still silences the open one, whatever its probability, because it has been heard.
- Files saved before this open with 100% and one hit.
- With neither setting used, a minute of the demo beat with changes of tempo, swing and steps was bit for bit the same as before.
- The interface was checked by running it off-screen with simulated clicks and drags. The real window has not been looked at.

For later tickets:

- The sequencer now counts ticks, 12 to a step. `Sequencer::advance` returns something only when a step starts, and settles each track's `Turn` there. A pattern change (09) belongs in the same place, before the turns are settled.
- `new_core` is random every time, which suits export (14). `new_core_with_seed` always makes the same choices, for tests.

To check by hand, with `cargo run --release`:

- The three buttons are easy to find, and dragging a ratchet feels right.
- Ratchets sound like rolls by ear, at slow and fast tempos.
