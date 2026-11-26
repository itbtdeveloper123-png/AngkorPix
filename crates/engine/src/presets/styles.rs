//! Window › Styles: layer style presets. A style is a list of layer effects plus, optionally,
//! the blending options it was saved with (blend mode, fill opacity). Applying one replaces the
//! selected layers' effects (Photoshop; ⇧-click adds instead: `"add": true`).
//!
//! The built-in groups are our own designs, built from the same effect params as
//! `layer.layerStyle.*`.

use photocraft_color::{BlendMode, ColorMode, SampleType};
use photocraft_doc::{Document, Effect, Layer, Pattern, Size};
use photocraft_geom::Rect;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{Group, Named, always, bad, edit_groups, find, group_index, has_layer, req_str, str_param, unique_name};
use crate::commands::CommandSpec;
use crate::layer_style::effect_from_params;
use crate::{EngineError, Result, Session};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StylePreset {
    pub name: String,
    pub effects: Vec<Effect>,
    /// Blending options saved with the style ("Include Layer Blending Options").
    #[serde(default)]
    pub blend: Option<BlendMode>,
    #[serde(default)]
    pub fill_opacity: Option<f32>,
    /// Layer opacity saved with the blending options (0..1).
    #[serde(default)]
    pub opacity: Option<f32>,
}

impl Named for StylePreset {
    fn name(&self) -> &str {
        &self.name
    }
    fn set_name(&mut self, n: String) {
        self.name = n;
    }
}

impl StylePreset {
    /// From `[[kind, params], …]` in `layer.layerStyle.<kind>` form.
    fn from_spec(name: &str, fx: Value, fill: Option<f32>) -> Self {
        let effects = fx
            .as_array()
            .map(|a| a.iter().filter_map(|e| effect_from_params(e.get(0)?.as_str()?, e.get(1).unwrap_or(&Value::Null))).collect())
            .unwrap_or_default();
        StylePreset { name: name.into(), effects, blend: None, fill_opacity: fill, opacity: None }
    }

    pub fn to_json(&self) -> Value {
        json!({
            "name": self.name,
            "effects": self.effects.iter().map(|e| e.label()).collect::<Vec<_>>(),
            "blend": self.blend.map(|b| b.label()),
            "fillOpacity": self.fill_opacity.map(|f| (f * 100.0).round()),
            "opacity": self.opacity.map(|f| (f * 100.0).round()),
        })
    }
}

/// Built-in style groups (our own designs).
pub fn builtin() -> Vec<Group<StylePreset>> {
    let s = StylePreset::from_spec;
    vec![
        Group::new(
            "Khmer Typography Styles",
            vec![
                s(
                    "Khmer Royal Moul Gold",
                    json!([
                        ["gradientOverlay", {"from": "#683d00", "to": "#ffd700", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "technique": "chiselHard", "size": 8, "depth": 480, "altitude": 60, "soften": 1}],
                        ["innerShadow", {"distance": 4, "size": 4, "color": "#381c00", "opacity": 75}],
                        ["stroke", {"size": 2, "color": "#784400", "position": "outside"}],
                        ["dropShadow", {"distance": 9, "size": 12, "opacity": 70, "angle": 120}]
                    ]),
                    None,
                ),
                s(
                    "Khmer Ancient Temple Stone",
                    json!([
                        ["gradientOverlay", {"from": "#1e2024", "to": "#5a6069", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "technique": "chiselHard", "size": 6, "depth": 350, "altitude": 55}],
                        ["innerShadow", {"distance": 3, "size": 3, "color": "#0d0e10", "opacity": 85}],
                        ["stroke", {"size": 1.5, "color": "#15171a", "position": "outside"}],
                        ["dropShadow", {"distance": 5, "size": 4, "opacity": 85, "angle": 120}]
                    ]),
                    None,
                ),
                s(
                    "Khmer Elegant Neon Glow",
                    json!([
                        ["gradientOverlay", {"from": "#0080ff", "to": "#ff0099", "angle": 45}],
                        ["innerGlow", {"color": "#00ffff", "opacity": 85, "size": 5}],
                        ["outerGlow", {"color": "#ff00aa", "opacity": 90, "size": 20}],
                        ["stroke", {"size": 1.5, "color": "#ffffff", "position": "outside"}],
                        ["dropShadow", {"distance": 6, "size": 14, "opacity": 65, "angle": 90}]
                    ]),
                    None,
                ),
                s(
                    "Khmer Modern Chrome",
                    json!([
                        ["gradientOverlay", {"from": "#1e293b", "to": "#ffffff", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "technique": "chiselHard", "size": 7, "depth": 450, "altitude": 65, "soften": 1}],
                        ["satin", {"color": "#cbd5e1", "opacity": 50, "size": 10, "distance": 6}],
                        ["stroke", {"size": 1.5, "color": "#334155", "position": "outside"}],
                        ["dropShadow", {"distance": 8, "size": 8, "opacity": 65, "angle": 120}]
                    ]),
                    None,
                ),
                s(
                    "Khmer Carved Teak Wood",
                    json!([
                        ["gradientOverlay", {"from": "#3a1700", "to": "#a85d20", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "technique": "chiselHard", "size": 6, "depth": 320, "altitude": 50, "soften": 1}],
                        ["innerShadow", {"distance": 3, "size": 5, "color": "#200a00", "opacity": 75}],
                        ["stroke", {"size": 2, "color": "#2b1202", "position": "outside"}],
                        ["dropShadow", {"distance": 7, "size": 8, "opacity": 70, "angle": 120}]
                    ]),
                    None,
                ),
                s(
                    "Khmer Red Ruby Gem",
                    json!([
                        ["gradientOverlay", {"from": "#50000a", "to": "#ff1a40", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "size": 8, "depth": 380, "altitude": 60, "soften": 1}],
                        ["innerGlow", {"color": "#ff99aa", "opacity": 65, "size": 8}],
                        ["stroke", {"size": 2, "color": "#380007", "position": "outside"}],
                        ["dropShadow", {"distance": 8, "size": 10, "opacity": 70, "angle": 120}]
                    ]),
                    None,
                ),
                s(
                    "Khmer Heritage Tricolor",
                    json!([
                        ["gradientOverlay", {"from": "#032ea1", "to": "#e00025", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "technique": "chiselHard", "size": 6, "depth": 350, "altitude": 55, "soften": 1}],
                        ["stroke", {"size": 2, "color": "#ffd700", "position": "outside"}],
                        ["dropShadow", {"distance": 8, "size": 8, "opacity": 65, "angle": 120}]
                    ]),
                    None,
                ),
                s(
                    "Khmer Frozen Crystal",
                    json!([
                        ["gradientOverlay", {"from": "#004060", "to": "#d9f2ff", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "technique": "chiselHard", "size": 8, "depth": 400, "altitude": 65, "soften": 1}],
                        ["innerGlow", {"color": "#80dfff", "opacity": 75, "size": 8}],
                        ["stroke", {"size": 1.5, "color": "#b3ecff", "position": "outside"}],
                        ["dropShadow", {"distance": 8, "size": 12, "opacity": 65, "angle": 120}]
                    ]),
                    None,
                ),
                s(
                    "Khmer Cyber Acid Neon",
                    json!([
                        ["gradientOverlay", {"from": "#003300", "to": "#39ff14", "angle": 90}],
                        ["innerGlow", {"color": "#70ff50", "opacity": 85, "size": 6}],
                        ["outerGlow", {"color": "#39ff14", "opacity": 95, "size": 22}],
                        ["stroke", {"size": 1.5, "color": "#051505", "position": "outside"}],
                        ["dropShadow", {"distance": 6, "size": 10, "opacity": 75, "angle": 90}]
                    ]),
                    None,
                ),
                s(
                    "Khmer Antique Bronze & Gold",
                    json!([
                        ["gradientOverlay", {"from": "#322108", "to": "#c8963e", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "technique": "chiselHard", "size": 7, "depth": 360, "altitude": 50, "soften": 1}],
                        ["innerShadow", {"distance": 3, "size": 4, "color": "#1d1203", "opacity": 70}],
                        ["stroke", {"size": 2, "color": "#261805", "position": "outside"}],
                        ["dropShadow", {"distance": 7, "size": 8, "opacity": 70, "angle": 120}]
                    ]),
                    None,
                ),
                s(
                    "Khmer 3D Carved Wood & Copper (ក្បាច់ឈើឆ្លាក់ទង់ដែង)",
                    json!([
                        ["gradientOverlay", {"from": "#4a1c06", "to": "#d86b28", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "technique": "chiselHard", "size": 9, "depth": 420, "altitude": 55, "soften": 1}],
                        ["innerShadow", {"distance": 4, "size": 5, "color": "#230b02", "opacity": 80}],
                        ["stroke", {"size": 2, "color": "#381203", "position": "outside"}],
                        ["dropShadow", {"distance": 8, "size": 10, "opacity": 75, "angle": 120}]
                    ]),
                    None,
                ),
            ],
        ),
        Group::new(
            "English Typography Styles",
            vec![
                s(
                    "Royal 24K Luxury Gold",
                    json!([
                        ["gradientOverlay", {"from": "#8a5700", "to": "#ffeaa7", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "technique": "chiselHard", "size": 8, "depth": 500, "altitude": 65, "soften": 1}],
                        ["innerShadow", {"distance": 4, "size": 4, "color": "#4a2800", "opacity": 75}],
                        ["stroke", {"size": 2, "color": "#946305", "position": "outside"}],
                        ["dropShadow", {"distance": 10, "size": 12, "opacity": 70, "angle": 120}]
                    ]),
                    None,
                ),
                s(
                    "Cyberpunk 2077 Neon",
                    json!([
                        ["gradientOverlay", {"from": "#ff007f", "to": "#00f0ff", "angle": 45}],
                        ["innerGlow", {"color": "#ffffff", "opacity": 90, "size": 4}],
                        ["outerGlow", {"color": "#ff007f", "opacity": 95, "size": 24}],
                        ["stroke", {"size": 1.5, "color": "#050811", "position": "outside"}],
                        ["dropShadow", {"distance": 6, "size": 14, "opacity": 75, "angle": 90}]
                    ]),
                    None,
                ),
                s(
                    "Futuristic Chrome Mirror",
                    json!([
                        ["gradientOverlay", {"from": "#0f172a", "to": "#f1f5f9", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "technique": "chiselHard", "size": 8, "depth": 480, "altitude": 65, "soften": 1}],
                        ["satin", {"color": "#94a3b8", "opacity": 60, "size": 12, "distance": 8}],
                        ["stroke", {"size": 1.5, "color": "#1e293b", "position": "outside"}],
                        ["dropShadow", {"distance": 8, "size": 8, "opacity": 65, "angle": 120}]
                    ]),
                    None,
                ),
                s(
                    "Gothic Blackletter Dark",
                    json!([
                        ["gradientOverlay", {"from": "#110305", "to": "#4a0e17", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "technique": "chiselHard", "size": 7, "depth": 400, "altitude": 55, "soften": 1}],
                        ["innerShadow", {"distance": 3, "size": 4, "color": "#000000", "opacity": 85}],
                        ["stroke", {"size": 2, "color": "#d4af37", "position": "outside"}],
                        ["dropShadow", {"distance": 8, "size": 8, "opacity": 80, "angle": 120}]
                    ]),
                    None,
                ),
                s(
                    "80s Retro Synthwave",
                    json!([
                        ["gradientOverlay", {"from": "#4c0070", "to": "#ff6b08", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "size": 6, "depth": 250, "altitude": 60}],
                        ["innerGlow", {"color": "#ffc2ea", "opacity": 65, "size": 6}],
                        ["stroke", {"size": 2, "color": "#00e5ff", "position": "outside"}],
                        ["dropShadow", {"distance": 9, "size": 8, "opacity": 80, "angle": 135}]
                    ]),
                    None,
                ),
                s(
                    "3D Comic Pop-Art",
                    json!([
                        ["gradientOverlay", {"from": "#eab308", "to": "#facc15", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "technique": "chiselHard", "size": 5, "depth": 250, "altitude": 60}],
                        ["stroke", {"size": 3, "color": "#000000", "position": "outside"}],
                        ["dropShadow", {"distance": 8, "size": 0, "opacity": 90, "angle": 135}]
                    ]),
                    None,
                ),
                s(
                    "Frosted Crystal Glass",
                    json!([
                        ["gradientOverlay", {"from": "#ffffff", "to": "#e0f2fe", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "size": 8, "depth": 180, "altitude": 70, "soften": 2}],
                        ["innerGlow", {"color": "#ffffff", "opacity": 90, "size": 10}],
                        ["stroke", {"size": 1.5, "color": "#ffffff", "position": "inside"}],
                        ["dropShadow", {"distance": 10, "size": 16, "opacity": 35, "angle": 120}]
                    ]),
                    None,
                ),
                s(
                    "Fire Blaze Inferno",
                    json!([
                        ["gradientOverlay", {"from": "#7f1d1d", "to": "#f97316", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "size": 7, "depth": 350, "altitude": 60, "soften": 1}],
                        ["innerGlow", {"color": "#fef08a", "opacity": 85, "size": 6}],
                        ["outerGlow", {"color": "#ea580c", "opacity": 80, "size": 18}],
                        ["stroke", {"size": 1.5, "color": "#450a0a", "position": "outside"}],
                        ["dropShadow", {"distance": 8, "size": 10, "opacity": 70, "angle": 120}]
                    ]),
                    None,
                ),
                s(
                    "Deep Amethyst Crystal",
                    json!([
                        ["gradientOverlay", {"from": "#2e1065", "to": "#a855f7", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "technique": "chiselHard", "size": 8, "depth": 420, "altitude": 65, "soften": 1}],
                        ["innerGlow", {"color": "#e9d5ff", "opacity": 75, "size": 6}],
                        ["stroke", {"size": 2, "color": "#3b0764", "position": "outside"}],
                        ["dropShadow", {"distance": 8, "size": 10, "opacity": 70, "angle": 120}]
                    ]),
                    None,
                ),
                s(
                    "Stealth Black Titanium",
                    json!([
                        ["gradientOverlay", {"from": "#0f172a", "to": "#334155", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "technique": "chiselHard", "size": 6, "depth": 400, "altitude": 60, "soften": 1}],
                        ["innerShadow", {"distance": 3, "size": 4, "color": "#000000", "opacity": 80}],
                        ["stroke", {"size": 1.5, "color": "#64748b", "position": "outside"}],
                        ["dropShadow", {"distance": 7, "size": 8, "opacity": 75, "angle": 120}]
                    ]),
                    None,
                ),
            ],
        ),
        Group::new(
            "Basics",
            vec![
                s("Default Style (None)", json!([]), None),
                s("Drop Shadow", json!([["dropShadow", {"distance": 6, "size": 8, "opacity": 60}]]), None),
                s("Soft Shadow", json!([["dropShadow", {"distance": 2, "size": 16, "opacity": 45}]]), None),
                s("Black Stroke", json!([["stroke", {"size": 3, "color": "#000000", "position": "outside"}]]), None),
                s("White Stroke", json!([["stroke", {"size": 3, "color": "#ffffff", "position": "outside"}]]), None),
                s("Inner Shadow", json!([["innerShadow", {"distance": 4, "size": 6, "opacity": 55}]]), None),
                s("Outer Glow", json!([["outerGlow", {"size": 14, "color": "#ffe9a8", "opacity": 80}]]), None),
                s("Emboss", json!([["bevelEmboss", {"style": "emboss", "size": 4, "depth": 120}]]), None),
            ],
        ),
        Group::new(
            "3D Text Effects",
            vec![
                s(
                    "3D Luxury Gold",
                    json!([
                        ["gradientOverlay", {"from": "#7a4e08", "to": "#ffe58f", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "technique": "chiselHard", "size": 8, "depth": 350}],
                        ["innerShadow", {"distance": 3, "size": 4, "color": "#4a2c00", "opacity": 65}],
                        ["stroke", {"size": 2, "color": "#523302", "position": "outside"}],
                        ["dropShadow", {"distance": 8, "size": 10, "opacity": 65, "angle": 120}]
                    ]),
                    None,
                ),
                s(
                    "3D Metallic Chrome",
                    json!([
                        ["gradientOverlay", {"from": "#2c343b", "to": "#ffffff", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "technique": "chiselHard", "size": 7, "depth": 400, "soften": 1}],
                        ["satin", {"color": "#cbd5e1", "opacity": 45, "size": 12, "distance": 8}],
                        ["stroke", {"size": 1, "color": "#334155", "position": "outside"}],
                        ["dropShadow", {"distance": 7, "size": 8, "opacity": 55, "angle": 120}]
                    ]),
                    None,
                ),
                s(
                    "3D Comic Pop",
                    json!([
                        ["colorOverlay", {"color": "#ffcc00"}],
                        ["stroke", {"size": 4, "color": "#111111", "position": "outside"}],
                        ["innerGlow", {"color": "#ffffff", "size": 4, "opacity": 60, "blend": "screen"}],
                        ["dropShadow", {"distance": 10, "size": 0, "opacity": 100, "color": "#111111", "angle": 135}]
                    ]),
                    None,
                ),
                s(
                    "3D Retro Synthwave",
                    json!([
                        ["gradientOverlay", {"from": "#ff007f", "to": "#00ffff", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "size": 5, "depth": 220}],
                        ["stroke", {"size": 2, "color": "#20003b", "position": "outside"}],
                        ["outerGlow", {"color": "#ff00a0", "size": 18, "opacity": 80}],
                        ["dropShadow", {"distance": 8, "size": 8, "color": "#00e5ff", "opacity": 75, "angle": 135}]
                    ]),
                    None,
                ),
                s(
                    "3D Cinema Epic",
                    json!([
                        ["gradientOverlay", {"from": "#3a3a3c", "to": "#d1d5db", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "technique": "chiselHard", "size": 10, "depth": 300}],
                        ["innerShadow", {"distance": 2, "size": 3, "opacity": 70, "color": "#000000"}],
                        ["stroke", {"size": 2, "color": "#1f2937", "position": "outside"}],
                        ["dropShadow", {"distance": 12, "size": 14, "opacity": 75, "angle": 120}]
                    ]),
                    None,
                ),
                s(
                    "3D Glossy Candy",
                    json!([
                        ["gradientOverlay", {"from": "#f43f5e", "to": "#fb923c", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "size": 12, "depth": 200, "soften": 2}],
                        ["innerGlow", {"color": "#ffffff", "size": 8, "opacity": 60, "blend": "screen"}],
                        ["dropShadow", {"distance": 7, "size": 10, "opacity": 45, "color": "#881337", "angle": 120}]
                    ]),
                    None,
                ),
                s(
                    "3D Cyberpunk Neon",
                    json!([
                        ["colorOverlay", {"color": "#0a0d14"}],
                        ["innerGlow", {"color": "#00ffcc", "size": 8, "opacity": 90, "blend": "screen"}],
                        ["stroke", {"size": 3, "color": "#00ffcc", "position": "outside"}],
                        ["outerGlow", {"color": "#00ffcc", "size": 24, "opacity": 85}],
                        ["dropShadow", {"distance": 9, "size": 12, "color": "#ff007f", "opacity": 80, "angle": 120}]
                    ]),
                    None,
                ),
                s(
                    "3D Rose Gold",
                    json!([
                        ["gradientOverlay", {"from": "#9f515e", "to": "#fed7aa", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "size": 6, "depth": 240}],
                        ["innerShadow", {"distance": 3, "size": 4, "color": "#501d24", "opacity": 50}],
                        ["stroke", {"size": 1, "color": "#712b38", "position": "outside"}],
                        ["dropShadow", {"distance": 6, "size": 8, "opacity": 50, "angle": 120}]
                    ]),
                    None,
                ),
                s(
                    "3D Emerald Gem",
                    json!([
                        ["gradientOverlay", {"from": "#064e3b", "to": "#34d399", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "technique": "chiselHard", "size": 8, "depth": 260}],
                        ["innerGlow", {"color": "#a7f3d0", "size": 6, "opacity": 75, "blend": "screen"}],
                        ["stroke", {"size": 1, "color": "#022c22", "position": "outside"}],
                        ["dropShadow", {"distance": 6, "size": 8, "opacity": 55, "color": "#022c22", "angle": 120}]
                    ]),
                    None,
                ),
                s(
                    "3D Fiery Lava",
                    json!([
                        ["gradientOverlay", {"from": "#7f1d1d", "to": "#facc15", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "technique": "chiselHard", "size": 8, "depth": 300}],
                        ["innerGlow", {"color": "#fef08a", "size": 6, "opacity": 85, "blend": "screen"}],
                        ["outerGlow", {"color": "#ea580c", "size": 20, "opacity": 75}],
                        ["dropShadow", {"distance": 8, "size": 10, "color": "#450a0a", "opacity": 70, "angle": 120}]
                    ]),
                    None,
                ),
                s(
                    "3D Deep Extrusion",
                    json!([
                        ["colorOverlay", {"color": "#2563eb"}],
                        ["bevelEmboss", {"style": "inner", "size": 4, "depth": 160}],
                        ["innerShadow", {"distance": 2, "size": 3, "color": "#ffffff", "opacity": 40, "blend": "screen", "angle": 90}],
                        ["dropShadow", {"distance": 14, "size": 0, "opacity": 90, "color": "#1e3a8a", "angle": 135}]
                    ]),
                    None,
                ),
                s(
                    "3D Glass Crystal",
                    json!([
                        ["gradientOverlay", {"from": "#93c5fd", "to": "#ffffff", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "size": 10, "depth": 200, "soften": 3}],
                        ["innerGlow", {"color": "#ffffff", "size": 8, "opacity": 80, "blend": "screen"}],
                        ["stroke", {"size": 1, "color": "#ffffff", "opacity": 70, "position": "inside"}],
                        ["dropShadow", {"distance": 5, "size": 8, "opacity": 35, "angle": 120}]
                    ]),
                    Some(0.4),
                ),
                s(
                    "3D Royal Ruby Gem",
                    json!([
                        ["gradientOverlay", {"from": "#5c0612", "to": "#ff3366", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "technique": "chiselHard", "size": 9, "depth": 320}],
                        ["innerGlow", {"color": "#ff99bb", "size": 6, "opacity": 70, "blend": "screen"}],
                        ["stroke", {"size": 1, "color": "#38020a", "position": "outside"}],
                        ["dropShadow", {"distance": 8, "size": 10, "color": "#4a000c", "opacity": 75, "angle": 120}]
                    ]),
                    None,
                ),
                s(
                    "3D Frozen Ice Frost",
                    json!([
                        ["gradientOverlay", {"from": "#0e7490", "to": "#e0f2fe", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "technique": "chiselHard", "size": 8, "depth": 280, "soften": 1}],
                        ["innerGlow", {"color": "#ffffff", "size": 8, "opacity": 85, "blend": "screen"}],
                        ["stroke", {"size": 2, "color": "#bae6fd", "position": "outside"}],
                        ["dropShadow", {"distance": 7, "size": 10, "color": "#083344", "opacity": 60, "angle": 120}]
                    ]),
                    None,
                ),
                s(
                    "3D Pure 24K Gold Bar",
                    json!([
                        ["gradientOverlay", {"from": "#92400e", "to": "#fef08a", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "technique": "chiselHard", "size": 12, "depth": 450}],
                        ["satin", {"color": "#b45309", "opacity": 50, "size": 14, "distance": 10}],
                        ["stroke", {"size": 2, "color": "#78350f", "position": "outside"}],
                        ["dropShadow", {"distance": 9, "size": 12, "color": "#451a03", "opacity": 70, "angle": 120}]
                    ]),
                    None,
                ),
                s(
                    "3D Holographic Foil",
                    json!([
                        ["gradientOverlay", {"from": "#c084fc", "to": "#38bdf8", "angle": 45}],
                        ["bevelEmboss", {"style": "inner", "size": 7, "depth": 220}],
                        ["innerGlow", {"color": "#f472b6", "size": 8, "opacity": 75, "blend": "screen"}],
                        ["stroke", {"size": 1, "color": "#e0e7ff", "position": "outside"}],
                        ["dropShadow", {"distance": 6, "size": 9, "color": "#4338ca", "opacity": 50, "angle": 120}]
                    ]),
                    None,
                ),
                s(
                    "3D Sci-Fi Matrix Tech",
                    json!([
                        ["colorOverlay", {"color": "#022c22"}],
                        ["bevelEmboss", {"style": "inner", "technique": "chiselHard", "size": 6, "depth": 240}],
                        ["innerGlow", {"color": "#22c55e", "size": 6, "opacity": 90, "blend": "screen"}],
                        ["stroke", {"size": 2, "color": "#15803d", "position": "outside"}],
                        ["outerGlow", {"color": "#4ade80", "size": 16, "opacity": 85}],
                        ["dropShadow", {"distance": 8, "size": 6, "color": "#052e16", "opacity": 80, "angle": 135}]
                    ]),
                    None,
                ),
                s(
                    "3D Sunset Miami Beach",
                    json!([
                        ["gradientOverlay", {"from": "#831843", "to": "#f59e0b", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "size": 7, "depth": 240}],
                        ["innerGlow", {"color": "#fde047", "size": 6, "opacity": 70, "blend": "screen"}],
                        ["stroke", {"size": 2, "color": "#500724", "position": "outside"}],
                        ["dropShadow", {"distance": 9, "size": 8, "color": "#701a75", "opacity": 70, "angle": 135}]
                    ]),
                    None,
                ),
                s(
                    "3D Liquid Mercury Metal",
                    json!([
                        ["gradientOverlay", {"from": "#1e293b", "to": "#f8fafc", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "size": 14, "depth": 350, "soften": 3}],
                        ["satin", {"color": "#64748b", "opacity": 60, "size": 16, "distance": 12}],
                        ["innerShadow", {"distance": 4, "size": 4, "color": "#0f172a", "opacity": 65}],
                        ["dropShadow", {"distance": 8, "size": 10, "opacity": 60, "angle": 120}]
                    ]),
                    None,
                ),
                s(
                    "3D Toxic Slime",
                    json!([
                        ["gradientOverlay", {"from": "#15803d", "to": "#a3e635", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "size": 10, "depth": 220, "soften": 2}],
                        ["innerGlow", {"color": "#ecfccb", "size": 7, "opacity": 80, "blend": "screen"}],
                        ["stroke", {"size": 2, "color": "#14532d", "position": "outside"}],
                        ["dropShadow", {"distance": 8, "size": 8, "color": "#052e16", "opacity": 65, "angle": 120}]
                    ]),
                    None,
                ),
                s(
                    "3D Royal Amethyst",
                    json!([
                        ["gradientOverlay", {"from": "#3b0764", "to": "#c084fc", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "technique": "chiselHard", "size": 8, "depth": 300}],
                        ["innerGlow", {"color": "#e9d5ff", "size": 6, "opacity": 70, "blend": "screen"}],
                        ["stroke", {"size": 1, "color": "#2e1065", "position": "outside"}],
                        ["dropShadow", {"distance": 7, "size": 10, "color": "#1e1b4b", "opacity": 70, "angle": 120}]
                    ]),
                    None,
                ),
                s(
                    "3D Titanium Stealth",
                    json!([
                        ["colorOverlay", {"color": "#18181b"}],
                        ["bevelEmboss", {"style": "inner", "technique": "chiselHard", "size": 6, "depth": 220}],
                        ["stroke", {"size": 1, "color": "#3f3f46", "position": "outside"}],
                        ["innerShadow", {"distance": 2, "size": 2, "color": "#71717a", "opacity": 50, "blend": "screen", "angle": 90}],
                        ["dropShadow", {"distance": 10, "size": 12, "color": "#09090b", "opacity": 85, "angle": 120}]
                    ]),
                    None,
                ),
                s(
                    "3D Bubble Gum Pop",
                    json!([
                        ["gradientOverlay", {"from": "#ec4899", "to": "#fbcfe8", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "size": 12, "depth": 180, "soften": 3}],
                        ["innerGlow", {"color": "#ffffff", "size": 8, "opacity": 75, "blend": "screen"}],
                        ["stroke", {"size": 3, "color": "#be185d", "position": "outside"}],
                        ["dropShadow", {"distance": 8, "size": 8, "color": "#831843", "opacity": 60, "angle": 135}]
                    ]),
                    None,
                ),
                s(
                    "3D Vintage Carved Wood",
                    json!([
                        ["gradientOverlay", {"from": "#451a03", "to": "#9a3412", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "technique": "chiselHard", "size": 7, "depth": 280}],
                        ["innerShadow", {"distance": 3, "size": 4, "color": "#1c0a00", "opacity": 80}],
                        ["stroke", {"size": 2, "color": "#270e02", "position": "outside"}],
                        ["dropShadow", {"distance": 8, "size": 8, "color": "#1c0a00", "opacity": 60, "angle": 120}]
                    ]),
                    None,
                ),
            ],
        ),
        Group::new(
            "Glow & Neon",
            vec![
                s(
                    "Neon Cyber Cyan",
                    json!([
                        ["colorOverlay", {"color": "#e0f2fe"}],
                        ["innerGlow", {"color": "#06b6d4", "size": 6, "opacity": 90, "blend": "normal"}],
                        ["outerGlow", {"color": "#00e5ff", "size": 24, "opacity": 95}],
                        ["dropShadow", {"distance": 4, "size": 14, "color": "#0891b2", "opacity": 80}]
                    ]),
                    None,
                ),
                s(
                    "Neon Electric Pink",
                    json!([
                        ["colorOverlay", {"color": "#fdf2f8"}],
                        ["innerGlow", {"color": "#ec4899", "size": 6, "opacity": 90, "blend": "normal"}],
                        ["outerGlow", {"color": "#ff007f", "size": 24, "opacity": 95}],
                        ["dropShadow", {"distance": 4, "size": 14, "color": "#be185d", "opacity": 80}]
                    ]),
                    None,
                ),
                s(
                    "Neon Acid Lime",
                    json!([
                        ["colorOverlay", {"color": "#f7fee7"}],
                        ["innerGlow", {"color": "#84cc16", "size": 6, "opacity": 90, "blend": "normal"}],
                        ["outerGlow", {"color": "#65a30d", "size": 22, "opacity": 95}],
                        ["dropShadow", {"distance": 4, "size": 14, "color": "#3f6212", "opacity": 80}]
                    ]),
                    None,
                ),
                s(
                    "Neon Sunset Orange",
                    json!([
                        ["colorOverlay", {"color": "#fff7ed"}],
                        ["innerGlow", {"color": "#f97316", "size": 6, "opacity": 90, "blend": "normal"}],
                        ["outerGlow", {"color": "#ea580c", "size": 24, "opacity": 95}],
                        ["dropShadow", {"distance": 4, "size": 14, "color": "#9a3412", "opacity": 80}]
                    ]),
                    None,
                ),
                s(
                    "Neon Deep Purple",
                    json!([
                        ["colorOverlay", {"color": "#faf5ff"}],
                        ["innerGlow", {"color": "#a855f7", "size": 6, "opacity": 90, "blend": "normal"}],
                        ["outerGlow", {"color": "#9333ea", "size": 24, "opacity": 95}],
                        ["dropShadow", {"distance": 4, "size": 14, "color": "#6b21a8", "opacity": 80}]
                    ]),
                    None,
                ),
            ],
        ),
        Group::new(
            "Glass & Acrylic",
            vec![
                s(
                    "Frosted Glassmorphism",
                    json!([
                        ["gradientOverlay", {"from": "#ffffff", "to": "#ffffff", "angle": 90}],
                        ["stroke", {"size": 1, "color": "#ffffff", "opacity": 60, "position": "inside"}],
                        ["bevelEmboss", {"style": "inner", "size": 8, "depth": 100, "soften": 3}],
                        ["innerGlow", {"color": "#ffffff", "size": 6, "opacity": 50, "blend": "screen"}],
                        ["dropShadow", {"distance": 8, "size": 16, "opacity": 25, "color": "#000000"}]
                    ]),
                    Some(0.15),
                ),
                s(
                    "Clear Bubble Glass",
                    json!([
                        ["gradientOverlay", {"from": "#dbeafe", "to": "#ffffff", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "size": 12, "depth": 220, "soften": 4}],
                        ["innerGlow", {"color": "#ffffff", "size": 8, "opacity": 80, "blend": "screen"}],
                        ["stroke", {"size": 1, "color": "#ffffff", "opacity": 80, "position": "inside"}],
                        ["dropShadow", {"distance": 6, "size": 10, "opacity": 35}]
                    ]),
                    Some(0.3),
                ),
                s(
                    "Smoked Dark Glass",
                    json!([
                        ["colorOverlay", {"color": "#09090b"}],
                        ["stroke", {"size": 1, "color": "#71717a", "opacity": 50, "position": "inside"}],
                        ["bevelEmboss", {"style": "inner", "size": 6, "depth": 140}],
                        ["innerGlow", {"color": "#ffffff", "size": 4, "opacity": 40, "blend": "screen"}],
                        ["dropShadow", {"distance": 6, "size": 12, "opacity": 40}]
                    ]),
                    Some(0.5),
                ),
                s(
                    "Aqua Water Droplet",
                    json!([
                        ["gradientOverlay", {"from": "#38bdf8", "to": "#e0f2fe", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "size": 10, "depth": 250, "soften": 3}],
                        ["innerGlow", {"color": "#ffffff", "size": 7, "opacity": 80, "blend": "screen"}],
                        ["stroke", {"size": 1, "color": "#bae6fd", "opacity": 75, "position": "inside"}],
                        ["dropShadow", {"distance": 5, "size": 8, "opacity": 40, "color": "#0369a1"}]
                    ]),
                    Some(0.4),
                ),
            ],
        ),
        Group::new(
            "Metals & Foil",
            vec![
                s(
                    "Polished Silver",
                    json!([
                        ["gradientOverlay", {"from": "#475569", "to": "#f1f5f9", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "technique": "chiselHard", "size": 6, "depth": 300}],
                        ["satin", {"color": "#94a3b8", "opacity": 50, "size": 10, "distance": 8}],
                        ["stroke", {"size": 1, "color": "#334155", "position": "outside"}],
                        ["dropShadow", {"distance": 5, "size": 7, "opacity": 50}]
                    ]),
                    None,
                ),
                s(
                    "Antique Bronze",
                    json!([
                        ["gradientOverlay", {"from": "#451a03", "to": "#d97706", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "technique": "chiselHard", "size": 7, "depth": 280}],
                        ["innerShadow", {"distance": 2, "size": 3, "color": "#291003", "opacity": 60}],
                        ["stroke", {"size": 2, "color": "#291003", "position": "outside"}],
                        ["dropShadow", {"distance": 6, "size": 8, "opacity": 60}]
                    ]),
                    None,
                ),
                s(
                    "Brushed Copper",
                    json!([
                        ["gradientOverlay", {"from": "#7c2d12", "to": "#fb923c", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "size": 6, "depth": 240}],
                        ["satin", {"color": "#c2410c", "opacity": 40, "size": 12, "distance": 8}],
                        ["stroke", {"size": 1, "color": "#431407", "position": "outside"}],
                        ["dropShadow", {"distance": 6, "size": 8, "opacity": 55}]
                    ]),
                    None,
                ),
                s(
                    "Dark Gunmetal",
                    json!([
                        ["gradientOverlay", {"from": "#111827", "to": "#4b5563", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "technique": "chiselHard", "size": 6, "depth": 260}],
                        ["stroke", {"size": 1, "color": "#1f2937", "position": "outside"}],
                        ["dropShadow", {"distance": 7, "size": 8, "opacity": 65}]
                    ]),
                    None,
                ),
                s(
                    "Platinum Mirror",
                    json!([
                        ["gradientOverlay", {"from": "#64748b", "to": "#ffffff", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "technique": "chiselHard", "size": 8, "depth": 380, "soften": 1}],
                        ["satin", {"color": "#cbd5e1", "opacity": 45, "size": 12, "distance": 8}],
                        ["stroke", {"size": 1, "color": "#475569", "position": "outside"}],
                        ["dropShadow", {"distance": 6, "size": 8, "opacity": 50}]
                    ]),
                    None,
                ),
            ],
        ),
        Group::new(
            "Vintage & Retro",
            vec![
                s(
                    "Vintage 70s Groovy",
                    json!([
                        ["gradientOverlay", {"from": "#7c2d12", "to": "#f59e0b", "angle": 90}],
                        ["stroke", {"size": 4, "color": "#451a03", "position": "outside"}],
                        ["innerShadow", {"distance": 2, "size": 2, "color": "#fef08a", "opacity": 40, "blend": "screen", "angle": 90}],
                        ["dropShadow", {"distance": 10, "size": 0, "opacity": 100, "color": "#451a03", "angle": 135}]
                    ]),
                    None,
                ),
                s(
                    "80s Arcade Synth",
                    json!([
                        ["colorOverlay", {"color": "#f43f5e"}],
                        ["stroke", {"size": 3, "color": "#06b6d4", "position": "outside"}],
                        ["outerGlow", {"color": "#ec4899", "size": 14, "opacity": 80}],
                        ["dropShadow", {"distance": 8, "size": 0, "opacity": 100, "color": "#0f172a", "angle": 135}]
                    ]),
                    None,
                ),
                s(
                    "Vintage Stamp Press",
                    json!([
                        ["colorOverlay", {"color": "#475569"}],
                        ["innerShadow", {"distance": 3, "size": 3, "opacity": 75, "color": "#0f172a"}],
                        ["dropShadow", {"distance": 1, "size": 0, "color": "#ffffff", "opacity": 60, "blend": "screen", "angle": 90}]
                    ]),
                    None,
                ),
                s(
                    "Golden Age Hollywood",
                    json!([
                        ["gradientOverlay", {"from": "#78350f", "to": "#fef08a", "angle": 90}],
                        ["bevelEmboss", {"style": "inner", "size": 8, "depth": 260}],
                        ["stroke", {"size": 2, "color": "#451a03", "position": "outside"}],
                        ["dropShadow", {"distance": 8, "size": 10, "opacity": 70, "angle": 120}]
                    ]),
                    None,
                ),
            ],
        ),
        Group::new(
            "Text Effects",
            vec![
                s(
                    "Neon Blue",
                    json!([["colorOverlay", {"color": "#d8f4ff"}], ["innerGlow", {"color": "#3fb6ff", "size": 6, "opacity": 90, "blend": "normal"}], ["outerGlow", {"color": "#1e90ff", "size": 22, "opacity": 90}]]),
                    None,
                ),
                s(
                    "Neon Pink",
                    json!([["colorOverlay", {"color": "#ffe1f3"}], ["innerGlow", {"color": "#ff4fb4", "size": 6, "opacity": 90, "blend": "normal"}], ["outerGlow", {"color": "#ff2d95", "size": 22, "opacity": 90}]]),
                    None,
                ),
                s(
                    "Chrome",
                    json!([["gradientOverlay", {"from": "#3a3f47", "to": "#f4f6f8", "angle": 90}], ["bevelEmboss", {"style": "inner", "size": 6, "depth": 250, "soften": 1}], ["stroke", {"size": 1, "color": "#2a2d33", "position": "outside"}]]),
                    None,
                ),
                s(
                    "Gold",
                    json!([["gradientOverlay", {"from": "#8a5a12", "to": "#ffe08a", "angle": 90}], ["bevelEmboss", {"style": "inner", "size": 5, "depth": 180}], ["dropShadow", {"distance": 3, "size": 5, "opacity": 50}]]),
                    None,
                ),
                s(
                    "Comic Outline",
                    json!([["colorOverlay", {"color": "#ffd23f"}], ["stroke", {"size": 4, "color": "#111111", "position": "outside"}], ["dropShadow", {"distance": 6, "size": 0, "opacity": 100, "angle": 135}]]),
                    None,
                ),
                s(
                    "Letterpress",
                    json!([["colorOverlay", {"color": "#5b6168"}], ["innerShadow", {"distance": 2, "size": 2, "opacity": 70}], ["dropShadow", {"distance": 1, "size": 0, "color": "#ffffff", "opacity": 60, "blend": "screen", "angle": 90}]]),
                    None,
                ),
                s("Hollow", json!([["stroke", {"size": 2, "color": "#222222", "position": "inside"}]]), Some(0.0)),
            ],
        ),
        Group::new(
            "Buttons",
            vec![
                s(
                    "Glass",
                    json!([["gradientOverlay", {"from": "#2b6cb0", "to": "#90cdf4", "angle": 90}], ["innerGlow", {"color": "#ffffff", "size": 6, "opacity": 45, "blend": "screen"}], ["bevelEmboss", {"style": "inner", "size": 8, "depth": 100, "soften": 4}], ["dropShadow", {"distance": 3, "size": 8, "opacity": 40}]]),
                    None,
                ),
                s(
                    "Gel Green",
                    json!([["gradientOverlay", {"from": "#1f7a3a", "to": "#7be495", "angle": 90}], ["innerShadow", {"distance": 2, "size": 5, "opacity": 35}], ["bevelEmboss", {"style": "inner", "size": 10, "depth": 150, "soften": 6}]]),
                    None,
                ),
                s(
                    "Pressed",
                    json!([["colorOverlay", {"color": "#d7dbe0"}], ["innerShadow", {"distance": 3, "size": 6, "opacity": 60}], ["stroke", {"size": 1, "color": "#9aa1a9", "position": "inside"}]]),
                    None,
                ),
                s(
                    "Pill Red",
                    json!([["gradientOverlay", {"from": "#9b1c1c", "to": "#f87171", "angle": 90}], ["bevelEmboss", {"style": "pillow", "size": 6, "depth": 120}], ["dropShadow", {"distance": 2, "size": 4, "opacity": 45}]]),
                    None,
                ),
                s("Flat Shadow", json!([["colorOverlay", {"color": "#3b82f6"}], ["dropShadow", {"distance": 5, "size": 0, "opacity": 35, "angle": 90}]]), None),
                s(
                    "Satin Plum",
                    json!([["colorOverlay", {"color": "#7e3a8c"}], ["satin", {"color": "#1b0420", "opacity": 55, "size": 18, "distance": 14}], ["bevelEmboss", {"style": "inner", "size": 4, "depth": 80}]]),
                    None,
                ),
            ],
        ),
    ]
}

pub fn find_style<'a>(s: &'a Session, p: &Value, cmd: &str) -> Result<&'a StylePreset> {
    let name = req_str(p, "preset", cmd)?;
    let (gi, ii) = find(&s.presets.styles, name, str_param(p, "group")).ok_or_else(|| bad(cmd, format!("no style \"{name}\" (see style.presets.list)")))?;
    Ok(&s.presets.styles[gi].items[ii])
}

fn list(s: &mut Session, _: &Value) -> Result<Value> {
    let groups: Vec<Value> =
        s.presets.styles.iter().map(|g| json!({"name": g.name, "presets": g.items.iter().map(StylePreset::to_json).collect::<Vec<_>>()})).collect();
    Ok(json!({"groups": groups}))
}

/// Target layers: `"layers": [ids]`, `"layer": id`, else every selected layer.
fn targets(s: &Session, p: &Value) -> Vec<photocraft_doc::LayerId> {
    if let Some(a) = p.get("layers").and_then(Value::as_array) {
        return a.iter().filter_map(Value::as_u64).map(photocraft_doc::LayerId).collect();
    }
    if let Some(id) = p.get("layer").and_then(Value::as_u64) {
        return vec![photocraft_doc::LayerId(id)];
    }
    crate::layer_multi_cmds::selected(s)
}

/// Resolves each effect's pattern, plus the patterns that strokes and bevels name, copied from the library.
fn resolve_style_effects(s: &Session, fx_list: &[Effect]) -> Result<(Vec<Effect>, Vec<Pattern>)> {
    let mut effects = Vec::new();
    let mut pats = Vec::new();
    for fx in fx_list {
        let (fx, pat) = crate::pattern_cmds::resolve_effect(s, fx.clone())?;
        effects.push(fx);
        pats.extend(pat);
    }
    // Pattern strokes and bevel textures name their pattern too: copy it when the library has it.
    for (name, id) in photocraft_io::asl_map::referenced_patterns(&effects) {
        if let Some(pat) = crate::pattern_cmds::resolve(s, if id.is_empty() { &name } else { &id }).filter(|_| !(id.is_empty() && name.is_empty())) {
            pats.push(pat);
        }
    }
    Ok((effects, pats))
}

/// Writes a preset onto one layer: replaces its effects, or appends to them when `add`.
fn apply_to_layer(l: &mut Layer, style: &StylePreset, effects: &[Effect], add: bool) {
    if add {
        l.effects.items.extend(effects.iter().cloned());
    } else {
        l.effects.items = effects.to_vec();
        l.effects.psd_raw = None;
    }
    l.effects.psd_raw = None;
    l.effects.enabled = true;
    // Adding keeps the layer's blending unless the preset carries some: a blend mode, or
    // an Opacity saved on its own (`style.presets.new` with `includeBlending: false`).
    if !add || style.blend.is_some() || style.opacity.is_some() {
        if let Some(b) = style.blend {
            l.blend = b;
        }
        if let Some(f) = style.fill_opacity {
            l.fill_opacity = f;
        } else if !add {
            l.fill_opacity = 1.0;
        }
        if let Some(o) = style.opacity {
            l.opacity = o;
        }
    }
}

fn apply(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "style.presets.apply";
    let style = find_style(s, p, CMD)?.clone();
    let add = p.get("add").and_then(Value::as_bool).unwrap_or(false);
    let ids = targets(s, p);
    if ids.is_empty() {
        return Err(bad(CMD, "no target layers"));
    }
    // Pattern overlays name their pattern; resolve to library patterns copied into the document.
    let (effects, pats) = resolve_style_effects(s, &style.effects)?;
    let label = format!("Apply Style: {}", style.name);
    s.edit(&label, |doc, _| {
        for pat in &pats {
            crate::pattern_cmds::ensure_in_doc(doc, pat);
        }
        // A preset's colours are RGB; the layer's are in the document's mode.
        let mode = doc.mode;
        let effects: Vec<_> = effects.iter().cloned().map(|e| e.in_mode(mode)).collect();
        for id in &ids {
            // Styles can't sit on the Background: Photoshop turns it into a normal layer first.
            crate::extra_cmds::background_to_layer(doc, *id);
            let l = doc.layer_mut(*id).ok_or(EngineError::NoLayer(*id))?;
            apply_to_layer(l, &style, &effects, add);
        }
        Ok(())
    })?;
    Ok(json!({"layers": ids.iter().map(|i| i.0).collect::<Vec<_>>(), "style": style.name}))
}

fn new_preset(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "style.presets.new";
    let id = crate::commands::layer_param(s, p)?;
    let d = s.active().ok_or(EngineError::NoDocument)?;
    let l = d.doc.layer(id).ok_or(EngineError::NoLayer(id))?;
    let with_fx = p.get("includeEffects").and_then(Value::as_bool).unwrap_or(true);
    let with_blend = p.get("includeBlending").and_then(Value::as_bool).unwrap_or(true);
    if !with_fx && !with_blend {
        return Err(bad(CMD, "include effects and/or blending options"));
    }
    // An explicit effect list (the Layer Style dialog's pending state, in
    // `layer.layerStyle.<kind>` param form) replaces the layer's own effects.
    let listed = p
        .get("effects")
        .and_then(Value::as_array)
        .map(|list| -> Result<Vec<Effect>> {
            list.iter()
                .map(|e| {
                    let kind = e.get(0).and_then(Value::as_str).ok_or_else(|| bad(CMD, "each effect is [kind, params]"))?;
                    effect_from_params(kind, e.get(1).unwrap_or(&Value::Null)).ok_or_else(|| bad(CMD, format!("unknown effect {kind}")))
                })
                .collect()
        })
        .transpose()?;
    let style = StylePreset {
        name: unique_name(&s.presets.styles, str_param(p, "name").unwrap_or("Style")),
        effects: match listed {
            Some(fx) => fx,
            None => {
                if with_fx {
                    l.effects.items.clone()
                } else {
                    Vec::new()
                }
            }
        },
        blend: p.get("blend").and_then(Value::as_str).and_then(crate::commands::blend_from_str).or_else(|| with_blend.then_some(l.blend)),
        fill_opacity: p.get("fillOpacity").and_then(Value::as_f64).map(|v| (v / 100.0).clamp(0.0, 1.0) as f32).or_else(|| with_blend.then_some(l.fill_opacity)),
        opacity: p.get("opacity").and_then(Value::as_f64).map(|v| (v / 100.0).clamp(0.0, 1.0) as f32).or_else(|| with_blend.then_some(l.opacity)),
    };
    let gi = group_index(&mut s.presets.styles, str_param(p, "group"));
    let out = json!({"name": style.name, "group": s.presets.styles[gi].name, "effects": style.effects.len()});
    s.presets.styles[gi].items.push(style);
    s.presets_changed();
    Ok(out)
}

fn edit(s: &mut Session, p: &Value) -> Result<Value> {
    let action = req_str(p, "action", "style.presets.edit")?.to_string();
    let r = edit_groups(&mut s.presets.styles, &action, p, "style.presets.edit")?;
    s.presets_changed();
    Ok(r)
}

fn reset(s: &mut Session, p: &Value) -> Result<Value> {
    let mut b = builtin();
    if p.get("append").and_then(Value::as_bool).unwrap_or(false) {
        for g in &mut b {
            g.name = super::gradients::unique_group(&s.presets.styles, &g.name);
        }
        s.presets.styles.extend(b);
    } else {
        s.presets.styles = b;
    }
    s.presets_changed();
    Ok(json!({"groups": s.presets.styles.len()}))
}

/// Swatch for the Styles panel: the style on a rounded square, `size`² RGBA8 (straight alpha,
/// transparent around the square).
pub fn thumbnail(s: &Session, style: &StylePreset, size: u32) -> Vec<u8> {
    let size = size.clamp(8, 256);
    let mut doc = Document::new("style", Size::new(size, size), ColorMode::Rgb, SampleType::U8);
    let fmt = doc.pixel_format();
    let mut l = Layer::raster("swatch", fmt);
    let m = (size as f32 * 0.2).round();
    let (x0, x1) = (m, size as f32 - m);
    let r = size as f32 * 0.12;
    if let Some(surf) = l.surface_mut() {
        let mut px = Vec::with_capacity((size * size * 4) as usize);
        for y in 0..size {
            for x in 0..size {
                // Coverage of a rounded square (1 px anti-aliasing).
                let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
                let qx = (cx - (x0 + x1) / 2.0).abs() - ((x1 - x0) / 2.0 - r);
                let qy = (cy - (x0 + x1) / 2.0).abs() - ((x1 - x0) / 2.0 - r);
                let d = (qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0)) - r;
                let a = (0.5 - d).clamp(0.0, 1.0);
                px.extend_from_slice(&[0.86, 0.86, 0.86, a]);
            }
        }
        surf.write_region(Rect::new(0, 0, size as i32, size as i32), &px);
    }
    for fx in &style.effects {
        if let Ok((fx, pat)) = crate::pattern_cmds::resolve_effect(s, fx.clone()) {
            if let Some(p) = pat {
                crate::pattern_cmds::ensure_in_doc(&mut doc, &p);
            }
            l.effects.items.push(fx);
        }
    }
    l.effects.enabled = true;
    if let Some(b) = style.blend {
        l.blend = b;
    }
    if let Some(f) = style.fill_opacity {
        l.fill_opacity = f;
    }
    doc.layers.push(l);
    photocraft_compose::render(&doc, doc.bounds()).to_rgba8().pixels
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec {
            id: "style.presets.list",
            label: "Style Presets",
            menu: &[],
            shortcut: None,
            params: "{} → {groups:[{name,presets:[{name,effects,blend,fillOpacity,opacity}]}]}",
            enabled: always,
            run: list,
            journal: false,
        },
        CommandSpec {
            id: "style.presets.apply",
            label: "Apply Style",
            menu: &[],
            shortcut: None,
            params: r##"{"preset":name,"group":name?,"layers":[ids]?|"layer":id? (default: the selected layers),"add":bool=false (⇧-click: add to the existing effects)} → {layers,style}"##,
            enabled: has_layer,
            run: apply,
            journal: true,
        },
        CommandSpec {
            id: "style.presets.new",
            label: "New Style…",
            menu: &[],
            shortcut: None,
            params: r##"{"name":str="Style","group":name?,"layer":id?,"includeEffects":bool=true,"includeBlending":bool=true,"effects":[[kind, params]]? (explicit list, e.g. the Layer Style dialog's pending state; overrides includeEffects),"blend":str?,"fillOpacity":0..100?,"opacity":0..100? (override the layer's blending options)}"##,
            enabled: has_layer,
            run: new_preset,
            journal: true,
        },
        CommandSpec {
            id: "style.presets.edit",
            label: "Edit Style Presets",
            menu: &[],
            shortcut: None,
            params: super::GROUP_EDIT_PARAMS,
            enabled: always,
            run: edit,
            journal: true,
        },
        CommandSpec {
            id: "style.presets.reset",
            label: "Restore Default Styles",
            menu: &[],
            shortcut: None,
            params: r##"{"append":bool=false}"##,
            enabled: always,
            run: reset,
            journal: true,
        },
    ]
}
