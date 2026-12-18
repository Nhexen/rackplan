//! Dessin d'une face d'appareil, commun aux vues 2D et 3D.
//!
//! La face est décrite en mm dans son propre repère ; un `FaceMapper` projette
//! ces points à l'écran (affine en 2D, perspective en 3D). Les rectangles sont
//! projetés coin par coin, ce qui donne des quadrilatères corrects dans les
//! deux cas.

use crate::catalog::{BODY_W, DeviceModel, Elem, Face, PANEL_W};
use egui::{Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};

pub trait FaceMapper {
    fn map(&self, p: Pos2) -> Pos2;
    /// Pixels écran par mm, approximatif (sert au niveau de détail).
    fn px_per_mm(&self) -> f32;
    /// Multiplicateur d'éclairage (1 = plein jour).
    fn shade(&self) -> f32 {
        1.0
    }
    /// Le texte n'est lisible que si la face est vue de face.
    fn draws_text(&self) -> bool {
        false
    }
}

/// Projection 2D : origine écran + échelle.
pub struct Affine {
    pub origin: Pos2,
    pub scale: f32,
}

impl FaceMapper for Affine {
    fn map(&self, p: Pos2) -> Pos2 {
        self.origin + p.to_vec2() * self.scale
    }
    fn px_per_mm(&self) -> f32 {
        self.scale
    }
    fn draws_text(&self) -> bool {
        true
    }
}

pub fn shade(c: Color32, k: f32) -> Color32 {
    let f = |x: u8| ((x as f32 * k).clamp(0.0, 255.0)) as u8;
    Color32::from_rgba_unmultiplied(f(c.r()), f(c.g()), f(c.b()), c.a())
}

pub fn quad(m: &dyn FaceMapper, r: Rect) -> Vec<Pos2> {
    vec![
        m.map(r.left_top()),
        m.map(r.right_top()),
        m.map(r.right_bottom()),
        m.map(r.left_bottom()),
    ]
}

fn fill_rect(
    painter: &Painter,
    m: &dyn FaceMapper,
    r: Rect,
    fill: Color32,
    stroke: Option<Color32>,
) {
    let k = m.shade();
    let stroke = match stroke {
        Some(c) if m.px_per_mm() > 0.8 => Stroke::new(1.0, shade(c, k)),
        _ => Stroke::NONE,
    };
    painter.add(Shape::convex_polygon(quad(m, r), shade(fill, k), stroke));
}

pub struct FaceStyle<'a> {
    /// Couleur d'un marqueur à poser sous chaque port (câble branché).
    pub port_marker: &'a dyn Fn(usize) -> Option<Color32>,
    /// Port à mettre en évidence (survol / sélection).
    pub highlight_port: Option<usize>,
}

/// Dessine le fond et le détail d'une face.
pub fn draw_face(
    painter: &Painter,
    m: &dyn FaceMapper,
    model: &DeviceModel,
    face: Face,
    style: &FaceStyle,
) {
    let h = model.face_height();
    let k = m.shade();
    let lod = m.px_per_mm();
    // Fond : façade 19" complète à l'avant, corps seul à l'arrière.
    let bg = match face {
        Face::Front => Rect::from_min_size(Pos2::ZERO, vec2(PANEL_W, h)),
        Face::Rear => Rect::from_min_size(pos2((PANEL_W - BODY_W) / 2.0, 0.0), vec2(BODY_W, h)),
    }
    .shrink2(vec2(0.0, 0.4));
    let base = if face == Face::Front {
        model.panel
    } else {
        model.body
    };
    fill_rect(painter, m, bg, base, None);
    if lod < 0.25 {
        return;
    }
    for e in model.elems(face) {
        match e {
            Elem::Rect { r, fill, stroke } => fill_rect(painter, m, *r, *fill, *stroke),
            Elem::Vents { r, pitch } => {
                let dark = shade(Color32::from_rgb(18, 18, 20), k);
                if lod * pitch < 4.0 {
                    painter.add(Shape::convex_polygon(
                        quad(m, *r),
                        shade(Color32::from_rgb(30, 31, 34), k),
                        Stroke::NONE,
                    ));
                } else {
                    // Rangées de fentes en quinconce.
                    let mut y = r.top() + pitch / 2.0;
                    let mut row = 0;
                    while y < r.bottom() - 1.0 {
                        let off = if row % 2 == 0 { 0.0 } else { pitch / 2.0 };
                        let mut x = r.left() + pitch / 2.0 + off;
                        while x < r.right() - 1.0 {
                            let hole = Rect::from_center_size(
                                pos2(x, y),
                                vec2(pitch * 0.55, pitch * 0.55),
                            );
                            painter.add(Shape::convex_polygon(quad(m, hole), dark, Stroke::NONE));
                            x += pitch;
                        }
                        y += pitch * 0.85;
                        row += 1;
                    }
                }
            }
            Elem::Bay { r } => {
                fill_rect(
                    painter,
                    m,
                    *r,
                    Color32::from_rgb(70, 72, 78),
                    Some(Color32::from_rgb(25, 25, 28)),
                );
                // Poignée et LED d'activité.
                let vertical = r.height() > r.width();
                let handle = if vertical {
                    Rect::from_min_size(
                        r.min + vec2(r.width() * 0.2, r.height() * 0.62),
                        vec2(r.width() * 0.6, r.height() * 0.3),
                    )
                } else {
                    Rect::from_min_size(
                        r.min + vec2(r.width() * 0.55, r.height() * 0.2),
                        vec2(r.width() * 0.4, r.height() * 0.6),
                    )
                };
                fill_rect(painter, m, handle, Color32::from_rgb(150, 152, 158), None);
                if lod > 0.6 {
                    let grid = Rect::from_min_size(
                        r.min + vec2(2.0, 2.0),
                        if vertical {
                            vec2(r.width() - 4.0, r.height() * 0.55)
                        } else {
                            vec2(r.width() * 0.5, r.height() - 4.0)
                        },
                    );
                    painter.add(Shape::convex_polygon(
                        quad(m, grid),
                        shade(Color32::from_rgb(40, 41, 45), k),
                        Stroke::NONE,
                    ));
                    let led = if vertical {
                        pos2(r.center().x, r.top() + 2.5)
                    } else {
                        pos2(r.right() - 3.0, r.top() + 3.0)
                    };
                    led_dot(painter, m, led, Color32::from_rgb(70, 220, 90));
                }
            }
            Elem::Led { c, color } => led_dot(painter, m, *c, *color),
            Elem::Screen { r } => {
                fill_rect(
                    painter,
                    m,
                    *r,
                    Color32::from_rgb(20, 60, 70),
                    Some(Color32::from_rgb(10, 10, 10)),
                );
                if lod > 0.8 {
                    for i in 0..3 {
                        let line = Rect::from_min_size(
                            r.min + vec2(5.0, 6.0 + i as f32 * 9.0),
                            vec2(r.width() * 0.6, 2.5),
                        );
                        fill_rect(painter, m, line, Color32::from_rgb(120, 230, 240), None);
                    }
                }
            }
            Elem::Brush { r } => {
                fill_rect(painter, m, *r, Color32::from_rgb(12, 12, 12), None);
                if lod > 0.8 {
                    let mid = r.center().y;
                    let a = m.map(pos2(r.left(), mid));
                    let b = m.map(pos2(r.right(), mid));
                    painter.line_segment(
                        [a, b],
                        Stroke::new(1.0, shade(Color32::from_rgb(60, 60, 60), k)),
                    );
                }
            }
            Elem::Text { pos, text, size } => {
                if m.draws_text() && lod * size > 6.0 {
                    painter.text(
                        m.map(*pos),
                        egui::Align2::CENTER_CENTER,
                        text,
                        FontId::proportional(lod * size),
                        Color32::from_gray(225),
                    );
                }
            }
        }
    }
    // Marqueurs de câbles et port en évidence.
    for (i, pd) in model.ports_on(face) {
        if let Some(c) = (style.port_marker)(i) {
            let r = pd.rect;
            let strip = Rect::from_min_max(pos2(r.left(), r.bottom() - r.height() * 0.3), r.max);
            fill_rect(painter, m, strip, c, None);
        }
        if style.highlight_port == Some(i) {
            painter.add(Shape::closed_line(
                quad(m, pd.rect.expand(1.0)),
                Stroke::new(2.0, Color32::from_rgb(255, 220, 0)),
            ));
        }
    }
}

fn led_dot(painter: &Painter, m: &dyn FaceMapper, c: Pos2, color: Color32) {
    if m.px_per_mm() < 0.4 {
        return;
    }
    let r = Rect::from_center_size(c, vec2(2.6, 2.6));
    painter.add(Shape::convex_polygon(quad(m, r), color, Stroke::NONE));
}

/// Port de la face situé sous le point `p` (mm, repère de la face).
pub fn port_at(model: &DeviceModel, face: Face, p: Pos2) -> Option<usize> {
    model
        .ports_on(face)
        .find(|(_, pd)| pd.rect.expand(1.0).contains(p))
        .map(|(i, _)| i)
}
