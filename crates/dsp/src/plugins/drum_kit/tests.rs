use super::*;
use crate::SampleBuffer;

const SR: f32 = 48_000.0;

fn kit() -> DrumKit {
    let mut k = DrumKit::new();
    k.prepare(SR, 512, 2);
    k
}

/// A steady (DC) mono sample of `frames` frames, so its level is easy to read.
fn dc(frames: usize) -> Arc<dyn SampleSource> {
    Arc::new(SampleBuffer { sample_rate: SR, channels: vec![vec![0.5; frames]] })
}

fn block(k: &mut DrumKit, frames: usize) -> Vec<Vec<f32>> {
    let mut io = vec![vec![0.0; frames]; 2];
    k.process(&mut io, frames);
    io
}

fn peak(io: &[Vec<f32>]) -> f32 {
    io.iter().flatten().fold(0.0f32, |m, x| m.max(x.abs()))
}

#[test]
fn each_pad_plays_only_on_its_own_note() {
    let mut k = kit();
    assert!(k.set_pad_sample(2, Some(dc(4800))));
    k.note_on(0, FIRST_NOTE, 127);
    assert_eq!(peak(&block(&mut k, 256)), 0.0, "pad 1 is empty");
    k.note_on(0, FIRST_NOTE + 2, 127);
    assert!(peak(&block(&mut k, 256)) > 0.1, "pad 3 sounds");
    // A one-shot keeps playing after its note-off, then stops at the sample's end.
    k.note_off(0, FIRST_NOTE + 2);
    assert!(peak(&block(&mut k, 256)) > 0.1);
    block(&mut k, 4800);
    assert_eq!(peak(&block(&mut k, 256)), 0.0);
    assert!(!k.set_pad_sample(PADS, Some(dc(10))), "no 17th pad");
}

#[test]
fn a_pad_cuts_the_other_pads_of_its_choke_group() {
    let mut k = kit();
    k.set_pad_sample(0, Some(dc(48_000)));
    k.set_pad_sample(1, Some(dc(48_000)));
    k.set_pad_sample(2, Some(dc(48_000)));
    for pad in [0, 1] {
        assert!(k.set_param(&format!("pad{}_choke", pad + 1), 1.0));
    }
    k.note_on(0, FIRST_NOTE, 127);
    k.note_on(0, FIRST_NOTE + 2, 127);
    let both = peak(&block(&mut k, 256));
    k.note_on(0, FIRST_NOTE + 1, 127);
    block(&mut k, 1024);
    // Pad 1 is cut by pad 2 (same group); pad 3 (no group) and pad 2 still play.
    let after = peak(&block(&mut k, 256));
    assert!((after - both).abs() < 0.05, "two voices before and after: {both} vs {after}");
    k.set_pad_sample(1, None);
    let only_pad_3 = peak(&block(&mut k, 256));
    assert!(only_pad_3 < after, "pad 1 no longer sounds");
}
