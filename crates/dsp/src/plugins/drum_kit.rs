//! Drum Kit: sixteen pads, each a one-shot sample on its own MIDI note (36–51, the General MIDI
//! drum range most pad controllers send by default), with its own level, pan, tuning and choke
//! group. A pad in a choke group silences the other pads of that group when it starts, so a closed
//! hi-hat cuts an open one.
//!
//! The host hands each pad its audio with [`Plugin::set_pad_sample`]; which session source each pad
//! plays, and its name, are kept in the insert's state (`soundcraft_model::kit::KitLayout`).

use std::sync::Arc;

use super::sampler::hermite;
use super::synth::{Event, EventKind, EventQueue, MAX_EVENTS};
use crate::params::{Params, choice, lin, param_plumbing};
use crate::util::{Smoother, frames_in, sane_channels, sane_sr};
use crate::{Category, ParamInfo, Plugin, PluginInfo, SampleSource, Unit, db_to_gain};

/// Pads in a kit.
pub const PADS: usize = 16;
/// The note of the first pad; pad `i` plays on `FIRST_NOTE + i`.
pub const FIRST_NOTE: u8 = 36;
/// Params per pad, in this order: level, pan, tune, choke group.
const PER_PAD: usize = 4;
const LEVEL: usize = PADS * PER_PAD;
const VEL_SENS: usize = LEVEL + 1;

const CHOKE_GROUPS: &[&str] = &["Off", "1", "2", "3", "4"];

static KIT_PARAMS: [ParamInfo; PADS * PER_PAD + 2] = [
    lin("pad1_level", "Pad 1 Level", -48.0, 12.0, 0.0, Unit::Db),
    lin("pad1_pan", "Pad 1 Pan", -100.0, 100.0, 0.0, Unit::Percent),
    lin("pad1_tune", "Pad 1 Tune", -24.0, 24.0, 0.0, Unit::Semitones),
    choice("pad1_choke", "Pad 1 Choke Group", CHOKE_GROUPS, 0),
    lin("pad2_level", "Pad 2 Level", -48.0, 12.0, 0.0, Unit::Db),
    lin("pad2_pan", "Pad 2 Pan", -100.0, 100.0, 0.0, Unit::Percent),
    lin("pad2_tune", "Pad 2 Tune", -24.0, 24.0, 0.0, Unit::Semitones),
    choice("pad2_choke", "Pad 2 Choke Group", CHOKE_GROUPS, 0),
    lin("pad3_level", "Pad 3 Level", -48.0, 12.0, 0.0, Unit::Db),
    lin("pad3_pan", "Pad 3 Pan", -100.0, 100.0, 0.0, Unit::Percent),
    lin("pad3_tune", "Pad 3 Tune", -24.0, 24.0, 0.0, Unit::Semitones),
    choice("pad3_choke", "Pad 3 Choke Group", CHOKE_GROUPS, 0),
    lin("pad4_level", "Pad 4 Level", -48.0, 12.0, 0.0, Unit::Db),
    lin("pad4_pan", "Pad 4 Pan", -100.0, 100.0, 0.0, Unit::Percent),
    lin("pad4_tune", "Pad 4 Tune", -24.0, 24.0, 0.0, Unit::Semitones),
    choice("pad4_choke", "Pad 4 Choke Group", CHOKE_GROUPS, 0),
    lin("pad5_level", "Pad 5 Level", -48.0, 12.0, 0.0, Unit::Db),
    lin("pad5_pan", "Pad 5 Pan", -100.0, 100.0, 0.0, Unit::Percent),
    lin("pad5_tune", "Pad 5 Tune", -24.0, 24.0, 0.0, Unit::Semitones),
    choice("pad5_choke", "Pad 5 Choke Group", CHOKE_GROUPS, 0),
    lin("pad6_level", "Pad 6 Level", -48.0, 12.0, 0.0, Unit::Db),
    lin("pad6_pan", "Pad 6 Pan", -100.0, 100.0, 0.0, Unit::Percent),
    lin("pad6_tune", "Pad 6 Tune", -24.0, 24.0, 0.0, Unit::Semitones),
    choice("pad6_choke", "Pad 6 Choke Group", CHOKE_GROUPS, 0),
    lin("pad7_level", "Pad 7 Level", -48.0, 12.0, 0.0, Unit::Db),
    lin("pad7_pan", "Pad 7 Pan", -100.0, 100.0, 0.0, Unit::Percent),
    lin("pad7_tune", "Pad 7 Tune", -24.0, 24.0, 0.0, Unit::Semitones),
    choice("pad7_choke", "Pad 7 Choke Group", CHOKE_GROUPS, 0),
    lin("pad8_level", "Pad 8 Level", -48.0, 12.0, 0.0, Unit::Db),
    lin("pad8_pan", "Pad 8 Pan", -100.0, 100.0, 0.0, Unit::Percent),
    lin("pad8_tune", "Pad 8 Tune", -24.0, 24.0, 0.0, Unit::Semitones),
    choice("pad8_choke", "Pad 8 Choke Group", CHOKE_GROUPS, 0),
    lin("pad9_level", "Pad 9 Level", -48.0, 12.0, 0.0, Unit::Db),
    lin("pad9_pan", "Pad 9 Pan", -100.0, 100.0, 0.0, Unit::Percent),
    lin("pad9_tune", "Pad 9 Tune", -24.0, 24.0, 0.0, Unit::Semitones),
    choice("pad9_choke", "Pad 9 Choke Group", CHOKE_GROUPS, 0),
    lin("pad10_level", "Pad 10 Level", -48.0, 12.0, 0.0, Unit::Db),
    lin("pad10_pan", "Pad 10 Pan", -100.0, 100.0, 0.0, Unit::Percent),
    lin("pad10_tune", "Pad 10 Tune", -24.0, 24.0, 0.0, Unit::Semitones),
    choice("pad10_choke", "Pad 10 Choke Group", CHOKE_GROUPS, 0),
    lin("pad11_level", "Pad 11 Level", -48.0, 12.0, 0.0, Unit::Db),
    lin("pad11_pan", "Pad 11 Pan", -100.0, 100.0, 0.0, Unit::Percent),
    lin("pad11_tune", "Pad 11 Tune", -24.0, 24.0, 0.0, Unit::Semitones),
    choice("pad11_choke", "Pad 11 Choke Group", CHOKE_GROUPS, 0),
    lin("pad12_level", "Pad 12 Level", -48.0, 12.0, 0.0, Unit::Db),
    lin("pad12_pan", "Pad 12 Pan", -100.0, 100.0, 0.0, Unit::Percent),
    lin("pad12_tune", "Pad 12 Tune", -24.0, 24.0, 0.0, Unit::Semitones),
    choice("pad12_choke", "Pad 12 Choke Group", CHOKE_GROUPS, 0),
    lin("pad13_level", "Pad 13 Level", -48.0, 12.0, 0.0, Unit::Db),
    lin("pad13_pan", "Pad 13 Pan", -100.0, 100.0, 0.0, Unit::Percent),
    lin("pad13_tune", "Pad 13 Tune", -24.0, 24.0, 0.0, Unit::Semitones),
    choice("pad13_choke", "Pad 13 Choke Group", CHOKE_GROUPS, 0),
    lin("pad14_level", "Pad 14 Level", -48.0, 12.0, 0.0, Unit::Db),
    lin("pad14_pan", "Pad 14 Pan", -100.0, 100.0, 0.0, Unit::Percent),
    lin("pad14_tune", "Pad 14 Tune", -24.0, 24.0, 0.0, Unit::Semitones),
    choice("pad14_choke", "Pad 14 Choke Group", CHOKE_GROUPS, 0),
    lin("pad15_level", "Pad 15 Level", -48.0, 12.0, 0.0, Unit::Db),
    lin("pad15_pan", "Pad 15 Pan", -100.0, 100.0, 0.0, Unit::Percent),
    lin("pad15_tune", "Pad 15 Tune", -24.0, 24.0, 0.0, Unit::Semitones),
    choice("pad15_choke", "Pad 15 Choke Group", CHOKE_GROUPS, 0),
    lin("pad16_level", "Pad 16 Level", -48.0, 12.0, 0.0, Unit::Db),
    lin("pad16_pan", "Pad 16 Pan", -100.0, 100.0, 0.0, Unit::Percent),
    lin("pad16_tune", "Pad 16 Tune", -24.0, 24.0, 0.0, Unit::Semitones),
    choice("pad16_choke", "Pad 16 Choke Group", CHOKE_GROUPS, 0),
    lin("level", "Level", -48.0, 12.0, 0.0, Unit::Db),
    lin("velocity", "Velocity Sens", 0.0, 100.0, 70.0, Unit::Percent),
];

pub static KIT_INFO: PluginInfo = PluginInfo {
    id: "drum_kit",
    name: "Drum Kit",
    short_name: "Drum Kit",
    category: Category::Instrument,
    params: &KIT_PARAMS,
    is_instrument: true,
    audiosuite: false,
};

const VOICES: usize = 32;
/// Fastest playback step in sample frames per output frame (keeps hostile tuning bounded).
const MAX_STEP: f64 = 256.0;
/// How long a choked voice takes to fade out.
const CHOKE_MS: f32 = 4.0;

/// The pad a MIDI note plays, if any.
pub fn pad_for_note(note: u8) -> Option<usize> {
    let pad = usize::from(note.checked_sub(FIRST_NOTE)?);
    (pad < PADS).then_some(pad)
}

#[derive(Debug, Clone, Copy)]
struct Voice {
    pad: usize,
    active: bool,
    /// Read position in sample frames.
    pos: f64,
    step: f64,
    gain: [f32; 2],
    /// 1 while playing; ramps to 0 once choked.
    fade: f32,
    fading: bool,
}

impl Voice {
    const fn new() -> Self {
        Self { pad: 0, active: false, pos: 0.0, step: 1.0, gain: [0.0; 2], fade: 1.0, fading: false }
    }
}

/// One pad's settings, derived from the parameters.
#[derive(Debug, Clone, Copy)]
struct PadSettings {
    gain: [f32; 2],
    semis: f64,
    choke: usize,
}

/// One pad's audio.
#[derive(Default)]
struct PadAudio {
    sample: Option<Arc<dyn SampleSource>>,
    len: usize,
    rate: f32,
}

/// Plays sixteen one-shot samples from MIDI notes.
pub struct DrumKit {
    p: Params,
    pads: [PadSettings; PADS],
    audio: [PadAudio; PADS],
    sens: f32,
    sr: f32,
    ch: usize,
    voices: [Voice; VOICES],
    events: EventQueue,
    level: Smoother,
    fade_step: f32,
}

impl Default for DrumKit {
    fn default() -> Self {
        Self::new()
    }
}

/// Constant-power gains for a pan of -1 (left) to 1 (right).
fn pan_gains(pan: f32) -> [f32; 2] {
    let a = (pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
    [a.cos() * std::f32::consts::SQRT_2, a.sin() * std::f32::consts::SQRT_2]
}

impl DrumKit {
    pub fn new() -> Self {
        let mut k = Self {
            p: Params::new(&KIT_PARAMS),
            pads: [PadSettings { gain: [1.0; 2], semis: 0.0, choke: 0 }; PADS],
            audio: std::array::from_fn(|_| PadAudio::default()),
            sens: 0.7,
            sr: 48_000.0,
            ch: 0,
            voices: [Voice::new(); VOICES],
            events: EventQueue::new(),
            level: Smoother::new(1.0),
            fade_step: 1.0,
        };
        k.update();
        k
    }

    fn update(&mut self) {
        for (i, pad) in self.pads.iter_mut().enumerate() {
            let v = |j: usize| self.p.v(i * PER_PAD + j);
            let level = db_to_gain(v(0));
            let [l, r] = pan_gains(v(1) / 100.0);
            let semis = f64::from(v(2));
            *pad = PadSettings {
                gain: [level * l, level * r],
                semis: if semis.is_finite() { semis } else { 0.0 },
                choke: self.p.choice(i * PER_PAD + 3),
            };
        }
        self.sens = (self.p.v(VEL_SENS) / 100.0).clamp(0.0, 1.0);
        self.level.set(db_to_gain(self.p.v(LEVEL)));
        self.fade_step = 1.0 / (CHOKE_MS * 0.001 * self.sr).max(1.0);
    }

    fn start(&mut self, note: u8, vel: u8) {
        let Some(pad) = pad_for_note(note) else { return };
        if vel == 0 {
            return;
        }
        let (Some(set), Some(audio)) = (self.pads.get(pad).copied(), self.audio.get(pad)) else { return };
        if audio.len == 0 {
            return;
        }
        let step = f64::from(audio.rate) / f64::from(self.sr) * 2f64.powf(set.semis / 12.0);
        if !step.is_finite() || step <= 0.0 {
            return;
        }
        if set.choke > 0 {
            let pads = self.pads;
            for v in self.voices.iter_mut().filter(|v| v.active && v.pad != pad && pads.get(v.pad).is_some_and(|p| p.choke == set.choke)) {
                v.fading = true;
            }
        }
        // A free voice, else the quietest-sounding one (the furthest through a choke fade, or the oldest).
        let idx = self.voices.iter().position(|v| !v.active).or_else(|| {
            self.voices
                .iter()
                .enumerate()
                .max_by(|(_, a), (_, b)| (a.fading, a.pos).partial_cmp(&(b.fading, b.pos)).unwrap_or(std::cmp::Ordering::Equal))
                .map(|(i, _)| i)
        });
        let g = (1.0 - self.sens) + self.sens * f32::from(vel.min(127)) / 127.0;
        if let Some(v) = idx.and_then(|i| self.voices.get_mut(i)) {
            *v = Voice { pad, active: true, pos: 0.0, step: step.min(MAX_STEP), gain: [set.gain[0] * g, set.gain[1] * g], fade: 1.0, fading: false };
        }
    }

    fn apply(&mut self, kind: EventKind) {
        match kind {
            EventKind::On(n, v) => self.start(n, v),
            EventKind::AllOff => {
                for v in &mut self.voices {
                    v.fading = v.active;
                }
            }
            // One-shots play to their end: a note-off does not stop them.
            EventKind::Off(_) | EventKind::Sustain(_) | EventKind::Bend(_) | EventKind::ResetControllers => {}
        }
    }

    #[inline]
    fn render_frame(&mut self, io: &mut [Vec<f32>], ch: usize, n: usize, level: f32) {
        for v in &mut self.voices {
            if !v.active {
                continue;
            }
            let Some(audio) = self.audio.get(v.pad) else {
                v.active = false;
                continue;
            };
            let Some(sample) = audio.sample.as_deref() else {
                v.active = false;
                continue;
            };
            let nch = sample.num_channels();
            for (c, b) in io.iter_mut().take(ch).enumerate() {
                let src = if nch == 1 { 0 } else { c.min(nch.saturating_sub(1)) };
                let pan = v.gain.get(c.min(1)).copied().unwrap_or(0.0);
                if let (Some(x), Some(data)) = (b.get_mut(n), sample.channel(src)) {
                    *x += hermite(data, v.pos) * pan * v.fade * level;
                }
            }
            v.pos += v.step;
            if v.fading {
                v.fade -= self.fade_step;
            }
            if v.pos >= audio.len as f64 || !v.pos.is_finite() || v.fade <= 0.0 {
                *v = Voice::new();
            }
        }
    }
}

impl Plugin for DrumKit {
    param_plumbing!(KIT_INFO);

    fn prepare(&mut self, sample_rate: f32, _max_block: usize, channels: usize) {
        self.sr = sane_sr(sample_rate);
        self.ch = sane_channels(channels);
        self.level.set_time(20.0, self.sr);
        self.update();
        self.reset();
    }

    fn reset(&mut self) {
        self.voices = [Voice::new(); VOICES];
        self.events.clear();
        self.level.snap();
    }

    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let ch = self.ch.min(io.len());
        let frames = frames_in(io, frames, ch);
        for b in io.iter_mut().take(ch) {
            b.iter_mut().take(frames).for_each(|x| *x = 0.0);
        }
        let mut evs = [Event { offset: 0, kind: EventKind::AllOff }; MAX_EVENTS];
        let count = {
            let sorted = self.events.sorted();
            for (d, s) in evs.iter_mut().zip(sorted) {
                *d = *s;
            }
            sorted.len().min(MAX_EVENTS)
        };
        self.events.clear();
        let mut next = 0;
        for n in 0..frames {
            while let Some(e) = evs.get(next).filter(|_| next < count) {
                if e.offset > n && n + 1 < frames {
                    break;
                }
                let kind = e.kind;
                self.apply(kind);
                next += 1;
            }
            let level = self.level.next();
            self.render_frame(io, ch, n, level);
        }
        for e in evs.iter().take(count).skip(next) {
            self.apply(e.kind);
        }
    }

    fn tail_samples(&self) -> usize {
        // The longest pad plays on after its note.
        let longest = self.audio.iter().map(|a| if a.rate > 0.0 { a.len as f32 * self.sr / a.rate } else { 0.0 }).fold(0.0f32, f32::max);
        if longest.is_finite() { longest.min(1.0e9) as usize } else { 0 }
    }

    fn note_on(&mut self, offset: usize, note: u8, velocity: u8) {
        self.events.push(offset, EventKind::On(note, velocity));
    }

    fn note_off(&mut self, offset: usize, note: u8) {
        self.events.push(offset, EventKind::Off(note));
    }

    fn all_notes_off(&mut self) {
        self.events.push(0, EventKind::AllOff);
    }

    fn set_pad_sample(&mut self, pad: usize, sample: Option<Arc<dyn SampleSource>>) -> bool {
        let Some(slot) = self.audio.get_mut(pad) else { return false };
        for v in self.voices.iter_mut().filter(|v| v.pad == pad) {
            *v = Voice::new();
        }
        let len = sample.as_deref().map_or(0, |s| if s.num_channels() == 0 { 0 } else { s.frames() });
        let rate = sample.as_deref().map_or(self.sr, |s| s.sample_rate());
        // An unusable rate plays at the host rate rather than not at all.
        let rate = if rate.is_finite() && rate > 0.0 { rate.min(1_536_000.0) } else { self.sr };
        *slot = PadAudio { sample, len, rate };
        true
    }
}

#[cfg(test)]
mod tests;
