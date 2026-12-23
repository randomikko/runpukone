//! What is being heard and shown, going by what the renderer reports.

use super::{Controller, FIRST_PATTERN, StartedStep};
use crate::STEPS;
use crate::heard_hits::{HeardHit, StepHit};
use crate::messages::{Command, Hit, Report, RunStep};

impl Controller {
    /// Takes in what the renderer has reported. `heard` is the frame now
    /// coming out of the speakers, which trails what has been rendered.
    pub fn update(&mut self, heard: u64) {
        self.send_waiting();
        self.free_samples();
        self.take_reports();
        self.heard = heard;
        while let Some(&started) = self.coming_steps.front()
            && started.frame <= heard
        {
            self.heard_step = Some(started);
            self.hear_pattern(started.step.pattern);
            self.coming_steps.pop_front();
        }
        self.state.queued = self.next_pattern();
        self.heard_hits.update(heard);
    }

    /// Takes in what the renderer has done so far, heard or not.
    fn take_reports(&mut self) {
        while let Ok(report) = self.reports.pop() {
            match report {
                Report::StepStarted {
                    run,
                    project,
                    mut step,
                    frame,
                    next_frame,
                    playheads,
                } => {
                    if self.state.playing && run == self.run {
                        self.next_frame = next_frame;
                        if project != self.project {
                            step.pattern = FIRST_PATTERN;
                        }
                        self.coming_steps.push_back(StartedStep {
                            step,
                            frame,
                            playheads,
                        });
                    }
                }
                Report::NextStepMoved { run, next_frame } => {
                    if run == self.run {
                        self.next_frame = next_frame;
                    }
                }
                Report::Hit {
                    hit,
                    run,
                    project,
                    heard_on,
                } => {
                    self.hits.push(hit);
                    if let Some((pattern, step)) = heard_on
                        && (run, project) == (self.run, self.project)
                    {
                        self.heard_hits.push(StepHit {
                            frame: hit.frame,
                            pattern,
                            track: hit.track,
                            step,
                        });
                    }
                }
            }
        }
    }

    /// The hits reported since the last call.
    pub fn take_hits(&mut self) -> Vec<Hit> {
        std::mem::take(&mut self.hits)
    }

    /// The latest hit of a step in the shown pattern to have been heard since
    /// playback started. `None` if that pattern isn't playing, if the step no
    /// longer holds a hit, or if its track is silenced by mute or solo.
    pub fn heard_hit(&self, track: usize, step: usize) -> Option<HeardHit> {
        let shown = self.state.pattern;
        let on_track = &self.state.shown_pattern().tracks[track];
        // It may have been turned off or left outside the track since.
        let has_hit = on_track.steps[step].on && step < on_track.length;
        let audible = self.state.project.silencing.is_audible(track);
        if !has_hit || !audible || self.state.playing_pattern != Some(shown) {
            return None;
        }
        self.heard_hits.get(shown, track, step)
    }

    pub(super) fn choose_pattern(&mut self, pattern: usize) {
        if self.state.playing {
            self.chosen = pattern;
            self.send(Command::ChoosePattern(pattern));
            // The end of the bar may have been rendered since the last update.
            self.take_reports();
            self.state.queued = self.next_pattern();
        } else {
            self.show_pattern(pattern);
        }
    }

    /// Shows a pattern. While stopped, it is also the one to play next.
    pub(super) fn show_pattern(&mut self, pattern: usize) {
        self.state.pattern = pattern;
        if !self.state.playing {
            self.chosen = pattern;
        }
        self.show_playheads();
    }

    /// Takes in which pattern is being heard.
    pub(super) fn hear_pattern(&mut self, pattern: usize) {
        self.state.playing_pattern = Some(pattern);
        self.state.queued = self.next_pattern();
        if self.state.following {
            self.state.pattern = pattern;
        }
        self.show_playheads();
    }

    /// The pattern that is heard after the playing one, if another is coming. A
    /// switch that has been rendered can't be taken back, so the latest choice
    /// comes only after it.
    fn next_pattern(&self) -> Option<usize> {
        let playing = self.state.playing_pattern?;
        let rendered = self.coming_steps.iter().map(|coming| coming.step.pattern);
        let mut coming = rendered.chain([self.chosen]);
        coming.find(|&pattern| pattern != playing)
    }

    fn show_playheads(&mut self) {
        let shown = self.state.pattern;
        let heard = self.heard_step.filter(|heard| heard.step.pattern == shown);
        self.state.playheads = heard.map(|heard| heard.playheads);
    }

    /// The step whose start is nearest in time to what is being heard, which is
    /// the pattern `playing`.
    pub(super) fn nearest_step(&self, playing: usize) -> RunStep {
        // Before the first step is heard, that is the only one near.
        let Some(latest) = self.heard_step else {
            return RunStep {
                number: 0,
                pattern: playing,
                pattern_start: 0,
            };
        };
        let next = self.coming_steps.front();
        let next_frame = next.map_or(self.next_frame, |step| step.frame);
        let since = self.heard.abs_diff(latest.frame);
        let until = self.heard.abs_diff(next_frame);
        match next {
            _ if since <= until => latest.step,
            Some(next) => next.step,
            None => self.step_after(latest.step),
        }
    }

    /// What the renderer will play after `step`, the latest that it has
    /// reported. It knows of every pattern chosen before that report was read.
    fn step_after(&self, step: RunStep) -> RunStep {
        let number = step.number + 1;
        if number.is_multiple_of(STEPS as u64) && self.chosen != step.pattern {
            return RunStep {
                number,
                pattern: self.chosen,
                pattern_start: number,
            };
        }
        RunStep { number, ..step }
    }

    pub(super) fn forget_heard(&mut self) {
        self.heard_step = None;
        self.state.playheads = None;
        self.coming_steps.clear();
        self.heard_hits.clear();
    }
}
