//! Panneau de propriétés : appareil ou cordon sélectionné, baie courante.

use crate::app::App;
use crate::catalog::{DeviceModel, Face, PANEL_W};
use crate::model::*;
use crate::ui::theme::{self, icon};
use egui::{Color32, RichText, Ui};

pub fn ui(app: &mut App, ui: &mut Ui) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        if let Some(cid) = app.selected_cable {
            cable_ui(app, ui, cid);
            ui.separator();
        }
        match app.selected {
            Some(id) if app.project.device(id).is_some() => device_ui(app, ui, id),
            _ => rack_ui(app, ui),
        }
    });
}

fn rack_ui(app: &mut App, ui: &mut Ui) {
    theme::title(ui, "Projet");
    let mut changed = false;
    egui::Grid::new("proj")
        .num_columns(2)
        .spacing([12.0, 8.0])
        .show(ui, |ui| {
            ui.label("Nom");
            changed |= ui.text_edit_singleline(&mut app.project.name).changed();
            ui.end_row();
            ui.label("Site");
            changed |= ui.text_edit_singleline(&mut app.project.site).changed();
            ui.end_row();
            ui.label("Salle");
            changed |= ui.text_edit_singleline(&mut app.project.room).changed();
            ui.end_row();
        });
    ui.add_space(8.0);
    let rid = app.rack_id;
    if let Some(r) = app.project.rack_mut(rid) {
        theme::section(ui, "Baie courante");
        let ratio = r.used_u() as f32 / r.height_u.max(1) as f32;
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("{} / {} U occupés", r.used_u(), r.height_u))
                    .color(theme::TEXT_2),
            );
            theme::meter(ui, ratio, ui.available_width() - 8.0);
        });
        ui.add_space(4.0);
        egui::Grid::new("rack")
            .num_columns(2)
            .spacing([12.0, 8.0])
            .show(ui, |ui| {
                ui.label("Nom");
                changed |= ui.text_edit_singleline(&mut r.name).changed();
                ui.end_row();
                ui.label("Hauteur");
                let min_h = r
                    .devices
                    .iter()
                    .map(|d| d.top_u())
                    .max()
                    .unwrap_or(1)
                    .max(6);
                changed |= ui
                    .add(
                        egui::DragValue::new(&mut r.height_u)
                            .range(min_h..=52)
                            .suffix(" U"),
                    )
                    .changed();
                ui.end_row();
                ui.label("Largeur");
                changed |= ui
                    .add(
                        egui::DragValue::new(&mut r.width_mm)
                            .range(600.0..=800.0)
                            .speed(10.0)
                            .suffix(" mm"),
                    )
                    .changed();
                ui.end_row();
                ui.label("Profondeur");
                changed |= ui
                    .add(
                        egui::DragValue::new(&mut r.depth_mm)
                            .range(600.0..=1200.0)
                            .speed(10.0)
                            .suffix(" mm"),
                    )
                    .changed();
                ui.end_row();
            });
    }
    if changed {
        app.dirty = true;
        crate::labels::apply_naming(&mut app.project);
        crate::cabling::recompute_lengths(&mut app.project);
    }
    ui.add_space(8.0);
    theme::card(ui, |ui| {
        ui.label(RichText::new(format!("{}  Astuces", icon::INFO)).color(theme::ACCENT));
        ui.label(
            RichText::new(
                "Clic sur un appareil pour l'éditer, clic sur deux ports pour les relier, \
                 glisser pour déplacer. Suppr retire la sélection, Ctrl+Z annule.",
            )
            .color(theme::TEXT_2),
        );
    });
}

fn device_ui(app: &mut App, ui: &mut Ui, id: Id) {
    let model = app.project.device(id).unwrap().model();
    theme::title(ui, &app.project.device(id).unwrap().name);
    ui.label(RichText::new(model.name).color(theme::TEXT_2));
    ui.add_space(6.0);
    face_preview(ui, model, Face::Front);
    ui.add_space(3.0);
    face_preview(ui, model, Face::Rear);
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        for t in [
            format!("{}U", model.height_u),
            format!("{} mm", model.depth_mm),
            format!("~{} W", model.power_w),
            format!("{} ports", model.ports.len()),
            model.category.label().to_string(),
        ] {
            ui.label(
                RichText::new(t)
                    .size(11.5)
                    .color(theme::TEXT_2)
                    .background_color(theme::ELEVATED),
            );
        }
    });
    if !model.notes.is_empty() {
        ui.label(RichText::new(model.notes).size(11.0).color(theme::TEXT_3));
    }
    theme::section(ui, "Propriétés");

    let mut changed = false;
    let mut move_to: Option<u8> = None;
    {
        let d = app.project.device(id).unwrap().clone();
        let mut name = d.name.clone();
        let mut locked = d.name_locked;
        let mut asset = d.asset_tag.clone();
        let mut ip = d.mgmt_ip.clone();
        let mut notes = d.notes.clone();
        let mut u = d.u;
        egui::Grid::new("dev")
            .num_columns(2)
            .spacing([12.0, 8.0])
            .show(ui, |ui| {
                ui.label("Nom");
                ui.horizontal(|ui| {
                    if ui.text_edit_singleline(&mut name).changed() {
                        locked = true;
                    }
                    ui.checkbox(&mut locked, icon::LOCK)
                        .on_hover_text("Nom figé : la convention de nommage ne le modifie plus");
                });
                ui.end_row();
                ui.label("Position");
                ui.add(egui::DragValue::new(&mut u).range(1..=60).prefix("U"));
                ui.end_row();
                ui.label("IP admin");
                ui.text_edit_singleline(&mut ip);
                ui.end_row();
                ui.label("N° inventaire");
                ui.text_edit_singleline(&mut asset);
                ui.end_row();
                ui.label("Notes");
                ui.text_edit_multiline(&mut notes);
                ui.end_row();
            });
        if u != d.u {
            move_to = Some(u);
        }
        if name != d.name
            || locked != d.name_locked
            || asset != d.asset_tag
            || ip != d.mgmt_ip
            || notes != d.notes
        {
            let dm = app.project.device_mut(id).unwrap();
            dm.name = name;
            dm.name_locked = locked;
            dm.asset_tag = asset;
            dm.mgmt_ip = ip;
            dm.notes = notes;
            changed = true;
        }
    }
    if let Some(u) = move_to {
        app.checkpoint();
        if !app.project.move_device(id, app.rack_id, u) {
            app.undo_discard();
            app.notify(format!("U{u} n'est pas libre"));
        }
    }
    if changed {
        // La frappe n'est pas historisée caractère par caractère.
        app.dirty = true;
        crate::labels::apply_naming(&mut app.project);
    }

    ui.horizontal(|ui| {
        if ui
            .button(
                RichText::new(format!("{}  Retirer", icon::TRASH))
                    .color(Color32::from_rgb(240, 110, 100)),
            )
            .clicked()
        {
            app.selected = Some(id);
            app.selected_cable = None;
            app.delete_selection();
        }
        if ui.button("Débrancher tout").clicked() {
            app.checkpoint();
            app.project
                .cables
                .retain(|c| c.a.device != id && c.b.device != id);
            crate::labels::apply_naming(&mut app.project);
        }
    });
    if app.project.device(id).is_none() {
        return;
    }

    ui.separator();
    theme::section(ui, "Ports");
    let vlans: Vec<(u16, String)> = app
        .project
        .vlans
        .iter()
        .map(|v| (v.id, v.name.clone()))
        .collect();
    let n = model.ports.len();
    egui::Grid::new("ports")
        .striped(true)
        .num_columns(4)
        .show(ui, |ui| {
            ui.label(RichText::new("Port").strong());
            ui.label(RichText::new("Mode").strong());
            ui.label(RichText::new("Relié à").strong());
            ui.end_row();
            for i in 0..n {
                let pd = &model.ports[i];
                let pr = PortRef {
                    device: id,
                    port: i as u16,
                };
                ui.label(format!("{} ({})", pd.name, pd.kind.label()));
                if pd.kind.is_data() && model.category != crate::catalog::Category::Patch {
                    let mut mode = app.project.device(id).unwrap().port_mode(i as u16);
                    if mode_editor(ui, &mut mode, &vlans, i) {
                        app.checkpoint();
                        app.project
                            .device_mut(id)
                            .unwrap()
                            .ports
                            .entry(i as u16)
                            .or_default()
                            .mode = mode;
                        crate::cabling::recolor_all(&mut app.project);
                    }
                } else {
                    ui.label("—");
                }
                match app.project.cable_on(pr) {
                    Some(c) => {
                        let cid = c.id;
                        let txt =
                            RichText::new(format!("● {}", app.project.port_name(c.other(pr))))
                                .color(crate::ui::theme::readable(c.color.rgb()));
                        if ui.link(txt).clicked() {
                            app.selected_cable = Some(cid);
                        }
                    }
                    None => {
                        if ui
                            .small_button("relier…")
                            .on_hover_text("Choisir ce port puis cliquer l'autre dans la vue 2D")
                            .clicked()
                        {
                            crate::render::view2d::click_port(app, pr);
                            app.tab = crate::app::Tab::Rack;
                        }
                    }
                }
                ui.end_row();
            }
        });
}

/// Éditeur compact de mode de port. Retourne vrai si modifié.
fn mode_editor(ui: &mut Ui, mode: &mut PortMode, vlans: &[(u16, String)], idx: usize) -> bool {
    let mut changed = false;
    let first = vlans.first().map(|v| v.0).unwrap_or(1);
    ui.horizontal(|ui| {
        let kind = match mode {
            PortMode::Unset => 0,
            PortMode::Access(_) => 1,
            PortMode::Trunk { .. } => 2,
        };
        let mut k = kind;
        egui::ComboBox::from_id_salt(("pmode", idx))
            .width(64.0)
            .selected_text(["—", "Accès", "Trunk"][k])
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut k, 0, "—");
                ui.selectable_value(&mut k, 1, "Accès");
                ui.selectable_value(&mut k, 2, "Trunk");
            });
        if k != kind {
            *mode = match k {
                0 => PortMode::Unset,
                1 => PortMode::Access(first),
                _ => PortMode::Trunk {
                    native: first,
                    allowed: vlans.iter().map(|v| v.0).collect(),
                },
            };
            changed = true;
        }
        match mode {
            PortMode::Access(v) | PortMode::Trunk { native: v, .. } => {
                let label = vlans
                    .iter()
                    .find(|x| x.0 == *v)
                    .map(|x| format!("{} {}", x.0, x.1))
                    .unwrap_or(format!("{v} ?"));
                egui::ComboBox::from_id_salt(("pvlan", idx))
                    .width(110.0)
                    .selected_text(label)
                    .show_ui(ui, |ui| {
                        for (id, name) in vlans {
                            if ui
                                .selectable_label(*v == *id, format!("{id} {name}"))
                                .clicked()
                            {
                                *v = *id;
                                changed = true;
                            }
                        }
                    });
            }
            PortMode::Unset => {}
        }
    });
    changed
}

fn cable_ui(app: &mut App, ui: &mut Ui, cid: Id) {
    let Some(c) = app.project.cables.iter().find(|c| c.id == cid).cloned() else {
        app.selected_cable = None;
        return;
    };
    ui.heading(format!("Cordon {}", c.label));
    ui.label(format!(
        "{}\n↔ {}",
        app.project.port_name(c.a),
        app.project.port_name(c.b)
    ));
    let mut kind = c.kind;
    let mut color = c.color;
    let mut len = c.length_m;
    egui::Grid::new("cable").num_columns(2).show(ui, |ui| {
        ui.label("Type");
        egui::ComboBox::from_id_salt("ckind")
            .selected_text(kind.label())
            .show_ui(ui, |ui| {
                for k in CableKind::ALL {
                    ui.selectable_value(&mut kind, k, k.label());
                }
            });
        ui.end_row();
        ui.label("Couleur");
        egui::ComboBox::from_id_salt("ccolor")
            .selected_text(
                RichText::new(color.label()).color(crate::ui::theme::readable(color.rgb())),
            )
            .show_ui(ui, |ui| {
                for k in CableColor::ALL {
                    ui.selectable_value(
                        &mut color,
                        k,
                        RichText::new(k.label()).color(crate::ui::theme::readable(k.rgb())),
                    );
                }
            });
        ui.end_row();
        ui.label("Longueur");
        egui::ComboBox::from_id_salt("clen")
            .selected_text(format!("{len} m"))
            .show_ui(ui, |ui| {
                for l in crate::cabling::STOCK_LENGTHS {
                    ui.selectable_value(&mut len, l, format!("{l} m"));
                }
            });
        ui.end_row();
    });
    if kind != c.kind || color != c.color || len != c.length_m {
        app.checkpoint();
        if let Some(m) = app.project.cables.iter_mut().find(|x| x.id == cid) {
            m.kind = kind;
            m.color = color;
            m.length_m = len;
        }
    }
    ui.horizontal(|ui| {
        if ui
            .button(
                RichText::new(format!("{}  Supprimer le cordon", icon::TRASH))
                    .color(Color32::from_rgb(240, 110, 100)),
            )
            .clicked()
        {
            app.selected_cable = Some(cid);
            let keep = app.selected.take();
            app.delete_selection();
            app.selected = keep;
        }
        if ui.button("Couleur conseillée").clicked() {
            app.checkpoint();
            let col = crate::cabling::suggested_color(&app.project, &c);
            if let Some(m) = app.project.cables.iter_mut().find(|x| x.id == cid) {
                m.color = col;
            }
        }
    });
}

/// Fiche du cordon sélectionné seule (fenêtre de l'onglet câblage).
pub fn ui_cable_only(app: &mut App, ui: &mut Ui) {
    if let Some(c) = app.selected_cable {
        cable_ui(app, ui, c);
    }
}

/// Vignette d'une face d'appareil sur toute la largeur du panneau.
fn face_preview(ui: &mut Ui, m: &'static DeviceModel, face: Face) {
    let w = ui.available_width();
    let scale = w / PANEL_W;
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(w, m.face_height() * scale), egui::Sense::hover());
    ui.painter().rect_filled(rect.expand(2.0), 4.0, theme::BG);
    let mapper = crate::render::face::Affine {
        origin: rect.min,
        scale,
    };
    let none = |_: usize| None;
    crate::render::face::draw_face(
        ui.painter(),
        &mapper,
        m,
        face,
        &crate::render::face::FaceStyle {
            port_marker: &none,
            highlight_port: None,
        },
    );
    ui.painter().text(
        rect.right_top() + egui::vec2(-4.0, 2.0),
        egui::Align2::RIGHT_TOP,
        face.label(),
        egui::FontId::proportional(10.0),
        theme::TEXT_3,
    );
}
