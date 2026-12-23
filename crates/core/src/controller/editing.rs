//! Changing the project, also by undo and by recording.

use std::path::Path;
use std::sync::Arc;

use super::Controller;
use crate::effects::Effects;
use crate::messages::{Command, RunStep};
use crate::pattern::Step;
use crate::project::Project;
use crate::sample::{Sample, SampleError};
use crate::{PATTERNS, TRACKS};

impl Controller {
    /// Makes a track play a sample from a WAV file instead of its synthesized
    /// voice, which keeps its knobs for [`Action::RemoveSample`]. The project
    /// holds the sample itself, so the file isn't needed any more after this. If
    /// this fails, nothing changes.
    ///
    /// [`Action::RemoveSample`]: super::Action::RemoveSample
    pub fn load_sample(&mut self, track: usize, path: &Path) -> Result<(), SampleError> {
        assert!(track < TRACKS, "no track {track}");
        let sample = Arc::new(Sample::read(path)?);
        self.state.project.kit.load(track, sample);
        self.send_sound(track);
        self.finish_action();
        Ok(())
    }

    /// Puts a sample on every track in one edit. Tracks for which there is none
    /// go back to their synthesized voices.
    pub fn load_kit(&mut self, samples: [Option<Sample>; TRACKS]) {
        for (track, sample) in samples.into_iter().enumerate() {
            match sample {
                Some(sample) => self.state.project.kit.load(track, Arc::new(sample)),
                None => self.state.project.kit.set_sampled(track, None),
            }
            self.send_sound(track);
        }
        self.finish_action();
    }

    /// Tells the renderer what a track now sounds like.
    pub(super) fn send_sound(&mut self, track: usize) {
        let to = self.state.project.kit.sound(track).clone();
        self.send(Command::SetSound { track, to });
    }

    /// The patterns that undo and redo have changed since the last call, apart
    /// from the one that was shown. The user can't see such a change unless
    /// told.
    pub fn take_changed_unseen(&mut self) -> Vec<usize> {
        std::mem::take(&mut self.changed_unseen)
    }

    /// Changes to another project, telling the renderer only what differs.
    /// Playback goes on.
    pub(super) fn set_project(&mut self, project: Project) {
        let old = std::mem::replace(&mut self.state.project, project.clone());
        // Taken apart so that a new field can't be forgotten here.
        let Project {
            tempo,
            swing,
            patterns,
            kit,
            silencing,
            effects,
        } = project;
        let Effects {
            sends,
            reverb,
            delay,
            drive,
        } = effects;
        if tempo != old.tempo {
            self.send(Command::SetTempo(tempo));
        }
        if swing != old.swing {
            self.send(Command::SetSwing(swing));
        }
        if reverb != old.effects.reverb {
            self.send(Command::SetReverb(reverb));
        }
        if delay != old.effects.delay {
            self.send(Command::SetDelay(delay));
        }
        if drive != old.effects.drive {
            self.send(Command::SetDrive(drive));
        }
        for (pattern, to) in patterns.into_iter().enumerate() {
            if to != old.patterns[pattern] {
                self.send(Command::SetPattern { pattern, to });
            }
        }
        for track in 0..TRACKS {
            if kit.sound(track) != old.kit.sound(track) {
                let to = kit.sound(track).clone();
                self.send(Command::SetSound { track, to });
            }
            let on = silencing.muted[track];
            if on != old.silencing.muted[track] {
                self.send(Command::SetMute { track, on });
            }
            let on = silencing.soloed[track];
            if on != old.silencing.soloed[track] {
                self.send(Command::SetSolo { track, on });
            }
            let sends = sends[track];
            if sends != old.effects.sends[track] {
                self.send(Command::SetSends { track, sends });
            }
        }
    }

    /// Undoes or redoes an edit, making sure that the user can tell what
    /// changed.
    pub(super) fn go_to(&mut self, project: Project) {
        let before = self.state.project.patterns;
        self.set_project(project);
        let after = &self.state.project.patterns;
        let mut changed: Vec<_> = (0..PATTERNS).filter(|&i| before[i] != after[i]).collect();
        // The grid can't both follow playback and go where the change is.
        let free = !self.state.playing || !self.state.following;
        if free
            && !changed.contains(&self.state.pattern)
            && let Some(&first) = changed.first()
        {
            self.show_pattern(first);
        }
        changed.retain(|&pattern| pattern != self.state.pattern);
        self.changed_unseen.append(&mut changed);
        self.changed_unseen.sort();
        self.changed_unseen.dedup();
    }

    pub(super) fn edit_step(
        &mut self,
        pattern: usize,
        track: usize,
        step: usize,
        edit: impl FnOnce(&mut Step),
    ) {
        let to = &mut self.state.project.patterns[pattern].tracks[track].steps[step];
        edit(to);
        let to = *to;
        self.send(Command::SetStep {
            pattern,
            track,
            step,
            to,
        });
    }

    pub(super) fn play_by_hand(&mut self, track: usize, velocity: u8) {
        assert!(track < TRACKS, "no track {track}");
        let recorded_in = self.state.playing_pattern.filter(|_| self.state.recording);
        let step = recorded_in.map(|playing| self.nearest_step(playing));
        self.send(Command::PlayVoice {
            track,
            velocity,
            instead_of: step,
        });
        if let Some(step) = step {
            self.record(track, step, velocity);
        }
    }

    /// Puts a hit on the grid, on the step that the track is on when `at` plays.
    fn record(&mut self, track: usize, at: RunStep, velocity: u8) {
        let step = at.on_track(&self.state.project.patterns[at.pattern].tracks[track]);
        self.edit_step(at.pattern, track, step, |step| {
            // One that was off gives back just what was played, whatever it was
            // set to when it was last on.
            let settings = if step.on { *step } else { Step::NEW };
            *step = Step {
                on: true,
                velocity,
                ..settings
            };
        });
    }
}
