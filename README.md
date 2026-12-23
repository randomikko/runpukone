# Runpukone

A standalone drum machine for Apple Silicon Macs and Windows, written in Rust. It has a 16-step grid, 8 synthesized drum voices and 16 patterns you can switch between live.

![The Runpukone window playing the demo beat](docs/screenshot.png)

I made it to have something quicker than a DAW for sketching a beat, and to learn how a drum machine works by building one.

## What it does

- **Steps:** each step has a velocity, a probability (how often it plays) and a ratchet (1 to 4 hits within the step).
- **Track lengths:** each track loops at its own length, from 1 to 16 steps, so tracks can drift against each other.
- **Voices:** kick, snare, clap, closed and open hi-hat, tom, rimshot and cowbell, all synthesized. Each has level, pan, tune, decay and one or two controls of its own.
- **Samples:** any track can play a WAV file instead. The project keeps the sound, so you can move or delete the file.
- **Kits:** six ready-made kits of samples, downloaded with one click.
- **Patterns:** a pattern you choose during playback starts at the end of the bar. You can also edit one pattern while another plays.
- **Live recording:** tap in a beat on the keyboard, and your hits snap to the nearest step.
- **Effects:** a reverb and a tempo-synced delay with a send from each track, then drive and a limiter on the master.
- **Tempo and swing:** 10 to 400 BPM, and 50 to 75% swing.
- **WAV export:** a stereo mix or a file for each track, at 48 kHz in 24-bit or 32-bit float.
- **Crash recovery:** unsaved work is copied to a separate recovery file, never to your own.

## Download

Get it from [Releases](https://github.com/randomikko/runpukone/releases/latest).

- **Mac (Apple Silicon):** unzip it and move `Runpukone.app` to Applications. The app isn't notarized by Apple, so macOS blocks it the first time. Try to open it once, then go to System Settings > Privacy & Security and choose Open Anyway.
- **Windows (64-bit):** there is nothing to install, just run the `.exe`. It isn't signed, so Windows may warn about it. Choose More info > Run anyway.

## Build and run

You need an Apple Silicon Mac, Rust 1.96 or later and Apple's command line tools (`xcode-select --install`).

```sh
git clone https://github.com/randomikko/runpukone.git
cd runpukone
./build-app.sh
open target/Runpukone.app
```

You can move `Runpukone.app` to Applications. It is signed only for the Mac it was built on, so macOS will warn about it on others.

To run it without building the app, use `cargo run --release`.

On Windows, `cargo build --release` makes `target\release\runpukone.exe`. You need Rust 1.96 or later and the C++ tools from Visual Studio.

## Keys

| Key | What it does |
| --- | --- |
| Space | Play and stop |
| A S D F G H J K | Play the 8 voices |
| Shift + a voice key | Play an accent |
| 1–8 | Select a track |
| Cmd+N, Cmd+O | New, open |
| Cmd+S, Shift+Cmd+S | Save, save as |
| Cmd+Z, Shift+Cmd+Z | Undo, redo |

On Windows, use Ctrl instead of Cmd.

Click a step to turn it on or off, and drag it up or down to set its value. Double-click a knob to reset it.

## Free samples

Runpukone comes with no samples, but it can download six kits. Choose Sample > Get a kit for all tracks, and it puts a sample on each track. If a kit has none for a track, the synthesized voice plays there. A kit is 1 to 4 MB, and undo brings back the sounds you had.

The kits come from the Stargate sample pack on GitHub. The app uses the network only when you choose one.

These libraries have much more. They are free for any use (CC0), as the kits are, and the Sample menu links to them too:

- [Stargate sample pack](https://github.com/stargatedaw/stargate-sample-pack): drums of all kinds, 188 MB.
- [VCSL](https://github.com/sgossner/VCSL): acoustic drums and much more, 3.9 GB. You can also download single files.

Drop a WAV file on a track, or choose Sample > Load a WAV file. It can be 16, 24 or 32-bit or 32-bit float, and up to 10 seconds long.

## How it is built

- **`crates/core`** holds everything except the window and the sound card: the sequencer, voices, effects, undo, project files and export. It takes actions and returns audio.
- **`crates/app`** is the interface, drawn with [egui](https://github.com/emilk/egui), and the audio output, which uses [cpal](https://github.com/RustAudio/cpal).

The core has two halves joined by lock-free queues, one for the interface and one for the audio callback. The audio half doesn't allocate memory, wait for locks or touch files, and hits start on an exact sample instead of being rounded to the audio buffer.

The tests send the core the same actions as the interface does and check the audio, hits and files that come out. They need no window or sound card:

```sh
cargo test --release
```

The reasons for the larger decisions are in [`docs/adr`](docs/adr), and the project's vocabulary is in [`GLOSSARY.md`](GLOSSARY.md).

## Not included

There is no MIDI, plugin version or song arranger, and it doesn't run on Intel Macs or Linux. Double-clicking a `.runpukone` project in Finder or Explorer doesn't open it yet, so use File > Open.
