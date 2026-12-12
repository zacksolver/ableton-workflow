//! Musical scales: a root pitch class and a set of intervals, for highlighting and snapping notes.
//!
//! The interval sets are music-theory facts; the list, ids and labels are our own.

/// One scale family: its stable id (saved in sessions), a display label and the semitones above
/// the root, ascending, starting at 0 and inside one octave.
struct Kind {
    id: &'static str,
    label: &'static str,
    intervals: &'static [u8],
}

const KINDS: &[Kind] = &[
    Kind { id: "major", label: "Major", intervals: &[0, 2, 4, 5, 7, 9, 11] },
    Kind { id: "minor", label: "Minor", intervals: &[0, 2, 3, 5, 7, 8, 10] },
    Kind { id: "harmonic_minor", label: "Harmonic Minor", intervals: &[0, 2, 3, 5, 7, 8, 11] },
    Kind { id: "melodic_minor", label: "Melodic Minor", intervals: &[0, 2, 3, 5, 7, 9, 11] },
    Kind { id: "dorian", label: "Dorian", intervals: &[0, 2, 3, 5, 7, 9, 10] },
    Kind { id: "phrygian", label: "Phrygian", intervals: &[0, 1, 3, 5, 7, 8, 10] },
    Kind { id: "lydian", label: "Lydian", intervals: &[0, 2, 4, 6, 7, 9, 11] },
    Kind { id: "mixolydian", label: "Mixolydian", intervals: &[0, 2, 4, 5, 7, 9, 10] },
    Kind { id: "locrian", label: "Locrian", intervals: &[0, 1, 3, 5, 6, 8, 10] },
    Kind { id: "phrygian_dominant", label: "Phrygian Dominant", intervals: &[0, 1, 4, 5, 7, 8, 10] },
    Kind { id: "lydian_dominant", label: "Lydian Dominant", intervals: &[0, 2, 4, 6, 7, 9, 10] },
    Kind { id: "lydian_augmented", label: "Lydian Augmented", intervals: &[0, 2, 4, 6, 8, 9, 11] },
    Kind { id: "mixolydian_b6", label: "Mixolydian ♭6", intervals: &[0, 2, 4, 5, 7, 8, 10] },
    Kind { id: "dorian_b2", label: "Dorian ♭2", intervals: &[0, 1, 3, 5, 7, 9, 10] },
    Kind { id: "dorian_sharp4", label: "Dorian ♯4", intervals: &[0, 2, 3, 6, 7, 9, 10] },
    Kind { id: "locrian_natural2", label: "Locrian ♮2", intervals: &[0, 2, 3, 5, 6, 8, 10] },
    Kind { id: "altered", label: "Altered (Super Locrian)", intervals: &[0, 1, 3, 4, 6, 8, 10] },
    Kind { id: "harmonic_major", label: "Harmonic Major", intervals: &[0, 2, 4, 5, 7, 8, 11] },
    Kind { id: "double_harmonic", label: "Double Harmonic", intervals: &[0, 1, 4, 5, 7, 8, 11] },
    Kind { id: "hungarian_minor", label: "Hungarian Minor", intervals: &[0, 2, 3, 6, 7, 8, 11] },
    Kind { id: "hungarian_major", label: "Hungarian Major", intervals: &[0, 3, 4, 6, 7, 9, 10] },
    Kind { id: "neapolitan_minor", label: "Neapolitan Minor", intervals: &[0, 1, 3, 5, 7, 8, 11] },
    Kind { id: "neapolitan_major", label: "Neapolitan Major", intervals: &[0, 1, 3, 5, 7, 9, 11] },
    Kind { id: "major_locrian", label: "Major Locrian", intervals: &[0, 2, 4, 5, 6, 8, 10] },
    Kind { id: "persian", label: "Persian", intervals: &[0, 1, 4, 5, 6, 8, 11] },
    Kind { id: "enigmatic", label: "Enigmatic", intervals: &[0, 1, 4, 6, 8, 10, 11] },
    Kind { id: "spanish_8", label: "Spanish Eight-Tone", intervals: &[0, 1, 3, 4, 5, 6, 8, 10] },
    Kind { id: "major_pentatonic", label: "Major Pentatonic", intervals: &[0, 2, 4, 7, 9] },
    Kind { id: "minor_pentatonic", label: "Minor Pentatonic", intervals: &[0, 3, 5, 7, 10] },
    Kind { id: "minor_blues", label: "Minor Blues", intervals: &[0, 3, 5, 6, 7, 10] },
    Kind { id: "major_blues", label: "Major Blues", intervals: &[0, 2, 3, 4, 7, 9] },
    Kind { id: "egyptian", label: "Egyptian (Suspended Pentatonic)", intervals: &[0, 2, 5, 7, 10] },
    Kind { id: "hirajoshi", label: "Hirajoshi", intervals: &[0, 2, 3, 7, 8] },
    Kind { id: "in_sen", label: "In-Sen", intervals: &[0, 1, 5, 7, 10] },
    Kind { id: "iwato", label: "Iwato", intervals: &[0, 1, 5, 6, 10] },
    Kind { id: "kumoi", label: "Kumoi", intervals: &[0, 2, 3, 7, 9] },
    Kind { id: "yo", label: "Yo", intervals: &[0, 2, 5, 7, 9] },
    Kind { id: "pelog", label: "Pelog", intervals: &[0, 1, 3, 7, 8] },
    Kind { id: "prometheus", label: "Prometheus", intervals: &[0, 2, 4, 6, 9, 10] },
    Kind { id: "whole_tone", label: "Whole Tone", intervals: &[0, 2, 4, 6, 8, 10] },
    Kind { id: "augmented", label: "Augmented", intervals: &[0, 3, 4, 7, 8, 11] },
    Kind { id: "diminished_half_whole", label: "Diminished (Half-Whole)", intervals: &[0, 1, 3, 4, 6, 7, 9, 10] },
    Kind { id: "diminished_whole_half", label: "Diminished (Whole-Half)", intervals: &[0, 2, 3, 5, 6, 8, 9, 11] },
    Kind { id: "bebop_dominant", label: "Bebop Dominant", intervals: &[0, 2, 4, 5, 7, 9, 10, 11] },
    Kind { id: "bebop_major", label: "Bebop Major", intervals: &[0, 2, 4, 5, 7, 8, 9, 11] },
    Kind { id: "bebop_minor", label: "Bebop Minor", intervals: &[0, 2, 3, 4, 5, 7, 9, 10] },
    Kind { id: "chromatic", label: "Chromatic", intervals: &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11] },
];

/// Other names people use for a scale, accepted by [`ScaleKind::parse`].
const ALIASES: &[(&str, &str)] = &[
    ("ionian", "major"),
    ("natural_minor", "minor"),
    ("aeolian", "minor"),
    ("super_locrian", "altered"),
    ("byzantine", "double_harmonic"),
    ("aeolian_dominant", "mixolydian_b6"),
    ("phrygian_major", "phrygian_dominant"),
    ("blues", "minor_blues"),
    ("pentatonic", "major_pentatonic"),
    ("diminished", "diminished_half_whole"),
];

/// A scale family (major, Dorian, Hirajoshi…), without a root.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ScaleKind(u8);

impl ScaleKind {
    pub const MAJOR: Self = Self(0);
    pub const MINOR: Self = Self(1);

    /// Every scale family, in menu order.
    pub fn all() -> impl Iterator<Item = Self> {
        (0..KINDS.len()).filter_map(|i| u8::try_from(i).ok()).map(Self)
    }

    fn kind(self) -> &'static Kind {
        KINDS.get(usize::from(self.0)).unwrap_or(&KINDS[0])
    }

    /// The stable id saved in sessions and used by commands (`harmonic_minor`).
    pub fn id(self) -> &'static str {
        self.kind().id
    }

    /// The English display label (`Harmonic Minor`).
    pub fn label(self) -> &'static str {
        self.kind().label
    }

    /// Semitones above the root, ascending from 0, inside one octave.
    pub fn intervals(self) -> &'static [u8] {
        self.kind().intervals
    }

    /// A kind from its id, an alias or its label, ignoring case, spaces and hyphens.
    pub fn parse(s: &str) -> Option<Self> {
        let key: String = s
            .trim()
            .chars()
            .map(|c| match c {
                ' ' | '-' => '_',
                '#' => '♯',
                c => c.to_ascii_lowercase(),
            })
            .collect();
        let key = ALIASES.iter().find(|(a, _)| *a == key).map_or(key.as_str(), |(_, id)| id);
        Self::all().find(|k| k.id() == key || k.label().to_lowercase().replace([' ', '-'], "_") == key)
    }
}

/// Root names, spelled as musicians usually write each key (E♭, not D♯).
const ROOTS: [&str; 12] = ["C", "D♭", "D", "E♭", "E", "F", "F♯", "G", "A♭", "A", "B♭", "B"];

/// The display name of a pitch class (0 = C).
pub fn root_name(pitch_class: u8) -> &'static str {
    ROOTS[usize::from(pitch_class % 12)]
}

/// A pitch class from a note name (`E`, `Eb`, `E♭`, `d#`, `F sharp`) or a number 0–11.
pub fn parse_root(s: &str) -> Option<u8> {
    let s = s.trim();
    if let Ok(n) = s.parse::<u8>() {
        return (n < 12).then_some(n);
    }
    let mut chars = s.chars();
    let letter = chars.next()?.to_ascii_uppercase();
    let natural: i32 = match letter {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest = chars.as_str().trim().to_ascii_lowercase();
    let shift = match rest.as_str() {
        "" | "♮" | "natural" => 0,
        "#" | "♯" | "s" | "sharp" | "is" => 1,
        "b" | "♭" | "flat" | "es" | "s_flat" => -1,
        _ => return None,
    };
    u8::try_from((natural + shift).rem_euclid(12)).ok()
}

/// A scale: a root pitch class (0 = C) and a family.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Scale {
    pub root: u8,
    pub kind: ScaleKind,
}

impl Scale {
    pub fn new(root: u8, kind: ScaleKind) -> Self {
        Self { root: root % 12, kind }
    }

    /// The scale degree (0 = the root) of a MIDI pitch, or None when it is outside the scale.
    pub fn degree(&self, pitch: u8) -> Option<usize> {
        let step = (pitch % 12 + 12 - self.root) % 12;
        self.kind.intervals().iter().position(|&i| i == step)
    }

    /// Whether a MIDI pitch is in the scale, in any octave.
    pub fn contains(&self, pitch: u8) -> bool {
        self.degree(pitch).is_some()
    }

    /// Whether a MIDI pitch is the scale's root, in any octave.
    pub fn is_root(&self, pitch: u8) -> bool {
        pitch % 12 == self.root
    }

    /// The nearest pitch in the scale; a tie goes down.
    pub fn snap(&self, pitch: u8) -> u8 {
        (0u8..=6)
            .flat_map(|d| [pitch.checked_sub(d), pitch.checked_add(d).filter(|p| *p <= 127)])
            .flatten()
            .find(|p| self.contains(*p))
            .unwrap_or(pitch)
    }

    /// `E Minor`, `B♭ Phrygian Dominant`.
    pub fn name(&self) -> String {
        format!("{} {}", root_name(self.root), self.kind.label())
    }
}
