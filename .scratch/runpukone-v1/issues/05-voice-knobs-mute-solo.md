# 05: Voice knobs, mute and solo

**Spec:** `../spec.md`

**What to build:** I select a track and shape its voice with knobs while the beat plays. I can also mute and solo tracks.

**Blocked by:** 03 (All 8 voices and tracks)

**Status:** resolved

- [x] Clicking a track or pressing 1-8 selects it and shows its knobs
- [x] Every voice has level, pan, tune and decay
- [x] Voice-specific controls work: kick click and drive, snare snappiness and tone, clap spread, hi-hat tone, tom pitch sweep, rimshot tone, cowbell tone
- [x] Turning a knob during playback causes no clicks
- [x] Any number of tracks can be muted or soloed
- [x] Core tests cover mute, solo, level and pan, and valid output at the extremes of every knob

## Comments

Drag a knob up or down to turn it, and double-click it to go back to the default. Clicking a track's name or any of its steps selects it, as does 1-8 unless a number is being typed. M and S beside the name mute and solo.

- At the default knobs every voice sounds exactly as before: renders of each voice alone, a busy beat, all steps on and an output change, at five sample rates, were bit for bit the same as those from commit 886f355.
- Core tests cover level, pan, mute and solo, what each knob does to its voice, every combination of knob extremes at three sample rates, velocity together with level, and that settings survive a change of output.
- Every knob was thrown from end to end while its voice rang, at four moments, and never made a bigger jump than the voice makes by itself. The test was checked by removing the smoothing, which makes it fail.
- If a track is both muted and soloed, mute wins. A closed hi-hat that is muted, or silenced by a solo, no longer cuts off or replaces the open one.
- Level goes up to twice the normal loudness, so a loud kit can clip until the limiter in ticket 13.
- The interface was checked by rendering it off-screen with simulated clicks, drags and keys. The real window has not been looked at.

To check by hand, with `cargo run --release`:

- The knobs feel right to drag, and their ranges are musically useful, above all kick drive, clap spread and the tones.
- Turning knobs, muting and soloing during a beat sounds smooth by ear.
