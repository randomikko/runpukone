# 18: Wider tempo range

**Spec:** `../spec.md`

**What to build:** I can set the tempo from 10 to 400 BPM. The user asked for "10 BPM to at least 400" after trying v1, where the range was 40 to 240. User story 6 in the spec has been changed to match.

**Blocked by:** None (can start immediately)

**Status:** resolved

- [x] Tempo can be set from 10 to 400 BPM, also during playback, and the ordinary tempos are still easy to set exactly
- [x] Hits are on the exact expected sample at both ends of the range, also with swing and ratchets
- [x] Echoes stay in time at every note length and tempo
- [x] Fast ratchets don't click at 400 BPM
- [x] Live recording snaps correctly at both ends
- [x] Projects with the new tempos can be saved and opened, and older files still open
- [x] An export too long for a WAV file is prevented or refused with a clear message, before anything is written
- [x] Core tests cover all of this

## Comments

These are choices that can be changed:

- The tempo is a number between − and + buttons instead of a slider, which would now jump over most tempos. Dragging the number gives whole BPM, two points of movement for each, and with Shift tenths. The buttons and the up and down arrows go to the next whole BPM. A typed tempo can have two decimals, and is taken into use on Enter, Tab or a click elsewhere, not while typing: 140 would otherwise play at 10 and 14 BPM on the way.
- The export box shows how long the bars last. An export that might not fit in a 4 GB WAV file can't be started, and the box says how many bars fit: at 10 BPM 618 in 24-bit and 463 in 32-bit float. Room is always kept for the longest tail, 60 seconds. From about 22 BPM up, 999 bars always fit.
- The longest tail of an export is still 60 seconds. At 10 BPM that is five echoes of 1/2, so these are faded out and the user is told. The default delay settings end in time.

What was checked:

- Core tests cover the exact place of hits at 10 and 400 BPM with swing, ratchets and several block sizes, changes of tempo across the whole range, echoes, recording with a latency of many steps, saving and opening, and the export limits on both sides.
- With swing at 75%, a 4-hit ratchet at 400 BPM strikes every 4.7 ms, and a hit takes 18 ms to fade. Four hits can fade at once, so a voice now has room for four instead of three. Without that, the oldest was cut off, at about -80 dB. The jumps in the sound of the kick, tom, rimshot and cowbell stay near those of a single hit. The other voices are mostly noise, in which this can't be measured.
- The delay's memory now holds 12 seconds: 9 MB at 48 kHz and 37 MB at 192 kHz. It is reserved at launch and between audio streams, never in the audio callback, and a move to another output takes under 1 ms. With everything on at 400 BPM, rendering takes 2% of one core at 48 kHz and 7% at 192 kHz.
- The reverb, drive, limiter and glides don't know the tempo.
- The window was run off-screen with simulated dragging, clicks, typing, arrow keys and undo, and its pictures were looked at. The real window has not been.

The interface checks the keys once per frame, about every 16 ms. At 400 BPM a step lasts 37.5 ms, so a hit played near the middle between two steps can land on the later one.

To try by hand: set some tempos by dragging and typing, and listen to a fast ratchet at 400 BPM.
