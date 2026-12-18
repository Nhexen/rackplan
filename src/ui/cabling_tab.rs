//! Onglet câblage : proposition automatique, contrôles, liste et nomenclature.

use crate::app::App;
use crate::cabling::{self, ProposeOptions, Severity};
use crate::model::*;
use egui::{Color32, RichText, Ui};
use egui_extras::{Column, TableBuilder};

#[derive(Default)]
pub struct CablingState {
    pub opts: ProposeOptions,
    pub filter: String,
}

pub fn ui(app: &mut App, ui: &mut Ui) {
    egui::Panel::right("cabling_side")
        .frame(crate::ui::theme::panel_frame())
        .default_size(420.0)
        .show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| side(app, ui));
        });
    egui::CentralPanel::default()
        .frame(crate::ui::theme::panel_frame())
        .show(ui, |ui| table(app, ui));
}

fn side(app: &mut App, ui: &mut Ui) {
    ui.heading("Proposition automatique");
    ui.label(
        RichText::new(
            "Brassage panneau → switch port à port, uplinks doublés vers le cœur, \
             SFP+ des serveurs vers le cœur, administration hors bande dans le VLAN admin, \
             alimentations A/B séparées.",
        )
        .weak(),
    );
    ui.checkbox(&mut app.cabling.opts.data, "Câblage données");
    ui.checkbox(&mut app.cabling.opts.power, "Câblage électrique");
    ui.checkbox(
        &mut app.cabling.opts.replace_existing,
        "Remplacer les cordons existants",
    );
    ui.horizontal(|ui| {
        if crate::ui::theme::primary_button(
            ui,
            format!(
                "{}  Proposer un câblage propre",
                crate::ui::theme::icon::MAGIC_WAND
            ),
        )
        .clicked()
        {
            app.checkpoint();
            let n = cabling::propose(&mut app.project, app.cabling.opts);
            app.notify(format!("{n} cordons proposés"));
        }
        if ui
            .button("VLAN par défaut")
            .on_hover_text("Renseigne les ports encore sans VLAN")
            .clicked()
        {
            app.checkpoint();
            cabling::auto_vlans(&mut app.project);
            cabling::recolor_all(&mut app.project);
        }
        if ui
            .button("Recolorer")
            .on_hover_text("Applique le code couleur conseillé à tous les cordons")
            .clicked()
        {
            app.checkpoint();
            cabling::recolor_all(&mut app.project);
        }
    });
    ui.add_space(6.0);
    legend(ui);

    ui.separator();
    let issues = cabling::validate(&app.project);
    let (e, w) = (
        issues
            .iter()
            .filter(|i| i.severity == Severity::Error)
            .count(),
        issues
            .iter()
            .filter(|i| i.severity == Severity::Warning)
            .count(),
    );
    ui.heading(format!("Contrôles ({e} erreurs, {w} alertes)"));
    if issues.is_empty() {
        ui.label(
            RichText::new(format!(
                "{}  Rien à signaler",
                crate::ui::theme::icon::CHECK_CIRCLE
            ))
            .color(crate::ui::theme::SUCCESS),
        );
    }
    for i in &issues {
        let col = match i.severity {
            Severity::Error => Color32::from_rgb(240, 90, 80),
            Severity::Warning => Color32::from_rgb(240, 180, 60),
            Severity::Info => Color32::from_gray(160),
        };
        let r = ui.add(
            egui::Label::new(
                RichText::new(format!("{} · {}", i.severity.label(), i.message)).color(col),
            )
            .sense(egui::Sense::click()),
        );
        if r.clicked() {
            app.selected_cable = i.cable;
            if i.device.is_some() {
                app.selected = i.device;
            }
        }
    }

    ui.separator();
    ui.heading("Nomenclature des cordons");
    egui::Grid::new("bom").striped(true).show(ui, |ui| {
        for (k, c, l, n) in cabling::bill_of_materials(&app.project) {
            ui.label(k.label());
            ui.label(
                RichText::new(format!("● {}", c.label()))
                    .color(crate::ui::theme::readable(c.rgb())),
            );
            ui.label(format!("{l} m"));
            ui.label(format!("× {n}"));
            ui.end_row();
        }
    });
    if ui.button("Exporter la nomenclature (CSV)").clicked() {
        let s = crate::labels::bom_csv(&app.project);
        app.export_text("nomenclature.csv", "csv", s);
    }
}

fn legend(ui: &mut Ui) {
    ui.label(RichText::new("Code couleur").strong());
    let rows: [(&str, CableColor); 6] = [
        ("Trunk / inter-switch", CableColor::Yellow),
        ("Administration (VLAN 10)", CableColor::Purple),
        ("Fibre OM4", CableColor::Aqua),
        ("Alimentation voie A", CableColor::Black),
        ("Alimentation voie B", CableColor::Red),
        ("Accès : couleur du VLAN", CableColor::Blue),
    ];
    for (t, c) in rows {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(egui::vec2(26.0, 8.0), egui::Sense::hover());
            ui.painter().rect_filled(r, 2.0, c.rgb());
            if c == CableColor::Black {
                ui.painter().rect_stroke(
                    r,
                    2.0,
                    egui::Stroke::new(1.0, Color32::GRAY),
                    egui::StrokeKind::Inside,
                );
            }
            ui.label(t);
        });
    }
}

fn table(app: &mut App, ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.heading(format!("Cordons ({})", app.project.cables.len()));
        ui.add(
            egui::TextEdit::singleline(&mut app.cabling.filter)
                .hint_text("Filtrer (nom, port, repère)…"),
        );
        if ui.button("Exporter (CSV)").clicked() {
            let s = crate::labels::cables_csv(&app.project);
            app.export_text("cablage.csv", "csv", s);
        }
    });
    let f = app.cabling.filter.to_lowercase();
    let rows: Vec<(Id, String, String, String, CableKind, CableColor, f32)> = app
        .project
        .cables
        .iter()
        .map(|c| {
            (
                c.id,
                c.label.clone(),
                app.project.port_name(c.a),
                app.project.port_name(c.b),
                c.kind,
                c.color,
                c.length_m,
            )
        })
        .filter(|r| {
            f.is_empty()
                || format!("{} {} {}", r.1, r.2, r.3)
                    .to_lowercase()
                    .contains(&f)
        })
        .collect();
    let mut select = None;
    let mut delete = None;
    TableBuilder::new(ui)
        .striped(true)
        .sense(egui::Sense::click())
        .column(Column::exact(60.0))
        .column(Column::remainder().at_least(160.0))
        .column(Column::remainder().at_least(160.0))
        .column(Column::exact(110.0))
        .column(Column::exact(80.0))
        .column(Column::exact(55.0))
        .column(Column::exact(28.0))
        .header(22.0, |mut h| {
            for t in [
                "Repère",
                "Extrémité A",
                "Extrémité B",
                "Type",
                "Couleur",
                "Long.",
                "",
            ] {
                h.col(|ui| {
                    ui.strong(t);
                });
            }
        })
        .body(|body| {
            body.rows(20.0, rows.len(), |mut row| {
                let r = &rows[row.index()];
                row.set_selected(app.selected_cable == Some(r.0));
                row.col(|ui| {
                    ui.monospace(&r.1);
                });
                row.col(|ui| {
                    ui.label(&r.2);
                });
                row.col(|ui| {
                    ui.label(&r.3);
                });
                row.col(|ui| {
                    ui.label(r.4.label());
                });
                row.col(|ui| {
                    ui.label(
                        RichText::new(format!("● {}", r.5.label()))
                            .color(crate::ui::theme::readable(r.5.rgb())),
                    );
                });
                row.col(|ui| {
                    ui.label(format!("{} m", r.6));
                });
                row.col(|ui| {
                    if ui.small_button(crate::ui::theme::icon::TRASH).clicked() {
                        delete = Some(r.0);
                    }
                });
                if row.response().clicked() {
                    select = Some(r.0);
                }
            });
        });
    if let Some(id) = select {
        app.selected_cable = Some(id);
    }
    if let Some(id) = delete {
        app.selected_cable = Some(id);
        let keep = app.selected.take();
        app.delete_selection();
        app.selected = keep;
    }
    if let Some(id) = app.selected_cable {
        egui::Window::new("Cordon sélectionné")
            .default_pos(ui.max_rect().right_bottom() - egui::vec2(380.0, 220.0))
            .collapsible(true)
            .show(ui.ctx(), |ui| {
                let _ = id;
                crate::ui::inspector::ui_cable_only(app, ui);
            });
    }
}
