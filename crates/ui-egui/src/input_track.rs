//! New Track from Audio Input, from the menu or a key: open the audio input, listen for a moment,
//! and make a track on the input that is playing (a guitar on an interface's instrument jack, say),
//! armed and monitored so it is heard at once. The track itself comes from the engine command
//! `track.new_from_input`, which CLI and MCP clients call with the input they want.

use crate::SoundApp;
use serde_json::json;
use soundcraft_model::TrackId;

/// How long to keep listening once an input plays, so a louder one can still win.
const LISTEN_SECS: f64 = 0.3;
/// How long to wait for something to play before using input 1.
const GIVE_UP_SECS: f64 = 10.0;
/// Below this peak (about -80 dBFS) an input carries nothing, so input 1 is used.
const SILENT: f32 = 1e-4;

/// Device buffer in frames (under 3 ms at 48 kHz) that playing through the computer needs to feel
/// immediate; used when the user has not chosen a buffer size.
const LOW_LATENCY_BUFFER: u32 = 128;

/// A New Track from Audio Input waiting for the input levels.
#[derive(Debug, Default)]
pub(crate) struct Listen {
    /// When the request was first seen, when listening ends (set once audio arrives), and the
    /// loudest each input has been.
    started: Option<f64>,
    until: Option<f64>,
    peaks: Vec<f32>,
    /// Where the track goes: below this one.
    after: Option<TrackId>,
    /// Whether the buffer was just made small, to say so.
    quicker: bool,
}

/// Keeps the default input in step: the saved one goes to the engine once, then the engine's
/// (which `track.default_input` changes) is what gets saved.
pub(crate) fn sync(app: &mut SoundApp) {
    if !app.default_input_sent {
        app.default_input_sent = true;
        app.engine.default_audio_input = app.ui.default_input.clone();
    } else if app.ui.default_input != app.engine.default_audio_input {
        app.ui.default_input = app.engine.default_audio_input.clone();
    }
}

/// Starts New Track from Audio Input: the track is made once the input has been heard.
pub(crate) fn start(app: &mut SoundApp) {
    // A device's default buffer delays what is played by tens of milliseconds; with no size
    // chosen, switch to a small one (kept, and changeable, in Setup › Playback Engine).
    let mut quicker = false;
    if app.ui.audio.buffer_size.is_none() && app.player.is_some() && !app.engine.transport.recording {
        let mut cfg = app.ui.audio.clone();
        cfg.buffer_size = Some(LOW_LATENCY_BUFFER);
        quicker = app.apply_audio_config(cfg).is_ok();
    }
    app.ensure_input();
    // A default input is the answer already: no need to listen.
    if let Some(input) = app.engine.default_audio_input.clone() {
        let after = insertion(app);
        make(app, &input, after);
        if quicker {
            note_quicker(app);
        }
        return;
    }
    let after = insertion(app);
    match &app.recorder {
        Some(r) => {
            // Forget what played before the request.
            r.monitor.take_peaks();
            app.input_listen = Some(Listen { after, quicker, ..Listen::default() });
            app.ui.status = crate::localized_format!("Play your instrument: the new track goes on the input that plays.");
        }
        // No input device: make the track anyway, on input 1; the status already says why.
        None => make(app, "In 1", after),
    }
}

/// Each frame: gathers the input levels and, once the time is up, makes the track.
pub(crate) fn step(app: &mut SoundApp, ctx: &egui::Context) {
    let Some(listen) = &mut app.input_listen else { return };
    let Some(r) = &app.recorder else {
        let after = listen.after;
        app.input_listen = None;
        make(app, "In 1", after);
        return;
    };
    let now = ctx.input(|i| i.time);
    let started = *listen.started.get_or_insert(now);
    let peaks = r.monitor.take_peaks();
    // Wait for something to play (a note, or a plugged-in instrument's hum); then listen a
    // little longer so the loudest input wins.
    if listen.until.is_none() && peaks.iter().any(|p| *p > SILENT) {
        listen.until = Some(now + LISTEN_SECS);
    }
    for (i, p) in peaks.into_iter().enumerate() {
        if listen.peaks.len() <= i {
            listen.peaks.resize(i + 1, 0.0);
        }
        listen.peaks[i] = listen.peaks[i].max(p);
    }
    if now < listen.until.unwrap_or(started + GIVE_UP_SECS) {
        ctx.request_repaint_after_secs(0.05);
        return;
    }
    let (input, after, quicker) = (loudest(&listen.peaks), listen.after, listen.quicker);
    log::info!("new track from input: input peaks {:?}, chose input {input}", listen.peaks);
    app.input_listen = None;
    make(app, &format!("In {input}"), after);
    if quicker {
        note_quicker(app);
    }
}

/// The selected track lowest in the list: the new track goes below it.
fn insertion(app: &SoundApp) -> Option<TrackId> {
    let s = app.engine.session();
    s.tracks.iter().rev().find(|t| s.edit.selected_tracks.contains(&t.id)).map(|t| t.id)
}

/// Says that the buffer was just made small.
fn note_quicker(app: &mut SoundApp) {
    let note = crate::localized_format!("The audio buffer is now {n} samples for low delay (Setup › Playback Engine).", n = LOW_LATENCY_BUFFER);
    app.ui.status = format!("{} {note}", app.ui.status);
}

/// The 1-based input that carries the most signal, else input 1.
fn loudest(peaks: &[f32]) -> usize {
    peaks.iter().enumerate().filter(|(_, p)| **p > SILENT).max_by(|a, b| a.1.total_cmp(b.1)).map_or(1, |(i, _)| i + 1)
}

fn make(app: &mut SoundApp, input: &str, after: Option<TrackId>) {
    let mut p = json!({"input": input});
    if let Some(after) = after {
        p["after"] = json!(after.0);
    }
    app.ui.status = match app.run("track.new_from_input", p) {
        Ok(_) => {
            let device = app.recorder.as_ref().map(|r| r.device_name.clone()).unwrap_or_default();
            crate::localized_format!(
                "New track on {input} of {device}: armed and monitored. Choose another input on its input selector.",
                input = input,
                device = device
            )
        }
        Err(e) => crate::localization::error_text(&e),
    };
}

#[cfg(test)]
mod tests {
    use super::loudest;

    #[test]
    fn the_input_that_plays_is_chosen_and_silence_means_input_one() {
        assert_eq!(loudest(&[0.00002, 0.0017]), 2, "a guitar's hum on the instrument jack beats a quiet mic");
        assert_eq!(loudest(&[0.4, 0.002]), 1);
        assert_eq!(loudest(&[0.0, 0.00001]), 1, "nothing plays");
        assert_eq!(loudest(&[]), 1);
    }
}
