//! Import d'une photo de baie et retranscription en appareils.
//!
//! 1. L'utilisateur cadre la zone utile (entre les montants, du haut du U le
//!    plus haut au bas du U le plus bas) et indique le nombre de U visibles.
//! 2. On découpe l'image en tranches de 1U et on mesure pour chacune :
//!    luminance, contraste, énergie de gradient horizontal (détails : ports,
//!    baies, grilles) et périodicité horizontale (rangées de ports).
//! 3. Les tranches « plates » sont vides ou obturées ; les autres sont
//!    regroupées en appareils, coupées là où un fort contour horizontal ou
//!    une rupture de signature apparaît.
//! 4. Chaque groupe reçoit un modèle probable et un indice de confiance ;
//!    l'utilisateur valide ou corrige avant d'appliquer.

use crate::catalog::{PANEL_W, U_MM};
use egui::{Rect, pos2};
use image::GrayImage;

#[derive(Clone, Debug)]
pub struct SliceStats {
    pub mean: f32,
    /// Écart-type de luminance (contraste).
    pub contrast: f32,
    pub grad_x: f32,
    pub periodic: f32,
    /// Périodicité au pas d'une baie de disque 2,5" (~31 mm).
    pub periodic_bay: f32,
    /// Contour horizontal en haut de la tranche, relatif au bruit interne.
    pub edge_top: f32,
    /// Joint sombre en haut de la tranche (0 = aucun, 1 = noir).
    pub seam_top: f32,
}

#[derive(Clone, Debug)]
pub struct Proposal {
    /// U du bas (numérotation de la baie).
    pub u: u8,
    pub h: u8,
    pub model: String,
    pub confidence: f32,
    pub note: String,
    pub accept: bool,
}

/// Paramètres de cadrage, en coordonnées normalisées de l'image (0..1).
#[derive(Clone, Copy, Debug)]
pub struct Calibration {
    pub region: Rect,
    pub units: u8,
    pub bottom_u: u8,
}

impl Default for Calibration {
    fn default() -> Self {
        Self {
            region: Rect::from_min_max(pos2(0.08, 0.04), pos2(0.92, 0.96)),
            units: 42,
            bottom_u: 1,
        }
    }
}

impl Calibration {
    /// Estime le nombre de U d'après les proportions du cadrage (façade 19").
    pub fn estimate_units(&self, img_w: u32, img_h: u32) -> u8 {
        let w = self.region.width() * img_w as f32;
        let h = self.region.height() * img_h as f32;
        let mm_per_px = PANEL_W / w.max(1.0);
        ((h * mm_per_px / U_MM).round() as i32).clamp(1, 60) as u8
    }
}

fn px(img: &GrayImage, x: u32, y: u32) -> f32 {
    img.get_pixel(x.min(img.width() - 1), y.min(img.height() - 1))
        .0[0] as f32
}

/// Mesures de chaque tranche, de haut en bas.
pub fn analyse(img: &GrayImage, cal: &Calibration) -> Vec<SliceStats> {
    let (w, h) = (img.width() as f32, img.height() as f32);
    let x0 = (cal.region.left() * w) as u32;
    let x1 = (cal.region.right() * w) as u32;
    let y0 = cal.region.top() * h;
    let slice_h = cal.region.height() * h / cal.units.max(1) as f32;
    // On évite les montants (oreilles ~ 3,5 % de chaque côté).
    let margin = ((x1 - x0) as f32 * 0.05) as u32;
    let (ax, bx) = (x0 + margin, x1.saturating_sub(margin).max(x0 + margin + 2));
    let mut out = Vec::with_capacity(cal.units as usize);
    for k in 0..cal.units {
        let top = y0 + k as f32 * slice_h;
        let ys = (top + slice_h * 0.15) as u32;
        let ye = ((top + slice_h * 0.85) as u32).max(ys + 1);
        let (mut sum, mut sum2, mut gx, mut n) = (0.0f64, 0.0f64, 0.0f64, 0u64);
        let mut profile = vec![0.0f32; (bx - ax) as usize];
        for y in ys..ye {
            for x in ax..bx {
                let v = px(img, x, y) as f64;
                sum += v;
                sum2 += v * v;
                gx += (px(img, x + 1, y) - px(img, x, y)).abs() as f64;
                profile[(x - ax) as usize] += v as f32;
                n += 1;
            }
        }
        let n = n.max(1) as f64;
        let mean = sum / n;
        let std = (sum2 / n - mean * mean).max(0.0).sqrt();
        // Périodicité : autocorrélation du profil colonne au pas d'un port RJ45 (~15 mm).
        let mm_px = (bx - ax) as f32 / (PANEL_W * 0.9);
        let periodic = autocorr_peak(
            &profile,
            (13.0 * mm_px) as usize,
            (18.0 * mm_px) as usize + 1,
        );
        let periodic_bay = autocorr_peak(
            &profile,
            (28.0 * mm_px) as usize,
            (34.0 * mm_px) as usize + 1,
        );
        // Contour horizontal à la frontière haute, comparé au même écart
        // mesuré au milieu de la tranche (bruit de texture).
        let row_diff = |y: u32| -> f32 {
            let mut e = 0.0f64;
            for x in ax..bx {
                e += (px(img, x, y + 1) - px(img, x, y.saturating_sub(2))).abs() as f64;
            }
            (e / (bx - ax).max(1) as f64) as f32
        };
        let row_mean = |y: u32| -> f32 {
            let mut e = 0.0f64;
            for x in ax..bx {
                e += px(img, x, y) as f64;
            }
            (e / (bx - ax).max(1) as f64) as f32
        };
        let yb = top as u32;
        let (edge, seam) = if k > 0 && yb >= 2 {
            let intra = row_diff((top + slice_h * 0.5) as u32).max(2.0);
            let around = (row_mean(yb.saturating_sub((slice_h * 0.3) as u32))
                + row_mean(yb + (slice_h * 0.3) as u32))
                / 2.0;
            let seam_row = row_mean(yb)
                .min(row_mean(yb + 1))
                .min(row_mean(yb.saturating_sub(1)));
            (
                row_diff(yb) / intra,
                (1.0 - seam_row / around.max(1.0)).max(0.0),
            )
        } else {
            (0.0, 0.0)
        };
        out.push(SliceStats {
            mean: mean as f32,
            contrast: std as f32,
            grad_x: (gx / n) as f32,
            periodic,
            periodic_bay,
            edge_top: edge,
            seam_top: seam,
        });
    }
    out
}

fn autocorr_peak(profile: &[f32], lag_min: usize, lag_max: usize) -> f32 {
    let n = profile.len();
    if n < lag_max * 3 || lag_min == 0 {
        return 0.0;
    }
    let mean = profile.iter().sum::<f32>() / n as f32;
    let d: Vec<f32> = profile.iter().map(|v| v - mean).collect();
    let var: f32 = d.iter().map(|v| v * v).sum::<f32>().max(1e-3);
    (lag_min..=lag_max)
        .map(|lag| d.iter().zip(&d[lag..]).map(|(a, b)| a * b).sum::<f32>() / var)
        .fold(0.0, f32::max)
}

/// Une tranche est « occupée » si elle porte du détail ou du contraste.
fn is_busy(s: &SliceStats, flat: f32) -> bool {
    s.grad_x > flat || (s.contrast > 35.0 && s.grad_x > flat * 0.6)
}

pub fn propose(stats: &[SliceStats], cal: &Calibration) -> Vec<Proposal> {
    if stats.is_empty() {
        return Vec::new();
    }
    // Seuil adaptatif : médiane des gradients, plancher absolu.
    let mut g: Vec<f32> = stats.iter().map(|s| s.grad_x).collect();
    g.sort_by(f32::total_cmp);
    let median = g[g.len() / 2];
    let low = g[g.len() / 10];
    let flat = (low * 2.5).max(median * 0.45).max(3.0);

    // Groupes de tranches occupées contiguës (index depuis le haut).
    let mut groups: Vec<(usize, usize)> = Vec::new();
    let mut k = 0;
    while k < stats.len() {
        if !is_busy(&stats[k], flat) {
            k += 1;
            continue;
        }
        let start = k;
        k += 1;
        while k < stats.len() && is_busy(&stats[k], flat) {
            let (a, b) = (&stats[k - 1], &stats[k]);
            let rupture = (a.mean - b.mean).abs() > 28.0
                || (a.grad_x / b.grad_x).max(b.grad_x / a.grad_x) > 2.2;
            if b.edge_top > 2.0 || b.seam_top > 0.25 || rupture {
                break;
            }
            k += 1;
        }
        groups.push((start, k));
    }

    let mut out = Vec::new();
    for (s, e) in groups {
        // Les blocs de plus de 4U sont découpés en appareils de 2U.
        let mut chunks = Vec::new();
        let mut t = s;
        while e - t > 4 {
            chunks.push((t, t + 2));
            t += 2;
        }
        chunks.push((t, e));
        for (a, b) in chunks {
            let h = (b - a) as u8;
            let sl = &stats[a..b];
            let mut periodic = sl.iter().map(|x| x.periodic).fold(0.0, f32::max);
            let bays = sl.iter().map(|x| x.periodic_bay).fold(0.0, f32::max);
            // Motif plus net au pas des baies qu'au pas des ports : disques.
            let disk_bays = h == 1 && bays > 0.45 && bays > periodic + 0.15;
            if disk_bays {
                periodic = 0.0;
            }
            let grad = sl.iter().map(|x| x.grad_x).sum::<f32>() / h as f32;
            let mean = sl.iter().map(|x| x.mean).sum::<f32>() / h as f32;
            let (model, conf, note) = if disk_bays {
                ("server-1u", 0.55, "Motif de baies 2,5\"".to_string())
            } else {
                guess(h, periodic, grad, mean, median)
            };
            // U du bas : la tranche la plus basse du groupe est b-1 depuis le haut.
            let u = cal.bottom_u as i32 + (cal.units as i32 - b as i32);
            if u < 1 {
                continue;
            }
            out.push(Proposal {
                u: u as u8,
                h,
                model: model.into(),
                confidence: conf,
                note,
                accept: conf >= 0.35,
            });
        }
    }
    out.sort_by_key(|p| std::cmp::Reverse(p.u));
    out
}

fn guess(h: u8, periodic: f32, grad: f32, mean: f32, median: f32) -> (&'static str, f32, String) {
    let ports = periodic > 0.35;
    let busy = grad / median.max(1.0);
    match h {
        1 if ports && busy > 1.6 => (
            "switch-48",
            0.55 + periodic.min(0.9) * 0.3,
            "Rangée dense de ports".into(),
        ),
        1 if ports && mean > 90.0 => (
            "patch-24-cat6",
            0.5 + periodic.min(0.9) * 0.3,
            "Ports réguliers, façade claire".into(),
        ),
        1 if ports => (
            "switch-24",
            0.45 + periodic.min(0.9) * 0.3,
            "Ports réguliers".into(),
        ),
        1 if busy < 0.9 => (
            "cable-mgr-1u",
            0.35,
            "Peu de détails : guide ou passe-câbles".into(),
        ),
        1 => (
            "server-1u",
            0.4,
            "Détails non périodiques (baies disque ?)".into(),
        ),
        2 if mean < 45.0 => ("ups-2u", 0.35, "Façade sombre 2U".into()),
        2 => ("server-2u", 0.5, "Bloc 2U".into()),
        3 | 4 => ("server-2u", 0.3, format!("Bloc {h}U : à préciser")),
        _ => ("server-2u", 0.25, "Bloc indéterminé".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Luma;

    /// Baie synthétique 20U : switch 1U en U16, serveur 2U en U10-11, reste vide.
    fn synthetic() -> (GrayImage, Calibration) {
        let (w, units) = (600u32, 20u8);
        let upx = (w as f32 / PANEL_W * U_MM) as u32; // ~55 px par U
        let h = upx * units as u32;
        let mut img = GrayImage::from_pixel(w, h, Luma([12]));
        let slot_top = |u: u8| (units - u) as u32 * upx;
        // Switch : façade grise + ports sombres au pas de 15 mm.
        let y = slot_top(16);
        let port_px = (15.0 * w as f32 / PANEL_W) as u32;
        for yy in y + 3..y + upx - 3 {
            for x in 30..w - 30 {
                let in_port = (x % port_px) < port_px * 4 / 5 && yy > y + 10 && yy < y + upx - 10;
                img.put_pixel(x, yy, Luma([if in_port { 20 } else { 110 }]));
            }
        }
        // Serveur 2U : baies texturées irrégulières.
        let y = slot_top(11);
        for yy in y + 3..y + 2 * upx - 3 {
            for x in 30..w - 30 {
                // Bruit pseudo-aléatoire (hachage), sans période.
                let mut hsh = x.wrapping_mul(0x9E37_79B9) ^ yy.wrapping_mul(0x85EB_CA6B);
                hsh ^= hsh >> 15;
                hsh = hsh.wrapping_mul(0x2C1B_3C6D);
                let v = ((hsh >> 24) % 90) as u8 + 60;
                img.put_pixel(x, yy, Luma([v]));
            }
        }
        let cal = Calibration {
            region: Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            units,
            bottom_u: 1,
        };
        (img, cal)
    }

    #[test]
    fn detects_devices_in_synthetic_rack() {
        let (img, cal) = synthetic();
        let stats = analyse(&img, &cal);
        let props = propose(&stats, &cal);
        assert!(
            props
                .iter()
                .any(|p| p.u == 16 && p.h == 1 && p.model.starts_with("switch")),
            "{props:#?}"
        );
        assert!(props.iter().any(|p| p.u == 10 && p.h == 2), "{props:#?}");
        assert_eq!(props.len(), 2, "{props:#?}");
    }

    #[test]
    fn estimate_units_from_aspect() {
        let cal = Calibration {
            region: Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            units: 1,
            bottom_u: 1,
        };
        // 482,6 mm de large, 42U de haut à 1 px/mm.
        assert_eq!(cal.estimate_units(483, (42.0 * U_MM) as u32), 42);
    }
}

/// Essai manuel sur une vraie photo :
/// `RACKPLAN_PHOTO=baie.jpg RACKPLAN_UNITS=42 cargo test photo_reelle -- --ignored --nocapture`
#[cfg(test)]
mod manual {
    use super::*;

    #[test]
    #[ignore]
    fn photo_reelle() {
        let path = std::env::var("RACKPLAN_PHOTO").expect("RACKPLAN_PHOTO");
        let units = std::env::var("RACKPLAN_UNITS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(42);
        let img = image::open(path).unwrap().to_luma8();
        let cal = Calibration {
            region: Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            units,
            bottom_u: 1,
        };
        for p in propose(&analyse(&img, &cal), &cal) {
            println!(
                "U{:02} {}U {:<16} {:.0}% {}",
                p.u,
                p.h,
                p.model,
                p.confidence * 100.0,
                p.note
            );
        }
    }
}
