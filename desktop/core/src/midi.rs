use super::{Song, keys, round};
use anyhow::{Context, Result, bail, ensure};
use std::collections::{BTreeMap, VecDeque};

use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct Note {
    pub start: i64,
    pub dur: i64,
    pub pitch: i32,
    pub vel: i64,
    #[serde(default)]
    pub track: u16,
    #[serde(default)]
    pub ch: u8,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Midi {
    pub ppq: i64,
    pub notes: Vec<Note>,
    #[serde(default)]
    pub tempos: Vec<(i64, i64)>,
    #[serde(default)]
    pub ntracks: u16,
    /// Tick, numerator, actual denominator (not its SMF exponent).
    #[serde(default)]
    pub meters: Vec<(i64, u8, u32)>,
    /// Track names in file order, including empty tempo and percussion tracks.
    #[serde(default, alias = "trackNames")]
    pub track_names: Vec<String>,
    #[serde(default)]
    pub drums: usize,
}

struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let (data, left) = self.0.split_at_checked(n).context("MIDI 数据不完整")?;
        self.0 = left;
        Ok(data)
    }
    fn byte(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }
    fn word(&mut self) -> Result<u16> {
        Ok(u16::from_be_bytes(self.take(2)?.try_into()?))
    }
    fn len(&mut self) -> Result<usize> {
        Ok(u32::from_be_bytes(self.take(4)?.try_into()?) as usize)
    }
    fn variable(&mut self) -> Result<usize> {
        let mut n = 0;
        for _ in 0..4 {
            let b = self.byte()?;
            n = n * 128 + (b & 127) as usize;
            if b < 128 {
                return Ok(n);
            }
        }
        bail!("MIDI 变长字段超出 4 字节")
    }
}
pub fn read(data: &[u8]) -> Result<Midi> {
    let mut r = Reader(data);
    ensure!(
        r.take(4)? == b"MThd",
        "请选择标准 MIDI 文件（缺少 MThd 文件头）"
    );
    let size = r.len()?;
    let mut header = Reader(r.take(size)?);
    let fmt = header.word()?;
    let tracks = header.word()?;
    ensure!(
        fmt != 2,
        "暂不支持 Type 2 MIDI，请先将独立曲目分别导出为 Type 0 或 Type 1"
    );
    ensure!(
        fmt <= 1 && tracks > 0 && (fmt != 0 || tracks == 1),
        "无效的 MIDI 格式或轨道数"
    );
    let ppq = header.word()? as i64;
    ensure!(
        (1..=32767).contains(&ppq),
        "PPQ 无效或使用了暂不支持的 SMPTE 时间格式"
    );
    let mut m = Midi {
        ppq,
        notes: vec![],
        tempos: vec![],
        ntracks: tracks,
        meters: vec![],
        track_names: vec![String::new(); tracks as usize],
        drums: 0,
    };
    for track in 0..tracks {
        ensure!(r.take(4)? == b"MTrk", "找不到 MIDI 轨道 {}", track + 1);
        let size = r.len()?;
        let mut t = Reader(r.take(size)?);
        let (mut tick, mut status) = (0i64, 0u8);
        let mut active = BTreeMap::<(u8, u8), (usize, VecDeque<(i64, i64)>)>::new();
        let mut order = 0usize;
        let mut active_count = 0usize;
        while !t.0.is_empty() {
            tick += t.variable()? as i64;
            if *t.0.first().context("MIDI 轨道事件缺失")? >= 128 {
                status = t.byte()?;
            }
            match status {
                0xff => {
                    let kind = t.byte()?;
                    let len = t.variable()?;
                    let payload = t.take(len)?;
                    if kind == 0x03 && len <= 1024 && m.track_names[track as usize].is_empty() {
                        // MIDI text has no mandatory encoding. Ignore unreadable labels.
                        let name = std::str::from_utf8(payload)
                            .map(std::borrow::Cow::Borrowed)
                            .ok()
                            .or_else(|| {
                                encoding_rs::GB18030
                                    .decode_without_bom_handling_and_without_replacement(payload)
                            });
                        if let Some(name) = name {
                            m.track_names[track as usize] =
                                name.trim_matches('\0').trim().to_owned();
                        }
                    }
                    if kind == 0x58 && len == 4 && payload[0] > 0 && payload[1] < 32 {
                        m.meters.push((tick, payload[0], 1u32 << payload[1]));
                    }
                    if kind == 0x51 && len == 3 {
                        let us = u32::from_be_bytes([0, payload[0], payload[1], payload[2]]) as i64;
                        ensure!(us > 0, "无效的 MIDI 速度事件");
                        m.tempos.push((tick, us));
                    }
                    status = 0;
                }
                0xf0 | 0xf7 => {
                    let n = t.variable()?;
                    t.take(n)?;
                    status = 0;
                }
                0xc0..=0xdf => {
                    t.byte()?;
                }
                0x80..=0xef => {
                    let (p, v) = (t.byte()?, t.byte()?);
                    ensure!(p < 128 && v < 128, "MIDI 事件中的数据字节不合法");
                    let ch = status & 15;
                    let on = status & 240 == 0x90 && v > 0;
                    if ch == 9 {
                        m.drums += on as usize;
                        continue;
                    }
                    if on {
                        let (_, entry) = active.entry((ch, p)).or_insert_with(|| {
                            order += 1;
                            (order, VecDeque::new())
                        });

                        active_count += 1;
                        entry.push_back((tick, v as i64));
                    } else if matches!(status & 240, 0x80 | 0x90)
                        && let Some((_, q)) = active.get_mut(&(ch, p))
                    {
                        if let Some((start, vel)) = q.pop_front() {
                            active_count -= 1;
                            m.notes.push(Note {
                                start,
                                vel,
                                pitch: p.into(),
                                track,
                                ch,
                                dur: (tick - start).max(1),
                            });
                        }
                        if q.is_empty() {
                            active.remove(&(ch, p));
                        }
                    }
                }
                _ => bail!("MIDI 状态字节无效"),
            }
            ensure!(
                m.notes.len() + active_count <= 2_000_000,
                "音符数量过多，请先拆分曲目"
            );
        }
        let mut remaining: Vec<_> = active.into_iter().collect();
        remaining.sort_by_key(|(_, v)| v.0);
        for ((ch, pitch), (_, q)) in remaining {
            for (start, vel) in q {
                m.notes.push(Note {
                    start,
                    vel,
                    track,
                    pitch: pitch.into(),
                    ch,
                    dur: (ppq / 4).max(1),
                });
            }
        }
    }
    m.notes.sort_by_key(|n| (n.start, n.pitch));
    Ok(m)
}

pub fn write_delta(buf: &mut Vec<u8>, n: i64) -> Result<()> {
    ensure!(
        (0..=0x0fff_ffff).contains(&n),
        "音符间隔超过 MIDI 单个事件限制，请降低 PPQ 或缩短留白"
    );
    for shift in [21, 14, 7] {
        if n >> shift != 0 {
            buf.push(((n >> shift) & 127) as u8 | 128)
        }
    }
    buf.push((n & 127) as u8);
    Ok(())
}
#[derive(Clone, Copy, Debug)]
pub enum NoteLength {
    Auto,
    Beats(f64),
    Milliseconds(f64),
}
impl NoteLength {
    pub fn from_options(beats: Option<f64>, ms: Option<f64>) -> Result<Self> {
        match (beats, ms) {
            (None, None) => Ok(Self::Auto),
            (Some(b), None) if b.is_finite() && b > 0. => Ok(Self::Beats(b)),
            (None, Some(t)) if t.is_finite() && t > 0. => Ok(Self::Milliseconds(t)),
            (Some(_), Some(_)) => bail!("音长不能同时指定拍数和毫秒"),
            _ => bail!("音长应为正数"),
        }
    }
}

// Keep the original Rust API for callers specifying an exact beat length.
pub fn to_midi(song: &Song, root: i32, ppq: i32, length: f64) -> Result<Vec<u8>> {
    to_midi_with_length(song, root, ppq, NoteLength::Beats(length))
}
pub fn to_midi_with_length(
    song: &Song,
    root: i32,
    ppq: i32,
    length: NoteLength,
) -> Result<Vec<u8>> {
    ensure!((0..=103).contains(&root), "最低键应为 0 至 103");
    ensure!((1..=32767).contains(&ppq), "PPQ 应为 1 至 32767");
    ensure!(song.bpm.is_finite() && song.bpm > 0., "BPM 必须大于 0");
    let pitches = keys(root);
    let tempo = round(60_000_000.0 / song.bpm).clamp(1, 0xffffff);
    let ticks_per_ms = ppq as f64 * 1000. / tempo as f64;
    let ticks = match length {
        NoteLength::Auto => {
            // Round the floor UP to a tick; nearest can undershoot 100 ms.
            let minimum = (100_000 * i64::from(ppq) + tempo - 1) / tempo;
            (0.25 * ppq as f64).max(minimum as f64)
        }
        NoteLength::Beats(b) => b * ppq as f64,
        NoteLength::Milliseconds(ms) => ms * ticks_per_ms,
    };
    ensure!(
        ticks.is_finite() && ticks > 0. && ticks <= 0x0fffffff as f64,
        "音长应为正数且在 MIDI 范围内"
    );
    let dur = round(ticks).max(1);
    let mut events: Vec<(i64, u8, u8, u8)> = Vec::with_capacity(song.notes.len() * 2);
    // API callers may supply an unsorted array. A later re-strike should
    // shorten only the previous note on the same channel and physical key.
    let mut ordered = std::borrow::Cow::Borrowed(song.notes.as_slice());
    if !ordered.is_sorted_by_key(|n| n.0) {
        ordered.to_mut().sort_by_key(|n| n.0);
    }
    let mut pending = [[None::<(usize, i64)>; 15]; 11];
    for &(ms, k, layer) in ordered.iter() {
        // Layers 1..9 use MIDI channels 0..8. Keep layer 0 distinct and avoid drums (9).
        ensure!(layer <= 9, "琴谱声部应为 0 至 9");
        let channel = if layer == 0 { 10 } else { layer - 1 };
        ensure!(ms >= 0, "音符时间不能为负");
        let t = super::convert::nearest(ms as i128 * 1000 * ppq as i128, tempo as i128);
        ensure!(t < i64::MAX - dur, "琴谱时间过长");
        let pitch = *pitches.get(k).context("琴谱键位越界")? as u8;
        if !matches!(length, NoteLength::Beats(_)) {
            let last = &mut pending[channel as usize][k];
            if let Some((off, prev_ms)) = *last {
                if prev_ms == ms {
                    continue;
                }
                ensure!(
                    events[off - 1].0 < t,
                    "同键起音间隔小于当前 MIDI 分辨率，请提高 PPQ"
                );
                events[off].0 = events[off].0.min(t);
            }
            *last = Some((events.len() + 1, ms));
        }
        events.push((t, 0x90 | channel, pitch, 100));
        events.push((t + dur, 0x80 | channel, pitch, 64));
    }
    // Preserve the two SkyStudio parts across TXT -> MIDI -> TXT. Other
    // layer combinations keep the original channel-based Type 0 encoding.
    if song.has_parts() {
        let (melody, chords) = events.into_iter().partition(|e| e.1 & 15 == 0);
        let mut out = b"MThd\0\0\0\x06\0\x01\0\x02".to_vec();
        out.extend((ppq as u16).to_be_bytes());
        let mut first = b"\x00\xff\x03\x06Melody".to_vec();
        first.extend(track_setup(tempo, 0));
        append_track(&mut out, first, melody)?;
        let second = b"\x00\xff\x03\x06Chords\x00\xc1\x00".to_vec();
        append_track(&mut out, second, chords)?;
        return Ok(out);
    }
    write_events(events, ppq, 0, tempo)
}

pub fn write_events(
    events: Vec<(i64, u8, u8, u8)>,
    ppq: i32,
    program: u8,
    tempo: i64,
) -> Result<Vec<u8>> {
    ensure!((1..=32767).contains(&ppq), "PPQ 应为 1 至 32767");
    ensure!((1..=0xffffff).contains(&tempo), "MIDI 速度事件无效");
    let mut out = b"MThd\0\0\0\x06\0\0\0\x01".to_vec();
    out.extend((ppq as u16).to_be_bytes());
    append_track(&mut out, track_setup(tempo, program), events)?;
    Ok(out)
}

fn track_setup(tempo: i64, program: u8) -> Vec<u8> {
    vec![
        0,
        255,
        81,
        3,
        (tempo >> 16) as u8,
        (tempo >> 8) as u8,
        tempo as u8,
        0,
        192,
        program & 127,
    ]
}

fn append_track(
    out: &mut Vec<u8>,
    mut track: Vec<u8>,
    mut events: Vec<(i64, u8, u8, u8)>,
) -> Result<()> {
    events.sort_by_key(|e| (e.0, e.1));
    let mut last = 0;
    for (tick, st, p, v) in events {
        write_delta(&mut track, tick - last)?;
        ensure!((0x80..=0xef).contains(&st), "MIDI 事件类型无效");
        track.extend([st, p & 127]);
        if !(0xc0..=0xdf).contains(&st) {
            track.push(v & 127);
        }
        last = tick;
    }
    track.extend([0, 255, 47, 0]);
    out.extend(b"MTrk");
    out.extend(u32::try_from(track.len())?.to_be_bytes());
    out.extend(track);
    Ok(())
}
