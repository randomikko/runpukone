# 14: WAV export

**Spec:** `../spec.md`

**What to build:** I export a pattern as WAV files, looped for as many bars as I choose, either as one stereo mix or as separate track files for a DAW.

**Blocked by:** 09 (16 patterns with live switching), 12 (Reverb and delay), 13 (Master drive and limiter)

**Status:** resolved

- [x] I choose the pattern, the number of bars, and stereo mix or separate track files
- [x] 24-bit is the default and 32-bit float is an option, both at 48 kHz
- [x] The stereo mix contains all effects and matches what I hear
- [x] Separate track files contain each track after level and pan, without reverb, delay, drive or limiter
- [x] Mute and solo apply to export
- [x] Separate track files start together and have the same length
- [x] The tail of the last hits and effects is included
- [x] A failed export gives a clear message and leaves no partial files that look finished
- [x] The interface stays responsive during export
- [x] Core tests cover length, alignment, format and tail
- [x] The files open and line up in a DAW

## Comments

The Export button at the right end of the pattern row asks for the pattern, the number of bars (1 to 999, normally 4), stereo mix or separate tracks, and the format, and then for a folder. The pattern shown in the grid is chosen to begin with, and the title says which one will be exported. A progress bar with a Cancel button takes the button's place, and everything else goes on as usual.

The spec was silent on these, so they are choices that can be changed:

- Files are named after the project: "Demo beat pattern 1.wav", or a folder "Demo beat pattern 1 tracks" with "1 Kick.wav" and so on. Nothing is ever replaced. If a name is taken, the new one gets a number: "Demo beat pattern 1 (2).wav".
- Only tracks that can be heard and have a step that can play get a file. If there are none, the export is refused with a message, also for a stereo mix.
- The tail lasts until everything has died away, but at most 60 seconds, the last 10 of which fade out. Only long echoes get that far, and the user is told. Track files are as long as the longest tail among them, without reverb and echoes, so they are usually shorter than the mix.
- Track files that would be too loud for 24-bit are all turned down by the same amount, just enough and in tenths of a decibel, and the user is told how much. 32-bit float keeps them as they are, above full scale.
- There is no dither. The rounding error of 24-bit is about -146 dB, and without dither silence stays silent.
- Quitting during an export cancels it without asking.

How it works: the files are written in a hidden folder, `.runpukone-unfinished-…`, in the chosen folder, and moved into place once all are complete. That folder is deleted when an export fails, is cancelled or the app quits. After a crash or a forced quit it stays, and can be deleted by hand.

What was checked:

- Core tests cover length, alignment, both formats, the tail, mute and solo, the turning down, names that are taken, cancelling, and failing on a missing or locked folder. The stereo mix is the same, sample for sample, as what the live core plays at 48 kHz, with swing, sends, drive and mute on from the first sample. Track files add up to the mix when no effects are used. All track files of an export come from one performance: the open hat sounds exactly where the closed one happens not to.
- The main rules were checked by breaking them, which makes a test fail.
- By hand, with small disk images: a full disk gives "The disk is full." and leaves nothing, and exporting to an exFAT disk works.
- `afinfo` reads both formats as intended, and gives all track files the same length. No DAW was tried.
- The window was run off-screen with simulated clicks and keys: the choices, the messages, progress, selecting a track during an export, cancelling and quitting. The folder dialog was replaced by a fixed folder, so the real one has not been looked at, and neither has the real window.
- During 20 seconds of silent playback on the real output with an export of separate tracks going on, there were no dropouts, and no frame of the interface took more than 3 ms. 64 bars of the demo beat take about 3 seconds to export.

For later tickets:

- A new setting in `Project` must also be taken into use in `Renderer::with_project`, which doesn't compile until it is. That covers export.
- Editing another pattern while one plays (16): the export preselects `State::pattern`, taken to be the pattern shown in the grid.

To check by hand, with `cargo run --release`:

- Export separate tracks and drag them all into a DAW at the same place. They should start together, have the same length and line up with the DAW's grid at the project's tempo.
- Open a stereo mix in the DAW too, in 24-bit and in 32-bit float. It should sound like the app.
- The folder dialog opens on the window, and a new folder can be made in it.

The user has checked on 2026-12-22 that separate tracks line up in a DAW and that the stereo mix sounds like the app.
