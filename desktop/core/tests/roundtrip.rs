use m2sky_core::{Options, Song, convert, decode, encode, to_midi};

fn midi(track: &[u8]) -> Vec<u8> {
    let mut bytes = b"MThd\0\0\0\x06\0\0\0\x01\x01\xe0MTrk".to_vec();
    bytes.extend(((track.len() + 4) as u32).to_be_bytes());
    bytes.extend(track);
    bytes.extend([0, 255, 47, 0]);
    bytes
}
#[test]
fn same_pitch_fifo_and_running_status() {
    // PPQ=480, 120 BPM. Repeated C at 0 and 240 ticks followed by two note-offs.
    let data = midi(&[
        0, 144, 60, 100, 129, 112, 60, 90, 129, 112, 60, 0, 129, 112, 60, 0,
    ]);
    let (song, report) = convert(&data, &Options::default(), "overlap").unwrap();
    assert_eq!(song.notes, vec![(0, 0, 1), (250, 0, 1)]);
    assert_eq!(report.src, 2);
}
#[test]
fn changing_tempo_preserves_wall_clock_and_pickup() {
    // Note 1 after a half-beat at 120 BPM. Change to 60 BPM at beat 1.
    // A further half-beat at 60 BPM puts Note 2 at one second.
    let data = midi(&[
        129, 112, 144, 60, 70, 1, 60, 0, 129, 111, 255, 81, 3, 15, 66, 64, 129, 112, 144, 62, 80,
        1, 62, 0,
    ]);
    let (song, r) = convert(&data, &Options::default(), "变速").unwrap();
    assert_eq!(song.notes, vec![(250, 0, 1), (1000, 1, 1)]);
    assert!(r.grid_ok);
    assert_eq!(song.bpm, 80.);
    let fixed = Options {
        bpm: Some(120.),
        ..Default::default()
    };
    assert_eq!(
        convert(&data, &fixed, "fixed").unwrap().0.notes,
        vec![(250, 0, 1), (750, 1, 1)]
    );
}
#[test]
fn encoding_and_octaves() {
    let song = Song {
        name: "花 · 🎼".into(),
        author: "作者".into(),
        notes: vec![(0, 0, 1), (125, 7, 1), (250, 14, 1)],
        bpm: 480.,
        pitch_level: 0,
    };
    for (encoding, prefix) in [
        ("utf-8", &b"[{"[..]),
        ("utf-8-sig", &[239, 187, 191]),
        ("utf-16", &[255, 254]),
    ] {
        let o = Options {
            encoding: encoding.into(),
            ..Default::default()
        };
        let b = encode(&song, &o).unwrap();
        assert!(b.starts_with(prefix));
        assert_eq!(decode(&b).unwrap()[0], song);
    }
    let midi = to_midi(&song, 60, 480, 0.25).unwrap();
    for pitch in [60, 72, 84] {
        assert!(midi.windows(3).any(|w| w == [144, pitch, 100]));
    }
    assert_eq!(
        convert(&midi, &Options::default(), "x").unwrap().0.notes,
        song.notes
    );
}
#[test]
fn reject_unreadable_data() {
    let bad = midi(&[0, 255, 81, 3, 0, 0, 0]);
    assert!(convert(&bad, &Options::default(), "x").is_err());
    assert!(decode(br#"[{"songNotes":[{"time":0,"key":"1Key15"}]}]"#).is_err());
    assert!(decode(br#"[{"isEncrypted":true,"songNotes":[{"time":0,"key":"1Key2"}]}]"#).is_err());
}
