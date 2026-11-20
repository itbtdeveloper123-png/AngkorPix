//! ID Photo Studio automation: 1-Click ID Photo Grid Generator
//! Converts portraits into standardized Cambodian ID & Passport photos (4x6, 3x4, 2x3, Passport),
//! supports 1-click official Blue / White background replacement,
//! and tiles them automatically onto 4R (8 photos) or A4 print sheets with cutting guide lines.

use photocraft_color::{ColorMode, PixelFormat, SampleType};
use photocraft_doc::{Document, Layer, LayerContent, Size};
use photocraft_geom::Rect;
use photocraft_raster::Surface;
use serde_json::{Value, json};

use crate::commands::CommandSpec;
use crate::smartselect_cmds::with_doc_sampler;
use crate::{EngineError, Result, Session};

/// Standard Cambodian official background colors:
/// - Blue: Standard for Cambodian schools, state ministries, police, military (#1466c7)
/// - White: Standard for International Passport, Visa, Embassy (#ffffff)
/// - Red: Chinese Visa / Special certificates (#d62828)
const BG_BLUE: [f32; 4] = [20.0 / 255.0, 102.0 / 255.0, 199.0 / 255.0, 1.0];
const BG_WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
const BG_RED: [f32; 4] = [214.0 / 255.0, 40.0 / 255.0, 40.0 / 255.0, 1.0];

/// 1px Cutting guideline color
const GUIDE_COLOR: [f32; 4] = [0.82, 0.82, 0.82, 1.0];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum IdSize {
    Size4x6,    // 4x6 cm: 472 x 709 px @ 300 ppi
    Size3x4,    // 3x4 cm: 354 x 472 px @ 300 ppi
    Size2x3,    // 2x3 cm: 236 x 354 px @ 300 ppi
    Passport,   // 3.5x4.5 cm: 413 x 531 px @ 300 ppi
}

impl IdSize {
    pub fn dimensions(&self) -> (u32, u32) {
        match self {
            IdSize::Size4x6 => (472, 709),
            IdSize::Size3x4 => (354, 472),
            IdSize::Size2x3 => (236, 354),
            IdSize::Passport => (413, 531),
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            IdSize::Size4x6 => "4x6 cm",
            IdSize::Size3x4 => "3x4 cm",
            IdSize::Size2x3 => "2x3 cm",
            IdSize::Passport => "Passport (3.5x4.5 cm)",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PaperSheet {
    Sheet4R,    // 4x6 inch standard photo paper (1800 x 1200 px @ 300 ppi)
    SheetA4,    // A4 international standard (2480 x 3508 px @ 300 ppi)
}

impl PaperSheet {
    pub fn dimensions(&self, landscape: bool) -> (u32, u32) {
        match self {
            PaperSheet::Sheet4R => if landscape { (1800, 1200) } else { (1200, 1800) },
            PaperSheet::SheetA4 => if landscape { (3508, 2480) } else { (2480, 3508) },
        }
    }
}

/// Bilinear resize and center-crop from source RGBA to target dimensions.
fn resize_and_crop(src: &[[f32; 4]], src_w: usize, src_h: usize, dst_w: usize, dst_h: usize, bg_color: Option<[f32; 4]>) -> Vec<[f32; 4]> {
    let mut dst = vec![[1.0, 1.0, 1.0, 1.0]; dst_w * dst_h];
    if src_w == 0 || src_h == 0 || dst_w == 0 || dst_h == 0 || src.len() < src_w * src_h {
        return dst;
    }

    let scale_x = src_w as f32 / dst_w as f32;
    let scale_y = src_h as f32 / dst_h as f32;
    // Cover scale: fill the entire ID photo frame
    let scale = scale_x.min(scale_y);

    let crop_src_w = dst_w as f32 * scale;
    let crop_src_h = dst_h as f32 * scale;
    let start_x = ((src_w as f32 - crop_src_w) * 0.5).max(0.0);
    // Favor upper portion of portrait (face centering: 30% from top instead of 50%)
    let start_y = ((src_h as f32 - crop_src_h) * 0.25).max(0.0);

    for dy in 0..dst_h {
        let sy = start_y + dy as f32 * scale;
        let y0 = (sy.floor() as usize).min(src_h.saturating_sub(1));
        let y1 = (y0 + 1).min(src_h.saturating_sub(1));
        let fy = sy - y0 as f32;

        for dx in 0..dst_w {
            let sx = start_x + dx as f32 * scale;
            let x0 = (sx.floor() as usize).min(src_w.saturating_sub(1));
            let x1 = (x0 + 1).min(src_w.saturating_sub(1));
            let fx = sx - x0 as f32;

            let p00 = src.get(y0 * src_w + x0).copied().unwrap_or([0.0, 0.0, 0.0, 1.0]);
            let p10 = src.get(y0 * src_w + x1).copied().unwrap_or(p00);
            let p01 = src.get(y1 * src_w + x0).copied().unwrap_or(p00);
            let p11 = src.get(y1 * src_w + x1).copied().unwrap_or(p00);

            // Bilinear interpolation
            let mut r = (1.0 - fy) * ((1.0 - fx) * p00[0] + fx * p10[0]) + fy * ((1.0 - fx) * p01[0] + fx * p11[0]);
            let mut g = (1.0 - fy) * ((1.0 - fx) * p00[1] + fx * p10[1]) + fy * ((1.0 - fx) * p01[1] + fx * p11[1]);
            let mut b = (1.0 - fy) * ((1.0 - fx) * p00[2] + fx * p10[2]) + fy * ((1.0 - fx) * p01[2] + fx * p11[2]);
            let a = (1.0 - fy) * ((1.0 - fx) * p00[3] + fx * p10[3]) + fy * ((1.0 - fx) * p01[3] + fx * p11[3]);

            // Composite over solid ID background color if specified
            if let Some(bg) = bg_color {
                let alpha = a.clamp(0.0, 1.0);
                r = r * alpha + bg[0] * (1.0 - alpha);
                g = g * alpha + bg[1] * (1.0 - alpha);
                b = b * alpha + bg[2] * (1.0 - alpha);
            }

            dst[dy * dst_w + dx] = [r, g, b, 1.0];
        }
    }

    dst
}

fn enabled(s: &Session) -> std::result::Result<(), String> {
    if s.active().is_none() {
        return Err("no document open".into());
    }
    Ok(())
}

fn run_id_grid(s: &mut Session, p: &Value) -> Result<Value> {
    let active_doc = s.active().ok_or(EngineError::NoDocument)?;
    let bounds = active_doc.doc.bounds();
    let src_w = bounds.width() as usize;
    let src_h = bounds.height() as usize;
    if src_w < 10 || src_h < 10 {
        return Err(EngineError::Other("document too small for ID photo".into()));
    }

    // Parse parameters
    let size_str = p.get("size").and_then(Value::as_str).unwrap_or("3x4");
    let id_size = match size_str {
        "4x6" => IdSize::Size4x6,
        "2x3" => IdSize::Size2x3,
        "passport" => IdSize::Passport,
        _ => IdSize::Size3x4,
    };
    let (photo_w, photo_h) = id_size.dimensions();

    let paper_str = p.get("paper").and_then(Value::as_str).unwrap_or("4R");
    let paper_sheet = match paper_str {
        "A4" => PaperSheet::SheetA4,
        _ => PaperSheet::Sheet4R,
    };

    let bg_choice = p.get("background").and_then(Value::as_str).unwrap_or("keep");
    let bg_color = match bg_choice {
        "blue" => Some(BG_BLUE),
        "white" => Some(BG_WHITE),
        "red" => Some(BG_RED),
        _ => None,
    };

    let guides = p.get("guides").and_then(Value::as_bool).unwrap_or(true);

    // Sample current document pixels
    let src_rgba: Vec<[f32; 4]> = with_doc_sampler(&active_doc.doc, None, true, |smp, _| smp.rgba(bounds));

    // Crop and scale portrait to ID photo
    let id_photo_pixels = resize_and_crop(&src_rgba, src_w, src_h, photo_w as usize, photo_h as usize, bg_color);

    // Compute sheet layout
    let landscape = paper_sheet == PaperSheet::Sheet4R;
    let (sheet_w, sheet_h) = paper_sheet.dimensions(landscape);

    let gap = 24u32;
    let margin = 32u32;

    let cols = ((sheet_w.saturating_sub(margin * 2) + gap) / (photo_w + gap)).max(1);
    let rows = ((sheet_h.saturating_sub(margin * 2) + gap) / (photo_h + gap)).max(1);
    let total_photos = cols * rows;

    // Center grid on sheet
    let total_grid_w = cols * photo_w + (cols.saturating_sub(1)) * gap;
    let total_grid_h = rows * photo_h + (rows.saturating_sub(1)) * gap;
    let offset_x = (sheet_w.saturating_sub(total_grid_w)) / 2;
    let offset_y = (sheet_h.saturating_sub(total_grid_h)) / 2;

    // Allocate sheet surface (flat RGBA buffer)
    let total_sheet_px = (sheet_w * sheet_h) as usize;
    let mut sheet_rgba = vec![1.0f32; total_sheet_px * 4];

    // Blit ID photos onto grid
    for r in 0..rows {
        for c in 0..cols {
            let start_x = offset_x + c * (photo_w + gap);
            let start_y = offset_y + r * (photo_h + gap);

            for py in 0..photo_h {
                let sy = start_y + py;
                if sy >= sheet_h { continue; }
                for px in 0..photo_w {
                    let sx = start_x + px;
                    if sx >= sheet_w { continue; }

                    let is_border = guides && (px == 0 || px == photo_w - 1 || py == 0 || py == photo_h - 1);
                    let pixel = if is_border {
                        GUIDE_COLOR
                    } else {
                        id_photo_pixels.get((py * photo_w + px) as usize).copied().unwrap_or([1.0, 1.0, 1.0, 1.0])
                    };

                    let offset = (sy * sheet_w + sx) as usize * 4;
                    sheet_rgba[offset] = pixel[0];
                    sheet_rgba[offset + 1] = pixel[1];
                    sheet_rgba[offset + 2] = pixel[2];
                    sheet_rgba[offset + 3] = pixel[3];
                }
            }
        }
    }

    // Create new ready-to-print document
    let doc_title = format!("ID Photo Grid ({} x {} on {})", id_size.label(), total_photos, paper_str);
    let mut new_doc = Document::new(&doc_title, Size::new(sheet_w, sheet_h), ColorMode::Rgb, SampleType::U8);
    new_doc.resolution_dpi = 300.0;

    let mut surf = Surface::new(PixelFormat::RGBA8);
    surf.write_region(Rect::from_xywh(0, 0, sheet_w, sheet_h), &sheet_rgba);

    let layer = Layer::new(&format!("ID Photos ({} Photos)", total_photos), LayerContent::Raster(surf));
    new_doc.insert_above(None, layer);

    let doc_idx = s.add_document(new_doc, None);

    Ok(json!({
        "document": doc_idx,
        "size": size_str,
        "paper": paper_str,
        "photosCount": total_photos,
        "columns": cols,
        "rows": rows,
        "width": sheet_w,
        "height": sheet_h,
        "resolution": 300.0
    }))
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec {
            id: "photo.idPhotoGrid",
            label: "ID Photo Studio Grid…",
            menu: &["File", "Automate", "Khmer Photo Studio"],
            shortcut: None,
            params: r#"{"size":"4x6"|"3x4"|"2x3"|"passport"="3x4","paper":"4R"|"A4"="4R","background":"keep"|"blue"|"white"|"red"="keep","guides":bool=true} → creates new ready-to-print sheet tiled with cutting guides"#,
            enabled,
            run: run_id_grid,
            journal: true,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_id_size_dimensions() {
        assert_eq!(IdSize::Size4x6.dimensions(), (472, 709));
        assert_eq!(IdSize::Size3x4.dimensions(), (354, 472));
        assert_eq!(IdSize::Size2x3.dimensions(), (236, 354));
        assert_eq!(IdSize::Passport.dimensions(), (413, 531));
    }

    #[test]
    fn test_paper_dimensions() {
        assert_eq!(PaperSheet::Sheet4R.dimensions(true), (1800, 1200));
        assert_eq!(PaperSheet::SheetA4.dimensions(false), (2480, 3508));
    }

    #[test]
    fn test_resize_and_crop() {
        let src = vec![[1.0, 0.0, 0.0, 1.0]; 100 * 100];
        let dst = resize_and_crop(&src, 100, 100, 50, 50, None);
        assert_eq!(dst.len(), 2500);
        assert_eq!(dst[0], [1.0, 0.0, 0.0, 1.0]);
    }
}
