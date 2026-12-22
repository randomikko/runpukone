# 09: 16 patterns with live switching

**Spec:** `../spec.md`

**What to build:** A project has 16 patterns that I switch between live. The pattern I choose waits for the end of the bar and then starts in time.

**Blocked by:** 04 (Velocity, track length and swing), 07 (Save, open and new project)

**Status:** resolved

- [x] 16 patterns can be edited separately, each with its own steps and track lengths
- [x] A pattern chosen during playback starts at the end of the current 16-step bar
- [x] Every track restarts from step 1 in the new pattern
- [x] The playing and queued patterns are both visible
- [x] Choosing another pattern before the end of the bar replaces the queued one
- [x] A pattern chosen while stopped is shown immediately
- [x] The kit, tempo and swing stay the same across patterns
- [x] Switching patterns is not undoable, but edits in any pattern are once undo exists
- [x] All 16 patterns are saved in the project file
- [x] Core tests cover the exact switch position, including with track lengths other than 16

## Comments

Choose a pattern with the 16 buttons above the grid. The lit one is shown and playing, and the outlined one is queued.

- While playing, the grid always shows and edits the pattern being heard, not the queued one. It changes when the switch is heard, not when it is rendered. A pattern that isn't playing can be edited only while stopped. (Ticket 16 changed this: with "Edit" chosen, the grid stays on another pattern.)
- Choosing the playing pattern cancels the queued one. With nothing queued it does nothing, so tracks of other lengths drift on. If the switch has already been rendered it can't be taken back, and the pattern chosen comes at the end of the next bar. Until the switch is heard, the pattern that it brings is the one shown as queued.
- Stopping, or playing from the start, goes to the pattern chosen last at once.
- Undo while stopped shows the pattern that it changes. While playing the grid stays, and "Undo changed pattern 3" is shown next to the buttons for 5 seconds.
- Opening or creating a project shows its pattern 1. If a beat is playing, it carries on in that pattern from the same place in the bar, and a ratchet under way ends.
- Files saved before this ticket open with patterns 2 to 16 empty.
- Recording: a hit goes to the pattern being heard. One that snaps forward over a switch goes to step 1 of the coming pattern and doesn't sound twice. A take carries on across switches and is one undo step.
- Core tests cover the exact place of the switch with swing, track lengths, ratchets, changes of tempo and sample rate, buffers from 1 to 70 000 frames and output latency. One checks that playing with switches between equal patterns is bit for bit the same as playing without. The main rules were checked by breaking them, which makes a test fail.
- Opening a full project during playback was tested with the command queue filled to different degrees. Every step belongs wholly to the old project or to the new one, and nothing is lost.
- The interface was checked by running it off-screen with simulated clicks, drags and keys, also with a drag held across a switch. The real window has not been looked at.

For later tickets:

- `State::pattern` is the shown pattern, `State::queued` the next one, and `State::shown_pattern()` its steps. `Project::patterns` holds all 16.
- All commands that one action sends reach the renderer together, or wait together. They must fit in `COMMANDS`, and an action that sends more panics.
- WAV export (14): make a core of its own with `new_core`, give it a copy of the project, and apply `ChoosePattern` and then `Play`. While stopped the choice takes effect at once, and the pattern loops until told otherwise. Live playback isn't touched.

To check by hand, with `cargo run --release`:

- Switching while a beat plays feels right, and it is clear which pattern is playing and which is queued.
- With Bluetooth headphones, the grid changes when the new pattern is heard.
