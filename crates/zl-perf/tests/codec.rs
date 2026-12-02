//! The stored form of a series: round trip, damaged blobs and the size ceilings.

mod common;

use std::io::Write;

use common::Res;
use flate2::write::ZlibEncoder;
use flate2::Compression;
use zl_config::perf as cfg;
use zl_perf::{decode, encode, FrameTimes, PerfError, Sample, Series};

/// A small deterministic noise source, so the tests need no random crate.
struct Noise(u64);

impl Noise {
    /// The next number in `0..n`.
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) % n
    }
}

/// A sample with every value present, moving the way a game on a handheld does.
fn full_sample(i: u32, interval: u32, noise: &mut Noise) -> Sample {
    let mut s = Sample::at(i * interval);
    let wobble = |noise: &mut Noise, n: u64| noise.below(n) as i32;
    s.battery_ma = Some(-1800 - wobble(noise, 400));
    s.battery_mv = Some(3900 + wobble(noise, 60));
    s.temp_battery_dc = Some(340 + (i / 600) as i32 + wobble(noise, 3));
    s.ram_used_mb = Some(6800 + wobble(noise, 80));
    s.ram_total_mb = Some(11500);
    s.cpu_load_pm = Some(300 + wobble(noise, 400));
    s.gpu_load_pm = Some(500 + wobble(noise, 450));
    s.gpu_freq_mhz = Some(if noise.below(10) == 0 { 540 } else { 680 });
    s.temp_cpu_dc = Some(450 + (i / 300) as i32 + wobble(noise, 5));
    s.temp_gpu_dc = Some(440 + (i / 300) as i32 + wobble(noise, 5));
    s.temp_skin_dc = Some(380 + (i / 900) as i32);
    s.thermal_headroom_milli = Some(600 + wobble(noise, 200));
    s.cpu_freq_mhz = Some(
        (0..8)
            .map(|c| 1800 + 100 * (noise.below(8) as u32) + c)
            .collect(),
    );
    s.cpu_core_load_pm = Some((0..8).map(|_| noise.below(1000) as u32).collect());
    let frames = (interval as u64 * 60 / 1000) as usize;
    let times = (0..frames)
        .map(|_| 15_500 + noise.below(2500) as u32)
        .collect();
    s.frames = FrameTimes(times).window(cfg::LOW_1_PERMILLE);
    s
}

/// A recording of `samples` samples `interval` ms apart, histogram included.
fn recording(samples: u32, interval: u32) -> Series {
    let mut noise = Noise(42);
    let mut series = Series::default();
    for i in 0..samples {
        let mut s = full_sample(i, interval, &mut noise);
        if let (0, Some(w)) = (i % 7, s.frames.as_mut()) {
            w.hitches = 2;
            series.hitches += 2;
        }
        let frames = (interval as u64 * 60 / 1000) as usize;
        for _ in 0..frames {
            series.histogram.add(15_500 + noise.below(2500) as u32);
        }
        series.samples.push(s);
    }
    series.lost_gaps = 3;
    series.ignored_frames = 7;
    series
}

#[test]
fn a_series_survives_the_round_trip() -> Res {
    let mut series = recording(200, 1000);
    // Values come and go: absent ones stay absent, not zero.
    series.samples[10].battery_ma = None;
    series.samples[11].cpu_freq_mhz = None;
    series.samples[12].frames = None;
    series.samples[13] = Sample::at(series.samples[13].t_ms);
    let blob = encode(&series)?;
    assert_eq!(decode(&blob)?, series);
    Ok(())
}

#[test]
fn an_empty_series_and_extreme_values_round_trip() -> Res {
    let empty = Series::default();
    assert_eq!(decode(&encode(&empty)?)?, empty);
    let mut s = Sample::at(u32::MAX);
    s.battery_ma = Some(i32::MIN);
    s.battery_mv = Some(i32::MAX);
    s.cpu_freq_mhz = Some(vec![u32::MAX, 0]);
    let extreme = Series {
        samples: vec![Sample::at(0), s],
        ..Series::default()
    };
    assert_eq!(decode(&encode(&extreme)?)?, extreme);
    Ok(())
}

#[test]
fn samples_out_of_time_order_are_refused_on_write() {
    let series = Series {
        samples: vec![Sample::at(2000), Sample::at(1000)],
        ..Series::default()
    };
    assert_eq!(encode(&series), Err(PerfError::BlobCorrupt));
}

#[test]
fn a_two_hour_recording_is_far_below_the_ceiling() -> Res {
    // 2 h at the fastest interval, every value present, 60 fps.
    let series = recording(14_400, 500);
    let blob = encode(&series)?;
    assert!(
        blob.len() < cfg::MAX_BLOB_BYTES / 2,
        "{} bytes for 2 h",
        blob.len()
    );
    assert_eq!(decode(&blob)?, series);
    // The same run at the default interval is smaller still.
    let slow = encode(&recording(7_200, 1000))?;
    assert!(slow.len() < blob.len());
    Ok(())
}

#[test]
fn the_longest_recording_fits_the_ceiling() -> Res {
    let series = recording(cfg::MAX_SAMPLES_PER_RUN as u32, 480);
    let blob = encode(&series)?;
    assert!(blob.len() <= cfg::MAX_BLOB_BYTES, "{} bytes", blob.len());
    Ok(())
}

#[test]
fn a_series_that_cannot_fit_is_refused_on_write() {
    // 200 values of noise in every sample: a device nobody has, and more than the ceiling.
    let mut noise = Noise(9);
    let samples = (0..20_000u32)
        .map(|i| {
            let mut s = Sample::at(i * 500);
            s.cpu_core_load_pm = Some((0..200).map(|_| noise.below(1_000_000) as u32).collect());
            s
        })
        .collect();
    let series = Series {
        samples,
        ..Series::default()
    };
    assert_eq!(encode(&series), Err(PerfError::BlobTooLarge));
}

#[test]
fn a_truncated_blob_is_an_error_at_every_length() -> Res {
    let blob = encode(&recording(60, 1000))?;
    for len in 0..blob.len() {
        let code = decode(&blob[..len]).err();
        assert!(
            matches!(
                code,
                Some(PerfError::BlobTruncated | PerfError::BlobCorrupt)
            ),
            "length {len}: {code:?}"
        );
    }
    // Cut inside the header or the stream is "truncated", not "corrupt".
    assert_eq!(decode(&blob[..3]), Err(PerfError::BlobTruncated));
    assert_eq!(
        decode(&blob[..blob.len() - 2]),
        Err(PerfError::BlobTruncated)
    );
    assert_eq!(decode(&[]), Err(PerfError::BlobTruncated));
    Ok(())
}

#[test]
fn a_tampered_blob_never_decodes_to_something_else() -> Res {
    let series = recording(60, 1000);
    let blob = encode(&series)?;
    let mut errors = 0usize;
    for at in 0..blob.len() {
        let mut bad = blob.clone();
        bad[at] ^= 0x5a;
        match decode(&bad) {
            Err(_) => errors += 1,
            Ok(other) => assert_eq!(other, series, "byte {at} changed the data silently"),
        }
    }
    assert!(
        errors * 100 >= blob.len() * 98,
        "{errors} of {}",
        blob.len()
    );
    Ok(())
}

#[test]
fn another_signature_or_a_newer_version_is_told_apart() -> Res {
    let blob = encode(&recording(5, 1000))?;
    let mut other = blob.clone();
    other[0] = b'X';
    assert_eq!(decode(&other), Err(PerfError::BlobCorrupt));
    let mut newer = blob.clone();
    newer[4] = 3;
    assert_eq!(decode(&newer), Err(PerfError::BlobVersion));
    let mut zero = blob;
    zero[4] = 0;
    assert_eq!(decode(&zero), Err(PerfError::BlobCorrupt));
    Ok(())
}

#[test]
fn a_blob_over_the_ceiling_or_that_expands_past_it_is_refused() -> Res {
    assert_eq!(
        decode(&vec![0; cfg::MAX_BLOB_BYTES + 1]),
        Err(PerfError::BlobTooLarge)
    );
    // A header that promises more than the ceiling allows.
    let mut lie = b"ZLPF\x01".to_vec();
    lie.extend_from_slice(&((cfg::MAX_DECODED_BYTES as u32) + 1).to_le_bytes());
    lie.extend_from_slice(&[0; 4]);
    lie.extend_from_slice(&[0x78, 0x9c]);
    assert_eq!(decode(&lie), Err(PerfError::BlobTooLarge));
    // A stream that expands far past what its header says is cut and refused, not expanded.
    let mut zlib = ZlibEncoder::new(Vec::new(), Compression::best());
    zlib.write_all(&vec![0u8; 64 * 1024 * 1024])?;
    let bomb_body = zlib.finish()?;
    assert!(bomb_body.len() < cfg::MAX_BLOB_BYTES);
    let mut bomb = b"ZLPF\x01".to_vec();
    bomb.extend_from_slice(&16u32.to_le_bytes());
    bomb.extend_from_slice(&[0; 4]);
    bomb.extend_from_slice(&bomb_body);
    assert_eq!(decode(&bomb), Err(PerfError::BlobCorrupt));
    Ok(())
}

#[test]
fn a_valid_stream_with_impossible_content_is_corrupt() -> Res {
    // A well-formed zlib stream (so the checksum passes) whose bytes are not a series.
    for raw in [
        vec![0u8; 3],
        vec![0, 0, 5],
        vec![0, 0, 1, 0, 0xff, 0xff, 0xff, 0xff, 0x0f],
    ] {
        let mut zlib = ZlibEncoder::new(Vec::new(), Compression::default());
        zlib.write_all(&raw)?;
        let body = zlib.finish()?;
        let mut blob = b"ZLPF\x01".to_vec();
        blob.extend_from_slice(&(raw.len() as u32).to_le_bytes());
        let mut crc = flate2::Crc::new();
        crc.update(&raw);
        blob.extend_from_slice(&crc.sum().to_le_bytes());
        blob.extend_from_slice(&body);
        assert_eq!(decode(&blob), Err(PerfError::BlobCorrupt), "{raw:?}");
    }
    Ok(())
}

/// LEB128 of `v`, as the blob writes its counts.
fn leb(mut v: u64) -> Vec<u8> {
    let mut out = Vec::new();
    loop {
        let byte = (v & 0x7f) as u8;
        v >>= 7;
        if v == 0 {
            out.push(byte);
            return out;
        }
        out.push(byte | 0x80);
    }
}

#[test]
fn a_version_1_blob_without_hitch_counts_still_reads_as_zero_hitches() -> Res {
    // lost gaps, ignored frames, one sample; the sample: step, mask with only the frame bit,
    // frames, sum, max, low 1% (no hitch count in version 1); then one histogram bin.
    let mut raw = Vec::new();
    for v in [
        0u64,
        0,
        1,
        0,
        1 << 14,
        10,
        160_000,
        20_000,
        20_000,
        1,
        16_000,
        10,
    ] {
        raw.extend(leb(v));
    }
    let mut crc = flate2::Crc::new();
    crc.update(&raw);
    let mut blob = b"ZLPF\x01".to_vec();
    blob.extend_from_slice(&(raw.len() as u32).to_le_bytes());
    blob.extend_from_slice(&crc.sum().to_le_bytes());
    let mut zlib = ZlibEncoder::new(blob, Compression::default());
    zlib.write_all(&raw)?;
    let series = decode(&zlib.finish()?)?;
    let window = series.samples[0].frames.ok_or("no frames")?;
    assert_eq!(
        (window.frames, window.max_us, window.hitches),
        (10, 20_000, 0)
    );
    assert_eq!(series.hitches, 0);
    assert_eq!(series.histogram.total(), 10);
    Ok(())
}

#[test]
fn the_hitches_of_the_samples_come_back_and_add_up() -> Res {
    let series = recording(30, 1000);
    assert!(series.hitches > 0);
    let back = decode(&encode(&series)?)?;
    let from_samples: u32 = back
        .samples
        .iter()
        .filter_map(|s| s.frames)
        .map(|w| w.hitches)
        .sum();
    assert_eq!(
        (back.hitches, from_samples),
        (series.hitches, series.hitches)
    );
    Ok(())
}
