//! Photoshop-style `Type ▸ Match Font…` dialog + interactive on-canvas selection box:
//! - Draggable and 8-handle resizable selection box directly on the main document canvas.
//! - Drag inside the box to move it over any text, drag any of the 8 handles to resize it,
//!   or drag outside to draw a new box; releasing auto-scans installed fonts.
//! - Optional sample text input for pixel-to-pixel glyph matching (Khmer & Latin).
//! - Live rendered preview of the selected font + "Use this Font" button + Star (★) favorite toggle
//!   synced directly with `type.font.favorite` in the Font Picker.

use egui::{Align, Color32, CornerRadius, CursorIcon, Layout, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, TextureHandle, pos2, vec2};
use photocraft_color::{Color, PixelFormat};
use photocraft_doc::TextLayer;
use photocraft_geom::Affine;
use serde_json::{Map, Value, json};

use crate::canvas::ViewXform;
use crate::state::{DialogKind, Tool};
use crate::theme::Tokens;
use crate::{PhotocraftApp, icons, widgets};

pub const COMMAND: &str = "type.matchFont";
const MARK: &str = "__matchFont";
const HANDLE_SIZE: f32 = 8.0;
const HANDLE_HIT: f32 = 10.0;
const MIN_BOX_DOC: f64 = 12.0;

pub fn owns(f: &Map<String, Value>) -> bool {
    f.contains_key(MARK)
}

/// Where the dialog first opens: docked toward the right edge so the main canvas and the
/// Match Font selection box stay clearly visible, just like Photoshop.
pub fn first_place(fields: &Map<String, Value>, ctx: &egui::Context) -> Option<egui::Vec2> {
    owns(fields).then(|| vec2((ctx.content_rect().width() - 470.0).max(0.0), 96.0))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Handle {
    Move,
    NewBox,
    Nw,
    N,
    Ne,
    E,
    Se,
    S,
    Sw,
    W,
}

#[derive(Clone, Copy)]
struct CanvasDrag {
    handle: Handle,
    start_doc: [f64; 2],
    start_rect: [f64; 4],
    live_rect: [f64; 4],
}

#[derive(Clone)]
struct FontSampleCache {
    family: String,
    text: String,
    tex: TextureHandle,
    w: f32,
    h: f32,
}

fn sample_cache_id() -> egui::Id {
    egui::Id::unique("match-font-sample-preview")
}

fn canvas_drag_id() -> egui::Id {
    egui::Id::unique("match-font-canvas-drag")
}

fn default_box_for_doc(doc_w: f64, doc_h: f64) -> [f64; 4] {
    let w = (doc_w * 0.45).clamp(48.0_f64.min(doc_w), doc_w).round();
    let h = (doc_h * 0.18).clamp(32.0_f64.min(doc_h), doc_h).round();
    let x = ((doc_w - w) * 0.5).max(0.0).round();
    let y = ((doc_h - h) * 0.5).max(0.0).round();
    [x, y, w.max(1.0), h.max(1.0)]
}

fn read_box(f: &Map<String, Value>) -> Option<[f64; 4]> {
    let arr = f.get("__userRect").or_else(|| f.get("__crop"))?.as_array()?;
    let x = arr.first()?.as_f64()?;
    let y = arr.get(1)?.as_f64()?;
    let w = arr.get(2)?.as_f64()?;
    let h = arr.get(3)?.as_f64()?;
    if x.is_finite() && y.is_finite() && w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0 {
        Some([x, y, w, h])
    } else {
        None
    }
}

/// Opens the Match Font dialog with an initial on-canvas box (active selection or centered box)
/// and runs the initial font scan.
pub fn open(app: &mut PhotocraftApp) -> u64 {
    let mut f = Map::new();
    f.insert("__command".into(), json!(COMMAND));
    f.insert("__label".into(), json!(tl!("Match Font")));
    f.insert(MARK.into(), json!(true));
    f.insert("sampleText".into(), json!(""));
    f.insert("script".into(), json!("all"));

    run_scan(app, &mut f);
    if let Some(st) = app.session.active() {
        let b = st.doc.bounds();
        let doc_w = f64::from(b.width());
        let doc_h = f64::from(b.height());
        let is_full_doc = read_box(&f).is_none_or(|[_, _, w, h]| (w - doc_w).abs() < 2.0 && (h - doc_h).abs() < 2.0);
        if is_full_doc && doc_w > 16.0 && doc_h > 16.0 {
            let [x, y, w, h] = default_box_for_doc(doc_w, doc_h);
            f.insert("__userRect".into(), json!([x as i64, y as i64, w as i64, h as i64]));
            run_scan(app, &mut f);
        }
    }
    app.ui.open_dialog(DialogKind::Command, f)
}

fn run_scan(app: &mut PhotocraftApp, f: &mut Map<String, Value>) {
    let sample = f.get("sampleText").and_then(Value::as_str).unwrap_or("").to_string();
    let script = f.get("script").and_then(Value::as_str).unwrap_or("all").to_string();
    let mut params = json!({
        "sampleText": sample,
        "script": script,
        "limit": 24,
    });
    if let Some(rect) = f.get("__userRect").filter(|v| v.is_array()) {
        params["rect"] = rect.clone();
    }
    match app.session.execute(COMMAND, params) {
        Ok(res) => {
            f.remove("__error");
            if let Some(matches) = res.get("matches").cloned() {
                let cur = f.get("selectedFont").and_then(Value::as_str).map(ToOwned::to_owned);
                let first = matches.as_array().and_then(|a| a.first()).and_then(|m| m.get("family")).and_then(Value::as_str).map(ToOwned::to_owned);
                let still_present = cur
                    .as_deref()
                    .is_some_and(|c| matches.as_array().is_some_and(|a| a.iter().any(|m| m.get("family").and_then(Value::as_str) == Some(c))));
                if !still_present && let Some(top) = first {
                    f.insert("selectedFont".into(), json!(top));
                }
                f.insert("__matches".into(), matches);
            }
            if let Some(crop) = res.get("crop").cloned() {
                f.insert("__crop".into(), crop);
            }
            if let Some(weight) = res.get("weightHint").cloned() {
                f.insert("__weight".into(), weight);
            }
        }
        Err(e) => {
            f.insert("__error".into(), json!(e.to_string()));
        }
    }
}

fn handle_positions(r: Rect) -> [(Handle, Pos2); 8] {
    [
        (Handle::Nw, r.left_top()),
        (Handle::Ne, r.right_top()),
        (Handle::Se, r.right_bottom()),
        (Handle::Sw, r.left_bottom()),
        (Handle::N, pos2(r.center().x, r.top())),
        (Handle::S, pos2(r.center().x, r.bottom())),
        (Handle::W, pos2(r.left(), r.center().y)),
        (Handle::E, pos2(r.right(), r.center().y)),
    ]
}

fn hit_test(sel: Rect, p: Pos2) -> Handle {
    for (h, pos) in handle_positions(sel) {
        if (p - pos).length() <= HANDLE_HIT {
            return h;
        }
    }
    if sel.contains(p) {
        Handle::Move
    } else {
        Handle::NewBox
    }
}

fn cursor_for_handle(h: Handle) -> CursorIcon {
    match h {
        Handle::Nw | Handle::Se => CursorIcon::ResizeNwSe,
        Handle::Ne | Handle::Sw => CursorIcon::ResizeNeSw,
        Handle::N | Handle::S => CursorIcon::ResizeVertical,
        Handle::E | Handle::W => CursorIcon::ResizeHorizontal,
        Handle::Move => CursorIcon::Move,
        Handle::NewBox => CursorIcon::Crosshair,
    }
}

fn apply_drag(drag: CanvasDrag, cur_doc: [f64; 2], doc_w: f64, doc_h: f64) -> [f64; 4] {
    let min_w = MIN_BOX_DOC.min(doc_w);
    let min_h = MIN_BOX_DOC.min(doc_h);
    let dx = cur_doc[0] - drag.start_doc[0];
    let dy = cur_doc[1] - drag.start_doc[1];
    let [sx, sy, sw, sh] = drag.start_rect;
    let mut x0 = sx;
    let mut y0 = sy;
    let mut x1 = sx + sw;
    let mut y1 = sy + sh;

    match drag.handle {
        Handle::Move => {
            let nx = (sx + dx).clamp(0.0, (doc_w - sw).max(0.0));
            let ny = (sy + dy).clamp(0.0, (doc_h - sh).max(0.0));
            return [nx, ny, sw, sh];
        }
        Handle::NewBox => {
            let ax = drag.start_doc[0].clamp(0.0, doc_w);
            let ay = drag.start_doc[1].clamp(0.0, doc_h);
            let bx = cur_doc[0].clamp(0.0, doc_w);
            let by = cur_doc[1].clamp(0.0, doc_h);
            return [ax.min(bx), ay.min(by), (bx - ax).abs(), (by - ay).abs()];
        }
        Handle::Nw => {
            x0 = (sx + dx).clamp(0.0, (x1 - min_w).max(0.0));
            y0 = (sy + dy).clamp(0.0, (y1 - min_h).max(0.0));
        }
        Handle::N => {
            y0 = (sy + dy).clamp(0.0, (y1 - min_h).max(0.0));
        }
        Handle::Ne => {
            x1 = (sx + sw + dx).clamp((x0 + min_w).min(doc_w), doc_w);
            y0 = (sy + dy).clamp(0.0, (y1 - min_h).max(0.0));
        }
        Handle::E => {
            x1 = (sx + sw + dx).clamp((x0 + min_w).min(doc_w), doc_w);
        }
        Handle::Se => {
            x1 = (sx + sw + dx).clamp((x0 + min_w).min(doc_w), doc_w);
            y1 = (sy + sh + dy).clamp((y0 + min_h).min(doc_h), doc_h);
        }
        Handle::S => {
            y1 = (sy + sh + dy).clamp((y0 + min_h).min(doc_h), doc_h);
        }
        Handle::Sw => {
            x0 = (sx + dx).clamp(0.0, (x1 - min_w).max(0.0));
            y1 = (sy + sh + dy).clamp((y0 + min_h).min(doc_h), doc_h);
        }
        Handle::W => {
            x0 = (sx + dx).clamp(0.0, (x1 - min_w).max(0.0));
        }
    }
    [x0, y0, (x1 - x0).max(min_w), (y1 - y0).max(min_h)]
}

/// Interactive on-canvas Match Font box handler (called from `canvas.rs` while the Match Font
/// dialog is open). Lets the user move the box, resize any of its 8 handles, or draw a new box
/// directly on the full-size document canvas, and auto-scans on release.
pub(crate) fn canvas(app: &mut PhotocraftApp, ctx: &egui::Context, xf: &ViewXform, hover: Option<Pos2>, press: Option<Pos2>) {
    let Some((doc_w, doc_h)) = app.session.active().map(|st| (f64::from(st.doc.bounds().width()), f64::from(st.doc.bounds().height()))) else {
        return;
    };
    let Some(cur_box) = app.ui.dialogs.last().filter(|d| owns(&d.fields)).and_then(|d| read_box(&d.fields)) else {
        return;
    };
    let sel_screen = Rect::from_two_pos(
        xf.to_screen(cur_box[0] as f32, cur_box[1] as f32),
        xf.to_screen((cur_box[0] + cur_box[2]) as f32, (cur_box[1] + cur_box[3]) as f32),
    );

    let active_drag: Option<CanvasDrag> = ctx.data(|m| m.get_temp(canvas_drag_id()));
    let (primary_pressed, primary_down, latest_pos) = ctx.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down(), i.pointer.latest_pos()));

    // Start drag on fresh press over free canvas
    if active_drag.is_none()
        && primary_pressed
        && let Some(p) = press
    {
        let handle = hit_test(sel_screen, p);
        let doc_pt = xf.to_doc(p);
        let drag = CanvasDrag {
            handle,
            start_doc: doc_pt,
            start_rect: cur_box,
            live_rect: cur_box,
        };
        ctx.data_mut(|m| m.insert_temp(canvas_drag_id(), drag));
        ctx.set_cursor_icon(cursor_for_handle(handle));
        return;
    }

    // Update ongoing drag
    if let Some(mut drag) = active_drag {
        if primary_down {
            if let Some(p) = latest_pos {
                let doc_pt = xf.to_doc(p);
                drag.live_rect = apply_drag(drag, doc_pt, doc_w, doc_h);
                ctx.data_mut(|m| m.insert_temp(canvas_drag_id(), drag));
            }
            ctx.set_cursor_icon(cursor_for_handle(drag.handle));
        } else {
            // Pointer released: commit the new box and auto-scan fonts
            ctx.data_mut(|m| m.remove::<CanvasDrag>(canvas_drag_id()));
            let [x, y, w, h] = drag.live_rect;
            if w >= 8.0 && h >= 8.0 {
                let rect_json = json!([x.round() as i64, y.round() as i64, w.round() as i64, h.round() as i64]);
                if let Some(mut fields) = app.ui.dialogs.last().filter(|d| owns(&d.fields)).map(|d| d.fields.clone()) {
                    fields.insert("__userRect".into(), rect_json.clone());
                    fields.insert("__crop".into(), rect_json);
                    run_scan(app, &mut fields);
                    if let Some(d) = app.ui.dialogs.last_mut().filter(|d| owns(&d.fields)) {
                        d.fields = fields;
                    }
                }
            }
        }
        return;
    }

    // Hover cursor feedback over free canvas
    if let Some(p) = hover {
        let h = hit_test(sel_screen, p);
        ctx.set_cursor_icon(cursor_for_handle(h));
    }
}

/// Paints the Photoshop-style Match Font selection box (darkened outer scrim, crisp accent border,
/// 8 corner/edge resize handles, and pixel dimension badge) directly on the main canvas.
pub(crate) fn draw_canvas(app: &PhotocraftApp, painter: &egui::Painter, xf: &ViewXform) {
    let Some(dialog) = app.ui.dialogs.last().filter(|d| owns(&d.fields)) else {
        return;
    };
    let Some(st) = app.session.active() else {
        return;
    };

    let active_drag: Option<CanvasDrag> = painter.ctx().data(|m| m.get_temp(canvas_drag_id()));
    let Some([x, y, w, h]) = active_drag.map(|d| d.live_rect).or_else(|| read_box(&dialog.fields)) else {
        return;
    };
    if w <= 0.0 || h <= 0.0 {
        return;
    }

    let t = Tokens::get(painter.ctx());
    let img_rect = xf.doc_rect(st.doc.bounds());
    let sel = Rect::from_two_pos(xf.to_screen(x as f32, y as f32), xf.to_screen((x + w) as f32, (y + h) as f32));
    let clipped = sel.intersect(img_rect);

    // Subtle darkened scrim outside the selection box over the document
    if clipped.is_positive() {
        let scrim = Color32::from_black_alpha(110);
        painter.rect_filled(Rect::from_min_max(img_rect.min, pos2(img_rect.right(), clipped.top())), 0, scrim);
        painter.rect_filled(Rect::from_min_max(pos2(img_rect.left(), clipped.bottom()), img_rect.max), 0, scrim);
        painter.rect_filled(Rect::from_min_max(pos2(img_rect.left(), clipped.top()), pos2(clipped.left(), clipped.bottom())), 0, scrim);
        painter.rect_filled(Rect::from_min_max(pos2(clipped.right(), clipped.top()), pos2(img_rect.right(), clipped.bottom())), 0, scrim);
    }

    // Crisp outer shadow + accent border around selection box
    painter.rect_stroke(sel, 0, Stroke::new(3.0, Color32::from_black_alpha(150)), StrokeKind::Middle);
    painter.rect_stroke(sel, 0, Stroke::new(1.5, t.accent), StrokeKind::Middle);

    // 8 Photoshop-style resize handles (corners + edge midpoints)
    for (_, pos) in handle_positions(sel) {
        let hr = Rect::from_center_size(pos, vec2(HANDLE_SIZE, HANDLE_SIZE));
        painter.rect_filled(hr, 1, Color32::WHITE);
        painter.rect_stroke(hr, 1, Stroke::new(1.5, t.accent), StrokeKind::Outside);
    }

    // Compact size badge above top-left corner of the box
    let label = format!("{} × {} px", w.round() as i64, h.round() as i64);
    let galley = painter.layout_no_wrap(label, egui::FontId::proportional(11.0), Color32::WHITE);
    let badge_size = galley.size() + vec2(10.0, 4.0);
    let badge_pos = pos2(sel.left(), (sel.top() - badge_size.y - 6.0).max(img_rect.top() + 4.0));
    let badge_rect = Rect::from_min_size(badge_pos, badge_size);
    painter.rect_filled(badge_rect, CornerRadius::same(3), Color32::from_black_alpha(190));
    painter.galley(badge_pos + vec2(5.0, 2.0), galley, Color32::WHITE);
}

pub fn body(app: &mut PhotocraftApp, ui: &mut egui::Ui, f: &mut Map<String, Value>) {
    let t = Tokens::get(ui.ctx());
    ui.set_min_width(430.0);

    let mut trigger_scan = false;

    // 1. On-canvas hint + Reset Area button + detected crop info
    ui.horizontal(|ui| {
        ui.label(RichText::new(tl!("Drag or resize the box on the canvas over any text to match.")).size(11.0).color(t.text_dim));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::secondary_button(ui, tl!("Reset Area"), 78.0).clicked() {
                if let Some(st) = app.session.active() {
                    let b = st.doc.bounds();
                    let [x, y, w, h] = default_box_for_doc(f64::from(b.width()), f64::from(b.height()));
                    f.insert("__userRect".into(), json!([x as i64, y as i64, w as i64, h as i64]));
                } else {
                    f.remove("__userRect");
                }
                trigger_scan = true;
            }
        });
    });

    if let Some(crop_info) = f.get("__crop").and_then(Value::as_array).and_then(|a| {
        let w = a.get(2)?.as_i64()?;
        let h = a.get(3)?.as_i64()?;
        let weight = f.get("__weight").and_then(Value::as_str).unwrap_or("Regular");
        Some(format!("{w} × {h} px · {}", tl!(weight)))
    }) {
        ui.add_space(2.0);
        ui.label(RichText::new(crop_info).size(10.0).color(t.accent_text));
    }

    ui.add_space(6.0);

    // 2. Sample text input + Match button
    let mut sample = f.get("sampleText").and_then(Value::as_str).unwrap_or("").to_string();
    ui.horizontal(|ui| {
        ui.label(RichText::new(tl!("Sample Text:")).size(11.5).color(t.text));
        let resp = ui.add(
            egui::TextEdit::singleline(&mut sample)
                .desired_width(245.0)
                .hint_text(tl!("Type visible word (e.g. ផ្ទះលក់ / SALE)")),
        );
        if resp.changed() {
            f.insert("sampleText".into(), json!(sample));
        }
        if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            trigger_scan = true;
        }
        if widgets::secondary_button(ui, tl!("Match"), 64.0).clicked() {
            trigger_scan = true;
        }
    });

    ui.add_space(6.0);

    // 3. Script filter row: All Fonts / Khmer / Latin
    let mut script = f.get("script").and_then(Value::as_str).unwrap_or("all").to_string();
    ui.horizontal(|ui| {
        ui.label(RichText::new(tl!("Script:")).size(11.5).color(t.text));
        for (key, label) in [("all", tl!("All Fonts")), ("khmer", tl!("Khmer")), ("latin", tl!("Latin"))] {
            let active = script == key;
            let btn = egui::Button::new(RichText::new(label).size(11.0).color(if active { t.primary_text } else { t.text }))
                .fill(if active { t.primary_bg } else { t.card })
                .stroke(Stroke::new(1.0, if active { t.accent_border } else { t.card_border }))
                .corner_radius(CornerRadius::same(t.radius_sm.round() as u8));
            if ui.add(btn).clicked() && !active {
                script = key.to_string();
                f.insert("script".into(), json!(script));
                trigger_scan = true;
            }
        }
    });

    if trigger_scan {
        run_scan(app, f);
    }

    if let Some(err) = f.get("__error").and_then(Value::as_str) {
        ui.add_space(4.0);
        ui.label(RichText::new(err).size(11.0).color(t.danger));
    }

    // 4. Live Font Preview Card + "Use this Font" + Star button for the selected font
    let mut selected = f.get("selectedFont").and_then(Value::as_str).unwrap_or("").to_string();
    let sample_for_preview = f.get("sampleText").and_then(Value::as_str).unwrap_or("").trim().to_string();
    let mut toggle_fav: Option<String> = None;
    let mut use_now: Option<String> = None;

    if !selected.is_empty() {
        ui.add_space(6.0);
        let is_fav = app.session.prefs().type_.favorite_fonts.iter().any(|x| x == &selected);
        egui::Frame::NONE
            .fill(t.card)
            .stroke(Stroke::new(1.0, t.accent_border))
            .corner_radius(CornerRadius::same(t.radius_sm.round() as u8))
            .inner_margin(egui::Margin::symmetric(8, 6))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&selected).size(12.0).strong().color(t.text));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let use_btn = egui::Button::new(RichText::new(tl!("Use this Font")).size(11.0).strong().color(t.primary_text))
                            .fill(t.primary_bg)
                            .corner_radius(CornerRadius::same(t.radius_sm.round() as u8));
                        if ui.add(use_btn).clicked() {
                            use_now = Some(selected.clone());
                        }
                        let star_icon = if is_fav { "star-filled" } else { "star" };
                        let star_tip = if is_fav { tl!("Remove from Favorites") } else { tl!("Add to Favorites") };
                        if icons::button(ui, star_icon, 22.0, is_fav, star_tip).clicked() {
                            toggle_fav = Some(selected.clone());
                        }
                    });
                });
                ui.add_space(4.0);
                let preview_text = if sample_for_preview.is_empty() {
                    if photocraft_engine::match_font_cmds::is_khmer_font_name(&selected) {
                        format!("ផ្ទះនិងដីលក់ · {selected}")
                    } else {
                        format!("The quick brown fox · {selected}")
                    }
                } else {
                    sample_for_preview.clone()
                };
                draw_font_sample_preview(ui, &selected, &preview_text, &t);
            });
    }

    // 5. Ranked matching fonts list (each row has Star ★ toggle + click to preview)
    ui.add_space(8.0);
    ui.label(RichText::new(tl!("Matching Installed Fonts")).size(11.5).strong().color(t.text));
    ui.add_space(4.0);

    let matches: Vec<(String, u64, bool, String)> = f
        .get("__matches")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|m| {
                    let family = m.get("family")?.as_str()?.to_string();
                    let score = m.get("score").and_then(Value::as_u64).unwrap_or(0);
                    let is_khmer = m.get("isKhmer").and_then(Value::as_bool).unwrap_or(false);
                    let style = m.get("styleHint").and_then(Value::as_str).unwrap_or("").to_string();
                    Some((family, score, is_khmer, style))
                })
                .collect()
        })
        .unwrap_or_default();

    let favorites: Vec<String> = app.session.prefs().type_.favorite_fonts.clone();

    egui::Frame::NONE
        .fill(t.dock)
        .stroke(Stroke::new(1.0, t.card_border))
        .corner_radius(CornerRadius::same(t.radius_sm.round() as u8))
        .inner_margin(egui::Margin::same(6))
        .show(ui, |ui| {
            ScrollArea::vertical().id_salt("match_font_list").max_height(240.0).auto_shrink([false, false]).show(ui, |ui| {
                if matches.is_empty() {
                    ui.label(RichText::new(tl!("No matching fonts found.")).size(11.5).color(t.text_dim));
                    return;
                }
                let row_w = ui.available_width().max(300.0);
                for (family, score, is_khmer, style) in &matches {
                    let is_sel = selected == *family;
                    let is_fav = favorites.iter().any(|x| x == family);
                    let (rect, resp) = ui.allocate_exact_size(vec2(row_w, 34.0), Sense::click());
                    let fill = if is_sel {
                        t.accent_soft
                    } else if resp.hovered() {
                        t.hover
                    } else {
                        t.card
                    };
                    let stroke = if is_sel { Stroke::new(1.5, t.accent_border) } else { Stroke::new(1.0, t.card_border.gamma_multiply(0.5)) };
                    let r = CornerRadius::same(t.radius_sm.round() as u8);
                    ui.painter().rect_filled(rect, r, fill);
                    ui.painter().rect_stroke(rect, r, stroke, StrokeKind::Inside);

                    // Star button on left of each row
                    let star_rect = Rect::from_center_size(pos2(rect.left() + 16.0, rect.center().y), vec2(22.0, 22.0));
                    let star_resp = ui.interact(star_rect, ui.scope_id().with(("mf-star", family.as_str())), Sense::click());
                    if star_resp.hovered() {
                        ui.painter().rect_filled(star_rect, CornerRadius::same(3), t.hover);
                    }
                    let star_color = if is_fav { t.warning } else if star_resp.hovered() { t.text } else { t.text_faint };
                    icons::paint(ui, star_rect, if is_fav { "star-filled" } else { "star" }, 13.0, star_color);

                    let content_rect = Rect::from_min_max(pos2(star_rect.right() + 4.0, rect.top() + 3.0), pos2(rect.right() - 8.0, rect.bottom() - 3.0));
                    ui.scope_builder(egui::UiBuilder::new().max_rect(content_rect), |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(RichText::new(family).size(11.8).strong().color(if is_sel { t.text } else { t.text.gamma_multiply(0.95) }));
                                let tag = if *is_khmer { format!("Khmer · {style}") } else { style.clone() };
                                ui.label(RichText::new(tag).size(9.5).color(t.text_dim));
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(RichText::new(format!("{score}%")).size(11.5).strong().color(if is_sel { t.accent_text } else { t.text_dim }));
                            });
                        });
                    });

                    if star_resp.clicked() {
                        toggle_fav = Some(family.clone());
                    } else if resp.clicked() {
                        selected = family.clone();
                        f.insert("selectedFont".into(), json!(selected));
                    }
                    ui.add_space(3.0);
                }
            });
        });

    if let Some(fam) = toggle_fav {
        let _ = app.run("type.font.favorite", json!({ "family": fam }));
    }
    if let Some(fam) = use_now {
        let _ = apply_selected_font(app, &fam);
    }
}

/// Renders the sample text using the actual selected font via `photocraft_text`, cached per
/// `(family, text)` so it never re-rasterizes every frame.
fn draw_font_sample_preview(ui: &mut egui::Ui, family: &str, text: &str, t: &Tokens) {
    let cached: Option<FontSampleCache> = ui.ctx().data(|m| m.get_temp(sample_cache_id()));
    let hit = cached.filter(|c| c.family == family && c.text == text);
    let entry = match hit {
        Some(c) => Some(c),
        None => render_sample_texture(ui.ctx(), family, text, t.text).map(|c| {
            ui.ctx().data_mut(|m| m.insert_temp(sample_cache_id(), c.clone()));
            c
        }),
    };

    let avail_w = ui.available_width().max(240.0);
    let box_h = 44.0;
    let (rect, _) = ui.allocate_exact_size(vec2(avail_w, box_h), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(t.radius_sm.round() as u8), t.dock);

    if let Some(c) = entry {
        let max_w = (avail_w - 16.0).max(1.0);
        let max_h = (box_h - 8.0).max(1.0);
        let scale = (max_w / c.w.max(1.0)).min(max_h / c.h.max(1.0)).min(1.0);
        let draw_size = vec2(c.w * scale, c.h * scale);
        let img_rect = Rect::from_min_size(pos2(rect.left() + 8.0, rect.center().y - draw_size.y * 0.5), draw_size);
        ui.painter().image(c.tex.id(), img_rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    } else {
        ui.painter().text(
            pos2(rect.left() + 8.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            text,
            egui::FontId::proportional(16.0),
            t.text,
        );
    }
}

fn render_sample_texture(ctx: &egui::Context, family: &str, text: &str, fg: Color32) -> Option<FontSampleCache> {
    let mut eng = photocraft_text::shared().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let layer = TextLayer {
        text: text.chars().take(48).collect(),
        font_family: family.to_string(),
        size_pt: 28.0,
        color: Color::rgb(f32::from(fg.r()) / 255.0, f32::from(fg.g()) / 255.0, f32::from(fg.b()) / 255.0),
        transform: Affine::IDENTITY,
        ..Default::default()
    };
    let (_, rendered) = eng.render(&layer, 72.0, PixelFormat::RGBA8);
    let r = rendered.rect;
    if r.is_empty() {
        return None;
    }
    let rw = r.width().min(900) as usize;
    let rh = r.height().min(120) as usize;
    let region = rendered.surface.read_region(photocraft_geom::Rect::new(r.x0, r.y0, r.x0 + rw as i32, r.y0 + rh as i32));
    let n = rendered.surface.channels();
    if n < 4 || region.len() < rw * rh * n {
        return None;
    }
    let mut px = Vec::with_capacity(rw * rh);
    for i in 0..(rw * rh) {
        let base = i * n;
        let r = (region[base].clamp(0.0, 1.0) * 255.0).round() as u8;
        let g = (region[base + 1].clamp(0.0, 1.0) * 255.0).round() as u8;
        let b = (region[base + 2].clamp(0.0, 1.0) * 255.0).round() as u8;
        let a = (region[base + 3].clamp(0.0, 1.0) * 255.0).round() as u8;
        px.push(Color32::from_rgba_unmultiplied(r, g, b, a));
    }
    let tex = ctx.load_texture("match-font-sample", egui::ColorImage::new([rw, rh], px), egui::TextureOptions::LINEAR);
    Some(FontSampleCache { family: family.to_string(), text: text.to_string(), tex, w: rw as f32, h: rh as f32 })
}

fn apply_selected_font(app: &mut PhotocraftApp, family: &str) -> Result<Value, String> {
    app.ui.tool_options.type_font = family.to_string();
    app.ui.panels.character = true;
    let active_is_type = app
        .session
        .active()
        .and_then(|st| st.active_layer.and_then(|id| st.doc.layer(id)))
        .is_some_and(|l| matches!(l.content, photocraft_doc::LayerContent::Text(_)));
    if !active_is_type {
        app.ui.tool = Tool::Type;
    }
    app.ui.status = format!("Font set to: {family}");
    app.ui.status_error = false;
    app.run(COMMAND, json!({ "apply": family }))
}

/// Applies the selected font to the active Type tool and active Text layer (if any) on OK.
pub fn confirm(app: &mut PhotocraftApp, f: &Map<String, Value>) -> Result<Value, String> {
    let Some(family) = f.get("selectedFont").and_then(Value::as_str).filter(|s| !s.trim().is_empty()) else {
        return Ok(Value::Null);
    };
    apply_selected_font(app, family)
}
