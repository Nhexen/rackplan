//! Onglet import photo : cadrage, analyse et application des propositions.

use crate::app::App;
use crate::catalog;
use crate::photo::{self, Calibration, Proposal, SliceStats};
use egui::{
    Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, TextureHandle, Ui, pos2, vec2,
};
use image::GrayImage;

#[derive(Default)]
pub struct PhotoState {
    gray: Option<GrayImage>,
    texture: Option<TextureHandle>,
    pub name: String,
    pub cal: Calibration,
    stats: Vec<SliceStats>,
    pub proposals: Vec<Proposal>,
    clear_rack: bool,
    drag_edge: Option<u8>,
}

impl PhotoState {
    pub fn has_image(&self) -> bool {
        self.texture.is_some()
    }
    /// Texture + UV du cadrage, pour le calque de la vue 2D.
    pub fn overlay(&self) -> Option<(egui::TextureId, Rect)> {
        Some((self.texture.as_ref()?.id(), self.cal.region))
    }

    fn load(&mut self, ctx: &egui::Context, path: &std::path::Path) -> anyhow::Result<()> {
        let img = image::open(path)?;
        // On borne la taille : suffisant pour l'analyse et l'affichage.
        let img = if img.width().max(img.height()) > 2400 {
            img.resize(2400, 2400, image::imageops::FilterType::Triangle)
        } else {
            img
        };
        let rgba = img.to_rgba8();
        let ci = egui::ColorImage::from_rgba_unmultiplied(
            [rgba.width() as usize, rgba.height() as usize],
            rgba.as_raw(),
        );
        self.texture = Some(ctx.load_texture("rack-photo", ci, egui::TextureOptions::LINEAR));
        self.gray = Some(img.to_luma8());
        self.name = path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.cal = Calibration::default();
        self.stats.clear();
        self.proposals.clear();
        Ok(())
    }
}

pub fn ui(app: &mut App, ui: &mut Ui) {
    egui::Panel::right("photo_side")
        .frame(crate::ui::theme::panel_frame())
        .default_size(400.0)
        .show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| side(app, ui));
        });
    egui::CentralPanel::default()
        .frame(crate::ui::theme::panel_frame())
        .show(ui, |ui| canvas(app, ui));
}

fn side(app: &mut App, ui: &mut Ui) {
    ui.heading("Retranscrire une photo");
    ui.label(
        RichText::new(
            "1. Ouvre une photo de face de la baie.\n\
             2. Cadre la zone utile en glissant les bords jaunes : intérieur des montants, \
             du haut du U le plus haut au bas du U le plus bas.\n\
             3. Indique le nombre de U visibles, puis Analyser.\n\
             4. Corrige les modèles proposés et applique à la baie.",
        )
        .weak(),
    );
    if ui
        .button(format!(
            "{}  Ouvrir une photo…",
            crate::ui::theme::icon::FOLDER_OPEN
        ))
        .clicked()
        && let Some(path) = rfd::FileDialog::new()
            .add_filter("Images", &["jpg", "jpeg", "png"])
            .pick_file()
    {
        match app.photo.load(ui.ctx(), &path) {
            Ok(()) => app.notify(format!("Photo chargée : {}", app.photo.name)),
            Err(e) => app.notify(format!("Image illisible : {e}")),
        }
    }
    let Some(gray) = app.photo.gray.as_ref() else {
        return;
    };
    let (iw, ih) = (gray.width(), gray.height());
    ui.label(format!("{} — {}×{} px", app.photo.name, iw, ih));
    ui.separator();
    let cal = &mut app.photo.cal;
    egui::Grid::new("cal").num_columns(2).show(ui, |ui| {
        ui.label("U visibles");
        ui.horizontal(|ui| {
            ui.add(egui::DragValue::new(&mut cal.units).range(1..=60));
            if ui
                .small_button("Estimer")
                .on_hover_text("D'après les proportions du cadrage (façade 19\")")
                .clicked()
            {
                cal.units = cal.estimate_units(iw, ih);
            }
        });
        ui.end_row();
        ui.label("U du bas");
        ui.add(egui::DragValue::new(&mut cal.bottom_u).range(1..=60));
        ui.end_row();
    });
    if crate::ui::theme::primary_button(
        ui,
        format!("{}  Analyser", crate::ui::theme::icon::MAGNIFYING_GLASS),
    )
    .clicked()
    {
        let stats = photo::analyse(gray, &app.photo.cal);
        app.photo.proposals = photo::propose(&stats, &app.photo.cal);
        app.photo.stats = stats;
        app.notify(format!("{} appareils détectés", app.photo.proposals.len()));
    }
    if app.photo.proposals.is_empty() {
        return;
    }
    ui.separator();
    ui.heading("Propositions");
    let mut remove = None;
    egui::Grid::new("props")
        .striped(true)
        .num_columns(4)
        .show(ui, |ui| {
            for (i, p) in app.photo.proposals.iter_mut().enumerate() {
                ui.checkbox(&mut p.accept, "");
                ui.add(egui::DragValue::new(&mut p.u).range(1..=60).prefix("U"));
                egui::ComboBox::from_id_salt(("pm", i))
                    .width(190.0)
                    .selected_text(catalog::get(&p.model).name)
                    .show_ui(ui, |ui| {
                        for m in catalog::all() {
                            if ui
                                .selectable_label(
                                    p.model == m.key,
                                    format!("{}U · {}", m.height_u, m.name),
                                )
                                .clicked()
                            {
                                p.model = m.key.into();
                                p.h = m.height_u;
                            }
                        }
                    });
                ui.horizontal(|ui| {
                    let c = p.confidence;
                    let col = if c > 0.6 {
                        Color32::from_rgb(90, 200, 110)
                    } else if c > 0.4 {
                        Color32::from_rgb(230, 180, 60)
                    } else {
                        Color32::from_rgb(230, 100, 90)
                    };
                    ui.label(RichText::new(format!("{:.0} %", c * 100.0)).color(col))
                        .on_hover_text(&p.note);
                    if ui.small_button(crate::ui::theme::icon::X_CIRCLE).clicked() {
                        remove = Some(i);
                    }
                });
                ui.end_row();
            }
        });
    if let Some(i) = remove {
        app.photo.proposals.remove(i);
    }
    ui.checkbox(&mut app.photo.clear_rack, "Vider la baie avant d'appliquer");
    if crate::ui::theme::primary_button(
        ui,
        format!(
            "{}  Appliquer à la baie courante",
            crate::ui::theme::icon::CHECK_CIRCLE
        ),
    )
    .clicked()
    {
        app.checkpoint();
        if app.photo.clear_rack {
            let ids: Vec<_> = app
                .project
                .rack(app.rack_id)
                .map(|r| r.devices.iter().map(|d| d.id).collect())
                .unwrap_or_default();
            for id in ids {
                app.project.remove_device(id);
            }
        }
        let (mut ok, mut ko) = (0, 0);
        for p in app.photo.proposals.iter().filter(|p| p.accept) {
            match app.project.add_device(app.rack_id, &p.model, p.u) {
                Some(_) => ok += 1,
                None => ko += 1,
            }
        }
        app.v2d.show_photo = true;
        app.notify(format!(
            "{ok} appareils ajoutés{}",
            if ko > 0 {
                format!(", {ko} en conflit d'emplacement")
            } else {
                String::new()
            }
        ));
    }
}

fn canvas(app: &mut App, ui: &mut Ui) {
    let Some(tex) = app.photo.texture.clone() else {
        ui.centered_and_justified(|ui| ui.label(RichText::new("Aucune photo chargée").weak()));
        return;
    };
    let avail = ui.available_rect_before_wrap();
    let isz = tex.resolution_vec2();
    let k = (avail.width() / isz.x).min(avail.height() / isz.y);
    let img_rect = Rect::from_center_size(avail.center(), isz * k);
    let resp = ui.allocate_rect(avail, Sense::click_and_drag());
    let painter = ui.painter_at(avail);
    painter.image(
        tex.id(),
        img_rect,
        Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
        Color32::WHITE,
    );

    let cal = &mut app.photo.cal;
    let to_screen = |p: Pos2| img_rect.min + vec2(p.x * img_rect.width(), p.y * img_rect.height());
    let to_norm = |p: Pos2| {
        pos2(
            ((p.x - img_rect.left()) / img_rect.width()).clamp(0.0, 1.0),
            ((p.y - img_rect.top()) / img_rect.height()).clamp(0.0, 1.0),
        )
    };
    let r = Rect::from_min_max(to_screen(cal.region.min), to_screen(cal.region.max));

    // Saisie des bords : 0 haut, 1 bas, 2 gauche, 3 droite.
    if resp.drag_started()
        && let Some(p) = resp.interact_pointer_pos()
    {
        let d = [
            (p.y - r.top()).abs(),
            (p.y - r.bottom()).abs(),
            (p.x - r.left()).abs(),
            (p.x - r.right()).abs(),
        ];
        let (i, best) = d
            .iter()
            .enumerate()
            .min_by(|a, b| a.1.total_cmp(b.1))
            .unwrap();
        app.photo.drag_edge = (*best < 25.0).then_some(i as u8);
    }
    if let (Some(e), Some(p)) = (app.photo.drag_edge, resp.interact_pointer_pos())
        && resp.dragged()
    {
        let n = to_norm(p);
        let reg = &mut cal.region;
        match e {
            0 => reg.min.y = n.y.min(reg.max.y - 0.02),
            1 => reg.max.y = n.y.max(reg.min.y + 0.02),
            2 => reg.min.x = n.x.min(reg.max.x - 0.02),
            _ => reg.max.x = n.x.max(reg.min.x + 0.02),
        }
    }
    if resp.drag_stopped() {
        app.photo.drag_edge = None;
    }

    // Grille des U et résultat d'analyse.
    let r = Rect::from_min_max(to_screen(cal.region.min), to_screen(cal.region.max));
    let slice = r.height() / cal.units.max(1) as f32;
    for i in 0..=cal.units {
        let y = r.top() + i as f32 * slice;
        painter.line_segment(
            [pos2(r.left(), y), pos2(r.right(), y)],
            Stroke::new(0.5, Color32::from_white_alpha(70)),
        );
    }
    for i in 0..cal.units {
        let u = cal.bottom_u as i32 + cal.units as i32 - 1 - i as i32;
        if slice > 9.0 {
            painter.text(
                pos2(r.left() - 4.0, r.top() + (i as f32 + 0.5) * slice),
                Align2::RIGHT_CENTER,
                format!("{u}"),
                FontId::monospace((slice * 0.6).min(12.0)),
                Color32::from_rgb(255, 220, 0),
            );
        }
    }
    for p in &app.photo.proposals {
        let top_idx = (cal.bottom_u as i32 + cal.units as i32 - 1) - (p.u as i32 + p.h as i32 - 1);
        let pr = Rect::from_min_size(
            pos2(r.left(), r.top() + top_idx as f32 * slice),
            vec2(r.width(), p.h as f32 * slice),
        );
        let col = if p.accept {
            Color32::from_rgb(60, 200, 90)
        } else {
            Color32::from_gray(150)
        };
        painter.rect_stroke(
            pr.shrink(1.5),
            2.0,
            Stroke::new(2.0, col),
            egui::StrokeKind::Inside,
        );
        painter.text(
            pr.left_top() + vec2(6.0, 3.0),
            Align2::LEFT_TOP,
            format!("U{} · {}", p.u, catalog::get(&p.model).name),
            FontId::proportional(12.0),
            col,
        );
    }
    let handle = Color32::from_rgb(255, 220, 0);
    painter.rect_stroke(r, 0.0, Stroke::new(2.0, handle), egui::StrokeKind::Middle);
    for c in [
        r.center_top(),
        r.center_bottom(),
        r.left_center(),
        r.right_center(),
    ] {
        painter.circle_filled(c, 5.0, handle);
    }
}
