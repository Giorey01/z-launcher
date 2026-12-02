//! RAM from `/proc/meminfo` (`docs/spec/perf.md` §2): used is the total minus what is available.

use crate::error::PerfError;

/// Memory of the device, in kilobytes as the file gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Memory {
    /// `MemTotal`.
    pub total_kb: u64,
    /// `MemAvailable`; on old kernels without it, free plus buffers plus cached.
    pub available_kb: u64,
}

impl Memory {
    /// RAM in use, megabytes.
    pub fn used_mb(&self) -> u32 {
        let used = self.total_kb.saturating_sub(self.available_kb);
        u32::try_from(used / 1024).unwrap_or(u32::MAX)
    }

    /// Total RAM, megabytes.
    pub fn total_mb(&self) -> u32 {
        u32::try_from(self.total_kb / 1024).unwrap_or(u32::MAX)
    }
}

/// The kilobytes of a `Name:  123 kB` line when it is the line of `name`.
fn field(line: &str, name: &str) -> Option<u64> {
    let rest = line.strip_prefix(name)?.strip_prefix(':')?;
    rest.split_whitespace().next()?.parse().ok()
}

/// Parses the text of `/proc/meminfo`. Without `MemTotal` it is `meminfo_invalid`.
pub fn parse_meminfo(text: &str) -> Result<Memory, PerfError> {
    let (mut total, mut available) = (None, None);
    let (mut free, mut buffers, mut cached) = (0u64, 0u64, 0u64);
    for line in text.lines() {
        total = total.or_else(|| field(line, "MemTotal"));
        available = available.or_else(|| field(line, "MemAvailable"));
        free = field(line, "MemFree").unwrap_or(free);
        buffers = field(line, "Buffers").unwrap_or(buffers);
        cached = field(line, "Cached").unwrap_or(cached);
    }
    let total_kb = total.filter(|&t| t > 0).ok_or(PerfError::MeminfoInvalid)?;
    Ok(Memory {
        total_kb,
        available_kb: available.unwrap_or(free + buffers + cached).min(total_kb),
    })
}
