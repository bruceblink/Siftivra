//! Collect a bounded software timing sample for virtual Feed geometry.
//!
//! This probe measures framework-independent state and geometry operations. It
//! does not start a Rune window, draw a frame, or access the network. The JSON
//! output is raw evidence for software preparation only; it cannot establish
//! the release `input -> present` or frame-drop requirements.

use std::hint::black_box;
use std::time::Instant;

use siftivra_core::virtual_feed::VirtualFeedWindow;

const ROW_HEIGHT: f64 = 72.0;
const VIEWPORT_HEIGHT: f64 = 640.0;
const OVERSCAN_ROWS: usize = 2;
const WARMUP_COUNT: usize = 20;
const SAMPLE_COUNT: usize = 128;
const BATCH_SIZE: usize = 256;
const ROW_COUNTS: [usize; 2] = [3_000, 10_000];

#[derive(Clone, Copy)]
enum Operation {
    VisibleRange,
    AnchorRestore,
    SnapshotTransitions,
}

impl Operation {
    const ALL: [Self; 3] = [
        Self::VisibleRange,
        Self::AnchorRestore,
        Self::SnapshotTransitions,
    ];

    const fn name(self) -> &'static str {
        match self {
            Self::VisibleRange => "visible_range",
            Self::AnchorRestore => "anchor_restore",
            Self::SnapshotTransitions => "snapshot_transitions",
        }
    }
}

struct Metric {
    operation: Operation,
    rows: usize,
    samples_ns: Vec<u128>,
    batch_samples_ns: Vec<u128>,
    checksum: u64,
}

impl Metric {
    fn p50_ns(&self) -> u128 {
        percentile(&self.samples_ns, 50)
    }

    fn p95_ns(&self) -> u128 {
        percentile(&self.samples_ns, 95)
    }

    fn p99_ns(&self) -> u128 {
        percentile(&self.samples_ns, 99)
    }

    fn max_ns(&self) -> u128 {
        self.samples_ns.iter().copied().max().unwrap_or(0)
    }
}

fn main() {
    let metrics = ROW_COUNTS
        .into_iter()
        .flat_map(|rows| {
            Operation::ALL
                .into_iter()
                .map(move |operation| measure(rows, operation))
        })
        .collect::<Vec<_>>();
    print_json(&metrics);
}

fn measure(rows: usize, operation: Operation) -> Metric {
    for sample in 0..WARMUP_COUNT {
        black_box(run_batch(rows, operation, sample));
    }

    let mut samples_ns = Vec::with_capacity(SAMPLE_COUNT);
    let mut batch_samples_ns = Vec::with_capacity(SAMPLE_COUNT);
    let mut checksum = 0_u64;
    for sample in 0..SAMPLE_COUNT {
        let started = Instant::now();
        let result = black_box(run_batch(rows, operation, sample));
        let elapsed = started.elapsed().as_nanos();
        batch_samples_ns.push(elapsed);
        samples_ns.push(elapsed.div_ceil(BATCH_SIZE as u128));
        checksum = checksum.rotate_left(7) ^ result;
    }

    Metric {
        operation,
        rows,
        samples_ns,
        batch_samples_ns,
        checksum,
    }
}

fn run_batch(rows: usize, operation: Operation, sample: usize) -> u64 {
    let mut checksum = 0_u64;
    for repetition in 0..BATCH_SIZE {
        let operation_sample = sample.wrapping_mul(BATCH_SIZE).wrapping_add(repetition);
        checksum =
            checksum.rotate_left(7) ^ black_box(run_operation(rows, operation, operation_sample));
    }
    checksum
}

fn run_operation(rows: usize, operation: Operation, sample: usize) -> u64 {
    let content_height = rows as f64 * ROW_HEIGHT;
    let offset = ((sample as f64 * ROW_HEIGHT * 37.0) % content_height.max(1.0)).max(0.0);
    let window = VirtualFeedWindow::new(rows, ROW_HEIGHT, VIEWPORT_HEIGHT, offset, OVERSCAN_ROWS)
        .expect("probe dimensions are valid");

    match operation {
        Operation::VisibleRange => {
            let range = window.visible_range();
            (range.start as u64).wrapping_shl(32) ^ range.end as u64
        }
        Operation::AnchorRestore => {
            let anchor = window.anchor().expect("non-empty probe snapshot");
            window.restore_anchor(anchor).to_bits()
        }
        Operation::SnapshotTransitions => {
            let anchor = window.anchor().expect("non-empty probe snapshot");
            let inserted = VirtualFeedWindow::new(
                rows.saturating_add(1),
                ROW_HEIGHT,
                VIEWPORT_HEIGHT,
                0.0,
                OVERSCAN_ROWS,
            )
            .expect("inserted probe snapshot is valid");
            let filtered = VirtualFeedWindow::new(
                (rows / 3).max(1),
                ROW_HEIGHT,
                VIEWPORT_HEIGHT,
                0.0,
                OVERSCAN_ROWS,
            )
            .expect("filtered probe snapshot is valid");
            let deleted = VirtualFeedWindow::new(
                0,
                ROW_HEIGHT,
                VIEWPORT_HEIGHT,
                filtered.restore_anchor(anchor),
                OVERSCAN_ROWS,
            )
            .expect("empty probe snapshot is valid");
            let inserted_range = inserted.visible_range();
            let filtered_offset = filtered.restore_anchor(anchor).to_bits();
            inserted_range.end as u64 ^ filtered_offset ^ deleted.visible_range().len() as u64
        }
    }
}

fn percentile(samples: &[u128], percentile: usize) -> u128 {
    assert!(!samples.is_empty(), "probe requires at least one sample");
    assert!(percentile <= 100, "percentile must be within 0..=100");
    let mut sorted = samples.to_vec();
    sorted.sort_unstable();
    let index = ((sorted.len() - 1) * percentile).div_ceil(100);
    sorted[index]
}

fn print_json(metrics: &[Metric]) {
    let profile = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    println!(
        "{{\"schema_version\":1,\"scope\":\"software_state_geometry_only\",\"profile\":\"{profile}\",\"unit\":\"nanoseconds_per_operation\",\"warmup_count\":{WARMUP_COUNT},\"sample_count\":{SAMPLE_COUNT},\"batch_size\":{BATCH_SIZE},\"rows\":[3000,10000],\"metrics\":["
    );
    for (index, metric) in metrics.iter().enumerate() {
        if index > 0 {
            print!(",");
        }
        print!(
            "{{\"operation\":\"{}\",\"rows\":{},\"p50_ns\":{},\"p95_ns\":{},\"p99_ns\":{},\"max_ns\":{},\"checksum\":{},\"samples_ns\":[",
            metric.operation.name(),
            metric.rows,
            metric.p50_ns(),
            metric.p95_ns(),
            metric.p99_ns(),
            metric.max_ns(),
            metric.checksum,
        );
        for (sample_index, sample) in metric.samples_ns.iter().enumerate() {
            if sample_index > 0 {
                print!(",");
            }
            print!("{sample}");
        }
        print!("],\"batch_samples_ns\":[");
        for (sample_index, sample) in metric.batch_samples_ns.iter().enumerate() {
            if sample_index > 0 {
                print!(",");
            }
            print!("{sample}");
        }
        print!("]}}");
    }
    println!("]}}");
}

#[cfg(test)]
mod tests {
    use super::{Operation, ROW_COUNTS, SAMPLE_COUNT, percentile};

    #[test]
    fn operation_inventory_and_sample_shape_are_fixed() {
        assert_eq!(Operation::ALL.len(), 3);
        assert_eq!(ROW_COUNTS, [3_000, 10_000]);
        assert_eq!(SAMPLE_COUNT, 128);
    }

    #[test]
    fn percentile_uses_nearest_upper_rank() {
        assert_eq!(percentile(&[9, 1, 5, 3], 50), 5);
        assert_eq!(percentile(&[9, 1, 5, 3], 95), 9);
        assert_eq!(percentile(&[9, 1, 5, 3], 99), 9);
    }
}
