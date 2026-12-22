//! Passes the core's audio to the Mac's default output.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Instant;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{ErrorKind, OutputCallbackInfo, StreamConfig};
use rtrb::{Consumer, Producer, RingBuffer};
use runpukone_core::{Controller, Renderer, new_core};

/// Frames rendered at a time, whatever buffer size the device asks for.
const CHUNK: usize = 256;

pub struct AudioOutput {
    /// Playback ends when this is dropped.
    _stream: cpal::Stream,
    sample_rate: f64,
    clock_reports: Consumer<Clock>,
    clock: Option<Clock>,
    errors: Consumer<cpal::Error>,
    dropouts: Arc<AtomicU32>,
}

/// Ties a frame to the moment it leaves the speakers.
#[derive(Clone, Copy)]
struct Clock {
    frame: u64,
    heard_at: Instant,
}

impl AudioOutput {
    /// Opens the default output and starts a core on it.
    pub fn open() -> Result<(Self, Controller), String> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or("No audio output found")?;
        let config: StreamConfig = device
            .default_output_config()
            .map_err(|e| format!("Audio output unavailable: {e}"))?
            .into();
        let sample_rate = f64::from(config.sample_rate);
        let channels = usize::from(config.channels);

        let (controller, renderer) = new_core(sample_rate);
        let (clock_tx, clock_reports) = RingBuffer::new(256);
        let (mut error_tx, errors) = RingBuffer::new(16);
        let dropouts = Arc::new(AtomicU32::new(0));

        let mut callback = Callback::new(renderer, channels, clock_tx);
        let dropout_count = dropouts.clone();
        let stream = device
            .build_output_stream(
                config,
                move |data: &mut [f32], info: &OutputCallbackInfo| callback.fill(data, info),
                move |error: cpal::Error| {
                    if error.kind() == ErrorKind::Xrun {
                        dropout_count.fetch_add(1, Ordering::Relaxed);
                    } else {
                        let _ = error_tx.push(error);
                    }
                },
                None,
            )
            .and_then(|stream| stream.play().map(|()| stream))
            .map_err(|e| format!("Audio output unavailable: {e}"))?;

        let output = Self {
            _stream: stream,
            sample_rate,
            clock_reports,
            clock: None,
            errors,
            dropouts,
        };
        Ok((output, controller))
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
        (clock.frame as f64 + (ahead - behind) * self.sample_rate).max(0.0) as u64
    }

    /// The latest problem reported by the output, if any.
    pub fn take_error(&mut self) -> Option<String> {
        std::iter::from_fn(|| self.errors.pop().ok())
            .last()
            .map(|e| e.to_string())
    }

    /// How many times the Mac has reported that audio arrived late.
    pub fn dropouts(&self) -> u32 {
        self.dropouts.load(Ordering::Relaxed)
    }
}

/// Runs on the audio thread: must not allocate, lock or touch files.
struct Callback {
    renderer: Renderer,
    channels: usize,
    clock: Producer<Clock>,
    frame: u64,
    left: [f64; CHUNK],
    right: [f64; CHUNK],
}

impl Callback {
    fn new(renderer: Renderer, channels: usize, clock: Producer<Clock>) -> Self {
        Self {
            renderer,
            channels,
            clock,
            frame: 0,
            left: [0.0; CHUNK],
            right: [0.0; CHUNK],
        }
    }

    fn fill(&mut self, data: &mut [f32], info: &OutputCallbackInfo) {
        let timestamp = info.timestamp();
        let latency = timestamp
            .playback
            .saturating_duration_since(timestamp.callback);
        // A full queue only means that the interface has stopped looking.
        let _ = self.clock.push(Clock {
            frame: self.frame,
            heard_at: Instant::now() + latency,
        });

        for chunk in data.chunks_mut(CHUNK * self.channels) {
            let frames = chunk.len() / self.channels;
            let (left, right) = (&mut self.left[..frames], &mut self.right[..frames]);
            self.renderer.render(left, right);
            self.frame += frames as u64;
            for ((out, &l), &r) in chunk.chunks_mut(self.channels).zip(&*left).zip(&*right) {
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
}
