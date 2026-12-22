# 16: Edit one pattern while another plays

**Spec:** `../spec.md`

**What to build:** While a pattern plays, I can show another one in the grid and edit it, without queueing it or changing what I hear. I can prepare the next part of a song and then switch to it.

The user asked for this after ticket 09, where the grid always shows the pattern being heard during playback. It isn't in the spec.

**Blocked by:** 09 (16 patterns with live switching)

**Status:** ready-for-agent

- [ ] While a pattern plays, another one can be shown and edited, and what is heard doesn't change
- [ ] Choosing a pattern to play still queues it for the end of the bar, as in ticket 09
- [ ] The playing, queued and shown patterns can be told apart at a glance
- [ ] No playhead is shown on a pattern that isn't being heard
- [ ] The grid stays on the shown pattern when the playing one changes, and it is easy to go back to following playback
- [ ] Recorded hits still go to the pattern being heard, and that is clear when another one is shown
- [ ] Undo and redo work for edits made this way
- [ ] Core tests cover editing another pattern during playback, switching meanwhile, recording and undo
