//! Vue d'élévation 2D : faces avant et arrière côte à côte.
//!
//! - glisser un modèle depuis la palette pour le poser ;
//! - glisser un appareil pour le déplacer ;
//! - cliquer deux ports pour créer un cordon (Échap annule) ;
//! - clic sur un appareil pour le sélectionner, Suppr pour le retirer.

use super::face::{Affine, FaceStyle, draw_face, port_at};
use crate::app::{App, DragPayload};
use crate::catalog::{self, Face, PANEL_W, U_MM};
use crate::model::*;
use egui::epaint::CubicBezierShape;
use egui::{
    Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2,
};

/// Largeur hors tout d'une baie dessinée (mm) et marges.
const FRAME_W: f32 = 600.0;
const GUTTER: f32 = 40.0;
const TOP: f32 = 40.0;
const COL_GAP: f32 = 330.0;

#[derive(Clone, Copy)]
struct Layout {
    scale: f32,
    origin: [Pos2; 2],
    height_u: u8,
}

impl Layout {
    fn col(face: Face) -> usize {
        match face {
            Face::Front => 0,
            Face::Rear => 1,
        }
    }
    fn panel_x(&self, face: Face) -> f32 {
        self.origin[Self::col(face)].x + (GUTTER + (FRAME_W - PANEL_W) / 2.0) * self.scale
    }
    fn interior_top(&self, face: Face) -> f32 {
        self.origin[Self::col(face)].y + TOP * self.scale
    }
    /// Coin haut-gauche de la face d'un appareil.
    fn device_origin(&self, face: Face, top_u: u8) -> Pos2 {
        pos2(
            self.panel_x(face),
            self.interior_top(face) + (self.height_u - top_u) as f32 * U_MM * self.scale,
        )
    }
    fn column_rect(&self, face: Face) -> Rect {
        let o = self.origin[Self::col(face)];
        Rect::from_min_size(
            o + vec2(GUTTER * self.scale, 0.0),
            vec2(FRAME_W, self.height_u as f32 * U_MM + 2.0 * TOP) * self.scale,
        )
    }
    /// U sous un point écran (peut sortir de la baie).
    fn u_at(&self, face: Face, y: f32) -> i32 {
        let from_top = (y - self.interior_top(face)) / (U_MM * self.scale);
        self.height_u as i32 - from_top.floor() as i32
    }
    fn face_at(&self, p: Pos2) -> Option<Face> {
        [Face::Front, Face::Rear]
            .into_iter()
            .find(|f| self.column_rect(*f).contains(p))
    }
}

struct Hit {
    face: Face,
    device: Option<Id>,
    port: Option<usize>,
}

fn hit_test(app: &App, rack: &Rack, lay: &Layout, p: Pos2) -> Option<Hit> {
    let face = lay.face_at(p)?;
    let u = lay.u_at(face, p.y);
    let mut hit = Hit {
        face,
        device: None,
        port: None,
    };
    if u < 1 || u > rack.height_u as i32 {
        return Some(hit);
    }
    if let Some(d) = rack.device_at(u as u8) {
        let o = lay.device_origin(face, d.top_u());
        let local = ((p - o) / lay.scale).to_pos2();
        if local.x >= 0.0 && local.x <= PANEL_W {
            hit.device = Some(d.id);
            hit.port = port_at(d.model(), face, local);
        }
    }
    let _ = app;
    Some(hit)
}

fn port_screen(lay: &Layout, rack: &Rack, r: PortRef) -> Option<(Face, Pos2)> {
    let d = rack.devices.iter().find(|d| d.id == r.device)?;
    let pd = d.model().ports.get(r.port as usize)?;
    let o = lay.device_origin(pd.face, d.top_u());
    Some((pd.face, o + pd.rect.center().to_vec2() * lay.scale))
}

pub fn ui(app: &mut App, ui: &mut Ui) {
    let Some(rack) = app.project.rack(app.rack_id).cloned() else {
        ui.label("Aucune baie.");
        return;
    };
    let avail = ui.available_rect_before_wrap();
    let total_mm = vec2(
        2.0 * (FRAME_W + GUTTER) + COL_GAP,
        rack.height_u as f32 * U_MM + 2.0 * TOP + 60.0,
    );
    let fit = (avail.width() / total_mm.x).min((avail.height() - 72.0).max(100.0) / total_mm.y);
    let scale = (fit * app.v2d.zoom).max(0.05);
    let size = total_mm * scale + vec2(0.0, 72.0);

    egui::ScrollArea::both()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let (resp, painter) =
                ui.allocate_painter(size.max(avail.size()), Sense::click_and_drag());
            let base = resp.rect.min
                + vec2(
                    ((resp.rect.width() - total_mm.x * scale) / 2.0).max(0.0),
                    64.0,
                );
            let lay = Layout {
                scale,
                origin: [base, base + vec2((FRAME_W + GUTTER + COL_GAP) * scale, 0.0)],
                height_u: rack.height_u,
            };

            draw_frames(&painter, &lay, &rack);
            if app.v2d.show_photo
                && let Some((tex, uv)) = app.photo.overlay()
            {
                let top = lay.device_origin(Face::Front, rack.height_u);
                let r =
                    Rect::from_min_size(top, vec2(PANEL_W, rack.height_u as f32 * U_MM) * scale);
                painter.image(tex, r, uv, Color32::from_white_alpha(app.v2d.photo_alpha));
            }

            let pointer = resp.hover_pos();
            let hit = pointer.and_then(|p| hit_test(app, &rack, &lay, p));

            // Appareils.
            for d in &rack.devices {
                let m = d.model();
                let dragging = app.v2d.drag.map(|(id, _)| id) == Some(d.id);
                for face in [Face::Front, Face::Rear] {
                    let origin = lay.device_origin(face, d.top_u());
                    let mapper = Affine { origin, scale };
                    let cables = &app.project.cables;
                    let marker = |i: usize| {
                        let pr = PortRef {
                            device: d.id,
                            port: i as u16,
                        };
                        cables.iter().find(|c| c.touches(pr)).map(|c| c.color.rgb())
                    };
                    let highlight = match (&hit, app.pending_port) {
                        (_, Some(pp))
                            if pp.device == d.id
                                && m.ports.get(pp.port as usize).map(|x| x.face) == Some(face) =>
                        {
                            Some(pp.port as usize)
                        }
                        (Some(h), _) if h.device == Some(d.id) && h.face == face => h.port,
                        _ => None,
                    };
                    draw_face(
                        &painter,
                        &mapper,
                        m,
                        face,
                        &FaceStyle {
                            port_marker: &marker,
                            highlight_port: highlight,
                        },
                    );
                    let rect = Rect::from_min_size(origin, vec2(PANEL_W, m.face_height()) * scale);
                    if app.selected == Some(d.id) {
                        painter.rect_stroke(
                            rect,
                            CornerRadius::same(2),
                            Stroke::new(2.5, Color32::from_rgb(255, 190, 40)),
                            StrokeKind::Outside,
                        );
                    }
                    if dragging {
                        painter.rect_filled(
                            rect,
                            CornerRadius::ZERO,
                            Color32::from_black_alpha(120),
                        );
                    }
                    // Nom à droite de la face avant, en marge.
                    if face == Face::Front && scale > 0.18 {
                        painter.text(
                            rect.right_center() + vec2(6.0, 0.0),
                            Align2::LEFT_CENTER,
                            &d.name,
                            FontId::proportional((11.0 * scale / 0.4).clamp(9.0, 14.0)),
                            ui.visuals().text_color(),
                        );
                    }
                }
            }

            // Cordons dessinés quand les deux bouts sont sur la même face.
            if app.v2d.show_cables {
                for c in &app.project.cables {
                    if c.kind == CableKind::Power && !app.v2d.show_power {
                        continue;
                    }
                    let (Some((fa, a)), Some((fb, b))) =
                        (port_screen(&lay, &rack, c.a), port_screen(&lay, &rack, c.b))
                    else {
                        continue;
                    };
                    if fa != fb {
                        continue;
                    }
                    // Cordon court : arc léger ; long : sortie par le côté le plus proche.
                    let dy = (a.y - b.y).abs();
                    let side = if (a.x + b.x) / 2.0 < lay.panel_x(fa) + PANEL_W * scale / 2.0 {
                        -1.0
                    } else {
                        1.0
                    };
                    let bend = if dy < 3.0 * U_MM * scale {
                        vec2(0.0, 12.0 * scale)
                    } else {
                        vec2(side * (dy * 0.25).min(140.0 * scale), 20.0 * scale)
                    };
                    let selected = app.selected_cable == Some(c.id);
                    let w = if selected {
                        4.0
                    } else {
                        (1.6 * scale / 0.4).clamp(1.0, 2.5)
                    };
                    let col = c.color.rgb();
                    if selected {
                        let halo = CubicBezierShape::from_points_stroke(
                            [a, a + bend, b + bend, b],
                            false,
                            Color32::TRANSPARENT,
                            Stroke::new(w + 3.0, Color32::from_rgb(255, 230, 0)),
                        );
                        painter.add(halo);
                    }
                    painter.add(CubicBezierShape::from_points_stroke(
                        [a, a + bend, b + bend, b],
                        false,
                        Color32::TRANSPARENT,
                        Stroke::new(w, col),
                    ));
                }
            }

            // Port en attente : élastique jusqu'au pointeur.
            if let (Some(pp), Some(ptr)) = (app.pending_port, pointer)
                && let Some((_, a)) = port_screen(&lay, &rack, pp)
            {
                painter.line_segment([a, ptr], Stroke::new(2.0, Color32::from_rgb(255, 220, 0)));
            }

            // Fantôme de dépose (palette ou déplacement).
            let palette = resp.dnd_hover_payload::<DragPayload>();
            let ghost: Option<(u8, Option<Id>)> = if let Some(pl) = palette.as_deref() {
                match pl {
                    DragPayload::Model(k) => Some((catalog::get(k).height_u, None)),
                }
            } else {
                app.v2d.drag.and_then(|(id, _)| {
                    rack.devices
                        .iter()
                        .find(|d| d.id == id)
                        .map(|d| (d.model().height_u, Some(id)))
                })
            };
            if let (Some((h, ignore)), Some(ptr)) = (ghost, pointer)
                && let Some(face) = lay.face_at(ptr)
            {
                let grab = app.v2d.drag.map(|(_, g)| g);
                let u = target_u(&lay, face, ptr.y, h, grab);
                let ok = rack.is_free(u.max(1) as u8, h, ignore) && u >= 1;
                let top = (u + h as i32 - 1).clamp(1, rack.height_u as i32) as u8;
                let r = Rect::from_min_size(
                    lay.device_origin(face, top),
                    vec2(PANEL_W, h as f32 * U_MM) * scale,
                );
                let col = if ok {
                    Color32::from_rgb(60, 200, 90)
                } else {
                    Color32::from_rgb(230, 60, 60)
                };
                painter.rect(
                    r,
                    CornerRadius::same(2),
                    col.gamma_multiply(0.25),
                    Stroke::new(2.0, col),
                    StrokeKind::Inside,
                );
                painter.text(
                    r.left_center() - vec2(4.0, 0.0),
                    Align2::RIGHT_CENTER,
                    format!("U{u}"),
                    FontId::proportional(12.0),
                    col,
                );
            }

            // --- Interactions ---
            if let Some(pl) = resp.dnd_release_payload::<DragPayload>()
                && let (DragPayload::Model(key), Some(ptr)) = (&*pl, pointer)
                && let Some(face) = lay.face_at(ptr)
            {
                let h = catalog::get(key).height_u;
                let u = target_u(&lay, face, ptr.y, h, None);
                if u >= 1 {
                    app.checkpoint();
                    match app.project.add_device(app.rack_id, key, u as u8) {
                        Some(id) => {
                            app.selected = Some(id);
                            app.notify(format!("{} posé en U{u}", catalog::get(key).name));
                        }
                        None => app.notify("Emplacement occupé ou hors baie".to_string()),
                    }
                }
            }

            if resp.drag_started()
                && let Some(Hit {
                    device: Some(id),
                    port: None,
                    face,
                    ..
                }) = &hit
                && let (Some(d), Some(ptr)) = (rack.devices.iter().find(|d| d.id == *id), pointer)
            {
                // Décalage de prise en U, pour que l'appareil ne « saute » pas.
                let bottom_y =
                    lay.device_origin(*face, d.top_u()).y + d.model().face_height() * scale;
                let grab = (bottom_y - ptr.y) / (U_MM * scale);
                app.v2d.drag = Some((*id, grab));
                app.selected = Some(*id);
            }
            if resp.drag_stopped()
                && let (Some((id, grab)), Some(ptr)) = (app.v2d.drag.take(), pointer)
                && let (Some(face), Some(d)) =
                    (lay.face_at(ptr), rack.devices.iter().find(|d| d.id == id))
            {
                let u = target_u(&lay, face, ptr.y, d.model().height_u, Some(grab));
                if u >= 1 && u as u8 != d.u {
                    app.checkpoint();
                    if app.project.move_device(id, app.rack_id, u as u8) {
                        app.notify(format!("{} déplacé en U{u}", d.name));
                    } else {
                        app.undo_discard();
                        app.notify("Emplacement occupé".to_string());
                    }
                }
            }

            if resp.clicked() {
                match &hit {
                    Some(Hit {
                        device: Some(id),
                        port: Some(port),
                        ..
                    }) => {
                        let pr = PortRef {
                            device: *id,
                            port: *port as u16,
                        };
                        click_port(app, pr);
                    }
                    Some(Hit {
                        device: Some(id), ..
                    }) => {
                        app.selected = Some(*id);
                        app.selected_cable = None;
                    }
                    _ => {
                        app.selected = None;
                        app.selected_cable = None;
                        app.pending_port = None;
                    }
                }
            }

            // Infobulle de port.
            if let Some(Hit {
                device: Some(id),
                port: Some(port),
                ..
            }) = &hit
            {
                let pr = PortRef {
                    device: *id,
                    port: *port as u16,
                };
                let text = port_tooltip(&app.project, pr);
                resp.clone().on_hover_ui_at_pointer(|ui| {
                    ui.label(text);
                });
            } else if let Some(Hit {
                device: Some(id), ..
            }) = &hit
                && app.v2d.drag.is_none()
                && let Some(d) = app.project.device(*id)
            {
                let t = format!("{}\n{}\nU{}–U{}", d.name, d.model().name, d.u, d.top_u());
                resp.clone().on_hover_ui_at_pointer(|ui| {
                    ui.label(t);
                });
            }
        });
}

/// U cible (bas de l'appareil) pour un pointeur à `y`. `grab` : distance
/// (en U) entre le pointeur et le bas de l'appareil saisi ; sinon centré.
fn target_u(lay: &Layout, face: Face, y: f32, h: u8, grab: Option<f32>) -> i32 {
    let from_top = (y - lay.interior_top(face)) / (U_MM * lay.scale);
    let from_bottom = lay.height_u as f32 - from_top;
    match grab {
        Some(g) => (from_bottom - g).round() as i32 + 1,
        None => from_bottom.floor() as i32 + 1 - (h as i32 - 1) / 2,
    }
}

pub fn click_port(app: &mut App, pr: PortRef) {
    match app.pending_port.take() {
        Some(first) if first == pr => {}
        Some(first) => {
            app.checkpoint();
            match app.project.connect(first, pr) {
                Ok(id) => {
                    app.selected_cable = Some(id);
                    let c = app.project.cables.iter().find(|c| c.id == id).unwrap();
                    app.notify(format!(
                        "Cordon {} : {} ↔ {} ({}, {} m)",
                        c.label,
                        app.project.port_name(first),
                        app.project.port_name(pr),
                        c.color.label(),
                        c.length_m
                    ));
                }
                Err(e) => {
                    app.undo_discard();
                    app.notify(e);
                }
            }
        }
        None => {
            if let Some(c) = app.project.cable_on(pr) {
                app.selected_cable = Some(c.id);
                app.notify(format!(
                    "{} est relié à {}",
                    app.project.port_name(pr),
                    app.project.port_name(c.other(pr))
                ));
            } else {
                app.pending_port = Some(pr);
                app.notify(format!(
                    "{} : choisis le second port (Échap pour annuler)",
                    app.project.port_name(pr)
                ));
            }
        }
    }
}

pub fn port_tooltip(p: &Project, pr: PortRef) -> String {
    let Some(d) = p.device(pr.device) else {
        return String::new();
    };
    let Some(pd) = d.model().ports.get(pr.port as usize) else {
        return String::new();
    };
    let mut s = format!("{} — {}\n{}", d.name, pd.name, pd.kind.label());
    if let Some(cfg) = d.ports.get(&pr.port) {
        if cfg.mode != PortMode::Unset {
            s += &format!("\n{}", cfg.mode.summary());
        }
        if !cfg.description.is_empty() {
            s += &format!("\n« {} »", cfg.description);
        }
    }
    match p.cable_on(pr) {
        Some(c) => {
            s += &format!(
                "\n{} → {}\n{} {} {} m",
                c.label,
                p.port_name(c.other(pr)),
                c.kind.label(),
                c.color.label(),
                c.length_m
            )
        }
        None => s += "\nLibre",
    }
    s
}

fn draw_frames(painter: &egui::Painter, lay: &Layout, rack: &Rack) {
    use crate::ui::theme;
    let s = lay.scale;
    for face in [Face::Front, Face::Rear] {
        let col = lay.column_rect(face);
        // Châssis : carte arrondie, légère ombre.
        painter.rect_filled(
            col.translate(vec2(0.0, 4.0)).expand(2.0),
            CornerRadius::same(12),
            Color32::from_black_alpha(70),
        );
        painter.rect_filled(col, CornerRadius::same(10), theme::SURFACE);
        painter.rect_stroke(
            col,
            CornerRadius::same(10),
            Stroke::new(1.0, theme::BORDER),
            StrokeKind::Inside,
        );
        let interior = Rect::from_min_size(
            pos2(lay.panel_x(face), lay.interior_top(face)),
            vec2(PANEL_W, rack.height_u as f32 * U_MM) * s,
        );
        painter.rect_filled(
            interior,
            CornerRadius::same(2),
            Color32::from_rgb(0x0C, 0x0D, 0x0F),
        );
        // Séparation discrète des U vides.
        for u in 1..rack.height_u {
            let y = interior.top() + u as f32 * U_MM * s;
            painter.line_segment(
                [pos2(interior.left(), y), pos2(interior.right(), y)],
                Stroke::new(1.0, Color32::from_rgb(0x17, 0x19, 0x1C)),
            );
        }
        // Montants perforés.
        for x in [interior.left(), interior.right() - catalog::EAR_W * s] {
            let rail = Rect::from_min_size(
                pos2(x, interior.top()),
                vec2(catalog::EAR_W * s, interior.height()),
            );
            painter.rect_filled(
                rail,
                CornerRadius::ZERO,
                Color32::from_rgb(0x4A, 0x4F, 0x56),
            );
        }
        for u in 1..=rack.height_u {
            let y = interior.top() + (rack.height_u - u) as f32 * U_MM * s;
            for x in [interior.left(), interior.right() - catalog::EAR_W * s] {
                for k in [0.25, 0.5, 0.75] {
                    let hole = Rect::from_center_size(
                        pos2(x + catalog::EAR_W * s / 2.0, y + U_MM * s * k),
                        vec2(5.0, 5.0) * s,
                    );
                    painter.rect_filled(
                        hole,
                        CornerRadius::same(1),
                        Color32::from_rgb(0x1A, 0x1C, 0x1F),
                    );
                }
            }
            if s * U_MM > 9.0 || u % 5 == 0 || u == 1 {
                painter.text(
                    pos2(col.left() + 14.0 * s + 8.0, y + U_MM * s / 2.0),
                    Align2::CENTER_CENTER,
                    format!("{u}"),
                    FontId::monospace((U_MM * s * 0.5).clamp(8.0, 11.0)),
                    theme::TEXT_3,
                );
            }
        }
        painter.text(
            col.center_top() + vec2(0.0, TOP * s * 0.5),
            Align2::CENTER_CENTER,
            format!("{}  ·  {}", rack.name, face.label()),
            FontId::new((TOP * s * 0.42).clamp(11.0, 14.0), theme::semibold()),
            theme::TEXT_2,
        );
        painter.text(
            col.center_bottom() - vec2(0.0, TOP * s * 0.5),
            Align2::CENTER_CENTER,
            format!(
                "{}U  ·  {} × {} mm",
                rack.height_u, rack.width_mm, rack.depth_mm
            ),
            FontId::proportional((TOP * s * 0.36).clamp(10.0, 12.0)),
            theme::TEXT_3,
        );
    }
}
