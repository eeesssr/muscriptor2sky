# muscriptor2sky

[![PyPI](https://img.shields.io/pypi/v/muscriptor2sky.svg)](https://pypi.org/project/muscriptor2sky/)
[![Python](https://img.shields.io/pypi/pyversions/muscriptor2sky.svg)](https://pypi.org/project/muscriptor2sky/)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

把 MIDI 文件转成光遇 15 键琴谱,输出 SkyStudio 能直接读的 `.txt` 格式。也支持反向转换,把琴谱还原成 MIDI。

这个工具接受任何标准 MIDI 文件——DAW 导出的、手写的、MuScriptor/MT3 转谱的都可以。生成的琴谱能被 SkyStudio 和各种光遇弹琴工具直接使用。

**三种用法**

| 方式 | 适合谁 | 怎么用 |
|---|---|---|
| 🌐 **网页版** | 手机 / 不想装 Python | 打开网页 → 选文件 → 下载 `.txt` |
| 💻 **命令行** | 批量处理 / 脚本集成 | `python -m muscriptor2sky song.mid` |
| 🖼️ **图片导出** | 想发群 / 打印 / 不装 SkyStudio | `sky2png song.txt` |

网页版是**纯前端**的:文件在你自己的浏览器里处理,**不会上传到任何服务器**。
代码里不存在任何上传路径,断网也能用。

**主要特性**
- 兼容 SkyStudio 格式标准(UTF-16LE + BOM)
- 零依赖,只用 Python 标准库
- 自动移调,让旋律尽量落在 15 个白键上
- 黑键智能吸附到最近的白键
- 内置格式校验(`--verify`)
- 支持双向转换
- 琴谱可导出成**图片**(键位谱 / 数字谱),不用装 SkyStudio 也能看
- 网页版与命令行版**逐字节等价**(118 个夹具用例交叉验证)

---

## 网页版（推荐给手机用户）

直接用浏览器打开:

**https://eeesssr.github.io/muscriptor2sky/**

三步:

1. 把 `.mid` 文件拖进虚线框(手机上是点一下选文件)
2. 点「转换」
3. 点「下载 .txt」—— 也可以点「生成图片」直接存到相册

> 简谱预览默认折叠，点开才算 —— 不点就不会白跑一遍。

> **隐私**:所有计算都在你的浏览器里完成。文件不会离开你的设备,
> 也不会产生任何网络请求。这不是承诺,是架构决定的 —— 页面没有任何上传代码。
>
> 网页版支持 PWA,在手机浏览器里「添加到主屏幕」后可以离线使用。

网页版和命令行版跑的是同一套算法。`web/sky-core.js` 是 `core.py` 的逐字节移植,
由 118 个基准夹具用例保证两者输出完全一致(见 [web/API.md](web/API.md))。

网页版也能**导出图片**:转完之后点「生成图片」,键位谱/数字谱任选,
长曲子自动按每张 8 行拆开。这部分是 `web/sky-render.js`,移植自 `render.py`,
布局算法与命令行版一致(有断言比对画布尺寸)。

---

## 安装

需要 Python 3.8+。核心转换**零第三方依赖**;图片导出额外需要 Pillow。

**从 PyPI 安装（推荐）**:

```bash
pip install muscriptor2sky                 # 只要 MIDI -> 琴谱
pip install "muscriptor2sky[image]"        # 还要导出图片
```

装完直接用:

```bash
muscriptor2sky song.mid
sky2png song.txt
```

**从源码安装（开发用）**:

```bash
git clone https://github.com/eeesssr/muscriptor2sky.git
cd muscriptor2sky
pip install -e .
```

**不装也能跑**（克隆后直接调用）:

```bash
git clone https://github.com/eeesssr/muscriptor2sky.git
cd muscriptor2sky
python -m muscriptor2sky song.mid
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

把 `.mid` 文件拖到 `.bat` 上就行。仓库里有三个:

| 文件 | 说明 | 适用场景 |
|---|---|---|
| `转换-C调默认.bat` | 标准输出,15 键白键 | ⭐ 大部分情况用这个 |
| `转换-定调版.bat` | 交互选调 | 乐器调在别的调时用 |
| `转换-虚音版.bat` | 实验性输出 | 研究用,见 [虚音说明](docs/虚音说明.md) |

详细说明看 [定调与 pitchLevel](docs/定调与pitchLevel.md)。

### Python API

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
```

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
音域: 15 键 C 大调 C(60) ~ C(84)
移调: -2 半音   bpm: 120   源音符: 34   鼓(丢弃): 16
映射: 精确 14 / 八度折叠 12 / 半音吸附 6 / 同键合并 2 / 超复音丢弃 0
输出音符: 32
[格式自检] 通过,可直接被 APP 播放
```

**关键指标**:
- **精确**: 音高正好落在白键上(越高越好)
- **半音吸附**: 黑键吸到白键(太多会走样)
- **八度折叠**: 超音域的音移了八度(少量正常)
- **主旋律保留**: 连贯旋律声部有多少音符写进了谱面(应为 100%)
- **最大复音**: 同时按几个键(>4 手弹不了)

---

## 常用参数

```bash
# 限制复音,适合密集的钢琴曲
python -m muscriptor2sky song.mid --max-poly 3

# 只要主旋律
python -m muscriptor2sky song.mid --max-poly 1

# 更细的网格,适合十六分音符
python -m muscriptor2sky song.mid --grid 0.125

# 保持原调不移调
python -m muscriptor2sky song.mid --transpose none

# 换音域(从 A3 开始)
python -m muscriptor2sky song.mid --root 57
```

完整参数列表:

| 参数 | 默认 | 说明 |
|---|---|---|
| `-o, --out` | 同名 .txt | 输出路径 |
| `-n, --name` | 文件名 | 曲名 |
| `-a, --author` | 空 | 作者 |
| `--arranged` | 空 | 编曲者(写入 `arrangedBy`) |
| `--transcribed` | 空 | 转谱者(写入 `transcribedBy`)。默认留空,不预设工具名 |
| `--bpm` | MIDI 速度 | 只影响编辑器显示 |
| `--pitch-level` | 0 | 定调(0=C 调) |
| `--root` | 60 | 最低键音高 |
| `--transpose` | `auto` | 自动移调 |
| `--grid` | 0.25 | 量化网格 |
| `--max-poly` | 0 | 复音上限 |
| `--verify` | 关 | 格式自检 |
| `--preview` | 关 | 额外打印简谱预览(**默认不打印**) |
| `--png` | 关 | 额外导出键位谱图片,需 Pillow(**默认不导出**) |

`sky2png` 的参数:

| 参数 | 默认 | 说明 |
|---|---|---|
| `-o, --out` | 同名 .png | 输出路径 |
| `--mode` | `keys` | `keys` 键位谱 / `numbers` 数字谱 |
| `--scale` | 2 | 缩放倍数 |
| `--light` | 关 | 白底黑字,适合打印 |
| `--cols-per-row` | 16 / 32 | 每行多少列(按版式自动取默认) |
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
python -m muscriptor2sky "晴天.txt" -o 晴天.mid
```

---

## 图片导出（键位谱 / 数字谱）

SkyStudio 的 `.txt` 只能在编辑器里打开,分享给别人不方便。`sky2png` 把琴谱直接画成图片:

```bash
pip install "muscriptor2sky[image]"     # 图片导出需要 Pillow
sky2png song.txt -o sheet.png
```

**两种版式**

| 版式 | 长什么样 | 适合 |
|---|---|---|
| `--mode keys`(默认) | 每个时刻一个 5×3 方格,亮格就是要按的键 | 照着弹,不用认简谱 |
| `--mode numbers` | 竖排简谱数字 `1-7 / 1'-7' / 1''` | 习惯简谱的人 |

```bash
sky2png song.txt                          # 键位谱,黑底(默认)
sky2png song.txt --mode numbers            # 数字谱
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
| ![](docs/img/sample-keys.png) | ![](docs/img/sample-numbers.png) | ![](docs/img/sample-light.png) |

不加 `--max-rows` 时整首是一张长图(《Flower Dance》约 9000 像素高)。
发微信/贴吧建议加 `--max-rows 8`,一张 8 行,不会被压糊。

**Python API**

```python
from muscriptor2sky import read_sky, save_sheet, RenderOptions

songs = read_sky("song.txt")
save_sheet(songs, RenderOptions(mode="keys", light=True, max_rows=8), "sheet.png")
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

[`examples/flower-dance/`](examples/flower-dance/) 里有个完整样例,可以用来验证工具行为:

```bash
python -m muscriptor2sky examples/flower-dance/input.mid \
    -o out.txt -n "DJ OKAWARI - Flower Dance" --verify
```

预期输出:

```
移调: +1 半音   bpm: 319   源音符: 2584   鼓(丢弃): 945
映射: 精确 1570 / 八度折叠 627 / 半音吸附 48 / 同键合并 339 / 超复音丢弃 0
输出音符: 2245
定调: pitchLevel = 0（C 调，谱面按 15 键白键书写）
[可弹性] 旋律可用 15 键弹奏的比例 98.1%
[主旋律] 1314/1314 保留（100.0%）
时间网格: 单位 1 拍 = 188 ms  [SkyStudio 兼容]
[格式自检] 编码 UTF-16LE(BOM) | 音符 2245 | 事件 1313 | 最大复音 6 | 时长 318.3s
[格式自检] 通过，可直接被 APP 播放
```

---

## 工作原理

```
读 MIDI(跳过打击乐) → 按 tempo 段换算时间 → 跟踪连贯旋律声部 →
搜索最佳移调量 → 按乐句优化可弹音高 → 和弦感知地裁剪复音 →
时间量化 → 写 UTF-16LE+BOM
```

### 移调算法

在 ±18 半音(3 个八度)内搜索,同时给连贯旋律和伴奏音评分。随后按乐句联合选择可弹音高,在保留旋律走向的同时减少不必要的八度折叠和半音吸附。

实测效果(178 份社区谱面):回环还原率从 96.1% 提升到 99.89%。

### 黑键吸附

每个黑键音级统一朝一个方向吸附,而不是逐音决定。这样同一个音级在整首曲子里总是落到同一个白键上,避免"同一句旋律重奏时音名变了"的问题。

实测星降る海:修复前 C# 被映射到 G/A/B 三个不同白键,修复后固定一个。

### SkyStudio 时间模型

SkyStudio 要求 `gcd(time 间隔) == 60000/bpm`,否则播放速度会变。工具会自动调整 bpm 来满足这个条件,保证速度准确。

---

## 常见问题

**Q: 播放出来低了一个音?**
键名是 0 基的,第一键是 `1Key0` 不是 `1Key1`。

**Q: skyR 能播,SkyStudio 报错?**
这是时间网格问题,v1.2 已修复。用 `--verify` 自检。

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

> **关于版本号**:网页版只是同一套算法的另一个入口,**不算主仓库的功能更新**,
> 所以它有自己的编号(`1.6.1_web`),与 Python 包的版本号分开走。
> 主仓库当前版本是 v1.6.1。
>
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

```bash
# Python 测试
python run_tests.py
# 或用 pytest
pip install pytest && pytest

# 网页版与命令行版的逐字节一致性测试
python tools/gen_fixtures.py                  # 用 Python 生成基准夹具
node --test web/tests/core.test.js            # JS 核心必须全部通过（逐字节）

# 网页版图片导出
node --test web/tests/render.test.js          # 布局算法（含与 Python 版的尺寸比对）
node web/tests/browser-check.js               # 真实浏览器绘制（需本机 Chrome）
```

测试覆盖:音高映射、键位约定、MIDI 解析、黑键吸附、复音限制、主旋律保留、编码、往返一致性、图片导出。

图片导出的测试在 Pillow 缺失时自动跳过 —— 核心功能仍然零依赖可测。

网页版核心 `web/sky-core.js` 不依赖任何 npm 包,也不需要用构建工具 ——
直接用 `<script>` 引入即可,双击 `web/index.html` 就能在本地跑。

---

## 致谢

- [SkyStudio](https://play.google.com/store/apps/details?id=com.Maple.SkyStudio) — 光遇琴谱编辑器标准
- [MuScriptor](https://huggingface.co/MuScriptor/muscriptor-small) — 开放权重模型（非商业许可）
- [听谱 Hearscore](https://hear-score.lirentech.net/) — 浏览器本地音频转 MIDI 工具
- [skyR](https://github.com/iKeilo/skyR) — 开源光遇弹琴实现
- [SkyAutoPlayerScript](https://github.com/StageGuard/SkyAutoPlayerScript) — 提供社区谱面验证

## 许可

[MIT](LICENSE)
本项目为独立第三方工具，与 Mirelo / Kyutai 无关联，未获其背书
