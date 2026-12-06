//! 1-Click 3D Extrude for Text, Shape, Raster, and Smart Object layers (`type.extrude3d`).
//!
//! Creates a non-destructive `"<Layer> 3D"` group containing smoothly shaded, offset extrusion
//! copies beneath the still-editable top layer, styled with a curated 3D material palette
//! (`carvedWood`, `royalGold`, `chrome`, `neon`, `stone`).

use photocraft_color::{BlendMode, Color};
use photocraft_doc::{
    Affine, Bevel, BevelStyle, BevelTechnique, Contour, Effect, FxCommon, FxPaint, Gradient, GradientStyle, Layer, LayerContent, LayerId, Shadow, StrokeFx,
    StrokePosition,
};
use serde_json::{Value, json};

use crate::commands::{CommandSpec, layer_param};
use crate::{EngineError, Result, Session};

const MIN_DEPTH: u32 = 4;
const MAX_DEPTH: u32 = 40;
const DEFAULT_DEPTH: u32 = 12;
const DEFAULT_ANGLE_DEG: f64 = 135.0;

#[derive(Clone, Copy, Debug)]
struct ExtrudePalette {
    face_top: [f32; 3],
    face_bottom: [f32; 3],
    side_near: [f32; 3],
    side_far: [f32; 3],
    stroke: [f32; 3],
    shadow: [f32; 3],
    highlight: [f32; 3],
}

fn palette_for(name: &str) -> Option<ExtrudePalette> {
    match name {
        "carvedWood" => Some(ExtrudePalette {
            face_top: [0.85, 0.42, 0.16],
            face_bottom: [0.29, 0.11, 0.02],
            side_near: [0.46, 0.18, 0.05],
            side_far: [0.16, 0.05, 0.01],
            stroke: [0.22, 0.07, 0.01],
            shadow: [0.08, 0.02, 0.00],
            highlight: [1.00, 0.88, 0.65],
        }),
        "royalGold" => Some(ExtrudePalette {
            face_top: [1.00, 0.92, 0.56],
            face_bottom: [0.58, 0.34, 0.02],
            side_near: [0.68, 0.45, 0.06],
            side_far: [0.28, 0.16, 0.01],
            stroke: [0.45, 0.27, 0.02],
            shadow: [0.12, 0.06, 0.00],
            highlight: [1.00, 0.98, 0.85],
        }),
        "chrome" => Some(ExtrudePalette {
            face_top: [0.95, 0.97, 1.00],
            face_bottom: [0.18, 0.25, 0.36],
            side_near: [0.48, 0.55, 0.65],
            side_far: [0.12, 0.16, 0.24],
            stroke: [0.15, 0.20, 0.28],
            shadow: [0.02, 0.04, 0.08],
            highlight: [1.00, 1.00, 1.00],
        }),
        "neon" => Some(ExtrudePalette {
            face_top: [0.00, 0.94, 1.00],
            face_bottom: [1.00, 0.00, 0.50],
            side_near: [0.62, 0.08, 0.78],
            side_far: [0.18, 0.02, 0.34],
            stroke: [0.05, 0.06, 0.12],
            shadow: [0.12, 0.00, 0.24],
            highlight: [0.88, 0.98, 1.00],
        }),
        "stone" => Some(ExtrudePalette {
            face_top: [0.80, 0.78, 0.74],
            face_bottom: [0.36, 0.34, 0.31],
            side_near: [0.48, 0.46, 0.42],
            side_far: [0.20, 0.19, 0.17],
            stroke: [0.24, 0.23, 0.21],
            shadow: [0.06, 0.05, 0.05],
            highlight: [0.95, 0.94, 0.91],
        }),
        _ => None,
    }
}

fn rgb(c: [f32; 3]) -> Color {
    Color::rgba(c[0], c[1], c[2], 1.0)
}

fn lerp_rgb(a: [f32; 3], b: [f32; 3], t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color::rgba(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t, 1.0)
}

fn is_extrudable(layer: &Layer) -> bool {
    matches!(layer.content, LayerContent::Text(_) | LayerContent::Shape(_) | LayerContent::Raster(_) | LayerContent::Smart(_))
}

fn enabled(s: &Session) -> std::result::Result<(), String> {
    let d = s.active().ok_or("no document open")?;
    let id = d.active_layer.ok_or("no layer selected")?;
    let layer = d.doc.layer(id).ok_or("layer not found")?;
    if !is_extrudable(layer) {
        return Err("select a Text, Shape, Raster, or Smart Object layer to 3D Extrude".into());
    }
    if d.doc.is_background(id) {
        return Err("convert Background to a regular layer before 3D Extrude".into());
    }
    Ok(())
}

fn translate_copy(layer: &mut Layer, dx: f64, dy: f64, dpi: f32) {
    let ix = dx.round() as i32;
    let iy = dy.round() as i32;
    if ix == 0 && iy == 0 {
        return;
    }
    let a = Affine::translate(f64::from(ix), f64::from(iy));
    crate::canvas_geom::transform_layer_geometry(layer, &a, true, dpi);
    match &mut layer.content {
        LayerContent::Raster(surf) => *surf = crate::layer_multi_cmds::shift_surface(surf, ix, iy),
        LayerContent::Text(t) => {
            if let Some(cache) = &mut t.cache {
                *cache = crate::layer_multi_cmds::shift_surface(cache, ix, iy);
            }
        }
        LayerContent::Shape(sh) => {
            if let Some(cache) = &mut sh.cache {
                *cache = crate::layer_multi_cmds::shift_surface(cache, ix, iy);
            }
        }
        LayerContent::Smart(sm) => {
            if let Some(cache) = &mut sm.cache {
                *cache = crate::layer_multi_cmds::shift_surface(cache, ix, iy);
            }
        }
        _ => {}
    }
    if let Some(mask) = &mut layer.mask
        && mask.linked
    {
        mask.surface = crate::layer_multi_cmds::shift_surface(&mask.surface, ix, iy);
    }
}

fn apply_top_3d_style(layer: &mut Layer, pal: ExtrudePalette, mode: photocraft_color::ColorMode) {
    layer.effects.enabled = true;
    layer.effects.items.clear();

    let grad = Gradient {
        stops: vec![(0.0, rgb(pal.face_bottom)), (1.0, rgb(pal.face_top))],
        opacity_stops: Vec::new(),
        style: GradientStyle::Linear,
        angle: 90.0,
        scale: 1.0,
        reverse: false,
        align: true,
        offset: (0.0, 0.0),
    };

    layer.effects.items.push(
        Effect::GradientOverlay {
            common: FxCommon::new(BlendMode::Normal, 1.0),
            gradient: grad,
            dither: false,
            interpolation: None,
        }
        .in_mode(mode),
    );

    layer.effects.items.push(
        Effect::BevelEmboss(Bevel {
            enabled: true,
            style: BevelStyle::InnerBevel,
            technique: BevelTechnique::ChiselHard,
            depth: 4.0,
            up: true,
            size: 8.0,
            soften: 1.0,
            angle: 120.0,
            altitude: 55.0,
            use_global_light: false,
            gloss_contour: Contour::Linear,
            gloss_anti_alias: false,
            highlight: FxCommon::new(BlendMode::Screen, 0.78),
            highlight_color: rgb(pal.highlight),
            shadow: FxCommon::new(BlendMode::Multiply, 0.72),
            shadow_color: rgb(pal.shadow),
            contour: None,
            texture: None,
        })
        .in_mode(mode),
    );

    layer.effects.items.push(
        Effect::Stroke(StrokeFx {
            common: FxCommon::new(BlendMode::Normal, 0.9),
            size: 2.0,
            position: StrokePosition::Outside,
            paint: FxPaint::Color(rgb(pal.stroke)),
            overprint: false,
        })
        .in_mode(mode),
    );
}

fn apply_extrude_slice_style(layer: &mut Layer, color: Color, pal: ExtrudePalette, is_bottom: bool, mode: photocraft_color::ColorMode) {
    layer.effects.enabled = true;
    layer.effects.items.clear();
    layer.effects.items.push(
        Effect::ColorOverlay {
            common: FxCommon::new(BlendMode::Normal, 1.0),
            color,
        }
        .in_mode(mode),
    );
    if is_bottom {
        layer.effects.items.push(
            Effect::DropShadow(Shadow {
                common: FxCommon::new(BlendMode::Multiply, 0.72),
                color: rgb(pal.shadow),
                angle: 120.0,
                use_global_light: false,
                distance: 10.0,
                spread: 0.15,
                size: 14.0,
                contour: Contour::Linear,
                anti_alias: true,
                noise: 0.0,
                knocks_out: true,
            })
            .in_mode(mode),
        );
    }
}

fn bad(msg: impl Into<String>) -> EngineError {
    EngineError::BadParams { cmd: "type.extrude3d".into(), msg: msg.into() }
}

fn parse_depth(p: &Value) -> Result<u32> {
    let Some(v) = p.get("depth") else {
        return Ok(DEFAULT_DEPTH);
    };
    let Some(n) = v.as_f64() else {
        return Err(bad(format!("depth must be a number in {MIN_DEPTH}..={MAX_DEPTH}")));
    };
    if !n.is_finite() || n < f64::from(MIN_DEPTH) || n > f64::from(MAX_DEPTH) {
        return Err(bad(format!("depth must be in {MIN_DEPTH}..={MAX_DEPTH}")));
    }
    Ok(n.round() as u32)
}

fn parse_angle(p: &Value) -> Result<f64> {
    let Some(v) = p.get("angle") else {
        return Ok(DEFAULT_ANGLE_DEG);
    };
    let Some(n) = v.as_f64() else {
        return Err(bad("angle must be a finite number in degrees"));
    };
    if !n.is_finite() {
        return Err(bad("angle must be finite"));
    }
    Ok(n)
}

fn parse_style(p: &Value) -> Result<(&'static str, ExtrudePalette)> {
    let Some(v) = p.get("style") else {
        let Some(pal) = palette_for("carvedWood") else {
            return Err(EngineError::Other("missing default palette".into()));
        };
        return Ok(("carvedWood", pal));
    };
    let Some(s) = v.as_str() else {
        return Err(bad("style must be one of carvedWood, royalGold, chrome, neon, stone"));
    };
    let canonical = match s {
        "carvedWood" => "carvedWood",
        "royalGold" => "royalGold",
        "chrome" => "chrome",
        "neon" => "neon",
        "stone" => "stone",
        _ => {
            return Err(bad(format!("unknown style {s:?}; expected carvedWood, royalGold, chrome, neon, or stone")));
        }
    };
    let Some(pal) = palette_for(canonical) else {
        return Err(EngineError::Other("missing palette".into()));
    };
    Ok((canonical, pal))
}

fn replace_layer_in_tree(layers: &mut [Layer], target: LayerId, replacement: Layer) -> std::result::Result<(), Layer> {
    let mut rep = Some(replacement);
    for l in layers.iter_mut() {
        if l.id == target {
            if let Some(r) = rep.take() {
                *l = r;
                return Ok(());
            }
        }
        if let Some(ch) = l.children_mut() {
            if let Some(r) = rep.take() {
                match replace_layer_in_tree(ch, target, r) {
                    Ok(()) => return Ok(()),
                    Err(returned) => rep = Some(returned),
                }
            }
        }
    }
    match rep {
        Some(r) => Err(r),
        None => Ok(()),
    }
}

fn run_extrude_3d(s: &mut Session, p: &Value) -> Result<Value> {
    let id = layer_param(s, p)?;
    let depth = parse_depth(p)?;
    let angle = parse_angle(p)?;
    let (style_name, pal) = parse_style(p)?;

    let (source_layer, dpi, color_mode) = {
        let d = s.active().ok_or(EngineError::NoDocument)?;
        if d.doc.is_background(id) {
            return Err(EngineError::Other("cannot 3D Extrude Background layer".into()));
        }
        let layer = d.doc.layer(id).ok_or(EngineError::NoLayer(id))?;
        if !is_extrudable(layer) {
            return Err(EngineError::Other("selected layer must be Text, Shape, Raster, or Smart Object".into()));
        }
        if d.doc.effective_locks(id).all {
            return Err(EngineError::Other(format!("layer {} is locked", id.0)));
        }
        (layer.clone(), d.doc.resolution_dpi, d.doc.mode)
    };

    // Direction vector for the extrusion body (y-down canvas space).
    let rad = angle.to_radians();
    let step_x = -rad.cos();
    let step_y = rad.sin();

    let mut children = Vec::with_capacity(depth as usize + 1);

    // Bottom-to-top: farthest extrusion slice first, nearest slice right below the top face.
    for step in (1..=depth).rev() {
        let mut slice = source_layer.duplicate();
        slice.name = format!("Extrude {step}");
        let tx = step_x * f64::from(step);
        let ty = step_y * f64::from(step);
        translate_copy(&mut slice, tx, ty, dpi);

        let t = if depth > 1 { f32::from((step - 1) as u16) / f32::from((depth - 1) as u16) } else { 1.0 };
        let col = lerp_rgb(pal.side_near, pal.side_far, t);
        apply_extrude_slice_style(&mut slice, col, pal, step == depth, color_mode);
        children.push(slice);
    }

    let mut top = source_layer.clone();
    apply_top_3d_style(&mut top, pal, color_mode);
    let top_id = top.id;
    let group_name = format!("{} 3D", source_layer.name);
    children.push(top);

    let group = Layer::group(group_name, children);
    let group_id = group.id;

    s.edit("3D Extrude", |doc, active| {
        if replace_layer_in_tree(&mut doc.layers, id, group).is_err() {
            return Err(EngineError::NoLayer(id));
        }
        *active = Some(top_id);
        Ok(())
    })?;

    Ok(json!({
        "group": group_id.0,
        "topLayer": top_id.0,
        "depth": depth,
        "angle": angle,
        "style": style_name,
    }))
}

pub fn specs() -> Vec<CommandSpec> {
    vec![CommandSpec {
        id: "type.extrude3d",
        label: "3D Extrude Text & Shape",
        menu: &["Type", "Khmer Typography"],
        shortcut: None,
        params: r#"{"layer":id?,"depth":4..40=12,"angle":deg=135,"style":"carvedWood"|"royalGold"|"chrome"|"neon"|"stone"="carvedWood"} → wraps layer in a non-destructive 3D extrusion group"#,
        enabled,
        run: run_extrude_3d,
        journal: true,
    }]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extrude3d_wraps_text_layer_in_non_destructive_group_and_undoes() {
        let mut s = Session::new();
        s.execute("file.new", json!({"width": 256, "height": 128})).unwrap();
        s.execute("type.create", json!({"text": "អង្គរ", "x": 40, "y": 80, "size": 48})).unwrap();
        let orig_count = s.active().unwrap().doc.layer_count();

        let res = s.execute("type.extrude3d", json!({"depth": 8, "angle": 135, "style": "royalGold"})).unwrap();
        assert_eq!(res["depth"], 8);
        assert_eq!(res["style"], "royalGold");

        let d = s.active().unwrap();
        let group_id = LayerId(res["group"].as_u64().unwrap());
        let group = d.doc.layer(group_id).expect("3D group should exist");
        let children = group.children().expect("3D layer should be a group");
        assert_eq!(children.len(), 9); // 8 extrusion slices + 1 editable top layer
        assert!(matches!(children[8].content, LayerContent::Text(_)));

        // Single undo restores the original layer count.
        s.execute("edit.undo", json!({})).unwrap();
        assert_eq!(s.active().unwrap().doc.layer_count(), orig_count);
    }

    #[test]
    fn extrude3d_rejects_bad_params_without_panicking() {
        let mut s = Session::new();
        s.execute("file.new", json!({"width": 64, "height": 64})).unwrap();
        s.execute("layer.new.layer", json!({})).unwrap();

        for bad in [
            json!({"depth": 0}),
            json!({"depth": 999}),
            json!({"depth": "deep"}),
            json!({"angle": "diagonal"}),
            json!({"style": "unknownMaterial"}),
            json!({"style": 42}),
        ] {
            assert!(s.execute("type.extrude3d", bad.clone()).is_err(), "expected Err for {bad}");
        }
    }
}
