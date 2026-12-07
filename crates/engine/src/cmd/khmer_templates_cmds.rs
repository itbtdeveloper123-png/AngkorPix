//! 1-Click Khmer Design Templates (`file.newKhmerTemplate`):
//! Creates ready-to-edit, multi-layer Khmer graphic design documents (Wedding Card, Certificate,
//! Promo Poster, Business Name Card, Social Media Cover, Standee Banner) with editable Khmer
//! typography, Royal Gold / 3D layer styles, and decorative borders.

use photocraft_color::{BlendMode, Color, ColorMode, PixelFormat};
use photocraft_doc::text::{CharStyle, ParagraphRun, ParagraphStyle, TextAlign, TextRun, TextShape};
use photocraft_doc::{
    Affine, Bevel, BevelStyle, BevelTechnique, Contour, Effect, FxCommon, FxPaint, Gradient, GradientStyle, Layer, LayerContent, Shadow, Size, StrokeFx,
    StrokePosition, TextLayer,
};
use photocraft_geom::Rect;
use photocraft_raster::Surface;
use serde_json::{Value, json};

use crate::commands::CommandSpec;
use crate::{EngineError, Result, Session};

pub fn specs() -> Vec<CommandSpec> {
    vec![CommandSpec {
        id: "file.newKhmerTemplate",
        label: "New Khmer Design Template",
        menu: &["File", "Khmer Templates"],
        shortcut: None,
        params: r#"{"template":"weddingCard"|"certificate"|"promoPoster"|"nameCard"|"socialCover"|"standee"="weddingCard"} → opens a ready-to-edit multi-layer Khmer design template"#,
        enabled: |_| Ok(()),
        run: run_new_khmer_template,
        journal: true,
    }]
}

fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::rgba(f32::from(r) / 255.0, f32::from(g) / 255.0, f32::from(b) / 255.0, 1.0)
}

/// Renders a smooth vertical or radial gradient backdrop with an optional ornamental double border.
fn make_backdrop_surface(
    w: u32,
    h: u32,
    top: [f32; 3],
    bottom: [f32; 3],
    glow: Option<([f32; 3], f32, f32, f32)>,
    border_color: Option<[f32; 3]>,
) -> Surface {
    let uw = w as usize;
    let uh = h as usize;
    let mut flat = vec![0.0f32; uw.saturating_mul(uh).saturating_mul(4)];
    let fw = (uw.max(1) - 1).max(1) as f32;
    let fh = (uh.max(1) - 1).max(1) as f32;

    let margin_outer = ((uw.min(uh) as f32) * 0.042).round() as usize;
    let margin_inner = margin_outer + ((uw.min(uh) as f32) * 0.014).round().max(6.0) as usize;
    let thick_outer = ((uw.min(uh) as f32) * 0.005).round().max(3.0) as usize;
    let thick_inner = ((uw.min(uh) as f32) * 0.0025).round().max(2.0) as usize;

    for y in 0..uh {
        let ty = y as f32 / fh;
        for x in 0..uw {
            let tx = x as f32 / fw;
            let mut r = top[0] + (bottom[0] - top[0]) * ty;
            let mut g = top[1] + (bottom[1] - top[1]) * ty;
            let mut b = top[2] + (bottom[2] - top[2]) * ty;

            if let Some((gc, cx, cy, rad)) = glow {
                let dx = tx - cx;
                let dy = ty - cy;
                let d = (dx * dx + dy * dy).sqrt() / rad.max(0.05);
                if d < 1.0 {
                    let k = (1.0 - d * d).powi(2) * 0.32;
                    r = (r + gc[0] * k).min(1.0);
                    g = (g + gc[1] * k).min(1.0);
                    b = (b + gc[2] * k).min(1.0);
                }
            }

            if let Some(bc) = border_color {
                let on_outer = ((x >= margin_outer && x < uw.saturating_sub(margin_outer))
                    && ((y >= margin_outer && y < margin_outer + thick_outer)
                        || (y + margin_outer + thick_outer >= uh && y + margin_outer < uh)))
                    || ((y >= margin_outer && y < uh.saturating_sub(margin_outer))
                        && ((x >= margin_outer && x < margin_outer + thick_outer)
                            || (x + margin_outer + thick_outer >= uw && x + margin_outer < uw)));

                let on_inner = ((x >= margin_inner && x < uw.saturating_sub(margin_inner))
                    && ((y >= margin_inner && y < margin_inner + thick_inner)
                        || (y + margin_inner + thick_inner >= uh && y + margin_inner < uh)))
                    || ((y >= margin_inner && y < uh.saturating_sub(margin_inner))
                        && ((x >= margin_inner && x < margin_inner + thick_inner)
                            || (x + margin_inner + thick_inner >= uw && x + margin_inner < uw)));

                if on_outer || on_inner {
                    r = bc[0];
                    g = bc[1];
                    b = bc[2];
                }
            }

            let i = (y * uw + x) * 4;
            flat[i] = r;
            flat[i + 1] = g;
            flat[i + 2] = b;
            flat[i + 3] = 1.0;
        }
    }

    let mut surf = Surface::new(PixelFormat::RGBA8);
    surf.write_region(Rect::from_xywh(0, 0, w, h), &flat);
    surf
}

/// Renders a clean pill/ribbon accent bar layer (e.g. CTA button or decorative divider).
fn make_bar_layer(name: &str, x: i32, y: i32, w: u32, h: u32, color: [f32; 4]) -> Layer {
    let total = (w as usize).saturating_mul(h as usize);
    let mut flat = Vec::with_capacity(total.saturating_mul(4));
    for _ in 0..total {
        flat.extend_from_slice(&color);
    }
    let mut surf = Surface::new(PixelFormat::RGBA8);
    surf.write_region(Rect::from_xywh(x, y, w, h), &flat);
    Layer::new(name, LayerContent::Raster(surf))
}

fn make_text_layer(name: &str, text: &str, font: &str, size_pt: f32, color: Color, x: f64, y: f64, align: TextAlign, bold: bool) -> Layer {
    let char_style = CharStyle {
        size_pt,
        color,
        font_family: font.to_string(),
        faux_bold: bold,
        ..Default::default()
    };
    let para_style = ParagraphStyle { align, ..Default::default() };
    let mut t = TextLayer {
        text: text.to_string(),
        font_family: font.to_string(),
        size_pt,
        color,
        transform: Affine::translate(x, y),
        runs: vec![TextRun { len: text.len(), style: char_style }],
        paragraphs: vec![ParagraphRun { len: text.len(), style: para_style }],
        shape: TextShape::Point,
        ..Default::default()
    };
    t.sync_summary();
    Layer::new(name, LayerContent::Text(t))
}

fn apply_royal_gold_fx(layer: &mut Layer, mode: ColorMode) {
    layer.effects.enabled = true;
    layer.effects.items = vec![
        Effect::GradientOverlay {
            common: FxCommon::new(BlendMode::Normal, 1.0),
            gradient: Gradient {
                stops: vec![(0.0, rgb(146, 86, 6)), (0.5, rgb(245, 208, 92)), (1.0, rgb(255, 245, 195))],
                opacity_stops: Vec::new(),
                style: GradientStyle::Linear,
                angle: 90.0,
                scale: 1.0,
                reverse: false,
                align: true,
                offset: (0.0, 0.0),
            },
            dither: false,
            interpolation: None,
        }
        .in_mode(mode),
        Effect::BevelEmboss(Bevel {
            enabled: true,
            style: BevelStyle::InnerBevel,
            technique: BevelTechnique::ChiselHard,
            depth: 3.5,
            up: true,
            size: 6.0,
            soften: 1.0,
            angle: 120.0,
            altitude: 58.0,
            use_global_light: false,
            gloss_contour: Contour::Linear,
            gloss_anti_alias: false,
            highlight: FxCommon::new(BlendMode::Screen, 0.8),
            highlight_color: rgb(255, 250, 220),
            shadow: FxCommon::new(BlendMode::Multiply, 0.7),
            shadow_color: rgb(62, 32, 0),
            contour: None,
            texture: None,
        })
        .in_mode(mode),
        Effect::Stroke(StrokeFx {
            common: FxCommon::new(BlendMode::Normal, 0.85),
            size: 1.5,
            position: StrokePosition::Outside,
            paint: FxPaint::Color(rgb(96, 54, 4)),
            overprint: false,
        })
        .in_mode(mode),
        Effect::DropShadow(Shadow {
            common: FxCommon::new(BlendMode::Multiply, 0.65),
            color: rgb(20, 8, 0),
            angle: 120.0,
            use_global_light: false,
            distance: 8.0,
            spread: 0.1,
            size: 12.0,
            contour: Contour::Linear,
            anti_alias: true,
            noise: 0.0,
            knocks_out: true,
        })
        .in_mode(mode),
    ];
}

struct TemplateSpec {
    title: &'static str,
    width: u32,
    height: u32,
    dpi: f32,
}

fn spec_for(id: &str) -> Option<TemplateSpec> {
    match id {
        "weddingCard" => Some(TemplateSpec { title: "Khmer Wedding Card (ធៀបការខ្មែរ)", width: 1200, height: 1660, dpi: 300.0 }),
        "certificate" => Some(TemplateSpec { title: "Khmer Certificate A4 (វិញ្ញាបនបត្រ)", width: 1754, height: 1240, dpi: 150.0 }),
        "promoPoster" => Some(TemplateSpec { title: "Khmer Promo Poster (ផ្ទាំងផ្សព្វផ្សាយ)", width: 1080, height: 1350, dpi: 150.0 }),
        "nameCard" => Some(TemplateSpec { title: "Cambodian Name Card (នាមប័ណ្ណ)", width: 1063, height: 638, dpi: 300.0 }),
        "socialCover" => Some(TemplateSpec { title: "Facebook & YouTube Cover", width: 1640, height: 924, dpi: 150.0 }),
        "standee" => Some(TemplateSpec { title: "Khmer Standee Banner (បដា Standee)", width: 800, height: 2000, dpi: 150.0 }),
        _ => None,
    }
}

fn build_template_layers(id: &str, w: u32, h: u32, mode: ColorMode) -> Vec<Layer> {
    let cx = f64::from(w) * 0.5;
    let fh = f64::from(h);
    match id {
        "weddingCard" => {
            let bg = Layer::new(
                "Royal Maroon Silk Backdrop",
                LayerContent::Raster(make_backdrop_surface(
                    w,
                    h,
                    [0.36, 0.04, 0.08],
                    [0.14, 0.01, 0.03],
                    Some(([0.85, 0.55, 0.15], 0.5, 0.35, 0.55)),
                    Some([0.88, 0.72, 0.32]),
                )),
            );
            let mut title = make_text_layer("ចំណងជើងធៀបការ", "សិរីមង្គលអាពាហ៍ពិពាហ៍", "Khmer OS Muol Light", 54.0, rgb(250, 215, 110), cx, fh * 0.22, TextAlign::Center, false);
            apply_royal_gold_fx(&mut title, mode);
            let sub = make_text_layer("អញ្ជើញភ្ញៀវ", "សូមគោរពអញ្ជើញ ឯកឧត្តម លោកជំទាវ អ្នកឧកញ៉ា លោក លោកស្រី", "Kantumruy Pro", 26.0, rgb(248, 232, 195), cx, fh * 0.33, TextAlign::Center, false);
            let divider = make_bar_layer("បន្ទាត់មាសតុបតែង", (w as i32) / 4, (fh * 0.40) as i32, w / 2, 4, [0.90, 0.74, 0.32, 0.9]);
            let mut couple = make_text_layer("ឈ្មោះគូស្វាមីភរិយា", "សុខ ដារ៉ា  ♥  ចន្ទ្រា សុវណ្ណ", "Khmer OS Muol Light", 48.0, rgb(255, 228, 140), cx, fh * 0.52, TextAlign::Center, false);
            apply_royal_gold_fx(&mut couple, mode);
            let date = make_text_layer("កាលបរិច្ឆេទ", "ថ្ងៃអាទិត្យ ទី ១៥ ខែ កុម្ភៈ ឆ្នាំ ២០២៦ · វេលាម៉ោង ៥:០០ ល្ងាច", "Kantumruy Pro", 26.0, rgb(255, 240, 210), cx, fh * 0.67, TextAlign::Center, true);
            let venue = make_text_layer("ទីតាំងកម្មវិធី", "មជ្ឈមណ្ឌលសន្និបាត និងពិព័រណ៍កោះពេជ្រ · រាជធានីភ្នំពេញ", "Kantumruy Pro", 24.0, rgb(235, 210, 165), cx, fh * 0.75, TextAlign::Center, false);
            vec![bg, divider, sub, title, couple, date, venue]
        }
        "certificate" => {
            let bg = Layer::new(
                "Ivory Parchment & Gold Border",
                LayerContent::Raster(make_backdrop_surface(
                    w,
                    h,
                    [0.99, 0.97, 0.92],
                    [0.95, 0.91, 0.82],
                    Some(([1.0, 0.98, 0.92], 0.5, 0.45, 0.65)),
                    Some([0.78, 0.60, 0.18]),
                )),
            );
            let kingdom = make_text_layer("បាវចនាជាតិ", "ព្រះរាជាណាចក្រកម្ពុជា · ជាតិ សាសនា ព្រះមហាក្សត្រ", "Khmer OS Muol Light", 28.0, rgb(24, 42, 82), cx, fh * 0.16, TextAlign::Center, false);
            let mut title = make_text_layer("ចំណងជើងវិញ្ញាបនបត្រ", "វិញ្ញាបនបត្របញ្ជាក់ការសិក្សា", "Khmer OS Muol Light", 60.0, rgb(184, 134, 11), cx, fh * 0.30, TextAlign::Center, false);
            apply_royal_gold_fx(&mut title, mode);
            let subtitle = make_text_layer("សូមប្រគល់ជូន", "សូមប្រគល់វិញ្ញាបនបត្រនេះជូនដល់", "Kantumruy Pro", 28.0, rgb(65, 65, 72), cx, fh * 0.42, TextAlign::Center, false);
            let recipient = make_text_layer("ឈ្មោះសិក្ខាកាម", "សុខ វិបុល", "Khmer OS Muol Light", 56.0, rgb(20, 46, 98), cx, fh * 0.55, TextAlign::Center, true);
            let desc = make_text_layer("ខ្លឹមសារបញ្ជាក់", "ដែលបានបញ្ចប់វគ្គបណ្តុះបណ្តាល ឌីហ្សាញក្រាហ្វិកកម្រិតអាជីព ដោយជោគជ័យ", "Kantumruy Pro", 26.0, rgb(55, 55, 62), cx, fh * 0.67, TextAlign::Center, false);
            let sign = make_text_layer("ហត្ថលេខា", "រាជធានីភ្នំពេញ, ថ្ងៃទី ០៧ ខែ ធ្នូ ឆ្នាំ ២០២៦        នាយកគ្រប់គ្រង", "Kantumruy Pro", 24.0, rgb(45, 45, 52), cx, fh * 0.83, TextAlign::Center, false);
            vec![bg, kingdom, title, subtitle, recipient, desc, sign]
        }
        "promoPoster" => {
            let bg = Layer::new(
                "Luxury Emerald & Gold Backdrop",
                LayerContent::Raster(make_backdrop_surface(
                    w,
                    h,
                    [0.05, 0.16, 0.18],
                    [0.02, 0.05, 0.08],
                    Some(([0.95, 0.68, 0.18], 0.5, 0.46, 0.55)),
                    Some([0.92, 0.72, 0.22]),
                )),
            );
            let badge = make_bar_layer("ផ្ទាំងប្រូម៉ូសិន", (w as i32) / 5, (fh * 0.77) as i32, (w * 3) / 5, 86, [0.92, 0.58, 0.08, 0.96]);
            let kicker = make_text_layer("ស្លាកយីហោ", "ANGKORPIX STUDIO · ការផ្តល់ជូនពិសេស", "Kantumruy Pro", 26.0, rgb(245, 208, 108), cx, fh * 0.14, TextAlign::Center, true);
            let mut headline = make_text_layer("ចំណងជើងធំ", "បញ្ចុះតម្លៃពិសេស ៥០%", "Khmer OS Muol Light", 64.0, rgb(255, 224, 120), cx, fh * 0.27, TextAlign::Center, true);
            apply_royal_gold_fx(&mut headline, mode);
            let sub = make_text_layer("ព័ត៌មានលម្អិត", "គុណភាពខ្ពស់ · ដឹកជញ្ជូនឥតគិតថ្លៃទូទាំងប្រទេស", "Kantumruy Pro", 30.0, rgb(240, 246, 250), cx, fh * 0.68, TextAlign::Center, false);
            let cta = make_text_layer("លេខទំនាក់ទំនង", "កម្ម៉ង់ឥឡូវនេះ · 012 345 678", "Kantumruy Pro", 32.0, rgb(18, 18, 22), cx, fh * 0.815, TextAlign::Center, true);
            vec![bg, badge, kicker, headline, sub, cta]
        }
        "nameCard" => {
            let bg = Layer::new(
                "Obsidian & Gold Card Backdrop",
                LayerContent::Raster(make_backdrop_surface(
                    w,
                    h,
                    [0.08, 0.09, 0.12],
                    [0.03, 0.04, 0.06],
                    Some(([0.88, 0.68, 0.22], 0.82, 0.25, 0.55)),
                    Some([0.85, 0.68, 0.28]),
                )),
            );
            let accent = make_bar_layer("របារមាសចំហៀង", 64, 120, 10, h.saturating_sub(240), [0.92, 0.75, 0.30, 1.0]);
            let mut name = make_text_layer("ឈ្មោះម្ចាស់នាមប័ណ្ណ", "សុខ វិចិត្រ", "Khmer OS Muol Light", 46.0, rgb(250, 215, 115), 110.0, 215.0, TextAlign::Left, true);
            apply_royal_gold_fx(&mut name, mode);
            let role = make_text_layer("តួនាទី", "នាយកគ្រប់គ្រង · Creative Director", "Kantumruy Pro", 26.0, rgb(225, 228, 235), 110.0, 285.0, TextAlign::Left, false);
            let contact = make_text_layer("ព័ត៌មានទំនាក់ទំនង", "Tel: 012 345 678  |  hello@angkorpix.kh\nរាជធានីភ្នំពេញ, ព្រះរាជាណាចក្រកម្ពុជា", "Kantumruy Pro", 22.0, rgb(185, 192, 205), 110.0, 420.0, TextAlign::Left, false);
            vec![bg, accent, name, role, contact]
        }
        "socialCover" => {
            let bg = Layer::new(
                "Angkor Indigo Sunset Backdrop",
                LayerContent::Raster(make_backdrop_surface(
                    w,
                    h,
                    [0.10, 0.07, 0.26],
                    [0.04, 0.04, 0.10],
                    Some(([0.96, 0.54, 0.18], 0.72, 0.45, 0.62)),
                    None,
                )),
            );
            let bar = make_bar_layer("បន្ទាត់មាស", (w as i32) / 4, (fh * 0.60) as i32, w / 2, 5, [0.95, 0.76, 0.28, 0.95]);
            let mut title = make_text_layer("ឈ្មោះទំព័រ / Channel", "អង្គរឌីហ្សាញ ស្ទូឌីយោ", "Khmer OS Muol Light", 72.0, rgb(255, 226, 130), cx, fh * 0.46, TextAlign::Center, true);
            apply_royal_gold_fx(&mut title, mode);
            let tagline = make_text_layer("ពាក្យស្លោក", "សេវាកម្មឌីហ្សាញក្រាហ្វិក · បោះពុម្ព · រចនាផ្ទាំងផ្សព្វផ្សាយកម្រិតអាជីព", "Kantumruy Pro", 30.0, rgb(236, 240, 248), cx, fh * 0.72, TextAlign::Center, false);
            vec![bg, bar, title, tagline]
        }
        _ => {
            // standee
            let bg = Layer::new(
                "Royal Blue Standee Backdrop",
                LayerContent::Raster(make_backdrop_surface(
                    w,
                    h,
                    [0.06, 0.14, 0.34],
                    [0.02, 0.05, 0.14],
                    Some(([0.94, 0.72, 0.22], 0.5, 0.38, 0.52)),
                    Some([0.90, 0.74, 0.30]),
                )),
            );
            let footer = make_bar_layer("របារជើងក្រោម", 0, (fh * 0.87) as i32, w, (fh * 0.13) as u32, [0.88, 0.66, 0.16, 0.96]);
            let mut title = make_text_layer("ចំណងជើងបដា", "សូមស្វាគមន៍", "Khmer OS Muol Light", 68.0, rgb(255, 228, 130), cx, fh * 0.16, TextAlign::Center, true);
            apply_royal_gold_fx(&mut title, mode);
            let sub = make_text_layer("សេវាកម្ម", "ឌីហ្សាញ · បោះពុម្ព · ថតរូបស្ទូឌីយោ\nគុណភាពខ្ពស់ · តម្លៃសមរម្យ · រហ័សទាន់ចិត្ត", "Kantumruy Pro", 30.0, rgb(240, 246, 255), cx, fh * 0.64, TextAlign::Center, false);
            let contact = make_text_layer("ទំនាក់ទំនង", "ទូរស័ព្ទ៖ 012 345 678", "Kantumruy Pro", 36.0, rgb(18, 22, 32), cx, fh * 0.945, TextAlign::Center, true);
            vec![bg, footer, title, sub, contact]
        }
    }
}

fn run_new_khmer_template(s: &mut Session, p: &Value) -> Result<Value> {
    let template_id = match p.get("template") {
        None => "weddingCard",
        Some(v) => v.as_str().ok_or_else(|| EngineError::BadParams {
            cmd: "file.newKhmerTemplate".into(),
            msg: "template must be a string id".into(),
        })?,
    };
    let Some(spec) = spec_for(template_id) else {
        return Err(EngineError::BadParams {
            cmd: "file.newKhmerTemplate".into(),
            msg: format!("unknown template {template_id:?}; expected weddingCard, certificate, promoPoster, nameCard, socialCover, or standee"),
        });
    };

    s.execute(
        "file.new",
        json!({
            "name": spec.title,
            "width": spec.width,
            "height": spec.height,
        }),
    )?;

    let mode = s.active().map(|d| d.doc.mode).unwrap_or(ColorMode::Rgb);
    let layers = build_template_layers(template_id, spec.width, spec.height, mode);
    let layer_count = layers.len();
    let top_id = layers.last().map(|l| l.id);

    s.edit("Apply Khmer Template", |doc, active| {
        doc.size = Size::new(spec.width, spec.height);
        doc.resolution_dpi = spec.dpi;
        doc.layers = layers;
        *active = top_id;
        Ok(())
    })?;

    Ok(json!({
        "template": template_id,
        "title": spec.title,
        "width": spec.width,
        "height": spec.height,
        "layers": layer_count,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_six_khmer_templates_open_with_editable_layers() {
        for id in ["weddingCard", "certificate", "promoPoster", "nameCard", "socialCover", "standee"] {
            let mut s = Session::new();
            let res = s.execute("file.newKhmerTemplate", json!({"template": id})).unwrap();
            assert_eq!(res["template"], id);
            assert!(res["layers"].as_u64().unwrap() >= 4, "{id} should have multiple editable layers");
            let doc = &s.active().unwrap().doc;
            assert!(doc.layers.iter().any(|l| matches!(l.content, LayerContent::Text(_))), "{id} must have editable text");
        }
    }

    #[test]
    fn unknown_template_returns_err_without_panicking() {
        let mut s = Session::new();
        assert!(s.execute("file.newKhmerTemplate", json!({"template": "doesNotExist"})).is_err());
        assert!(s.execute("file.newKhmerTemplate", json!({"template": 123})).is_err());
    }
}
