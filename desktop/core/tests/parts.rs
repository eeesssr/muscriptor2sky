use m2sky_core::{Options, convert, decode, encode, midi, preview, to_midi};

// Independent Type 1 fixture writer. All parts deliberately use channel 0.
fn tracks(parts: &[(&[u8], &[u8])]) -> Vec<u8> {
    let mut data = b"MThd\0\0\0\x06\0\x01".to_vec();
    data.extend((parts.len() as u16).to_be_bytes());
    data.extend(480u16.to_be_bytes());
    for &(name, events) in parts {
        let mut track = vec![];
        if !name.is_empty() {
            track.extend([0, 255, 3, name.len() as u8]);
            track.extend(name);
        }
        track.extend(events);
        track.extend([0, 255, 47, 0]);
        data.extend(b"MTrk");
        data.extend((track.len() as u32).to_be_bytes());
        data.extend(track);
    }
    data
}

const MELODY: &[u8] = &[
    0, 144, 60, 40, 120, 128, 60, 0, 120, 144, 62, 40, 120, 128, 62, 0,
];
const CHORDS: &[u8] = &[
    0, 144, 67, 120, 0, 144, 71, 120, 60, 128, 67, 0, 0, 128, 71, 0, 60, 144, 65, 110, 0, 144, 69,
    110, 60, 128, 65, 0, 0, 128, 69, 0,
];
const EXPECTED: &[(i64, usize, u8)] = &[
    (0, 0, 1),
    (0, 4, 2),
    (0, 6, 2),
    (125, 3, 2),
    (125, 5, 2),
    (250, 1, 1),
];

#[test]
fn names_take_precedence_over_order_channel_pitch_and_velocity() {
    for (lead, backing) in [
        ("主旋律".as_bytes(), "和弦".as_bytes()),
        (b"01 MELODY".as_slice(), b"Piano - Chords".as_slice()),
        (
            b"\xd0\xfd\xc2\xc9".as_slice(),
            b"\xba\xcd\xcf\xd2".as_slice(),
        ),
    ] {
        let bytes = tracks(&[
            (b"tempo", &[]),
            (backing, CHORDS),
            (lead, MELODY),
            (b"Chords", &[0, 153, 42, 120, 120, 137, 42, 0]),
        ]);
        let opts = Options::default();
        let (song, report) = convert(&bytes, &opts, "test").unwrap();
        assert_eq!(song.notes, EXPECTED);
        assert_eq!((report.melody, report.kept, report.drums), (2, 2, 1));
        let txt = encode(&song, &opts).unwrap();
        assert_eq!(decode(&txt).unwrap()[0], song);
        let limited = Options {
            max_poly: 1,
            ..opts
        };
        assert_eq!(
            convert(&bytes, &limited, "test").unwrap().0.notes,
            vec![(0, 0, 1), (125, 3, 2), (250, 1, 1)]
        );
    }
}

#[test]
fn parts_survive_reverse_and_preserve_channels() {
    let song=decode(br#"[{"bpm":120,"songNotes":[{"time":0,"key":"2Key0"},{"time":0,"key":"1Key8"},{"time":500,"key":"2Key4"}]}]"#).unwrap().remove(0);
    let data = to_midi(&song, 60, 480, 0.25).unwrap();
    let m = midi::read(&data).unwrap();
    assert_eq!(m.track_names, vec!["Melody", "Chords"]);
    assert_eq!(m.notes.iter().map(|n| n.ch).collect::<Vec<_>>(), [1, 0, 1]);
    let out = convert(&data, &Options::default(), "test").unwrap().0;
    assert_eq!(out.notes, song.notes);
    assert!(preview(&out, 1).contains("旋律 2'  和弦 1"));
}

#[test]
fn require_complementary_parts_and_ignore_empty_tracks() {
    let opts = Options::default();
    let unnamed = tracks(&[(b"", MELODY), (b"", CHORDS)]);
    assert_eq!(convert(&unnamed, &opts, "test").unwrap().0.notes, EXPECTED);
    for data in [
        tracks(&[(b"Melody", CHORDS)]),
        tracks(&[(b"Chords", &[]), (b"Melody", CHORDS)]),
        tracks(&[(b"", MELODY), (b"", MELODY)]),
        tracks(&[(b"", MELODY), (b"", &CHORDS[..16])]),
        tracks(&[(b"Melody + Chords", MELODY), (b"", CHORDS)]),
        tracks(&[(b"Chords", MELODY), (b"", CHORDS)]),
        tracks(&[(b"", MELODY), (b"", CHORDS), (b"", MELODY)]),
    ] {
        assert!(
            convert(&data, &opts, "test")
                .unwrap()
                .0
                .notes
                .iter()
                .all(|n| n.2 == 1)
        );
    }
}

#[test]
fn layer_follows_source_even_after_quantization_and_virtual_notes() {
    let data = tracks(&[
        (b"Melody", MELODY),
        (
            b"Chords",
            &[
                10, 144, 60, 127, 0, 144, 66, 120, 60, 128, 60, 0, 0, 128, 66, 0,
            ],
        ),
    ]);
    let opts = Options {
        transpose: "none".into(),
        virtual_notes: true,
        ..Options::default()
    };
    let (song, r) = convert(&data, &opts, "test").unwrap();
    assert_eq!(r.merged, 1);
    assert_eq!(song.notes[0], (0, 0, 1));
    assert!(song.notes.contains(&(0, 2, 2)));
    assert!(song.notes.contains(&(0, 10, 2)));
}

#[test]
fn melody_track_wins_same_key_even_for_its_second_voice() {
    let lead = [
        0, 144, 60, 20, 0, 144, 72, 40, 120, 128, 60, 0, 0, 128, 72, 0,
    ];
    let backing = [
        0, 144, 60, 115, 0, 144, 67, 100, 120, 128, 60, 0, 0, 128, 67, 0,
    ];
    for data in [
        tracks(&[(b"Melody", &lead), (b"Chords", &backing)]),
        tracks(&[(b"Chords", &backing), (b"Melody", &lead)]),
    ] {
        let (s, r) = convert(&data, &Options::default(), "").unwrap();
        assert_eq!(s.notes, [(0, 0, 1), (0, 4, 2), (0, 7, 1)]);
        assert_eq!((r.melody, r.kept, r.merged), (1, 1, 1));
    }
}
