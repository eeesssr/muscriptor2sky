//! Assign roles to whole MIDI tracks before quantization. Never split a
//! single track, or infer the role of a note from its pitch, channel or order.
use crate::midi::Midi;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum Part {
    #[default]
    Unknown,
    Melody,
    Chords,
    Ambiguous,
}

fn label(name: &str) -> Part {
    let lower = name.to_ascii_lowercase();
    let words = || lower.split(|c: char| !c.is_ascii_alphabetic());
    let melody = name.contains("旋律")
        || name.contains("主唱")
        || words().any(|w| matches!(w, "melody" | "lead" | "vocal" | "vocals"));
    let chords = name.contains("和弦")
        || name.contains("和絃")
        || name.contains("伴奏")
        || words().any(|w| {
            matches!(
                w,
                "chord" | "chords" | "accompaniment" | "harmony" | "comping"
            )
        });
    match (melody, chords) {
        (true, false) => Part::Melody,
        (false, true) => Part::Chords,
        (true, true) => Part::Ambiguous,
        _ => Part::Unknown,
    }
}

#[derive(Default)]
struct Onsets {
    last: Option<i64>,
    first_pitch: i32,
    stacked: bool,
    total: usize,
    chords: usize,
}

impl Onsets {
    fn add(&mut self, time: i64, pitch: i32) {
        if self.last != Some(time) {
            self.last = Some(time);
            self.first_pitch = pitch;
            self.stacked = false;
            self.total += 1;
        } else if !self.stacked && self.first_pitch != pitch {
            self.stacked = true;
            self.chords += 1;
        }
    }

    fn pattern(&self) -> Part {
        if self.total >= 2 && self.chords == 0 {
            Part::Melody
        } else if self.chords >= 2 && self.chords * 2 >= self.total {
            Part::Chords
        } else {
            Part::Unknown
        }
    }
}

/// Empty means the original single-layer pipeline. Only sounding,
/// non-percussion tracks participate, even when the conductor has a name.
pub(crate) fn detect(m: &Midi) -> Vec<Part> {
    let mut tracks = BTreeMap::<u16, Onsets>::new();
    for n in &m.notes {
        tracks.entry(n.track).or_default().add(n.start, n.pitch);
    }
    if tracks.len() < 2 {
        return vec![];
    }
    let mut parts = vec![Part::Unknown; *tracks.last_key_value().unwrap().0 as usize + 1];
    for &i in tracks.keys() {
        if let Some(name) = m.track_names.get(i as usize) {
            parts[i as usize] = label(name);
        }
    }
    // Without matching names, require exactly two complementary patterns.
    // An isolated double stop or a conflicting label is insufficient.
    if tracks.len() == 2 && !(parts.contains(&Part::Melody) && parts.contains(&Part::Chords)) {
        for (&i, onsets) in &tracks {
            let role = &mut parts[i as usize];
            let pattern = onsets.pattern();
            if *role != Part::Unknown && *role != pattern {
                return vec![];
            }
            *role = pattern;
        }
    }
    if parts.contains(&Part::Melody) && parts.contains(&Part::Chords) {
        parts
    } else {
        vec![]
    }
}
