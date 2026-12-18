//! État de l'application et cadre de l'interface (menus, panneaux, onglets).

use crate::catalog::{self, Category};
use crate::model::*;
use crate::render::{view2d, view3d};
use crate::ui;
use egui::{Color32, Key, RichText};
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Rack,
    View3d,
    Cabling,
    Network,
    Labels,
    Photo,
}

impl Tab {
    const ALL: [Tab; 6] = [
        Tab::Rack,
        Tab::View3d,
        Tab::Cabling,
        Tab::Network,
        Tab::Labels,
        Tab::Photo,
    ];
    fn label(self) -> &'static str {
        match self {
            Tab::Rack => "🗄 Baie 2D",
            Tab::View3d => "🧊 Vue 3D",
            Tab::Cabling => "🔌 Câblage",
            Tab::Network => "🖧 Réseau & VLAN",
            Tab::Labels => "🏷 Nommage & étiquettes",
            Tab::Photo => "📷 Import photo",
        }
    }
}

/// Charge utile du glisser-déposer depuis la palette.
#[derive(Clone, Debug)]
pub enum DragPayload {
    Model(&'static str),
}

pub struct View2d {
    pub zoom: f32,
    pub show_cables: bool,
    pub show_power: bool,
    pub show_photo: bool,
    pub photo_alpha: u8,
    /// Appareil en cours de déplacement + décalage de prise (U).
    pub drag: Option<(Id, f32)>,
}

impl Default for View2d {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            show_cables: true,
            show_power: false,
            show_photo: false,
            photo_alpha: 110,
            drag: None,
        }
    }
}

pub struct App {
    pub project: Project,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    pub tab: Tab,
    pub rack_id: Id,
    pub selected: Option<Id>,
    pub selected_cable: Option<Id>,
    pub pending_port: Option<PortRef>,
    pub v2d: View2d,
    pub v3d: view3d::View3dState,
    pub photo: ui::photo_tab::PhotoState,
    pub cabling: ui::cabling_tab::CablingState,
    pub labels: ui::labels_tab::LabelsState,
    pub palette_filter: String,
    status: String,
    status_time: f64,
    undo: Vec<String>,
    redo: Vec<String>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        setup_style(&cc.egui_ctx);
        // Arguments : un fichier projet à ouvrir, `--tab <onglet>` en option.
        let args: Vec<String> = std::env::args().skip(1).collect();
        let mut tab = Tab::Rack;
        let mut file = None;
        let mut it = args.iter();
        while let Some(a) = it.next() {
            if a == "--tab" {
                tab = match it.next().map(String::as_str) {
                    Some("3d") => Tab::View3d,
                    Some("cablage") => Tab::Cabling,
                    Some("reseau") => Tab::Network,
                    Some("etiquettes") => Tab::Labels,
                    Some("photo") => Tab::Photo,
                    _ => Tab::Rack,
                };
            } else {
                file = Some(PathBuf::from(a));
            }
        }
        let loaded = file.as_ref().map(|f| {
            std::fs::read_to_string(f)
                .map_err(anyhow::Error::from)
                .and_then(|s| Project::load_json(&s))
        });
        let (project, path, status) = match loaded {
            Some(Ok(p)) => (
                p,
                file.clone(),
                format!("Ouvert : {}", file.as_ref().unwrap().display()),
            ),
            Some(Err(e)) => (Project::demo(), None, format!("Lecture impossible : {e}")),
            None => (
                Project::demo(),
                None,
                "Projet de démonstration chargé — Fichier › Nouveau pour partir de zéro."
                    .to_string(),
            ),
        };
        let rack_id = project.racks[0].id;
        Self {
            project,
            path,
            dirty: false,
            tab,
            rack_id,
            selected: None,
            selected_cable: None,
            pending_port: None,
            v2d: View2d::default(),
            v3d: Default::default(),
            photo: Default::default(),
            cabling: Default::default(),
            labels: Default::default(),
            palette_filter: String::new(),
            status,
            status_time: 0.0,
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    pub fn notify(&mut self, msg: impl Into<String>) {
        self.status = msg.into();
        self.status_time = 0.0;
    }

    /// Instantané avant modification (annulable).
    pub fn checkpoint(&mut self) {
        if let Ok(s) = serde_json::to_string(&self.project) {
            self.undo.push(s);
            if self.undo.len() > 100 {
                self.undo.remove(0);
            }
            self.redo.clear();
            self.dirty = true;
        }
    }

    /// Oublie le dernier instantané (action finalement refusée).
    pub fn undo_discard(&mut self) {
        self.undo.pop();
    }

    fn restore(&mut self, s: &str) {
        if let Ok(p) = serde_json::from_str::<Project>(s) {
            self.project = p;
            if self.project.rack(self.rack_id).is_none() {
                self.rack_id = self.project.racks.first().map(|r| r.id).unwrap_or(0);
            }
            self.selected = self
                .selected
                .filter(|id| self.project.device(*id).is_some());
            self.selected_cable = self
                .selected_cable
                .filter(|id| self.project.cables.iter().any(|c| c.id == *id));
            self.pending_port = None;
        }
    }

    pub fn undo(&mut self) {
        if let Some(s) = self.undo.pop() {
            if let Ok(cur) = serde_json::to_string(&self.project) {
                self.redo.push(cur);
            }
            self.restore(&s);
            self.notify("Annulé");
        }
    }

    pub fn redo(&mut self) {
        if let Some(s) = self.redo.pop() {
            if let Ok(cur) = serde_json::to_string(&self.project) {
                self.undo.push(cur);
            }
            self.restore(&s);
            self.notify("Rétabli");
        }
    }

    fn set_project(&mut self, p: Project, path: Option<PathBuf>) {
        self.rack_id = p.racks.first().map(|r| r.id).unwrap_or(0);
        self.project = p;
        self.path = path;
        self.dirty = false;
        self.selected = None;
        self.selected_cable = None;
        self.pending_port = None;
        self.undo.clear();
        self.redo.clear();
    }

    fn open(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Projet RackPlan", &["json"])
            .pick_file()
        else {
            return;
        };
        match std::fs::read_to_string(&path)
            .map_err(anyhow::Error::from)
            .and_then(|s| Project::load_json(&s))
        {
            Ok(p) => {
                self.set_project(p, Some(path.clone()));
                self.notify(format!("Ouvert : {}", path.display()));
            }
            Err(e) => self.notify(format!("Lecture impossible : {e}")),
        }
    }

    fn save(&mut self, save_as: bool) {
        let path = match (&self.path, save_as) {
            (Some(p), false) => p.clone(),
            _ => {
                let name = format!("{}.rackplan.json", sanitize(&self.project.name));
                match rfd::FileDialog::new()
                    .add_filter("Projet RackPlan", &["json"])
                    .set_file_name(name)
                    .save_file()
                {
                    Some(p) => p,
                    None => return,
                }
            }
        };
        match self
            .project
            .save_json()
            .and_then(|s| Ok(std::fs::write(&path, s)?))
        {
            Ok(()) => {
                self.dirty = false;
                self.notify(format!("Enregistré : {}", path.display()));
                self.path = Some(path);
            }
            Err(e) => self.notify(format!("Échec de l'enregistrement : {e}")),
        }
    }

    /// Enregistre un texte exporté via une boîte de dialogue.
    pub fn export_text(&mut self, default_name: &str, ext: &str, content: String) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter(ext.to_uppercase(), &[ext])
            .set_file_name(default_name)
            .save_file()
        else {
            return;
        };
        // BOM UTF-8 pour que les CSV s'ouvrent avec les accents dans Excel.
        let bytes = if ext == "csv" {
            [b"\xEF\xBB\xBF".as_slice(), content.as_bytes()].concat()
        } else {
            content.into_bytes()
        };
        match std::fs::write(&path, bytes) {
            Ok(()) => self.notify(format!("Exporté : {}", path.display())),
            Err(e) => self.notify(format!("Échec de l'export : {e}")),
        }
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        let typing = ctx.egui_wants_keyboard_input();
        let (undo, redo, save, del, esc) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::COMMAND, Key::Z),
                i.consume_key(egui::Modifiers::COMMAND, Key::Y),
                i.consume_key(egui::Modifiers::COMMAND, Key::S),
                !typing && i.key_pressed(Key::Delete),
                i.key_pressed(Key::Escape),
            )
        });
        if undo && !typing {
            self.undo();
        }
        if redo && !typing {
            self.redo();
        }
        if save {
            self.save(false);
        }
        if esc {
            self.pending_port = None;
            self.v2d.drag = None;
        }
        if del {
            self.delete_selection();
        }
    }

    pub fn delete_selection(&mut self) {
        if let Some(c) = self.selected_cable.take() {
            self.checkpoint();
            self.project.cables.retain(|x| x.id != c);
            crate::labels::apply_naming(&mut self.project);
            self.notify("Cordon supprimé");
        } else if let Some(d) = self.selected.take() {
            self.checkpoint();
            let name = self
                .project
                .device(d)
                .map(|d| d.name.clone())
                .unwrap_or_default();
            self.project.remove_device(d);
            self.notify(format!("{name} retiré de la baie"));
        }
    }

    fn menu(&mut self, ui: &mut egui::Ui) {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("Fichier", |ui| {
                if ui.button("Nouveau").clicked() {
                    self.set_project(Project::default(), None);
                    self.notify("Nouveau projet");
                    ui.close();
                }
                if ui.button("Projet de démonstration").clicked() {
                    self.set_project(Project::demo(), None);
                    ui.close();
                }
                if ui.button("Ouvrir…").clicked() {
                    ui.close();
                    self.open();
                }
                ui.separator();
                if ui.button("Enregistrer      Ctrl+S").clicked() {
                    ui.close();
                    self.save(false);
                }
                if ui.button("Enregistrer sous…").clicked() {
                    ui.close();
                    self.save(true);
                }
                ui.separator();
                if ui.button("Exporter l'inventaire (CSV)").clicked() {
                    ui.close();
                    let s = crate::labels::devices_csv(&self.project);
                    self.export_text("inventaire.csv", "csv", s);
                }
                if ui.button("Exporter le plan de câblage (CSV)").clicked() {
                    ui.close();
                    let s = crate::labels::cables_csv(&self.project);
                    self.export_text("cablage.csv", "csv", s);
                }
            });
            ui.menu_button("Édition", |ui| {
                if ui
                    .add_enabled(
                        !self.undo.is_empty(),
                        egui::Button::new("Annuler      Ctrl+Z"),
                    )
                    .clicked()
                {
                    self.undo();
                    ui.close();
                }
                if ui
                    .add_enabled(
                        !self.redo.is_empty(),
                        egui::Button::new("Rétablir     Ctrl+Y"),
                    )
                    .clicked()
                {
                    self.redo();
                    ui.close();
                }
                ui.separator();
                if ui.button("Supprimer la sélection   Suppr").clicked() {
                    self.delete_selection();
                    ui.close();
                }
            });
            ui.menu_button("Baie", |ui| {
                if ui.button("Ajouter une baie").clicked() {
                    self.checkpoint();
                    let id = self.project.new_id();
                    let n = self.project.racks.len() + 1;
                    self.project
                        .racks
                        .push(Rack::new(id, &format!("R{n:02}"), 42));
                    self.rack_id = id;
                    ui.close();
                }
                let can_delete = self.project.racks.len() > 1;
                if ui
                    .add_enabled(can_delete, egui::Button::new("Supprimer la baie courante"))
                    .clicked()
                {
                    self.checkpoint();
                    let ids: Vec<Id> = self
                        .project
                        .rack(self.rack_id)
                        .map(|r| r.devices.iter().map(|d| d.id).collect())
                        .unwrap_or_default();
                    for id in ids {
                        self.project.remove_device(id);
                    }
                    self.project.racks.retain(|r| r.id != self.rack_id);
                    self.rack_id = self.project.racks[0].id;
                    ui.close();
                }
            });
            ui.separator();
            // Choix de la baie courante.
            let current = self
                .project
                .rack(self.rack_id)
                .map(|r| r.name.clone())
                .unwrap_or_default();
            egui::ComboBox::from_id_salt("rack_pick")
                .selected_text(format!("Baie {current}"))
                .show_ui(ui, |ui| {
                    for r in &self.project.racks {
                        ui.selectable_value(&mut self.rack_id, r.id, &r.name);
                    }
                });
            ui.separator();
            for t in Tab::ALL {
                ui.selectable_value(&mut self.tab, t, t.label());
            }
        });
    }

    fn palette(&mut self, ui: &mut egui::Ui) {
        ui.heading("Catalogue");
        ui.label(RichText::new("Glisse un modèle sur la baie").small().weak());
        ui.add(egui::TextEdit::singleline(&mut self.palette_filter).hint_text("Filtrer…"));
        ui.add_space(4.0);
        let filter = self.palette_filter.to_lowercase();
        egui::ScrollArea::vertical().show(ui, |ui| {
            for cat in Category::ALL {
                let models: Vec<_> = catalog::all()
                    .iter()
                    .filter(|m| m.category == cat)
                    .filter(|m| filter.is_empty() || m.name.to_lowercase().contains(&filter) || m.key.contains(&filter))
                    .collect();
                if models.is_empty() {
                    continue;
                }
                egui::CollapsingHeader::new(cat.label()).default_open(true).show(ui, |ui| {
                    for m in models {
                        let id = egui::Id::unique(("palette", m.key));
                        let r = ui.dnd_drag_source(id, DragPayload::Model(m.key), |ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(format!("{}U", m.height_u)).monospace().color(Color32::from_rgb(120, 170, 255)));
                                ui.label(m.name);
                            });
                        });
                        let resp = r.response.on_hover_text(format!(
                            "{}\n{} · profondeur {} mm · {} ports\nDouble-clic : poser au premier U libre",
                            m.vendor_hint,
                            m.category.label(),
                            m.depth_mm,
                            m.ports.len()
                        ));
                        if resp.double_clicked() {
                            let free = self.project.rack(self.rack_id).and_then(|r| r.first_free_from_top(m.height_u));
                            if let Some(u) = free {
                                self.checkpoint();
                                self.selected = self.project.add_device(self.rack_id, m.key, u);
                                self.notify(format!("{} posé en U{u}", m.name));
                            } else {
                                self.notify("Plus de place dans la baie");
                            }
                        }
                    }
                });
            }
        });
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let rack = self.project.rack(self.rack_id);
            if let Some(r) = rack {
                let used = r.used_u();
                ui.label(format!("{} : {}/{} U occupés", r.name, used, r.height_u));
                ui.separator();
            }
            let watts: f32 = self
                .project
                .all_devices()
                .map(|(_, d)| d.model().power_w)
                .sum();
            ui.label(format!(
                "{} appareils · {} cordons · ~{:.0} W",
                self.project.all_devices().count(),
                self.project.cables.len(),
                watts
            ));
            ui.separator();
            if self.pending_port.is_some() {
                ui.label(RichText::new("Câblage en cours").color(Color32::from_rgb(255, 220, 0)));
                ui.separator();
            }
            ui.label(&self.status);
        });
    }
}

fn sanitize(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn setup_style(ctx: &egui::Context) {
    ctx.set_visuals(egui::Visuals::dark());
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 5.0);
    });
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = &ui.ctx().clone();
        self.shortcuts(ctx);
        let title = format!(
            "RackPlan — {}{}",
            self.project.name,
            if self.dirty { " •" } else { "" }
        );
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));

        egui::Panel::top("menu").show(ui, |ui| self.menu(ui));
        egui::Panel::bottom("status").show(ui, |ui| self.status_bar(ui));
        if matches!(self.tab, Tab::Rack | Tab::View3d) {
            egui::Panel::left("palette")
                .default_size(250.0)
                .show(ui, |ui| self.palette(ui));
        }
        if matches!(self.tab, Tab::Rack | Tab::View3d | Tab::Network) {
            egui::Panel::right("inspector")
                .default_size(330.0)
                .show(ui, |ui| ui::inspector::ui(self, ui));
        }
        egui::CentralPanel::default().show(ui, |ui| match self.tab {
            Tab::Rack => {
                ui.horizontal(|ui| {
                    ui.label("Zoom");
                    ui.add(egui::Slider::new(&mut self.v2d.zoom, 0.5..=4.0).logarithmic(true));
                    ui.checkbox(&mut self.v2d.show_cables, "Cordons");
                    ui.checkbox(&mut self.v2d.show_power, "Alimentations");
                    ui.add_enabled_ui(self.photo.has_image(), |ui| {
                        ui.checkbox(&mut self.v2d.show_photo, "Photo en calque");
                        ui.add(
                            egui::Slider::new(&mut self.v2d.photo_alpha, 20..=255)
                                .show_value(false),
                        );
                    });
                });
                view2d::ui(self, ui);
            }
            Tab::View3d => {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.v3d.show_cables, "Cordons");
                    ui.checkbox(&mut self.v3d.show_power, "Alimentations");
                    ui.checkbox(&mut self.v3d.side_panels, "Panneaux latéraux");
                    ui.checkbox(&mut self.v3d.explode, "Sortir l'appareil sélectionné");
                    if ui.button("Vue avant").clicked() {
                        self.v3d.cam.yaw = 0.0;
                        self.v3d.cam.pitch = 0.05;
                    }
                    if ui.button("Vue arrière").clicked() {
                        self.v3d.cam.yaw = std::f32::consts::PI;
                        self.v3d.cam.pitch = 0.05;
                    }
                    if ui.button("Réinitialiser").clicked() {
                        self.v3d.cam = Default::default();
                    }
                });
                view3d::ui(self, ui);
            }
            Tab::Cabling => ui::cabling_tab::ui(self, ui),
            Tab::Network => ui::network_tab::ui(self, ui),
            Tab::Labels => ui::labels_tab::ui(self, ui),
            Tab::Photo => ui::photo_tab::ui(self, ui),
        });
    }
}
