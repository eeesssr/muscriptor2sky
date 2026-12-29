//! Conversion between standard MIDI and SkyStudio data, independent of UI and file system.
mod convert;
pub mod layout;
pub mod midi;
mod parts;
pub mod timing;
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
use anyhow::{Context, Result, bail, ensure};
pub use convert::{
    Mapping, Report, convert, convert_midi, directions, fold, pick_transpose, read_rhythm,
    select_melody, virtual_pair,
};
pub use midi::to_midi;
use serde::{Deserialize, Serialize};

pub const DEGREES: [&str; 15] = [
    "1", "2", "3", "4", "5", "6", "7", "1'", "2'", "3'", "4'", "5'", "6'", "7'", "1''",
];
pub const MAJOR_STEPS: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
pub fn key_pitch(root: i32, i: usize) -> i32 {
    root + 12 * (i / 7) as i32 + MAJOR_STEPS[i % 7]
}
pub fn keys(root: i32) -> [i32; 15] {
    std::array::from_fn(|i| key_pitch(root, i))
}
fn round(v: f64) -> i64 {
    v.round_ties_even() as i64
}
pub fn gcd(mut a: i64, mut b: i64) -> i64 {
    while b != 0 {
        (a, b) = (b, a % b)
    }
    a
}
pub fn gap(times: &[i64]) -> i64 {
    times.windows(2).fold(0, |v, w| gcd(v, w[1] - w[0]))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    pub root: i32,
    pub transpose: String,
    #[serde(alias = "maxPoly")]
    pub max_poly: usize,
    pub grid: f64,
    #[serde(alias = "lowDrift")]
    pub low_drift: bool,
    #[serde(alias = "includeRhythm")]
    pub include_rhythm: bool,
    pub bpm: Option<f64>,
    #[serde(alias = "pitchLevel")]
    pub pitch_level: i32,
    #[serde(alias = "virtualNotes")]
    pub virtual_notes: bool,
    pub name: String,
    pub author: String,
    pub arranged: String,
    pub transcribed: String,
    #[serde(alias = "bitsPerPage")]
    pub bits_per_page: i32,
    pub encoding: String,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            root: 60,
            transpose: "auto".into(),
            max_poly: 0,
            grid: 0.25,
            low_drift: false,
            include_rhythm: false,
            bpm: None,
            pitch_level: 0,
            virtual_notes: false,
            name: String::new(),
            author: String::new(),
            arranged: String::new(),
            transcribed: String::new(),
            bits_per_page: 16,
            encoding: "utf-16".into(),
        }
    }
}
#[derive(Debug, PartialEq)]
pub struct Song {
    pub name: String,
    pub author: String,
    pub bpm: f64,
    pub pitch_level: i32,
    /// Milliseconds, zero-based key, single-digit SkyStudio layer.
    pub notes: Vec<(i64, usize, u8)>,
}
impl Song {
    pub fn has_parts(&self) -> bool {
        self.notes.iter().any(|n| n.2 == 2)
            && self.notes.iter().any(|n| n.2 == 1)
            && self.notes.iter().all(|n| matches!(n.2, 1 | 2))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Sheet<'a> {
    name: &'a str,
    author: &'a str,
    arranged_by: &'a str,
    transcribed_by: &'a str,
    permission: &'static str,
    is_composed: bool,
    bpm: f64,
    bits_per_page: i32,
    pitch_level: i32,
    is_encrypted: bool,
    song_notes: Vec<Event>,
}
#[derive(Serialize)]
struct Event {
    time: i64,
    key: String,
}

fn validate_metadata(pitch: i32, bits: i32) -> Result<()> {
    ensure!((0..12).contains(&pitch), "定调应为 0 至 11");
    ensure!(bits > 0, "每页拍数必须大于 0");
    Ok(())
}

pub fn encode(song: &Song, o: &Options) -> Result<Vec<u8>> {
    ensure!(song.bpm.is_finite() && song.bpm > 0., "BPM 必须大于 0");
    ensure!(
        song.notes
            .iter()
            .all(|&(t, k, layer)| t >= 0 && k < 15 && layer <= 9),
        "音符时间、键位或声部超出范围"
    );
    validate_metadata(song.pitch_level, o.bits_per_page)?;
    ensure!(!song.notes.is_empty(), "琴谱中没有音符");
    ensure!(song.notes.is_sorted_by_key(|n| n.0), "音符时间必须递增");
    let sheet = Sheet {
        name: &song.name,
        author: &song.author,
        arranged_by: &o.arranged,
        transcribed_by: &o.transcribed,
        permission: "",
        is_composed: true,
        bpm: song.bpm,
        bits_per_page: o.bits_per_page,
        pitch_level: song.pitch_level,
        is_encrypted: false,
        song_notes: song
            .notes
            .iter()
            .map(|&(time, k, layer)| Event {
                time,
                key: format!("{layer}Key{k}"),
            })
            .collect(),
    };
    let json = serde_json::to_string(&[sheet])?;
    Ok(match o.encoding.to_ascii_lowercase().as_str() {
        "utf-16" | "utf16" | "unicode" => std::iter::once(0xfeff)
            .chain(json.encode_utf16())
            .flat_map(u16::to_le_bytes)
            .collect(),
        "utf-8-sig" | "utf8-sig" => [&[239, 187, 191][..], json.as_bytes()].concat(),
        "utf-8" | "utf8" => json.into_bytes(),
        _ => bail!("编码应为 utf-16、utf-8 或 utf-8-sig"),
    })
}
pub fn decode(raw: &[u8]) -> Result<Vec<Song>> {
    Ok(decode_with_metadata(raw)?
        .into_iter()
        .map(|(s, _)| s)
        .collect())
}
pub fn decode_with_metadata(raw: &[u8]) -> Result<Vec<(Song, i32)>> {
    parse(raw, false)
}
fn parse(raw: &[u8], strict: bool) -> Result<Vec<(Song, i32)>> {
    let (enc, offset) = encoding_rs::Encoding::for_bom(raw).unwrap_or_else(|| {
        if raw.get(1) == Some(&0) {
            (encoding_rs::UTF_16LE, 0)
        } else if raw.first() == Some(&0) {
            (encoding_rs::UTF_16BE, 0)
        } else if std::str::from_utf8(raw).is_ok() {
            (encoding_rs::UTF_8, 0)
        } else {
            (encoding_rs::GB18030, 0)
        }
    });
    let text = enc
        .decode_without_bom_handling_and_without_replacement(&raw[offset..])
        .context("无法识别琴谱编码")?;
    let root: serde_json::Value =
        serde_json::from_str(&text).context("请使用 SkyStudio 格式的 TXT 琴谱")?;
    ensure!(!strict || root.is_array(), "顶层必须是 JSON 数组");
    let items = match &root {
        serde_json::Value::Array(a) => a.as_slice(),
        _ => std::slice::from_ref(&root),
    };
    ensure!(!items.is_empty(), "琴谱中没有曲目");
    let mut songs = vec![];
    for v in items {
        if let Some(flag) = v.get("isEncrypted") {
            ensure!(
                !flag.as_bool().context("isEncrypted 应为布尔值")?,
                "无法读取加密琴谱"
            );
        }
        // Absent fields have historical defaults. Invalid fields are not absent.
        let integer = |key: &str, default: i32| -> Result<i32> {
            let Some(x) = v.get(key) else {
                return Ok(default);
            };
            x.as_i64()
                .and_then(|n| i32::try_from(n).ok())
                .or_else(|| {
                    if strict {
                        None
                    } else {
                        x.as_str()?.parse().ok()
                    }
                })
                .with_context(|| format!("{key} 应为有效整数"))
        };
        let pitch_level = integer("pitchLevel", 0)?;
        let bits = integer("bitsPerPage", 16)?;
        validate_metadata(pitch_level, bits)?;
        let bpm = match v.get("bpm") {
            None => 300.,
            Some(x) => x
                .as_f64()
                .or_else(|| x.as_str()?.parse().ok())
                .context("琴谱速度格式无效")?,
        };
        ensure!(bpm.is_finite() && bpm > 0., "琴谱 BPM 必须大于 0");
        let mut notes = vec![];
        for n in v["songNotes"]
            .as_array()
            .context("未找到 songNotes，请选择光遇琴谱 TXT")?
        {
            let mut layer = 1;
            let k = if let Some(s) = n["key"].as_str() {
                let num = match s.split_once("Key") {
                    Some((prefix, rest))
                        if prefix.is_empty()
                            || (prefix.len() == 1 && prefix.as_bytes()[0].is_ascii_digit()) =>
                    {
                        if !prefix.is_empty() {
                            layer = prefix.as_bytes()[0] - b'0';
                        }
                        rest
                    }
                    _ if strict => bail!("无法识别按键 {s}"),
                    _ => s,
                };
                ensure!(num.bytes().all(|c| c.is_ascii_digit()), "无法识别按键 {s}");
                num.parse::<usize>().ok()
            } else {
                ensure!(!strict, "无法识别琴谱按键");
                n["key"].as_u64().and_then(|v| usize::try_from(v).ok())
            }
            .context("无法识别琴谱按键")?;
            ensure!(k < 15, "琴谱按键 {k} 超出 15 键范围");
            let ms = n["time"]
                .as_i64()
                .or_else(|| n["time"].as_str()?.parse().ok())
                .or_else(|| {
                    let x = n["time"].as_f64()?;
                    (x >= 0. && x < i64::MAX as f64 && x.fract() == 0.).then_some(x as i64)
                })
                .context("音符时间无效")?;
            ensure!(ms >= 0, "音符时间不能为负");
            notes.push((ms, k, layer));
        }
        ensure!(!notes.is_empty(), "琴谱中没有音符");
        ensure!(
            !strict || notes.windows(2).all(|w| w[0].0 <= w[1].0),
            "音符时间必须递增"
        );
        notes.sort();
        songs.push((
            Song {
                name: v["name"].as_str().unwrap_or_default().into(),
                author: v["author"].as_str().unwrap_or_default().into(),
                pitch_level,
                bpm,
                notes,
            },
            bits,
        ));
    }
    Ok(songs)
}
pub fn preview(song: &Song, limit: usize) -> String {
    let mut out = String::new();
    let split = song.has_parts();
    let mut used = 0;
    for (i, c) in song.notes.chunk_by(|a, b| a.0 == b.0).enumerate() {
        if i >= limit {
            out.push('…');
            break;
        }
        let names = if split {
            let part = |layer| {
                let digits = c
                    .iter()
                    .rev()
                    .filter(|n| n.2 == layer)
                    .map(|n| DEGREES[n.1])
                    .collect::<Vec<_>>()
                    .join(" ");
                if digits.is_empty() {
                    "–".to_owned()
                } else {
                    digits
                }
            };
            format!("旋律 {}  和弦 {}", part(1), part(2))
        } else {
            let digits = c.iter().map(|v| DEGREES[v.1]).collect::<Vec<_>>().join(" ");
            if c.len() > 1 {
                format!("[{digits}]")
            } else {
                digits
            }
        };
        let cell = format!(
            "{:6.2}s {names:<4}  ",
            (c[0].0 - song.notes[0].0) as f64 / 1000.
        );
        if used + cell.len() > 78 && used > 0 {
            out.push('\n');
            used = 0
        }
        out.push_str(&cell);
        used += cell.len();
    }
    out
}

/// Validate every song. Report first-song statistics for API compatibility.
pub fn verify(raw: &[u8]) -> Result<serde_json::Value> {
    let encoding = match raw {
        [255, 254, ..] => "UTF-16LE(BOM)",
        [254, 255, ..] => "UTF-16BE(BOM)",
        [239, 187, 191, ..] => "UTF-8(BOM)",
        _ => {
            std::str::from_utf8(raw)?;
            "UTF-8"
        }
    };
    let (song, _) = parse(raw, true)?.remove(0);
    let mut events = usize::from(song.notes[0].0 > 0);
    let mut polyphony = 0;
    for group in song.notes.chunk_by(|a, b| a.0 == b.0) {
        events += 1;
        // One physical key can occur on several source layers.
        let keys = group.iter().fold(0u16, |bits, n| bits | (1 << n.1));
        polyphony = polyphony.max(keys.count_ones());
    }
    let keys = song
        .notes
        .iter()
        .map(|p| p.1)
        .collect::<std::collections::BTreeSet<_>>();
    Ok(serde_json::json!({
        "name": song.name, "encoding":encoding, "noteCount":song.notes.len(),
        "eventCount":events, "polyphony":polyphony, "durationMs":song.notes.last().unwrap().0,
        "keysUsed":keys,
    }))
}
