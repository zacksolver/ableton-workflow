//! The Drum Kit in its instrument window: sixteen pads in four rows (pad 1 bottom left, as on pad
//! controllers), each showing its sound's name and note. Click a pad to pick it, then Load Pad… or
//! Clear Pad; Load Folder… fills the pads from a folder of samples; an audio file dropped on a pad
//! replaces that pad. Every change goes through `mix.kit_*` commands, so it undoes and scripts.

use crate::SoundApp;
use crate::theme::{Tokens, regular};
use egui::{Ui, vec2};
use serde_json::json;
use soundcraft_model::kit::{KIT_PLUGIN, PADS, layout_of};
use soundcraft_model::{Insert, TrackId};

/// The note of pad 1; pad `n` plays on `FIRST_NOTE + n - 1`.
const FIRST_NOTE: u8 = 36;
const COLUMNS: usize = 4;

/// Whether track `t` plays a Drum Kit.
pub fn is_kit(app: &SoundApp, t: TrackId) -> bool {
    app.engine.session().track(t).and_then(|tr| tr.instrument.as_ref()).is_some_and(|i| i.plugin == KIT_PLUGIN)
}

/// The pad (0-based) a file dropped on kit track `t` loads into: the pad it was dropped on, else
/// the first empty one. An error when every pad is loaded.
pub(crate) fn drop_pad(app: &SoundApp, t: TrackId, on: Option<usize>) -> Result<usize, String> {
    on.or_else(|| soundcraft_engine::cmd::drum_kit::first_empty_pad(&app.engine, t))
        .ok_or_else(|| crate::localization::text("Every pad is loaded: drop the file on a pad to replace it").to_string())
}

/// The selected pad of track `t`'s kit window (0-based).
fn selected_id(t: TrackId) -> egui::Id {
    egui::Id::unique(("drum_kit_pad", t.0))
}

/// The pad grid and its buttons, shown above the kit's parameters.
pub fn pad_grid(app: &mut SoundApp, ui: &mut Ui, tid: TrackId, ins: &Insert) {
    let t = Tokens::current();
    let kit = layout_of(Some(ins));
    let mut sel: usize = ui.data(|d| d.get_temp(selected_id(tid))).unwrap_or(0).min(PADS - 1);
    ui.horizontal(|ui| {
        let can_pick = app.services.pick_open.is_some();
        let load = ui.add_enabled(can_pick, egui::Button::new(crate::localization::text("Load Pad…")));
        let load = if can_pick { load } else { load.on_disabled_hover_text(crate::localization::text("Drop an audio file on a pad")) };
        if load.clicked()
            && let Some(pick) = &app.services.pick_open
            && let Some(path) = pick("mix.kit_load_pad", craft_audio::DECODE_EXTENSIONS)
        {
            match crate::dialogs::unicode(&path) {
                Ok(path) => {
                    let r = app.run("mix.kit_load_pad", json!({"track": tid.0, "pad": sel + 1, "path": path}));
                    app.pad_loaded(tid, path, r);
                }
                Err(e) => app.ui.status = crate::localization::error_text(&e.to_string()),
            }
        }
        let can_folder = app.services.pick_folder.is_some();
        if ui.add_enabled(can_folder, egui::Button::new(crate::localization::text("Load Folder…"))).clicked()
            && let Some(pick) = &app.services.pick_folder
            && let Some(dir) = pick(std::path::Path::new(""))
        {
            match crate::dialogs::unicode(&dir) {
                Ok(dir) => match app.run("mix.kit_load_folder", json!({"track": tid.0, "path": dir, "first_pad": sel + 1})) {
                    Ok(v) => {
                        let n = v["pads"].as_array().map_or(0, Vec::len);
                        let skipped = v["skipped"].as_array().map_or(0, Vec::len);
                        app.ui.status = crate::localized_format!("{n} pads loaded, {skipped} files skipped", n = n, skipped = skipped);
                    }
                    Err(e) => app.ui.status = crate::localization::error_text(&e.to_string()),
                },
                Err(e) => app.ui.status = crate::localization::error_text(&e.to_string()),
            }
        }
        let loaded = kit.pads.get(sel).is_some_and(Option::is_some);
        if ui.add_enabled(loaded, egui::Button::new(crate::localization::text("Clear Pad"))).clicked() {
            let _ = app.run("mix.kit_clear_pad", json!({"track": tid.0, "pad": sel + 1}));
        }
    });
    ui.label(egui::RichText::new(crate::localization::text("Pads play notes 36–51, where pad controllers send by default.")).color(t.text_dim));
    let size = vec2(((ui.available_width() - 12.0) / COLUMNS as f32).clamp(72.0, 140.0), 44.0);
    for row in (0..PADS / COLUMNS).rev() {
        ui.horizontal(|ui| {
            for col in 0..COLUMNS {
                let pad = row * COLUMNS + col;
                let name = kit.pads.get(pad).and_then(Option::as_ref).map(|p| p.name.clone());
                let note = soundcraft_midi::note_name(FIRST_NOTE + pad as u8);
                let shown = name.unwrap_or_else(|| crate::localization::text("Empty").to_string());
                let text = egui::RichText::new(format!("{} · {shown}\n{note}", pad + 1)).font(regular(11.0));
                let resp = ui.add_sized(size, egui::Button::selectable(sel == pad, text));
                if resp.clicked() {
                    sel = pad;
                }
                crate::sampler_window::drop_target_pad(app, ui.ctx(), resp.rect, tid, Some(pad));
            }
        });
    }
    ui.data_mut(|d| d.insert_temp(selected_id(tid), sel));
}

impl SoundApp {
    /// Report a pad load and open the kit's window on success, or show the failure status.
    pub(crate) fn pad_loaded(&mut self, track: TrackId, what: &str, r: Result<serde_json::Value, String>) {
        match r {
            Ok(v) => {
                if !self.ui.plugin_windows.contains(&(track, soundcraft_mix::INSTRUMENT_SLOT)) {
                    self.ui.plugin_windows.push((track, soundcraft_mix::INSTRUMENT_SLOT));
                }
                let name = v.get("name").and_then(|n| n.as_str()).unwrap_or(what);
                let pad = v.get("pad").and_then(serde_json::Value::as_u64).unwrap_or(0);
                self.ui.status = crate::localized_format!("{name} loaded into pad {pad}", name = name, pad = pad);
            }
            Err(e) => self.ui.status = format!("{}: {}", what, crate::localization::error_text(&e.to_string())),
        }
    }
}
