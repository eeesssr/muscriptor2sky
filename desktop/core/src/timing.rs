//! Timing utilities used by the converter and both language bindings.
use super::{gap, round};
use anyhow::{Result, ensure};
use std::collections::BTreeMap;

/// Musical BPM before grid quantization, independent of the SkyStudio clock.
#[derive(Debug, Default, serde::Serialize)]
pub struct TempoSummary {
    pub initial: f64,
    pub min: f64,
    pub max: f64,
    pub forced: bool,
}

pub struct TempoMap {
    pub segments: Vec<(i64, i128, i64)>,
    ppq: i64,
}
impl TempoMap {
    pub fn new(ppq: i64, events: &[(i64, i64)]) -> Result<Self> {
        ensure!((1..=32767).contains(&ppq), "PPQ 应为 1 至 32767");
        let mut changes = BTreeMap::from([(0, 500000)]);
        changes.extend(events.iter().copied());
        let (mut prev, mut speed, mut elapsed) = (0, 0, 0i128);
        let mut segments = vec![];
        for (tick, us) in changes {
            ensure!(
                tick >= 0 && (1..=0xffffff).contains(&us),
                "无效的 MIDI 速度事件"
            );
            if speed == us {
                continue;
            }
            elapsed += (tick - prev) as i128 * speed as i128;
            segments.push((tick, elapsed, us));
            prev = tick;
            speed = us;
        }
        Ok(Self { segments, ppq })
    }
    pub fn segment(&self, tick: f64) -> usize {
        self.segments
            .partition_point(|v| v.0 as f64 <= tick)
            .saturating_sub(1)
    }
    pub fn to_ms(&self, tick: f64) -> f64 {
        let (start, elapsed, us) = self.segments[self.segment(tick)];
        (elapsed as f64 + (tick - start as f64) * us as f64) / self.ppq as f64 / 1000.
    }

    pub(crate) fn summary(&self, forced: Option<f64>, last_onset: i64) -> TempoSummary {
        let initial = forced.unwrap_or(60_000_000. / self.segments[0].2 as f64);
        let mut result = TempoSummary {
            initial,
            min: initial,
            max: initial,
            forced: forced.is_some(),
        };
        if forced.is_none() {
            for &(tick, _, us) in &self.segments[1..] {
                if tick > last_onset {
                    break;
                }
                let bpm = 60_000_000. / us as f64;
                result.min = result.min.min(bpm);
                result.max = result.max.max(bpm);
            }
        }
        result
    }
}

pub fn compatible(times: &[i64], bpm: f64) -> bool {
    if !bpm.is_finite() || bpm <= 0. || times.is_empty() || times[0] < 0 {
        return false;
    }
    let cell = 60000. / bpm;
    let divisor = gap(times);
    cell.is_finite()
        && cell >= 2.
        && (cell - cell.round()).abs() <= 1e-6
        && (divisor == 0 || round(cell) == divisor)
}

pub fn beat_unit_ms(bpm: f64) -> i64 {
    if bpm > 0. {
        round(60000. / bpm).max(1)
    } else {
        500
    }
}

pub fn grid_safe_bpm(bpm: f64, tolerance: f64) -> f64 {
    if bpm <= 0. {
        return 120.;
    }
    let cell = 60000. / bpm;
    if (cell - cell.round()).abs() < 1e-6 {
        return bpm;
    }
    let err = |v: f64| (v - bpm).abs() / bpm;
    let best = (30..=400)
        .filter(|b| 60000 % b == 0)
        .map(f64::from)
        .min_by(|a, b| err(*a).total_cmp(&err(*b)))
        .unwrap();
    let nearby = 60000. / beat_unit_ms(bpm) as f64;
    if err(best) <= tolerance {
        best
    } else if err(nearby) <= tolerance {
        nearby
    } else {
        bpm
    }
}
