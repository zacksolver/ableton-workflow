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
