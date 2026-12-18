//! État de l'application et cadre de l'interface (menus, panneaux, onglets).

use crate::catalog::{self, Category};
use crate::model::*;
use crate::render::{view2d, view3d};
use crate::ui;
use crate::ui::theme::{self, icon};
use egui::{Key, RichText};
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
            Tab::Rack => "Élévation",
            Tab::View3d => "Vue 3D",
            Tab::Cabling => "Câblage",
            Tab::Network => "Réseau & VLAN",
            Tab::Labels => "Nommage & étiquettes",
            Tab::Photo => "Import photo",
        }
    }
    fn icon(self) -> &'static str {
        match self {
            Tab::Rack => icon::ROWS,
            Tab::View3d => icon::CUBE,
            Tab::Cabling => icon::PLUG,
            Tab::Network => icon::TREE_STRUCTURE,
            Tab::Labels => icon::TAG,
            Tab::Photo => icon::CAMERA,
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
    /// Appareil qui vient d'être posé (instant de la pose), pour l'animation.
    pub flash: Option<(Id, f64)>,
}

impl Default for View2d {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            flash: None,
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
    pub palette_brand: Option<&'static str>,
    pub palette_cat: Option<Category>,
    status: String,
    status_time: f64,
    toasts: Vec<ui::fx::Toast>,
    logo: Option<egui::TextureHandle>,
    /// Écran d'ouverture encore affiché.
    splash: bool,
    last_tab: Tab,
    tab_since: f64,
    intro_3d: Option<f64>,
    undo: Vec<String>,
    redo: Vec<String>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::install(&cc.egui_ctx);
        // Arguments : un fichier projet à ouvrir, `--tab <onglet>` en option.
        let args: Vec<String> = std::env::args().skip(1).collect();
        let mut tab = Tab::Rack;
        let mut file = None;
        let mut splash = true;
        let mut it = args.iter();
        while let Some(a) = it.next() {
            if a == "--no-splash" {
                splash = false;
            } else if a == "--tab" {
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
            None => (Project::demo(), None, {
                let w = crate::catalog_data::warnings();
                if w.is_empty() {
                    format!(
                        "Projet de démonstration chargé · {} modèles au catalogue",
                        catalog::all().len()
                    )
                } else {
                    format!("{} avertissement(s) dans le catalogue : {}", w.len(), w[0])
                }
            }),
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
            palette_brand: None,
            palette_cat: None,
            status,
            status_time: 0.0,
            toasts: Vec::new(),
            logo: ui::fx::load_logo(&cc.egui_ctx),
            splash,
            last_tab: tab,
            tab_since: 0.0,
            intro_3d: None,
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    pub fn notify(&mut self, msg: impl Into<String>) {
        self.status = msg.into();
        self.toasts.push(ui::fx::Toast::new(self.status.clone()));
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

    fn file_menu(&mut self, ui: &mut egui::Ui) {
        let item = |ui: &mut egui::Ui, glyph: &str, text: &str| {
            ui.button(format!("{glyph}  {text}")).clicked()
        };
        if item(ui, icon::FILE_PLUS, "Nouveau projet") {
            self.set_project(Project::default(), None);
            self.notify("Nouveau projet");
            ui.close();
        }
        if item(ui, icon::SPARKLE, "Projet de démonstration") {
            self.set_project(Project::demo(), None);
            ui.close();
        }
        if item(ui, icon::FOLDER_OPEN, "Ouvrir…") {
            ui.close();
            self.open();
        }
        ui.separator();
        if item(ui, icon::FLOPPY_DISK, "Enregistrer (Ctrl+S)") {
            ui.close();
            self.save(false);
        }
        if item(ui, icon::FLOPPY_DISK, "Enregistrer sous…") {
            ui.close();
            self.save(true);
        }
        ui.separator();
        if item(ui, icon::EXPORT, "Exporter l'inventaire (CSV)") {
            ui.close();
            let s = crate::labels::devices_csv(&self.project);
            self.export_text("inventaire.csv", "csv", s);
        }
        if item(ui, icon::EXPORT, "Exporter le plan de câblage (CSV)") {
            ui.close();
            let s = crate::labels::cables_csv(&self.project);
            self.export_text("cablage.csv", "csv", s);
        }
    }

    /// Rail de navigation à icônes (gauche).
    fn nav_rail(&mut self, ui: &mut egui::Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(4.0);
            if let Some(logo) = &self.logo {
                ui.add(egui::Image::new(logo).fit_to_exact_size(egui::vec2(32.0, 32.0)))
                    .on_hover_text(format!("RackPlan {}", env!("CARGO_PKG_VERSION")));
            }
            ui.add_space(14.0);
            let mut selected_y = None;
            for t in Tab::ALL {
                let r = theme::icon_button(ui, t.icon(), t.label(), self.tab == t);
                if r.clicked() {
                    self.tab = t;
                }
                if self.tab == t {
                    selected_y = Some(r.rect.center().y);
                }
                ui.add_space(4.0);
            }
            // Repère de l'onglet actif, qui glisse d'un onglet à l'autre.
            if let Some(y) = selected_y {
                let y = ui
                    .ctx()
                    .animate_value_with_time(egui::Id::unique("rail_marker"), y, 0.18);
                let x = ui.max_rect().left();
                ui.painter().rect_filled(
                    egui::Rect::from_center_size(egui::pos2(x + 1.5, y), egui::vec2(3.0, 20.0)),
                    2.0,
                    theme::ACCENT,
                );
            }
        });
    }

    /// Barre supérieure : fil d'Ariane, baies, actions.
    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            ui.menu_button(RichText::new(icon::LIST).size(18.0), |ui| {
                self.file_menu(ui)
            });
            ui.add_space(6.0);
            ui.label(
                RichText::new(&self.project.name)
                    .family(theme::semibold())
                    .size(15.0)
                    .color(theme::TEXT),
            );
            if self.dirty {
                ui.label(RichText::new("●").size(10.0).color(theme::WARNING))
                    .on_hover_text("Modifications non enregistrées");
            }
            ui.label(
                RichText::new(format!("{}  ›  {}", self.project.site, self.project.room))
                    .color(theme::TEXT_3),
            );
            ui.add_space(14.0);
            // Baies en pastilles.
            let racks: Vec<(Id, String)> = self
                .project
                .racks
                .iter()
                .map(|r| (r.id, r.name.clone()))
                .collect();
            for (id, name) in racks {
                if theme::chip(ui, &format!("{} {name}", icon::ROWS), self.rack_id == id).clicked()
                {
                    self.rack_id = id;
                }
            }
            if theme::chip(ui, icon::PLUS, false)
                .on_hover_text("Ajouter une baie")
                .clicked()
            {
                self.checkpoint();
                let id = self.project.new_id();
                let n = self.project.racks.len() + 1;
                self.project
                    .racks
                    .push(Rack::new(id, &format!("R{n:02}"), 42));
                self.rack_id = id;
            }
            if self.project.racks.len() > 1
                && theme::chip(ui, icon::TRASH, false)
                    .on_hover_text("Supprimer la baie courante")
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
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::primary_button(ui, format!("{}  Enregistrer", icon::FLOPPY_DISK))
                    .clicked()
                {
                    self.save(false);
                }
                ui.add_space(4.0);
                ui.add_enabled_ui(!self.redo.is_empty(), |ui| {
                    if theme::icon_button(ui, icon::ARROW_CLOCKWISE, "Rétablir (Ctrl+Y)", false)
                        .clicked()
                    {
                        self.redo();
                    }
                });
                ui.add_enabled_ui(!self.undo.is_empty(), |ui| {
                    if theme::icon_button(
                        ui,
                        icon::ARROW_COUNTER_CLOCKWISE,
                        "Annuler (Ctrl+Z)",
                        false,
                    )
                    .clicked()
                    {
                        self.undo();
                    }
                });
            });
        });
    }

    fn palette(&mut self, ui: &mut egui::Ui) {
        theme::title(ui, "Catalogue");
        ui.label(
            RichText::new(
                "Glisse un appareil sur la baie, double-clic pour le poser au premier U libre",
            )
            .small()
            .color(theme::TEXT_3),
        );
        ui.add_space(6.0);
        ui.add(
            egui::TextEdit::singleline(&mut self.palette_filter)
                .hint_text(format!("{}  Rechercher un modèle…", icon::MAGNIFYING_GLASS))
                .desired_width(f32::INFINITY),
        );
        ui.add_space(6.0);
        let brand_label = self.palette_brand.unwrap_or("Toutes les marques");
        egui::ComboBox::from_id_salt("brand")
            .width(ui.available_width() - 8.0)
            .selected_text(format!("{}  {brand_label}", icon::FUNNEL))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut self.palette_brand, None, "Toutes les marques");
                for b in catalog::brands() {
                    let n = catalog::all().iter().filter(|m| m.brand == b).count();
                    ui.selectable_value(&mut self.palette_brand, Some(b), format!("{b}  ({n})"));
                }
            });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(5.0, 5.0);
            if theme::chip(ui, "Tout", self.palette_cat.is_none()).clicked() {
                self.palette_cat = None;
            }
            for c in Category::ALL {
                if theme::chip(ui, c.label(), self.palette_cat == Some(c)).clicked() {
                    self.palette_cat = if self.palette_cat == Some(c) {
                        None
                    } else {
                        Some(c)
                    };
                }
            }
        });
        ui.add_space(8.0);
        let filter = self.palette_filter.to_lowercase();
        let models: Vec<&'static catalog::DeviceModel> = catalog::all()
            .iter()
            .filter(|m| self.palette_brand.is_none_or(|b| m.brand == b))
            .filter(|m| self.palette_cat.is_none_or(|c| m.category == c))
            .filter(|m| {
                filter.is_empty()
                    || m.name.to_lowercase().contains(&filter)
                    || m.key.contains(&filter)
            })
            .collect();
        let mut models = models;
        let cat_rank = |c: Category| Category::ALL.iter().position(|x| *x == c).unwrap_or(99);
        models.sort_by_key(|m| {
            (
                cat_rank(m.category),
                m.brand != catalog::GENERIC,
                m.brand,
                m.name,
            )
        });
        ui.label(
            RichText::new(format!("{} modèles", models.len()))
                .small()
                .color(theme::TEXT_3),
        );
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut last_cat = None;
                for m in models {
                    if last_cat != Some(m.category) {
                        last_cat = Some(m.category);
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(theme::category_icon(m.category))
                                    .color(theme::ACCENT),
                            );
                            ui.label(
                                RichText::new(m.category.label().to_uppercase())
                                    .size(11.0)
                                    .strong()
                                    .color(theme::TEXT_3),
                            );
                        });
                    }
                    let id = egui::Id::unique(("palette", m.key));
                    // Source de glisser maison : la carte reste en place (egui la ferait
                    // flotter sous le curseur et masquer la baie), seule une pastille suit.
                    let dragging = ui.ctx().is_being_dragged(id);
                    let card = ui
                        .scope(|ui| {
                            if dragging {
                                ui.multiply_opacity(0.35);
                            }
                            model_card(ui, m);
                        })
                        .response;
                    let resp = ui.interact(card.rect, id, egui::Sense::click_and_drag());
                    let hov = ui.ctx().animate_bool_with_time(
                        id.with("hov"),
                        resp.hovered() && !dragging,
                        0.15,
                    );
                    if hov > 0.0 {
                        ui.painter().rect_stroke(
                            card.rect,
                            8.0,
                            egui::Stroke::new(1.0 + hov, theme::ACCENT.gamma_multiply(hov)),
                            egui::StrokeKind::Inside,
                        );
                    }
                    if dragging {
                        egui::DragAndDrop::set_payload(ui.ctx(), DragPayload::Model(m.key));
                        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                        if let Some(p) = ui.ctx().pointer_interact_pos() {
                            drag_pill(ui.ctx(), p, m);
                        }
                    }
                    let resp = resp
                        .on_hover_cursor(egui::CursorIcon::Grab)
                        .on_hover_ui(|ui| {
                            ui.label(RichText::new(m.name).strong());
                            if !m.name.contains(m.vendor_hint) && !m.vendor_hint.is_empty() {
                                ui.label(RichText::new(m.vendor_hint).small().color(theme::TEXT_2));
                            }
                            ui.label(format!(
                                "{} · {}U · profondeur {} mm · {} ports · ~{} W",
                                m.category.label(),
                                m.height_u,
                                m.depth_mm,
                                m.ports.len(),
                                m.power_w
                            ));
                            if !m.notes.is_empty() {
                                ui.label(RichText::new(m.notes).small().color(theme::TEXT_3));
                            }
                        });
                    if resp.double_clicked() {
                        let free = self
                            .project
                            .rack(self.rack_id)
                            .and_then(|r| r.first_free_from_top(m.height_u));
                        if let Some(u) = free {
                            self.checkpoint();
                            self.selected = self.project.add_device(self.rack_id, m.key, u);
                            self.notify(format!("{} posé en U{u}", m.name));
                        } else {
                            self.notify("Plus de place dans la baie");
                        }
                    }
                    ui.add_space(4.0);
                }
            });
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            if let Some(r) = self.project.rack(self.rack_id) {
                let ratio = r.used_u() as f32 / r.height_u.max(1) as f32;
                ui.label(
                    RichText::new(format!("{}  {}/{} U", icon::ROWS, r.used_u(), r.height_u))
                        .color(theme::TEXT_2),
                );
                theme::meter(ui, ratio, 80.0);
            }
            let watts: f32 = self
                .project
                .all_devices()
                .map(|(_, d)| d.model().power_w)
                .sum();
            ui.label(
                RichText::new(format!(
                    "{}  {} appareils",
                    icon::HARD_DRIVES,
                    self.project.all_devices().count()
                ))
                .color(theme::TEXT_2),
            );
            ui.label(
                RichText::new(format!(
                    "{}  {} cordons",
                    icon::PLUG,
                    self.project.cables.len()
                ))
                .color(theme::TEXT_2),
            );
            ui.label(
                RichText::new(format!("{}  ~{watts:.0} W", icon::LIGHTNING)).color(theme::TEXT_2),
            );
            if self.pending_port.is_some() {
                ui.label(
                    RichText::new(format!(
                        "{}  Câblage en cours — Échap pour annuler",
                        icon::LINK
                    ))
                    .color(theme::WARNING),
                );
            }
            ui.label(RichText::new(&self.status).color(theme::TEXT_3));
        });
    }

    /// Barre d'outils flottante au-dessus du canevas.
    fn canvas_toolbar(&mut self, ui: &mut egui::Ui, area: egui::Rect) {
        let tab = self.tab;
        egui::Area::new(egui::Id::unique("canvas_toolbar"))
            .fixed_pos(area.center_top() + egui::vec2(0.0, 12.0))
            .pivot(egui::Align2::CENTER_TOP)
            .order(egui::Order::Foreground)
            .show(ui.ctx(), |ui| {
                theme::floating_frame().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        if tab == Tab::Rack {
                            theme::toggle(
                                ui,
                                &mut self.v2d.show_cables,
                                icon::PLUG,
                                "Afficher les cordons",
                            );
                            theme::toggle(
                                ui,
                                &mut self.v2d.show_power,
                                icon::LIGHTNING,
                                "Afficher les alimentations",
                            );
                            if self.photo.has_image() {
                                theme::toggle(
                                    ui,
                                    &mut self.v2d.show_photo,
                                    icon::CAMERA,
                                    "Photo en calque",
                                );
                                if self.v2d.show_photo {
                                    ui.add(
                                        egui::Slider::new(&mut self.v2d.photo_alpha, 20..=255)
                                            .show_value(false),
                                    );
                                }
                            }
                            ui.separator();
                            if theme::icon_button(ui, icon::MINUS, "Dézoomer", false).clicked() {
                                self.v2d.zoom = (self.v2d.zoom / 1.25).max(0.5);
                            }
                            ui.label(
                                RichText::new(format!("{:.0} %", self.v2d.zoom * 100.0))
                                    .monospace()
                                    .color(theme::TEXT_2),
                            );
                            if theme::icon_button(ui, icon::PLUS, "Zoomer", false).clicked() {
                                self.v2d.zoom = (self.v2d.zoom * 1.25).min(4.0);
                            }
                            if theme::icon_button(
                                ui,
                                icon::CORNERS_OUT,
                                "Ajuster à la fenêtre",
                                false,
                            )
                            .clicked()
                            {
                                self.v2d.zoom = 1.0;
                            }
                        } else {
                            theme::toggle(
                                ui,
                                &mut self.v3d.show_cables,
                                icon::PLUG,
                                "Afficher les cordons",
                            );
                            theme::toggle(
                                ui,
                                &mut self.v3d.show_power,
                                icon::LIGHTNING,
                                "Afficher les alimentations",
                            );
                            theme::toggle(
                                ui,
                                &mut self.v3d.side_panels,
                                icon::SQUARES_FOUR,
                                "Panneaux latéraux",
                            );
                            theme::toggle(
                                ui,
                                &mut self.v3d.explode,
                                icon::ARROWS_IN_SIMPLE,
                                "Sortir l'appareil sélectionné",
                            );
                            ui.separator();
                            if ui.button("Avant").clicked() {
                                self.v3d.cam.yaw = 0.0;
                                self.v3d.cam.pitch = 0.05;
                            }
                            if ui.button("Arrière").clicked() {
                                self.v3d.cam.yaw = std::f32::consts::PI;
                                self.v3d.cam.pitch = 0.05;
                            }
                            if theme::icon_button(ui, icon::CORNERS_OUT, "Vue par défaut", false)
                                .clicked()
                            {
                                self.v3d.cam = Default::default();
                            }
                        }
                    });
                });
            });
    }
}

/// Pastille qui suit le curseur pendant un glisser depuis le catalogue,
/// décalée pour laisser voir l'emplacement visé.
fn drag_pill(ctx: &egui::Context, p: egui::Pos2, m: &'static catalog::DeviceModel) {
    egui::Area::new(egui::Id::unique("drag_pill"))
        .order(egui::Order::Tooltip)
        .fixed_pos(p + egui::vec2(18.0, 14.0))
        .interactable(false)
        .show(ctx, |ui| {
            theme::floating_frame().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(theme::category_icon(m.category)).color(theme::ACCENT));
                    ui.label(RichText::new(m.name).color(theme::TEXT));
                    ui.label(
                        RichText::new(format!("{}U", m.height_u))
                            .monospace()
                            .color(theme::ACCENT),
                    );
                });
            });
        });
}

/// Carte d'un modèle : vignette de façade dessinée + nom + caractéristiques.
fn model_card(ui: &mut egui::Ui, m: &'static catalog::DeviceModel) {
    egui::Frame::new()
        .fill(theme::ELEVATED.gamma_multiply(0.6))
        .corner_radius(8)
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().interact_size.y = 14.0;
            ui.spacing_mut().item_spacing.y = 2.0;
            let w = ui.available_width();
            let scale = w / catalog::PANEL_W;
            let h = m.face_height() * scale;
            let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
            let mapper = crate::render::face::Affine {
                origin: rect.min,
                scale,
            };
            let none = |_: usize| None;
            crate::render::face::draw_face(
                ui.painter(),
                &mapper,
                m,
                catalog::Face::Front,
                &crate::render::face::FaceStyle {
                    port_marker: &none,
                    highlight_port: None,
                },
            );
            ui.add_space(2.0);
            let generic = m.brand == catalog::GENERIC;
            ui.horizontal(|ui| {
                let title = if generic { m.name } else { m.vendor_hint };
                ui.label(RichText::new(title).color(theme::TEXT).size(12.5));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{}U", m.height_u))
                            .monospace()
                            .color(theme::ACCENT),
                    );
                });
            });
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let brand_col = if generic {
                    theme::TEXT_3
                } else {
                    theme::TEXT_2
                };
                ui.label(RichText::new(m.brand).size(11.0).color(brand_col).strong());
                ui.label(
                    RichText::new(format!(
                        "· {:.0} mm · ~{:.0} W · {} ports",
                        m.depth_mm,
                        m.power_w,
                        m.ports.len()
                    ))
                    .size(11.0)
                    .color(theme::TEXT_3),
                );
            });
        });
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

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = &ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        if self.splash {
            if ctx.input(|i| i.pointer.any_click() || i.key_pressed(Key::Escape)) && now < 1.6 {
                // Clic : on saute à la fin de l'animation.
                self.splash = false;
            } else {
                self.splash = ui::fx::splash(ctx, self.logo.as_ref(), now as f32);
            }
        }
        if self.tab != self.last_tab {
            self.last_tab = self.tab;
            self.tab_since = now;
            if self.tab == Tab::View3d && self.intro_3d.is_none() {
                self.intro_3d = Some(now);
            }
        }
        // Première entrée en vue 3D : la caméra pivote jusqu'à sa position.
        if let Some(t0) = self.intro_3d
            && self.tab == Tab::View3d
        {
            let p = ((now - t0) as f32 / 1.1).min(1.0);
            if p < 1.0 {
                let def = view3d::Camera::default();
                let e = ui::fx::ease_out(p);
                self.v3d.cam.yaw = def.yaw - 1.1 * (1.0 - e);
                self.v3d.cam.pitch = def.pitch + 0.35 * (1.0 - e);
                self.v3d.cam.dist = def.dist * (1.0 + 0.35 * (1.0 - e));
                ctx.request_repaint();
            } else {
                self.intro_3d = Some(f64::NEG_INFINITY);
            }
        }
        self.shortcuts(ctx);
        let title = format!(
            "RackPlan — {}{}",
            self.project.name,
            if self.dirty { " •" } else { "" }
        );
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));

        let bar = egui::Frame::new()
            .fill(theme::BG)
            .inner_margin(egui::Margin::symmetric(12, 6));
        egui::Panel::left("nav")
            .exact_size(58.0)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(theme::SURFACE)
                    .inner_margin(egui::Margin::symmetric(0, 8)),
            )
            .show(ui, |ui| self.nav_rail(ui));
        egui::Panel::top("top")
            .exact_size(48.0)
            .frame(bar)
            .show(ui, |ui| self.top_bar(ui));
        egui::Panel::bottom("status")
            .exact_size(30.0)
            .frame(bar)
            .show(ui, |ui| self.status_bar(ui));
        if matches!(self.tab, Tab::Rack | Tab::View3d) {
            egui::Panel::left("palette")
                .default_size(300.0)
                .frame(theme::panel_frame())
                .show(ui, |ui| self.palette(ui));
        }
        if matches!(self.tab, Tab::Rack | Tab::View3d | Tab::Network) {
            egui::Panel::right("inspector")
                .default_size(340.0)
                .frame(theme::panel_frame())
                .show(ui, |ui| ui::inspector::ui(self, ui));
        }
        egui::CentralPanel::default()
            .frame(theme::central_frame())
            .show(ui, |ui| {
                let area = ui.max_rect();
                // Fondu à l'entrée dans un onglet.
                let k = ui::fx::ease_out(((now - self.tab_since) as f32 / 0.22).min(1.0));
                if k < 1.0 {
                    ui.multiply_opacity(k);
                    ctx.request_repaint();
                }
                match self.tab {
                    Tab::Rack => {
                        view2d::ui(self, ui);
                        self.canvas_toolbar(ui, area);
                    }
                    Tab::View3d => {
                        view3d::ui(self, ui);
                        self.canvas_toolbar(ui, area);
                    }
                    Tab::Cabling => ui::cabling_tab::ui(self, ui),
                    Tab::Network => ui::network_tab::ui(self, ui),
                    Tab::Labels => ui::labels_tab::ui(self, ui),
                    Tab::Photo => ui::photo_tab::ui(self, ui),
                }
            });
        let anchor = ctx.content_rect().right_bottom() - egui::vec2(16.0, 44.0);
        ui::fx::toasts(ctx, &mut self.toasts, anchor);
    }
}
