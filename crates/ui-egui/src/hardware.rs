//! Painted studio hardware for the Vintage palette: knurled knobs with printed scales, lamp keys,
//! jewel lamps, grip-lined fader caps, backlit needle meters, segment ladders, enamel faceplates
//! with screws and engraved lettering, and walnut side cheeks. Everything is drawn from meshes and
//! strokes, every colour comes from [`Hardware`]; nothing is loaded from outside.

use crate::theme::Hardware;
use crate::widgets::shade;
use egui::{Align2, Color32, FontId, Mesh, Painter, Pos2, Rect, Stroke, Vec2, pos2, vec2};
use std::f32::consts::{PI, TAU};

/// Where the light comes from: up and to the left, as on a lit studio desk.
const LIGHT: Vec2 = Vec2 { x: -0.45, y: -0.89 };

/// A cheap, stable pseudo-random value in 0..1 for `n` (grain and wood figure).
fn hash(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.0
}

/// A disc lit from [`LIGHT`]: `lit` on the side facing the light, `dark` on the far side.
pub fn shaded_disc(p: &Painter, c: Pos2, r: f32, [lit, dark]: [Color32; 2]) {
    if r <= 0.5 {
        return;
    }
    let n = (r * 1.6).clamp(20.0, 64.0) as u32;
    let mut mesh = Mesh::default();
    mesh.colored_vertex(c, lit.lerp_to_gamma(dark, 0.5));
    for i in 0..=n {
        let a = TAU * i as f32 / n as f32;
        let d = vec2(a.cos(), a.sin());
        let k = (1.0 - d.dot(LIGHT)) * 0.5;
        mesh.colored_vertex(c + d * r, lit.lerp_to_gamma(dark, k));
        if i > 0 {
            mesh.add_triangle(0, i, i + 1);
        }
    }
    p.add(mesh);
    // A one-pixel anti-aliased rim keeps the mesh edge from looking jagged.
    p.circle_stroke(c, r - 0.4, Stroke::new(0.8, dark));
}

/// A soft round glow: `color` at the centre fading to nothing at radius `r`.
pub fn glow(p: &Painter, c: Pos2, r: f32, color: Color32) {
    let n = 40;
    let mut mesh = Mesh::default();
    mesh.colored_vertex(c, color);
    for i in 0..=n {
        let a = TAU * i as f32 / n as f32;
        mesh.colored_vertex(c + vec2(a.cos(), a.sin()) * r, Color32::TRANSPARENT);
        if i > 0 {
            mesh.add_triangle(0, i, i + 1);
        }
    }
    p.add(mesh);
}

/// A rounded halo around `r`, `color` at the edge fading out over `spread` points.
fn halo(p: &Painter, r: Rect, spread: f32, color: Color32) {
    let steps = 5;
    for i in (1..=steps).rev() {
        let k = i as f32 / steps as f32;
        p.rect_filled(r.expand(spread * k), 3.0 + spread * k, color.gamma_multiply((1.0 - k) * 0.5 + 0.08));
    }
}

/// Enamel faceplate filling `r`: shaded top to bottom, with a fine horizontal grain. `seed`
/// varies the grain from panel to panel.
pub fn faceplate(p: &Painter, r: Rect, hw: &Hardware, seed: u32) {
    crate::widgets::vgradient(p, r, hw.faceplate[0], hw.faceplate[1]);
    grain(p, r, hw, seed);
}

/// The fine horizontal brushed grain of a metal face over `r`; `seed` varies it.
pub fn grain(p: &Painter, r: Rect, hw: &Hardware, seed: u32) {
    let mut mesh = Mesh::default();
    let mut y = r.min.y;
    let mut i = seed.wrapping_mul(7919);
    while y < r.max.y {
        let h = 1.0 + hash(i) * 1.5;
        let k = hash(i ^ 0xA5A5);
        if k > 0.35 {
            let band = Rect::from_x_y_ranges(r.x_range(), y..=(y + h * 0.5).min(r.max.y));
            let c = if k > 0.7 { hw.grain } else { Color32::from_black_alpha(hw.grain.a() / 2) };
            let v = mesh.vertices.len() as u32;
            for q in [band.left_top(), band.right_top(), band.left_bottom(), band.right_bottom()] {
                mesh.colored_vertex(q, c);
            }
            mesh.add_triangle(v, v + 1, v + 2);
            mesh.add_triangle(v + 1, v + 2, v + 3);
        }
        y += h;
        i = i.wrapping_add(1);
    }
    p.add(mesh);
}

/// A recessed well cut into a faceplate: darker inside, a shadow under its top edge and a lit lip
/// along its bottom.
pub fn well(p: &Painter, r: Rect, fill: Color32, hw: &Hardware) {
    p.rect_filled(r, 3.0, fill);
    crate::widgets::vgradient(
        p,
        Rect::from_x_y_ranges(r.x_range(), r.min.y..=r.min.y + 5.0).shrink2(vec2(1.0, 0.0)),
        Color32::from_black_alpha(70),
        Color32::TRANSPARENT,
    );
    p.rect_stroke(r, 3.0, Stroke::new(1.0, Color32::from_black_alpha(150)), egui::StrokeKind::Inside);
    p.hline(r.min.x + 3.0..=r.max.x - 3.0, r.max.y + 0.5, Stroke::new(1.0, hw.engrave_lip));
}

/// A screw slot's angle for screw number `n`, so neighbouring screws don't all line up.
pub fn screw_turn(n: u32) -> f32 {
    hash(n) * PI
}

/// A slotted screw head at `c`; `turn` (radians) sets the slot's angle so screws don't all line up.
pub fn screw(p: &Painter, c: Pos2, r: f32, turn: f32, hw: &Hardware) {
    p.circle_filled(c + vec2(0.0, 0.8), r + 0.8, Color32::from_black_alpha(110));
    shaded_disc(p, c, r, hw.screw);
    let d = vec2(turn.cos(), turn.sin()) * (r * 0.78);
    p.line_segment([c - d, c + d], Stroke::new((r * 0.32).max(1.0), hw.screw_slot));
    p.circle_filled(c + LIGHT * r * 0.45, r * 0.22, Color32::from_white_alpha(70));
}

/// Lettering engraved into a faceplate and filled with `ink`: a dark cut above and a lit lip below.
pub fn engraved(p: &Painter, pos: Pos2, align: Align2, text: &str, font: FontId, ink: Color32, hw: &Hardware) -> Rect {
    p.text(pos + vec2(0.0, -0.8), align, text, font.clone(), hw.engrave_shadow);
    p.text(pos + vec2(0.0, 0.8), align, text, font.clone(), hw.engrave_lip);
    p.text(pos, align, text, font, ink)
}

/// A blank rack panel filling `r`: darker enamel with a screw in each corner and rows of vent slots
/// down its middle, so empty rack space reads as hardware rather than a hole.
pub fn blank_plate(p: &Painter, r: Rect, hw: &Hardware, seed: u32) {
    let mut plate = *hw;
    plate.faceplate = plate.faceplate.map(|c| shade(c, -0.35));
    faceplate(p, r, &plate, seed);
    p.rect_stroke(r.shrink(0.5), 2.0, Stroke::new(1.0, Color32::from_black_alpha(140)), egui::StrokeKind::Inside);
    for (n, (x, y)) in
        [(r.min.x + 9.0, r.min.y + 9.0), (r.max.x - 9.0, r.min.y + 9.0), (r.min.x + 9.0, r.max.y - 9.0), (r.max.x - 9.0, r.max.y - 9.0)]
            .into_iter()
            .enumerate()
    {
        screw(p, pos2(x, y), 3.0, screw_turn(seed + n as u32), hw);
    }
    if r.width() < 60.0 || r.height() < 80.0 {
        return;
    }
    let slot_w = (r.width() - 60.0).min(220.0);
    let mut y = r.center().y - 60.0;
    for _ in 0..9 {
        let s = Rect::from_center_size(pos2(r.center().x, y), vec2(slot_w, 4.0));
        p.rect_filled(s, 2.0, Color32::from_black_alpha(190));
        p.hline(s.min.x + 2.0..=s.max.x - 2.0, s.max.y + 0.5, Stroke::new(1.0, hw.engrave_lip));
        y += 15.0;
    }
}

/// A walnut side cheek filling `r`: an oiled wood face with a wavy grain running down it.
pub fn walnut(p: &Painter, r: Rect, hw: &Hardware, seed: u32) {
    let mut mesh = Mesh::default();
    let v = 0u32;
    let [light, dark] = hw.walnut;
    for (q, c) in [(r.left_top(), dark), (r.right_top(), shade(light, 0.04)), (r.left_bottom(), dark), (r.right_bottom(), light)] {
        mesh.colored_vertex(q, c);
    }
    mesh.add_triangle(v, v + 1, v + 2);
    mesh.add_triangle(v + 1, v + 2, v + 3);
    p.add(mesh);
    let lines = (r.width() / 1.6).max(3.0) as u32;
    for i in 0..lines {
        let x0 = r.min.x + (i as f32 + 0.5) * r.width() / lines as f32;
        let amp = 0.6 + hash(seed ^ i) * 1.8;
        let freq = 0.012 + hash(seed.wrapping_add(i * 31)) * 0.02;
        let phase = hash(i.wrapping_mul(97) ^ seed) * TAU;
        let pts: Vec<Pos2> = (0..=((r.height() / 8.0) as u32).max(2))
            .map(|k| {
                let y = r.min.y + k as f32 * 8.0;
                pos2(x0 + (y * freq + phase).sin() * amp, y.min(r.max.y))
            })
            .collect();
        let alpha = 0.4 + hash(i ^ 0x55) * 0.6;
        p.add(egui::Shape::line(pts, Stroke::new(0.6 + hash(i) * 0.8, hw.walnut_grain.gamma_multiply(alpha))));
    }
    // Rounded, oiled edges: a highlight on the lit side, a shadow on the far one.
    p.vline(r.min.x + 0.5, r.y_range(), Stroke::new(1.0, Color32::from_black_alpha(160)));
    p.vline(r.min.x + 1.5, r.y_range(), Stroke::new(1.0, Color32::from_white_alpha(22)));
    p.vline(r.max.x - 0.5, r.y_range(), Stroke::new(1.0, Color32::from_black_alpha(160)));
}

/// The printed scale round a knob: `ticks` marks over the sweep, the ends and centre longer.
pub fn knob_scale(p: &Painter, c: Pos2, r: f32, start: f32, sweep: f32, ticks: u32, hw: &Hardware) {
    for i in 0..=ticks {
        let k = i as f32 / ticks as f32;
        let a = start + sweep * k;
        let d = vec2(a.cos(), a.sin());
        let major = i == 0 || i == ticks || i * 2 == ticks;
        let len = if major { 4.0 } else { 2.5 };
        p.line_segment([c + d * (r + 2.0), c + d * (r + 2.0 + len)], Stroke::new(if major { 1.4 } else { 1.0 }, hw.knob_scale));
    }
}

/// A knurled knob at `c`, `r` across its skirt, its pointer at angle `at` (radians, 0 = right,
/// clockwise in screen space). The knurl turns with the pointer.
pub fn knob(p: &Painter, c: Pos2, r: f32, at: f32, hw: &Hardware) {
    glow(p, c + vec2(r * 0.12, r * 0.28), r * 1.35, Color32::from_black_alpha(150));
    shaded_disc(p, c, r, hw.knob_skirt);
    let ridges = ((r * 1.6) as u32).clamp(16, 40);
    for i in 0..ridges {
        let a = at + TAU * i as f32 / ridges as f32;
        let d = vec2(a.cos(), a.sin());
        p.line_segment([c + d * (r * 0.78), c + d * (r - 0.8)], Stroke::new(1.0, hw.knob_knurl));
    }
    let cap = r * 0.72;
    p.circle_filled(c + vec2(0.0, 0.6), cap + 0.6, Color32::from_black_alpha(120));
    shaded_disc(p, c, cap, hw.knob_cap);
    glow(p, c + LIGHT * cap * 0.42, cap * 0.55, Color32::from_white_alpha(30));
    let d = vec2(at.cos(), at.sin());
    p.line_segment([c + d * (cap * 0.15), c + d * (r - 1.0)], Stroke::new((r * 0.13).clamp(1.5, 2.5), hw.knob_index));
}

/// How a key is being handled this frame.
#[derive(Clone, Copy, Default)]
pub struct KeyState {
    pub on: bool,
    pub hovered: bool,
    pub pressed: bool,
}

/// A lamp key's face in `r`: a dark lens when off, lit through in `lamp` with a halo when on.
/// Sinks a point while pressed. Returns the colour to letter it in (`text_on` or `text_off`).
pub fn lamp_key(p: &Painter, r: Rect, key: KeyState, lamp: Color32, [text_on, text_off]: [Color32; 2], hw: &Hardware) -> Color32 {
    let KeyState { on, hovered, pressed } = key;
    if on {
        halo(p, r, 4.0, lamp.gamma_multiply(0.55));
    }
    p.rect_filled(r.translate(vec2(0.0, 1.0)), 3.5, Color32::from_black_alpha(140));
    p.rect_filled(r, 3.5, hw.vu_bezel);
    let face = r.shrink(1.5).translate(vec2(0.0, if pressed { 0.8 } else { 0.0 }));
    if on {
        let [top, bottom] = [shade(lamp, 0.32), shade(lamp, -0.12)];
        crate::widgets::rounded_vgradient(p, face, 2.5, top, bottom);
        glow(p, face.center(), face.width().max(face.height()) * 0.5, Color32::from_white_alpha(60));
    } else {
        let base = hw.lamp_off.lerp_to_gamma(lamp, 0.14);
        let base = if hovered { shade(base, 0.08) } else { base };
        crate::widgets::rounded_vgradient(p, face, 2.5, shade(base, 0.1), shade(base, -0.25));
    }
    p.hline(face.min.x + 2.0..=face.max.x - 2.0, face.min.y + 1.0, Stroke::new(1.0, Color32::from_white_alpha(if on { 120 } else { 28 })));
    if on { text_on } else { text_off }
}

/// A round jewel lamp at `c`: a faceted lens in `lamp` under a bright ring, lit when `on`.
pub fn jewel(p: &Painter, c: Pos2, r: f32, on: bool, lamp: Color32, hw: &Hardware) {
    if on {
        glow(p, c, r * 2.6, lamp.gamma_multiply(0.5));
    }
    shaded_disc(p, c, r + 1.5, hw.screw);
    let lens = if on { [shade(lamp, 0.45), shade(lamp, -0.1)] } else { [shade(lamp, -0.45), shade(lamp, -0.78)] };
    shaded_disc(p, c, r, lens);
    for i in 0..6 {
        let a = TAU * i as f32 / 6.0 + PI / 6.0;
        p.line_segment([c, c + vec2(a.cos(), a.sin()) * r * 0.9], Stroke::new(0.6, Color32::from_black_alpha(if on { 50 } else { 70 })));
    }
    p.circle_filled(c + LIGHT * r * 0.4, r * 0.28, Color32::from_white_alpha(if on { 200 } else { 70 }));
}

/// A fader cap centred on `y` in `cap`: a cream moulded cap with grip ridges and a lit index line.
pub fn fader_cap(p: &Painter, cap: Rect, y: f32, index: Color32, hw: &Hardware) {
    p.rect_filled(cap.translate(vec2(1.0, 3.0)).expand(1.5), 4.0, Color32::from_black_alpha(110));
    p.rect_filled(cap, 3.5, hw.vu_bezel);
    let face = cap.shrink(1.0);
    crate::widgets::rounded_vgradient(p, face, 3.0, hw.fader_cap[0], hw.fader_cap[1]);
    // The cap is moulded: two slopes meeting at the index line, each shaded toward it.
    crate::widgets::vgradient(p, Rect::from_x_y_ranges(face.x_range(), face.min.y + 2.0..=y), Color32::TRANSPARENT, Color32::from_black_alpha(40));
    crate::widgets::vgradient(p, Rect::from_x_y_ranges(face.x_range(), y..=face.max.y - 2.0), Color32::from_white_alpha(50), Color32::TRANSPARENT);
    let ridge = |yy: f32| {
        p.hline(face.min.x + 2.0..=face.max.x - 2.0, yy, Stroke::new(1.0, hw.fader_grip));
        p.hline(face.min.x + 2.0..=face.max.x - 2.0, yy + 1.0, Stroke::new(1.0, Color32::from_white_alpha(90)));
    };
    let mut yy = face.min.y + 4.0;
    while yy < y - 4.0 {
        ridge(yy);
        yy += 3.5;
    }
    let mut yy = y + 4.0;
    while yy < face.max.y - 4.0 {
        ridge(yy);
        yy += 3.5;
    }
    p.hline(face.min.x..=face.max.x, y, Stroke::new(2.0, index));
}

/// The slot a fader runs in: a dark cut with a shadowed far wall and a lit near lip.
pub fn fader_slot(p: &Painter, slot: Rect, hw: &Hardware) {
    p.rect_filled(slot.expand(1.5), 3.0, Color32::from_black_alpha(90));
    p.rect_filled(slot, 2.0, hw.vu_bezel);
    p.vline(slot.max.x + 1.5, slot.min.y..=slot.max.y, Stroke::new(1.0, hw.engrave_lip));
}

/// Needle angle range on a [`vu`] face: from -20 VU on the left to +3 on the right.
const VU_MARKS: [(f32, f32); 11] = [
    (-20.0, 0.0),
    (-10.0, 0.25),
    (-7.0, 0.37),
    (-5.0, 0.48),
    (-3.0, 0.6),
    (-2.0, 0.67),
    (-1.0, 0.74),
    (0.0, 0.8),
    (1.0, 0.87),
    (2.0, 0.93),
    (3.0, 1.0),
];

/// Where a VU reading (dB, 0 = reference level) sits on the scale, 0..1.
pub fn vu_pos(vu: f32) -> f32 {
    if !vu.is_finite() || vu <= VU_MARKS[0].0 {
        return 0.0;
    }
    for w in VU_MARKS.windows(2) {
        let ((d0, p0), (d1, p1)) = (w[0], w[1]);
        if vu <= d1 {
            return p0 + (vu - d0) / (d1 - d0) * (p1 - p0);
        }
    }
    1.0
}

/// A backlit needle meter in `r`: a cream face with a printed arc scale, a red zone above
/// reference level, and a needle at `pos` (0..1 along the scale). `label` is printed on the face.
pub fn vu(p: &Painter, r: Rect, pos: f32, label: &str, hw: &Hardware) {
    p.rect_filled(r.translate(vec2(0.0, 1.5)), 4.0, Color32::from_black_alpha(130));
    p.rect_filled(r, 4.0, hw.vu_bezel);
    let face = r.shrink(2.5);
    p.rect_filled(face, 2.5, hw.vu_face[1]);
    // Backlight: brightest just above the needle's pivot, falling off toward the bezel.
    let pivot = pos2(face.center().x, face.max.y + face.height() * 0.38);
    let pp = p.with_clip_rect(face.intersect(p.clip_rect()));
    glow(&pp, pos2(face.center().x, face.max.y - face.height() * 0.25), face.width() * 0.7, hw.vu_face[0]);
    glow(&pp, pos2(face.center().x, face.max.y - face.height() * 0.2), face.width() * 0.4, hw.vu_face[0]);
    let radius = face.height() * 1.05;
    let half = 0.42 + (face.width() / face.height() - 1.6).clamp(0.0, 1.0) * 0.12;
    let angle = |k: f32| -PI / 2.0 - half + 2.0 * half * k;
    let arc_pt = |k: f32, rr: f32| pivot + vec2(angle(k).cos(), angle(k).sin()) * rr;
    let red = vu_pos(0.0);
    let arc = |k0: f32, k1: f32, rr: f32| -> Vec<Pos2> { (0..=16).map(|i| arc_pt(k0 + (k1 - k0) * i as f32 / 16.0, rr)).collect() };
    pp.add(egui::Shape::line(arc(0.0, red, radius * 0.86), Stroke::new(1.0, hw.vu_ink)));
    pp.add(egui::Shape::line(arc(red, 1.0, radius * 0.86), Stroke::new(2.5, hw.vu_red)));
    let small = face.width() < 120.0;
    for (db, k) in VU_MARKS {
        let major = matches!(db as i32, -20 | -10 | -7 | -5 | -3 | 0 | 3);
        let ink = if db > 0.0 { hw.vu_red } else { hw.vu_ink };
        let len = if major { radius * 0.09 } else { radius * 0.05 };
        pp.line_segment([arc_pt(k, radius * 0.86), arc_pt(k, radius * 0.86 + len)], Stroke::new(1.0, ink));
        let show = if small { matches!(db as i32, -20 | -10 | -5 | 0 | 3) } else { major };
        if show && face.height() > 26.0 {
            let n = if db > 0.0 { format!("+{}", db as i32) } else { format!("{}", db.abs() as i32) };
            pp.text(arc_pt(k, radius * 0.86 + len + 4.5), Align2::CENTER_CENTER, n, crate::theme::bold(if small { 6.5 } else { 7.5 }), ink);
        }
    }
    pp.text(
        pos2(face.center().x, face.max.y - face.height() * 0.3),
        Align2::CENTER_CENTER,
        label,
        crate::theme::bold(if small { 7.5 } else { 9.0 }),
        hw.vu_ink,
    );
    let k = pos.clamp(-0.03, 1.03);
    let tip = arc_pt(k, radius * 0.95);
    pp.line_segment([pivot + (tip - pivot) * 0.45 + vec2(1.0, 1.2), tip + vec2(1.0, 1.2)], Stroke::new(1.0, Color32::from_black_alpha(60)));
    pp.line_segment([pivot + (tip - pivot) * 0.45, tip], Stroke::new(1.2, hw.vu_needle));
    // The pivot's cover plate along the bottom edge.
    let plate = Rect::from_x_y_ranges(face.x_range(), face.max.y - face.height() * 0.14..=face.max.y);
    crate::widgets::vgradient(&pp, plate, shade(hw.vu_bezel, 0.18), hw.vu_bezel);
    // Glass: a faint reflection across the upper face.
    crate::widgets::vgradient(
        &pp,
        Rect::from_x_y_ranges(face.x_range(), face.min.y..=face.center().y),
        Color32::from_white_alpha(26),
        Color32::TRANSPARENT,
    );
}

/// A needle's position with meter ballistics: it moves toward `target` (0..1) over about 300 ms,
/// as a moving-coil meter does, and keeps its state in `ctx` under `id`.
pub fn ballistic(ctx: &egui::Context, id: egui::Id, target: f32) -> f32 {
    let now = ctx.input(|i| i.time);
    let (pos, at) = ctx.data(|d| d.get_temp::<(f32, f64)>(id)).unwrap_or((target, now));
    let dt = (now - at).clamp(0.0, 0.25) as f32;
    let k = 1.0 - (-dt / 0.09).exp();
    let next = pos + (target - pos) * k;
    ctx.data_mut(|d| d.insert_temp(id, (next, now)));
    if (next - target).abs() > 0.002 {
        ctx.request_repaint();
    }
    next
}

/// A segment ladder: a meter bar cut into lamps, lit up to `lit` (0..1) in `colour_at`'s colours,
/// the rest dimly showing their colour through.
pub fn segments(p: &Painter, bar: Rect, lit: f32, held: f32, colour_at: impl Fn(f32) -> Color32, hw: &Hardware) {
    let seg = 3.0;
    let gap = 1.0;
    let n = ((bar.height() + gap) / (seg + gap)).floor().max(1.0) as u32;
    let step = (bar.height() + gap) / n as f32;
    let held_i = (held * n as f32).ceil() as u32;
    let mut mesh = Mesh::default();
    for i in 0..n {
        let k0 = i as f32 / n as f32;
        let y1 = bar.max.y - i as f32 * step;
        let r = Rect::from_x_y_ranges(bar.x_range(), (y1 - step + gap)..=y1);
        let c = colour_at(k0 + 0.5 / n as f32);
        let on = k0 < lit || (held > 0.01 && i + 1 == held_i);
        let fill = if on { c } else { c.gamma_multiply(hw.segment_off) };
        let v = mesh.vertices.len() as u32;
        let top = if on { shade(fill, 0.25) } else { fill };
        for (q, col) in [(r.left_top(), top), (r.right_top(), top), (r.left_bottom(), fill), (r.right_bottom(), fill)] {
            mesh.colored_vertex(q, col);
        }
        mesh.add_triangle(v, v + 1, v + 2);
        mesh.add_triangle(v + 1, v + 2, v + 3);
    }
    p.add(mesh);
}

#[cfg(test)]
mod tests {
    use super::vu_pos;

    #[test]
    fn the_vu_scale_rises_with_level_and_puts_the_red_zone_above_reference() {
        let readings = [-30.0, -20.0, -10.0, -3.0, 0.0, 2.0, 3.0, 9.0];
        let pos: Vec<f32> = readings.iter().map(|&v| vu_pos(v)).collect();
        assert!(pos.windows(2).all(|w| w[0] <= w[1]), "{pos:?}");
        assert!(vu_pos(0.0) > 0.5 && vu_pos(0.0) < 1.0);
        assert!(vu_pos(f32::NAN) == 0.0 && vu_pos(f32::NEG_INFINITY) == 0.0);
    }
}
