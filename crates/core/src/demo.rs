//! The beat that is there when the app starts.

use crate::kit::Knob;
use crate::pattern::Step;
use crate::project::Project;
use crate::{DEFAULT_VELOCITY, TRACKS};

/// One row for each track, as long as its track length: `X` is an accent, `x` a
/// normal hit, `o` a soft one and `.` a rest.
const ROWS: [&str; TRACKS] = [
    "X..x..x...x.....",
    "....X..o....X..o",
    "............x...",
    "x.o.x.o.x.o.x..o",
    "..............x.",
    // Shorter than a bar, so it moves against the others.
    "......o..o..",
    "..o..o....o..o..",
    "................",
];

const KNOBS: [(usize, Knob, f64); 6] = [
    (0, Knob::Drive, 20.0),
    (2, Knob::Level, 35.0),
    (3, Knob::Pan, 20.0),
    (4, Knob::Pan, 20.0),
    (5, Knob::Pan, -35.0),
    (6, Knob::Pan, 40.0),
];

pub(crate) fn project() -> Project {
    let mut project = Project {
        tempo: 108.0,
        swing: 57.0,
        ..Project::default()
    };
    for (track, row) in project.patterns[0].tracks.iter_mut().zip(ROWS) {
        track.length = row.len();
        for (step, mark) in track.steps.iter_mut().zip(row.chars()) {
            let velocity = match mark {
                'X' => 120,
                'x' => DEFAULT_VELOCITY,
                'o' => 60,
                _ => continue,
            };
            *step = Step { on: true, velocity };
        }
    }
    for (track, knob, value) in KNOBS {
        project.kit.set(track, knob, value);
    }
    project
}
