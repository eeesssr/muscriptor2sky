"""Python API for m2sky-core. File access and public dataclasses live here.

The CLI and Skill use convert_file so MIDI parsing, mapping and sheet encoding
all happen in a single native call. The step-by-step API also accepts edited
or programmatically constructed Midi and SkyNote objects.
"""
from __future__ import annotations

import json
from dataclasses import dataclass, field
from math import isfinite
from pathlib import Path
from typing import Dict, List, Optional, Sequence, Tuple

from ._output import output_file

try:
    from . import _native
except ImportError as exc:
    raise ImportError(
        "无法加载 m2sky Rust 扩展。请安装对应平台的 muscriptor2sky 2.0 wheel，"
        "或在源码目录执行 python -m pip install -e ."
    ) from exc


def _call(action: str, args=None, data: bytes = b""):
    request = action if args is None else {action: args}
    meta, raw = _native.call(json.dumps(request, allow_nan=False, default=vars), data)
    return json.loads(meta), raw


def _value(action, args=None, data=b""):
    return _call(action, args, data)[0]


_ABOUT = _value("about")
CORE_VERSION = _ABOUT["version"]
MAJOR_STEPS = _ABOUT["steps"]
DEGREE_NAMES = _ABOUT["degrees"]
NOTE_NAMES = ["C", "Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"]
BEAT_SUBDIVISION = 16
VIRTUAL_NOTE_TABLE = {
    int(k): tuple(v) if v else None for k, v in _ABOUT["virtualNotes"].items()
}


@dataclass
class Note:
    start: int
    dur: int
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


@dataclass
class SkyNote:
    time_ms: int
    key_idx: int
    layer: int = 1
    src_pitch: int = 0
    how: str = "exact"


def _options(args, path=None):
    opts = {k: getattr(args, k) for k in _ABOUT["defaults"] if getattr(args, k, None) is not None}
    if not opts.get("name"):
        opts["name"] = Path(path or getattr(args, "input", None) or "output").stem
    return opts


def _unpack(result) -> Tuple[List[SkyNote], dict]:
    info = result["info"]
    if "error" not in info:
        info["range"] = tuple(info["range"])
        for camel, snake in (("unitMs", "unit_ms"), ("timeUnitBeats", "time_unit_beats"),
                             ("gridOk", "grid_ok"), ("pitchLevel", "pitch_level")):
            info[snake] = info.pop(camel)
    notes = [SkyNote(n["time"], n["key"], n["layer"], n["srcPitch"], n["how"])
             for n in result["notes"]]
    return notes, info


def convert_file(path: str, out: str, args) -> Tuple[List[SkyNote], dict]:
    """Convert a MIDI file in one native call, then write the resulting sheet."""
    result, raw = _call("convert", _options(args, path), Path(path).read_bytes())
    with output_file(out, source=path, force=getattr(args, "force", False)) as f:
        f.write(raw)
    return _unpack(result)


def format_tempo(tempo: dict, *, compact: bool = False) -> str:
    """Format info["tempo"] for a conversion report or compact image header."""
    def bpm(value):
        return ("%.2f" % value).rstrip("0").rstrip(".")

    speed = bpm(tempo["initial"]) + " BPM"
    if tempo["forced"]:
        return ("恒速 " if compact else "强制恒速 ") + speed
    if tempo["min"] == tempo["max"]:
        return speed if compact else "MIDI 速度 " + speed
    label = "起始 " + speed + "（变速）"
    if not compact:
        label += "   速度范围 %s–%s BPM" % (bpm(tempo["min"]), bpm(tempo["max"]))
    return label


def read_midi(path: str) -> Midi:
    m = _value("readMidi", data=Path(path).read_bytes())
    m["notes"] = [Note(**n) for n in m["notes"]]
    m["tempos"] = list(map(tuple, m["tempos"]))
    return Midi(**m)


def midi_to_sky(m: Midi, args) -> Tuple[List[SkyNote], dict]:
    return _unpack(_value("midiToSky", [m, _options(args)]))


def write_sky(path: str, notes: Sequence[SkyNote], args, info: dict) -> None:
    opts = _options(args)
    events = [(s.time_ms, s.key_idx, s.layer) for s in notes]
    bpm = info.get("bpm", opts.get("bpm", 300))
    raw = _call("writeSky", [events, opts, bpm])[1]
    with output_file(path, source=getattr(args, "input", None), force=getattr(args, "force", False)) as f:
        f.write(raw)


def read_sky(path: str) -> List[dict]:
    songs = _value("readSky", data=Path(path).read_bytes())
    for song in songs:
        song["notes"] = list(map(tuple, song["notes"]))
    return songs


def sky_to_midi(path: str, out: str, args) -> dict:
    info, midi = _call("reverse", [args.root, args.ppq, args.note_len], Path(path).read_bytes())
    with output_file(out, source=path, force=getattr(args, "force", False)) as f:
        f.write(midi)
    return info


def write_midi_file(path: str, events, ppq: int, program: int = 0, tempo_us: int = 500000) -> None:
    Path(path).write_bytes(_call("writeMidi", [list(events), ppq, program, tempo_us])[1])


def _write_varlen(v: int) -> bytes:
    return _call("varlen", v)[1]


def skyr_parse(path: str) -> dict:
    return _value("verify", data=Path(path).read_bytes())


def preview(notes: Sequence[SkyNote]) -> str:
    return _value("preview", [(n.time_ms, n.key_idx) for n in notes])


def virtual_pair_for(pitch_class: int):
    return VIRTUAL_NOTE_TABLE.get(pitch_class % 12)


def virtual_coverage(missing: Sequence[int]) -> Dict[int, bool]:
    return {pc: virtual_pair_for(pc) is not None for pc in missing}


def build_keys(root: int = 60, count: int = 15) -> List[int]:
    return _value("keys", [root, count])


def key_id(index: int, layer: int = 1) -> str:
    return "%dKey%d" % (layer, index)


def _select_melody(notes: Sequence[Note], ppq: int) -> List[Note]:
    ordered = sorted(notes, key=lambda n: n.start)
    return [ordered[i] for i in _value("melody", [ordered, ppq])]


def fold(p: int, lo: int, hi: int) -> int:
    return _value("fold", [p, lo, hi])


def fold_steps(p: int, lo: int, hi: int) -> int:
    return min(24, abs(fold(p, lo, hi) - p) // 12)


def pick_transpose(weighted: Sequence[Tuple[int, float]], key_pcs: set, lo: int, hi: int) -> int:
    return _value("transpose", [list(weighted), list(key_pcs), lo, hi])


def pick_snap_directions(melody: Sequence[int], keys: Sequence[int]) -> Dict[int, bool]:
    dirs = _value("directions", [list(melody), list(keys)])
    return {int(k): v for k, v in dirs.items()}


def snap(p: int, keys: Sequence[int], prefer_up: bool, bass_pc: Optional[int]) -> int:
    return _value("snap", [p, list(keys), prefer_up])


def grid_safe_bpm(bpm: float, max_rel_err: float = 0.03) -> float:
    return _value("safeBpm", [bpm, max_rel_err])


def beat_unit_ms(bpm: float) -> int:
    return _value("beatUnit", bpm)


def beat_to_ms(pos: float, bpm: float) -> int:
    return round(pos * beat_unit_ms(bpm))


def snap_beat_position(pos: float, subdivision: int = BEAT_SUBDIVISION) -> float:
    return round(pos * subdivision) / subdivision if subdivision > 0 else pos


def grid_compatible(ms_values: Sequence[int], bpm: float) -> bool:
    return isfinite(bpm) and _value("gridCompatible", [list(ms_values), bpm])


TempoMap = _native.TempoMap
