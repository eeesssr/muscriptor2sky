use m2sky_core::{Options, Song, convert, encode, midi, verify};
fn input(ticks: &[i64], tempo: i64) -> Vec<u8> {
    let events = ticks
        .iter()
        .flat_map(|&t| [(t, 144, 60, 90), (t + 1, 128, 60, 0)])
        .collect();
    midi::write_events(events, 480, 0, tempo).unwrap()
}
#[test]
fn triplet_ties_on_both_sides_of_the_barline() {
    let opts = Options {
        grid: 1. / 3.,
        ..Default::default()
    };
    for tick in [400, 2320] {
        let (s, r) = convert(&input(&[tick, tick + 80], 600000), &opts, "").unwrap();
        assert_eq!(r.merged, 0);
        let dt = (tick - 400) * 5 / 4;
        assert_eq!(s.notes, [(400 + dt, 0, 1), (600 + dt, 0, 1)]);
    }
    for i in 0..384 {
        let (s, _) = convert(&input(&[i * 160 + 80], 600000), &opts, "").unwrap();
        assert_eq!(s.notes[0].0, (i + i % 2) * 200);
    }
}
#[test]
fn forced_and_embedded_bpm_have_the_same_clock() {
    let bytes = input(&[22, 23], 600000);
    for bpm in [None, Some(100.)] {
        let opts = Options {
            grid: 0.,
            bpm,
            ..Default::default()
        };
        let (s, r) = convert(&bytes, &opts, "").unwrap();
        assert_eq!(s.notes, [(28, 0, 1), (29, 0, 1)]);
        assert!(!r.grid_ok);
    }
}
#[test]
fn writer_only_emits_valid_ordered_sheets() {
    let mut s = Song {
        name: "".into(),
        author: "".into(),
        bpm: 120.,
        pitch_level: 0,
        notes: vec![],
    };
    let o = Options::default();
    assert!(encode(&s, &o).is_err());
    s.notes = vec![(500, 0, 1), (0, 2, 1)];
    assert!(encode(&s, &o).is_err());
    s.notes = vec![(0, 2, 1), (0, 2, 2), (0, 3, 1)];
    let check = verify(&encode(&s, &o).unwrap()).unwrap();
    assert_eq!(check["polyphony"], 2);
}

#[test]
fn midi_bars_use_beats_and_meter_changes_across_tempo_changes() {
    use m2sky_core::layout::axis;
    let opts = Options {
        include_rhythm: true,
        ..Default::default()
    };
    // One initial quarter of silence. At beat 4 enter 6/8, then 3/4 at beat 7.
    let mut data = input(&(4..=40).map(|i| i * 120).collect::<Vec<_>>(), 500000);
    let mut parsed = midi::read(&data).unwrap();
    parsed.meters = vec![(0, 4, 4), (1920, 6, 8), (3360, 3, 4)];
    parsed.tempos.push((960, 750000));
    let (s, r) = m2sky_core::convert_midi(parsed, &opts, "", |_| {}).unwrap();
    let times: Vec<_> = s.notes.iter().map(|n| n.0).collect();
    let g = axis(&times, s.bpm, false, Some(&r.rhythm), None).unwrap();
    assert_eq!(g.cells_per_beat, 4);
    assert_eq!(g.bars, [(0, 1), (12, 2), (24, 3), (36, 4)]);
    let manual = axis(&times, s.bpm, false, Some(&r.rhythm), Some(4)).unwrap();
    assert_eq!(manual.bars, [(0, 1), (12, 2), (28, 3)]);
    // Independently inject a 3/4 signature into the raw MIDI track.
    let len = u32::from_be_bytes(data[18..22].try_into().unwrap());
    data[18..22].copy_from_slice(&(len + 8).to_be_bytes());
    data.splice(22..22, [0, 255, 88, 4, 3, 2, 24, 8]);
    let (_, r) = convert(&data, &opts, "").unwrap();
    assert_eq!(r.rhythm.meters, [(0., 3, 4)]);
    assert_eq!(
        axis(&times, s.bpm, false, Some(&r.rhythm), None)
            .unwrap()
            .bars,
        [(0, 1), (8, 2), (20, 3), (32, 4)]
    );
}

#[test]
fn fitting_absolute_times_is_opt_in_and_does_not_move_the_pickup() {
    let ticks: Vec<_> = (0..=1152).map(|i| i * 480 + 120).collect();
    let bytes = input(&ticks, 145631);
    let (a, old) = convert(&bytes, &Options::default(), "").unwrap();
    let opts = Options {
        low_drift: true,
        ..Default::default()
    };
    let (b, new) = convert(&bytes, &opts, "").unwrap();
    assert!(old.max_drift_ms > 400 && new.max_drift_ms <= 12 && new.grid_ok);
    assert_eq!(a.notes[0], b.notes[0]);
    assert_eq!(b.notes.len(), ticks.len());
    for (&tick, note) in ticks.iter().zip(&b.notes) {
        assert!((note.0 * 480_000 - tick * 145631).abs() <= 13 * 480_000);
    }
    let raw = Options {
        grid: 0.,
        ..Default::default()
    };
    let exact = convert(&bytes, &raw, "").unwrap().0;
    assert_eq!(
        exact,
        convert(
            &bytes,
            &Options {
                low_drift: true,
                ..raw
            },
            ""
        )
        .unwrap()
        .0
    );
}

#[test]
fn dense_identical_candidates_keep_all_source_counts() {
    let events = (0..2)
        .flat_map(|i| {
            (0..10000).flat_map(move |_| [(i * 480, 144, 60, 80), (i * 480 + 120, 128, 60, 0)])
        })
        .collect();
    let bytes = midi::write_events(events, 480, 0, 500000).unwrap();
    let (s, r) = convert(&bytes, &Options::default(), "").unwrap();
    assert_eq!(s.notes, [(0, 0, 1), (500, 0, 1)]);
    assert_eq!((r.src, r.merged, r.kept), (20000, 19998, 2));
}

#[test]
fn one_offbeat_does_not_consume_a_rest_or_shift_the_earlier_bar() {
    use m2sky_core::layout::{Rhythm, axis};
    let times = [0, 62, 125, 188, 250, 312, 375, 438, 1000, 1500, 2000];
    for delta in [0, 1, -1, 7, 25, 103] {
        let mut beats: Vec<_> = (0..8).map(|i| i as f64 / 8.).collect();
        beats.extend([2., 3. + delta as f64 / 480., 4.]);
        let rhythm = Rhythm {
            beats,
            meters: vec![],
        };
        let g = axis(&times, 120., false, Some(&rhythm), None).unwrap();
        assert_eq!(
            &g.positions[..9],
            &[0, 1, 2, 3, 4, 5, 6, 7, 16],
            "delta {delta}"
        );
        assert_eq!(g.bars, [(0, 1), (32, 2)]);
    }
}
#[test]
fn meter_changes_beyond_the_last_onset_cannot_change_laid_out_music() {
    use m2sky_core::layout::{Rhythm, axis};
    let mut r = Rhythm {
        beats: (0..=16).map(f64::from).collect(),
        meters: vec![(0., 3, 4)],
    };
    let times: Vec<i64> = (0..=16).map(|i| i * 500).collect();
    let a = axis(&times, 120., false, Some(&r), None).unwrap();
    r.meters.push((40., 3, 8));
    let b = axis(&times, 120., false, Some(&r), None).unwrap();
    assert_eq!(a.positions, b.positions);
    assert_eq!(a.bars, b.bars);
}
#[test]
fn low_drift_bounds_both_phase_and_local_timing_error() {
    let ticks: Vec<_> = (0..=512).map(|i| i * 120).collect();
    for speed in [535714, 468750, 428571, 416667, 342857, 500000] {
        let options = Options {
            low_drift: true,
            ..Default::default()
        };
        let (s, r) = convert(&input(&ticks, speed), &options, "").unwrap();
        assert_eq!(s.notes.len(), ticks.len());
        assert!(r.grid_ok);
        let errors: Vec<_> = s
            .notes
            .iter()
            .enumerate()
            .map(|(i, n)| n.0 - ((i as f64 * speed as f64 / 4000.).round_ties_even() as i64))
            .collect();
        assert!(errors.iter().all(|v| v.abs() <= 2), "{speed}");
        assert!(errors.windows(2).all(|p| (p[1] - p[0]).abs() <= 4));
    }
}
#[test]
fn invalid_metadata_cannot_pass_validation_or_wrap_to_another_key() {
    for metadata in [
        r#""pitchLevel":12"#,
        r#""pitchLevel":-1"#,
        r#""pitchLevel":4294967297"#,
        r#""bitsPerPage":0"#,
        r#""bitsPerPage":2147483648"#,
        r#""pitchLevel":1.25"#,
        r#""isEncrypted":1"#,
    ] {
        let text = format!(
            r#"[{{"songNotes":[{{"time":0,"key":"1Key0"}}]}},{{{metadata},"songNotes":[{{"time":1,"key":"1Key0"}}]}}]"#
        );
        assert!(verify(text.as_bytes()).is_err(), "{metadata}");
        assert!(m2sky_core::decode(text.as_bytes()).is_err(), "{metadata}");
    }
}

#[test]
fn fitted_clock_preserves_empty_columns_when_drawing_txt() {
    let ticks: Vec<_> = (0..=1152)
        .filter(|i| i % 5 == 0 || i % 5 == 1 || i % 5 == 2)
        .map(|i| i * 480)
        .collect();
    let bytes = input(&ticks, 145631);
    let (s, r) = convert(
        &bytes,
        &Options {
            low_drift: true,
            ..Default::default()
        },
        "",
    )
    .unwrap();
    assert!(r.rhythm.beats.is_empty());
    let times: Vec<_> = s.notes.iter().map(|n| n.0).collect();
    let grid = m2sky_core::layout::axis(&times, s.bpm, false, None, None).unwrap();
    assert_eq!(
        grid.positions,
        ticks.iter().map(|t| (t / 480) as usize).collect::<Vec<_>>()
    );
}
#[test]
fn auto_duration_stops_at_next_strike_in_the_same_layer_only() {
    use midi::{NoteLength, to_midi_with_length};
    let s = Song {
        name: String::new(),
        author: String::new(),
        bpm: 12000.,
        pitch_level: 0,
        notes: vec![(35, 0, 1), (0, 0, 1), (25, 0, 2), (35, 1, 1)],
    };
    let bytes = to_midi_with_length(&s, 60, 480, NoteLength::Auto).unwrap();
    let m = midi::read(&bytes).unwrap();
    let times: Vec<_> = m
        .notes
        .iter()
        .map(|n| (n.start / 96, n.dur / 96, n.ch))
        .collect();
    assert_eq!(
        times,
        [(0, 35, 0), (25, 100, 1), (35, 100, 0), (35, 100, 0)]
    );
    let s = Song {
        bpm: 120.,
        notes: vec![(0, 0, 1), (1, 0, 1)],
        ..s
    };
    assert!(to_midi_with_length(&s, 60, 1, NoteLength::Auto).is_err());
}

#[test]
fn automatic_duration_rounds_the_floor_up_to_one_tick() {
    use midi::{NoteLength, to_midi_with_length};
    for bpm in [210., 340., 412., 2400., 12000.] {
        for ppq in [96, 480, 960] {
            let song = Song {
                name: String::new(),
                author: String::new(),
                bpm,
                pitch_level: 0,
                notes: vec![(0, 0, 1)],
            };
            let data = to_midi_with_length(&song, 60, ppq, NoteLength::Auto).unwrap();
            let m = midi::read(&data).unwrap();
            let us = m.tempos[0].1;
            let elapsed = m.notes[0].dur * us;
            assert!(elapsed >= 100_000 * m.ppq && elapsed < 100_000 * m.ppq + us);
        }
    }
}
