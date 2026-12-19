#!/usr/bin/env python3
# -*- coding: utf-8 -*-
r"""
core.py
=======

把任意 MIDI 转换成「Sky: Children of the Light」（光遇）15 键琴谱 .txt，
也能反向把琴谱还原成 MIDI。

典型上游是 MuScriptor / MT3 这类音频转谱模型，但本模块接受任何标准 MIDI：
DAW 导出的工程、手写的谱子、其它转谱工具的输出都行。

输出格式按 SkyStudio 的琴谱规范生成（UTF-16LE + BOM 的 JSON 数组）：
    [{"name":...,"author":...,...,"bpm":300,"bitsPerPage":16,
      "pitchLevel":0,...,"songNotes":[{"time":400,"key":"1Key5"}, ...]}]

之所以是这个格式：SkyStudio 是光遇琴谱的事实标准编辑器，它定义的谱面规范
被一系列自动弹琴工具沿用。所以本项目以「兼容 SkyStudio 谱面规范」作为格式依据，
而不是绑定某一家播放器的内部实现。

15 键 ↔ 简谱对照（键名是 0 基编号）：
    1Key0  1Key1  1Key2  1Key3  1Key4  1Key5  1Key6      ->  1 2 3 4 5 6 7
    1Key7  1Key8  1Key9  1Key10 1Key11 1Key12 1Key13     ->  1' 2' 3' 4' 5' 6' 7'
    1Key14                                               ->  1''

    键名约定：数字部分是 0 基的键位索引，没有 +1 偏移。
    "^(?:\d)?Key(\d+)$" 式的前缀数字不参与音高计算。

音高：C 大调 15 键，C4(60) ~ C6(84)。可用 --root 改八度。

用法：
    python -m muscriptor2sky song.mid                    # MIDI -> 琴谱 txt
    python -m muscriptor2sky song.mid -o out.txt -n 曲名 -a 作者
    python -m muscriptor2sky song.mid --grid 0.125 --max-poly 4
    python -m muscriptor2sky song.txt -o song.mid        # 反向：琴谱 -> MIDI（用于核对）

许可证：MIT
"""

from __future__ import annotations

import json
import os
import re
import struct
from bisect import bisect_right
from collections import Counter, deque
from math import gcd, isfinite
from pathlib import Path
from dataclasses import dataclass, field
from typing import Dict, List, Optional, Sequence, Tuple

# ============================================================ 常量

MAJOR_STEPS = [0, 2, 4, 5, 7, 9, 11]
DEGREE_NAMES = ["1", "2", "3", "4", "5", "6", "7",
                "1'", "2'", "3'", "4'", "5'", "6'", "7'",
                "1''"]
NOTE_NAMES = ["C", "Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"]
CONSONANT = {0, 3, 4, 5, 7, 8, 9}

# ---------------------------------------------------------------------------
# 虚音（combination tone）表
# ---------------------------------------------------------------------------
#
# 15 键是纯白键乐器，5 个黑键（C# D# F# G# A#）弹不出来。
# 理论上，同时按下两个白键会在耳内产生「差音」(difference tone)，
# 其频率 = |f2 - f1|，可以落在缺失的半音上。
#
# 下表是穷举 15 键全部两两组合（差音与立方差音 2f1-f2）后，
# 对每个缺失音级取误差最小的方案（误差单位：音分，<20 分才算听得准）。
#
# 格式: 目标音级 -> (键索引 a, 键索引 b, 音分误差, 效应说明)
#
# ⚠️ 重要的物理限制（实测频谱验证，不是理论推导） ----
# 用钢琴式谐波叠加合成后做 FFT，目标频率处的能量比基音低 67~102 dB。
# 也就是说：差音在数学上精确存在（误差 5~6 音分），
# 但在实际响度下被两个基音完全掩蔽，人耳听不到。
# 且凑虚音所需的音程都是 11~23 半音的不协和音程，本身很刺耳。
#
# 所以「虚音模式」只作为**实验性输出**保留：
# 它让谱面在物理上多出一条本不存在的音，实际听感通常是「按错的两个音」。
# G#(8) 没有任何方案误差小于 20 音分（最好 25.9 分），因此不可用。
VIRTUAL_NOTE_TABLE = {
    1:  (6, 14, 5.5, "差音 B4+C6 -> C#5"),   # C#
    3:  (3, 9, 6.1, "差音 F4+E5 -> D#4"),     # D#
    6:  (2, 10, 5.5, "差音 E4+F5 -> F#4"),      # F#
    8:  None,                                   # G# 无可用方案（最好 25.9 分）
    10: (0, 6, 6.1, "差音 C4+B4 -> A#3"),     # A#
}


def virtual_pair_for(pitch_class: int):
    """返回该黑键音级对应的「虚音两键组合」，不可用则返回 None。"""
    return VIRTUAL_NOTE_TABLE.get(pitch_class % 12)


def virtual_coverage(missing: Sequence[int]) -> Dict[int, bool]:
    """给出每个缺失音级是否能被虚音覆盖。"""
    return {pc: VIRTUAL_NOTE_TABLE.get(pc % 12) is not None for pc in missing}


def build_keys(root: int = 60, count: int = 15) -> List[int]:
    """C 大调 15 键的音高表。"""
    keys: List[int] = []
    octave = 0
    i = 0
    while len(keys) < count:
        keys.append(root + octave * 12 + MAJOR_STEPS[i % 7])
        i += 1
        if i % 7 == 0:
            octave += 1
    return keys


def key_id(index: int, layer: int = 1) -> str:
    """0 基索引 -> 琴谱里的 key 字符串。"""
    return "%dKey%d" % (layer, index)


# ============================================================ MIDI 读取

def _read_varlen(buf: bytes, pos: int) -> Tuple[int, int]:
    val = 0
    while True:
        if pos >= len(buf):
            raise ValueError("MIDI 变长字段不完整")
        b = buf[pos]
        pos += 1
        val = (val << 7) | (b & 0x7F)
        if not (b & 0x80):
            return val, pos


def _write_varlen(v: int) -> bytes:
    out = bytearray([v & 0x7F])
    v >>= 7
    while v:
        out.insert(0, 0x80 | (v & 0x7F))
        v >>= 7
    return bytes(out)


@dataclass
class Note:
    start: int      # tick
    dur: int        # tick
    pitch: int
    vel: int
    ch: int
    track: int


@dataclass
class Midi:
    notes: List[Note] = field(default_factory=list)
    ppq: int = 480
    tempos: List[Tuple[int, int]] = field(default_factory=list)
    drums: int = 0
    ntracks: int = 0


def read_midi(path: str) -> Midi:
    raw = Path(path).read_bytes()
    if len(raw) < 14 or raw[:4] != b"MThd":
        raise ValueError("不是标准 MIDI 文件（缺少 MThd 头）")
    hdr_len = struct.unpack(">I", raw[4:8])[0]
    _fmt, ntrk, division = struct.unpack(">HHH", raw[8:14])
    if not division or hdr_len < 6 or 8 + hdr_len > len(raw):
        raise ValueError("无效的 MIDI 文件头或 PPQ")
    if division & 0x8000:
        raise ValueError("不支持 SMPTE 时间格式")
    m = Midi(ppq=division, ntracks=ntrk)
    pos = 8 + hdr_len

    for trk_i in range(ntrk):
        if pos + 8 > len(raw) or raw[pos:pos + 4] != b"MTrk":
            raise ValueError("MIDI 轨道头缺失或不完整")
        ln = struct.unpack(">I", raw[pos + 4:pos + 8])[0]
        if pos + 8 + ln > len(raw):
            raise ValueError("MIDI 轨道不完整")
        trk = raw[pos + 8:pos + 8 + ln]
        pos += 8 + ln
        i = 0
        tick = 0
        status = None
        active: Dict[Tuple[int, int], deque] = {}

        while i < len(trk):
            delta, i = _read_varlen(trk, i)
            tick += delta
            if i >= len(trk):
                break
            b0 = trk[i]
            if b0 & 0x80:
                status = b0
                i += 1
            elif status is None:
                i += 1
                continue

            if status == 0xFF:
                if i >= len(trk):
                    raise ValueError("MIDI 元事件不完整")
                mtype = trk[i]
                i += 1
                ln2, i = _read_varlen(trk, i)
                if i + ln2 > len(trk):
                    raise ValueError("MIDI 元事件长度超出轨道")
                payload = trk[i:i + ln2]
                i += ln2
                if mtype == 0x51 and ln2 == 3:
                    m.tempos.append((tick, (payload[0] << 16) | (payload[1] << 8) | payload[2]))
                status = None
                continue

            if status in (0xF0, 0xF7):
                ln2, i = _read_varlen(trk, i)
                i += ln2
                status = None
                continue

            hi = status & 0xF0
            ch = status & 0x0F
            if hi in (0xC0, 0xD0):      # 单数据字节
                if i >= len(trk):
                    break
                i += 1
                continue
            if i + 1 >= len(trk):
                break
            d1, d2 = trk[i], trk[i + 1]
            i += 2

            if ch == 9:                 # 打击乐
                if hi == 0x90 and d2 > 0:
                    m.drums += 1
                continue

            if hi == 0x90 and d2 > 0:
                active.setdefault((ch, d1), deque()).append((tick, d2))
            elif hi == 0x80 or (hi == 0x90 and d2 == 0):
                queue = active.get((ch, d1))
                if queue:
                    st, v = queue.popleft()
                    m.notes.append(Note(st, max(tick - st, 1), d1, v, ch, trk_i))
                    if not queue:
                        del active[(ch, d1)]

        for (ch, p), queue in active.items():
            for st, v in queue:
                m.notes.append(Note(st, max(division // 4, 1), p, v, ch, trk_i))

    m.notes.sort(key=lambda n: (n.start, n.pitch))
    return m


# ============================================================ tick -> 毫秒

class TempoMap:
    """按 tick 累计微秒 × PPQ，查询时才除以 PPQ，避免逐段累加浮点误差。"""

    def __init__(self, ppq: int, tempos: Sequence[Tuple[int, int]]):
        if ppq <= 0:
            raise ValueError("PPQ 必须大于 0")
        self.ppq = ppq
        # 同一时刻后写的速度生效。不能按 (tick, us) 排序，否则会选最慢的。
        changes = {0: 500000}
        changes.update(tempos)
        self.starts: List[int] = []
        self.segs: List[Tuple[int, int, int]] = []
        prev_tick = prev_us = elapsed = 0
        for tick, us in sorted(changes.items()):
            if tick < 0 or us <= 0:
                raise ValueError("无效的 MIDI 速度事件")
            if us == prev_us:
                continue
            elapsed += (tick - prev_tick) * prev_us
            self.starts.append(tick)
            self.segs.append((tick, elapsed, us))
            prev_tick, prev_us = tick, us

    def to_ms(self, tick: float) -> float:
        start, elapsed, us = self.segs[max(0, bisect_right(self.starts, tick) - 1)]
        return (elapsed + (tick - start) * us) / self.ppq / 1000.0

    def ms_per_beat(self) -> float:
        return self.segs[0][2] / 1000.0

    def bpm(self) -> int:
        return int(round(60000000.0 / self.segs[0][2]))

    def min_ms_per_beat(self) -> float:
        return min(s[2] for s in self.segs) / 1000.0


def _select_melody(notes: Sequence[Note], ppq: int) -> List[Note]:
    """Track a coherent, high-register voice through each phrase."""
    by_onset: Dict[int, List[Note]] = {}
    for note in notes:
        by_onset.setdefault(note.start, []).append(note)
    onsets = sorted(by_onset)
    phrases: List[List[List[Note]]] = []
    for onset in onsets:
        if not phrases or onset - phrases[-1][-1][0].start > ppq * 2:
            phrases.append([])
        phrases[-1].append(sorted(by_onset[onset], key=lambda n: (n.pitch, n.track)))

    selected: List[Note] = []
    for phrase in phrases:
        costs: List[int] = []
        back: List[List[int]] = []
        for i, candidates in enumerate(phrase):
            high = max(n.pitch for n in candidates)
            row = []
            prev_row = []
            for note in candidates:
                # 统一乘 2000 * ppq，避免两端浮点舍入在平局时选出不同声部。
                local = ((high - note.pitch) * 240 - note.vel) * ppq - min(note.dur, 4 * ppq) * 240
                if i == 0:
                    row.append(local)
                    prev_row.append(-1)
                    continue
                prev_candidates = phrase[i - 1]
                value, index = float("inf"), -1
                for k, prev_note in enumerate(prev_candidates):
                    leap = abs(note.pitch - prev_note.pitch)
                    transition = leap * 140 + max(0, leap - 7) * 700
                    if note.track != prev_note.track:
                        transition += 2500
                    candidate = costs[k] + transition * ppq + local
                    if candidate < value:
                        value, index = candidate, k
                row.append(value)
                prev_row.append(index)
            costs = row
            back.append(prev_row)
        index = min(range(len(costs)), key=costs.__getitem__)
        path = [index]
        for i in range(len(phrase) - 1, 0, -1):
            index = back[i][index]
            path.append(index)
        for i in range(len(phrase)):
            selected.append(phrase[i][path[len(phrase) - 1 - i]])
    return selected


def _map_melody_path(melody: Sequence[Note], transpose: int,
                     keys: Sequence[int], ppq: int,
                     directions: Optional[Dict[int, bool]] = None) -> Dict[int, int]:
    """统一音级后，只在可用的八度之间选择最贴近原始音程的路径。"""
    if directions is None:
        directions = pick_snap_directions([n.pitch + transpose for n in melody], keys)
    by_pc: Dict[int, List[int]] = {}
    for key in keys:
        by_pc.setdefault(key % 12, []).append(key)
    result: Dict[int, int] = {}
    start = 0
    while start < len(melody):
        end = start + 1
        while end < len(melody) and melody[end].start - melody[end - 1].start <= ppq * 2:
            end += 1
        candidates: List[List[int]] = []
        costs: List[int] = []
        back: List[List[int]] = []
        for i in range(start, end):
            pitch = melody[i].pitch + transpose
            pc = pitch % 12
            if pc not in by_pc:
                pc = (pc + (1 if directions[pc] else -1)) % 12
            choices = by_pc[pc]
            row, prev_row = [], []
            for key in choices:
                # 原代价乘 80，化为整数。每个候选的半音偏差相同，可省略。
                local = abs(key - pitch)
                if i == start:
                    row.append(local)
                    prev_row.append(-1)
                    continue
                src = melody[i].pitch - melody[i - 1].pitch
                best = None
                for k, prev in enumerate(candidates[-1]):
                    dst = key - prev
                    cost = costs[k] + local + 16 * abs(dst - src) + (160 if dst * src < 0 else 0)
                    if best is None or cost < best:
                        best, index = cost, k
                row.append(best)
                prev_row.append(index)
            costs = row
            candidates.append(choices)
            back.append(prev_row)
        index = min(range(len(costs)), key=costs.__getitem__)
        for i in range(end - 1, start - 1, -1):
            result[id(melody[i])] = candidates[i - start][index]
            index = back[i - start][index]
        start = end
    return result


# ============================================================ 音高映射

def fold_steps(p: int, lo: int, hi: int) -> int:
    n = 0
    while p < lo and n < 24:
        p += 12
        n += 1
    while p > hi and n < 24:
        p -= 12
        n += 1
    return n


def fold(p: int, lo: int, hi: int) -> int:
    while p < lo:
        p += 12
    while p > hi:
        p -= 12
    return p


def pick_transpose(weighted: Sequence[Tuple[int, float]], key_pcs: set,
                   lo: int, hi: int) -> int:
    """选择 ±18 半音内改动权重最小的移调量，平局优先少移、再向下。"""
    # 旋律和伴奏可能有数万次起音，但 MIDI 只有 128 种音高。
    weights: Dict[int, float] = {}
    for pitch, weight in weighted:
        weights[pitch] = weights.get(pitch, 0) + weight
    total = sum(weights.values()) or 1.0

    def score(t: int):
        loss = sum(w for p, w in weights.items()
                   if not lo <= p + t <= hi or (p + t) % 12 not in key_pcs)
        return round(loss / total, 9), abs(t)

    return min(range(-18, 19), key=score)


def pick_snap_directions(melody: Sequence[int], keys: Sequence[int]) -> Dict[int, bool]:
    """为每个缺失音级固定一个方向，优先避免不同旋律音吸附到同一个音。

    先统计相邻音级对。大调音阶每个缺失音最多移动一个半音，因此超过
    两个半音的跳进不可能被压成同音，只需保留方向。每种方向组合都只
    扫描这张小表，不再重放整首歌。
    """
    if not melody or len(keys) < 2:
        return {}
    white = {k % 12 for k in keys}
    black = [pc for pc in range(12) if pc not in white]
    if not black:
        return {}
    pairs = Counter()
    for a, b in zip(melody, melody[1:]):
        if a == b or (a % 12 in white and b % 12 in white):
            continue
        pairs[a % 12, b % 12, max(-3, min(3, b - a))] += 1

    best_cost = None
    best_mask = 0
    offsets = [0] * 12
    for mask in range(1 << len(black)):
        for i, pc in enumerate(black):
            offsets[pc] = 1 if mask & (1 << i) else -1
        cost = 0
        for (a, b, interval), count in pairs.items():
            change = offsets[b] - offsets[a]
            mapped = interval + change
            # 音程误差、压成同音和反向分别计分，平局沿用向下优先。
            cost += count * (change * change + (4 if not mapped else 0)
                             + (8 if mapped * interval < 0 else 0))
        if best_cost is None or cost < best_cost:
            best_cost, best_mask = cost, mask
    return {pc: bool(best_mask & (1 << i)) for i, pc in enumerate(black)}


def snap(p: int, keys: Sequence[int], prefer_up: bool, bass_pc: Optional[int]) -> int:
    """优先取指定方向的最近键。保留 bass_pc 参数以兼容旧调用。"""
    above = next((k for k in keys if k > p), None)
    below = next((k for k in reversed(keys) if k < p), None)
    if above is None:
        return below if below is not None else keys[0]
    return above if prefer_up or below is None else below


# ============================================================ MIDI -> 光遇

# 谱面以整数毫秒存储时间。输出网格单位取相邻起音间隔的 gcd，
# 开头留白与间隔分开处理。grid=0 时只做毫秒取整，保留原始起音。
BEAT_SUBDIVISION = 16  # snap_beat_position 的默认细分，显式指定 grid 时不再二次吸附。


@dataclass
class SkyNote:
    time_ms: int
    key_idx: int
    layer: int = 1
    src_pitch: int = 0
    how: str = "exact"


# 60000 的因数里适合当 bpm 的那些（保证 60000/bpm 是整数毫秒）
_BPM_DIVISORS = tuple(b for b in range(30, 401) if 60000 % b == 0)


def beat_unit_ms(bpm: float) -> int:
    """一拍对应的整数毫秒数。bpm 应尽量取能整除 60000 的值。"""
    if bpm <= 0:
        bpm = 120.0
    return max(1, int(round(60000.0 / bpm)))


def grid_safe_bpm(bpm: float, max_rel_err: float = 0.03) -> float:
    """把 bpm 归一到「60000/bpm 为整数」的附近值，保证节拍网格可整除。

    SkyStudio 的铁律是 gcd(time 间隔) == 60000/bpm。
    若 60000/bpm 不是整数（如 bpm=117 -> 512.82ms），就不可能让整数毫秒的
    gcd 与之相等，播放速度一定歪。所以这里把 bpm 微调到最近的、能整除
    60000 的值；误差超过 max_rel_err 时保留原值（宁可变调不变速）。

    117 -> 120（误差 2.56%），300 -> 300（本就是因数）。
    """
    if bpm <= 0:
        return 120.0
    # 已经足够好（60000/bpm 接近整数）
    cell = 60000.0 / bpm
    if abs(cell - round(cell)) < 1e-6:
        return float(bpm)

    best = None
    for cand in _BPM_DIVISORS:
        rel = abs(cand - bpm) / bpm
        if rel > max_rel_err:
            continue
        key = (rel, abs(cand - bpm))
        if best is None or key < best[0]:
            best = (key, cand)
    if best:
        return float(best[1])
    nearby = 60000.0 / max(1, round(cell))
    return nearby if abs(nearby - bpm) / bpm <= max_rel_err else float(bpm)


def snap_beat_position(pos: float, subdivision: int = BEAT_SUBDIVISION) -> float:
    """把拍位置吸附到 1/subdivision 的整数倍上。"""
    if subdivision <= 0:
        return pos
    return round(pos * subdivision) / subdivision


def beat_to_ms(pos: float, bpm: float) -> int:
    """拍位置 -> 毫秒，用整数拍单位换算。

    bpm 经 grid_safe_bpm 处理后 cell = 60000/bpm 是整数，
    所以 pos*cell 取整后不会出现 256/257 抖动。
    """
    cell = beat_unit_ms(bpm)
    return int(round(pos * cell))


def _gap_gcd(times: Sequence[int]) -> int:
    value = 0
    for i in range(1, len(times)):
        value = gcd(value, times[i] - times[i - 1])
    return value


def grid_compatible(ms_values: Sequence[int], bpm: float) -> bool:
    """按实际间隔校验速度。首音之前的留白独立于音符之间的网格。"""
    if not ms_values or not isfinite(bpm) or bpm <= 0:
        return False
    cell = 60000.0 / bpm
    if cell < 2 or abs(cell - round(cell)) > 1e-6:
        return False
    times = sorted(set(ms_values))
    return times[0] >= 0 and (len(times) == 1 or _gap_gcd(times) == round(cell))


def _tempo_grid(times: List[int]) -> List[int]:
    """变速曲优先精确表示。没有公共步长时，在短整数网格中最小化间隔误差。"""
    if len(times) < 3 or _gap_gcd(times) >= 2:
        return times
    gaps = [b - a for a, b in zip(times, times[1:])]
    # 限制单点误差不超过 12.5 ms，并且网格小于最短间隔，避免合并不同起音。
    shortest = min(gaps)
    if shortest <= 2:
        return times
    limit = min(25, max(2, shortest // 4))
    offsets = [t - times[0] for t in times]
    best_score = None
    best = times
    # 从粗到细，平局优先较低的谱面 BPM。只检查上半区间，避免一味趋近 1 ms。
    for cell in range(limit, max(1, limit * 2 // 3), -1):
        candidate = [round(t / cell) * cell for t in offsets]
        error = [a - b for a, b in zip(candidate, offsets)]
        score = sum((e - prev) ** 2 + e ** 2 for prev, e in zip(error, error[1:]))
        if best_score is None or score < best_score:
            best_score = score
            best = [times[0] + t for t in candidate]
    return best


def _time_buckets(notes: Sequence[Note], tempo: TempoMap, grid: float,
                  bpm: Optional[float]) -> Tuple[Dict[int, List[Note]], int]:
    """拍格只量化一次。恒速用格号，变速用累计时间，最后按实际输出毫秒合并。"""
    by_slot: Dict[int, List[Note]] = {}
    for n in notes:
        slot = round(n.start / tempo.ppq / grid) if grid else n.start
        by_slot.setdefault(slot, []).append(n)
    slots = sorted(by_slot)
    ticks = [slot * grid * tempo.ppq for slot in slots] if grid else slots
    beat_ms = 60000.0 / bpm if bpm else tempo.ms_per_beat()
    if bpm:
        times = [round(t / tempo.ppq * beat_ms) for t in ticks]
    else:
        times = [round(tempo.to_ms(t)) for t in ticks]

    if grid and len(slots) > 1:
        segment = bisect_right(tempo.starts, ticks[0]) - 1
        if bpm or segment == len(tempo.starts) - 1 or ticks[-1] <= tempo.starts[segment + 1]:
            # 对拍格序号求公约数，先定整段的基本时值。独立舍入每个绝对
            # 时间再吸附到取整后的格长，会周期性地产生零间隔或双倍间隔。
            stride = _gap_gcd(slots)
            ms_per_beat = beat_ms if bpm else tempo.segs[segment][2] / 1000.0
            step = stride * grid * ms_per_beat
            if step >= 2:
                times = [times[0] + (s - slots[0]) // stride * round(step) for s in slots]
        else:
            times = _tempo_grid(times)

    buckets: Dict[int, List[Note]] = {}
    for ms, slot in zip(times, slots):
        buckets.setdefault(ms, []).extend(by_slot[slot])
    unit = _gap_gcd(times) or max(1, round(beat_ms))
    return buckets, unit


@dataclass
class _Pick:
    note: Note
    key: int  # 全程使用 0..14 的键索引，包括虚音去重。
    how: str
    melody: bool

    def priority(self) -> Tuple[bool, int, int]:
        return self.melody, self.note.vel, self.note.dur


def _limit_chord(chord: List[_Pick], limit: int, keys: Sequence[int], ppq: int) -> List[_Pick]:
    if not limit or len(chord) <= limit:
        return chord
    lead = sorted((p for p in chord if p.melody), key=_Pick.priority, reverse=True)
    if len(lead) >= limit:
        return lead[:limit]
    bass = min(keys[p.key] for p in chord)
    melody = keys[lead[0].key] if lead else None

    def salient(p: _Pick) -> float:
        pitch = keys[p.key]
        harmony = ((pitch - bass) % 12 in CONSONANT or
                   (melody is not None and (pitch - melody) % 12 in CONSONANT))
        return (p.note.vel * 0.05 + min(p.note.dur / ppq, 4.0)
                + (3 if pitch == bass else 0) + (2 if harmony else 0))

    accompaniment = sorted((p for p in chord if not p.melody), key=salient, reverse=True)
    return lead + accompaniment[:limit - len(lead)]


def midi_to_sky(m: Midi, args) -> Tuple[List[SkyNote], dict]:
    if not isinstance(args.root, int) or not 0 <= args.root <= 103:
        raise ValueError("root 必须在 0..103 内，最高键不能超过 MIDI 127")
    if args.transpose not in ("auto", "none"):
        raise ValueError("transpose 必须是 auto 或 none")
    if not isinstance(args.max_poly, int) or args.max_poly < 0:
        raise ValueError("max_poly 必须是非负整数")
    if not isfinite(args.grid) or args.grid < 0:
        raise ValueError("grid 必须是非负数")
    if args.bpm is not None and (not isfinite(args.bpm) or args.bpm <= 0):
        raise ValueError("bpm 必须大于 0")
    pitch_level = int(getattr(args, "pitch_level", 0) or 0)
    if not 0 <= pitch_level <= 11:
        raise ValueError("pitch_level 必须在 0..11 内")

    tempo = TempoMap(m.ppq, m.tempos)
    keys = build_keys(args.root, 15)
    key_index = {key: i for i, key in enumerate(keys)}
    key_pcs = {k % 12 for k in keys}
    lo, hi = keys[0], keys[-1]
    notes = [n for n in m.notes if n.dur >= 1]
    if not notes:
        return [], {"error": "没有可用音符"}

    melody = _select_melody(notes, m.ppq)
    melody_ids = {id(n) for n in melody}
    transpose = 0
    if args.transpose == "auto":
        weighted = [(n.pitch, 5 if id(n) in melody_ids else 1) for n in notes]
        transpose = pick_transpose(weighted, key_pcs, lo, hi)
    pitches = [n.pitch + transpose for n in melody]
    playable = sum(p % 12 in key_pcs for p in pitches)
    directions = pick_snap_directions(pitches, keys)
    targets = _map_melody_path(melody, transpose, keys, m.ppq, directions)
    buckets, unit_ms = _time_buckets(notes, tempo, args.grid, args.bpm)

    out: List[SkyNote] = []
    stat = {"exact": 0, "octave": 0, "snapped": 0, "merged": 0, "dropped": 0}
    melody_kept = 0
    for ms, group in buckets.items():
        # 每个可弹键只占一个名额，主旋律优先，其次选力度更强、时值更长的音。
        seen: Dict[int, _Pick] = {}
        for n in group:
            pitch = n.pitch + transpose
            pc = pitch % 12
            is_melody = id(n) in melody_ids
            if is_melody:
                target = targets[id(n)]
            else:
                target = fold(pitch, lo, hi)
                if pc not in key_pcs:
                    target += 1 if directions[pc] else -1
            how = "snapped" if pc not in key_pcs else ("exact" if pitch == target else "octave")
            pick = _Pick(n, key_index[target], how, is_melody)
            old = seen.get(pick.key)
            if old is None or pick.priority() > old.priority():
                seen[pick.key] = pick

        stat["merged"] += len(group) - len(seen)
        kept = _limit_chord(list(seen.values()), args.max_poly, keys, m.ppq)
        stat["dropped"] += len(seen) - len(kept)
        chord: Dict[int, SkyNote] = {}
        for pick in kept:
            stat[pick.how] += 1
            melody_kept += int(pick.melody)
            chord[pick.key] = SkyNote(ms, pick.key, 1, pick.note.pitch, pick.how)

        if getattr(args, "virtual_notes", False):
            for pick in kept:
                if pick.how != "snapped":
                    continue
                pair = virtual_pair_for(pick.note.pitch + transpose - lo)
                if pair is None:
                    continue
                missing = [i for i in pair[:2] if i not in chord]
                if args.max_poly and len(chord) + len(missing) > args.max_poly:
                    continue
                for i in missing:
                    chord[i] = SkyNote(ms, i, 1, 0, "virtual")
                stat["virtual"] = stat.get("virtual", 0) + 1
        out.extend(chord[k] for k in sorted(chord))

    # 原始时间模式可能只有 1 ms 公约数。保留源速度并提示网格风险。
    bpm = 60000.0 / unit_ms if unit_ms > 1 else (args.bpm or 60000.0 / tempo.ms_per_beat())
    return out, {
        "transpose": transpose,
        "bpm": bpm,
        "time_unit_beats": 1.0,
        "unit_ms": unit_ms,
        "range": (lo, hi),
        "stat": stat,
        "drums": m.drums,
        "src": len(notes),
        "playability": 100.0 * playable / len(melody),
        "melody": {
            "total": len(melody),
            "kept": melody_kept,
            "rate": 100.0 * melody_kept / len(melody),
        },
        "pitch_level": pitch_level,
        "grid_ok": grid_compatible(list(buckets), bpm),
    }


def write_sky(path: str, notes: Sequence[SkyNote], args, info: dict) -> None:
    songNotes = [{"time": int(s.time_ms), "key": key_id(s.key_idx)} for s in notes]
    # 谱面速度由最终间隔决定，保留浮点精度。
    bpm_out = float(info.get("bpm", args.bpm or 300))
    # transcribedBy 默认留空，不预设任何工具名。
    # 理由：本工具接受任何标准 MIDI —— DAW 导出的、手写的、别的转谱工具出的都行。
    # 默认写死 "MuScriptor" 会给这些来源的输入错误署名，是事实性错误。
    # 确实由 MuScriptor 转谱时，用 --transcribed MuScriptor 显式声明。
    meta = {
        "name": args.name or os.path.splitext(os.path.basename(args.input))[0],
        "author": args.author or "",
        "arrangedBy": args.arranged or "",
        "transcribedBy": args.transcribed or "",
        "permission": "",
        "isComposed": True,
        "bpm": bpm_out,
        "bitsPerPage": int(args.bits_per_page),
        "pitchLevel": int(args.pitch_level),
        "isEncrypted": False,
        "songNotes": songNotes,
    }
    text = json.dumps([meta], ensure_ascii=False, separators=(",", ":"))
    enc = args.encoding.lower()
    if enc in ("utf-16", "utf16", "unicode"):
        data = b"\xff\xfe" + text.encode("utf-16-le")
    elif enc in ("utf-8-sig", "utf8-sig"):
        data = text.encode("utf-8-sig")
    else:
        data = text.encode("utf-8")
    with open(path, "wb") as f:
        f.write(data)


# ============================================================ 光遇 -> MIDI

def read_sky(path: str):
    raw = Path(path).read_bytes()
    for enc in ("utf-16", "utf-8-sig", "utf-8", "gb18030"):
        try:
            text = raw.decode(enc)
            data = json.loads(text)
            break
        except Exception:
            continue
    else:
        raise ValueError("无法解析该琴谱文件（编码或 JSON 格式不支持）")
    if isinstance(data, dict):
        data = [data]
    songs = []
    for s in data:
        rec = {
            "name": s.get("name", ""),
            "author": s.get("author", ""),
            "bpm": float(s.get("bpm", 300)),
            "bitsPerPage": s.get("bitsPerPage", 16),
            "pitchLevel": s.get("pitchLevel", 0),
            "notes": [],
        }
        if not isfinite(rec["bpm"]) or rec["bpm"] <= 0:
            raise ValueError("琴谱 bpm 必须大于 0")
        for n in s.get("songNotes", []):
            k = str(n["key"])
            # 与 SkyStudio 谱面规范一致：任意数字前缀都不参与音高计算
            m = re.match(r"^(?:\d)?Key(\d+)$", k)
            if m:
                idx = int(m.group(1))
            else:
                idx = int(k)
            rec["notes"].append((int(n["time"]), 1, idx))
        rec["notes"].sort()
        songs.append(rec)
    return songs


def sky_to_midi(path: str, out: str, args) -> dict:
    songs = read_sky(path)
    if not songs:
        raise ValueError("琴谱里没有任何曲目")
    song = songs[0]
    keys = build_keys(args.root, 15)
    bpm = song["bpm"]
    ppq = args.ppq
    if not 0 <= args.root <= 103 or not 1 <= ppq <= 32767:
        raise ValueError("root 应在 0..103 内，ppq 应在 1..32767 内")
    if not isfinite(args.note_len) or args.note_len <= 0:
        raise ValueError("note_len 必须大于 0")
    # MIDI tempo 只有三个字节，极稀疏谱面也要保持正确的墙钟时间。
    tempo_us = min(0xFFFFFF, max(1, round(60000000.0 / bpm)))
    ms_per_beat = tempo_us / 1000.0
    ev = []
    for (ms, layer, idx) in song["notes"]:
        if idx < 0 or idx >= len(keys):
            continue
        pitch = keys[idx]
        tick = int(round(ms / ms_per_beat * ppq))
        dur = max(1, int(round(ppq * (args.note_len))))
        ch = 0 if layer == 1 else 1
        ev.append((tick, 0x90 | ch, pitch, 100))
        ev.append((tick + dur, 0x80 | ch, pitch, 64))
    write_midi_file(out, ev, ppq, tempo_us=tempo_us)
    return {"name": song["name"], "bpm": bpm, "notes": len(ev) // 2}


def write_midi_file(path: str, events, ppq: int, program: int = 0,
                    tempo_us: int = 500000) -> None:
    ev = sorted(events, key=lambda e: (e[0], e[1]))
    track = bytearray()
    track += _write_varlen(0) + bytes([0xFF, 0x51, 0x03,
                                       (tempo_us >> 16) & 0xFF,
                                       (tempo_us >> 8) & 0xFF,
                                       tempo_us & 0xFF])
    track += _write_varlen(0) + bytes([0xC0, program & 0x7F])
    last = 0
    for tick, status, d1, d2 in ev:
        if tick < last:
            tick = last
        track += _write_varlen(tick - last)
        track += bytes([status, d1 & 0x7F, d2 & 0x7F])
        last = tick
    track += _write_varlen(0) + bytes([0xFF, 0x2F, 0x00])
    out = bytearray()
    out += b"MThd" + struct.pack(">IHHH", 6, 0, 1, ppq)
    out += b"MTrk" + struct.pack(">I", len(track)) + bytes(track)
    with open(path, "wb") as f:
        f.write(bytes(out))


# ============================================================ SkyStudio 格式自检

SKYR_KEY_RE = re.compile(r"^(?:\d)?Key(\d+)$")


def skyr_parse(path: str) -> dict:
    """按 SkyStudio 谱面规范回读并校验输出，确认它能被播放器直接读取。

    检查项：BOM 编码、JSON 结构、key 命名、键位范围、和弦合并与总时长。
    """
    raw = Path(path).read_bytes()
    if raw[:2] == b"\xff\xfe":
        text = raw[2:].decode("utf-16-le")
        enc = "UTF-16LE(BOM)"
    elif raw[:2] == b"\xfe\xff":
        text = raw[2:].decode("utf-16-be")
        enc = "UTF-16BE(BOM)"
    elif raw[:3] == b"\xef\xbb\xbf":
        text = raw[3:].decode("utf-8")
        enc = "UTF-8(BOM)"
    else:
        text = raw.decode("utf-8")
        enc = "UTF-8"

    root = json.loads(text)
    if not isinstance(root, list) or not root:
        raise ValueError("顶层必须是 JSON 数组")
    song = root[0]
    if song.get("isEncrypted", False):
        raise ValueError("乐谱被标记为加密，APP 会拒绝播放")
    notes = song.get("songNotes")
    if not notes or not isinstance(notes[0], dict):
        raise ValueError("songNotes 为空或格式不符")

    events = []
    first = notes[0]
    ft = int(first.get("time", 0))
    if ft > 0:
        events.append((ft, []))
    m = SKYR_KEY_RE.match(str(first.get("key", "")))
    if not m:
        raise ValueError("无法识别按键: %r" % first.get("key"))
    events.append((0, [int(m.group(1))]))

    prev_t = ft
    for i in range(1, len(notes)):
        cur = notes[i]
        ct = int(cur.get("time", 0))
        m = SKYR_KEY_RE.match(str(cur.get("key", "")))
        if not m:
            raise ValueError("无法识别按键: %r" % cur.get("key"))
        k = int(m.group(1))
        if ct == prev_t:
            events[-1][1].append(k)
        else:
            events.append((max(0, ct - prev_t), [k]))
        prev_t = ct

    return {
        "name": song.get("name", ""),
        "encoding": enc,
        "noteCount": len(notes),
        "eventCount": len(events),
        "polyphony": max((len(e[1]) for e in events), default=0),
        "durationMs": sum(e[0] for e in events),
        "keysUsed": sorted({k for e in events for k in e[1]}),
    }


# ============================================================ 预览

def preview(notes: Sequence[SkyNote]) -> str:
    lines: List[str] = []
    if not notes:
        return "（空）"
    t0 = notes[0].time_ms
    cur = None
    row: List[SkyNote] = []

    def flush(r):
        if not r:
            return ""
        t = (r[0].time_ms - t0) / 1000.0
        names = " ".join(DEGREE_NAMES[s.key_idx] for s in r)
        if len(r) > 1:
            names = "[" + names + "]"
        return "%6.2fs %-4s" % (t, names)

    out_rows = []
    for s in notes:
        if cur is None or s.time_ms != cur:
            if row:
                out_rows.append(flush(row))
            row = [s]
            cur = s.time_ms
        else:
            row.append(s)
    if row:
        out_rows.append(flush(row))

    buf = ""
    for cell in out_rows:
        if len(buf) + len(cell) > 76:
            lines.append(buf)
            buf = ""
        buf += cell + "  "
    if buf.strip():
        lines.append(buf)
    return "\n".join(lines)
