//! Writes stereo WAV files. This is where the sound leaves 64-bit float.

use std::fs::File;
use std::io::{self, BufWriter, Seek, Write};
use std::path::Path;

/// How each sample is stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SampleFormat {
    /// Whole numbers. Anything above full scale would be cut off.
    ///
    /// They are rounded without dither. The rounding error is about -146 dB,
    /// far below the noise of any converter, and silence stays silent.
    Int24,
    /// Holds sounds above full scale as they are.
    Float32,
}

impl SampleFormat {
    /// How many frames fit in a file, which gives its size in 32 bits.
    pub(crate) fn most_frames(self) -> u32 {
        (u32::MAX - LONGEST_HEADER) / u32::from(self.frame_bytes())
    }

    fn frame_bytes(self) -> u16 {
        CHANNELS * self.bits() / 8
    }

    fn bits(self) -> u16 {
        match self {
            Self::Int24 => 24,
            Self::Float32 => 32,
        }
    }
}

/// The loudest sample that 24 bits hold, both above and below zero.
pub(crate) const INT24_LOUDEST: f64 = 8_388_607.0 / INT24_SCALE;
const INT24_SCALE: f64 = 8_388_608.0;

const CHANNELS: u16 = 2;
/// The bytes of a file before its samples, at most.
const LONGEST_HEADER: u32 = 58;

pub(crate) struct WavWriter {
    file: BufWriter<File>,
    sample_rate: u32,
    format: SampleFormat,
    frames: u32,
}

impl WavWriter {
    /// Until [`Self::finish`], the file says that it is empty.
    pub fn create(path: &Path, sample_rate: u32, format: SampleFormat) -> io::Result<Self> {
        let mut writer = Self {
            file: BufWriter::new(File::create_new(path)?),
            sample_rate,
            format,
            frames: 0,
        };
        writer.write_header()?;
        Ok(writer)
    }

    pub fn write(&mut self, frame: [f64; 2]) -> io::Result<()> {
        for sample in frame {
            match self.format {
                SampleFormat::Int24 => {
                    let sample = sample.clamp(-INT24_LOUDEST, INT24_LOUDEST) * INT24_SCALE;
                    let bytes = (sample.round() as i32).to_le_bytes();
                    self.file.write_all(&bytes[..3])?;
                }
                SampleFormat::Float32 => self.file.write_all(&(sample as f32).to_le_bytes())?,
            }
        }
        self.frames += 1;
        Ok(())
    }

    /// Completes the file and waits until it is safely on the disk.
    pub fn finish(mut self) -> io::Result<()> {
        self.file.rewind()?;
        self.write_header()?;
        self.file.into_inner()?.sync_all()
    }

    fn write_header(&mut self) -> io::Result<()> {
        let tag: u16 = match self.format {
            SampleFormat::Int24 => 1,
            SampleFormat::Float32 => 3,
        };
        let frame_bytes = self.format.frame_bytes();
        let data_bytes = self.frames * u32::from(frame_bytes);

        let mut format = Vec::new();
        format.extend(tag.to_le_bytes());
        format.extend(CHANNELS.to_le_bytes());
        format.extend(self.sample_rate.to_le_bytes());
        format.extend((self.sample_rate * u32::from(frame_bytes)).to_le_bytes());
        format.extend(frame_bytes.to_le_bytes());
        format.extend(self.format.bits().to_le_bytes());
        let mut chunks = Vec::new();
        if self.format == SampleFormat::Float32 {
            // Anything but whole numbers has to state the size of further
            // settings, which there are none of, and the number of frames.
            format.extend(0_u16.to_le_bytes());
            add_chunk(&mut chunks, b"fmt ", &format);
            add_chunk(&mut chunks, b"fact", &self.frames.to_le_bytes());
        } else {
            add_chunk(&mut chunks, b"fmt ", &format);
        }

        // All that follows the first 8 bytes.
        let size = 4 + chunks.len() as u32 + 8 + data_bytes;
        self.file.write_all(b"RIFF")?;
        self.file.write_all(&size.to_le_bytes())?;
        self.file.write_all(b"WAVE")?;
        self.file.write_all(&chunks)?;
        self.file.write_all(b"data")?;
        self.file.write_all(&data_bytes.to_le_bytes())
    }
}

fn add_chunk(chunks: &mut Vec<u8>, name: &[u8; 4], contents: &[u8]) {
    chunks.extend(name);
    chunks.extend((contents.len() as u32).to_le_bytes());
    chunks.extend(contents);
}
