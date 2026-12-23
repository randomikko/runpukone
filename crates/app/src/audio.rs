//! Passes the core's audio to the system's default output, and follows it when it
//! changes.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{ErrorKind, OutputCallbackInfo, StreamConfig};
use rtrb::{Consumer, Producer, RingBuffer};
use runpukone_core::{Controller, Renderer, new_core};

/// Frames rendered at a time, whatever buffer size the device asks for.
const CHUNK: usize = 256;
/// The core's sample rate until an output has been opened.
const INITIAL_SAMPLE_RATE: f64 = 48_000.0;
/// How long to wait before trying again when no output can be opened.
const RETRY_AFTER: Duration = Duration::from_secs(1);

/// The interface's end of the audio output. A thread of its own opens the
/// default output and moves to another when needed, so that this works even
/// while the window is hidden, and never blocks it.
pub struct AudioOutput {
    clock_reports: Consumer<Clock>,
    clock: Option<Clock>,
    shared: Arc<Shared>,
    wake: SyncSender<()>,
    thread: Option<JoinHandle<()>>,
}

/// What the output's thread and the interface tell each other.
#[derive(Default)]
struct Shared {
    /// Why there is no sound, if there isn't.
    problem: Mutex<Option<String>>,
    dropouts: AtomicU32,
    closing: AtomicBool,
}

/// Ties a frame to the moment it leaves the speakers.
#[derive(Clone, Copy)]
struct Clock {
    frame: u64,
    heard_at: Instant,
    sample_rate: f64,
}

impl AudioOutput {
    /// Starts a core and plays it on whatever the default output is.
    /// `on_change` is called when [`Self::problem`] may have changed.
    pub fn start(on_change: impl Fn() + Send + 'static) -> (Self, Controller) {
        let (controller, renderer) = new_core(INITIAL_SAMPLE_RATE);
        let (clock_tx, clock_reports) = RingBuffer::new(256);
        let shared = Arc::new(Shared::default());
        // One waiting wake-up is enough, however many things have changed.
        let (wake, woken) = sync_channel(1);
        let follower = Follower {
            source: Arc::new(Mutex::new(Source::new(renderer, clock_tx))),
            shared: shared.clone(),
            wake: wake.clone(),
            woken,
            on_change,
        };
        let output = Self {
            clock_reports,
            clock: None,
            shared,
            wake,
            thread: Some(thread::spawn(move || follower.run())),
        };
        (output, controller)
    }

    /// The frame coming out of the speakers right now.
    pub fn heard_frame(&mut self) -> u64 {
        while let Ok(clock) = self.clock_reports.pop() {
            self.clock = Some(clock);
        }
        let Some(clock) = self.clock else { return 0 };
        let now = Instant::now();
        let ahead = now.saturating_duration_since(clock.heard_at).as_secs_f64();
        let behind = clock.heard_at.saturating_duration_since(now).as_secs_f64();
        (clock.frame as f64 + (ahead - behind) * clock.sample_rate).max(0.0) as u64
    }

    /// How many of the frames in [`Self::heard_frame`] last a second.
    pub fn sample_rate(&self) -> f64 {
        self.clock
            .map_or(INITIAL_SAMPLE_RATE, |clock| clock.sample_rate)
    }

    /// Why there is no sound at the moment, if there isn't.
    pub fn problem(&self) -> Option<String> {
        self.shared.problem.lock().unwrap().clone()
    }

    /// How many times the system has reported that audio arrived late.
    pub fn dropouts(&self) -> u32 {
        self.shared.dropouts.load(Ordering::Relaxed)
    }
}

impl Drop for AudioOutput {
    fn drop(&mut self) {
        self.shared.closing.store(true, Ordering::Release);
        let _ = self.wake.try_send(());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Keeps the core playing on the default output, on its own thread.
struct Follower<F> {
    /// Handed from stream to stream, so everything the core is doing survives.
    source: Arc<Mutex<Source>>,
    shared: Arc<Shared>,
    wake: SyncSender<()>,
    woken: Receiver<()>,
    on_change: F,
}

impl<F: Fn()> Follower<F> {
    fn run(self) {
        loop {
            // Anything that changed before now is covered by opening again.
            while self.woken.try_recv().is_ok() {}
            if self.shared.closing.load(Ordering::Acquire) {
                return;
            }
            match self.open() {
                Ok(stream) => {
                    self.report(None);
                    let _ = self.woken.recv();
                    // Stops the callback before the source is handed on.
                    let _ = stream.pause();
                }
                Err(problem) => {
                    self.report(Some(problem));
                    self.play_to_nobody();
                }
            }
        }
    }

    /// Starts playing on the default output, at the rate it is running at.
    fn open(&self) -> Result<cpal::Stream, String> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or("No audio output found")?;
        let config: StreamConfig = device
            .default_output_config()
            .map_err(|e| format!("Audio output unavailable: {e}"))?
            .into();
        let channels = usize::from(config.channels);
        let sample_rate = f64::from(config.sample_rate);

        let source = self.source.clone();
        let shared = self.shared.clone();
        let wake = self.wake.clone();
        let stream = device
            .build_output_stream(
                config,
                move |data: &mut [f32], info: &OutputCallbackInfo| {
                    // Never waits, and is only ever contended for a moment
                    // while the source moves to another stream.
                    match source.try_lock() {
                        Ok(mut source) => source.fill(data, channels, info),
                        Err(_) => data.fill(0.0),
                    }
                },
                move |error: cpal::Error| {
                    if error.kind() == ErrorKind::Xrun {
                        shared.dropouts.fetch_add(1, Ordering::Relaxed);
                    } else {
                        // The default output has changed or gone, or the
                        // stream has failed. Opening again covers them all.
                        let _ = wake.try_send(());
                    }
                },
                None,
            )
            .map_err(|e| format!("Audio output unavailable: {e}"))?;
        // Only now, because building fails if the device reports nonsense.
        self.source.lock().unwrap().set_sample_rate(sample_rate);
        stream
            .play()
            .map_err(|e| format!("Audio output unavailable: {e}"))?;
        Ok(stream)
    }

    fn report(&self, problem: Option<String>) {
        *self.shared.problem.lock().unwrap() = problem;
        (self.on_change)();
    }

    /// Keeps the beat going in real time without sound until the next try, so
    /// that the app behaves as usual and the sound comes back in the right
    /// place.
    fn play_to_nobody(&self) {
        let start = Instant::now();
        let mut played = 0;
        while start.elapsed() < RETRY_AFTER && !self.shared.closing.load(Ordering::Acquire) {
            thread::sleep(Duration::from_millis(10));
            let mut source = self.source.lock().unwrap();
            let due = (start.elapsed().as_secs_f64() * source.sample_rate) as usize;
            source.skip(due - played);
            played = due;
        }
    }
}

/// Where a stream gets its audio. [`Self::fill`] and all that it calls run on
/// the audio thread: they must not allocate, wait for locks or touch files.
struct Source {
    renderer: Renderer,
    sample_rate: f64,
    clock: Producer<Clock>,
    frame: u64,
    left: [f64; CHUNK],
    right: [f64; CHUNK],
}

impl Source {
    fn new(renderer: Renderer, clock: Producer<Clock>) -> Self {
        Self {
            renderer,
            sample_rate: INITIAL_SAMPLE_RATE,
            clock,
            frame: 0,
            left: [0.0; CHUNK],
            right: [0.0; CHUNK],
        }
    }

    fn set_sample_rate(&mut self, sample_rate: f64) {
        self.sample_rate = sample_rate;
        self.renderer.set_sample_rate(sample_rate);
    }

    fn fill(&mut self, data: &mut [f32], channels: usize, info: &OutputCallbackInfo) {
        let timestamp = info.timestamp();
        let latency = timestamp
            .playback
            .saturating_duration_since(timestamp.callback);
        self.report_clock(Instant::now() + latency);

        for chunk in data.chunks_mut(CHUNK * channels) {
            let (left, right) = self.render(chunk.len() / channels);
            for ((out, &l), &r) in chunk.chunks_mut(channels).zip(left).zip(right) {
                // The only place where the sound leaves 64-bit float.
                match out {
                    [mono] => *mono = ((l + r) / 2.0) as f32,
                    [out_left, out_right, rest @ ..] => {
                        *out_left = l as f32;
                        *out_right = r as f32;
                        rest.fill(0.0);
                    }
                    [] => {}
                }
            }
        }
    }

    /// Plays `frames` frames that nobody hears.
    fn skip(&mut self, mut frames: usize) {
        self.report_clock(Instant::now());
        while frames > 0 {
            let some = frames.min(CHUNK);
            self.render(some);
            frames -= some;
        }
    }

    /// Renders up to [`CHUNK`] frames.
    fn render(&mut self, frames: usize) -> (&[f64], &[f64]) {
        let (left, right) = (&mut self.left[..frames], &mut self.right[..frames]);
        self.renderer.render(left, right);
        self.frame += frames as u64;
        (left, right)
    }

    /// Says when the next frame to be rendered will be heard.
    fn report_clock(&mut self, heard_at: Instant) {
        // A full queue only means that the interface has stopped looking.
        let _ = self.clock.push(Clock {
            frame: self.frame,
            heard_at,
            sample_rate: self.sample_rate,
        });
    }
}
