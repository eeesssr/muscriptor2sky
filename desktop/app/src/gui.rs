use crate::{
    jobs::{ImageMode, Job, ext, supported},
    render::Layout,
};
use anyhow::{Context, Result, ensure};
use m2sky_core::Options;
use serde::{Deserialize, Serialize};
use slint::{
    ComponentHandle,
    winit_030::{EventResult, WinitWindowAccessor, winit::event::WindowEvent},
};
use std::{cell::RefCell, fs, path::PathBuf, rc::Rc, time::Duration};
slint::include_modules!();

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Preferences {
    folder: String,
    format: i32,
    theme: i32,
    auto_update: bool,
    auto_convert: bool,
    trans: i32,
    pitch: i32,
    encoding: i32,
    base: String,
    tempo: String,
    grid: String,
    low_drift: bool,
    poly: String,
    bits: String,
    ppq: String,
    length: String,
    verify: bool,
    preview: bool,
    use_virtual: bool,
    scale: String,
    #[serde(default)]
    layout_revision: u8,
    rows: String,
    cols: String,
    beats: String,
    bar: String,
    light: bool,
    legend: bool,
    bar_nums: bool,
    meta: bool,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            folder: String::new(),
            format: 0,
            theme: 0,
            auto_update: true,
            auto_convert: false,
            trans: 0,
            pitch: 0,
            encoding: 0,
            base: "60".into(),
            tempo: "".into(),
            grid: "0.25".into(),
            low_drift: false,
            poly: "0".into(),
            bits: "16".into(),
            ppq: "480".into(),
            length: String::new(),
            verify: true,
            preview: false,
            use_virtual: false,
            scale: "2".into(),
            layout_revision: 3,
            rows: "0".into(),
            cols: "8".into(),
            beats: "0".into(),
            bar: String::new(),
            light: false,
            legend: true,
            bar_nums: true,
            meta: true,
        }
    }
}
fn prefs_file() -> Option<PathBuf> {
    Some(
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("m2sky")
            .join("preferences.json"),
    )
}
impl Preferences {
    fn read(w: &MainWindow) -> Self {
        Self {
            folder: w.get_folder().to_string(),
            format: w.get_opt_format(),
            theme: w.get_opt_theme(),
            auto_update: w.get_auto_update(),
            auto_convert: w.get_auto_convert(),
            trans: w.get_opt_trans(),
            pitch: w.get_opt_pitch(),
            encoding: w.get_opt_encoding(),
            base: w.get_opt_base().to_string(),
            tempo: w.get_opt_tempo().to_string(),
            grid: w.get_opt_grid().to_string(),
            low_drift: w.get_opt_low_drift(),
            poly: w.get_opt_poly().to_string(),
            bits: w.get_opt_bits().to_string(),
            ppq: w.get_opt_ppq().to_string(),
            length: w.get_opt_length().to_string(),
            verify: w.get_opt_verify(),
            preview: w.get_opt_preview(),
            use_virtual: w.get_opt_virtual(),
            scale: w.get_opt_scale().to_string(),
            layout_revision: 3,
            rows: w.get_opt_rows().to_string(),
            cols: w.get_opt_cols().to_string(),
            beats: w.get_opt_beats().to_string(),
            bar: w.get_opt_bar().to_string(),
            light: w.get_opt_light(),
            legend: w.get_opt_legend(),
            bar_nums: w.get_opt_bar_nums(),
            meta: w.get_opt_meta(),
        }
    }
    fn show(&self, w: &MainWindow) {
        w.set_auto_update(self.auto_update);
        w.set_auto_convert(self.auto_convert);
        w.set_folder(self.folder.as_str().into());
        w.set_opt_format(self.format.clamp(0, 5));
        w.set_opt_theme(self.theme.clamp(0, 2));
        w.set_opt_trans(self.trans.clamp(0, 1));
        w.set_opt_pitch(self.pitch.clamp(0, 11));
        w.set_opt_encoding(self.encoding.clamp(0, 2));
        w.set_opt_base(self.base.as_str().into());
        w.set_opt_tempo(self.tempo.as_str().into());
        w.set_opt_grid(self.grid.as_str().into());
        w.set_opt_low_drift(self.low_drift);
        w.set_opt_poly(self.poly.as_str().into());
        w.set_opt_bits(self.bits.as_str().into());
        w.set_opt_ppq(self.ppq.as_str().into());
        let old_length = self.layout_revision < 3 && self.length == "0.25";
        w.set_opt_length(if old_length { "" } else { self.length.as_str() }.into());
        w.set_opt_verify(self.verify);
        w.set_opt_preview(self.preview);
        w.set_opt_virtual(self.use_virtual);
        w.set_opt_scale(self.scale.as_str().into());
        // The original GUI persisted its automatic 8-row page break even
        // when the user never visited the export settings. Migrate once.
        let old_default =
            self.layout_revision == 0 && self.rows == "8" && self.cols == "0" && self.beats == "0";
        w.set_opt_rows(if old_default { "0" } else { &self.rows }.into());
        w.set_opt_cols(
            if self.layout_revision == 0 && self.cols == "0" {
                "8"
            } else {
                &self.cols
            }
            .into(),
        );
        w.set_opt_beats(self.beats.as_str().into());
        // Old installations persisted "4" even when the field was never touched.
        w.set_opt_bar(
            if self.layout_revision < 2 && self.bar == "4" {
                ""
            } else {
                self.bar.as_str()
            }
            .into(),
        );
        w.set_opt_light(self.light);
        w.set_opt_legend(self.legend);
        w.set_opt_bar_nums(self.bar_nums);
        w.set_opt_meta(self.meta);
        theme(w, w.get_opt_theme());
    }
    fn save(&self) -> Result<()> {
        if let Some(path) = prefs_file() {
            fs::create_dir_all(path.parent().unwrap())?;
            fs::write(path, serde_json::to_vec_pretty(self)?)?;
        }
        Ok(())
    }
    fn job(&self, w: &MainWindow) -> Result<Job> {
        let rev = w.get_reverse();
        let image = self.format > 0;
        let only = self.format >= 3;
        let num = |s: &str, title: &str| -> Result<f64> {
            let x = s
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|n| n.is_finite() && *n >= 0.)
                .with_context(|| format!("{title}应为非负数"))?;
            Ok(x)
        };
        let int = |s: &str, title: &str| -> Result<usize> {
            s.trim()
                .parse()
                .with_context(|| format!("{title}应为非负整数"))
        };
        let root = if rev && only {
            60
        } else {
            int(&self.base, "最低键")?
        };
        ensure!(root <= 103, "最低键应为 0 至 103");
        let bpm = if rev || self.tempo.trim().is_empty() {
            None
        } else {
            Some(num(&self.tempo, "恒速 BPM")?)
        };
        ensure!(bpm != Some(0.), "恒速 BPM 必须大于 0，留空可保留原速度");
        let bits = if rev || only {
            16
        } else {
            int(&self.bits, "每页拍数")?
        };
        ensure!(
            (1..=i32::MAX as usize).contains(&bits),
            "每页拍数应为正整数"
        );
        let opts = Options {
            root: root as i32,
            transpose: if self.trans == 0 { "auto" } else { "none" }.into(),
            max_poly: if rev {
                0
            } else {
                int(&self.poly, "复音上限")?
            },
            low_drift: !rev && self.low_drift,
            include_rhythm: image,
            grid: if rev {
                0.25
            } else {
                num(&self.grid, "网格")?
            },
            bpm,
            pitch_level: self.pitch,
            virtual_notes: self.use_virtual,
            name: w.get_song_name().trim().into(),
            author: w.get_author().trim().into(),
            arranged: w.get_arranged().trim().into(),
            transcribed: w.get_transcribed().trim().into(),
            bits_per_page: bits as i32,
            encoding: ["utf-16", "utf-8", "utf-8-sig"][self.encoding as usize].into(),
        };
        let ppq = if rev && !only {
            int(&self.ppq, "PPQ")?
        } else {
            480
        };
        let text = self.length.trim().to_ascii_lowercase();
        let length = if !rev || only || text.is_empty() {
            m2sky_core::midi::NoteLength::Auto
        } else if let Some(ms) = text.strip_suffix("ms") {
            m2sky_core::midi::NoteLength::from_options(None, Some(num(ms, "毫秒音长")?))?
        } else {
            m2sky_core::midi::NoteLength::from_options(Some(num(&text, "音长")?), None)?
        };
        ensure!((1..=32767).contains(&ppq), "PPQ 应为 1 至 32767");
        let render = Layout {
            light: self.light,
            legend: self.legend,
            meta: self.meta,
            bar_numbers: self.bar_nums,
            scale: if image {
                num(&self.scale, "缩放倍数")?
            } else {
                2.
            },
            cols: if image {
                int(&self.cols, "每行列数")?
            } else {
                0
            },
            rows: if image {
                int(&self.rows, "每张行数")?
            } else {
                0
            },
            bar: if image && !self.bar.trim().is_empty() {
                Some(int(&self.bar, "每小节拍数")?)
            } else {
                None
            },
            beats: if image {
                int(&self.beats, "每行拍数")?
            } else {
                0
            },
        };
        ensure!(
            render.scale > 0. && render.scale <= 16.,
            "缩放倍数应大于 0 且不超过 16"
        );
        ensure!(render.bar != Some(0), "每小节拍数必须大于 0");
        Ok(Job {
            input: PathBuf::new(),
            out: None,
            folder: (!self.folder.is_empty()).then(|| PathBuf::from(&self.folder)),
            opts,
            ppq: ppq as i32,
            length,
            verify: self.verify,
            preview: self.preview,
            png: image,
            png_only: only,
            mode: match self.format {
                2 | 4 => ImageMode::Numbers,
                5 => ImageMode::Both,
                _ => ImageMode::Keys,
            },
            image: render,
            gui: true,
            force: false,
        })
    }
}
fn system_dark() -> bool {
    use windows_sys::Win32::System::Registry::*;
    let mut data = 1u32;
    let mut n = 4u32;
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            windows_sys::w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            windows_sys::w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&mut data as *mut u32).cast(),
            &mut n,
        );
    }
    data == 0
}
fn theme(w: &MainWindow, mode: i32) {
    w.set_opt_theme(mode);
    let dark = match mode {
        1 => false,
        2 => true,
        _ => system_dark(),
    };
    w.invoke_theme_update(dark);
    w.window().with_winit_window(|window| {
        window.set_theme(match mode {
            1 => Some(slint::winit_030::winit::window::Theme::Light),
            2 => Some(slint::winit_030::winit::window::Theme::Dark),
            _ => None,
        })
    });
}
fn status(w: &MainWindow, code: i32, msg: &str, details: &str) {
    w.set_status(code);
    w.set_message(msg.into());
    w.set_details(details.into());
}
fn error(w: &MainWindow, msg: &str) {
    status(w, 2, msg, msg);
}
type Selection = Rc<RefCell<Vec<PathBuf>>>;

fn auto_start(enabled: bool, files: usize) -> bool {
    enabled && files == 1
}

fn load(w: &MainWindow, selection: &Selection, paths: Vec<PathBuf>) {
    if w.get_busy() {
        return;
    }
    w.set_page(0);
    if paths.iter().any(|p| !supported(p) || !p.is_file()) {
        error(w, "请导入有效的 .mid、.midi 或 SkyStudio .txt 文件");
        return;
    }
    if paths.is_empty() {
        w.set_reverse(false);
        w.set_file("".into());
        w.set_size_info("".into());
    } else {
        let reverse = ext(&paths[0]) == "txt";
        if paths.iter().any(|p| (ext(p) == "txt") != reverse) {
            error(w, "请将 MIDI 和 TXT 分成两批导入");
            return;
        }
        let n = paths.len();
        let bytes = paths
            .iter()
            .filter_map(|p| p.metadata().ok())
            .map(|m| m.len())
            .sum::<u64>();
        let name = paths[0].file_name().unwrap_or_default().to_string_lossy();
        w.set_file(
            if n == 1 {
                name.into_owned()
            } else {
                format!("{name} 等 {n} 个文件")
            }
            .into(),
        );
        w.set_size_info(
            format!(
                "{}   ·   {:.1} KB",
                if reverse { "SkyStudio 琴谱" } else { "MIDI" },
                bytes as f64 / 1024.
            )
            .into(),
        );
        w.set_reverse(reverse);
    }
    if !selection.borrow().is_empty() {
        w.invoke_clear_meta();
    }
    let count = paths.len();
    *selection.borrow_mut() = paths;
    status(
        w,
        0,
        if count > 1 {
            "批量导入，请确认后再开始"
        } else {
            ""
        },
        "",
    );
    // All three import paths reach this point only after validation and
    // after the drop queue has been collected. Never start on a settings edit.
    if auto_start(w.get_auto_convert(), count) {
        w.invoke_convert_now(false);
    }
}
fn convert_all(w: &MainWindow, paths: Vec<PathBuf>, last: Rc<RefCell<PathBuf>>, confirmed: bool) {
    if paths.is_empty() || w.get_busy() {
        return;
    }
    let prefs = Preferences::read(w);
    let mut job = match prefs.job(w) {
        Ok(job) => job,
        Err(e) => {
            error(w, &e.to_string());
            return;
        }
    };
    if job.folder.as_ref().is_some_and(|p| !p.is_dir()) {
        error(w, "保存目录不存在，请重新选择");
        return;
    }
    let pref_error = prefs.save().err();
    w.set_busy(true);
    status(w, 0, "正在转换…", "");
    let weak = w.as_weak();
    // Keep the folder action independent of edits to the next conversion.
    *last.borrow_mut() = job.folder.clone().unwrap_or_else(|| {
        paths[0]
            .parent()
            .unwrap_or(std::path::Path::new("."))
            .to_owned()
    });
    std::thread::spawn(move || {
        let count = paths.len();
        let (mut good, mut written, mut warn) = (0, 0, false);
        let (mut log, mut single) = (String::new(), String::new());
        if let Some(e) = pref_error {
            warn = true;
            log.push_str(&format!("偏好未能保存  {e}\n\n"));
        }
        for (i, path) in paths.into_iter().enumerate() {
            let title = format!("正在转换  {} / {count}", i + 1);
            if weak
                .upgrade_in_event_loop(move |w| w.set_message(title.into()))
                .is_err()
            {
                return;
            }
            log.push_str(&format!("{}\n", path.display()));
            job.input = path;
            match std::panic::catch_unwind(|| job.run(confirmed))
                .unwrap_or_else(|_| Err(anyhow::anyhow!("这份文件无法处理，请检查格式")))
            {
                Ok(None) => {
                    let _ = weak.upgrade_in_event_loop(|w| {
                        w.set_busy(false);
                        status(&w, 0, "TXT 包含多首曲目，请确认后再开始", "");
                    });
                    return;
                }
                Ok(Some(done)) => {
                    good += 1;
                    written += done.paths.len();
                    warn |= done.warning;
                    single = format!("已完成  ·  {}", done.summary);
                    log.push_str(&done.details);
                }
                Err(e) => {
                    single = format!("{e:#}");
                    log.push_str(&format!("转换失败  {single}"))
                }
            }
            log.push_str("\n\n");
        }
        let code = if good == 0 {
            2
        } else if good < count || warn {
            3
        } else {
            1
        };
        let msg = if count > 1 {
            format!(
                "完成 {good}/{count}  ·  写出 {written} 个文件{}",
                if code == 3 {
                    "  ·  请查看详情"
                } else {
                    ""
                }
            )
        } else if warn {
            "已完成，有提示，请查看详情".into()
        } else {
            single
        };
        let _ = weak.upgrade_in_event_loop(move |w| {
            w.set_busy(false);
            status(&w, code, &msg, &log);
        });
    });
}

fn check_update(w: &MainWindow) {
    if w.get_checking() {
        return;
    }
    w.set_checking(true);
    w.set_update_message("正在检查 GitHub Releases…".into());
    let weak = w.as_weak();
    std::thread::spawn(move || {
        let result = crate::update::check();
        let _ = weak.upgrade_in_event_loop(move |w| {
            w.set_checking(false);
            let message = match result {
                Ok(Some(tag)) => {
                    w.set_update_tag(tag.as_str().into());
                    format!("发现新版本 {}", tag.trim_start_matches("desktop-"))
                }
                Ok(None) => {
                    w.set_update_tag("".into());
                    "当前已是最新版本".to_owned()
                }
                Err(e) => e.to_string(),
            };
            w.set_update_message(message.into());
        });
    });
}

pub fn run(files: Vec<PathBuf>) -> Result<()> {
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("software".into())
        .select()?;
    let w = MainWindow::new()?;
    let files = files
        .into_iter()
        .map(|p| std::path::absolute(&p).unwrap_or(p))
        .collect();
    let prefs: Preferences = prefs_file()
        .and_then(|p| fs::read(p).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    prefs.show(&w);
    w.set_app_version(env!("CARGO_PKG_VERSION").into());
    let a = w.as_weak();
    w.on_check_update(move || check_update(&a.unwrap()));
    let a = w.as_weak();
    w.on_open_release(move || {
        let w = a.unwrap();
        if let Err(e) = crate::update::open(w.get_update_tag().as_str()) {
            w.set_update_message(e.to_string().into());
        }
    });
    let a = w.as_weak();
    w.on_save_auto_update(move || {
        let w = a.unwrap();
        if Preferences::read(&w).save().is_err() {
            w.set_update_message("无法保存自动检查设置".into());
        }
    });
    if prefs.auto_update {
        check_update(&w);
    }
    w.on_short_folder(|path| {
        let len = path.chars().count();
        if len <= 20 {
            return path;
        }
        format!("…{}", path.chars().skip(len - 18).collect::<String>()).into()
    });
    let fileset: Selection = Rc::default();
    let last: Rc<RefCell<PathBuf>> = Rc::default();
    let a = w.as_weak();
    let sel = fileset.clone();
    w.on_pick(move || {
        let w = a.unwrap();
        let dialog = rfd::FileDialog::new()
            .set_title("选择 MIDI 或 SkyStudio 琴谱")
            .add_filter("乐谱文件", &["mid", "midi", "txt"])
            .add_filter("MIDI", &["mid", "midi"])
            .add_filter("SkyStudio TXT", &["txt"]);
        let dialog = w
            .window()
            .with_winit_window(|parent| dialog.set_parent(parent))
            .unwrap();
        if let Some(files) = dialog.pick_files() {
            load(&w, &sel, files);
        }
    });
    let a = w.as_weak();
    let sel = fileset.clone();
    w.on_clear_selection(move || load(&a.unwrap(), &sel, vec![]));
    let a = w.as_weak();
    w.on_choose_folder(move || {
        let w = a.unwrap();
        let mut dialog = rfd::FileDialog::new().set_title("选择保存位置");
        if !w.get_folder().is_empty() {
            dialog = dialog.set_directory(w.get_folder().as_str());
        }
        let dialog = w
            .window()
            .with_winit_window(|parent| dialog.set_parent(parent))
            .unwrap();
        if let Some(p) = dialog.pick_folder() {
            w.set_folder(p.to_string_lossy().as_ref().into());
        }
    });
    let a = w.as_weak();
    let dir = last.clone();
    w.on_open_folder(move || {
        let folder = dir.borrow();
        if !folder.is_dir()
            || std::process::Command::new("explorer.exe")
                .arg(folder.as_path())
                .spawn()
                .is_err()
        {
            error(&a.unwrap(), "无法打开保存目录");
        }
    });
    let a = w.as_weak();
    let sel = fileset.clone();
    w.on_convert_now(move |confirmed| {
        convert_all(&a.unwrap(), sel.borrow().clone(), last.clone(), confirmed)
    });
    // Explorer file drops may invoke convert-now during startup.
    load(&w, &fileset, files);
    let a = w.as_weak();
    w.on_set_theme(move |mode| theme(&a.unwrap(), mode));
    let a = w.as_weak();
    w.on_reset(move || {
        let w = a.unwrap();
        Preferences {
            theme: w.get_opt_theme(),
            auto_update: w.get_auto_update(),
            format: w.get_opt_format(),
            folder: w.get_folder().to_string(),
            ..Default::default()
        }
        .show(&w);
        w.invoke_clear_meta();
        status(&w, 0, "", "");
    });
    let a = w.as_weak();
    w.on_apply(move || {
        let w = a.unwrap();
        let settings = Preferences::read(&w);
        if let Err(e) = settings.job(&w) {
            error(&w, &e.to_string());
            return;
        }
        if let Err(e) = settings.save() {
            error(&w, &format!("偏好未保存  {e}"));
        } else {
            status(&w, 0, "", "");
        }
        w.set_page(0);
    });
    let a = w.as_weak();
    w.window().on_close_requested(move || {
        let w = a.unwrap();
        if w.get_busy() {
            w.set_message("正在写入文件，请在转换结束后关闭".into());
            return slint::CloseRequestResponse::KeepWindowShown;
        }
        let prefs = Preferences::read(&w);
        if prefs.job(&w).is_ok() {
            let _ = prefs.save();
        }
        slint::CloseRequestResponse::HideWindow
    });
    let drop_queue: Selection = Rc::default();
    let timer = slint::Timer::default();
    let a = w.as_weak();
    w.window().on_winit_window_event(move |_, event| {
        let Some(w) = a.upgrade() else {
            return EventResult::Propagate;
        };
        match event {
            WindowEvent::HoveredFile(_) if !w.get_busy() => w.set_hovering(true),
            WindowEvent::HoveredFileCancelled => w.set_hovering(false),
            WindowEvent::DroppedFile(p) if !w.get_busy() => {
                w.set_hovering(false);
                drop_queue.borrow_mut().push(p.clone());
                let (queue, sel, window) = (drop_queue.clone(), fileset.clone(), a.clone());
                timer.start(
                    slint::TimerMode::SingleShot,
                    Duration::from_millis(65),
                    move || {
                        if let Some(w) = window.upgrade() {
                            load(&w, &sel, queue.take())
                        }
                    },
                );
            }
            WindowEvent::ThemeChanged(_) if w.get_opt_theme() == 0 => {
                w.invoke_theme_update(system_dark())
            }
            WindowEvent::KeyboardInput { event, .. }
                if event.state.is_pressed() && !event.repeat =>
            {
                use slint::winit_030::winit::keyboard::{Key, NamedKey};
                match event.logical_key {
                    Key::Named(NamedKey::Escape) => {
                        if w.get_page() == 1 {
                            w.invoke_apply()
                        } else {
                            w.set_page(0)
                        }
                    }
                    Key::Named(NamedKey::Enter)
                        if w.get_page() == 0 && !w.get_busy() && w.get_file().is_empty() =>
                    {
                        w.invoke_pick()
                    }
                    _ => (),
                }
            }
            _ => (),
        }
        EventResult::Propagate
    });
    w.run()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_conversion_is_opt_in_and_single_file_only() {
        let mut prefs: Preferences = serde_json::from_str(r#"{"auto_update":false}"#).unwrap();
        assert!(!auto_start(prefs.auto_convert, 1));
        prefs.auto_convert = true;
        let saved = serde_json::to_vec(&prefs).unwrap();
        let prefs: Preferences = serde_json::from_slice(&saved).unwrap();
        assert!(auto_start(prefs.auto_convert, 1));
        for count in [0, 2, 100] {
            assert!(!auto_start(prefs.auto_convert, count));
        }
        assert!(!prefs.auto_update);
    }
}
