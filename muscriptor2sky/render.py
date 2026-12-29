#!/usr/bin/env python3
# -*- coding: utf-8 -*-
r"""
render.py
=========

把 SkyStudio 琴谱 txt 渲染成图片：键位谱（游戏 5x3 键盘）或数字谱（简谱）。

输入是 muscriptor2sky 生成的、或任何兼容 SkyStudio 规范的 .txt
（UTF-16LE + BOM 的 JSON 数组）。输出 PNG。

为什么需要这个
--------------
SkyStudio 的 .txt 只能在编辑器里打开，分享给别人不方便：截图会糊，
也没法一眼看完一首。渲染成图片可以直接发群、存相册、打印出来贴在琴旁边。

两种版式
--------
键位谱（--mode keys，默认）
    每个时间点画一个 5x3 方格，亮起来的格子就是这一拍要按的键。
    5x3 就是游戏里 15 键乐器的真实排布：

        1   2   3   4   5
        6   7   1'  2'  3'
        4'  5'  6'  7'  1''

    不用认简谱也能照着弹，这是它相对数字谱的唯一优势。

数字谱（--mode numbers）
    每个时间点竖着写简谱数字，1-7 / 1'-7' / 1''，与 core.preview() 一致。

时间网格
--------
使用整数起音间隔的最大公约数。变速谱时间单位很细时，只对图像压缩空列，
保留每个独立起音，不会改写原始谱面。

许可证：MIT
"""

from __future__ import annotations

import argparse
from bisect import bisect_right
import math
import os
import sys
import struct
import zlib
from dataclasses import dataclass, replace
from typing import Dict, Iterator, List, Optional, Sequence, Tuple

from .core import DEGREE_NAMES, format_tempo, read_sky, _value
from ._output import output_file

# ============================================================ 常量

KEY_COLS = 5            # 游戏内 15 键排成 3 行 x 5 列
KEY_ROWS = 3
KEY_COUNT = KEY_COLS * KEY_ROWS

MAX_SUBDIVISION = 16    # 最多把一拍切成 16 份（64 分音符），防病态输入

DARK = {
    "bg": (0, 0, 0),
    "fg": (255, 255, 255),
    "grid": (120, 120, 120),
    "dim": (150, 150, 150),
    "line": (235, 235, 235),
}
LIGHT = {
    "bg": (255, 255, 255),
    "fg": (0, 0, 0),
    "grid": (95, 95, 95),
    "dim": (110, 110, 110),
    "line": (20, 20, 20),
}

_FONT_CANDIDATES = [
    # Windows
    r"C:\Windows\Fonts\msyh.ttc",
    r"C:\Windows\Fonts\msyhbd.ttc",
    r"C:\Windows\Fonts\Deng.ttf",
    r"C:\Windows\Fonts\simhei.ttf",
    r"C:\Windows\Fonts\simsun.ttc",
    # macOS
    "/System/Library/Fonts/PingFang.ttc",
    "/System/Library/Fonts/STHeiti Light.ttc",
    "/Library/Fonts/Arial Unicode.ttf",
    # Linux
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
]

_font_path_cache: Optional[str] = None
_font_path_done = False
_font_cache: Dict[Tuple[str, int], object] = {}


# ============================================================ 依赖

def _require_pil():
    """惰性导入 Pillow，缺失时给一句能直接照做的提示。"""
    try:
        from PIL import Image, ImageDraw, ImageFont
    except ImportError:  # pragma: no cover - 取决于运行环境
        raise RuntimeError(
            '图片导出需要 Pillow。安装：pip install "muscriptor2sky[image]"'
        )
    return Image, ImageDraw, ImageFont


def _font_path() -> Optional[str]:
    """找一个能显示中文的字体；找不到就返回 None（用 Pillow 内置字体）。"""
    global _font_path_cache, _font_path_done
    if _font_path_done:
        return _font_path_cache
    _font_path_done = True
    for p in _FONT_CANDIDATES:
        if os.path.isfile(p):
            _font_path_cache = p
            break
    return _font_path_cache


def _font(size: int):
    """按像素大小取字体（带缓存）。"""
    _, _, ImageFont = _require_pil()
    key = (str(_font_path()), int(size))
    hit = _font_cache.get(key)
    if hit is not None:
        return hit
    path = _font_path()
    font = None
    if path:
        try:
            font = ImageFont.truetype(path, int(size))
        except Exception:
            font = None
    if font is None:
        try:
            font = ImageFont.load_default(size=int(size))
        except TypeError:  # Pillow < 9.2 没有 size 参数
            font = ImageFont.load_default()
    _font_cache[key] = font
    return font


# ============================================================ 工具

def _fmt_duration(ms: float) -> str:
    total = int(round(max(0.0, ms) / 1000.0))
    return "%d:%02d" % (total // 60, total % 60)


def _fmt_num(v: float) -> str:
    if abs(v - round(v)) < 1e-6:
        return str(int(round(v)))
    return ("%.2f" % v).rstrip("0").rstrip(".")


def _draw_text(draw, xy, text, font, fill, anchor: str = "la", max_width=None) -> None:
    """手工对齐，不依赖 font 的 anchor 支持（内置位图字体没有 anchor）。"""
    if not text:
        return
    try:
        if max_width is not None and draw.textlength(text, font=font) > max_width:
            lo, hi = 0, len(text)
            while lo < hi:
                mid = (lo + hi + 1) // 2
                if draw.textlength(text[:mid] + "…", font=font) <= max_width:
                    lo = mid
                else:
                    hi = mid - 1
            text = text[:lo] + "…" if lo else ""
        l, t, r, b = draw.textbbox((0, 0), text, font=font)
    except Exception:  # pragma: no cover - 极旧 Pillow
        l, t, r, b = 0, 0, 0, 0
    w, h = r - l, b - t
    x, y = float(xy[0]), float(xy[1])
    if anchor[0] == "m":
        x -= w / 2.0 + l
    elif anchor[0] == "r":
        x -= w + l
    else:
        x -= l
    if anchor[1] == "m":
        y -= h / 2.0 + t
    elif anchor[1] == "b":
        y -= h + t
    else:
        y -= t
    draw.text((x, y), text, font=font, fill=fill)


# ============================================================ 网格

@dataclass
class Grid:
    """一首曲子的时间网格。"""

    t0: int                  # 第一个音的时间（ms）
    t1: int                  # 最后一个音的时间（ms）
    cell_ms: float           # TXT 格长或 MIDI 图片的平均格长（ms）
    cells_per_beat: int      # 一拍几个格
    columns: Dict[int, List[int]]   # 列号 -> 该列按下的键索引（升序）
    max_chord: int           # 最大复音
    parts: Optional[Dict[int, Tuple[List[int], List[int]]]] = None
    bars: Optional[Dict[int, int]] = None

    @property
    def total_cols(self) -> int:
        return max(self.columns) + 1 if self.columns else 0

    @property
    def duration_ms(self) -> int:
        return max(0, self.t1 - self.t0)


def build_grid(song: dict, rhythm=None, bar_override=None) -> Grid:
    """把 songNotes 摊到时间网格上。

    直接导出使用 MIDI 拍位。单独的 TXT 使用时间差公约数，必要时压缩空列。
    """
    notes = song.get("notes") or []
    if not notes:
        raise ValueError("琴谱里没有任何音符，无法渲染")

    bpm = float(song.get("bpm") or 300.0)
    if bpm <= 0:
        bpm = 300.0

    times = [int(n[0]) for n in notes]
    t0, t1 = min(times), max(times)

    uniq = sorted(set(times))
    parts = {} if {n[1] for n in notes} == {1, 2} else None
    axis = _value("axis", [uniq, bpm, parts is not None, rhythm, bar_override])
    cell_ms, cells_per_beat = axis["cellMs"], axis["cellsPerBeat"]
    positions = dict(zip(uniq, axis["positions"]))
    columns: Dict[int, List[int]] = {}
    for t, layer, idx in notes:
        col = positions[int(t)]
        if parts is not None:
            lane = parts.setdefault(col, ([], []))[layer - 1]
            if idx not in lane:
                lane.append(int(idx))
        keys = columns.setdefault(col, [])
        if idx not in keys:
            keys.append(int(idx))
    for keys in columns.values():
        keys.sort()

    if parts is not None:
        for pair in parts.values():
            for lane in pair:
                lane.sort(reverse=True)
    max_chord = max((len(v) for v in columns.values()), default=1)
    return Grid(
        t0=t0,
        t1=t1,
        cell_ms=cell_ms,
        cells_per_beat=cells_per_beat,
        columns=columns,
        max_chord=max_chord,
        parts=parts,
        bars=dict(axis["bars"]) or None,
    )


# ============================================================ 选项

@dataclass
class RenderOptions:
    mode: str = "keys"          # keys | numbers | both
    scale: float = 2.0
    light: bool = False
    cols_per_row: int = 0       # 0 = 默认每行 8 格
    beats_per_row: int = 0      # >0 时优先于 cols_per_row
    beats_per_bar: Optional[int] = None
    max_rows: int = 0           # 0 = 单张长图
    legend: bool = True
    bar_numbers: bool = True
    meta: bool = True
    title: Optional[str] = None
    tempo: Optional[dict] = None  # 转换时的 info["tempo"]，仅用于图头
    rhythm: Optional[dict] = None  # 仅用于与该 MIDI 对应的单首谱面
    bar_override: Optional[int] = None


def default_cols_per_row(mode: str) -> int:
    return 8


# ============================================================ 版式

# 数字谱的列宽/行距（相对字号）
_NUM_COL_EM = 3.6
_NUM_LINE_EM = 1.35
_NUM_MIN_LINES = 2          # 至少留两行，免得全单音的曲子挤成一条


def _num_col_h(lines: int, s: float) -> float:
    """数字谱一行的高度：按这一行实际的最大复音算。"""
    fs = 10.0 * s
    return max(_NUM_MIN_LINES, lines) * fs * _NUM_LINE_EM


def _metrics(scale: float, mode: str, max_chord: int) -> dict:
    """算出所有与像素有关的尺寸（未乘 scale 的都用 scale 乘过）。

    数字谱的行高按「整首最大复音」算一个上限，实际每一行会按自己的复音
    重算（见 render_song），否则只有一处 5 音和弦就会让全篇都空 5 行。
    """
    s = float(scale)
    if mode == "keys":
        cell = 11.0 * s
        col_w = KEY_COLS * cell
        col_h = KEY_ROWS * cell
        col_gap = 4.0 * s
    else:
        fs = 10.0 * s
        col_w = _NUM_COL_EM * fs
        col_h = _num_col_h(max_chord, s)
        col_gap = 0.0
    return {
        "s": s,
        "cell": cell if mode == "keys" else 0.0,
        "col_w": col_w,
        "col_h": col_h,
        "col_gap": col_gap,
        "row_gap": 9.0 * s,
        "margin": 16.0 * s,
        "fs_title": 15.0 * s,
        "fs_meta": 9.0 * s,
        "fs_digit": 10.0 * s,
        "fs_small": 7.5 * s,
        "legend_cell": 22.0 * s if mode == "keys" else 0.0,
    }


def _row_max_chord(grid: Grid, first_col: int, last_col: int) -> int:
    """某一行实际的最大复音。"""
    n = 0
    for c in range(first_col, last_col):
        keys = grid.columns.get(c)
        if keys:
            n = max(n, len(keys))
    return max(1, n)


def render_song(song: dict, opts: Optional[RenderOptions] = None) -> List[object]:
    """渲染一首曲子，返回 PIL.Image 列表（多页时有多张）。"""
    return [img for layout in _layouts(opts or RenderOptions())
            for img, _ in _iter_pages(song, layout)]


def _iter_pages(song: dict, opts: RenderOptions) -> Iterator[Tuple[object, int]]:
    """供内存 API 使用，一页对应一张完整的 Pillow 图像。"""
    for image, pages, _, _ in _iter_strips(song, opts, 0):
        yield image, pages


def _iter_strips(song: dict, opts: RenderOptions, strip_height: int):
    """输出像素带、曲目页数、当前页完整高度、是否为本页最后一带。"""
    Image, ImageDraw, _ = _require_pil()
    colors = LIGHT if opts.light else DARK
    # Preserve RGB for render_song() callers. Saved PNGs use the grayscale palette.
    if strip_height:
        colors = {k: rgb[0] for k, rgb in colors.items()}
    s = float(opts.scale)

    if not math.isfinite(s) or s <= 0:
        raise ValueError("缩放倍数应为正数")
    override = opts.bar_override
    if override is None:
        override = opts.beats_per_bar
    grid = build_grid(song, opts.rhythm, override)
    boundaries = list(grid.bars or {})
    m = _metrics(s, opts.mode, grid.max_chord)
    col_step = m["col_w"] + m["col_gap"]

    # ---- 每行放多少列
    if opts.beats_per_row > 0:
        cols_per_row = max(1, int(round(opts.beats_per_row * grid.cells_per_beat)))
    elif opts.cols_per_row > 0:
        cols_per_row = max(1, int(opts.cols_per_row))
    else:
        cols_per_row = default_cols_per_row(opts.mode)

    bar_cols = max(1, int(round((override or 4) * grid.cells_per_beat)))
    total_cols = max(1, grid.total_cols)
    if total_cols > 2_000_000:
        raise ValueError("乐谱留白过长，请检查琴谱时间")
    total_rows = max(1, (total_cols + cols_per_row - 1) // cols_per_row)

    rows_per_page = opts.max_rows if opts.max_rows > 0 else total_rows
    rows_per_page = max(1, rows_per_page)
    pages = max(1, (total_rows + rows_per_page - 1) // rows_per_page)

    # ---- 尺寸
    margin = m["margin"]
    parts = grid.parts if opts.mode == "numbers" else None
    bar_num_w = 34.0 * s if opts.bar_numbers else 0.0
    if parts:
        bar_num_w += 26.0 * s

    legend_w = 0.0
    legend_h = 0.0
    if opts.mode == "keys" and opts.legend:
        legend_w = KEY_COLS * m["legend_cell"]
        legend_h = KEY_ROWS * m["legend_cell"]

    head_h = 0.0
    if opts.meta:
        head_h = m["fs_title"] * 1.7 + m["fs_meta"] * 2.0 + 12.0 * s
    if legend_h:
        head_h = max(head_h, legend_h + 6.0 * s)

    score_w = cols_per_row * col_step - m["col_gap"]
    inner_w = max(score_w + bar_num_w, legend_w)
    width = int(math.ceil(inner_w + margin * 2))

    # 每一行的高度：键位谱固定，数字谱按该行实际复音算
    chord_offsets = {}

    def row_height(row_idx: int) -> float:
        if opts.mode != "numbers":
            return m["col_h"]
        fc = row_idx * cols_per_row
        lc = min(fc + cols_per_row, total_cols)
        if parts:
            upper = lower = 1
            for col in range(fc, lc):
                if col in parts:
                    a, b = parts[col]
                    upper, lower = max(upper, len(a)), max(lower, len(b))
            chord_offsets[row_idx] = (13.5 * upper + 3) * s
            return chord_offsets[row_idx] + 13.5 * lower * s
        return _num_col_h(_row_max_chord(grid, fc, lc), s)

    row_heights = [row_height(r) for r in range(total_rows)]

    # 每页只为自己的行留空间。末页可能更短，数字谱各页的最大复音也会不同。
    foot_h = 18.0 * s if pages > 1 else 0.0
    for page in range(pages):
        start = page * rows_per_page
        hs = row_heights[start:start + rows_per_page]
        body_h = sum(hs) + len(hs) * m["row_gap"]
        height = math.ceil(margin * 2 + head_h + body_h + foot_h)
        if width > 65535 or height > 0x7fffffff:
            raise ValueError("图片尺寸过大，请降低缩放倍数或减少列数")
        # 仅在两行之间切分，按绝对坐标取整，不累计像素误差。
        top = first = 0
        row_top = margin + head_h
        bottom_y = row_top
        for r, rh in enumerate(hs):
            bottom_y += rh + m["row_gap"]
            last = r + 1 == len(hs)
            bottom = height if last else round(bottom_y - m["row_gap"] / 2)
            if not last and (not strip_height or bottom - top < strip_height):
                continue
            img = Image.new("L" if strip_height else "RGB", (width, bottom - top), colors["bg"])
            d = ImageDraw.Draw(img)
            y = margin

            # ---------- 头部
            if top == 0 and opts.meta:
                text_w = width - margin * 2 - bar_num_w - legend_w - (10 * s if legend_w else 0)
                title = opts.title if opts.title is not None else (song.get("name") or "")
                _draw_text(d, (margin + bar_num_w, y), title,
                           _font(int(m["fs_title"])), colors["fg"], anchor="la", max_width=text_w)

                y += m["fs_title"] * 1.7

                bpm = float(song.get("bpm") or 300.0)
                if bpm <= 0:
                    bpm = 300.0
                bits = []
                if opts.tempo:
                    bits.append(format_tempo(opts.tempo, compact=True))
                bits.extend(["%d 音" % len(song.get("notes") or []), _fmt_duration(grid.duration_ms)])
                if not opts.rhythm and (not opts.tempo or grid.cell_ms > 60000.0 / bpm + 1e-6):
                    bits.append("约 %s ms/格" % _fmt_num(grid.cell_ms))
                pl = int(song.get("pitchLevel") or 0)
                bits.append("C 调" if pl == 0 else "pitchLevel %d" % pl)
                _draw_text(d, (margin + bar_num_w, y), " · ".join(bits),
                           _font(int(m["fs_meta"])), colors["dim"], anchor="la", max_width=text_w)
                y += m["fs_meta"] * 2.0 + 12.0 * s

            if top == 0 and legend_w:
                _draw_legend(d, m, colors, width - margin - legend_w, margin)

            row_y = row_top - top
            for row_idx in range(start + first, start + r + 1):
                rh = row_heights[row_idx]
                first_col = row_idx * cols_per_row
                last_col = min(first_col + cols_per_row, total_cols)

                if opts.bar_numbers:
                    bar_no = (grid.bars[boundaries[bisect_right(boundaries, first_col) - 1]]
                              if grid.bars else first_col // bar_cols + 1)
                    _draw_text(d, (margin, row_y + rh / 2.0), "[%d]" % bar_no,
                               _font(int(m["fs_small"])), colors["dim"], anchor="lm")

                base_x = margin + bar_num_w
                if parts:
                    chord_y = row_y + chord_offsets[row_idx]
                    for label, y0 in (("旋律", row_y), ("和弦", chord_y)):
                        _draw_text(d, (base_x - 26 * s, y0 + 6.75 * s), label,
                                   _font(int(8 * s)), colors["dim"], anchor="lm")
                for cidx in range(first_col, last_col):
                    cx = base_x + (cidx - first_col) * col_step
                    keys = grid.columns.get(cidx) or []
                    if opts.mode == "keys":
                        _draw_key_grid(d, m, colors, cx, row_y, keys)
                    elif parts:
                        if cidx in parts:
                            upper, lower = parts[cidx]
                            _draw_numbers(d, m, colors, cx, row_y, upper)
                            _draw_numbers(d, m, colors, cx, chord_y, lower)
                    else:
                        _draw_numbers(d, m, colors, cx, row_y, keys)

                # 小节线（含收尾线）
                line_top = row_y - 3.0 * s
                line_h = rh + 6.0 * s
                lw = max(1, int(round(s * 0.75)))
                marks = [c for c in range(first_col, last_col)
                         if (c in grid.bars if grid.bars else c % bar_cols == 0)]
                if last_col not in marks:
                    marks.append(last_col)
                for cidx in marks:
                    lx = base_x + (cidx - first_col) * col_step - m["col_gap"] / 2.0
                    if cidx > first_col:
                        lx -= s * 0.5
                    d.rectangle([lx, line_top, lx + lw, line_top + line_h],
                                fill=colors["line"])

                row_y += rh + m["row_gap"]

            # ---------- 页脚
            if last and pages > 1:
                _draw_text(d, (width / 2.0, height - top - margin - 5.0 * s),
                           "%d / %d" % (page + 1, pages),
                           _font(int(m["fs_small"])), colors["dim"], anchor="mb")

            yield img, pages, height, last
            top, first, row_top = bottom, r + 1, bottom_y


def _draw_key_grid(draw, m: dict, colors: dict, x: float, y: float,
                   keys: Sequence[int]) -> None:
    """画一个 5x3 的键位方格。"""
    cell = m["cell"]
    lw = max(1, int(round(m["s"] * 0.75)))
    ks = set(keys)
    for n in range(KEY_COUNT):
        gx = x + (n % KEY_COLS) * cell
        gy = y + (n // KEY_COLS) * cell
        filled = n in ks
        draw.rectangle(
            [gx, gy, gx + cell - 1, gy + cell - 1],
            fill=colors["fg"] if filled else None,
            outline=colors["grid"],
            width=lw,
        )


def _draw_numbers(draw, m: dict, colors: dict, x: float, y: float,
                  keys: Sequence[int]) -> None:
    """竖排写简谱数字。"""
    fs = m["fs_digit"]
    lh = fs * _NUM_LINE_EM
    font = _font(int(fs))
    for i, k in enumerate(keys):
        deg = DEGREE_NAMES[k] if 0 <= k < len(DEGREE_NAMES) else "?"
        _draw_text(draw, (x + m["col_w"] / 2.0, y + i * lh + lh / 2.0), deg,
                   font, colors["fg"], anchor="mm")


def _draw_legend(draw, m: dict, colors: dict, x: float, y: float) -> None:
    """右上角画一个带简谱标注的小键盘，说明哪个格子是哪个音。"""
    cell = m["legend_cell"]
    font = _font(int(cell * 0.46))
    lw = max(1, int(round(m["s"] * 0.75)))
    for n in range(KEY_COUNT):
        gx = x + (n % KEY_COLS) * cell
        gy = y + (n // KEY_COLS) * cell
        draw.rectangle([gx, gy, gx + cell - 1, gy + cell - 1],
                       outline=colors["grid"], width=lw)
        _draw_text(draw, (gx + cell / 2.0, gy + cell / 2.0), DEGREE_NAMES[n],
                   font, colors["dim"], anchor="mm")


# ============================================================ 保存

def _chunk(f, kind: bytes, data: bytes):
    f.write(struct.pack(">I", len(data)))
    f.write(kind)
    f.write(data)
    f.write(struct.pack(">I", zlib.crc32(data, zlib.crc32(kind))))


def _save_png(f, bands, img, height, last):
    """把同一页的各带写进一条 PNG 压缩流，只保留一段位图。"""
    f.write(b"\x89PNG\r\n\x1a\n")
    _chunk(f, b"IHDR", struct.pack(">IIBBBBB", img.width, height, 8, 0, 0, 0, 0))
    compressor = zlib.compressobj(3)
    while True:
        try:
            pixels = memoryview(img.tobytes())
            stride = img.width
            for start in range(0, len(pixels), stride):
                block = compressor.compress(b"\0") + compressor.compress(pixels[start:start + stride])
                if block:
                    _chunk(f, b"IDAT", block)
            del pixels
        finally:
            img.close()
        if last:
            break
        img, _, _, last = next(bands)
    _chunk(f, b"IDAT", compressor.flush())
    _chunk(f, b"IEND", b"")


IMAGE_LABELS = {"keys": "格子谱", "numbers": "简谱", "both": "格子谱+简谱"}


def _layouts(opts: RenderOptions):
    if opts.mode == "both":
        return (replace(opts, mode="keys"), replace(opts, mode="numbers"))
    if opts.mode not in IMAGE_LABELS:
        raise ValueError("图片版式应为 keys、numbers 或 both")
    return (opts,)


def save_sheet(songs: Sequence[dict], opts: Optional[RenderOptions] = None,
               out: Optional[str] = None, *, force=False, source=None, base_path=None) -> List[str]:
    """自动命名附加谱种。单图尊重显式路径，双图将显式路径作为共同前缀。"""
    if not songs:
        raise ValueError("没有任何内容可渲染")
    opts = opts or RenderOptions()
    stem = os.path.splitext(out or base_path or source or "sheet")[0]
    written = []
    for layout in _layouts(opts):
        if out and opts.mode != "both":
            path = os.fspath(out)
        else:
            path = "%s_%s.png" % (stem, IMAGE_LABELS[layout.mode])
        written.extend(_save_layout(songs, layout, path, force, source))
    return written


def _save_layout(songs, opts, out, force, source):
    base, ext = os.path.splitext(out)
    ext = ext or ".png"
    written: List[str] = []
    for song in songs:
        bands = _iter_strips(song, opts, 1024)
        for img, pages, height, last in bands:
            path = out
            if len(songs) > 1 or pages > 1:
                path = "%s-%d%s" % (base, len(written) + 1, ext)
            try:
                with output_file(path, source=source, force=force) as f:
                    if last:
                        img.save(f, format="PNG", compress_level=3)
                    else:
                        _save_png(f, bands, img, height, last)
            finally:
                img.close()
            written.append(path)
    return written


# ============================================================ CLI

def build_parser() -> argparse.ArgumentParser:
    ap = argparse.ArgumentParser(
        prog="sky2png",
        description="把 SkyStudio 琴谱 txt 渲染成图片（键位谱 / 数字谱）",
        epilog="示例: sky2png song.txt -o sheet.png --mode keys",
    )
    ap.add_argument("input", help="SkyStudio 琴谱 .txt（UTF-16LE / UTF-8 均可）")
    ap.add_argument("-o", "--out", default=None, help="默认加 _格子谱 或 _简谱。双图模式下指定共同文件名")
    ap.add_argument("--force", action="store_true", help="允许覆盖已有输出，仍保护输入文件")
    ap.add_argument("--mode", choices=tuple(IMAGE_LABELS), default="keys",
                    help="keys=格子谱（默认）| numbers=简谱 | both=格子谱+简谱")
    ap.add_argument("--scale", type=float, default=2.0, help="缩放倍数，默认 2")
    ap.add_argument("--light", action="store_true", help="白底黑字（适合打印）")
    ap.add_argument("--cols-per-row", type=int, default=0,
                    help="每行多少列，0=使用默认的 8 格")
    ap.add_argument("--beats-per-row", type=int, default=0,
                    help="每行多少拍（优先于 --cols-per-row），0=不指定")
    ap.add_argument("--beats-per-bar", type=int, default=4, help="每小节多少拍，默认 4")
    ap.add_argument("--max-rows", type=int, default=0,
                    help="每张图最多多少行，0=单张长图（默认）；设了会拆成多张")
    ap.add_argument("--no-legend", action="store_true", help="不画右上角键位图例")
    ap.add_argument("--no-bar-numbers", action="store_true", help="不画小节号")
    ap.add_argument("--no-meta", action="store_true", help="不画标题和参数行")
    ap.add_argument("-n", "--name", default=None, help="覆盖标题")
    return ap


def main(argv=None) -> int:
    args = build_parser().parse_args(argv)
    try:
        songs = read_sky(args.input)
    except FileNotFoundError:
        print("错误: 找不到文件 %s" % args.input, file=sys.stderr)
        return 1
    except Exception as e:
        print("错误: 读取琴谱失败: %s" % e, file=sys.stderr)
        return 1

    opts = RenderOptions(
        mode=args.mode,
        scale=args.scale,
        light=args.light,
        cols_per_row=args.cols_per_row,
        beats_per_row=args.beats_per_row,
        beats_per_bar=args.beats_per_bar,
        max_rows=args.max_rows,
        legend=not args.no_legend,
        bar_numbers=not args.no_bar_numbers,
        meta=not args.no_meta,
        title=args.name,
    )
    try:
        written = save_sheet(songs, opts, args.out, force=args.force, source=args.input)
    except (RuntimeError, OSError, ValueError) as e:
        print("错误: %s" % e, file=sys.stderr)
        return 1

    total = sum(len(s.get("notes") or []) for s in songs)
    print("输入: %s（%d 首, %d 个音）" % (os.path.basename(args.input), len(songs), total))
    print("版式: %s | 缩放 %g | %s" % (
        IMAGE_LABELS[args.mode],
        args.scale,
        "白底" if args.light else "黑底",
    ))
    for p in written:
        try:
            from PIL import Image as _I
            with _I.open(p) as im:
                size = "%dx%d" % im.size
        except Exception:  # pragma: no cover
            size = "?"
        print("已写出: %s (%s)" % (p, size))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
