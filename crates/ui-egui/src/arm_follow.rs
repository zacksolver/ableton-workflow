//! In the loop-based key scheme, record-arm follows the selection for MIDI and instrument tracks:
//! select one and a keyboard or pad controller plays it at once, with no arm button to press. Only
//! a track armed this way is disarmed when the selection moves on; nothing changes while
//! recording.

use crate::SoundApp;
use crate::preferences::KeyScheme;
use serde_json::json;
use soundcraft_model::{TrackId, TrackKind};

/// The selection last seen, and the track this module armed.
#[derive(Debug, Default)]
pub(crate) struct ArmFollow {
    seen: Vec<TrackId>,
    armed: Option<TrackId>,
}

/// Arms the newly selected MIDI or instrument track (and disarms the one armed before).
pub(crate) fn follow(app: &mut SoundApp) {
    if app.ui.key_scheme != KeyScheme::Live || app.engine.transport.recording {
        return;
    }
    let s = app.engine.session();
    if s.edit.selected_tracks == app.arm_follow.seen {
        return;
    }
    app.arm_follow.seen = s.edit.selected_tracks.clone();
    let plays_midi = |t: TrackId| s.track(t).is_some_and(|tr| matches!(tr.kind, TrackKind::Midi | TrackKind::Instrument));
    let target = match s.edit.selected_tracks.as_slice() {
        [t] if plays_midi(*t) => Some(*t),
        _ => None,
    };
    let armed = |t: TrackId| s.track(t).is_some_and(|tr| tr.mixer.record_arm);
    let release = app.arm_follow.armed.filter(|prev| Some(*prev) != target && armed(*prev));
    let arm = target.filter(|t| !armed(*t));
    if let Some(prev) = release {
        let _ = app.run("mix.record_arm", json!({"tracks": [prev.0], "value": false}));
        app.arm_follow.armed = None;
    }
    if let Some(t) = arm {
        let _ = app.run("mix.record_arm", json!({"tracks": [t.0], "value": true}));
        app.arm_follow.armed = Some(t);
    }
}
