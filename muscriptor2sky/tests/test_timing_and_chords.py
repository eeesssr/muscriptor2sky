# -*- coding: utf-8 -*-
"""转换回归测试。时间期望值来自输入，不通过输出 BPM 反推。"""
import json
import math
from collections import Counter
from pathlib import Path

import pytest

from muscriptor2sky import core
from muscriptor2sky.cli import build_parser


def _convert(pitches, starts=None, tempos=None, **options):
    args = build_parser().parse_args(["test.mid"])
    args.transpose = "none"
    vars(args).update(options)
    if starts is None:
        starts = range(0, len(pitches) * 480, 480)
    assert len(starts) == len(pitches)
    notes = [core.Note(t, 120, p, 100, 0, 0) for t, p in zip(starts, pitches)]
    midi = core.Midi(notes=notes, ppq=480, tempos=tempos or [(0, 500000)])
    return core.midi_to_sky(midi, args)


def test_uniform_sixteenths_never_skip_or_collide():
    for bpm in (113, 117, 137, 233):
        notes, info = _convert([60, 62] * 225, range(0, 450 * 120, 120),
                               [(0, round(60_000_000 / bpm))], max_poly=1, transpose="auto")
        expected = 60000 / bpm / 4
        gaps = {b.time_ms - a.time_ms for a, b in zip(notes, notes[1:])}
        assert len(notes) == 450 and len(gaps) == 1
        assert abs(gaps.pop() - expected) <= 0.5
        assert info["grid_ok"]


def test_change_of_tempo_and_forced_speed():
    tempos = [(0, 500000), (960, 750000)]
    pitches = [60, 62, 64, 65, 67, 69]
    notes, info = _convert(pitches, tempos=tempos)
    assert [n.time_ms for n in notes] == [0, 500, 1000, 1750, 2500, 3250]
    assert info["unit_ms"] == 250
    assert info["bpm"] == 240
    assert core.format_tempo(info["tempo"]) == "起始 120 BPM（变速）   速度范围 80–120 BPM"
    assert core.format_tempo(info["tempo"], compact=True) == "起始 120 BPM（变速）"
    forced, fixed_info = _convert(pitches, tempos=tempos, bpm=120)
    assert [n.time_ms for n in forced] == [0, 500, 1000, 1500, 2000, 2500]
    assert core.format_tempo(fixed_info["tempo"]) == "强制恒速 120 BPM"


def test_subprecision_variation_does_not_print_identical_endpoints():
    _, info = _convert([60, 62, 64], tempos=[(0, 612245), (480, 612246)])
    tempo = info["tempo"]
    assert tempo["min"] != tempo["max"]
    assert core.format_tempo(tempo) == "MIDI 速度 98 BPM"
    assert core.format_tempo(tempo, compact=True) == "98 BPM"


def test_last_tempo_at_same_tick_wins_and_pickup_is_independent():
    notes, info = _convert([60, 62, 64], [240, 720, 1200], [(0, 750000), (0, 500000)])
    assert [n.time_ms for n in notes] == [250, 750, 1250]
    assert info["unit_ms"] == 500 and info["grid_ok"]
    assert not core.grid_compatible([250, 750, 1250], 240)


def test_original_timing_and_triplets():
    notes, info = _convert([60, 62, 64], [0, 10, 20], grid=0)
    assert [n.time_ms for n in notes] == [0, 10, 21]
    assert info["unit_ms"] == 1 and not info["grid_ok"]
    notes, _ = _convert([60] * 4, [0, 160, 320, 480], grid=1 / 3)
    assert [n.time_ms for n in notes] == [0, 167, 334, 501]


def test_fold_before_budget():
    notes, info = _convert([48, 60, 64, 67], [0] * 4, max_poly=3)
    assert [n.key_idx for n in notes] == [0, 2, 4]
    assert info["stat"]["merged"] == 1 and info["stat"]["dropped"] == 0


def test_melody_drops_counted_even_after_final_ms_collision():
    for starts, grid in [([0, 10], 0.25), ([0, 1], 0)]:
        tempos = [(0, 100000)]
        notes, info = _convert([60, 62], starts, tempos, max_poly=1, grid=grid)
        assert len(notes) == 1
        assert info["stat"]["dropped"] == 1
        assert sum(info["stat"].values()) == info["src"]


def test_real_song_budget_timing_and_reference_file(tmp_path):
    folder = Path(__file__).resolve().parents[2] / "examples" / "flower-dance"
    midi = core.read_midi(folder / "input.mid")
    args = build_parser().parse_args(["input.mid", "-n", "DJ OKAWARI - Flower Dance"])
    full, info = core.midi_to_sky(midi, args)
    core.write_sky(tmp_path / "score.txt", full, args, info)
    assert (tmp_path / "score.txt").read_bytes() == (folder / "output.txt").read_bytes()
    counts = Counter(n.time_ms for n in full)
    tempo = core.TempoMap(midi.ppq, midi.tempos)
    targets = sorted({tempo.to_ms(round(n.start / 120) * 120) for n in midi.notes})
    assert len(counts) == len(targets)
    assert max(abs(a - b) for a, b in zip(sorted(counts), targets)) <= 13
    for limit in (1, 2, 3, 4):
        args.max_poly = limit
        limited, info = core.midi_to_sky(midi, args)
        actual = Counter(n.time_ms for n in limited)
        assert actual == {t: min(limit, size) for t, size in counts.items()}
        assert sum(info["stat"].values()) == info["src"]


def test_non_c_root_uses_only_target_scale():
    notes, info = _convert([60], root=57, transpose="auto")
    assert abs(info["transpose"]) == 1
    assert notes[0].how == "exact" and notes[0].src_pitch == 60


def test_directions_follow_intervals_and_preserve_original_pitch():
    keys = core.build_keys()
    assert core.pick_snap_directions([60, 61, 60], keys)[1] is True
    assert core.pick_snap_directions([62, 61, 62], keys)[1] is False
    pitches = [54, 61, 78, 61]
    notes, _ = _convert(pitches)
    assert [n.src_pitch for n in notes] == pitches
    assert keys[notes[1].key_idx] % 12 == keys[notes[3].key_idx] % 12


def test_playability_uses_melody_before_pruning():
    for limit in (0, 1):
        _, info = _convert([60, 73], [0, 0], max_poly=limit)
        assert info["playability"] == 0.0
        _, info = _convert([61, 72], [0, 0], max_poly=limit)
        assert info["playability"] == 100.0


def test_virtual_keys_unique_and_pair_is_atomic():
    notes, _ = _convert([61, 71], [0, 0], virtual_notes=True)
    assert [n.key_idx for n in notes] == [0, 6, 14]
    for limit, size in [(1, 1), (2, 1), (3, 3)]:
        notes, _ = _convert([61], max_poly=limit, virtual_notes=True)
        assert len(notes) == size
    shifted, _ = _convert([58], root=57, virtual_notes=True)
    assert [n.key_idx for n in shifted] == [0, 6, 14]


def test_difference_tones_measured_from_key_frequencies():
    keys = core.build_keys()
    def hz(pitch):
        return 440 * 2 ** ((pitch - 69) / 12)
    for pc, target in [(1, 73), (3, 63), (6, 66), (10, 58)]:
        a, b, expected, _ = core.virtual_pair_for(pc)
        diff = abs(hz(keys[b]) - hz(keys[a]))
        error = abs(1200 * math.log2(diff / hz(target)))
        assert abs(error - expected) < 0.1


def test_preserve_fractional_bpm_in_reverse_conversion(tmp_path):
    bpm = 60000 / 141
    path = tmp_path / "score.txt"
    data = [{"bpm": bpm, "songNotes": [{"key": "1Key0", "time": 141}]}]
    path.write_text(json.dumps(data), encoding="utf-16")
    assert core.read_sky(path)[0]["bpm"] == bpm
    core.sky_to_midi(path, tmp_path / "score.mid", build_parser().parse_args([str(path)]))
    midi = core.read_midi(tmp_path / "score.mid")
    assert midi.tempos == [(0, 141000)] and midi.notes[0].start == midi.ppq


def test_invalid_options_raise_before_conversion():
    for opts in ({"root": 104}, {"grid": -1}, {"max_poly": -1}, {"bpm": 0},
                 {"pitch_level": 12}, {"bpm": float("nan")}, {"tempos": [(0, 0)]}):
        with pytest.raises(ValueError):
            _convert([60], **opts)
