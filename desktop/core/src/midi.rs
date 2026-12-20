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
    let _fmt = header.word()?;
    let tracks = header.word()?;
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
pub fn to_midi(song: &Song, root: i32, ppq: i32, length: f64) -> Result<Vec<u8>> {
    to_midi_layers(
        song,
        root,
        ppq,
        length,
        std::iter::repeat_n(1, song.notes.len()),
    )
}
pub fn to_midi_layers(
    song: &Song,
    root: i32,
    ppq: i32,
    length: f64,
    layers: impl ExactSizeIterator<Item = u8>,
) -> Result<Vec<u8>> {
    ensure!(layers.len() == song.notes.len(), "音符数量与声部不一致");
    ensure!((0..=103).contains(&root), "最低键应为 0 至 103");
    ensure!((1..=32767).contains(&ppq), "PPQ 应为 1 至 32767");
    ensure!(
        length.is_finite() && length > 0.0 && length * ppq as f64 <= 0x0fffffff as f64,
        "音长应为正数且在 MIDI 范围内"
    );
    ensure!(song.bpm.is_finite() && song.bpm > 0., "BPM 必须大于 0");
    let pitches = keys(root);
    let tempo = round(60_000_000.0 / song.bpm).clamp(1, 0xffffff);
    let dur = round(length * ppq as f64).max(1);
    let mut events = Vec::new();
    for (&(ms, k), layer) in song.notes.iter().zip(layers) {
        let channel = u8::from(layer != 1);
        ensure!(ms >= 0, "音符时间不能为负");
        let t = round(ms as f64 / (tempo as f64 / 1000.) * ppq as f64);
        ensure!(t < i64::MAX - dur, "琴谱时间过长");
        let pitch = *pitches.get(k).context("琴谱键位越界")? as u8;
        events.push((t, 0x90 | channel, pitch, 100));
        events.push((t + dur, 0x80 | channel, pitch, 64));
    }
    write_events(events, ppq, 0, tempo)
}

pub fn write_events(
    mut events: Vec<(i64, u8, u8, u8)>,
    ppq: i32,
    program: u8,
    tempo: i64,
) -> Result<Vec<u8>> {
    ensure!((1..=32767).contains(&ppq), "PPQ 应为 1 至 32767");
    ensure!((1..=0xffffff).contains(&tempo), "MIDI 速度事件无效");
    events.sort_by_key(|e| (e.0, e.1));
    let mut track = vec![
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
    ];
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
    let mut out = b"MThd\0\0\0\x06\0\0\0\x01".to_vec();
    out.extend((ppq as u16).to_be_bytes());
    out.extend(b"MTrk");
    out.extend(u32::try_from(track.len())?.to_be_bytes());
    out.extend(track);
    Ok(out)
}
