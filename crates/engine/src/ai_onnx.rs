//! Native Rust ONNX Runtime inference (`ort` with dynamic `onnxruntime.dll` loading + DirectML/CPU).
//!
//! Used as the fast-path for local AI Remove Background (`rmbg_model.onnx`) and AI Inpainting
//! (`lama.onnx`) with zero Python startup overhead and zero temp-file PNG round-trips. When
//! `onnxruntime.dll` or the `.onnx` model file is unavailable, callers automatically fall back to
//! the Python scripts (`scripts/rmbg_infer.py`, `scripts/inpaint_infer.py`) or cloud APIs.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use ort::environment::Environment;
use ort::session::Session as OrtSession;
use ort::session::builder::GraphOptimizationLevel;
use ort::value::Tensor;

static ORT_ENV: OnceLock<Result<Environment, String>> = OnceLock::new();

/// Locate `onnxruntime.dll` (Windows) / `libonnxruntime.so` / `libonnxruntime.dylib`
/// next to the executable, in `models/`, or inside an installed Python `onnxruntime` package.
pub fn find_onnxruntime_lib() -> Option<PathBuf> {
    let lib_name = if cfg!(windows) {
        "onnxruntime.dll"
    } else if cfg!(target_os = "macos") {
        "libonnxruntime.dylib"
    } else {
        "libonnxruntime.so"
    };

    if let Ok(explicit) = std::env::var("ORT_DYLIB_PATH") {
        let p = PathBuf::from(explicit);
        if p.exists() {
            return Some(p);
        }
    }

    let mut candidates = vec![PathBuf::from(lib_name), PathBuf::from("models").join(lib_name)];

    if let Ok(exe) = std::env::current_exe()
        && let Some(parent) = exe.parent()
    {
        candidates.push(parent.join(lib_name));
        candidates.push(parent.join("models").join(lib_name));
        if let Some(grand) = parent.parent() {
            candidates.push(grand.join("models").join(lib_name));
        }
    }

    #[cfg(windows)]
    {
        for py_root in ["C:\\Python314", "C:\\Python313", "C:\\Python312", "C:\\Python311", "C:\\Python310"] {
            candidates.push(PathBuf::from(py_root).join("Lib\\site-packages\\onnxruntime\\capi").join(lib_name));
        }
        if let Ok(local_appdata) = std::env::var("LOCALAPPDATA") {
            let base = PathBuf::from(local_appdata).join("Programs\\Python");
            if let Ok(entries) = std::fs::read_dir(base) {
                for entry in entries.flatten() {
                    candidates.push(entry.path().join("Lib\\site-packages\\onnxruntime\\capi").join(lib_name));
                }
            }
        }
    }

    candidates.into_iter().find(|p| p.exists())
}

/// Locate an ONNX model file in `models/` relative to the working directory, manifest, or exe.
pub fn find_model(names: &[&str]) -> Option<PathBuf> {
    let mut dirs = vec![PathBuf::from("models"), PathBuf::from("../models"), PathBuf::from("../../models")];
    if let Ok(manifest_dir) = std::env::var("CARGO_MANIFEST_DIR") {
        let m = PathBuf::from(manifest_dir);
        dirs.push(m.join("../../models"));
        dirs.push(m.join("../models"));
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(parent) = exe.parent()
    {
        dirs.push(parent.join("models"));
        dirs.push(parent.join("../models"));
        dirs.push(parent.join("../../models"));
        dirs.push(parent.join("../../../models"));
    }
    for dir in dirs {
        for name in names {
            let p = dir.join(name);
            if p.exists() {
                return Some(p);
            }
        }
    }
    None
}

fn get_ort_env() -> Result<Environment, String> {
    ORT_ENV
        .get_or_init(|| {
            let dll = find_onnxruntime_lib().ok_or_else(|| "onnxruntime dynamic library not found".to_string())?;
            let builder = ort::init_from(&dll).map_err(|e| format!("failed to load onnxruntime from {}: {e}", dll.display()))?;
            builder.with_name("angkorpix").build().map_err(|e| format!("failed to build ort environment: {e}"))
        })
        .clone()
}

fn build_session(model_path: &Path) -> Result<OrtSession, String> {
    let env = get_ort_env()?;
    let mut builder = OrtSession::builder(&env)
        .map_err(|e| format!("ort session builder error: {e}"))?
        .with_optimization_level(GraphOptimizationLevel::Level3)
        .map_err(|e| format!("ort optimization level error: {e}"))?
        .with_memory_pattern(false)
        .map_err(|e| format!("ort memory pattern error: {e}"))?;

    #[cfg(windows)]
    {
        builder = match builder.with_execution_providers([ort::ep::DirectML::default().build()]) {
            Ok(b) => b,
            Err(_) => OrtSession::builder(&env)
                .map_err(|e| format!("ort fallback builder error: {e}"))?
                .with_optimization_level(GraphOptimizationLevel::Level3)
                .map_err(|e| format!("ort fallback opt error: {e}"))?
                .with_memory_pattern(false)
                .map_err(|e| format!("ort fallback mem error: {e}"))?,
        };
    }

    builder.commit_from_file(model_path).map_err(|e| format!("failed to load ONNX model {}: {e}", model_path.display()))
}

/// Bilinear resize of an RGBA `[f32; 4]` buffer to normalized NCHW `[1, 3, dst_h, dst_w]`.
fn resize_rgba_to_nchw(rgba: &[[f32; 4]], src_w: usize, src_h: usize, dst_w: usize, dst_h: usize, mean: [f32; 3], std: [f32; 3]) -> Vec<f32> {
    let plane = dst_w.saturating_mul(dst_h);
    let mut out = vec![0.0f32; plane.saturating_mul(3)];
    if src_w == 0 || src_h == 0 || dst_w == 0 || dst_h == 0 || rgba.len() < src_w.saturating_mul(src_h) {
        return out;
    }
    let sx = src_w as f32 / dst_w as f32;
    let sy = src_h as f32 / dst_h as f32;

    for dy in 0..dst_h {
        let fy = ((dy as f32 + 0.5) * sy - 0.5).clamp(0.0, (src_h - 1) as f32);
        let y0 = fy.floor() as usize;
        let y1 = (y0 + 1).min(src_h - 1);
        let wy = fy - y0 as f32;
        for dx in 0..dst_w {
            let fx = ((dx as f32 + 0.5) * sx - 0.5).clamp(0.0, (src_w - 1) as f32);
            let x0 = fx.floor() as usize;
            let x1 = (x0 + 1).min(src_w - 1);
            let wx = fx - x0 as f32;

            let p00 = rgba.get(y0 * src_w + x0).copied().unwrap_or([0.0; 4]);
            let p10 = rgba.get(y0 * src_w + x1).copied().unwrap_or([0.0; 4]);
            let p01 = rgba.get(y1 * src_w + x0).copied().unwrap_or([0.0; 4]);
            let p11 = rgba.get(y1 * src_w + x1).copied().unwrap_or([0.0; 4]);

            let dst_idx = dy * dst_w + dx;
            for c in 0..3 {
                let top = p00[c] + (p10[c] - p00[c]) * wx;
                let bot = p01[c] + (p11[c] - p01[c]) * wx;
                let val = (top + (bot - top) * wy).clamp(0.0, 1.0);
                if let Some(slot) = out.get_mut(c * plane + dst_idx) {
                    *slot = (val - mean[c]) / std[c];
                }
            }
        }
    }
    out
}

/// Bilinear resize of a single-channel `f32` mask from `(src_w, src_h)` to `(dst_w, dst_h)`.
fn resize_mask_bilinear(src: &[f32], src_w: usize, src_h: usize, dst_w: usize, dst_h: usize) -> Vec<f32> {
    let mut out = vec![0.0f32; dst_w.saturating_mul(dst_h)];
    if src_w == 0 || src_h == 0 || dst_w == 0 || dst_h == 0 || src.len() < src_w.saturating_mul(src_h) {
        return out;
    }
    let sx = src_w as f32 / dst_w as f32;
    let sy = src_h as f32 / dst_h as f32;

    for dy in 0..dst_h {
        let fy = ((dy as f32 + 0.5) * sy - 0.5).clamp(0.0, (src_h - 1) as f32);
        let y0 = fy.floor() as usize;
        let y1 = (y0 + 1).min(src_h - 1);
        let wy = fy - y0 as f32;
        for dx in 0..dst_w {
            let fx = ((dx as f32 + 0.5) * sx - 0.5).clamp(0.0, (src_w - 1) as f32);
            let x0 = fx.floor() as usize;
            let x1 = (x0 + 1).min(src_w - 1);
            let wx = fx - x0 as f32;

            let p00 = src.get(y0 * src_w + x0).copied().unwrap_or(0.0);
            let p10 = src.get(y0 * src_w + x1).copied().unwrap_or(0.0);
            let p01 = src.get(y1 * src_w + x0).copied().unwrap_or(0.0);
            let p11 = src.get(y1 * src_w + x1).copied().unwrap_or(0.0);

            let top = p00 + (p10 - p00) * wx;
            let bot = p01 + (p11 - p01) * wx;
            if let Some(slot) = out.get_mut(dy * dst_w + dx) {
                *slot = (top + (bot - top) * wy).clamp(0.0, 1.0);
            }
        }
    }
    out
}

/// Native Rust Remove Background using local ONNX model (`rmbg_model.onnx`).
/// Returns a single-channel alpha mask in `0.0..=1.0` of length `w * h`.
pub fn remove_background_native(w: u32, h: u32, rgba: &[[f32; 4]]) -> Result<Vec<f32>, String> {
    let model_path = find_model(&["rmbg_model.onnx", "birefnet.onnx", "rmbg-2.0.onnx", "rmbg-1.4.onnx"])
        .ok_or_else(|| "local RMBG ONNX model not found".to_string())?;
    let mut session = build_session(&model_path)?;

    let (input_name, model_h, model_w) = {
        let Some(inp) = session.inputs().first() else {
            return Err("ONNX model has no inputs".into());
        };
        let dims = inp.dtype().tensor_shape();
        let mh = dims.and_then(|s| s.get(2).copied()).filter(|&d| d > 0).unwrap_or(1024) as usize;
        let mw = dims.and_then(|s| s.get(3).copied()).filter(|&d| d > 0).unwrap_or(1024) as usize;
        (inp.name().to_string(), mh.clamp(64, 2048), mw.clamp(64, 2048))
    };

    let lower = model_path.to_string_lossy().to_lowercase();
    let (mean, std) = if lower.contains("rmbg-1.4") { ([0.5, 0.5, 0.5], [1.0, 1.0, 1.0]) } else { ([0.485, 0.456, 0.406], [0.229, 0.224, 0.225]) };

    let nchw = resize_rgba_to_nchw(rgba, w as usize, h as usize, model_w, model_h, mean, std);
    let tensor = Tensor::from_array(([1usize, 3, model_h, model_w], nchw)).map_err(|e| format!("failed to build input tensor: {e}"))?;

    let outputs = session.run(ort::inputs![input_name.as_str() => tensor]).map_err(|e| format!("ONNX inference failed: {e}"))?;
    let (_, first_val) = outputs.iter().next().ok_or_else(|| "ONNX model returned no outputs".to_string())?;
    let (shape, data) = first_val.try_extract_tensor::<f32>().map_err(|e| format!("failed to extract output tensor: {e}"))?;

    let (out_h, out_w) = if shape.len() >= 2 {
        (shape[shape.len() - 2].max(1) as usize, shape[shape.len() - 1].max(1) as usize)
    } else {
        (model_h, model_w)
    };
    let plane_len = out_h.saturating_mul(out_w);
    if data.len() < plane_len {
        return Err("ONNX output tensor smaller than expected mask".into());
    }

    let raw = &data[..plane_len];
    let mut min_v = f32::INFINITY;
    let mut max_v = f32::NEG_INFINITY;
    for &v in raw {
        if v < min_v {
            min_v = v;
        }
        if v > max_v {
            max_v = v;
        }
    }
    let needs_sigmoid = min_v < 0.0 || max_v > 1.0;
    let probs: Vec<f32> = if needs_sigmoid {
        raw.iter().map(|&v| 1.0 / (1.0 + (-v).exp())).collect()
    } else {
        raw.iter().map(|&v| v.clamp(0.0, 1.0)).collect()
    };

    Ok(resize_mask_bilinear(&probs, out_w, out_h, w as usize, h as usize))
}

fn reflect_idx(i: usize, len: usize) -> usize {
    if len <= 1 {
        return 0;
    }
    if i < len {
        return i;
    }
    let period = 2 * (len - 1);
    let m = i % period;
    if m < len { m } else { period - m }
}

fn run_lama_patch_512(session: &mut OrtSession, patch_rgb: &[[f32; 3]], patch_mask: &[f32]) -> Result<Vec<[f32; 3]>, String> {
    const S: usize = 512;
    const PLANE: usize = S * S;
    let mut img_nchw = vec![0.0f32; 3 * PLANE];
    let mut mask_nchw = vec![0.0f32; PLANE];
    for i in 0..PLANE {
        let px = patch_rgb.get(i).copied().unwrap_or([0.0; 3]);
        img_nchw[i] = px[0];
        img_nchw[PLANE + i] = px[1];
        img_nchw[2 * PLANE + i] = px[2];
        mask_nchw[i] = patch_mask.get(i).copied().unwrap_or(0.0);
    }

    let img_t = Tensor::from_array(([1usize, 3, S, S], img_nchw)).map_err(|e| format!("lama image tensor error: {e}"))?;
    let mask_t = Tensor::from_array(([1usize, 1, S, S], mask_nchw)).map_err(|e| format!("lama mask tensor error: {e}"))?;

    let outputs = session.run(ort::inputs!["image" => img_t, "mask" => mask_t]).map_err(|e| format!("lama inference error: {e}"))?;
    let (_, first_val) = outputs.iter().next().ok_or_else(|| "lama returned no outputs".to_string())?;
    let (_, data) = first_val.try_extract_tensor::<f32>().map_err(|e| format!("lama output extract error: {e}"))?;
    if data.len() < 3 * PLANE {
        return Err("lama output tensor too small".into());
    }

    let mut out = vec![[0.0f32; 3]; PLANE];
    for i in 0..PLANE {
        out[i] = [
            (data[i].clamp(0.0, 255.0)) / 255.0,
            (data[PLANE + i].clamp(0.0, 255.0)) / 255.0,
            (data[2 * PLANE + i].clamp(0.0, 255.0)) / 255.0,
        ];
    }
    Ok(out)
}

/// Native Rust LaMa 512x512 inpainting at 1:1 native scale (reflection-padded or tiled with Hann
/// blending). Preserves unmasked pixels 100% verbatim.
pub fn inpaint_native(w: u32, h: u32, rgba: &[[f32; 4]], mask_cov: &[f32]) -> Result<Vec<[f32; 4]>, String> {
    let uw = w as usize;
    let uh = h as usize;
    let total = uw.saturating_mul(uh);
    if total == 0 || rgba.len() < total || mask_cov.len() < total {
        return Err("invalid image or mask dimensions".into());
    }
    if !mask_cov.iter().any(|&m| m > 0.04) {
        return Ok(rgba[..total].to_vec());
    }

    let model_path = find_model(&["lama.onnx", "inpainting_lama_2025jan.onnx", "lama_fp32.onnx"])
        .ok_or_else(|| "local LaMa ONNX model not found".to_string())?;
    let mut session = build_session(&model_path)?;

    const TILE: usize = 512;
    const STRIDE: usize = 448;

    let mut inpainted = vec![[0.0f32; 3]; total];

    if uw <= TILE && uh <= TILE {
        let mut p_img = vec![[0.0f32; 3]; TILE * TILE];
        let mut p_mask = vec![0.0f32; TILE * TILE];
        for y in 0..TILE {
            let sy = reflect_idx(y, uh);
            for x in 0..TILE {
                let sx = reflect_idx(x, uw);
                let src_i = sy * uw + sx;
                let px = rgba[src_i];
                p_img[y * TILE + x] = [px[0].clamp(0.0, 1.0), px[1].clamp(0.0, 1.0), px[2].clamp(0.0, 1.0)];
                if y < uh && x < uw && mask_cov[src_i] > 0.04 {
                    p_mask[y * TILE + x] = 1.0;
                }
            }
        }
        let out_512 = run_lama_patch_512(&mut session, &p_img, &p_mask)?;
        for y in 0..uh {
            for x in 0..uw {
                inpainted[y * uw + x] = out_512[y * TILE + x];
            }
        }
    } else {
        let mut weights = vec![0.0f32; total];
        let mut win_1d = vec![0.0f32; TILE];
        for (i, slot) in win_1d.iter_mut().enumerate() {
            let phase = 2.0 * std::f32::consts::PI * (i as f32) / ((TILE - 1) as f32);
            *slot = (0.5 * (1.0 - phase.cos())).max(0.01);
        }

        let mut y_steps: Vec<usize> = (0..=uh.saturating_sub(TILE)).step_by(STRIDE).collect();
        if y_steps.is_empty() {
            y_steps.push(0);
        } else if uh > TILE && y_steps.last().copied() != Some(uh - TILE) {
            y_steps.push(uh - TILE);
        }

        let mut x_steps: Vec<usize> = (0..=uw.saturating_sub(TILE)).step_by(STRIDE).collect();
        if x_steps.is_empty() {
            x_steps.push(0);
        } else if uw > TILE && x_steps.last().copied() != Some(uw - TILE) {
            x_steps.push(uw - TILE);
        }

        for &y0 in &y_steps {
            let y_end = (y0 + TILE).min(uh);
            let ph = y_end - y0;
            for &x0 in &x_steps {
                let x_end = (x0 + TILE).min(uw);
                let pw = x_end - x0;

                let mut has_hole = false;
                'scan: for py in 0..ph {
                    for px in 0..pw {
                        if mask_cov[(y0 + py) * uw + (x0 + px)] > 0.04 {
                            has_hole = true;
                            break 'scan;
                        }
                    }
                }
                if !has_hole {
                    continue;
                }

                let mut p_img = vec![[0.0f32; 3]; TILE * TILE];
                let mut p_mask = vec![0.0f32; TILE * TILE];
                for py in 0..TILE {
                    let sy = y0 + reflect_idx(py, ph);
                    for px in 0..TILE {
                        let sx = x0 + reflect_idx(px, pw);
                        let src_i = sy * uw + sx;
                        let p = rgba[src_i];
                        p_img[py * TILE + px] = [p[0].clamp(0.0, 1.0), p[1].clamp(0.0, 1.0), p[2].clamp(0.0, 1.0)];
                        if py < ph && px < pw && mask_cov[src_i] > 0.04 {
                            p_mask[py * TILE + px] = 1.0;
                        }
                    }
                }

                let out_512 = run_lama_patch_512(&mut session, &p_img, &p_mask)?;
                for py in 0..ph {
                    let wy = win_1d[py];
                    for px in 0..pw {
                        let w2 = wy * win_1d[px];
                        let dst_i = (y0 + py) * uw + (x0 + px);
                        let o = out_512[py * TILE + px];
                        inpainted[dst_i][0] += o[0] * w2;
                        inpainted[dst_i][1] += o[1] * w2;
                        inpainted[dst_i][2] += o[2] * w2;
                        weights[dst_i] += w2;
                    }
                }
            }
        }

        for i in 0..total {
            if weights[i] > 1e-4 {
                inpainted[i][0] /= weights[i];
                inpainted[i][1] /= weights[i];
                inpainted[i][2] /= weights[i];
            } else {
                inpainted[i] = [rgba[i][0], rgba[i][1], rgba[i][2]];
            }
        }
    }

    let mut out_rgba = Vec::with_capacity(total);
    for i in 0..total {
        let m = mask_cov[i].clamp(0.0, 1.0);
        let orig = rgba[i];
        let inp = inpainted[i];
        out_rgba.push([
            inp[0] * m + orig[0] * (1.0 - m),
            inp[1] * m + orig[1] * (1.0 - m),
            inp[2] * m + orig[2] * (1.0 - m),
            orig[3],
        ]);
    }
    Ok(out_rgba)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reflect_index_stays_in_bounds() {
        for len in [1usize, 2, 5, 64] {
            for i in 0..200 {
                let r = reflect_idx(i, len);
                assert!(r < len, "reflect_idx({i}, {len}) = {r}");
            }
        }
    }

    #[test]
    fn bilinear_mask_resize_preserves_constant_field() {
        let src = vec![0.75f32; 16 * 16];
        let dst = resize_mask_bilinear(&src, 16, 16, 37, 29);
        assert_eq!(dst.len(), 37 * 29);
        for v in dst {
            assert!((v - 0.75).abs() < 1e-5, "{v}");
        }
    }

    #[test]
    fn inpaint_empty_mask_returns_input_without_requiring_model() {
        let rgba = vec![[0.2, 0.4, 0.6, 1.0]; 4 * 4];
        let mask = vec![0.0f32; 4 * 4];
        let out = inpaint_native(4, 4, &rgba, &mask).unwrap();
        assert_eq!(out, rgba);
    }
}
