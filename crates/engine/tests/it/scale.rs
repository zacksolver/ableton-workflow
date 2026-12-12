use serde_json::json;
use soundcraft_engine::{Engine, session_scale};

fn midi_clip(e: &mut Engine) -> u64 {
    let r = e.execute("track.new", &json!({"kind": "midi", "name": "Keys"})).unwrap();
    let track = r["tracks"][0].as_u64().unwrap();
    e.execute("midi.new_clip", &json!({"track": track, "start": 0, "length": 96_000})).unwrap()["clip"].as_u64().unwrap()
}

/// The scale is reachable headless, survives a session save, and snapping pulls only outside notes in.
#[test]
fn a_scale_set_headless_is_saved_and_snaps_outside_notes_into_it() {
    let mut e = Engine::default();
    let clip = midi_clip(&mut e);
    for pitch in [64, 65, 67] {
        e.execute("midi.note_add", &json!({"clip": clip, "pitch": pitch, "start_ticks": 0})).unwrap();
    }
    assert!(e.execute("midi.snap_to_scale", &json!({"clip": clip})).is_err(), "no scale yet");
    let r = e.execute("midi.scale", &json!({"root": "E", "kind": "natural minor"})).unwrap();
    assert_eq!(r["name"], "E Minor");

    let saved: soundcraft_model::Session = serde_json::from_value(serde_json::to_value(e.session()).unwrap()).unwrap();
    assert_eq!(session_scale(&saved), session_scale(e.session()));

    let r = e.execute("midi.snap_to_scale", &json!({"clip": clip})).unwrap();
    assert_eq!(r["moved"], 1);
    let notes = e.execute("midi.notes", &json!({"clip": clip})).unwrap();
    let pitches: Vec<u64> = notes["notes"].as_array().unwrap().iter().map(|n| n["pitch"].as_u64().unwrap()).collect();
    assert!(pitches.iter().all(|p| *p != 65), "F left E minor: {pitches:?}");

    e.execute("midi.scale", &json!({"kind": "phrygian_dominant"})).unwrap();
    assert_eq!(e.execute("midi.scale", &json!({})).unwrap()["name"], "E Phrygian Dominant", "a kind alone keeps the root");
    e.execute("midi.scale_off", &json!({})).unwrap();
    assert_eq!(session_scale(e.session()), None);
    assert!(e.execute("midi.scale", &json!({"root": "H"})).is_err());
}

/// Switching the feel keeps the note value: an eighth-note triplet grid is finer than straight eighths.
#[test]
fn grid_feel_switches_triplet_and_keeps_the_note_value() {
    let mut e = Engine::default();
    e.execute("view.grid", &json!({"value": "1/8"})).unwrap();
    let step = |e: &Engine| {
        let s = e.session();
        s.edit.grid.step_samples(0, s.sample_rate, &s.tempo, s.frame_rate)
    };
    let straight = step(&e);
    e.execute("view.grid_feel", &json!({"feel": "triplet"})).unwrap();
    assert!(step(&e) < straight);
    assert_eq!(e.execute("view.grid_feel", &json!({})).unwrap()["feel"], "triplet");
    e.execute("view.grid_feel", &json!({"feel": "straight"})).unwrap();
    assert_eq!(step(&e), straight);
}
