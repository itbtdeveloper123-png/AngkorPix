//! Studio & Print Automation:
//! - `photo.stampWatermark`: 1-Click Studio Logo & Watermark stamping with position, margin, and opacity.
//! - `photo.smartCropId`: Intelligent Portrait Cropping for standard Cambodian ID sizes (4x6, 3x4, 2x3, Passport) at 300 DPI.
//! - `photo.colorGradeStudio`: Non-destructive Khmer Studio Tone curves & grading presets (Angkor Gold, Wedding Pastel, Warm Studio, Cinematic Teal, Vintage Khmer).

use photocraft_color::Color;
use photocraft_doc::text::{CharStyle, ParagraphRun, ParagraphStyle, TextAlign, TextRun, TextShape};
use photocraft_doc::{Affine, Layer, LayerContent, TextLayer};
use serde_json::{Value, json};

use crate::commands::CommandSpec;
use crate::{EngineError, Result, Session};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec {
            id: "photo.stampWatermark",
            label: "Stamp Watermark (បោះត្រា Watermark)",
            menu: &["File", "Automate", "Khmer Photo Studio"],
            shortcut: None,
            params: r#"{"text":str="© AngkorPix Studio","position":"bottomRight"|"bottomLeft"|"topRight"|"topLeft"|"center"="bottomRight","opacity":num=0.8,"fontSize":num=24.0,"margin":num=24.0,"fontFamily":str="Kantumruy Pro"}"#,
            enabled: crate::cmd::has_doc,
            run: run_stamp_watermark,
            journal: true,
        },
        CommandSpec {
            id: "photo.smartCropId",
            label: "Smart ID Photo Crop (កាត់តម្រឹមរូបថត ID)",
            menu: &["File", "Automate", "Khmer Photo Studio"],
            shortcut: None,
            params: r#"{"size":"4x6"|"3x4"|"2x3"|"passport"="3x4","headroom":num=0.12} -> crops and sets 300 DPI"#,
            enabled: crate::cmd::has_doc,
            run: run_smart_crop_id,
            journal: true,
        },
        CommandSpec {
            id: "photo.colorGradeStudio",
            label: "Studio Color Grade (ពណ៌ស្ទីលស្ទូឌីយោ)",
            menu: &["Image", "Adjustments", "Khmer Studio Tone"],
            shortcut: None,
            params: r#"{"preset":"angkorGold"|"weddingPastel"|"warmStudio"|"cinematicTeal"|"vintageKhmer"="angkorGold"}"#,
            enabled: crate::cmd::has_doc,
            run: run_color_grade_studio,
            journal: true,
        },
    ]
}

/// Stamp studio watermark or logo onto active document
fn run_stamp_watermark(s: &mut Session, p: &Value) -> Result<Value> {
    let text = p.get("text").and_then(Value::as_str).unwrap_or("© AngkorPix Studio");
    let position = p.get("position").and_then(Value::as_str).unwrap_or("bottomRight");
    let opacity = p.get("opacity").and_then(Value::as_f64).unwrap_or(0.80).clamp(0.05, 1.0) as f32;
    let font_size = p.get("fontSize").and_then(Value::as_f64).unwrap_or(24.0).clamp(8.0, 300.0) as f32;
    let margin = p.get("margin").and_then(Value::as_f64).unwrap_or(24.0).clamp(0.0, 500.0) as f32;
    let font_family = p.get("fontFamily").and_then(Value::as_str).unwrap_or("Kantumruy Pro");

    let (doc_w, doc_h) = {
        let d = s.active().ok_or(EngineError::NoDocument)?;
        (d.doc.size.width as f32, d.doc.size.height as f32)
    };

    // Approximate rendered text width (assuming ~0.55 aspect per glyph)
    let char_count = text.chars().count().max(1) as f32;
    let est_text_w = char_count * (font_size * 0.58);
    let est_text_h = font_size * 1.2;

    let (pos_x, pos_y, align) = match position {
        "bottomLeft" => (margin, doc_h - margin, TextAlign::Left),
        "topRight" => ((doc_w - margin - est_text_w).max(margin), margin + est_text_h, TextAlign::Right),
        "topLeft" => (margin, margin + est_text_h, TextAlign::Left),
        "center" => (((doc_w - est_text_w) / 2.0).max(margin), doc_h / 2.0, TextAlign::Center),
        _ => ((doc_w - margin - est_text_w).max(margin), doc_h - margin, TextAlign::Right), // bottomRight
    };

    let char_style = CharStyle {
        size_pt: font_size,
        color: Color::WHITE,
        tracking: 20.0,
        font_family: font_family.to_string(),
        faux_bold: true,
        ..Default::default()
    };
    let para_style = ParagraphStyle {
        align,
        ..Default::default()
    };

    let mut t = TextLayer {
        runs: vec![TextRun { len: text.len(), style: char_style }],
        paragraphs: vec![ParagraphRun { len: text.len(), style: para_style }],
        text: text.to_string(),
        font_family: font_family.to_string(),
        size_pt: font_size,
        color: Color::WHITE,
        shape: TextShape::Point,
        transform: Affine::translate(f64::from(pos_x), f64::from(pos_y)),
        ..Default::default()
    };
    t.sync_summary();

    let mut layer = Layer::new(format!("Watermark ({text})"), LayerContent::Text(t));
    layer.opacity = opacity;

    s.edit("Stamp Watermark", |doc, _| {
        if let LayerContent::Text(ref mut text_layer) = layer.content {
            crate::type_cmds::refresh(doc, text_layer);
        }
        doc.insert_above(None, layer);
        Ok(())
    })?;

    Ok(json!({
        "stamped": true,
        "text": text,
        "position": position,
        "opacity": opacity,
        "fontSize": font_size
    }))
}

/// Smart ID Photo Portrait Cropper
fn run_smart_crop_id(s: &mut Session, p: &Value) -> Result<Value> {
    let size_str = p.get("size").and_then(Value::as_str).unwrap_or("3x4");
    let headroom_frac = p.get("headroom").and_then(Value::as_f64).unwrap_or(0.12).clamp(0.05, 0.30);

    // Standard Cambodian dimensions @ 300 DPI
    let (target_w, target_h) = match size_str {
        "4x6" => (472u32, 709u32),
        "2x3" => (236u32, 354u32),
        "passport" => (413u32, 531u32),
        _ => (354u32, 472u32), // 3x4
    };

    let target_aspect = target_w as f64 / target_h as f64;

    let (doc_w, doc_h) = {
        let d = s.active().ok_or(EngineError::NoDocument)?;
        (d.doc.size.width as f64, d.doc.size.height as f64)
    };

    let doc_aspect = doc_w / doc_h;

    let (crop_w, crop_h, crop_x, crop_y) = if doc_aspect > target_aspect {
        // Document is wider than target ID photo: full height, crop horizontal center
        let ch = doc_h;
        let cw = (ch * target_aspect).round().min(doc_w);
        let cx = ((doc_w - cw) / 2.0).round();
        (cw, ch, cx, 0.0)
    } else {
        // Document is taller than target ID photo: full width, align portrait with headroom
        let cw = doc_w;
        let ch = (cw / target_aspect).round().min(doc_h);
        let cy = ((doc_h - ch) * headroom_frac).round().max(0.0);
        (cw, ch, 0.0, cy)
    };

    s.execute("image.crop", json!({
        "x": crop_x as i32,
        "y": crop_y as i32,
        "width": crop_w as i32,
        "height": crop_h as i32,
        "targetWidth": target_w,
        "targetHeight": target_h,
        "resolution": 300.0,
        "deleteCroppedPixels": true
    }))
}

/// Applies Khmer studio tone curves and color grading
fn run_color_grade_studio(s: &mut Session, p: &Value) -> Result<Value> {
    let preset = p.get("preset").and_then(Value::as_str).unwrap_or("angkorGold");

    match preset {
        "weddingPastel" => {
            // Cambodian Wedding: Radiant soft pink, gold highlights, lifted airy feel
            s.execute("layer.newAdjustmentLayer.colorBalance", json!({
                "shadows": [4, 0, 6],
                "midtones": [12, 4, -8],
                "highlights": [18, 6, -14],
                "preserveLuminosity": true
            }))?;
            s.execute("layer.newAdjustmentLayer.brightnessContrast", json!({
                "brightness": 8,
                "contrast": -4
            }))?;
        }
        "warmStudio" => {
            // Clean indoor studio warmth for portraiture
            s.execute("layer.newAdjustmentLayer.colorBalance", json!({
                "shadows": [-2, 0, 2],
                "midtones": [16, 5, -10],
                "highlights": [12, 4, -8],
                "preserveLuminosity": true
            }))?;
            s.execute("layer.newAdjustmentLayer.vibrance", json!({
                "vibrance": 12,
                "saturation": 4
            }))?;
        }
        "cinematicTeal" => {
            // Blockbuster split toning: rich teal shadows & golden amber highlights
            s.execute("layer.newAdjustmentLayer.colorBalance", json!({
                "shadows": [-24, 2, 28],
                "midtones": [-6, 0, 8],
                "highlights": [26, 6, -20],
                "preserveLuminosity": true
            }))?;
        }
        "vintageKhmer" => {
            // 1960s Golden Era Phnom Penh aesthetic: warm muted tones, soft contrast
            s.execute("layer.newAdjustmentLayer.colorBalance", json!({
                "shadows": [8, 2, -6],
                "midtones": [14, 4, -16],
                "highlights": [10, 2, -12],
                "preserveLuminosity": true
            }))?;
            s.execute("layer.newAdjustmentLayer.hueSaturation", json!({
                "saturation": -18
            }))?;
            s.execute("layer.newAdjustmentLayer.brightnessContrast", json!({
                "brightness": 4,
                "contrast": -10
            }))?;
        }
        _ => {
            // "angkorGold": Ancient temple sunset warmth with radiant golden glow
            s.execute("layer.newAdjustmentLayer.colorBalance", json!({
                "shadows": [14, 4, -12],
                "midtones": [28, 8, -24],
                "highlights": [32, 12, -28],
                "preserveLuminosity": true
            }))?;
            s.execute("layer.newAdjustmentLayer.vibrance", json!({
                "vibrance": 15,
                "saturation": 6
            }))?;
        }
    }

    Ok(json!({
        "colorGraded": true,
        "preset": preset
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_specs_present() {
        let specs = specs();
        assert_eq!(specs.len(), 3);
        assert!(specs.iter().any(|s| s.id == "photo.stampWatermark"));
        assert!(specs.iter().any(|s| s.id == "photo.smartCropId"));
        assert!(specs.iter().any(|s| s.id == "photo.colorGradeStudio"));
    }
}
