# 示例：DJ OKAWARI - Flower Dance

一份完整的「MuScriptor 转谱 MIDI → 光遇琴谱」样例，可以用来验证工具行为。

## 文件

| 文件 | 说明 |
|---|---|
| `input.mid` | **MuScriptor 输出的原始 MIDI**（多轨，含打击乐） |
| `output.txt` | 用本工具转换出的光遇琴谱（SkyStudio 格式） |

## 复现命令

```bash
python -m muscriptor2sky examples/flower-dance/input.mid \
    -o examples/flower-dance/output.txt \
    -n "DJ OKAWARI - Flower Dance" \
    --verify
```

## 1.7.0 转换结果

```text
移调: +1 半音   谱面 BPM: 2400   源音符: 2584   鼓(丢弃): 945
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

## 如何核对节奏与复音

这份 MIDI 含 100 个速度事件。按默认 0.25 拍量化后有 1314 个不同起音。第一音在 2982 ms，最后一音在 261857 ms。格式自检的事件数包含开头的留白，因此比起音数多一。

谱面将 25 ms 作为一个单位，写入 `60000 / 25 = 2400` BPM。相邻起音之间可以有很多格，最常见的实际间隔是 150 ms。默认键位谱每张 8 行，共 14 张。图片压缩空列，只影响版面。

在仓库根目录核对时间与按键是否重复：

```python
from functools import reduce
from math import gcd
from muscriptor2sky import read_sky

song = read_sky("examples/flower-dance/output.txt")[0]
notes = song["notes"]
times = sorted({t for t, _, _ in notes})
step = reduce(gcd, (b - a for a, b in zip(times, times[1:])))
assert step == 25 and len(times) == 1314
assert len(notes) == len(set(notes)) == 2242
```

运行 `python -m pytest -q muscriptor2sky/tests/test_timing_and_chords.py` 还能检查样例逐字节复现、每个起音相对量化后 MIDI 时间轴的误差，以及复音上限 1 到 4 的保留情况。

---

原曲版权归 DJ OKAWARI 所有。本目录仅提供**格式转换的技术样例**，
用于验证工具输出，不构成对原作品的授权或分发。
