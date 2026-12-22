# 16: Edit one pattern while another plays

**Spec:** `../spec.md`

**What to build:** While a pattern plays, I can show another one in the grid and edit it, without queueing it or changing what I hear. I can prepare the next part of a song and then switch to it.

The user asked for this after ticket 09, where the grid always shows the pattern being heard during playback. It isn't in the spec.

**Blocked by:** 09 (16 patterns with live switching)

**Status:** resolved

- [x] While a pattern plays, another one can be shown and edited, and what is heard doesn't change
- [x] Choosing a pattern to play still queues it for the end of the bar, as in ticket 09
- [x] The playing, queued and shown patterns can be told apart at a glance
- [x] No playhead is shown on a pattern that isn't being heard
- [x] The grid stays on the shown pattern when the playing one changes, and it is easy to go back to following playback
- [x] Recorded hits still go to the pattern being heard, and that is clear when another one is shown
- [x] Undo and redo work for edits made this way
- [x] Core tests cover editing another pattern during playback, switching meanwhile, recording and undo

## Comments

Two buttons after the 16 patterns choose what clicking a pattern does. With "Play", as at the start, it is queued and the grid follows what is heard, as in ticket 09. With "Edit" it is shown in the grid and stays there, and neither playback nor the queue changes. Going back to "Play" shows the playing pattern at once.

The shown pattern's button is lit, the playing one has a triangle, and the queued one is outlined. They can be told apart in greyscale too. If the playing pattern isn't the one shown, a text above the grid says "Pattern 1 is playing", or "Recording goes to pattern 1" while recording.

Choices that can be changed:

- Space while stopped always starts the shown pattern. Stopping in Edit therefore stays on the shown pattern, which plays next, and drops the queue. In Play, stopping still goes to the queued pattern.
- Play or Edit stays chosen when playback stops and starts. Opening or creating a project goes back to Play.
- Undo in Edit shows the pattern that it changes, as it does while stopped. In Play the grid stays, and a text tells what changed. If an undo changes several patterns and the shown one is among them, the grid stays and the text tells about the others.
- Everything done during a take is still one undo step, including edits to another pattern.
- A drag goes on when the playing pattern changes, because the grid stays. It ends if the grid goes to another pattern.
- Notices, such as "Undo changed pattern 3", have moved to the row above the grid, because the Export button leaves too little room next to the patterns.

What was checked:

- Core tests cover editing during playback (the sound is the same, sample for sample, as without the edits), switches meanwhile with and without output latency, playheads, stopping and starting, recording, undo and redo, opening a project, and a change of sample rate.
- The window was run off-screen at 960 points wide with simulated clicks, drags and keys, also with an export going on, and pictures of it were looked at. Export starts from the shown pattern. The real window has not been looked at.

For later tickets: `State::pattern` is the shown pattern and `State::playing_pattern` the one being heard. `State::playheads` is empty when they differ. `State::following` tells Play from Edit.

To check by hand, with `cargo run --release`: preparing a pattern while another one plays and then switching to it feels right, and it is always clear which one is heard.
