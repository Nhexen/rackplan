//! Thème visuel, inspiré d'UniFi Design Center (valeurs relevées sur
//! design.ui.com : fond #131416, cartes #1C1E21 arrondies à 8 px, surfaces
//! hautes #282B2F, boutons #34383D, accent #4797FF, texte secondaire #B7BCC2).

use egui::{
    Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame, Margin, Response,
    RichText, Shadow, Stroke, TextStyle, Ui, Vec2,
};
use std::sync::Arc;

pub use egui_phosphor::regular as icon;

pub const BG: Color32 = Color32::from_rgb(0x13, 0x14, 0x16);
pub const SURFACE: Color32 = Color32::from_rgb(0x1C, 0x1E, 0x21);
pub const ELEVATED: Color32 = Color32::from_rgb(0x28, 0x2B, 0x2F);
pub const BUTTON: Color32 = Color32::from_rgb(0x34, 0x38, 0x3D);
pub const BORDER: Color32 = Color32::from_rgb(0x2E, 0x32, 0x37);
pub const ACCENT: Color32 = Color32::from_rgb(0x47, 0x97, 0xFF);
pub const ACCENT_DARK: Color32 = Color32::from_rgb(0x0E, 0x69, 0xD8);
pub const TEXT: Color32 = Color32::from_rgb(0xF9, 0xFA, 0xFA);
pub const TEXT_2: Color32 = Color32::from_rgb(0xB7, 0xBC, 0xC2);
pub const TEXT_3: Color32 = Color32::from_rgb(0x73, 0x7C, 0x87);
pub const SUCCESS: Color32 = Color32::from_rgb(0x2B, 0xB6, 0x73);
pub const WARNING: Color32 = Color32::from_rgb(0xE8, 0xA3, 0x3D);
pub const DANGER: Color32 = Color32::from_rgb(0xE5, 0x48, 0x4D);

/// Famille demi-grasse (titres).
pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}

fn load_system_font(fonts: &mut FontDefinitions, name: &str, files: &[&str]) -> bool {
    let dir = std::env::var("WINDIR")
        .map(|w| format!("{w}\\Fonts"))
        .unwrap_or_else(|_| "C:\\Windows\\Fonts".into());
    for f in files {
        if let Ok(bytes) = std::fs::read(format!("{dir}\\{f}")) {
            fonts
                .font_data
                .insert(name.into(), Arc::new(FontData::from_owned(bytes)));
            return true;
        }
    }
    false
}

pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    // Segoe UI (police système Windows, chargée à l'exécution, non embarquée).
    if load_system_font(&mut fonts, "ui", &["segoeui.ttf"]) {
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "ui".into());
    }
    let semi = if load_system_font(&mut fonts, "ui-semibold", &["seguisb.ttf", "segoeuib.ttf"]) {
        "ui-semibold"
    } else {
        "ui"
    };
    let mut semi_list = vec![semi.to_owned()];
    semi_list.extend(
        fonts
            .families
            .get(&FontFamily::Proportional)
            .cloned()
            .unwrap_or_default(),
    );
    if load_system_font(&mut fonts, "mono", &["CascadiaMono.ttf", "consola.ttf"]) {
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .insert(0, "mono".into());
    }
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    semi_list.push("phosphor".into());
    fonts.families.insert(semibold(), semi_list);
    ctx.set_fonts(fonts);

    ctx.global_style_mut(|s| {
        s.text_styles = [
            (TextStyle::Heading, FontId::new(17.0, semibold())),
            (TextStyle::Body, FontId::proportional(13.5)),
            (TextStyle::Button, FontId::proportional(13.5)),
            (TextStyle::Small, FontId::proportional(11.5)),
            (TextStyle::Monospace, FontId::monospace(12.5)),
        ]
        .into();
        s.spacing.item_spacing = Vec2::new(8.0, 6.0);
        s.spacing.button_padding = Vec2::new(10.0, 5.0);
        s.spacing.interact_size.y = 28.0;
        s.spacing.window_margin = Margin::same(12);
        s.spacing.menu_margin = Margin::same(8);
        s.spacing.combo_width = 120.0;

        let v = &mut s.visuals;
        *v = egui::Visuals::dark();
        v.panel_fill = BG;
        v.window_fill = SURFACE;
        v.extreme_bg_color = BG;
        v.faint_bg_color = Color32::from_rgb(0x21, 0x23, 0x27);
        v.window_corner_radius = CornerRadius::same(10);
        v.menu_corner_radius = CornerRadius::same(8);
        v.window_stroke = Stroke::new(1.0, BORDER);
        v.window_shadow = Shadow {
            offset: [0, 6],
            blur: 24,
            spread: 0,
            color: Color32::from_black_alpha(110),
        };
        v.popup_shadow = Shadow {
            offset: [0, 4],
            blur: 16,
            spread: 0,
            color: Color32::from_black_alpha(100),
        };
        v.hyperlink_color = ACCENT;
        v.selection.bg_fill = ACCENT_DARK;
        v.selection.stroke = Stroke::new(1.0, TEXT);
        v.override_text_color = None;
        v.warn_fg_color = WARNING;
        v.error_fg_color = DANGER;

        let r6 = CornerRadius::same(6);
        let w = &mut v.widgets;
        w.noninteractive.bg_fill = SURFACE;
        w.noninteractive.weak_bg_fill = SURFACE;
        w.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
        w.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_2);
        w.noninteractive.corner_radius = r6;
        for (st, fill) in [
            (&mut w.inactive, ELEVATED),
            (&mut w.hovered, BUTTON),
            (&mut w.active, ACCENT_DARK),
            (&mut w.open, BUTTON),
        ] {
            st.bg_fill = fill;
            st.weak_bg_fill = fill;
            st.bg_stroke = Stroke::NONE;
            st.corner_radius = r6;
            st.expansion = 0.0;
        }
        w.inactive.fg_stroke = Stroke::new(1.0, TEXT);
        w.hovered.fg_stroke = Stroke::new(1.0, TEXT);
        w.active.fg_stroke = Stroke::new(1.0, TEXT);
        w.open.fg_stroke = Stroke::new(1.0, TEXT);
        w.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0x45, 0x4A, 0x51));
    });
}

/// Icône d'une catégorie d'appareils.
pub fn category_icon(c: crate::catalog::Category) -> &'static str {
    use crate::catalog::Category::*;
    match c {
        Passive => icon::SQUARES_FOUR,
        Patch => icon::PLUGS,
        Network => icon::NETWORK,
        Security => icon::SHIELD_CHECK,
        Server => icon::HARD_DRIVES,
        Storage => icon::DATABASE,
        Power => icon::LIGHTNING,
        Other => icon::CUBE,
    }
}

/// Cadre « carte » des panneaux latéraux.
pub fn panel_frame() -> Frame {
    Frame::new()
        .fill(SURFACE)
        .corner_radius(10)
        .inner_margin(Margin::same(14))
        .outer_margin(Margin::same(6))
}

/// Cadre de la zone centrale.
pub fn central_frame() -> Frame {
    Frame::new().fill(BG).inner_margin(Margin::same(6))
}

/// Carte imbriquée (sections d'un panneau).
pub fn card(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(ELEVATED.gamma_multiply(0.55))
        .corner_radius(8)
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
}

/// Barre d'outils flottante (pilule).
pub fn floating_frame() -> Frame {
    Frame::new()
        .fill(ELEVATED)
        .corner_radius(10)
        .inner_margin(Margin::symmetric(8, 6))
        .stroke(Stroke::new(1.0, BORDER))
        .shadow(Shadow {
            offset: [0, 4],
            blur: 18,
            spread: 0,
            color: Color32::from_black_alpha(120),
        })
}

/// Titre de section : petit, gris, espacé.
pub fn section(ui: &mut Ui, title: &str) {
    ui.add_space(4.0);
    ui.label(
        RichText::new(title.to_uppercase())
            .size(11.0)
            .color(TEXT_3)
            .strong(),
    );
    ui.add_space(2.0);
}

pub fn title(ui: &mut Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .family(semibold())
            .size(16.0)
            .color(TEXT),
    );
}

/// Bouton icône carré, surligné quand `selected`.
pub fn icon_button(ui: &mut Ui, glyph: &str, tip: &str, selected: bool) -> Response {
    let size = Vec2::splat(34.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    // Survol et sélection en fondu.
    let h = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.12);
    let sel = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("s"), selected, 0.18);
    let fill = lerp_color(
        lerp_color(Color32::TRANSPARENT, BUTTON, h),
        ACCENT.gamma_multiply(0.18),
        sel,
    );
    ui.painter()
        .rect_filled(rect.shrink(2.0 * (1.0 - h.max(sel))), 8.0, fill);
    let col = lerp_color(lerp_color(TEXT_2, TEXT, h), ACCENT, sel);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        glyph,
        FontId::proportional(18.0),
        col,
    );
    resp.on_hover_text(tip)
}

/// Bouton principal (accent).
pub fn primary_button(ui: &mut Ui, text: impl Into<String>) -> Response {
    ui.add(
        egui::Button::new(RichText::new(text.into()).color(Color32::WHITE).strong())
            .fill(ACCENT_DARK)
            .corner_radius(6),
    )
}

/// Pastille de filtre.
pub fn chip(ui: &mut Ui, text: &str, selected: bool) -> Response {
    let (fill, col) = if selected {
        (ACCENT.gamma_multiply(0.2), ACCENT)
    } else {
        (ELEVATED, TEXT_2)
    };
    ui.add(
        egui::Button::new(RichText::new(text).size(12.0).color(col))
            .fill(fill)
            .corner_radius(14)
            .min_size(Vec2::new(0.0, 24.0)),
    )
}

/// Interrupteur compact libellé (remplace les cases à cocher dans les barres).
pub fn toggle(ui: &mut Ui, on: &mut bool, glyph: &str, tip: &str) -> Response {
    let r = icon_button(ui, glyph, tip, *on);
    if r.clicked() {
        *on = !*on;
    }
    r
}

/// Couleur de la barre de charge (occupation, puissance).
pub fn load_color(ratio: f32) -> Color32 {
    if ratio < 0.7 {
        SUCCESS
    } else if ratio < 0.9 {
        WARNING
    } else {
        DANGER
    }
}

/// Barre de progression fine.
pub fn meter(ui: &mut Ui, ratio: f32, width: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 6.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 3.0, BUTTON);
    let mut f = rect;
    f.set_width(rect.width() * ratio.clamp(0.0, 1.0));
    ui.painter().rect_filled(f, 3.0, load_color(ratio));
}

/// Éclaircit une couleur trop sombre pour rester lisible sur fond foncé
/// (cordons noirs).
pub fn readable(c: Color32) -> Color32 {
    let l = 0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32;
    if l < 70.0 { TEXT_2 } else { c }
}

/// Interpolation linéaire entre deux couleurs (alpha compris).
pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(
        m(a.r(), b.r()),
        m(a.g(), b.g()),
        m(a.b(), b.b()),
        m(a.a(), b.a()),
    )
}
