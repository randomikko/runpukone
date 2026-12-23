# Runpukone

A standalone drum machine for Mac and Windows: a step sequencer that plays synthesized drums.

## Language

**Step**:
One slot in a track's sequence. It is either off or holds a hit, which its ratchet can split into several.

**Probability**:
How often a step plays when it comes up, 0 to 100%. It is decided once each time, for all of the step's hits.
_Avoid_: Chance

**Ratchet**:
The number of hits, 1 to 4, spaced evenly within a step.
_Avoid_: Roll, repeat

**Track**:
One row of steps that plays one voice.
_Avoid_: Channel, lane

**Voice**:
The sound that a track plays: a synthesized drum, or a sample in its place.
_Avoid_: Instrument

**Sample**:
A sound from a WAV file that a track can play as its voice. The project holds the sound itself, not the file.
_Avoid_: Clip, one-shot

**Track length**:
The number of steps, 1 to 16, a track plays before it loops. Each track in a pattern has its own.

**Bar**:
A fixed span of 16 steps, whatever the track lengths. Patterns change only at the end of a bar.
_Avoid_: Measure, loop

**Pattern**:
The steps and track lengths of all 8 tracks together. It holds no sound settings.
_Avoid_: Loop, sequence

**Take**:
Everything done from when recording starts during playback until it or playback stops. Undo takes it back as one edit.
_Avoid_: Recording (for the result)

**Kit**:
The sound of all 8 voices: their settings and samples. A project has exactly one, shared by all its patterns.
_Avoid_: Preset, sound bank

**Ready-made kit**:
Up to one sample for each track, which the app downloads and puts in the project's kit when the user asks. Tracks that it has no sample for get their synthesized voices.
_Avoid_: Sample pack, preset

**Send**:
How much of a track also goes to the reverb or the delay, which all tracks share. Each track has one for each, and they are effects settings, not part of the kit.
_Avoid_: Wet, mix

**Project**:
The saved whole: 16 patterns, one kit, the effects settings, the tempo and the swing.
_Avoid_: Song, session

**Recovery file**:
The app's own copy of unsaved work, there only so that a crash doesn't lose it. It is never the file the user saved.
_Avoid_: Backup, autosave file

**Stereo mix**:
An export of a pattern as one file, with everything as it is heard.
_Avoid_: Bounce, master

**Track file**:
An export of one track alone, after level and pan but without reverb, delay, drive or limiter.
_Avoid_: Stem, multitrack

**Tail**:
What still sounds after the last bar: the last hits, and in a stereo mix also the reverb and the echoes.
_Avoid_: Release, ring-out
