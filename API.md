# 网页版 API · m2sky 2.2.2

`web/sky-core.js` 是包含 Rust WebAssembly 模块的经典脚本。`tools/build_web.py` 从 `desktop/core`、`bindings/lib.rs` 和 `bindings/sky-core.js` 构建它。运行时不需要额外请求 WASM 文件，支持 `file://` 和 Node。加载时同步初始化，失败时网页展示错误提示。

```html
<script src="sky-core.js"></script>
```

```js
const SkyCore = require('./web/sky-core.js');
const fs = require('node:fs');
const result = SkyCore.convert(fs.readFileSync('song.mid'), { fileName: 'song.mid' });
fs.writeFileSync(result.fileName, result.bytes);
```

## 导出表

| 成员 | 签名 | 说明 |
|---|---|---|
| `readRhythm` | `(bytes, opts) -> Rhythm` | 按原转换参数计算排版拍位，不重复进行旋律搜索 |
| `readMidi` | `(bytes: Uint8Array) -> Midi` | 解析标准 MIDI |
| `midiToSky` | `(midi: Midi, opts: Opts) -> {notes: SkyNote[], info: Info}` | 核心转换 |
| `writeSky` | `(notes, opts, info) -> {bytes: Uint8Array, text: string}` | 生成 SkyStudio 谱面字节 |
| `convert` | `(bytes: Uint8Array, opts: Opts) -> {bytes, text, notes, info, fileName}` | 一步到位（UI 主要用这个） |
| `readSky` | `(bytes: Uint8Array) -> Song[]` | 读琴谱（反向） |
| `skyToMidi` | `(songs: Song[], opts: Opts) -> Uint8Array` | 琴谱 -> MIDI（反向） |
| `skyrParse` | `(bytes: Uint8Array) -> Verify` | 格式自检 |
| `preview` | `(notes: SkyNote[]) -> string` | 简谱预览文本 |
| `DEFAULTS` | `Opts` | 默认参数（见下） |
| `VERSION` | `string` | Rust 内核的版本号，与 Python 包一致 |
| `BACKEND` | `string` | `rust-wasm` |

所有错误一律 `throw new Error('中文说明')`，UI 直接展示 `e.message`。

## Opts（对应 CLI 参数）

| 键 | 类型 | 默认 | 对应 CLI |
|---|---|---|---|
| `name` | string 或 null | null | `-n` |
| `author` | string 或 null | null | `-a` |
| `arranged` | string 或 null | null | `--arranged` |
| `transcribed` | string 或 null | null | `--transcribed` |
| `bpm` | number 或 null | null | `--bpm` |
| `bitsPerPage` | int | 16 | `--bits-per-page` |
| `pitchLevel` | int | 0 | `--pitch-level` |
| `virtualNotes` | bool | false | `--virtual-notes` |
| `encoding` | 'utf-16' 或 'utf-8' | 'utf-16' | `--encoding` |
| `root` | int | 60 | `--root` |
| `transpose` | 'auto' 或 'none' | 'auto' | `--transpose` |
| `lowDrift` | boolean | false | `--low-drift`，仅作用于非零拍格 |
| `grid` | number | 0.25 | `--grid` |
| `maxPoly` | int | 0 | `--max-poly` |
| `ppq` | int | 480 | `--ppq` |
| `noteLen` | number 或 null | null | `--note-len`，按谱面拍还原 |
| `noteMs` | number 或 null | null | `--note-ms`，按毫秒还原 |
| `includeRhythm` | boolean | false | 请求 `info.rhythm` 供导图使用 |
| `fileName` | string 或 null | null | `-o`（仅用于生成默认输出名） |

### 转换约定

- `root` 为 0–103 的整数。移调按该根音的大调键表评分，`pitchLevel` 只写入谱面元数据。
- `bpm: null` 跟随变速，正数覆盖为恒速。`grid: 0` 保留原始起音到整数毫秒。输出 `info.bpm` 表示 TXT 的时间网格刻度，写谱时不要用演奏速度替换。
- `info.tempo` 给出演奏速度（BPM）。`initial` 是开头的速度，`min` 和 `max` 统计到最后一个起音为止。指定恒速时三者均为指定值，`forced` 为 `true`。
- `gridOk` 检查不同起音的间隔公约数是否至少为 2 ms 且等于 `60000 / bpm`，首音留白单独处理。单一时刻按所选格长校验。
- 同时刻同键先合并再裁剪，`maxPoly` 为 0 时不限。虚音只在剩余名额足够时整组补齐。
- `srcPitch` 保存合并后胜出音符的原始 MIDI 音高，额外虚音为 0。`playability` 是裁剪前主旋律移调后无需半音吸附的百分比。

- `readMidi` 以原始轨号为索引返回 `track_names`，未命名的轨道对应空字符串。分步调用 `midiToSky` 时请保留此数组和每个音符的 `track`。
- `convert` 和 `midiToSky` 识别成对的旋律轨与和弦轨，分别返回 `layer = 1` 和 `layer = 2`。单轨或无法确定分工时维持单层。双声部 `preview` 分别标明两个声部，`skyToMidi` 将只有第 1、2 层且均有音符的谱面写成两条具名轨道。
- `readSky` 保留 0–9 的声部编号，省略前缀时为 1。反向 MIDI 将 1–9 映射到通道 0–8，0 映射到通道 10。
- `skyToMidi` 的 `noteMs` 和 `noteLen` 互斥。两者省略时取 0.25 谱面拍与 100 毫秒中的较大者。自动和毫秒模式在同声部同键重奏时截短。两个不同起音若映射到同一 tick，请提高 PPQ。
- `pitchLevel` 必须在 0 至 11 之间，`bitsPerPage` 必须为正的 32 位有符号整数，`isEncrypted` 应为布尔值。自检拒绝类型错误和越界值。
- `writeSky` 拒绝空谱和时间倒序的列表。自检的最大复音按同刻不同物理键统计。
- `skyrParse` 校验每首曲目并返回首曲统计。时间必须是非负整数毫秒。Type 2 MIDI 需要先拆成独立文件。

## 数据结构

    Midi      = { notes: Note[], ppq: int, tempos: [tick, us][], meters: [tick, numerator, denominator][], drums: int, ntracks: int, track_names: string[] }
    Note      = { start: int, dur: int, pitch: int, vel: int, ch: int, track: int }
    SkyNote   = { time: int, key: int, layer: int, srcPitch: int, how: string }
    Song      = { name, author, bpm, bitsPerPage, pitchLevel, notes: [ms, layer, idx][] }
    Info      = { transpose, bpm, tempo: { initial, min, max, forced }, unitMs,
                  range: [lo, hi], stat: {...}, drums, src,
                  playability, melody: { total, kept, rate }, pitchLevel, gridOk,
                  timeUnitBeats, maxDriftMs, rhythm?: { beats: number[], meters: [beat, numerator, denominator][] } }
    Verify    = { name, encoding, noteCount, eventCount, polyphony, durationMs, keysUsed }

`stat` 的键与 Python 完全一致：`exact / octave / snapped / merged / dropped`，虚音模式下多一个 `virtual`。

## 兼容性验证

Rust 负责银行家舍入、浮点 BPM 序列化和 BOM 编解码。`convert` 一次接收 MIDI 字节与选项，返回原始琴谱字节、音符和统计值。分步接口支持修改 MIDI 或琴谱后继续转换。反向转换使用第一首曲目。损坏文件、加密谱面、越界按键和非法参数会报错。

`web/tests/fixtures/` 保留迁移前的 124 个用例，包含 MIDI 字节、参数、统计、预期错误和输出哈希。以下命令检查 Python 绑定、WASM 的分步和整曲接口。变速、和弦和主旋律等行为另有独立断言。

```bash
python tools/gen_fixtures.py --check
node --test web/tests/core.test.js
```

## 图片导出（sky-render.js）

先加载同一版本的 `sky-core.js`，再加载 `sky-render.js`。时间轴、起音列和 MIDI 小节由 Rust 统一计算，JavaScript 负责分页、Canvas 绘制与 PNG 编码。Node 中直接导入 `sky-render.js` 会自动加载相邻的核心脚本。

| 导出 | 签名 | 说明 |
|---|---|---|
| `buildGrid` | `(song, rhythm?, barOverride?) -> Grid` | 由 MIDI 拍位或 TXT 时间间隔决定起音列与小节 |
| `plan` | `(song, opts) -> Plan` | 纯计算，算出尺寸与分页，**不碰 canvas** |
| `drawPage` | `(canvas, song, plan, pageIndex) -> void` | 复用画布绘制一页，编号从 0 开始 |
| `renderSong` | `(song, opts) -> HTMLCanvasElement[]` | 需要浏览器环境 |
| `renderSongs` | `(songs, opts) -> HTMLCanvasElement[]` | 多首曲子 |
| `pagePng` | `(canvas, song, plan, pageIndex, cancelled?) -> Promise<Blob>` | 导出单张 PNG，支持 CompressionStream 时分段绘制长图 |
| `pageStrips` | `(plan, pageIndex) -> Iterator` | 逐段返回完整的行范围和像素高度 |
| `toBlob` | `(canvas) -> Promise<Blob>` | 转 PNG |

`plan()` 与 `buildGrid()` 是纯函数，能在 Node 里直接单测 ——
`web/tests/render.test.js` 就是这么做的，里面有一组「尺寸必须与 Python 版一致」的断言。

    node --test web/tests/render.test.js

`drawPage` 需要真实 canvas，只能用浏览器验证。本仓库的做法是启动
Chrome 的 DevTools 协议跑一遍（见 `web/tests/browser.md`）。

键位谱和数字谱默认每行 8 格，`maxRows: 0` 表示整首一张。指定正数可分页。

将转换结果的 `info.tempo` 作为 `opts.tempo` 传给渲染器可在图头标明演奏速度。单独读取 TXT 无法还原 MIDI 的变速信息，图片仅标注每格的近似毫秒数。

默认不返回 `info.rhythm`。可在转换时指定 `includeRhythm: true`，或在首次导图时用 `SkyCore.readRhythm(bytes, opts)` 延迟计算并复用时间轴。请保留转换时的原始参数。

显式请求排版数据后，传入 `SkyRender.plan(song, {tempo: result.info.tempo, rhythm: result.info.rhythm})` 可按 MIDI 拍位和拍号绘制小节，显式 `beatsPerBar` 可覆盖为固定四分音符数。`rhythm.beats` 与不同的起音逐一对应，单位为四分音符。`grid.bars` 给出每小节的首个可见列与原始小节编号，`barNumbers` 为各行小节编号。`beatsPerBar` 默认为 `null`，重复调用 `normalizeOpts` 仍跟随 MIDI。`barCols` 仅表示开头拍号下的名义列数，变拍请使用 `grid.bars`。`info.maxDriftMs` 是按拍量化后对齐 TXT 网格的最大偏差。

仅有 TXT 时，图片先用整数时间差计算网格。细网格会优先尝试恢复符合全部起音的稳定格长，不能恢复时再压缩空列，同一时刻的和弦仍在同一列，不同起音至少相隔一列。每一页使用自己的 `plan.pages[i].height`，`plan.height` 表示最大页高。

## 隐私

首次访问和更新离线缓存时，浏览器请求静态站点资源。转换、预览及导出只读取本地数据，MIDI 文件不会上传。
