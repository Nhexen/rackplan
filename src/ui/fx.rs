//! Animations : écran d'ouverture, notifications, courbes d'accélération.

use super::theme::{self, icon};
use egui::{Align2, Color32, FontId, Pos2, Rect, Stroke, TextureHandle, pos2, vec2};

/// Décélération cubique.
pub fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// Décélération avec léger dépassement (effet « ressort »).
pub fn ease_out_back(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let c1 = 1.70158;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

/// Avancement de 0 à 1 de `t` entre `a` et `b`.
fn span(t: f32, a: f32, b: f32) -> f32 {
    ((t - a) / (b - a)).clamp(0.0, 1.0)
}

pub fn load_logo(ctx: &egui::Context) -> Option<TextureHandle> {
    let img = image::load_from_memory(include_bytes!("../../assets/icon.png"))
        .ok()?
        .to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    Some(ctx.load_texture("logo", color, egui::TextureOptions::LINEAR))
}

pub const SPLASH_LEN: f32 = 2.1;

/// Écran d'ouverture. `t` : secondes depuis le lancement. Retourne `false`
/// une fois terminé. Un clic l'abrège.
pub fn splash(ctx: &egui::Context, logo: Option<&TextureHandle>, t: f32) -> bool {
    if t >= SPLASH_LEN {
        return false;
    }
    let screen = ctx.content_rect();
    let fade = 1.0 - span(t, SPLASH_LEN - 0.45, SPLASH_LEN);
    egui::Area::new(egui::Id::unique("splash"))
        .order(egui::Order::Debug)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            ui.set_min_size(screen.size());
            let (_, painter) = ui.allocate_painter(screen.size(), egui::Sense::click());
            let a = |c: Color32, k: f32| c.gamma_multiply(k * fade);
            painter.rect_filled(screen, 0.0, a(theme::BG, 1.0));
            let c = screen.center() - vec2(0.0, 30.0);
            // Halo et ondes concentriques.
            for i in 0..3 {
                let p = span(t, 0.15 * i as f32, 1.4 + 0.15 * i as f32);
                if p > 0.0 && p < 1.0 {
                    painter.circle_stroke(
                        c,
                        70.0 + 160.0 * ease_out(p),
                        Stroke::new(2.0, a(theme::ACCENT, 0.35 * (1.0 - p))),
                    );
                }
            }
            painter.circle_filled(c, 120.0, a(theme::ACCENT, 0.05));
            // Logo : apparition en ressort.
            let lp = span(t, 0.0, 0.65);
            let s = 128.0 * (0.55 + 0.45 * ease_out_back(lp));
            if let Some(tex) = logo {
                painter.image(
                    tex.id(),
                    Rect::from_center_size(c, vec2(s, s)),
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    Color32::WHITE.gamma_multiply(ease_out(lp) * fade),
                );
            }
            // Titre et accroche, qui montent en fondu.
            let tp = ease_out(span(t, 0.3, 0.9));
            painter.text(
                c + vec2(0.0, 104.0 + 14.0 * (1.0 - tp)),
                Align2::CENTER_CENTER,
                "RackPlan",
                FontId::new(34.0, theme::semibold()),
                a(theme::TEXT, tp),
            );
            let sp = ease_out(span(t, 0.5, 1.1));
            painter.text(
                c + vec2(0.0, 142.0 + 10.0 * (1.0 - sp)),
                Align2::CENTER_CENTER,
                "Baies · câblage · réseau · étiquettes",
                FontId::proportional(14.0),
                a(theme::TEXT_2, sp),
            );
            // Barre de chargement.
            let bar = Rect::from_center_size(c + vec2(0.0, 182.0), vec2(180.0, 3.0));
            painter.rect_filled(bar, 2.0, a(theme::BUTTON, sp));
            let mut fill = bar;
            fill.set_width(bar.width() * ease_out(span(t, 0.5, 1.6)));
            painter.rect_filled(fill, 2.0, a(theme::ACCENT, sp));
            painter.text(
                screen.center_bottom() - vec2(0.0, 24.0),
                Align2::CENTER_CENTER,
                format!("v{}", env!("CARGO_PKG_VERSION")),
                FontId::proportional(11.0),
                a(theme::TEXT_3, sp),
            );
        });
    ctx.request_repaint();
    true
}

pub struct Toast {
    pub text: String,
    pub error: bool,
    /// Instant d'apparition (posé au premier affichage).
    pub t0: Option<f64>,
}

impl Toast {
    pub fn new(text: String) -> Self {
        let l = text.to_lowercase();
        let error = [
            "impossible",
            "occupé",
            "pas de place",
            "erreur",
            "échec",
            "plus de place",
        ]
        .iter()
        .any(|k| l.contains(k));
        Self {
            text,
            error,
            t0: None,
        }
    }
}

const TOAST_LIFE: f64 = 3.2;

/// Notifications empilées en bas à droite, qui glissent puis s'effacent.
pub fn toasts(ctx: &egui::Context, list: &mut Vec<Toast>, anchor: Pos2) {
    let now = ctx.input(|i| i.time);
    for t in list.iter_mut() {
        t.t0.get_or_insert(now);
    }
    list.retain(|t| now - t.t0.unwrap_or(now) < TOAST_LIFE);
    if list.len() > 4 {
        list.drain(..list.len() - 4);
    }
    let mut y = anchor.y;
    for (i, t) in list.iter().enumerate().rev() {
        let age = (now - t.t0.unwrap_or(now)) as f32;
        let enter = ease_out(age / 0.25);
        let leave = 1.0 - span(age, TOAST_LIFE as f32 - 0.4, TOAST_LIFE as f32);
        let alpha = enter * leave;
        let dx = 40.0 * (1.0 - enter);
        let (glyph, col) = if t.error {
            (icon::WARNING, theme::DANGER)
        } else {
            (icon::CHECK_CIRCLE, theme::ACCENT)
        };
        let resp = egui::Area::new(egui::Id::unique(("toast", i)))
            .order(egui::Order::Foreground)
            .pivot(Align2::RIGHT_BOTTOM)
            .fixed_pos(pos2(anchor.x + dx, y))
            .interactable(false)
            .show(ctx, |ui| {
                ui.multiply_opacity(alpha);
                theme::floating_frame().show(ui, |ui| {
                    ui.set_max_width(380.0);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(glyph).size(16.0).color(col));
                        ui.label(egui::RichText::new(&t.text).color(theme::TEXT));
                    });
                });
            });
        y -= (resp.response.rect.height() + 8.0) * enter.max(0.3);
    }
    if !list.is_empty() {
        ctx.request_repaint();
    }
}
