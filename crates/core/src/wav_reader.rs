//! Reads the WAV files that samples come from, mixed down to mono.

use std::fs::File;
use std::io::{self, BufReader, Read, Seek, SeekFrom};
use std::ops::RangeInclusive;
use std::path::Path;

use crate::sample::SampleError;

const RATES: RangeInclusive<u32> = 8_000..=384_000;
/// The tag of a format whose real tag comes later, in its longer header.
const EXTENSIBLE: u16 = 0xfffe;

pub(crate) struct Recording {
    pub sample_rate: u32,
    pub audio: Vec<f64>,
}

#[derive(Clone, Copy)]
enum Encoding {
    Int16,
    Int24,
    Int32,
    Float32,
}

struct Format {
    encoding: Encoding,
    channels: usize,
    sample_rate: u32,
}

/// Refuses a file that lasts longer than `longest` seconds before reading its
/// sound, so that a huge one doesn't fill the memory.
pub(crate) fn read(path: &Path, longest: u32) -> Result<Recording, SampleError> {
    let file = File::open(path).map_err(SampleError::Unreadable)?;
    let end = file.metadata().map_err(SampleError::Unreadable)?.len();
    let mut file = BufReader::new(file);
    let mut start = [0; 12];
    fill(&mut file, &mut start, SampleError::NotWav)?;
    if &start[..4] != b"RIFF" || &start[8..] != b"WAVE" {
        return Err(SampleError::NotWav);
    }
    let mut format = None;
    loop {
        let mut header = [0; 8];
        let no_sound = SampleError::Damaged("it holds no sound");
        fill(&mut file, &mut header, no_sound)?;
        let size = u32::from_le_bytes([header[4], header[5], header[6], header[7]]);
        match &header[..4] {
            b"fmt " => {
                let mut contents = [0; 40];
                let known = contents.len().min(size as usize);
                let cut_off = SampleError::Damaged("its header is cut off");
                fill(&mut file, &mut contents[..known], cut_off)?;
                format = Some(parse_format(&contents[..known])?);
                skip(
                    &mut file,
                    u64::from(size) - known as u64 + u64::from(size % 2),
                )?;
            }
            b"data" => {
                let format = format.ok_or(SampleError::Damaged("its header is missing"))?;
                // The size is wrong in files that were never finished.
                let here = file.stream_position().map_err(SampleError::Unreadable)?;
                let bytes = u64::from(size).min(end.saturating_sub(here));
                return read_audio(&mut file, &format, bytes, longest);
            }
            _ => skip(&mut file, u64::from(size) + u64::from(size % 2))?,
        }
    }
}

fn parse_format(contents: &[u8]) -> Result<Format, SampleError> {
    if contents.len() < 16 {
        return Err(SampleError::Damaged("its header is cut off"));
    }
    let short = |at: usize| u16::from_le_bytes([contents[at], contents[at + 1]]);
    let mut tag = short(0);
    if tag == EXTENSIBLE && contents.len() >= 26 {
        tag = short(24);
    }
    let encoding = match (tag, short(14)) {
        (1, 16) => Encoding::Int16,
        (1, 24) => Encoding::Int24,
        (1, 32) => Encoding::Int32,
        (3, 32) => Encoding::Float32,
        _ => return Err(SampleError::Unsupported),
    };
    let channels = usize::from(short(2));
    let sample_rate = u32::from_le_bytes([contents[4], contents[5], contents[6], contents[7]]);
    if channels == 0 {
        return Err(SampleError::Damaged("it has no channels"));
    }
    if !RATES.contains(&sample_rate) {
        return Err(SampleError::Unsupported);
    }
    Ok(Format {
        encoding,
        channels,
        sample_rate,
    })
}

fn read_audio(
    file: &mut impl Read,
    format: &Format,
    bytes: u64,
    longest: u32,
) -> Result<Recording, SampleError> {
    let width = match format.encoding {
        Encoding::Int16 => 2,
        Encoding::Int24 => 3,
        Encoding::Int32 | Encoding::Float32 => 4,
    };
    let frame = width * format.channels;
    let frames = bytes / frame as u64;
    if frames > u64::from(longest) * u64::from(format.sample_rate) {
        return Err(SampleError::TooLong);
    }
    let mut contents = vec![0; frames as usize * frame];
    let cut_off = SampleError::Damaged("its sound is cut off");
    fill(file, &mut contents, cut_off)?;
    let value = |bytes: &[u8]| match format.encoding {
        Encoding::Int16 => f64::from(i16::from_le_bytes([bytes[0], bytes[1]])) / 32_768.0,
        // Read as the top of 32 bits, so that the sign comes along.
        Encoding::Int24 => {
            f64::from(i32::from_le_bytes([0, bytes[0], bytes[1], bytes[2]])) / 2_147_483_648.0
        }
        Encoding::Int32 => {
            f64::from(i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
                / 2_147_483_648.0
        }
        Encoding::Float32 => {
            f64::from(f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
        }
    };
    let audio: Vec<f64> = contents
        .chunks_exact(frame)
        .map(|frame| frame.chunks_exact(width).map(value).sum::<f64>() / format.channels as f64)
        .collect();
    if audio.iter().any(|sample| !sample.is_finite()) {
        return Err(SampleError::Damaged("its sound isn't made of numbers"));
    }
    Ok(Recording {
        sample_rate: format.sample_rate,
        audio,
    })
}

/// Fills the whole buffer. `ended` is what it means if the file ends first.
fn fill(file: &mut impl Read, buffer: &mut [u8], ended: SampleError) -> Result<(), SampleError> {
    file.read_exact(buffer).map_err(|error| match error.kind() {
        io::ErrorKind::UnexpectedEof => ended,
        _ => SampleError::Unreadable(error),
    })
}

fn skip(file: &mut impl Seek, bytes: u64) -> Result<(), SampleError> {
    let moved = file.seek(SeekFrom::Current(bytes as i64));
    moved.map(|_| ()).map_err(SampleError::Unreadable)
}
