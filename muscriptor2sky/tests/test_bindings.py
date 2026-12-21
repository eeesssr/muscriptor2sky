"""Public 2.0 binding tests with inputs independent of the Rust MIDI writer."""
import json
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

import pytest

import muscriptor2sky as m
from muscriptor2sky import _native, core


def test_binding_matches_distribution():
    from importlib.metadata import version
    assert m.CORE_VERSION == _native.VERSION == version("muscriptor2sky")
    assert Path(_native.__file__).suffix in (".so", ".pyd")


def test_convert_file_and_editable_midi(tmp_path):
    # PPQ 480. Start on channel 3 at half a beat, then again one beat later.
    track = bytes.fromhex("8170 93 3c 64 78 83 3c 40 8268 93 3e 64 78 83 3e 40 00 ff 2f 00")
    source = tmp_path / "本地.mid"
    source.write_bytes(b"MThd\0\0\0\x06\0\0\0\x01\x01\xe0MTrk" + len(track).to_bytes(4, "big") + track)
    args = SimpleNamespace(input=str(source), encoding="utf-8-sig", bits_per_page=12)
    dest = tmp_path / "song.txt"
    notes, info = m.convert_file(source, dest, args)
    assert [(n.time_ms, n.key_idx, n.src_pitch) for n in notes] == [(250, 0, 60), (750, 1, 62)]
    assert info["unit_ms"] == 500
    assert m.skyr_parse(dest) == dict(name="本地", encoding="UTF-8(BOM)", noteCount=2,
                                      eventCount=3, polyphony=1, durationMs=750, keysUsed=[0, 1])
    assert m.read_sky(dest)[0]["bitsPerPage"] == 12
    midi = m.read_midi(source)
    assert midi.ntracks == 1 and midi.tempos == []
    assert [n.ch for n in midi.notes] == [3, 3]
    assert m.midi_to_sky(midi, args) == (notes, info)
    midi.notes[1].pitch = 64
    assert m.midi_to_sky(midi, args)[0][1].key_idx == 2


def test_native_tempo_map_uses_last_event_at_same_tick():
    tempo = core.TempoMap(480, [(480, 1000000), (480, 250000)])
    assert tempo.starts == [0, 480]
    assert tempo.to_ms(960) == 750
    assert tempo.bpm() == 120
    assert tempo.min_ms_per_beat() == 250


def test_tempo_fallback_with_older_native_extension(tmp_path):
    source = tmp_path / "tempo.mid"
    core.write_midi_file(source, [(0, 144, 60, 90), (120, 128, 60, 0),
                                  (240, 144, 62, 90), (360, 128, 62, 0)], 480)
    args = SimpleNamespace()
    expected = core.convert_file(source, tmp_path / "reference.txt", args)
    native_call = core._call

    def legacy_call(action, *args, **kwargs):
        result, raw = native_call(action, *args, **kwargs)
        if action in ("convert", "midiToSky"):
            result["info"].pop("tempo", None)
        return result, raw

    with patch.object(core, "_call", legacy_call):
        converted = core.convert_file(source, tmp_path / "legacy.txt", args)
        assert converted == expected
        assert converted[1]["tempo"]["initial"] == 120 and converted[1]["bpm"] == 240
        midi = core.read_midi(source)
        midi.tempos = [(120, 250000), (120, 750000), (480, 1000000)]
        _, info = core.midi_to_sky(midi, args)
        assert info["tempo"] == dict(initial=120, min=80, max=120, forced=False)
        _, forced = core.midi_to_sky(midi, SimpleNamespace(bpm=98))
        assert forced["tempo"] == dict(initial=98, min=98, max=98, forced=True)


def test_reject_bad_data_before_output(tmp_path):
    src = tmp_path / "bad.mid"
    dst = tmp_path / "target.txt"
    dst.write_bytes(b"original")
    src.write_bytes(b"MThd")
    with pytest.raises(ValueError):
        m.convert_file(src, dst, SimpleNamespace())
    assert dst.read_bytes() == b"original"
    src.write_text(json.dumps([{"songNotes": [{"time": 0, "key": "1Key15"}]}]), encoding="utf-8")
    with pytest.raises(ValueError):
        m.skyr_parse(src)
    with pytest.raises(ValueError):
        m.midi_to_sky(m.Midi(notes=[m.Note(0, 1, 128, 100, 0, 0)]), SimpleNamespace())
