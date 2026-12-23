# 01: Samples on tracks

**Spec:** `../spec.md`

**What to build:** I load a WAV file onto any track, from a menu or by dropping it there, and the track plays it instead of its synthesized voice. The same menu shows where to get free samples.

**Blocked by:** None (can start immediately)

**Status:** ready-for-human

- [x] A WAV file can be loaded onto a track from the Sample menu, and is heard at once
- [x] Level, pan, tune and decay work on it, and the synthesized voice keeps its own knobs
- [x] The track shows the name of its sample
- [x] A saved project sounds the same without the WAV file
- [x] Projects from v1 open as before, and a project without samples still opens in v1
- [x] Loading and going back can be undone
- [x] A file that can't be used gives a clear message and changes nothing
- [x] The audio callback neither allocates nor frees memory while samples are replaced
- [x] Core tests cover all of this
- [ ] Dropping a file on a track loads it there
- [ ] The links open the right pages
- [ ] The user is happy with how samples sound

## Comments

- Tests were checked by breaking the code on purpose. Two breaks went unnoticed at first, both about the old sound ending when a track changes what it plays, so a test was added for that.
- 186 real drum hits from the two libraries were loaded: 16, 24-bit and 32-bit float, 44.1 to 96 kHz. All loaded, in 6 ms at most.
- The window was run with scripted clicks, and pictures of it looked at: the menu, sample names, knobs, a message about a bad file, and the outline of the track under a dragged file. The place of the pointer was compared with what macOS says.

To check by hand, with `cargo run --release`:

- Drag a WAV file from Finder over the tracks. The one under the pointer gets an outline, and the file is loaded there. Beside the tracks, it goes to the selected one.
- Choose Sample > Load a WAV file, and both links in the menu.
- Load samples of different kinds and play them with the synthesized voices. Are they equally loud? Does Decay feel right?
