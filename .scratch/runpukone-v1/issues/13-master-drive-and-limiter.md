# 13: Master drive and limiter

**Spec:** `../spec.md`

**What to build:** I make the whole beat dirtier with drive, and a limiter keeps loud beats from clipping.

**Blocked by:** 05 (Voice knobs, mute and solo), 07 (Save, open and new project)

**Status:** resolved

- [x] Master drive ranges from clean to clearly distorted
- [x] The limiter comes last, after drive, and the output never exceeds its ceiling
- [x] Quiet beats pass through the limiter unchanged
- [x] Changing drive during playback causes no clicks
- [x] Drive is saved in the project file and undoable once undo exists
- [x] Core tests cover the ceiling with all voices at full level and maximum drive

## Comments

Master drive is a knob at the right end of the knob row, from 0 to 100. At 0 it is bypassed. The limiter is always on, with a ceiling of 253/256, which is 0.1 dB below full scale.

- The limiter doesn't look ahead, so it adds no delay. The price is that it acts within one sample: the tip of a sudden peak is flattened, as clipping would do, and the gain then holds for 15 ms and recovers over about a tenth of a second.
- Drive runs at 4 times the sample rate to keep false notes down. Its filters put a driven sound about 3 samples late, less than 0.1 ms, though a hit still starts on its exact sample. Nothing makes up for that.
- Drive turns quiet sounds up and loud ones down. The demo beat stays within 2 dB of its clean loudness at every setting.
- Core tests cover the ceiling at 4 sample rates with every step on, all levels and velocities at the top, and drive at 0, 50 and 100, and also across output changes. They also cover a beat below the ceiling passing unchanged, the limiter letting go completely, turning drive while a kick rings, saving, undo, and files from before there were effects. The click test fails if the smoothing is removed.
- Throwaway checks: the two master stages were given 32 million samples, including NaN, infinities and the biggest numbers there are. The output stayed below the ceiling, also as 32-bit floats and 24-bit integers. With drive at 0, single voices were bit for bit the same as in commit baa7e88 at 44.1, 48, 96 and 192 kHz.
- The demo beat is also the same at 44.1 and 48 kHz. At 96 and 192 kHz its highest peaks were above the ceiling, so the limiter now turns them down by at most 0.2 dB.
- False notes from single tones at full drive: below -60 dB up to 3 kHz, but -34 dB for a loud 8 kHz tone, against -14 dB without the extra sample rate. Both stages take about 0.4% of one core at 48 kHz and 1.4% at 192 kHz.
- Three older tests now use softer sounds, because they measured levels that the limiter turns down.
- The knob was checked off-screen: dragging, selecting another track in the middle of a drag, undo, redo and double-click.

For later tickets:

- WAV export (14): `Master` in `master.rs` is drive followed by the limiter, for the stereo mix only. Separate track files take what `Mixer::next_frame` returns, before it.
- Reverb and delay (12): add their returns to `mix` in `Renderer::render`, before `Master`.

To check by hand, with `cargo run --release`:

- Turn master drive slowly from 0 to 100 during the demo beat. It should get steadily dirtier, sound good, and never click.
- Turn several levels to the top. The beat should get denser, without harsh crackling or obvious pumping.
