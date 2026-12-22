# 17: Open Runpukone from Finder

**Spec:** `../spec.md`

**What's missing:** The spec's solution is a standalone drum machine for the Mac, but there is no app to double-click. Runpukone starts only with `cargo run --release`, which needs a terminal and the source code, and compiles whatever has changed first.

Found in the v1 check (ticket 15). None of the 58 user stories asks for this, and the spec leaves an installer and signing out of scope, so it is a question of whether v1 needs it.

**Status:** needs-triage

- [ ] One command builds `Runpukone.app`, which starts from Finder and the Dock with its name and icon, and without a terminal

To decide:

- Is this part of v1, or of the next version?
- Should double-clicking a `.runpukone` file open it? That also needs code in the app, which can't receive files from Finder now.

To know: an app that isn't signed runs on the Mac it was built on, but on others macOS warns about it. The icon is drawn in `crates/app/src/icon.rs`, and a bundle needs it as a file.
