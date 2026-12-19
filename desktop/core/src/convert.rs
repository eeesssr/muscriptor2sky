use super::{
    Options, Song, gap, keys,
    midi::{Midi, Note, read},
    round,
};
use anyhow::{Result, ensure};
use std::collections::BTreeMap;

#[derive(Default, Debug)]
pub struct Report {
    pub transpose: i32,
    pub unit: i64,
    pub src: usize,
    pub drums: usize,
    pub exact: usize,
    pub octave: usize,
    pub snapped: usize,
    pub merged: usize,
    pub dropped: usize,
    pub virtual_count: usize,
    pub melody: usize,
    pub kept: usize,
    pub playable: usize,
    pub grid_ok: bool,
}
fn pc(p: i32) -> usize {
    p.rem_euclid(12) as usize
}

// Both voice tracking and octave mapping are shortest paths. Stable ties
// select the first candidate in the order used by the 1.7 converter.
fn best_path<T: Copy>(
    rows: &[Vec<T>],
    local: impl Fn(usize, T) -> i64,
    jump: impl Fn(usize, T, T) -> i64,
) -> Vec<T> {
    let mut back = Vec::with_capacity(rows.len());
    let mut costs = vec![];
    for (i, row) in rows.iter().enumerate() {
        let mut links = Vec::with_capacity(row.len());
        costs = row
            .iter()
            .map(|&v| {
                let (cost, j) = if i == 0 {
                    (0, 0)
                } else {
                    rows[i - 1]
                        .iter()
                        .enumerate()
                        .map(|(k, &prev)| (costs[k] + jump(i, prev, v), k))
                        .min()
                        .unwrap()
                };
                links.push(j);
                cost + local(i, v)
            })
            .collect();
        back.push(links);
    }
    let mut index = costs.iter().enumerate().min_by_key(|p| *p.1).unwrap().0;
    let mut path = Vec::with_capacity(rows.len());
    for i in (0..rows.len()).rev() {
        path.push(rows[i][index]);
        index = back[i][index];
    }
    path.reverse();
    path
}
fn phrases(notes: &[Note], ppq: i64) -> Result<Vec<Vec<usize>>> {
    let mut rows: Vec<Vec<usize>> = vec![];
    let mut phrases = vec![];
    let mut start = 0;
    let mut work = 0usize;
    for group in notes.chunk_by(|a, b| a.start == b.start) {
        if start > 0 && group[0].start - notes[start - 1].start > ppq * 2 {
            phrases.push(voice(&rows, notes, ppq));
            rows.clear();
        }
        work += rows.last().map_or(0, Vec::len) * group.len();
        ensure!(work < 100_000_000, "这首曲子的同时发音过多，请先精简音轨");
        let mut row: Vec<_> = (start..start + group.len()).collect();
        row.sort_by_key(|&j| (notes[j].pitch, notes[j].track));
        rows.push(row);
        start += group.len();
    }
    phrases.push(voice(&rows, notes, ppq));
    Ok(phrases)
}
fn voice(rows: &[Vec<usize>], notes: &[Note], ppq: i64) -> Vec<usize> {
    best_path(
        rows,
        |i, j| {
            let high = notes[*rows[i].last().unwrap()].pitch;
            let n = &notes[j];
            ((high - n.pitch) as i64 * 240 - n.vel) * ppq - n.dur.min(4 * ppq) * 240
        },
        |_, a, b| {
            let dist = (notes[a].pitch - notes[b].pitch).abs() as i64;
            (dist * 140
                + (dist - 7).max(0) * 700
                + 2500 * (notes[a].track != notes[b].track) as i64)
                * ppq
        },
    )
}

fn directions(pitches: &[i32], white: &[bool; 12]) -> [i32; 12] {
    let black: Vec<_> = (0..12).filter(|&k| !white[k]).collect();
    let mut hist = BTreeMap::new();
    for w in pitches.windows(2) {
        let (a, b) = (pc(w[0]), pc(w[1]));
        if w[0] != w[1] && (!white[a] || !white[b]) {
            *hist
                .entry((a, b, (w[1] - w[0]).clamp(-3, 3)))
                .or_insert(0i64) += 1;
        }
    }
    (0..1 << black.len())
        .map(|mask| {
            let mut offsets = [0; 12];
            for (i, &p) in black.iter().enumerate() {
                offsets[p] = if mask & (1 << i) == 0 { -1 } else { 1 }
            }
            let mut cost = 0;
            for (&(a, b, step), &count) in &hist {
                let diff = offsets[b] - offsets[a];
                let dst = step + diff;
                cost += count
                    * (diff * diff + 4 * (dst == 0) as i32 + 8 * (dst * step < 0) as i32) as i64;
            }
            (cost, mask, offsets)
        })
        .min()
        .unwrap()
        .2
}

fn octave_path(
    phrase: &[usize],
    notes: &[Note],
    keys: &[i32; 15],
    shift: i32,
    dirs: &[i32; 12],
    targets: &mut [Option<i32>],
) {
    let rows: Vec<Vec<_>> = phrase
        .iter()
        .map(|&j| {
            let p = notes[j].pitch + shift;
            keys.iter()
                .copied()
                .filter(|&k| pc(k) == pc(p + dirs[pc(p)]))
                .collect()
        })
        .collect();
    let path = best_path(
        &rows,
        |i, key| (key - notes[phrase[i]].pitch - shift).abs() as i64,
        |i, a, b| {
            let src = notes[phrase[i]].pitch - notes[phrase[i - 1]].pitch;
            (16 * ((b - a) - src).abs() + 160 * (((b - a) * src) < 0) as i32) as i64
        },
    );
    for (&j, target) in phrase.iter().zip(path) {
        targets[j] = Some(target)
    }
}

fn tempo_grid(times: &mut [i64]) {
    if times.len() < 3 || gap(times) >= 2 {
        return;
    }
    let shortest = times.windows(2).map(|p| p[1] - p[0]).min().unwrap();
    if shortest <= 2 {
        return;
    }
    let lim = (shortest / 4).clamp(2, 25);
    let first = times[0];
    let snapped = |t: i64, step: i64| round((t - first) as f64 / step as f64) * step + first;
    let mut best = i64::MAX;
    let mut unit = 1;
    for step in ((lim * 2 / 3).max(1) + 1..=lim).rev() {
        let (mut score, mut prev) = (0, 0i64);
        for &t in times.iter() {
            let err = snapped(t, step) - t;
            score += (err - prev).pow(2) + err * err;
            prev = err;
        }
        if score < best {
            best = score;
            unit = step
        }
    }
    for t in times {
        *t = snapped(*t, unit)
    }
}

// Group before rounding; a fixed-tempo region uses one rounded stride.
type BucketTiming = (Vec<(i64, usize)>, i64, f64);
fn buckets(m: &Midi, o: &Options) -> Result<BucketTiming> {
    let ppq = m.ppq as f64;
    let mut changes = Vec::new();
    let (mut prev, mut speed, mut elapsed) = (0, 0, 0i128);
    for (&tick, &us) in &m.tempos {
        if speed == us {
            continue;
        }
        elapsed += (tick - prev) as i128 * speed as i128;
        changes.push((tick as f64, elapsed as f64, us as f64));
        prev = tick;
        speed = us;
    }
    let beat_ms = o.bpm.map_or(changes[0].2 / 1000., |b| 60000. / b);
    let mut slots = vec![];
    let mut indices = vec![];
    for (j, n) in m.notes.iter().enumerate() {
        let slot = if o.grid == 0. {
            n.start
        } else {
            round(n.start as f64 / ppq / o.grid)
        };
        ensure!(slot < i64::MAX, "量化网格过小");
        if slots.last() != Some(&slot) {
            slots.push(slot);
            indices.push(j)
        }
    }
    let tick = |s: i64| {
        if o.grid == 0. {
            s as f64
        } else {
            s as f64 * o.grid * ppq
        }
    };
    let segment = |t: f64| changes.partition_point(|v| v.0 <= t) - 1;
    let mut times = Vec::with_capacity(slots.len());
    for &s in &slots {
        let t = tick(s);
        let ms = if o.bpm.is_some() {
            t / ppq * beat_ms
        } else {
            let (start, elapsed, us) = changes[segment(t)];
            (elapsed + (t - start) * us) / ppq / 1000.
        };
        ensure!(
            ms.is_finite() && ms < 9e15,
            "时间范围超限，请检查速度或网格"
        );
        times.push(round(ms));
    }
    if o.grid > 0. && slots.len() > 1 {
        let seg = segment(tick(slots[0]));
        if o.bpm.is_some()
            || seg + 1 == changes.len()
            || tick(*slots.last().unwrap()) <= changes[seg + 1].0
        {
            let stride = gap(&slots);
            let step = stride as f64
                * o.grid
                * if o.bpm.is_some() {
                    beat_ms
                } else {
                    changes[seg].2 / 1000.
                };
            if step >= 2. {
                let begin = times[0];
                for (t, &s) in times.iter_mut().zip(&slots) {
                    *t = begin + (s - slots[0]) / stride * round(step);
                }
            }
        } else {
            tempo_grid(&mut times)
        }
    }
    let mut unit = gap(&times);
    if unit == 0 {
        unit = round(beat_ms).max(1)
    }
    let mut starts = Vec::new();
    for (t, i) in times.into_iter().zip(indices) {
        if starts.last().map(|&(v, _)| v) != Some(t) {
            starts.push((t, i));
        }
    }
    Ok((starts, unit, beat_ms))
}

#[derive(Clone, Copy)]
struct Pick {
    i: usize,
    key: usize,
    lead: bool,
    snapped: bool,
}
fn consonant(dist: i32) -> bool {
    matches!(pc(dist), 0 | 3 | 4 | 5 | 7 | 8 | 9)
}
fn limit(group: &mut Vec<Pick>, cap: usize, m: &Midi, keys: &[i32; 15]) {
    if cap == 0 || group.len() <= cap {
        return;
    }
    let mut lead = vec![];
    group.retain(|p| {
        if p.lead {
            lead.push(*p)
        }
        !p.lead
    });
    lead.sort_by_key(|p| {
        let n = &m.notes[p.i];
        (-n.vel, -n.dur)
    });
    let bass = lead
        .iter()
        .chain(group.iter())
        .map(|p| keys[p.key])
        .min()
        .unwrap();
    let score = |p: &Pick| {
        let n = &m.notes[p.i];
        let pitch = keys[p.key];
        let harmony =
            consonant(pitch - bass) || lead.first().is_some_and(|p| consonant(pitch - keys[p.key]));
        n.vel as f64 * 0.05
            + (n.dur as f64 / m.ppq as f64).min(4.)
            + if pitch == bass { 3. } else { 0. }
            + if harmony { 2. } else { 0. }
    };
    group.sort_by(|a, b| score(b).total_cmp(&score(a)));
    lead.append(group);
    lead.truncate(cap);
    *group = lead;
}

pub fn convert(data: &[u8], o: &Options, stem: &str) -> Result<(Song, Report)> {
    ensure!((0..=103).contains(&o.root), "最低键应为 0 至 103");
    ensure!((0..12).contains(&o.pitch_level), "定调应为 0 至 11");
    ensure!(o.bits_per_page > 0, "每页拍数必须大于 0");
    ensure!(
        o.transpose == "auto" || o.transpose == "none",
        "移调必须为 auto 或 none"
    );
    ensure!(o.grid.is_finite() && o.grid >= 0., "网格必须为非负数");
    ensure!(
        o.bpm.is_none_or(|b| b.is_finite() && b > 0.),
        "BPM 必须大于 0"
    );
    let m = read(data)?;
    let notes = &m.notes;
    ensure!(
        !notes.is_empty(),
        "没有可用音符，请确认 MIDI 包含非打击乐音轨"
    );
    let keys = keys(o.root);
    let mut white = [false; 12];
    for k in keys {
        white[pc(k)] = true;
    }
    let phrases = phrases(notes, m.ppq)?;
    let mut weights = [0i64; 128];
    for n in notes {
        weights[n.pitch as usize] += 1
    }
    for &j in phrases.iter().flatten() {
        weights[notes[j].pitch as usize] += 4
    }
    let total: i64 = weights.iter().sum();
    let shift = if o.transpose == "none" {
        0
    } else {
        (-18i32..=18)
            .min_by_key(|&t| {
                let loss: i64 = weights
                    .iter()
                    .enumerate()
                    .filter(|&(i, _)| {
                        let pitch = i as i32 + t;
                        !(keys[0]..=keys[14]).contains(&pitch) || !white[pc(pitch)]
                    })
                    .map(|(_, w)| w)
                    .sum();
                (round(loss as f64 / total as f64 * 1e9), t.abs())
            })
            .unwrap()
    };
    let pitches: Vec<_> = phrases
        .iter()
        .flatten()
        .map(|&j| notes[j].pitch + shift)
        .collect();
    let dirs = directions(&pitches, &white);
    let mut targets = vec![None; notes.len()];
    for phrase in &phrases {
        octave_path(phrase, notes, &keys, shift, &dirs, &mut targets);
    }
    let (mut starts, unit, beat_ms) = buckets(&m, o)?;
    let bpm = if unit > 1 {
        60000. / unit as f64
    } else {
        o.bpm.unwrap_or(60000. / beat_ms)
    };
    let mut info = Report {
        src: notes.len(),
        drums: m.drums,
        unit,
        transpose: shift,
        melody: pitches.len(),
        playable: pitches.iter().filter(|&&p| white[pc(p)]).count(),
        grid_ok: unit > 1,
        ..Default::default()
    };
    let mut song = Song {
        name: if o.name.is_empty() {
            stem.to_owned()
        } else {
            o.name.clone()
        },
        author: o.author.clone(),
        bpm,
        pitch_level: o.pitch_level,
        notes: vec![],
    };
    starts.push((0, notes.len()));
    for pair in starts.windows(2) {
        let (ms, first) = pair[0];
        let end = pair[1].1;
        let mut seen: Vec<Pick> = Vec::with_capacity(15);
        let priority = |p: &Pick| (p.lead, notes[p.i].vel, notes[p.i].dur);
        for i in first..end {
            let pitch = notes[i].pitch + shift;
            let target = targets[i].unwrap_or_else(|| {
                let mut p = pitch;
                while p < keys[0] {
                    p += 12
                }
                while p > keys[14] {
                    p -= 12
                }
                p + dirs[pc(pitch)]
            });
            let key = keys.binary_search(&target).expect("mapped key");
            let pick = Pick {
                i,
                key,
                lead: targets[i].is_some(),
                snapped: !white[pc(pitch)],
            };
            if let Some(old) = seen.iter_mut().find(|p| p.key == key) {
                if priority(&pick) > priority(old) {
                    *old = pick;
                }
            } else {
                seen.push(pick)
            }
        }
        info.merged += end - first - seen.len();
        let count = seen.len();
        limit(&mut seen, o.max_poly, &m, &keys);
        info.dropped += count - seen.len();
        let mut chord = [false; 15];
        for p in &seen {
            if p.snapped {
                info.snapped += 1
            } else if notes[p.i].pitch + shift == keys[p.key] {
                info.exact += 1
            } else {
                info.octave += 1
            }
            info.kept += p.lead as usize;
            chord[p.key] = true;
        }
        if o.virtual_notes {
            for p in seen.iter().filter(|p| p.snapped) {
                let (a, b) = match pc(notes[p.i].pitch + shift - keys[0]) {
                    1 => (6, 14),
                    3 => (3, 9),
                    6 => (2, 10),
                    10 => (0, 6),
                    _ => continue,
                };
                let mut next = chord;
                next[a] = true;
                next[b] = true;
                if o.max_poly == 0 || next.iter().filter(|&&v| v).count() <= o.max_poly {
                    chord = next;
                    info.virtual_count += 1
                }
            }
        }
        for (key, &hit) in chord.iter().enumerate() {
            if hit {
                song.notes.push((ms, key));
            }
        }
    }
    Ok((song, info))
}
