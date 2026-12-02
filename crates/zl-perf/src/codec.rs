//! The stored form of a series (`docs/spec/perf.md` §8): a signature, a version, the length once
//! expanded, the CRC-32 of the expanded bytes and a zlib stream of varints.
//!
//! Inside, a sample is the time since the previous one, a mask of the values present and, for each
//! present value, its difference from the last present value of the same field. Slow-moving
//! values (RAM, voltage, frequencies) therefore cost a byte or less. Reading never trusts the
//! lengths it finds: counts are bounded and a damaged blob is an error, never a panic.

use std::io::{Read, Write};

use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use flate2::{Compression, Crc};
use zl_config::perf as cfg;

use crate::error::PerfError;
use crate::frames::{FrameHistogram, FrameWindow};
use crate::model::{Sample, Series};
use crate::varint::{put, put_signed, Reader};

/// First bytes of a stored series.
const MAGIC: &[u8; 4] = b"ZLPF";
/// Version of the format this code writes and reads.
const VERSION: u8 = 2;
/// The oldest version still read: its windows carry no hitch count (they read as zero).
const VERSION_NO_HITCHES: u8 = 1;
/// Bytes before the zlib stream: signature, version, expanded length, CRC-32 of the expanded bytes.
const HEADER_LEN: usize = 13;
/// Scalar fields of a sample.
const SCALARS: usize = 12;
/// Bit of the mask for the frame window (after the scalars and the two lists).
const BIT_FRAMES: u32 = 14;
/// Most entries a list field (one per core) may have; a real device has a dozen at most.
const MAX_LIST: usize = 256;

/// The last value of each field, which the next sample is coded against.
#[derive(Default)]
struct Previous {
    /// Time of the previous sample.
    t_ms: u32,
    /// Last present value of each scalar.
    scalars: [i64; SCALARS],
    /// Last present list of each list field.
    lists: [Vec<u32>; 2],
}

/// The scalar fields of a sample, in storage order.
fn scalars_of(s: &Sample) -> [Option<i32>; SCALARS] {
    [
        s.battery_ma,
        s.battery_mv,
        s.temp_battery_dc,
        s.ram_used_mb,
        s.ram_total_mb,
        s.cpu_load_pm,
        s.gpu_load_pm,
        s.gpu_freq_mhz,
        s.temp_cpu_dc,
        s.temp_gpu_dc,
        s.temp_skin_dc,
        s.thermal_headroom_milli,
    ]
}

/// Puts the scalars back in a sample.
fn set_scalars(s: &mut Sample, v: [Option<i32>; SCALARS]) {
    s.battery_ma = v[0];
    s.battery_mv = v[1];
    s.temp_battery_dc = v[2];
    s.ram_used_mb = v[3];
    s.ram_total_mb = v[4];
    s.cpu_load_pm = v[5];
    s.gpu_load_pm = v[6];
    s.gpu_freq_mhz = v[7];
    s.temp_cpu_dc = v[8];
    s.temp_gpu_dc = v[9];
    s.temp_skin_dc = v[10];
    s.thermal_headroom_milli = v[11];
}

/// Writes one sample.
fn put_sample(out: &mut Vec<u8>, s: &Sample, prev: &mut Previous) -> Result<(), PerfError> {
    let step = s
        .t_ms
        .checked_sub(prev.t_ms)
        .ok_or(PerfError::BlobCorrupt)?;
    prev.t_ms = s.t_ms;
    put(out, u64::from(step));
    let scalars = scalars_of(s);
    let lists = [&s.cpu_freq_mhz, &s.cpu_core_load_pm];
    let mut mask = 0u32;
    for (bit, v) in scalars.iter().enumerate() {
        mask |= u32::from(v.is_some()) << bit;
    }
    mask |= u32::from(lists[0].is_some()) << SCALARS;
    mask |= u32::from(lists[1].is_some()) << (SCALARS + 1);
    mask |= u32::from(s.frames.is_some()) << BIT_FRAMES;
    put(out, u64::from(mask));
    for (i, v) in scalars.iter().enumerate() {
        if let Some(v) = v {
            put_signed(out, i64::from(*v) - prev.scalars[i]);
            prev.scalars[i] = i64::from(*v);
        }
    }
    for (i, list) in lists.iter().enumerate() {
        if let Some(list) = list {
            put_list(out, list, &mut prev.lists[i]);
        }
    }
    if let Some(w) = s.frames {
        put(out, u64::from(w.frames));
        put(out, w.sum_us);
        put(out, u64::from(w.max_us));
        put(out, u64::from(w.low1_us));
        put(out, u64::from(w.hitches));
    }
    Ok(())
}

/// Writes a list, each entry against the entry at its place in the previous list.
fn put_list(out: &mut Vec<u8>, list: &[u32], prev: &mut Vec<u32>) {
    put(out, list.len() as u64);
    for (i, &v) in list.iter().enumerate() {
        let before = prev.get(i).copied().unwrap_or(0);
        put_signed(out, i64::from(v) - i64::from(before));
    }
    *prev = list.to_vec();
}

/// Reads a list written by [`put_list`].
fn get_list(r: &mut Reader<'_>, prev: &mut Vec<u32>) -> Result<Vec<u32>, PerfError> {
    let len = usize::try_from(r.get()?).map_err(|_| PerfError::BlobCorrupt)?;
    if len > MAX_LIST || len > r.remaining() {
        return Err(PerfError::BlobCorrupt);
    }
    let mut list = Vec::with_capacity(len);
    for i in 0..len {
        let before = i64::from(prev.get(i).copied().unwrap_or(0));
        let value = before + r.get_signed()?;
        list.push(u32::try_from(value).map_err(|_| PerfError::BlobCorrupt)?);
    }
    *prev = list.clone();
    Ok(list)
}

/// Reads one sample.
fn get_sample(r: &mut Reader<'_>, prev: &mut Previous, version: u8) -> Result<Sample, PerfError> {
    let step = r.get_u32()?;
    prev.t_ms = prev.t_ms.checked_add(step).ok_or(PerfError::BlobCorrupt)?;
    let mask = r.get_u32()?;
    if mask >> (BIT_FRAMES + 1) != 0 {
        return Err(PerfError::BlobCorrupt);
    }
    let mut sample = Sample::at(prev.t_ms);
    let mut scalars = [None; SCALARS];
    for (i, slot) in scalars.iter_mut().enumerate() {
        if mask >> i & 1 == 1 {
            prev.scalars[i] += r.get_signed()?;
            *slot = Some(i32::try_from(prev.scalars[i]).map_err(|_| PerfError::BlobCorrupt)?);
        }
    }
    set_scalars(&mut sample, scalars);
    if mask >> SCALARS & 1 == 1 {
        sample.cpu_freq_mhz = Some(get_list(r, &mut prev.lists[0])?);
    }
    if mask >> (SCALARS + 1) & 1 == 1 {
        sample.cpu_core_load_pm = Some(get_list(r, &mut prev.lists[1])?);
    }
    if mask >> BIT_FRAMES & 1 == 1 {
        sample.frames = Some(FrameWindow {
            frames: r.get_u32()?,
            sum_us: r.get()?,
            max_us: r.get_u32()?,
            low1_us: r.get_u32()?,
            hitches: if version >= VERSION { r.get_u32()? } else { 0 },
        });
    }
    Ok(sample)
}

/// CRC-32 of `bytes`. The zlib trailer has only an Adler-32, which a few related changes to the
/// expanded bytes can leave unchanged; the CRC closes that gap.
fn crc_of(bytes: &[u8]) -> u32 {
    let mut crc = Crc::new();
    crc.update(bytes);
    crc.sum()
}

/// The bytes before compression.
fn raw_of(series: &Series) -> Result<Vec<u8>, PerfError> {
    let mut raw = Vec::new();
    put(&mut raw, u64::from(series.lost_gaps));
    put(&mut raw, u64::from(series.ignored_frames));
    put(&mut raw, series.samples.len() as u64);
    let mut prev = Previous::default();
    for sample in &series.samples {
        put_sample(&mut raw, sample, &mut prev)?;
    }
    let bins: Vec<(u32, u64)> = series.histogram.bins().collect();
    put(&mut raw, bins.len() as u64);
    let mut last = 0u32;
    for (time, count) in bins {
        put(&mut raw, u64::from(time - last));
        put(&mut raw, count);
        last = time;
    }
    Ok(raw)
}

/// Stores a series. `blob_too_large` when it needs more than the ceilings allow, and
/// `blob_corrupt` for a series whose samples are not in time order.
pub fn encode(series: &Series) -> Result<Vec<u8>, PerfError> {
    let raw = raw_of(series)?;
    if raw.len() > cfg::MAX_DECODED_BYTES {
        return Err(PerfError::BlobTooLarge);
    }
    let mut blob = Vec::with_capacity(raw.len() / 4 + HEADER_LEN);
    blob.extend_from_slice(MAGIC);
    blob.push(VERSION);
    blob.extend_from_slice(&(raw.len() as u32).to_le_bytes());
    blob.extend_from_slice(&crc_of(&raw).to_le_bytes());
    let mut zlib = ZlibEncoder::new(blob, Compression::default());
    zlib.write_all(&raw).map_err(|_| PerfError::BlobCorrupt)?;
    let blob = zlib.finish().map_err(|_| PerfError::BlobCorrupt)?;
    if blob.len() > cfg::MAX_BLOB_BYTES {
        return Err(PerfError::BlobTooLarge);
    }
    Ok(blob)
}

/// The expanded bytes of a blob, checked against the length it declares.
fn expand(blob: &[u8]) -> Result<(u8, Vec<u8>), PerfError> {
    if blob.len() > cfg::MAX_BLOB_BYTES {
        return Err(PerfError::BlobTooLarge);
    }
    if blob.len() < HEADER_LEN {
        let known = blob.len().min(MAGIC.len());
        return Err(if blob[..known] == MAGIC[..known] {
            PerfError::BlobTruncated
        } else {
            PerfError::BlobCorrupt
        });
    }
    if &blob[..4] != MAGIC {
        return Err(PerfError::BlobCorrupt);
    }
    if blob[4] > VERSION {
        return Err(PerfError::BlobVersion);
    }
    if blob[4] < VERSION_NO_HITCHES {
        return Err(PerfError::BlobCorrupt);
    }
    let declared = u32::from_le_bytes([blob[5], blob[6], blob[7], blob[8]]) as usize;
    if declared > cfg::MAX_DECODED_BYTES {
        return Err(PerfError::BlobTooLarge);
    }
    let mut raw = Vec::with_capacity(declared);
    let mut zlib = ZlibDecoder::new(&blob[HEADER_LEN..]).take(declared as u64 + 1);
    zlib.read_to_end(&mut raw).map_err(|e| {
        if e.kind() == std::io::ErrorKind::UnexpectedEof {
            PerfError::BlobTruncated
        } else {
            PerfError::BlobCorrupt
        }
    })?;
    let crc = u32::from_le_bytes([blob[9], blob[10], blob[11], blob[12]]);
    if raw.len() != declared || crc_of(&raw) != crc {
        return Err(PerfError::BlobCorrupt);
    }
    Ok((blob[4], raw))
}

/// Reads the histogram that closes the blob.
fn get_histogram(r: &mut Reader<'_>) -> Result<FrameHistogram, PerfError> {
    let bins = usize::try_from(r.get()?).map_err(|_| PerfError::BlobCorrupt)?;
    if bins > r.remaining() / 2 {
        return Err(PerfError::BlobCorrupt);
    }
    let mut histogram = FrameHistogram::default();
    let mut time = 0u32;
    for index in 0..bins {
        let step = r.get_u32()?;
        if step == 0 && index > 0 {
            return Err(PerfError::BlobCorrupt);
        }
        time = time.checked_add(step).ok_or(PerfError::BlobCorrupt)?;
        histogram.add_many(time, r.get()?);
    }
    Ok(histogram)
}

/// Reads a stored series. The errors are `blob_truncated`, `blob_corrupt`, `blob_version` and
/// `blob_too_large`.
pub fn decode(blob: &[u8]) -> Result<Series, PerfError> {
    let (version, raw) = expand(blob)?;
    let mut r = Reader::new(&raw);
    let lost_gaps = r.get_u32()?;
    let ignored_frames = r.get_u32()?;
    let count = usize::try_from(r.get()?).map_err(|_| PerfError::BlobCorrupt)?;
    if count > cfg::MAX_SAMPLES_PER_RUN || count > r.remaining() {
        return Err(PerfError::BlobCorrupt);
    }
    let mut prev = Previous::default();
    let mut samples = Vec::with_capacity(count);
    for _ in 0..count {
        samples.push(get_sample(&mut r, &mut prev, version)?);
    }
    let histogram = get_histogram(&mut r)?;
    if r.remaining() != 0 {
        return Err(PerfError::BlobCorrupt);
    }
    let hitches = samples
        .iter()
        .filter_map(|s| s.frames)
        .fold(0u32, |sum, w| sum.saturating_add(w.hitches));
    Ok(Series {
        samples,
        histogram,
        lost_gaps,
        ignored_frames,
        hitches,
    })
}
