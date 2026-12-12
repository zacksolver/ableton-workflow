use serde_json::json;
use soundcraft_engine::Engine;
use soundcraft_model::{Route, SEND_SLOTS, SendSlot, TrackKind};

/// A return is an aux on a new bus, placed above the master, with a silent send to it from every
/// audio and instrument track that has a free slot. Each new return takes its own bus.
#[test]
fn new_return_feeds_an_aux_from_silent_sends() {
    let mut e = Engine::default();
    e.execute("track.new", &json!({"name": "Gtr"})).unwrap();
    e.execute("track.new", &json!({"name": "Keys", "kind": "instrument"})).unwrap();
    e.execute("track.new", &json!({"name": "Notes", "kind": "midi"})).unwrap();
    e.execute("track.new", &json!({"name": "Full"})).unwrap();
    e.execute("track.new", &json!({"kind": "master"})).unwrap();
    let full = e.session().tracks.iter().find(|t| t.name == "Full").unwrap().id;
    let other = e.session_mut().add_bus("Other", soundcraft_model::ChannelFormat::Stereo);
    for slot in &mut e.session_mut().track_mut(full).unwrap().mixer.sends {
        *slot = Some(SendSlot::new(Route::Bus(other)));
    }

    let a = e.execute("track.new_return", &json!({})).unwrap();
    let b = e.execute("track.new_return", &json!({})).unwrap();
    assert_ne!(a["bus"], b["bus"]);
    assert_eq!(a["sends"], 2, "audio and instrument tracks with a free slot get a send");

    let s = e.session();
    assert_eq!(s.tracks.last().unwrap().kind, TrackKind::Master, "the master stays last");
    for r in [&a, &b] {
        let bus = serde_json::from_value(r["bus"].clone()).unwrap();
        let aux = s.tracks.iter().find(|t| json!(t.id) == r["track"]).unwrap();
        assert_eq!(aux.kind, TrackKind::Aux);
        assert_eq!(aux.mixer.input, Route::Bus(bus));
        assert!(aux.name.contains(&s.busses.iter().find(|x| x.id == bus).unwrap().name));
        for t in &s.tracks {
            let sends: Vec<_> = t.mixer.sends.iter().flatten().filter(|x| x.target == Route::Bus(bus)).collect();
            let expected = matches!(t.kind, TrackKind::Audio | TrackKind::Instrument) && t.id != full;
            assert_eq!(sends.len(), usize::from(expected), "{}", t.name);
            assert!(sends.iter().all(|x| x.level_db <= -144.0 && !x.mute), "{}: the send starts silent", t.name);
        }
    }
    assert_eq!(s.track(full).unwrap().mixer.sends.iter().flatten().count(), SEND_SLOTS, "a full track is left alone");

    e.undo();
    assert!(!e.session().tracks.iter().any(|t| json!(t.id) == b["track"]), "undo removes the return");
}
