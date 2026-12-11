use serde_json::json;
use soundcraft_engine::Engine;
use soundcraft_model::TrackId;

/// A guitar on an interface's instrument jack (input 2): the new track records that device
/// channel, is armed and is monitored, so the player hears it and the next take captures it.
#[test]
fn a_track_from_input_two_records_and_monitors_that_channel() {
    let mut engine = Engine::default();
    let r = engine.execute("track.new_from_input", &json!({"input": "In 2"})).unwrap();
    let t = TrackId(r["tracks"][0].as_u64().unwrap());
    let track = engine.session().track(t).unwrap();
    assert!(track.mixer.record_arm && track.mixer.input_monitor);
    assert_eq!(engine.session().edit.selected_tracks, [t]);
    let dir = std::env::temp_dir().join(format!("soundcraft-from-input-{}", std::process::id()));
    let plan = soundcraft_engine::io::plan_takes(&engine, &dir, 2);
    assert_eq!(plan.iter().map(|(id, inputs, _)| (*id, inputs.clone())).collect::<Vec<_>>(), [(t, vec![1])]);
}

#[test]
fn an_input_that_is_not_a_hardware_input_is_refused() {
    let mut engine = Engine::default();
    for bad in ["Verb", "In 0", "In 2-1", "In 1-6"] {
        assert!(engine.execute("track.new_from_input", &json!({"input": bad})).is_err(), "{bad}");
    }
    assert!(engine.session().tracks.is_empty(), "nothing is made for a refused input");
}

/// A stereo track set to a single input records that input on both sides, not the next input
/// (the mic) on the right.
#[test]
fn a_stereo_track_on_one_input_records_it_on_both_sides() {
    let mut engine = Engine::default();
    let t = engine.execute("track.new", &json!({"format": "stereo"})).unwrap()["tracks"][0].as_u64().unwrap();
    engine.execute("track.input", &json!({"tracks": [t], "input": "In 2"})).unwrap();
    engine.execute("mix.record_arm", &json!({"tracks": [t], "value": true})).unwrap();
    let dir = std::env::temp_dir().join(format!("soundcraft-one-input-{}", std::process::id()));
    let plan = soundcraft_engine::io::plan_takes(&engine, &dir, 2);
    assert_eq!(plan[0].1, [1, 1]);
}

/// With a default input set (a guitar always on input 2), every new audio track takes it, and
/// New Track from Audio Input needs no input named; clearing it goes back to input 1.
#[test]
fn new_audio_tracks_take_the_default_input() {
    let mut engine = Engine::default();
    engine.execute("track.default_input", &json!({"input": "In 2"})).unwrap();
    let input_of =
        |engine: &Engine, r: serde_json::Value| engine.session().track(TrackId(r["tracks"][0].as_u64().unwrap())).unwrap().mixer.input.clone();
    let stereo = engine.execute("track.new", &json!({"format": "stereo"})).unwrap();
    assert_eq!(input_of(&engine, stereo), soundcraft_model::Route::Hardware("In 2".into()));
    let quick = engine.execute("track.new_from_input", &json!({})).unwrap();
    assert_eq!(input_of(&engine, quick), soundcraft_model::Route::Hardware("In 2".into()));
    assert!(engine.execute("track.default_input", &json!({"input": "Verb"})).is_err());
    engine.execute("track.default_input", &json!({"input": null})).unwrap();
    let mono = engine.execute("track.new", &json!({})).unwrap();
    assert_eq!(input_of(&engine, mono), soundcraft_model::Route::Hardware("In 1".into()));
}
