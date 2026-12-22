# 09: 16 patterns with live switching

**Spec:** `../spec.md`

**What to build:** A project has 16 patterns that I switch between live. The pattern I choose waits for the end of the bar and then starts in time.

**Blocked by:** 04 (Velocity, track length and swing), 07 (Save, open and new project)

**Status:** ready-for-agent

- [ ] 16 patterns can be edited separately, each with its own steps and track lengths
- [ ] A pattern chosen during playback starts at the end of the current 16-step bar
- [ ] Every track restarts from step 1 in the new pattern
- [ ] The playing and queued patterns are both visible
- [ ] Choosing another pattern before the end of the bar replaces the queued one
- [ ] A pattern chosen while stopped is shown immediately
- [ ] The kit, tempo and swing stay the same across patterns
- [ ] Switching patterns is not undoable, but edits in any pattern are once undo exists
- [ ] All 16 patterns are saved in the project file
- [ ] Core tests cover the exact switch position, including with track lengths other than 16
