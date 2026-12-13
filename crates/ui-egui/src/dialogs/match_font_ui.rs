//! Photoshop-style `Type ▸ Match Font…` dialog:
//! - Interactive canvas preview where you can drag a box directly around the text to match.
//! - Optional sample text input for pixel-to-pixel glyph matching (Khmer & Latin).
//! - Live rendered preview of the selected font + "Use this Font" button + Star (★) favorite toggle
//!   synced directly with `type.font.favorite` in the Font Picker.

use std::sync::{Arc, Weak};

use egui::{Align, Color32, CornerRadius, Layout, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, TextureHandle, pos2, vec2};
use photocraft_color::{Color, PixelFormat};
use photocraft_doc::{DocId, Document, TextLayer};
use photocraft_geom::Affine;
use serde_json::{Map, Value, json};

use crate::state::{DialogKind, Tool};
use crate::theme::Tokens;
use crate::{PhotocraftApp, icons, widgets};

pub const COMMAND: &str = "type.matchFont";
const MARK: &str = "__matchFont";

pub fn owns(f: &Map<String, Value>) -> bool {
    f.contains_key(MARK)
}

#[derive(Clone)]
struct CanvasPreviewCache {
    doc_id: DocId,
    weak: Weak<Document>,
    tex: TextureHandle,
    doc_w: f32,
    doc_h: f32,
}

#[derive(Clone)]
struct FontSampleCache {
    family: String,
    text: String,
    tex: TextureHandle,
    w: f32,
    h: f32,
}

fn canvas_cache_id() -> egui::Id {
    egui::Id::unique("match-font-canvas-preview")
}

fn sample_cache_id() -> egui::Id {
    egui::Id::unique("match-font-sample-preview")
}

fn drag_start_id() -> egui::Id {
    egui::Id::unique("match-font-drag-start")
}

/// Opens the Match Font dialog and runs an initial scan on the active selection or canvas.
pub fn open(app: &mut PhotocraftApp) -> u64 {
    let mut f = Map::new();
    f.insert("__command".into(), json!(COMMAND));
    f.insert("__label".into(), json!(tl!("Match Font")));
    f.insert(MARK.into(), json!(true));
    f.insert("sampleText".into(), json!(""));
    f.insert("script".into(), json!("all"));
    run_scan(app, &mut f);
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

pub fn body(app: &mut PhotocraftApp, ui: &mut egui::Ui, f: &mut Map<String, Value>) {
    let t = Tokens::get(ui.ctx());
    ui.set_min_width(430.0);

    let mut trigger_scan = false;

    // 1. Interactive canvas preview: drag a box directly over the text to match
    ui.horizontal(|ui| {
        ui.label(RichText::new(tl!("Drag a box over the text you want to match:")).size(11.0).color(t.text_dim));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if f.contains_key("__userRect") && widgets::secondary_button(ui, tl!("Reset Area"), 72.0).clicked() {
                f.remove("__userRect");
                trigger_scan = true;
            }
        });
    });
    ui.add_space(3.0);

    if draw_canvas_drag_box(app, ui, f, &t) {
        trigger_scan = true;
    }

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
            ScrollArea::vertical().id_salt("match_font_list").max_height(190.0).auto_shrink([false, false]).show(ui, |ui| {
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

/// Interactive canvas thumbnail where dragging draws a crop box (`__userRect`) and returns `true`
/// when the drag ends so the caller re-runs `type.matchFont`.
fn draw_canvas_drag_box(app: &PhotocraftApp, ui: &mut egui::Ui, f: &mut Map<String, Value>, t: &Tokens) -> bool {
    let Some(st) = app.session.active() else { return false };
    let doc = &st.doc;
    let doc_w = doc.size.width.max(1) as f32;
    let doc_h = doc.size.height.max(1) as f32;

    // Cache the canvas thumbnail per (DocId, Weak<Document>) so we never re-composite per frame.
    let cached = ui.ctx().data(|d| d.get_temp::<CanvasPreviewCache>(canvas_cache_id()));
    let entry = match cached {
        Some(c) if c.doc_id == doc.id && c.weak.ptr_eq(&Arc::downgrade(doc)) => c,
        _ => {
            let comp = photocraft_compose::thumbnail(doc, 420);
            let (w, h) = (comp.width.max(1) as usize, comp.height.max(1) as usize);
            let mut px = Vec::with_capacity(w * h);
            for &[r, g, b, a] in comp.pixels.as_chunks::<4>().0 {
                px.push(Color32::from_rgba_unmultiplied(r, g, b, a));
            }
            let tex = ui.ctx().load_texture("match-font-canvas", egui::ColorImage::new([w, h], px), egui::TextureOptions::LINEAR);
            let c = CanvasPreviewCache { doc_id: doc.id, weak: Arc::downgrade(doc), tex, doc_w, doc_h };
            ui.ctx().data_mut(|d| d.insert_temp(canvas_cache_id(), c.clone()));
            c
        }
    };

    let box_w = ui.available_width().clamp(320.0, 460.0);
    let box_h = 148.0;
    let (frame_rect, resp) = ui.allocate_exact_size(vec2(box_w, box_h), Sense::click_and_drag());
    let radius = CornerRadius::same(t.radius_sm.round() as u8);
    ui.painter().rect_filled(frame_rect, radius, t.canvas);

    let scale = ((frame_rect.width() - 8.0) / entry.doc_w).min((frame_rect.height() - 8.0) / entry.doc_h).max(1e-4);
    let img_w = entry.doc_w * scale;
    let img_h = entry.doc_h * scale;
    let img_rect = Rect::from_center_size(frame_rect.center(), vec2(img_w, img_h));

    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    ui.painter().image(entry.tex.id(), img_rect, uv, Color32::WHITE);

    let mut rescan = false;
    if resp.drag_started()
        && let Some(p) = resp.interact_pointer_pos()
    {
        let clamped = pos2(p.x.clamp(img_rect.left(), img_rect.right()), p.y.clamp(img_rect.top(), img_rect.bottom()));
        ui.ctx().data_mut(|d| d.insert_temp(drag_start_id(), clamped));
    }

    let active_drag_rect = if resp.dragged() || resp.drag_stopped() {
        let start = ui.ctx().data(|d| d.get_temp::<Pos2>(drag_start_id()));
        let cur = resp.interact_pointer_pos().or_else(|| ui.input(|i| i.pointer.interact_pos()));
        match (start, cur) {
            (Some(a), Some(b)) => {
                let b = pos2(b.x.clamp(img_rect.left(), img_rect.right()), b.y.clamp(img_rect.top(), img_rect.bottom()));
                Some(Rect::from_two_pos(a, b))
            }
            _ => None,
        }
    } else {
        None
    };

    if resp.drag_stopped() {
        if let Some(r) = active_drag_rect
            && r.width() >= 6.0
            && r.height() >= 6.0
        {
            let x = ((r.left() - img_rect.left()) / scale).round().clamp(0.0, entry.doc_w - 1.0) as i32;
            let y = ((r.top() - img_rect.top()) / scale).round().clamp(0.0, entry.doc_h - 1.0) as i32;
            let w = (r.width() / scale).round().clamp(4.0, entry.doc_w) as i32;
            let h = (r.height() / scale).round().clamp(4.0, entry.doc_h) as i32;
            f.insert("__userRect".into(), json!([x, y, w, h]));
            f.insert("__crop".into(), json!([x, y, w, h]));
            rescan = true;
        }
        ui.ctx().data_mut(|d| d.remove_temp::<Pos2>(drag_start_id()));
    }

    // Paint the current crop rectangle (either active drag or stored __crop).
    let crop_rect_screen = active_drag_rect.or_else(|| {
        let a = f.get("__crop")?.as_array()?;
        let x = a.first()?.as_f64()? as f32;
        let y = a.get(1)?.as_f64()? as f32;
        let w = a.get(2)?.as_f64()? as f32;
        let h = a.get(3)?.as_f64()? as f32;
        Some(Rect::from_min_size(pos2(img_rect.left() + x * scale, img_rect.top() + y * scale), vec2(w * scale, h * scale)).intersect(img_rect))
    });

    if let Some(sel) = crop_rect_screen
        && sel.is_positive()
    {
        let scrim = Color32::from_black_alpha(120);
        // Top, bottom, left, right darkened scrim outside selection box
        ui.painter().rect_filled(Rect::from_min_max(img_rect.min, pos2(img_rect.right(), sel.top())), 0, scrim);
        ui.painter().rect_filled(Rect::from_min_max(pos2(img_rect.left(), sel.bottom()), img_rect.max), 0, scrim);
        ui.painter().rect_filled(Rect::from_min_max(pos2(img_rect.left(), sel.top()), pos2(sel.left(), sel.bottom())), 0, scrim);
        ui.painter().rect_filled(Rect::from_min_max(pos2(sel.right(), sel.top()), pos2(img_rect.right(), sel.bottom())), 0, scrim);
        ui.painter().rect_stroke(sel, 0, Stroke::new(1.5, t.accent), StrokeKind::Outside);
    }

    ui.painter().rect_stroke(frame_rect, radius, Stroke::new(1.0, t.card_border), StrokeKind::Inside);
    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
    }
    rescan
}

/// Renders `text` in `family` via `photocraft_text` (cached per `(family, text)`) so the user
/// sees the actual Khmer/Latin font appearance before clicking "Use this Font".
fn draw_font_sample_preview(ui: &mut egui::Ui, family: &str, text: &str, t: &Tokens) {
    let cached = ui.ctx().data(|d| d.get_temp::<FontSampleCache>(sample_cache_id()));
    let sample = match cached {
        Some(c) if c.family == family && c.text == text => Some(c),
        _ => render_sample_texture(ui.ctx(), family, text, t.text).inspect(|c| {
            ui.ctx().data_mut(|d| d.insert_temp(sample_cache_id(), c.clone()));
        }),
    };

    let avail_w = ui.available_width().max(200.0);
    let (rect, _) = ui.allocate_exact_size(vec2(avail_w, 42.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(3), t.dock);
    if let Some(c) = sample {
        let scale = ((rect.width() - 12.0) / c.w.max(1.0)).min((rect.height() - 8.0) / c.h.max(1.0)).min(1.0);
        let draw_size = vec2(c.w * scale, c.h * scale);
        let draw_rect = Rect::from_min_size(pos2(rect.left() + 8.0, rect.center().y - draw_size.y * 0.5), draw_size);
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        ui.painter().image(c.tex.id(), draw_rect, uv, Color32::WHITE);
    } else {
        ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, text, egui::FontId::proportional(14.0), t.text_dim);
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
    // If the active layer isn't a Type layer, switch to Type tool so the user can type immediately.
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

/// Applies the selected font to the Type tool and (if active) the current Type layer.
pub fn confirm(app: &mut PhotocraftApp, f: &Map<String, Value>) -> Result<Value, String> {
    let Some(family) = f.get("selectedFont").and_then(Value::as_str).filter(|s| !s.trim().is_empty()) else {
        return Ok(Value::Null);
    };
    apply_selected_font(app, family)
}
