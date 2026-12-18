//! Onglet nommage & étiquettes.

use crate::app::App;
use crate::labels::{self, Label};
use egui::{Color32, RichText, Ui, vec2};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LabelKind {
    Cables,
    Devices,
    PatchPorts,
}

pub struct LabelsState {
    pub kind: LabelKind,
    pub w_mm: f32,
    pub h_mm: f32,
    pub topo_hide_patch: bool,
}

impl Default for LabelsState {
    fn default() -> Self {
        Self {
            kind: LabelKind::Cables,
            w_mm: 60.0,
            h_mm: 14.0,
            topo_hide_patch: true,
        }
    }
}

const PRESETS: [(&str, &str); 4] = [
    ("Site-Baie-Rôle", "{site}-{rack}-{role}{n}"),
    ("Site-Salle-Baie-U", "{site}-{room}-{rack}-U{u}"),
    ("Rôle-Numéro", "{role}{n}"),
    ("Baie.U-Rôle", "{rack}.U{u}-{role}"),
];

const CABLE_PRESETS: [(&str, &str); 3] = [
    ("Numéro seul", "{id}"),
    ("Numéro + extrémités", "{id} {a}/{ap}>{b}/{bp}"),
    ("Extrémités", "{a}:{ap}-{b}:{bp}"),
];

pub fn ui(app: &mut App, ui: &mut Ui) {
    egui::Panel::left("naming")
        .frame(crate::ui::theme::panel_frame())
        .default_size(380.0)
        .show(ui, |ui| naming(app, ui));
    egui::CentralPanel::default()
        .frame(crate::ui::theme::panel_frame())
        .show(ui, |ui| preview(app, ui));
}

fn naming(app: &mut App, ui: &mut Ui) {
    ui.heading("Convention de nommage");
    ui.label(
        RichText::new("Jetons : {site} {room} {rack} {role} {n} {u}")
            .monospace()
            .weak(),
    );
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label("Appareils");
        changed |= ui
            .text_edit_singleline(&mut app.project.naming.device_template)
            .changed();
    });
    ui.horizontal_wrapped(|ui| {
        for (name, tpl) in PRESETS {
            if ui.small_button(name).clicked() {
                app.project.naming.device_template = tpl.into();
                changed = true;
            }
        }
    });
    ui.add_space(6.0);
    ui.label(
        RichText::new("Câbles : {id} {a} {ap} {b} {bp}")
            .monospace()
            .weak(),
    );
    ui.horizontal(|ui| {
        ui.label("Cordons");
        changed |= ui
            .text_edit_singleline(&mut app.project.naming.cable_template)
            .changed();
    });
    ui.horizontal_wrapped(|ui| {
        for (name, tpl) in CABLE_PRESETS {
            if ui.small_button(name).clicked() {
                app.project.naming.cable_template = tpl.into();
                changed = true;
            }
        }
    });
    if changed {
        app.dirty = true;
        labels::apply_naming(&mut app.project);
    }
    ui.add_space(6.0);
    ui.label(
        RichText::new(
            "Rôles : RT routeur, FW pare-feu, CS cœur, SW accès, PP brassage, FO optique, SRV serveur, \
             NAS stockage, UPS onduleur, PDU, KVM. Numérotation du haut vers le bas, par rôle et par baie. \
             Un nom modifié à la main est verrouillé (🔒) et n'est plus renommé.",
        )
        .weak(),
    );

    ui.separator();
    ui.heading("Aperçu des noms");
    egui::ScrollArea::vertical().show(ui, |ui| {
        egui::Grid::new("names").striped(true).show(ui, |ui| {
            for (r, d) in app.project.all_devices() {
                if d.model().category == crate::catalog::Category::Passive {
                    continue;
                }
                ui.monospace(format!("{} U{:02}", r.name, d.u));
                ui.label(RichText::new(&d.name).strong());
                ui.label(if d.name_locked {
                    crate::ui::theme::icon::LOCK
                } else {
                    ""
                });
                ui.end_row();
            }
        });
    });
}

fn preview(app: &mut App, ui: &mut Ui) {
    let st = &mut app.labels;
    ui.horizontal(|ui| {
        ui.selectable_value(&mut st.kind, LabelKind::Cables, "Cordons (2 par câble)");
        ui.selectable_value(&mut st.kind, LabelKind::Devices, "Appareils");
        ui.selectable_value(&mut st.kind, LabelKind::PatchPorts, "Ports de brassage");
        ui.separator();
        ui.label("Format");
        ui.add(
            egui::DragValue::new(&mut st.w_mm)
                .range(25.0..=100.0)
                .suffix(" mm"),
        );
        ui.label("×");
        ui.add(
            egui::DragValue::new(&mut st.h_mm)
                .range(8.0..=40.0)
                .suffix(" mm"),
        );
    });
    let list: Vec<Label> = match st.kind {
        LabelKind::Cables => labels::cable_labels(&app.project),
        LabelKind::Devices => labels::device_labels(&app.project),
        LabelKind::PatchPorts => labels::patch_port_labels(&app.project),
    };
    let (w, h, kind) = (st.w_mm, st.h_mm, st.kind);
    ui.horizontal(|ui| {
        ui.label(format!("{} étiquettes", list.len()));
        if ui
            .button(format!(
                "{}  Exporter la planche A4 (SVG)",
                crate::ui::theme::icon::EXPORT
            ))
            .clicked()
        {
            let svg = labels::labels_svg(&list, w, h);
            let name = match kind {
                LabelKind::Cables => "etiquettes-cordons.svg",
                LabelKind::Devices => "etiquettes-appareils.svg",
                LabelKind::PatchPorts => "etiquettes-brassage.svg",
            };
            app.export_text(name, "svg", svg);
        }
    });
    ui.separator();
    // Aperçu à l'échelle approximative (4 px / mm).
    let scale = 3.2;
    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            for l in &list {
                let (r, _) = ui.allocate_exact_size(vec2(w, h) * scale, egui::Sense::hover());
                let p = ui.painter();
                p.rect_filled(r, 3.0, Color32::from_rgb(250, 250, 246));
                p.rect_filled(
                    egui::Rect::from_min_size(r.min, vec2(3.0 * scale, r.height())),
                    0.0,
                    l.color.rgb(),
                );
                let fs = (h / (l.lines.len() as f32 + 1.6)).min(4.2) * scale;
                p.text(
                    r.min + vec2(4.5 * scale, fs * 0.3),
                    egui::Align2::LEFT_TOP,
                    &l.title,
                    egui::FontId::monospace(fs),
                    Color32::BLACK,
                );
                for (j, line) in l.lines.iter().enumerate() {
                    p.text(
                        r.min + vec2(4.5 * scale, fs * (1.45 + j as f32 * 1.1)),
                        egui::Align2::LEFT_TOP,
                        line,
                        egui::FontId::monospace(fs * 0.85),
                        Color32::from_gray(40),
                    );
                }
            }
        });
    });
}
