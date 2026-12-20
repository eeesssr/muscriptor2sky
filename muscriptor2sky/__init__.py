"""muscriptor2sky: 把 MIDI 转换成光遇（Sky）15 键琴谱，兼容 SkyStudio。"""

from .core import (
    BEAT_SUBDIVISION,
    CORE_VERSION,
    convert_file,
    DEGREE_NAMES,
    MAJOR_STEPS,
    NOTE_NAMES,
    Midi,
    Note,
    SkyNote,
    beat_to_ms,
    beat_unit_ms,
    build_keys,
    grid_compatible,
    grid_safe_bpm,
    key_id,
    midi_to_sky,
    pick_snap_directions,
    read_midi,
    read_sky,
    skyr_parse,
    sky_to_midi,
    write_sky,
)

__version__ = CORE_VERSION

# render 子模块依赖 Pillow（可选）。这里不 eager import：
#   1. Rust 扩展独立工作，没装 Pillow 也能 import 本包；
#   2. 否则 `python -m muscriptor2sky.render` 会报 sys.modules 警告。
_RENDER_API = ("RenderOptions", "build_grid", "render_song", "save_sheet")


def __getattr__(name):
    """按需加载图片导出 API（PEP 562）。"""
    if name in _RENDER_API:
        from . import render as _render
        return getattr(_render, name)
    raise AttributeError("module %r has no attribute %r" % (__name__, name))


def __dir__():
    return sorted(list(globals()) + list(_RENDER_API))


__all__ = [
    "BEAT_SUBDIVISION",
    "CORE_VERSION",
    "convert_file",
    "DEGREE_NAMES",
    "MAJOR_STEPS",
    "NOTE_NAMES",
    "Midi",
    "Note",
    "SkyNote",
    "beat_to_ms",
    "beat_unit_ms",
    "build_keys",
    "grid_compatible",
    "grid_safe_bpm",
    "key_id",
    "midi_to_sky",
    "pick_snap_directions",
    "read_midi",
    "read_sky",
    "skyr_parse",
    "sky_to_midi",
    "write_sky",
    "RenderOptions",
    "build_grid",
    "render_song",
    "save_sheet",
    "__version__",
]
