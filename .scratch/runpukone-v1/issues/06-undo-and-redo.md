# 06: Undo and redo

**Spec:** `../spec.md`

**What to build:** I can experiment freely, because every edit to the project can be undone and redone.

**Blocked by:** 04 (Velocity, track length and swing), 05 (Voice knobs, mute and solo)

**Status:** resolved

- [x] Cmd+Z undoes and Shift+Cmd+Z redoes
- [x] Steps, velocity, track length, tempo, swing, knobs, mute and solo are all covered
- [x] One knob drag is one undo step
- [x] A new edit after an undo clears the redo history
- [x] Playing and stopping are not undoable, and undo does not interrupt playback
- [x] Edits added by later tickets are covered without separate undo code for each one
- [x] Core tests cover undo and redo of each kind of edit

## Comments

Cmd+Z undoes, Shift+Cmd+Z redoes, and holding them down repeats. The latest 1000 edits can be undone.

- Undo keeps whole copies of the project and compares them after every action, so a new kind of edit is covered as soon as it changes `Project`. An action that changes nothing is not a step and keeps what can be redone.
- Core tests undo and redo every kind of edit, including every knob of every voice, and check that the project and the sound are exactly as they were. They also cover drags, a drag whose end is never reported, undo in the middle of a drag, undo during playback, a change bigger than the command queue, and a change of output.
- One drag is one step for steps, velocity, knobs, tempo, swing and track length. Typing a number into a field is also one step, and so is holding down an arrow key on a slider.
- Cmd+Z in the middle of a drag takes back what the drag has done and ends it. A drag also ends if the window loses focus.
- While a number field has focus, Cmd+Z undoes the latest edit to the project, which is usually the number being typed. The field shows the result.
- The interface was checked by running it off-screen with simulated clicks, drags and keys. The real window has not been looked at.

For later tickets:

- Opening or creating a project (07): change the project, then call `Controller::clear_history`.
- A new field in `Project` stops `Controller::set_project` from compiling until it is sent to the renderer there.
- Recording (11): `BeginEdit` and `EndEdit` make one step of everything between them, but they don't nest, and the interface sends them around every frame and drag. A take must keep its step open in spite of those, for example with a flag in `History` that makes `begin`, `end` and `follow` leave the step open while recording.

To check by hand, with `cargo run --release`:

- Cmd+Z and Shift+Cmd+Z work in the real window, also while a beat plays and while a number is being typed.
