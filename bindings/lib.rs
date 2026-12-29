//! Typed requests shared by PyO3 and wasm-bindgen. MIDI and sheet bytes
//! cross the boundary as binary buffers, separately from JSON metadata.
use anyhow::{Context, Result, ensure};
use m2sky_core::{
    self as core, Options, Song,
    midi::{self, Midi, Note},
    timing,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Request {
    About,
    ReadMidi,
    Convert(Options),
    ReadRhythm(Options),
    MidiToSky(Midi, Options),
    WriteSky(Vec<(i64, usize, u8)>, Options, f64),
    ReadSky,
    Reverse(i32, i32, Option<f64>, Option<f64>),
    SkyToMidi(
        Vec<(i64, u8, usize)>,
        f64,
        i32,
        i32,
        Option<f64>,
        Option<f64>,
    ),
    Verify,
    Preview(Vec<(i64, usize, u8)>),
    WriteMidi(Vec<(i64, u8, u8, u8)>, i32, u8, i64),
    Varlen(i64),
    Keys(i32, usize),
    Melody(Vec<Note>, i64),
    Transpose(Vec<(usize, f64)>, Vec<i32>, i32, i32),
    Directions(Vec<i32>, Vec<i32>),
    Fold(i32, i32, i32),
    Snap(i32, Vec<i32>, bool),
    GridCompatible(Vec<i64>, f64),
    Axis(
        Vec<i64>,
        f64,
        bool,
        Option<core::layout::Rhythm>,
        Option<usize>,
    ),
    BeatUnit(f64),
    SafeBpm(f64, f64),
    Round(f64),
    Fixed(f64, usize),
}

struct Output {
    metadata: String,
    bytes: Vec<u8>,
}
impl Output {
    fn data(value: impl Serialize) -> Result<Self> {
        Self::both(value, vec![])
    }
    fn binary(bytes: Vec<u8>) -> Result<Self> {
        Self::both((), bytes)
    }
    fn both(value: impl Serialize, bytes: Vec<u8>) -> Result<Self> {
        Ok(Self {
            metadata: serde_json::to_string(&value)?,
            bytes,
        })
    }
}

fn mapped(m: Midi, o: Options, write: bool) -> Result<Output> {
    if !write && m.notes.iter().all(|n| n.dur < 1) {
        return Output::data(json!({"notes":[],"info":{"error":"没有可用音符"}}));
    }
    let mut notes = vec![];
    let (song, r) = core::convert_midi(m, &o, "output", |n| notes.push(n))?;
    let mut stat = json!({"exact":r.exact,"octave":r.octave,"snapped":r.snapped,
                        "merged":r.merged,"dropped":r.dropped});
    if r.virtual_count > 0 {
        stat["virtual"] = json!(r.virtual_count);
    }
    let percent = |count: usize| 100. * count as f64 / r.melody as f64;
    let mut info = json!({
        "bpm":song.bpm,"tempo":r.tempo,"transpose":r.transpose,"unitMs":r.unit,"timeUnitBeats":1.0,
        "range":[o.root,o.root+24],"stat":stat,"drums":r.drums,"src":r.src,
        "playability":percent(r.playable),
        "melody":{"total":r.melody,"kept":r.kept,"rate":percent(r.kept)},
        "pitchLevel":song.pitch_level,"gridOk":r.grid_ok,
        "maxDriftMs":r.max_drift_ms,
    });
    if o.include_rhythm {
        info["rhythm"] = serde_json::to_value(r.rhythm)?;
    }
    let bytes = if write {
        core::encode(&song, &o)?
    } else {
        vec![]
    };
    #[derive(Serialize)]
    struct Conversion {
        notes: Vec<core::Mapping>,
        info: serde_json::Value,
    }
    Output::both(Conversion { notes, info }, bytes)
}

fn pitch_classes(keys: &[i32]) -> [bool; 12] {
    let mut pcs = [false; 12];
    for key in keys {
        pcs[key.rem_euclid(12) as usize] = true;
    }
    pcs
}

fn dispatch(request: &str, input: &[u8]) -> Result<Output> {
    use Request::*;
    let req: Request = serde_json::from_str(request).context("参数类型或范围无效")?;
    match req {
        About => {
            let pairs = [1, 3, 6, 8, 10]
                .map(|k| (k, core::virtual_pair(k)))
                .into_iter()
                .collect::<BTreeMap<_, _>>();
            Output::data(
                json!({"version":core::VERSION, "steps":core::MAJOR_STEPS, "degrees":core::DEGREES,
                                 "virtualNotes":pairs,"defaults":Options::default()}),
            )
        }
        ReadMidi => Output::data(midi::read(input)?),
        ReadRhythm(opts) => Output::data(core::read_rhythm(input, opts)?),
        Convert(opts) => mapped(midi::read(input)?, opts, true),
        MidiToSky(m, opts) => mapped(m, opts, false),
        WriteSky(notes, o, bpm) => {
            let song = Song {
                name: o.name.clone(),
                author: o.author.clone(),
                bpm,
                pitch_level: o.pitch_level,
                notes,
            };
            Output::binary(core::encode(&song, &o)?)
        }
        ReadSky => {
            #[derive(Serialize)]
            #[serde(rename_all = "camelCase")]
            struct Sheet {
                name: String,
                author: String,
                bpm: f64,
                bits_per_page: i32,
                pitch_level: i32,
                notes: Vec<(i64, u8, usize)>,
            }
            Output::data(
                core::decode_with_metadata(input)?
                    .into_iter()
                    .map(|(s, bits)| Sheet {
                        name: s.name,
                        author: s.author,
                        bpm: s.bpm,
                        bits_per_page: bits,
                        pitch_level: s.pitch_level,
                        notes: s
                            .notes
                            .into_iter()
                            .map(|(t, k, layer)| (t, layer, k))
                            .collect(),
                    })
                    .collect::<Vec<_>>(),
            )
        }
        Reverse(root, ppq, len, ms) => {
            let song = core::decode(input)?.remove(0);
            Output::both(
                json!({"name":song.name,"notes":song.notes.len(),"bpm":song.bpm}),
                midi::to_midi_with_length(
                    &song,
                    root,
                    ppq,
                    midi::NoteLength::from_options(len, ms)?,
                )?,
            )
        }
        SkyToMidi(notes, bpm, root, ppq, len, ms) => {
            let song = Song {
                name: String::new(),
                author: String::new(),
                bpm,
                pitch_level: 0,
                notes: notes
                    .into_iter()
                    .map(|(t, layer, k)| (t, k, layer))
                    .collect(),
            };
            Output::binary(midi::to_midi_with_length(
                &song,
                root,
                ppq,
                midi::NoteLength::from_options(len, ms)?,
            )?)
        }
        Verify => Output::data(core::verify(input)?),
        Preview(notes) => {
            ensure!(
                notes
                    .iter()
                    .all(|&(t, k, layer)| t >= 0 && k < 15 && layer <= 9),
                "音符时间、键位或声部超出范围"
            );
            if notes.is_empty() {
                return Output::data("（空）");
            }
            let song = Song {
                name: String::new(),
                author: String::new(),
                bpm: 300.,
                pitch_level: 0,
                notes,
            };
            Output::data(core::preview(&song, usize::MAX))
        }
        WriteMidi(ev, ppq, prog, tempo) => {
            Output::binary(midi::write_events(ev, ppq, prog, tempo)?)
        }
        Varlen(ticks) => {
            let mut bytes = vec![];
            midi::write_delta(&mut bytes, ticks)?;
            Output::binary(bytes)
        }
        Keys(root, n) => {
            ensure!(
                n <= 1_000_000 && root.checked_add(2 * n as i32).is_some(),
                "键位范围无效"
            );
            Output::data((0..n).map(|i| core::key_pitch(root, i)).collect::<Vec<_>>())
        }
        Melody(notes, ppq) => Output::data(core::select_melody(&notes, ppq)?),
        Transpose(items, keys, lo, hi) => {
            let mut weights = [0.; 128];
            for (p, w) in items {
                *weights.get_mut(p).context("音高越界")? += w;
            }
            Output::data(core::pick_transpose(
                &weights,
                &pitch_classes(&keys),
                lo,
                hi,
            ))
        }
        Directions(pitches, keys) => {
            if pitches.is_empty() || keys.len() < 2 {
                return Output::data(json!({}));
            }
            let dirs = core::directions(&pitches, &pitch_classes(&keys));
            Output::data(
                dirs.iter()
                    .enumerate()
                    .filter(|&(_, v)| *v != 0)
                    .map(|(k, v)| (k, *v > 0))
                    .collect::<BTreeMap<_, _>>(),
            )
        }
        Fold(p, lo, hi) => {
            ensure!(
                lo <= hi && [p, lo, hi].iter().all(|x| (-1000000..=1000000).contains(x)),
                "音高范围无效"
            );
            Output::data(core::fold(p, lo, hi))
        }
        Snap(p, keys, up) => {
            let above = keys.iter().find(|&&k| k > p);
            let below = keys.iter().rev().find(|&&k| k < p);
            Output::data(
                (if up { above.or(below) } else { below.or(above) })
                    .or(keys.first())
                    .context("缺少按键")?,
            )
        }
        GridCompatible(mut times, bpm) => {
            times.sort_unstable();
            Output::data(timing::compatible(&times, bpm))
        }
        Axis(times, bpm, split, rhythm, bar) => Output::data(core::layout::axis(
            &times,
            bpm,
            split,
            rhythm.as_ref(),
            bar,
        )?),
        BeatUnit(bpm) => Output::data(timing::beat_unit_ms(bpm)),
        SafeBpm(bpm, tol) => Output::data(timing::grid_safe_bpm(bpm, tol)),
        Round(x) => Output::data(x.round_ties_even() as i64),
        Fixed(x, digits) => {
            ensure!(digits <= 100, "小数位数过多");
            Output::data(format!("{x:.digits$}"))
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod python {
    use super::dispatch;
    use pyo3::{exceptions::PyValueError, prelude::*, types::PyBytes};

    // Repeated queries use the Rust object directly, without serializing
    // the whole tempo map on every tick.
    #[pyclass(module = "muscriptor2sky._native", frozen)]
    struct TempoMap {
        #[pyo3(get)]
        ppq: i64,
        map: m2sky_core::timing::TempoMap,
    }
    #[pymethods]
    impl TempoMap {
        #[new]
        fn new(ppq: i64, tempos: Vec<(i64, i64)>) -> PyResult<Self> {
            let map = m2sky_core::timing::TempoMap::new(ppq, &tempos)
                .map_err(|e| PyValueError::new_err(e.to_string()))?;
            Ok(Self { ppq, map })
        }
        #[getter]
        fn segs(&self) -> Vec<(i64, i128, i64)> {
            self.map.segments.clone()
        }
        #[getter]
        fn starts(&self) -> Vec<i64> {
            self.map.segments.iter().map(|s| s.0).collect()
        }
        fn to_ms(&self, tick: f64) -> f64 {
            self.map.to_ms(tick)
        }
        fn ms_per_beat(&self) -> f64 {
            self.map.segments[0].2 as f64 / 1000.
        }
        fn bpm(&self) -> i64 {
            (60000000. / self.map.segments[0].2 as f64).round_ties_even() as i64
        }
        fn min_ms_per_beat(&self) -> f64 {
            self.map.segments.iter().map(|s| s.2).min().unwrap() as f64 / 1000.
        }
    }

    #[pyfunction]
    fn call<'py>(
        py: Python<'py>,
        request: &str,
        input: &[u8],
    ) -> PyResult<(String, Bound<'py, PyBytes>)> {
        let out = py
            .detach(|| dispatch(request, input))
            .map_err(|e| PyValueError::new_err(format!("{e:#}")))?;
        Ok((out.metadata, PyBytes::new(py, &out.bytes)))
    }

    #[pymodule]
    fn _native(m: &Bound<'_, PyModule>) -> PyResult<()> {
        m.add_class::<TempoMap>()?;
        m.add("VERSION", m2sky_core::VERSION)?;
        m.add_function(wrap_pyfunction!(call, m)?)
    }
}

#[cfg(target_arch = "wasm32")]
mod web {
    use super::{Output, dispatch};
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen]
    pub struct Response(Output);

    #[wasm_bindgen]
    impl Response {
        pub fn metadata(&mut self) -> String {
            std::mem::take(&mut self.0.metadata)
        }
        pub fn bytes(&mut self) -> Vec<u8> {
            std::mem::take(&mut self.0.bytes)
        }
    }
    #[wasm_bindgen]
    pub fn call(request: &str, input: &[u8]) -> Result<Response, JsError> {
        dispatch(request, input)
            .map(Response)
            .map_err(|e| JsError::new(&format!("{e:#}")))
    }
}
