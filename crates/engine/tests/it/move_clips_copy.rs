use serde_json::json;
use soundcraft_engine::demo::demo_engine;

/// `copy` leaves the clip where it was and puts an equal clip at the destination, in one undo step.
#[test]
fn move_clips_with_copy_keeps_the_original_in_place() {
    let mut engine = demo_engine();
    let track = engine.session().tracks.iter().find(|t| !t.clips().is_empty()).unwrap().id;
    let clip = engine.session().track(track).unwrap().clips()[0].clone();
    let before = engine.session().track(track).unwrap().clips().len();
    engine.execute("edit.move_clips", &json!({"clips": [clip.id.0], "by": clip.length * 64, "copy": true})).unwrap();
    let clips = engine.session().track(track).unwrap().clips().to_vec();
    assert_eq!(clips.len(), before + 1);
    assert!(clips.iter().any(|c| c.start == clip.start && c.length == clip.length && c.id != clip.id), "a copy stays put");
    assert!(clips.iter().any(|c| c.start == clip.start + clip.length * 64 && c.length == clip.length), "one lands at the destination");
    assert!(engine.undo());
    assert_eq!(engine.session().track(track).unwrap().clips().len(), before);
}
