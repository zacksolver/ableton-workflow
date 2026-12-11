//! The built-in Drum Kit's pads: `mix.kit_load_pad` decodes an audio file into a session source
//! and makes it what one pad plays, `mix.kit_load_folder` fills the pads from a folder's audio
//! files, `mix.kit_clear_pad` empties a pad and `mix.kit_pads` lists them. Pad `n` (1–16) plays on
//! MIDI note 35 + n, where pad controllers send their first bank by default. The audio is saved in
//! `Audio Files/` with the session like any other. A new kit track is
//! `track.new {kind: instrument, instrument: drum_kit}`.
use super::{CommandSpec, always, bad, has_selection, str_param, tracks_required};

use crate::{Engine, EngineError, Result, cmd};
use serde_json::{Value, json};
use soundcraft_model::kit::{KIT_PLUGIN, KitLayout, KitPad, PADS, layout_of};
use soundcraft_model::{Insert, TrackId, TrackKind};
use std::path::Path;

/// The note of pad 1.
const FIRST_NOTE: u64 = 36;
/// File endings `mix.kit_load_folder` tries; others in the folder are skipped.
const AUDIO_ENDINGS: [&str; 7] = ["wav", "aif", "aiff", "flac", "mp3", "ogg", "wave"];

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "mix.kit_load_pad",
            "Load Drum Kit Pad",
            [],
            None,
            "{track?, pad: 1-16, path, name?}: pad `pad` of an instrument track's Drum Kit (made its instrument if it is not already) plays the file → {track, pad, note, source, name}",
            has_selection,
            load_pad
        ),
        cmd!(
            "mix.kit_load_folder",
            "Load Drum Kit From Folder",
            [],
            None,
            "{track?, path, first_pad?: 1}: the audio files directly in the folder, by name, fill the pads from `first_pad` on (at most 16) → {track, pads: [{pad, note, name}], skipped: [file names]}",
            has_selection,
            load_folder
        ),
        cmd!("mix.kit_clear_pad", "Clear Drum Kit Pad", [], None, "{track?, pad: 1-16}: the pad plays nothing", has_selection, clear_pad),
        cmd!(query "mix.kit_pads", "Drum Kit Pads", [], None, "{track?} → {track, pads: [{pad, note, name, source}]} (loaded pads only)", always, pads),
    ]
}

/// The instrument track a kit command acts on.
fn kit_track(e: &Engine, id: &str, p: &Value) -> Result<TrackId> {
    let t = tracks_required(e, id, p)?.first().copied().ok_or_else(|| bad(id, "no track"))?;
    if e.session().track(t).map(|tr| tr.kind) != Some(TrackKind::Instrument) {
        return Err(bad(id, "only instrument tracks have a drum kit"));
    }
    Ok(t)
}

/// The 0-based pad from a 1–16 `pad` parameter.
fn pad_param(id: &str, p: &Value) -> Result<usize> {
    let n = p.get("pad").and_then(Value::as_u64).ok_or_else(|| bad(id, "`pad` (1-16) required"))?;
    usize::try_from(n).ok().filter(|n| (1..=PADS).contains(n)).map(|n| n - 1).ok_or_else(|| bad(id, "`pad` must be 1-16"))
}

/// Track `t`'s kit layout, making a Drum Kit its instrument first if it is something else.
fn ensure_kit(e: &mut Engine, id: &str, t: TrackId) -> Result<KitLayout> {
    let info = soundcraft_dsp::plugin_info(KIT_PLUGIN).ok_or_else(|| bad(id, "the drum kit is not available"))?;
    let tr = e.session_mut().track_mut(t).ok_or_else(|| bad(id, "no track"))?;
    if tr.instrument.as_ref().is_none_or(|i| i.plugin != KIT_PLUGIN) {
        let mut ins = Insert::new(KIT_PLUGIN);
        for pi in info.params {
            ins.params.insert(pi.id.to_string(), pi.default);
        }
        tr.instrument = Some(ins);
    }
    Ok(layout_of(tr.instrument.as_ref()))
}

fn store(e: &mut Engine, t: TrackId, kit: &KitLayout) {
    if let Some(ins) = e.session_mut().track_mut(t).and_then(|tr| tr.instrument.as_mut()) {
        ins.set_state_bytes(&kit.encode());
    }
}

/// A pad's name: the given one, else the file name without its ending.
fn pad_name(p: &Value, path: &Path) -> String {
    str_param(p, "name")
        .map(str::to_string)
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| path.file_stem().and_then(std::ffi::OsStr::to_str).unwrap_or("Pad").to_string())
}

fn pad_json(pad: usize, p: &KitPad) -> Value {
    json!({"pad": pad + 1, "note": FIRST_NOTE + pad as u64, "name": p.name, "source": p.source})
}

/// Decodes one file into a session source for a pad. Fails before touching the session.
fn decode(e: &mut Engine, path: &Path, name: String) -> Result<KitPad> {
    let bytes = crate::io::read_file(path)?;
    let file = path.file_name().and_then(std::ffi::OsStr::to_str).unwrap_or("Pad").to_string();
    let (src, _) = super::sampler::add_sample_source(e, &file, &bytes, path.to_str())?;
    Ok(KitPad { source: src.0, name })
}

/// The first pad of track `t`'s kit with nothing loaded (pad 1 when it is not a kit yet).
pub fn first_empty_pad(e: &Engine, t: TrackId) -> Option<usize> {
    layout_of(e.session().track(t).and_then(|tr| tr.instrument.as_ref())).pads.iter().position(Option::is_none)
}

/// Decodes `bytes` (a file called `file`) into pad `pad` (0-based) of track `t`'s Drum Kit, which
/// becomes its instrument if it is not already. Fails before touching the session.
pub(crate) fn attach_pad(e: &mut Engine, t: TrackId, pad: usize, file: &str, bytes: &[u8], path: Option<&str>) -> Result<Value> {
    let id = "mix.kit_load_pad";
    if e.session().track(t).map(|tr| tr.kind) != Some(TrackKind::Instrument) {
        return Err(bad(id, "only instrument tracks have a drum kit"));
    }
    if pad >= PADS {
        return Err(bad(id, "`pad` must be 1-16"));
    }
    let name = Path::new(file).file_stem().and_then(std::ffi::OsStr::to_str).unwrap_or("Pad").to_string();
    let (src, _) = super::sampler::add_sample_source(e, file, bytes, path)?;
    let entry = KitPad { source: src.0, name };
    let out = pad_json(pad, &entry);
    let mut kit = ensure_kit(e, id, t)?;
    if let Some(slot) = kit.pads.get_mut(pad) {
        *slot = Some(entry);
    }
    store(e, t, &kit);
    Ok(json!({"track": t, "pad": out["pad"], "note": out["note"], "source": out["source"], "name": out["name"]}))
}

fn load_pad(e: &mut Engine, p: &Value) -> Result<Value> {
    let id = "mix.kit_load_pad";
    let path = Path::new(str_param(p, "path").ok_or_else(|| bad(id, "`path` required"))?).to_path_buf();
    let pad = pad_param(id, p)?;
    let t = kit_track(e, id, p)?;
    let entry = decode(e, &path, pad_name(p, &path))?;
    let mut kit = ensure_kit(e, id, t)?;
    let out = pad_json(pad, &entry);
    if let Some(slot) = kit.pads.get_mut(pad) {
        *slot = Some(entry);
    }
    store(e, t, &kit);
    Ok(json!({"track": t, "pad": out["pad"], "note": out["note"], "source": out["source"], "name": out["name"]}))
}

fn load_folder(e: &mut Engine, p: &Value) -> Result<Value> {
    let id = "mix.kit_load_folder";
    let dir = Path::new(str_param(p, "path").ok_or_else(|| bad(id, "`path` required"))?).to_path_buf();
    let first = match p.get("first_pad") {
        None => 0,
        Some(_) => pad_param(id, &json!({"pad": p["first_pad"]}))?,
    };
    let t = kit_track(e, id, p)?;
    let audio = |f: &Path| f.extension().and_then(std::ffi::OsStr::to_str).is_some_and(|x| AUDIO_ENDINGS.contains(&x.to_ascii_lowercase().as_str()));
    let files: Vec<_> = crate::io::list_files(&dir)?.into_iter().filter(|f| audio(f)).collect();
    if files.is_empty() {
        return Err(EngineError::Io(format!("{}: no audio files in this folder", dir.display())));
    }
    // Decode first: a folder of unreadable files changes nothing.
    let mut loaded = Vec::new();
    let mut skipped = Vec::new();
    for f in files {
        if first + loaded.len() >= PADS {
            break;
        }
        let name = f.file_stem().and_then(std::ffi::OsStr::to_str).unwrap_or("Pad").to_string();
        match decode(e, &f, name) {
            Ok(entry) => loaded.push(entry),
            Err(_) => skipped.push(f.file_name().and_then(std::ffi::OsStr::to_str).unwrap_or_default().to_string()),
        }
    }
    if loaded.is_empty() {
        return Err(EngineError::Io(format!("{}: none of its audio files could be read", dir.display())));
    }
    let mut kit = ensure_kit(e, id, t)?;
    let mut pads = Vec::new();
    for (i, entry) in loaded.into_iter().enumerate() {
        pads.push(pad_json(first + i, &entry));
        if let Some(slot) = kit.pads.get_mut(first + i) {
            *slot = Some(entry);
        }
    }
    store(e, t, &kit);
    Ok(json!({"track": t, "pads": pads, "skipped": skipped}))
}

fn clear_pad(e: &mut Engine, p: &Value) -> Result<Value> {
    let id = "mix.kit_clear_pad";
    let pad = pad_param(id, p)?;
    let t = kit_track(e, id, p)?;
    let ins = e.session().track(t).and_then(|tr| tr.instrument.as_ref()).filter(|i| i.plugin == KIT_PLUGIN);
    if ins.is_none() {
        return Err(bad(id, "the track's instrument is not a drum kit"));
    }
    let mut kit = layout_of(ins);
    let had = kit.pads.get_mut(pad).and_then(Option::take);
    store(e, t, &kit);
    Ok(json!({"track": t, "pad": pad + 1, "cleared": had.map(|p| p.source)}))
}

fn pads(e: &mut Engine, p: &Value) -> Result<Value> {
    let id = "mix.kit_pads";
    let t = kit_track(e, id, p)?;
    let kit = layout_of(e.session().track(t).and_then(|tr| tr.instrument.as_ref()));
    let list: Vec<Value> = kit.pads.iter().enumerate().filter_map(|(i, p)| p.as_ref().map(|p| pad_json(i, p))).collect();
    Ok(json!({"track": t, "pads": list}))
}
