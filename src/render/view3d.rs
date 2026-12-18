//! Vue 3D logicielle : caméra orbitale et algorithme du peintre.
//!
//! Volontairement sans GPU dédié : quelques centaines de polygones convexes
//! triés par profondeur suffisent pour une baie, et le rendu reste identique
//! sur toutes les machines. Les façades reprennent le dessin du catalogue via
//! un `FaceMapper` en perspective.

use super::face::{FaceMapper, FaceStyle, draw_face, shade};
use crate::app::App;
use crate::catalog::{BODY_W, Face, PANEL_W, U_MM};
use crate::model::*;
use egui::{Color32, Pos2, Rect, Sense, Shape, Stroke, Ui, pos2, vec2};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct V3(pub f32, pub f32, pub f32);

impl V3 {
    fn add(self, o: V3) -> V3 {
        V3(self.0 + o.0, self.1 + o.1, self.2 + o.2)
    }
    fn sub(self, o: V3) -> V3 {
        V3(self.0 - o.0, self.1 - o.1, self.2 - o.2)
    }
    fn mul(self, k: f32) -> V3 {
        V3(self.0 * k, self.1 * k, self.2 * k)
    }
    fn dot(self, o: V3) -> f32 {
        self.0 * o.0 + self.1 * o.1 + self.2 * o.2
    }
    fn cross(self, o: V3) -> V3 {
        V3(
            self.1 * o.2 - self.2 * o.1,
            self.2 * o.0 - self.0 * o.2,
            self.0 * o.1 - self.1 * o.0,
        )
    }
    fn norm(self) -> V3 {
        let l = self.dot(self).sqrt().max(1e-6);
        self.mul(1.0 / l)
    }
}

#[derive(Clone, Debug)]
pub struct Camera {
    pub yaw: f32,
    pub pitch: f32,
    pub dist: f32,
    pub target: V3,
    pub fov_y: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            yaw: -0.55,
            pitch: 0.25,
            dist: 3600.0,
            target: V3(300.0, 950.0, 500.0),
            fov_y: 0.75,
        }
    }
}

pub struct View3dState {
    pub cam: Camera,
    pub show_cables: bool,
    pub show_power: bool,
    pub side_panels: bool,
    pub explode: bool,
}

impl Default for View3dState {
    fn default() -> Self {
        Self {
            cam: Camera::default(),
            show_cables: true,
            show_power: true,
            side_panels: false,
            explode: false,
        }
    }
}

struct Proj {
    eye: V3,
    r: V3,
    u: V3,
    f: V3,
    center: Pos2,
    focal: f32,
}

const NEAR: f32 = 50.0;

impl Proj {
    fn new(cam: &Camera, viewport: Rect) -> Self {
        let dir = V3(
            cam.yaw.sin() * cam.pitch.cos(),
            cam.pitch.sin(),
            -cam.yaw.cos() * cam.pitch.cos(),
        );
        let eye = cam.target.add(dir.mul(cam.dist));
        let f = cam.target.sub(eye).norm();
        let r = V3(0.0, 1.0, 0.0).cross(f).norm();
        let u = f.cross(r);
        let focal = viewport.height() / 2.0 / (cam.fov_y / 2.0).tan();
        Self {
            eye,
            r,
            u,
            f,
            center: viewport.center(),
            focal,
        }
    }
    fn view(&self, p: V3) -> V3 {
        let d = p.sub(self.eye);
        V3(d.dot(self.r), d.dot(self.u), d.dot(self.f))
    }
    fn screen(&self, p: V3) -> Option<Pos2> {
        let v = self.view(p);
        (v.2 > NEAR).then(|| {
            pos2(
                self.center.x + v.0 / v.2 * self.focal,
                self.center.y - v.1 / v.2 * self.focal,
            )
        })
    }
}

/// Repère d'une face de boîtier : coin haut-gauche + axes (mm).
#[derive(Clone, Copy)]
struct FaceFrame {
    origin: V3,
    ax: V3,
    ay: V3,
}

struct PerspMapper<'a> {
    proj: &'a Proj,
    frame: FaceFrame,
    k: f32,
    ppmm: f32,
}

impl FaceMapper for PerspMapper<'_> {
    fn map(&self, p: Pos2) -> Pos2 {
        let w = self
            .frame
            .origin
            .add(self.frame.ax.mul(p.x))
            .add(self.frame.ay.mul(p.y));
        self.proj.screen(w).unwrap_or(Pos2::ZERO)
    }
    fn px_per_mm(&self) -> f32 {
        self.ppmm
    }
    fn shade(&self) -> f32 {
        self.k
    }
}

enum Prim {
    Poly {
        pts: Vec<V3>,
        color: Color32,
        pick: Option<Id>,
    },
    Face {
        dev: Id,
        face: Face,
        frame: FaceFrame,
        normal: V3,
        pick: Id,
    },
    Seg {
        a: V3,
        b: V3,
        color: Color32,
        width: f32,
    },
}

struct Scene {
    prims: Vec<(f32, Prim)>,
}

const LIGHT: V3 = V3(-0.35, 0.75, -0.55);

fn lambert(n: V3) -> f32 {
    0.45 + 0.6 * n.dot(LIGHT.norm()).max(0.0)
}

impl Scene {
    fn push_poly(
        &mut self,
        proj: &Proj,
        pts: Vec<V3>,
        normal: V3,
        color: Color32,
        pick: Option<Id>,
        two_sided: bool,
    ) {
        let c = pts
            .iter()
            .fold(V3(0.0, 0.0, 0.0), |a, p| a.add(*p))
            .mul(1.0 / pts.len() as f32);
        let facing = normal.dot(proj.eye.sub(c));
        if facing <= 0.0 && !two_sided {
            return;
        }
        let depth = proj.view(c).2;
        let n = if facing < 0.0 {
            normal.mul(-1.0)
        } else {
            normal
        };
        let col = shade(color, lambert(n));
        self.prims.push((
            depth,
            Prim::Poly {
                pts,
                color: col,
                pick,
            },
        ));
    }

    #[allow(clippy::too_many_arguments)]
    /// Boîte alignée sur les axes ; `skip` = faces à ne pas générer (dessinées à part).
    fn push_box(
        &mut self,
        proj: &Proj,
        min: V3,
        max: V3,
        color: Color32,
        pick: Option<Id>,
        skip_front: bool,
        skip_rear: bool,
    ) {
        let V3(x0, y0, z0) = min;
        let V3(x1, y1, z1) = max;
        let faces: [(V3, [V3; 4], bool); 6] = [
            (
                V3(0.0, 0.0, -1.0),
                [
                    V3(x0, y1, z0),
                    V3(x1, y1, z0),
                    V3(x1, y0, z0),
                    V3(x0, y0, z0),
                ],
                skip_front,
            ),
            (
                V3(0.0, 0.0, 1.0),
                [
                    V3(x1, y1, z1),
                    V3(x0, y1, z1),
                    V3(x0, y0, z1),
                    V3(x1, y0, z1),
                ],
                skip_rear,
            ),
            (
                V3(-1.0, 0.0, 0.0),
                [
                    V3(x0, y1, z1),
                    V3(x0, y1, z0),
                    V3(x0, y0, z0),
                    V3(x0, y0, z1),
                ],
                false,
            ),
            (
                V3(1.0, 0.0, 0.0),
                [
                    V3(x1, y1, z0),
                    V3(x1, y1, z1),
                    V3(x1, y0, z1),
                    V3(x1, y0, z0),
                ],
                false,
            ),
            (
                V3(0.0, 1.0, 0.0),
                [
                    V3(x0, y1, z1),
                    V3(x1, y1, z1),
                    V3(x1, y1, z0),
                    V3(x0, y1, z0),
                ],
                false,
            ),
            (
                V3(0.0, -1.0, 0.0),
                [
                    V3(x0, y0, z0),
                    V3(x1, y0, z0),
                    V3(x1, y0, z1),
                    V3(x0, y0, z1),
                ],
                false,
            ),
        ];
        for (n, pts, skip) in faces {
            if !skip {
                self.push_poly(proj, pts.to_vec(), n, color, pick, false);
            }
        }
    }

    fn push_seg(&mut self, proj: &Proj, a: V3, b: V3, color: Color32, width: f32) {
        let depth = proj.view(a.add(b).mul(0.5)).2;
        // Léger biais pour passer devant la façade d'où sort le câble.
        self.prims
            .push((depth - 8.0, Prim::Seg { a, b, color, width }));
    }
}

/// Abscisse du bord gauche de la baie `i`.
fn rack_x(i: usize) -> f32 {
    i as f32 * RACK_PITCH_MM
}

fn build_scene(app: &App, proj: &Proj) -> Scene {
    let mut sc = Scene { prims: Vec::new() };
    let p = &app.project;
    let st = &app.v3d;
    for (ri, rack) in p.racks.iter().enumerate() {
        let x0 = rack_x(ri);
        let w = rack.width_mm;
        let d = rack.depth_mm;
        let h = rack.height_u as f32 * U_MM;
        let frame = Color32::from_rgb(40, 42, 46);
        let px = x0 + (w - PANEL_W) / 2.0;
        // Socle, toit, montants d'angle.
        sc.push_box(
            proj,
            V3(x0, -100.0, -60.0),
            V3(x0 + w, -10.0, d - 60.0),
            frame,
            None,
            false,
            false,
        );
        sc.push_box(
            proj,
            V3(x0, h + 10.0, -60.0),
            V3(x0 + w, h + 60.0, d - 60.0),
            frame,
            None,
            false,
            false,
        );
        for (cx, cz) in [
            (x0, -60.0),
            (x0 + w - 40.0, -60.0),
            (x0, d - 100.0),
            (x0 + w - 40.0, d - 100.0),
        ] {
            sc.push_box(
                proj,
                V3(cx, -10.0, cz),
                V3(cx + 40.0, h + 10.0, cz + 40.0),
                frame,
                None,
                false,
                false,
            );
        }
        // Rails 19" avant et arrière.
        let rail = Color32::from_rgb(110, 114, 120);
        for z in [0.0, d - 220.0] {
            for rx in [px, px + PANEL_W - 16.0] {
                sc.push_box(
                    proj,
                    V3(rx, -10.0, z),
                    V3(rx + 16.0, h + 10.0, z + 12.0),
                    rail,
                    None,
                    false,
                    false,
                );
            }
        }
        // Panneaux latéraux translucides.
        if st.side_panels {
            let glass = Color32::from_rgba_unmultiplied(70, 80, 95, 110);
            for (x, n) in [
                (x0 - 2.0, V3(-1.0, 0.0, 0.0)),
                (x0 + w + 2.0, V3(1.0, 0.0, 0.0)),
            ] {
                let pts = vec![
                    V3(x, h + 60.0, -60.0),
                    V3(x, h + 60.0, d - 60.0),
                    V3(x, -100.0, d - 60.0),
                    V3(x, -100.0, -60.0),
                ];
                sc.push_poly(proj, pts, n, glass, None, true);
            }
        }
        // Appareils.
        for dev in &rack.devices {
            let m = dev.model();
            let y0 = (dev.u as f32 - 1.0) * U_MM + 0.4;
            let y1 = y0 + m.face_height() - 0.8;
            let pull = if st.explode && app.selected == Some(dev.id) {
                -350.0
            } else {
                0.0
            };
            let bx = px + (PANEL_W - BODY_W) / 2.0;
            sc.push_box(
                proj,
                V3(bx, y0, pull),
                V3(bx + BODY_W, y1, m.depth_mm + pull),
                m.body,
                Some(dev.id),
                true,
                true,
            );
            // Façade (plaque 19" de 3 mm) : face avant dessinée + chants.
            sc.push_box(
                proj,
                V3(px, y0, pull - 3.0),
                V3(px + PANEL_W, y1, pull),
                m.panel,
                Some(dev.id),
                true,
                true,
            );
            let front = FaceFrame {
                origin: V3(px, y1 + 0.4, pull - 3.0),
                ax: V3(1.0, 0.0, 0.0),
                ay: V3(0.0, -1.0, 0.0),
            };
            let rear = FaceFrame {
                origin: V3(px + PANEL_W, y1 + 0.4, m.depth_mm + pull),
                ax: V3(-1.0, 0.0, 0.0),
                ay: V3(0.0, -1.0, 0.0),
            };
            for (face, frame, n) in [
                (Face::Front, front, V3(0.0, 0.0, -1.0)),
                (Face::Rear, rear, V3(0.0, 0.0, 1.0)),
            ] {
                let c = frame
                    .origin
                    .add(frame.ax.mul(PANEL_W / 2.0))
                    .add(frame.ay.mul(m.face_height() / 2.0));
                if n.dot(proj.eye.sub(c)) <= 0.0 {
                    continue;
                }
                let depth = proj.view(c).2;
                sc.prims.push((
                    depth - 1.0,
                    Prim::Face {
                        dev: dev.id,
                        face,
                        frame,
                        normal: n,
                        pick: dev.id,
                    },
                ));
            }
        }
    }

    // Câbles : sortie perpendiculaire, passage dans le guide latéral le plus
    // proche, retour au port. Décalage par câble pour éviter la superposition.
    if st.show_cables {
        for (k, c) in p.cables.iter().enumerate() {
            if c.kind == CableKind::Power && !st.show_power {
                continue;
            }
            let (Some(a), Some(b)) = (p.port_world(c.a), p.port_world(c.b)) else {
                continue;
            };
            let (a, b) = (V3(a[0], a[1], a[2]), V3(b[0], b[1], b[2]));
            let sel = app.selected_cable == Some(c.id);
            let width = if sel { 5.0 } else { 2.0 };
            let color = if sel {
                Color32::from_rgb(255, 230, 0)
            } else {
                c.color.rgb()
            };
            let out = |p: V3| if p.2 < 100.0 { -1.0 } else { 1.0 };
            let spread = (k % 12) as f32 * 4.0;
            let na = out(a) * (50.0 + spread);
            let nb = out(b) * (50.0 + spread);
            let ri = p.rack_index_of(c.a.device).unwrap_or(0);
            let rb = p.rack_index_of(c.b.device).unwrap_or(0);
            let same_face = (a.2 < 100.0) == (b.2 < 100.0);
            let pts: Vec<V3> = if ri == rb && same_face && (a.1 - b.1).abs() < 4.0 * U_MM {
                // Cordon court : arc de Bézier direct.
                let p1 = a.add(V3(0.0, 0.0, na * 1.4));
                let p2 = b.add(V3(0.0, 0.0, nb * 1.4));
                (0..=12)
                    .map(|i| {
                        let t = i as f32 / 12.0;
                        let it = 1.0 - t;
                        a.mul(it * it * it)
                            .add(p1.mul(3.0 * it * it * t))
                            .add(p2.mul(3.0 * it * t * t))
                            .add(b.mul(t * t * t))
                    })
                    .collect()
            } else {
                let rack_w = p.racks[ri].width_mm;
                let px = rack_x(ri) + (rack_w - PANEL_W) / 2.0;
                let left = (a.0 + b.0) / 2.0 < px + PANEL_W / 2.0;
                let side = if left {
                    px - 30.0 - spread
                } else {
                    px + PANEL_W + 30.0 + spread
                };
                let mut v = vec![a, a.add(V3(0.0, 0.0, na)), V3(side, a.1, a.2 + na)];
                if ri != rb {
                    let top = p.racks[ri].height_u as f32 * U_MM + 150.0 + spread;
                    let bx_ = rack_x(rb)
                        + (p.racks[rb].width_mm - PANEL_W) / 2.0
                        + if left {
                            -30.0 - spread
                        } else {
                            PANEL_W + 30.0 + spread
                        };
                    v.push(V3(side, top, a.2 + na));
                    v.push(V3(bx_, top, b.2 + nb));
                    v.push(V3(bx_, b.1, b.2 + nb));
                } else {
                    v.push(V3(side, b.1, a.2 + na));
                    if !same_face {
                        v.push(V3(side, b.1, b.2 + nb));
                    }
                    v.push(V3(side, b.1, b.2 + nb));
                }
                v.push(b.add(V3(0.0, 0.0, nb)));
                v.push(b);
                v
            };
            for w in pts.windows(2) {
                sc.push_seg(proj, w[0], w[1], color, width);
            }
        }
    }
    sc.prims.sort_by(|x, y| y.0.total_cmp(&x.0));
    sc
}

fn point_in_poly(p: Pos2, poly: &[Pos2]) -> bool {
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[j]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
        j = i;
    }
    inside
}

pub fn ui(app: &mut App, ui: &mut Ui) {
    let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
    let rect = resp.rect;
    painter.rect_filled(rect, 0.0, Color32::from_rgb(22, 24, 28));
    // Sol quadrillé pour le repère.
    {
        let cam = &mut app.v3d.cam;
        if resp.dragged_by(egui::PointerButton::Primary) {
            let d = resp.drag_delta();
            cam.yaw -= d.x * 0.008;
            cam.pitch = (cam.pitch + d.y * 0.006).clamp(-1.2, 1.4);
        }
        if resp.dragged_by(egui::PointerButton::Secondary)
            || resp.dragged_by(egui::PointerButton::Middle)
        {
            let d = resp.drag_delta();
            let k = cam.dist / 900.0;
            let (s, c) = cam.yaw.sin_cos();
            cam.target = cam.target.add(V3(-d.x * c * k, d.y * k, -d.x * s * k));
        }
        if resp.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0 {
                cam.dist = (cam.dist * (1.0 - scroll * 0.0015)).clamp(400.0, 20000.0);
            }
        }
    }
    let proj = Proj::new(&app.v3d.cam, rect);
    let painter = painter.with_clip_rect(rect);
    draw_floor(&painter, &proj, app.project.racks.len());

    let scene = build_scene(app, &proj);
    let mut picks: Vec<(Vec<Pos2>, Id)> = Vec::new();
    let cables = &app.project.cables;
    for (_, prim) in &scene.prims {
        match prim {
            Prim::Poly { pts, color, pick } => {
                let scr: Option<Vec<Pos2>> = pts.iter().map(|p| proj.screen(*p)).collect();
                if let Some(scr) = scr {
                    let sel = pick.is_some() && *pick == app.selected;
                    let stroke = if sel {
                        Stroke::new(1.5, Color32::from_rgb(255, 190, 40))
                    } else {
                        Stroke::NONE
                    };
                    painter.add(Shape::convex_polygon(scr.clone(), *color, stroke));
                    if let Some(id) = pick {
                        picks.push((scr, *id));
                    }
                }
            }
            Prim::Face {
                dev,
                face,
                frame,
                normal,
                pick,
            } => {
                let Some(d) = app.project.device(*dev) else {
                    continue;
                };
                let m = d.model();
                let center = frame
                    .origin
                    .add(frame.ax.mul(PANEL_W / 2.0))
                    .add(frame.ay.mul(m.face_height() / 2.0));
                let corners = [
                    frame.origin,
                    frame.origin.add(frame.ax.mul(PANEL_W)),
                    frame
                        .origin
                        .add(frame.ax.mul(PANEL_W))
                        .add(frame.ay.mul(m.face_height())),
                    frame.origin.add(frame.ay.mul(m.face_height())),
                ];
                let scr: Option<Vec<Pos2>> = corners.iter().map(|p| proj.screen(*p)).collect();
                let Some(scr) = scr else { continue };
                let vz = proj.view(center).2.max(NEAR);
                let mapper = PerspMapper {
                    proj: &proj,
                    frame: *frame,
                    k: lambert(*normal),
                    ppmm: proj.focal / vz,
                };
                let marker = |i: usize| {
                    let pr = PortRef {
                        device: d.id,
                        port: i as u16,
                    };
                    cables.iter().find(|c| c.touches(pr)).map(|c| c.color.rgb())
                };
                draw_face(
                    &painter,
                    &mapper,
                    m,
                    *face,
                    &FaceStyle {
                        port_marker: &marker,
                        highlight_port: None,
                    },
                );
                if app.selected == Some(d.id) {
                    painter.add(Shape::closed_line(
                        scr.clone(),
                        Stroke::new(2.0, Color32::from_rgb(255, 190, 40)),
                    ));
                }
                picks.push((scr, *pick));
            }
            Prim::Seg { a, b, color, width } => {
                if let (Some(sa), Some(sb)) = (proj.screen(*a), proj.screen(*b)) {
                    painter.line_segment([sa, sb], Stroke::new(*width, *color));
                }
            }
        }
    }

    // Sélection et survol : dernier polygone dessiné sous le pointeur.
    let hovered = resp.hover_pos().and_then(|p| {
        picks
            .iter()
            .rev()
            .find(|(poly, _)| point_in_poly(p, poly))
            .map(|x| x.1)
    });
    if let Some(id) = hovered
        && let Some(d) = app.project.device(id)
    {
        let t = format!("{}\n{}\nU{}–U{}", d.name, d.model().name, d.u, d.top_u());
        resp.clone().on_hover_ui_at_pointer(|ui| {
            ui.label(t);
        });
    }
    if resp.clicked() {
        app.selected = hovered;
        app.selected_cable = None;
    }
    if resp.double_clicked()
        && let Some(id) = hovered
        && let Some(ri) = app.project.rack_index_of(id)
    {
        let d = app.project.device(id).unwrap();
        let y = (d.u as f32 - 1.0) * U_MM + d.model().face_height() / 2.0;
        app.v3d.cam.target = V3(rack_x(ri) + app.project.racks[ri].width_mm / 2.0, y, 300.0);
        app.v3d.cam.dist = 1500.0;
    }

    painter.text(
        rect.left_bottom() + vec2(10.0, -10.0),
        egui::Align2::LEFT_BOTTOM,
        "Glisser : orbite · clic droit : déplacer · molette : zoom · double-clic : centrer",
        egui::FontId::proportional(12.0),
        Color32::from_gray(150),
    );
}

fn draw_floor(painter: &egui::Painter, proj: &Proj, racks: usize) {
    let x_max = (racks.max(1) as f32) * RACK_PITCH_MM + 1000.0;
    let col = Color32::from_rgb(45, 48, 54);
    let mut x = -1000.0;
    while x <= x_max {
        if let (Some(a), Some(b)) = (
            proj.screen(V3(x, -100.0, -1500.0)),
            proj.screen(V3(x, -100.0, 2500.0)),
        ) {
            painter.line_segment([a, b], Stroke::new(1.0, col));
        }
        x += 600.0;
    }
    let mut z = -1500.0;
    while z <= 2500.0 {
        if let (Some(a), Some(b)) = (
            proj.screen(V3(-1000.0, -100.0, z)),
            proj.screen(V3(x_max, -100.0, z)),
        ) {
            painter.line_segment([a, b], Stroke::new(1.0, col));
        }
        z += 600.0;
    }
}
