//! The session's musical scale: set, report, clear, and snap notes into it.
//!
//! The scale is saved with the session in `edit.values["scale.root"]` and the flag
//! `scale.kind.<id>`, so it needs no session-format change.
use super::{CommandSpec, always, bad, clip_id, str_param};
use crate::{Engine, Result, cmd};
use serde_json::{Value, json};
use soundcraft_midi::scale::{Scale, ScaleKind, parse_root, root_name};
use soundcraft_model::{ClipContent, Session};

const ROOT_KEY: &str = "scale.root";
const KIND_PREFIX: &str = "scale.kind.";

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            noundo "midi.scale",
            "Scale",
            [],
            None,
            "{root?: C|D♭|…|B or 0-11, kind?: major|minor|harmonic_minor|dorian|phrygian_dominant|… (see `kinds`)} (no params: report)",
            always,
            set_scale
        ),
        cmd!(noundo "midi.scale_off", "No Scale", [], None, "{}", always, scale_off),
        cmd!("midi.snap_to_scale", "Snap Notes to Scale", [], None, "{clip, indices?: [n]} (default: every note)", always, snap_to_scale),
    ]
}

/// The session's scale, if one is set.
pub fn session_scale(s: &Session) -> Option<Scale> {
    let root = s.edit.values.get(ROOT_KEY).copied().filter(|v| v.is_finite() && (0.0..12.0).contains(v))?;
    let kind = s.edit.flags.iter().find_map(|f| f.strip_prefix(KIND_PREFIX)).and_then(ScaleKind::parse)?;
    Some(Scale::new(root as u8, kind))
}

fn store(s: &mut Session, scale: Option<Scale>) {
    s.edit.flags.retain(|f| !f.starts_with(KIND_PREFIX));
    s.edit.values.remove(ROOT_KEY);
    if let Some(sc) = scale {
        s.edit.values.insert(ROOT_KEY.into(), f64::from(sc.root));
        s.edit.flags.insert(format!("{KIND_PREFIX}{}", sc.kind.id()));
    }
}

fn report(scale: Option<Scale>) -> Value {
    let kinds: Vec<&str> = ScaleKind::all().map(ScaleKind::id).collect();
    match scale {
        Some(sc) => json!({
            "root": root_name(sc.root),
            "kind": sc.kind.id(),
            "name": sc.name(),
            "pitch_classes": sc.kind.intervals().iter().map(|i| root_name(sc.root + i)).collect::<Vec<_>>(),
            "kinds": kinds,
        }),
        None => json!({"root": null, "kind": null, "name": null, "kinds": kinds}),
    }
}

fn set_scale(e: &mut Engine, p: &Value) -> Result<Value> {
    let current = session_scale(e.session());
    let root = match p.get("root") {
        None => None,
        Some(Value::Number(n)) => Some(n.as_u64().filter(|n| *n < 12).ok_or_else(|| bad("midi.scale", "root must be 0-11"))? as u8),
        Some(Value::String(s)) => Some(parse_root(s).ok_or_else(|| bad("midi.scale", format!("unknown root `{s}`")))?),
        Some(_) => return Err(bad("midi.scale", "root must be a note name or 0-11")),
    };
    let kind = match str_param(p, "kind") {
        None => None,
        Some(k) => Some(ScaleKind::parse(k).ok_or_else(|| bad("midi.scale", format!("unknown scale kind `{k}`")))?),
    };
    if root.is_none() && kind.is_none() {
        return Ok(report(current));
    }
    let scale = Scale::new(root.or(current.map(|c| c.root)).unwrap_or(0), kind.or(current.map(|c| c.kind)).unwrap_or(ScaleKind::MAJOR));
    store(e.session_mut(), Some(scale));
    Ok(report(Some(scale)))
}

fn scale_off(e: &mut Engine, _: &Value) -> Result<Value> {
    store(e.session_mut(), None);
    Ok(report(None))
}

fn snap_to_scale(e: &mut Engine, p: &Value) -> Result<Value> {
    let id = clip_id(p, "midi.snap_to_scale")?;
    let scale = session_scale(e.session()).ok_or_else(|| bad("midi.snap_to_scale", "no scale is set (midi.scale)"))?;
    let only: Option<Vec<usize>> =
        p.get("indices").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_u64).filter_map(|i| usize::try_from(i).ok()).collect());
    let seq = match e.session_mut().find_clip_mut(id).map(|c| &mut c.content) {
        Some(ClipContent::Midi { sequence }) => sequence,
        Some(_) => return Err(bad("midi.snap_to_scale", "not a MIDI clip")),
        None => return Err(bad("midi.snap_to_scale", "no such clip")),
    };
    let mut moved = 0;
    for (i, n) in seq.notes.iter_mut().enumerate() {
        if only.as_ref().is_none_or(|o| o.contains(&i)) {
            let to = scale.snap(n.pitch);
            if to != n.pitch {
                n.pitch = to;
                moved += 1;
            }
        }
    }
    seq.sort();
    Ok(json!({"moved": moved, "scale": scale.name()}))
}
