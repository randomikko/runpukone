# 15: Visual polish and v1 check

**Spec:** `../spec.md`

**What to build:** The app gets its final look, and we confirm that v1 meets the spec's definition of finished.

**Blocked by:** 02 (Follow the Mac's audio output), 08 (Autosave and crash recovery), 10 (Probability and ratchet), 11 (Live recording), 14 (WAV export), 16 (Edit one pattern while another plays)

**Status:** resolved

- [x] The look is a dark, flat panel: the 8-track grid in the middle, knobs for the selected track below it and one strong accent colour, with no imitation metal or wood
- [x] Labels are in English and use the glossary's terms
- [x] Velocity, probability, ratchet, inactive steps, playheads, mute, solo, and the playing and queued patterns can all be read at a glance
- [x] The user has approved the look
- [x] A beat has been made from scratch, played with live pattern switching, saved, reopened and exported to a DAW
- [x] A 10-minute playback while using the interface has no audible clicks or dropouts
- [x] Every user story in the spec has been checked, and any gaps are recorded as new tickets

## For the user

In this order. It takes about half an hour. Start with `cargo run --release` in the project's folder.

1. **The look.** Is it what you want? Try a dense pattern, Mute, Solo, and Edit while another pattern plays. Does the whole window fit your screen with the Dock showing?
2. **A beat from scratch.** File > New, a beat in pattern 1 and another in pattern 2, also with a few hits recorded from the keys. Switch between them while playing. Save, quit, start again and open the file. It should look and sound the same.
3. **The audio output** (ticket 02).
   - While the beat plays, change the output in System Settings. Then stop, change it back and press Space. Sound should follow both times, at the same tempo and pitch.
   - Plug in and unplug headphones while playing.
   - If a monitor is your default output: start the app while it is asleep, then wake it. The message at the bottom should go away and sound should start.
4. **To a DAW** (ticket 14).
   - Export separate tracks, with a new folder made in the dialog, and drag them all into the DAW at the same place. They should start together, have the same length and follow the DAW's grid at the project's tempo.
   - Export a stereo mix in 24-bit and in 32-bit float. Both should sound like the app.
5. **Ten minutes.** Let the beat play for 10 minutes while you turn knobs, edit steps, switch patterns and save. Listen for clicks and gaps. If the Mac reports late audio, "Dropouts" appears at the bottom right.

Then tick the open boxes here and in tickets 02 and 14.

## Comments

### The look

What was weak, seen from pictures of the old window:

- Nearly everything that was on or chosen was orange, so sound, choices and problems looked alike. Mute and solo differed only by their letter, and the steps of a muted track looked as loud as any other.
- The probability was small, thin, and on top of the velocity and the ratchet.
- Inactive steps were only a fainter version of the others.
- Dim text on buttons had a contrast of 4.0, under the usual limit of 4.5.
- Problems with the sound and with autosave shared the end of the top row, cut off after about 25 characters.
- The kick's Drive and the master's looked related, and "Reverb" next to "Reverb decay" didn't say which was the send.
- Save, Open, New and undo could be found only by knowing the shortcuts.

What was decided:

- Orange is for sound: hits, how far a knob is turned, what is playing or queued, solo and recording. Problems and the main button of a message have it too. What is chosen or shown is light: the pattern, the track, and the buttons of a group.
- A step's velocity is how full it is, a ratchet cuts it into slices, and a probability has its own strip below. Steps beyond the track length are outlines. Steps of a track that can't be heard are grey. All of this can be read in greyscale.
- The numbers above the grid and wider gaps show the beats. Each track shows its key and its number.
- The selected track's knobs and its two sends are on one panel. Reverb, delay and master drive, which the whole beat shares, are on another with smaller knobs.
- Two lines at the bottom explain the keys and the mouse. Problems take their place, one on each line, with room for the whole message.
- A new File menu has New, Open, Save, Save as, Undo and Redo, with their shortcuts. It was called Project until the user asked for File.
- A text above the grid also says which pattern is queued and what recording is doing.
- The Mac's own font is read from the system at launch, because egui's is thin when small. If it isn't found, egui's is used.
- The grid grows with the window. The app has an icon in the Dock. The window's title stays as it was: the project's name, and whether it has been edited.
- The export box no longer moves when another choice is made in it.

`ui.rs` is now split by parts of the window, with colours, fonts and shared shapes in `ui/look.rs`.

How it was checked: the window was run off-screen with simulated clicks, drags and keys, and its pictures were looked at in every state. That covered every knob of every track, undo of each, typing numbers, the menu, moving with Tab, and a full top row during an export. The accessibility labels are the same as before, with new ones for what was added. Text has a contrast of at least 6. The real window, on a real screen, has not been looked at.

### The v1 check

"Window run" means the app's own interface run off-screen with simulated input and stand-ins for the sound card and the Mac's file dialogs.

| Story | How it was checked | Result |
| --- | --- | --- |
| 1 | Core test; pictures of the window at launch | Met. The demo beat is there at every launch, not only the first |
| 2 | Window run | Met |
| 3 | Core test | Met |
| 4 | Core tests; pictures with tracks of 7, 10, 12 and 16 steps | Met |
| 5 | Core tests | Met |
| 6 | Core tests; window run, by dragging and typing | Met |
| 7 | Core tests; window run | Met |
| 8 | Core tests of timing, clicks and memory use; silent 10-minute run | Met. The user has listened for 10 minutes |
| 9 | Window run | Met |
| 10 | Core tests | Met |
| 11 | Core tests; window run | Met |
| 12 | Core tests; window run | Met |
| 13 | Core tests; window run | Met |
| 14 | Pictures, also in greyscale | Met |
| 15 | Core tests; window run | Met |
| 16 | Core tests | Met |
| 17 | Core test; pictures | Met |
| 18 | Core tests; window run of every knob, the menu and the shortcuts | Met |
| 19 | Core tests | Met |
| 20 | Core tests; window run | Met |
| 21 | Core tests; pictures, also in greyscale | Met |
| 22 | Core tests | Met |
| 23 | Core tests | Met |
| 24 | Core tests; window run | Met |
| 25 | Core tests | Met. The user accepted the voices in ticket 03 |
| 26 | Core tests; window run of every knob | Met |
| 27 | Core tests; window run of every knob | Met |
| 28 | Core tests | Met |
| 29 | Core tests | Met |
| 30 | Core test | Met |
| 31 | Core tests; window run; pictures | Met |
| 32 | Window run | Met |
| 33 | Core test; window run of all 8 keys | Met. A muted track stays silent, also when played by hand |
| 34 | Core tests; window run | Met |
| 35 | Core tests; window run | Met |
| 36 | Core tests; window run | Met |
| 37 | Core tests | Met |
| 38 | Window run of all 8 keys | Met |
| 39 | Core tests; window run | Met |
| 40 | Core tests | Met. How direct it feels is for the user to judge |
| 41 | Core tests | Met |
| 42 | Core test; window run: 100 and 127 | Met |
| 43 | Core tests; window run | Met |
| 44 | Core tests; the user has saved and opened a project | Met |
| 45 | Core test; the user has reopened a project | Met |
| 46 | Core test; window run | Met |
| 47 | Window run for New and Open; ticket 07 for closing and quitting | Met |
| 48 | Core tests; window run with a copied recovery file | Met |
| 49 | Core tests | Met |
| 50 | Core tests; window run | Met |
| 51 | Core tests; window run | Met |
| 52 | Core tests; window run | Met |
| 53 | Core tests; the lengths read with `afinfo` | Met. The user has lined them up in a DAW (ticket 14) |
| 54 | Core tests; window run | Met |
| 55 | Core tests | Met |
| 56 | Code; silent run on the real output | Met |
| 57 | Code; ticket 02 moved between two outputs in a silent test | Met. The user has changed the output in macOS (ticket 02) |
| 58 | Core tests | Met |

One run went from an empty project to WAV files: steps, recorded hits, a second pattern prepared while the first one played, a switch at the bar, saving, a bad file, reopening, a stereo mix and track files.

A silent run played for 10 and a half minutes on the Mac's default output, in a real window placed outside the screen, while other builds and tests ran. Simulated input turned knobs, dragged steps, switched patterns, changed the tempo, played the keys and recorded, 2264 times in all. The Mac reported no dropouts, the longest wait between two frames was 20 ms, and the beat never stopped. The sound was replaced with silence at the very end, so this says nothing about audible clicks. The run used the new look from just before the last two small changes: a darker grey for muted hits, and the export box that stays still.

One gap was recorded, ticket 17: there is no app to open from Finder. No user story asks for it.

The user approved the look and confirmed the other checks on 2026-12-22.
