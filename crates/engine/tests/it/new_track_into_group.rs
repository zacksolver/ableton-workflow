use serde_json::json;
use soundcraft_engine::Engine;
use soundcraft_model::{Route, TrackId};

fn new(engine: &mut Engine, params: serde_json::Value) -> TrackId {
    TrackId(engine.execute("track.new", &params).unwrap()["tracks"][0].as_u64().unwrap())
}

fn order(engine: &Engine) -> Vec<TrackId> {
    engine.session().tracks.iter().map(|t| t.id).collect()
}

/// A track added below a grouped track lands right under it, inside the same group, routed to the
/// group's bus; one added below the group track itself goes in after the group's last track.
#[test]
fn a_track_added_below_a_grouped_track_joins_its_group() {
    let mut engine = Engine::default();
    let a = new(&mut engine, json!({"name": "A"}));
    let b = new(&mut engine, json!({"name": "B"}));
    let outside = new(&mut engine, json!({"name": "Outside"}));
    let group = TrackId(engine.execute("track.move_to_new_folder", &json!({"tracks": [a.0, b.0]})).unwrap()["folder"].as_u64().unwrap());
    let bus = engine.session().track(group).unwrap().mixer.input.clone();
    assert!(matches!(bus, Route::Bus(_)));

    let c = new(&mut engine, json!({"name": "C", "after": a.0}));
    assert_eq!(order(&engine), [group, a, c, b, outside]);
    let added = engine.session().track(c).unwrap();
    assert_eq!((added.folder, &added.mixer.output), (Some(group), &bus));

    let d = new(&mut engine, json!({"name": "D", "after": group.0}));
    assert_eq!(order(&engine), [group, a, c, b, d, outside]);
    assert_eq!(engine.session().track(d).unwrap().folder, Some(group));

    let e = new(&mut engine, json!({"name": "E", "after": outside.0}));
    assert_eq!(engine.session().track(e).unwrap().folder, None);
    assert_eq!(engine.session().track(e).unwrap().mixer.output, Route::Main);

    assert!(engine.undo());
    assert!(engine.session().track(e).is_none());
}
