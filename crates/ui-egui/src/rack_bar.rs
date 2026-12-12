//! The menu bar as a rack rail, for the Vintage palette: a dark brushed rail with screwed ears,
//! a stamped metal nameplate for the app menu, engraved letter-spaced menu names that light up
//! amber when open, lamp keys for the Arrangement/Mixer switch and a recessed amber display for
//! the session name. Other palettes keep the plain menu bar in `menus.rs`. Every colour comes
//! from [`Hardware`] and [`Tokens`].

use crate::hardware;
use crate::theme::{Hardware, Tokens, bold};
use crate::widgets::{rounded_vgradient, shade, vgradient};
use egui::text::{LayoutJob, TextWrapping};
use egui::{Color32, FontId, InnerResponse, Painter, Pos2, Rect, Response, Sense, Stroke, StrokeKind, TextFormat, Ui, Vec2, pos2, vec2};
use std::sync::Arc;

/// The rail's height, taller than the plain bar so the hardware has room to breathe.
pub const HEIGHT: f32 = 30.0;
/// Width of each screwed rack ear at the rail's ends.
pub const EAR: f32 = 20.0;
/// Extra spacing between engraved capitals.
const TRACKING: f32 = 1.3;

/// Lay `text` out on one line in `font` with engraved tracking.
fn tracked(p: &Painter, text: &str, font: FontId, tracking: f32, max_width: f32) -> Arc<egui::Galley> {
    let mut job = LayoutJob::single_section(
        text.to_owned(),
        TextFormat { font_id: font, color: Color32::WHITE, extra_letter_spacing: tracking, ..Default::default() },
    );
    job.wrap = TextWrapping::truncate_at_width(max_width.max(1.0));
    p.layout_job(job)
}

/// `galley` cut into the metal: a dark cut above, a lit lip below, filled with `ink`.
fn engrave(p: &Painter, at: Pos2, galley: &Arc<egui::Galley>, ink: Color32, hw: &Hardware) {
    p.galley_with_override_text_color(at + vec2(0.0, -0.8), galley.clone(), hw.engrave_shadow);
    p.galley_with_override_text_color(at + vec2(0.0, 0.8), galley.clone(), hw.engrave_lip);
    p.galley_with_override_text_color(at, galley.clone(), ink);
}

/// The rail behind the whole bar: brushed metal, a bevel on top, a groove along the bottom where
/// it meets the transport below, and a screwed ear at each end.
pub fn backdrop(p: &Painter, r: Rect, hw: &Hardware) {
    vgradient(p, r, hw.rail[0], hw.rail[1]);
    hardware::grain(p, r, hw, 31);
    p.hline(r.x_range(), r.min.y + 0.5, Stroke::new(1.0, Color32::from_white_alpha(20)));
    p.hline(r.x_range(), r.max.y - 1.5, Stroke::new(1.0, Color32::from_black_alpha(210)));
    p.hline(r.x_range(), r.max.y - 0.5, Stroke::new(1.0, hw.engrave_lip));
    for (n, x) in [(0u32, r.min.x), (1, r.max.x - EAR)] {
        let ear = Rect::from_min_size(pos2(x, r.min.y + 1.0), vec2(EAR, r.height() - 3.0));
        vgradient(p, ear, shade(hw.faceplate[0], 0.06), hw.faceplate[1]);
        hardware::grain(p, ear, hw, 7 + n);
        let seam = if n == 0 { ear.max.x } else { ear.min.x };
        p.vline(seam - 0.5, ear.y_range(), Stroke::new(1.0, Color32::from_black_alpha(190)));
        p.vline(seam + 0.5, ear.y_range(), Stroke::new(1.0, hw.engrave_lip));
        hardware::screw(p, ear.center(), 3.6, hardware::screw_turn(40 + n), hw);
    }
}

/// An engraved divider between groups on the rail.
pub fn divider(ui: &mut Ui, hw: &Hardware) {
    let (r, _) = ui.allocate_exact_size(vec2(6.0, HEIGHT - 12.0), Sense::hover());
    let x = r.center().x;
    ui.painter().vline(x - 0.5, r.y_range(), Stroke::new(1.0, Color32::from_black_alpha(170)));
    ui.painter().vline(x + 0.5, r.y_range(), Stroke::new(1.0, hw.engrave_lip));
}

/// A top-level menu: its name engraved in capitals, lit amber in a sunken well while open. The
/// button keeps `label` as written for its accessible name.
pub fn menu_button<R>(ui: &mut Ui, label: &str, hw: &Hardware, content: impl FnOnce(&mut Ui) -> R) -> InnerResponse<Option<R>> {
    let t = Tokens::current();
    let galley = tracked(ui.painter(), &label.to_uppercase(), bold(10.5), TRACKING, f32::INFINITY);
    let size = vec2(galley.size().x + 14.0, HEIGHT - 8.0);
    // The button's own lettering is clear: it only sizes the hit area and names the control.
    let button = egui::Button::new(egui::RichText::new(label).size(9.0).color(Color32::TRANSPARENT)).frame(false).min_size(size);
    let (resp, inner) = egui::containers::menu::MenuButton::from_button(button).ui(ui, content);
    let open = inner.is_some();
    let r = Rect::from_center_size(resp.rect.center(), size);
    let p = ui.painter();
    if open {
        hardware::well(p, r, t.counter_bg, hw);
        hardware::glow(p, r.center(), r.width() * 0.55, t.counter_text.gamma_multiply(0.16));
    } else if resp.hovered() {
        p.rect_filled(r, 3.0, Color32::from_white_alpha(8));
    }
    let ink = if open {
        t.counter_text
    } else if resp.hovered() {
        t.text
    } else {
        hw.knob_scale
    };
    let at = r.center() - galley.size() * 0.5 + vec2(TRACKING * 0.5, 0.5);
    if open {
        p.galley_with_override_text_color(at, galley, ink);
    } else {
        engrave(p, at, &galley, ink, hw);
    }
    focus_ring(p, &resp, r, &t);
    InnerResponse::new(inner.map(|i| i.inner), resp)
}

/// The app menu as a stamped, screwed-on metal nameplate carrying the product name.
pub fn nameplate<R>(ui: &mut Ui, label: &str, hw: &Hardware, content: impl FnOnce(&mut Ui) -> R) -> InnerResponse<Option<R>> {
    let t = Tokens::current();
    let galley = tracked(ui.painter(), &label.to_uppercase(), bold(11.5), 2.2, f32::INFINITY);
    let size = vec2(galley.size().x + 30.0, HEIGHT - 9.0);
    let button = egui::Button::new(egui::RichText::new(label).size(9.0).color(Color32::TRANSPARENT)).frame(false).min_size(size);
    let (resp, inner) = egui::containers::menu::MenuButton::from_button(button).ui(ui, content);
    let open = inner.is_some();
    let r = Rect::from_center_size(resp.rect.center(), size);
    let p = ui.painter();
    p.rect_filled(r.translate(vec2(0.0, 1.2)), 2.5, Color32::from_black_alpha(170));
    let [top, bottom] = hw.plate;
    let (top, bottom) = if resp.hovered() || open { (shade(top, 0.06), shade(bottom, 0.06)) } else { (top, bottom) };
    rounded_vgradient(p, r, 2.5, top, bottom);
    // Brushed: fine light and dark streaks along the plate.
    for i in 0..((r.height() - 2.0) as u32) {
        let y = r.min.y + 1.5 + i as f32;
        let a = if i % 3 == 0 {
            Color32::from_white_alpha(26)
        } else if i % 3 == 1 {
            Color32::from_black_alpha(12)
        } else {
            continue;
        };
        p.hline(r.min.x + 2.0..=r.max.x - 2.0, y, Stroke::new(0.5, a));
    }
    p.hline(r.min.x + 2.0..=r.max.x - 2.0, r.min.y + 0.8, Stroke::new(1.0, Color32::from_white_alpha(120)));
    p.rect_stroke(r, 2.5, Stroke::new(1.0, Color32::from_black_alpha(130)), StrokeKind::Inside);
    for (n, x) in [(0u32, r.min.x + 6.5), (1, r.max.x - 6.5)] {
        hardware::screw(p, pos2(x, r.center().y), 2.4, hardware::screw_turn(60 + n), hw);
    }
    // Stamped lettering: pressed in, so lit below and shadowed above.
    let at = r.center() - galley.size() * 0.5 + vec2(1.1, 0.5);
    p.galley_with_override_text_color(at + vec2(0.0, 0.9), galley.clone(), Color32::from_white_alpha(110));
    p.galley_with_override_text_color(at, galley, if open { t.accent_dark } else { hw.plate_ink });
    focus_ring(p, &resp, r, &t);
    InnerResponse::new(inner.map(|i| i.inner), resp)
}

/// One lamp key of the Arrangement/Mixer pair: lit amber with `icon` dark on it when `on`.
pub fn view_key(ui: &mut Ui, icon: &str, on: bool, tip: &str, hw: &Hardware) -> Response {
    let t = Tokens::current();
    let (r, resp) = ui.allocate_exact_size(vec2(28.0, HEIGHT - 10.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), on, tip));
    let key = r.shrink2(vec2(1.5, 0.0));
    let pressed = resp.is_pointer_button_down_on();
    let p = ui.painter();
    let ink = hardware::lamp_key(p, key, hardware::KeyState { on, hovered: resp.hovered(), pressed }, t.accent, [t.text_dark, t.text_dim], hw);
    let s = key.height() * 0.72;
    crate::icons::draw(p, Rect::from_center_size(key.center(), Vec2::splat(s)), icon, ink);
    focus_ring(p, &resp, key, &t);
    resp.on_hover_text(tip)
}

/// A sunken well that holds the lamp keys, sized for `keys` of them.
pub fn key_well(ui: &mut Ui, keys: usize, hw: &Hardware) -> Rect {
    let r = Rect::from_min_size(ui.cursor().min + vec2(-3.0, 3.0), vec2(28.0 * keys as f32 + 6.0, HEIGHT - 8.0 - 3.0));
    hardware::well(ui.painter(), r, Tokens::current().counter_bg, hw);
    r
}

/// The session display at the right of the rail: amber lettering in a recessed window, a jewel
/// lamp lit while there are unsaved changes, and the window in front engraved beside it.
/// `title` is the whole text read out to assistive technology.
pub fn display(ui: &mut Ui, name: &str, dirty: bool, mode: &str, hw: &Hardware) {
    let t = Tokens::current();
    let p = ui.painter().clone();
    let mode_galley = tracked(&p, &mode.to_uppercase(), bold(9.5), TRACKING, f32::INFINITY);
    let room = ui.available_width() - mode_galley.size().x - 12.0;
    let shown = if dirty { format!("{name} *") } else { name.to_owned() };
    let name_galley = tracked(&p, &shown, FontId::monospace(12.0), 0.4, (room - 34.0).clamp(20.0, 360.0));
    let well_w = name_galley.size().x + 34.0;
    let (r, resp) = ui.allocate_exact_size(vec2(well_w + mode_galley.size().x + 12.0, HEIGHT - 8.0), Sense::hover());
    let title = if dirty { format!("{name} * — {mode}") } else { format!("{name} — {mode}") };
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &title));
    // From right to left: the engraved window name, then the display window.
    let mode_at = pos2(r.max.x - mode_galley.size().x - 2.0, r.center().y - mode_galley.size().y * 0.5 + 0.5);
    engrave(&p, mode_at, &mode_galley, hw.knob_scale, hw);
    let well = Rect::from_min_max(r.min, pos2(r.min.x + well_w, r.max.y));
    hardware::well(&p, well, t.counter_bg, hw);
    // A faint backlight behind the glass, then a reflection across its top half.
    hardware::glow(&p, well.center(), well.width() * 0.5, t.counter_text.gamma_multiply(0.06));
    let lamp = pos2(well.min.x + 10.0, well.center().y);
    hardware::jewel(&p, lamp, 3.0, dirty, t.counter_text, hw);
    let at = pos2(well.min.x + 20.0, well.center().y - name_galley.size().y * 0.5);
    p.galley_with_override_text_color(at, name_galley, t.counter_text);
    let glass = Rect::from_min_max(well.min + vec2(2.0, 2.0), pos2(well.max.x - 2.0, well.center().y));
    vgradient(&p, glass, Color32::from_white_alpha(10), Color32::TRANSPARENT);
    resp.on_hover_text(title);
}

fn focus_ring(p: &Painter, resp: &Response, r: Rect, t: &Tokens) {
    if resp.has_focus() {
        p.rect_stroke(r.expand(1.5), 4.0, Stroke::new(1.5, t.accent), StrokeKind::Outside);
    }
}
