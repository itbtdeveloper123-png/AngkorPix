use super::tabs::{open_on_double_click, paint_dots};
use super::{PhotocraftApp, Rect, Sense};

pub(super) fn start_screen(app: &mut PhotocraftApp, ui: &mut egui::Ui) {
    let area = ui.available_rect_before_wrap();
    paint_dots(ui, area, app.session.prefs().interface.show_canvas_dots);
    open_on_double_click(app, ui, area);

    // File › Open Recent, newest first (on the web there are no paths to reopen).
    let show_recent = app.session.prefs().interface.show_home_recent_files;
    let recent: Vec<String> =
        if cfg!(target_arch = "wasm32") || !show_recent { Vec::new() } else { app.ui.recent_files.iter().take(HOME_RECENT).cloned().collect() };

    let is_narrow = area.width() < 640.0;
    let pad_x = if is_narrow { 16.0 } else { 36.0 };
    let pad_y = if is_narrow { 24.0 } else { 54.0 };
    let rail_w = 170.0;

    if is_narrow {
        let card_w = (area.width() - 32.0).clamp(0.0, 520.0);
        let card = Rect::from_center_size(area.center(), egui::vec2(card_w, (area.height() - 40.0).max(0.0)));
        ui.scope_builder(egui::UiBuilder::new().max_rect(card), |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                render_start_actions_row(app, ui, card.width());
                ui.add_space(16.0);
                render_start_content(app, ui, &recent, card.width());
            });
        });
    } else {
        let rail_rect = Rect::from_min_size(egui::pos2(area.left() + pad_x, area.top() + pad_y), egui::vec2(rail_w, area.height() - pad_y * 2.0));
        let content_x = rail_rect.right() + 36.0;
        let content_rect = Rect::from_min_max(egui::pos2(content_x, area.top() + pad_y), egui::pos2(area.right() - pad_x, area.bottom() - 16.0));

        // 1. Left Navigation Rail
        ui.scope_builder(egui::UiBuilder::new().max_rect(rail_rect), |ui| {
            render_start_rail(app, ui, rail_rect.width());
        });

        // 2. Right Content Area (scrollable)
        ui.scope_builder(egui::UiBuilder::new().max_rect(content_rect), |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                render_start_content(app, ui, &recent, content_rect.width());
            });
        });
    }
}

fn render_start_actions_row(app: &mut PhotocraftApp, ui: &mut egui::Ui, avail_w: f32) {
    let t = crate::theme::Tokens::get(ui.ctx());
    let btn_w = ((avail_w - 12.0) / 2.0).clamp(0.0, 150.0);

    ui.horizontal(|ui| {
        // [ New file ]
        let new_label = tl!("New file");
        let (new_rect, new_resp) = ui.allocate_exact_size(egui::vec2(btn_w, 32.0), Sense::click());
        new_resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, new_label));
        let new_resp = new_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        let new_bg = if new_resp.hovered() { egui::Color32::from_rgb(41, 131, 245) } else { egui::Color32::from_rgb(26, 115, 232) };
        ui.painter().rect_filled(new_rect, 4.0, new_bg);
        ui.painter().text(new_rect.center(), egui::Align2::CENTER_CENTER, new_label, crate::theme::semibold(13.0), egui::Color32::WHITE);
        if new_resp.clicked() {
            let fields = app.new_document_fields();
            app.ui.open_dialog(crate::state::DialogKind::NewDocument, fields);
        }

        ui.add_space(8.0);

        // [ Open… ]
        let open_label = tl!("Open…");
        let (open_rect, open_resp) = ui.allocate_exact_size(egui::vec2(btn_w, 32.0), Sense::click());
        open_resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, open_label));
        let open_resp = open_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        if open_resp.hovered() {
            ui.painter().rect_filled(open_rect, 4.0, t.hover);
        }
        ui.painter().rect_stroke(open_rect, 4.0, egui::Stroke::new(1.0, t.separator), egui::StrokeKind::Inside);
        ui.painter().text(open_rect.center(), egui::Align2::CENTER_CENTER, open_label, crate::theme::semibold(13.0), t.text);
        if open_resp.clicked() {
            let _ = app.open_dialog_file();
        }
    });
}

fn render_start_rail(app: &mut PhotocraftApp, ui: &mut egui::Ui, rail_w: f32) {
    let t = crate::theme::Tokens::get(ui.ctx());

    ui.add_space(8.0);

    // 1. [ New file ] button
    let new_label = tl!("New file");
    let (new_rect, new_resp) = ui.allocate_exact_size(egui::vec2(rail_w.min(130.0), 32.0), Sense::click());
    new_resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, new_label));
    let new_resp = new_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let new_bg = if new_resp.hovered() { egui::Color32::from_rgb(41, 131, 245) } else { egui::Color32::from_rgb(26, 115, 232) };
    ui.painter().rect_filled(new_rect, 4.0, new_bg);
    ui.painter().text(new_rect.center(), egui::Align2::CENTER_CENTER, new_label, crate::theme::semibold(13.0), egui::Color32::WHITE);
    if new_resp.clicked() {
        let fields = app.new_document_fields();
        app.ui.open_dialog(crate::state::DialogKind::NewDocument, fields);
    }

    ui.add_space(10.0);

    // 2. [ Open… ] button
    let open_label = tl!("Open…");
    let (open_rect, open_resp) = ui.allocate_exact_size(egui::vec2(rail_w.min(130.0), 32.0), Sense::click());
    open_resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, open_label));
    let open_resp = open_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if open_resp.hovered() {
        ui.painter().rect_filled(open_rect, 4.0, t.hover);
    }
    ui.painter().rect_stroke(open_rect, 4.0, egui::Stroke::new(1.0, t.separator), egui::StrokeKind::Inside);
    ui.painter().text(open_rect.center(), egui::Align2::CENTER_CENTER, open_label, crate::theme::semibold(13.0), t.text);
    if open_resp.clicked() {
        let _ = app.open_dialog_file();
    }

    ui.add_space(24.0);

    // 3. Navigation items: Home
    let (home_rect, home_resp) = ui.allocate_exact_size(egui::vec2(rail_w, 28.0), Sense::hover());
    ui.painter().rect_filled(home_rect, 4.0, t.hover);
    let icon_box = Rect::from_center_size(egui::pos2(home_rect.left() + 20.0, home_rect.center().y), egui::vec2(14.0, 14.0));
    crate::icons::paint(ui, icon_box, "house", 14.0, t.text);
    ui.painter().text(egui::pos2(home_rect.left() + 34.0, home_rect.center().y), egui::Align2::LEFT_CENTER, tl!("Home"), crate::theme::semibold(12.0), t.text);
    let _ = home_resp;
}

fn render_start_content(app: &mut PhotocraftApp, ui: &mut egui::Ui, recent: &[String], content_w: f32) {
    let t = crate::theme::Tokens::get(ui.ctx());
    ui.add_space(8.0);

    // Top Row: [App Icon] AngkorPix
    ui.horizontal(|ui| {
        let logo_size = egui::vec2(40.0, 40.0);
        let (logo_rect, _) = ui.allocate_exact_size(logo_size, Sense::hover());
        crate::brand::paint_mark(ui, logo_rect);

        ui.add_space(12.0);

        let app_name = crate::menus::native_menu::APP_NAME;
        let title_galley = ui.painter().layout_no_wrap(app_name.into(), crate::theme::semibold(22.0), t.text);
        let (title_r, _) = ui.allocate_exact_size(title_galley.size(), Sense::hover());
        let pos = egui::pos2(title_r.min.x, logo_rect.center().y - title_galley.size().y / 2.0);
        ui.painter().galley(pos, title_galley, t.text);
    });

    ui.add_space(18.0);

    // Hairline separator under header
    let (sep_r, _) = ui.allocate_exact_size(egui::vec2(content_w, 1.0), Sense::hover());
    ui.painter().line_segment([sep_r.min, egui::pos2(sep_r.max.x, sep_r.min.y)], egui::Stroke::new(1.0, t.separator));

    ui.add_space(18.0);

    // 1-Click Khmer Templates Gallery (always visible on the Home screen)
    render_khmer_templates_gallery(app, ui, content_w);

    ui.add_space(20.0);

    if recent.is_empty() {
        render_first_run_content(app, ui, content_w);
    } else {
        crate::home_recent_ui::show_home_recent(app, ui, recent, content_w);
    }

    ui.add_space(24.0);
}

fn render_khmer_templates_gallery(app: &mut PhotocraftApp, ui: &mut egui::Ui, content_w: f32) {
    let t = crate::theme::Tokens::get(ui.ctx());
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(tl!("គំរូឌីហ្សាញខ្មែរស្រាប់ៗ (Khmer Templates)"))
                .font(crate::theme::semibold(14.0))
                .color(t.text),
        );
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(tl!("ចុចបើកកែអក្សរ និងរូបភាពបានភ្លាមៗ"))
                .font(egui::FontId::proportional(11.5))
                .color(t.text_dim),
        );
    });
    ui.add_space(10.0);

    let templates: [(&str, &str, &str, egui::Color32, egui::Color32); 6] = [
        ("weddingCard", "ធៀបការខ្មែរ", "13×18 cm · Royal Gold", egui::Color32::from_rgb(98, 16, 28), egui::Color32::from_rgb(232, 186, 76)),
        ("certificate", "វិញ្ញាបនបត្រ A4", "A4 Landscape · 150 DPI", egui::Color32::from_rgb(245, 236, 214), egui::Color32::from_rgb(186, 138, 30)),
        ("promoPoster", "Poster ផ្សព្វផ្សាយ", "1080×1350 · Facebook/IG", egui::Color32::from_rgb(14, 44, 52), egui::Color32::from_rgb(242, 174, 46)),
        ("nameCard", "នាមប័ណ្ណខ្មែរ", "9×5.4 cm · 300 DPI", egui::Color32::from_rgb(24, 27, 36), egui::Color32::from_rgb(222, 176, 72)),
        ("socialCover", "Facebook / YT Cover", "1640×924 · 16:9 HD", egui::Color32::from_rgb(32, 22, 74), egui::Color32::from_rgb(244, 146, 54)),
        ("standee", "បដា Standee", "80×200 cm · Print Ready", egui::Color32::from_rgb(18, 40, 92), egui::Color32::from_rgb(235, 188, 72)),
    ];

    let cols = if content_w >= 860.0 {
        6usize
    } else if content_w >= 540.0 {
        3
    } else {
        2
    };
    let gap = 10.0;
    let card_w = ((content_w - gap * (cols as f32 - 1.0)) / cols as f32).clamp(115.0, 210.0);
    let card_h = 92.0;

    for row in templates.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for &(id, title, subtitle, bg_col, accent_col) in row {
                let (r, resp) = ui.allocate_exact_size(egui::vec2(card_w, card_h), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                let hov = resp.hovered();

                let p = ui.painter();
                let card_bg = if hov { t.hover } else { t.dock };
                let border = if hov { accent_col } else { t.separator };
                p.rect_filled(r, 6.0, card_bg);
                p.rect_stroke(r, 6.0, egui::Stroke::new(if hov { 1.5 } else { 1.0 }, border), egui::StrokeKind::Inside);

                // Mini decorative template preview swatch at top of card
                let preview_r = Rect::from_min_max(
                    egui::pos2(r.left() + 8.0, r.top() + 8.0),
                    egui::pos2(r.right() - 8.0, r.top() + 44.0),
                );
                p.rect_filled(preview_r, 4.0, bg_col);
                p.rect_stroke(
                    preview_r.shrink(3.0),
                    2.0,
                    egui::Stroke::new(1.0, accent_col),
                    egui::StrokeKind::Inside,
                );
                // Simulated Khmer title bar inside mini preview
                let bar_w = preview_r.width() * 0.52;
                let bar_r = Rect::from_center_size(preview_r.center(), egui::vec2(bar_w, 4.0));
                p.rect_filled(bar_r, 2.0, accent_col);

                p.text(
                    egui::pos2(r.left() + 10.0, r.top() + 58.0),
                    egui::Align2::LEFT_CENTER,
                    title,
                    crate::theme::semibold(12.0),
                    t.text,
                );
                p.text(
                    egui::pos2(r.left() + 10.0, r.top() + 76.0),
                    egui::Align2::LEFT_CENTER,
                    subtitle,
                    egui::FontId::proportional(10.0),
                    t.text_dim,
                );

                if resp.clicked() {
                    let _ = app.run("file.newKhmerTemplate", serde_json::json!({"template": id}));
                }
            }
        });
        ui.add_space(gap);
    }
}

fn render_first_run_content(app: &mut PhotocraftApp, ui: &mut egui::Ui, content_w: f32) {
    let t = crate::theme::Tokens::get(ui.ctx());

    let drop_w = 540.0f32.min(content_w - 24.0);
    let drop_h = 200.0;

    // Center vertically in available content area
    let avail_h = ui.available_height();
    let top_space = ((avail_h - drop_h) / 2.0 - 50.0).max(40.0);
    ui.add_space(top_space);

    // Center horizontally across content_w
    let pad_x = ((content_w - drop_w) / 2.0).max(0.0);
    ui.horizontal(|ui| {
        ui.add_space(pad_x);

        let (drop_r, drop_resp) = ui.allocate_exact_size(egui::vec2(drop_w, drop_h), Sense::click());
        let drop_resp = drop_resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tl!("Open…"));
        let is_hov = drop_resp.hovered();

        let border_color = if is_hov { t.text_dim } else { t.separator };
        let bg_color = if is_hov { t.hover } else { egui::Color32::TRANSPARENT };
        ui.painter().rect_filled(drop_r, 8.0, bg_color);
        ui.painter().rect_stroke(drop_r, 8.0, egui::Stroke::new(1.0, border_color), egui::StrokeKind::Inside);

        // Centered icon & message
        let icon_box = Rect::from_center_size(egui::pos2(drop_r.center().x, drop_r.center().y - 18.0), egui::vec2(40.0, 40.0));
        crate::icons::paint(ui, icon_box, "image", 34.0, if is_hov { t.text } else { t.text_dim });

        let drop_msg = start_screen_drop_hint(app);
        ui.painter().text(
            egui::pos2(drop_r.center().x, drop_r.center().y + 20.0),
            egui::Align2::CENTER_CENTER,
            drop_msg,
            crate::theme::medium(14.0),
            if is_hov { t.text } else { t.text_faint },
        );

        if drop_resp.clicked() {
            let _ = app.open_dialog_file();
        }
    });
}

/// Hint displayed on the start screen for opening files.
pub(crate) fn start_screen_drop_hint(_app: &PhotocraftApp) -> std::borrow::Cow<'static, str> {
    tl!("Drop an image or PSD anywhere to open it.").into()
}

/// Recent files listed on the Home screen.
const HOME_RECENT: usize = 11;
