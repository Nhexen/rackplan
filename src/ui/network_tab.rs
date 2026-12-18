//! Onglet réseau : VLAN, matrice VLAN × équipements, schéma logique.

use crate::app::App;
use crate::catalog::{Category, PortKind, Role};
use crate::model::*;
use egui::{Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use std::collections::BTreeMap;
use std::fmt::Write as _;

pub fn ui(app: &mut App, ui: &mut Ui) {
    egui::Panel::bottom("vlan_bottom")
        .frame(crate::ui::theme::panel_frame())
        .resizable(true)
        .default_size(260.0)
        .show(ui, |ui| {
            ui.columns(2, |cols| {
                egui::ScrollArea::vertical()
                    .id_salt("vlans")
                    .show(&mut cols[0], |ui| vlan_editor(app, ui));
                egui::ScrollArea::both()
                    .id_salt("matrix")
                    .show(&mut cols[1], |ui| vlan_matrix(app, ui));
            });
        });
    egui::CentralPanel::default()
        .frame(crate::ui::theme::panel_frame())
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Schéma logique");
                ui.checkbox(
                    &mut app.labels.topo_hide_patch,
                    "Masquer le brassage passif",
                );
                if ui.button("Exporter (Graphviz .dot)").clicked() {
                    let s = to_dot(&app.project, app.labels.topo_hide_patch);
                    app.export_text("topologie.dot", "dot", s);
                }
            });
            topology(app, ui);
        });
}

fn vlan_editor(app: &mut App, ui: &mut Ui) {
    ui.heading("VLAN");
    let mut remove = None;
    let mut changed = false;
    egui::Grid::new("vlan_grid")
        .striped(true)
        .num_columns(5)
        .show(ui, |ui| {
            for t in ["ID", "Nom", "Sous-réseau", "Couleur", ""] {
                ui.strong(t);
            }
            ui.end_row();
            for (i, v) in app.project.vlans.iter_mut().enumerate() {
                changed |= ui
                    .add(egui::DragValue::new(&mut v.id).range(1..=4094))
                    .changed();
                changed |= ui
                    .add(
                        egui::TextEdit::singleline(&mut v.name)
                            .desired_width(120.0)
                            .min_size(egui::vec2(120.0, 0.0)),
                    )
                    .changed();
                changed |= ui
                    .add(
                        egui::TextEdit::singleline(&mut v.subnet)
                            .desired_width(120.0)
                            .min_size(egui::vec2(120.0, 0.0)),
                    )
                    .changed();
                egui::ComboBox::from_id_salt(("vcol", i))
                    .width(90.0)
                    .selected_text(
                        RichText::new(v.color.label())
                            .color(crate::ui::theme::readable(v.color.rgb())),
                    )
                    .show_ui(ui, |ui| {
                        for c in CableColor::ALL {
                            changed |= ui
                                .selectable_value(
                                    &mut v.color,
                                    c,
                                    RichText::new(c.label())
                                        .color(crate::ui::theme::readable(c.rgb())),
                                )
                                .changed();
                        }
                    });
                if ui.small_button(crate::ui::theme::icon::TRASH).clicked() {
                    remove = Some(i);
                }
                ui.end_row();
            }
        });
    if ui
        .button(format!("{}  Ajouter un VLAN", crate::ui::theme::icon::PLUS))
        .clicked()
    {
        app.checkpoint();
        let next = app.project.vlans.iter().map(|v| v.id).max().unwrap_or(1) + 10;
        app.project.vlans.push(Vlan {
            id: next.min(4094),
            name: format!("VLAN{next}"),
            subnet: String::new(),
            color: CableColor::Grey,
        });
    }
    if let Some(i) = remove {
        app.checkpoint();
        app.project.vlans.remove(i);
        changed = true;
    }
    if changed {
        app.dirty = true;
        crate::cabling::recolor_all(&mut app.project);
    }
}

/// Pour chaque équipement actif : VLAN présents (A = accès, T = trunk).
fn vlan_matrix(app: &mut App, ui: &mut Ui) {
    ui.heading("Matrice VLAN");
    let vlans: Vec<(u16, CableColor)> = app.project.vlans.iter().map(|v| (v.id, v.color)).collect();
    egui::Grid::new("matrix").striped(true).show(ui, |ui| {
        ui.strong("Équipement");
        for (v, c) in &vlans {
            ui.label(
                RichText::new(v.to_string())
                    .strong()
                    .color(crate::ui::theme::readable(c.rgb())),
            );
        }
        ui.end_row();
        for (_, d) in app.project.all_devices() {
            if d.ports.is_empty() {
                continue;
            }
            ui.label(&d.name);
            for (v, c) in &vlans {
                let (mut acc, mut trk) = (0, 0);
                for cfg in d.ports.values() {
                    match &cfg.mode {
                        PortMode::Access(x) if x == v => acc += 1,
                        m @ PortMode::Trunk { .. } if m.carries(*v) => trk += 1,
                        _ => {}
                    }
                }
                let txt = match (acc, trk) {
                    (0, 0) => String::new(),
                    (a, 0) => format!("A{a}"),
                    (0, t) => format!("T{t}"),
                    (a, t) => format!("A{a} T{t}"),
                };
                ui.label(
                    RichText::new(txt)
                        .color(crate::ui::theme::readable(c.rgb()))
                        .monospace(),
                );
            }
            ui.end_row();
        }
    });
}

#[derive(Clone)]
struct Node {
    id: Id,
    layer: usize,
    name: String,
    sub: String,
}

/// Liens agrégés entre deux équipements.
struct Link {
    a: Id,
    b: Id,
    count: usize,
    color: Color32,
    trunk: bool,
}

fn layer_of(d: &Device) -> usize {
    let role = d.model().role;
    match d.model().category {
        _ if role == Role::Router => 0,
        Category::Security => 1,
        _ if role == Role::CoreSwitch => 2,
        Category::Network => 3,
        Category::Patch => 4,
        _ => 5,
    }
}

fn graph(p: &Project, hide_patch: bool) -> (Vec<Node>, Vec<Link>) {
    let mut nodes: Vec<Node> = p
        .all_devices()
        .filter(|(_, d)| !matches!(d.model().category, Category::Passive | Category::Power))
        .filter(|(_, d)| !(hide_patch && d.model().category == Category::Patch))
        .map(|(_, d)| Node {
            id: d.id,
            layer: layer_of(d),
            name: d.name.clone(),
            sub: if d.mgmt_ip.is_empty() {
                d.model()
                    .name
                    .split(' ')
                    .take(2)
                    .collect::<Vec<_>>()
                    .join(" ")
            } else {
                d.mgmt_ip.clone()
            },
        })
        .collect();
    let present: std::collections::HashSet<Id> = nodes.iter().map(|n| n.id).collect();
    let mut map: BTreeMap<(Id, Id), Link> = BTreeMap::new();
    for c in &p.cables {
        if c.kind == CableKind::Power || c.kind == CableKind::Console {
            continue;
        }
        let (mut a, mut b) = (c.a.device, c.b.device);
        // Brassage masqué : on saute le panneau (il ne fait que prolonger le lien).
        if hide_patch && (!present.contains(&a) || !present.contains(&b)) {
            continue;
        }
        if !present.contains(&a) || !present.contains(&b) {
            continue;
        }
        if a > b {
            std::mem::swap(&mut a, &mut b);
        }
        let trunk = [c.a, c.b].iter().any(|e| {
            matches!(
                p.device(e.device).map(|d| d.port_mode(e.port)),
                Some(PortMode::Trunk { .. })
            )
        });
        let e = map.entry((a, b)).or_insert(Link {
            a,
            b,
            count: 0,
            color: c.color.rgb(),
            trunk,
        });
        e.count += 1;
    }
    nodes.sort_by_key(|n| n.layer);
    (nodes, map.into_values().collect())
}

fn topology(app: &mut App, ui: &mut Ui) {
    let (nodes, links) = graph(&app.project, app.labels.topo_hide_patch);
    let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click());
    let rect = resp.rect;
    painter.rect_filled(rect, 4.0, Color32::from_rgb(24, 26, 30));
    if nodes.is_empty() {
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "Aucun équipement actif",
            FontId::proportional(16.0),
            Color32::GRAY,
        );
        return;
    }
    let layers: Vec<usize> = {
        let mut l: Vec<usize> = nodes.iter().map(|n| n.layer).collect();
        l.dedup();
        l
    };
    // Ordre dans chaque rangée : barycentre des voisins de la rangée précédente.
    let mut pos: BTreeMap<Id, Pos2> = BTreeMap::new();
    let row_h = rect.height() / (layers.len() as f32 + 0.5);
    for (ri, layer) in layers.iter().enumerate() {
        let mut row: Vec<&Node> = nodes.iter().filter(|n| n.layer == *layer).collect();
        let bary = |n: &Node| -> f32 {
            let xs: Vec<f32> = links
                .iter()
                .filter_map(|l| {
                    if l.a == n.id {
                        pos.get(&l.b)
                    } else if l.b == n.id {
                        pos.get(&l.a)
                    } else {
                        None
                    }
                })
                .map(|p| p.x)
                .collect();
            if xs.is_empty() {
                f32::MAX
            } else {
                xs.iter().sum::<f32>() / xs.len() as f32
            }
        };
        row.sort_by(|a, b| bary(a).total_cmp(&bary(b)));
        let w = rect.width() / row.len() as f32;
        for (i, n) in row.iter().enumerate() {
            pos.insert(
                n.id,
                pos2(
                    rect.left() + w * (i as f32 + 0.5),
                    rect.top() + row_h * (ri as f32 + 0.75),
                ),
            );
        }
    }
    let node_w = (rect.width() / nodes.iter().filter(|n| n.layer == 5).count().max(6) as f32
        - 10.0)
        .clamp(80.0, 150.0);
    let node_size = vec2(node_w, 40.0);

    for l in &links {
        let (Some(a), Some(b)) = (pos.get(&l.a), pos.get(&l.b)) else {
            continue;
        };
        let w = if l.trunk { 3.5 } else { 1.8 } + (l.count as f32).ln().max(0.0);
        let mid = pos2((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
        painter.line_segment([*a, *b], Stroke::new(w, l.color));
        if l.count > 1 {
            painter.text(
                mid,
                Align2::CENTER_CENTER,
                format!("×{}", l.count),
                FontId::proportional(11.0),
                Color32::WHITE,
            );
        }
    }
    let mut clicked = None;
    for n in &nodes {
        let c = pos[&n.id];
        let r = Rect::from_center_size(c, node_size);
        let sel = app.selected == Some(n.id);
        let fill = match n.layer {
            0 => Color32::from_rgb(30, 70, 120),
            1 => Color32::from_rgb(130, 35, 40),
            2 | 3 => Color32::from_rgb(40, 90, 70),
            4 => Color32::from_rgb(70, 70, 75),
            _ => Color32::from_rgb(55, 58, 66),
        };
        painter.rect(
            r,
            6.0,
            fill,
            Stroke::new(
                if sel { 2.5 } else { 1.0 },
                if sel {
                    Color32::from_rgb(255, 190, 40)
                } else {
                    Color32::from_gray(120)
                },
            ),
            egui::StrokeKind::Inside,
        );
        painter.text(
            r.center() - vec2(0.0, 8.0),
            Align2::CENTER_CENTER,
            &n.name,
            FontId::proportional(12.5),
            Color32::WHITE,
        );
        painter.text(
            r.center() + vec2(0.0, 9.0),
            Align2::CENTER_CENTER,
            &n.sub,
            FontId::proportional(10.5),
            Color32::from_gray(190),
        );
        if resp.clicked() && resp.interact_pointer_pos().is_some_and(|p| r.contains(p)) {
            clicked = Some(n.id);
        }
    }
    if resp.clicked() {
        app.selected = clicked;
    }
    let _ = PortKind::Rj45;
}

/// Export Graphviz du schéma logique.
pub fn to_dot(p: &Project, hide_patch: bool) -> String {
    let (nodes, links) = graph(p, hide_patch);
    let mut s = String::from(
        "graph topologie {\n  rankdir=TB;\n  node [shape=box, style=\"rounded,filled\", fillcolor=\"#eeeeee\", fontname=\"Helvetica\"];\n",
    );
    let mut layers: BTreeMap<usize, Vec<&Node>> = BTreeMap::new();
    for n in &nodes {
        layers.entry(n.layer).or_default().push(n);
        let _ = writeln!(
            s,
            "  n{} [label=\"{}\\n{}\"];",
            n.id,
            n.name.replace('"', "'"),
            n.sub.replace('"', "'")
        );
    }
    for (_, ns) in layers {
        let ids: Vec<String> = ns.iter().map(|n| format!("n{}", n.id)).collect();
        let _ = writeln!(s, "  {{ rank=same; {} }}", ids.join("; "));
    }
    for l in &links {
        let c = l.color;
        let _ = writeln!(
            s,
            "  n{} -- n{} [color=\"#{:02x}{:02x}{:02x}\", penwidth={}{}];",
            l.a,
            l.b,
            c.r(),
            c.g(),
            c.b(),
            if l.trunk { 3 } else { 1 },
            if l.count > 1 {
                format!(", label=\"×{}\"", l.count)
            } else {
                String::new()
            }
        );
    }
    s.push_str("}\n");
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dot_export_contains_all_links() {
        let p = Project::demo();
        let dot = to_dot(&p, false);
        assert!(dot.starts_with("graph"));
        assert!(dot.matches(" -- ").count() >= 5);
    }
}
