"""Deterministic generated cases. Expected times never use the conversion clock."""
from collections import Counter
from fractions import Fraction
from random import Random
from types import SimpleNamespace

import pytest

from muscriptor2sky import core, render


def test_generated_conversion_properties():
    rng = Random(20261229)
    for i in range(3000):
        ppq = rng.choice([24, 96, 120, 192, 240, 384, 480, 960, 1000])
        us = rng.choice([500000, 750000, 600001, 411120, 520833, 300000])
        last = rng.choice([900000, 600001])
        tracks = rng.randint(1, 3)
        midi = core.Midi(ppq=ppq, tempos=[(0, us), (ppq*2, 420000),
                                         (ppq*4, 650000), (ppq*4, last)],
                         track_names=["Melody", "Chords", "Other"] if i % 2 else [])
        start = 0
        for _ in range(rng.randint(1, 25)):
            start += rng.randrange(ppq)
            for _ in range(rng.randint(1, 8)):
                midi.notes.append(core.Note(start, rng.randint(1, ppq*4), rng.randrange(128),
                                            rng.randint(1, 127), 0, rng.randrange(tracks)))
        opt = SimpleNamespace(include_rhythm=True, grid=rng.choice([0, 0, .25, 1/3, .125]),
                              root=rng.randrange(104), transpose=rng.choice(["auto", "none"]),
                              max_poly=rng.choice([0, 1, 2, 3, 4, 8]), bpm=rng.choice([None, None, 120]),
                              virtual_notes=bool(rng.getrandbits(1)), low_drift=bool(rng.getrandbits(1)))
        out, info = core.midi_to_sky(midi, opt)
        events = [(n.time_ms, n.key_idx) for n in out]
        assert events and events == sorted(set(events)), i
        assert all(t >= 0 and 0 <= key < 15 for t, key in events), i
        counts = Counter(t for t, _ in events)
        assert not opt.max_poly or max(counts.values()) <= opt.max_poly, i
        stat = info["stat"]
        assert sum(stat[k] for k in ("exact", "octave", "snapped", "merged", "dropped")) == len(midi.notes), i
        assert 0 <= info["melody"]["kept"] <= info["melody"]["total"], i
        assert len(info["rhythm"]["beats"]) == len(counts), i
        if opt.virtual_notes:
            opt.virtual_notes = False
            assert [n for n in out if n.how != "virtual"] == core.midi_to_sky(midi, opt)[0], i
        if not opt.grid:
            def elapsed(t):
                if opt.bpm:
                    return 500000*t
                return (min(t, 2*ppq)*us + max(0, min(t, 4*ppq)-2*ppq)*420000
                        + max(0, t-4*ppq)*last)
            expected = {round(Fraction(elapsed(n.start), ppq*1000)) for n in midi.notes}
            assert set(counts) == expected, i
        if i % 10 == 0:
            triples = [(n.time_ms, n.key_idx, n.layer) for n in out]
            raw = core._call("writeSky", [triples, {}, info["bpm"]])[1]
            assert core._value("verify", data=raw)["polyphony"] == max(counts.values())
            read = core._value("readSky", data=raw)[0]
            assert read["notes"] == [[t, layer, k] for t, k, layer in triples]


def test_generated_overlap_fifo():
    for count in range(1, 301):
        events = [(i*15, 144, 60, i % 126 + 1) for i in range(count)]
        events += [(count*15+i*30, 128 if i % 2 else 144, 60, 0) for i in range(count)]
        data = core._call("writeMidi", [events, 480, 0, 500000])[1]
        notes = core._parse_midi(data).notes
        assert [(n.start, n.dur, n.vel) for n in notes] == [
            (15*i, 15*(count+i), i % 126 + 1) for i in range(count)]


def test_midi_image_bars_follow_meter_and_preserve_rests(tmp_path):
    mid = tmp_path / "meter.mid"
    events = [(t, st, 60, v) for i in range(33) for t, st, v in
              [(i*120, 144, 90), (i*120+60, 128, 0)]]
    core.write_midi_file(mid, events, 480)
    midi = core.read_midi(mid)
    midi.meters = [(0, 3, 4), (1440, 6, 8)]
    midi.tempos.append((960, 750000))
    out, info = core.midi_to_sky(midi, SimpleNamespace(include_rhythm=True))
    song = dict(bpm=info["bpm"], notes=[(n.time_ms, n.layer, n.key_idx) for n in out])
    grid = render.build_grid(song, info["rhythm"])
    assert grid.cells_per_beat == 4 and grid.bars == {0: 1, 12: 2, 24: 3}
    assert render.build_grid(song, info["rhythm"], 4).bars == {0: 1, 16: 2, 32: 3}
    assert render.build_grid(song).bars is None


def test_invalid_lists_fail_before_creating_a_file(tmp_path):
    path = tmp_path / "invalid.txt"
    for notes in ([], [core.SkyNote(500, 1), core.SkyNote(0, 3)]):
        with pytest.raises(ValueError):
            core.write_sky(path, notes, SimpleNamespace(), {})
        assert not path.exists()


def test_txt_conversion_does_not_require_a_timeline(tmp_path):
    source = tmp_path / "onsets.mid"
    core.write_midi_file(source, [(0,144,60,90),(1,128,60,0)], 480)
    _, plain = core.convert_file(source, tmp_path / "plain.txt", SimpleNamespace())
    _, full = core.convert_file(source, tmp_path / "full.txt", SimpleNamespace(include_rhythm=True))
    assert "rhythm" not in plain and full.pop("rhythm")["beats"] == [0]
    assert plain == full
    assert (tmp_path / "plain.txt").read_bytes() == (tmp_path / "full.txt").read_bytes()


def test_reverse_duration_and_metadata_guard(tmp_path):
    import json
    from muscriptor2sky.cli import main
    src = tmp_path / "score.txt"
    song = dict(bpm=12000, songNotes=[dict(time=t, key='1Key0') for t in (0,75,300)])
    src.write_text(json.dumps([song]), encoding="utf8")
    for flags, expected in [([], [75,100,100]), (["--note-ms","130"], [75,130,130]),
                            (["--note-len","0.25"], [1.25]*3)]:
        assert main([str(src), "--force"] + flags) == 0
        m = core.read_midi(tmp_path / "score-restored.mid")
        assert [n.dur/96 for n in m.notes] == expected
    for bad in [dict(pitchLevel=4294967297),dict(pitchLevel=-1),dict(bitsPerPage=0),dict(isEncrypted=1)]:
        src.write_text(json.dumps([song,dict(song,**bad)]),encoding="utf8")
        for reader in (core.read_sky,core.skyr_parse):
            with pytest.raises(ValueError):
                reader(src)


def test_local_timing_properties_on_uniform_and_irregular_phrases():
    rng=Random(40311)
    for _ in range(240):
        unit=rng.choice([60,120,160,240,480])
        ticks=[rng.randint(0,8)*unit]
        for i in range(95):
            ticks.append(ticks[-1]+rng.choice([1,1,1,2,4,8])*unit)
        us=rng.randint(270000,1100000)
        midi=core.Midi(ppq=480,tempos=[(0,us)],notes=[core.Note(t,10,60,90,0,0) for t in ticks])
        baseline,old=core.midi_to_sky(midi,SimpleNamespace(grid=unit/480))
        notes,info=core.midi_to_sky(midi,SimpleNamespace(grid=unit/480,low_drift=True))
        err=[n.time_ms-round(Fraction(t*us,480000)) for t,n in zip(ticks,notes)]
        assert len(notes)==len(ticks) and notes[0].time_ms==baseline[0].time_ms
        assert max(map(abs,err))==info['max_drift_ms']<=min(2,old['max_drift_ms'])
        assert max(abs(b-a) for a,b in zip(err,err[1:]))<=4 and info['grid_ok']
