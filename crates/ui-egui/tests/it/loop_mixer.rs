//! The Mix window under the default loop-based key scheme: the master leftmost, then the returns, then the tracks, one send knob
//! per return on an audio strip, one balance knob on a stereo strip, and no Tracks panel.

use egui::accesskit::Role;
use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;
use soundcraft_model::TrackKind;
use soundcraft_ui_egui::{MainWindow, Services, SoundApp};

fn mixer(returns: usize) -> Harness<'static, SoundApp> {
    let mut app = SoundApp::new(soundcraft_engine::Engine::default(), None, Services::default());
    for name in ["Kick", "Keys"] {
        app.run("track.new", json!({"name": name, "format": "stereo"})).unwrap();
    }
    for _ in 0..returns {
        app.run("track.new_return", json!({})).unwrap();
    }
    app.run("track.new", json!({"name": "Main", "kind": "master", "format": "stereo"})).unwrap();
    app.run("window.mix", json!({})).unwrap();
    let mut h = Harness::builder().with_context_setup(soundcraft_ui_egui::framework::install_headless).with_size(vec2(1400.0, 900.0)).build_ui_state(
        |ui, app: &mut SoundApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(6);
    h
}

fn names(h: &Harness<'_, SoundApp>, kind: TrackKind) -> Vec<String> {
    h.state().engine.session().tracks.iter().filter(|t| t.kind == kind).map(|t| t.name.clone()).collect()
}

fn fader_x(h: &Harness<'_, SoundApp>, track: &str) -> f32 {
    h.get_by_label(&format!("{track} level")).rect().center().x
}

#[test]
fn return_strips_sit_between_the_master_and_the_other_strips() {
    let h = mixer(2);
    let returns = names(&h, TrackKind::Aux);
    assert_eq!(returns.len(), 2);
    let others = ["Kick", "Keys"].map(|name| fader_x(&h, name));
    for ret in &returns {
        let x = fader_x(&h, ret);
        assert!(others.iter().all(|other| x < *other), "{ret} at {x} is left of the other strips {others:?}");
        assert!(fader_x(&h, "Main") < x, "{ret} at {x} is right of the master");
    }
}

#[test]
fn the_master_strip_is_leftmost() {
    let h = mixer(1);
    let master = fader_x(&h, "Main");
    for name in names(&h, TrackKind::Aux).iter().map(String::as_str).chain(["Kick", "Keys"]) {
        assert!(master < fader_x(&h, name), "the master is left of {name}");
    }
}

#[test]
fn an_audio_strip_has_one_send_knob_per_return() {
    let h = mixer(2);
    let returns = names(&h, TrackKind::Aux);
    for ret in &returns {
        assert_eq!(h.query_all_by_label(&format!("Kick send to {ret}")).count(), 1, "one knob for {ret}");
    }
    let knobs = h.query_all_by_label_contains("Kick send to ").count();
    assert_eq!(knobs, returns.len(), "no other sends are shown");
    // A return does not send to itself or to the other returns.
    assert_eq!(h.query_all_by_label_contains(&format!("{} send to ", returns[0])).count(), 0);
}

#[test]
fn a_stereo_track_has_one_pan_knob() {
    let h = mixer(0);
    let session = h.state().engine.session();
    let stereo: Vec<_> = session.tracks.iter().filter(|t| matches!(t.kind, TrackKind::Audio | TrackKind::Master)).collect();
    assert!(!stereo.is_empty() && stereo.iter().all(|t| t.mixer.pan.len() == 2), "the tracks are stereo");
    // The panning knobs are labelled alike, so count them across the strips: one each, not a pair each.
    assert_eq!(h.query_all_by_label_contains("Pan (drag").count(), stereo.len());
}

#[test]
fn the_mix_window_shows_no_tracks_panel_by_default() {
    let mut h = mixer(0);
    assert_eq!(h.state().ui.window, MainWindow::Mix);
    assert!(!h.state().ui.show_mix_tracks_list);
    assert!(h.query_by_role_and_label(Role::Tab, "Tracks and Groups").is_none());
    // The Edit window keeps its Tracks and Groups list, so the absence above is the Mix's own.
    h.state_mut().run("window.edit", json!({})).unwrap();
    h.run_steps(4);
    assert!(h.query_by_role_and_label(Role::Tab, "Tracks and Groups").is_some());
}
