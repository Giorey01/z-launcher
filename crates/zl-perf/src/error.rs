//! The failures of the crate: stable codes, never sentences.

/// What can go wrong reading a text of the system or a stored series.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PerfError {
    /// The `--latency` text has no content at all.
    #[error("latency_empty")]
    LatencyEmpty,
    /// The `--latency` text is not the format: no refresh period, a row that is not three numbers,
    /// more rows than the compositor keeps.
    #[error("latency_invalid")]
    LatencyInvalid,
    /// No layer of the layer list belongs to the package.
    #[error("layer_not_found")]
    LayerNotFound,
    /// `/proc/stat` has no aggregate `cpu` line or it has too few columns.
    #[error("proc_stat_invalid")]
    ProcStatInvalid,
    /// `/proc/meminfo` has no `MemTotal`.
    #[error("meminfo_invalid")]
    MeminfoInvalid,
    /// A single value (a frequency, a load, a temperature) is not a number the file can hold.
    #[error("value_invalid")]
    ValueInvalid,
    /// The stored series ends before it should.
    #[error("blob_truncated")]
    BlobTruncated,
    /// The stored series is damaged: wrong signature, failed checksum, impossible content.
    #[error("blob_corrupt")]
    BlobCorrupt,
    /// The stored series was written by a newer version of the format.
    #[error("blob_version")]
    BlobVersion,
    /// The series is bigger than the ceiling, stored or once expanded.
    #[error("blob_too_large")]
    BlobTooLarge,
    /// The recording reached its longest duration or its most samples.
    #[error("run_full")]
    RunFull,
}

impl PerfError {
    /// The stable code of the failure (also its text).
    pub fn code(self) -> &'static str {
        match self {
            PerfError::LatencyEmpty => "latency_empty",
            PerfError::LatencyInvalid => "latency_invalid",
            PerfError::LayerNotFound => "layer_not_found",
            PerfError::ProcStatInvalid => "proc_stat_invalid",
            PerfError::MeminfoInvalid => "meminfo_invalid",
            PerfError::ValueInvalid => "value_invalid",
            PerfError::BlobTruncated => "blob_truncated",
            PerfError::BlobCorrupt => "blob_corrupt",
            PerfError::BlobVersion => "blob_version",
            PerfError::BlobTooLarge => "blob_too_large",
            PerfError::RunFull => "run_full",
        }
    }
}
