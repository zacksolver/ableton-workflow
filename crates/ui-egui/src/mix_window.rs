//! The Mix window: one channel strip per track.

use crate::SoundApp;
use crate::theme::{Tokens, bold, regular, rgb};
use crate::widgets::{
    PannerEdit, PannerSpeaker, SelectorLabels, db_text, fader, fader_slot, groove, inset, meter, meter_scale, multi_meter, pan_knob, pan_text,
    raised_key, rec_toggle, selector_box_named, shade, surround_panner, text_toggle, vgradient,
};
use egui::{Align2, Color32, CornerRadius, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use serde_json::json;
use soundcraft_model::{ChannelFormat, Route, Session, SurroundPan, Track, TrackId, TrackKind};

mod output;
mod plugin_menu;
mod routing;
mod sends;
mod slots;

pub(crate) use output::{output_window, toggle_output_window};
pub use plugin_menu::{instrument_menu, plugin_info, plugin_menu};
pub(crate) use routing::{input_name, route_name, route_popup};
#[cfg(test)]
use sends::dragged_send_db;
pub(crate) use sends::{Readout, editable_readout, parse_db, parse_pan};
pub(crate) use sends::{send_slot, send_window};
pub(crate) use slots::{insert_slot, instrument_slot};

pub fn strip_width(narrow: bool) -> f32 {
    if narrow { 64.0 } else { 98.0 }
}

pub fn show(app: &mut SoundApp, ui: &mut Ui) {
    crate::docking::show(app, ui, crate::MainWindow::Mix);
}

/// The Mix window in its own native window (Window › Mix in Separate Window), so Edit and Mix can
/// be seen at once, e.g. one per monitor. Closing that window brings Mix back into the main one.
/// Backends without multiple windows show it as a floating egui window instead.
pub fn show_separate(app: &mut SoundApp, ctx: &egui::Context) {
    let title = format!("{}  —  {}", app.engine.session().name, crate::localization::text("Mix"));
    let builder = egui::ViewportBuilder::default().with_title(title).with_inner_size([1100.0, 720.0]).with_min_inner_size([480.0, 320.0]);
    ctx.show_viewport_immediate(egui::ViewportId::from_hash_of("soundcraft.mix"), builder, |ui, _class| {
        ui.set_style(ui.ctx().global_style());
        if std::mem::take(&mut app.focus_mix) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        show(app, ui);
        if ui.ctx().input(|i| i.viewport().close_requested()) {
            separate_closed(app);
        }
    });
}

/// The separate Mix window was closed: Mix goes back into the main window.
pub fn separate_closed(app: &mut SoundApp) {
    app.ui.mix_separate = false;
    app.ui.window = crate::MainWindow::Mix;
}

/// Whether a track has a strip in the Mix window: the Edit window's rule (unhidden, every folder above it open),
/// less video tracks, which have no mixer.
pub(crate) fn in_mix(s: &Session, t: &Track) -> bool {
    t.kind != TrackKind::Video && s.track_shown(t)
}

/// The height of one row of folder bands over the strips.
const BAND_H: f32 = 18.0;
/// The least height of a strip's body, folder bands aside, before its controls are measured.
const MIN_STRIP_H: f32 = 560.0;
/// The most band rows drawn: folders nested deeper still close and open from the Edit window.
const MAX_BAND_ROWS: usize = 8;

/// The folders whose bands run over a strip, outermost first: the folders the track sits in, then the track itself
/// when it is a folder, so a folder's band starts on its own strip.
fn band_folders(s: &Session, id: TrackId) -> Vec<TrackId> {
    let mut chain = Vec::new();
    let mut current = s.track(id).and_then(|t| t.folder);
    // The cap guards against a cyclic folder chain in a hostile session file, as `track_shown` does.
    for _ in 0..64 {
        let Some(folder) = current.and_then(|f| s.track(f)) else { break };
        chain.push(folder.id);
        current = folder.folder;
    }
    chain.reverse();
    if s.track(id).is_some_and(Track::is_folder) {
        chain.push(id);
    }
    chain
}

/// Draw the horizontal Mix window strips for visible non-video tracks, with folder bands over them, scroll one
/// requested strip into view and open New Tracks when the space past the last strip is double-clicked.
pub(crate) fn content(app: &mut SoundApp, ui: &mut Ui) {
    let Some(hw) = crate::theme::hardware() else { return strips(app, ui) };
    // The hardware look frames the strips between walnut cheeks, as a console's sides.
    let full = ui.available_rect_before_wrap();
    let cheek = 14.0;
    crate::hardware::walnut(ui.painter(), Rect::from_min_size(full.min, vec2(cheek, full.height())), &hw, 3);
    crate::hardware::walnut(ui.painter(), Rect::from_min_max(pos2(full.max.x - cheek, full.min.y), full.max), &hw, 11);
    let inner = full.shrink2(vec2(cheek, 0.0));
    ui.painter().rect_filled(inner, 0.0, Tokens::current().window_bg);
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| strips(app, ui));
    ui.allocate_rect(full, Sense::hover());
}

/// The strips, side by side, scrolling when the window is too small for them.
fn strips(app: &mut SoundApp, ui: &mut Ui) {
    let s = app.engine.session();
    let ids: Vec<TrackId> = s.tracks.iter().filter(|x| in_mix(s, x)).map(|x| x.id).collect();
    let bands: Vec<Vec<TrackId>> = ids.iter().map(|id| band_folders(s, *id)).collect();
    let rows = bands.iter().map(Vec::len).max().unwrap_or(0).min(MAX_BAND_ROWS);
    // Taken for this frame only: a strip that isn't drawn (hidden track, or one in a closed folder) must not scroll
    // the Mix whenever it comes back. A request made during this frame (the strip's menu) waits for the next.
    let scroll_to = app.mix_scroll_into_view.take();
    // Strips fill the window's height, but never less than their controls need: folder bands make them
    // taller, so a window too short for them scrolls down to the bottom row rather than cutting it off.
    // How tall a strip's body must be depends on the sections the Mix shows, so it is measured as the strips
    // are drawn and used from the next frame on.
    let body_id = ui.scope_id().with("mix_strip_body");
    let body = ui.ctx().data(|d| d.get_temp::<f32>(body_id)).unwrap_or(MIN_STRIP_H).max(MIN_STRIP_H);
    // The loop-based Mix's sections give a title strip and a frame of the height to their titles.
    let framing = if live_mixer(app) { SECTION_TITLE_H + SECTION_FRAME } else { 0.0 };
    let tall = ui.available_height() - framing < body + rows as f32 * BAND_H;
    let run = StripRun { rows, tall, body, scroll_to };
    let full = ui.available_rect_before_wrap();
    let needed = if live_mixer(app) {
        sectioned(app, ui, full, &ids, &bands, &run)
    } else {
        ui.scope_builder(egui::UiBuilder::new().max_rect(full), |ui| strip_run(app, ui, &ids, &bands, &run, "main")).inner
    };
    ui.allocate_rect(full, Sense::hover());
    if (needed - body).abs() > 0.5 {
        ui.ctx().data_mut(|d| d.insert_temp(body_id, needed));
        ui.ctx().request_repaint();
    }
}

/// Height of the engraved title strip along the foot of a mixer section.
pub(crate) const SECTION_TITLE_H: f32 = 20.0;
/// Gap between two mixer sections.
const SECTION_GAP: f32 = 6.0;

/// The loop-based Mix as three framed sections, left to right: the master, the return tracks (with a key to
/// add one) and the other tracks, which scroll. Returns the body height the strips need.
fn sectioned(app: &mut SoundApp, ui: &mut Ui, full: Rect, ids: &[TrackId], bands: &[Vec<TrackId>], run: &StripRun) -> f32 {
    let s = app.engine.session();
    let kind = |id: &TrackId| s.track(*id).map(|t| t.kind);
    let master: Vec<TrackId> = ids.iter().copied().filter(|id| kind(id) == Some(TrackKind::Master)).collect();
    let returns: Vec<TrackId> = ids.iter().copied().filter(|id| kind(id) == Some(TrackKind::Aux)).collect();
    let (main, main_bands): (Vec<TrackId>, Vec<Vec<TrackId>>) =
        ids.iter().zip(bands).filter(|(id, _)| !master.contains(id) && !returns.contains(id)).map(|(id, b)| (*id, b.clone())).unzip();
    let sw = strip_width(app.ui.narrow_mix) + 1.0;
    let frame = 2.0 * SECTION_FRAME;
    let master_w = if master.is_empty() { 0.0 } else { (master.len() as f32 * sw + frame).min(full.width() * 0.3) };
    let returns_w = (returns.len() as f32 * sw + ADD_RETURN_W + 2.0 + frame).min((full.width() - master_w) * 0.5);
    let mut x = full.min.x;
    let mut take = |w: f32| {
        let r = Rect::from_min_max(pos2(x, full.min.y), pos2((x + w).min(full.max.x), full.max.y));
        x = r.max.x + SECTION_GAP;
        r
    };
    let master_rect = (!master.is_empty()).then(|| take(master_w));
    let returns_rect = take(returns_w);
    let tracks_rect = Rect::from_min_max(pos2(x.min(full.max.x), full.min.y), full.max);
    let no_bands = |v: &[TrackId]| -> Vec<Vec<TrackId>> { v.iter().map(|_| Vec::new()).collect() };
    let mut needed = MIN_STRIP_H;
    if let Some(r) = master_rect {
        let inner = section_frame(ui, r, "MASTER", 1);
        let b = no_bands(&master);
        needed = needed.max(ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| strip_run(app, ui, &master, &b, run, "master")).inner);
    }
    let inner = section_frame(ui, returns_rect, "RETURNS", 2);
    let add = Rect::from_min_size(pos2(inner.min.x, inner.min.y + run.rows as f32 * BAND_H), vec2(ADD_RETURN_W, inner.height().min(120.0)));
    add_return_key(app, ui, add);
    let strips_rect = Rect::from_min_max(pos2(add.max.x + 2.0, inner.min.y), inner.max);
    let b = no_bands(&returns);
    needed = needed.max(ui.scope_builder(egui::UiBuilder::new().max_rect(strips_rect), |ui| strip_run(app, ui, &returns, &b, run, "returns")).inner);
    if tracks_rect.width() > frame {
        let inner = section_frame(ui, tracks_rect, "TRACKS", 3);
        needed = needed.max(ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| strip_run(app, ui, &main, &main_bands, run, "main")).inner);
    }
    needed
}

/// Width of a mixer section's frame on each side.
const SECTION_FRAME: f32 = 3.0;

/// A mixer section's frame round `r` with its title engraved along the foot, as a module in a rack; returns the
/// area inside it. The title is exposed as a label so the sections can be told apart without sight.
fn section_frame(ui: &mut Ui, r: Rect, title: &str, seed: u32) -> Rect {
    let t = Tokens::current();
    let title = crate::localization::text(title);
    let p = ui.painter();
    let foot = Rect::from_min_max(pos2(r.min.x, r.max.y - SECTION_TITLE_H), r.max);
    if let Some(hw) = crate::theme::hardware() {
        p.rect_filled(r, 4.0, hw.vu_bezel);
        crate::hardware::faceplate(p, foot.shrink2(vec2(SECTION_FRAME, 0.0)), &hw, seed * 17);
        p.hline(foot.min.x + SECTION_FRAME..=foot.max.x - SECTION_FRAME, foot.min.y + 0.5, Stroke::new(1.0, Color32::from_white_alpha(18)));
        for (n, cx) in [foot.min.x + 11.0, foot.max.x - 11.0].into_iter().enumerate() {
            crate::hardware::screw(p, pos2(cx, foot.center().y), 3.0, crate::hardware::screw_turn(seed * 5 + n as u32), &hw);
        }
        crate::hardware::engraved(p, foot.center(), Align2::CENTER_CENTER, title, bold(10.5), hw.section_ink, &hw);
    } else {
        p.rect_filled(r, 3.0, t.border);
        p.rect_filled(foot.shrink2(vec2(SECTION_FRAME, 0.0)), 0.0, t.toolbar_bg);
        p.text(foot.center(), Align2::CENTER_CENTER, title, bold(10.0), t.text_dim);
    }
    let resp = ui.interact(foot, ui.scope_id().with(("section", title)), Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, false, title));
    Rect::from_min_max(r.min + vec2(SECTION_FRAME, SECTION_FRAME), pos2(r.max.x - SECTION_FRAME, foot.min.y))
}

/// Width of the key beside the return tracks that adds one.
const ADD_RETURN_W: f32 = 18.0;

/// Whether the Mix is laid out for the loop-based workflow: track names on top, a send knob per return track, one
/// pan knob, returns on the right. The classic layout keeps insert and send slots, automation and groups.
pub(crate) fn live_mixer(app: &SoundApp) -> bool {
    app.ui.key_scheme == crate::preferences::KeyScheme::Live
}

/// The geometry the strip runs share in one frame.
struct StripRun {
    rows: usize,
    tall: bool,
    body: f32,
    scroll_to: Option<TrackId>,
}

/// A tall key that adds a return track (with a silent send to it on every audio and instrument track).
fn add_return_key(app: &mut SoundApp, ui: &mut Ui, r: Rect) {
    let t = Tokens::current();
    let label = crate::localization::text("New Return Track");
    let resp = ui.interact(r, ui.scope_id().with("add_return"), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    crate::widgets::key(ui.painter(), r, &resp, crate::widgets::key_fill(&resp));
    ui.painter().text(pos2(r.center().x, r.min.y + 12.0), Align2::CENTER_CENTER, "+", bold(14.0), t.text);
    let galley = ui.painter().layout_no_wrap(crate::localization::text("Returns").to_owned(), bold(9.5), t.text_dim);
    let pos = pos2(r.center().x - galley.size().y * 0.5, r.min.y + 26.0 + galley.size().x);
    ui.painter().add(egui::epaint::TextShape::new(pos, galley, t.text_dim).with_angle(-std::f32::consts::FRAC_PI_2));
    if resp.on_hover_text(label).clicked() {
        let _ = app.run("track.new_return", json!({}));
    }
}

/// One scrolling run of strips side by side, with the folder bands over them. Returns the body height the strips need.
fn strip_run(app: &mut SoundApp, ui: &mut Ui, ids: &[TrackId], bands: &[Vec<TrackId>], run: &StripRun, salt: &str) -> f32 {
    let StripRun { rows, tall, body, scroll_to } = *run;
    let mut needed = MIN_STRIP_H;
    let area = ui.max_rect();
    egui::ScrollArea::new([true, tall]).id_salt(salt).auto_shrink([false, false]).show(ui, |ui| {
        let fill = if tall { 0.0 } else { ui.available_height() };
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 1.0;
            let drawn: Vec<(Rect, f32)> =
                ids.iter().map(|id| strip(app, ui, *id, scroll_to == Some(*id), rows as f32 * BAND_H, fill, body)).collect();
            let columns: Vec<Rect> = drawn.iter().map(|d| d.0).collect();
            needed = drawn.iter().map(|d| d.1).fold(MIN_STRIP_H, f32::max);
            for level in 0..rows {
                for run in band_runs(ids, bands, &columns, level) {
                    folder_band(app, ui, &run, level);
                }
            }
            let rest = Rect::from_min_max(pos2(ui.cursor().min.x, ui.clip_rect().min.y), ui.clip_rect().max);
            if let Some(hw) = crate::theme::hardware()
                && rest.width() > 24.0
            {
                crate::hardware::blank_plate(ui.painter(), rest.intersect(area).shrink2(vec2(1.0, 0.0)), &hw, 77);
            }
            if rest.width() > 4.0 && ui.interact(rest, ui.scope_id().with("past_strips"), Sense::click()).double_clicked() {
                let _ = app.dialogs.open_for_command(&app.engine, "track.new");
            }
        });
    });
    needed
}

/// One folder's band at one row: from the first strip it covers to the last.
struct BandRun {
    folder: TrackId,
    first: Rect,
    last: Rect,
    /// The first strip the band covers: tells apart two bands of one folder at one level, when a track outside the
    /// folder sits between its members.
    first_id: TrackId,
    /// The member strips the band covers, the folder's own strip left out.
    members: Vec<TrackId>,
    /// The folder's own strip, when the band covers it (not when the folder track is hidden, nor on a band split off
    /// from it). Usually the first, but a moved track can leave it after its members.
    folder_column: Option<Rect>,
}

/// The bands of row `level`: each run of neighbouring strips under the same folder at that depth.
fn band_runs(ids: &[TrackId], bands: &[Vec<TrackId>], columns: &[Rect], level: usize) -> Vec<BandRun> {
    let at = |i: usize| bands.get(i).and_then(|b| b.get(level)).copied();
    let mut runs = Vec::new();
    let mut i = 0;
    while i < ids.len() {
        let Some(folder) = at(i) else {
            i += 1;
            continue;
        };
        let start = i;
        while at(i) == Some(folder) {
            i += 1;
        }
        let strips = ids.get(start..i).unwrap_or_default();
        let (Some(first), Some(last), Some(first_id)) = (columns.get(start), columns.get(i - 1), strips.first()) else { continue };
        let folder_column = strips.iter().position(|id| *id == folder).and_then(|k| columns.get(start + k)).copied();
        runs.push(BandRun {
            folder,
            first: *first,
            last: *last,
            first_id: *first_id,
            members: strips.iter().copied().filter(|id| *id != folder).collect(),
            folder_column,
        });
    }
    runs
}

/// A folder's band over its strip and its members': a stripe in the folder's colour and its name, so the colour is
/// not the only sign of who belongs. Over the folder's own strip it opens and closes the folder.
fn folder_band(app: &mut SoundApp, ui: &mut Ui, run: &BandRun, level: usize) {
    let t = Tokens::current();
    let session = app.engine.session_arc();
    let Some(folder) = session.track(run.folder) else { return };
    let y = run.first.min.y + level as f32 * BAND_H;
    let band = Rect::from_min_max(pos2(run.first.min.x + 2.0, y + 1.0), pos2(run.last.max.x - 2.0, y + BAND_H - 1.0));
    inset(ui.painter(), band, t.strip_section);
    let stripe = Rect::from_min_size(band.min, vec2(band.width(), 4.0));
    ui.painter().rect_filled(stripe, 1.0, rgb(folder.color));
    let row = Rect::from_min_max(pos2(band.min.x, stripe.max.y), band.max);
    if !run.members.is_empty() {
        let names: Vec<&str> = run.members.iter().filter_map(|m| session.track(*m)).map(|m| m.name.as_str()).collect();
        let name = crate::localized_format!("{} folder: {}", folder.name, names.join(", "));
        let resp = ui.interact(band, ui.scope_id().with(("folder_band", run.folder.0, level, run.first_id.0)), Sense::hover());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Group, true, &name));
    }
    let mut text_x = row.min.x + 4.0;
    let mut text_end = row.max.x;
    if let Some(column) = run.folder_column {
        let open = folder.folder_open;
        let tr = Rect::from_min_max(pos2(row.min.x.max(column.min.x + 2.0), row.min.y), pos2(column.max.x - 2.0, row.max.y));
        if tr.min.x > row.min.x {
            // The folder's strip comes after members: the name stays at the band's start, clear of the toggle.
            text_end = tr.min.x - 2.0;
        }
        let resp = ui.interact(tr, ui.scope_id().with(("folder_toggle", run.folder.0)), Sense::click());
        let name = crate::localized_format!("{} folder", folder.name);
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), open, &name));
        if resp.has_focus() {
            ui.painter().rect_stroke(tr.shrink(0.5), 1.0, Stroke::new(1.5, t.accent), StrokeKind::Inside);
        }
        disclosure(ui.painter(), pos2(tr.min.x + 7.0, tr.center().y), open, t.section_label);
        if tr.min.x <= row.min.x {
            text_x = tr.min.x + 13.0;
        }
        let tip = crate::localization::text(if open { "Close folder" } else { "Open folder" });
        if resp.on_hover_text(tip).clicked() {
            let _ = app.run("track.folder_toggle", json!({"track": run.folder.0, "open": !open}));
        }
    }
    let p = ui.painter().with_clip_rect(Rect::from_min_max(pos2(row.min.x + 1.0, row.min.y), pos2(text_end - 1.0, row.max.y)));
    p.text(pos2(text_x, row.center().y), Align2::LEFT_CENTER, &folder.name, bold(10.0), t.section_label);
}

/// The open/closed triangle: pointing down when open, right when closed. Painted, as the glyphs may be missing.
fn disclosure(p: &egui::Painter, c: egui::Pos2, open: bool, color: Color32) {
    let pts = if open {
        vec![c + vec2(-3.5, -2.0), c + vec2(3.5, -2.0), c + vec2(0.0, 2.5)]
    } else {
        vec![c + vec2(-2.0, -3.5), c + vec2(2.5, 0.0), c + vec2(-2.0, 3.5)]
    };
    p.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
}

/// Format of the destination a track's output feeds (the main mix, a bus, or stereo).
fn output_format(app: &SoundApp, track: &Track) -> ChannelFormat {
    let s = app.engine.session();
    match &track.mixer.output {
        Route::Main => s.main_format(),
        Route::Bus(b) => s.bus(*b).map_or(ChannelFormat::Stereo, |b| b.format),
        _ => ChannelFormat::Stereo,
    }
}

/// Whether the strip pans a track with the surround panner, because its output is multichannel, instead of the stereo pans.
pub(crate) fn surround_panned(app: &SoundApp, track: &Track) -> bool {
    let out_fmt = output_format(app, track);
    out_fmt.channels() > 2 && !out_fmt.is_ambisonic() && !matches!(track.kind, TrackKind::Master | TrackKind::Vca) && track.channels() <= 2
}

/// Speaker dots of a format, placed on the panner square.
fn panner_speakers(fmt: ChannelFormat) -> Vec<PannerSpeaker> {
    let sp = fmt.speakers();
    let layout: Vec<soundcraft_dsp::pan::SpeakerPos> =
        sp.iter().map(|s| soundcraft_dsp::pan::SpeakerPos { az: s.azimuth(), el: s.elevation(), lfe: s.is_lfe() }).collect();
    sp.iter()
        .filter(|s| !s.is_lfe())
        .map(|s| {
            let (x, y) = soundcraft_dsp::pan::azimuth_to_puck(&layout, s.azimuth());
            PannerSpeaker { label: s.label(), x, y, height: s.is_height() }
        })
        .collect()
}

/// Pro Tools' names for sections in narrow strips, and in any strip too narrow for the full ones.
fn short_label(text: &str) -> &str {
    match text {
        "INSERTS A-E" => "I A-E",
        "INSERTS F-J" => "I F-J",
        "SENDS A-E" => "S A-E",
        "SENDS F-J" => "S F-J",
        "INSTRUMENT" => "INST",
        _ => text,
    }
}

/// A section's caption. Narrow strips always use the short names, as Pro Tools' Narrow Mix does, so
/// every narrow strip reads the same whatever the UI font: measuring alone left the full name in
/// place wherever a narrower font (egui's built-in face on a system with no fonts) happened to fit.
/// Other strips shorten a name only when it doesn't fit with 4 pt to spare on each side.
fn section_label(ui: &Ui, r: Rect, text: &str, narrow: bool) {
    let p = ui.painter();
    let color = Tokens::current().section_label;
    let source = text;
    let short = crate::localization::text(short_label(source));
    let text = crate::localization::text(source);
    let label = if narrow { short } else { text };
    let mut galley = p.layout_no_wrap(label.to_owned(), bold(10.0), color);
    if galley.size().x > r.width() - 8.0 {
        galley = p.layout_no_wrap(short.to_owned(), bold(10.0), color);
    }
    if let Some(hw) = crate::theme::hardware() {
        let label = galley.text().to_owned();
        crate::hardware::engraved(p, pos2(r.center().x, r.min.y + 7.0), Align2::CENTER_CENTER, &label, bold(9.5), color, &hw);
        return;
    }
    p.galley(Align2::CENTER_CENTER.anchor_size(pos2(r.center().x, r.min.y + 7.0), galley.size()).min, galley, color);
}

/// Draw one mixer channel strip: preamp, instrument, object, insert and send sections, EQ curve, routing, fader and
/// meters, with its interactions.
/// The height of the strip's footer: volume readout and name plate.
const STRIP_FOOT_H: f32 = 64.0;
/// The loop-based layout's footer: the volume readout only, the name being on top.
const LIVE_FOOT_H: f32 = 26.0;
/// The least height of a strip's fader.
const MIN_FADER_H: f32 = 120.0;
/// The height of the comments box at the foot of a strip, under the name plate.
const COMMENTS_H: f32 = 44.0;

/// One mixer strip's geometry and settings, shared by its sections.
struct StripCtx<'a> {
    track: &'a Track,
    id: TrackId,
    r: Rect,
    w: f32,
    x0: f32,
    inner_w: f32,
    narrow: bool,
    selected: bool,
    views: Vec<String>,
    all: bool,
    /// The loop-based layout ([`live_mixer`]).
    live: bool,
}

impl StripCtx<'_> {
    /// Whether the mixer shows the section named `view`.
    fn shows(&self, view: &str) -> bool {
        self.all || self.views.iter().any(|x| x == view)
    }

    /// How much the comments box adds to the strip's footer: the box and the gap above it, when the Mix shows it.
    fn comments_h(&self) -> f32 {
        if !self.live && self.shows("comments") { COMMENTS_H + 4.0 } else { 0.0 }
    }

    /// The height of the strip's footer under the fader: volume readout, name plate and, when shown, comments.
    fn foot_h(&self) -> f32 {
        if self.live { LIVE_FOOT_H } else { STRIP_FOOT_H + self.comments_h() }
    }
}

/// Returns the strip's whole column, `band_h` of folder-band rows at its top included, and the body height its
/// controls need: the sections above the fader, the fader's least height and the footer. The column is `fill`
/// tall (the window's height) when that leaves room for a `body` tall body, as the strips needed last frame.
fn strip(app: &mut SoundApp, ui: &mut Ui, id: TrackId, scroll_here: bool, band_h: f32, fill: f32, body: f32) -> (Rect, f32) {
    let t = Tokens::current();
    let session = app.engine.session_arc();
    let Some(track) = session.track(id) else { return (Rect::NOTHING, 0.0) };
    let narrow = app.ui.narrow_mix;
    let w = strip_width(narrow);
    let h = fill.max(body + band_h);
    let (column, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    let r = Rect::from_min_max(pos2(column.min.x, column.min.y + band_h), column.max);
    if scroll_here {
        // egui stops `item_spacing` short of the edge (the scroll area's, not the strips' 1 pt),
        // which would leave a sliver of the previous strip showing.
        let margin = ui.ctx().global_style().spacing.item_spacing.x;
        ui.scroll_to_rect(column.translate(vec2(margin, 0.0)), Some(egui::Align::Min));
    }
    let selected = app.engine.session().edit.selected_tracks.contains(&id);
    let bg = if selected { t.strip_selected } else { t.strip_bg };
    if let Some(hw) = crate::theme::hardware() {
        faceplate_strip(ui.painter(), column, selected, id.0 as u32, &hw);
    } else {
        vgradient(ui.painter(), column, shade(bg, 0.06), bg);
        ui.painter().vline(r.min.x + 0.5, column.y_range(), Stroke::new(1.0, t.edge_light));
    }
    let mut y = r.min.y + if crate::theme::hardware().is_some() { 11.0 } else { 4.0 };
    let inner_w = w - 8.0;
    let x0 = r.min.x + 4.0;
    let views = app.ui.mix_views.clone();
    let all = views.iter().any(|x| x == "all");
    let live = live_mixer(app);
    let cx = StripCtx { track, id, r, w, x0, inner_w, narrow, selected, views, all, live };
    if live {
        y = title_bar(app, ui, &cx, y);
        y = io_section(app, ui, &cx, y);
        y = return_sends(app, ui, &cx, y);
    } else {
        // Preamp, instrument and object rows keep their height on every strip so sections line up;
        // their controls only appear on tracks with an input.
        y = preamp_section(app, ui, &cx, y);
        y = instrument_section(app, ui, &cx, y);
        y = object_section(app, ui, &cx, y);
        y = slot_sections(app, ui, &cx, y);
        y = eq_section(ui, &cx, y);
        y = io_section(app, ui, &cx, y);
        y = group_selector(app, ui, &cx, y);
    }
    y = pan_section(app, ui, &cx, y);
    y = toggle_rows(app, ui, &cx, y);
    y = vu_section(app, ui, &cx, y);
    let needed = y - r.min.y + MIN_FADER_H + cx.foot_h();
    fader_and_meter(app, ui, &cx, y);
    name_and_readout(app, ui, &cx);
    // Drawn last so keyboard focus reaches it after the fader and the volume readout, as it sits under them.
    if !live {
        comments_section(app, ui, &cx);
    }
    (column, needed)
}

/// A strip's faceplate in the hardware look: enamel with grain, a lit left edge, a shadowed right
/// one, and a screw at each end. A selected strip's plate is lit a little brighter.
fn faceplate_strip(p: &egui::Painter, column: Rect, selected: bool, seed: u32, hw: &crate::theme::Hardware) {
    let mut plate = *hw;
    if selected {
        plate.faceplate = plate.faceplate.map(|c| shade(c, 0.12));
    }
    crate::hardware::faceplate(p, column, &plate, seed);
    p.vline(column.min.x + 0.5, column.y_range(), Stroke::new(1.0, Color32::from_white_alpha(20)));
    p.vline(column.max.x - 1.5, column.y_range(), Stroke::new(1.0, Color32::from_black_alpha(90)));
    let turn = |k: u32| crate::hardware::screw_turn(seed.wrapping_mul(13).wrapping_add(k));
    crate::hardware::screw(p, pos2(column.center().x - 18.0, column.min.y + 5.0), 2.4, turn(1), hw);
    crate::hardware::screw(p, pos2(column.center().x + 18.0, column.min.y + 5.0), 2.4, turn(2), hw);
}

/// The strip's needle meter, in the hardware look only: the louder channel's level with meter
/// ballistics, reading 0 VU at -18 dBFS.
fn vu_section(app: &SoundApp, ui: &mut Ui, cx: &StripCtx<'_>, y: f32) -> f32 {
    let Some(hw) = crate::theme::hardware() else { return y };
    let StripCtx { id, x0, inner_w, narrow, .. } = *cx;
    let h = if narrow { 34.0 } else { 50.0 };
    let r = Rect::from_min_size(pos2(x0 + 1.0, y), vec2(inner_w - 2.0, h));
    let md = app.meters.get(&id).copied().unwrap_or_default();
    let peak = md.level.iter().copied().fold(0.0f32, f32::max);
    let vu = if peak <= 1e-6 { -80.0 } else { 20.0 * peak.log10() + 18.0 };
    let pos = crate::hardware::ballistic(ui.ctx(), ui.scope_id().with(("vu", id.0)), crate::hardware::vu_pos(vu));
    crate::hardware::vu(ui.painter(), r, pos, "VU", &hw);
    y + h + 6.0
}

/// Input gain stage ahead of the inserts (the track's trim).
fn preamp_section(app: &mut SoundApp, ui: &mut Ui, cx: &StripCtx<'_>, mut y: f32) -> f32 {
    let StripCtx { track, id, narrow, x0, inner_w, .. } = *cx;
    let t = Tokens::current();
    let has_input = matches!(track.kind, TrackKind::Audio | TrackKind::Instrument | TrackKind::Midi);
    if cx.shows("mic_preamps") {
        // Input gain stage ahead of the inserts (the track's trim).
        let sec = Rect::from_min_size(pos2(x0, y), vec2(inner_w, 34.0));
        inset(ui.painter(), sec, t.strip_section);
        section_label(ui, sec, "PREAMP", narrow);
        if has_input {
            let kr = Rect::from_min_size(pos2(x0 + 6.0, sec.min.y + 15.0), vec2(inner_w - 12.0, 16.0));
            let mut db = track.mixer.trim_db;
            let mut c = ui.new_child(egui::UiBuilder::new().max_rect(kr));
            let resp = c
                .add_sized(kr.size(), egui::DragValue::new(&mut db).range(-24.0..=24.0).speed(0.1).suffix(" dB").max_decimals(1))
                .accessible_name(crate::localization::text("Input trim (dB)"));
            if resp.changed() {
                let _ = app.engine.execute_merged("mix.trim", &json!({"tracks": [id.0], "db": db}), &format!("trim:{}", id.0));
            }
            if resp.drag_stopped() || resp.lost_focus() {
                app.engine.end_merge();
            }
        }
        y = sec.max.y + 4.0;
    }
    y
}

/// The instrument slot.
fn instrument_section(app: &mut SoundApp, ui: &mut Ui, cx: &StripCtx<'_>, mut y: f32) -> f32 {
    let StripCtx { track, narrow, x0, inner_w, .. } = *cx;
    let t = Tokens::current();
    if cx.shows("instruments") {
        let sec = Rect::from_min_size(pos2(x0, y), vec2(inner_w, 34.0));
        inset(ui.painter(), sec, t.strip_section);
        section_label(ui, sec, "INSTRUMENT", narrow);
        let sr = Rect::from_min_size(pos2(x0 + 2.0, sec.min.y + 16.0), vec2(inner_w - 4.0, 15.0));
        let slot = track.mixer.inserts.iter().position(|i| i.as_ref().is_some_and(|i| plugin_info(&i.plugin).is_some_and(|p| p.is_instrument)));
        match slot {
            _ if track.kind == TrackKind::Instrument => instrument_slot(app, ui, track, sr),
            Some(k) => insert_slot(app, ui, track, k, sr),
            None if track.kind == TrackKind::Midi => {
                ui.painter().text(sr.center(), Align2::CENTER_CENTER, crate::localization::text("MIDI in: all"), regular(9.0), t.text_dim);
            }
            None => {}
        }
        y = sec.max.y + 4.0;
    }
    y
}

/// The object/bed switch.
fn object_section(app: &mut SoundApp, ui: &mut Ui, cx: &StripCtx<'_>, mut y: f32) -> f32 {
    let StripCtx { track, id, x0, inner_w, .. } = *cx;
    let has_input = matches!(track.kind, TrackKind::Audio | TrackKind::Instrument | TrackKind::Midi);
    if cx.shows("object") {
        let sec = Rect::from_min_size(pos2(x0, y), vec2(inner_w, 20.0));
        if has_input {
            let on = app.engine.session().edit.flag(&format!("object.{}", id.0));
            let mut c = ui.new_child(egui::UiBuilder::new().max_rect(sec));
            let label = egui::RichText::new(crate::localization::text(if on { "OBJECT" } else { "BED" })).font(bold(9.0));
            if c.add_sized(sec.size(), egui::Button::new(label).selected(on))
                .on_hover_text(crate::localization::text("Route as an immersive object or to the bed"))
                .clicked()
            {
                let _ = app.run("track.object", json!({"tracks": [id.0], "object": !on}));
            }
        }
        y = sec.max.y + 4.0;
    }
    y
}

/// The insert and send sections.
fn slot_sections(app: &mut SoundApp, ui: &mut Ui, cx: &StripCtx<'_>, mut y: f32) -> f32 {
    let StripCtx { track, narrow, x0, inner_w, .. } = *cx;
    let t = Tokens::current();
    for (key, title, off, is_send) in [
        ("inserts_ae", "INSERTS A-E", 0usize, false),
        ("inserts_fj", "INSERTS F-J", 5, false),
        ("sends_ae", "SENDS A-E", 0, true),
        ("sends_fj", "SENDS F-J", 5, true),
    ] {
        if !cx.shows(key) {
            continue;
        }
        let sec = Rect::from_min_size(pos2(x0, y), vec2(inner_w, 16.0 + 5.0 * 17.0));
        inset(ui.painter(), sec, t.strip_section);
        section_label(ui, sec, title, narrow);
        for k in 0..5 {
            let sr = Rect::from_min_size(pos2(x0 + 2.0, sec.min.y + 15.0 + k as f32 * 17.0), vec2(inner_w - 4.0, 15.0));
            if is_send {
                send_slot(app, ui, track, off + k, sr);
            } else {
                insert_slot(app, ui, track, off + k, sr);
            }
        }
        y = sec.max.y + 4.0;
    }
    y
}

/// The EQ curve.
fn eq_section(ui: &mut Ui, cx: &StripCtx<'_>, mut y: f32) -> f32 {
    let StripCtx { track, x0, inner_w, .. } = *cx;
    let t = Tokens::current();
    if cx.shows("eq_curve") {
        let sec = Rect::from_min_size(pos2(x0, y), vec2(inner_w, 40.0));
        ui.painter().rect_filled(sec, 2.0, Color32::from_rgb(14, 18, 22));
        let eq = track.mixer.inserts.iter().flatten().find(|i| i.plugin == "eq_7band" || i.plugin == "eq_1band");
        if let Some(ins) = eq {
            let n = 40;
            let freqs: Vec<f32> = (0..n).map(|i| 20.0 * 1000f32.powf(i as f32 / (n - 1) as f32)).collect();
            let params: Vec<(&str, f32)> = ins.params.iter().map(|(k, v)| (k.as_str(), *v)).collect();
            let resp = if ins.plugin == "eq_7band" {
                soundcraft_dsp::eq7_response(&params, &freqs, 48_000.0)
            } else {
                soundcraft_dsp::eq1_response(&params, &freqs, 48_000.0)
            };
            let pts: Vec<egui::Pos2> = resp
                .iter()
                .enumerate()
                .map(|(i, db)| {
                    pos2(sec.min.x + sec.width() * i as f32 / (n - 1) as f32, sec.center().y - db.clamp(-18.0, 18.0) / 18.0 * sec.height() * 0.45)
                })
                .collect();
            ui.painter().add(egui::Shape::line(pts, Stroke::new(1.5, t.counter_text)));
        } else {
            ui.painter().line_segment(
                [pos2(sec.min.x + 2.0, sec.center().y), pos2(sec.max.x - 2.0, sec.center().y)],
                Stroke::new(1.0, Color32::from_rgb(60, 70, 80)),
            );
        }
        y = sec.max.y + 4.0;
    }
    y
}

/// The comments field, at the foot of the strip: under the name plate and over the track colour band.
fn comments_section(app: &mut SoundApp, ui: &mut Ui, cx: &StripCtx<'_>) {
    let StripCtx { track, id, narrow, x0, inner_w, r, .. } = *cx;
    if cx.shows("comments") {
        // `name_and_readout` raises the footer by `comments_h`, so its name plate ends 8 pt above that raised
        // bottom: the box starts 4 pt under the plate and ends 8 pt above the strip's foot, over the colour band.
        let sec = Rect::from_min_size(pos2(x0, r.max.y - cx.comments_h() - 4.0), vec2(inner_w, COMMENTS_H));
        let mut c = track.comments.clone();
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(sec));
        // A multiline editor grows with its text: it scrolls inside the box instead of drawing over the colour band.
        child.set_clip_rect(sec.intersect(ui.clip_rect()));
        let hint = if narrow { "" } else { crate::localization::text("comments") };
        let field = egui::ScrollArea::vertical()
            .id_salt(("mix-comments", id.0))
            .max_height(sec.height())
            // The scroll area's default least height (64 pt) is taller than the box, and would hide its last line.
            .min_scrolled_height(sec.height())
            .auto_shrink([false, false])
            .show(&mut child, |ui| {
                crate::widgets::named_text_field(
                    ui.add(egui::TextEdit::multiline(&mut c).desired_width(inner_w).desired_rows(2).hint_text(hint).font(regular(10.0))),
                    &crate::localized_format!("Comments for {}", track.name),
                )
            })
            .inner;
        if field.changed() {
            let _ = app.engine.execute_merged("track.comments", &json!({"track": id.0, "comments": c}), &format!("comments:{}", id.0));
        }
    }
}

/// Whether a track shows an input selector. A master fader has no input of its own:
/// it only shows the output of the path it controls.
pub(crate) fn has_input_selector(kind: TrackKind) -> bool {
    kind != TrackKind::Master
}

/// Input (except on master faders), output and automation mode selectors.
fn io_section(app: &mut SoundApp, ui: &mut Ui, cx: &StripCtx<'_>, mut y: f32) -> f32 {
    let StripCtx { track, id, narrow, x0, inner_w, .. } = *cx;
    let t = Tokens::current();
    if cx.shows("io") {
        let has_input = has_input_selector(track.kind);
        let sec = Rect::from_min_size(pos2(x0, y), vec2(inner_w, 16.0 + 2.0 * 18.0 + if cx.live { 2.0 } else { 30.0 }));
        inset(ui.painter(), sec, t.strip_section);
        section_label(ui, sec, "I / O", narrow);
        let in_r = Rect::from_min_size(pos2(x0 + 2.0, sec.min.y + 15.0), vec2(inner_w - 4.0, 16.0));
        let out_r = if has_input { Rect::from_min_size(pos2(x0 + 2.0, sec.min.y + 33.0), vec2(inner_w - 4.0, 16.0)) } else { in_r };
        if has_input {
            let mut c = ui.new_child(egui::UiBuilder::new().id_salt(("mix-input", id.0)).max_rect(in_r));
            let input = input_name(app, track);
            let resp = selector_box_named(
                &mut c,
                in_r.width(),
                in_r.height(),
                &input,
                t.text,
                SelectorLabels {
                    name: &crate::localized_format!("Input for {}", track.name),
                    value: &input,
                    tooltip: crate::localization::text("Input"),
                },
            );
            route_popup(app, &resp, id, true);
        }
        let mut c = ui.new_child(egui::UiBuilder::new().id_salt(("mix-output", id.0)).max_rect(out_r));
        let output = route_name(app, &track.mixer.output);
        let resp = selector_box_named(
            &mut c,
            out_r.width(),
            out_r.height(),
            &output,
            t.text,
            SelectorLabels {
                name: &crate::localized_format!("Output for {}", track.name),
                value: &output,
                tooltip: crate::localization::text("Output"),
            },
        );
        route_popup(app, &resp, id, false);
        if cx.live {
            return sec.max.y + 4.0;
        }
        // Automation mode.
        let am_r = Rect::from_min_size(pos2(x0 + 2.0, sec.min.y + 15.0 + 2.0 * 18.0), vec2(inner_w - 4.0, 16.0));
        ui.painter().text(pos2(am_r.center().x, am_r.min.y - 1.0), Align2::CENTER_BOTTOM, "", regular(9.0), t.text_dim);
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(am_r));
        let mode = track.mixer.automation_mode;
        let col = if mode == soundcraft_model::AutomationMode::Read {
            t.auto_read
        } else if mode == soundcraft_model::AutomationMode::Off {
            t.text_dim
        } else {
            t.auto_write
        };
        let full_label = crate::localized_format!("auto {}", crate::localization::text(mode.label()));
        let label = if mode == soundcraft_model::AutomationMode::TouchLatch {
            if narrow { "t/l" } else { crate::localization::text(mode.label()) }
        } else if narrow {
            crate::localization::text(mode.label())
        } else {
            &full_label
        };
        let resp = selector_box_named(
            &mut c,
            am_r.width(),
            am_r.height(),
            label,
            col,
            SelectorLabels { name: &crate::localized_format!("Automation mode for {}", track.name), value: &full_label, tooltip: &full_label },
        );
        egui::Popup::menu(&resp).show(|ui| {
            for m in soundcraft_model::AutomationMode::ALL {
                if ui.selectable_label(m == mode, crate::localization::text(m.label())).clicked() {
                    let _ = app.run("mix.automation_mode", json!({"track": id.0, "mode": m.label()}));
                }
            }
        });
        y = sec.max.y + 4.0;
    }
    y
}

/// The track's name on a bar in its colour at the top of the strip: a click selects the track, a double click renames
/// it, a right click opens its menu.
fn title_bar(app: &mut SoundApp, ui: &mut Ui, cx: &StripCtx<'_>, y: f32) -> f32 {
    let StripCtx { track, id, x0, inner_w, selected, .. } = *cx;
    let t = Tokens::current();
    let nr = Rect::from_min_size(pos2(x0, y), vec2(inner_w, 20.0));
    let fill = rgb(track.color);
    let fill = if selected { shade(fill, 0.25) } else { fill };
    ui.painter().rect_filled(nr.translate(vec2(0.0, 1.0)), 3.0, Color32::from_black_alpha(110));
    crate::widgets::rounded_vgradient(ui.painter(), nr, 3.0, shade(fill, 0.12), shade(fill, -0.12));
    if selected {
        ui.painter().rect_stroke(nr, 3.0, Stroke::new(1.5, t.text), StrokeKind::Inside);
    }
    let ink = if fill.intensity() > 0.5 { t.text_dark } else { Color32::WHITE };
    ui.painter().with_clip_rect(nr.shrink(2.0)).text(nr.center(), Align2::CENTER_CENTER, &track.name, bold(11.5), ink);
    let nresp = ui.interact(nr, ui.scope_id().with(("strip_name", id.0)), Sense::click());
    nresp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, &track.name));
    if nresp.clicked() {
        crate::edit_window::click_track(app, id, ui.input(|i| i.modifiers), in_mix);
    }
    if nresp.double_clicked() {
        app.dialogs.open_rename_track(id, &track.name);
    }
    nresp.context_menu(|ui| crate::edit_window::track_context_menu(app, ui, id));
    nr.max.y + 6.0
}

/// The return tracks of the session, in order: every aux track in the Mix.
fn return_tracks(app: &SoundApp) -> Vec<(TrackId, String, Route)> {
    let s = app.engine.session();
    s.tracks.iter().filter(|t| t.kind == TrackKind::Aux && in_mix(s, t)).map(|t| (t.id, t.name.clone(), t.mixer.input.clone())).collect()
}

/// How many send knobs fit side by side on a strip.
const SENDS_PER_ROW: usize = 3;
/// The height of one row of send knobs with their letters.
const SEND_ROW_H: f32 = 38.0;

/// One send knob per return track, labelled with the return's first letter. Tracks that can't send (returns, the
/// master, MIDI) leave the rows empty so every strip's pan and fader line up.
fn return_sends(app: &mut SoundApp, ui: &mut Ui, cx: &StripCtx<'_>, y: f32) -> f32 {
    let StripCtx { track, id, x0, inner_w, .. } = *cx;
    let t = Tokens::current();
    let returns = return_tracks(app);
    if returns.is_empty() {
        return y;
    }
    let rows = returns.len().div_ceil(SENDS_PER_ROW);
    let sends = matches!(track.kind, TrackKind::Audio | TrackKind::Instrument);
    if sends {
        let cell = inner_w / SENDS_PER_ROW as f32;
        let ks = (cell - 8.0).min(24.0);
        for (i, (rid, name, input)) in returns.iter().enumerate() {
            let cxp = x0 + cell * ((i % SENDS_PER_ROW) as f32 + 0.5);
            let cy = y + (i / SENDS_PER_ROW) as f32 * SEND_ROW_H + ks * 0.5 + 3.0;
            let slot = track.mixer.sends.iter().position(|s| s.as_ref().is_some_and(|s| s.target == *input));
            let db = slot.and_then(|k| track.mixer.sends.get(k).cloned().flatten()).map_or(-144.0, |s| s.level_db);
            let mut pos = soundcraft_model::fader_db_to_pos(db);
            let before = pos;
            let tip = crate::localized_format!("{} send to {}", track.name, name);
            let kr = Rect::from_center_size(pos2(cxp, cy), vec2(ks, ks));
            let mut c = ui.new_child(egui::UiBuilder::new().id_salt(("send-knob", id.0, rid.0)).max_rect(kr));
            let resp = crate::widgets::level_knob(&mut c, ks, &mut pos, &tip);
            let letter: String = name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
            ui.painter().text(pos2(cxp, cy + ks * 0.5 + 6.0), Align2::CENTER_CENTER, &letter, bold(9.0), t.text_dim);
            let _ = resp.on_hover_text(crate::localized_format!("{}: {}", tip, db_text(db)));
            if (pos - before).abs() > f32::EPSILON {
                let new_db = soundcraft_model::fader_pos_to_db(pos.clamp(0.0, 1.0)).clamp(-144.0, 6.0);
                match slot {
                    Some(k) => {
                        let _ = app.engine.execute_merged(
                            "mix.send_level",
                            &json!({"track": id.0, "slot": k, "db": new_db}),
                            &format!("send:{}:{k}", id.0),
                        );
                    }
                    None => {
                        if let Route::Bus(b) = input
                            && let Some(bus) = app.engine.session().bus(*b).map(|b| b.name.clone())
                        {
                            let _ = app.run("mix.send", json!({"track": id.0, "bus": bus, "level_db": new_db}));
                        }
                    }
                }
            }
        }
    }
    y + rows as f32 * SEND_ROW_H + 2.0
}

/// The group selector.
fn group_selector(app: &mut SoundApp, ui: &mut Ui, cx: &StripCtx<'_>, mut y: f32) -> f32 {
    let StripCtx { track, id, narrow, x0, inner_w, .. } = *cx;
    let t = Tokens::current();
    // Group selector.
    let no_group = if narrow { "nogrp" } else { "no group" };
    let gname = app
        .engine
        .session()
        .groups
        .iter()
        .find(|g| g.members.contains(&id))
        .map_or(crate::localization::text(no_group).to_string(), |g| g.name.clone());
    let gr = Rect::from_min_size(pos2(x0 + 2.0, y), vec2(inner_w - 4.0, 16.0));
    let mut c = ui.new_child(egui::UiBuilder::new().max_rect(gr));
    let _ = selector_box_named(
        &mut c,
        gr.width(),
        gr.height(),
        &gname,
        t.text_dim,
        SelectorLabels { name: &crate::localized_format!("Group for {}", track.name), value: &gname, tooltip: crate::localization::text("Group") },
    );
    y += 22.0;
    y
}

/// Pan: a surround panner when the output is multichannel, else the stereo knobs.
fn pan_section(app: &mut SoundApp, ui: &mut Ui, cx: &StripCtx<'_>, mut y: f32) -> f32 {
    let StripCtx { track, id, x0, inner_w, .. } = *cx;
    let t = Tokens::current();
    // Pan: a surround panner when the output is multichannel, else the stereo knobs.
    let out_fmt = output_format(app, track);
    if surround_panned(app, track) {
        let size = (inner_w - 4.0).min(88.0);
        let sp = track.mixer.surround.unwrap_or_else(|| {
            SurroundPan::from_stereo(if track.mixer.pan.len() == 1 { track.mixer.pan.first().copied().unwrap_or(0.0) } else { 0.0 })
        });
        let rows = if out_fmt.has_height() { 2.0 } else { 1.0 };
        let pr = Rect::from_min_size(pos2(x0 + (inner_w - size) * 0.5, y), vec2(size, size + rows * 11.0));
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(pr).layout(egui::Layout::top_down(egui::Align::Min)));
        c.spacing_mut().item_spacing.y = 1.0;
        let speakers = panner_speakers(out_fmt);
        let z = out_fmt.has_height().then_some(sp.z);
        if let Some(edit) = surround_panner(&mut c, size, &speakers, (sp.x, sp.y), sp.divergence, z) {
            let params = match edit {
                PannerEdit::Position(x, y) => json!({"track": id.0, "x": x, "y": y}),
                PannerEdit::Divergence(d) => json!({"track": id.0, "divergence": d}),
                PannerEdit::Height(h) => json!({"track": id.0, "z": h}),
            };
            let _ = app.engine.execute_merged("mix.surround_pan", &params, &format!("span:{}", id.0));
        }
        y += size + rows * 11.0 + 6.0;
    } else if !track.mixer.pan.is_empty() && track.kind != TrackKind::Vca {
        // The loop-based layout pans a stereo track with one balance knob, centred at full width.
        let balance = cx.live && track.mixer.pan.len() == 2;
        let n = if balance { 1 } else { track.mixer.pan.len().min(2) };
        let ks = if n == 2 { (inner_w / 2.0 - 6.0).min(32.0) } else { 34.0 };
        for i in 0..n {
            let cx = if n == 2 { x0 + inner_w * (0.25 + 0.5 * i as f32) } else { x0 + inner_w * 0.5 };
            let kr = Rect::from_center_size(pos2(cx, y + 17.0), vec2(ks, ks));
            let mut c = ui.new_child(egui::UiBuilder::new().max_rect(kr));
            let mut v = if balance { soundcraft_engine::balance_of(&track.mixer.pan) } else { track.mixer.pan.get(i).copied().unwrap_or(0.0) };
            let before = v;
            let resp = pan_knob(&mut c, ks, &mut v, "Pan (drag; double-click centres)");
            if (v - before).abs() > f32::EPSILON {
                let params = if balance { json!({"track": id.0, "pan": v}) } else { json!({"track": id.0, "pan": v, "index": i}) };
                let _ = app.engine.execute_merged("mix.pan", &params, &format!("pan:{}:{i}", id.0));
            }
            let _ = resp;
            let pr = Rect::from_center_size(pos2(cx, y + 42.0), vec2(ks + 8.0, 13.0));
            inset(ui.painter(), pr, t.counter_bg);
            let (_, entered) = editable_readout(
                ui,
                pr,
                ui.scope_id().with(("pan-value", id.0, i)),
                Readout {
                    name: &crate::localized_format!("{} pan {}", track.name, i + 1),
                    display: &pan_text(v),
                    edit_initial: &format!("{:.0}", v * 100.0),
                    parse: parse_pan,
                    reset: 0.0,
                },
            );
            if let Some(v) = entered {
                let params = if balance { json!({"track": id.0, "pan": v}) } else { json!({"track": id.0, "pan": v, "index": i}) };
                let _ = app.engine.execute_merged("mix.pan", &params, &format!("pan:{}:{i}", id.0));
            }
        }
        y += 54.0;
    }
    y
}

/// Rec / Input / Solo / Mute.
fn toggle_rows(app: &mut SoundApp, ui: &mut Ui, cx: &StripCtx<'_>, mut y: f32) -> f32 {
    let StripCtx { track, id, x0, inner_w, .. } = *cx;
    let t = Tokens::current();
    // Rec / Input / Solo / Mute.
    let bw = (inner_w - 6.0) / 2.0;
    let mut row = ui.new_child(
        egui::UiBuilder::new().max_rect(Rect::from_min_size(pos2(x0, y), vec2(inner_w, 20.0))).layout(egui::Layout::left_to_right(egui::Align::Min)),
    );
    row.spacing_mut().item_spacing.x = 6.0;
    if track.kind.has_playlist() {
        let input_label = crate::localized_format!("Input monitoring for {}", track.name);
        if text_toggle(&mut row, vec2(bw, 18.0), "I", track.mixer.input_monitor, t.input, &input_label).clicked() {
            let _ = app.run("mix.input_monitor", json!({"track": id.0}));
        }
        let record_label = crate::localized_format!("Record enable for {}", track.name);
        if rec_toggle(&mut row, vec2(bw, 18.0), track.mixer.record_arm, &record_label).clicked() {
            let _ = app.run("mix.record_arm", json!({"track": id.0}));
        }
    }
    y += 22.0;
    let mut row = ui.new_child(
        egui::UiBuilder::new().max_rect(Rect::from_min_size(pos2(x0, y), vec2(inner_w, 20.0))).layout(egui::Layout::left_to_right(egui::Align::Min)),
    );
    row.spacing_mut().item_spacing.x = 6.0;
    if track.kind != TrackKind::Master {
        let solo_label = crate::localized_format!("Solo for {}", track.name);
        let solo = text_toggle(&mut row, vec2(bw, 18.0), "S", track.mixer.solo, t.solo, &solo_label);
        if track.mixer.solo_safe {
            crate::solo_mute::mark_solo_safe(&row, &solo, track.mixer.solo);
        }
        if solo.clicked() {
            crate::solo_mute::solo_click(app, id, row.input(|i| i.modifiers));
        }
        let clicked = if cx.live {
            // The track's on/off key, numbered like the track and lit while it plays: off mutes it.
            let number = app.engine.session().track_index(id).map_or_else(String::new, |i| (i + 1).to_string());
            let label = crate::localized_format!("Track on for {}", track.name);
            text_toggle(&mut row, vec2(bw, 18.0), &number, !track.mixer.mute, t.counter_text, &label).clicked()
        } else {
            let mute_label = crate::localized_format!("Mute for {}", track.name);
            text_toggle(&mut row, vec2(bw, 18.0), "M", track.mixer.mute, t.mute, &mute_label).clicked()
        };
        if clicked {
            crate::solo_mute::mute_click(app, id, row.input(|i| i.modifiers));
        }
    }
    y += 26.0;
    y
}

/// The fader and its meter.
fn fader_and_meter(app: &mut SoundApp, ui: &mut Ui, cx: &StripCtx<'_>, y: f32) {
    let StripCtx { track, id, narrow, x0, inner_w, r, .. } = *cx;
    let t = Tokens::current();
    // Fader + meter.
    let fh = (r.max.y - cx.foot_h() - y).max(MIN_FADER_H);
    let wide_meter = (if track.kind == TrackKind::Master { app.engine.session().main_format() } else { track.format }).channels() > 2;
    let fr = Rect::from_min_size(pos2(x0, y), vec2(inner_w * if wide_meter { 0.45 } else { 0.6 }, fh));
    if let Some(db) = fader(ui, fr, track.mixer.volume_db, ui.scope_id().with(("fader", id.0)), &format!("{} level", track.name)) {
        app.gesture = Some(crate::Gesture::Fader { track: id, start_db: track.mixer.volume_db });
        let _ = app.engine.execute_merged("mix.volume", &json!({"track": id.0, "db": db}), &format!("fader:{}", id.0));
    }
    let md = app.meters.get(&id).copied().unwrap_or_default();
    let slot = fader_slot(fr);
    let mr = Rect::from_min_max(pos2(fr.max.x + 4.0, slot.min.y - 5.0), pos2(x0 + inner_w - 2.0, slot.max.y + if wide_meter { 17.0 } else { 1.0 }));
    if !narrow && !wide_meter {
        meter_scale(ui.painter(), mr, mr.min.x - 1.0);
    }
    let strip_fmt = if track.kind == TrackKind::Master { app.engine.session().main_format() } else { track.format };
    let all_chans = strip_fmt.channels().min(soundcraft_mix::MAX_CHANNELS);
    let chans = if track.kind == TrackKind::Master { 2 } else { track.channels().min(2) };
    if all_chans > 2 {
        // One bar per channel, labelled (L R C LFE …).
        let labels: Vec<String> = (0..all_chans).map(|c| strip_fmt.channel_label(c)).collect();
        let level = md.level.get(..all_chans).unwrap_or_default();
        let hold = md.hold.get(..all_chans).unwrap_or_default();
        multi_meter(ui, mr, level, hold, &labels, md.clip);
    } else if chans >= 2 {
        let mw = mr.width() / 2.0 - 1.0;
        meter(ui, Rect::from_min_size(mr.min, vec2(mw, mr.height())), md.level[0], md.hold[0], md.clip);
        meter(ui, Rect::from_min_size(pos2(mr.min.x + mw + 2.0, mr.min.y), vec2(mw, mr.height())), md.level[1], md.hold[1], md.clip);
    } else {
        meter(ui, mr, md.level[0], md.hold[0], md.clip);
    }
    if md.gr > 0.1 {
        ui.painter().text(pos2(mr.center().x, mr.min.y - 3.0), Align2::CENTER_BOTTOM, format!("-{:.0}", md.gr), regular(8.0), t.meter_yellow);
    }
}

/// Volume readout, kind label and name plate.
fn name_and_readout(app: &mut SoundApp, ui: &mut Ui, cx: &StripCtx<'_>) {
    let StripCtx { track, id, x0, inner_w, r, w, selected, .. } = *cx;
    let t = Tokens::current();
    // Volume readout and name, raised over the comments box when it shows.
    let bottom = r.max.y - cx.comments_h();
    let vr = Rect::from_min_size(pos2(x0 + 4.0, bottom - cx.foot_h() + cx.comments_h() + 4.0), vec2(inner_w - 8.0, 15.0));
    inset(ui.painter(), vr, t.counter_bg);
    let (_, entered) = editable_readout(
        ui,
        vr,
        ui.scope_id().with(("volume-value", id.0)),
        Readout {
            name: &crate::localized_format!("{} volume", track.name),
            display: &db_text(track.mixer.volume_db),
            edit_initial: &format!("{:.1}", track.mixer.volume_db),
            parse: parse_db,
            reset: 0.0,
        },
    );
    if let Some(db) = entered {
        let _ = app.engine.execute_merged("mix.volume", &json!({"track": id.0, "db": db}), &format!("fader:{}", id.0));
    }
    if cx.live {
        ui.painter().line_segment([pos2(r.max.x, r.min.y), pos2(r.max.x, r.max.y)], Stroke::new(1.0, t.border));
        return;
    }
    let kind = match track.kind {
        TrackKind::Audio => "audio",
        TrackKind::Aux => "aux",
        TrackKind::Master => "master",
        TrackKind::Midi => "midi",
        TrackKind::Instrument => "inst",
        TrackKind::Vca => "vca",
        TrackKind::Folder => "folder",
        TrackKind::Video => "video",
    };
    ui.painter().text(pos2(vr.center().x, vr.max.y + 9.0), Align2::CENTER_CENTER, crate::localization::text(kind), regular(9.5), t.text_dim);
    let nr = Rect::from_min_size(pos2(x0, bottom - 26.0), vec2(inner_w, 18.0));
    if crate::theme::hardware().is_some() {
        ui.painter().rect_filled(nr.translate(vec2(0.5, 1.5)), 2.0, Color32::from_black_alpha(120));
    }
    ui.painter().rect(
        nr,
        CornerRadius::same(2),
        if selected { t.name_field_sel } else { t.name_field },
        Stroke::new(1.0, Color32::BLACK),
        StrokeKind::Inside,
    );
    ui.painter().with_clip_rect(nr).text(nr.center(), Align2::CENTER_CENTER, &track.name, bold(12.0), t.text_dark);
    let nresp = ui.interact(nr, ui.scope_id().with(("strip_name", id.0)), Sense::click());
    if nresp.clicked() {
        crate::edit_window::click_track(app, id, ui.input(|i| i.modifiers), in_mix);
    }
    if nresp.double_clicked() {
        app.dialogs.open_rename_track(id, &track.name);
    }
    nresp.context_menu(|ui| crate::edit_window::track_context_menu(app, ui, id));
    if app.ui.mix_views.iter().any(|v| v == "color") {
        ui.painter().rect_filled(Rect::from_min_size(pos2(r.min.x, r.max.y - 5.0), vec2(w, 5.0)), 0.0, rgb(track.color));
    }
    ui.painter().line_segment([pos2(r.max.x, r.min.y), pos2(r.max.x, r.max.y)], Stroke::new(1.0, t.border));
}

#[cfg(test)]
mod tests {
    use super::{Readout, dragged_send_db, editable_readout, parse_db, parse_pan};
    use egui::{Event, Modifiers, PointerButton, Rect, pos2, vec2};
    use soundcraft_model::TrackKind;

    #[test]
    fn master_strip_has_no_input_selector() {
        assert!(!super::has_input_selector(TrackKind::Master));
        assert!(super::has_input_selector(TrackKind::Audio));
        assert!(super::has_input_selector(TrackKind::Aux));
    }

    #[test]
    fn typed_db_accepts_console_notation_and_clamps() {
        assert_eq!(parse_db("-6 dB"), Some(-6.0));
        assert_eq!(parse_db("+3,5"), Some(3.5));
        assert_eq!(parse_db("off"), Some(-144.0));
        assert_eq!(parse_db("99"), Some(12.0));
        assert_eq!(parse_db("loud"), None);
    }

    #[test]
    fn typed_pan_accepts_percent_console_and_fractional_values() {
        assert_eq!(parse_pan("-50"), Some(-0.5));
        assert_eq!(parse_pan("<35"), Some(-0.35));
        assert_eq!(parse_pan("35>"), Some(0.35));
        assert_eq!(parse_pan("R25"), Some(0.25));
        assert_eq!(parse_pan("0.5"), Some(0.5));
        assert_eq!(parse_pan("center"), None);
    }

    #[test]
    fn send_drags_follow_the_fader_taper_down_to_minus_infinity() {
        assert!((dragged_send_db(0.0, -10.0, false) - 1.44).abs() < 0.01);
        assert!((dragged_send_db(0.0, -10.0, true) - 0.192).abs() < 0.01);
        assert_eq!(dragged_send_db(0.0, 400.0, false), -144.0);
        let up = dragged_send_db(-144.0, -1.0, false);
        assert!(up > -144.0 && up < -100.0, "one point up leaves −∞ gently, got {up}");
        assert_eq!(dragged_send_db(12.0, -50.0, false), 12.0);
    }

    /// Alt-click resets a readout; a click opens its text field, and hiding the widget drops focus so the formatted
    /// display returns.
    #[test]
    fn readouts_reset_on_alt_click_and_drop_a_field_that_lost_focus() {
        let ctx = egui::Context::default();
        let r = Rect::from_min_size(pos2(10.0, 10.0), vec2(40.0, 14.0));
        let click = |mods: Modifiers| {
            let press = |pressed| Event::PointerButton { pos: r.center(), button: PointerButton::Primary, pressed, modifiers: mods };
            vec![Event::ModifiersChanged(mods), Event::PointerMoved(r.center()), press(true), press(false)]
        };
        let mut time = 0.0;
        let mut frame = |events: Vec<Event>, shown: bool| {
            time += 0.5;
            let mut out = (false, None);
            let mut full = ctx.run_ui(egui::RawInput { events, time: Some(time), ..Default::default() }, |ui| {
                if shown {
                    let (resp, value) = editable_readout(
                        ui,
                        r,
                        egui::Id::unique("readout"),
                        Readout { name: "Readout", display: "-3.0", edit_initial: "-3.0", parse: parse_db, reset: 0.0 },
                    );
                    out = (resp.is_some(), value);
                }
            });
            full.textures_delta.clear();
            out
        };
        assert_eq!(frame(vec![], true), (true, None));
        assert_eq!(frame(click(Modifiers::ALT), true), (true, Some(0.0)), "Alt-click resets");
        frame(vec![Event::ModifiersChanged(Modifiers::NONE)], true);
        frame(click(Modifiers::NONE), true);
        assert_eq!(frame(vec![], true), (false, None), "a click opens the text field");
        for _ in 0..3 {
            frame(vec![], false);
        }
        frame(vec![], true);
        assert_eq!(frame(vec![], true), (true, None), "hidden, the field lost focus, so the readout is back");
    }
}
