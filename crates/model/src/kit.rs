//! The Drum Kit's pad layout: which session source each of its pads plays and the name it shows,
//! kept in the instrument insert's state. The pool and session save read it through
//! [`insert_sources`], so pad audio is kept and saved like the Sampler's sample.

use crate::{Insert, SourceId};

/// Pads in a kit (the `drum_kit` plugin's pad count).
pub const PADS: usize = 16;
/// The plugin id whose insert state holds a [`KitLayout`].
pub const KIT_PLUGIN: &str = "drum_kit";

/// One pad's entry in a kit's layout: the session source it plays and the name it shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KitPad {
    pub source: u64,
    pub name: String,
}

/// Which session source each pad of a kit plays, kept in the insert's state. Text, one line per
/// loaded pad: `pad<TAB>source<TAB>name`, after a `drum-kit 1` header.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KitLayout {
    pub pads: [Option<KitPad>; PADS],
}

const HEADER: &str = "drum-kit 1";

impl KitLayout {
    /// The layout in a state blob; empty for anything that is not one (hostile input is ignored line by line).
    pub fn decode(data: &[u8]) -> KitLayout {
        let mut out = KitLayout::default();
        let Ok(text) = std::str::from_utf8(data) else { return out };
        let mut lines = text.lines();
        if lines.next() != Some(HEADER) {
            return out;
        }
        for line in lines {
            let mut f = line.splitn(3, '\t');
            let (Some(pad), Some(source), Some(name)) = (f.next(), f.next(), f.next()) else { continue };
            let (Ok(pad), Ok(source)) = (pad.parse::<usize>(), source.parse::<u64>()) else { continue };
            if let Some(slot) = out.pads.get_mut(pad) {
                *slot = Some(KitPad { source, name: name.chars().take(256).collect() });
            }
        }
        out
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut s = String::from(HEADER);
        for (i, p) in self.pads.iter().enumerate() {
            if let Some(p) = p {
                let name: String = p.name.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
                s.push_str(&format!("\n{i}\t{}\t{name}", p.source));
            }
        }
        s.into_bytes()
    }

    /// The sources the kit plays, pad order.
    pub fn sources(&self) -> impl Iterator<Item = u64> + '_ {
        self.pads.iter().flatten().map(|p| p.source)
    }
}

/// The kit layout of an instrument insert; empty unless it is a Drum Kit.
pub fn layout_of(ins: Option<&Insert>) -> KitLayout {
    ins.filter(|i| i.plugin == KIT_PLUGIN).and_then(Insert::state_bytes).map(|b| KitLayout::decode(&b)).unwrap_or_default()
}

/// Every session source an instrument insert plays: the Sampler's sample and a Drum Kit's pads.
pub fn insert_sources(ins: &Insert) -> Vec<SourceId> {
    ins.sample.into_iter().chain(layout_of(Some(ins)).sources().map(SourceId)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_layout_round_trips_and_ignores_garbage() {
        let mut l = KitLayout::default();
        l.pads[0] = Some(KitPad { source: 7, name: "Kick\tone\n".into() });
        l.pads[15] = Some(KitPad { source: 9, name: "Ride".into() });
        let back = KitLayout::decode(&l.encode());
        assert_eq!(back.pads[15], l.pads[15]);
        assert_eq!(back.pads[0].as_ref().map(|p| p.source), Some(7));
        assert!(back.pads[0].as_ref().is_some_and(|p| !p.name.contains(['\t', '\n'])));
        assert_eq!(back.sources().collect::<Vec<_>>(), vec![7, 9]);
        for junk in [&b""[..], b"\xff\xfe", b"drum-kit 1\n99\t1\tx\nx\ty\tz\n3\t-1\tq", b"other\n0\t1\tKick"] {
            assert!(KitLayout::decode(junk).pads.iter().all(Option::is_none), "{junk:?}");
        }
    }
}
