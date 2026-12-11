//! The loop-based scheme's controller workflow: record-arm follows the selected MIDI or
//! instrument track, and Cmd+Alt+D (Ctrl+Alt+D off macOS) adds a Drum Kit track that a pad
//! controller plays at once, its pad window open.
use egui::{Event, Key, Modifiers, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;
use soundcraft_model::TrackId;
use soundcraft_ui_egui::{Services, SoundApp};

fn harness() -> Harness<'static, SoundApp> {
    let app = SoundApp::new(soundcraft_engine::demo::demo_engine(), None, Services::default());
    let mut h =
        Harness::builder().with_context_setup(soundcraft_ui_egui::framework::install_headless).with_size(vec2(1600.0, 1000.0)).build_ui_state(
            |ui, app: &mut SoundApp| {
                app.logic(&ui.ctx().clone());
                app.ui(ui);
            },
            app,
        );
    h.run_steps(2);
    h
}

fn track(h: &Harness<'_, SoundApp>, name: &str) -> TrackId {
    h.state().engine.session().track_by_name(name).unwrap().id
}

fn armed(h: &Harness<'_, SoundApp>, t: TrackId) -> bool {
    h.state().engine.session().track(t).unwrap().mixer.record_arm
}

fn select(h: &mut Harness<'_, SoundApp>, t: TrackId) {
    h.state_mut().run("edit.select", json!({"tracks": [t.0]})).unwrap();
    h.run_steps(1);
}

#[test]
fn record_arm_follows_the_selected_instrument_track() {
    let mut h = harness();
    let (keys, kick) = (track(&h, "Keys"), track(&h, "Kick"));
    select(&mut h, keys);
    assert!(armed(&h, keys), "selecting an instrument track arms it");
    select(&mut h, kick);
    assert!(!armed(&h, keys), "moving on disarms the track it armed");
    assert!(!armed(&h, kick), "audio tracks are not armed by selection");
    // A track the user armed stays armed when the selection moves on.
    h.state_mut().run("mix.record_arm", json!({"tracks": [keys.0], "value": true})).unwrap();
    select(&mut h, keys);
    select(&mut h, kick);
    assert!(armed(&h, keys));
    // The classic scheme leaves arming to the user.
    h.state_mut().run("mix.record_arm", json!({"tracks": [keys.0], "value": false})).unwrap();
    h.state_mut().ui.key_scheme = soundcraft_ui_egui::preferences::KeyScheme::Classic;
    select(&mut h, keys);
    assert!(!armed(&h, keys));
}

#[test]
fn ctrl_alt_d_adds_an_armed_drum_kit_with_its_pads_open() {
    let mut h = harness();
    let before = h.state().engine.session().tracks.len();
    let mods = Modifiers { ctrl: true, command: true, alt: true, ..Modifiers::NONE };
    h.event(Event::Key { key: Key::D, physical_key: None, pressed: true, repeat: false, modifiers: mods });
    h.run_steps(1);
    h.event(Event::Key { key: Key::D, physical_key: None, pressed: false, repeat: false, modifiers: mods });
    h.run_steps(3);
    let s = h.state().engine.session();
    assert_eq!(s.tracks.len(), before + 1);
    let kit = s.edit.selected_tracks[0];
    assert_eq!(s.track(kit).unwrap().instrument.as_ref().unwrap().plugin, "drum_kit");
    assert!(armed(&h, kit), "the new kit plays from a controller at once");
    // Its window shows the sixteen pads, all empty.
    assert_eq!(h.query_all_by_label_contains(" · Empty").count(), 16);
}
