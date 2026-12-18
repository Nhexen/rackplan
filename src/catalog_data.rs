//! Chargement des fiches matériel par marque (`assets/catalog/*.json`).
//!
//! Le format est décrit dans `docs/catalog-format.md`. Le chargement est
//! tolérant : un élément ou une fiche invalide est ignoré et signalé dans
//! [`warnings`], sans empêcher le reste du catalogue de se charger.

use crate::catalog::{
    Builder, Category, DeviceModel, EAR_W, Elem, Face, PANEL_W, PortKind, Role, U_MM,
};
use egui::{Color32, Rect, pos2, vec2};
use serde::Deserialize;
use std::sync::Mutex;

mod embedded {
    include!(concat!(env!("OUT_DIR"), "/catalog_files.rs"));
}

static WARNINGS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Problèmes rencontrés au chargement (affichés dans l'interface).
pub fn warnings() -> Vec<String> {
    WARNINGS.lock().map(|w| w.clone()).unwrap_or_default()
}

fn warn(msg: String) {
    if let Ok(mut w) = WARNINGS.lock() {
        w.push(msg);
    }
}

#[derive(Deserialize)]
struct Colors {
    panel: String,
    body: String,
}

#[derive(Deserialize)]
struct Spec {
    key: String,
    brand: String,
    model: String,
    category: Category,
    #[serde(default)]
    role: Option<Role>,
    u: u8,
    depth_mm: f32,
    #[serde(default)]
    power_w: f32,
    colors: Colors,
    #[serde(default)]
    front: Vec<serde_json::Value>,
    #[serde(default)]
    rear: Vec<serde_json::Value>,
    #[serde(default)]
    notes: String,
}

fn one() -> usize {
    1
}

#[derive(Deserialize)]
#[serde(tag = "t", rename_all = "lowercase")]
enum ElemSpec {
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        fill: String,
        #[serde(default)]
        stroke: Option<String>,
    },
    Vents {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    },
    Bays {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        cols: usize,
        rows: usize,
        #[serde(default)]
        orientation: Option<String>,
    },
    Ports {
        kind: String,
        x: f32,
        y: f32,
        cols: usize,
        rows: usize,
        pitch_x: f32,
        pitch_y: f32,
        w: f32,
        h: f32,
        name: String,
        #[serde(default = "one")]
        first: usize,
        #[serde(default)]
        numbering: Option<String>,
        #[serde(default)]
        group_every: usize,
        #[serde(default)]
        group_gap: f32,
    },
    Port {
        kind: String,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        name: String,
    },
    Psu {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        name: String,
    },
    Led {
        x: f32,
        y: f32,
        #[serde(default)]
        color: Option<String>,
    },
    Lcd {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    },
    Text {
        x: f32,
        y: f32,
        text: String,
        #[serde(default)]
        size: Option<f32>,
    },
}

pub fn parse_color(s: &str) -> Option<Color32> {
    let h = s.trim().trim_start_matches('#');
    if h.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(h, 16).ok()?;
    Some(Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

fn port_kind(s: &str) -> Option<PortKind> {
    Some(match s.to_ascii_lowercase().as_str() {
        "rj45" => PortKind::Rj45,
        "sfp" | "sfp+" | "sfp28" => PortKind::Sfp,
        "qsfp" | "qsfp+" | "qsfp28" => PortKind::Qsfp,
        "lc" | "fiber" => PortKind::FiberLc,
        "console" => PortKind::Console,
        "mgmt" => PortKind::Mgmt,
        "c13" => PortKind::PowerOut,
        "c14" | "power" => PortKind::PowerIn,
        _ => return None,
    })
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

fn add_elem(b: &mut Builder, face: Face, e: ElemSpec, ctx: &str) {
    let r = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pos2(x, y), vec2(w, h));
    match e {
        ElemSpec::Rect {
            x,
            y,
            w,
            h,
            fill,
            stroke,
        } => {
            let fill = parse_color(&fill).unwrap_or(Color32::from_gray(60));
            b.push(
                face,
                Elem::Rect {
                    r: r(x, y, w, h),
                    fill,
                    stroke: stroke.as_deref().and_then(parse_color),
                },
            );
        }
        ElemSpec::Vents { x, y, w, h } => b.vents(face, r(x, y, w, h)),
        ElemSpec::Bays {
            x,
            y,
            w,
            h,
            cols,
            rows,
            orientation,
        } => {
            let (cols, rows) = (cols.max(1), rows.max(1));
            let gap = 1.5;
            let bw = (w - gap * (cols as f32 - 1.0)) / cols as f32;
            let bh = (h - gap * (rows as f32 - 1.0)) / rows as f32;
            let _ = orientation;
            for row in 0..rows {
                for col in 0..cols {
                    let bx = x + col as f32 * (bw + gap);
                    let by = y + row as f32 * (bh + gap);
                    b.push(
                        face,
                        Elem::Bay {
                            r: r(bx, by, bw, bh),
                        },
                    );
                }
            }
        }
        ElemSpec::Ports {
            kind,
            x,
            y,
            cols,
            rows,
            pitch_x,
            pitch_y,
            w,
            h,
            name,
            first,
            numbering,
            group_every,
            group_gap,
        } => {
            let Some(k) = port_kind(&kind) else {
                warn(format!("{ctx} : type de port inconnu « {kind} »"));
                return;
            };
            let odd_top = numbering.as_deref() == Some("odd-top");
            b.port_grid_n(
                face,
                k,
                pos2(x, y),
                cols,
                rows,
                vec2(pitch_x, pitch_y),
                vec2(w, h),
                group_every,
                group_gap,
                first,
                odd_top,
                &|n| name.replace("{n}", &n.to_string()),
            );
        }
        ElemSpec::Port {
            kind,
            x,
            y,
            w,
            h,
            name,
        } => match port_kind(&kind) {
            Some(k) => b.port(face, name, k, r(x, y, w, h)),
            None => warn(format!("{ctx} : type de port inconnu « {kind} »")),
        },
        ElemSpec::Psu { x, y, w, h, name } => {
            b.push(
                face,
                Elem::Rect {
                    r: r(x, y, w, h),
                    fill: Color32::from_rgb(58, 60, 66),
                    stroke: Some(Color32::from_rgb(30, 30, 32)),
                },
            );
            b.vents(face, r(x + 2.0, y + 2.0, w * 0.55, h - 4.0));
            let pw = (w * 0.28).clamp(8.0, 16.0);
            let ph = (h * 0.6).clamp(8.0, 20.0);
            b.port(
                face,
                name,
                PortKind::PowerIn,
                r(x + w - pw - 3.0, y + (h - ph) / 2.0, pw, ph),
            );
        }
        ElemSpec::Led { x, y, color } => {
            let c = color
                .as_deref()
                .and_then(parse_color)
                .unwrap_or(Color32::from_rgb(70, 220, 90));
            b.led(face, x, y, c);
        }
        ElemSpec::Lcd { x, y, w, h } => b.push(face, Elem::Screen { r: r(x, y, w, h) }),
        ElemSpec::Text { x, y, text, size } => b.text(face, x, y, &text, size.unwrap_or(5.0)),
    }
}

fn build(spec: Spec, file: &str) -> Option<DeviceModel> {
    if spec.u == 0 || spec.u > 12 {
        warn(format!(
            "{file} / {} : hauteur {}U invalide",
            spec.key, spec.u
        ));
        return None;
    }
    let mut b = Builder::new(spec.u);
    let panel = parse_color(&spec.colors.panel).unwrap_or(Color32::from_gray(40));
    let body = parse_color(&spec.colors.body).unwrap_or(Color32::from_gray(90));
    b.ears(Face::Front, panel);
    for (face, list) in [(Face::Front, spec.front), (Face::Rear, spec.rear)] {
        for (i, v) in list.into_iter().enumerate() {
            let ctx = format!("{file} / {} / {} #{i}", spec.key, face.label());
            match serde_json::from_value::<ElemSpec>(v) {
                Ok(e) => add_elem(&mut b, face, e, &ctx),
                Err(err) => warn(format!("{ctx} : {err}")),
            }
        }
    }
    // Contrôles : ports dans la face, noms uniques.
    let face_rect =
        Rect::from_min_size(pos2(0.0, 0.0), vec2(PANEL_W, spec.u as f32 * U_MM)).expand(1.0);
    let mut names = std::collections::HashSet::new();
    let mut ports = Vec::with_capacity(b.ports.len());
    for p in std::mem::take(&mut b.ports) {
        if !face_rect.contains_rect(p.rect) {
            warn(format!(
                "{file} / {} : port {} hors de la face, ignoré",
                spec.key, p.name
            ));
            continue;
        }
        if !names.insert(p.name.clone()) {
            warn(format!(
                "{file} / {} : port {} en double, ignoré",
                spec.key, p.name
            ));
            continue;
        }
        ports.push(p);
    }
    let _ = EAR_W;
    let role = spec
        .role
        .unwrap_or_else(|| Role::infer(&spec.key, spec.category, spec.u, &ports));
    Some(DeviceModel {
        key: leak(spec.key),
        role,
        brand: leak(spec.brand.clone()),
        name: leak(format!("{} {}", spec.brand, spec.model)),
        vendor_hint: leak(spec.model),
        category: spec.category,
        height_u: spec.u,
        depth_mm: spec.depth_mm,
        body,
        panel,
        front: b.front,
        rear: b.rear,
        ports,
        power_w: spec.power_w,
        notes: leak(spec.notes),
    })
}

pub fn parse_file(name: &str, content: &str) -> Vec<DeviceModel> {
    let list: Vec<serde_json::Value> = match serde_json::from_str(content) {
        Ok(v) => v,
        Err(e) => {
            warn(format!("{name} : JSON invalide ({e})"));
            return Vec::new();
        }
    };
    let mut out = Vec::new();
    for (i, v) in list.into_iter().enumerate() {
        match serde_json::from_value::<Spec>(v) {
            Ok(spec) => out.extend(build(spec, name)),
            Err(e) => warn(format!("{name} : fiche #{i} invalide ({e})")),
        }
    }
    out
}

pub fn load_all() -> Vec<DeviceModel> {
    embedded::FILES
        .iter()
        .flat_map(|(name, content)| parse_file(name, content))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_minimal_spec() {
        let json = r##"[{
            "key": "test-sw", "brand": "Test", "model": "SW-8", "category": "Network",
            "u": 1, "depth_mm": 200, "colors": {"panel": "#202020", "body": "#606060"},
            "front": [
                {"t": "ports", "kind": "rj45", "x": 40, "y": 6, "cols": 4, "rows": 2,
                 "pitch_x": 15, "pitch_y": 16, "w": 12, "h": 13, "name": "Port {n}", "numbering": "odd-top"},
                {"t": "inconnu", "x": 1}
            ],
            "rear": [{"t": "psu", "x": 380, "y": 3, "w": 60, "h": 38, "name": "PSU1"}]
        }]"##;
        let m = parse_file("test.json", json);
        assert_eq!(m.len(), 1);
        let m = &m[0];
        assert_eq!(m.ports.len(), 9);
        assert_eq!(m.ports[1].name, "Port 2");
        assert!(
            m.ports[0].rect.top() < m.ports[1].rect.top(),
            "odd-top : 2 sous 1"
        );
        assert_eq!(m.ports[8].kind, PortKind::PowerIn);
        assert!(warnings().iter().any(|w| w.contains("inconnu")));
    }

    #[test]
    fn embedded_files_are_clean() {
        let models = load_all();
        let w: Vec<String> = warnings()
            .into_iter()
            .filter(|w| !w.starts_with("test.json"))
            .collect();
        assert!(w.is_empty(), "{w:#?}");
        for m in &models {
            assert!(
                !m.ports.is_empty() || m.category == Category::Passive,
                "{} sans port",
                m.key
            );
        }
    }
}
