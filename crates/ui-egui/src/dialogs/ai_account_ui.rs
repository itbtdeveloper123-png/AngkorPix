//! `Help ▸ AI Account & API Key…` dialog:
//! Lets customers enter their AngkorPix Cloud AI monthly API key (`akp_live_...`),
//! verify their subscription & remaining credits against the AngkorPix Backend API Proxy,
//! and sign out — while keeping all core offline editing & BiRefNet/LaMa tools 100% free.

use egui::{Align, CornerRadius, Layout, RichText, Stroke};
use serde_json::{Map, Value, json};

use crate::state::DialogKind;
use crate::theme::Tokens;
use crate::{PhotocraftApp, widgets};

pub const COMMAND: &str = "help.aiAccount";
const MARK: &str = "__aiAccount";

pub fn owns(f: &Map<String, Value>) -> bool {
    f.contains_key(MARK)
}

pub fn open(app: &mut PhotocraftApp) -> u64 {
    let cfg = &app.session.prefs().ai_cloud;
    let mut f = Map::new();
    f.insert("__command".into(), json!(COMMAND));
    f.insert("__label".into(), json!(tl!("AI Account & API Key")));
    f.insert(MARK.into(), json!(true));
    f.insert("apiUrl".into(), json!(cfg.api_url));
    f.insert("apiKey".into(), json!(cfg.api_key));
    f.insert("showKey".into(), json!(false));
    app.ui.open_dialog(DialogKind::Command, f)
}

pub fn body(app: &mut PhotocraftApp, ui: &mut egui::Ui, f: &mut Map<String, Value>) {
    let t = Tokens::get(ui.ctx());
    ui.set_min_width(430.0);

    let cfg = app.session.prefs().ai_cloud.clone();
    let connected = !cfg.api_key.trim().is_empty();

    // 1. Account & Credits summary card
    egui::Frame::NONE
        .fill(t.card)
        .stroke(Stroke::new(1.0, if connected { t.accent_border } else { t.card_border }))
        .corner_radius(CornerRadius::same(t.radius_sm.round() as u8))
        .inner_margin(egui::Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(tl!("Subscription Plan:")).size(11.5).color(t.text_dim));
                let plan_text = if cfg.cached_plan.trim().is_empty() { "Free Offline" } else { cfg.cached_plan.as_str() };
                ui.label(RichText::new(plan_text).size(12.0).strong().color(if connected { t.accent_text } else { t.text }));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let credits_label = format!("{} {}", cfg.cached_credits, tl!("Credits"));
                    ui.label(RichText::new(credits_label).size(12.5).strong().color(if cfg.cached_credits > 0 { t.accent_text } else { t.text_dim }));
                });
            });
            if !cfg.cached_email.is_empty() || !cfg.cached_expires_at.is_empty() {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if !cfg.cached_email.is_empty() {
                        ui.label(RichText::new(&cfg.cached_email).size(10.5).color(t.text_dim));
                    }
                    if !cfg.cached_expires_at.is_empty() {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let short_date = cfg.cached_expires_at.get(..10).unwrap_or(&cfg.cached_expires_at);
                            ui.label(RichText::new(format!("{}: {short_date}", tl!("Expires"))).size(10.5).color(t.text_dim));
                        });
                    }
                });
            }
        });

    ui.add_space(10.0);

    // 2. API Server URL
    let mut api_url = f.get("apiUrl").and_then(Value::as_str).unwrap_or("https://api.angkorpix.com").to_string();
    ui.label(RichText::new(tl!("API Server URL:")).size(11.5).color(t.text));
    ui.add_space(2.0);
    if ui.add(egui::TextEdit::singleline(&mut api_url).desired_width(410.0).hint_text("https://api.angkorpix.com")).changed() {
        f.insert("apiUrl".into(), json!(api_url));
    }

    ui.add_space(8.0);

    // 3. Monthly API Key (password-masked with Show/Hide toggle)
    let mut api_key = f.get("apiKey").and_then(Value::as_str).unwrap_or("").to_string();
    let mut show_key = f.get("showKey").and_then(Value::as_bool).unwrap_or(false);
    ui.label(RichText::new(tl!("Monthly API Key:")).size(11.5).color(t.text));
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        let edit = egui::TextEdit::singleline(&mut api_key)
            .desired_width(338.0)
            .password(!show_key)
            .hint_text("akp_live_...");
        if ui.add(edit).changed() {
            f.insert("apiKey".into(), json!(api_key));
        }
        let toggle_label = if show_key { tl!("Hide") } else { tl!("Show") };
        if widgets::secondary_button(ui, toggle_label, 64.0).clicked() {
            show_key = !show_key;
            f.insert("showKey".into(), json!(show_key));
        }
    });

    ui.add_space(10.0);

    // 4. Verify & Save / Sign Out buttons
    let mut run_action: Option<&'static str> = None;
    ui.horizontal(|ui| {
        if widgets::primary_button(ui, tl!("Verify & Save"), 130.0).clicked() {
            run_action = Some("verify");
        }
        if widgets::secondary_button(ui, tl!("Save Only"), 92.0).clicked() {
            run_action = Some("save");
        }
        if connected && widgets::secondary_button(ui, tl!("Sign Out"), 86.0).clicked() {
            run_action = Some("logout");
        }
    });

    if let Some(action) = run_action {
        let params = json!({
            "action": action,
            "apiUrl": f.get("apiUrl").and_then(Value::as_str).unwrap_or("https://api.angkorpix.com"),
            "apiKey": f.get("apiKey").and_then(Value::as_str).unwrap_or(""),
        });
        match app.run(COMMAND, params) {
            Ok(res) => {
                f.remove("__error");
                if action == "logout" {
                    f.insert("apiKey".into(), json!(""));
                    f.insert("__info".into(), json!(tl!("Signed out. Offline tools remain free.")));
                } else if action == "verify" {
                    let credits = res.get("credits").and_then(Value::as_i64).unwrap_or(0);
                    let plan = res.get("plan").and_then(Value::as_str).unwrap_or("Pro");
                    f.insert("__info".into(), json!(format!("{}: {plan} ({credits} {})", tl!("Connected"), tl!("Credits"))));
                } else {
                    f.insert("__info".into(), json!(tl!("API key saved.")));
                }
            }
            Err(e) => {
                f.remove("__info");
                f.insert("__error".into(), json!(e));
            }
        }
    }

    if let Some(info) = f.get("__info").and_then(Value::as_str) {
        ui.add_space(6.0);
        ui.label(RichText::new(info).size(11.0).color(t.accent_text));
    }
    if let Some(err) = f.get("__error").and_then(Value::as_str) {
        ui.add_space(6.0);
        ui.label(RichText::new(err).size(11.0).color(t.danger));
    }

    ui.add_space(8.0);
    ui.label(
        RichText::new(tl!("Offline editing & local AI (BiRefNet MIT, LaMa) are 100% free. API Key is only for monthly Cloud AI services."))
            .size(10.5)
            .color(t.text_dim),
    );
}

pub fn confirm(app: &mut PhotocraftApp, f: &Map<String, Value>) -> Result<Value, String> {
    let params = json!({
        "action": "save",
        "apiUrl": f.get("apiUrl").and_then(Value::as_str).unwrap_or("https://api.angkorpix.com"),
        "apiKey": f.get("apiKey").and_then(Value::as_str).unwrap_or(""),
    });
    app.run(COMMAND, params)
}
