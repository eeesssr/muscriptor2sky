# -*- coding: utf-8 -*-
"""MIDI 读写与往返一致性测试。"""

import struct

import pytest

from muscriptor2sky.core import _write_varlen, read_midi, write_midi_file


def make_simple_midi(path, notes, ppq=480, tempo_us=500000):
    """notes: [(tick, pitch, dur_tick), ...]"""
    events = []
    for tick, pitch, dur in notes:
        events.append((tick, 0x90, pitch, 100))
        events.append((tick + dur, 0x80, pitch, 64))
    write_midi_file(str(path), events, ppq, tempo_us=tempo_us)


def test_read_midi_roundtrip(tmp_path):
    mid = tmp_path / "a.mid"
    make_simple_midi(mid, [(0, 60, 480), (480, 64, 480)])
    m = read_midi(str(mid))
    assert m.ppq == 480
    assert len(m.notes) == 2
    assert [n.pitch for n in m.notes] == [60, 64]
    assert m.notes[0].start == 0
    assert m.notes[1].start == 480


def test_read_midi_pairs_overlapping_same_pitch_notes_fifo(tmp_path):
    mid = tmp_path / "overlap.mid"
    write_midi_file(str(mid), [
        (0, 0x90, 60, 90),
        (120, 0x90, 60, 80),
        (240, 0x80, 60, 64),
        (360, 0x80, 60, 64),
    ], 480)
    notes = read_midi(str(mid)).notes
    assert [(n.start, n.dur, n.vel) for n in notes] == [(0, 240, 90), (120, 240, 80)]


def test_tempo_changes_are_applied_to_converted_note_times(tmp_path):
    from types import SimpleNamespace
    from muscriptor2sky.core import midi_to_sky

    track = bytearray()
    track += _write_varlen(0) + bytes([0x90, 60, 100])
    track += _write_varlen(120) + bytes([0x80, 60, 64])
    track += _write_varlen(360) + bytes([0xFF, 0x51, 0x03, 0x07, 0xA1, 0x20])
    track += _write_varlen(480) + bytes([0xFF, 0x51, 0x03, 0x0F, 0x42, 0x40])
    track += _write_varlen(480) + bytes([0x90, 64, 100])
    track += _write_varlen(120) + bytes([0x80, 64, 64])
    track += _write_varlen(0) + bytes([0xFF, 0x2F, 0x00])
    raw = b"MThd" + struct.pack(">IHHH", 6, 0, 1, 480)
    raw += b"MTrk" + struct.pack(">I", len(track)) + track
    path = tmp_path / "tempo.mid"
    path.write_bytes(raw)

    midi = read_midi(str(path))
    assert midi.tempos == [(480, 500000), (960, 1000000)]
    args = SimpleNamespace(root=60, transpose="none", grid=0, max_poly=0,
        name="tempo", author="", arranged=None, transcribed=None, bpm=None,
        bits_per_page=16, pitch_level=0, encoding="utf-16", input="tempo.mid",
        virtual_notes=False)
    notes, _ = midi_to_sky(midi, args)
    assert [n.time_ms for n in notes] == [0, 2000]


def test_read_midi_ignores_drums(tmp_path):
    """channel 9 是打击乐，必须被跳过并计数。"""
    mid = tmp_path / "drum.mid"
    write_midi_file(
        str(mid),
        [
            (0, 0x90, 60, 100),
            (480, 0x80, 60, 64),
            (0, 0x99, 36, 110),   # drums (channel 9)
            (480, 0x89, 36, 64),
        ],
        480,
    )
    m = read_midi(str(mid))
    assert len(m.notes) == 1
    assert m.notes[0].pitch == 60
    assert m.drums >= 1


def test_read_midi_handles_program_change(tmp_path):
    """program change 只有 1 个数据字节，解析器不能多吃。

    早期版本按 2 字节读取，导致后续整个字节流错位、时间戳全乱。
    """
    mid = tmp_path / "pc.mid"
    events = [
        (0, 0xC0, 0, 0),        # program change: 只写 status + 1 byte
        (0, 0x90, 60, 100),
        (480, 0x80, 60, 64),
    ]
    write_midi_file(str(mid), events, 480)
    m = read_midi(str(mid))
    assert len(m.notes) == 1
    assert m.notes[0].start == 0
    assert m.notes[0].pitch == 60


def test_read_midi_rejects_non_midi(tmp_path):
    bad = tmp_path / "x.mid"
    bad.write_bytes(b"not a midi file")
    with pytest.raises(ValueError):
        read_midi(str(bad))
