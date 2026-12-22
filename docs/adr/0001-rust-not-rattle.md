# Rust, not Rattle

We considered Rattle, Anthropic's Rust-like language that proves code correct, and chose Rust. As of December 2026 Rattle only targets x86-64 Linux, while Runpukone is a native app for ARM Macs. It is also an unmaintained research preview that its authors say not to use in production, and it cannot reason about timing. Revisit this if Rattle gains macOS on ARM: it borrows Rust's syntax, so sequencer logic kept separate from audio and UI code would be the natural part to port.
