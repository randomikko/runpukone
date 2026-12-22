# Runpukone v1

Status: ready-for-agent

## Problem Statement

I want to make my own beats on my Mac with an instrument that is immediate to play and whose sound I can shape. A DAW is heavy for sketching a beat, and I want to learn how a drum machine works by building one. There is nothing yet: no app, no engine, no sounds.

## Solution

Runpukone, a standalone drum machine for Apple Silicon Macs. It opens with a demo beat, and pressing Space plays it. I program 8 tracks of synthesized drums on a step grid, give each track its own length, shape the voices with knobs, record hits from the computer keyboard, and switch between 16 patterns live. I can save the project, reopen it, and export the result as WAV files for a DAW.

## User Stories

### Playing

1. As a beat maker, I want a demo beat loaded at first launch, so that I hear something right away.
2. As a beat maker, I want Space to start and stop playback, so that I don't have to reach for the mouse.
3. As a beat maker, I want playback to start from step 1, so that I always know where the beat begins.
4. As a beat maker, I want to see which step each track is playing, so that I can follow tracks of different lengths.
5. As a beat maker, I want drums to ring out naturally when I stop, so that stopping doesn't click.
6. As a beat maker, I want to set the tempo from 10 to 400 BPM while playing, so that I can find the right feel.
7. As a beat maker, I want to add swing, so that the beat doesn't feel mechanical.
8. As a beat maker, I want steady timing with no clicks or dropouts while I use the interface, so that I can trust what I hear.

### Programming steps

9. As a beat maker, I want to click a step on or off, so that I can build a beat visually.
10. As a beat maker, I want edits to be heard while the pattern plays, so that I can work by ear.
11. As a beat maker, I want to set a step's velocity from 1 to 127, so that beats have dynamics.
12. As a beat maker, I want to set a step's probability from 0 to 100%, so that a loop varies.
13. As a beat maker, I want to set a step's ratchet from 1 to 4 hits, so that I can make rolls.
14. As a beat maker, I want to see velocity, probability and ratchet on the grid, so that I can read a pattern at a glance.
15. As a beat maker, I want to set each track length from 1 to 16 steps, so that tracks can drift against each other.
16. As a beat maker, I want a track to carry on across the end of a bar, so that I can hear that drift.
17. As a beat maker, I want steps beyond the track length to be kept but shown as inactive, so that shortening a track loses nothing.
18. As a beat maker, I want to undo and redo edits, so that I can experiment safely.

### Patterns

19. As a beat maker, I want 16 patterns in a project, so that I can make the parts of a song.
20. As a performer, I want a pattern I choose during playback to start at the end of the bar, so that changes land in time.
21. As a performer, I want to see which pattern is playing and which is queued, so that I know what comes next.
22. As a performer, I want to replace the queued pattern before the bar ends, so that I can change my mind.
23. As a performer, I want every track to restart from step 1 in the new pattern, so that it starts predictably.
24. As a beat maker, I want a pattern chosen while stopped to be shown immediately, so that I can edit it.

### Shaping sounds

25. As a beat maker, I want a kick, snare, clap, closed hi-hat, open hi-hat, tom, rimshot and cowbell, so that I have a full kit.
26. As a beat maker, I want level, pan, tune and decay for every voice, so that I can fit the drums together.
27. As a beat maker, I want one or two controls specific to each voice, so that I can give it character.
28. As a beat maker, I want the closed hi-hat to cut off the open hi-hat, so that they behave like a real hi-hat.
29. As a beat maker, I want knob changes to be smooth during playback, so that they don't cause clicks.
30. As a beat maker, I want the kit to stay the same in every pattern, so that switching doesn't change my sounds.
31. As a performer, I want to mute and solo tracks, so that I can build up and break down a beat.
32. As a beat maker, I want to click a track or press 1–8 to select it and see its knobs, so that I can edit quickly.
33. As a beat maker, I want to hear a voice when I press its key while stopped, so that I can try out sounds.

### Effects

34. As a beat maker, I want a send amount to a shared reverb for each track, so that I can create space.
35. As a beat maker, I want a send amount to a tempo-synced delay for each track, so that echoes stay in time.
36. As a beat maker, I want drive on the master, so that I can make the whole beat dirtier.
37. As a beat maker, I want a limiter on the master, so that loud beats don't clip.

### Live recording

38. As a beat maker, I want to play the 8 voices with A S D F G H J K, so that I can tap in a beat.
39. As a beat maker, I want recorded hits to snap to the nearest step, so that my beat lands on the grid.
40. As a beat maker, I want to hear a hit the moment I press the key, so that playing feels direct.
41. As a beat maker, I want a recorded hit not to sound twice when it snaps forward to a coming step, so that recording doesn't cause doubled hits.
42. As a beat maker, I want Shift plus a voice key to give an accent, so that I can add dynamics while playing.
43. As a beat maker, I want to turn recording on and off during playback, so that I can practise first.

### Projects

44. As a beat maker, I want to save and open projects as ordinary files, so that I can organise and back them up myself.
45. As a beat maker, I want a reopened project to sound the same as when I saved it, so that no work is lost.
46. As a beat maker, I want New project to give me an empty grid, so that I can start from scratch.
47. As a beat maker, I want a warning before I lose unsaved changes, so that I don't discard work by accident.
48. As a beat maker, I want autosave to recover my work after a crash, so that a crash doesn't cost me a beat.
49. As a beat maker, I want autosave to leave my own file alone, so that only I decide when it changes.
50. As a beat maker, I want a clear message when a file can't be opened, and my current project left untouched, so that a bad file does no harm.

### Export

51. As a producer, I want to export a pattern looped for a chosen number of bars as a stereo WAV, so that I can share it.
52. As a producer, I want to export a separate WAV per track, so that I can mix in a DAW.
53. As a producer, I want all exported files to start together and have the same length, so that they line up in a DAW.
54. As a producer, I want 24-bit by default and 32-bit float as an option, so that I can choose for my workflow.
55. As a producer, I want the export to include the tail of the last hits, so that the ending isn't cut off.

### Audio output

56. As a beat maker, I want sound to come from the Mac's default output, so that there is nothing to set up.
57. As a beat maker, I want sound to follow when I plug in headphones, so that I don't have to restart the app.
58. As a beat maker, I want tempo and pitch to stay the same at any sample rate, so that my beat sounds the same on every output.

## Implementation Decisions

### Architecture

- Rust, as recorded in ADR 0001. The interface uses egui.
- Three parts:
  - **Core:** everything except the window and the sound card. It holds the project, sequencer, voices, effects, undo history, project file format and export.
  - **Audio output:** a thin layer that passes the core's audio to the Mac's default output.
  - **Interface:** a thin layer that draws the core's state and turns clicks and keys into actions.
- The core takes **actions** (such as toggle step, set knob, play, choose pattern, record hit, undo) and returns audio, the hits played with their sample positions, and the current playback state. The interface uses the same reports to draw the playhead.
- The core knows nothing about egui or the sound card, so that a plugin can reuse it later.
- Within the core, sequencer logic stays separate from audio code, as ADR 0001 suggests.

### Sound engine

- 64-bit float throughout, as recorded in ADR 0002. Conversion happens only on output and in WAV files.
- Code that runs in the audio callback must not allocate memory, wait for locks or read and write files. The interface reaches it through a lock-free queue.
- Hits start on an exact sample. They are not rounded to the audio buffer.
- All 8 voices are synthesized, in an 808/909-inspired style without copying either exactly.
- Voice order, which is also the order of tracks and keys: kick, snare, clap, closed hi-hat, open hi-hat, tom, rimshot, cowbell.
- Signal path: voice → level and pan → master mix, with sends to the shared reverb and delay → drive → limiter → output.

### Sequencer

- A step is a sixteenth note, and a bar is always 16 steps.
- A track loops at its own track length and carries on across bars while the same pattern keeps playing.
- A pattern change takes effect at the end of the bar and restarts every track from step 1.
- Probability is decided once each time a step comes up and applies to all its ratchet hits. It is random every time, including during export.
- Ratchet hits are spaced evenly within the step.
- Tempo, swing and the kit belong to the project. Patterns hold only steps and track lengths.

### Project files

- JSON with a format version number.
- Autosave goes to a separate recovery file.

### Defaults chosen while writing this spec

These were not discussed. They can be changed without affecting the rest of the plan.

- Swing delays every second step and ranges from 50% (straight) to 75%.
- A normal recorded hit has velocity 100 and an accent has 127. Recording onto a step that is already on replaces its velocity and keeps its probability and ratchet. Recording onto a step that is off turns it on with 100% probability and a single hit, so that what was played is what is heard back.
- If the closed and open hi-hat fall on the same step, only the closed one sounds.
- Voice-specific controls: kick click and drive, snare snappiness and tone, clap spread, hi-hat tone, tom pitch sweep, rimshot tone, cowbell tone.
- One knob drag is one undo step, and so is one recording take. Playback and pattern switching are not undoable.
- Mute and solo are saved in the project and apply to export.
- Separate track files contain the track after level and pan, without reverb, delay, drive or limiter, so their sum differs from the stereo mix.
- Export uses a 48 kHz sample rate.
- A project file from a newer format version is refused with a message.
- Standard Mac shortcuts apply: Cmd+N, Cmd+O, Cmd+S, Cmd+Z and Shift+Cmd+Z.

### Interface

- A dark, flat panel laid out like hardware: the 8-track grid in the middle, knobs for the selected track below it, and one strong accent colour. No imitation metal or wood.
- Labels are in English and use the terms in the glossary.
- Keys: Space for play/stop, A S D F G H J K for the voices, Shift for an accent, 1–8 to select a track. Patterns are chosen with the mouse.

### Build order

Each stage ends in something that can be heard and tried:

1. A window with a kick on a 16-step grid, playing in steady time.
2. All 8 voices and tracks, velocity, track lengths, mute, solo and swing.
3. Voice knobs, saving and opening, undo and redo.
4. Pattern switching, live recording, probability and ratchet.
5. Effects and WAV export.
6. Visual polish.

Steady timing and glitch-free sound are the riskiest parts, which is why they come first.

### Finished means

- I can make a beat from scratch, switch patterns live, save, reopen, and export to a DAW.
- It plays for 10 minutes without audible clicks or dropouts while I use the interface.

## Testing Decisions

- There is one test point: the core. Tests send it the same actions as the interface and check the audio, reported hits, playback state and files that come out.
- A good test describes something a user could notice, such as "the hi-hat with a track length of 12 starts bar 2 on its fifth step". It does not look at how the core works inside, so the internals can be rewritten without changing tests.
- Tests need no window, no sound card and no waiting in real time.
- To cover:
  - exact hit positions at different tempos, swing amounts and sample rates, and the same result at any audio buffer size
  - track lengths, bars and pattern switching
  - velocity, ratchet, and probability at 0% and 100%
  - closed hi-hat cutting off open hi-hat, mute and solo
  - live recording, including snapping forward without a doubled hit
  - undo and redo
  - save and open giving back the same project, and bad files leaving the current one untouched
  - export length, alignment, format and tail
  - output that is never NaN or infinite, and never exceeds the limiter's ceiling
- Tests for probability between 0% and 100% use a fixed random seed.
- There is no earlier code, so there are no existing tests to follow.
- Checked by hand: how the drums sound, how the interface looks and feels, headphone switching, and the 10-minute playback test.

## Out of Scope

- Samples
- MIDI input and output
- Plugin versions (VST3, CLAP, AU)
- Parameter locks (sound settings per step)
- Song arranger
- Separate kits per pattern
- Recording with exact, unsnapped timing
- Choosing an audio output device in the app
- Intel Macs, Windows, Linux and browsers
- Installer, signing, accounts and payments
- A Finnish interface

## Further Notes

- The project is for personal music-making and learning, but should be polished enough for a portfolio.
- The repo is local. GitHub and a licence will be decided once there is something to show.
- A Rust route to VST3 and CLAP plugins exists (nice-plug), but no AU support was found, so Logic would need extra work later.
