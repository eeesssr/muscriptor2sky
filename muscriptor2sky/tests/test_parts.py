"""Verify track metadata, layer encoding and rendering without network or audio."""
import json
from types import SimpleNamespace
from muscriptor2sky import core, render


def test_native_and_editable_conversion_keep_track_names(tmp_path):
    data = bytearray(b"MThd\0\0\0\x06\0\1\0\2\1\xe0")
    for name, key in [("和弦", 67), ("旋律", 60)]:
        track = b"\0\xff\x03\x06" + name.encode() + bytes([0, 144, key, 90, 120, 128, key, 0, 0, 255, 47, 0])
        data.extend(b"MTrk" + len(track).to_bytes(4, "big") + track)
    src, dest = tmp_path / "test.mid", tmp_path / "test.txt"
    src.write_bytes(data)
    args = SimpleNamespace()
    midi = core.read_midi(src)
    assert midi.track_names == ["和弦", "旋律"]
    notes, info = core.convert_file(src, dest, args)
    assert core.midi_to_sky(midi, args) == (notes, info)
    assert [(n.layer, n.key_idx) for n in notes] == [(1, 0), (2, 4)]
    assert [n["key"] for n in json.loads(dest.read_text("utf-16"))[0]["songNotes"]] == ["1Key0", "2Key4"]
    assert "旋律 1  和弦 5" in core.preview(notes)
    midi.track_names = []
    plain, _ = core.midi_to_sky(midi, args)
    assert all(n.layer == 1 for n in plain)
    assert "和弦" not in core.preview(plain)


def test_number_rows_keep_chord_only_beats_and_fractional_grid():
    # 187.5 ms grid rounded independently at every onset.
    song = {"bpm": 320, "notes": [(0, 1, 0), (188, 2, 2), (188, 2, 4), (375, 1, 1)]}
    grid = render.build_grid(song)
    assert grid.cell_ms == 187.5
    assert grid.parts == {0: ([0], []), 1: ([], [4, 2]), 2: ([1], [])}
    assert grid.columns[1] == [2, 4]
    mixed = dict(song, notes=song["notes"] + [(188, 3, 6)])
    assert render.build_grid(mixed).parts is None
