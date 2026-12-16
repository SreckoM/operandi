//! Standard MDD and the Layout 2025.0.5 MD Multi-Baker Y-up variant.
//! Counts, times and coordinates are big-endian. The Layout variant inserts
//! an absolute LWO rest row before the timed samples and ends with MDDE 1 0.
//! Coordinate conversion belongs to the Mesh Stack binding.
use crate::Result;
use glam::DVec3;
use std::io::{Cursor, Seek, SeekFrom, Write};

const HEADER_BYTES: usize = 8;
const WORD_BYTES: usize = 4;
const POINT_BYTES: usize = 3 * WORD_BYTES;
const LAYOUT_TRAILER: &[u8; 12] = b"MDDE\0\0\0\x01\0\0\0\0";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MddFormat {
    Standard,
    LayoutMdde,
}
/// Bound memory for the first in-memory reader and baker.
pub(crate) const MAX_BYTES: usize = 256 * 1024 * 1024;

#[derive(Clone, Copy)]
struct Layout {
    frames: usize,
    points: usize,
    data: usize,
    len: usize,
}

impl Layout {
    fn new(frames: usize, points: usize) -> Result<Self> {
        if frames == 0
            || points == 0
            || i32::try_from(frames).is_err()
            || i32::try_from(points).is_err()
        {
            return Err("MDD needs positive signed 32-bit frame and point counts".into());
        }
        let data = frames
            .checked_mul(WORD_BYTES)
            .and_then(|n| n.checked_add(HEADER_BYTES))
            .ok_or("MDD size overflow")?;
        let len = frames
            .checked_mul(points)
            .and_then(|n| n.checked_mul(POINT_BYTES))
            .and_then(|n| n.checked_add(data))
            .filter(|&n| n <= MAX_BYTES)
            .ok_or("MDD exceeds the 256 MiB cache limit")?;
        Ok(Self {
            frames,
            points,
            data,
            len,
        })
    }
}

pub(crate) fn check_size(frames: usize, points: usize) -> Result<()> {
    Layout::new(frames, points).map(|_| ())
}

fn word(bytes: &[u8]) -> f64 {
    f64::from(f32::from_be_bytes(bytes.try_into().expect("one MDD word")))
}

/// The validated binary payload is kept packed, so sampling only touches
/// the two frames used for interpolation and preserves point order.
pub struct MddClip {
    bytes: Box<[u8]>,
    layout: Layout,
    format: MddFormat,
}

impl MddClip {
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self> {
        let Some((header, _)) = bytes.split_first_chunk::<HEADER_BYTES>() else {
            return Err("Truncated MDD header".into());
        };
        let counts = header.as_chunks::<WORD_BYTES>().0;
        let frames = i32::from_be_bytes(counts[0]);
        let points = i32::from_be_bytes(counts[1]);
        let layout = Layout::new(frames.max(0) as usize, points.max(0) as usize)?;
        let format = identify_format(&bytes, layout)?;
        let data_end = match format {
            MddFormat::Standard => bytes.len(),
            MddFormat::LayoutMdde => bytes.len() - LAYOUT_TRAILER.len(),
        };
        let clip = Self {
            bytes: bytes.into_boxed_slice(),
            layout,
            format,
        };
        validate_times(clip.times())?;
        if clip.bytes[layout.data..data_end]
            .as_chunks::<WORD_BYTES>()
            .0
            .iter()
            .any(|v| !word(v).is_finite())
        {
            return Err("MDD positions must be finite".into());
        }
        Ok(clip)
    }

    pub(crate) fn byte_len(&self) -> usize {
        self.bytes.len()
    }

    pub fn frame_count(&self) -> usize {
        self.layout.frames
    }

    pub fn point_count(&self) -> usize {
        self.layout.points
    }

    pub fn times(&self) -> impl ExactSizeIterator<Item = f64> + '_ {
        (0..self.frame_count()).map(|i| self.time(i))
    }

    fn time(&self, frame: usize) -> f64 {
        let start = HEADER_BYTES + frame * WORD_BYTES;
        word(&self.bytes[start..start + WORD_BYTES])
    }

    pub fn format(&self) -> MddFormat {
        self.format
    }

    /// The extra absolute LWO rest row for Layout MDDE, or the first timed
    /// sample for standard MDD.
    pub(crate) fn rest_anchor(&self) -> impl ExactSizeIterator<Item = DVec3> + '_ {
        self.point_row(0)
    }

    fn frame(&self, index: usize) -> impl ExactSizeIterator<Item = DVec3> + '_ {
        let row = index + usize::from(self.format == MddFormat::LayoutMdde);
        self.point_row(row)
    }

    fn point_row(&self, index: usize) -> impl ExactSizeIterator<Item = DVec3> + '_ {
        let size = self.point_count() * POINT_BYTES;
        let start = self.layout.data + index * size;
        self.bytes[start..start + size]
            .as_chunks::<POINT_BYTES>()
            .0
            .iter()
            .map(|p| DVec3::new(word(&p[..4]), word(&p[4..8]), word(&p[8..])))
    }

    /// Samples in seconds with linear interpolation and clamped endpoints.
    pub fn sample(&self, seconds: f64) -> Result<Vec<DVec3>> {
        if !seconds.is_finite() {
            return Err("MDD playback time must be finite".into());
        }
        let mut low = 0;
        let mut high = self.frame_count();
        while low < high {
            let mid = low + (high - low) / 2;
            if self.time(mid) < seconds {
                low = mid + 1;
            } else {
                high = mid;
            }
        }
        if high == 0 || high == self.frame_count() || self.time(high) == seconds {
            return Ok(self.frame(high.min(self.frame_count() - 1)).collect());
        }
        let start = self.time(high - 1);
        let fraction = (seconds - start) / (self.time(high) - start);
        Ok(self
            .frame(high - 1)
            .zip(self.frame(high))
            .map(|(a, b)| a.lerp(b, fraction))
            .collect())
    }
}

fn identify_format(bytes: &[u8], layout: Layout) -> Result<MddFormat> {
    if bytes.len() == layout.len {
        return Ok(MddFormat::Standard);
    }
    if bytes.len() > MAX_BYTES {
        return Err("MDD exceeds the 256 MiB cache limit".into());
    }
    let layout_bytes = layout.len + layout.points * POINT_BYTES + LAYOUT_TRAILER.len();
    if bytes.len() == layout_bytes && bytes.ends_with(LAYOUT_TRAILER) {
        return Ok(MddFormat::LayoutMdde);
    }
    if bytes.len() == layout_bytes || bytes.ends_with(LAYOUT_TRAILER) {
        return Err(
            "Malformed Layout MDD. Expected one extra rest row and an MDDE 1 0 trailer".into(),
        );
    }
    Err(format!(
        "MDD length mismatch: expected {} bytes for standard MDD, found {}",
        layout.len,
        bytes.len()
    ))
}

fn validate_times(times: impl Iterator<Item = f64>) -> Result<()> {
    let mut previous = f64::NEG_INFINITY;
    for seconds in times {
        if !seconds.is_finite() || seconds <= previous {
            return Err(
                "MDD sample times must be finite and strictly increasing as 32-bit floats".into(),
            );
        }
        previous = seconds;
    }
    Ok(())
}

/// A checked MDD encoder. Each frame must use the same point numbering.
pub struct MddWriter<W = Cursor<Vec<u8>>> {
    layout: Layout,
    output: W,
    written: usize,
    unusable: bool,
}

impl MddWriter {
    /// Encode to memory, returning the packed MDD from `finish`.
    pub fn new(times: &[f64], points: usize) -> Result<Self> {
        let layout = Layout::new(times.len(), points)?;
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(layout.len)
            .map_err(|_| "Cannot allocate MDD cache")?;
        Self::start(Cursor::new(bytes), times, layout)
    }

    pub fn finish(self) -> Result<Vec<u8>> {
        self.finish_output().map(Cursor::into_inner)
    }
}

fn write_bytes(output: &mut impl Write, value: &[u8]) -> Result<()> {
    output
        .write_all(value)
        .map_err(|e| format!("Cannot encode MDD: {e}"))
}

impl<W: Write + Seek> MddWriter<W> {
    /// Encode directly to a new, empty sink starting at byte zero.
    pub(crate) fn with_output(output: W, times: &[f64], points: usize) -> Result<Self> {
        Self::start(output, times, Layout::new(times.len(), points)?)
    }

    fn start(mut output: W, times: &[f64], layout: Layout) -> Result<Self> {
        validate_times(times.iter().map(|&t| f64::from(t as f32)))?;
        write_bytes(&mut output, &(layout.frames as i32).to_be_bytes())?;
        write_bytes(&mut output, &(layout.points as i32).to_be_bytes())?;
        for &seconds in times {
            write_bytes(&mut output, &(seconds as f32).to_be_bytes())?;
        }
        Ok(Self {
            layout,
            output,
            written: 0,
            unusable: false,
        })
    }

    pub fn push_frame(&mut self, positions: impl ExactSizeIterator<Item = DVec3>) -> Result<()> {
        if self.unusable {
            return Err("MDD writer could not recover from an earlier write error".into());
        }
        if positions.len() != self.layout.points {
            return Err("MDD point count changed between samples".into());
        }
        if self.written == self.layout.frames {
            return Err("MDD has all its samples already".into());
        }
        if let Err(error) = write_positions(&mut self.output, positions) {
            // Leave the cursor at the beginning of the rejected frame, so
            // a retry replaces every byte and finish cannot publish it early.
            let start = self.layout.data + self.written * self.layout.points * POINT_BYTES;
            self.unusable = self.output.seek(SeekFrom::Start(start as u64)).is_err();
            return Err(error);
        }
        self.written += 1;
        Ok(())
    }

    pub(crate) fn finish_output(mut self) -> Result<W> {
        if self.written != self.layout.frames || self.unusable {
            return Err("MDD is missing samples".into());
        }
        self.output
            .flush()
            .map_err(|e| format!("Cannot finish MDD: {e}"))?;
        Ok(self.output)
    }
}

fn write_positions(output: &mut impl Write, positions: impl Iterator<Item = DVec3>) -> Result<()> {
    for point in positions {
        let p = point.as_vec3();
        if !p.is_finite() {
            return Err("MDD positions must be finite 32-bit floats".into());
        }
        let words = p.to_array().map(f32::to_be_bytes);
        write_bytes(output, words.as_flattened())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Two frames with one point in each: times -0.5 and 1.5 seconds.
    const FIXTURE: [u8; 40] = [
        0, 0, 0, 2, 0, 0, 0, 1, 0xbf, 0, 0, 0, 0x3f, 0xc0, 0, 0, 0x3f, 0x80, 0, 0, 0xc0, 0, 0, 0,
        0x40, 0x40, 0, 0, 0x40, 0x40, 0, 0, 0x40, 0x40, 0, 0, 0xc0, 0xa0, 0, 0,
    ];

    #[test]
    fn mdd_binary_fixture_and_interpolation_agree() {
        let clip = MddClip::from_bytes(FIXTURE.to_vec()).unwrap();
        let a = DVec3::new(1., -2., 3.);
        let b = DVec3::new(3., 3., -5.);
        assert_eq!(clip.times().collect::<Vec<_>>(), [-0.5, 1.5]);
        assert_eq!((clip.frame_count(), clip.point_count()), (2, 1));
        assert_eq!(clip.sample(-10.).unwrap(), [a]);
        assert_eq!(clip.sample(-0.5).unwrap(), [a]);
        assert_eq!(clip.sample(0.5).unwrap(), [DVec3::new(2., 0.5, -1.)]);
        assert_eq!(clip.sample(1.5).unwrap(), [b]);
        assert_eq!(clip.sample(20.).unwrap(), [b]);
        assert!(clip.sample(f64::NAN).is_err());

        let mut writer = MddWriter::new(&[-0.5, 1.5], 1).unwrap();
        writer.push_frame([a].into_iter()).unwrap();
        writer.push_frame([b].into_iter()).unwrap();
        assert_eq!(writer.finish().unwrap(), FIXTURE);
    }

    #[test]
    fn mdd_rejects_dimensions_bad_times_bad_points_and_mismatched_lengths() {
        for truncated in 0..FIXTURE.len() {
            assert!(MddClip::from_bytes(FIXTURE[..truncated].to_vec()).is_err());
        }
        let mut extra = FIXTURE.to_vec();
        extra.push(0);
        assert!(MddClip::from_bytes(extra).is_err());
        for (offset, word) in [
            (0, 0),
            (4, u32::MAX),
            (0, i32::MAX as u32),
            (8, f32::INFINITY.to_bits()),
            (12, (-0.5_f32).to_bits()),
            (12, (-1_f32).to_bits()),
            (16, f32::NAN.to_bits()),
        ] {
            let mut bad = FIXTURE;
            bad[offset..offset + 4].copy_from_slice(&word.to_be_bytes());
            assert!(
                MddClip::from_bytes(bad.to_vec()).is_err(),
                "word at {offset}"
            );
        }
    }

    fn mdde_fixture() -> Vec<u8> {
        let mut bytes = FIXTURE[..16].to_vec();
        for word in [7_f32, 12., 5.] {
            bytes.extend_from_slice(&word.to_be_bytes());
        }
        bytes.extend_from_slice(&FIXTURE[16..]);
        bytes.extend_from_slice(LAYOUT_TRAILER);
        bytes
    }

    #[test]
    fn mdd_layout_counts_only_timed_samples() {
        let bytes = mdde_fixture();
        let clip = MddClip::from_bytes(bytes).unwrap();
        assert_eq!(clip.format(), MddFormat::LayoutMdde);
        assert_eq!((clip.frame_count(), clip.point_count()), (2, 1));
        assert_eq!(
            clip.rest_anchor().collect::<Vec<_>>(),
            [DVec3::new(7., 12., 5.)]
        );
        assert_eq!(clip.times().collect::<Vec<_>>(), [-0.5, 1.5]);
        assert_eq!(clip.sample(-1.).unwrap(), [DVec3::new(1., -2., 3.)]);
        assert_eq!(clip.sample(0.5).unwrap(), [DVec3::new(2., 0.5, -1.)]);
        assert_eq!(clip.sample(2.).unwrap(), [DVec3::new(3., 3., -5.)]);
    }

    #[test]
    fn mdd_layout_rejects_corrupt_positional_rows_and_unsupported_trailers() {
        let bytes = mdde_fixture();
        let trailer_start = bytes.len() - LAYOUT_TRAILER.len();
        for index in [0, 7, 8, 12, 16, 27, 28, 47, trailer_start] {
            let mut short = bytes.clone();
            short.remove(index);
            assert!(MddClip::from_bytes(short).is_err());
        }
        for index in [trailer_start, trailer_start + 7, bytes.len() - 1] {
            let mut bad_tail = bytes.clone();
            bad_tail[index] ^= 1;
            assert!(MddClip::from_bytes(bad_tail).is_err());
        }
        for offset in [8, 16, 28, 44] {
            let mut nonfinite = bytes.clone();
            nonfinite[offset..offset + 4].copy_from_slice(&f32::NAN.to_be_bytes());
            assert!(MddClip::from_bytes(nonfinite).is_err());
        }
        let mut extra = bytes.clone();
        extra.push(0);
        assert!(MddClip::from_bytes(extra).is_err());
        let mut wrong_length = bytes;
        wrong_length.drain(16..28); // footer without the extra rest row
        assert!(MddClip::from_bytes(wrong_length).is_err());
    }

    #[test]
    fn mdd_writer_checks_quantization_and_can_retry_a_rejected_frame() {
        assert!(MddWriter::new(&[1., 1. + f64::EPSILON], 1).is_err());
        assert!(MddWriter::new(&[f64::MAX], 1).is_err());
        assert!(MddWriter::new(&[], 1).is_err());
        assert!(MddWriter::new(&[0.], 0).is_err());
        assert!(MddWriter::new(&[0.], MAX_BYTES).is_err());
        assert!(MddWriter::new(&[0.], 1).unwrap().finish().is_err());
        let mut writer = MddWriter::new(&[0.], 2).unwrap();
        assert!(writer.push_frame([DVec3::ZERO].into_iter()).is_err());
        assert!(
            writer
                .push_frame([DVec3::ZERO, DVec3::splat(f64::MAX)].into_iter())
                .is_err()
        );
        writer
            .push_frame([DVec3::ZERO, DVec3::ONE].into_iter())
            .unwrap();
        assert!(
            writer
                .push_frame([DVec3::ZERO, DVec3::ONE].into_iter())
                .is_err()
        );
        let clip = MddClip::from_bytes(writer.finish().unwrap()).unwrap();
        assert_eq!(clip.sample(-4.).unwrap(), [DVec3::ZERO, DVec3::ONE]);
    }
}
