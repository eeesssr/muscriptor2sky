# -*- coding: utf-8 -*-
"""图片导出（键位谱 / 数字谱）测试。

这些用例不依赖网络，也不需要真实音频：直接构造 SkyStudio 谱面数据，
验证网格切分、版式尺寸、以及 PNG 能否真的写出来。

Pillow 缺失时整组跳过（核心功能零依赖，图片导出是可选能力）。
"""

import os

from muscriptor2sky.render import (
    KEY_COUNT,
    Grid,
    RenderOptions,
    build_grid,
    default_cols_per_row,
    render_song,
    save_sheet,
)


def _has_pil() -> bool:
    try:
        import PIL  # noqa: F401
        return True
    except ImportError:
        return False


def _has_cjk_font() -> bool:
    """当前机器的字体能不能真的画出汉字。

    只看"有没有字体文件"不够：CI runner 上一般有 DejaVuSans，但它的
    字符表里没有汉字，中文会被画成空白或 .notdef 方框。所以这里直接
    渲染两个不同的汉字——字形一样就说明根本没覆盖到汉字。
    """
    try:
        from PIL import Image, ImageDraw
        from muscriptor2sky.render import _font
        font = _font(24)
        a = Image.new("L", (48, 48), 0)
        b = Image.new("L", (48, 48), 0)
        ImageDraw.Draw(a).text((4, 4), "中", fill=255, font=font)
        ImageDraw.Draw(b).text((4, 4), "国", fill=255, font=font)
    except Exception:
        return False
    return a.tobytes() != b.tobytes()


def _song(notes, bpm=300.0, name="测试曲", pitch_level=0):
    """按 read_sky 的输出形状造一首曲子。"""
    return {
        "name": name,
        "author": "",
        "bpm": bpm,
        "bitsPerPage": 16,
        "pitchLevel": pitch_level,
        "notes": notes,
    }


def _n(time_ms, key_idx, layer=1):
    return (int(time_ms), int(layer), int(key_idx))


# ============================================================ 网格

def test_grid_uses_integer_ms_gcd():
    """最小格取时间戳 gcd，不能走 60000/bpm 的浮点换算。

    即使元数据只保留了近似 BPM，已有的整数时间差也应优先用于布局。
    """
    bpm = 319.0
    unit = 188
    notes = [_n(i * unit, i % KEY_COUNT) for i in range(40)]
    g = build_grid(_song(notes, bpm=bpm))
    assert g.cell_ms == float(unit)
    assert g.cells_per_beat == 1
    assert g.total_cols == 40


def test_grid_detects_sixteenth_notes():
    """有十六分音符时，最小格应缩到 1/4 拍。"""
    bpm = 300.0                 # 一拍 200ms
    beat = 200
    step = beat // 4            # 十六分音符 50ms
    notes = [_n(i * step, i % KEY_COUNT) for i in range(16)]
    g = build_grid(_song(notes, bpm=bpm))
    assert g.cell_ms == float(step)
    assert g.cells_per_beat == 4


def test_grid_chord_groups_into_one_column():
    """同一时间点的多个音必须落在同一列，不能被拆开。"""
    notes = [_n(0, 0), _n(0, 4), _n(0, 8), _n(400, 2)]
    g = build_grid(_song(notes, bpm=300.0))
    assert g.total_cols == 2
    assert g.columns[0] == [0, 4, 8]
    assert g.columns[1] == [2]
    assert g.max_chord == 3


def test_grid_dedupes_same_key_same_time():
    """同列同键只画一次（源数据可能有重复项）。"""
    notes = [_n(0, 5), _n(0, 5), _n(0, 5)]
    g = build_grid(_song(notes, bpm=300.0))
    assert g.columns[0] == [5]
    assert g.max_chord == 1


def test_grid_empty_raises():
    """没有音符要明确报错，而不是画一张空白图。"""
    try:
        build_grid(_song([]))
    except ValueError as e:
        assert "音符" in str(e)
    else:
        raise AssertionError("空谱面应当抛 ValueError")


def test_grid_duration():
    """时长按首尾时间差算。"""
    g = build_grid(_song([_n(1000, 0), _n(5000, 1)], bpm=300.0))
    assert g.duration_ms == 4000


def test_grid_clamps_pathological_subdivision():
    """格细到超过 1/16 拍时收紧，避免画出一堆无意义的细线。"""
    bpm = 120.0                 # 一拍 500ms，1/16 拍 = 31.25ms
    notes = [_n(i * 7, i % KEY_COUNT) for i in range(20)]   # 7ms 一格，病态
    g = build_grid(_song(notes, bpm=bpm))
    assert g.cell_ms >= 500.0 / 16.0


# ============================================================ 选项

def test_default_cols_per_row():
    """默认两种谱每行都排 8 格。"""
    assert default_cols_per_row("keys") == default_cols_per_row("numbers") == 8
    assert RenderOptions().max_rows == 0


def test_render_options_defaults():
    o = RenderOptions()
    assert o.mode == "keys"
    assert o.scale > 0
    assert o.beats_per_bar is None


# ============================================================ 渲染

def test_render_returns_image():
    if not _has_pil():
        return
    notes = [_n(i * 400, i % KEY_COUNT) for i in range(32)]
    imgs = render_song(_song(notes), RenderOptions(scale=1.0))
    assert len(imgs) == 1
    w, h = imgs[0].size
    assert w > 0 and h > 0
    assert imgs[0].mode == "RGB"


def test_render_keys_and_numbers_differ():
    """两种版式画出来的图不该一模一样。"""
    if not _has_pil():
        return
    notes = [_n(i * 400, i % KEY_COUNT) for i in range(16)]
    a = render_song(_song(notes), RenderOptions(mode="keys", scale=1.0))[0]
    b = render_song(_song(notes), RenderOptions(mode="numbers", scale=1.0))[0]
    assert a.size != b.size or a.tobytes() != b.tobytes()


def test_render_light_theme_inverts():
    """白底版左上角像素应该是白的，黑底反之。"""
    if not _has_pil():
        return
    notes = [_n(0, 0), _n(400, 1)]
    dark = render_song(_song(notes), RenderOptions(light=False, scale=1.0))[0]
    light = render_song(_song(notes), RenderOptions(light=True, scale=1.0))[0]
    assert dark.getpixel((0, 0)) == (0, 0, 0)
    assert light.getpixel((0, 0)) == (255, 255, 255)


def test_render_scale_changes_size():
    """缩放倍数应线性影响像素尺寸。"""
    if not _has_pil():
        return
    notes = [_n(i * 400, i % KEY_COUNT) for i in range(8)]
    a = render_song(_song(notes), RenderOptions(scale=1.0))[0]
    b = render_song(_song(notes), RenderOptions(scale=2.0))[0]
    assert b.size[0] > a.size[0]
    assert b.size[1] > a.size[1]


def test_render_paginates_with_max_rows():
    """--max-rows 要真的拆成多张，而不是被裁掉。"""
    if not _has_pil():
        return
    notes = [_n(i * 400, i % KEY_COUNT) for i in range(400)]
    imgs = render_song(_song(notes), RenderOptions(max_rows=4, scale=1.0))
    assert len(imgs) > 1


def test_render_page_height_is_per_page_not_whole_song():
    """拆页后每页高度只按本页的行算。

    曾经写成把全曲所有行的高度都加进 body_h，导致 --max-rows 6 拆页时
    每张图都有整首那么高，底下全是空白。
    """
    if not _has_pil():
        return
    notes = [_n(i * 400, i % KEY_COUNT) for i in range(400)]
    one_row = render_song(_song(notes), RenderOptions(max_rows=1, scale=1.0))
    many = render_song(_song(notes), RenderOptions(max_rows=20, scale=1.0))
    assert len(one_row) > 1
    # 每张只画 1 行，图必须明显矮于一次画 20 行的那张
    assert one_row[0].size[1] < many[0].size[1]
    assert many[-1].height < many[0].height


def test_render_keeps_all_columns():
    """拆页后每页的列数加起来应覆盖全部列，不能丢音。"""
    if not _has_pil():
        return
    n = 200
    notes = [_n(i * 400, i % KEY_COUNT) for i in range(n)]
    g = build_grid(_song(notes))
    imgs = render_song(_song(notes), RenderOptions(max_rows=3, scale=1.0))
    cols_per_row = default_cols_per_row("keys")
    rows_per_page = 3
    capacity = len(imgs) * rows_per_page * cols_per_row
    assert capacity >= g.total_cols


def test_render_handles_big_chord():
    """15 键全按（理论极值）不应崩。"""
    if not _has_pil():
        return
    notes = [_n(0, k) for k in range(KEY_COUNT)]
    imgs = render_song(_song(notes), RenderOptions(mode="numbers", scale=1.0))
    assert len(imgs) == 1


def test_render_single_note():
    """单音谱面是最小边界。"""
    if not _has_pil():
        return
    imgs = render_song(_song([_n(0, 0)]), RenderOptions(scale=1.0))
    assert len(imgs) == 1
    assert imgs[0].size[0] > 0


def test_render_no_meta_shrinks_height():
    """关掉标题行和图例后图应该更矮（谱面本身不受影响）。"""
    if not _has_pil():
        return
    notes = [_n(i * 400, i % KEY_COUNT) for i in range(8)]
    full = render_song(_song(notes),
                       RenderOptions(meta=True, legend=True, scale=1.0))[0]
    bare = render_song(_song(notes),
                       RenderOptions(meta=False, legend=False, scale=1.0))[0]
    assert bare.size[1] < full.size[1]
    # 宽度由谱面列数决定，去掉头部不该让谱面变窄
    assert bare.size[0] == full.size[0]


def test_render_title_override():
    """-n 覆盖标题时，画出来的图要和原图不同。"""
    if not _has_pil():
        return
    # 没有中文字体时中文一律画成空白，两张图会逐字节相同 —— 那是字体
    # 缺失，不是标题没生效，所以这里必须用纯 ASCII 来验证。
    notes = [_n(i * 400, i % KEY_COUNT) for i in range(8)]
    a = render_song(_song(notes, name="Original"), RenderOptions(scale=1.0))[0]
    b = render_song(_song(notes, name="Original"),
                    RenderOptions(scale=1.0, title="Renamed"))[0]
    assert a.tobytes() != b.tobytes()


def test_render_title_override_cjk():
    """中文字体存在时，中文标题覆盖同样要生效。"""
    if not _has_pil() or not _has_cjk_font():
        return
    notes = [_n(i * 400, i % KEY_COUNT) for i in range(8)]
    a = render_song(_song(notes, name="原名"), RenderOptions(scale=1.0))[0]
    b = render_song(_song(notes, name="原名"),
                    RenderOptions(scale=1.0, title="新名"))[0]
    assert a.tobytes() != b.tobytes()


# ============================================================ 写文件

def test_save_sheet_writes_png(tmp_path):
    if not _has_pil():
        return
    out = str(tmp_path / "s.png")
    notes = [_n(i * 400, i % KEY_COUNT) for i in range(16)]
    written = save_sheet([_song(notes)], RenderOptions(scale=1.0), out)
    assert written == [out]
    assert os.path.isfile(out)
    with open(out, "rb") as f:
        assert f.read(8) == b"\x89PNG\r\n\x1a\n"


def test_save_sheet_multi_page_names(tmp_path):
    """多页时按 -1 / -2 后缀命名，不覆盖。"""
    if not _has_pil():
        return
    out = str(tmp_path / "s.png")
    notes = [_n(i * 400, i % KEY_COUNT) for i in range(400)]
    written = save_sheet([_song(notes)], RenderOptions(max_rows=2, scale=1.0), out)
    assert len(written) > 1
    for p in written:
        assert os.path.isfile(p)
    assert written[0] != written[1]


def test_render_grid_roundtrip_from_real_file(tmp_path):
    """从真实示例谱面读出来再渲染，确保 read_sky -> build_grid 这条路是通的。"""
    if not _has_pil():
        return
    import os as _os
    from muscriptor2sky.core import read_sky
    here = _os.path.dirname(_os.path.abspath(__file__))
    root = _os.path.dirname(_os.path.dirname(here))
    sample = _os.path.join(root, "examples", "flower-dance", "output.txt")
    if not _os.path.isfile(sample):
        return
    songs = read_sky(sample)
    assert songs, "示例谱面应能读出一首曲子"
    g = build_grid(songs[0])
    # 变速谱的 25 ms 时间单位只用于播放。排版按常见起音间隔压缩空列。
    assert g.cell_ms == 150.0
    assert len(g.columns) == len({t for t, _, _ in songs[0]["notes"]})
    assert g.total_cols < 2000
    assert g.cells_per_beat == 1
    imgs = render_song(songs[0], RenderOptions(max_rows=4, scale=1.0))
    assert len(imgs) >= 1


def test_save_sheet_empty_raises(tmp_path):
    """空输入要报错，不要写出一张空白图。"""
    out = str(tmp_path / "s.png")
    try:
        save_sheet([], RenderOptions(), out)
    except ValueError:
        pass
    else:
        raise AssertionError("空输入应当抛 ValueError")

def test_mobile_png_keeps_every_row(tmp_path):
    """Single-file streaming must produce the same rows as in-memory rendering."""
    if not _has_pil():
        return
    from PIL import Image
    notes = [_n(i * 400, i % KEY_COUNT) for i in range(337)]
    notes += [_n(400 * 112, j) for j in range(KEY_COUNT)]
    song = _song(notes)
    for mode, width in (("keys", 1068), ("numbers", 708)):
        out = str(tmp_path / (mode + ".png"))
        opts = RenderOptions(mode=mode)
        assert save_sheet([song], opts, out) == [out]
        with Image.open(out) as got, render_song(song, opts)[0] as want:
            assert got.width == width
            assert got.height > 3000
            assert got.size == want.size
            assert got.mode == "L" and want.mode == "RGB"
            assert got.convert("RGB").tobytes() == want.tobytes()


def test_mobile_png_one_file_per_song(tmp_path):
    if not _has_pil():
        return
    song = _song([_n(i * 400, 1) for i in range(321)])
    written = save_sheet([song, song], out=str(tmp_path / "song.png"))
    assert [os.path.basename(f) for f in written] == ["song-1.png", "song-2.png"]
