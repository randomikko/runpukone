# 12: Reverb and delay

**Spec:** `../spec.md`

**What to build:** I send any track to a shared reverb and a shared delay whose echoes stay in time with the beat.

**Blocked by:** 05 (Voice knobs, mute and solo), 07 (Save, open and new project)

**Status:** resolved

- [x] Every track has its own send amounts for reverb and delay
- [x] The delay time is a note length and follows the tempo
- [x] Changing tempo or effect settings during playback causes no clicks
- [x] Reverb and delay ring out naturally after stopping
- [x] A muted track sends nothing new to the effects
- [x] Effects settings and send amounts are saved in the project file and undoable once undo exists
- [x] Core tests cover delay timing at several tempos, a send amount of zero and valid output at extreme settings

## Comments

A second row of knobs has the selected track's two sends, the reverb's decay and tone, and the delay's time, feedback and tone. All sends start at 0. Since the user hasn't said how the effects should sound, all of the following are choices that can be changed:

- Reverb: decay from 0.3 to 7.5 seconds, normally 1.5. Tone sets how fast the highs die away. The lowest bass is left out.
- Delay: 1/16, 1/8 triplet, 1/8, 1/4 triplet, dotted 1/8 (the default), 1/4, dotted 1/4 or 1/2. Feedback goes from 0 to 90%, normally 40. Each echo is a little darker than the last and loses the lowest bass. Echoes keep the track's pan, and ignore swing.
- A send of 50 is a quarter of a full one, which leaves room for small amounts. At 100 the first echo is about as loud as the hit.
- When the tempo or the delay time changes, the echoes fade over to the new time in 30 ms, so their pitch never bends. An echo that is under way can be skipped, but one that has been heard doesn't come back.
- The demo beat still uses no effects.

What was checked:

- Core tests cover the echo's time at 8 note lengths, 5 tempos and 4 sample rates, sends at 0, level, pan and mute before the sends, tails after stopping, any buffer size, output changes, saving, undo, older files, and no memory use in the audio callback.
- Every setting was changed at three moments while a long kick rang in the effects, and none made a jump. Everything turned up, and settings that never stop moving, stay below the limiter's ceiling, and end in true silence. Taking out the fades, the smoothing or the rounding to silence makes these tests fail.
- With all sends at 0 the output was bit for bit the same as that of commit db90865, at five sample rates: each voice alone, and the demo beat with changes of tempo, drive and output.
- With every step on, the reverb takes about 0.2% of one core at 48 kHz and 1% at 192 kHz, and the delay less than 0.1%. A fading tail costs no more than a loud one, and silent effects cost almost nothing.
- Switching patterns leaves the tails bit for bit as they were. Opening or creating a project during playback neither cuts them off nor clicks.
- The knobs, the list of note lengths, undo and selecting another track in the middle of a drag were checked off-screen with simulated clicks and keys. The real window has not been looked at. It is now 738 points high, which should just fit a 13-inch MacBook with the Dock showing. Knobs are 12 points lower than before.

For later tickets:

- WAV export (14): after `Stop`, render in small blocks until `Renderer::is_ringing` is false. Then the voices, the reverb and the delay have died away, and nothing more comes from them until the next hit. Effects count as silent below -120 dB. That usually takes a few seconds, but over 5 minutes with 90% feedback on 1/2 at 40 BPM, so the export needs a longest tail. Drive's filters may need a few milliseconds more. A new `Renderer` starts with silent effects.
- `SendEffects` in `send_effects/mod.rs` takes what `Mixer::next_frame` returns, so separate track files are not affected by it.

To check by hand, with `cargo run --release`:

- Turn up the reverb send of the snare or the clap. The reverb should sound smooth, without a metallic ring or a flutter, also with the decay at 100.
- Turn up the delay send of the rimshot or the closed hat, and try different times. The echoes should sit in the beat.
- Drag the tempo while echoes sound. They may stutter for a moment, but not click or change pitch.
- Do the ranges feel useful, and is a send of 100 strong enough without being too much?
