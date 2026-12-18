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
    /// Face visée pour une dépose : la colonne la plus proche horizontalement,
    /// avec une marge d'un U au-dessus et en dessous du cadre.
    fn drop_face(&self, p: Pos2) -> Option<Face> {
        let front = self.column_rect(Face::Front);
        let rear = self.column_rect(Face::Rear);
        let mid = (front.right() + rear.left()) / 2.0;
        let face = if p.x < mid { Face::Front } else { Face::Rear };
        let col = self
            .column_rect(face)
            .expand2(vec2(GUTTER * self.scale * 3.0, U_MM * self.scale));
        col.contains(p).then_some(face)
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

            // Position du curseur sur le canevas, y compris pendant un glisser venu
            // du catalogue (où `hover_pos` ne la donne pas).
            let pointer = ui
                .ctx()
                .pointer_latest_pos()
                .filter(|p| resp.rect.contains(*p) && ui.clip_rect().contains(*p));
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
                    let accent = crate::ui::theme::ACCENT;
                    if app.selected == Some(d.id) {
                        painter.rect_stroke(
                            rect.expand(3.0),
                            CornerRadius::same(4),
                            Stroke::new(4.0, accent.gamma_multiply(0.25)),
                            StrokeKind::Outside,
                        );
                        painter.rect_stroke(
                            rect,
                            CornerRadius::same(2),
                            Stroke::new(2.0, accent),
                            StrokeKind::Outside,
                        );
                    } else if hit.as_ref().is_some_and(|h| h.device == Some(d.id))
                        && app.v2d.drag.is_none()
                    {
                        painter.rect_stroke(
                            rect,
                            CornerRadius::same(2),
                            Stroke::new(1.0, Color32::from_white_alpha(90)),
                            StrokeKind::Outside,
                        );
                    }
                    // Pulsation à la pose.
                    if let Some((fid, t0)) = app.v2d.flash
                        && fid == d.id
                    {
                        let t = (ui.ctx().input(|i| i.time) - t0) as f32 / 0.7;
                        if t < 1.0 {
                            let e = 1.0 - (1.0 - t).powi(3);
                            painter.rect_stroke(
                                rect.expand(2.0 + 10.0 * e),
                                CornerRadius::same(4),
                                Stroke::new(2.0, accent.gamma_multiply(1.0 - t)),
                                StrokeKind::Outside,
                            );
                            painter.rect_filled(
                                rect,
                                CornerRadius::ZERO,
                                Color32::from_white_alpha((60.0 * (1.0 - t)) as u8),
                            );
                            ui.ctx().request_repaint();
                        }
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
                        use crate::ui::theme;
                        let size = (11.0 * scale / 0.4).clamp(9.0, 14.0);
                        let passive =
                            matches!(m.role, catalog::Role::Blank | catalog::Role::CableManager);
                        let x = rect.right() + 8.0;
                        let two_lines = !passive && rect.height() > size * 2.6;
                        let y = if two_lines {
                            rect.center().y - size * 0.6
                        } else {
                            rect.center().y
                        };
                        painter.text(
                            pos2(x, y),
                            Align2::LEFT_CENTER,
                            theme::category_icon(m.category),
                            FontId::proportional(size),
                            if passive {
                                theme::TEXT_3
                            } else {
                                theme::ACCENT
                            },
                        );
                        painter.text(
                            pos2(x + size * 1.5, y),
                            Align2::LEFT_CENTER,
                            &d.name,
                            FontId::proportional(size),
                            if passive { theme::TEXT_3 } else { theme::TEXT },
                        );
                        if two_lines {
                            painter.text(
                                pos2(x + size * 1.5, y + size * 1.2),
                                Align2::LEFT_CENTER,
                                m.name,
                                FontId::proportional(size * 0.85),
                                theme::TEXT_3,
                            );
                        }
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

            // Placement visé (palette ou déplacement) : U calé sur l'emplacement
            // libre le plus proche, colonne tolérante.
            let palette = resp.dnd_hover_payload::<DragPayload>();
            let moving: Option<(&'static catalog::DeviceModel, Option<Id>, Option<f32>)> =
                if let Some(pl) = palette.as_deref() {
                    match pl {
                        DragPayload::Model(k) => Some((catalog::get(k), None, None)),
                    }
                } else {
                    app.v2d.drag.and_then(|(id, g)| {
                        rack.devices
                            .iter()
                            .find(|d| d.id == id)
                            .map(|d| (d.model(), Some(id), Some(g)))
                    })
                };
            let placement = match (moving, pointer) {
                (Some((m, ignore, grab)), Some(ptr)) => lay.drop_face(ptr).map(|face| {
                    let raw = target_u(&lay, face, ptr.y, m.height_u, grab);
                    let snapped = snap_u(&rack, raw, m.height_u, ignore);
                    (face, m, ignore, snapped, raw)
                }),
                _ => None,
            };
            if let Some((face, m, _, snapped, raw)) = placement {
                let h = m.height_u;
                let ok = snapped.is_some();
                let u = snapped
                    .map(|u| u as i32)
                    .unwrap_or(raw)
                    .clamp(1, rack.height_u as i32);
                let top = (u + h as i32 - 1).min(rack.height_u as i32) as u8;
                let target = lay.device_origin(face, top);
                // Glissement doux du fantôme d'un U à l'autre.
                let ctx = ui.ctx();
                let gy = ctx.animate_value_with_time(egui::Id::unique("ghost_y"), target.y, 0.07);
                let origin = pos2(target.x, gy);
                let r = Rect::from_min_size(origin, vec2(PANEL_W, h as f32 * U_MM) * scale);
                let col = if ok {
                    crate::ui::theme::ACCENT
                } else {
                    crate::ui::theme::DANGER
                };
                let mut ghost = painter.clone();
                ghost.multiply_opacity(0.7);
                let mapper = crate::render::face::Affine { origin, scale };
                let none = |_: usize| None;
                crate::render::face::draw_face(
                    &ghost,
                    &mapper,
                    m,
                    face,
                    &crate::render::face::FaceStyle {
                        port_marker: &none,
                        highlight_port: None,
                    },
                );
                painter.rect(
                    r.expand(1.5),
                    CornerRadius::same(3),
                    col.gamma_multiply(0.12),
                    Stroke::new(2.0, col),
                    StrokeKind::Outside,
                );
                let label = if ok {
                    if h > 1 {
                        format!("U{u}–U{}", u + h as i32 - 1)
                    } else {
                        format!("U{u}")
                    }
                } else {
                    "Pas de place ici".to_string()
                };
                let galley =
                    painter.layout_no_wrap(label, FontId::proportional(12.0), Color32::WHITE);
                let pill = Rect::from_min_size(
                    pos2(r.left() - galley.size().x - 22.0, r.center().y - 10.0),
                    vec2(galley.size().x + 14.0, 20.0),
                );
                painter.rect_filled(pill, CornerRadius::same(10), col);
                painter.galley(
                    pill.min + vec2(7.0, (20.0 - galley.size().y) / 2.0),
                    galley,
                    Color32::WHITE,
                );
                ctx.request_repaint();
            }

            // --- Interactions ---
            if let Some(pl) = resp.dnd_release_payload::<DragPayload>()
                && let DragPayload::Model(key) = &*pl
            {
                match placement.and_then(|p| p.3) {
                    Some(u) => {
                        app.checkpoint();
                        if let Some(id) = app.project.add_device(app.rack_id, key, u) {
                            app.selected = Some(id);
                            app.v2d.flash = Some((id, ui.ctx().input(|i| i.time)));
                            app.notify(format!("{} posé en U{u}", catalog::get(key).name));
                        }
                    }
                    None => app.notify("Pas de place à cet endroit".to_string()),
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
                && let Some((id, _)) = app.v2d.drag.take()
                && let Some(d) = rack.devices.iter().find(|d| d.id == id)
            {
                match placement.and_then(|p| p.3) {
                    Some(u) if u != d.u => {
                        app.checkpoint();
                        if app.project.move_device(id, app.rack_id, u) {
                            app.v2d.flash = Some((id, ui.ctx().input(|i| i.time)));
                            app.notify(format!("{} déplacé en U{u}", d.name));
                        } else {
                            app.undo_discard();
                        }
                    }
                    Some(_) => {}
                    None => app.notify("Emplacement occupé".to_string()),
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
/// U libre le plus proche de `raw` (à 4 U près) pour un appareil de `h` U.
fn snap_u(rack: &Rack, raw: i32, h: u8, ignore: Option<Id>) -> Option<u8> {
    let max = rack.height_u as i32 - h as i32 + 1;
    if max < 1 {
        return None;
    }
    let raw = raw.clamp(1, max);
    (0..=4)
        .flat_map(|d| [raw - d, raw + d])
        .find(|&u| (1..=max).contains(&u) && rack.is_free(u as u8, h, ignore))
        .map(|u| u as u8)
}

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
