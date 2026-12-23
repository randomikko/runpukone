//! The kit: the sound of all 8 voices, as plain data.

use std::ops::RangeInclusive;
use std::sync::Arc;

use crate::sample::Sample;
use crate::{CLOSED_HAT, OPEN_HAT, TRACKS};

/// A setting that shapes a voice. Which ones a track has is up to its voice:
/// see [`Kit::knobs`]. Unless noted, a knob goes from 0 to 100, and 50 is how the
/// voice was designed to sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Knob {
    /// 50 is the voice's normal level, and 100 twice that.
    Level,
    /// From -100, only on the left, to 100, only on the right.
    Pan,
    /// Semitones up or down.
    Tune,
    Decay,
    /// The beater's click in a kick.
    Click,
    /// Distortion of a kick. Normally at 0, which is none.
    Drive,
    /// The rattle of a snare's wires.
    Snappiness,
    /// From dark to bright.
    Tone,
    /// The time between the hands of a clap.
    Spread,
    /// How far a tom falls in pitch.
    Sweep,
}

pub(crate) const KNOBS: usize = Knob::Sweep as usize + 1;

impl Knob {
    /// Those of a sample, whichever track plays it.
    pub(crate) const OF_SAMPLE: &[Knob] = &[Knob::Level, Knob::Pan, Knob::Tune, Knob::Decay];

    /// The knobs of a track's synthesized voice.
    pub fn of(track: usize) -> &'static [Knob] {
        use Knob::*;
        match track {
            0 => &[Level, Pan, Tune, Decay, Click, Drive],
            1 => &[Level, Pan, Tune, Decay, Snappiness, Tone],
            2 => &[Level, Pan, Tune, Decay, Spread],
            CLOSED_HAT | OPEN_HAT => &[Level, Pan, Tune, Decay, Tone],
            5 => &[Level, Pan, Tune, Decay, Sweep],
            6 | 7 => &[Level, Pan, Tune, Decay, Tone],
            _ => panic!("no track {track}"),
        }
    }

    /// Project files use the same names in lower case, so changing one changes
    /// the format.
    pub fn name(self) -> &'static str {
        match self {
            Knob::Level => "Level",
            Knob::Pan => "Pan",
            Knob::Tune => "Tune",
            Knob::Decay => "Decay",
            Knob::Click => "Click",
            Knob::Drive => "Drive",
            Knob::Snappiness => "Snappiness",
            Knob::Tone => "Tone",
            Knob::Spread => "Spread",
            Knob::Sweep => "Sweep",
        }
    }

    pub fn range(self) -> RangeInclusive<f64> {
        match self {
            Knob::Pan => -100.0..=100.0,
            Knob::Tune => -12.0..=12.0,
            _ => 0.0..=100.0,
        }
    }

    /// Where it is in a synthesized voice to begin with.
    pub fn default(self) -> f64 {
        match self {
            Knob::Pan | Knob::Tune | Knob::Drive => 0.0,
            _ => 50.0,
        }
    }
}

/// The settings of one voice, by [`Knob`]. Those that the voice doesn't have
/// stay at 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct VoiceSettings(pub [f64; KNOBS]);

impl VoiceSettings {
    pub const EMPTY: Self = Self([0.0; KNOBS]);

    /// Keeps `value` within the knob's range.
    pub fn set(&mut self, knob: Knob, value: f64) {
        let range = knob.range();
        self.0[knob as usize] = value.clamp(*range.start(), *range.end());
    }

    pub fn get(&self, knob: Knob) -> f64 {
        self.0[knob as usize]
    }

    /// 0 with the knob at the bottom, 1 in the middle and 2 at the top.
    pub fn amount(&self, knob: Knob) -> f64 {
        self.get(knob) / 50.0
    }

    /// 1/2 with the knob at the bottom, 1 in the middle and 2 at the top.
    pub fn ratio(&self, knob: Knob) -> f64 {
        (self.get(knob) / 50.0 - 1.0).exp2()
    }

    /// What to multiply the voice's pitch by.
    pub fn tuning(&self) -> f64 {
        (self.get(Knob::Tune) / 12.0).exp2()
    }

    /// What to multiply the length of the voice by: 1/4 to 4.
    pub fn stretch(&self) -> f64 {
        self.ratio(Knob::Decay).powi(2)
    }
}

/// A sample on a track, with knobs of its own, so that those of the synthesized
/// voice stay as they are.
#[derive(Clone, Debug)]
pub(crate) struct Sampled {
    pub sample: Arc<Sample>,
    pub settings: VoiceSettings,
}

impl Sampled {
    /// With all knobs where they are to begin with.
    pub fn new(sample: Arc<Sample>) -> Self {
        let mut settings = VoiceSettings::EMPTY;
        for &knob in Knob::OF_SAMPLE {
            settings.set(knob, Self::default(knob));
        }
        Self { sample, settings }
    }

    /// Decay starts at the top, where the whole sample is heard.
    fn default(knob: Knob) -> f64 {
        match knob {
            Knob::Decay => 100.0,
            _ => knob.default(),
        }
    }
}

/// Projects are compared all the time, so this doesn't look through the audio if
/// both are the very same sample.
impl PartialEq for Sampled {
    fn eq(&self, other: &Self) -> bool {
        self.settings == other.settings
            && (Arc::ptr_eq(&self.sample, &other.sample) || self.sample == other.sample)
    }
}

/// What a track sounds like: its synthesized voice, or a sample in its place.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TrackSound {
    synth: VoiceSettings,
    sampled: Option<Sampled>,
}

impl TrackSound {
    /// The knobs of the synthesized voice, also while a sample is in its place.
    pub fn synth(&self) -> &VoiceSettings {
        &self.synth
    }

    pub fn sampled(&self) -> Option<&Sampled> {
        self.sampled.as_ref()
    }

    /// The knobs in use.
    fn settings(&self) -> &VoiceSettings {
        let sampled = self.sampled.as_ref();
        sampled.map_or(&self.synth, |sampled| &sampled.settings)
    }
}

/// The sound of all 8 voices. A project has exactly one kit, shared by all its
/// patterns.
#[derive(Clone, Debug, PartialEq)]
pub struct Kit([TrackSound; TRACKS]);

impl Default for Kit {
    fn default() -> Self {
        Self(std::array::from_fn(|track| {
            let mut synth = VoiceSettings::EMPTY;
            for &knob in Knob::of(track) {
                synth.set(knob, knob.default());
            }
            TrackSound {
                synth,
                sampled: None,
            }
        }))
    }
}

impl Kit {
    /// The knobs that a track has now: those of its sample, or else those of its
    /// synthesized voice.
    pub fn knobs(&self, track: usize) -> &'static [Knob] {
        match self.0[track].sampled {
            Some(_) => Knob::OF_SAMPLE,
            None => Knob::of(track),
        }
    }

    /// Where one of [`Self::knobs`] is now.
    pub fn get(&self, track: usize, knob: Knob) -> f64 {
        self.voice(track).get(knob)
    }

    /// Where one of [`Self::knobs`] is to begin with.
    pub fn default_of(&self, track: usize, knob: Knob) -> f64 {
        match self.0[track].sampled {
            Some(_) => Sampled::default(knob),
            None => knob.default(),
        }
    }

    /// The sample that a track plays in place of its synthesized voice.
    pub fn sample(&self, track: usize) -> Option<&Sample> {
        self.0[track].sampled().map(|sampled| &*sampled.sample)
    }

    /// Turns one of [`Self::knobs`]. Keeps `value` within the knob's range.
    pub(crate) fn set(&mut self, track: usize, knob: Knob, value: f64) {
        let sound = &mut self.0[track];
        let settings = match &mut sound.sampled {
            Some(sampled) => &mut sampled.settings,
            None => &mut sound.synth,
        };
        settings.set(knob, value);
    }

    /// Puts a sample on a track. One that takes the place of another keeps its
    /// knobs.
    pub(crate) fn load(&mut self, track: usize, sample: Arc<Sample>) {
        match &mut self.0[track].sampled {
            Some(sampled) => sampled.sample = sample,
            none => *none = Some(Sampled::new(sample)),
        }
    }

    pub(crate) fn set_sampled(&mut self, track: usize, sampled: Option<Sampled>) {
        self.0[track].sampled = sampled;
    }

    pub(crate) fn sound(&self, track: usize) -> &TrackSound {
        &self.0[track]
    }

    pub(crate) fn set_sound(&mut self, track: usize, sound: TrackSound) {
        self.0[track] = sound;
    }

    pub(crate) fn synth(&self, track: usize) -> &VoiceSettings {
        &self.0[track].synth
    }

    /// The knobs in use on a track.
    pub(crate) fn voice(&self, track: usize) -> &VoiceSettings {
        self.0[track].settings()
    }
}
