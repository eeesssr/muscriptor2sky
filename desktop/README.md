# m2sky 桌面版

[下载 Windows x64 正式版 2.2.2](https://github.com/eeesssr/muscriptor2sky/releases/download/desktop-v2.2.2/m2sky-2.2.2.exe) · [校验值](https://github.com/eeesssr/muscriptor2sky/releases/tag/desktop-v2.2.2) · [更新日志](CHANGELOG.md)

双击 EXE 即可使用。转换、预览和绘图都在本机完成。

## 转换与导图

1. 选择文件或直接拖进窗口。可批量导入，同一批请使用同一种输入格式，单个文件最多 128 MiB。
2. 选择「输出格式」和保存目录，点击「开始转换」或「导出图片」。
3. 在「详情」查看输出位置和网格提示。窗口默认保存在原目录，同名文件自动加序号。

| 输入或选项 | 结果 |
|---|---|
| MIDI | SkyStudio TXT。识别到[旋律与和弦](../README.md#旋律与和弦)时分层保存 |
| TXT | 第一首还原为 MIDI，导图时包含所有曲目 |
| 格子谱+简谱 | 只生成两种 PNG，分别以 `_格子谱`、`_简谱` 结尾 |
| 每张行数 | `0` 为整首长图，填 `8` 则每 8 行分页，两种图各自编号 |

要跳过单文件确认，先选好输出格式，在「高级选项 → 导入与转换」勾选「导入单个文件后自动转换」。批量或多曲目 TXT 仍需手动开始。

![自动转换选项](../docs/img/auto-convert.png)

## 节奏和音长

- 长曲逐渐错拍时，可在「高级选项 → 音高与节奏」勾选「减少长曲累计漂移」。默认关闭，网格为 0 时无效。
- MIDI 直出图片时，「每小节拍数」留空跟随拍号和变拍，缺省 4/4。填数字可固定每小节的四分音符数。单独打开 TXT 只能从时间间隔推断排版。
- 「还原 MIDI」中的音长留空取 0.25 谱面拍和 100 毫秒中较大者，填 `120ms` 指定毫秒，填 `0.25` 指定谱面拍。自动和毫秒模式会在同声部同键再次起音时提前收音。
- 升级后，旧版保存的默认值「每小节 4 拍」和「音长 0.25」会切换为自动，需要固定值可重新填写。

## 命令行

在下载目录打开 PowerShell，运行以下命令。命令行不读取窗口偏好，已有输出需改名或明确加 `--force`。

```powershell
.\m2sky-2.2.2.exe song.mid --verify --low-drift --png --mode both | Out-Host
.\m2sky-2.2.2.exe song.txt --note-ms 120 --ppq 480 | Out-Host
.\m2sky-2.2.2.exe sky2png song.txt --mode both --max-rows 8 | Out-Host
.\m2sky-2.2.2.exe --help | Out-Host
```

## 设置与更新

偏好保存在 `%LOCALAPPDATA%\m2sky\preferences.json`。在「关于」里可以手动查更新或关闭启动时检查。只向 GitHub 查询正式版信息，不自动安装。命令行不检查更新。

## 构建与验证

在配好 Rust、MSVC 和 Windows SDK 的 Windows x64 环境中进入 `desktop/`，保留 `.cargo/`。最后两步需要 Python。

```powershell
cargo build --release --locked
cargo test --workspace --locked
python -m pip install -e ..
python -X utf8 tests/parity.py target/release/m2sky.exe
```

运行 `m2sky.exe --licenses` 可查看第三方许可。
