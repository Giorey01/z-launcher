//! Integers of variable length: LEB128 for unsigned values and zigzag for signed ones.

use crate::error::PerfError;

/// Appends `value` as LEB128.
pub fn put(out: &mut Vec<u8>, mut value: u64) {
    loop {
        let byte = (value & 0x7f) as u8;
        value >>= 7;
        if value == 0 {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

/// Appends a signed value, small magnitudes in few bytes.
pub fn put_signed(out: &mut Vec<u8>, value: i64) {
    put(out, ((value << 1) ^ (value >> 63)) as u64);
}

/// A reader over a decoded buffer. Any shortage or overflow is `blob_corrupt`: the buffer passed
/// its checksum, so a bad one was written wrong.
pub struct Reader<'a> {
    /// The bytes.
    buf: &'a [u8],
    /// The next byte to read.
    pos: usize,
}

impl<'a> Reader<'a> {
    /// Starts at the beginning of `buf`.
    pub fn new(buf: &'a [u8]) -> Reader<'a> {
        Reader { buf, pos: 0 }
    }

    /// Bytes not read yet.
    pub fn remaining(&self) -> usize {
        self.buf.len() - self.pos
    }

    /// The next unsigned value.
    pub fn get(&mut self) -> Result<u64, PerfError> {
        let mut value = 0u64;
        for shift in (0..70).step_by(7) {
            let byte = *self.buf.get(self.pos).ok_or(PerfError::BlobCorrupt)?;
            self.pos += 1;
            if shift == 63 && byte > 1 {
                return Err(PerfError::BlobCorrupt);
            }
            value |= u64::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return Ok(value);
            }
        }
        Err(PerfError::BlobCorrupt)
    }

    /// The next signed value.
    pub fn get_signed(&mut self) -> Result<i64, PerfError> {
        let raw = self.get()?;
        Ok(((raw >> 1) as i64) ^ -((raw & 1) as i64))
    }

    /// The next unsigned value as a `u32`.
    pub fn get_u32(&mut self) -> Result<u32, PerfError> {
        u32::try_from(self.get()?).map_err(|_| PerfError::BlobCorrupt)
    }
}
