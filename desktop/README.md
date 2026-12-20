# m2sky 桌面版 2.0.1

[下载 m2sky-2.0.1.exe](https://github.com/eeesssr/muscriptor2sky/releases/download/desktop-v2.0.1/m2sky-2.0.1.exe) · [发布说明与 SHA-256](https://github.com/eeesssr/muscriptor2sky/releases/tag/desktop-v2.0.1)

Windows x64 单文件版，转换、读写和图片导出均在本机运行。双击 `m2sky-2.0.1.exe` 即可打开窗口。用户端无需安装 Rust、Python、Pillow 或 WebView2。

## 使用

1. 把一个或多个同类型的文件拖进窗口，或者点击「选择文件」。也可以从 Windows 资源管理器把文件拖到 EXE 上。
2. 输入为 MIDI 时，默认输出 SkyStudio 的 UTF-16 LE 琴谱。输入为 TXT 时，默认把第一首曲目还原为 MIDI。多曲目 TXT 导出图片时会处理全部曲目。
3. 「输出格式」还可以选择附带图片或仅生成图片。键位谱使用 5 × 3 键盘，数字谱用简谱数字。默认每行最多 8 格，每首输出一张长图。「高级选项」中每张行数为 0 表示整首长图，输入正整数可手动分页。首次读取 2.0.0 保存的原始设置时，旧的 8 行分页会切换为每行 8 格、整首一张。
4. 默认保存到原目录。用「浏览」选择其他目录，点路径旁的 × 恢复原目录。窗口遇到同名文件会加序号。
5. 点击「开始转换」或「导出图片」。完成后点「详情」查看统计、警告和文件路径。如果启用简谱预览，窗口列出前 128 组，命令行显示全部。
6. 右上角可切换浅色和深色。「关于」中的外观可恢复跟随系统。

窗口会把偏好保存到 `%LOCALAPPDATA%\m2sky\preferences.json`。曲名、作者、编曲和扒谱署名只对当前这批有效。删除偏好文件可重置全部设置。命令行独立使用默认参数，不读取窗口偏好。

## 命令行

以下命令使用 Release 中的文件名。在 PowerShell 中从 EXE 所在目录运行。Windows 图形程序在部分终端会立即返回提示符。如需同步等待并显示输出，可以像下面这样把结果传给 `Out-Host`。

```powershell
.\m2sky-2.0.1.exe --help | Out-Host
.\m2sky-2.0.1.exe '.\song.mid' -n '曲名' -a '作者' --verify --preview | Out-Host
.\m2sky-2.0.1.exe '.\song.mid' --pitch-level 3 --max-poly 4 --png --mode numbers | Out-Host
.\m2sky-2.0.1.exe '.\song.txt' -o '.\restored.mid' --ppq 480 --note-len 0.25 | Out-Host
.\m2sky-2.0.1.exe sky2png '.\song.txt' --light --max-rows 8 -o '.\score.png' | Out-Host
.\m2sky-2.0.1.exe --gui '.\song.mid'
```

命令行沿用原版覆盖同名输出文件的行为，建议用 `-o` 指定新文件名。使用 `--png`、`sky2png` 或 `--png-only` 均默认生成每行 8 格的长图。长图过大时可指定 `--max-rows 8`。单个输入文件限制为 128 MiB。程序按行分段绘制，再连续写入同一张 PNG。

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

### 2.0.1（2026-12-20）

- 图片默认每行 8 格，每首一张竖向 PNG。导出时分段绘制，支持保留自定义分页。
- 首次启动自动迁移旧版默认的 8 行分页设置。

### 2.0.0（2026-12-20）

- 引入独立 Rust 转换核心、Slint 图形窗口和命令行共用的单文件程序。
