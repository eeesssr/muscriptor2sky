#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""命令行入口：muscriptor2sky"""

from __future__ import annotations

import argparse
import os
import sys

from . import __version__
from .core import (
    NOTE_NAMES,
    convert_file,
    format_tempo,
    preview,
    sky_to_midi,
    skyr_parse,
)


def build_parser() -> argparse.ArgumentParser:
    ap = argparse.ArgumentParser(
        prog="muscriptor2sky",
        description="把 MIDI 转换成光遇（Sky）15 键琴谱 txt（兼容 SkyStudio）",
        epilog="示例: muscriptor2sky song.mid -n 曲名 -a 作者 --verify",
    )
    ap.add_argument("--version", action="version", version="%(prog)s " + __version__)
    ap.add_argument("input", help="输入 .mid/.midi；或反向模式下的光遇琴谱 .txt")
    ap.add_argument("-o", "--out", default=None, help="输出路径（反向转换默认加 -restored.mid）")
    ap.add_argument("--force", action="store_true", help="允许覆盖已有输出，仍保护输入文件")
    ap.add_argument("-n", "--name", default=None, help="曲名（写入 name 字段）")
    ap.add_argument("-a", "--author", default=None, help="作者（写入 author 字段）")
    ap.add_argument("--arranged", default=None, help="arrangedBy 字段")
    ap.add_argument(
        "--transcribed", default=None,
        help="transcribedBy 字段（谁把音频转成的 MIDI）。默认留空，不预设工具名。",
    )
    ap.add_argument("--bpm", type=float, default=None, help="强制按指定恒速换算时间，默认保留 MIDI 的变速")
    ap.add_argument("--bits-per-page", type=int, default=16, help="bitsPerPage 字段，默认 16")
    ap.add_argument(
        "--pitch-level", type=int, default=0,
        help="定调（半音数 0-11）。0=C 调（游戏默认，推荐）。",
    )
    ap.add_argument(
        "--virtual-notes", action="store_true",
        help="[实验性] 用两键「凑」差音来代替弹不出的黑键，见 docs/虚音说明.md",
    )
    ap.add_argument(
        "--encoding", default="utf-16",
        help="输出编码：utf-16（默认，SkyStudio 标准）| utf-8",
    )
    ap.add_argument("--root", type=int, default=60, help="最低键 MIDI 音高，默认 60=C4")
    ap.add_argument(
        "--transpose", default="auto", choices=("auto", "none"),
        help="auto 自动移调到 C 大调 | none 保持原调（默认 auto）",
    )
    ap.add_argument("--low-drift", action="store_true", help="按绝对时间减小网格累计漂移，grid=0 时无效")
    ap.add_argument("--grid", type=float, default=0.25, help="量化网格（拍），0 保留原始毫秒时间，默认 0.25")
    ap.add_argument("--max-poly", type=int, default=0, help="同时发音上限，0=不限，默认 0")
    ap.add_argument("--verify", action="store_true", help="按 SkyStudio 谱面规范回读自检")
    ap.add_argument("--ppq", type=int, default=480, help="反向模式 MIDI 的 ppq，默认 480")
    duration = ap.add_mutually_exclusive_group()
    duration.add_argument("--note-len", type=float, help="反向转换指定音长（谱面拍），默认自动保护短音")
    duration.add_argument("--note-ms", type=float, help="反向转换指定音长（毫秒），遇同键重奏截短")
    ap.add_argument(
        "--preview", action="store_true",
        help="额外打印简谱预览（默认不打印；要看看前几个音时才加）",
    )
    ap.add_argument(
        "--no-preview", action="store_true",
        help="[兼容] 现在默认就不打印简谱了，这个参数已经没有作用",
    )
    ap.add_argument(
        "--png", action="store_true",
        help="同时导出图片，每行 8 格（需要 Pillow，见 sky2png --help）",
    )
    ap.add_argument("--mode", "--png-mode", choices=("keys", "numbers", "both"), default="keys",
                    help="配合 --png 使用，keys=格子谱（默认）| numbers=简谱 | both=格子谱+简谱")
    return ap


def main(argv=None) -> int:
    args = build_parser().parse_args(argv)
    try:
        if args.out and os.path.exists(args.out) and os.path.samefile(args.input, args.out):
            raise ValueError("输出不能覆盖输入文件")
        return _convert(args)
    except (ValueError, OSError) as e:
        print("错误: %s" % e, file=sys.stderr)
        return 1


def _export_png(source, out, args, tempo=None, rhythm=None):
    try:
        from .render import RenderOptions, read_sky, save_sheet
        written = save_sheet(read_sky(source), RenderOptions(mode=args.mode, tempo=tempo, rhythm=rhythm),
                             base_path=out, force=args.force, source=source)
    except (RuntimeError, OSError, ValueError) as exc:
        print("[图片] 导出失败: %s" % exc, file=sys.stderr)
        return 1
    for path in written:
        print("已写出: %s" % path)
    return 0


def _convert(args) -> int:
    ext = os.path.splitext(args.input)[1].lower()

    # ---------------- 反向：琴谱 -> MIDI
    if ext == ".txt":
        out = args.out or os.path.splitext(args.input)[0] + "-restored.mid"
        info = sky_to_midi(args.input, out, args)
        print(
            "反向转换: %s -> %s（%d 个音，TXT 时间网格 %.6g ms/格）"
            % (os.path.basename(args.input), out, info["notes"], 60000 / info["bpm"])
        )
        return _export_png(args.input, out, args) if args.png else 0

    # ---------------- 正向：MIDI -> 琴谱
    out = args.out or os.path.splitext(args.input)[0] + ".txt"
    if not out.lower().endswith(".txt"):
        out += ".txt"
    args.include_rhythm = args.png
    notes, info = convert_file(args.input, out, args)

    st = info["stat"]
    lo, hi = info["range"]
    print("输入: %s" % os.path.basename(args.input))
    print(
        "音域: 15 键 %s(%d) ~ %s(%d)"
        % (NOTE_NAMES[lo % 12], lo, NOTE_NAMES[hi % 12], hi)
    )
    print(
        "移调: %+d 半音   %s   源音符: %d   鼓(丢弃): %d"
        % (info["transpose"], format_tempo(info["tempo"]), info["src"], info["drums"])
    )
    print(
        "映射: 精确 %d / 八度折叠 %d / 半音吸附 %d / 同键合并 %d / 超复音丢弃 %d"
        % (st["exact"], st["octave"], st["snapped"], st["merged"], st["dropped"])
    )
    print("输出音符: %d" % len(notes))
    if getattr(args, "virtual_notes", False):
        nv = st.get("virtual", 0)
        print(
            "[虚音] 为 %d 个黑键音补了两键组合（实验性，差音实际会被基音掩蔽）" % nv
        )
    pl = info.get("pitch_level", 0)
    if pl:
        print(
            "定调: pitchLevel = %d（比 C 调高 %d 个半音；游戏内需把乐器调到该调才能对上）"
            % (pl, pl)
        )
    else:
        print("定调: pitchLevel = 0（C 调，谱面按 15 键白键书写）")
    print("[可弹性] 旋律可用 15 键弹奏的比例 %.1f%%" % info.get("playability", 0.0))
    chords = sum(n.layer == 2 for n in notes)
    if chords:
        print("[声部] 旋律 %d 音（1Key）  和弦 %d 音（2Key）" % (len(notes) - chords, chords))
    md = info.get("melody")
    if md:
        print(
            "[主旋律] %d/%d 保留（%.1f%%）"
            % (md["kept"], md["total"], md["rate"])
        )
    if "max_drift_ms" in info:
        print("量化后网格对齐的最大偏差 %d ms" % info["max_drift_ms"])
    if info["grid_ok"]:
        print("时间网格: 谱面每格 %d ms  [间隔校验通过]" % info["unit_ms"])
    else:
        print("时间网格: [警告] 间隔公约数 %d ms，SkyStudio 可能无法正确播放" % info["unit_ms"])

    # 简谱预览默认不打印：转琴谱就只交琴谱，要看得显式加 --preview
    if getattr(args, "preview", False):
        print("-" * 78)
        print(preview(notes))

    print("-" * 78)
    print("已写出: %s" % out)

    if args.verify:
        try:
            v = skyr_parse(out)
        except Exception as e:
            print("[格式自检] 失败: %s" % e)
            return 2
        bad = [k for k in v["keysUsed"] if not (0 <= k <= 14)]
        print(
            "[格式自检] 编码 %s | 音符 %d | 事件 %d | 最大复音 %d | 时长 %.1fs"
            % (
                v["encoding"],
                v["noteCount"],
                v["eventCount"],
                v["polyphony"],
                v["durationMs"] / 1000.0,
            )
        )
        print("[格式自检] 用到键位 %s" % v["keysUsed"])
        if bad:
            print("[格式自检] 越界键位: %s" % bad)
            return 2
        if not info.get("grid_ok", True):
            print("[格式自检] [警告] 时间网格不是音乐单位，SkyStudio 可能拒绝导入")
            print("[格式自检] 建议：加 --grid 0.25 重试，或用 --bpm 指定更规整的速度")
        else:
            print("[格式自检] 格式与时间网格检查通过")
    return _export_png(out, out, args, info["tempo"], info.get("rhythm")) if args.png else 0


if __name__ == "__main__":
    raise SystemExit(main())
