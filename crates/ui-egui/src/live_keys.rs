//! The loop-based key scheme (the default): the keys and defaults of a single-window, loop-based
//! DAW, laid over the classic keys. A chord this module claims runs here; anything else falls
//! through to the classic handling in `shortcuts`.

use crate::SoundApp;
use crate::preferences::KeyScheme;
use egui::{Key, Modifiers};
use serde_json::{Value, json};
use soundcraft_model::TrackId;

/// Whether the held modifiers are exactly `cmd` (Ctrl off macOS), `shift` and `alt`. On macOS the
/// Control key is separate and must not be held.
fn is(m: Modifiers, mac: bool, cmd: bool, shift: bool, alt: bool) -> bool {
    m.command == cmd && m.shift == shift && m.alt == alt && !(mac && m.ctrl)
}

/// Runs `id`, or opens its dialog when it wants one and no parameters were given.
fn run(app: &mut SoundApp, id: &str, params: Value) {
    if params.as_object().is_some_and(serde_json::Map::is_empty) && crate::menus::invoke_shortcut_dialog(app, id) {
        return;
    }
    let _ = app.run(id, params);
}

/// The bottom-most selected track, below which new tracks go (and into whose group).
fn insertion_track(app: &SoundApp) -> Option<TrackId> {
    let s = app.engine.session();
    s.tracks.iter().rev().find(|t| s.edit.selected_tracks.contains(&t.id)).map(|t| t.id)
}

/// Adds one stereo track of `kind` below the selection, inside its group.
fn new_track(app: &mut SoundApp, kind: &str, name: &str) {
    let mut p = json!({"kind": kind, "name": name, "format": "stereo"});
    if let Some(after) = insertion_track(app) {
        p["after"] = json!(after.0);
    }
    let _ = app.run("track.new", p);
}

/// Adds a Drum Kit track below the selection, inside its group, and opens its pads.
fn new_kit(app: &mut SoundApp) {
    let mut p = json!({"kind": "instrument", "instrument": "drum_kit", "name": "Drum Kit", "format": "stereo"});
    if let Some(after) = insertion_track(app) {
        p["after"] = json!(after.0);
    }
    if let Ok(r) = app.run("track.new", p)
        && let Some(t) = r["tracks"][0].as_u64()
    {
        let w = (TrackId(t), soundcraft_mix::INSTRUMENT_SLOT);
        if !app.ui.plugin_windows.contains(&w) {
            app.ui.plugin_windows.push(w);
        }
    }
}

/// Groups the selected tracks into a new group track that sums them.
fn group(app: &mut SoundApp) {
    if !app.engine.session().edit.selected_tracks.is_empty() {
        let _ = app.run("track.move_to_new_folder", json!({"name": "Group"}));
    }
}

/// Dissolves the selected group tracks: their tracks move out and the empty group goes.
fn ungroup(app: &mut SoundApp) {
    let s = app.engine.session();
    let groups: Vec<TrackId> = s.edit.selected_tracks.iter().copied().filter(|t| s.track(*t).is_some_and(|t| t.is_folder())).collect();
    for g in groups {
        let members: Vec<u64> = app.engine.session().tracks.iter().filter(|t| t.folder == Some(g)).map(|t| t.id.0).collect();
        if !members.is_empty() {
            let _ = app.run("track.remove_from_folder", json!({"tracks": members}));
        }
        let _ = app.run("track.delete", json!({"tracks": [g.0]}));
    }
}

/// Mutes or unmutes the `n`th visible track (F1–F8 are the first eight tracks' on/off switches).
fn toggle_track(app: &mut SoundApp, n: usize) {
    let s = app.engine.session();
    if let Some(t) = s.tracks.iter().filter(|t| !t.hidden).nth(n) {
        let id = t.id.0;
        let _ = app.run("mix.mute", json!({"tracks": [id]}));
    }
}

/// Snap on is Grid mode, snap off is Slip.
fn toggle_snap(app: &mut SoundApp) {
    let mode = if app.engine.session().edit.edit_mode.is_grid() { "slip" } else { crate::shortcuts::grid_mode(app) };
    let _ = app.run("edit.mode", json!({"mode": mode}));
}

/// Draw mode: the Pencil, or back to the context-sensitive Smart Tool.
fn toggle_draw(app: &mut SoundApp) {
    let tool = if app.engine.session().edit.tool == soundcraft_model::Tool::Pencil { "smart" } else { "pencil" };
    let _ = app.run("edit.tool", json!({"tool": tool}));
}

/// Reverses the selected audio clips.
fn reverse(app: &mut SoundApp) {
    if !app.engine.session().edit.selected_clips.is_empty() {
        let _ = app.run("audiosuite.process", json!({"process": "reverse"}));
    }
}

/// The scheme's defaults, applied once per run: the Smart Tool (no tool palette to think about)
/// and Grid with snap, as a loop-based arrangement starts.
pub(crate) fn apply_defaults(app: &mut SoundApp, ctx: &egui::Context) {
    let done = egui::Id::unique("soundcraft-live-defaults");
    if app.ui.key_scheme != KeyScheme::Live || ctx.data(|d| d.get_temp::<bool>(done)).unwrap_or(false) {
        return;
    }
    ctx.data_mut(|d| d.insert_temp(done, true));
    // A default is not an edit: a session that was unchanged stays unchanged.
    let clean = !app.engine.is_dirty();
    set_defaults(app);
    if clean {
        app.engine.mark_clean();
    }
}

fn set_defaults(app: &mut SoundApp) {
    let ed = &app.engine.session().edit;
    if ed.tool != soundcraft_model::Tool::Smart {
        let _ = app.run("edit.tool", json!({"tool": "smart"}));
    }
    if !app.engine.session().edit.edit_mode.is_grid() {
        let mode = crate::shortcuts::grid_mode(app);
        let _ = app.run("edit.mode", json!({"mode": mode}));
    }
}

/// The held-modifier combinations the scheme's chords use.
struct Chord {
    plain: bool,
    shift: bool,
    cmd: bool,
    cmd_shift: bool,
    cmd_alt: bool,
}

/// Runs the scheme's command for this chord. Returns whether the chord was claimed.
pub(crate) fn handle(app: &mut SoundApp, key: Key, m: Modifiers, mac: bool) -> bool {
    if app.ui.key_scheme != KeyScheme::Live {
        return false;
    }
    let c = Chord {
        plain: is(m, mac, false, false, false),
        shift: is(m, mac, false, true, false),
        cmd: is(m, mac, true, false, false),
        cmd_shift: is(m, mac, true, true, false),
        cmd_alt: is(m, mac, true, false, true),
    };
    transport_and_views(app, key, &c) || editing(app, key, &c) || tracks(app, key, &c) || grid_and_zoom(app, key, &c)
}

/// Transport, and the views: Tab swaps the arrangement and the mixer, Shift+Tab (or F12) the editor below.
fn transport_and_views(app: &mut SoundApp, key: Key, c: &Chord) -> bool {
    match key {
        Key::Space if c.shift => run(app, "transport.play", json!({})),
        Key::Space if c.cmd => run(app, "transport.play_selection", json!({})),
        Key::F9 if c.plain => run(app, "transport.record", json!({})),
        Key::O if c.plain => run(app, "options.click", json!({})),
        Key::L if c.cmd => run(app, "options.loop_playback", json!({})),
        Key::Tab if c.plain => run(app, "window.toggle_mix_edit", json!({})),
        Key::Tab if c.shift => run(app, "window.midi_editor", json!({})),
        Key::F12 if c.plain => run(app, "window.midi_editor", json!({})),
        Key::B if c.cmd_alt => run(app, "window.clip_list", json!({})),
        Key::M if c.cmd_alt => run(app, "window.toggle_mix_edit", json!({})),
        _ => return false,
    }
    true
}

/// Clip and selection editing.
fn editing(app: &mut SoundApp, key: Key, c: &Chord) -> bool {
    match key {
        Key::E if c.cmd => run(app, "edit.separate", json!({})),
        Key::J if c.cmd => run(app, "edit.consolidate", json!({})),
        Key::J if c.cmd_shift => run(app, "edit.trim_to_selection", json!({})),
        Key::I if c.cmd => run(app, "edit.insert_silence", json!({})),
        Key::U if c.cmd => run(app, "clip.quantize_to_grid", json!({})),
        Key::R if c.cmd => run(app, "clip.rename", json!({})),
        Key::F if c.cmd_alt => run(app, "edit.fades_create", json!({})),
        Key::Y if c.cmd => run(app, "edit.redo", json!({})),
        Key::Num0 if c.plain => run(app, "edit.mute_clips", json!({})),
        Key::R if c.plain => reverse(app),
        _ => return false,
    }
    true
}

/// New tracks, groups, solo, arm and the F1–F8 track switches.
fn tracks(app: &mut SoundApp, key: Key, c: &Chord) -> bool {
    const F_KEYS: [Key; 8] = [Key::F1, Key::F2, Key::F3, Key::F4, Key::F5, Key::F6, Key::F7, Key::F8];
    match key {
        Key::T if c.cmd => new_track(app, "audio", "Audio"),
        Key::T if c.cmd_shift => new_track(app, "instrument", "MIDI"),
        Key::T if c.cmd_alt => new_track(app, "aux", "Return"),
        Key::D if c.cmd_alt => new_kit(app),
        Key::I if c.cmd_alt => crate::input_track::start(app),
        Key::G if c.cmd => group(app),
        Key::G if c.cmd_shift => ungroup(app),
        Key::S if c.plain => run(app, "mix.solo", json!({})),
        Key::C if c.plain => run(app, "mix.record_arm", json!({})),
        _ if c.plain && F_KEYS.contains(&key) => toggle_track(app, F_KEYS.iter().position(|k| *k == key).unwrap_or(0)),
        _ => return false,
    }
    true
}

/// Grid, snap, draw and zoom: +/- around the selection, Z into it, X back out.
fn grid_and_zoom(app: &mut SoundApp, key: Key, c: &Chord) -> bool {
    match key {
        Key::Num1 if c.cmd => run(app, "view.grid", json!({"step": -1})),
        Key::Num2 if c.cmd => run(app, "view.grid", json!({"step": 1})),
        Key::Num4 if c.cmd => toggle_snap(app),
        Key::B if c.plain => toggle_draw(app),
        Key::Plus | Key::Equals if c.plain => run(app, "view.zoom_in", json!({})),
        Key::Minus if c.plain => run(app, "view.zoom_out", json!({})),
        Key::Z if c.plain => crate::edit_window::zoom_toggle(app),
        Key::X if c.plain => run(app, "view.zoom_toggle_cancel", json!({})),
        // The classic single keys this scheme gives other meanings or none: T/R zoom, ` mode cycle.
        Key::T | Key::Backtick if c.plain => {}
        _ => return false,
    }
    true
}

/// One line per key for Setup › Keyboard Shortcuts while this scheme is on.
pub const KEYS: [(&str, &str); 44] = [
    ("Space", "Play / Stop"),
    ("Shift+Space", "Continue playback"),
    ("Cmd+Space", "Play the selection"),
    ("F9", "Record"),
    ("O", "Metronome"),
    ("Cmd+L", "Loop the selection on/off"),
    ("Tab", "Switch between Arrangement (Edit) and Mixer"),
    ("Shift+Tab", "Show/hide the editor below (MIDI)"),
    ("F12", "Show/hide the editor below (MIDI)"),
    ("Cmd+Alt+B", "Show/hide the clip browser"),
    ("Cmd+Alt+M", "Switch to the Mixer"),
    ("Cmd+D", "Duplicate selection after itself"),
    ("Cmd+E", "Split"),
    ("Cmd+J", "Consolidate"),
    ("Cmd+Shift+J", "Crop clips to the selection"),
    ("Cmd+I", "Insert silence"),
    ("Cmd+U", "Quantize"),
    ("Cmd+R", "Rename clip"),
    ("Cmd+Alt+F", "Create fades"),
    ("Cmd+Z", "Undo"),
    ("Cmd+Y", "Redo"),
    ("0", "Deactivate (mute) selected clips"),
    ("R", "Reverse selected audio clips"),
    ("Delete", "Delete"),
    ("Cmd+T", "New audio track below the selection"),
    ("Cmd+Shift+T", "New MIDI track below the selection"),
    ("Cmd+Alt+T", "New return track"),
    ("Cmd+Alt+D", "New drum kit track below the selection"),
    ("Cmd+Alt+I", "New track from the audio input that plays (armed and monitored)"),
    ("Cmd+G", "Group selected tracks"),
    ("Cmd+Shift+G", "Ungroup"),
    ("S", "Solo selected tracks"),
    ("C", "Arm selected tracks"),
    ("F1-F8", "Track 1–8 on/off"),
    ("Cmd+1", "Narrow grid"),
    ("Cmd+2", "Widen grid"),
    ("Cmd+4", "Snap to grid on/off"),
    ("B", "Draw mode on/off"),
    ("Alt+drag", "Move without snapping"),
    ("Cmd+drag", "Copy a clip"),
    ("+ / -", "Zoom in / out"),
    ("Z", "Zoom to selection / back"),
    ("X", "Zoom back"),
    ("Cmd+wheel", "Zoom at the pointer"),
];

#[cfg(test)]
mod tests {
    use super::*;

    const PC_CTRL: Modifiers = Modifiers { ctrl: true, command: true, ..Modifiers::NONE };

    fn app() -> SoundApp {
        let mut app = SoundApp::new(soundcraft_engine::demo::demo_engine(), None, crate::Services::default());
        app.ui.window = crate::MainWindow::Edit;
        app
    }

    /// Ctrl+T adds a stereo track right below the selected track, inside its group.
    #[test]
    fn ctrl_t_adds_a_stereo_track_into_the_selected_tracks_group() {
        let mut app = app();
        let first = app.engine.session().tracks[0].id;
        app.run("edit.select", json!({"tracks": [first.0]})).unwrap();
        assert!(handle(&mut app, Key::G, PC_CTRL, false));
        let group = app.engine.session().track(first).unwrap().folder.expect("grouped");
        app.run("edit.select", json!({"tracks": [first.0]})).unwrap();
        assert!(handle(&mut app, Key::T, PC_CTRL, false));
        let s = app.engine.session();
        let added = s.track(s.edit.selected_tracks[0]).unwrap();
        assert_eq!(added.folder, Some(group));
        assert_eq!(added.format, soundcraft_model::ChannelFormat::Stereo);
        assert_eq!(s.track_index(added.id), s.track_index(first).map(|i| i + 1));
    }

    /// Ctrl+Shift+G puts a group's tracks back and removes the group track.
    #[test]
    fn ctrl_shift_g_dissolves_the_group() {
        let mut app = app();
        let ids: Vec<u64> = app.engine.session().tracks.iter().take(2).map(|t| t.id.0).collect();
        app.run("edit.select", json!({"tracks": ids})).unwrap();
        let before = app.engine.session().tracks.len();
        assert!(handle(&mut app, Key::G, PC_CTRL, false));
        let group = app.engine.session().track(TrackId(ids[0])).unwrap().folder.unwrap();
        app.run("edit.select", json!({"tracks": [group.0]})).unwrap();
        assert!(handle(&mut app, Key::G, Modifiers { shift: true, ..PC_CTRL }, false));
        let s = app.engine.session();
        assert_eq!(s.tracks.len(), before);
        assert!(ids.iter().all(|t| s.track(TrackId(*t)).unwrap().folder.is_none()));
    }

    /// The classic scheme leaves every key to the classic handling.
    #[test]
    fn the_classic_scheme_claims_nothing() {
        let mut app = app();
        app.ui.key_scheme = KeyScheme::Classic;
        for (key, m) in [(Key::T, PC_CTRL), (Key::B, Modifiers::NONE), (Key::Tab, Modifiers::NONE)] {
            assert!(!handle(&mut app, key, m, false));
        }
    }

    /// Ctrl+4 flips snapping and B flips draw mode, both ways.
    #[test]
    fn snap_and_draw_toggle_back_and_forth() {
        let mut app = app();
        let snapped = app.engine.session().edit.edit_mode.is_grid();
        handle(&mut app, Key::Num4, PC_CTRL, false);
        assert_ne!(app.engine.session().edit.edit_mode.is_grid(), snapped);
        handle(&mut app, Key::Num4, PC_CTRL, false);
        assert_eq!(app.engine.session().edit.edit_mode.is_grid(), snapped);
        let tool = app.engine.session().edit.tool;
        handle(&mut app, Key::B, Modifiers::NONE, false);
        assert_ne!(app.engine.session().edit.tool, tool);
    }
}
