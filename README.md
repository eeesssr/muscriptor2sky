# m2sky · muscriptor2sky

[![PyPI](https://img.shields.io/pypi/v/muscriptor2sky.svg?label=PyPI&logo=pypi&logoColor=white&style=flat&cacheSeconds=300&release=222)](https://pypi.org/project/muscriptor2sky/)
[![Python](https://img.shields.io/pypi/pyversions/muscriptor2sky.svg)](https://pypi.org/project/muscriptor2sky/)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://github.com/eeesssr/muscriptor2sky/blob/main/LICENSE)

把 MIDI 转成光遇 15 键琴谱，保存为 SkyStudio TXT、格子谱或简谱 PNG。也能把 TXT 还原成 MIDI 试听。

## 下载与上手

**正式版 2.2.2** · [发布说明与校验值](https://github.com/eeesssr/muscriptor2sky/releases/tag/desktop-v2.2.2) · [更新日志](https://github.com/eeesssr/muscriptor2sky/blob/main/CHANGELOG.md)

| 入口 | 怎么用 |
|---|---|
| **[Windows x64 桌面版](https://github.com/eeesssr/muscriptor2sky/releases/download/desktop-v2.2.2/m2sky-2.2.2.exe)** | 双击 EXE，拖入 MIDI 或 TXT，选输出格式，点「开始转换」或「导出图片」。支持批量处理，无需 Python。 |
| **[在线转换](https://eeesssr.github.io/muscriptor2sky/)** · [离线网页版](https://github.com/eeesssr/muscriptor2sky/releases/download/desktop-v2.2.2/m2sky-web-2.2.2.zip) | 选 MIDI 可生成 TXT 或图片，也能将 TXT 还原为 MIDI。文件在本机处理。离线包解压后打开 `index.html`。 |
| [Python 命令行](#python-命令行) · [Windows x64 离线包](https://github.com/eeesssr/muscriptor2sky/releases/download/desktop-v2.2.2/muscriptor2sky-2.2.2-python.zip) | 适合脚本调用。只需互转 MIDI 和 TXT 时可省去图片依赖。 |
| [转谱 Skill](https://github.com/eeesssr/muscriptor2sky-skill) · [下载 ZIP](https://github.com/eeesssr/muscriptor2sky/releases/download/desktop-v2.2.2/muscriptor2sky-skill-2.2.2.zip) | 支持本地 MIDI、琴谱 TXT、音频和视频链接。音视频转谱会把音频发送给第三方服务。 |

[桌面版说明](https://github.com/eeesssr/muscriptor2sky/blob/main/desktop/README.md) · [网页版说明](https://github.com/eeesssr/muscriptor2sky/blob/main/web/README.md) · [网页 API](https://github.com/eeesssr/muscriptor2sky/blob/main/web/API.md) · [Skill 使用说明](https://github.com/eeesssr/muscriptor2sky-skill#安装)

<details>
<summary>查看桌面版浅色和深色界面</summary>

| 浅色 | 深色 |
|---|---|
| ![浅色窗口](https://raw.githubusercontent.com/eeesssr/muscriptor2sky/main/docs/img/desktop-light.png) | ![深色窗口](https://raw.githubusercontent.com/eeesssr/muscriptor2sky/main/docs/img/desktop-dark.png) |

</details>

## Python 命令行

使用 CPython 3.8+。下面从 [PyPI](https://pypi.org/project/muscriptor2sky/) 安装正式版，`[image]` 会一并安装绘图用的 Pillow。

```bash
python -m pip install "muscriptor2sky[image]==2.2.2"
muscriptor2sky song.mid --verify       # 生成 song.txt 并自检
sky2png song.txt --mode both           # 生成 song_格子谱.png 和 song_简谱.png
muscriptor2sky song.txt                # 生成 song-restored.mid
```

想一次导出 TXT 和两种图片，直接运行 `muscriptor2sky song.mid --png --mode both`。默认不覆盖已有文件，可用 `-o` 另存或确认后加 `--force` 覆盖输出。找不到命令时可用 `python -m muscriptor2sky` 和 `python -m muscriptor2sky.render`。

### 常用参数与排错

| 遇到的问题 | 处理方法 |
|---|---|
| 和弦太密 | `--max-poly 3` 限制同时按下的键数。设为 `1` 优先保留旋律，只有伴奏起音时仍可保留一键。默认 `0` 不限。 |
| 旋律走样 | 默认自动移调，映射到 C4–C6 的 15 个白键。用 `--transpose none` 关闭移调，黑键仍会吸附到白键，超出音域仍会折叠八度。 |
| 快音挤在一起 | 默认按 `--grid 0.25` 拍量化。试试 `0.125`，或用 `--grid 0` 保留起音到整数毫秒。 |
| TXT 里的 BPM 很大 | 它表示谱面时间网格。转换默认跟随 MIDI 变速，只有需要强制恒速时才加 `--bpm 120`。 |
| SkyStudio 导入失败 | 用 `--verify` 检查格式和时间间隔。若关闭过量化，先恢复 `--grid 0.25` 再试。 |
| 想改曲名或预览 | 加 `-n "曲名" -a "作者"` 写入署名，`--preview` 打印简谱预览。 |

更多选项见 `muscriptor2sky --help`、`sky2png --help`、[定调与 pitchLevel](https://github.com/eeesssr/muscriptor2sky/blob/main/docs/定调与pitchLevel.md) 和 [实验性虚音](https://github.com/eeesssr/muscriptor2sky/blob/main/docs/虚音说明.md)。

## 旋律与和弦

把两条 MIDI 轨命名为「旋律」和「和弦」，或 `Melody` 和 `Chords`。旋律写入 `1Key`，和弦写入 `2Key`。简谱上方显示旋律，下方显示和弦。格子谱把同时按下的键画在同一格，两层合计复音数，同一时刻的同键音合并。

没有成对轨名时，只有恰好两条有效演奏轨才会自动分层。旋律轨至少起音两次，每次只有一个音高。和弦轨至少两次同时奏出不同音高，且这类起音占该轨起音次数的一半以上。轨名与分工冲突、单轨或无法判断时保留单层复音。

仅含第 1、2 层且两层都有音符的 TXT 会还原为带 `Melody` 和 `Chords` 两条轨的 MIDI。键号从 0 开始，两层的第一键分别是 `1Key0` 和 `2Key0`。

## 图片导出

| 格子谱（默认） | 简谱 | 白底格子谱 |
|---|---|---|
| ![格子谱](https://raw.githubusercontent.com/eeesssr/muscriptor2sky/main/docs/img/sample-keys.png) | ![简谱](https://raw.githubusercontent.com/eeesssr/muscriptor2sky/main/docs/img/sample-numbers.png) | ![白底格子谱](https://raw.githubusercontent.com/eeesssr/muscriptor2sky/main/docs/img/sample-light.png) |
| `--mode keys` | `--mode numbers` | `--light` |

[示例文件](https://github.com/eeesssr/muscriptor2sky/tree/main/examples/flower-dance/) · 默认每行最多 8 格，每首曲子的每种谱各生成一张长图。图片太长可用 `sky2png song.txt --mode both --max-rows 8` 每 8 行分页，两种谱分别从 1 编号。浏览器拦截连续下载时，逐个点击生成的文件名即可保存。

## 节奏、排版与还原音长

- **长曲逐渐偏离原曲**时，在桌面或网页的高级选项勾选「减少长曲累计漂移」，或加 `--low-drift`。默认关闭，`--grid 0` 时无效。程序会兼顾相邻起音间隔，仅在能降低最大偏差时调整。报告中的最大起音偏差（`max_drift_ms`）只计适配 TXT 网格产生的偏差，不含拍格量化。网格自检不能替代实际导入测试。
- 要**保留小节线**，从 MIDI 直接导出 PNG。图片按拍号和变拍排版，缺省为 4/4，忽略最后一次起音之后的拍号变化。自由节奏中的密集起音不会挤掉后续休止。单独从 TXT 重绘无法恢复原始拍号和变速表。
- **从 TXT 还原 MIDI** 时，默认取 0.25 谱面拍与 100 毫秒中较长者。可改用 `--note-ms 150` 指定毫秒，或 `--note-len 0.5` 指定谱面拍，两者互斥。自动和毫秒模式遇到同声部同键重奏时会截短前一个音，按拍指定时保留所设音长。
- 在**网页版**展开「从 SkyStudio TXT 还原 MIDI」，选择本地 TXT 即可还原第一首曲目。
- **Skill** 每次转换前检查版本，有更新时先询问是否安装。本地 MIDI 或 TXT 要完全离线处理，加 `--offline`，例如 `muscriptor2sky-skill song.txt --offline`。

### 从源码调用 Python

在本地源码根目录的虚拟环境中运行 `python -m pip install -e ".[dev]"`。需要 Rust stable 和系统链接器，Windows 还需 MSVC 和 Windows SDK。修改 Rust 后重新安装。

命令行加 `--png` 会自动生成节拍数据。Python API 需显式传入 `include_rhythm=True` 才能读取 `info["rhythm"]`。

```python
from types import SimpleNamespace
from muscriptor2sky import RenderOptions, convert_file, read_sky, save_sheet

notes, info = convert_file("song.mid", "score.txt", SimpleNamespace(include_rhythm=True))
options = RenderOptions(mode="both", tempo=info["tempo"], rhythm=info["rhythm"])
save_sheet(read_sky("score.txt"), options, base_path="score.txt")
```

节拍数据与本次转换的起音一一对应。换曲或修改起音时间后需重新计算。参见 [Rust 核心](https://github.com/eeesssr/muscriptor2sky/tree/main/desktop/core/) 和 [浏览器测试](https://github.com/eeesssr/muscriptor2sky/blob/main/web/tests/browser.md)。

## 许可与致谢

[MIT 许可证](https://github.com/eeesssr/muscriptor2sky/blob/main/LICENSE) · [贡献者](https://github.com/eeesssr/muscriptor2sky/blob/main/CONTRIBUTORS.md) · 本项目为独立第三方工具，与 Mirelo / Kyutai 无关联，未获其背书。

音频转 MIDI 可用 [MuScriptor](https://muscriptor.kyutai.org/)（[模型与许可](https://huggingface.co/MuScriptor/muscriptor-small)）或 [听谱 Hearscore](https://hear-score.lirentech.net/)。感谢 [SkyStudio](https://play.google.com/store/apps/details?id=com.Maple.SkyStudio)、[skyR](https://github.com/iKeilo/skyR) 和 [SkyAutoPlayerScript](https://github.com/StageGuard/SkyAutoPlayerScript) 为谱面格式与兼容性验证提供参考。
