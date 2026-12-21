# -*- coding: utf-8 -*-
"""CLI 默认行为的回归测试。

核心约定：转琴谱就只交琴谱。简谱预览和图片都是**按需**的，
用户没要求就不该产生 —— 免得刷屏，也免得白跑一遍渲染。
"""

import io
import contextlib

from muscriptor2sky.cli import build_parser, main


def _run(argv):
    """跑一次 main()，返回 (退出码, stdout, stderr)。"""
    out = io.StringIO()
    err = io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
        code = main(argv)
    return code, out.getvalue(), err.getvalue()


def _mid(tmp_path, n=8):
    """造一个最小 MIDI 文件。"""
    from muscriptor2sky.core import write_midi_file
    p = tmp_path / "a.mid"
    ev = []
    for i in range(n):
        t = i * 480
        ev.append((t, 0x90, 60 + i, 100))
        ev.append((t + 400, 0x80, 60 + i, 64))
    write_midi_file(str(p), ev, 480, tempo_us=200000)   # bpm = 300
    return str(p)


# ------------------------------------------------------------ 参数默认值

def test_preview_is_opt_in():
    """--preview 必须是 store_true（默认关闭）。"""
    ap = build_parser()
    act = next(a for a in ap._actions if a.dest == "preview")
    assert act.__class__.__name__ == "_StoreTrueAction"
    assert act.default is False


def test_png_is_opt_in():
    """--png 必须是 store_true（默认关闭）。"""
    ap = build_parser()
    act = next(a for a in ap._actions if a.dest == "png")
    assert act.__class__.__name__ == "_StoreTrueAction"
    assert act.default is False


def test_no_preview_still_accepted():
    """--no-preview 保留兼容，不能报未知参数。"""
    ap = build_parser()
    ns = ap.parse_args(["a.mid", "--no-preview"])
    assert ns.no_preview is True


# ------------------------------------------------------------ 实际输出

def test_default_output_has_no_preview(tmp_path):
    """默认跑完不打印简谱预览。"""
    mid = _mid(tmp_path)
    out_txt = str(tmp_path / "out.txt")
    code, stdout, stderr = _run([mid, "-o", out_txt])
    assert code == 0
    # 有转换统计
    assert "输出音符" in stdout
    assert "已写出" in stdout
    # 没有简谱预览（预览每行形如 "  0.00s [4 3']"）
    assert "s [" not in stdout and "s 1'" not in stdout


def test_preview_flag_prints_preview(tmp_path):
    """加了 --preview 才有简谱预览。"""
    mid = _mid(tmp_path)
    out_txt = str(tmp_path / "out.txt")
    code, stdout, stderr = _run([mid, "-o", out_txt, "--preview"])
    assert code == 0
    # 预览行含时间戳，形如 "  0.00s"
    assert "0.00s" in stdout


def test_default_does_not_write_png(tmp_path):
    """默认不产生图片文件。"""
    mid = _mid(tmp_path)
    out_txt = str(tmp_path / "out.txt")
    code, stdout, stderr = _run([mid, "-o", out_txt])
    assert code == 0
    leftovers = list(tmp_path.glob("*.png"))
    assert leftovers == [], "默认不该生成 PNG：%s" % leftovers


def test_tempo_is_independent_of_txt_grid(tmp_path):
    from muscriptor2sky import core
    mid = tmp_path / "sixteenths.mid"
    txt = mid.with_suffix(".txt")
    # 98 BPM，十六分音符量化后每格 153 毫秒。
    core.write_midi_file(mid, [(0, 144, 60, 90), (60, 128, 60, 0),
                               (120, 144, 62, 90), (180, 128, 62, 0)], 480, tempo_us=612245)
    code, stdout, _ = _run([str(mid)])
    assert code == 0 and "MIDI 速度 98 BPM" in stdout and "392.15" not in stdout
    assert core.read_sky(txt)[0]["bpm"] == 60000 / 153
    code, stdout, _ = _run([str(txt)])
    assert code == 0 and "TXT 时间网格 153 ms/格" in stdout and "bpm" not in stdout.lower()
    code, stdout, _ = _run([str(mid), "--force", "--bpm", "97.5"])
    assert code == 0 and "强制恒速 97.5 BPM" in stdout and "MIDI 速度" not in stdout


def test_png_tempo_requires_midi_metadata(tmp_path):
    from unittest.mock import patch
    from muscriptor2sky import render
    try:
        import PIL  # noqa: F401
    except ImportError:
        return
    mid = _mid(tmp_path)
    with patch.object(render, "_draw_text", wraps=render._draw_text) as draw:
        assert _run([mid, "--png", "--bpm", "98"])[0] == 0
        assert any("恒速 98 BPM" in call.args[2] for call in draw.call_args_list)
        draw.reset_mock()
        assert render.main([str(tmp_path / "a.txt"), "--mode", "numbers", "--force"]) == 0
        labels = [call.args[2] for call in draw.call_args_list]
        assert any("ms/格" in label for label in labels)
        assert not any("BPM" in label for label in labels)
