# 11: Live recording

**Spec:** `../spec.md`

**What to build:** I turn on recording and tap in a beat on the keyboard while the pattern plays. My hits snap to the grid.

**Blocked by:** 04 (Velocity, track length and swing), 06 (Undo and redo)

**Status:** resolved

- [x] Recording can be turned on and off during playback and is clearly visible
- [x] A hit sounds the moment the key is pressed
- [x] The hit is recorded on the nearest step of that track, following the track's own length
- [x] A hit that snaps forward to a coming step does not sound a second time on that pass
- [x] A normal hit has velocity 100, and Shift plus a voice key gives 127
- [x] Recording onto a step that is already on replaces its velocity and keeps its other settings
- [x] One recording take is one undo step
- [x] With recording off, keys play voices without changing the pattern
- [x] Core tests cover snapping in both directions, the end of a track's loop, swing and the doubled-hit case

## Comments

The Record button next to Play turns recording on and off, and is lit while it is on. It can also be turned on while stopped, to record from the first step. Stopping turns it off.

- Core tests cover snapping in both directions, with output latency from none to several steps, swing, track lengths, the wrap to a track's first step, and changes of tempo and track length while playing. Each of the main rules was checked by breaking it, which makes a test fail.
- A hit snaps to the step nearest to what was being heard when the interface saw the key. That is up to one screen frame after the press.
- The doubled hit is covered from both sides. If the coming step has not been rendered yet, the track is silent on it once. If it has, nothing is left out later, not even when a track of one step comes round again at once. If such a step was already on, its old hit can't be taken back, so both are heard.
- A take is everything done while recording and playing, and is one undo step. Other edits made during it, such as turning a knob, belong to it.
- Cmd+Z during a take takes back all of the take so far, and recording goes on. What comes after is a new step.
- Shift plus a voice key plays an accent of 127 with recording off too.
- Recording onto a step that is off turns it on with 100% probability and a single hit, whatever it was set to when it was last on. Undo brings those settings back. Turning a step on with the mouse still keeps them. (Decided by the user after ticket 10.)
- Opening or creating a project ends the take and turns recording off. The beat plays on.
- The interface was checked by running it off-screen with simulated clicks and keys. The real window has not been looked at.

For later tickets:

- Patterns (09): `Controller::nearest_step` gives a step's number from the start of the run, and `record` turns it into the track's step with `number % length`. Once patterns restart their tracks, both the heard step and the coming one must know their pattern and where it started. A hit just before a switch belongs on step 1 of the coming pattern, and any other on the pattern being heard, whichever one is shown. Leaving out a step goes by the number in the run, so that needs no change if the numbers keep counting. A take carries on across a switch and stays one undo step, because history copies the whole project.
- Probability and ratchet (10): recording onto a step that is on changes only `velocity`, so its other settings are kept. A step left out through `Sequencer::is_skipped` must lose all its ratchet hits on that pass. It is asked when the step starts.

To check by hand, with `cargo run --release`:

- Playing feels direct, and hits land on the steps they were meant for, with the built-in speakers and with Bluetooth headphones, whose latency is long.
- Hits played slightly early don't sound doubled.
