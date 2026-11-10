//! Curated photographic presets and Adobe Camera Raw library for 1-click grading.

use photocraft_algo::camera_raw::CameraRaw;

pub struct RawPreset {
    pub name: &'static str,
    pub desc: &'static str,
    pub apply: fn(&mut CameraRaw),
}

pub struct RawPresetGroup {
    pub name: &'static str,
    pub presets: &'static [RawPreset],
}

pub static PRESET_GROUPS: &[RawPresetGroup] = &[
    RawPresetGroup {
        name: "Adobe Color Presets",
        presets: &[
            RawPreset {
                name: "Color - Vivid",
                desc: "Punchy dynamic saturation and vibrance with crisp contrast",
                apply: |p| {
                    p.saturation = 10.0;
                    p.vibrance = 40.0;
                    p.contrast = 20.0;
                    p.highlights = -10.0;
                    p.shadows = 25.0;
                    p.whites = 10.0;
                    p.blacks = -10.0;
                    p.clarity = 20.0;
                },
            },
            RawPreset {
                name: "Color - Bright",
                desc: "Lifts shadows and exposure with bright clean tones",
                apply: |p| {
                    p.exposure = 0.35;
                    p.highlights = -30.0;
                    p.shadows = 50.0;
                    p.whites = 40.0;
                    p.blacks = -10.0;
                },
            },
            RawPreset {
                name: "Color - High Contrast & Detail",
                desc: "Bold contrast with deep blacks and high micro-detail",
                apply: |p| {
                    p.contrast = 50.0;
                    p.highlights = 20.0;
                    p.shadows = -10.0;
                    p.blacks = -40.0;
                    p.clarity = 30.0;
                    p.texture = 15.0;
                },
            },
            RawPreset {
                name: "Color - High Contrast",
                desc: "Deep contrast curve with punchy dynamic range",
                apply: |p| {
                    p.contrast = 70.0;
                    p.curve_shadows = -20.0;
                    p.curve_highlights = 20.0;
                },
            },
            RawPreset {
                name: "Color - Matte",
                desc: "Faded vintage film shadows with muted organic saturation",
                apply: |p| {
                    p.saturation = -25.0;
                    p.contrast = -10.0;
                    p.highlights = -20.0;
                    p.shadows = 15.0;
                    p.whites = 20.0;
                    p.blacks = -25.0;
                    p.curve_shadows = 30.0;
                },
            },
            RawPreset {
                name: "Color - Natural",
                desc: "Subtle vibrance enhancement maintaining natural realism",
                apply: |p| {
                    p.vibrance = 15.0;
                    p.contrast = 10.0;
                    p.highlights = -10.0;
                    p.shadows = 15.0;
                    p.whites = -10.0;
                    p.blacks = -20.0;
                },
            },
        ],
    },
    RawPresetGroup {
        name: "Adobe B&W Presets",
        presets: &[
            RawPreset {
                name: "B&W High Contrast",
                desc: "Punchy dynamic monochrome with rich deep blacks",
                apply: |p| {
                    p.saturation = -100.0;
                    p.contrast = 35.0;
                    p.whites = 30.0;
                    p.blacks = -30.0;
                    p.clarity = 15.0;
                },
            },
            RawPreset {
                name: "B&W Punch",
                desc: "Aggressive black and white with high clarity",
                apply: |p| {
                    p.saturation = -100.0;
                    p.contrast = 25.0;
                    p.whites = 40.0;
                    p.blacks = -40.0;
                    p.clarity = 40.0;
                    p.texture = 20.0;
                },
            },
            RawPreset {
                name: "B&W Flat",
                desc: "Smooth even tones across the tonal scale",
                apply: |p| {
                    p.saturation = -100.0;
                    p.whites = 25.0;
                    p.blacks = -30.0;
                    p.clarity = 20.0;
                },
            },
            RawPreset {
                name: "B&W Soft",
                desc: "Gentle portrait monochrome with dreamy soft skin",
                apply: |p| {
                    p.saturation = -100.0;
                    p.contrast = -10.0;
                    p.blacks = -25.0;
                    p.clarity = -30.0;
                    p.texture = -15.0;
                },
            },
            RawPreset {
                name: "B&W Sepia Tone",
                desc: "Warm antique nostalgic toning from early 1900s",
                apply: |p| {
                    p.saturation = -100.0;
                    p.contrast = 15.0;
                    p.temperature = 28.0;
                    p.tint = 12.0;
                    p.shadow_tint = 15.0;
                },
            },
            RawPreset {
                name: "B&W Selenium Tone",
                desc: "Cool metallic fine art darkroom selenium toning",
                apply: |p| {
                    p.saturation = -100.0;
                    p.contrast = 15.0;
                    p.highlights = 20.0;
                    p.temperature = -12.0;
                    p.shadow_tint = -10.0;
                },
            },
            RawPreset {
                name: "B&W Infrared",
                desc: "Dreamy wood-effect infrared with dark dramatic skies",
                apply: |p| {
                    p.saturation = -100.0;
                    p.highlights = -100.0;
                    p.clarity = -30.0;
                    p.curve_highlights = 40.0;
                },
            },
        ],
    },
    RawPresetGroup {
        name: "Adobe Creative & Vintage",
        presets: &[
            RawPreset {
                name: "Creative - Warm Contrast",
                desc: "Golden warm daylight with punchy contrast",
                apply: |p| {
                    p.contrast = 30.0;
                    p.temperature = 18.0;
                    p.tint = 5.0;
                    p.highlights = -15.0;
                    p.shadows = 20.0;
                    p.vibrance = 15.0;
                },
            },
            RawPreset {
                name: "Creative - Warm & Moody",
                desc: "Atmospheric amber highlights with cool desaturated shadows",
                apply: |p| {
                    p.contrast = 15.0;
                    p.temperature = 20.0;
                    p.tint = 10.0;
                    p.highlights = -25.0;
                    p.shadows = 20.0;
                    p.vibrance = 15.0;
                    p.dehaze = 10.0;
                },
            },
            RawPreset {
                name: "Creative - Cool Light",
                desc: "Crisp Nordic icy illumination with muted warmth",
                apply: |p| {
                    p.saturation = -30.0;
                    p.vibrance = -30.0;
                    p.whites = 45.0;
                    p.blacks = -5.0;
                    p.clarity = 10.0;
                    p.temperature = -15.0;
                },
            },
            RawPreset {
                name: "Creative - Cool Matte",
                desc: "Modern Scandinavian matte with cyan shadow undertones",
                apply: |p| {
                    p.saturation = -20.0;
                    p.contrast = -20.0;
                    p.whites = 20.0;
                    p.blacks = -10.0;
                    p.temperature = -12.0;
                    p.curve_shadows = 25.0;
                },
            },
            RawPreset {
                name: "Creative - Aged Photo",
                desc: "Nostalgic weathered photograph with faded tones",
                apply: |p| {
                    p.saturation = -50.0;
                    p.vibrance = -20.0;
                    p.whites = 40.0;
                    p.blacks = -40.0;
                    p.clarity = -30.0;
                    p.grain_amount = 35.0;
                    p.vignette_amount = -20.0;
                },
            },
            RawPreset {
                name: "Creative - Vintage Instant",
                desc: "Retro instant analog camera look with soft vignette",
                apply: |p| {
                    p.contrast = 15.0;
                    p.temperature = 10.0;
                    p.curve_shadows = 25.0;
                    p.vignette_amount = -25.0;
                    p.grain_amount = 30.0;
                },
            },
            RawPreset {
                name: "Creative - Turquoise & Red",
                desc: "Iconic cinematic cross-processed complementary color grade",
                apply: |p| {
                    p.contrast = 20.0;
                    p.vibrance = 25.0;
                    p.temperature = -10.0;
                    p.tint = 15.0;
                    p.curve_highlights = 15.0;
                    p.curve_shadows = -15.0;
                },
            },
        ],
    },
    RawPresetGroup {
        name: "Portraits (Adobe ACR)",
        presets: &[
            RawPreset {
                name: "Portraits - Light Skin 01",
                desc: "Soft luminous skin tone with refined delicate highlights",
                apply: |p| {
                    p.highlights = -15.0;
                    p.shadows = 20.0;
                    p.contrast = -10.0;
                    p.texture = -15.0;
                    p.clarity = -5.0;
                    p.vibrance = 10.0;
                },
            },
            RawPreset {
                name: "Portraits - Light Skin 02",
                desc: "Smooth glamorous porcelain skin glow",
                apply: |p| {
                    p.highlights = -20.0;
                    p.shadows = 25.0;
                    p.texture = -20.0;
                    p.vibrance = 15.0;
                    p.clarity = -10.0;
                },
            },
            RawPreset {
                name: "Portraits - Medium & Deep Skin 01 Warm",
                desc: "Radiant golden glow for rich melanin-rich skin",
                apply: |p| {
                    p.temperature = 12.0;
                    p.shadows = 20.0;
                    p.texture = -10.0;
                    p.vibrance = 18.0;
                    p.highlights = -15.0;
                },
            },
            RawPreset {
                name: "Portraits - Medium & Deep Skin 01 Cool",
                desc: "Balanced neutral tone with defined studio sharpness",
                apply: |p| {
                    p.temperature = -8.0;
                    p.shadows = 15.0;
                    p.texture = -10.0;
                    p.vibrance = 12.0;
                    p.clarity = 5.0;
                },
            },
            RawPreset {
                name: "Portraits - Studio Crisp",
                desc: "High-end commercial magazine sharpness and pop",
                apply: |p| {
                    p.contrast = 15.0;
                    p.highlights = -10.0;
                    p.shadows = 15.0;
                    p.clarity = 15.0;
                    p.sharpen_amount = 60.0;
                },
            },
        ],
    },
    RawPresetGroup {
        name: "Cinematic & Travel",
        presets: &[
            RawPreset {
                name: "Cinematic Teal & Orange",
                desc: "Hollywood blockbuster split toning (blue shadows, warm skin)",
                apply: |p| {
                    p.contrast = 20.0;
                    p.temperature = 15.0;
                    p.tint = -5.0;
                    p.vibrance = 25.0;
                    p.highlights = -20.0;
                    p.shadows = 15.0;
                    p.curve_shadows = -15.0;
                    p.curve_highlights = 15.0;
                },
            },
            RawPreset {
                name: "Golden Hour Sunset",
                desc: "Rich golden warmth and vivid sunset tones",
                apply: |p| {
                    p.temperature = 30.0;
                    p.tint = 8.0;
                    p.vibrance = 35.0;
                    p.highlights = -30.0;
                    p.shadows = 30.0;
                    p.contrast = 10.0;
                },
            },
            RawPreset {
                name: "Cyberpunk Neon Night",
                desc: "Futuristic vivid contrast with deep neon glow",
                apply: |p| {
                    p.contrast = 40.0;
                    p.clarity = 25.0;
                    p.dehaze = 15.0;
                    p.vibrance = 45.0;
                    p.saturation = 15.0;
                    p.whites = 25.0;
                    p.blacks = -35.0;
                },
            },
            RawPreset {
                name: "Moody Nordic Forest",
                desc: "Cool desaturated shadows with rich greens",
                apply: |p| {
                    p.temperature = -15.0;
                    p.contrast = 15.0;
                    p.shadows = 20.0;
                    p.saturation = -15.0;
                    p.vibrance = 10.0;
                    p.clarity = 15.0;
                },
            },
        ],
    },
    RawPresetGroup {
        name: "Landscape & Nature",
        presets: &[
            RawPreset {
                name: "Landscape Vibrant Pop",
                desc: "Punchy greens and blues with rich dynamic range",
                apply: |p| {
                    p.vibrance = 35.0;
                    p.saturation = 10.0;
                    p.clarity = 20.0;
                    p.dehaze = 10.0;
                    p.highlights = -25.0;
                    p.shadows = 25.0;
                },
            },
            RawPreset {
                name: "Deep Blue Ocean & Sky",
                desc: "Vivid cyan and azure hues with clear contrast",
                apply: |p| {
                    p.temperature = -12.0;
                    p.vibrance = 30.0;
                    p.dehaze = 15.0;
                    p.contrast = 15.0;
                    p.whites = 15.0;
                    p.blacks = -20.0;
                },
            },
            RawPreset {
                name: "Emerald Green Foliage",
                desc: "Lush vibrant vegetation and forest foliage",
                apply: |p| {
                    p.vibrance = 30.0;
                    p.saturation = 12.0;
                    p.shadows = 20.0;
                    p.clarity = 15.0;
                },
            },
            RawPreset {
                name: "Autumn Warm Gold",
                desc: "Warm foliage with deep amber and orange",
                apply: |p| {
                    p.temperature = 22.0;
                    p.tint = 12.0;
                    p.vibrance = 25.0;
                    p.contrast = 15.0;
                    p.shadows = 20.0;
                },
            },
        ],
    },
    RawPresetGroup {
        name: "Grain & Effects",
        presets: &[
            RawPreset {
                name: "Grain - Light",
                desc: "Fine subtle analog photographic texture",
                apply: |p| {
                    p.grain_amount = 30.0;
                    p.grain_size = 28.0;
                    p.grain_roughness = 45.0;
                },
            },
            RawPreset {
                name: "Grain - Heavy",
                desc: "Bold film-stock grain with gritty analog soul",
                apply: |p| {
                    p.grain_amount = 85.0;
                    p.grain_size = 40.0;
                    p.grain_roughness = 40.0;
                },
            },
            RawPreset {
                name: "Vignette - Subtle Dark",
                desc: "Gently darkens edges to focus attention inward",
                apply: |p| {
                    p.vignette_amount = -20.0;
                    p.vignette_midpoint = 50.0;
                    p.vignette_feather = 60.0;
                },
            },
            RawPreset {
                name: "Vignette - Dramatic Frame",
                desc: "Deep atmospheric vignette framing",
                apply: |p| {
                    p.vignette_amount = -45.0;
                    p.vignette_midpoint = 40.0;
                    p.vignette_feather = 50.0;
                },
            },
        ],
    },
];
