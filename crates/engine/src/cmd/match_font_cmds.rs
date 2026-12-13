//! `type.matchFont`: Photoshop-style Match Font for identifying the closest installed system
//! fonts (both Khmer and Latin) from a selected canvas region or active layer.
//!
//! 100% native Rust, offline, and deterministic:
//! - Extracts the target region (explicit `rect`, active selection bounds, or canvas bounds).
//! - Uses RGB color-distance foreground segmentation from the border background plus automatic
//!   outline/stroke stripping (so black text with a white outline on a colored banner extracts
//!   the true inner glyph ink, not the hollow outline).
//! - Computes height-normalized, space-invariant typography descriptors (`stroke_ratio`,
//!   `char_density`, `hv_ratio`, 4-band vertical profile) and a `96 × 32` silhouette.
//! - Renders installed system fonts via `photocraft_text` and ranks them by visual typography
//!   similarity (plus pixel-to-pixel silhouette Dice similarity when `sampleText` matches the
//!   crop box's aspect ratio).

use photocraft_color::{Color, PixelFormat};
use photocraft_doc::TextLayer;
use photocraft_geom::{Affine, Rect};
use serde_json::{Value, json};

use crate::commands::{CommandSpec, bad};
use crate::{Result, Session};

const NORM_W: usize = 96;
const NORM_H: usize = 32;
const FEAT_H: usize = 40;
const MAX_SCAN_SIDE: usize = 512;
const MAX_RENDER_CANDIDATES: usize = 220;

pub fn specs() -> Vec<CommandSpec> {
    vec![CommandSpec {
        id: "type.matchFont",
        label: "Match Font…",
        menu: &["Type"],
        shortcut: None,
        params: r#"{"sampleText":"string?","script":"all"|"khmer"|"latin"="all","limit":1..=50=15,"rect":[x,y,w,h]?,"apply":"string?"} → matches installed fonts against the selected canvas text region"#,
        enabled: |s| if s.active().is_some() { Ok(()) } else { Err("No open document".into()) },
        run: run_match_font,
        journal: false,
    }]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScriptFilter {
    All,
    Khmer,
    Latin,
}

impl ScriptFilter {
    fn parse(s: &str) -> Result<Self> {
        match s.to_ascii_lowercase().as_str() {
            "" | "all" => Ok(Self::All),
            "khmer" | "km" => Ok(Self::Khmer),
            "latin" | "en" | "english" => Ok(Self::Latin),
            other => Err(bad("type.matchFont", format!("unknown script filter `{other}` (use all, khmer, or latin)"))),
        }
    }
}

#[derive(Clone, Debug)]
struct GlyphFeatures {
    mask: Vec<f32>,
    /// Ink density over non-empty character columns (ignores inter-word spaces).
    density: f32,
    /// Scale-invariant stroke thickness relative to glyph height (`2 * area / perimeter / H`).
    stroke_ratio: f32,
    /// Width / height of the tight foreground bounding box.
    aspect: f32,
    /// Horizontal edges / (horizontal + vertical edges).
    hv_ratio: f32,
    /// 4-band vertical ink distribution (top, upper-mid, lower-mid, bottom).
    bands: [f32; 4],
    ink_w: usize,
    ink_h: usize,
}

fn run_match_font(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "type.matchFont";
    if !p.is_object() && !p.is_null() {
        return Err(bad(CMD, "params must be an object"));
    }

    // Optional direct apply: set the active Type layer's font family.
    if let Some(family) = p.get("apply").and_then(Value::as_str) {
        let family = family.trim();
        if family.is_empty() {
            return Err(bad(CMD, "`apply` font family cannot be empty"));
        }
        return apply_font_to_active_type_layer(s, family);
    }

    let sample_text = p
        .get("sampleText")
        .and_then(Value::as_str)
        .map(|t| t.trim().chars().take(32).collect::<String>())
        .unwrap_or_default();
    let script = match p.get("script").and_then(Value::as_str) {
        Some(v) => ScriptFilter::parse(v)?,
        None => ScriptFilter::All,
    };
    let limit = match p.get("limit") {
        None | Some(Value::Null) => 15usize,
        Some(v) => {
            let n = v.as_u64().ok_or_else(|| bad(CMD, "`limit` must be an integer 1..=50"))?;
            if !(1..=50).contains(&n) {
                return Err(bad(CMD, "`limit` must be within 1..=50"));
            }
            n as usize
        }
    };

    let (crop, features) = {
        let st = s.active().ok_or_else(|| bad(CMD, "no active document"))?;
        let canvas = st.doc.bounds();
        let crop = resolve_crop_rect(st, p, canvas, CMD)?;
        let features = extract_canvas_features(&st.doc, crop)?;
        (crop, features)
    };

    let sample_has_khmer = contains_khmer(&sample_text);
    let effective_script = if script == ScriptFilter::All && sample_has_khmer { ScriptFilter::Khmer } else { script };

    let matches = rank_installed_fonts(&features, &sample_text, effective_script, limit);
    let script_detected = if sample_has_khmer || effective_script == ScriptFilter::Khmer { "khmer" } else { "latin" };

    Ok(json!({
        "crop": [crop.x0, crop.y0, crop.width(), crop.height()],
        "inkSize": [features.ink_w, features.ink_h],
        "density": (features.density * 1000.0).round() / 1000.0,
        "strokeRatio": (features.stroke_ratio * 1000.0).round() / 1000.0,
        "weightHint": weight_hint(features.stroke_ratio, features.density),
        "scriptDetected": script_detected,
        "matches": matches,
    }))
}

fn apply_font_to_active_type_layer(s: &mut Session, family: &str) -> Result<Value> {
    let has_type_layer = s
        .active()
        .and_then(|st| st.active_layer.and_then(|id| st.doc.layer(id)))
        .is_some_and(|l| matches!(l.content, photocraft_doc::LayerContent::Text(_)));
    if has_type_layer {
        let res = s.execute("type.setStyle", json!({ "font": family }))?;
        Ok(json!({ "applied": true, "font": family, "layerUpdated": true, "style": res }))
    } else {
        Ok(json!({ "applied": true, "font": family, "layerUpdated": false }))
    }
}

fn resolve_crop_rect(st: &crate::DocState, p: &Value, canvas: Rect, cmd: &str) -> Result<Rect> {
    if let Some(arr) = p.get("rect") {
        let vals = arr.as_array().ok_or_else(|| bad(cmd, "`rect` must be [x, y, w, h]"))?;
        if vals.len() != 4 {
            return Err(bad(cmd, "`rect` must have 4 numbers [x, y, w, h]"));
        }
        let nums: Vec<i32> = vals
            .iter()
            .map(|v| v.as_f64().filter(|f| f.is_finite()).map(|f| f.round() as i32))
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| bad(cmd, "`rect` entries must be finite numbers"))?;
        let x0 = nums[0];
        let y0 = nums[1];
        let w = nums[2].max(1);
        let h = nums[3].max(1);
        let r = Rect::new(x0, y0, x0.saturating_add(w), y0.saturating_add(h)).intersect(&canvas);
        if r.is_empty() {
            return Err(bad(cmd, "`rect` does not intersect the document canvas"));
        }
        return Ok(r);
    }

    if let Some(sel) = st.doc.selection.as_ref() {
        let b = sel.tile_bounds().intersect(&canvas);
        if !b.is_empty() {
            return Ok(b);
        }
    }

    if !canvas.is_empty() {
        return Ok(canvas);
    }
    Err(bad(cmd, "document canvas is empty"))
}

fn extract_canvas_features(doc: &photocraft_doc::Document, crop: Rect) -> Result<GlyphFeatures> {
    let area = if u64::from(crop.width()) * u64::from(crop.height()) > photocraft_compose::MAX_RENDER_PIXELS {
        Rect::new(crop.x0, crop.y0, crop.x0.saturating_add(crop.width().min(2048) as i32), crop.y0.saturating_add(crop.height().min(2048) as i32))
    } else {
        crop
    };
    let rw = area.width().max(1) as usize;
    let rh = area.height().max(1) as usize;
    let px = photocraft_compose::render(doc, area).over_background([1.0, 1.0, 1.0]).into_px();

    // Downsample to <= MAX_SCAN_SIDE on the longer edge while keeping enough vertical resolution.
    let scale = (rw.max(rh) as f32 / MAX_SCAN_SIDE as f32).max(1.0);
    let sw = ((rw as f32 / scale).round() as usize).clamp(1, MAX_SCAN_SIDE);
    let sh = ((rh as f32 / scale).round() as usize).clamp(1, MAX_SCAN_SIDE);
    let mut rgb = Vec::with_capacity(sw * sh);
    for y in 0..sh {
        let sy = ((y as f32 * scale) as usize).min(rh - 1);
        for x in 0..sw {
            let sx = ((x as f32 * scale) as usize).min(rw - 1);
            let c = px.get(sy * rw + sx).copied().unwrap_or([1.0; 4]);
            rgb.push([c[0].clamp(0.0, 1.0), c[1].clamp(0.0, 1.0), c[2].clamp(0.0, 1.0)]);
        }
    }
    Ok(binarize_rgb_and_extract(&rgb, sw, sh))
}

fn otsu_threshold_01(vals: &[f32]) -> f32 {
    if vals.is_empty() {
        return 0.5;
    }
    let mut hist = [0u32; 256];
    for &v in vals {
        let bin = (v.clamp(0.0, 1.0) * 255.0).round() as usize;
        hist[bin.min(255)] += 1;
    }
    let total = vals.len() as f64;
    let sum_all: f64 = hist.iter().enumerate().map(|(i, &c)| i as f64 * f64::from(c)).sum();
    let mut sum_b = 0.0;
    let mut w_b = 0.0;
    let mut best_var = -1.0;
    let mut best_t = 128usize;
    for (t, &count) in hist.iter().enumerate() {
        w_b += f64::from(count);
        if w_b <= 0.0 {
            continue;
        }
        let w_f = total - w_b;
        if w_f <= 0.0 {
            break;
        }
        sum_b += t as f64 * f64::from(count);
        let m_b = sum_b / w_b;
        let m_f = (sum_all - sum_b) / w_f;
        let diff = m_b - m_f;
        let var = w_b * w_f * diff * diff;
        if var > best_var {
            best_var = var;
            best_t = t;
        }
    }
    best_t as f32 / 255.0
}

/// Segments text foreground from RGB pixels:
/// 1. Estimates border background RGB and computes normalized RGB distance to background.
/// 2. Otsu-thresholds color distance to isolate the full foreground (`fg_any`, text + any outline).
/// 3. Detects two-tone stroked/outlined text (e.g. black bold letters with white outline on a blue
///    banner, or white letters with black outline): the tone that touches the background less is
///    the true inner glyph fill, while the outer tone is the decorative stroke!
fn binarize_rgb_and_extract(rgb: &[[f32; 3]], w: usize, h: usize) -> GlyphFeatures {
    if w == 0 || h == 0 || rgb.len() < w * h {
        return empty_features();
    }
    let n = w * h;

    // 1. Border average RGB (background estimate).
    let mut bg = [0.0f32; 3];
    let mut border_cnt = 0u32;
    for x in 0..w {
        let a = rgb[x];
        let b = rgb[(h - 1) * w + x];
        for c in 0..3 {
            bg[c] += a[c] + b[c];
        }
        border_cnt += 2;
    }
    for y in 1..h.saturating_sub(1) {
        let a = rgb[y * w];
        let b = rgb[y * w + (w - 1)];
        for c in 0..3 {
            bg[c] += a[c] + b[c];
        }
        border_cnt += 2;
    }
    if border_cnt > 0 {
        for c in &mut bg {
            *c /= border_cnt as f32;
        }
    }

    // 2. Color distance from border background, normalized to 0..1 (max Euclidean RGB dist = sqrt(3)).
    let inv_max = 1.0 / 3.0_f32.sqrt();
    let mut dist = Vec::with_capacity(n);
    let mut luma = Vec::with_capacity(n);
    for &p in &rgb[..n] {
        let dr = p[0] - bg[0];
        let dg = p[1] - bg[1];
        let db = p[2] - bg[2];
        dist.push(((dr * dr + dg * dg + db * db).sqrt() * inv_max).clamp(0.0, 1.0));
        luma.push((0.299 * p[0] + 0.587 * p[1] + 0.114 * p[2]).clamp(0.0, 1.0));
    }

    let d_thresh = otsu_threshold_01(&dist).max(0.08);
    let mut fg_any = vec![false; n];
    let mut fg_count = 0usize;
    let mut dark_fg = 0usize;
    let mut bright_fg = 0usize;
    for i in 0..n {
        if dist[i] > d_thresh {
            fg_any[i] = true;
            fg_count += 1;
            if luma[i] < 0.28 {
                dark_fg += 1;
            } else if luma[i] > 0.76 {
                bright_fg += 1;
            }
        }
    }

    if fg_count == 0 {
        return empty_features();
    }

    // 3. Check for two-tone outlined/stroked text (both dark and bright tones >= 15% of fg_any).
    let mut bin = vec![0.0f32; n];
    let is_two_tone = dark_fg * 100 >= fg_count * 15 && bright_fg * 100 >= fg_count * 15;
    if is_two_tone {
        // Count how often dark vs bright pixels directly border the background (!fg_any).
        // The outline touches the background; the true glyph fill sits inside the outline.
        let mut dark_bg_touch = 0usize;
        let mut bright_bg_touch = 0usize;
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                if !fg_any[i] {
                    continue;
                }
                let touches_bg = (x > 0 && !fg_any[i - 1])
                    || (x + 1 < w && !fg_any[i + 1])
                    || (y > 0 && !fg_any[i - w])
                    || (y + 1 < h && !fg_any[i + w]);
                if touches_bg {
                    if luma[i] < 0.28 {
                        dark_bg_touch += 1;
                    } else if luma[i] > 0.76 {
                        bright_bg_touch += 1;
                    }
                }
            }
        }
        let dark_touch_rate = dark_bg_touch as f32 / dark_fg.max(1) as f32;
        let bright_touch_rate = bright_bg_touch as f32 / bright_fg.max(1) as f32;
        let pick_dark = dark_touch_rate <= bright_touch_rate;
        for i in 0..n {
            if fg_any[i] && ((pick_dark && luma[i] < 0.35) || (!pick_dark && luma[i] > 0.68)) {
                bin[i] = 1.0;
            }
        }
    } else {
        for i in 0..n {
            if fg_any[i] {
                bin[i] = 1.0;
            }
        }
    }

    tight_crop_and_extract(&bin, w, h)
}

fn tight_crop_and_extract(bin: &[f32], w: usize, h: usize) -> GlyphFeatures {
    let mut min_x = w;
    let mut min_y = h;
    let mut max_x = 0usize;
    let mut max_y = 0usize;
    let mut ink_count = 0usize;

    for y in 0..h {
        for x in 0..w {
            if bin[y * w + x] > 0.35 {
                ink_count += 1;
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }
    if ink_count == 0 || min_x > max_x || min_y > max_y {
        return empty_features();
    }

    let ink_w = max_x - min_x + 1;
    let ink_h = max_y - min_y + 1;
    let mut tight = vec![0.0f32; ink_w * ink_h];
    for y in 0..ink_h {
        for x in 0..ink_w {
            tight[y * ink_w + x] = bin[(min_y + y) * w + (min_x + x)];
        }
    }
    features_from_tight_mask(&tight, ink_w, ink_h)
}

fn features_from_tight_mask(tight: &[f32], ink_w: usize, ink_h: usize) -> GlyphFeatures {
    if ink_w == 0 || ink_h == 0 || tight.len() < ink_w * ink_h {
        return empty_features();
    }
    let aspect = ink_w as f32 / ink_h.max(1) as f32;

    // 1. Height-normalize to FEAT_H (preserving true aspect ratio) so stroke_ratio & edge metrics
    //    are 100% scale-invariant between any canvas crop size and rendered candidate fonts.
    let nh = FEAT_H;
    let nw = ((aspect * nh as f32).round() as usize).clamp(4, 480);
    let mut hnorm = vec![0.0f32; nw * nh];
    for dy in 0..nh {
        let sy = (dy * ink_h / nh).min(ink_h - 1);
        for dx in 0..nw {
            let sx = (dx * ink_w / nw).min(ink_w - 1);
            hnorm[dy * nw + dx] = tight[sy * ink_w + sx];
        }
    }

    // 2. Non-space column ink density (so wide spaces in "078 231 201" don't dilute density)
    //    + 4-band vertical ink profile.
    let mut active_cols = 0usize;
    let mut ink_sum = 0.0f32;
    let mut bands = [0.0f32; 4];
    for x in 0..nw {
        let mut col_sum = 0.0f32;
        for y in 0..nh {
            let v = hnorm[y * nw + x];
            col_sum += v;
            let b = (y * 4 / nh).min(3);
            bands[b] += v;
        }
        if col_sum > 0.5 {
            active_cols += 1;
            ink_sum += col_sum;
        }
    }
    let density = if active_cols > 0 { (ink_sum / (active_cols * nh) as f32).clamp(0.0, 1.0) } else { 0.0 };
    if ink_sum > 1e-4 {
        for b in &mut bands {
            *b /= ink_sum;
        }
    }

    // 3. Perimeter + directional edge counts on height-normalized mask.
    //    For a stroke of uniform width W, Area ≈ L*W and Perimeter ≈ 2*L, so 2*Area/Perimeter ≈ W.
    //    Dividing by height `nh` gives a scale-invariant stroke thickness ratio!
    let mut fg_px = 0usize;
    let mut h_edges = 0usize;
    let mut v_edges = 0usize;
    for y in 0..nh {
        for x in 0..nw {
            if hnorm[y * nw + x] > 0.35 {
                fg_px += 1;
                if x == 0 || hnorm[y * nw + (x - 1)] <= 0.35 {
                    v_edges += 1;
                }
                if x + 1 == nw || hnorm[y * nw + (x + 1)] <= 0.35 {
                    v_edges += 1;
                }
                if y == 0 || hnorm[(y - 1) * nw + x] <= 0.35 {
                    h_edges += 1;
                }
                if y + 1 == nh || hnorm[(y + 1) * nw + x] <= 0.35 {
                    h_edges += 1;
                }
            }
        }
    }
    let perimeter = (h_edges + v_edges).max(1) as f32;
    let stroke_ratio = ((2.0 * fg_px as f32 / perimeter) / nh as f32).clamp(0.0, 1.0);
    let hv_ratio = (h_edges as f32 / perimeter).clamp(0.0, 1.0);

    // 4. Resample tight mask into normalized NORM_W × NORM_H silhouette.
    let mut norm = vec![0.0f32; NORM_W * NORM_H];
    for dy in 0..NORM_H {
        let sy = (dy * ink_h / NORM_H).min(ink_h - 1);
        for dx in 0..NORM_W {
            let sx = (dx * ink_w / NORM_W).min(ink_w - 1);
            norm[dy * NORM_W + dx] = tight[sy * ink_w + sx];
        }
    }

    GlyphFeatures { mask: norm, density, stroke_ratio, aspect, hv_ratio, bands, ink_w, ink_h }
}

fn empty_features() -> GlyphFeatures {
    GlyphFeatures {
        mask: vec![0.0; NORM_W * NORM_H],
        density: 0.0,
        stroke_ratio: 0.0,
        aspect: 1.0,
        hv_ratio: 0.5,
        bands: [0.25; 4],
        ink_w: 0,
        ink_h: 0,
    }
}

fn render_font_features(eng: &mut photocraft_text::TextEngine, family: &str, text: &str) -> Option<GlyphFeatures> {
    let layer = TextLayer {
        text: text.to_string(),
        font_family: family.to_string(),
        size_pt: 42.0,
        color: Color::rgb(0.0, 0.0, 0.0),
        transform: Affine::IDENTITY,
        ..Default::default()
    };
    let (_, rendered) = eng.render(&layer, 72.0, PixelFormat::RGBA8);
    let r = rendered.rect;
    if r.is_empty() {
        return None;
    }
    let rw = r.width().min(1024) as usize;
    let rh = r.height().min(256) as usize;
    let region = rendered.surface.read_region(Rect::new(r.x0, r.y0, r.x0 + rw as i32, r.y0 + rh as i32));
    let n = rendered.surface.channels();
    if n < 4 || region.len() < rw * rh * n {
        return None;
    }

    let mut alpha = vec![0.0f32; rw * rh];
    for i in 0..(rw * rh) {
        alpha[i] = region[i * n + 3].clamp(0.0, 1.0);
    }
    let f = tight_crop_and_extract(&alpha, rw, rh);
    if f.ink_w == 0 || f.ink_h == 0 { None } else { Some(f) }
}

fn dice_similarity(a: &[f32], b: &[f32]) -> f32 {
    let mut inter = 0.0f32;
    let mut sum_a = 0.0f32;
    let mut sum_b = 0.0f32;
    for (&x, &y) in a.iter().zip(b.iter()) {
        inter += x.min(y);
        sum_a += x;
        sum_b += y;
    }
    let denom = sum_a + sum_b;
    if denom <= 1e-6 { 0.0 } else { (2.0 * inter / denom).clamp(0.0, 1.0) }
}

fn rank_installed_fonts(target: &GlyphFeatures, sample_text: &str, filter: ScriptFilter, limit: usize) -> Vec<Value> {
    let mut eng = photocraft_text::shared().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut families = eng.fonts.families();
    families.sort_unstable();
    families.dedup();

    let filtered: Vec<String> = families
        .into_iter()
        .filter(|name| {
            let kh = is_khmer_font_name(name);
            match filter {
                ScriptFilter::All => true,
                ScriptFilter::Khmer => kh,
                ScriptFilter::Latin => !kh,
            }
        })
        .collect();

    let has_sample = !sample_text.is_empty();
    let probe_text = if has_sample {
        sample_text
    } else if filter == ScriptFilter::Khmer {
        "អង្គរ"
    } else {
        "Ag08"
    };

    // Pre-rank candidates by fast name/weight/style heuristics so the most plausible 220 fonts
    // are rendered first (including popular sans/display/Khmer fonts starting with I..Z).
    let mut pre_scored: Vec<(f32, String)> = filtered
        .into_iter()
        .map(|name| {
            let prior = heuristic_prior(&name, target);
            (prior, name)
        })
        .collect();
    pre_scored.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(&b.1)));

    let mut scored: Vec<(f32, String, bool, &'static str)> = Vec::new();
    for (idx, (prior, family)) in pre_scored.into_iter().enumerate() {
        let kh = is_khmer_font_name(&family);
        let style_hint = style_hint_from_name(&family);
        let score = if idx < MAX_RENDER_CANDIDATES && target.ink_w > 0 && target.ink_h > 0 {
            if let Some(cand) = render_font_features(&mut eng, &family, probe_text) {
                let stroke_sim = (1.0 - (target.stroke_ratio - cand.stroke_ratio).abs() * 5.5).clamp(0.0, 1.0);
                let density_sim = (1.0 - (target.density - cand.density).abs() * 2.4).clamp(0.0, 1.0);
                let hv_sim = (1.0 - (target.hv_ratio - cand.hv_ratio).abs() * 3.5).clamp(0.0, 1.0);
                let band_err: f32 = target.bands.iter().zip(cand.bands.iter()).map(|(a, b)| (a - b).abs()).sum();
                let band_sim = (1.0 - band_err * 1.4).clamp(0.0, 1.0);
                let aspect_ratio = (target.aspect.min(cand.aspect) / target.aspect.max(cand.aspect).max(1e-4)).clamp(0.0, 1.0);

                // Only compare full-box pixel silhouette when sampleText roughly matches the box's
                // length/aspect (e.g. don't stretch "78" over "078 231 201 - 017 830 039").
                if has_sample && aspect_ratio >= 0.50 {
                    let shape_sim = dice_similarity(&target.mask, &cand.mask);
                    0.45 * shape_sim + 0.22 * stroke_sim + 0.13 * density_sim + 0.10 * aspect_ratio + 0.05 * hv_sim + 0.05 * band_sim
                } else {
                    0.42 * stroke_sim + 0.25 * density_sim + 0.13 * hv_sim + 0.12 * band_sim + 0.08 * prior
                }
            } else {
                prior * 0.45
            }
        } else {
            prior * 0.50
        };
        scored.push((score.clamp(0.0, 0.99), family, kh, style_hint));
    }

    scored.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    scored
        .into_iter()
        .take(limit)
        .map(|(score, family, is_khmer, style_hint)| {
            json!({
                "family": family,
                "score": (score * 100.0).round() as u32,
                "isKhmer": is_khmer,
                "styleHint": style_hint,
            })
        })
        .collect()
}

fn heuristic_prior(name: &str, target: &GlyphFeatures) -> f32 {
    let lower = name.to_ascii_lowercase();
    let mut s = 0.50f32;
    let is_heavy = target.stroke_ratio >= 0.145 || target.density >= 0.45;
    let is_light = target.stroke_ratio > 0.0 && target.stroke_ratio <= 0.095;

    if is_heavy
        && (lower.contains("bold")
            || lower.contains("black")
            || lower.contains("heavy")
            || lower.contains("extra")
            || lower.contains("impact")
            || lower.contains("moul")
            || lower.contains("muol")
            || lower.contains("koulen")
            || lower.contains("bayon")
            || lower.contains("arial rounded")
            || lower.contains("franklin gothic")
            || lower.contains("montserrat")
            || lower.contains("poppins")
            || lower.contains("roboto")
            || lower.contains("kantumruy"))
    {
        s += 0.28;
    }
    if is_light && (lower.contains("light") || lower.contains("thin") || lower.contains("siemreap") || lower.contains("battambang")) {
        s += 0.22;
    }
    // Slight preference for real everyday/design fonts over obscure decorative system fonts when tied.
    if lower.contains("arial")
        || lower.contains("segoe")
        || lower.contains("roboto")
        || lower.contains("inter")
        || lower.contains("montserrat")
        || lower.contains("poppins")
        || lower.contains("noto")
        || lower.contains("tahoma")
        || lower.contains("verdana")
        || lower.contains("impact")
        || lower.contains("helvetica")
        || lower.contains("kantumruy")
        || lower.contains("khmer")
        || lower.contains("moul")
        || lower.contains("koulen")
        || lower.contains("battambang")
        || lower.contains("hanuman")
    {
        s += 0.10;
    }
    s.clamp(0.0, 1.0)
}

pub fn contains_khmer(text: &str) -> bool {
    text.chars().any(|c| ('\u{1780}'..='\u{17FF}').contains(&c) || ('\u{19E0}'..='\u{19FF}').contains(&c))
}

pub fn is_khmer_font_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    const KHMER_TOKENS: &[&str] = &[
        "khmer",
        "kantumruy",
        "battambang",
        "siemreap",
        "koulen",
        "moul",
        "muol",
        "hanuman",
        "suwannaphum",
        "bayon",
        "bokor",
        "chenla",
        "dangrek",
        "fasthand",
        "freehand",
        "limon",
        "niida",
        "preahvihear",
        "taprom",
        "nokora",
        "odormeanchey",
        "angkor",
        "kdam",
        "santepheap",
        "daunpenh",
        "dokchampa",
        "moolboran",
        "leelawadee",
        "kh ",
        "kh-",
        "akbalthom",
        "tacteing",
    ];
    KHMER_TOKENS.iter().any(|tok| lower.contains(tok))
}

fn weight_hint(stroke_ratio: f32, density: f32) -> &'static str {
    if stroke_ratio <= 0.005 && density <= 0.01 {
        "Unknown"
    } else if stroke_ratio < 0.095 {
        "Light"
    } else if stroke_ratio < 0.145 {
        "Regular"
    } else if stroke_ratio < 0.21 {
        "Bold"
    } else {
        "Black"
    }
}

fn style_hint_from_name(name: &str) -> &'static str {
    let lower = name.to_ascii_lowercase();
    if lower.contains("moul") || lower.contains("muol") || lower.contains("koulen") || lower.contains("bayon") {
        "Display / Moul"
    } else if lower.contains("serif") || lower.contains("times") || lower.contains("georgia") || lower.contains("hanuman") {
        "Serif"
    } else if lower.contains("mono") || lower.contains("code") || lower.contains("consolas") {
        "Monospace"
    } else if lower.contains("script") || lower.contains("hand") || lower.contains("italic") {
        "Script"
    } else {
        "Sans-Serif"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binarize_handles_dark_on_light_and_light_on_dark() {
        let (w, h) = (40, 20);
        let mut dark_on_light = vec![[1.0f32, 1.0, 1.0]; w * h];
        for y in 4..16 {
            for x in 8..32 {
                dark_on_light[y * w + x] = [0.05, 0.05, 0.05];
            }
        }
        let f1 = binarize_rgb_and_extract(&dark_on_light, w, h);
        assert_eq!((f1.ink_w, f1.ink_h), (24, 12));
        assert!(f1.density > 0.9);

        let mut light_on_dark = vec![[0.05f32, 0.05, 0.05]; w * h];
        for y in 4..16 {
            for x in 8..32 {
                light_on_dark[y * w + x] = [0.95, 0.95, 0.95];
            }
        }
        let f2 = binarize_rgb_and_extract(&light_on_dark, w, h);
        assert_eq!((f2.ink_w, f2.ink_h), (24, 12));
        assert!(dice_similarity(&f1.mask, &f2.mask) > 0.99);
    }

    #[test]
    fn binarize_strips_white_outline_on_colored_background() {
        // Simulates black bold text with a white outline on a blue banner (like "078 231 201").
        let (w, h) = (80, 40);
        let blue = [0.05f32, 0.40, 0.78];
        let white = [0.98f32, 0.98, 0.98];
        let black = [0.02f32, 0.02, 0.02];
        let mut img = vec![blue; w * h];
        // Outer white stroke rectangle
        for y in 6..34 {
            for x in 14..66 {
                img[y * w + x] = white;
            }
        }
        // Inner solid black bold bar
        for y in 10..30 {
            for x in 18..62 {
                img[y * w + x] = black;
            }
        }
        let f = binarize_rgb_and_extract(&img, w, h);
        // Should isolate the inner black fill (44x20), NOT the hollow white ring!
        assert_eq!((f.ink_w, f.ink_h), (44, 20));
        assert!(f.density > 0.95, "expected solid inner fill, got density={}", f.density);
        assert!(matches!(weight_hint(f.stroke_ratio, f.density), "Bold" | "Black"));
    }

    #[test]
    fn command_runs_on_document_and_rejects_bad_params() {
        let mut s = Session::new();
        assert!(s.execute("type.matchFont", json!({})).is_err());

        s.execute("file.new", json!({"width": 120, "height": 60})).unwrap();
        let res = s.execute("type.matchFont", json!({"sampleText": "Hello", "limit": 5})).unwrap();
        assert!(res["matches"].is_array());
        assert!(res["crop"].is_array());

        assert!(s.execute("type.matchFont", json!({"limit": 0})).is_err());
        assert!(s.execute("type.matchFont", json!({"script": "invalid"})).is_err());
        assert!(s.execute("type.matchFont", json!({"rect": [1, 2]})).is_err());
        assert!(s.execute("type.matchFont", json!({"apply": "   "})).is_err());
    }

    #[test]
    fn detects_khmer_text_and_font_names() {
        assert!(contains_khmer("ផ្ទះនិងដីលក់"));
        assert!(!contains_khmer("Home For Sale"));
        assert!(is_khmer_font_name("Kantumruy Pro"));
        assert!(is_khmer_font_name("Khmer OS Muol Light"));
        assert!(!is_khmer_font_name("Arial"));
    }
}
