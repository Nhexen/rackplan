//! Catalogue des modèles d'appareils.
//!
//! Chaque modèle décrit sa géométrie (hauteur en U, profondeur) et le dessin
//! de ses faces avant et arrière, en millimètres, dans le repère de la face :
//! origine en haut à gauche, x vers la droite, y vers le bas, largeur 19"
//! (482,6 mm, oreilles comprises). Le même dessin sert à la vue 2D et à la
//! vue 3D : une seule source de vérité pour l'apparence.
//!
//! Les proportions (pas des ports RJ45 en 2×12, cages SFP, baies 2,5"/3,5",
//! grilles d'aération, écran d'onduleur) reprennent celles du matériel courant
//! (switches 1U 24/48 ports, serveurs 1U/2U, onduleurs 2U, PDU horizontaux).

use egui::{Color32, Pos2, Rect, Vec2, pos2, vec2};
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

/// Hauteur d'une unité de baie (1U), en mm.
pub const U_MM: f32 = 44.45;
/// Largeur d'une façade 19", oreilles comprises, en mm.
pub const PANEL_W: f32 = 482.6;
/// Largeur d'une oreille de fixation, en mm.
pub const EAR_W: f32 = 16.3;
/// Largeur du corps d'un appareil (entre montants), en mm.
pub const BODY_W: f32 = 440.0;
/// Marque des modèles de base.
pub const GENERIC: &str = "Générique";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Face {
    Front,
    Rear,
}

impl Face {
    pub fn label(self) -> &'static str {
        match self {
            Face::Front => "Avant",
            Face::Rear => "Arrière",
        }
    }
}

/// Rôle fonctionnel d'un modèle, plus fin que la catégorie : il pilote le
/// câblage automatique, le nommage et le schéma logique.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Role {
    Router,
    Firewall,
    CoreSwitch,
    AccessSwitch,
    Patch,
    Fiber,
    Host,
    Kvm,
    Pdu,
    Ups,
    Shelf,
    Blank,
    CableManager,
    Other,
}

impl Role {
    /// Rôle déduit : préfixe de clé pour les modèles génériques, sinon
    /// catégorie et ports (un switch surtout optique est un cœur, un
    /// appareil d'énergie de 2U et plus est un onduleur).
    pub fn infer(key: &str, cat: Category, height_u: u8, ports: &[PortDef]) -> Role {
        let prefixes: [(&str, Role); 11] = [
            ("switch-core", Role::CoreSwitch),
            ("switch", Role::AccessSwitch),
            ("router", Role::Router),
            ("fiber", Role::Fiber),
            ("pdu", Role::Pdu),
            ("ups", Role::Ups),
            ("kvm", Role::Kvm),
            ("shelf", Role::Shelf),
            ("blank", Role::Blank),
            ("cable-", Role::CableManager),
            ("patch", Role::Patch),
        ];
        if let Some((_, r)) = prefixes.iter().find(|(p, _)| key.starts_with(p)) {
            return *r;
        }
        let count = |f: &dyn Fn(PortKind) -> bool| ports.iter().filter(|p| f(p.kind)).count();
        match cat {
            Category::Network => {
                let optical = count(&|k| matches!(k, PortKind::Sfp | PortKind::Qsfp));
                if optical > count(&|k| k == PortKind::Rj45) {
                    Role::CoreSwitch
                } else {
                    Role::AccessSwitch
                }
            }
            Category::Security => Role::Firewall,
            Category::Power if height_u >= 2 => Role::Ups,
            Category::Power => Role::Pdu,
            Category::Patch if count(&|k| k == PortKind::FiberLc) > 0 => Role::Fiber,
            Category::Patch => Role::Patch,
            Category::Passive if ports.is_empty() => Role::Blank,
            Category::Server | Category::Storage => Role::Host,
            _ => Role::Other,
        }
    }

    pub fn is_switch(self) -> bool {
        matches!(self, Role::CoreSwitch | Role::AccessSwitch)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Category {
    Passive,
    Patch,
    Network,
    Security,
    Server,
    Storage,
    Power,
    Other,
}

impl Category {
    pub const ALL: [Category; 8] = [
        Category::Network,
        Category::Security,
        Category::Patch,
        Category::Server,
        Category::Storage,
        Category::Power,
        Category::Passive,
        Category::Other,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Category::Passive => "Passif",
            Category::Patch => "Brassage",
            Category::Network => "Réseau",
            Category::Security => "Sécurité",
            Category::Server => "Serveurs",
            Category::Storage => "Stockage",
            Category::Power => "Énergie",
            Category::Other => "Divers",
        }
    }
    /// Préfixe de rôle utilisé par la convention de nommage.
    pub fn role_prefix(self) -> &'static str {
        match self {
            Category::Passive => "PAS",
            Category::Patch => "PP",
            Category::Network => "SW",
            Category::Security => "FW",
            Category::Server => "SRV",
            Category::Storage => "NAS",
            Category::Power => "PWR",
            Category::Other => "DIV",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PortKind {
    Rj45,
    Sfp,
    Qsfp,
    FiberLc,
    Console,
    Mgmt,
    PowerIn,
    PowerOut,
}

impl PortKind {
    pub fn label(self) -> &'static str {
        match self {
            PortKind::Rj45 => "RJ45",
            PortKind::Sfp => "SFP+",
            PortKind::Qsfp => "QSFP28",
            PortKind::FiberLc => "LC duplex",
            PortKind::Console => "Console",
            PortKind::Mgmt => "Mgmt",
            PortKind::PowerIn => "C14",
            PortKind::PowerOut => "C13",
        }
    }
    pub fn is_power(self) -> bool {
        matches!(self, PortKind::PowerIn | PortKind::PowerOut)
    }
    /// Familles de connecteurs compatibles entre elles.
    pub fn family(self) -> u8 {
        match self {
            PortKind::Rj45 | PortKind::Mgmt | PortKind::Console => 0,
            PortKind::Sfp | PortKind::Qsfp | PortKind::FiberLc => 1,
            PortKind::PowerIn | PortKind::PowerOut => 2,
        }
    }
    pub fn compatible(self, other: PortKind) -> bool {
        if self.is_power() || other.is_power() {
            // Une alimentation se branche sur une prise, jamais prise-prise.
            return matches!(
                (self, other),
                (PortKind::PowerIn, PortKind::PowerOut) | (PortKind::PowerOut, PortKind::PowerIn)
            );
        }
        self.family() == other.family()
    }
    /// Port qui porte des VLAN (switching).
    pub fn is_data(self) -> bool {
        matches!(
            self,
            PortKind::Rj45 | PortKind::Sfp | PortKind::Qsfp | PortKind::Mgmt
        )
    }
}

/// Élément graphique d'une face (coordonnées en mm, repère de la face).
#[derive(Clone, Debug)]
pub enum Elem {
    /// Rectangle plein, avec contour optionnel.
    Rect {
        r: Rect,
        fill: Color32,
        stroke: Option<Color32>,
    },
    /// Grille d'aération (trous ronds).
    Vents { r: Rect, pitch: f32 },
    /// Baie de disque (tiroir avec poignée et LED).
    Bay { r: Rect },
    /// LED de statut.
    Led { c: Pos2, color: Color32 },
    /// Écran (LCD).
    Screen { r: Rect },
    /// Texte gravé ou sérigraphié.
    Text { pos: Pos2, text: String, size: f32 },
    /// Brosse de passage de câbles.
    Brush { r: Rect },
}

#[derive(Clone, Debug)]
pub struct PortDef {
    pub name: String,
    pub kind: PortKind,
    pub face: Face,
    /// Emplacement du port sur sa face (mm).
    pub rect: Rect,
}

#[derive(Clone, Debug)]
pub struct DeviceModel {
    pub key: &'static str,
    pub role: Role,
    /// Marque (« Générique » pour les modèles de base).
    pub brand: &'static str,
    pub name: &'static str,
    pub vendor_hint: &'static str,
    pub category: Category,
    pub height_u: u8,
    pub depth_mm: f32,
    pub body: Color32,
    pub panel: Color32,
    pub front: Vec<Elem>,
    pub rear: Vec<Elem>,
    pub ports: Vec<PortDef>,
    /// Consommation typique (W), pour le bilan électrique.
    pub power_w: f32,
    /// Remarques de la fiche (variante retenue, incertitudes).
    pub notes: &'static str,
}

impl DeviceModel {
    pub fn face_height(&self) -> f32 {
        self.height_u as f32 * U_MM
    }
    pub fn elems(&self, face: Face) -> &[Elem] {
        match face {
            Face::Front => &self.front,
            Face::Rear => &self.rear,
        }
    }
    pub fn ports_on(&self, face: Face) -> impl Iterator<Item = (usize, &PortDef)> {
        self.ports
            .iter()
            .enumerate()
            .filter(move |(_, p)| p.face == face)
    }
}

// ---------------------------------------------------------------------------
// Palette
// ---------------------------------------------------------------------------

const BLACK_PANEL: Color32 = Color32::from_rgb(38, 40, 44);
const DARK_GREY: Color32 = Color32::from_rgb(62, 65, 70);
const MID_GREY: Color32 = Color32::from_rgb(120, 124, 130);
const LIGHT_GREY: Color32 = Color32::from_rgb(196, 199, 204);
const SILVER: Color32 = Color32::from_rgb(170, 174, 180);
const PORT_HOLE: Color32 = Color32::from_rgb(14, 14, 16);
const LED_GREEN: Color32 = Color32::from_rgb(70, 220, 90);
const LED_AMBER: Color32 = Color32::from_rgb(250, 170, 40);
const LED_BLUE: Color32 = Color32::from_rgb(60, 150, 255);

// ---------------------------------------------------------------------------
// Constructeur de faces
// ---------------------------------------------------------------------------

pub(crate) struct Builder {
    pub(crate) height_u: u8,
    pub(crate) front: Vec<Elem>,
    pub(crate) rear: Vec<Elem>,
    pub(crate) ports: Vec<PortDef>,
}

impl Builder {
    pub(crate) fn new(height_u: u8) -> Self {
        Self {
            height_u,
            front: Vec::new(),
            rear: Vec::new(),
            ports: Vec::new(),
        }
    }
    pub(crate) fn h(&self) -> f32 {
        self.height_u as f32 * U_MM
    }
    fn elems(&mut self, face: Face) -> &mut Vec<Elem> {
        match face {
            Face::Front => &mut self.front,
            Face::Rear => &mut self.rear,
        }
    }
    pub(crate) fn push(&mut self, face: Face, e: Elem) {
        self.elems(face).push(e);
    }
    pub(crate) fn rect(&mut self, face: Face, r: Rect, fill: Color32) {
        self.push(
            face,
            Elem::Rect {
                r,
                fill,
                stroke: None,
            },
        );
    }
    pub(crate) fn text(&mut self, face: Face, x: f32, y: f32, s: &str, size: f32) {
        self.push(
            face,
            Elem::Text {
                pos: pos2(x, y),
                text: s.to_owned(),
                size,
            },
        );
    }
    pub(crate) fn led(&mut self, face: Face, x: f32, y: f32, color: Color32) {
        self.push(
            face,
            Elem::Led {
                c: pos2(x, y),
                color,
            },
        );
    }

    /// Ajoute un port unique et son dessin.
    pub(crate) fn port(&mut self, face: Face, name: String, kind: PortKind, r: Rect) {
        let fill = match kind {
            PortKind::Sfp | PortKind::Qsfp => Color32::from_rgb(28, 28, 30),
            PortKind::FiberLc => Color32::from_rgb(40, 120, 190),
            PortKind::PowerIn | PortKind::PowerOut => Color32::from_rgb(20, 20, 22),
            PortKind::Console => Color32::from_rgb(70, 110, 170),
            PortKind::Mgmt => Color32::from_rgb(30, 30, 34),
            PortKind::Rj45 => PORT_HOLE,
        };
        let stroke = match kind {
            PortKind::Sfp | PortKind::Qsfp => Some(SILVER),
            PortKind::Mgmt => Some(LED_BLUE),
            _ => Some(MID_GREY),
        };
        self.push(face, Elem::Rect { r, fill, stroke });
        self.ports.push(PortDef {
            name,
            kind,
            face,
            rect: r,
        });
    }

    /// Grille de ports numérotés « impairs en haut, pairs en bas » quand
    /// `rows == 2` (convention des switches), sinon ligne par ligne.
    #[allow(clippy::too_many_arguments)]
    fn port_grid(
        &mut self,
        face: Face,
        kind: PortKind,
        origin: Pos2,
        cols: usize,
        rows: usize,
        pitch: Vec2,
        size: Vec2,
        group_gap_every: usize,
        group_gap: f32,
        first: usize,
        name_fmt: &dyn Fn(usize) -> String,
    ) {
        self.port_grid_n(
            face,
            kind,
            origin,
            cols,
            rows,
            pitch,
            size,
            group_gap_every,
            group_gap,
            first,
            rows == 2,
            name_fmt,
        );
    }

    /// Grille de ports ; `odd_top` : numérotation en colonnes (1 en haut, 2 en bas).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn port_grid_n(
        &mut self,
        face: Face,
        kind: PortKind,
        origin: Pos2,
        cols: usize,
        rows: usize,
        pitch: Vec2,
        size: Vec2,
        group_gap_every: usize,
        group_gap: f32,
        first: usize,
        odd_top: bool,
        name_fmt: &dyn Fn(usize) -> String,
    ) {
        for c in 0..cols {
            let gx = c
                .checked_div(group_gap_every)
                .map_or(0.0, |g| g as f32 * group_gap);
            for r in 0..rows {
                let n = if odd_top {
                    first + c * rows + r
                } else {
                    first + r * cols + c
                };
                let min = origin + vec2(c as f32 * pitch.x + gx, r as f32 * pitch.y);
                self.port(face, name_fmt(n), kind, Rect::from_min_size(min, size));
            }
        }
    }

    pub(crate) fn ears(&mut self, face: Face, color: Color32) {
        let h = self.h();
        for x in [0.0, PANEL_W - EAR_W] {
            self.rect(
                face,
                Rect::from_min_size(pos2(x, 0.0), vec2(EAR_W, h)),
                color,
            );
            // Trous de vis (cage nut), un par U.
            for u in 0..self.height_u {
                let cy = u as f32 * U_MM + U_MM / 2.0;
                self.push(
                    face,
                    Elem::Rect {
                        r: Rect::from_center_size(pos2(x + EAR_W / 2.0, cy), vec2(6.0, 9.0)),
                        fill: Color32::from_rgb(20, 20, 20),
                        stroke: None,
                    },
                );
            }
        }
    }

    pub(crate) fn vents(&mut self, face: Face, r: Rect) {
        self.push(face, Elem::Vents { r, pitch: 6.0 });
    }

    pub(crate) fn psu(&mut self, face: Face, x: f32, y: f32, idx: usize) -> Rect {
        let r = Rect::from_min_size(pos2(x, y), vec2(54.0, 38.0));
        self.rect(face, r, DARK_GREY);
        self.vents(
            face,
            Rect::from_min_size(pos2(x + 4.0, y + 4.0), vec2(28.0, 30.0)),
        );
        self.port(
            face,
            format!("PSU{idx}"),
            PortKind::PowerIn,
            Rect::from_min_size(pos2(x + 35.0, y + 9.0), vec2(15.0, 20.0)),
        );
        self.led(face, x + 42.0, y + 34.0, LED_GREEN);
        r
    }

    #[allow(clippy::too_many_arguments)]
    fn finish(
        self,
        key: &'static str,
        name: &'static str,
        vendor_hint: &'static str,
        category: Category,
        depth_mm: f32,
        body: Color32,
        panel: Color32,
        power_w: f32,
    ) -> DeviceModel {
        let role = Role::infer(key, category, self.height_u, &self.ports);
        DeviceModel {
            key,
            role,
            brand: GENERIC,
            name,
            vendor_hint,
            category,
            height_u: self.height_u,
            depth_mm,
            body,
            panel,
            front: self.front,
            rear: self.rear,
            ports: self.ports,
            power_w,
            notes: "",
        }
    }
}

fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}

// ---------------------------------------------------------------------------
// Modèles
// ---------------------------------------------------------------------------

fn blank(u: u8) -> DeviceModel {
    let mut b = Builder::new(u);
    b.ears(Face::Front, BLACK_PANEL);
    let (key, name) = if u == 1 {
        ("blank-1u", "Obturateur 1U")
    } else {
        ("blank-2u", "Obturateur 2U")
    };
    b.finish(
        key,
        name,
        "Tôle pleine",
        Category::Passive,
        20.0,
        BLACK_PANEL,
        BLACK_PANEL,
        0.0,
    )
}

fn cable_manager() -> DeviceModel {
    let mut b = Builder::new(1);
    b.ears(Face::Front, BLACK_PANEL);
    b.push(
        Face::Front,
        Elem::Brush {
            r: r(40.0, 12.0, 402.6, 20.0),
        },
    );
    b.finish(
        "cable-mgr-1u",
        "Passe-câbles à brosse 1U",
        "Guide horizontal",
        Category::Passive,
        80.0,
        BLACK_PANEL,
        BLACK_PANEL,
        0.0,
    )
}

fn ring_manager() -> DeviceModel {
    let mut b = Builder::new(1);
    b.ears(Face::Front, BLACK_PANEL);
    for i in 0..5 {
        let x = 40.0 + i as f32 * 98.0;
        b.rect(Face::Front, r(x, 6.0, 12.0, 32.4), DARK_GREY);
        b.rect(Face::Front, r(x - 6.0, 6.0, 24.0, 5.0), DARK_GREY);
    }
    b.finish(
        "cable-ring-1u",
        "Guide-câbles à anneaux 1U",
        "Anneaux en D",
        Category::Passive,
        90.0,
        BLACK_PANEL,
        BLACK_PANEL,
        0.0,
    )
}

fn shelf() -> DeviceModel {
    let mut b = Builder::new(1);
    b.ears(Face::Front, MID_GREY);
    b.vents(Face::Front, r(60.0, 14.0, 362.6, 16.0));
    b.finish(
        "shelf-1u",
        "Tablette fixe 1U",
        "Plateau ventilé",
        Category::Passive,
        550.0,
        MID_GREY,
        MID_GREY,
        0.0,
    )
}

fn patch_panel_24() -> DeviceModel {
    let mut b = Builder::new(1);
    b.ears(Face::Front, BLACK_PANEL);
    // 4 modules de 6 ports, numérotation séquentielle sur une rangée.
    for m in 0..4 {
        let x0 = 46.0 + m as f32 * 100.0;
        b.rect(
            Face::Front,
            r(x0 - 3.0, 8.0, 96.0, 28.0),
            Color32::from_rgb(52, 54, 58),
        );
        for i in 0..6 {
            let n = m * 6 + i + 1;
            b.port(
                Face::Front,
                format!("{n}"),
                PortKind::Rj45,
                r(x0 + i as f32 * 15.2, 18.0, 12.0, 11.0),
            );
            b.text(
                Face::Front,
                x0 + i as f32 * 15.2 + 6.0,
                13.0,
                &format!("{n}"),
                4.0,
            );
        }
    }
    // Arrière : borniers IDC (pas de ports de brassage).
    for m in 0..4 {
        b.rect(
            Face::Rear,
            r(46.0 + m as f32 * 100.0, 12.0, 90.0, 20.0),
            Color32::from_rgb(230, 230, 230),
        );
    }
    b.finish(
        "patch-24-cat6",
        "Panneau de brassage 24 × RJ45 Cat6",
        "Cat6 UTP, connecteurs IDC",
        Category::Patch,
        120.0,
        BLACK_PANEL,
        BLACK_PANEL,
        0.0,
    )
}

fn patch_panel_48() -> DeviceModel {
    let mut b = Builder::new(2);
    b.ears(Face::Front, BLACK_PANEL);
    for row in 0..2 {
        for m in 0..4 {
            let x0 = 46.0 + m as f32 * 100.0;
            let y0 = 8.0 + row as f32 * U_MM;
            b.rect(
                Face::Front,
                r(x0 - 3.0, y0, 96.0, 28.0),
                Color32::from_rgb(52, 54, 58),
            );
            for i in 0..6 {
                let n = row * 24 + m * 6 + i + 1;
                b.port(
                    Face::Front,
                    format!("{n}"),
                    PortKind::Rj45,
                    r(x0 + i as f32 * 15.2, y0 + 10.0, 12.0, 11.0),
                );
                b.text(
                    Face::Front,
                    x0 + i as f32 * 15.2 + 6.0,
                    y0 + 5.0,
                    &format!("{n}"),
                    4.0,
                );
            }
        }
    }
    b.finish(
        "patch-48-cat6",
        "Panneau de brassage 48 × RJ45 Cat6 2U",
        "Cat6 UTP",
        Category::Patch,
        120.0,
        BLACK_PANEL,
        BLACK_PANEL,
        0.0,
    )
}

fn fiber_panel() -> DeviceModel {
    let mut b = Builder::new(1);
    b.ears(Face::Front, LIGHT_GREY);
    b.rect(Face::Front, r(30.0, 4.0, 422.6, 36.4), LIGHT_GREY);
    for i in 0..12 {
        let x = 60.0 + i as f32 * 30.0;
        b.port(
            Face::Front,
            format!("F{}", i + 1),
            PortKind::FiberLc,
            r(x, 16.0, 13.0, 12.0),
        );
        b.text(Face::Front, x + 6.5, 11.0, &format!("{}", i + 1), 4.0);
    }
    b.finish(
        "fiber-12lc-1u",
        "Tiroir optique 12 × LC duplex",
        "OM4 / OS2",
        Category::Patch,
        250.0,
        LIGHT_GREY,
        LIGHT_GREY,
        0.0,
    )
}

/// Switch d'accès 1U : `n` ports RJ45 en 2 rangées, 4 cages SFP+.
fn access_switch(n: usize, poe: bool) -> DeviceModel {
    let mut b = Builder::new(1);
    let panel = Color32::from_rgb(45, 48, 54);
    b.ears(Face::Front, panel);
    // Bloc LED / logo à gauche.
    b.led(Face::Front, 26.0, 12.0, LED_GREEN);
    b.led(Face::Front, 26.0, 20.0, LED_GREEN);
    b.led(
        Face::Front,
        26.0,
        28.0,
        if poe { LED_AMBER } else { LED_GREEN },
    );
    b.text(Face::Front, 26.0, 37.0, "SYS", 3.5);
    let cols = n / 2;
    let pitch = if n == 48 { 14.4 } else { 15.0 };
    let gap = if n == 48 { 3.0 } else { 6.0 };
    let x0 = 40.0;
    b.port_grid(
        Face::Front,
        PortKind::Rj45,
        pos2(x0, 6.5),
        cols,
        2,
        vec2(pitch, 16.0),
        vec2(12.0, 13.0),
        6,
        gap,
        1,
        &|i| format!("Gi1/0/{i}"),
    );
    let groups = cols.div_ceil(6) as f32;
    let end = x0 + cols as f32 * pitch + (groups - 1.0) * gap;
    // 4 SFP+ en 2×2.
    let sx = end + 10.0;
    b.port_grid(
        Face::Front,
        PortKind::Sfp,
        pos2(sx, 8.0),
        2,
        2,
        vec2(17.0, 15.0),
        vec2(14.5, 11.0),
        0,
        0.0,
        1,
        &|i| format!("Te1/1/{i}"),
    );
    // Console + Mgmt.
    let cx = sx + 40.0;
    b.port(
        Face::Front,
        "Console".into(),
        PortKind::Console,
        r(cx, 8.0, 12.0, 11.0),
    );
    b.port(
        Face::Front,
        "Mgmt0".into(),
        PortKind::Mgmt,
        r(cx, 24.0, 12.0, 11.0),
    );
    // Arrière : 2 alimentations, ventilateurs.
    b.vents(Face::Rear, r(30.0, 8.0, 120.0, 28.0));
    b.vents(Face::Rear, r(170.0, 8.0, 120.0, 28.0));
    b.psu(Face::Rear, 330.0, 3.2, 1);
    b.psu(Face::Rear, 395.0, 3.2, 2);
    let (key, name) = match (n, poe) {
        (24, true) => ("switch-24-poe", "Switch d'accès 24 × 1G PoE+ / 4 × SFP+"),
        (24, false) => ("switch-24", "Switch d'accès 24 × 1G / 4 × SFP+"),
        (48, true) => ("switch-48-poe", "Switch d'accès 48 × 1G PoE+ / 4 × SFP+"),
        _ => ("switch-48", "Switch d'accès 48 × 1G / 4 × SFP+"),
    };
    b.finish(
        key,
        name,
        "Format Catalyst / Aruba / UniFi",
        Category::Network,
        if poe { 445.0 } else { 300.0 },
        panel,
        panel,
        if poe { 480.0 } else { 60.0 },
    )
}

fn core_switch() -> DeviceModel {
    let mut b = Builder::new(1);
    let panel = Color32::from_rgb(40, 42, 46);
    b.ears(Face::Front, panel);
    b.led(Face::Front, 26.0, 14.0, LED_GREEN);
    b.led(Face::Front, 26.0, 24.0, LED_BLUE);
    b.port_grid(
        Face::Front,
        PortKind::Sfp,
        pos2(40.0, 7.0),
        12,
        2,
        vec2(17.5, 16.0),
        vec2(14.5, 11.5),
        4,
        5.0,
        1,
        &|i| format!("Te1/0/{i}"),
    );
    b.port_grid(
        Face::Front,
        PortKind::Qsfp,
        pos2(270.0, 7.0),
        2,
        2,
        vec2(24.0, 16.0),
        vec2(21.0, 11.5),
        0,
        0.0,
        1,
        &|i| format!("Hu1/1/{i}"),
    );
    b.port(
        Face::Front,
        "Mgmt0".into(),
        PortKind::Mgmt,
        r(330.0, 9.0, 12.0, 11.0),
    );
    b.port(
        Face::Front,
        "Console".into(),
        PortKind::Console,
        r(330.0, 25.0, 12.0, 11.0),
    );
    b.vents(Face::Front, r(360.0, 8.0, 90.0, 28.0));
    b.vents(Face::Rear, r(30.0, 6.0, 260.0, 32.0));
    b.psu(Face::Rear, 330.0, 3.2, 1);
    b.psu(Face::Rear, 395.0, 3.2, 2);
    b.finish(
        "switch-core-24sfp",
        "Switch cœur 24 × SFP+ / 4 × QSFP28",
        "Agrégation 10/100G",
        Category::Network,
        470.0,
        panel,
        panel,
        250.0,
    )
}

fn firewall() -> DeviceModel {
    let mut b = Builder::new(1);
    let panel = Color32::from_rgb(150, 30, 36);
    b.ears(Face::Front, panel);
    b.rect(
        Face::Front,
        r(EAR_W, 0.0, PANEL_W - 2.0 * EAR_W, U_MM),
        panel,
    );
    b.text(Face::Front, 60.0, 22.0, "FIREWALL", 7.0);
    b.led(Face::Front, 110.0, 14.0, LED_GREEN);
    b.led(Face::Front, 110.0, 26.0, LED_AMBER);
    b.port_grid(
        Face::Front,
        PortKind::Rj45,
        pos2(130.0, 6.5),
        4,
        2,
        vec2(15.0, 16.0),
        vec2(12.0, 13.0),
        0,
        0.0,
        1,
        &|i| format!("port{i}"),
    );
    b.port_grid(
        Face::Front,
        PortKind::Sfp,
        pos2(200.0, 8.0),
        2,
        2,
        vec2(17.0, 15.0),
        vec2(14.5, 11.0),
        0,
        0.0,
        1,
        &|i| format!("x{i}"),
    );
    b.port(
        Face::Front,
        "MGMT".into(),
        PortKind::Mgmt,
        r(250.0, 8.0, 12.0, 11.0),
    );
    b.port(
        Face::Front,
        "Console".into(),
        PortKind::Console,
        r(250.0, 24.0, 12.0, 11.0),
    );
    b.vents(Face::Front, r(290.0, 8.0, 150.0, 28.0));
    b.vents(Face::Rear, r(30.0, 6.0, 200.0, 32.0));
    b.psu(Face::Rear, 330.0, 3.2, 1);
    b.psu(Face::Rear, 395.0, 3.2, 2);
    b.finish(
        "firewall-1u",
        "Pare-feu 1U 8 × 1G / 4 × SFP+",
        "Format FortiGate / Palo Alto / OPNsense",
        Category::Security,
        420.0,
        DARK_GREY,
        panel,
        110.0,
    )
}

fn router() -> DeviceModel {
    let mut b = Builder::new(1);
    let panel = Color32::from_rgb(30, 70, 120);
    b.ears(Face::Front, panel);
    b.rect(
        Face::Front,
        r(EAR_W, 0.0, PANEL_W - 2.0 * EAR_W, U_MM),
        panel,
    );
    b.text(Face::Front, 60.0, 22.0, "ROUTER", 7.0);
    b.led(Face::Front, 100.0, 18.0, LED_GREEN);
    b.vents(Face::Front, r(120.0, 8.0, 320.0, 28.0));
    b.port_grid(
        Face::Rear,
        PortKind::Rj45,
        pos2(40.0, 15.0),
        4,
        1,
        vec2(16.0, 16.0),
        vec2(12.0, 13.0),
        0,
        0.0,
        0,
        &|i| format!("Gi0/0/{i}"),
    );
    b.port_grid(
        Face::Rear,
        PortKind::Sfp,
        pos2(120.0, 16.0),
        2,
        1,
        vec2(17.0, 15.0),
        vec2(14.5, 11.0),
        0,
        0.0,
        0,
        &|i| format!("Te0/1/{i}"),
    );
    b.port(
        Face::Rear,
        "Console".into(),
        PortKind::Console,
        r(170.0, 16.0, 12.0, 11.0),
    );
    b.psu(Face::Rear, 330.0, 3.2, 1);
    b.psu(Face::Rear, 395.0, 3.2, 2);
    b.finish(
        "router-1u",
        "Routeur WAN 1U 4 × 1G / 2 × SFP+",
        "Format ISR / MikroTik CCR",
        Category::Network,
        440.0,
        DARK_GREY,
        panel,
        90.0,
    )
}

fn server(u: u8) -> DeviceModel {
    let mut b = Builder::new(u);
    let panel = Color32::from_rgb(55, 58, 64);
    b.ears(Face::Front, panel);
    let h = b.h();
    if u == 1 {
        // 10 baies 2,5" verticales.
        for i in 0..10 {
            b.push(
                Face::Front,
                Elem::Bay {
                    r: r(60.0 + i as f32 * 31.0, 4.0, 29.0, 36.4),
                },
            );
        }
        b.vents(Face::Front, r(375.0, 6.0, 60.0, 32.0));
    } else {
        // 12 baies 3,5" en 4 × 3.
        for row in 0..3 {
            for col in 0..4 {
                b.push(
                    Face::Front,
                    Elem::Bay {
                        r: r(
                            40.0 + col as f32 * 101.0,
                            3.0 + row as f32 * 28.5,
                            99.0,
                            27.0,
                        ),
                    },
                );
            }
        }
    }
    b.led(Face::Front, 26.0, 10.0, LED_BLUE);
    b.led(Face::Front, 26.0, 18.0, LED_GREEN);
    // Arrière : PCIe, réseau, iDRAC/iLO, alimentations.
    let py = h - 40.0;
    if h > 60.0 {
        b.vents(Face::Rear, r(20.0, 4.0, 160.0, h - 48.0));
    }
    b.port_grid(
        Face::Rear,
        PortKind::Rj45,
        pos2(30.0, py + 14.0),
        4,
        1,
        vec2(15.0, 16.0),
        vec2(12.0, 13.0),
        0,
        0.0,
        1,
        &|i| format!("eth{i}"),
    );
    b.port_grid(
        Face::Rear,
        PortKind::Sfp,
        pos2(100.0, py + 15.0),
        2,
        1,
        vec2(17.0, 15.0),
        vec2(14.5, 11.0),
        0,
        0.0,
        1,
        &|i| format!("sfp{i}"),
    );
    b.port(
        Face::Rear,
        "iDRAC".into(),
        PortKind::Mgmt,
        r(145.0, py + 15.0, 12.0, 13.0),
    );
    b.rect(Face::Rear, r(180.0, 4.0, 140.0, h - 8.0), DARK_GREY);
    b.vents(Face::Rear, r(185.0, 8.0, 130.0, h - 16.0));
    b.psu(Face::Rear, 330.0, h - 41.0, 1);
    b.psu(Face::Rear, 395.0, h - 41.0, 2);
    let (key, name) = if u == 1 {
        ("server-1u", "Serveur 1U 10 × 2,5\"")
    } else {
        ("server-2u", "Serveur 2U 12 × 3,5\"")
    };
    b.finish(
        key,
        name,
        "Format PowerEdge / ProLiant",
        Category::Server,
        if u == 1 { 750.0 } else { 720.0 },
        Color32::from_rgb(90, 93, 98),
        panel,
        if u == 1 { 350.0 } else { 550.0 },
    )
}

fn nas() -> DeviceModel {
    let mut b = Builder::new(2);
    let panel = Color32::from_rgb(30, 32, 36);
    b.ears(Face::Front, panel);
    for col in 0..4 {
        for row in 0..3 {
            b.push(
                Face::Front,
                Elem::Bay {
                    r: r(
                        50.0 + col as f32 * 95.0,
                        3.0 + row as f32 * 28.5,
                        92.0,
                        27.0,
                    ),
                },
            );
        }
    }
    b.led(Face::Front, 445.0, 20.0, LED_GREEN);
    b.port_grid(
        Face::Rear,
        PortKind::Rj45,
        pos2(40.0, 60.0),
        4,
        1,
        vec2(15.0, 16.0),
        vec2(12.0, 13.0),
        0,
        0.0,
        1,
        &|i| format!("LAN{i}"),
    );
    b.port_grid(
        Face::Rear,
        PortKind::Sfp,
        pos2(110.0, 61.0),
        2,
        1,
        vec2(17.0, 15.0),
        vec2(14.5, 11.0),
        0,
        0.0,
        1,
        &|i| format!("10G-{i}"),
    );
    b.vents(Face::Rear, r(30.0, 6.0, 280.0, 44.0));
    b.psu(Face::Rear, 330.0, 48.0, 1);
    b.psu(Face::Rear, 395.0, 48.0, 2);
    b.finish(
        "nas-2u",
        "NAS 2U 12 baies",
        "Format Synology RS / QNAP",
        Category::Storage,
        600.0,
        DARK_GREY,
        panel,
        180.0,
    )
}

fn ups() -> DeviceModel {
    let mut b = Builder::new(2);
    let panel = Color32::from_rgb(28, 30, 32);
    b.ears(Face::Front, panel);
    b.vents(Face::Front, r(30.0, 6.0, 250.0, 76.9));
    b.push(
        Face::Front,
        Elem::Screen {
            r: r(300.0, 18.0, 70.0, 34.0),
        },
    );
    for i in 0..3 {
        b.rect(
            Face::Front,
            r(385.0 + i as f32 * 20.0, 30.0, 14.0, 10.0),
            MID_GREY,
        );
    }
    b.led(Face::Front, 392.0, 55.0, LED_GREEN);
    b.led(Face::Front, 412.0, 55.0, LED_AMBER);
    // Arrière : 8 prises C13 en 2 groupes, entrée C20 (modélisée PowerIn).
    for g in 0..2 {
        for i in 0..4 {
            let n = g * 4 + i + 1;
            let x = 40.0 + g as f32 * 120.0 + i as f32 * 26.0;
            b.port(
                Face::Rear,
                format!("Out{n}"),
                PortKind::PowerOut,
                r(x, 30.0, 18.0, 24.0),
            );
        }
    }
    b.port(
        Face::Rear,
        "In".into(),
        PortKind::PowerIn,
        r(330.0, 28.0, 24.0, 28.0),
    );
    b.port(
        Face::Rear,
        "NMC".into(),
        PortKind::Mgmt,
        r(380.0, 35.0, 12.0, 13.0),
    );
    b.finish(
        "ups-2u",
        "Onduleur 2U 3 kVA",
        "Format Smart-UPS / Eaton 5PX",
        Category::Power,
        650.0,
        panel,
        panel,
        0.0,
    )
}

fn pdu() -> DeviceModel {
    let mut b = Builder::new(1);
    let panel = Color32::from_rgb(25, 25, 27);
    b.ears(Face::Rear, panel);
    b.ears(Face::Front, panel);
    for i in 0..8 {
        let x = 50.0 + i as f32 * 42.0;
        b.port(
            Face::Rear,
            format!("C13-{}", i + 1),
            PortKind::PowerOut,
            r(x, 10.0, 18.0, 24.0),
        );
        b.text(Face::Rear, x + 9.0, 39.0, &format!("{}", i + 1), 4.0);
    }
    b.rect(
        Face::Rear,
        r(400.0, 12.0, 40.0, 20.0),
        Color32::from_rgb(180, 30, 30),
    );
    b.port(
        Face::Rear,
        "In".into(),
        PortKind::PowerIn,
        r(400.0, 14.0, 20.0, 16.0),
    );
    b.finish(
        "pdu-1u",
        "PDU horizontal 1U 8 × C13",
        "Bandeau de prises 16 A",
        Category::Power,
        200.0,
        panel,
        panel,
        0.0,
    )
}

fn kvm() -> DeviceModel {
    let mut b = Builder::new(1);
    let panel = Color32::from_rgb(35, 37, 40);
    b.ears(Face::Front, panel);
    b.rect(Face::Front, r(60.0, 6.0, 362.6, 10.0), MID_GREY);
    b.rect(Face::Front, r(200.0, 22.0, 82.6, 14.0), DARK_GREY);
    b.port_grid(
        Face::Rear,
        PortKind::Rj45,
        pos2(60.0, 15.0),
        8,
        1,
        vec2(16.0, 16.0),
        vec2(12.0, 13.0),
        0,
        0.0,
        1,
        &|i| format!("CPU{i}"),
    );
    b.port(
        Face::Rear,
        "LAN".into(),
        PortKind::Mgmt,
        r(220.0, 15.0, 12.0, 13.0),
    );
    b.psu(Face::Rear, 395.0, 3.2, 1);
    b.finish(
        "kvm-1u",
        "Console KVM rabattable 1U",
        "Écran 17\" + clavier",
        Category::Other,
        650.0,
        panel,
        panel,
        40.0,
    )
}

static CATALOG: LazyLock<Vec<DeviceModel>> = LazyLock::new(|| {
    let mut v = vec![
        router(),
        firewall(),
        core_switch(),
        access_switch(24, false),
        access_switch(24, true),
        access_switch(48, false),
        access_switch(48, true),
        patch_panel_24(),
        patch_panel_48(),
        fiber_panel(),
        server(1),
        server(2),
        nas(),
        kvm(),
        ups(),
        pdu(),
        cable_manager(),
        ring_manager(),
        shelf(),
        blank(1),
        blank(2),
    ];
    // Fiches par marque (assets/catalog/*.json), sans doublon de clé.
    for m in crate::catalog_data::load_all() {
        if v.iter().all(|x| x.key != m.key) {
            v.push(m);
        }
    }
    v
});

/// Marques présentes au catalogue, « Générique » en tête.
pub fn brands() -> Vec<&'static str> {
    let mut b: Vec<&'static str> = CATALOG
        .iter()
        .map(|m| m.brand)
        .filter(|b| *b != GENERIC)
        .collect();
    b.sort_unstable();
    b.dedup();
    b.insert(0, GENERIC);
    b
}

pub fn all() -> &'static [DeviceModel] {
    &CATALOG
}

/// Modèle de repli quand une clé est inconnue (fichier d'une version future).
static UNKNOWN: LazyLock<DeviceModel> = LazyLock::new(|| {
    let mut m = blank(1);
    m.key = "unknown";
    m.name = "Modèle inconnu";
    m
});

pub fn get(key: &str) -> &'static DeviceModel {
    CATALOG.iter().find(|m| m.key == key).unwrap_or(&UNKNOWN)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_unique() {
        let mut keys: Vec<_> = all().iter().map(|m| m.key).collect();
        keys.sort();
        let n = keys.len();
        keys.dedup();
        assert_eq!(n, keys.len());
    }

    #[test]
    fn ports_fit_on_their_face() {
        let bounds_slack = 0.5;
        for m in all() {
            let face = Rect::from_min_size(Pos2::ZERO, vec2(PANEL_W, m.face_height()))
                .expand(bounds_slack);
            for p in &m.ports {
                assert!(
                    face.contains_rect(p.rect),
                    "{} / {} hors de la face",
                    m.key,
                    p.name
                );
            }
        }
    }

    #[test]
    fn port_names_unique_per_model() {
        for m in all() {
            let mut names: Vec<_> = m.ports.iter().map(|p| p.name.as_str()).collect();
            names.sort();
            let n = names.len();
            names.dedup();
            assert_eq!(n, names.len(), "doublon de nom de port dans {}", m.key);
        }
    }

    #[test]
    fn switch_numbering_odd_top() {
        let m = get("switch-24");
        let p1 = &m.ports[0];
        let p2 = &m.ports[1];
        assert_eq!(p1.name, "Gi1/0/1");
        assert_eq!(p2.name, "Gi1/0/2");
        assert!(p1.rect.top() < p2.rect.top());
    }
}
