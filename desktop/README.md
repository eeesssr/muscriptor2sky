# m2sky 桌面版 2.2.1

[下载 m2sky-2.2.1.exe](https://github.com/eeesssr/muscriptor2sky/releases/download/desktop-v2.2.1/m2sky-2.2.1.exe) · [发布说明与校验值](https://github.com/eeesssr/muscriptor2sky/releases/tag/desktop-v2.2.1)

Windows x64 单文件版，转换、读写和图片导出均在本机运行。双击 `m2sky-2.2.1.exe` 即可打开窗口。用户端无需安装 Rust、Python、Pillow 或 WebView2。

## 使用

1. 把一个或多个同类型的文件拖进窗口，或者点击「选择文件」。也可以从 Windows 资源管理器把文件拖到 EXE 上。
2. 输入为 MIDI 时，默认输出 SkyStudio 的 UTF-16 LE 琴谱。输入为 TXT 时，默认把第一首曲目还原为 MIDI。多曲目 TXT 导出图片时会处理全部曲目。
3. 「输出格式」还可以选择附带图片或仅生成图片。键位谱使用 5 × 3 键盘，数字谱用简谱数字。默认每行最多 8 格，每首输出一张长图。「高级选项」中每张行数为 0 表示整首长图，输入正整数可手动分页。首次读取 2.0.0 保存的原始设置时，旧的 8 行分页会切换为每行 8 格、整首一张。
4. 默认保存到原目录。用「浏览」选择其他目录，点路径旁的 × 恢复原目录。窗口遇到同名文件会加序号。
5. 点击「开始转换」或「导出图片」。完成后点「详情」查看演奏速度、统计、警告和文件路径。如果启用简谱预览，窗口列出前 128 组，命令行显示全部。
6. 右上角可切换浅色和深色。「关于」中的外观可恢复跟随系统。

### 同时导出两种图片

导入 MIDI 或 TXT，在「输出格式」里选择「格子谱+简谱」，点击「导出图片」。默认保存为 `曲名_格子谱.png` 和 `曲名_简谱.png`，此选项只生成图片。单独导出也会添加对应后缀。分页时各自从 `-1` 开始编号。重复导出已有图片时，窗口自动添加 ` (2)` 等序号。

命令行可用 `m2sky sky2png song.txt --mode both`。需要同时生成琴谱和两张图时，使用 `m2sky song.mid --png --mode both`。单图模式会保留手动指定的 PNG 名称，双图模式下 `-o score.png` 会生成 `score_格子谱.png` 和 `score_简谱.png`。

### 跳过单文件确认

先选定「输出格式」和「保存位置」。进入「高级选项」→「导入与转换」，勾选「导入单个文件后自动转换」，点「完成」。此项默认关闭，从下次导入起生效。修改设置不会触发当前文件重新转换。

- 选择一个文件、拖入窗口、从资源管理器拖到 EXE 或使用 `--gui` 打开单文件，都会按当前设置转换。
- 多文件和多曲目 TXT 仍需点击「开始转换」或「导出图片」。混合 MIDI 和 TXT、无效文件或参数会显示提示。
- 若需先修改曲名或输出选项，可在导入前取消勾选。重置高级选项也会关闭自动转换。

![高级选项中的单文件自动转换](../docs/img/auto-convert.png)

### 旋律与和弦

MIDI 中的「旋律 / 和弦」或 `Melody / Chords` 轨分别写为 `1Key` 和 `2Key`，详情显示各自的音符数。没有成对轨名时只识别分工明确的一对单音轨和和弦轨。单轨或无法判断时保留原来的单层输出。具体规则见[声部说明](../README.md#旋律与和弦)。

数字谱分行显示两个声部，键位谱保留同时按键。只有第 1、2 声部且两者都有音符的 TXT 会还原为两条具名 MIDI 轨。

### 偏好和速度

窗口会把偏好保存到 `%LOCALAPPDATA%\m2sky\preferences.json`。曲名、作者、编曲和扒谱署名只对当前这批有效。删除偏好文件可重置全部设置。命令行独立使用默认参数，不读取窗口偏好。

变速 MIDI 的详情列出起始 BPM 和速度范围，指定强制恒速时显示指定值。直接从 MIDI 导出的图片会标明速度。单独打开 TXT 时无法还原原曲速度，因此只显示每格毫秒数。

## 检查更新

打开右上角「关于」，点击「检查更新」。发现新版本后，主页会出现「有新版本」提示，点击后可在「关于」里选择「前往下载」，由默认浏览器打开对应的 GitHub Release。其他时候也可直接打开 Releases 列表。

「启动时自动检查更新」默认开启，取消勾选后会保存设置。每次启动窗口时最多自动检查一次，手动检查可随时使用。后台只向 GitHub 查询公开发布信息，不上传乐谱。检查失败不影响转换，不会自动下载安装程序。命令行不联网检查更新。

检查范围为最近 100 条发布记录中带 EXE 的正式版，标签形如 `desktop-v2.2.1` 或 `v2.2.1`。预发布版和草稿不会触发提示。

## 命令行

以下命令使用 Release 中的文件名。在 PowerShell 中从 EXE 所在目录运行。Windows 图形程序在部分终端会立即返回提示符。如需同步等待并显示输出，可以像下面这样把结果传给 `Out-Host`。

```powershell
.\m2sky-2.2.1.exe --help | Out-Host
.\m2sky-2.2.1.exe '.\song.mid' -n '曲名' -a '作者' --verify --preview | Out-Host
.\m2sky-2.2.1.exe '.\song.mid' --pitch-level 3 --max-poly 4 --png --mode numbers | Out-Host
.\m2sky-2.2.1.exe '.\song.txt' -o '.\restored.mid' --ppq 480 --note-len 0.25 | Out-Host
.\m2sky-2.2.1.exe sky2png '.\song.txt' --light --max-rows 8 -o '.\score.png' | Out-Host
.\m2sky-2.2.1.exe --gui '.\song.mid'
```

命令行反向转换默认生成 `song-restored.mid`。同名输出会报错，可用 `-o` 改名，或明确加 `--force` 替换旧结果。输入文件不能被覆盖。使用 `--png`、`sky2png` 或 `--png-only` 均默认生成每行 8 格的长图。长图过大时可指定 `--max-rows 8`。单个输入文件限制为 128 MiB。程序按行分段绘制，再连续写入同一张 PNG。

## 构建与回归测试

进入当前源码的 `desktop/`。使用带 MSVC 和 Windows SDK 的 Windows x64 开发环境、Rust stable 和 Cargo，在本目录执行以下命令。保留隐藏目录 `.cargo` 中的静态运行库设置。

```powershell
cargo build --release --locked
cargo test -p m2sky-core --release --locked
python -m pip install -e ..
python -X utf8 tests/parity.py target/release/m2sky.exe
```

生成的 EXE 位于 `target/release/m2sky.exe`。Python 仅用于最后一项对照测试。测试脚本会读取仓库内的 124 组基准，检查正常输出和预期错误，并将反向 MIDI 与 Python 版逐字节比对。

- `core/` 是独立的 Rust 库，提供 MIDI 与琴谱之间的双向转换、编解码和预览。可用 `cargo build -p m2sky-core --target wasm32-unknown-unknown --release --locked` 检查 WebAssembly 编译目标，须事先安装相应的 Rust 目标。网页与 Python 通过 `../bindings/` 引用同一个库，构建命令见仓库根目录 README。
- `app/` 包含 Slint 界面、Windows 文件对话框、CLI 以及基于 GDI 的分页 PNG 导出。图片沿用原版网格逻辑，字体光栅化可能与 Pillow 有差异。
- `THIRD_PARTY_NOTICES.txt` 随程序内嵌，运行 `m2sky.exe --licenses` 可查看。

## 更新日志

### 2.2.1（2026-12-28）

- 新增「格子谱+简谱」及按谱种命名，修复空曲名 TXT 导图崩溃。

### 2.2.0（2026-12-25）

- 支持旋律、和弦双轨与双层 TXT 互转。详情、预览和数字谱展示两个声部。
- 新增单文件自动转换开关，支持直接拖到 EXE。多文件和多曲目 TXT 保留手动确认。

### 2.1.0（2026-12-21）

- 窗口详情、命令行和图片按 MIDI 演奏速度标注 BPM，变速曲的详情同时显示速度范围。
- 单独打开 TXT 时按毫秒显示时间网格，保留原有的琴谱编码和播放时序。

### 2.0.2（2026-12-20）

- 增加后台更新检查、持久化开关和 Release 下载入口。
- 命令行增加同名输出保护。反向 MIDI 保留不同声部。拒绝 Type 2 混轨和非法时间。

### 2.0.1（2026-12-20）

- 图片默认每行 8 格，每首一张竖向 PNG。导出时分段绘制，支持保留自定义分页。
- 首次启动自动迁移旧版默认的 8 行分页设置。

### 2.0.0（2026-12-20）

- 引入独立 Rust 转换核心、Slint 图形窗口和命令行共用的单文件程序。
