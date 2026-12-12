use serde_json::json;
use soundcraft_engine::Engine;

fn colour(e: &Engine, name: &str) -> [u8; 3] {
    e.session().tracks.iter().find(|t| t.name == name).unwrap().color
}

/// Grouping paints the members in the group's colour; a track that joins later takes it too,
/// while members that stay keep a colour the user gave them.
#[test]
fn grouped_tracks_follow_the_group_colour() {
    let mut e = Engine::default();
    for name in ["Kick", "Snare", "Bass"] {
        e.execute("track.new", &json!({"name": name})).unwrap();
    }
    assert_ne!(colour(&e, "Kick"), colour(&e, "Snare"));
    let g = e.execute("track.group", &json!({"tracks": ["Kick", "Snare"]})).unwrap()["group"].clone();
    let group_colour = e.session().groups[0].color;
    assert_eq!(colour(&e, "Kick"), group_colour);
    assert_eq!(colour(&e, "Snare"), group_colour);
    assert_ne!(colour(&e, "Bass"), group_colour, "a track outside the group keeps its colour");

    let own = [1, 2, 3];
    e.execute("track.color", &json!({"tracks": ["Kick"], "color": own})).unwrap();
    e.execute("track.group_modify", &json!({"group": g, "tracks": ["Kick", "Snare", "Bass"]})).unwrap();
    assert_eq!(colour(&e, "Bass"), group_colour, "a joining track takes the group's colour");
    assert_eq!(colour(&e, "Kick"), own, "a member that stays keeps its colour");

    e.undo();
    assert_ne!(colour(&e, "Bass"), group_colour, "undo restores the joining track's colour");
}
