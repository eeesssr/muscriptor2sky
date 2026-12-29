//! Shared time axis for Pillow, Canvas and GDI. MIDI retains musical time.
//! A standalone TXT can only give us playback milliseconds.
use crate::{gap, midi::Midi, round};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Rhythm {
    /// Quarter-note positions in the same order as distinct output onsets.
    pub beats: Vec<f64>,
    pub meters: Vec<(f64, u8, u32)>,
}
impl Rhythm {
    pub(crate) fn from_midi(m: &Midi) -> Result<Self> {
        let mut changes = BTreeMap::new();
        for &(tick, n, d) in &m.meters {
            ensure!(tick >= 0 && n > 0 && d.is_power_of_two(), "MIDI 拍号无效");
            changes.insert(tick, (n, d));
        }
        Ok(Self {
            beats: vec![],
            meters: changes
                .into_iter()
                .map(|(t, (n, d))| (t as f64 / m.ppq as f64, n, d))
                .collect(),
        })
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Axis {
    pub positions: Vec<usize>,
    pub cell_ms: f64,
    pub cells_per_beat: usize,
    /// (first visible column, absolute bar number). Empty for standalone TXT.
    pub bars: Vec<(usize, u64)>,
}

// A fine TXT clock can be the result of fitting a regular pulse to integer
// milliseconds. Infer a pulse only when every onset agrees, including rests.
fn regular_pulse(times: &[i64], gaps: &[i64], clock: f64) -> Option<f64> {
    let shortest = *gaps.iter().min()? as f64;
    if gaps.len() < 4 || shortest < 4. * clock {
        return None;
    }
    let mut count = 0;
    let mut sum = 0.;
    for &delta in gaps {
        if delta as f64 <= shortest + clock {
            sum += delta as f64;
            count += 1;
        }
    }
    if count < 2 {
        return None;
    }
    let guess = sum / count as f64;
    let slots: f64 = gaps.iter().map(|&g| (g as f64 / guess).round()).sum();
    let pulse = (times.last()? - times[0]) as f64 / slots;
    let fits = times.iter().all(|&t| {
        let offset = (t - times[0]) as f64;
        (offset - (offset / pulse).round() * pulse).abs() <= clock + 1e-6
    });
    fits.then_some(pulse)
}

fn sheet_cell(times: &[i64], beat: f64, split: bool) -> f64 {
    let mut cell = gap(times) as f64;
    if cell == 0.
        || (split
            && cell < 50.
            && beat >= 50.
            && times.iter().all(|t| {
                let dt = (t - times[0]) as f64;
                (dt - (dt / beat).round() * beat).abs() <= 1.
            }))
    {
        cell = beat;
    }
    if times.len() > 1 && cell < 50. {
        let mut distances: Vec<_> = times.windows(2).map(|w| w[1] - w[0]).collect();
        let mid = (distances.len() - 1) / 2;
        let typical = *distances.select_nth_unstable(mid).1 as f64;
        if typical >= 4. * cell {
            cell = regular_pulse(times, &distances, cell).unwrap_or_else(|| typical.min(250.))
        }
    }
    cell.max(beat / 16.)
}

pub fn axis(
    times: &[i64],
    bpm: f64,
    split: bool,
    rhythm: Option<&Rhythm>,
    bar: Option<usize>,
) -> Result<Axis> {
    ensure!(
        !times.is_empty() && times[0] >= 0 && times.windows(2).all(|w| w[0] < w[1]),
        "起音列表无效"
    );
    let beat = 60000. / bpm;
    ensure!(
        beat.is_finite() && beat > 0. && bar != Some(0),
        "谱面速度或每小节拍数无效"
    );
    let mut axis = Axis {
        positions: Vec::with_capacity(times.len()),
        cell_ms: 0.,
        cells_per_beat: 1,
        bars: vec![],
    };
    let Some(r) = rhythm else {
        axis.cell_ms = sheet_cell(times, beat, split);
        axis.cells_per_beat = round(beat / axis.cell_ms).max(1) as usize;
        let mut count = 0;
        for t in times {
            let col = (round((t - times[0]) as f64 / axis.cell_ms) as u64).max(count);
            ensure!(col < 2_000_000, "乐谱留白过长，请检查琴谱时间");
            axis.positions.push(col as usize);
            count = col + 1;
        }
        return Ok(axis);
    };
    let beats = &r.beats;
    ensure!(
        beats.len() == times.len()
            && beats[0] >= 0.
            && beats.windows(2).all(|w| w[0] < w[1])
            && beats.last().is_some_and(|x| *x < 9e15),
        "节拍与琴谱起音不匹配"
    );
    ensure!(
        r.meters
            .iter()
            .all(|&(t, n, d)| t >= 0. && n > 0 && d.is_power_of_two())
            && r.meters.windows(2).all(|w| w[0].0 < w[1].0),
        "拍号列表无效"
    );
    let end = *beats.last().unwrap();
    let meters = if bar.is_none() {
        &r.meters[..r.meters.partition_point(|m| m.0 <= end)]
    } else {
        &[]
    };
    // Count support, not the size of a single outlier. A tolerance of at most
    // 1/192 beat and 1/16 column accommodates small performance/recording deviations.
    // Prefer the coarsest equally supported grid. For completely free timing
    // use sixteenths, retaining extra attacks locally below.
    let mut div = 4;
    let mut best = beats.len() / 2;
    for d in 1..=16 {
        let scale = d as f64;
        let aligned =
            |t: f64| (t * scale - (t * scale).round()).abs() <= (scale / 192.).min(1. / 16.);
        if !meters
            .iter()
            .all(|&(at, n, den)| aligned(at) && aligned(4. * n as f64 / den as f64))
        {
            continue;
        }
        let mut hits = 0;
        for (i, &t) in beats.iter().enumerate() {
            if hits + beats.len() - i <= best {
                break;
            }
            hits += usize::from(aligned(t));
        }
        if hits > best {
            div = d;
            best = hits;
            if best == beats.len() {
                break;
            }
        }
    }
    axis.cells_per_beat = div;
    let scale = div as f64;
    let mut start = 0.;
    let mut length = bar.unwrap_or(4) as f64;
    let mut base = 1u64;
    let mut changes = meters.iter().copied().peekable();
    let mut next = 0;
    let mut prev_slot = 0;
    for (i, &b) in beats.iter().enumerate() {
        let slot = round((b - beats[0]) * scale) as u64;
        // An additional attack in the same slot needs its own column.
        // Do not pay for it by erasing a later rest.
        let pos = next + (slot - prev_slot).saturating_sub(1);
        prev_slot = slot;
        ensure!(pos < 2_000_000, "乐谱留白过长，请检查琴谱时间");
        axis.positions.push(pos as usize);
        // Walk only visible columns, even when the first note follows a long rest.
        for col in next..=pos {
            let q = if col == pos {
                b
            } else {
                // Free-time onsets can be closer than one nominal column.
                // Interpolation keeps every interior position inside its gap.
                let prev = beats[i - 1];
                prev + (b - prev) * ((col - next + 1) as f64 / (pos - next + 1) as f64)
            };
            while let Some(&(at, num, den)) = changes.peek()
                && at <= q + 1e-9
            {
                base = base.saturating_add((((at - start) / length - 1e-9_f64).ceil()) as u64);
                start = at;
                length = 4. * num as f64 / den as f64;
                changes.next();
            }
            let number = base.saturating_add((((q - start) / length + 1e-9).floor()) as u64);
            if axis.bars.last().is_none_or(|p| p.1 != number) {
                axis.bars.push((col as usize, number));
            }
        }
        next = pos + 1;
    }
    // Informational average only. It never determines musical boundaries.
    axis.cell_ms = if next > 1 {
        (times.last().unwrap() - times[0]) as f64 / (next - 1) as f64
    } else {
        beat / scale
    };
    Ok(axis)
}
