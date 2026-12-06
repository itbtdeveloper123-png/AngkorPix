//! Next-Gen Retouching: Old Photo Restoration & AI Enhancement
//! - `photo.restoreOldPhoto`:
//!   1. Adaptive contrast & luminance expansion (fixes washed-out paper fade)
//!   2. Unsharp-mask edge detail sharpening (clarifies blurry faces & vintage details)
//!   3. Scratch, dust, & film grain suppression (cleans scanned paper textures)
//!   4. Tone reconstruction (Auto color balance, Rich Sepia, or Crisp Monochrome)

use photocraft_color::PixelFormat;
use photocraft_doc::{Layer, LayerContent, Size};
use photocraft_geom::Rect;
use photocraft_raster::Surface;
use serde_json::{Value, json};

use crate::commands::CommandSpec;
use crate::smartselect_cmds::with_doc_sampler;
use crate::{EngineError, Result, Session};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec {
            id: "photo.restoreOldPhoto",
            label: "Restore Old Photo (ជួសជុលរូបថតចាស់)",
            menu: &["Filter", "Khmer Photo Studio"],
            shortcut: None,
            params: r#"{"contrast":num=1.0,"sharpen":num=0.8,"denoise":num=0.4,"tone":"auto"|"sepia"|"monochrome"|"vibrant"|"none"="auto","createLayer":bool=true}"#,
            enabled: crate::cmd::has_doc,
            run: run_restore_old_photo,
            journal: true,
        },
        CommandSpec {
            id: "photo.aiUpscale",
            label: "AI Super Resolution Upscale (ពង្រីករូបភាព HD 2x/4x)",
            menu: &["Image", "Khmer Photo Studio"],
            shortcut: None,
            params: r#"{"scale":2|4=2,"sharpen":0..1=0.35} → upscales image using local Real-ESRGAN ONNX (or Lanczos-3 + Detail Enhance fallback)"#,
            enabled: crate::cmd::has_doc,
            run: run_ai_upscale,
            journal: true,
        },
        CommandSpec {
            id: "photo.aiFaceRestore",
            label: "AI Face Restore (ជួសជុលមុខរូបថតឱ្យច្បាស់)",
            menu: &["Filter", "Khmer Photo Studio"],
            shortcut: None,
            params: r#"{"strength":0..1=0.85,"createLayer":bool=true} → restores portrait facial clarity using local GFPGAN/CodeFormer ONNX (or portrait skin/detail enhance fallback)"#,
            enabled: crate::cmd::has_doc,
            run: run_ai_face_restore,
            journal: true,
        },
    ]
}

/// Restores an aged, scratched, or faded photo
fn run_restore_old_photo(s: &mut Session, p: &Value) -> Result<Value> {
    let contrast_amount = p.get("contrast").and_then(Value::as_f64).unwrap_or(1.0).clamp(0.0, 2.0) as f32;
    let sharpen_amount = p.get("sharpen").and_then(Value::as_f64).unwrap_or(0.8).clamp(0.0, 2.0) as f32;
    let denoise_amount = p.get("denoise").and_then(Value::as_f64).unwrap_or(0.4).clamp(0.0, 1.0) as f32;
    let tone_choice = p.get("tone").and_then(Value::as_str).unwrap_or("auto");
    let create_layer = p.get("createLayer").and_then(Value::as_bool).unwrap_or(true);

    let (w, h) = {
        let d = s.active().ok_or(EngineError::NoDocument)?;
        (d.doc.size.width as usize, d.doc.size.height as usize)
    };

    if w == 0 || h == 0 {
        return Err(EngineError::Other("Document has empty canvas".into()));
    }

    let total = w * h;
    let bounds = Rect::from_xywh(0, 0, w as u32, h as u32);

    let src_rgba: Vec<[f32; 4]> = {
        let d = s.active().ok_or(EngineError::NoDocument)?;
        with_doc_sampler(&d.doc, None, true, |smp, _| smp.rgba(bounds))
    };

    if src_rgba.len() < total {
        return Err(EngineError::Other("Could not sample document pixels".into()));
    }

    // Step 1: Find 2nd and 98th luminance percentiles for adaptive contrast expansion
    let mut lum_samples = Vec::with_capacity(total.min(100_000));
    let step = (total / 100_000).max(1);
    for i in (0..total).step_by(step) {
        if let Some(px) = src_rgba.get(i).filter(|px| px[3] > 0.1) {
            let lum = 0.299 * px[0] + 0.587 * px[1] + 0.114 * px[2];
            lum_samples.push(lum);
        }
    }

    let (p_low, p_high) = if lum_samples.len() > 20 {
        lum_samples.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let idx_low = (lum_samples.len() as f32 * 0.02) as usize;
        let idx_high = ((lum_samples.len() as f32 * 0.98) as usize).min(lum_samples.len() - 1);
        (lum_samples.get(idx_low).copied().unwrap_or(0.0), lum_samples.get(idx_high).copied().unwrap_or(1.0))
    } else {
        (0.05, 0.95)
    };

    let p_range = (p_high - p_low).max(0.05);

    // Step 2: Adaptive contrast adjustment buffer
    let mut contrast_rgba = Vec::with_capacity(total);
    for px in src_rgba.iter() {
        let orig_r = px[0];
        let orig_g = px[1];
        let orig_b = px[2];
        let alpha = px[3];

        if alpha < 0.01 {
            contrast_rgba.push([orig_r, orig_g, orig_b, alpha]);
            continue;
        }

        // Expand dynamic range
        let stretch_r = ((orig_r - p_low) / p_range).clamp(0.0, 1.0);
        let stretch_g = ((orig_g - p_low) / p_range).clamp(0.0, 1.0);
        let stretch_b = ((orig_b - p_low) / p_range).clamp(0.0, 1.0);

        // Blend with original by contrast_amount
        let r = (orig_r * (1.0 - contrast_amount) + stretch_r * contrast_amount).clamp(0.0, 1.0);
        let g = (orig_g * (1.0 - contrast_amount) + stretch_g * contrast_amount).clamp(0.0, 1.0);
        let b = (orig_b * (1.0 - contrast_amount) + stretch_b * contrast_amount).clamp(0.0, 1.0);

        contrast_rgba.push([r, g, b, alpha]);
    }

    // Step 3: Fast 3x3 Separable Box Blur for unsharp mask & scratch reduction
    let mut blurred_rgba = vec![[0.0f32; 4]; total];
    // Horizontal blur pass
    let mut temp_rgba = vec![[0.0f32; 4]; total];
    for y in 0..h {
        let row_start = y * w;
        for x in 0..w {
            let mut acc = [0.0f32; 4];
            let mut weight = 0.0f32;
            for dx in -1i32..=1i32 {
                let nx = (x as i32 + dx).clamp(0, w as i32 - 1) as usize;
                if let Some(p) = contrast_rgba.get(row_start + nx) {
                    acc[0] += p[0];
                    acc[1] += p[1];
                    acc[2] += p[2];
                    acc[3] += p[3];
                    weight += 1.0;
                }
            }
            if weight > 0.0 {
                temp_rgba[row_start + x] = [acc[0] / weight, acc[1] / weight, acc[2] / weight, acc[3] / weight];
            }
        }
    }

    // Vertical blur pass
    for x in 0..w {
        for y in 0..h {
            let mut acc = [0.0f32; 4];
            let mut weight = 0.0f32;
            for dy in -1i32..=1i32 {
                let ny = (y as i32 + dy).clamp(0, h as i32 - 1) as usize;
                if let Some(p) = temp_rgba.get(ny * w + x) {
                    acc[0] += p[0];
                    acc[1] += p[1];
                    acc[2] += p[2];
                    acc[3] += p[3];
                    weight += 1.0;
                }
            }
            if weight > 0.0 {
                blurred_rgba[y * w + x] = [acc[0] / weight, acc[1] / weight, acc[2] / weight, acc[3] / weight];
            }
        }
    }

    // Step 4: Unsharp Mask Sharpening + Grain/Scratch Suppression + Tone Restoration
    let mut out_rgba = Vec::with_capacity(total * 4);
    for i in 0..total {
        let (c_px, b_px) = match (contrast_rgba.get(i), blurred_rgba.get(i)) {
            (Some(c), Some(b)) => (*c, *b),
            _ => ([0.0, 0.0, 0.0, 1.0], [0.0, 0.0, 0.0, 1.0]),
        };

        let diff_r = c_px[0] - b_px[0];
        let diff_g = c_px[1] - b_px[1];
        let diff_b = c_px[2] - b_px[2];
        let high_freq_mag = (diff_r.abs() + diff_g.abs() + diff_b.abs()) / 3.0;

        // In flat areas (low high frequency magnitude), apply scratch/denoise smoothing
        let smooth_factor = if high_freq_mag < 0.06 { denoise_amount * (1.0 - high_freq_mag / 0.06) } else { 0.0 };

        let base_r = c_px[0] * (1.0 - smooth_factor) + b_px[0] * smooth_factor;
        let base_g = c_px[1] * (1.0 - smooth_factor) + b_px[1] * smooth_factor;
        let base_b = c_px[2] * (1.0 - smooth_factor) + b_px[2] * smooth_factor;

        // Sharpen edges
        let sharp_r = (base_r + diff_r * sharpen_amount).clamp(0.0, 1.0);
        let sharp_g = (base_g + diff_g * sharpen_amount).clamp(0.0, 1.0);
        let sharp_b = (base_b + diff_b * sharpen_amount).clamp(0.0, 1.0);

        // Tone reconstruction
        let (final_r, final_g, final_b) = match tone_choice {
            "sepia" => {
                // Classic rich warm archival sepia tint
                let sr = (sharp_r * 0.393 + sharp_g * 0.769 + sharp_b * 0.189).clamp(0.0, 1.0);
                let sg = (sharp_r * 0.349 + sharp_g * 0.686 + sharp_b * 0.168).clamp(0.0, 1.0);
                let sb = (sharp_r * 0.272 + sharp_g * 0.534 + sharp_b * 0.131).clamp(0.0, 1.0);
                (sr, sg, sb)
            }
            "monochrome" => {
                // Crisp high-contrast black and white
                let lum = 0.299 * sharp_r + 0.587 * sharp_g + 0.114 * sharp_b;
                (lum, lum, lum)
            }
            "vibrant" => {
                // Saturation boost for faded color photos
                let lum = 0.299 * sharp_r + 0.587 * sharp_g + 0.114 * sharp_b;
                let vr = (lum + (sharp_r - lum) * 1.35).clamp(0.0, 1.0);
                let vg = (lum + (sharp_g - lum) * 1.35).clamp(0.0, 1.0);
                let vb = (lum + (sharp_b - lum) * 1.35).clamp(0.0, 1.0);
                (vr, vg, vb)
            }
            "auto" => {
                // Natural warm portrait balance: lift shadows slightly, warm midtone glow
                let lum = 0.299 * sharp_r + 0.587 * sharp_g + 0.114 * sharp_b;
                let warm_r = (sharp_r * 1.03).clamp(0.0, 1.0);
                let warm_g = (sharp_g * 1.01).clamp(0.0, 1.0);
                let warm_b = (sharp_b * 0.98).clamp(0.0, 1.0);
                // Blend with original sharp
                let ar = sharp_r * 0.4 + warm_r * 0.6;
                let ag = sharp_g * 0.4 + warm_g * 0.6;
                let ab = sharp_b * 0.4 + warm_b * 0.6;
                let _ = lum;
                (ar, ag, ab)
            }
            _ => (sharp_r, sharp_g, sharp_b),
        };

        out_rgba.extend_from_slice(&[final_r, final_g, final_b, c_px[3]]);
    }

    // Step 5: Write out to surface
    let mut surf = Surface::new(PixelFormat::RGBA8);
    surf.write_region(bounds, &out_rgba);

    if create_layer {
        let layer_name = format!("Restored Photo ({tone_choice})");
        let new_layer = Layer::new(&layer_name, LayerContent::Raster(surf));
        s.edit("Restore Old Photo", |doc, _| {
            doc.insert_above(None, new_layer);
            Ok(())
        })?;
    } else {
        let active_id = s.active().and_then(|d| d.active_layer).ok_or(EngineError::NoDocument)?;
        s.edit("Restore Old Photo", |doc, _| {
            let l = doc.layer_mut(active_id).ok_or(EngineError::NoLayer(active_id))?;
            l.content = LayerContent::Raster(surf);
            Ok(())
        })?;
    }

    Ok(json!({
        "restored": true,
        "contrast": contrast_amount,
        "sharpen": sharpen_amount,
        "denoise": denoise_amount,
        "tone": tone_choice,
        "createdLayer": create_layer
    }))
}

fn lanczos3_weight(x: f32) -> f32 {
    let ax = x.abs();
    if ax < 1e-6 {
        return 1.0;
    }
    if ax >= 3.0 {
        return 0.0;
    }
    let pi_x = std::f32::consts::PI * ax;
    let pi_x3 = pi_x / 3.0;
    (pi_x.sin() / pi_x) * (pi_x3.sin() / pi_x3)
}

fn upscale_lanczos3_enhance(w: usize, h: usize, src: &[[f32; 4]], scale: usize, sharpen: f32) -> Vec<[f32; 4]> {
    let ow = w.saturating_mul(scale);
    let oh = h.saturating_mul(scale);
    if w == 0 || h == 0 || ow == 0 || oh == 0 || src.len() < w.saturating_mul(h) {
        return Vec::new();
    }

    // Separable horizontal pass: (w, h) -> (ow, h)
    let mut horiz = vec![[0.0f32; 4]; ow.saturating_mul(h)];
    let inv_s = 1.0 / (scale as f32);
    for dx in 0..ow {
        let sx = (dx as f32 + 0.5) * inv_s - 0.5;
        let x_start = (sx.floor() as isize - 2).max(0) as usize;
        let x_end = ((sx.floor() as isize + 3).min(w as isize - 1)).max(0) as usize;
        let mut weights = [0.0f32; 8];
        let mut wsum = 0.0f32;
        for (k, x) in (x_start..=x_end).enumerate() {
            if k < weights.len() {
                let wt = lanczos3_weight(sx - x as f32);
                weights[k] = wt;
                wsum += wt;
            }
        }
        let inv_w = if wsum.abs() > 1e-6 { 1.0 / wsum } else { 1.0 };
        for y in 0..h {
            let mut acc = [0.0f32; 4];
            for (k, x) in (x_start..=x_end).enumerate() {
                if k < weights.len() {
                    let wt = weights[k] * inv_w;
                    let p = src[y * w + x];
                    acc[0] += p[0] * wt;
                    acc[1] += p[1] * wt;
                    acc[2] += p[2] * wt;
                    acc[3] += p[3] * wt;
                }
            }
            horiz[y * ow + dx] = [acc[0].clamp(0.0, 1.0), acc[1].clamp(0.0, 1.0), acc[2].clamp(0.0, 1.0), acc[3].clamp(0.0, 1.0)];
        }
    }

    // Separable vertical pass: (ow, h) -> (ow, oh)
    let mut up = vec![[0.0f32; 4]; ow.saturating_mul(oh)];
    for dy in 0..oh {
        let sy = (dy as f32 + 0.5) * inv_s - 0.5;
        let y_start = (sy.floor() as isize - 2).max(0) as usize;
        let y_end = ((sy.floor() as isize + 3).min(h as isize - 1)).max(0) as usize;
        let mut weights = [0.0f32; 8];
        let mut wsum = 0.0f32;
        for (k, y) in (y_start..=y_end).enumerate() {
            if k < weights.len() {
                let wt = lanczos3_weight(sy - y as f32);
                weights[k] = wt;
                wsum += wt;
            }
        }
        let inv_w = if wsum.abs() > 1e-6 { 1.0 / wsum } else { 1.0 };
        for x in 0..ow {
            let mut acc = [0.0f32; 4];
            for (k, y) in (y_start..=y_end).enumerate() {
                if k < weights.len() {
                    let wt = weights[k] * inv_w;
                    let p = horiz[y * ow + x];
                    acc[0] += p[0] * wt;
                    acc[1] += p[1] * wt;
                    acc[2] += p[2] * wt;
                    acc[3] += p[3] * wt;
                }
            }
            up[dy * ow + x] = [acc[0].clamp(0.0, 1.0), acc[1].clamp(0.0, 1.0), acc[2].clamp(0.0, 1.0), acc[3].clamp(0.0, 1.0)];
        }
    }

    if sharpen <= 1e-3 || ow < 3 || oh < 3 {
        return up;
    }

    // Edge-aware Unsharp Mask detail recovery for crisp HD output.
    let mut out = up.clone();
    let gain = sharpen * 1.1;
    for y in 1..(oh - 1) {
        for x in 1..(ow - 1) {
            let idx = y * ow + x;
            let c = up[idx];
            let l = up[idx - 1];
            let r = up[idx + 1];
            let t = up[idx - ow];
            let b = up[idx + ow];
            let mut res = c;
            for ch in 0..3 {
                let blur = (c[ch] * 4.0 + l[ch] + r[ch] + t[ch] + b[ch]) * 0.125;
                let diff = c[ch] - blur;
                // Suppress micro-noise halos while crisping true edges.
                if diff.abs() > 0.012 {
                    res[ch] = (c[ch] + diff * gain).clamp(0.0, 1.0);
                }
            }
            out[idx] = res;
        }
    }
    out
}

fn run_ai_upscale(s: &mut Session, p: &Value) -> Result<Value> {
    let scale = match p.get("scale") {
        None => 2u32,
        Some(v) => match v.as_u64() {
            Some(2) => 2,
            Some(4) => 4,
            _ => return Err(EngineError::BadParams { cmd: "photo.aiUpscale".into(), msg: "scale must be 2 or 4".into() }),
        },
    };
    let sharpen = match p.get("sharpen") {
        None => 0.35f32,
        Some(v) => match v.as_f64() {
            Some(n) if n.is_finite() && (0.0..=1.0).contains(&n) => n as f32,
            _ => return Err(EngineError::BadParams { cmd: "photo.aiUpscale".into(), msg: "sharpen must be a number in 0..=1".into() }),
        },
    };

    let (w, h) = {
        let d = s.active().ok_or(EngineError::NoDocument)?;
        (d.doc.size.width, d.doc.size.height)
    };
    if w == 0 || h == 0 {
        return Err(EngineError::Other("Document has empty canvas".into()));
    }
    let out_w = w.checked_mul(scale).ok_or_else(|| EngineError::Other("upscale width overflow".into()))?;
    let out_h = h.checked_mul(scale).ok_or_else(|| EngineError::Other("upscale height overflow".into()))?;
    if out_w > 16384 || out_h > 16384 {
        return Err(EngineError::BadParams {
            cmd: "photo.aiUpscale".into(),
            msg: format!("upscaled dimensions {out_w}x{out_h} exceed 16384px safety limit"),
        });
    }

    let bounds = Rect::from_xywh(0, 0, w, h);
    let src_rgba: Vec<[f32; 4]> = {
        let d = s.active().ok_or(EngineError::NoDocument)?;
        with_doc_sampler(&d.doc, None, true, |smp, _| smp.rgba(bounds))
    };

    #[cfg(not(target_arch = "wasm32"))]
    let (final_rgba, engine_used) = match crate::ai_onnx::upscale_native(w, h, &src_rgba, scale) {
        Ok((nw, nh, px)) if nw == out_w && nh == out_h => (px, "onnx"),
        _ => (upscale_lanczos3_enhance(w as usize, h as usize, &src_rgba, scale as usize, sharpen), "lanczos-enhance"),
    };
    #[cfg(target_arch = "wasm32")]
    let (final_rgba, engine_used) = (upscale_lanczos3_enhance(w as usize, h as usize, &src_rgba, scale as usize, sharpen), "lanczos-enhance");

    let mut flat = Vec::with_capacity((out_w as usize).saturating_mul(out_h as usize).saturating_mul(4));
    for px in &final_rgba {
        flat.extend_from_slice(px);
    }
    let new_bounds = Rect::from_xywh(0, 0, out_w, out_h);
    let mut surf = Surface::new(PixelFormat::RGBA8);
    surf.write_region(new_bounds, &flat);
    let new_layer = Layer::new(format!("AI Upscaled {scale}x"), LayerContent::Raster(surf));
    let new_id = new_layer.id;

    s.edit("AI Upscale", |doc, active| {
        doc.size = Size::new(out_w, out_h);
        doc.insert_above(None, new_layer);
        *active = Some(new_id);
        Ok(())
    })?;

    Ok(json!({
        "layer": new_id.0,
        "width": out_w,
        "height": out_h,
        "scale": scale,
        "engine": engine_used,
    }))
}

/// Portrait-aware skin smoothing + facial detail clarity fallback (pure Rust, zero Python).
fn portrait_face_restore_fallback(w: usize, h: usize, src: &[[f32; 4]], strength: f32) -> Vec<[f32; 4]> {
    let total = w.saturating_mul(h);
    if total == 0 || src.len() < total {
        return Vec::new();
    }
    let k = strength.clamp(0.0, 1.0);
    if k <= 1e-4 || w < 3 || h < 3 {
        return src[..total].to_vec();
    }

    // 1. Edge-preserving 3x3 bilateral pass (smooths skin noise while keeping eyes/lashes sharp).
    let mut smooth = src[..total].to_vec();
    let range_sigma = 0.09f32;
    let inv_2sig2 = 1.0 / (2.0 * range_sigma * range_sigma);
    for y in 1..(h - 1) {
        for x in 1..(w - 1) {
            let idx = y * w + x;
            let c = src[idx];
            if c[3] < 0.05 {
                continue;
            }
            let mut acc = [0.0f32; 3];
            let mut wsum = 0.0f32;
            for dy in -1isize..=1 {
                for dx in -1isize..=1 {
                    let n = src[((y as isize + dy) as usize) * w + ((x as isize + dx) as usize)];
                    let dr = n[0] - c[0];
                    let dg = n[1] - c[1];
                    let db = n[2] - c[2];
                    let dist2 = dr * dr + dg * dg + db * db;
                    let wt = (-dist2 * inv_2sig2).exp();
                    acc[0] += n[0] * wt;
                    acc[1] += n[1] * wt;
                    acc[2] += n[2] * wt;
                    wsum += wt;
                }
            }
            if wsum > 1e-5 {
                smooth[idx] = [acc[0] / wsum, acc[1] / wsum, acc[2] / wsum, c[3]];
            }
        }
    }

    // 2. Skin-tone aware blend: smooth flat skin regions while boosting micro-clarity on facial features.
    let mut out = Vec::with_capacity(total);
    for y in 0..h {
        for x in 0..w {
            let idx = y * w + x;
            let orig = src[idx];
            let sm = smooth[idx];
            if orig[3] < 0.05 {
                out.push(orig);
                continue;
            }
            let r = orig[0];
            let g = orig[1];
            let b = orig[2];
            // YCbCr skin detector (broad range for natural Asian/Khmer & universal skin tones).
            let cb = 0.5 - 0.168736 * r - 0.331264 * g + 0.5 * b;
            let cr = 0.5 + 0.5 * r - 0.418688 * g - 0.081312 * b;
            let is_skin = (0.30..=0.51).contains(&cb) && (0.51..=0.69).contains(&cr) && r > b;

            let detail_r = orig[0] - sm[0];
            let detail_g = orig[1] - sm[1];
            let detail_b = orig[2] - sm[2];
            let edge_mag = (detail_r.abs() + detail_g.abs() + detail_b.abs()) / 3.0;

            let (fr, fg, fb) = if is_skin && edge_mag < 0.045 {
                // Gentle blemish/grain smoothing on flat skin patches + subtle natural warmth.
                let sr = (sm[0] * 0.72 + orig[0] * 0.28 + 0.012).clamp(0.0, 1.0);
                let sg = (sm[1] * 0.72 + orig[1] * 0.28 + 0.006).clamp(0.0, 1.0);
                let sb = (sm[2] * 0.72 + orig[2] * 0.28).clamp(0.0, 1.0);
                (sr, sg, sb)
            } else {
                // Crisp detail recovery on eyes, eyebrows, hair strands, and lips.
                let boost = 0.65;
                (
                    (orig[0] + detail_r * boost).clamp(0.0, 1.0),
                    (orig[1] + detail_g * boost).clamp(0.0, 1.0),
                    (orig[2] + detail_b * boost).clamp(0.0, 1.0),
                )
            };

            out.push([
                orig[0] + (fr - orig[0]) * k,
                orig[1] + (fg - orig[1]) * k,
                orig[2] + (fb - orig[2]) * k,
                orig[3],
            ]);
        }
    }
    out
}

fn run_ai_face_restore(s: &mut Session, p: &Value) -> Result<Value> {
    let strength = match p.get("strength") {
        None => 0.85f32,
        Some(v) => match v.as_f64() {
            Some(n) if n.is_finite() && (0.0..=1.0).contains(&n) => n as f32,
            _ => return Err(EngineError::BadParams { cmd: "photo.aiFaceRestore".into(), msg: "strength must be a number in 0..=1".into() }),
        },
    };
    let create_layer = match p.get("createLayer") {
        None => true,
        Some(v) => v.as_bool().ok_or_else(|| EngineError::BadParams { cmd: "photo.aiFaceRestore".into(), msg: "createLayer must be a boolean".into() })?,
    };

    let (w, h) = {
        let d = s.active().ok_or(EngineError::NoDocument)?;
        (d.doc.size.width, d.doc.size.height)
    };
    if w == 0 || h == 0 {
        return Err(EngineError::Other("Document has empty canvas".into()));
    }
    let bounds = Rect::from_xywh(0, 0, w, h);
    let src_rgba: Vec<[f32; 4]> = {
        let d = s.active().ok_or(EngineError::NoDocument)?;
        with_doc_sampler(&d.doc, None, true, |smp, _| smp.rgba(bounds))
    };

    #[cfg(not(target_arch = "wasm32"))]
    let (final_rgba, engine_used) = match crate::ai_onnx::face_restore_native(w, h, &src_rgba, strength) {
        Ok(px) => (px, "onnx"),
        Err(_) => (portrait_face_restore_fallback(w as usize, h as usize, &src_rgba, strength), "portrait-enhance"),
    };
    #[cfg(target_arch = "wasm32")]
    let (final_rgba, engine_used) = (portrait_face_restore_fallback(w as usize, h as usize, &src_rgba, strength), "portrait-enhance");

    let mut flat = Vec::with_capacity((w as usize).saturating_mul(h as usize).saturating_mul(4));
    for px in &final_rgba {
        flat.extend_from_slice(px);
    }
    let mut surf = Surface::new(PixelFormat::RGBA8);
    surf.write_region(bounds, &flat);

    let layer_id = if create_layer {
        let new_layer = Layer::new("AI Face Restored", LayerContent::Raster(surf));
        let id = new_layer.id;
        s.edit("AI Face Restore", |doc, active| {
            doc.insert_above(None, new_layer);
            *active = Some(id);
            Ok(())
        })?;
        id
    } else {
        let active_id = s.active().and_then(|d| d.active_layer).ok_or(EngineError::NoDocument)?;
        s.edit("AI Face Restore", |doc, _| {
            let l = doc.layer_mut(active_id).ok_or(EngineError::NoLayer(active_id))?;
            l.content = LayerContent::Raster(surf);
            Ok(())
        })?;
        active_id
    };

    Ok(json!({
        "layer": layer_id.0,
        "strength": strength,
        "createdLayer": create_layer,
        "engine": engine_used,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_restore_specs() {
        let specs = specs();
        assert_eq!(specs.len(), 3);
        assert_eq!(specs[0].id, "photo.restoreOldPhoto");
        assert_eq!(specs[1].id, "photo.aiUpscale");
        assert_eq!(specs[2].id, "photo.aiFaceRestore");
    }

    #[test]
    fn ai_upscale_2x_resizes_document_and_undoes() {
        let mut s = Session::new();
        s.execute("file.new", json!({"width": 32, "height": 24})).unwrap();
        let res = s.execute("photo.aiUpscale", json!({"scale": 2, "sharpen": 0.4})).unwrap();
        assert_eq!(res["width"], 64);
        assert_eq!(res["height"], 48);
        assert_eq!(s.active().unwrap().doc.size, Size::new(64, 48));

        s.execute("edit.undo", json!({})).unwrap();
        assert_eq!(s.active().unwrap().doc.size, Size::new(32, 24));
    }

    #[test]
    fn ai_upscale_and_face_restore_reject_bad_params() {
        let mut s = Session::new();
        s.execute("file.new", json!({"width": 16, "height": 16})).unwrap();
        for bad in [json!({"scale": 3}), json!({"scale": "2x"}), json!({"sharpen": 5.0}), json!({"sharpen": -0.5})] {
            assert!(s.execute("photo.aiUpscale", bad.clone()).is_err(), "expected Err for {bad}");
        }
        for bad in [json!({"strength": 2.0}), json!({"strength": "high"}), json!({"createLayer": "yes"})] {
            assert!(s.execute("photo.aiFaceRestore", bad.clone()).is_err(), "expected Err for {bad}");
        }
    }

    #[test]
    fn ai_face_restore_creates_layer_and_undoes() {
        let mut s = Session::new();
        s.execute("file.new", json!({"width": 24, "height": 24})).unwrap();
        let before = s.active().unwrap().doc.layer_count();
        let res = s.execute("photo.aiFaceRestore", json!({"strength": 0.8})).unwrap();
        assert_eq!(res["createdLayer"], true);
        assert_eq!(s.active().unwrap().doc.layer_count(), before + 1);

        s.execute("edit.undo", json!({})).unwrap();
        assert_eq!(s.active().unwrap().doc.layer_count(), before);
    }
}
