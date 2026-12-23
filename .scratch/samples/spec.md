# Samples

Status: ready-for-agent

## Problem Statement

Every voice in Runpukone is synthesized. That gives it a sound of its own, but I can't use acoustic drums, or a sound I have found or recorded myself.

## Solution

Any track can play a sample, loaded from a WAV file, instead of its synthesized voice. Runpukone comes with no samples. Where I load one, it offers ready-made kits, which it downloads, and shows links to free libraries that I can download from myself.

## User Stories

1. As a beat maker, I want to load a WAV file onto a track, so that it plays a sound of my choice.
2. As a beat maker, I want to drop a WAV file on a track, so that loading is quick.
3. As a beat maker, I want to see where I can get free samples, so that I have something to load.
4. As a beat maker, I want to hear a sample as soon as I have loaded it, also during playback, so that I can choose by ear.
5. As a beat maker, I want level, pan, tune and decay to work on samples, so that I can fit them into the kit.
6. As a beat maker, I want to go back to the synthesized voice with its knobs as I left them, so that trying a sample costs nothing.
7. As a beat maker, I want to see which tracks play a sample and the name of its file, so that I know what I hear.
8. As a beat maker, I want a project to sound the same after I move or delete the WAV files, so that no work is lost.
9. As a beat maker, I want to undo loading a sample, so that I can experiment safely.
10. As a beat maker, I want a clear message when a file can't be loaded, and my track left untouched, so that a bad file does no harm.
11. As a beat maker, I want my old projects to open and sound as before, so that updating is safe.
12. As a beat maker, I want to get a small kit of samples for all tracks with one click, so that I don't have to download gigabytes and look for files.

## Decided by the user

- No samples are shipped, in the repo or in the app.
- The app downloads six ready-made kits when asked: five electronic and one acoustic. For anything else, it shows where the user can download samples. (Until 2026-12-23, the app was not to download anything.)
- The project file holds the audio itself, not a path to it.

## Implementation Decisions

### Free libraries

- Each track has a Sample menu: load a WAV file, go back to the synthesized voice, and the libraries, whose licence and size show on hover. Choosing one opens its page in the browser.
- The README has the same list.
- To begin with, both CC0 (checked on GitHub on 2026-12-23):
  - VCSL, <https://github.com/sgossner/VCSL>: acoustic drums, 3.9 GB in all, though single files can be downloaded.
  - Stargate sample pack, <https://github.com/stargatedaw/stargate-sample-pack>: mixed drums, 188 MB.

### Ready-made kits

- They are in the Sample menu too, with their sizes: 0.9 to 4.1 MB. Choosing one is the only thing that makes the app use the network.
- The files come one by one from the Stargate sample pack on GitHub, always from the same commit, so that a kit never changes.
- A kit replaces the sound of all 8 tracks in one edit. Tracks that it has no sample for go back to their synthesized voices. Knobs of samples stay, as when one is loaded.
- Nothing changes until all of a kit has arrived. If a file can't be had, or arrives cut off, a message says so. The download can be cancelled, and is if another project is opened.
- The samples are kept only in the project, not in a folder, so a kit is downloaded again each time that it is chosen.
- Downloading uses the system's own encryption and certificates.

### Samples in a project

- The project file holds the audio itself, not a path to it. A project is then one file that can be moved, backed up or sent to someone. The cost is size: about 2 MB for a sample of the greatest length at 48 kHz in 24-bit, and far less for most drum hits.
- Sharing a project also shares its samples. The licence of the sample is the user's responsibility.
- A project with samples has format version 2. One without is still saved as version 1, so that v1 can open it. V1 already refuses newer files with a message.
- The recovery file holds the samples too, as it holds the same data as a project file.

### Files that can be loaded

- WAV, with 16, 24 or 32-bit integers or 32-bit float, at any sample rate.
- At most 10 seconds. A longer file is refused with a message.
- Stereo is mixed to mono, because voices are mono until pan.
- When loaded, a sample is converted to 48 kHz and 24 bits and made as loud as that allows, so that quiet recordings can be heard beside the synthesized voices.
- What comes before the hit is cut, to 1 ms before the sound reaches -40 dB of its peak. Without that, hits from VCSL were heard 9 ms late (median) and up to 52 ms.

### Sound

- The sample belongs to the kit, so it is the same in every pattern.
- Tune changes the playback speed, and so the length as well. Decay at 100 plays the whole sample, and less fades it out sooner.
- A sample has level, pan, tune and decay of its own, so the synthesized voice's knobs stay as they were left. They are hidden while the track plays a sample.
- Loading another sample keeps these knobs, so that samples can be compared.
- Samples follow velocity, ratchets, mute, solo, sends and export as synthesized voices do. The closed hi-hat still cuts off the open one.
- A sample keeps its pitch and length at any output sample rate.

### Architecture

- Reading and converting the file is done outside the audio callback.
- The callback must not free memory either. The controller keeps every sample that it has sent, and frees it once the renderer has let go of it.
- History keeps up to 1000 copies of the project, so these must share a sample's audio and not copy it.

### Glossary

- "Voice" covers samples too, "Sample" has an entry of its own, and "Kit" also holds the samples.

## Testing Decisions

As in v1, tests send the core actions and check what comes out. To cover:

- each format, mono and stereo, and refusal of damaged, too long and unsupported files
- pitch and length at different sample rates, and with tune and decay
- hits on the exact sample, ratchets without clicks, and hi-hats cutting off
- saving and opening after the WAV file is gone, version 1 files, and recovery
- undo and redo of loading, and going back to the synthesized voice
- no memory allocated or freed in the callback while samples are replaced during playback

Checked by hand: how samples sound, dropping a file on the real window, and the links.

## Out of Scope

- Shipping samples, or downloading others than the ready-made kits in the app
- AIFF, FLAC and MP3
- Several samples on a track, by velocity or in turn
- Trimming, reversing, looping and time-stretching
- A sample browser
