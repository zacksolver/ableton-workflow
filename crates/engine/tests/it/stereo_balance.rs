use serde_json::json;
use soundcraft_engine::{Engine, balance_of, balance_pans};

fn pad(e: &Engine) -> Vec<f32> {
    e.session().tracks.iter().find(|t| t.name == "Pad").unwrap().mixer.pan.clone()
}

/// One value moves both panners of a stereo track: centre is full width, each side narrows the
/// image towards it, and the knob reads back the value it was set to.
#[test]
fn one_balance_value_moves_both_stereo_panners() {
    let mut e = Engine::default();
    e.execute("track.new", &json!({"name": "Pad", "format": "stereo"})).unwrap();
    let full = pad(&e);
    e.execute("mix.pan", &json!({"tracks": ["Pad"], "pan": 0.5})).unwrap();
    let right = pad(&e);
    assert!(right[0] > full[0] && right[1] == full[1], "{right:?}");
    e.execute("mix.pan", &json!({"tracks": ["Pad"], "pan": -1.0})).unwrap();
    let left = pad(&e);
    assert!(left[0] == left[1] && left[0] < 0.0, "hard left puts both channels on the left: {left:?}");
    e.execute("mix.pan", &json!({"tracks": ["Pad"], "pan": 0.0})).unwrap();
    assert_eq!(pad(&e), full);
    // `index` still sets one channel alone.
    e.execute("mix.pan", &json!({"tracks": ["Pad"], "pan": 0.0, "index": 1})).unwrap();
    assert_eq!(pad(&e)[0], full[0]);

    for v in [-1.0, -0.6, -0.1, 0.0, 0.3, 1.0] {
        assert!((balance_of(&balance_pans(v)) - v).abs() < 1e-5, "round trip of {v}");
    }
    assert_eq!(balance_of(&[0.25]), 0.25, "a mono panner is its own balance");
}
