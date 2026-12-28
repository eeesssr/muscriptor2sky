"""Cover independently reproduced 2.0.1 conversion and file handling bugs."""
import json
from types import SimpleNamespace

import pytest

from muscriptor2sky import cli, core, render


def source(tmp_path):
    path = tmp_path / "source.mid"
    core.write_midi_file(path, [(480, 144, 60, 80), (600, 128, 60, 0)], 480)
    return path


def test_preserve_original_and_require_force(tmp_path):
    mid = source(tmp_path)
    before = mid.read_bytes()
    txt = mid.with_suffix(".txt")
    assert cli.main([str(mid)]) == 0
    assert cli.main([str(txt)]) == 0
    assert mid.read_bytes() == before
    restored = tmp_path / "source-restored.mid"
    assert core.read_midi(restored).notes
    assert cli.main([str(txt)]) != 0
    assert cli.main([str(txt), "--force"]) == 0
    old = txt.read_bytes()
    assert cli.main([str(txt), "-o", str(txt), "--force"]) != 0
    assert cli.main([str(mid), "--name", "new"]) != 0
    assert txt.read_bytes() == old
    assert cli.main([str(mid), "--name", "new", "--force"]) == 0
    assert core.read_sky(txt)[0]["name"] == "new"


def test_protect_alias_and_invalid_midi(tmp_path):
    mid = source(tmp_path)
    data = mid.read_bytes()
    with pytest.raises(ValueError):
        core.convert_file(mid, mid, SimpleNamespace(force=True))
    assert mid.read_bytes() == data
    mid.write_bytes(data[:9] + b"\x02" + data[10:])
    with pytest.raises(ValueError) as err:
        core.read_midi(mid)
    assert "Type 2" in str(err.value)


def test_layers_survive_sheet_and_midi(tmp_path):
    txt = tmp_path / "song.txt"
    mid = txt.with_suffix(".mid")
    args = SimpleNamespace(root=60, ppq=480, note_len=0.25)
    notes = [core.SkyNote(i*500, i, layer) for i, layer in enumerate((1, 2, 3, 9, 0))]
    core.write_sky(txt, notes, args, {"bpm": 120})
    assert core.read_sky(txt)[0]["notes"] == [(n.time_ms, n.layer, n.key_idx) for n in notes]
    core.sky_to_midi(txt, mid, args)
    assert [n.ch for n in core.read_midi(mid).notes] == [0, 1, 2, 8, 10]
    with pytest.raises(ValueError):
        core.write_sky(tmp_path / "bad.txt", [core.SkyNote(0, 0, 10)], args, {})


def test_verify_all_songs_and_integer_times(tmp_path):
    txt = tmp_path / "score.txt"
    good = {"songNotes": [{"time": 0, "key": "1Key0"}]}
    for t, key in [(-0.5, "1Key0"), (9.5, "1Key0"), (0, "1Key16")]:
        bad = {"songNotes": [{"time": t, "key": key}]}
        for data in [[bad], [good, bad]]:
            txt.write_text(json.dumps(data), encoding="utf8")
            with pytest.raises(ValueError):
                core.skyr_parse(txt)


def test_png_failure_returns_error(tmp_path):
    mid = source(tmp_path)
    png = mid.with_name(mid.stem + "_格子谱.png")
    png.write_bytes(b"keep")
    assert cli.main([str(mid), "--png"]) != 0
    assert png.read_bytes() == b"keep"
    txt = mid.with_suffix(".txt")
    before = txt.read_bytes()
    assert render.main([str(txt), "-o", str(txt), "--force"]) != 0
    assert txt.read_bytes() == before


def test_image_names_and_combined_export(tmp_path):
    pytest.importorskip("PIL")
    mid = source(tmp_path)
    txt = tmp_path / "曲.名.txt"
    assert cli.main([str(mid), "-o", str(txt), "--png", "--mode", "both"]) == 0
    images = [tmp_path / ("曲.名_" + kind + ".png") for kind in ("格子谱", "简谱")]
    assert set(tmp_path.glob("*.png")) == set(images)
    before = [p.read_bytes() for p in images]
    assert before[0] != before[1]
    assert render.main([str(txt), "--mode", "numbers"]) == 1
    assert [p.read_bytes() for p in images] == before
    assert render.main([str(txt), "--mode", "both", "-o", str(tmp_path / "双图.png")]) == 0
    # TXT-only rendering has no MIDI tempo header. Compare like-for-like renders.
    for kind, mode in (("格子谱", "keys"), ("简谱", "numbers")):
        custom = tmp_path / (mode + ".png")
        assert render.main([str(txt), "--mode", mode, "-o", str(custom)]) == 0
        assert (tmp_path / ("双图_" + kind + ".png")).read_bytes() == custom.read_bytes()


def test_both_formats_number_pages_separately(tmp_path):
    pytest.importorskip("PIL")
    opts = render.RenderOptions(mode="both", max_rows=1)
    song = {"bpm": 120, "notes": [(i * 500, 1, 0) for i in range(9)]}
    files = render.save_sheet([song], opts, source=tmp_path / "谱.txt")
    assert files == [str(tmp_path / ("谱_%s-%d.png" % (kind, page)))
                     for kind in ("格子谱", "简谱") for page in (1, 2)]


def test_legend_survives_no_meta():
    try:
        from PIL import ImageChops
    except ImportError:
        return
    song = {"name": "sample", "bpm": 120, "notes": [(0, 1, 0)]}
    def legend(meta):
        opts = render.RenderOptions(meta=meta, legend=True, scale=2)
        with render.render_song(song, opts)[0] as image:
            return image.crop((image.width - 252, 32, image.width - 32, 164))
    baseline = legend(True)
    assert baseline.getbbox()
    assert ImageChops.difference(baseline, legend(False)).getbbox() is None
