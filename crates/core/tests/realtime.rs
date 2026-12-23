//! The audio callback must never allocate or free memory.

mod common;
use common::Rig;
use runpukone_core::Action::*;
use runpukone_core::{
    Autosave, Delay, Export, ExportSettings, Knob, NoteLength, PATTERNS, Reverb, Sends,
};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::time::Duration;

struct Counting;

thread_local! {
    static COUNT: Cell<usize> = const { Cell::new(0) };
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        COUNT.with(|c| c.set(c.get() + 1));
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        COUNT.with(|c| c.set(c.get() + 1));
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

#[test]
fn recording_neither_allocates_nor_frees_memory_while_rendering() {
    let mut rig = Rig::new(48_000.0);
    let (mut left, mut right) = (vec![0.0; 512], vec![0.0; 512]);
    rig.act(ToggleRecording).act(Play);
    let mut count = 0;
    for i in 0..2000 {
        // The reports are read, so hits snap both back and forward.
        rig.controller.update(i as u64 * 512);
        match i % 9 {
            8 => rig.act(SetTempo(100.0 + (i % 100) as f64)),
            track if i % 2 == 0 => rig.act(PlayVoice { track }),
            track => rig.act(PlayAccent { track }),
        };
        if i % 100 == 99 {
            rig.act(Undo);
        }
        if i % 30 == 0 {
            rig.act(ChoosePattern(i / 30 % PATTERNS));
        }
        match i % 70 {
            20 => rig.act(ShowPattern(i / 70 % PATTERNS)),
            60 => rig.act(FollowPlayback),
            _ => &mut rig,
        };
        let before = COUNT.get();
        rig.renderer.render(&mut left, &mut right);
        count += COUNT.get() - before;
    }
    assert!(rig.controller.state().recording);
    assert_eq!(count, 0);
}

#[test]
fn samples_neither_allocate_nor_free_memory_while_rendering() {
    let folder = tempfile::tempdir().unwrap();
    // Exports, because they are WAV files that are there anyway.
    let files = [1, 2].map(|bars| {
        let settings = ExportSettings {
            bars,
            ..ExportSettings::default()
        };
        let mut rig = Rig::new(48_000.0);
        rig.controller.load_demo();
        let project = rig.controller.state().project.clone();
        let mut export = Export::start(project, settings, "Beat", folder.path(), || ());
        loop {
            if let Some(result) = export.take_result() {
                return result.unwrap().path;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    });
    // At another rate than the samples have, so that they are converted.
    let mut rig = Rig::new(44_100.0);
    let (mut left, mut right) = (vec![0.0; 512], vec![0.0; 512]);
    rig.all_steps().act(SetTempo(400.0)).act(Play);
    let mut count = 0;
    let mut render = |rig: &mut Rig| {
        let before = COUNT.get();
        rig.renderer.render(&mut left, &mut right);
        count += COUNT.get() - before;
    };
    for i in 0..400 {
        let track = i % 8;
        match i % 5 {
            // Nobody else has the sample that this one replaces.
            0..3 => rig.controller.load_sample(track, &files[i % 2]).unwrap(),
            3 => _ = rig.act(RemoveSample { track }),
            _ => _ = rig.act(Undo).act(Undo).act(Redo),
        }
        if i % 50 == 49 {
            // Undo lets go of all samples too.
            rig.controller.new_project();
            rig.all_steps();
        }
        if i % 3 > 0 {
            rig.controller.update(i as u64 * 512);
        }
        render(&mut rig);
        rig.controller.update(i as u64 * 512);
        rig.act(SetKnob {
            track,
            knob: Knob::Tune,
            value: (i % 25) as f64 - 12.0,
        });
        render(&mut rig);
    }
    assert_eq!(count, 0);
}

#[test]
fn rendering_neither_allocates_nor_frees_memory() {
    let mut rig = Rig::new(48_000.0);
    let (mut left, mut right) = (vec![0.0; 512], vec![0.0; 512]);
    rig.all_steps().act(Play);
    let folder = tempfile::tempdir().unwrap();
    let mut autosave = Autosave::start(folder.path(), Duration::from_secs(2), || ());
    let mut count = 0;
    for i in 0..2000 {
        rig.act(SetTempo(10.0 + (i * 7 % 391) as f64))
            .act(ToggleStep {
                track: i % 8,
                step: i % 16,
            });
        rig.act(PlayVoice { track: i % 8 });
        // Every knob of every voice, turned while the voice rings.
        let (track, knobs) = (i % 8, Knob::of(i % 8));
        let knob = knobs[i / 8 % knobs.len()];
        let (low, high) = (*knob.range().start(), *knob.range().end());
        let value = low + (high - low) * (i % 11) as f64 / 10.0;
        rig.act(SetKnob { track, knob, value });
        if i % 5 == 0 {
            rig.act(ToggleMute { track: i / 5 % 8 });
            rig.act(ToggleSolo { track: i / 7 % 8 });
        }
        let percent = (i % 11) as f64 * 10.0;
        rig.act(SetSends {
            track: i % 8,
            sends: Sends {
                reverb: percent,
                delay: 100.0 - percent,
            },
        })
        .act(SetReverb(Reverb {
            decay: percent,
            tone: 100.0 - percent,
        }))
        .act(SetDelay(Delay {
            time: NoteLength::ALL[i / 3 % 8],
            feedback: percent,
            tone: percent,
        }));
        rig.act(SetSwing(50.0 + (i % 26) as f64))
            .act(SetDrive([0.0, 30.0, 100.0][i / 3 % 3]))
            .act(SetVelocity {
                track: i % 8,
                step: i % 16,
                velocity: (i % 128) as u8,
            })
            .act(SetProbability {
                track: i % 8,
                step: (i + 1) % 16,
                probability: (i % 101) as u8,
            })
            .act(SetRatchet {
                track: i % 8,
                step: (i + 2) % 16,
                ratchet: (1 + i % 4) as u8,
            })
            .act(SetTrackLength {
                track: i % 8,
                length: 1 + i % 16,
            });
        if i % 9 == 0 {
            rig.act(ChoosePattern(i / 9 % PATTERNS));
        }
        // Another pattern than the playing one is edited half of the time.
        match i % 14 {
            0 => rig.act(ShowPattern(i / 14 % PATTERNS)),
            7 => rig.act(FollowPlayback),
            _ => &mut rig,
        };
        // Now and then, everything at once.
        match i % 100 {
            0 => rig.controller.new_project(),
            10 => rig.controller.load_demo(),
            // As after a crash.
            20 => {
                drop(autosave);
                autosave = Autosave::start(folder.path(), Duration::from_secs(2), || ());
                autosave.restore(&mut rig.controller);
            }
            _ => {}
        }
        rig.act(Undo).act(Undo).act(Redo);
        // Now and then a long way back and forth, which fills the queue.
        if i % 100 == 99 {
            for action in [Undo, Redo] {
                for _ in 0..500 {
                    rig.act(action);
                }
            }
        }
        autosave.follow(&rig.controller, None);
        let before = COUNT.get();
        rig.renderer.render(&mut left, &mut right);
        count += COUNT.get() - before;
    }
    // And with nobody reading the reports, until there is no more room for them.
    // Then they are read again, and those that have waited are sent.
    rig.controller.load_demo();
    rig.act(SetTempo(400.0)).act(Play);
    for i in 0..20_000 {
        if i > 19_900 {
            rig.controller.update(0);
        }
        let before = COUNT.get();
        rig.renderer.render(&mut left, &mut right);
        count += COUNT.get() - before;
    }
    assert!(COUNT.get() > 0, "the counter works");
    assert_eq!(count, 0);
}
