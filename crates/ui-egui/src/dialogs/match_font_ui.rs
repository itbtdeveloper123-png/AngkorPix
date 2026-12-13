//! Photoshop-style `Type ▸ Match Font…` dialog: analyzes the selected canvas region (or active
//! document) and lists the closest installed Khmer and Latin fonts.

use egui::{Align, CornerRadius, Layout, RichText, ScrollArea, Sense, Stroke, StrokeKind, vec2};
use serde_json::{Map, Value, json};

use crate::state::DialogKind;
use crate::theme::Tokens;
use crate::{PhotocraftApp, widgets};

pub const COMMAND: &str = "type.matchFont";
const MARK: &str = "__matchFont";

pub fn owns(f: &Map<String, Value>) -> bool {
    f.contains_key(MARK)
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
    let params = json!({
        "sampleText": sample,
        "script": script,
        "limit": 20,
    });
    match app.session.execute(COMMAND, params) {
        Ok(res) => {
            f.remove("__error");
            if let Some(matches) = res.get("matches").cloned() {
                // Keep current selection if still in list, else pick the top match.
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
    ui.set_min_width(380.0);

    // Hint & crop summary
    let crop_info = f.get("__crop").and_then(Value::as_array).and_then(|a| {
        let w = a.get(2)?.as_i64()?;
        let h = a.get(3)?.as_i64()?;
        let weight = f.get("__weight").and_then(Value::as_str).unwrap_or("Regular");
        Some(format!("{w} × {h} px · {}", tl!(weight)))
    });
    ui.horizontal(|ui| {
        ui.label(RichText::new(tl!("Select text on the canvas with Marquee Tool for best accuracy.")).size(11.0).color(t.text_dim));
    });
    if let Some(info) = crop_info {
        ui.label(RichText::new(info).size(10.5).color(t.accent_text));
    }
    ui.add_space(6.0);

    // Optional sample text input for pixel-to-pixel matching + Match button
    let mut sample = f.get("sampleText").and_then(Value::as_str).unwrap_or("").to_string();
    let mut trigger_scan = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(tl!("Sample Text:")).size(11.5).color(t.text));
        let resp = ui.add(
            egui::TextEdit::singleline(&mut sample)
                .desired_width(210.0)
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

    // Script filter row: All / Khmer / Latin
    let mut script = f.get("script").and_then(Value::as_str).unwrap_or("all").to_string();
    ui.horizontal(|ui| {
        ui.label(RichText::new(tl!("Script:")).size(11.5).color(t.text));
        for (key, label) in [("all", tl!("All")), ("khmer", tl!("Khmer")), ("latin", tl!("Latin"))] {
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
        ui.add_space(6.0);
        ui.label(RichText::new(err).size(11.0).color(t.danger));
    }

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

    let mut selected = f.get("selectedFont").and_then(Value::as_str).unwrap_or("").to_string();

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
                let row_w = ui.available_width().max(260.0);
                for (family, score, is_khmer, style) in &matches {
                    let is_sel = selected == *family;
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

                    ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(8.0, 4.0))), |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(RichText::new(family).size(12.0).strong().color(if is_sel { t.text } else { t.text.gamma_multiply(0.95) }));
                                let tag = if *is_khmer { format!("Khmer · {style}") } else { style.clone() };
                                ui.label(RichText::new(tag).size(9.5).color(t.text_dim));
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(RichText::new(format!("{score}%")).size(11.5).strong().color(if is_sel { t.accent_text } else { t.text_dim }));
                            });
                        });
                    });

                    if resp.clicked() {
                        selected = family.clone();
                        f.insert("selectedFont".into(), json!(selected));
                    }
                    ui.add_space(3.0);
                }
            });
        });
}

/// Applies the selected font to the Type tool and (if active) the current Type layer.
pub fn confirm(app: &mut PhotocraftApp, f: &Map<String, Value>) -> Result<Value, String> {
    let Some(family) = f.get("selectedFont").and_then(Value::as_str).filter(|s| !s.trim().is_empty()) else {
        return Ok(Value::Null);
    };
    app.ui.tool_options.type_font = family.to_string();
    app.run(COMMAND, json!({ "apply": family }))
}
