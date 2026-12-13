//! Left open-documents sidebar beside the Tools strip: compact reorderable cards showing each
//! open document's live thumbnail preview, title, and paper size/type, with vertical scrolling
//! when many files are open. The top document tab bar remains intact and stays synchronized
//! through `document.move`.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Weak};

use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{Align, Color32, CornerRadius, FontId, Layout, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, TextureHandle, TextureId, pos2, vec2};
use photocraft_doc::{DocId, Document};
use photocraft_engine::prefs::{Unit, UnitsAndRulers};
use serde_json::json;

use crate::theme::Tokens;
use crate::{PhotocraftApp, icons, widgets};

const SIDEBAR_WIDTH: f32 = 188.0;
const COLLAPSED_WIDTH: f32 = 22.0;
const CARD_HEIGHT: f32 = 54.0;
const CARD_GAP: f32 = 4.0;
const THUMB_BOX: f32 = 40.0;
const THUMB_RES: u32 = 64;
/// Render at most this many missing/stale thumbnails per frame so opening 20+ documents never stutters.
const MAX_THUMBS_PER_FRAME: usize = 2;

#[derive(Clone, Default)]
struct DocThumbCache {
    entries: HashMap<DocId, (Weak<Document>, TextureHandle)>,
}

fn thumb_cache_id() -> egui::Id {
    egui::Id::unique("doc-sidebar-thumb-cache")
}

/// Shows the left open-documents card sidebar right next to the Tools bar (or a slim expand strip
/// when collapsed). Hidden when no documents are open and nothing is opening.
pub fn show(app: &mut PhotocraftApp, ui: &mut egui::Ui) {
    let documents: Vec<usize> = (0..app.session.documents().len()).filter(|&doc| !crate::view_cmds::document_is_floating(app, doc)).collect();
    let opening_count = app.jobs.opens.len();
    if documents.is_empty() && opening_count == 0 {
        return;
    }

    let t = Tokens::get(ui.ctx());
    let total_count = documents.len() + opening_count;

    if !app.ui.chrome.doc_sidebar {
        egui::Panel::left("doc_sidebar_collapsed")
            .resizable(false)
            .exact_size(COLLAPSED_WIDTH)
            .frame(egui::Frame::NONE.fill(t.chrome).inner_margin(egui::Margin::symmetric(1, 4)).stroke(Stroke::new(1.0, t.separator)))
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    if icons::button(ui, "chevrons-right", 18.0, false, tl!("Show documents sidebar")).clicked() {
                        app.ui.chrome.doc_sidebar = true;
                    }
                    ui.add_space(4.0);
                    ui.label(RichText::new(total_count.to_string()).size(10.0).color(t.text_dim));
                });
            });
        return;
    }

    let active_idx = app.session.active_index();
    let units = app.session.prefs().units_and_rulers.clone();
    let document_count = app.session.documents().len();

    // Prune thumbnails of closed documents so GPU textures never leak.
    let live_ids: HashSet<DocId> = app.session.documents().iter().map(|st| st.doc.id).collect();
    let mut cache = ui.ctx().data(|d| d.get_temp::<DocThumbCache>(thumb_cache_id())).unwrap_or_default();
    cache.entries.retain(|id, _| live_ids.contains(id));

    let mut activate: Option<usize> = None;
    let mut close_doc: Option<usize> = None;
    let mut card_move: Option<(usize, usize)> = None;
    let mut drag_over: Option<usize> = None;
    let mut tab_action: Option<(&'static str, serde_json::Value)> = None;
    let mut collapse_clicked = false;
    let mut new_doc_clicked = false;
    let mut rendered_this_frame: usize = 0;
    let mut more_thumbs_pending = false;

    egui::Panel::left("doc_sidebar")
        .resizable(true)
        .default_size(SIDEBAR_WIDTH)
        .min_size(156.0)
        .max_size(280.0)
        .frame(egui::Frame::NONE.fill(t.dock).inner_margin(egui::Margin::symmetric(6, 6)).stroke(Stroke::new(1.0, t.separator)))
        .show(ui, |ui| {
            // Header row: title + count + new button + collapse button
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.label(RichText::new(tl!("Open Documents")).size(11.0).strong().color(t.text));
                ui.label(RichText::new(format!("({total_count})")).size(10.5).color(t.text_dim));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icons::button(ui, "chevrons-left", 18.0, false, tl!("Collapse documents sidebar")).clicked() {
                        collapse_clicked = true;
                    }
                    if icons::button(ui, "file-plus", 18.0, false, tl!("New Document…")).clicked() {
                        new_doc_clicked = true;
                    }
                });
            });

            ui.add_space(4.0);
            let sep = ui.available_rect_before_wrap();
            ui.painter().hline(sep.x_range(), sep.top(), Stroke::new(1.0, t.separator));
            ui.add_space(6.0);

            let mut placed: Vec<(usize, Rect)> = Vec::with_capacity(documents.len());
            let mut dragging_card: Option<(usize, egui::Response)> = None;

            ScrollArea::vertical().id_salt("doc_sidebar_scroll").auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = CARD_GAP;
                let card_w = ui.available_width().max(136.0);

                for &doc in &documents {
                    let Some(st) = app.session.documents().get(doc) else { continue };
                    let is_active = active_idx == Some(doc) && app.jobs.focus.is_none();
                    let dirty = st.is_dirty();
                    let title = if dirty { format!("{}*", st.doc.name) } else { st.doc.name.clone() };
                    let paper = paper_summary(&st.doc, &units);
                    let mode_line = format!(
                        "{}/{} · {} ppi",
                        crate::canvas::mode_label(&st.doc),
                        st.doc.depth.bits(),
                        widgets::fmt_num(f64::from(st.doc.resolution_dpi.max(1.0)))
                    );
                    let has_path = st.path.is_some();
                    let full_tip = format!("{title}\n{paper}\n{mode_line}");

                    let (rect, resp) = ui.allocate_exact_size(vec2(card_w, CARD_HEIGHT), Sense::click_and_drag());
                    placed.push((doc, rect));

                    let visible = ui.is_rect_visible(rect);
                    let hovered = resp.hovered() || ui.rect_contains_pointer(rect);

                    // Fetch or incrementally render cached thumbnail only for visible cards.
                    let thumb_tex = if visible {
                        doc_thumb_texture(ui.ctx(), &mut cache, &st.doc, &mut rendered_this_frame, &mut more_thumbs_pending)
                    } else {
                        cache.entries.get(&st.doc.id).map(|(_, h)| h.id())
                    };

                    if visible {
                        let fill = if is_active {
                            t.accent_soft
                        } else if hovered {
                            t.hover
                        } else {
                            t.card
                        };
                        let border = if is_active {
                            Stroke::new(1.5, t.accent_border)
                        } else if hovered {
                            Stroke::new(1.0, t.card_border)
                        } else {
                            Stroke::new(1.0, t.card_border.gamma_multiply(0.65))
                        };
                        let radius = CornerRadius::same(t.radius_sm.round() as u8);
                        ui.painter().rect_filled(rect, radius, fill);
                        ui.painter().rect_stroke(rect, radius, border, StrokeKind::Inside);

                        if is_active {
                            let bar = Rect::from_min_max(pos2(rect.left() + 1.0, rect.top() + 6.0), pos2(rect.left() + 4.0, rect.bottom() - 6.0));
                            ui.painter().rect_filled(bar, CornerRadius::same(2), t.accent);
                        }

                        // Left thumbnail preview box with subtle checkerboard for transparent areas
                        let thumb_rect = Rect::from_min_size(pos2(rect.left() + 7.0, rect.center().y - THUMB_BOX * 0.5), vec2(THUMB_BOX, THUMB_BOX));
                        paint_checkerboard(ui.painter(), thumb_rect, &t);
                        if let Some(tex_id) = thumb_tex {
                            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                            ui.painter().image(tex_id, thumb_rect.shrink(1.0), uv, Color32::WHITE);
                        } else {
                            icons::paint(ui, thumb_rect, "image", 18.0, t.text_faint);
                        }
                        ui.painter().rect_stroke(thumb_rect, CornerRadius::same(3), Stroke::new(1.0, t.card_border), StrokeKind::Inside);

                        // Close button area on the top-right of the card
                        let close_rect = Rect::from_center_size(pos2(rect.right() - 12.0, rect.top() + 13.0), vec2(16.0, 16.0));
                        let close_resp = ui.interact(close_rect, ui.scope_id().with(("doc-card-close", doc)), Sense::click());

                        if hovered || is_active || close_resp.hovered() {
                            if close_resp.hovered() {
                                ui.painter().rect_filled(close_rect, CornerRadius::same(3), t.hover);
                            }
                            let x_color = if close_resp.hovered() { t.text } else { t.text_dim };
                            icons::paint(ui, close_rect, "x", 10.0, x_color);
                        }

                        let text_x = thumb_rect.right() + 7.0;
                        let title_w = (close_rect.left() - text_x - 2.0).max(20.0);
                        let sub_w = (rect.right() - text_x - 6.0).max(20.0);

                        // Row 1: Single-line truncated Title
                        let title_color = if is_active { t.text } else { t.text.gamma_multiply(0.95) };
                        let title_galley = single_line_galley(ui, title, FontId::proportional(11.5), title_color, title_w);
                        ui.painter().galley(pos2(text_x, rect.top() + 5.0), title_galley, title_color);

                        // Row 2: Single-line truncated Paper type & dimensions
                        let paper_color = if is_active { t.accent_text } else { t.text_dim };
                        let paper_galley = single_line_galley(ui, paper, FontId::proportional(9.8), paper_color, sub_w);
                        ui.painter().galley(pos2(text_x, rect.top() + 22.0), paper_galley, paper_color);

                        // Row 3: Single-line truncated Color mode & DPI
                        let mode_galley = single_line_galley(ui, mode_line, FontId::proportional(9.2), t.text_faint, sub_w);
                        ui.painter().galley(pos2(text_x, rect.top() + 36.0), mode_galley, t.text_faint);

                        if close_resp.clicked() || resp.middle_clicked() || close_resp.middle_clicked() {
                            close_doc = Some(doc);
                        } else if resp.clicked() {
                            activate = Some(doc);
                        }
                    } else if resp.clicked() {
                        activate = Some(doc);
                    }

                    if resp.dragged() || resp.drag_stopped() {
                        dragging_card = Some((doc, resp.clone()));
                    }
                    if hovered && crate::layer_transfer::pointer_if_armed(app, ui.ctx()).is_some() {
                        drag_over = Some(doc);
                    }

                    resp.context_menu(|ui| {
                        if let Some(action) = crate::canvas::tabs::tab_context_menu(ui, doc, document_count, has_path) {
                            tab_action = Some(action);
                        }
                    });
                    resp.on_hover_text(full_tip);
                }

                // Visual vertical drop indicator + drop target calculation
                if let Some((from, drag_resp)) = dragging_card {
                    let pointer_y = drag_resp.interact_pointer_pos().or_else(|| ui.input(|i| i.pointer.interact_pos())).map(|p| p.y);
                    if drag_resp.dragged()
                        && let Some(y) = pointer_y
                    {
                        draw_vertical_drop_line(ui, &placed, y, &t);
                    }
                    if drag_resp.drag_stopped()
                        && let Some(y) = pointer_y
                    {
                        let k = vertical_drop_index(&placed, y);
                        let to = move_target(from, k);
                        if to != from {
                            card_move = Some((from, to));
                        }
                    }
                }
            });
        });

    ui.ctx().data_mut(|d| d.insert_temp(thumb_cache_id(), cache));
    if more_thumbs_pending {
        ui.ctx().request_repaint();
    }

    if collapse_clicked {
        app.ui.chrome.doc_sidebar = false;
    }
    if new_doc_clicked {
        let _ = crate::menus::invoke(app, ui.ctx(), "file.new", json!({}));
    }
    if let Some(i) = activate {
        app.session.set_active(i);
        app.jobs.focus = None;
    }
    if let Some(i) = drag_over {
        crate::layer_transfer::over_tab(app, ui.ctx(), i);
    }
    if let Some(i) = close_doc {
        let _ = crate::menus::invoke(app, ui.ctx(), "file.close", json!({"document": i}));
    }
    if let Some((from, to)) = card_move
        && let Err(e) = crate::menus::invoke(app, ui.ctx(), "document.move", json!({"document": from, "to": to}))
    {
        app.ui.status = e;
        app.ui.status_error = true;
    }
    if let Some((id, params)) = tab_action
        && let Err(e) = crate::menus::invoke(app, ui.ctx(), id, params)
    {
        app.ui.status = e;
        app.ui.status_error = true;
    }
}

/// Returns a cached square thumbnail texture for `doc`, re-rendering only when `Arc<Document>`
/// changed and within the per-frame budget so many open documents never stall the UI.
fn doc_thumb_texture(
    ctx: &egui::Context,
    cache: &mut DocThumbCache,
    doc: &Arc<Document>,
    rendered_this_frame: &mut usize,
    more_pending: &mut bool,
) -> Option<TextureId> {
    if let Some((weak, handle)) = cache.entries.get(&doc.id)
        && weak.ptr_eq(&Arc::downgrade(doc))
    {
        return Some(handle.id());
    }
    if *rendered_this_frame >= MAX_THUMBS_PER_FRAME {
        *more_pending = true;
        return cache.entries.get(&doc.id).map(|(_, h)| h.id());
    }
    *rendered_this_frame += 1;

    let comp = photocraft_compose::thumbnail(doc, THUMB_RES);
    let (w, h) = (comp.width as usize, comp.height as usize);
    let side = w.max(h).max(1);
    let (ox, oy) = ((side - w) / 2, (side - h) / 2);
    let mut px = vec![Color32::TRANSPARENT; side * side];
    if w > 0 {
        for (i, &[r, g, b, a]) in comp.pixels.as_chunks::<4>().0.iter().enumerate() {
            if let Some(out) = px.get_mut((i / w + oy) * side + i % w + ox) {
                *out = Color32::from_rgba_unmultiplied(r, g, b, a);
            }
        }
    }
    let handle = ctx.load_texture(format!("doc-card-thumb-{}", doc.id.0), egui::ColorImage::new([side, side], px), egui::TextureOptions::LINEAR);
    let tex_id = handle.id();
    cache.entries.insert(doc.id, (Arc::downgrade(doc), handle));
    Some(tex_id)
}

fn single_line_galley(ui: &egui::Ui, text: String, font_id: FontId, color: Color32, max_width: f32) -> Arc<egui::Galley> {
    let mut job = LayoutJob::single_section(text, TextFormat { font_id, color, ..Default::default() });
    job.wrap = TextWrapping::truncate_at_width(max_width.max(12.0));
    ui.painter().layout_job(job)
}

fn paint_checkerboard(painter: &egui::Painter, rect: Rect, t: &Tokens) {
    let radius = CornerRadius::same(3);
    painter.rect_filled(rect, radius, t.dock);
    let cell = 6.0;
    let light = t.hover;
    let inner = rect.shrink(1.0);
    let cols = ((inner.width() / cell).ceil() as usize).min(12);
    let rows = ((inner.height() / cell).ceil() as usize).min(12);
    for r in 0..rows {
        for c in 0..cols {
            if (r + c) % 2 == 0 {
                let x0 = inner.left() + c as f32 * cell;
                let y0 = inner.top() + r as f32 * cell;
                let tile = Rect::from_min_max(pos2(x0, y0), pos2((x0 + cell).min(inner.right()), (y0 + cell).min(inner.bottom())));
                painter.rect_filled(tile, 0, light);
            }
        }
    }
}

/// Insertion index for a vertical card drag at `y`: before the first card whose vertical center
/// is below `y`, else after the last card.
pub(crate) fn vertical_drop_index(placed: &[(usize, Rect)], y: f32) -> usize {
    match placed.iter().find(|(_, r)| r.center().y >= y) {
        Some(&(i, _)) => i,
        None => placed.last().map_or(0, |&(i, _)| i.saturating_add(1)),
    }
}

/// Target index for `document.move` when moving `from` to insertion slot `k`.
pub(crate) fn move_target(from: usize, k: usize) -> usize {
    if k > from { k - 1 } else { k }
}

fn draw_vertical_drop_line(ui: &egui::Ui, placed: &[(usize, Rect)], y: f32, t: &Tokens) {
    let line = match placed.iter().find(|(_, r)| r.center().y >= y) {
        Some(&(_, r)) => Some((r.x_range(), r.top() - CARD_GAP * 0.5)),
        None => placed.last().map(|&(_, r)| (r.x_range(), r.bottom() + CARD_GAP * 0.5)),
    };
    if let Some((x_range, line_y)) = line {
        ui.painter().hline(x_range, line_y, Stroke::new(2.0, t.accent));
    }
}

/// Compact paper size/type label shown on each document card (e.g. "A4 · 21 × 29.7 cm" or
/// "1920 × 1080 px"). Recognizes standard print/photo paper sizes within 0.6 mm tolerance.
pub(crate) fn paper_summary(doc: &Document, units: &UnitsAndRulers) -> String {
    let dpi = f64::from(doc.resolution_dpi.max(1.0));
    let w_px = f64::from(doc.size.width);
    let h_px = f64::from(doc.size.height);
    let w_mm = w_px / dpi * 25.4;
    let h_mm = h_px / dpi * 25.4;

    let size_text = if units.rulers == Unit::Pixels {
        format!("{} × {} px", doc.size.width, doc.size.height)
    } else {
        format!("{} × {} {}", units.format(w_px, dpi, w_px), units.format(h_px, dpi, h_px), units.rulers.suffix())
    };

    if let Some(paper) = standard_paper_name(w_mm, h_mm) {
        format!("{paper} · {size_text}")
    } else {
        size_text
    }
}

/// Matches common ISO / photo paper sizes in millimetres (portrait or landscape, ±0.6 mm).
fn standard_paper_name(w_mm: f64, h_mm: f64) -> Option<&'static str> {
    let (short, long) = if w_mm <= h_mm { (w_mm, h_mm) } else { (h_mm, w_mm) };
    const PAPERS: &[(&str, f64, f64)] = &[
        ("A3", 297.0, 420.0),
        ("A4", 210.0, 297.0),
        ("A5", 148.0, 210.0),
        ("A6", 105.0, 148.0),
        ("B5", 176.0, 250.0),
        ("Letter", 215.9, 279.4),
        ("Legal", 215.9, 355.6),
        ("10×15", 100.0, 150.0),
        ("4×6", 40.0, 60.0),
        ("3.5×4.5", 35.0, 45.0),
        ("3×4", 30.0, 40.0),
    ];
    PAPERS.iter().find(|&&(_, s, l)| (short - s).abs() <= 0.6 && (long - l).abs() <= 0.6).map(|&(name, _, _)| name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use photocraft_geom::Size;

    #[test]
    fn vertical_drop_index_and_move_target_reorder_cleanly() {
        let placed = vec![
            (0, Rect::from_min_size(pos2(0.0, 0.0), vec2(150.0, 54.0))),
            (1, Rect::from_min_size(pos2(0.0, 58.0), vec2(150.0, 54.0))),
            (2, Rect::from_min_size(pos2(0.0, 116.0), vec2(150.0, 54.0))),
        ];
        assert_eq!(vertical_drop_index(&placed, 10.0), 0);
        assert_eq!(vertical_drop_index(&placed, 65.0), 1);
        assert_eq!(vertical_drop_index(&placed, 120.0), 2);
        assert_eq!(vertical_drop_index(&placed, 200.0), 3);

        // Moving card 0 past card 2 lands at index 2; moving card 2 before card 0 lands at 0.
        assert_eq!(move_target(0, 3), 2);
        assert_eq!(move_target(2, 0), 0);
        assert_eq!(move_target(1, 1), 1);
        assert_eq!(move_target(1, 2), 1);
    }

    #[test]
    fn paper_summary_detects_a4_and_formats_meters() {
        let mut a4 = Document::new("Cert", Size::new(2480, 3508), photocraft_doc::ColorMode::Rgb, photocraft_doc::SampleType::U8);
        a4.resolution_dpi = 300.0;
        let cm = UnitsAndRulers { rulers: Unit::Centimeters, ..Default::default() };
        let label = paper_summary(&a4, &cm);
        assert!(label.starts_with("A4 · "), "expected A4 prefix, got: {label}");

        let mut banner = Document::new("Banner", Size::new(5906, 2953), photocraft_doc::ColorMode::Rgb, photocraft_doc::SampleType::U8);
        banner.resolution_dpi = 75.0;
        let meters = UnitsAndRulers { rulers: Unit::Meters, ..Default::default() };
        let banner_label = paper_summary(&banner, &meters);
        assert!(banner_label.contains(" m"), "expected meters suffix, got: {banner_label}");
    }
}
