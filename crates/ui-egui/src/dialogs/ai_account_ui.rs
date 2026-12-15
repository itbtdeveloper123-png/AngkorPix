//! `Help ▸ AI Account & API Key…` dialog:
//! - Built-in AngkorPix Cloud AI server (`https://angkorpix-api-proxy.angkorpix-cloud.workers.dev`).
//! - 3 Monthly Credit Plan cards:
//!     * Free:     10 Credits / month ($0) — 1-click claim
//!     * Standard: 200 Credits / month ($3) — Subscribe via Telegram Bot QR payment
//!     * Pro:      500 Credits / month ($10) — Subscribe via Telegram Bot QR payment
//! - Activation box: paste either the Activation Link (`https://.../activate?key=...`) or raw
//!   API Key (`akp_live_...`) to activate immediately and view expiry date & remaining credits.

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
    let url = if cfg.api_url.trim().is_empty() || cfg.api_url == "https://api.angkorpix.com" {
        photocraft_engine::ai_account_cmds::DEFAULT_API_URL
    } else {
        cfg.api_url.as_str()
    };
    f.insert("apiUrl".into(), json!(url));
    f.insert("apiKey".into(), json!(cfg.api_key));
    f.insert("telegramBot".into(), json!(cfg.telegram_bot));
    f.insert("showKey".into(), json!(false));
    app.ui.open_dialog(DialogKind::Command, f)
}

pub fn body(app: &mut PhotocraftApp, ui: &mut egui::Ui, f: &mut Map<String, Value>) {
    let t = Tokens::get(ui.ctx());
    ui.set_min_width(500.0);

    let cfg = app.session.prefs().ai_cloud.clone();
    let connected = !cfg.api_key.trim().is_empty();
    let bot_name = f
        .get("telegramBot")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("angkordesign_bot")
        .trim_start_matches('@')
        .to_string();

    // 1. Live Account & Credits Summary Card
    egui::Frame::NONE
        .fill(t.card)
        .stroke(Stroke::new(1.0, if connected { t.accent_border } else { t.card_border }))
        .corner_radius(CornerRadius::same(t.radius_sm.round() as u8))
        .inner_margin(egui::Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(tl!("Subscription Plan:")).size(11.5).color(t.text_dim));
                let plan_text = if cfg.cached_plan.trim().is_empty() { "Free Offline" } else { cfg.cached_plan.as_str() };
                ui.label(RichText::new(plan_text.to_uppercase()).size(12.0).strong().color(if connected { t.accent_text } else { t.text }));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let credits_label = format!("{} {}", cfg.cached_credits, tl!("Credits"));
                    ui.label(RichText::new(credits_label).size(13.0).strong().color(if cfg.cached_credits > 0 { t.accent_text } else { t.text_dim }));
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

    // 2. Three-Tier Monthly Subscription Cards (Free 10 / Standard 200 $3 / Pro 500 $10)
    ui.label(RichText::new(tl!("Choose a Monthly Credit Plan")).size(12.0).strong().color(t.text));
    ui.add_space(4.0);

    let mut run_action: Option<&'static str> = None;
    let mut open_tg_plan: Option<&'static str> = None;

    ui.columns(3, |cols| {
        // Card 1: Free (10 Credits/mo)
        plan_card(&mut cols[0], &t, "Free", "$0 / ខែ", "10 Credits / ខែ", false, |ui| {
            if widgets::secondary_button(ui, tl!("Claim Free"), 130.0).clicked() {
                run_action = Some("claimFree");
            }
        });
        // Card 2: Standard ($3 / 200 Credits/mo)
        plan_card(&mut cols[1], &t, "Standard", "$3 / ខែ", "200 Credits / ខែ", true, |ui| {
            if widgets::primary_button(ui, tl!("Subscribe ($3)"), 130.0).clicked() {
                open_tg_plan = Some("plan_standard");
            }
        });
        // Card 3: Pro ($10 / 500 Credits/mo)
        plan_card(&mut cols[2], &t, "Pro", "$10 / ខែ", "500 Credits / ខែ", false, |ui| {
            if widgets::primary_button(ui, tl!("Subscribe ($10)"), 130.0).clicked() {
                open_tg_plan = Some("plan_pro");
            }
        });
    });

    if let Some(plan_arg) = open_tg_plan {
        let tg_url = format!("https://t.me/{bot_name}?start={plan_arg}");
        ui.ctx().open_url(egui::OpenUrl::new_tab(tg_url.clone()));
        f.insert("__info".into(), json!(format!("{}: {tg_url}", tl!("Opened Telegram Bot for QR Payment"))));
        f.remove("__error");
    }

    ui.add_space(10.0);

    // 3. Activation Link / Key Input
    let mut api_key = f.get("apiKey").and_then(Value::as_str).unwrap_or("").to_string();
    let mut show_key = f.get("showKey").and_then(Value::as_bool).unwrap_or(false);
    ui.label(RichText::new(tl!("Paste Activation Link or API Key:")).size(11.5).strong().color(t.text));
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        let edit = egui::TextEdit::singleline(&mut api_key)
            .desired_width(408.0)
            .password(!show_key)
            .hint_text("https://.../activate?key=akp_live_... ឬ akp_live_...");
        if ui.add(edit).changed() {
            f.insert("apiKey".into(), json!(api_key));
        }
        let toggle_label = if show_key { tl!("Hide") } else { tl!("Show") };
        if widgets::secondary_button(ui, toggle_label, 64.0).clicked() {
            show_key = !show_key;
            f.insert("showKey".into(), json!(show_key));
        }
    });

    ui.add_space(8.0);

    // 4. Activate / Refresh / Sign Out buttons
    ui.horizontal(|ui| {
        if widgets::primary_button(ui, tl!("Activate & Verify"), 148.0).clicked() {
            run_action = Some("verify");
        }
        if connected && widgets::secondary_button(ui, tl!("Sign Out"), 88.0).clicked() {
            run_action = Some("logout");
        }
    });

    if let Some(action) = run_action {
        let params = json!({
            "action": action,
            "apiUrl": f.get("apiUrl").and_then(Value::as_str).unwrap_or(photocraft_engine::ai_account_cmds::DEFAULT_API_URL),
            "apiKey": f.get("apiKey").and_then(Value::as_str).unwrap_or(""),
            "telegramBot": bot_name,
        });
        match app.run(COMMAND, params) {
            Ok(res) => {
                f.remove("__error");
                if let Some(k) = res.get("apiKey").and_then(Value::as_str) {
                    f.insert("apiKey".into(), json!(k));
                }
                if action == "logout" {
                    f.insert("__info".into(), json!(tl!("Signed out. Offline tools remain free.")));
                } else if action == "claimFree" {
                    let credits = res.get("credits").and_then(Value::as_i64).unwrap_or(10);
                    f.insert("__info".into(), json!(format!("{}: Free ({credits} {})", tl!("Connected"), tl!("Credits"))));
                } else {
                    let credits = res.get("credits").and_then(Value::as_i64).unwrap_or(0);
                    let plan = res.get("plan").and_then(Value::as_str).unwrap_or("Pro");
                    f.insert("__info".into(), json!(format!("{}: {plan} ({credits} {})", tl!("Connected"), tl!("Credits"))));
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

    ui.add_space(6.0);
    ui.label(
        RichText::new(tl!("Offline editing & local AI (BiRefNet MIT, LaMa) are 100% free. API Key is only for monthly Cloud AI services."))
            .size(10.5)
            .color(t.text_dim),
    );
}

fn plan_card(ui: &mut egui::Ui, t: &Tokens, name: &str, price: &str, credits: &str, highlight: bool, btn: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::NONE
        .fill(if highlight { t.accent_soft } else { t.card })
        .stroke(Stroke::new(if highlight { 1.5 } else { 1.0 }, if highlight { t.accent_border } else { t.card_border }))
        .corner_radius(CornerRadius::same(t.radius_sm.round() as u8))
        .inner_margin(egui::Margin::symmetric(10, 10))
        .show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(name).size(12.5).strong().color(t.text));
                ui.add_space(2.0);
                ui.label(RichText::new(price).size(15.0).strong().color(t.accent_text));
                ui.add_space(2.0);
                ui.label(RichText::new(credits).size(10.5).color(t.text_dim));
                ui.add_space(8.0);
                btn(ui);
            });
        });
}

pub fn confirm(app: &mut PhotocraftApp, f: &Map<String, Value>) -> Result<Value, String> {
    let params = json!({
        "action": "save",
        "apiUrl": f.get("apiUrl").and_then(Value::as_str).unwrap_or(photocraft_engine::ai_account_cmds::DEFAULT_API_URL),
        "apiKey": f.get("apiKey").and_then(Value::as_str).unwrap_or(""),
    });
    app.run(COMMAND, params)
}
