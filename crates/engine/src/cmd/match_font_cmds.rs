//! `type.matchFont`: Photoshop-style Match Font for identifying the closest installed system
//! fonts (both Khmer and Latin) from a selected canvas region or active layer.
//!
//! 100% native Rust, offline, and deterministic:
//! - Extracts the target region (explicit `rect`, active selection bounds, or canvas bounds).
//! - Automatically handles both dark-on-light and light-on-dark text using border polarity + Otsu
//!   thresholding, then tight-crops the foreground glyph mask.
//! - Computes visual typography descriptors (stroke density/weight, aspect ratio, edge complexity)
//!   and a normalized `96 × 32` silhouette.
//! - When `sampleText` is given, renders candidate installed fonts via `photocraft_text` and
//!   ranks them by visual silhouette Dice/IoU + density + aspect similarity.

use photocraft_color::{Color, PixelFormat};
use photocraft_doc::TextLayer;
use photocraft_geom::{Affine, Rect};
use serde_json::{Value, json};

use crate::commands::{CommandSpec, bad};
use crate::{Result, Session};

const NORM_W: usize = 96;
const NORM_H: usize = 32;
const MAX_SCAN_SIDE: usize = 512;
const MAX_RENDER_CANDIDATES: usize = 72;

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
    density: f32,
    aspect: f32,
    edge_ratio: f32,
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
        "weightHint": weight_hint(features.density),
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
    let cw = crop.width().max(1) as usize;
    let ch = crop.height().max(1) as usize;
    // Cap rendered region so huge canvases never allocate gigabytes.
    let area = if u64::from(crop.width()) * u64::from(crop.height()) > photocraft_compose::MAX_RENDER_PIXELS {
        Rect::new(crop.x0, crop.y0, crop.x0.saturating_add(crop.width().min(2048) as i32), crop.y0.saturating_add(crop.height().min(2048) as i32))
    } else {
        crop
    };
    let rw = area.width().max(1) as usize;
    let rh = area.height().max(1) as usize;
    let px = photocraft_compose::render(doc, area).over_background([1.0, 1.0, 1.0]).into_px();

    // Downsample to <= MAX_SCAN_SIDE on the longer edge for fast Otsu thresholding.
    let scale = (rw.max(rh) as f32 / MAX_SCAN_SIDE as f32).max(1.0);
    let sw = ((rw as f32 / scale).round() as usize).clamp(1, MAX_SCAN_SIDE);
    let sh = ((rh as f32 / scale).round() as usize).clamp(1, MAX_SCAN_SIDE);
    let mut luma = Vec::with_capacity(sw * sh);
    for y in 0..sh {
        let sy = ((y as f32 * scale) as usize).min(rh - 1);
        for x in 0..sw {
            let sx = ((x as f32 * scale) as usize).min(rw - 1);
            let c = px.get(sy * rw + sx).copied().unwrap_or([1.0; 4]);
            let y_luma = (0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]).clamp(0.0, 1.0);
            luma.push(y_luma);
        }
    }
    let _ = (cw, ch);
    Ok(binarize_and_extract(&luma, sw, sh))
}

/// Binarizes a grayscale patch (automatically detecting light-on-dark vs dark-on-light via border
/// brightness + Otsu threshold), tight-crops the foreground ink, and extracts typography features.
fn binarize_and_extract(luma: &[f32], w: usize, h: usize) -> GlyphFeatures {
    if w == 0 || h == 0 || luma.len() < w * h {
        return empty_features();
    }

    // 1. Otsu threshold on 256-bin histogram.
    let mut hist = [0u32; 256];
    for &v in &luma[..w * h] {
        let bin = (v.clamp(0.0, 1.0) * 255.0).round() as usize;
        hist[bin.min(255)] += 1;
    }
    let total = (w * h) as f64;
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
    let thresh = best_t as f32 / 255.0;

    // 2. Polarity from the patch border: if border is mostly dark, foreground is light pixels.
    let mut border_sum = 0.0f32;
    let mut border_cnt = 0u32;
    for x in 0..w {
        border_sum += luma[x];
        border_sum += luma[(h - 1) * w + x];
        border_cnt += 2;
    }
    for y in 1..h.saturating_sub(1) {
        border_sum += luma[y * w];
        border_sum += luma[y * w + (w - 1)];
        border_cnt += 2;
    }
    let border_avg = if border_cnt > 0 { border_sum / border_cnt as f32 } else { 1.0 };
    let light_on_dark = border_avg < thresh;

    let mut bin = vec![0.0f32; w * h];
    let mut min_x = w;
    let mut min_y = h;
    let mut max_x = 0usize;
    let mut max_y = 0usize;
    let mut ink_count = 0usize;

    for y in 0..h {
        for x in 0..w {
            let v = luma[y * w + x];
            let is_fg = if light_on_dark { v > thresh } else { v < thresh };
            if is_fg {
                bin[y * w + x] = 1.0;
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
    let area = (ink_w * ink_h) as f32;
    let ink_sum: f32 = tight.iter().copied().sum();
    let density = (ink_sum / area).clamp(0.0, 1.0);
    let aspect = ink_w as f32 / ink_h.max(1) as f32;

    // Boundary pixels / foreground pixels (correlates with thinness & serif/ornate detail).
    let mut edges = 0usize;
    let mut fg = 0usize;
    for y in 0..ink_h {
        for x in 0..ink_w {
            if tight[y * ink_w + x] > 0.35 {
                fg += 1;
                let left = x == 0 || tight[y * ink_w + (x - 1)] <= 0.35;
                let right = x + 1 == ink_w || tight[y * ink_w + (x + 1)] <= 0.35;
                let up = y == 0 || tight[(y - 1) * ink_w + x] <= 0.35;
                let down = y + 1 == ink_h || tight[(y + 1) * ink_w + x] <= 0.35;
                if left || right || up || down {
                    edges += 1;
                }
            }
        }
    }
    let edge_ratio = if fg > 0 { (edges as f32 / fg as f32).clamp(0.0, 1.0) } else { 0.0 };

    // Resample tight mask into normalized NORM_W × NORM_H silhouette.
    let mut norm = vec![0.0f32; NORM_W * NORM_H];
    for dy in 0..NORM_H {
        let sy = (dy * ink_h / NORM_H).min(ink_h - 1);
        for dx in 0..NORM_W {
            let sx = (dx * ink_w / NORM_W).min(ink_w - 1);
            norm[dy * NORM_W + dx] = tight[sy * ink_w + sx];
        }
    }

    GlyphFeatures { mask: norm, density, aspect, edge_ratio, ink_w, ink_h }
}

fn empty_features() -> GlyphFeatures {
    GlyphFeatures { mask: vec![0.0; NORM_W * NORM_H], density: 0.0, aspect: 1.0, edge_ratio: 0.0, ink_w: 0, ink_h: 0 }
}

fn render_font_features(eng: &mut photocraft_text::TextEngine, family: &str, text: &str) -> Option<GlyphFeatures> {
    let layer = TextLayer {
        text: text.to_string(),
        font_family: family.to_string(),
        size_pt: 48.0,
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

    let mut min_x = rw;
    let mut min_y = rh;
    let mut max_x = 0usize;
    let mut max_y = 0usize;
    let mut any = false;
    for y in 0..rh {
        for x in 0..rw {
            let a = region[(y * rw + x) * n + 3];
            if a > 0.25 {
                any = true;
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }
    if !any || min_x > max_x || min_y > max_y {
        return None;
    }
    let ink_w = max_x - min_x + 1;
    let ink_h = max_y - min_y + 1;
    let mut tight = vec![0.0f32; ink_w * ink_h];
    for y in 0..ink_h {
        for x in 0..ink_w {
            let a = region[((min_y + y) * rw + (min_x + x)) * n + 3];
            tight[y * ink_w + x] = a.clamp(0.0, 1.0);
        }
    }
    Some(features_from_tight_mask(&tight, ink_w, ink_h))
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

    // Filter families by requested script.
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
        "Ag"
    };

    // Pre-rank candidates by fast name/weight/style heuristics so we render the best subset first.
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
                let density_sim = (1.0 - (target.density - cand.density).abs() * 2.2).clamp(0.0, 1.0);
                let edge_sim = (1.0 - (target.edge_ratio - cand.edge_ratio).abs() * 2.0).clamp(0.0, 1.0);
                let aspect_ratio = (target.aspect.min(cand.aspect) / target.aspect.max(cand.aspect).max(1e-4)).clamp(0.0, 1.0);
                if has_sample {
                    let shape_sim = dice_similarity(&target.mask, &cand.mask);
                    0.65 * shape_sim + 0.15 * density_sim + 0.15 * aspect_ratio + 0.05 * edge_sim
                } else {
                    0.45 * density_sim + 0.30 * edge_sim + 0.25 * prior
                }
            } else {
                prior * 0.5
            }
        } else {
            prior * 0.6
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
    let mut s = 0.55f32;
    let is_heavy = target.density >= 0.40;
    let is_light = target.density > 0.0 && target.density <= 0.24;
    if is_heavy && (lower.contains("bold") || lower.contains("black") || lower.contains("heavy") || lower.contains("moul") || lower.contains("koulen") || lower.contains("impact")) {
        s += 0.25;
    }
    if is_light && (lower.contains("light") || lower.contains("thin") || lower.contains("siemreap") || lower.contains("battambang")) {
        s += 0.20;
    }
    if target.edge_ratio >= 0.45 && (lower.contains("serif") || lower.contains("moul") || lower.contains("times") || lower.contains("georgia") || lower.contains("hanuman")) {
        s += 0.15;
    }
    if target.edge_ratio > 0.0 && target.edge_ratio < 0.38 && (lower.contains("sans") || lower.contains("kantumruy") || lower.contains("inter") || lower.contains("arial") || lower.contains("roboto")) {
        s += 0.15;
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

fn weight_hint(density: f32) -> &'static str {
    if density <= 0.01 {
        "Unknown"
    } else if density < 0.23 {
        "Light"
    } else if density < 0.36 {
        "Regular"
    } else if density < 0.48 {
        "Bold"
    } else {
        "Black"
    }
}

fn style_hint_from_name(name: &str) -> &'static str {
    let lower = name.to_ascii_lowercase();
    if lower.contains("moul") || lower.contains("koulen") || lower.contains("bayon") {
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
        // White background with a dark centered block.
        let (w, h) = (40, 20);
        let mut dark_on_light = vec![1.0f32; w * h];
        for y in 4..16 {
            for x in 8..32 {
                dark_on_light[y * w + x] = 0.05;
            }
        }
        let f1 = binarize_and_extract(&dark_on_light, w, h);
        assert_eq!((f1.ink_w, f1.ink_h), (24, 12));
        assert!(f1.density > 0.9);

        // Dark background with a white centered block.
        let mut light_on_dark = vec![0.05f32; w * h];
        for y in 4..16 {
            for x in 8..32 {
                light_on_dark[y * w + x] = 0.95;
            }
        }
        let f2 = binarize_and_extract(&light_on_dark, w, h);
        assert_eq!((f2.ink_w, f2.ink_h), (24, 12));
        assert!(dice_similarity(&f1.mask, &f2.mask) > 0.99);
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
