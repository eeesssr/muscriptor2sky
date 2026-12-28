# m2sky 2.2.1 · muscriptor2sky

**2.2.1 新功能**　桌面版「输出格式」和网页版「导出图片」新增「格子谱+简谱」。选择后一次生成 `曲名_格子谱.png` 和 `曲名_简谱.png`。

**[下载 Windows 桌面版 2.2.1](https://github.com/eeesssr/muscriptor2sky/releases/download/desktop-v2.2.1/m2sky-2.2.1.exe)** · [Python 2.2.1](#安装-python-命令行版) · [更新日志](#版本历史) · [在线转换](https://eeesssr.github.io/muscriptor2sky/) · [视频和音频转谱 Skill](https://github.com/eeesssr/muscriptor2sky-skill)

[![PyPI](https://img.shields.io/pypi/v/muscriptor2sky.svg?label=PyPI&logo=pypi&logoColor=white&style=flat&cacheSeconds=300&v=2.2.1)](https://pypi.org/project/muscriptor2sky/)
[![Python](https://img.shields.io/pypi/pyversions/muscriptor2sky.svg)](https://pypi.org/project/muscriptor2sky/)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://github.com/eeesssr/muscriptor2sky/blob/main/LICENSE)

把 MIDI 转成光遇 15 键琴谱，输出 SkyStudio 可读取的 `.txt`，也能将琴谱还原为 MIDI。键位谱和数字谱默认**每行最多 8 格，每首一张竖向长图**，在手机上向下滚动就能看完整首。

| 使用方式 | 适用场景 | 开始使用 |
|---|---|---|
| [Windows 桌面版 2.2.1](https://github.com/eeesssr/muscriptor2sky/releases/tag/desktop-v2.2.1) | 离线操作、批量转换 | [下载单文件 EXE](https://github.com/eeesssr/muscriptor2sky/releases/download/desktop-v2.2.1/m2sky-2.2.1.exe)，双击后拖入 MIDI 或 TXT |
| [网页版 2.2.1](https://eeesssr.github.io/muscriptor2sky/) | 手机或电脑浏览器 | 选择 MIDI，转换后下载 TXT 或 PNG |
| [Python 2.2.1](#安装-python-命令行版) | 脚本和命令行 | `python -m muscriptor2sky song.mid` |
| [转谱 Skill 2.2.1](https://github.com/eeesssr/muscriptor2sky-skill) | 本地音频、视频链接或 MIDI | [安装和使用](https://github.com/eeesssr/muscriptor2sky-skill#安装) |

## 旋律与和弦

直接导入 MIDI 即可。桌面版、网页版、Python 和 Skill 共用同一套识别规则。

| 输入 | SkyStudio TXT | 数字谱 |
|---|---|---|
| 独立的旋律轨和和弦轨 | 旋律用 `1Key`，和弦用 `2Key` | 上方旋律，下方和弦，同一时刻上下对齐 |
| 单轨或无法确定分工 | 沿用单层 `1Key` | 保留原有排版和复音 |

**建议把两条轨命名为「旋律」和「和弦」，或 `Melody` 和 `Chords`。** 轨道顺序、音高和通道号不影响分工。若两类轨名都明确，其他未识别的轨道沿用第 1 层。空轨、纯速度轨和鼓声不参与判断。

没有成对轨名时，仅当两条有效演奏轨符合以下条件才分层。单音轨至少起音两次，每次只有一个音高。和弦轨至少有两次不同音高同时起音，且占该轨起音次数的一半以上。已有轨名与这些特征冲突时沿用单层。

例如同一时刻的 `1Key8`、`2Key3`、`2Key0`，数字谱上方显示旋律 `2'`，下方显示和弦 `4` 和 `1`。键位谱仍在一格中显示三个按键。跨声部同一时刻的同键音合并，主旋律优先，复音上限按两层合计。

仅含第 1、2 层且两层都有音符的 TXT 会还原为带 `Melody` 和 `Chords` 两条轨道的 Type 1 MIDI。其他琴谱沿用原有的通道映射。重新导入 MIDI 时默认按 0.25 拍量化，需要保留原始起音时间可把网格设为 0。

## Windows 桌面版

[下载 m2sky-2.2.1.exe](https://github.com/eeesssr/muscriptor2sky/releases/download/desktop-v2.2.1/m2sky-2.2.1.exe) · [发布说明与校验值](https://github.com/eeesssr/muscriptor2sky/releases/tag/desktop-v2.2.1) · [使用与构建说明](https://github.com/eeesssr/muscriptor2sky/blob/main/desktop/README.md)

适用于 Windows x64。使用 Rust 和 Slint 构建，无需安装 Python。双击打开窗口，选好文件和输出格式后点击「开始转换」。窗口会给同名输出加序号。点击右上角「关于」可检查更新或关闭启动时自动检查。发现新版时点「前往下载」打开对应的 GitHub Release。命令行用法见 `m2sky-2.2.1.exe --help`。

**单文件自动转换**默认关闭。先选好输出格式和保存位置，打开「高级选项」，勾选「导入单个文件后自动转换」，点「完成」。之后选择单个文件、拖进窗口或从资源管理器拖到 EXE 都会直接转换。导入多个文件或含多首曲目的 TXT 时，仍须点击「开始转换」或「导出图片」。

| 浅色 | 深色 |
|---|---|
| ![浅色窗口](https://raw.githubusercontent.com/eeesssr/muscriptor2sky/main/docs/img/desktop-light.png) | ![深色窗口](https://raw.githubusercontent.com/eeesssr/muscriptor2sky/main/docs/img/desktop-dark.png) |

四个入口共用 [m2sky-core](https://github.com/eeesssr/muscriptor2sky/tree/main/desktop/core) 的 Rust 源码。桌面版直接链接，网页在浏览器中运行 WebAssembly，Python 和转谱 Skill 通过 PyO3 加载原生扩展。MIDI 解析、变速、移调、旋律与复音、琴谱读写和反向 MIDI 转换都在 Rust 中完成。

**主要特性**
- 兼容 SkyStudio 格式标准(UTF-16LE + BOM)
- Python 版安装预编译 wheel 即可离线互转，导图可选装 Pillow
- 自动移调,让旋律尽量落在 15 个白键上
- 黑键智能吸附到最近的白键
- 内置格式校验(`--verify`)
- 支持双向转换
- 琴谱可导出成**图片**(键位谱 / 数字谱),不用装 SkyStudio 也能看
- 网页版与命令行版**逐字节等价**(124 个夹具用例交叉验证)

---

## 网页版（推荐给手机用户）

直接用浏览器打开:

**https://eeesssr.github.io/muscriptor2sky/**

三步:

1. 把 `.mid` 文件拖进虚线框(手机上是点一下选文件)
2. 点「转换」。在「高级选项」中开启「导入单个 MIDI 后自动转换」后可跳过这一步
3. 点「下载 .txt」—— 也可以点「生成图片」直接存到相册

> 简谱预览展开后才生成。网页一次处理一个 MIDI，下载需手动点击。

> **隐私**　MIDI 转换和图片导出在本机执行。浏览器会加载、缓存和更新站点资源，MIDI 文件不会上传。
>
> 网页版支持 PWA,在手机浏览器里「添加到主屏幕」后可以离线使用。

可以[下载离线网页版](https://github.com/eeesssr/muscriptor2sky/releases/download/desktop-v2.2.1/m2sky-web-2.2.1.zip)，解压后双击 `index.html`。预编译的 WASM 已嵌入 `web/sky-core.js`，无需启动服务器。浏览器需要支持 WebAssembly。网页与原生扩展共同验证 124 个转换用例，详见 [网页 API](https://github.com/eeesssr/muscriptor2sky/blob/main/web/API.md)。

转换完成后，在「导出图片」中选择「格子谱」「简谱」或「格子谱+简谱」，点击「生成图片」。每种谱默认生成一张竖向长图，每行最多 8 格。勾选「每 8 行分页」可分张下载。如果浏览器拦截连续下载，可以分别点击生成的文件名保存。

---

## 安装 Python 命令行版

使用常规 CPython 3.8 或更高版本。pip 会按操作系统和 CPU 选择 `abi3` 扩展。Windows x64 用户也可[下载 Python 包](https://github.com/eeesssr/muscriptor2sky/releases/download/desktop-v2.2.1/muscriptor2sky-2.2.1-python.zip)，解压后在该目录执行 `python -m pip install --find-links . "muscriptor2sky[image]==2.2.1"`。如果平台没有匹配的 wheel，源码构建需要 Rust stable 和系统链接器。

**安装或升级 [PyPI](https://pypi.org/project/muscriptor2sky/) 上已发布的版本**

```bash
python -m pip install -U muscriptor2sky
python -m muscriptor2sky --version
muscriptor2sky song.mid
```

**需要导出图片时**，用 `[image]` 一并安装 Pillow。

```bash
python -m pip install -U "muscriptor2sky[image]"
sky2png song.txt
```

**从源码安装（开发用）**

先安装 Rust stable。Windows 使用 MSVC 和 Windows SDK。在虚拟环境中执行以下命令，修改 Rust 后重新执行安装步骤。

```bash
git clone https://github.com/eeesssr/muscriptor2sky.git
cd muscriptor2sky
python -m pip install -e ".[dev]"
python -c "import muscriptor2sky as m; print(m.CORE_VERSION)"
```

---

## 快速上手

### 命令行

```bash
# 最简单:生成同名 .txt
python -m muscriptor2sky song.mid

# 推荐:带上曲名作者,顺便自检
python -m muscriptor2sky song.mid -n "晴天" -a "周杰伦" --verify

# 想看看前几个音长什么样(简谱预览)
python -m muscriptor2sky song.mid --preview

# 想要图片(需要 Pillow)
python -m muscriptor2sky song.mid --png
```

默认只输出 `.txt` 这一个文件。简谱预览和图片都是按需的,
不加参数就不会生成,也不会多花时间。

### Windows 拖拽

先在仓库根目录完成上面的源码安装，确保 `python` 能加载 Rust 扩展。再把 `.mid` 文件拖到对应的 `.bat` 上。

| 文件 | 说明 | 适用场景 |
|---|---|---|
| `转换-C调默认.bat` | 标准输出,15 键白键 | ⭐ 大部分情况用这个 |
| `转换-定调版.bat` | 交互选调 | 乐器调在别的调时用 |
| `转换-虚音版.bat` | 实验性输出 | 研究用,见 [虚音说明](https://github.com/eeesssr/muscriptor2sky/blob/main/docs/虚音说明.md) |

详细说明看 [定调与 pitchLevel](https://github.com/eeesssr/muscriptor2sky/blob/main/docs/定调与pitchLevel.md)。

### Python API

一次转换可调用 `muscriptor2sky.convert_file(input_path, output_path, args)`，返回 `(notes, info)`。需要在转换前修改 MIDI 或在保存前编辑键位时，可以继续使用分步接口。

```python
import types
from muscriptor2sky.core import read_midi, midi_to_sky, write_sky

args = types.SimpleNamespace(
    root=60, transpose="auto", grid=0.25, max_poly=0,
    name="晴天", author="", arranged=None, transcribed=None,
    bpm=None, bits_per_page=16, pitch_level=0, encoding="utf-16",
)

m = read_midi("song.mid")
notes, info = midi_to_sky(m, args)
write_sky("song.txt", notes, args, info)
print(info["stat"])  # 转换统计
print(info["tempo"])  # initial / min / max 为演奏 BPM，forced 表示是否强制恒速
```

分步转换时，`Midi.track_names` 按原始轨道编号保存轨名。`SkyNote.layer` 是导出声部，`read_sky` 返回的音符顺序为 `(毫秒, 声部, 键位)`。

---

## 15 键与简谱对照

光遇键名从 0 开始计数:

| 键名 | 位置 | 简谱 |
|---|---|---|
| `1Key0` ~ `1Key6` | 1–7 | `1 2 3 4 5 6 7` |
| `1Key7` ~ `1Key13` | 8–14 | `1' 2' 3' 4' 5' 6' 7'` |
| `1Key14` | 15 | `1''` |

对应 MIDI 音高 C4(60) ~ C6(84)。

---

## 输出统计解读

运行后会显示:

```
输入: song.mid
音域: 15 键 C(60) ~ C(84)
移调: -2 半音   MIDI 速度 120 BPM   源音符: 34   鼓(丢弃): 16
映射: 精确 14 / 八度折叠 12 / 半音吸附 6 / 同键合并 2 / 超复音丢弃 0
输出音符: 32
[格式自检] 格式与时间网格检查通过
```

**关键指标**:
- **精确**: 音高正好落在白键上(越高越好)
- **半音吸附**: 黑键吸到白键(太多会走样)
- **八度折叠**: 超音域的音移了八度(少量正常)
- **旋律可弹性**按裁剪前的旋律计算，表示移调后无需半音吸附的比例。八度折叠不影响此值。
- **主旋律保留**表示追踪到的旋律音中最终写出的比例。多个起音被量化到同一时刻时，合并或限键可能降低这个比例。
- **最大复音**: 同时按几个键(>4 手弹不了)

---

## 常用参数

```bash
# 限制复音,适合密集的钢琴曲
python -m muscriptor2sky song.mid --max-poly 3

# 只要主旋律
python -m muscriptor2sky song.mid --max-poly 1

# 更细的网格,适合三十二分音符
python -m muscriptor2sky song.mid --grid 0.125

# 保持原调不移调
python -m muscriptor2sky song.mid --transpose none

# 换音域(从 A3 开始)
python -m muscriptor2sky song.mid --root 57
```

完整参数列表:

| 参数 | 默认 | 说明 |
|---|---|---|
| `-o, --out` | 正向同名 TXT，反向加 -restored.mid | 输出路径 |
| `--force` | 关 | 允许替换已有输出，输入文件仍受保护 |
| `-n, --name` | 文件名 | 曲名 |
| `-a, --author` | 空 | 作者 |
| `--arranged` | 空 | 编曲者(写入 `arrangedBy`) |
| `--transcribed` | 空 | 转谱者(写入 `transcribedBy`)。默认留空,不预设工具名 |
| `--bpm` | MIDI 速度 | 指定后强制恒速，覆盖曲中变速。TXT 的 `bpm` 字段由最终网格决定 |
| `--pitch-level` | 0 | 定调(0=C 调) |
| `--root` | 60 | 最低键 MIDI 音高，0–103。按此根音构建大调音阶 |
| `--transpose` | `auto` | 自动移调 |
| `--grid` | 0.25 | 以拍为单位。0 保留原始时间到整数毫秒，三连音可用 0.3333333333333333 |
| `--max-poly` | 0 | 同时按下的不同键数上限，0 不限，虚音也占名额 |
| `--virtual-notes` | 关 | [实验性虚音](https://github.com/eeesssr/muscriptor2sky/blob/main/docs/虚音说明.md)，名额不够时跳过整组 |
| `--verify` | 关 | 格式自检 |
| `--preview` | 关 | 额外打印简谱预览(**默认不打印**) |
| `--png` | 关 | 同时导出图片，需要 Pillow |
| `--mode` 或 `--png-mode` | `keys` | 配合 `--png` 使用，支持 `keys`、`numbers` 和 `both` |

`sky2png` 的参数:

| 参数 | 默认 | 说明 |
|---|---|---|
| `-o, --out` | 按谱种命名 | 单图指定完整路径，双图指定共同文件名 |
| `--force` | 关 | 允许替换已存在的图片 |
| `--mode` | `keys` | `keys` 格子谱 / `numbers` 简谱 / `both` 两种都导出 |
| `--scale` | 2 | 缩放倍数 |
| `--light` | 关 | 白底黑字,适合打印 |
| `--cols-per-row` | 8 | 键位谱与数字谱每行的格数，0 使用默认值 |
| `--beats-per-row` | 0 | 每行多少拍,优先于 `--cols-per-row` |
| `--beats-per-bar` | 4 | 每小节多少拍 |
| `--max-rows` | 0 | 每张最多几行,0=单张长图;设了会拆成多张 |
| `--no-legend` | 关 | 不画右上角键位图例 |
| `--no-bar-numbers` | 关 | 不画小节号 |
| `--no-meta` | 关 | 不画标题和参数行 |
| `-n, --name` | 谱面标题 | 覆盖标题 |

---

## 反向转换

把琴谱转回 MIDI,用来核对或听听效果:

```bash
python -m muscriptor2sky "晴天.txt"  # 生成 晴天-restored.mid
```

---

## 图片导出（键位谱 / 数字谱）

SkyStudio 的 `.txt` 只能在编辑器里打开,分享给别人不方便。`sky2png` 把琴谱直接画成图片:

```bash
python -m pip install "Pillow>=9.0"     # 已安装核心时只需补充 Pillow
sky2png song.txt -o sheet.png
```

选择「格子谱+简谱」会分别保存两种 PNG。单独导出时也使用相同的后缀。分页时两种谱各自从 1 开始编号，例如 `曲名_格子谱-1.png` 和 `曲名_简谱-1.png`。网页版还会为双图提供单独的下载链接。

**两种版式**

| 版式 | 长什么样 | 适合 |
|---|---|---|
| `--mode keys`(默认) | 每个时刻一个 5×3 方格,亮格就是要按的键 | 照着弹,不用认简谱 |
| `--mode numbers` | 竖排简谱数字 `1-7 / 1'-7' / 1''` | 习惯简谱的人 |

```bash
sky2png song.txt                          # 键位谱,黑底(默认)
sky2png song.txt --mode numbers            # song_简谱.png
sky2png song.txt --mode both               # song_格子谱.png 和 song_简谱.png
muscriptor2sky song.mid --png --mode both  # 同时生成 TXT 和两种图片
sky2png song.txt --light                   # 白底,适合打印
sky2png song.txt --max-rows 8              # 每张 8 行,自动拆成多张
sky2png song.txt --scale 3                 # 放大 3 倍,发原图不糊
```

**5×3 就是游戏里的真实键位**:

```
 1   2   3   4   5
 6   7   1'  2'  3'
 4'  5'  6'  7'  1''
```

图片右上角默认画一张带简谱标注的图例,拿到图就知道哪个格子对应哪个音。
不需要的话加 `--no-legend`。

**样例**(来自 `examples/flower-dance`,只截了前 6 行):

| 键位谱(黑底) | 数字谱 | 键位谱(白底) |
|---|---|---|
| ![](https://raw.githubusercontent.com/eeesssr/muscriptor2sky/main/docs/img/sample-keys.png) | ![](https://raw.githubusercontent.com/eeesssr/muscriptor2sky/main/docs/img/sample-numbers.png) | ![](https://raw.githubusercontent.com/eeesssr/muscriptor2sky/main/docs/img/sample-light.png) |

默认每行最多 8 格，每首一张竖向 PNG。同一时刻的和弦放在同一格，休止保留空格。以《Flower Dance》为例，键位谱为 1068 × 18352，数字谱为 708 × 21343。若查看软件限制图片高度，可指定 `--max-rows 8`，每 8 行另起一张。

**Python API**

```python
from muscriptor2sky import read_sky, save_sheet, RenderOptions

songs = read_sky("song.txt")
save_sheet(songs, RenderOptions(mode="keys", light=True), "sheet.png")
```

---

## 完整工作流:音频转琴谱

本工具只做 MIDI -> 琴谱这一段。音频转 MIDI 需要上游工具,下面两个都可以:

| 上游工具 | 地址 | 特点 |
|---|---|---|
| **MuScriptor** | [muscriptor.kyutai.org](https://muscriptor.kyutai.org/) | 网页版直接上传音频,也可本地跑 CLI |
| **听谱 Hearscore** | [hear-score.lirentech.net](https://hear-score.lirentech.net/) | 浏览器本地识别 MP3/WAV,带钢琴卷帘、变速试听,导出 MIDI/JSON |

两个都免费、都在本地或可本地处理。同一段音频用不同工具转出的 MIDI 会有差异,
哪个在 15 键上听着更像原曲就用哪个。

```bash
# 1. 用 MuScriptor 把音频转成 MIDI（也可用 Hearscore 网页导出 .mid）
#    用 --instruments 只要钢琴轨
muscriptor transcribe --model medium --instruments "acoustic_piano" audio.wav -o piano.mid

# 2. 转成光遇琴谱
#    --transcribed 记录「谁把音频转成的 MIDI」，这一步是 MuScriptor 就用它
#    用 Hearscore 转的就写 --transcribed Hearscore
python -m muscriptor2sky piano.mid -n "曲名" -a "作者" --transcribed MuScriptor --verify

# 3. 把 .txt 传到手机
#    Android: /sdcard/skyMusicAuto/
```

---

## 批量转换

```bash
# PowerShell
Get-ChildItem *.mid | ForEach-Object {
    python -m muscriptor2sky $_.FullName --verify
}

# bash
for f in *.mid; do python -m muscriptor2sky "$f" --verify; done
```

---

## 示例文件

[`examples/flower-dance/`](https://github.com/eeesssr/muscriptor2sky/tree/main/examples/flower-dance/) 里有个完整样例,可以用来验证工具行为:

```bash
python -m muscriptor2sky examples/flower-dance/input.mid \
    -o out.txt -n "DJ OKAWARI - Flower Dance" --verify
```

预期输出:

```
移调: +1 半音   起始 80.48 BPM（变速）   速度范围 76.36–106.17 BPM   源音符: 2584   鼓(丢弃): 945
映射: 精确 1348 / 八度折叠 846 / 半音吸附 48 / 同键合并 342 / 超复音丢弃 0
输出音符: 2242
定调: pitchLevel = 0（C 调，谱面按 15 键白键书写）
[可弹性] 旋律可用 15 键弹奏的比例 97.7%
[主旋律] 1314/1314 保留（100.0%）
时间网格: 谱面每格 25 ms  [间隔校验通过]
[格式自检] 编码 UTF-16LE(BOM) | 音符 2242 | 事件 1315 | 最大复音 6 | 时长 261.9s
[格式自检] 用到键位 [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14]
[格式自检] 格式与时间网格检查通过
```

---

## 工作原理

```
读 MIDI → 识别声部 → 追踪旋律 → 自动移调 → 确定吸附方向与八度
        → 计算实际起音时间 → 同键合并 → 限制复音 → 写入琴谱
```

### 移调与吸附

移调在 ±18 半音内搜索。同音高的旋律与伴奏权重按 5∶1 汇总，按实际目标音阶评估越界与半音吸附的代价。每个缺失音级在全曲共用一个方向，方向评分同时考虑音程误差、压成同音和反向。随后动态规划按乐句选择八度，尽量保留旋律走向。

### 复音

先按最终毫秒和键位合并，旋律优先。剩余名额按力度、时值、低音和和声分配。例如关掉移调时，和弦 `48、60、64、67` 的前两个音都落在键 0。设 `--max-poly 3` 后保留键 0、2、4。

### 谱面 BPM 与原曲速度

从 MIDI 转换时，网页版、桌面版、Python 命令行和转谱 Skill 都会显示演奏速度。变速曲标注起始 BPM，结果详情列出速度范围。指定强制恒速时，显示指定值。需要在图头保留演奏速度时，请在转换 MIDI 时同时导出图片（命令行加 `--png`）。

单独读取 TXT 时无法还原 MIDI 速度表。此时图片按毫秒标注每格时长，反向转换报告显示 TXT 时间网格。TXT 里的 `bpm` 用于计时，可能比演奏速度大很多。

恒速曲以整数格号计时，同一种时值使用相同的毫秒间隔。基本时值取整会带来少量整体速度偏差。变速曲先按 MIDI 速度事件换算，再寻找公共时间步长。精确到毫秒后若公约数为 1，默认模式会尝试更细的网格来减少间隔和起音误差。

**谱面 BPM 表示时间网格的刻度。** 例如前两拍 120 BPM，随后 80 BPM，拍长依次是 500 和 750 毫秒。两者的公约数是 250 毫秒，因此文件写入 240 BPM，分别用两格和三格表示原来的一拍。首音留白独立保留。

需要保留微小时间差时用 `--grid 0`。如果相邻间隔的公约数只有 1 毫秒，程序保留原始毫秒时间并提示兼容风险。图片会压缩过密的空列，不改变 txt 的时间戳。

---

## 常见问题

**Q: 播放出来低了一个音?**
键位从 0 起算。旋律和和弦的第一键分别是 `1Key0` 和 `2Key0`。

**Q: skyR 能播,SkyStudio 报错?**
先用 `--verify` 查看格式和网格提示。若关闭过量化，尝试恢复 `--grid 0.25`。自检只验证文件与时间间隔，不能替代实际导入测试。

**Q: 旋律跑调?**
看输出里的"半音吸附"占比。如果很高,说明原曲大量用黑键,15 键琴物理上弹不出来。这是乐器限制,不是转换错误。

判断标准:
- < 5%: 转换基本忠实
- 5~15%: 有明显改动
- \> 15%: 建议换曲或接受改编

**Q: 和弦太密弹不了?**
用 `--max-poly 3` 或 `--max-poly 1` 限制复音。

**Q: 中文乱码(Windows)?**
PowerShell 里先 `$env:PYTHONIOENCODING='utf-8'`,或直接用 `.bat` 文件。

---

## 版本历史

### m2sky 2.2.1（2026-12-28）

- 图片文件按谱种添加 `_格子谱` 或 `_简谱`，支持同时导出两种图片，页码分别计算。
- 修复桌面版导出无曲名 TXT 图片时可能崩溃的问题。

### m2sky 2.2.0（2026-12-25）

- MIDI 导入识别旋律轨和和弦轨，按声部写入 SkyStudio TXT。双声部 TXT 可还原为两条具名 MIDI 轨。
- 数字谱分行、简谱预览和转换统计保留声部。单轨和分工不明确的 MIDI 沿用原有转换方式。
- 桌面和网页支持单文件导入后自动转换，默认关闭。桌面批量任务保留确认步骤，网页保留手动下载。

### m2sky 2.1.0（2026-12-21）

- 网页、桌面、Python 和 Skill 统一显示 MIDI 演奏速度。变速曲显示起始 BPM 和速度范围，强制恒速时显示指定值。TXT 仍保留 SkyStudio 播放所需的时间网格。
- 从 MIDI 直接生成的 PNG 显示演奏速度。单独导入 TXT 时只标注时间网格。
- 网页更新时按版本加载脚本，避免离线缓存中的旧绘图脚本导致导图失败。浏览器拦截自动下载时，可手动保存生成的长图。

### m2sky 2.0.2（2026-12-20）

- Windows 桌面窗口支持手动和启动时自动检查更新。可关闭自动检查。只有点击下载按钮才会打开 GitHub Releases。
- 命令行默认保护已有文件。反向输出使用 `-restored.mid`，显式传入 `--force` 才能覆盖旧结果。Python 转换 API 使用 `args.force`，图片 API 使用 `force=True`。
- 保留 TXT 声部编号，反向 MIDI 将声部 1–9 分配给通道 0–8，声部 0 分配给通道 10，避开打击乐通道。独立曲目 Type 2 MIDI 会提示拆分。
- 格式自检覆盖全部曲目，拒绝负数和非整数毫秒。返回的统计仍对应第一首曲目。
- 修复网页低百分比显示和隐藏标题后图例消失的问题。明确请求 PNG 时，导出失败返回非零退出码，保留已写出的琴谱。

### m2sky 2.0.1 全平台（2026-12-20）

- 网页改用 Rust 编译的 WASM，保留离线打开、PWA 缓存、简谱预览和本地图片导出。
- Python 命令行与 Skill 共用 PyO3 扩展。`muscriptor2sky`、`sky2midi`、`sky2png` 和已有 Python 分步接口继续可用。源码安装增加 Rust 编译步骤。
- 网页、Python、Skill 和 Windows 桌面版统一编号。原有 13 份基准文件和 124 个转换用例保持不变。

### 桌面版 2.0.1、Python 1.7.1、网页 1.7.1_web（2026-12-20）

- [桌面版 Release](https://github.com/eeesssr/muscriptor2sky/releases/tag/desktop-v2.0.1) 提供 Windows x64 单文件 EXE，支持双向转换、批量导出和命令行调用。

- 键位谱和数字谱默认每行 8 格，最后一行按实际格数结束。每首曲子输出一张长图，手动分页仍可用。
- 长图分段绘制、连续编码为 PNG。网页新增「每 8 行分页」选项，更新离线缓存。数字谱保留同一时刻的全部键位。
- 桌面版首次读取 2.0.0 的原始分页设置时自动改为长图，保留自定义行列设置。[Skill 1.7.1](https://pypi.org/project/muscriptor2sky-skill/1.7.1/) 同步调整导图默认值。

### 桌面版 v2.0.0 — Windows 单文件版（2026-12-20）

- 新增 [m2sky 桌面版](https://github.com/eeesssr/muscriptor2sky/blob/main/desktop/README.md)，同一个 EXE 提供图形窗口和命令行。支持拖入多个同类型文件、深浅色、保存偏好和转换详情。
- 抽离 Rust 转换核心，兼容 MIDI 和 SkyStudio 琴谱双向转换。内置键位谱与数字谱 PNG 导出。
- Python 包、网页版与 Skill 继续使用原有实现和版本号。

### v1.7.0 — 节奏、和弦与长曲导出（2026-12-19）

- 修复长段等分音符偶发的吞拍与双倍间隔，改善变速曲的起音精度。`--grid 0` 关闭拍格量化，`--bpm` 明确为强制恒速，反向转换保留小数 BPM。
- 同毫秒同键先合并再裁剪复音。修复丢弃的旋律未计数、虚音键位错误、重复键和超出上限的问题。
- 移调按真实根音评分。旋律和伴奏统一吸附方向，旋律可弹性改按裁剪前旋律统计，`src_pitch` 记录原始 MIDI 音高。
- 用音高权重表、相邻音程统计、滚动代价行和二分速度查询降低长曲转换开销。
- 网页版 `1.7.0_web` 复用转换结果，新增根音、恒速、三连音与四键上限。网页和命令行逐页导出图片，压缩空列和末页留白。
- [Skill 1.7.0](https://github.com/eeesssr/muscriptor2sky-skill) 同步支持新版参数和网格提示。更新《Flower Dance》样例与图片，扩充到 124 个跨语言夹具用例。

### v1.6.2 — 15 键 MIDI 转换优化
- 按 MIDI tempo 段累计换算时间，修复曲中变速被忽略的问题
- 同声道同音高的重叠音符按 FIFO 配对，避免 note-off 提前截断音符
- 连贯声部追踪与乐句级音高映射，让旋律更贴近 15 键可弹范围
- 移调评分纳入伴奏，复音裁剪兼顾旋律、低音与和声，并严格遵守上限
- 网页版与 Python 版同步，新增重叠音符和变速夹具

### v1.6.1 — 简谱预览改为按需
- 命令行、网页版、skill 三处统一：**简谱预览默认不生成**
- 命令行新增 `--preview`（默认关），`--no-preview` 保留兼容
- 网页版简谱预览折叠成 `<details>`，展开时才现算
- 图片导出（`--png` / 「生成图片」）本来就是按需，这次没变
- 理由：转谱工具默认只该交一样东西 —— 琴谱 `.txt`。
  预览和图片是额外产物，用户没要求就不做，免得刷屏也免得白跑
- 新增 6 个 CLI 默认行为测试 + 网页 e2e 增加「未展开时预览必须为空」的断言

### v1.6.0 — 图片导出
- 新增 `sky2png`:把琴谱 txt 渲染成 PNG,支持键位谱(5×3 键盘)与数字谱(简谱)
- 新增 `RenderOptions` / `build_grid` / `render_song` / `save_sheet` API
- 支持黑底/白底、缩放、按行拆页、键位图例、小节号
- 时间网格直接对时间戳取整数 gcd,不经过 `60000/bpm` 浮点换算,
  避免 `bpm=319.1489...` 这类值累积误差导致错位
- Pillow 是**可选依赖**(`pip install "muscriptor2sky[image]"`),核心转换仍零依赖
- 新增 22 个测试;总计 77 个 Python 用例 + 237 个 JS 用例

### 网页版 1.6.1_web(不计入主仓库版本)
- 简谱预览折叠成 `<details>`,**展开时才现算** —— 不展开就不生成
- 与命令行、skill 保持同一条原则:用户没要求就不做多余的事

### 网页版 1.6.0_web(不计入主仓库版本)
- 网页版新增**图片导出**:转完直接点「生成图片」,键位谱/数字谱任选
- `web/sky-render.js` 是 `render.py` 的 Canvas 移植,布局算法与命令行版一致
- 长曲自动按每张 8 行拆开,发相册不会被压缩
- 新增 `web/tests/render.test.js`(26 个用例),含「画布尺寸必须等于 Python 版」的断言
- 新增 `web/tests/browser-check.js`:用 Chrome DevTools 协议验证真实绘制

### 网页版 1.5.0_web(不计入主仓库版本)
- 新增纯前端网页版:浏览器内完成转换,文件不上传,支持手机与离线(PWA)
- `web/sky-core.js` 是 `core.py` 的 1:1 JavaScript 移植,与命令行版逐字节等价
- 新增 118 个基准夹具用例,Python 与 JS 双端交叉校验
- 新增 GitHub Pages 自动部署与 CI(见 `.github/workflows/`)
- 命令行行为完全不变

> 另外,早期自适应定调实验版曾占用过 v1.5.0 / v1.5.1 的 tag,
> 那些提交保留在 `archive/auto-key` 分支上,从未进入 `main`,该编号作废。
> 所以图片导出这一版直接跳到 v1.6.0,不复用那两个号。

### v1.4.1 — 主旋律完整保留
- 修复主旋律在复音限制和同键合并时被丢弃的问题
- 实现优先级算法：主旋律永远优先保留，伴奏按显著性排序
- 主旋律存活率提升（5 份实测曲目，v1.4.0 → v1.4.1）：

  | 曲目 | 修复前 | 修复后 |
  |---|---|---|
  | 蝴蝶 | 89.8% | **100%** |
  | Flower Dance | 97.4% | **100%** |
  | 星降る海 | 98.0% | **100%** |
  | 纯蓝 | 99.3% | **100%** |
  | DAMIDAMI | 98.2% | **100%** |

- 默认路径（`--max-poly 0`）输出与 v1.4.0 逐音符一致，无回归
- 新增 `info["melody"]` 字段，可在代码里直接读到主旋律存活率
- 感谢 Claude(Anthropic) 的贡献

### v1.4.0 — 三种输出模式
- 分离为三条独立路径:C 调默认、定调版、虚音版
- 新增"可弹性"指标
- 修正了关于 `pitchLevel` 的理解

### v1.3.1 — 黑键吸附方向统一
- 修复同一音级映射到不同白键的问题
- 音级轮廓保真度 82.4% → 83.9%

### v1.3.0 — 旋律保真度修复
- 搜索范围扩展到 ±18 半音
- 旋律音正确率 74.4% → 82.0%
- 回环还原率 96.1% → 99.89%

### v1.2.0 — SkyStudio 时间网格修复
- 修复"skyR 能播、SkyStudio 报错"的问题
- 保证 `gcd(time) == 60000/bpm`

---

## 开发

转换逻辑在 `desktop/core/src/`。根目录 `Cargo.toml` 通过路径引用它，`bindings/lib.rs` 同时提供 PyO3 和 wasm-bindgen 入口。`bindings/sky-core.js` 是网页适配层，`web/sky-core.js` 由脚本生成。桌面程序仍在 `desktop/` 独立构建，详见 [桌面开发说明](https://github.com/eeesssr/muscriptor2sky/blob/main/desktop/README.md)。

在仓库根目录的虚拟环境中执行以下命令。wasm-bindgen CLI 的版本应与根目录 `Cargo.lock` 一致。

```bash
python -m pip install -e ".[dev]"
cargo test --locked --manifest-path desktop/Cargo.toml -p m2sky-core
python -m pytest -q
python tools/gen_fixtures.py --check
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked --bin wasm-bindgen
python tools/build_web.py
node --test web/tests/core.test.js web/tests/render.test.js
```

完整浏览器测试见 [web/tests/browser.md](https://github.com/eeesssr/muscriptor2sky/blob/main/web/tests/browser.md)。构建本机 wheel 可运行 `python -m pip install maturin` 和 `maturin build --release --locked`。仓库的测试、构建和网页发布任务均在 Windows 上运行。`.github/workflows/wheels.yml` 只构建 Windows x64 wheel 和源码包。

---

## 致谢

- [SkyStudio](https://play.google.com/store/apps/details?id=com.Maple.SkyStudio) — 光遇琴谱编辑器标准
- [MuScriptor](https://huggingface.co/MuScriptor/muscriptor-small) — 开放权重模型（非商业许可）
- [听谱 Hearscore](https://hear-score.lirentech.net/) — 浏览器本地音频转 MIDI 工具
- [skyR](https://github.com/iKeilo/skyR) — 开源光遇弹琴实现
- [SkyAutoPlayerScript](https://github.com/StageGuard/SkyAutoPlayerScript) — 提供社区谱面验证

## 许可

[MIT](https://github.com/eeesssr/muscriptor2sky/blob/main/LICENSE)
本项目为独立第三方工具，与 Mirelo / Kyutai 无关联，未获其背书
