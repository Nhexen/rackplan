//! Modèle de données d'un projet : baies, appareils, câbles, VLAN.
//!
//! Tout est sérialisable en JSON (`.rackplan.json`). Les identifiants sont des
//! entiers stables attribués par le projet, jamais réutilisés.

use crate::catalog::{self, Face, PortKind, U_MM};
use egui::Color32;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type Id = u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PortRef {
    pub device: Id,
    pub port: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PortMode {
    #[default]
    Unset,
    Access(u16),
    Trunk {
        native: u16,
        allowed: Vec<u16>,
    },
}

impl PortMode {
    pub fn carries(&self, vlan: u16) -> bool {
        match self {
            PortMode::Unset => false,
            PortMode::Access(v) => *v == vlan,
            PortMode::Trunk { native, allowed } => *native == vlan || allowed.contains(&vlan),
        }
    }
    pub fn summary(&self) -> String {
        match self {
            PortMode::Unset => "—".into(),
            PortMode::Access(v) => format!("access {v}"),
            PortMode::Trunk { native, allowed } => {
                let list: Vec<String> = allowed.iter().map(|v| v.to_string()).collect();
                format!("trunk natif {native} [{}]", list.join(","))
            }
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PortConfig {
    #[serde(default)]
    pub mode: PortMode,
    #[serde(default)]
    pub description: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Device {
    pub id: Id,
    pub model: String,
    pub name: String,
    /// U le plus bas occupé (U1 = bas de baie).
    pub u: u8,
    #[serde(default)]
    pub asset_tag: String,
    #[serde(default)]
    pub mgmt_ip: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub ports: BTreeMap<u16, PortConfig>,
    /// Nom figé à la main : la convention de nommage ne l'écrase pas.
    #[serde(default)]
    pub name_locked: bool,
}

impl Device {
    pub fn model(&self) -> &'static catalog::DeviceModel {
        catalog::get(&self.model)
    }
    pub fn top_u(&self) -> u8 {
        self.u + self.model().height_u - 1
    }
    pub fn occupies(&self, u: u8) -> bool {
        u >= self.u && u <= self.top_u()
    }
    pub fn port_mode(&self, port: u16) -> PortMode {
        self.ports
            .get(&port)
            .map(|p| p.mode.clone())
            .unwrap_or_default()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rack {
    pub id: Id,
    pub name: String,
    pub height_u: u8,
    pub width_mm: f32,
    pub depth_mm: f32,
    pub devices: Vec<Device>,
}

impl Rack {
    pub fn new(id: Id, name: &str, height_u: u8) -> Self {
        Self {
            id,
            name: name.into(),
            height_u,
            width_mm: 600.0,
            depth_mm: 1000.0,
            devices: Vec::new(),
        }
    }

    /// Vrai si `[u, u+h-1]` est libre et dans la baie (en ignorant `ignore`).
    pub fn is_free(&self, u: u8, h: u8, ignore: Option<Id>) -> bool {
        if u < 1 || h == 0 || u as u16 + h as u16 - 1 > self.height_u as u16 {
            return false;
        }
        let top = u + h - 1;
        !self
            .devices
            .iter()
            .filter(|d| Some(d.id) != ignore)
            .any(|d| d.u <= top && d.top_u() >= u)
    }

    pub fn device_at(&self, u: u8) -> Option<&Device> {
        self.devices.iter().find(|d| d.occupies(u))
    }

    pub fn used_u(&self) -> u32 {
        self.devices.iter().map(|d| d.model().height_u as u32).sum()
    }

    /// Premier emplacement libre en partant du haut.
    pub fn first_free_from_top(&self, h: u8) -> Option<u8> {
        (1..=self.height_u.saturating_sub(h) + 1)
            .rev()
            .find(|&u| self.is_free(u, h, None))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CableKind {
    Cat6,
    Cat6a,
    Dac,
    FiberOm4,
    FiberOs2,
    Console,
    Power,
}

impl CableKind {
    pub const ALL: [CableKind; 7] = [
        CableKind::Cat6,
        CableKind::Cat6a,
        CableKind::Dac,
        CableKind::FiberOm4,
        CableKind::FiberOs2,
        CableKind::Console,
        CableKind::Power,
    ];
    pub fn label(self) -> &'static str {
        match self {
            CableKind::Cat6 => "Cat6 U/UTP",
            CableKind::Cat6a => "Cat6a S/FTP",
            CableKind::Dac => "DAC SFP+",
            CableKind::FiberOm4 => "Fibre OM4 LC-LC",
            CableKind::FiberOs2 => "Fibre OS2 LC-LC",
            CableKind::Console => "Console RJ45",
            CableKind::Power => "Alim. C13-C14",
        }
    }
    /// Type de câble par défaut entre deux connecteurs.
    pub fn for_ports(a: PortKind, b: PortKind) -> CableKind {
        use PortKind::*;
        match (a, b) {
            (PowerIn, _) | (PowerOut, _) | (_, PowerIn) | (_, PowerOut) => CableKind::Power,
            (Console, _) | (_, Console) => CableKind::Console,
            (FiberLc, _) | (_, FiberLc) => CableKind::FiberOm4,
            (Sfp, Sfp) | (Qsfp, Qsfp) | (Sfp, Qsfp) | (Qsfp, Sfp) => CableKind::Dac,
            _ => CableKind::Cat6,
        }
    }
}

/// Couleur de gaine normalisée (palette de cordons du commerce).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CableColor {
    Blue,
    Yellow,
    Green,
    Red,
    Orange,
    Purple,
    Grey,
    White,
    Black,
    Aqua,
}

impl CableColor {
    pub const ALL: [CableColor; 10] = [
        CableColor::Blue,
        CableColor::Yellow,
        CableColor::Green,
        CableColor::Red,
        CableColor::Orange,
        CableColor::Purple,
        CableColor::Grey,
        CableColor::White,
        CableColor::Black,
        CableColor::Aqua,
    ];
    pub fn label(self) -> &'static str {
        match self {
            CableColor::Blue => "Bleu",
            CableColor::Yellow => "Jaune",
            CableColor::Green => "Vert",
            CableColor::Red => "Rouge",
            CableColor::Orange => "Orange",
            CableColor::Purple => "Violet",
            CableColor::Grey => "Gris",
            CableColor::White => "Blanc",
            CableColor::Black => "Noir",
            CableColor::Aqua => "Turquoise",
        }
    }
    pub fn rgb(self) -> Color32 {
        match self {
            CableColor::Blue => Color32::from_rgb(40, 110, 220),
            CableColor::Yellow => Color32::from_rgb(240, 210, 40),
            CableColor::Green => Color32::from_rgb(50, 170, 70),
            CableColor::Red => Color32::from_rgb(210, 40, 40),
            CableColor::Orange => Color32::from_rgb(240, 130, 30),
            CableColor::Purple => Color32::from_rgb(140, 70, 200),
            CableColor::Grey => Color32::from_rgb(140, 140, 145),
            CableColor::White => Color32::from_rgb(235, 235, 235),
            CableColor::Black => Color32::from_rgb(25, 25, 25),
            CableColor::Aqua => Color32::from_rgb(40, 200, 200),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Cable {
    pub id: Id,
    pub a: PortRef,
    pub b: PortRef,
    pub kind: CableKind,
    pub color: CableColor,
    /// Longueur commerciale retenue (m).
    pub length_m: f32,
    #[serde(default)]
    pub label: String,
}

impl Cable {
    pub fn touches(&self, p: PortRef) -> bool {
        self.a == p || self.b == p
    }
    pub fn other(&self, p: PortRef) -> PortRef {
        if self.a == p { self.b } else { self.a }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Vlan {
    pub id: u16,
    pub name: String,
    pub subnet: String,
    pub color: CableColor,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Naming {
    /// Gabarit des noms d'appareils. Jetons : {site} {room} {rack} {role} {n} {u}.
    pub device_template: String,
    /// Gabarit des étiquettes de câbles. Jetons : {id} {a} {ap} {b} {bp}.
    pub cable_template: String,
}

impl Default for Naming {
    fn default() -> Self {
        Self {
            device_template: "{site}-{rack}-{role}{n}".into(),
            cable_template: "{id}".into(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Project {
    pub format_version: u32,
    pub name: String,
    pub site: String,
    pub room: String,
    pub racks: Vec<Rack>,
    pub cables: Vec<Cable>,
    pub vlans: Vec<Vlan>,
    #[serde(default)]
    pub naming: Naming,
    next_id: Id,
}

pub const FORMAT_VERSION: u32 = 1;

impl Default for Project {
    fn default() -> Self {
        let mut p = Self {
            format_version: FORMAT_VERSION,
            name: "Nouveau projet".into(),
            site: "PAR1".into(),
            room: "SR01".into(),
            racks: Vec::new(),
            cables: Vec::new(),
            vlans: default_vlans(),
            naming: Naming::default(),
            next_id: 1,
        };
        let id = p.new_id();
        p.racks.push(Rack::new(id, "R01", 42));
        p
    }
}

pub fn default_vlans() -> Vec<Vlan> {
    vec![
        Vlan {
            id: 10,
            name: "ADMIN".into(),
            subnet: "10.0.10.0/24".into(),
            color: CableColor::Purple,
        },
        Vlan {
            id: 20,
            name: "SERVEURS".into(),
            subnet: "10.0.20.0/24".into(),
            color: CableColor::Blue,
        },
        Vlan {
            id: 30,
            name: "UTILISATEURS".into(),
            subnet: "10.0.30.0/23".into(),
            color: CableColor::Green,
        },
        Vlan {
            id: 40,
            name: "VOIP".into(),
            subnet: "10.0.40.0/24".into(),
            color: CableColor::Orange,
        },
        Vlan {
            id: 50,
            name: "STOCKAGE".into(),
            subnet: "10.0.50.0/24".into(),
            color: CableColor::Aqua,
        },
        Vlan {
            id: 99,
            name: "DMZ".into(),
            subnet: "192.168.99.0/24".into(),
            color: CableColor::Red,
        },
    ]
}

/// Espacement entre baies posées côte à côte (mm), pour la 3D et les longueurs.
pub const RACK_PITCH_MM: f32 = 700.0;

impl Project {
    pub fn new_id(&mut self) -> Id {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    /// Recale le compteur d'id après chargement d'un fichier édité à la main.
    pub fn repair_ids(&mut self) {
        let max = self
            .racks
            .iter()
            .flat_map(|r| std::iter::once(r.id).chain(r.devices.iter().map(|d| d.id)))
            .chain(self.cables.iter().map(|c| c.id))
            .max()
            .unwrap_or(0);
        self.next_id = self.next_id.max(max + 1);
    }

    pub fn rack(&self, id: Id) -> Option<&Rack> {
        self.racks.iter().find(|r| r.id == id)
    }
    pub fn rack_mut(&mut self, id: Id) -> Option<&mut Rack> {
        self.racks.iter_mut().find(|r| r.id == id)
    }

    pub fn device(&self, id: Id) -> Option<&Device> {
        self.racks
            .iter()
            .flat_map(|r| &r.devices)
            .find(|d| d.id == id)
    }
    pub fn device_mut(&mut self, id: Id) -> Option<&mut Device> {
        self.racks
            .iter_mut()
            .flat_map(|r| &mut r.devices)
            .find(|d| d.id == id)
    }
    /// Index de la baie qui contient l'appareil.
    pub fn rack_index_of(&self, dev: Id) -> Option<usize> {
        self.racks
            .iter()
            .position(|r| r.devices.iter().any(|d| d.id == dev))
    }
    pub fn all_devices(&self) -> impl Iterator<Item = (&Rack, &Device)> {
        self.racks
            .iter()
            .flat_map(|r| r.devices.iter().map(move |d| (r, d)))
    }

    pub fn add_device(&mut self, rack: Id, model: &str, u: u8) -> Option<Id> {
        let h = catalog::get(model).height_u;
        if !self.rack(rack)?.is_free(u, h, None) {
            return None;
        }
        let id = self.new_id();
        let dev = Device {
            id,
            model: model.into(),
            name: String::new(),
            u,
            asset_tag: String::new(),
            mgmt_ip: String::new(),
            notes: String::new(),
            ports: BTreeMap::new(),
            name_locked: false,
        };
        self.rack_mut(rack)?.devices.push(dev);
        crate::labels::apply_naming(self);
        Some(id)
    }

    pub fn remove_device(&mut self, id: Id) {
        for r in &mut self.racks {
            r.devices.retain(|d| d.id != id);
        }
        self.cables.retain(|c| c.a.device != id && c.b.device != id);
        crate::labels::apply_naming(self);
    }

    pub fn move_device(&mut self, id: Id, rack: Id, u: u8) -> bool {
        let Some(src) = self.rack_index_of(id) else {
            return false;
        };
        let h = self.device(id).map(|d| d.model().height_u).unwrap_or(1);
        let Some(dst) = self.racks.iter().position(|r| r.id == rack) else {
            return false;
        };
        if !self.racks[dst].is_free(u, h, Some(id)) {
            return false;
        }
        let pos = self.racks[src]
            .devices
            .iter()
            .position(|d| d.id == id)
            .unwrap();
        let mut dev = self.racks[src].devices.remove(pos);
        dev.u = u;
        self.racks[dst].devices.push(dev);
        crate::cabling::recompute_lengths(self);
        crate::labels::apply_naming(self);
        true
    }

    pub fn cable_on(&self, p: PortRef) -> Option<&Cable> {
        self.cables.iter().find(|c| c.touches(p))
    }

    pub fn port_kind(&self, p: PortRef) -> Option<PortKind> {
        self.device(p.device)?
            .model()
            .ports
            .get(p.port as usize)
            .map(|d| d.kind)
    }

    pub fn port_name(&self, p: PortRef) -> String {
        match self.device(p.device) {
            Some(d) => {
                let pn = d
                    .model()
                    .ports
                    .get(p.port as usize)
                    .map(|x| x.name.as_str())
                    .unwrap_or("?");
                format!("{}:{}", d.name, pn)
            }
            None => "?".into(),
        }
    }

    /// Crée un câble entre deux ports libres et compatibles.
    pub fn connect(&mut self, a: PortRef, b: PortRef) -> Result<Id, String> {
        if a == b {
            return Err("Même port des deux côtés".into());
        }
        let (ka, kb) = match (self.port_kind(a), self.port_kind(b)) {
            (Some(x), Some(y)) => (x, y),
            _ => return Err("Port introuvable".into()),
        };
        if !ka.compatible(kb) {
            return Err(format!(
                "Connecteurs incompatibles : {} ↔ {}",
                ka.label(),
                kb.label()
            ));
        }
        for p in [a, b] {
            if self.cable_on(p).is_some() {
                return Err(format!("{} est déjà câblé", self.port_name(p)));
            }
        }
        let id = self.new_id();
        let kind = CableKind::for_ports(ka, kb);
        let mut cable = Cable {
            id,
            a,
            b,
            kind,
            color: CableColor::Grey,
            length_m: 0.0,
            label: String::new(),
        };
        cable.color = crate::cabling::suggested_color(self, &cable);
        self.cables.push(cable);
        crate::cabling::recompute_lengths(self);
        crate::labels::apply_naming(self);
        Ok(id)
    }

    pub fn vlan(&self, id: u16) -> Option<&Vlan> {
        self.vlans.iter().find(|v| v.id == id)
    }

    /// Position 3D d'un port (mm) : x à droite, y vers le haut, z vers l'arrière
    /// (0 = plan des montants avant). Les baies sont alignées sur l'axe x.
    pub fn port_world(&self, p: PortRef) -> Option<[f32; 3]> {
        let ri = self.rack_index_of(p.device)?;
        let rack = &self.racks[ri];
        let dev = self.device(p.device)?;
        let m = dev.model();
        let pd = m.ports.get(p.port as usize)?;
        let c = pd.rect.center();
        let face_top = (dev.u as f32 - 1.0) * U_MM + m.face_height();
        let y = face_top - c.y;
        let rack_x0 = ri as f32 * RACK_PITCH_MM + (rack.width_mm - catalog::PANEL_W) / 2.0;
        let (x, z) = match pd.face {
            Face::Front => (rack_x0 + c.x, -2.0),
            // Face arrière vue de derrière : l'axe x est inversé.
            Face::Rear => (rack_x0 + catalog::PANEL_W - c.x, m.depth_mm + 2.0),
        };
        Some([x, y, z])
    }

    pub fn save_json(&self) -> anyhow::Result<String> {
        Ok(serde_json::to_string_pretty(self)?)
    }

    pub fn load_json(s: &str) -> anyhow::Result<Self> {
        let mut p: Project = serde_json::from_str(s)?;
        if p.format_version > FORMAT_VERSION {
            anyhow::bail!(
                "Fichier créé par une version plus récente (format {})",
                p.format_version
            );
        }
        p.repair_ids();
        Ok(p)
    }

    /// Projet d'exemple : petite salle serveur prête à câbler.
    pub fn demo() -> Self {
        let mut p = Project {
            name: "Démo — salle serveur".into(),
            ..Default::default()
        };
        let rack = p.racks[0].id;
        let layout: &[(&str, u8)] = &[
            ("patch-24-cat6", 41),
            ("cable-mgr-1u", 40),
            ("cisco-c9300-48p", 39),
            ("patch-24-cat6", 38),
            ("cable-mgr-1u", 37),
            ("cisco-c9200l-24p-4g", 36),
            ("cisco-nexus-93180yc-fx", 34),
            ("fortinet-fortigate-100f", 32),
            ("router-1u", 31),
            ("blank-1u", 30),
            ("dell-r640", 25),
            ("dell-r640", 24),
            ("dell-r740", 21),
            ("synology-rs3621xs-plus", 18),
            ("kvm-1u", 15),
            ("apc-ap7920b", 6),
            ("apc-ap7920b", 5),
            ("apc-smt3000rmi2u", 3),
            ("apc-smt3000rmi2u", 1),
        ];
        for (m, u) in layout {
            p.add_device(rack, m, *u);
        }
        crate::cabling::auto_vlans(&mut p);
        crate::cabling::propose(&mut p, crate::cabling::ProposeOptions::default());
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placement_collisions() {
        let mut p = Project::default();
        let r = p.racks[0].id;
        assert!(p.add_device(r, "server-2u", 10).is_some());
        assert!(
            p.add_device(r, "server-1u", 11).is_none(),
            "chevauche le 2U"
        );
        assert!(p.add_device(r, "server-1u", 12).is_some());
        assert!(
            p.add_device(r, "server-2u", 42).is_none(),
            "dépasse le haut"
        );
        assert!(p.add_device(r, "server-1u", 42).is_some());
    }

    #[test]
    fn connect_rules() {
        let mut p = Project::default();
        let r = p.racks[0].id;
        let sw = p.add_device(r, "switch-24", 40).unwrap();
        let pp = p.add_device(r, "patch-24-cat6", 41).unwrap();
        let pdu = p.add_device(r, "pdu-1u", 2).unwrap();
        let a = PortRef {
            device: sw,
            port: 0,
        };
        let b = PortRef {
            device: pp,
            port: 0,
        };
        assert!(p.connect(a, b).is_ok());
        assert!(
            p.connect(
                a,
                PortRef {
                    device: pp,
                    port: 1
                }
            )
            .is_err(),
            "port déjà câblé"
        );
        assert!(
            p.connect(
                PortRef {
                    device: sw,
                    port: 2
                },
                PortRef {
                    device: pdu,
                    port: 0
                }
            )
            .is_err()
        );
    }

    #[test]
    fn json_roundtrip() {
        let p = Project::demo();
        let s = p.save_json().unwrap();
        let q = Project::load_json(&s).unwrap();
        assert_eq!(p.cables.len(), q.cables.len());
        assert_eq!(p.racks[0].devices.len(), q.racks[0].devices.len());
        assert!(!q.cables.is_empty());
    }

    #[test]
    fn rear_ports_are_behind() {
        let p = Project::demo();
        let srv = p
            .all_devices()
            .find(|(_, d)| d.model == "dell-r640")
            .unwrap()
            .1;
        let eth = p
            .port_world(PortRef {
                device: srv.id,
                port: 0,
            })
            .unwrap();
        assert!(eth[2] > 500.0);
    }
}
