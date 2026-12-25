use crate::{jobs::Job, render::Layout};
use clap::Parser;
use m2sky_core::Options;
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "m2sky",
    version,
    about = "光遇 15 键乐谱转换器。双击打开窗口，终端传入文件即可转换。",
    after_help = "示例   m2sky song.mid --verify --png\n       m2sky song.txt --ppq 480\n       m2sky sky2png song.txt --mode numbers --light\n       m2sky --gui song.mid\n       m2sky --licenses"
)]
struct Args {
    /// MIDI 或 SkyStudio 琴谱路径
    input: PathBuf,
    /// 指定目标文件
    #[arg(short, long)]
    out: Option<PathBuf>,
    /// 允许覆盖同名输出文件，仍保护输入文件
    #[arg(long)]
    force: bool,
    /// 曲名
    #[arg(short, long, default_value = "")]
    name: String,
    /// 原作者
    #[arg(short, long, default_value = "")]
    author: String,
    /// 编曲
    #[arg(long, default_value = "")]
    arranged: String,
    /// 扒谱
    #[arg(long, default_value = "")]
    transcribed: String,
    /// 覆盖原有变速，强制恒速
    #[arg(long)]
    bpm: Option<f64>,
    /// 每页拍数
    #[arg(long, default_value_t = 16)]
    bits_per_page: i32,
    /// 定调，0 至 11
    #[arg(long, default_value_t = 0)]
    pitch_level: i32,
    /// 实验性虚音
    #[arg(long)]
    virtual_notes: bool,
    /// 琴谱编码
    #[arg(long, default_value = "utf-16")]
    encoding: String,
    /// 最低键 MIDI 音高
    #[arg(long, default_value_t = 60)]
    root: i32,
    /// 自动移调或保持原调
    #[arg(long,default_value="auto",value_parser=["auto","none"])]
    transpose: String,
    /// 量化网格，以拍计，0 保留原始时间
    #[arg(long, default_value_t = 0.25)]
    grid: f64,
    /// 复音上限，0 不限
    #[arg(long, default_value_t = 0)]
    max_poly: usize,
    /// 转换完成后回读自检
    #[arg(long)]
    verify: bool,
    /// 反向转换的 MIDI 分辨率
    #[arg(long, default_value_t = 480)]
    ppq: i32,
    /// 反向转换的音符长度，单位为拍
    #[arg(long, default_value_t = 0.25)]
    note_len: f64,
    /// 打印简谱
    #[arg(long)]
    preview: bool,
    #[arg(long, hide = true)]
    no_preview: bool,
    /// 同时导出图片，默认每行 8 格，整首一张长图
    #[arg(long)]
    png: bool,
    /// 只导出 PNG，也可用 sky2png 子命令
    #[arg(long)]
    png_only: bool,
    /// 键位谱或数字谱
    #[arg(long,default_value="keys",value_parser=["keys","numbers"])]
    mode: String,
    /// 导出缩放倍数
    #[arg(long, default_value_t = 2.)]
    scale: f64,
    /// 白底黑字
    #[arg(long)]
    light: bool,
    /// 每行格数，0 使用默认的 8 格
    #[arg(long, default_value_t = 0)]
    cols_per_row: usize,
    /// 每行拍数，优先于列数
    #[arg(long, default_value_t = 0)]
    beats_per_row: usize,
    /// 每小节拍数
    #[arg(long, default_value_t = 4)]
    beats_per_bar: usize,
    /// 每张图行数上限，0 为长图
    #[arg(long)]
    max_rows: Option<usize>,
    /// 隐藏图例
    #[arg(long)]
    no_legend: bool,
    /// 隐藏小节号
    #[arg(long)]
    no_bar_numbers: bool,
    /// 隐藏标题和参数行
    #[arg(long)]
    no_meta: bool,
}
pub fn run(mut argv: Vec<std::ffi::OsString>) -> anyhow::Result<()> {
    if argv.len() == 2 && argv[1] == "--licenses" {
        print!("{}", include_str!("../../THIRD_PARTY_NOTICES.txt"));
        return Ok(());
    }
    let image = argv.get(1).is_some_and(|a| a == "sky2png");
    if image {
        argv.remove(1);
    }
    let a = Args::parse_from(argv);
    let only = image || a.png_only;
    let job = Job {
        input: a.input,
        out: a.out,
        folder: None,
        opts: Options {
            root: a.root,
            transpose: a.transpose,
            max_poly: a.max_poly,
            grid: a.grid,
            bpm: a.bpm,
            pitch_level: a.pitch_level,
            virtual_notes: a.virtual_notes,
            name: a.name,
            author: a.author,
            arranged: a.arranged,
            transcribed: a.transcribed,
            bits_per_page: a.bits_per_page,
            encoding: a.encoding,
        },
        ppq: a.ppq,
        length: a.note_len,
        verify: a.verify,
        preview: a.preview,
        png: a.png,
        png_only: only,
        gui: false,
        force: a.force,
        image: Layout {
            numbers: a.mode == "numbers",
            scale: a.scale,
            light: a.light,
            cols: a.cols_per_row,
            beats: a.beats_per_row,
            bar: a.beats_per_bar,
            rows: a.max_rows.unwrap_or(0),
            legend: !a.no_legend,
            bar_numbers: !a.no_bar_numbers,
            meta: !a.no_meta,
        },
    };
    if let Some(result) = job.run(true)? {
        println!("{}", result.details);
    }
    Ok(())
}
