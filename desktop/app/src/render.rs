//! Draw bounded strips with GDI and feed a single PNG stream per song or requested page.
use crate::jobs::number;
use anyhow::{Result, bail, ensure};
use m2sky_core::{DEGREES, Song, gap};
use std::io::Write;
use std::{collections::BTreeMap, ptr::null_mut};
use windows_sys::Win32::{Foundation::RECT, Graphics::Gdi::*};

#[derive(Clone, Debug)]
pub struct Layout {
    pub numbers: bool,
    pub scale: f64,
    pub light: bool,
    pub cols: usize,
    pub beats: usize,
    pub bar: usize,
    pub rows: usize,
    pub legend: bool,
    pub bar_numbers: bool,
    pub meta: bool,
}
struct Surface {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    ptr: *mut u8,
    w: i32,
    h: i32,
    scale: f64,
    fonts: BTreeMap<(i32, bool), HFONT>,
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bitmap);
            for font in self.fonts.values() {
                DeleteObject(*font);
            }
            DeleteDC(self.dc);
        }
    }
}
impl Surface {
    fn new(w: i32, h: i32, scale: f64) -> Result<Self> {
        ensure!(
            w > 0 && h > 0 && w as i64 * h as i64 <= 60_000_000,
            "图片过大，请减少每页行数、列数或缩放倍数"
        );
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            ensure!(!dc.is_null(), "无法创建设备上下文");
            let mut info = BITMAPINFO::default();
            info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = w;
            info.bmiHeader.biHeight = -h;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            let mut bits = null_mut();
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bitmap.is_null() {
                DeleteDC(dc);
                bail!("无法分配图片内存，建议分页导出")
            }
            let old = SelectObject(dc, bitmap);
            if old.is_null() {
                DeleteObject(bitmap);
                DeleteDC(dc);
                bail!("无法初始化图片")
            }
            SetBkMode(dc, TRANSPARENT as i32);
            Ok(Self {
                dc,
                bitmap,
                old,
                ptr: bits.cast(),
                w,
                h,
                scale,
                fonts: BTreeMap::new(),
            })
        }
    }
    fn rect(&self, x: f64, y: f64, w: f64, h: f64) -> RECT {
        let dim = |v: f64| (v * self.scale).round() as i32;
        RECT {
            left: dim(x),
            top: dim(y),
            right: dim(x + w).max(dim(x) + 1),
            bottom: dim(y + h).max(dim(y) + 1),
        }
    }
    fn fill(&self, x: f64, y: f64, w: f64, h: f64, gray: u32) {
        let rect = self.rect(x, y, w, h);
        unsafe {
            SetDCBrushColor(self.dc, gray * 0x10101);
            FillRect(self.dc, &rect, GetStockObject(DC_BRUSH));
        }
    }
    fn text(&mut self, area: [f64; 4], size: f64, gray: u32, center: bool, s: &str) {
        let [x, y, w, h] = area;
        if w <= 0. {
            return;
        }
        let mut rect = self.rect(x, y, w, h);
        let buf: Vec<_> = s.encode_utf16().collect();
        let px = (size * self.scale).round().max(1.) as i32;
        let bold = size >= 14.;
        unsafe {
            let font = self.fonts.entry((px, bold)).or_insert_with(|| {
                CreateFontW(
                    -px,
                    0,
                    0,
                    0,
                    if bold { 650 } else { 400 },
                    0,
                    0,
                    0,
                    DEFAULT_CHARSET as u32,
                    0,
                    0,
                    ANTIALIASED_QUALITY as u32,
                    0,
                    windows_sys::w!("Microsoft YaHei UI"),
                )
            });
            let prev = SelectObject(self.dc, *font);
            SetTextColor(self.dc, gray * 0x10101);
            let style = if center {
                DT_CENTER
            } else {
                DT_LEFT | DT_END_ELLIPSIS
            };
            DrawTextW(
                self.dc,
                buf.as_ptr(),
                buf.len() as i32,
                &mut rect,
                DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | style,
            );
            SelectObject(self.dc, prev);
        }
    }
    fn write_pixels(&self, sink: &mut impl Write) -> Result<()> {
        // The palette is grayscale. Take one channel from each BGRA pixel.
        unsafe {
            GdiFlush();
        }
        let b =
            unsafe { std::slice::from_raw_parts(self.ptr, self.w as usize * self.h as usize * 4) };
        let gray: Vec<u8> = b.as_chunks::<4>().0.iter().map(|v| v[0]).collect();
        sink.write_all(&gray)?;
        Ok(())
    }
}
impl Layout {
    pub fn draw(
        &self,
        song: &Song,
        title: &str,
        tempo_label: Option<&str>,
        mut save: impl FnMut(&[u8], usize) -> Result<()>,
    ) -> Result<()> {
        let s = self.scale;
        ensure!(
            s.is_finite() && s > 0. && s <= 16.,
            "缩放倍数应大于 0 且不超过 16"
        );
        ensure!(self.bar > 0, "每小节拍数必须大于 0");
        let mut times: Vec<_> = song.notes.iter().map(|n| n.0).collect();
        times.dedup();
        let beat = 60000. / song.bpm;
        let mut cell = gap(&times) as f64;
        // Some SkyStudio files round each fractional grid position to whole
        // milliseconds. Recover that spacing instead of inventing empty cells.
        if song.has_parts()
            && cell < 50.
            && beat >= 50.
            && times.iter().all(|t| {
                let dt = (t - times[0]) as f64;
                (dt - (dt / beat).round() * beat).abs() <= 1.
            })
        {
            cell = beat;
        }
        if cell == 0. {
            cell = beat;
        }
        if times.len() > 1 && cell < 50. {
            let mut distances: Vec<_> = times.windows(2).map(|w| w[1] - w[0]).collect();
            distances.sort_unstable();
            let typical = distances[(distances.len() - 1) / 2] as f64;
            if typical >= 4. * cell {
                cell = typical.min(250.)
            }
        }
        cell = cell.max(beat / 16.);
        let cpb = (beat / cell).round_ties_even().max(1.) as usize;
        let cols = if self.beats > 0 {
            self.beats.saturating_mul(cpb)
        } else if self.cols > 0 {
            self.cols
        } else {
            8
        };
        ensure!(cols <= 4096, "单行列数过多，请减少每行拍数或列数");
        let bars = cpb.saturating_mul(self.bar);
        let mut count = 0;
        let split = self.numbers && song.has_parts();
        let mut grid = BTreeMap::new();
        for notes in song.notes.chunk_by(|a, b| a.0 == b.0) {
            let col =
                (((notes[0].0 - times[0]) as f64 / cell).round_ties_even() as usize).max(count);
            ensure!(col < 2_000_000, "乐谱留白过长，请检查琴谱时间");
            let mut upper = Vec::new();
            let mut lower = Vec::new();
            for &(_, key, layer) in notes {
                if split && layer == 2 {
                    lower.push(key);
                } else {
                    upper.push(key);
                }
            }
            upper.dedup();
            lower.dedup();
            if split {
                upper.reverse();
                lower.reverse();
            }
            grid.insert(col, (upper, lower));
            count = col + 1;
        }
        let n = count.div_ceil(cols);
        let rows = if self.rows == 0 { n } else { self.rows.min(n) };
        let pages = n.div_ceil(rows);
        ensure!(pages <= 2048, "图片超过 2048 页，请调整分页或检查输入");
        let (bg, fg, line, dim, rule) = if self.light {
            (255, 0, 95, 110, 20)
        } else {
            (0, 255, 120, 150, 235)
        };
        let (step, space) = if self.numbers { (36., 0.) } else { (59., 4.) };
        let bar_label = if self.bar_numbers { 34. } else { 0. };
        let label = bar_label + if split { 26. } else { 0. };
        let legend = self.legend && !self.numbers;
        let head = if legend {
            72.
        } else if self.meta {
            55.5
        } else {
            0.
        };
        let width = 32. + (label + step * cols as f64 - space).max(if legend { 110. } else { 0. });
        let left = 16. + label;
        let foot = if pages > 1 { 18. } else { 0. };
        let stroke = (s * 0.75).round().max(1.) / s;
        for page in 0..pages {
            let start = page * rows;
            // Each part has a shared baseline across the row. Chord-only
            // beats must leave the melody lane empty, even at a page break.
            let (heights, offsets): (Vec<f64>, Vec<f64>) = (start..(start + rows).min(n))
                .map(|r| {
                    if !self.numbers {
                        return (33., 0.);
                    }
                    let (mut upper, mut lower) = (1, 1);
                    for (_, (a, b)) in grid.range(r * cols..(r + 1) * cols) {
                        upper = upper.max(a.len());
                        lower = lower.max(b.len());
                    }
                    if split {
                        let offset = 13.5 * upper as f64 + 3.;
                        (offset + 13.5 * lower as f64, offset)
                    } else {
                        (13.5 * upper.max(2) as f64, 0.)
                    }
                })
                .unzip();
            let height = 32. + head + foot + heights.iter().map(|&v| v + 9.).sum::<f64>();
            let (w, h) = ((width * s).ceil() as i32, (height * s).ceil() as i32);
            ensure!(
                w > 0 && h > 0 && h < i32::MAX && w <= 65535,
                "图片尺寸过大，请降低缩放倍数或减少列数"
            );
            let mut data = Vec::new();
            let mut encoder = png::Encoder::new(&mut data, w as u32, h as u32);
            encoder.set_color(png::ColorType::Grayscale);
            encoder.set_depth(png::BitDepth::Eight);
            encoder.set_compression(png::Compression::Fast);
            let mut writer = encoder.write_header()?;
            let mut stream = writer.stream_writer()?;
            // Split only in the gap between rows. Use absolute pixel boundaries
            // so fractional scale factors cannot accumulate rounding errors.
            let mut top = 0;
            let mut first_row = 0;
            let mut row_y = 16. + head;
            for (r, &rh) in heights.iter().enumerate() {
                let next_y = row_y + rh + 9.;
                let last_row = r + 1 == heights.len();
                let bottom = if last_row {
                    h
                } else {
                    ((next_y - 4.5) * s).round() as i32
                };
                if !last_row && bottom - top < 1024 {
                    row_y = next_y;
                    continue;
                }
                let mut im = Surface::new(w, bottom - top, s)?;
                im.fill(0., 0., width + 1. / s, (bottom - top + 1) as f64 / s, bg);
                if first_row == 0 {
                    if self.meta {
                        let area = width - left - 16. - if legend { 120. } else { 0. };
                        let time = (times.last().unwrap() - times[0]) / 1000;
                        // A standalone TXT stores the grid rate, not the MIDI tempo.
                        let speed = tempo_label
                            .map(|s| format!("{s}   ·   "))
                            .unwrap_or_default();
                        let extra = if tempo_label.is_none() || cell > beat + 1e-6 {
                            format!("   ·   约 {} ms/格", number(cell))
                        } else {
                            String::new()
                        };
                        let pitch = if song.pitch_level == 0 {
                            "C 调".to_owned()
                        } else {
                            format!("定调 +{}", song.pitch_level)
                        };
                        let info = format!(
                            "{speed}{} 音   ·   {}:{:02}{}   ·   {}",
                            song.notes.len(),
                            time / 60,
                            time % 60,
                            extra,
                            pitch
                        );
                        im.text(
                            [left, 14., area, 23.],
                            15.,
                            fg,
                            false,
                            if title.is_empty() { &song.name } else { title },
                        );
                        im.text([left, 40., area, 16.], 9., dim, false, &info);
                    }
                    if legend {
                        for (k, deg) in DEGREES.iter().enumerate() {
                            let x = width - 126. + (k % 5) as f64 * 22.;
                            let y = 16. + (k / 5) as f64 * 22.;
                            im.fill(x, y, 22., 22., line);
                            im.fill(
                                x + stroke,
                                y + stroke,
                                22. - 2. * stroke,
                                22. - 2. * stroke,
                                bg,
                            );
                            im.text([x, y, 22., 22.], 10., dim, true, deg);
                        }
                    }
                }
                let mut y = next_y
                    - heights[first_row..=r].iter().map(|rh| rh + 9.).sum::<f64>()
                    - top as f64 / s;
                for (r, &rh) in heights.iter().enumerate().take(r + 1).skip(first_row) {
                    let first = (start + r) * cols;
                    let last = (first + cols).min(count);
                    if self.bar_numbers {
                        im.text(
                            [16., y, bar_label, rh],
                            7.5,
                            dim,
                            false,
                            &format!("[{}]", first / bars + 1),
                        );
                    }
                    if split {
                        for (dy, name) in [(0., "旋律"), (offsets[r], "和弦")] {
                            im.text([left - 26., y + dy, 26., 13.5], 8., dim, false, name);
                        }
                    }
                    for c in first..=last {
                        let x = left + (c - first) as f64 * step;
                        if c % bars == 0 || c == last {
                            im.fill(x - space / 2. - 0.5, y - 3., stroke, 6. + rh, rule);
                        }
                        if c == last {
                            break;
                        }
                        let cell = grid.get(&c);
                        if self.numbers {
                            if let Some((upper, lower)) = cell {
                                for (dy, keys) in [(0., upper), (offsets[r], lower)] {
                                    for (i, &k) in keys.iter().enumerate() {
                                        im.text(
                                            [x, y + dy + i as f64 * 13.5, 36., 13.5],
                                            10.,
                                            fg,
                                            true,
                                            DEGREES[k],
                                        );
                                    }
                                }
                            }
                        } else {
                            let keys = cell.map_or(&[][..], |(keys, _)| keys.as_slice());
                            im.fill(x, y, 55., 33., line);
                            for k in 0..15 {
                                let xx = x + (k % 5) as f64 * 11. + stroke;
                                let yy = y + (k / 5) as f64 * 11. + stroke;
                                im.fill(
                                    xx,
                                    yy,
                                    11. - 2. * stroke,
                                    11. - 2. * stroke,
                                    if keys.contains(&k) { fg } else { bg },
                                );
                            }
                        }
                    }
                    y += rh + 9.;
                }
                if last_row && pages > 1 {
                    im.text(
                        [0., height - 32. - top as f64 / s, width, 14.],
                        7.5,
                        dim,
                        true,
                        &format!("{} / {}", page + 1, pages),
                    );
                }
                im.write_pixels(&mut stream)?;
                first_row = r + 1;
                row_y = next_y;
                top = bottom;
            }
            stream.finish()?;
            writer.finish()?;
            save(&data, pages)?;
        }
        Ok(())
    }
}
