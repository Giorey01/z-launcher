//! A series reduced to the points of a graph (`docs/spec/perf.md` §5).
//!
//! A graph shows a few hundred columns at most. A longer series is cut into runs of consecutive
//! samples, one point each: the frame rate of a point comes from its summed frames (not the mean
//! of rates), the slowest frame is the largest, every other metric is the mean of the values that
//! exist. A point whose samples all lack a value has none.

use crate::frames::FrameWindow;
use crate::model::{Metric, Sample};

/// One point of a graph.
#[derive(Debug, Clone, PartialEq)]
pub struct GraphPoint {
    /// Time of the first sample of the point, milliseconds.
    pub t_ms: u32,
    /// The value of each metric, in the order of [`Metric::ALL`].
    pub values: Vec<Option<f64>>,
    /// Hitches among the frames of the point (0 when it has none or has no frames).
    pub hitches: u32,
}

/// The value of `metric` over a run of samples.
fn bucket_value(samples: &[Sample], metric: Metric) -> Option<f64> {
    match metric {
        Metric::Fps => samples
            .iter()
            .filter_map(|s| s.frames)
            .reduce(|a, b| a.merged(&b))
            .and_then(|w: FrameWindow| w.fps()),
        Metric::FrameTimeMaxMs => samples
            .iter()
            .filter_map(|s| s.value(metric))
            .reduce(f64::max),
        _ => {
            let values: Vec<f64> = samples.iter().filter_map(|s| s.value(metric)).collect();
            (!values.is_empty()).then(|| values.iter().sum::<f64>() / values.len() as f64)
        }
    }
}

/// `samples` as at most `max_points` points (at least one when there are samples). With
/// `max_points` at or above the number of samples every sample is its own point.
pub fn graph_points(samples: &[Sample], max_points: usize) -> Vec<GraphPoint> {
    if samples.is_empty() {
        return Vec::new();
    }
    let per_point = samples.len().div_ceil(max_points.max(1));
    samples
        .chunks(per_point)
        .map(|chunk| GraphPoint {
            t_ms: chunk[0].t_ms,
            hitches: chunk
                .iter()
                .filter_map(|s| s.frames)
                .fold(0u32, |sum, w| sum.saturating_add(w.hitches)),
            values: Metric::ALL
                .into_iter()
                .map(|m| bucket_value(chunk, m))
                .collect(),
        })
        .collect()
}
