use crate::render;
use anyhow::{Context, Result, bail, ensure};
use m2sky_core::{self as core, Options, timing::TempoSummary};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, clap::ValueEnum)]
pub enum ImageMode {
    Keys,
    Numbers,
    Both,
}

impl ImageMode {
    fn formats(self) -> &'static [(bool, &'static str)] {
        const KEYS: (bool, &str) = (false, "格子谱");
        const NUMBERS: (bool, &str) = (true, "简谱");
        match self {
            Self::Keys => &[KEYS],
            Self::Numbers => &[NUMBERS],
            Self::Both => &[KEYS, NUMBERS],
        }
    }
}

#[derive(Clone, Debug)]
pub struct Job {
    pub input: PathBuf,
    pub out: Option<PathBuf>,
    pub folder: Option<PathBuf>,
    pub opts: Options,
    pub ppq: i32,
    pub length: core::midi::NoteLength,
    pub verify: bool,
    pub preview: bool,
    pub png: bool,
    pub png_only: bool,
    pub mode: ImageMode,
    pub image: render::Layout,
    pub gui: bool,
    pub force: bool,
}
pub struct Done {
    pub summary: String,
    pub details: String,
    pub paths: Vec<PathBuf>,
    pub warning: bool,
}
pub fn ext(p: &Path) -> String {
    p.extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase()
}
pub fn supported(p: &Path) -> bool {
    matches!(ext(p).as_str(), "mid" | "midi" | "txt")
}
fn basename(p: &Path) -> String {
    p.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
fn write_file(
    input: &Path,
    path: &Path,
    data: &[u8],
    unique: bool,
    force: bool,
) -> Result<PathBuf> {
    let mut target = path.to_owned();
    for n in 2..=10000 {
        if force && target.exists() {
            ensure!(
                input.canonicalize()? != target.canonicalize()?,
                "输出不能覆盖输入文件"
            );
        }
        // Use a sibling file when replacing a result, never truncate a linked source.
        let pending = if force {
            target.with_file_name(format!(".m2sky-{}-{n}.tmp", std::process::id()))
        } else {
            target.clone()
        };
        let mut file = match fs::File::create_new(&pending) {
            Ok(f) => f,
            Err(e) if unique && e.kind() == std::io::ErrorKind::AlreadyExists => {
                target = path.with_file_name(format!("{} ({n}).{}", basename(path), ext(path)));
                continue;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                if force {
                    continue;
                }
                bail!("输出已存在 {}，请改名或使用 --force", target.display());
            }
            Err(e) => return Err(e).with_context(|| format!("无法写入 {}", target.display())),
        };
        if let Err(e) = file.write_all(data).and_then(|_| file.flush()) {
            drop(file);
            let _ = fs::remove_file(&pending);
            return Err(e).context("保存失败，请检查磁盘空间");
        }
        drop(file);
        if force && let Err(e) = fs::rename(&pending, &target) {
            let _ = fs::remove_file(&pending);
            return Err(e).with_context(|| format!("无法替换 {}", target.display()));
        }
        return Ok(target);
    }
    bail!("同名文件过多，请更换输出目录")
}
impl Job {
    /// A single imported TXT can represent a batch. Return None before any
    /// output is written so the window can wait for an explicit click.
    pub fn run(&self, confirmed: bool) -> Result<Option<Done>> {
        let input = &self.input;
        let reverse = ext(input) == "txt";
        let meta =
            fs::metadata(input).with_context(|| format!("找不到文件 {}", input.display()))?;
        ensure!(
            meta.is_file() && meta.len() <= 128 * 1024 * 1024,
            "请选择 128 MB 以内的 MIDI 或 TXT 文件"
        );
        let data = fs::read(input).context("读取文件失败")?;
        let suffix = if self.png_only {
            "png"
        } else if reverse {
            "mid"
        } else {
            "txt"
        };
        let mut dest = self.out.clone().unwrap_or_else(|| {
            let p = if reverse && !self.png_only && !self.gui {
                input.with_file_name(format!("{}-restored.mid", basename(input)))
            } else {
                input.with_extension(suffix)
            };
            if let Some(folder) = &self.folder {
                folder.join(p.file_name().unwrap())
            } else {
                p
            }
        });
        if !self.gui && dest.exists() {
            ensure!(
                input.canonicalize()? != dest.canonicalize()?,
                "输出不能覆盖输入文件"
            );
        }
        if ext(&dest) != suffix && !(suffix == "mid" && ext(&dest) == "midi") {
            dest.as_mut_os_string().push(format!(".{suffix}"))
        }
        let mut paths = vec![];
        let mut detail = String::new();
        let mut warning = false;
        let mut summary;
        let (songs, tempo, rhythm) = if reverse {
            let songs = core::decode(&data)?;
            if !confirmed && songs.len() > 1 {
                return Ok(None);
            }
            let s = &songs[0];
            summary = format!(
                "{} 个音符  ·  TXT 时间网格 {} ms/格",
                s.notes.len(),
                number(60000. / s.bpm)
            );
            if !self.png_only {
                use core::midi::NoteLength;
                let bytes =
                    core::midi::to_midi_with_length(s, self.opts.root, self.ppq, self.length)?;
                let length = match self.length {
                    NoteLength::Auto => "自动（四分之一谱面拍，至少 100 ms，同键重奏截短）".into(),
                    NoteLength::Milliseconds(ms) => format!("{ms} ms"),
                    NoteLength::Beats(b) => format!("{b} 拍"),
                };
                paths.push(write_file(input, &dest, &bytes, self.gui, self.force)?);
                detail.push_str(&format!(
                    "琴谱 → MIDI    {summary}\nPPQ {}   音长 {length}\n",
                    self.ppq
                ));
                if songs.len() > 1 {
                    detail.push_str("多曲目琴谱只还原第一首，图片包含所有曲目。\n");
                    warning = true;
                }
            }
            (songs, None, None)
        } else {
            let (song, r) = core::convert(&data, &self.opts, &basename(input))?;
            let tempo = tempo_label(&r.tempo);
            summary = format!(
                "{} 个音符  ·  移调 {:+}  ·  旋律保留 {:.1}%",
                song.notes.len(),
                r.transpose,
                100. * r.kept as f64 / r.melody as f64
            );
            detail.push_str(&format!("MIDI → 光遇 15 键    {summary}\n{tempo}"));
            if has_tempo_range(&r.tempo) {
                detail.push_str(&format!(
                    "    速度范围 {}–{} BPM",
                    number(r.tempo.min),
                    number(r.tempo.max)
                ));
            }
            detail.push_str(&format!(
                "    TXT 时间网格 {} ms/格\n音域 {}–{}    定调 {}\n源音符 {}    跳过鼓音 {}    精确 {}    折叠 {}    吸附 {}\n合并 {}    超复音丢弃 {}    虚音 {}    可弹性 {:.1}%    主旋律 {}/{}\n",
                r.unit, self.opts.root, self.opts.root + 24, song.pitch_level,
                r.src, r.drums, r.exact, r.octave, r.snapped, r.merged, r.dropped,
                r.virtual_count, 100. * r.playable as f64 / r.melody as f64, r.kept, r.melody
            ));
            detail.push_str(&format!(
                "量化后网格对齐的最大偏差 {} ms{}\n",
                r.max_drift_ms,
                if self.opts.low_drift && self.opts.grid > 0. {
                    "（低漂移）"
                } else {
                    ""
                }
            ));
            if !r.grid_ok {
                warning = true;
                detail.push_str(
                    "时间间隔不规则，SkyStudio 可能拒绝导入。可改用 0.25 拍网格或指定恒速。\n",
                );
            }
            if !self.png_only {
                let bytes = core::encode(&song, &self.opts)?;
                let out = write_file(input, &dest, &bytes, self.gui, self.force)?;
                if self.verify {
                    let check = core::decode(&fs::read(&out)?)?;
                    ensure!(
                        check.len() == 1 && check[0] == song,
                        "格式自检失败，回读音符与谱面不一致"
                    );
                    let chords = song.notes.chunk_by(|a, b| a.0 == b.0);
                    let max = chords.clone().map(|v| v.len()).max().unwrap_or(0);
                    let count = chords.count() + usize::from(song.notes[0].0 > 0);
                    let mut used = song.notes.iter().map(|v| v.1).collect::<Vec<_>>();
                    used.sort();
                    used.dedup();
                    detail.push_str(&format!("回读自检通过    {}    {} 个事件    最大复音 {}    时长 {:.1} 秒\n使用键位 {:?}\n",self.opts.encoding,count,max,song.notes.last().unwrap().0 as f64/1000.,used));
                }
                paths.push(out);
            }
            (vec![song], Some(tempo), Some(r.rhythm))
        };
        if songs[0].has_parts() {
            let notes = &songs[0].notes;
            let chords = notes.iter().filter(|n| n.2 == 2).count();
            detail.push_str(&format!(
                "声部    旋律 {} 音（1Key）    和弦 {} 音（2Key）\n",
                notes.len() - chords,
                chords
            ));
        }
        if self.png || self.png_only {
            let explicit_png = self.png_only && self.out.is_some();
            let mut counts = Vec::new();
            for &(numbers, label) in self.mode.formats() {
                let base = if explicit_png && !matches!(self.mode, ImageMode::Both) {
                    dest.clone()
                } else {
                    dest.with_file_name(format!("{}_{label}.png", basename(&dest)))
                };
                let mut pages = 0;
                for song in &songs {
                    self.image
                        .draw(
                            song,
                            numbers,
                            &self.opts.name,
                            tempo.as_deref(),
                            rhythm.as_ref(),
                            |png, total| {
                                pages += 1;
                                let p = if total > 1 || songs.len() > 1 {
                                    base.with_file_name(format!("{}-{pages}.png", basename(&base)))
                                } else {
                                    base.clone()
                                };
                                paths.push(write_file(input, &p, png, self.gui, self.force)?);
                                Ok(())
                            },
                        )
                        .with_context(|| {
                            if paths.is_empty() {
                                "图片导出失败".to_owned()
                            } else {
                                format!(
                                    "图片导出失败，已写出 {} 个文件，首个为 {}",
                                    paths.len(),
                                    paths[0].display()
                                )
                            }
                        })?;
                }
                counts.push(format!("{label} {pages} 张"));
            }
            summary = format!("{} 首  ·  {}", songs.len(), counts.join("  ·  "));
            detail.push_str(&format!("PNG    {summary}    {} 倍\n", self.image.scale));
        }
        if self.preview {
            detail.push_str("\n简谱预览\n");
            detail.push_str(&core::preview(
                &songs[0],
                if self.gui { 128 } else { usize::MAX },
            ));
            detail.push('\n');
        }
        for p in &paths {
            detail.push_str(&format!("\n已写出  {}", p.display()));
        }
        Ok(Some(Done {
            summary,
            details: detail,
            paths,
            warning,
        }))
    }
}
pub(crate) fn number(n: f64) -> String {
    format!("{n:.2}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_owned()
}

fn has_tempo_range(tempo: &TempoSummary) -> bool {
    number(tempo.min) != number(tempo.max)
}

fn tempo_label(tempo: &TempoSummary) -> String {
    let bpm = number(tempo.initial);
    if tempo.forced {
        format!("强制恒速 {bpm} BPM")
    } else if has_tempo_range(tempo) {
        format!("起始 {bpm} BPM（变速）")
    } else {
        format!("{bpm} BPM")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiny_tempo_changes_do_not_display_a_duplicate_range() {
        let tempo = TempoSummary {
            initial: 60_000_000. / 612245.,
            min: 60_000_000. / 612246.,
            max: 60_000_000. / 612245.,
            forced: false,
        };
        assert!(!has_tempo_range(&tempo));
        assert_eq!(tempo_label(&tempo), "98 BPM");
    }

    #[test]
    fn tempo_label_uses_the_midi_beat_even_for_sixteenth_notes() {
        let events = vec![
            (0, 144, 60, 100),
            (120, 128, 60, 0),
            (120, 144, 62, 100),
            (240, 128, 62, 0),
        ];
        let bytes = core::midi::write_events(events, 480, 0, 612245).unwrap();
        let (song, report) = core::convert(&bytes, &Options::default(), "test").unwrap();
        assert_eq!(report.unit, 153);
        assert_eq!(song.bpm, 60000. / 153.);
        assert_eq!(tempo_label(&report.tempo), "98 BPM");
    }
}
