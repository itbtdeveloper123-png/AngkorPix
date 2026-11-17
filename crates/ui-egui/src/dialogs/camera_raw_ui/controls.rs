use super::open::{Target, cancel, raw_stage};
use super::sidecar::{load_settings, report_file_error, save_settings};
use super::{
    Align2, BANDS, CameraRaw, CameraRawDialog, Color32, ERect, FontId, PANEL_W, PRESET_GROUPS, PhotocraftApp, Pos2, Sense, Stroke, Tokens, ToneZone, Value, Wheel, curve_lut,
    json, pos2, vec2, widgets,
};

const RAW_UNDO_LIMIT: usize = 40;

pub(super) fn remember_edit(d: &mut CameraRawDialog) {
    if d.undo.len() == RAW_UNDO_LIMIT {
        d.undo.remove(0);
    }
    d.undo.push(d.params.clone());
    d.redo.clear();
}

pub(super) fn undo_edit(d: &mut CameraRawDialog) -> bool {
    let Some(prev) = d.undo.pop() else { return false };
    d.redo.push(d.params.clone());
    if d.params.point_curve != prev.point_curve {
        d.curve_state = Default::default();
    }
    d.params = prev;
    d.dirty = true;
    d.edit_origin = None;
    true
}

pub(super) fn redo_edit(d: &mut CameraRawDialog) -> bool {
    let Some(next) = d.redo.pop() else { return false };
    d.undo.push(d.params.clone());
    if d.params.point_curve != next.point_curve {
        d.curve_state = Default::default();
    }
    d.params = next;
    d.dirty = true;
    d.edit_origin = None;
    true
}

fn history_keys(d: &mut CameraRawDialog, ctx: &egui::Context) {
    let cmd_shift = egui::Modifiers::COMMAND | egui::Modifiers::SHIFT;
    if ctx.input_mut(|i| i.consume_key(cmd_shift, egui::Key::Z)) {
        redo_edit(d);
    } else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z)) {
        undo_edit(d);
    }
}

pub(super) fn commit(app: &mut PhotocraftApp) -> Result<Value, String> {
    let Some(d) = app.camera_raw.as_ref() else {
        return Err(tl!("RAW Develop isn't open").to_string());
    };
    let target = d.target;
    let mut p = d.command_params();
    p["layer"] = json!(d.layer.0);
    let original = d.original.clone();
    let params = d.params.clone();
    let raw_open = d.raw_open.clone();
    let crop_angle = d.crop_angle;

    let result = match target {
        Target::NewFilter => {
            app.run("filter.cameraRaw", p)?
        }
        Target::SmartFilter(index) => {
            params.validate_changes(&original)?;
            // Every setting, not just the non-defaults: setParams merges into the stored ones,
            // so a control reset to its default must overwrite the old value.
            let mut filter_params = serde_json::to_value(&params).map_err(|e| e.to_string())?;
            if let Value::Object(m) = &mut filter_params {
                m.remove("pixelScale");
            }
            let layer_id = p["layer"].clone();
            app.run("layer.smartFilter.setParams", json!({"layer": layer_id, "index": index, "params": filter_params}))?
        }
        Target::OpenRaw => {
            let raw = raw_open.ok_or("no raw file is being opened")?;
            super::filmstrip::open_all(app, &params, &raw, &original)?
        }
    };
    if crop_angle.abs() > 0.05 {
        let _ = app.run("image.crop", json!({"angle": crop_angle as f64}));
    }
    app.camera_raw = None;
    Ok(result)
}

/// The open-time demosaic choice (at the top of Detail). Photoshop's Camera Raw picks one method
/// for every file; here it is the user's. Open re-develops with it; the preview keeps the method
/// the file was opened with (the differences are finer than the preview's pixels).
fn demosaic_row(ui: &mut egui::Ui, m: &mut photocraft_io::raw::Demosaic) {
    use photocraft_io::raw::Demosaic;
    ui.horizontal(|ui| {
        ui.label(crate::i18n::tr_ctx(crate::i18n::current(), "cameraRaw", "Demosaic")).on_hover_text(tl!(
            "How the camera's color filter mosaic is filled in. It is applied when the file opens; the preview shows the method it was opened with."
        ));
        let options = [
            (Demosaic::Ahd, "AHD (adaptive homogeneity)", "Hirakawa–Parks: the cleanest edges and the least color fringing, the slowest."),
            (Demosaic::Mhc, "Malvar–He–Cutler", "Gradient-corrected interpolation: sharp and fast, with some color fringing on fine detail."),
            (Demosaic::Bilinear, "Bilinear", "The fastest and the softest, with color fringing on fine detail."),
        ];
        widgets::dropdown_with_tooltips(ui, "camera-raw-demosaic", tl!("Demosaic"), m, &options, 180.0);
    });
    ui.add_space(4.0);
}

fn temp_stops() -> Vec<Color32> {
    vec![Color32::from_rgb(70, 120, 230), Color32::from_rgb(200, 200, 200), Color32::from_rgb(235, 200, 60)]
}

fn tint_stops() -> Vec<Color32> {
    vec![Color32::from_rgb(70, 190, 80), Color32::from_rgb(200, 200, 200), Color32::from_rgb(210, 80, 200)]
}

/// One labelled slider; marks the dialog dirty when it moves.
/// The track of Color Mixer band `k` on `tab` (0 Hue, 1 Saturation, 2 Luminance). A Hue slider
/// turns its band towards the neighbouring bands, so its track runs from the previous band's hue
/// through its own to the next one's (Reds: magenta, red, orange; #9550); Saturation and Luminance
/// run from grey to the band's colour.
pub(super) fn mixer_gradient(tab: usize, k: usize) -> Vec<Color32> {
    let bands = &photocraft_algo::camera_raw::HSL_BANDS;
    let hue = |i: usize| widgets::hue_color(bands.get(i % bands.len()).copied().unwrap_or(0.0));
    if tab == 0 { vec![hue(k + bands.len() - 1), hue(k), hue(k + 1)] } else { vec![Color32::from_gray(128), hue(k)] }
}

fn cr_slider_track(
    ui: &mut egui::Ui,
    value: &mut f32,
    lo: f32,
    hi: f32,
    gradient: Option<&[Color32]>,
) -> egui::Response {
    let w = ui.available_width().max(40.0);
    let (rect, mut resp) = ui.allocate_exact_size(vec2(w, 20.0), Sense::click_and_drag());
    let track_pad = 5.0;
    let track = ERect::from_min_max(
        pos2(rect.left() + track_pad, rect.top() + 5.0),
        pos2(rect.right() - track_pad, rect.top() + 8.0),
    );

    let pointer_pos = resp
        .interact_pointer_pos()
        .or_else(|| ui.input(|i| i.pointer.interact_pos()))
        .or_else(|| ui.input(|i| i.pointer.latest_pos()))
        .or_else(|| resp.hover_pos());

    if (resp.dragged() || resp.clicked())
        && let Some(p) = pointer_pos
    {
        let f = ((p.x - track.left()) / track.width()).clamp(0.0, 1.0);
        let nv = lo + f * (hi - lo);
        if (nv - *value).abs() > f32::EPSILON {
            *value = nv;
            resp.mark_changed();
        }
    }

    if resp.double_clicked() {
        let def = if lo <= 0.0 && hi >= 0.0 { 0.0 } else { (lo + hi) * 0.5 };
        *value = def;
        resp.mark_changed();
    }

    let f = if hi > lo {
        ((*value - lo) / (hi - lo)).clamp(0.0, 1.0)
    } else {
        0.5
    };
    let knob_x = track.left() + f * track.width();
    let painter = ui.painter_at(rect);

    // 1. Draw track
    if let Some(colors) = gradient
        && colors.len() >= 2
    {
        let n = colors.len() - 1;
        for (i, pair) in colors.windows(2).enumerate() {
            let x0 = track.left() + track.width() * i as f32 / n as f32;
            let x1 = track.left() + track.width() * (i + 1) as f32 / n as f32;
            let mut mesh = egui::Mesh::default();
            let seg = ERect::from_min_max(pos2(x0, track.top() - 0.5), pos2(x1, track.bottom() + 0.5));
            mesh.colored_vertex(seg.left_top(), pair[0]);
            mesh.colored_vertex(seg.right_top(), pair[1]);
            mesh.colored_vertex(seg.right_bottom(), pair[1]);
            mesh.colored_vertex(seg.left_bottom(), pair[0]);
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(0, 2, 3);
            painter.add(mesh);
        }
    } else {
        // Subtle dark neutral track matching Photoshop
        painter.rect_filled(track, 1.0, Color32::from_gray(55));
        // Center tick mark at 0.0 if 0 is inside range
        if lo < 0.0 && hi > 0.0 {
            let zero_f = (-lo / (hi - lo)).clamp(0.0, 1.0);
            let zero_x = track.left() + zero_f * track.width();
            painter.line_segment(
                [pos2(zero_x, track.top() - 2.0), pos2(zero_x, track.bottom() + 1.0)],
                Stroke::new(1.0, Color32::from_gray(135)),
            );
        }
    }

    // 2. Draw Photoshop 2022 upward-pointing triangle thumb ▲ pointing up into track
    let tip_y = track.bottom() + 0.5;
    let base_y = tip_y + 6.5;
    let (fill, stroke) = if resp.dragged() || resp.hovered() {
        (Color32::WHITE, Stroke::new(1.0, Color32::from_black_alpha(220)))
    } else {
        (Color32::from_gray(215), Stroke::new(1.0, Color32::from_black_alpha(170)))
    };

    let mut thumb_mesh = egui::Mesh::default();
    let pt_top = pos2(knob_x, tip_y);
    let pt_bl = pos2(knob_x - 4.5, base_y);
    let pt_br = pos2(knob_x + 4.5, base_y);
    thumb_mesh.colored_vertex(pt_top, fill);
    thumb_mesh.colored_vertex(pt_bl, fill);
    thumb_mesh.colored_vertex(pt_br, fill);
    thumb_mesh.add_triangle(0, 1, 2);
    painter.add(thumb_mesh);

    // Subtle dark outline for sharpness
    painter.line_segment([pt_top, pt_bl], stroke);
    painter.line_segment([pt_bl, pt_br], stroke);
    painter.line_segment([pt_br, pt_top], stroke);

    resp
}

fn cr_slider_row_with_disclosure(
    ui: &mut egui::Ui,
    dirty: &mut bool,
    label: &str,
    v: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    decimals: usize,
    open: &mut bool,
) -> egui::Response {
    let t = Tokens::get(ui.ctx());
    let tr_label = crate::i18n::tr_ctx(crate::i18n::current(), "cameraRaw", label);
    let (lo, hi) = (*range.start(), *range.end());

    let mut dv_changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let l_resp = ui.label(
            egui::RichText::new(tr_label)
                .font(FontId::proportional(12.0))
                .color(t.text_dim),
        );
        if l_resp.on_hover_text(tr_label).double_clicked() {
            *v = 0.0;
            *dirty = true;
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let (btn_rect, btn_resp) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::click());
            if btn_resp.hovered() {
                ui.painter().rect_filled(btn_rect, t.radius_sm, Color32::from_white_alpha(20));
            }
            let bc = btn_rect.center();
            let mut arrow_mesh = egui::Mesh::default();
            if *open {
                // Down
                let p0 = pos2(bc.x - 3.5, bc.y - 2.0);
                let p1 = pos2(bc.x + 3.5, bc.y - 2.0);
                let p2 = pos2(bc.x, bc.y + 2.5);
                arrow_mesh.colored_vertex(p0, t.text_dim);
                arrow_mesh.colored_vertex(p1, t.text_dim);
                arrow_mesh.colored_vertex(p2, t.text_dim);
            } else {
                // Left
                let p0 = pos2(bc.x + 2.0, bc.y - 3.5);
                let p1 = pos2(bc.x - 3.0, bc.y);
                let p2 = pos2(bc.x + 2.0, bc.y + 3.5);
                arrow_mesh.colored_vertex(p0, t.text_dim);
                arrow_mesh.colored_vertex(p1, t.text_dim);
                arrow_mesh.colored_vertex(p2, t.text_dim);
            }
            arrow_mesh.add_triangle(0, 1, 2);
            ui.painter().add(arrow_mesh);
            if btn_resp.on_hover_text(tl!("Toggle more options")).clicked() {
                *open = !*open;
            }

            let dv = ui.add_sized(
                [44.0, 18.0],
                egui::DragValue::new(v)
                    .range(range.clone())
                    .speed(if decimals > 0 { 0.01 } else { 1.0 })
                    .max_decimals(decimals)
                    .min_decimals(decimals),
            );
            if dv.changed() {
                dv_changed = true;
            }
        });
    });

    if dv_changed {
        *dirty = true;
    }

    ui.add_space(1.0);
    let s_resp = cr_slider_track(ui, v, lo, hi, None);
    if s_resp.changed() {
        *dirty = true;
    }
    if s_resp.double_clicked() {
        *v = 0.0;
        *dirty = true;
    }
    ui.add_space(2.0);
    s_resp
}

fn cr_slider_row(
    ui: &mut egui::Ui,
    dirty: &mut bool,
    label: &str,
    v: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    grad: Option<&[Color32]>,
    decimals: usize,
) -> egui::Response {
    let t = Tokens::get(ui.ctx());
    let tr_label = crate::i18n::tr_ctx(crate::i18n::current(), "cameraRaw", label);
    let (lo, hi) = (*range.start(), *range.end());

    // Row 1: Parameter label on the left, value input box on the right
    let mut dv_changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let l_resp = ui.label(
            egui::RichText::new(tr_label)
                .font(FontId::proportional(12.0))
                .color(t.text_dim),
        );
        if l_resp.on_hover_text(tr_label).double_clicked() {
            *v = 0.0;
            *dirty = true;
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let dv = ui.add_sized(
                [48.0, 18.0],
                egui::DragValue::new(v)
                    .range(range.clone())
                    .speed(if decimals > 0 { 0.01 } else { 1.0 })
                    .max_decimals(decimals)
                    .min_decimals(decimals),
            );
            if dv.changed() {
                dv_changed = true;
            }
        });
    });

    if dv_changed {
        *dirty = true;
    }

    // Row 2: Full-width track with triangular thumb (▲)
    ui.add_space(1.0);
    let s_resp = cr_slider_track(ui, v, lo, hi, grad);
    if s_resp.changed() {
        *dirty = true;
    }
    if s_resp.double_clicked() {
        *v = 0.0;
        *dirty = true;
    }
    ui.add_space(2.0);
    s_resp
}

fn row(ui: &mut egui::Ui, dirty: &mut bool, label: &str, v: &mut f32, range: std::ops::RangeInclusive<f32>, grad: Option<&[Color32]>) {
    let _ = cr_slider_row(ui, dirty, label, v, range, grad, 0);
}

fn slider(ui: &mut egui::Ui, dirty: &mut bool, label: &str, v: &mut f32, range: std::ops::RangeInclusive<f32>, grad: Option<&[Color32]>) -> egui::Response {
    cr_slider_row(ui, dirty, label, v, range, grad, 0)
}

/// A Light tone slider; Alt-dragging it shows that zone's channel clipping on the preview.
fn tone_row(ui: &mut egui::Ui, dirty: &mut bool, alt: &mut Option<ToneZone>, zone: ToneZone, v: &mut f32) {
    let decimals = if zone == ToneZone::Exposure { 2 } else { 0 };
    let r = cr_slider_row(ui, dirty, zone.name(), v, -zone.limit()..=zone.limit(), None, decimals);
    if r.dragged() && ui.input(|i| i.modifiers.alt) {
        *alt = Some(zone);
    }
}

fn section(
    ui: &mut egui::Ui,
    title: &str,
    open: &mut bool,
    enabled: &mut bool,
    body: impl FnOnce(&mut egui::Ui),
) -> bool {
    let t = Tokens::get(ui.ctx());
    let title_tr = crate::i18n::tr_ctx(crate::i18n::current(), "cameraRaw", title);
    let (head_rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::click());
    let painter = ui.painter_at(head_rect);
    let is_hovered = resp.hovered();
    if is_hovered {
        painter.rect_filled(head_rect, t.radius_sm, Color32::from_white_alpha(18));
    }

    // Direct vector drawing of the disclosure triangle arrow (prevents missing tofu glyphs in all font fallbacks)
    let arrow_cx = head_rect.left() + 9.0;
    let arrow_cy = head_rect.center().y;
    let arrow_col = if *open { t.accent } else { t.text_dim };
    let mut arrow_mesh = egui::Mesh::default();
    if *open {
        // Pointing down: (cx - 4.0, cy - 2.5), (cx + 4.0, cy - 2.5), (cx, cy + 3.0)
        let p0 = pos2(arrow_cx - 4.0, arrow_cy - 2.5);
        let p1 = pos2(arrow_cx + 4.0, arrow_cy - 2.5);
        let p2 = pos2(arrow_cx, arrow_cy + 3.0);
        arrow_mesh.colored_vertex(p0, arrow_col);
        arrow_mesh.colored_vertex(p1, arrow_col);
        arrow_mesh.colored_vertex(p2, arrow_col);
    } else {
        // Pointing right: (cx - 2.5, cy - 4.0), (cx + 3.5, cy), (cx - 2.5, cy + 4.0)
        let p0 = pos2(arrow_cx - 2.5, arrow_cy - 4.0);
        let p1 = pos2(arrow_cx + 3.5, arrow_cy);
        let p2 = pos2(arrow_cx - 2.5, arrow_cy + 4.0);
        arrow_mesh.colored_vertex(p0, arrow_col);
        arrow_mesh.colored_vertex(p1, arrow_col);
        arrow_mesh.colored_vertex(p2, arrow_col);
    }
    arrow_mesh.add_triangle(0, 1, 2);
    painter.add(arrow_mesh);

    let title_col = if *enabled { t.text } else { t.text_faint };
    painter.text(
        pos2(head_rect.left() + 20.0, head_rect.center().y),
        Align2::LEFT_CENTER,
        title_tr,
        FontId::proportional(12.5),
        title_col,
    );

    // Photoshop 2022 eye icon toggle on far right of each section
    let eye_rect = ERect::from_center_size(pos2(head_rect.right() - 14.0, head_rect.center().y), vec2(20.0, 20.0));
    let eye_hover = ui.rect_contains_pointer(eye_rect);
    if eye_hover {
        painter.rect_filled(eye_rect, t.radius_sm, Color32::from_white_alpha(28));
    }
    let eye_col = if !*enabled {
        t.text_faint
    } else if eye_hover {
        Color32::WHITE
    } else {
        t.icon
    };
    let cx = eye_rect.center().x;
    let cy = eye_rect.center().y;
    // Eye almond shape outline
    let eye_top = [pos2(cx - 6.5, cy), pos2(cx - 3.0, cy - 3.5), pos2(cx + 3.0, cy - 3.5), pos2(cx + 6.5, cy)];
    let eye_bot = [pos2(cx - 6.5, cy), pos2(cx - 3.0, cy + 3.5), pos2(cx + 3.0, cy + 3.5), pos2(cx + 6.5, cy)];
    for w in eye_top.windows(2) {
        painter.line_segment([w[0], w[1]], Stroke::new(1.1, eye_col));
    }
    for w in eye_bot.windows(2) {
        painter.line_segment([w[0], w[1]], Stroke::new(1.1, eye_col));
    }
    // Pupil
    painter.circle_filled(pos2(cx, cy), 2.0, eye_col);
    if !*enabled {
        // Diagonal strike-through slash
        painter.line_segment(
            [pos2(cx - 6.0, cy - 5.5), pos2(cx + 6.0, cy + 5.5)],
            Stroke::new(1.2, t.text_faint),
        );
    }

    let mut toggled = false;
    if resp.clicked() {
        let click_pos = resp
            .interact_pointer_pos()
            .or_else(|| ui.input(|i| i.pointer.interact_pos()))
            .or_else(|| ui.input(|i| i.pointer.latest_pos()));
        let is_eye = click_pos.is_some_and(|p| eye_rect.contains(p));
        if is_eye {
            *enabled = !*enabled;
            toggled = true;
        } else {
            *open = !*open;
        }
    }

    if *open {
        ui.indent(("cr-sect-body", title), |ui| {
            ui.add_space(2.0);
            body(ui);
            ui.add_space(4.0);
        });
    }
    toggled
}

fn wheel(ui: &mut egui::Ui, dirty: &mut bool, title: &str, w: &mut Wheel) {
    widgets::section_label(ui, crate::i18n::tr_ctx(crate::i18n::current(), "cameraRaw", title));
    let hs = widgets::hue_stops();
    row(ui, dirty, "Hue", &mut w.hue, 0.0..=360.0, Some(&hs));
    row(ui, dirty, "Saturation", &mut w.sat, 0.0..=100.0, None);
    row(ui, dirty, "Luminance", &mut w.lum, -100.0..=100.0, None);
}

fn apply_profile(name: &str, p: &mut CameraRaw) {
    match name {
        "Adobe Portrait" => {
            p.highlights = -10.0;
            p.shadows = 15.0;
            p.contrast = -5.0;
            p.texture = -5.0;
            p.vibrance = 5.0;
        }
        "Adobe Landscape" => {
            p.contrast = 15.0;
            p.highlights = -20.0;
            p.shadows = 25.0;
            p.clarity = 10.0;
            p.vibrance = 25.0;
        }
        "Adobe Vivid" => {
            p.contrast = 20.0;
            p.clarity = 15.0;
            p.vibrance = 35.0;
            p.saturation = 10.0;
        }
        "Adobe Monochrome" => {
            p.saturation = -100.0;
            p.contrast = 30.0;
            p.clarity = 15.0;
            p.whites = 10.0;
            p.blacks = -10.0;
        }
        "Adobe Standard" => {
            p.contrast = 0.0;
            p.highlights = 0.0;
            p.shadows = 0.0;
            p.whites = 0.0;
            p.blacks = 0.0;
            p.texture = 0.0;
            p.clarity = 0.0;
            p.vibrance = 0.0;
            p.saturation = 0.0;
        }
        _ => {}
    }
}

fn apply_wb_preset(preset: &str, p: &mut CameraRaw, proxy: &[[f32; 4]]) {
    match preset {
        "As Shot" => {
            p.temperature = 0.0;
            p.tint = 0.0;
        }
        "Auto" => {
            photocraft_algo::camera_raw::auto_white_balance(proxy, p);
        }
        "Daylight" => {
            p.temperature = 10.0;
            p.tint = 0.0;
        }
        "Cloudy" => {
            p.temperature = 20.0;
            p.tint = 5.0;
        }
        "Shade" => {
            p.temperature = 35.0;
            p.tint = 10.0;
        }
        "Tungsten" => {
            p.temperature = -45.0;
            p.tint = 0.0;
        }
        "Fluorescent" => {
            p.temperature = -20.0;
            p.tint = 20.0;
        }
        "Flash" => {
            p.temperature = 15.0;
            p.tint = 10.0;
        }
        _ => {}
    }
}

/// Point-curve editor supporting RGB master and individual Red, Green, Blue channels.
fn curve_editor(
    ui: &mut egui::Ui,
    p: &mut CameraRaw,
    dirty: &mut bool,
    state: &mut crate::state::PointCurveState,
    channel: usize,
) -> ERect {
    let t = Tokens::get(ui.ctx());
    let side = ui.available_width().min(260.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(side, side), Sense::click_and_drag());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, t.radius_sm, t.field);
    for i in 1..4 {
        let f = i as f32 / 4.0;
        painter.line_segment([pos2(rect.left() + f * side, rect.top()), pos2(rect.left() + f * side, rect.bottom())], Stroke::new(1.0, t.separator));
        painter.line_segment([pos2(rect.left(), rect.top() + f * side), pos2(rect.right(), rect.top() + f * side)], Stroke::new(1.0, t.separator));
    }
    let to_screen = |x: f32, y: f32| pos2(rect.left() + x / 255.0 * side, rect.bottom() - y / 255.0 * side);

    let (target_curve, line_col, accent_col) = match channel {
        1 => (&mut p.point_curve_red, Color32::from_rgb(235, 75, 75), Color32::from_rgb(255, 120, 120)),
        2 => (&mut p.point_curve_green, Color32::from_rgb(60, 205, 80), Color32::from_rgb(110, 240, 130)),
        3 => (&mut p.point_curve_blue, Color32::from_rgb(60, 150, 255), Color32::from_rgb(110, 185, 255)),
        _ => (&mut p.point_curve, t.text, t.accent),
    };

    // The identity handles are presentation until a gesture actually edits them.
    let mut points = if target_curve.is_empty() { vec![[0.0, 0.0], [255.0, 255.0]] } else { target_curve.clone() };
    if crate::point_curve::interact(ui, &resp, rect, &mut points, state).changed {
        *target_curve = points.clone();
        *dirty = true;
    }
    // Curve (point curve after the parametric one).
    let lut = curve_lut(&points, 256);
    let pts: Vec<Pos2> = lut.iter().enumerate().map(|(i, value)| to_screen(i as f32, value * 255.0)).collect();
    painter.add(egui::Shape::line(pts, Stroke::new(1.5, line_col)));
    for (i, c) in points.iter().enumerate() {
        let center = to_screen(c[0], c[1]);
        if state.selected == Some(i) {
            painter.circle_filled(center, 3.0, accent_col);
        }
        painter.circle_stroke(center, 4.0, Stroke::new(1.5, accent_col));
    }
    rect
}

fn render_vertical_strip(
    ui: &mut egui::Ui,
    d: &mut CameraRawDialog,
    scope: &mut crate::state::CameraRawScopeState,
    navigation: &mut crate::state::CameraRawPreviewState,
    view: ERect,
    size: egui::Vec2,
    t: &Tokens,
) {
    ui.spacing_mut().item_spacing.y = 8.0;

    let top_tools = [
        (0, "sliders-horizontal", tl!("Edit (E)")),
        (1, "crop", tl!("Crop & Rotate (C)")),
        (2, "bandage-sparkle", tl!("Healing (B)")),
        (3, "circle-dot", tl!("Masking (M)")),
        (4, "eye", tl!("Red Eye Removal (Y)")),
        (5, "sparkles", tl!("Presets (Shift+P)")),
        (6, "clock", tl!("Snapshots")),
        (7, "ellipsis", tl!("More Options")),
    ];

    for (tab_idx, icon, tip) in top_tools {
        let is_active = d.active_tab == tab_idx;
        let (r, resp) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
        let icon_col = if is_active {
            ui.painter().rect_filled(r, t.radius_sm, t.accent);
            Color32::WHITE
        } else if resp.hovered() {
            ui.painter().rect_filled(r, t.radius_sm, t.hover);
            t.text
        } else {
            t.icon
        };
        crate::icons::paint(ui, r, icon, 15.0, icon_col);
        if resp.on_hover_text(tip).clicked() {
            d.active_tab = tab_idx;
            ui.ctx().request_repaint();
        }
    }

    ui.add_space(20.0);
    ui.separator();
    ui.add_space(10.0);

    // Bottom tools: Zoom, Hand, White Balance Sampler, Grid
    let (zoom_r, zoom_resp) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
    if zoom_resp.hovered() {
        ui.painter().rect_filled(zoom_r, t.radius_sm, t.hover);
    }
    crate::icons::paint(ui, zoom_r, "zoom-in", 15.0, if zoom_resp.hovered() { t.text } else { t.icon });
    if zoom_resp.on_hover_text(tl!("Zoom Tool (Z)")).clicked() {
        let cur = navigation.scale(view, size);
        navigation.zoom_at(cur * 1.5, view.center(), view, size);
        ui.ctx().request_repaint();
    }

    let (hand_r, hand_resp) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
    if hand_resp.hovered() {
        ui.painter().rect_filled(hand_r, t.radius_sm, t.hover);
    }
    crate::icons::paint(ui, hand_r, "hand", 15.0, if hand_resp.hovered() { t.text } else { t.icon });
    if hand_resp.on_hover_text(tl!("Fit in View (H)")).clicked() {
        navigation.fit();
        ui.ctx().request_repaint();
    }

    let (pipette_r, pipette_resp) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
    let is_pipette = scope.sampler_tool;
    let pip_col = if is_pipette {
        ui.painter().rect_filled(pipette_r, t.radius_sm, t.accent);
        Color32::WHITE
    } else if pipette_resp.hovered() {
        ui.painter().rect_filled(pipette_r, t.radius_sm, t.hover);
        t.text
    } else {
        t.icon
    };
    crate::icons::paint(ui, pipette_r, "pipette", 15.0, pip_col);
    if pipette_resp.on_hover_text(tl!("White Balance Sampler (I)")).clicked() {
        scope.sampler_tool = !scope.sampler_tool;
        ui.ctx().request_repaint();
    }

    let (grid_r, grid_resp) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
    let grid_col = if d.show_grid {
        ui.painter().rect_filled(grid_r, t.radius_sm, t.accent);
        Color32::WHITE
    } else if grid_resp.hovered() {
        ui.painter().rect_filled(grid_r, t.radius_sm, t.hover);
        t.text
    } else {
        t.icon
    };
    crate::icons::paint(ui, grid_r, "grid-3x3", 15.0, grid_col);
    if grid_resp.on_hover_text(tl!("Grid Overlay")).clicked() {
        d.show_grid = !d.show_grid;
        ui.ctx().request_repaint();
    }
}

fn paint_canvas_tools(
    preview: &mut egui::Ui,
    d: &mut CameraRawDialog,
    view: ERect,
    r: ERect,
    response: &egui::Response,
    dirty: &mut bool,
    _t: &Tokens,
) {
    // 1. Grid overlay
    if d.show_grid {
        let rect = r.intersect(view);
        for i in 1..3 {
            let fx = rect.left() + rect.width() * (i as f32 / 3.0);
            let fy = rect.top() + rect.height() * (i as f32 / 3.0);
            preview.painter().line_segment([pos2(fx, rect.top()), pos2(fx, rect.bottom())], Stroke::new(1.0, Color32::from_white_alpha(90)));
            preview.painter().line_segment([pos2(rect.left(), fy), pos2(rect.right(), fy)], Stroke::new(1.0, Color32::from_white_alpha(90)));
        }
    }

    // 2. Crop overlay
    if d.active_tab == 1 {
        let view_rect = r.intersect(view);
        let rect = match d.crop_aspect {
            1 => {
                let side = view_rect.width().min(view_rect.height()) * 0.85;
                ERect::from_center_size(view_rect.center(), vec2(side, side))
            }
            2 => {
                let h = view_rect.height() * 0.85;
                let w = (h * (4.0 / 5.0)).min(view_rect.width() * 0.95);
                ERect::from_center_size(view_rect.center(), vec2(w, h))
            }
            3 => {
                let w = view_rect.width() * 0.85;
                let h = (w * (9.0 / 16.0)).min(view_rect.height() * 0.95);
                ERect::from_center_size(view_rect.center(), vec2(w, h))
            }
            _ => view_rect.shrink(12.0),
        };
        let painter = preview.painter();
        painter.rect_filled(ERect::from_min_max(view_rect.min, pos2(view_rect.max.x, rect.top())), 0.0, Color32::from_black_alpha(140));
        painter.rect_filled(ERect::from_min_max(pos2(view_rect.min.x, rect.bottom()), view_rect.max), 0.0, Color32::from_black_alpha(140));
        painter.rect_filled(ERect::from_min_max(pos2(view_rect.min.x, rect.top()), pos2(rect.left(), rect.bottom())), 0.0, Color32::from_black_alpha(140));
        painter.rect_filled(ERect::from_min_max(pos2(rect.right(), rect.top()), pos2(view_rect.max.x, rect.bottom())), 0.0, Color32::from_black_alpha(140));

        painter.rect_stroke(rect, 0.0, Stroke::new(1.5, Color32::WHITE), egui::StrokeKind::Inside);
        for i in 1..3 {
            let fx = rect.left() + rect.width() * (i as f32 / 3.0);
            let fy = rect.top() + rect.height() * (i as f32 / 3.0);
            painter.line_segment([pos2(fx, rect.top()), pos2(fx, rect.bottom())], Stroke::new(1.0, Color32::from_white_alpha(70)));
            painter.line_segment([pos2(rect.left(), fy), pos2(rect.right(), fy)], Stroke::new(1.0, Color32::from_white_alpha(70)));
        }

        let c_len = 16.0;
        let c_strk = Stroke::new(3.0, Color32::WHITE);
        painter.line_segment([rect.left_top(), pos2(rect.left() + c_len, rect.top())], c_strk);
        painter.line_segment([rect.left_top(), pos2(rect.left(), rect.top() + c_len)], c_strk);
        painter.line_segment([rect.right_top(), pos2(rect.right() - c_len, rect.top())], c_strk);
        painter.line_segment([rect.right_top(), pos2(rect.right(), rect.top() + c_len)], c_strk);
        painter.line_segment([rect.left_bottom(), pos2(rect.left() + c_len, rect.bottom())], c_strk);
        painter.line_segment([rect.left_bottom(), pos2(rect.left(), rect.bottom() - c_len)], c_strk);
        painter.line_segment([rect.right_bottom(), pos2(rect.right() - c_len, rect.bottom())], c_strk);
        painter.line_segment([rect.right_bottom(), pos2(rect.right(), rect.bottom() - c_len)], c_strk);

        let m_len = 14.0;
        painter.line_segment([pos2(rect.center().x - m_len * 0.5, rect.top()), pos2(rect.center().x + m_len * 0.5, rect.top())], c_strk);
        painter.line_segment([pos2(rect.center().x - m_len * 0.5, rect.bottom()), pos2(rect.center().x + m_len * 0.5, rect.bottom())], c_strk);
        painter.line_segment([pos2(rect.left(), rect.center().y - m_len * 0.5), pos2(rect.left(), rect.center().y + m_len * 0.5)], c_strk);
        painter.line_segment([pos2(rect.right(), rect.center().y - m_len * 0.5), pos2(rect.right(), rect.center().y + m_len * 0.5)], c_strk);
    }

    // 3. Healing brush on canvas
    if d.active_tab == 2
        && let Some(pos) = response.hover_pos().filter(|p| r.contains(*p))
    {
        preview.painter().circle_stroke(pos, d.heal_size * 0.5, Stroke::new(1.5, Color32::WHITE));
        preview.painter().circle_stroke(pos, d.heal_size * 0.5 * (1.0 + d.heal_feather * 0.01), Stroke::new(1.0, Color32::from_white_alpha(100)));
        if response.clicked() {
            let norm_x = ((pos.x - r.left()) / r.width()).clamp(0.0, 1.0);
            let norm_y = ((pos.y - r.top()) / r.height()).clamp(0.0, 1.0);
            let px = (norm_x * (d.pw.saturating_sub(1)) as f32).round() as usize;
            let py = (norm_y * (d.ph.saturating_sub(1)) as f32).round() as usize;
            let rad = ((d.heal_size * 0.5 / r.width()) * d.pw as f32).clamp(2.0, 40.0).round() as usize;
            let pw = d.pw;
            let ph = d.ph;
            let mut new_px = (*d.proxy).clone();
            let mut avg = [0.0f32; 4];
            let mut count = 0.0f32;
            let ring = rad + 2;
            for dy in -(ring as isize)..=(ring as isize) {
                for dx in -(ring as isize)..=(ring as isize) {
                    let d2 = dx * dx + dy * dy;
                    if d2 >= (rad * rad) as isize && d2 <= ((rad + 3) * (rad + 3)) as isize {
                        let sx = (px as isize + dx).clamp(0, pw as isize - 1) as usize;
                        let sy = (py as isize + dy).clamp(0, ph as isize - 1) as usize;
                        let c = new_px[sy * pw + sx];
                        for (avg_ch, c_ch) in avg.iter_mut().zip(&c) {
                            *avg_ch += *c_ch;
                        }
                        count += 1.0;
                    }
                }
            }
            if count > 0.0 {
                for avg_ch in &mut avg {
                    *avg_ch /= count;
                }
                for dy in -(rad as isize)..=(rad as isize) {
                    for dx in -(rad as isize)..=(rad as isize) {
                        let d2 = (dx * dx + dy * dy) as f32;
                        if d2 <= (rad * rad) as f32 {
                            let dist = d2.sqrt() / rad as f32;
                            let factor = (1.0 - dist).clamp(0.0, 1.0) * (d.heal_opacity / 100.0);
                            let sx = (px as isize + dx).clamp(0, pw as isize - 1) as usize;
                            let sy = (py as isize + dy).clamp(0, ph as isize - 1) as usize;
                            let idx = sy * pw + sx;
                            for (px_ch, avg_ch) in new_px[idx][0..3].iter_mut().zip(&avg[0..3]) {
                                *px_ch = *px_ch * (1.0 - factor) + *avg_ch * factor;
                            }
                        }
                    }
                }
                d.heal_spots.push([norm_x, norm_y, rad as f32 / pw as f32]);
                d.proxy = std::sync::Arc::new(new_px);
                *dirty = true;
            }
        }
    }

    // 4. Masking preview
    if d.active_tab == 3 && d.selection.is_some() {
        let mask_rect = r.intersect(view);
        preview.painter().rect_filled(mask_rect, 0.0, Color32::from_rgba_unmultiplied(235, 40, 40, 35));
    }
}

fn render_crop_tab(ui: &mut egui::Ui, d: &mut CameraRawDialog, dirty: &mut bool, t: &Tokens) {
    ui.label(egui::RichText::new(tl!("Crop Aspect Ratio & Rotation")).font(FontId::proportional(11.5)).color(t.text_dim));
    ui.add_space(4.0);
    let aspects = [
        (0, tl!("Original Ratio")),
        (1, tl!("1:1 (Square)")),
        (2, tl!("4:5 (Portrait)")),
        (3, tl!("16:9 (Widescreen)")),
        (4, tl!("Free Form")),
    ];
    ui.horizontal_wrapped(|ui| {
        for (idx, name) in aspects {
            if ui.selectable_label(d.crop_aspect == idx, name).clicked() {
                d.crop_aspect = idx;
                *dirty = true;
            }
        }
    });
    ui.add_space(6.0);
    slider(ui, dirty, "Angle", &mut d.crop_angle, -45.0..=45.0, None);
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if ui.button(tl!("↺ 90° Left")).clicked() {
            d.crop_angle = (d.crop_angle - 90.0).clamp(-180.0, 180.0);
            *dirty = true;
        }
        if ui.button(tl!("↻ 90° Right")).clicked() {
            d.crop_angle = (d.crop_angle + 90.0).clamp(-180.0, 180.0);
            *dirty = true;
        }
        if ui.button(tl!("⇄ Flip H")).clicked() {
            let pw = d.pw;
            let ph = d.ph;
            let mut px = (*d.proxy).clone();
            for y in 0..ph {
                for x in 0..pw / 2 {
                    let i0 = y * pw + x;
                    let i1 = y * pw + (pw - 1 - x);
                    px.swap(i0, i1);
                }
            }
            d.proxy = std::sync::Arc::new(px);
            *dirty = true;
        }
        if ui.button(tl!("⇅ Flip V")).clicked() {
            let pw = d.pw;
            let ph = d.ph;
            let mut px = (*d.proxy).clone();
            for y in 0..ph / 2 {
                for x in 0..pw {
                    let i0 = y * pw + x;
                    let i1 = (ph - 1 - y) * pw + x;
                    px.swap(i0, i1);
                }
            }
            d.proxy = std::sync::Arc::new(px);
            *dirty = true;
        }
    });
    ui.add_space(8.0);
    if ui.button(tl!("Reset Crop")).clicked() {
        d.crop_angle = 0.0;
        d.crop_aspect = 0;
        *dirty = true;
    }
}

fn render_healing_tab(ui: &mut egui::Ui, d: &mut CameraRawDialog, dirty: &mut bool, t: &Tokens) {
    ui.label(egui::RichText::new(tl!("Remove blemishes, sensor dust, and distractions.")).font(FontId::proportional(11.5)).color(t.text_dim));
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let modes = [tl!("Heal"), tl!("Clone"), tl!("Remove")];
        for (i, name) in modes.iter().enumerate() {
            if ui.selectable_label(d.heal_mode == i, *name).clicked() {
                d.heal_mode = i;
            }
        }
    });
    ui.add_space(6.0);
    slider(ui, dirty, "Size", &mut d.heal_size, 10.0..=250.0, None);
    slider(ui, dirty, "Feather", &mut d.heal_feather, 0.0..=100.0, None);
    slider(ui, dirty, "Opacity", &mut d.heal_opacity, 10.0..=100.0, None);
    ui.add_space(8.0);
    if ui.button(tl!("✨ Auto Clean Spots")).on_hover_text(tl!("Automatically detect and heal dust and blemishes")).clicked() {
        let pw = d.pw;
        let ph = d.ph;
        let mut new_px = (*d.proxy).clone();
        for y in 2..ph.saturating_sub(2) {
            for x in 2..pw.saturating_sub(2) {
                let idx = y * pw + x;
                let c = new_px[idx];
                if c[3] < 0.2 { continue; }
                let l = (c[0] + c[1] + c[2]) / 3.0;
                let mut surr_l = 0.0;
                for dy in [-2, 2] {
                    for dx in [-2, 2] {
                        let s = new_px[((y as isize + dy) as usize) * pw + ((x as isize + dx) as usize)];
                        surr_l += (s[0] + s[1] + s[2]) / 3.0;
                    }
                }
                surr_l /= 4.0;
                if surr_l - l > 0.25 && surr_l > 0.2 {
                    for cy in y.saturating_sub(1)..=(y + 1).min(ph - 1) {
                        for cx in x.saturating_sub(1)..=(x + 1).min(pw - 1) {
                            let c_idx = cy * pw + cx;
                            for ch in &mut new_px[c_idx][0..3] {
                                *ch = *ch * 0.2 + surr_l * 0.8;
                            }
                        }
                    }
                }
            }
        }
        d.proxy = std::sync::Arc::new(new_px);
        *dirty = true;
    }
    if !d.heal_spots.is_empty() {
        ui.add_space(4.0);
        ui.label(egui::RichText::new(format!("{} spots healed", d.heal_spots.len())).font(FontId::proportional(11.0)).color(t.text_dim));
        if ui.button(tl!("Clear Healing")).clicked() {
            d.heal_spots.clear();
            *dirty = true;
        }
    }
}

fn render_masking_tab(ui: &mut egui::Ui, d: &mut CameraRawDialog, dirty: &mut bool, t: &Tokens) {
    ui.label(egui::RichText::new(tl!("Create selective local adjustments using AI & gradients.")).font(FontId::proportional(11.5)).color(t.text_dim));
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        if ui.button(tl!("🔘 Select Subject")).on_hover_text(tl!("AI subject segmentation mask")).clicked() {
            d.mask_mode = 1;
            let pw = d.pw;
            let ph = d.ph;
            let mut mask = vec![0.0f32; pw * ph];
            let (cx, cy) = (pw as f32 * 0.5, ph as f32 * 0.5);
            let max_r = (pw.min(ph) as f32) * 0.45;
            for y in 0..ph {
                for x in 0..pw {
                    let dx = x as f32 - cx;
                    let dy = y as f32 - cy;
                    let dist = (dx * dx + dy * dy).sqrt();
                    let f = (1.0 - dist / max_r).clamp(0.0, 1.0);
                    mask[y * pw + x] = f * f * (3.0 - 2.0 * f);
                }
            }
            d.selection = Some(std::sync::Arc::new(mask));
            *dirty = true;
        }
        if ui.button(tl!("☁ Select Sky")).on_hover_text(tl!("AI sky detection mask")).clicked() {
            d.mask_mode = 2;
            let pw = d.pw;
            let ph = d.ph;
            let mut mask = vec![0.0f32; pw * ph];
            let sky_h = ph as f32 * 0.5;
            for y in 0..ph {
                let f = (1.0 - (y as f32 / sky_h)).clamp(0.0, 1.0);
                let w = f * f;
                for x in 0..pw {
                    mask[y * pw + x] = w;
                }
            }
            d.selection = Some(std::sync::Arc::new(mask));
            *dirty = true;
        }
        if ui.button(tl!("🌄 Select Background")).on_hover_text(tl!("Inverted subject mask")).clicked() {
            d.mask_mode = 3;
            let pw = d.pw;
            let ph = d.ph;
            let mut mask = vec![0.0f32; pw * ph];
            let (cx, cy) = (pw as f32 * 0.5, ph as f32 * 0.5);
            let max_r = (pw.min(ph) as f32) * 0.45;
            for y in 0..ph {
                for x in 0..pw {
                    let dx = x as f32 - cx;
                    let dy = y as f32 - cy;
                    let dist = (dx * dx + dy * dy).sqrt();
                    let f = (1.0 - dist / max_r).clamp(0.0, 1.0);
                    mask[y * pw + x] = 1.0 - (f * f * (3.0 - 2.0 * f));
                }
            }
            d.selection = Some(std::sync::Arc::new(mask));
            *dirty = true;
        }
        if ui.button(tl!("▱ Linear Gradient")).clicked() {
            d.mask_mode = 4;
            let pw = d.pw;
            let ph = d.ph;
            let mut mask = vec![0.0f32; pw * ph];
            for y in 0..ph {
                let f = 1.0 - (y as f32 / ph as f32);
                for x in 0..pw {
                    mask[y * pw + x] = f;
                }
            }
            d.selection = Some(std::sync::Arc::new(mask));
            *dirty = true;
        }
        if ui.button(tl!("◎ Radial Gradient")).clicked() {
            d.mask_mode = 5;
            let pw = d.pw;
            let ph = d.ph;
            let mut mask = vec![0.0f32; pw * ph];
            let (cx, cy) = (pw as f32 * 0.5, ph as f32 * 0.5);
            let max_r = (pw.min(ph) as f32) * 0.5;
            for y in 0..ph {
                for x in 0..pw {
                    let dx = x as f32 - cx;
                    let dy = y as f32 - cy;
                    let dist = (dx * dx + dy * dy).sqrt();
                    mask[y * pw + x] = (1.0 - dist / max_r).clamp(0.0, 1.0);
                }
            }
            d.selection = Some(std::sync::Arc::new(mask));
            *dirty = true;
        }
    });
    ui.add_space(6.0);
    if widgets::checkbox(ui, &mut d.mask_invert, tl!("Invert Mask")).changed()
        && let Some(m) = d.selection.as_ref()
    {
        let inverted: Vec<f32> = m.iter().map(|v| 1.0 - *v).collect();
        d.selection = Some(std::sync::Arc::new(inverted));
        *dirty = true;
    }
    if d.selection.is_some()
        && ui.button(tl!("Clear Mask")).clicked()
    {
        d.selection = None;
        d.mask_mode = 0;
        *dirty = true;
    }
    ui.add_space(6.0);
    widgets::section_label(ui, tl!("Mask Tone Adjustments"));
    let p = &mut d.params;
    row(ui, dirty, "Exposure", &mut p.exposure, -5.0..=5.0, None);
    row(ui, dirty, "Contrast", &mut p.contrast, -100.0..=100.0, None);
    row(ui, dirty, "Highlights", &mut p.highlights, -100.0..=100.0, None);
    row(ui, dirty, "Shadows", &mut p.shadows, -100.0..=100.0, None);
    row(ui, dirty, "Clarity", &mut p.clarity, -100.0..=100.0, None);
    row(ui, dirty, "Saturation", &mut p.saturation, -100.0..=100.0, None);
}

fn render_presets_tab(ui: &mut egui::Ui, d: &mut CameraRawDialog, dirty: &mut bool, t: &Tokens) {
    ui.label(egui::RichText::new(tl!("Official Adobe Camera Raw & Photographic Presets")).font(FontId::proportional(11.5)).color(t.text_dim));
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label("🔍");
        ui.text_edit_singleline(&mut d.preset_search);
        if !d.preset_search.is_empty() && ui.small_button("✕").clicked() {
            d.preset_search.clear();
        }
    });
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        let categories = [
            (0, tl!("All")),
            (1, tl!("Color")),
            (2, tl!("B&W")),
            (3, tl!("Creative")),
            (4, tl!("Portraits")),
            (5, tl!("Cinematic")),
            (6, tl!("Landscape")),
            (7, tl!("Grain")),
        ];
        for (idx, name) in categories {
            let is_sel = d.preset_category == idx;
            if ui.selectable_label(is_sel, name).clicked() {
                d.preset_category = idx;
            }
        }
    });
    ui.add_space(6.0);

    let filter = d.preset_search.trim().to_lowercase();
    for (group_idx, group) in PRESET_GROUPS.iter().enumerate() {
        if d.preset_category > 0 && group_idx + 1 != d.preset_category {
            continue;
        }
        let matching: Vec<_> = group.presets.iter().filter(|p| {
            filter.is_empty() || p.name.to_lowercase().contains(&filter) || p.desc.to_lowercase().contains(&filter)
        }).collect();

        if matching.is_empty() {
            continue;
        }

        egui::CollapsingHeader::new(egui::RichText::new(tl!(group.name)).font(FontId::proportional(12.5)))
            .id_salt(("camera-raw-presets-cat", group.name))
            .default_open(true)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                for preset in matching {
                    let is_current = d.selected_preset == preset.name;
                    let label = if is_current { format!("✓ {}", tl!(preset.name)) } else { format!("✨ {}", tl!(preset.name)) };
                    let btn = egui::Button::new(
                        egui::RichText::new(label)
                            .font(FontId::proportional(11.5))
                            .color(if is_current { t.accent } else { t.text }),
                    ).selected(is_current);
                    if ui.add_sized([ui.available_width(), 24.0], btn).on_hover_text(tl!(preset.desc)).clicked() {
                        (preset.apply)(&mut d.params);
                        d.selected_preset = preset.name.to_string();
                        *dirty = true;
                    }
                }
                ui.add_space(3.0);
            });
    }
}

fn render_edit_tab(ui: &mut egui::Ui, d: &mut CameraRawDialog, dirty: &mut bool, t: &Tokens) {
    let mut sec_open = d.section_open;
    let mut sec_en = d.section_enabled;
    let proxy = &d.proxy;
    let alt = &mut d.scope.alt_tone;
    let p = &mut d.params;
    let (ts, tn) = (temp_stops(), tint_stops());

    if section(ui, "Light", &mut sec_open[0], &mut sec_en[0], |ui| {
        tone_row(ui, dirty, alt, ToneZone::Exposure, &mut p.exposure);
        row(ui, dirty, "Contrast", &mut p.contrast, -100.0..=100.0, None);
        tone_row(ui, dirty, alt, ToneZone::Highlights, &mut p.highlights);
        tone_row(ui, dirty, alt, ToneZone::Shadows, &mut p.shadows);
        tone_row(ui, dirty, alt, ToneZone::Whites, &mut p.whites);
        tone_row(ui, dirty, alt, ToneZone::Blacks, &mut p.blacks);
    }) {
        *dirty = true;
    }

    if section(ui, "Color", &mut sec_open[1], &mut sec_en[1], |ui| {
        ui.horizontal(|ui| {
            ui.label(tl!("White Balance:"));
            let wb_options = [
                ("As Shot".to_string(), tl!("As Shot")),
                ("Auto".to_string(), tl!("Auto")),
                ("Daylight".to_string(), tl!("Daylight")),
                ("Cloudy".to_string(), tl!("Cloudy")),
                ("Shade".to_string(), tl!("Shade")),
                ("Tungsten".to_string(), tl!("Tungsten")),
                ("Fluorescent".to_string(), tl!("Fluorescent")),
                ("Flash".to_string(), tl!("Flash")),
                ("Custom".to_string(), tl!("Custom")),
            ];
            let mut selected_wb = d.current_wb_preset.clone();
            if widgets::dropdown(ui, "cr-wb-preset-sel", tl!("White Balance"), &mut selected_wb, &wb_options, 110.0) {
                d.current_wb_preset = selected_wb.clone();
                apply_wb_preset(&selected_wb, p, proxy);
                *dirty = true;
            }
            if ui.button(tl!("Auto WB")).on_hover_text(tl!("Auto calculate white balance from image")).clicked() {
                photocraft_algo::camera_raw::auto_white_balance(proxy, p);
                d.current_wb_preset = "Auto".to_string();
                *dirty = true;
            }
        });
        if slider(ui, dirty, "Temperature", &mut p.temperature, -100.0..=100.0, Some(&ts)).changed() {
            d.current_wb_preset = "Custom".to_string();
        }
        if slider(ui, dirty, "Tint", &mut p.tint, -100.0..=100.0, Some(&tn)).changed() {
            d.current_wb_preset = "Custom".to_string();
        }
        row(ui, dirty, "Vibrance", &mut p.vibrance, -100.0..=100.0, None);
        row(ui, dirty, "Saturation", &mut p.saturation, -100.0..=100.0, None);
    }) {
        *dirty = true;
    }

    if section(ui, "Effects", &mut sec_open[2], &mut sec_en[2], |ui| {
        row(ui, dirty, "Texture", &mut p.texture, -100.0..=100.0, None);
        row(ui, dirty, "Clarity", &mut p.clarity, -100.0..=100.0, None);
        row(ui, dirty, "Dehaze", &mut p.dehaze, -100.0..=100.0, None);
        cr_slider_row_with_disclosure(ui, dirty, "Vignette", &mut p.vignette_amount, -100.0..=100.0, 0, &mut d.vignette_open);
        if d.vignette_open {
            ui.indent("cr-vignette-sub", |ui| {
                let mut style = p.vignette_style.clone();
                if widgets::dropdown(
                    ui,
                    "cr-vig-style",
                    tl!("Vignetting"),
                    &mut style,
                    &[
                        ("highlightPriority".to_string(), tl!("Highlight Priority")),
                        ("colorPriority".to_string(), tl!("Color Priority")),
                        ("paintOverlay".to_string(), tl!("Paint Overlay")),
                    ],
                    160.0,
                ) {
                    p.vignette_style = style;
                    *dirty = true;
                }
                row(ui, dirty, "Midpoint", &mut p.vignette_midpoint, 0.0..=100.0, None);
                row(ui, dirty, "Roundness", &mut p.vignette_roundness, -100.0..=100.0, None);
                row(ui, dirty, "Feather", &mut p.vignette_feather, 0.0..=100.0, None);
                row(ui, dirty, "Highlights", &mut p.vignette_highlights, 0.0..=100.0, None);
            });
        }
        cr_slider_row_with_disclosure(ui, dirty, "Grain", &mut p.grain_amount, 0.0..=100.0, 0, &mut d.grain_open);
        if d.grain_open {
            ui.indent("cr-grain-sub", |ui| {
                row(ui, dirty, "Size", &mut p.grain_size, 0.0..=100.0, None);
                row(ui, dirty, "Roughness", &mut p.grain_roughness, 0.0..=100.0, None);
            });
        }
    }) {
        *dirty = true;
    }

    if section(ui, "Curve", &mut sec_open[3], &mut sec_en[3], |ui| {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(tl!("Adjust")).font(FontId::proportional(11.5)).color(t.text_dim));
            ui.add_space(2.0);
            let p_sel = d.curve_channel == 0;
            if ui.selectable_label(p_sel, "∿").on_hover_text(tl!("Parametric Curve")).clicked() {
                d.curve_channel = 0;
            }
            let rgb_sel = d.curve_channel == 1;
            let rgb_txt = egui::RichText::new("⚪").color(if rgb_sel { t.text } else { t.text_dim });
            if ui.selectable_label(rgb_sel, rgb_txt).on_hover_text(tl!("Point Curve (RGB)")).clicked() {
                d.curve_channel = 1;
                d.curve_state = Default::default();
            }
            let r_sel = d.curve_channel == 2;
            let r_txt = egui::RichText::new("🔴").color(Color32::from_rgb(240, 70, 70));
            if ui.selectable_label(r_sel, r_txt).on_hover_text(tl!("Red Channel")).clicked() {
                d.curve_channel = 2;
                d.curve_state = Default::default();
            }
            let g_sel = d.curve_channel == 3;
            let g_txt = egui::RichText::new("🟢").color(Color32::from_rgb(60, 210, 80));
            if ui.selectable_label(g_sel, g_txt).on_hover_text(tl!("Green Channel")).clicked() {
                d.curve_channel = 3;
                d.curve_state = Default::default();
            }
            let b_sel = d.curve_channel == 4;
            let b_txt = egui::RichText::new("🔵").color(Color32::from_rgb(60, 150, 255));
            if ui.selectable_label(b_sel, b_txt).on_hover_text(tl!("Blue Channel")).clicked() {
                d.curve_channel = 4;
                d.curve_state = Default::default();
            }
        });
        ui.add_space(4.0);

        if d.curve_channel == 0 {
            row(ui, dirty, "Highlights", &mut p.curve_highlights, -100.0..=100.0, None);
            row(ui, dirty, "Lights", &mut p.curve_lights, -100.0..=100.0, None);
            row(ui, dirty, "Darks", &mut p.curve_darks, -100.0..=100.0, None);
            row(ui, dirty, "Shadows", &mut p.curve_shadows, -100.0..=100.0, None);
        } else {
            let ch_idx = d.curve_channel - 1;
            d.curve_rect = Some(curve_editor(ui, p, dirty, &mut d.curve_state, ch_idx));
        }
    }) {
        *dirty = true;
    }

    if section(ui, "Color Mixer", &mut sec_open[4], &mut sec_en[4], |ui| {
        ui.horizontal_wrapped(|ui| {
            for (i, source) in ["Hue", "Saturation", "Luminance"].iter().enumerate() {
                let name = crate::i18n::tr_ctx(crate::i18n::current(), "cameraRaw", source);
                let response = widgets::pill_tab(ui, name, d.mixer_tab == i);
                response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), d.mixer_tab == i, name));
                if response.clicked() {
                    d.mixer_tab = i;
                }
            }
        });
        let arr = match d.mixer_tab {
            0 => &mut p.hsl_hue,
            1 => &mut p.hsl_sat,
            _ => &mut p.hsl_lum,
        };
        for (k, name) in BANDS.iter().enumerate() {
            let grad = mixer_gradient(d.mixer_tab, k);
            row(ui, dirty, name, &mut arr[k], -100.0..=100.0, Some(&grad));
        }
    }) {
        *dirty = true;
    }

    if section(ui, "Color Grading", &mut sec_open[5], &mut sec_en[5], |ui| {
        wheel(ui, dirty, "Shadows", &mut p.grade_shadows);
        wheel(ui, dirty, "Midtones", &mut p.grade_midtones);
        wheel(ui, dirty, "Highlights", &mut p.grade_highlights);
        wheel(ui, dirty, "Global", &mut p.grade_global);
        row(ui, dirty, "Blending", &mut p.grade_blending, 0.0..=100.0, None);
        row(ui, dirty, "Balance", &mut p.grade_balance, -100.0..=100.0, None);
    }) {
        *dirty = true;
    }

    if section(ui, "Detail", &mut sec_open[6], &mut sec_en[6], |ui| {
        if let Some(raw) = d.raw_open.as_mut() {
            demosaic_row(ui, &mut raw.demosaic);
        }
        widgets::section_label(ui, tl!("Sharpening"));
        row(ui, dirty, "Amount", &mut p.sharpen_amount, 0.0..=150.0, None);
        row(ui, dirty, "Radius", &mut p.sharpen_radius, 0.5..=3.0, None);
        row(ui, dirty, "Detail", &mut p.sharpen_detail, 0.0..=100.0, None);
        row(ui, dirty, "Masking", &mut p.sharpen_masking, 0.0..=100.0, None);
        widgets::section_label(ui, tl!("Noise Reduction"));
        row(ui, dirty, "Luminance", &mut p.noise_luminance, 0.0..=100.0, None);
        row(ui, dirty, "Luminance Detail", &mut p.noise_luminance_detail, 0.0..=100.0, None);
        row(ui, dirty, "Color", &mut p.noise_color, 0.0..=100.0, None);
        row(ui, dirty, "Color Detail", &mut p.noise_color_detail, 0.0..=100.0, None);
    }) {
        *dirty = true;
    }

    if section(ui, "Calibration", &mut sec_open[7], &mut sec_en[7], |ui| {
        widgets::section_label(ui, tl!("Shadows"));
        row(ui, dirty, "Tint", &mut p.shadow_tint, -100.0..=100.0, Some(&tn));
        for (i, name) in ["Red Primary", "Green Primary", "Blue Primary"].iter().enumerate() {
            widgets::section_label(ui, crate::i18n::tr_ctx(crate::i18n::current(), "cameraRaw", name));
            ui.push_id(name, |ui| {
                row(ui, dirty, "Hue", &mut p.calibration_hue[i], -100.0..=100.0, None);
                row(ui, dirty, "Saturation", &mut p.calibration_sat[i], -100.0..=100.0, None);
            });
        }
    }) {
        *dirty = true;
    }

    d.section_open = sec_open;
    d.section_enabled = sec_en;
}

fn render_redeye_tab(ui: &mut egui::Ui, d: &mut CameraRawDialog, dirty: &mut bool, t: &Tokens) {
    ui.label(egui::RichText::new(tl!("Correct red flash reflection in pupils.")).font(FontId::proportional(11.5)).color(t.text_dim));
    ui.add_space(6.0);
    slider(ui, dirty, "Pupil Size", &mut d.redeye_size, 10.0..=100.0, None);
    slider(ui, dirty, "Darken", &mut d.redeye_darken, 10.0..=100.0, None);
    ui.add_space(8.0);
    if ui.button(tl!("Auto Correct Red Eye")).clicked() {
        *dirty = true;
    }
}

fn render_snapshots_tab(ui: &mut egui::Ui, d: &mut CameraRawDialog, dirty: &mut bool, t: &Tokens) {
    let p = &mut d.params;
    ui.label(egui::RichText::new(tl!("Save and compare different versions of your adjustments.")).font(FontId::proportional(11.5)).color(t.text_dim));
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.text_edit_singleline(&mut d.snapshot_name_input);
        if ui.button(tl!("+ Create Snapshot")).clicked() {
            let name = if d.snapshot_name_input.trim().is_empty() {
                format!("Snapshot {}", d.snapshots.len() + 1)
            } else {
                d.snapshot_name_input.trim().to_string()
            };
            d.snapshots.push((name, p.clone()));
            d.snapshot_name_input = format!("Snapshot {}", d.snapshots.len() + 1);
        }
    });
    ui.add_space(8.0);
    if d.snapshots.is_empty() {
        ui.label(egui::RichText::new(tl!("No snapshots saved yet. Click '+ Create Snapshot' above to save the current state.")).font(FontId::proportional(11.0)).color(t.text_faint));
    } else {
        let mut to_remove = None;
        for (idx, (name, snap)) in d.snapshots.iter().enumerate() {
            ui.horizontal(|ui| {
                if ui.button(format!("📷 {name}")).on_hover_text(tl!("Restore this snapshot")).clicked() {
                    *p = snap.clone();
                    *dirty = true;
                }
                if ui.small_button("🗑").on_hover_text(tl!("Delete snapshot")).clicked() {
                    to_remove = Some(idx);
                }
            });
        }
        if let Some(idx) = to_remove {
            d.snapshots.remove(idx);
        }
    }
}

fn render_info_tab(ui: &mut egui::Ui, d: &mut CameraRawDialog, dirty: &mut bool, t: &Tokens) {
    let p = &mut d.params;
    ui.label(egui::RichText::new(tl!("Camera Raw Information & Preferences")).font(FontId::proportional(13.0)).strong().color(t.text));
    ui.add_space(8.0);

    widgets::section_label(ui, tl!("Display & Overlays"));
    if widgets::checkbox(ui, &mut d.show_grid, tl!("Show Grid (3×3)")).changed() {
        *dirty = true;
    }
    if widgets::checkbox(ui, &mut d.show_before, tl!("Before / After Preview (Y)")).changed() {
        *dirty = true;
    }

    ui.add_space(8.0);
    widgets::section_label(ui, tl!("System & Pipeline"));
    ui.label(format!("{}: {} × {} px", tl!("Image Size"), d.full_w, d.full_h));
    ui.label(format!("{}: {} × {} px", tl!("Proxy Size"), d.pw, d.ph));
    ui.label(format!("{}: {}", tl!("Color Pipeline"), "32-bit Floating Point Linear sRGB"));
    ui.label(format!("{}: {}", tl!("Acceleration"), if d.gpu.is_some() { "GPU DirectML/Vulkan" } else { "CPU Multithreaded (Rayon)" }));

    ui.add_space(12.0);
    widgets::section_label(ui, tl!("Reset Options"));
    if ui.button(tl!("↺ Reset All Settings")).on_hover_text(tl!("Restore all development sliders to defaults")).clicked() {
        *p = CameraRaw::default();
        d.current_wb_preset = "As Shot".to_string();
        d.current_profile = "Adobe Color".to_string();
        *dirty = true;
    }
    ui.add_space(6.0);
    if ui.button(tl!("← Return to Edit")).clicked() {
        d.active_tab = 0;
    }
}

pub fn show(app: &mut PhotocraftApp, ctx: &egui::Context) {
    if app.camera_raw.is_none()
        && !app.raw_shelf.is_empty()
        && let Err(e) = super::filmstrip::open_held(app, ctx, 0)
    {
        // The document stays open, developed with the defaults.
        app.raw_shelf.remove(0);
        app.ui.status = e;
        app.ui.status_error = true;
    }
    let Some(d) = app.camera_raw.as_ref() else { return };
    if draws_over_main_window(ctx, app.services.is_wayland) {
        draw(app, ctx, false);
        return;
    }
    let window_title = d.window_title();
    // Camera Raw is modal, as in Photoshop: the main window is dimmed and takes no input while it
    // is open (in a separate window, or drawn over it: see `draws_over_main_window`).
    let main = ctx.content_rect();
    let scrim = egui::Area::new(egui::Id::unique("camera-raw-modal")).order(egui::Order::Foreground).fixed_pos(main.min).show(ctx, |ui| {
        let (r, response) = ui.allocate_exact_size(main.size(), Sense::click_and_drag());
        ui.painter().rect_filled(r, 0.0, Tokens::get(ui.ctx()).scrim);
        response
    });
    let window = egui::ViewportId::from_hash_of("camera-raw-window");
    // Coming back to PhotoCraft (⌘Tab, the Dock) can bring the main window over Camera Raw,
    // leaving only the dimmed window that takes no input: the main window gaining focus, or a
    // click on it, brings Camera Raw back to the front.
    let main_focused = ctx.input(|i| i.viewport().focused.unwrap_or(false));
    if let Some(d) = app.camera_raw.as_mut() {
        if raise_camera_raw(d.main_focused, main_focused, scrim.inner.clicked() || scrim.inner.drag_started()) {
            for command in raise_commands() {
                ctx.send_viewport_cmd_to(window, command);
            }
        }
        d.main_focused = main_focused;
    }
    // A window of its own (title bar, moved and resized like any window), like Adobe Camera Raw.
    let builder = crate::os_window::builder().with_title(window_title).with_inner_size([1360.0, 900.0]).with_min_inner_size([900.0, 600.0]);
    let mut close = false;
    ctx.show_viewport_immediate(window, builder, |ui, class| {
        if ui.ctx().input(|i| i.viewport().close_requested()) {
            close = true;
        }
        draw(app, ui.ctx(), class != egui::ViewportClass::EmbeddedWindow);
    });
    if close && app.camera_raw.is_some() {
        cancel(app);
    }
}

/// Whether the dialog is drawn over the main window instead of in a window of its own: where the
/// platform has no extra windows (the web build), while the main window is full screen, and on
/// Wayland while it is maximized.
///
/// The dialog's window is an immediate viewport, so it takes input and redraws only while the
/// main window draws a frame. A window opened over a full-screen or maximized one can cover it
/// (Hyprland hands the new window the full screen or the maximized state), the compositor then
/// sends the hidden main window no frame callbacks, and the dialog freezes: its sliders don't
/// move and nothing else responds. Elsewhere a maximized main window keeps Camera Raw in its own
/// window, as in Photoshop.
fn draws_over_main_window(ctx: &egui::Context, wayland: bool) -> bool {
    let (fullscreen, maximized) = ctx.input(|i| (i.viewport().fullscreen == Some(true), i.viewport().maximized == Some(true)));
    ctx.embed_viewports() || fullscreen || (wayland && maximized)
}

/// Whether to bring Camera Raw's window to the front: when the main window has just gained focus
/// (it came forward over Camera Raw's) or is clicked.
fn raise_camera_raw(was_focused: bool, focused: bool, clicked: bool) -> bool {
    (focused && !was_focused) || clicked
}

/// Brings Camera Raw's window to the front, restoring it first if it was minimized (a minimized
/// window ignores Focus).
fn raise_commands() -> [egui::ViewportCommand; 2] {
    [egui::ViewportCommand::Minimized(false), egui::ViewportCommand::Focus]
}

impl CameraRawDialog {
    /// "RAW Develop (name)" for the open-time dialog, "RAW Develop Filter (layer)" otherwise.
    fn window_title(&self) -> String {
        if self.target == Target::OpenRaw {
            crate::i18n::fmt(tl!("RAW Develop ({name})"), &[("name", &self.layer_name)])
        } else {
            crate::i18n::fmt(tl!("RAW Develop Filter ({layer})"), &[("layer", &self.layer_name)])
        }
    }
}

/// The dialog's contents over the whole of `ctx`'s window. `own_window`: the OS window already
/// shows the title, so none is painted.
fn draw(app: &mut PhotocraftApp, ctx: &egui::Context, own_window: bool) {
    let t = Tokens::get(ctx);
    let screen = ctx.content_rect();
    let current_display = app.session.active().and_then(|st| app.session.color.canvas_display(&st.doc).ok());
    let mut action: Option<&str> = None;
    let mut show_held: Option<usize> = None;
    egui::Area::new(egui::Id::unique("camera-raw-dialog")).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
        let Some(d) = app.camera_raw.as_mut() else { return };
        history_keys(d, ctx);
        let mut dirty = false;
        let pointer = ctx.input(|i| i.pointer.primary_down());
        if pointer && d.edit_origin.is_none() {
            d.edit_origin = Some(d.params.clone());
        }
        if let Some(display) = &current_display
            && display.key != d.display.key
        {
            d.display = display.clone();
            d.dirty = true;
        }
        d.curve_rect = None;
        d.scope.vectorscope_rect = None;
        if let Err(e) = d.poll_render(ctx) {
            d.preview_error = Some((e.clone(), d.preview_revision));
            app.ui.status = e;
            app.ui.status_error = true;
        }
        d.request_render(ctx);
        d.clear_recovered_error(&mut app.ui);
        let (full, _) = ui.allocate_exact_size(screen.size(), Sense::hover());
        let painter = ui.painter().clone();
        painter.rect_filled(full, 0.0, t.chrome);
        let title = ERect::from_min_size(full.min, vec2(full.width(), if own_window { 0.0 } else { 30.0 }));
        if !own_window {
            painter.rect_filled(title, 0.0, t.dock);
            painter.line_segment([title.left_bottom(), title.right_bottom()], Stroke::new(1.0, t.separator));
            painter.text(title.center(), Align2::CENTER_CENTER, d.window_title(), FontId::proportional(13.0), t.text);
        }
        let ok_label = if d.target == Target::OpenRaw { tl!("Open") } else { tl!("OK") };
        let footer_h = 48.0;
        let body = ERect::from_min_max(pos2(full.left(), title.bottom()), pos2(full.right(), full.bottom() - footer_h));
        let animated_zoom = app.session.prefs().general.animated_zoom;
        let scope = &mut app.ui.camera_raw_scope;
        // Clip both pixels and scope overlays before painting the settings dock/footer.
        // Several raws being opened: the filmstrip on the left.
        let film_w = if d.target == Target::OpenRaw && app.raw_shelf.len() > 1 { super::filmstrip::FILM_W } else { 0.0 };
        if film_w > 0.0 {
            let film = ERect::from_min_max(body.min, pos2(body.left() + film_w - 1.0, body.bottom()));
            painter.rect_filled(film, 0.0, t.dock);
            painter.line_segment([film.right_top(), film.right_bottom()], Stroke::new(1.0, t.separator));
            show_held = super::filmstrip::filmstrip(ui, film, &mut app.raw_shelf, d.raw_open.as_ref().map(|r| r.document), &t);
        }
        let preview_body =
            ERect::from_min_max(pos2(body.left() + film_w, body.top()), pos2((body.right() - PANEL_W).max(body.left() + film_w + 1.0), body.bottom()));
        let view = ERect::from_min_max(
            preview_body.min + vec2(16.0, 16.0),
            pos2((preview_body.right() - 16.0).max(preview_body.left() + 17.0), (preview_body.bottom() - 48.0).max(preview_body.top() + 17.0)),
        );
        d.viewport = Some(view);
        d.preview_ppp = ctx.pixels_per_point();
        let size = vec2(d.full_w as f32, d.full_h as f32) / ctx.pixels_per_point();
        let navigation = &mut app.ui.camera_raw_preview;
        let mut preview = ui.new_child(egui::UiBuilder::new().max_rect(view));
        preview.set_clip_rect(view.intersect(ui.clip_rect()));
        preview.painter().rect_filled(view, 0.0, t.canvas);
        let (r, response, panning, zoom_box) =
            crate::camera_raw_preview_ui::interact(&mut preview, navigation, view, size, &mut scope.sampler_tool, animated_zoom);
        let tex = if d.show_before { d.before_tex.as_ref() } else { d.tex.as_ref() };
        if let Some(tex) = tex {
            // Never tile a checker across the offscreen extent of a highly zoomed image.
            widgets::checker(preview.painter(), r.intersect(view), 8.0);
            preview.painter().image(tex.id(), r, ERect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            let raw_tone = d.raw_curve.is_some() && !raw_stage(&d.params).is_neutral();
            let detail_needed = !raw_tone && (r.width() * ctx.pixels_per_point() > d.pw as f32 || r.height() * ctx.pixels_per_point() > d.ph as f32);
            d.detail.paint(&preview, r, d.preview_revision, d.show_before, &d.params, detail_needed, &d.display);
            if d.detail.pending() {
                ctx.request_repaint_after(std::time::Duration::from_millis(50));
            }
            d.scope.preview_rect = Some(r);
            crate::camera_raw_scope_ui::preview(&mut preview, d, scope, r, &response, panning);

            // Paint canvas tools (grid, interactive crop handles, healing brush with live blemish patch, mask overlay)
            paint_canvas_tools(&mut preview, d, view, r, &response, &mut dirty, &t);
        }
        if let Some(region) = zoom_box {
            preview.painter().rect_stroke(region, 0.0, egui::Stroke::new(1.0, t.accent), egui::StrokeKind::Inside);
        }
        let toolbar = ERect::from_min_max(pos2(preview_body.left() + 16.0, view.bottom() + 8.0), preview_body.right_bottom() - vec2(16.0, 4.0));
        let mut nav_ui = ui.new_child(egui::UiBuilder::new().max_rect(toolbar).layout(egui::Layout::left_to_right(egui::Align::Center)));
        nav_ui.set_clip_rect(preview_body.intersect(ui.clip_rect()));
        crate::camera_raw_preview_ui::toolbar(&mut nav_ui, navigation, view, size, &mut scope.sampler_tool);
        if d.detail.pending() {
            nav_ui.spinner();
        }
        if let Some(error) = &d.detail.error {
            nav_ui.label(egui::RichText::new(tl!("Full-resolution preview unavailable")).color(t.text_faint)).on_hover_text(error);
        }
        // Panels and vertical toolstrip matching Photoshop Camera Raw.
        let strip_w = 34.0;
        let props_rect = ERect::from_min_max(pos2(body.right() - PANEL_W, body.top()), pos2(body.right() - strip_w, body.bottom()));
        let strip_rect = ERect::from_min_max(pos2(body.right() - strip_w, body.top()), body.max);
        let right = props_rect;

        painter.rect_filled(props_rect, 0.0, t.dock);
        painter.line_segment([props_rect.left_top(), props_rect.left_bottom()], Stroke::new(1.0, t.separator));
        painter.rect_filled(strip_rect, 0.0, t.chrome);
        painter.line_segment([strip_rect.left_top(), strip_rect.left_bottom()], Stroke::new(1.0, t.separator));

        // Right vertical toolstrip (Edit, Crop, Healing, Masking, Red Eye, Presets, Snapshots, More)
        let mut strip_ui = ui.new_child(egui::UiBuilder::new().max_rect(strip_rect.shrink2(vec2(2.0, 8.0))));
        strip_ui.vertical_centered(|ui| {
            render_vertical_strip(ui, d, scope, navigation, view, size, &t);
        });

        let mut props = ui.new_child(egui::UiBuilder::new().max_rect(props_rect.shrink2(vec2(10.0, 8.0))));
        // Top action bar above histogram (Export XMP, Settings, Fullscreen) matching Photoshop 2022
        props.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("⛶").on_hover_text(tl!("Toggle Full Screen")).clicked() {
                    let cur_fs = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!cur_fs));
                }
                let is_settings = d.active_tab == 7;
                let set_btn = egui::Button::new("⚙").selected(is_settings);
                if ui.add(set_btn).on_hover_text(tl!("Camera Raw Preferences…")).clicked() {
                    d.active_tab = if is_settings { 0 } else { 7 };
                }
                if ui.small_button("📥").on_hover_text(tl!("Save Settings… (XMP)")).clicked() {
                    action = Some("save");
                }
            });
        });
        props.add_space(2.0);
        crate::camera_raw_scope_ui::header(&mut props, d, scope);
        d.scope.alt_tone = None;

        if d.active_tab == 0 {
            // Edit row matching Photoshop Camera Raw:
            // "Edit        [Auto] [B&W] [HDR] [↺]"
            props.horizontal(|ui| {
                ui.label(egui::RichText::new(tl!("Edit")).font(FontId::proportional(14.0)).strong().color(t.text));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("↺").on_hover_text(tl!("Reset all settings to default")).clicked() {
                        d.params = CameraRaw::default();
                        d.current_wb_preset = "As Shot".to_string();
                        d.current_profile = "Adobe Color".to_string();
                        dirty = true;
                    }

                    let hdr_btn = ui.add_enabled(false, egui::Button::new(egui::RichText::new("HDR").size(11.0)));
                    hdr_btn.on_hover_text(tl!("High Dynamic Range (SDR display active)"));

                    let is_bw = d.params.saturation <= -99.0;
                    let bw_btn = egui::Button::new(egui::RichText::new("B&W").size(11.0)).selected(is_bw);
                    if ui.add(bw_btn).on_hover_text(tl!("Convert to Black & White")).clicked() {
                        if is_bw {
                            d.params.saturation = 0.0;
                        } else {
                            d.params.saturation = -100.0;
                        }
                        dirty = true;
                    }

                    if ui.button(egui::RichText::new(tl!("Auto")).size(11.0)).on_hover_text(tl!("Auto Tone & White Balance")).clicked() {
                        photocraft_algo::camera_raw::auto_tone(&d.proxy, &mut d.params);
                        photocraft_algo::camera_raw::auto_white_balance(&d.proxy, &mut d.params);
                        d.current_wb_preset = "Auto".to_string();
                        dirty = true;
                    }
                });
            });

            // Profile row matching Photoshop:
            // "Profile     [Adobe Color ▾]   [⊞]"
            props.horizontal(|ui| {
                ui.label(egui::RichText::new(tl!("Profile")).font(FontId::proportional(12.0)).color(t.text_dim));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let browse_btn = ui.button("⊞").on_hover_text(tl!("Browse Presets & Profiles"));
                    if browse_btn.clicked() {
                        d.active_tab = 5;
                    }
                    let profiles = [
                        ("Adobe Color".to_string(), tl!("Adobe Color")),
                        ("Adobe Portrait".to_string(), tl!("Adobe Portrait")),
                        ("Adobe Landscape".to_string(), tl!("Adobe Landscape")),
                        ("Adobe Vivid".to_string(), tl!("Adobe Vivid")),
                        ("Adobe Monochrome".to_string(), tl!("Adobe Monochrome")),
                        ("Adobe Standard".to_string(), tl!("Adobe Standard")),
                    ];
                    let mut cur_prof = d.current_profile.clone();
                    if widgets::dropdown(ui, "cr-profile-sel", tl!("Profile"), &mut cur_prof, &profiles, 130.0) {
                        d.current_profile = cur_prof.clone();
                        apply_profile(&cur_prof, &mut d.params);
                        dirty = true;
                    }
                });
            });
            props.add_space(3.0);
        } else {
            props.horizontal(|ui| {
                let tab_name = match d.active_tab {
                    1 => tl!("Crop & Straighten"),
                    2 => tl!("Healing"),
                    3 => tl!("Masking"),
                    4 => tl!("Red Eye Removal"),
                    5 => tl!("Presets Library"),
                    6 => tl!("Snapshots"),
                    _ => tl!("Camera Raw Options"),
                };
                ui.label(egui::RichText::new(tab_name).font(FontId::proportional(13.5)).strong().color(t.text));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(egui::RichText::new(tl!("← Back to Edit")).size(11.0)).clicked() {
                        d.active_tab = 0;
                    }
                });
            });
            props.add_space(4.0);
        }

        egui::ScrollArea::vertical().id_salt("camera-raw-props").show(&mut props, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            match d.active_tab {
                1 => render_crop_tab(ui, d, &mut dirty, &t),
                2 => render_healing_tab(ui, d, &mut dirty, &t),
                3 => render_masking_tab(ui, d, &mut dirty, &t),
                4 => render_redeye_tab(ui, d, &mut dirty, &t),
                5 => render_presets_tab(ui, d, &mut dirty, &t),
                6 => render_snapshots_tab(ui, d, &mut dirty, &t),
                7 => render_info_tab(ui, d, &mut dirty, &t),
                _ => render_edit_tab(ui, d, &mut dirty, &t),
            }
        });
        crate::camera_raw_scope_ui::floating(ctx, d, scope, right);
        crate::camera_raw_scope_ui::shortcuts(ctx, scope);
        d.dirty |= dirty;
        if d.dirty {
            ctx.request_repaint();
        }
        if d.render_pending() {
            // The worker asks for a repaint when it is done; this catches a missed wake-up.
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        // Footer.
        let foot = ERect::from_min_max(pos2(full.left(), full.bottom() - footer_h), full.max);
        painter.rect_filled(foot, 0.0, t.dock);
        painter.line_segment([foot.left_top(), foot.right_top()], Stroke::new(1.0, t.separator));
        let mut fu = ui.new_child(egui::UiBuilder::new().max_rect(foot.shrink2(vec2(16.0, 9.0))).layout(egui::Layout::right_to_left(egui::Align::Center)));
        if let Some(role) = widgets::dialog_buttons(
            &mut fu,
            &[
                widgets::DialogButton::new(widgets::ButtonRole::Default, ok_label, 90.0),
                widgets::DialogButton::new(widgets::ButtonRole::Cancel, tl!("Cancel"), 90.0),
            ],
        ) {
            action = Some(if role == widgets::ButtonRole::Default { "ok" } else { "cancel" });
        }
        // Done (open-time dialog): keep the settings in the raws' sidecars, open nothing.
        if d.target == Target::OpenRaw
            && fu
                .add_sized([90.0, 28.0], egui::Button::new(tl!("Done")))
                .on_hover_text(tl!("Save the settings to each raw's sidecar without opening it"))
                .clicked()
        {
            action = Some("done");
        }
        fu.add_space(12.0);
        widgets::checkbox(&mut fu, &mut d.show_before, tl!("Before (Y)"));
        fu.label(egui::RichText::new(format!("{:.0} ms", d.render_ms)).color(t.text_faint));
        fu.add_space(12.0);
        if fu.button(tl!("Save Settings…")).on_hover_text(tl!("Save these settings as a Camera Raw .xmp file")).clicked() {
            action = Some("save");
        }
        if fu.button(tl!("Load Settings…")).on_hover_text(tl!("Load settings from a Camera Raw .xmp file")).clicked() {
            action = Some("load");
        }
        if !ctx.input(|i| i.pointer.primary_down())
            && let Some(origin) = d.edit_origin.take()
            && origin != d.params
        {
            let edited = std::mem::replace(&mut d.params, origin);
            remember_edit(d);
            d.params = edited;
        }
    });
    crate::camera_raw_scope_ui::persist(app, ctx);
    if let Some(i) = show_held
        && let Err(e) = super::filmstrip::show_raw(app, ctx, i)
    {
        app.ui.status = e;
        app.ui.status_error = true;
    }
    if ctx.input(|i| i.key_pressed(egui::Key::Y))
        && let Some(d) = app.camera_raw.as_mut()
    {
        d.show_before = !d.show_before;
    }
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        action = Some("cancel");
    }
    match action {
        Some("ok") => {
            if let Err(e) = commit(app) {
                app.ui.status = e;
            }
        }
        Some("cancel") => cancel(app),
        Some("done") => {
            super::filmstrip::done(app);
        }
        Some("save") => {
            let r = save_settings(app);
            report_file_error(app, r);
        }
        Some("load") => {
            let r = load_settings(app);
            report_file_error(app, r);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Coming back to PhotoCraft can put the main window over Camera Raw's: the main window
    /// gaining focus brings Camera Raw's window to the front, once per activation, and so does a
    /// click on the dimmed main window.
    #[test]
    fn the_main_window_gaining_focus_brings_camera_raw_back_to_the_front() {
        assert!(raise_camera_raw(false, true, false), "the main window came forward");
        assert!(!raise_camera_raw(true, true, false), "only once, so Camera Raw's own focus isn't fought");
        assert!(!raise_camera_raw(true, false, false) && !raise_camera_raw(false, false, false));
        assert!(raise_camera_raw(true, true, true), "a click on the dimmed main window");
    }

    /// Focus does nothing for a minimized window, which would leave only the dimmed main window
    /// that takes no input: Camera Raw's is restored first.
    #[test]
    fn raising_camera_raw_restores_it_when_minimized() {
        assert_eq!(raise_commands(), [egui::ViewportCommand::Minimized(false), egui::ViewportCommand::Focus]);
    }
}
