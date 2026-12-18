//! Câblage : couleurs, longueurs, proposition automatique et contrôles.
//!
//! Règles de la proposition (plan « propre » classique) :
//! - panneau de brassage → switch le plus proche, port N vers port N, cordons
//!   courts passant par le passe-câbles intercalé ;
//! - switches d'accès → cœur en double uplink SFP+ (agrégat), cœur → pare-feu
//!   en double lien, pare-feu → routeur WAN ;
//! - serveurs/NAS : SFP+ vers le cœur (DAC), RJ45 données vers un switch
//!   d'accès, ports d'administration (iDRAC, Mgmt, NMC) dans le VLAN admin ;
//! - énergie : PSU1 sur la voie A, PSU2 sur la voie B, PDU A/B sur onduleurs
//!   distincts.
//!
//! Code couleur : voie A noire, voie B rouge, trunks jaunes, admin violet,
//! fibre OM4 turquoise, accès à la couleur du VLAN.

use crate::catalog::{Category, PortKind, U_MM};
use crate::model::*;

/// Longueurs commerciales de cordons (m).
pub const STOCK_LENGTHS: [f32; 12] = [
    0.25, 0.5, 1.0, 1.5, 2.0, 3.0, 5.0, 7.0, 10.0, 15.0, 20.0, 30.0,
];
/// Mou de service ajouté à la longueur calculée (m).
pub const SLACK_M: f32 = 0.3;

pub fn stock_length(raw_m: f32) -> f32 {
    STOCK_LENGTHS
        .iter()
        .copied()
        .find(|&l| l >= raw_m)
        .unwrap_or(50.0)
}

/// Longueur brute du cheminement (m) : sortie de face, passage latéral dans
/// le guide vertical, puis retour au port. Entre baies : par le chemin de
/// câbles au-dessus.
pub fn route_length(p: &Project, c: &Cable) -> Option<f32> {
    let a = p.port_world(c.a)?;
    let b = p.port_world(c.b)?;
    let ra = p.rack_index_of(c.a.device)?;
    let rb = p.rack_index_of(c.b.device)?;
    let mm = if ra == rb {
        let same_face = (a[2] < 100.0) == (b[2] < 100.0);
        let dx = (a[0] - b[0]).abs();
        let dy = (a[1] - b[1]).abs();
        if same_face {
            // Sortie de face, cheminement horizontal puis vertical.
            dx + dy + 80.0
        } else {
            // Contournement par le côté de la baie.
            let rack = &p.racks[ra];
            let side = a[0].min(b[0]) - (ra as f32 * RACK_PITCH_MM);
            dy + (a[2] - b[2]).abs() + side * 2.0 + (rack.width_mm - side).min(side) + 160.0
        }
    } else {
        let top_a = p.racks[ra].height_u as f32 * U_MM + 300.0;
        let top_b = p.racks[rb].height_u as f32 * U_MM + 300.0;
        (top_a - a[1]) + (top_b - b[1]) + (a[0] - b[0]).abs() + (a[2] - b[2]).abs() + 200.0
    };
    Some(mm / 1000.0)
}

pub fn recompute_lengths(p: &mut Project) {
    let lens: Vec<f32> = p
        .cables
        .iter()
        .map(|c| {
            route_length(p, c)
                .map(|m| stock_length(m + SLACK_M))
                .unwrap_or(1.0)
        })
        .collect();
    for (c, l) in p.cables.iter_mut().zip(lens) {
        c.length_m = l;
    }
}

fn category_of(p: &Project, dev: Id) -> Option<Category> {
    p.device(dev).map(|d| d.model().category)
}

/// VLAN « effectif » d'une extrémité : pour un panneau de brassage on regarde
/// ce qui est branché de l'autre côté du panneau n'a pas de sens (passif),
/// donc on prend la config de l'autre bout du cordon.
fn effective_mode(p: &Project, c: &Cable) -> PortMode {
    for end in [c.a, c.b] {
        if category_of(p, end.device) == Some(Category::Patch) {
            continue;
        }
        if let Some(d) = p.device(end.device) {
            let m = d.port_mode(end.port);
            if m != PortMode::Unset {
                return m;
            }
        }
    }
    PortMode::Unset
}

pub fn suggested_color(p: &Project, c: &Cable) -> CableColor {
    let ka = p.port_kind(c.a);
    let kb = p.port_kind(c.b);
    match c.kind {
        CableKind::Power => {
            // Voie B si l'alimentation branchée est un PSU2, ou un PDU/onduleur « B ».
            let psu_b = [c.a, c.b].iter().any(|e| {
                p.device(e.device)
                    .and_then(|d| d.model().ports.get(e.port as usize))
                    .is_some_and(|pd| pd.kind == PortKind::PowerIn && pd.name.ends_with('2'))
            });
            let source_b = [c.a, c.b]
                .iter()
                .any(|e| power_feed(p, e.device) == Some(1));
            if psu_b || source_b {
                CableColor::Red
            } else {
                CableColor::Black
            }
        }
        CableKind::Console => CableColor::White,
        CableKind::FiberOm4 => CableColor::Aqua,
        CableKind::FiberOs2 => CableColor::Yellow,
        _ => {
            if ka == Some(PortKind::Mgmt) || kb == Some(PortKind::Mgmt) {
                return p.vlan(10).map(|v| v.color).unwrap_or(CableColor::Purple);
            }
            match effective_mode(p, c) {
                PortMode::Trunk { .. } => CableColor::Yellow,
                PortMode::Access(v) => p.vlan(v).map(|v| v.color).unwrap_or(CableColor::Blue),
                PortMode::Unset => {
                    if c.kind == CableKind::Dac {
                        CableColor::Black
                    } else {
                        CableColor::Grey
                    }
                }
            }
        }
    }
}

/// Voie d'alimentation d'une source (0 = A, 1 = B) selon l'ordre des PDU puis
/// des onduleurs dans la baie, du haut vers le bas.
pub fn power_feed(p: &Project, dev: Id) -> Option<u8> {
    let ri = p.rack_index_of(dev)?;
    let d = p.device(dev)?;
    let mut same: Vec<&Device> = p.racks[ri]
        .devices
        .iter()
        .filter(|x| x.model == d.model && x.model().category == Category::Power)
        .collect();
    if same.len() < 2 {
        return if d.model().category == Category::Power {
            Some(0)
        } else {
            None
        };
    }
    same.sort_by_key(|x| std::cmp::Reverse(x.u));
    same.iter().position(|x| x.id == dev).map(|i| (i % 2) as u8)
}

pub fn recolor_all(p: &mut Project) {
    let colors: Vec<CableColor> = p.cables.iter().map(|c| suggested_color(p, c)).collect();
    for (c, col) in p.cables.iter_mut().zip(colors) {
        c.color = col;
    }
}

/// Attribue des VLAN par défaut aux ports encore non configurés.
pub fn auto_vlans(p: &mut Project) {
    let all_vlans: Vec<u16> = p.vlans.iter().map(|v| v.id).collect();
    let admin = if p.vlan(10).is_some() {
        10
    } else {
        all_vlans.first().copied().unwrap_or(1)
    };
    let pick = |want: u16| {
        if all_vlans.contains(&want) {
            want
        } else {
            all_vlans.first().copied().unwrap_or(1)
        }
    };
    let srv = pick(20);
    let users = pick(30);
    let storage = pick(50);
    for rack in &mut p.racks {
        for d in &mut rack.devices {
            let m = d.model();
            for (i, pd) in m.ports.iter().enumerate() {
                let cfg = d.ports.entry(i as u16).or_default();
                if cfg.mode != PortMode::Unset {
                    continue;
                }
                let mode = match (m.category, pd.kind) {
                    (Category::Patch, _) => None,
                    (_, PortKind::Mgmt) => Some(PortMode::Access(admin)),
                    (Category::Network, PortKind::Sfp | PortKind::Qsfp) => Some(PortMode::Trunk {
                        native: admin,
                        allowed: all_vlans.clone(),
                    }),
                    (Category::Security, PortKind::Sfp) => Some(PortMode::Trunk {
                        native: admin,
                        allowed: all_vlans.clone(),
                    }),
                    (Category::Network, PortKind::Rj45) if m.key.starts_with("switch") => {
                        Some(PortMode::Access(if m.key.ends_with("poe") {
                            users
                        } else {
                            srv
                        }))
                    }
                    (Category::Server, PortKind::Rj45) => Some(PortMode::Access(srv)),
                    (Category::Server | Category::Storage, PortKind::Sfp) => {
                        Some(PortMode::Access(storage))
                    }
                    (Category::Storage, PortKind::Rj45) => Some(PortMode::Access(srv)),
                    _ => None,
                };
                if let Some(mode) = mode {
                    cfg.mode = mode;
                }
            }
            d.ports
                .retain(|_, c| c.mode != PortMode::Unset || !c.description.is_empty());
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ProposeOptions {
    pub replace_existing: bool,
    pub data: bool,
    pub power: bool,
}

impl Default for ProposeOptions {
    fn default() -> Self {
        Self {
            replace_existing: true,
            data: true,
            power: true,
        }
    }
}

/// Ports libres d'un appareil, filtrés par type, dans l'ordre demandé.
fn free_ports(p: &Project, dev: Id, kinds: &[PortKind], from_end: bool) -> Vec<PortRef> {
    let Some(d) = p.device(dev) else {
        return Vec::new();
    };
    let mut v: Vec<PortRef> = d
        .model()
        .ports
        .iter()
        .enumerate()
        .filter(|(_, pd)| kinds.contains(&pd.kind))
        .map(|(i, _)| PortRef {
            device: dev,
            port: i as u16,
        })
        .filter(|pr| p.cable_on(*pr).is_none())
        .collect();
    if from_end {
        v.reverse();
    }
    v
}

fn try_connect(p: &mut Project, a: PortRef, b: PortRef, made: &mut usize) {
    if p.connect(a, b).is_ok() {
        *made += 1;
    }
}

/// Branche `src` sur le premier port libre d'un des appareils `targets`.
fn connect_to_any(
    p: &mut Project,
    src: PortRef,
    targets: &[Id],
    kinds: &[PortKind],
    from_end: bool,
    made: &mut usize,
) -> Option<PortRef> {
    for &t in targets {
        if t == src.device {
            continue;
        }
        if let Some(&dst) = free_ports(p, t, kinds, from_end).first() {
            let before = *made;
            try_connect(p, src, dst, made);
            return (*made > before).then_some(dst);
        }
    }
    None
}

/// Aligne le port de switch sur le VLAN d'accès de l'hôte qu'on y branche.
fn align_vlan(p: &mut Project, host: PortRef, switch_port: Option<PortRef>) {
    let Some(sp) = switch_port else { return };
    let Some(mode) = p.device(host.device).map(|d| d.port_mode(host.port)) else {
        return;
    };
    if let PortMode::Access(_) = mode
        && let Some(d) = p.device_mut(sp.device)
    {
        d.ports.entry(sp.port).or_default().mode = mode;
    }
}

/// Génère un plan de câblage propre. Retourne le nombre de câbles créés.
pub fn propose(p: &mut Project, opt: ProposeOptions) -> usize {
    if opt.replace_existing {
        p.cables.retain(|c| {
            let power = c.kind == CableKind::Power;
            !((power && opt.power) || (!power && opt.data))
        });
    }
    auto_vlans(p);
    let mut made = 0;
    for ri in 0..p.racks.len() {
        let devs: Vec<(Id, &'static str, Category, u8)> = {
            let mut v: Vec<_> = p.racks[ri]
                .devices
                .iter()
                .map(|d| (d.id, d.model().key, d.model().category, d.u))
                .collect();
            v.sort_by_key(|d| std::cmp::Reverse(d.3)); // haut → bas
            v
        };
        let of = |pred: &dyn Fn(&str, Category) -> bool| -> Vec<(Id, u8)> {
            devs.iter()
                .filter(|d| pred(d.1, d.2))
                .map(|d| (d.0, d.3))
                .collect()
        };
        let access = of(&|k, _| k.starts_with("switch-") && !k.starts_with("switch-core"));
        let core = of(&|k, _| k.starts_with("switch-core"));
        let fw = of(&|_, c| c == Category::Security);
        let routers = of(&|k, _| k.starts_with("router"));
        let patch = of(&|k, _| k.starts_with("patch-"));
        let hosts = of(&|_, c| matches!(c, Category::Server | Category::Storage | Category::Other));
        let pdus = of(&|k, _| k.starts_with("pdu"));
        let upss = of(&|k, _| k.starts_with("ups"));

        if opt.data {
            // 1. Brassage : chaque panneau vers le switch d'accès le plus proche.
            for &(pp, pu) in &patch {
                // Montage « sandwich » : on préfère le switch juste en dessous.
                let mut cands = access.clone();
                cands.sort_by_key(|&(_, su)| (su > pu, (su as i32 - pu as i32).abs()));
                let pp_ports = free_ports(p, pp, &[PortKind::Rj45], false);
                for (sw, _) in cands {
                    let sw_ports = free_ports(p, sw, &[PortKind::Rj45], false);
                    if sw_ports.len() < pp_ports.len().min(24) {
                        continue;
                    }
                    for (a, b) in pp_ports.iter().zip(sw_ports.iter()) {
                        try_connect(p, *a, *b, &mut made);
                    }
                    break;
                }
            }
            // 2. Uplinks d'accès → cœur (2 liens), sinon → pare-feu.
            let up_targets: Vec<Id> = if !core.is_empty() {
                core.iter().map(|d| d.0).collect()
            } else {
                fw.iter().map(|d| d.0).collect()
            };
            for &(sw, _) in &access {
                for src in free_ports(p, sw, &[PortKind::Sfp], false)
                    .into_iter()
                    .take(2)
                {
                    connect_to_any(p, src, &up_targets, &[PortKind::Sfp], false, &mut made);
                }
            }
            // 3. Cœur → pare-feu (2 liens).
            for &(c, _) in &core {
                let fw_ids: Vec<Id> = fw.iter().map(|d| d.0).collect();
                for src in free_ports(p, c, &[PortKind::Sfp], true).into_iter().take(2) {
                    connect_to_any(p, src, &fw_ids, &[PortKind::Sfp], false, &mut made);
                }
            }
            // 4. Pare-feu → routeur WAN.
            for &(f, _) in &fw {
                if let (Some(&src), Some(&(r, _))) = (
                    free_ports(p, f, &[PortKind::Rj45], false).first(),
                    routers.first(),
                ) && let Some(&dst) = free_ports(p, r, &[PortKind::Rj45], false).first()
                {
                    try_connect(p, src, dst, &mut made);
                    for e in [src, dst] {
                        if let Some(d) = p.device_mut(e.device) {
                            d.ports.entry(e.port).or_default().description = "WAN".into();
                        }
                    }
                }
            }
            // 5. Hôtes : SFP vers le cœur, RJ45 vers l'accès (ports hauts).
            let mut access_pref = access.clone();
            access_pref
                .sort_by_key(|&(id, _)| p.device(id).is_some_and(|d| d.model.ends_with("poe")));
            let access_ids: Vec<Id> = access_pref.iter().map(|d| d.0).collect();
            let core_ids: Vec<Id> = core.iter().map(|d| d.0).collect();
            for &(h, _) in &hosts {
                if p.device(h).is_some_and(|d| d.model.starts_with("kvm")) {
                    continue;
                }
                if !core_ids.is_empty() {
                    for src in free_ports(p, h, &[PortKind::Sfp], false)
                        .into_iter()
                        .take(2)
                    {
                        let dst =
                            connect_to_any(p, src, &core_ids, &[PortKind::Sfp], false, &mut made);
                        align_vlan(p, src, dst);
                    }
                }
                for src in free_ports(p, h, &[PortKind::Rj45], false)
                    .into_iter()
                    .take(2)
                {
                    let dst =
                        connect_to_any(p, src, &access_ids, &[PortKind::Rj45], true, &mut made);
                    align_vlan(p, src, dst);
                }
            }
            // 6. Administration hors bande : tous les ports Mgmt vers l'accès.
            let mgmt_srcs: Vec<PortRef> = devs
                .iter()
                .flat_map(|d| free_ports(p, d.0, &[PortKind::Mgmt], false))
                .collect();
            for src in mgmt_srcs {
                let dst = connect_to_any(p, src, &access_ids, &[PortKind::Rj45], true, &mut made);
                align_vlan(p, src, dst);
            }
        }

        if opt.power {
            let pdu_ids: Vec<Id> = pdus.iter().map(|d| d.0).collect();
            let ups_ids: Vec<Id> = upss.iter().map(|d| d.0).collect();
            let rotated = |v: &[Id], i: usize| -> Vec<Id> {
                let mut v = v.to_vec();
                if !v.is_empty() {
                    let n = v.len();
                    v.rotate_left(i % n);
                }
                v
            };
            // PDU → onduleur de la même voie (avant les équipements, pour
            // garantir l'arrivée des bandeaux).
            for (i, &pdu) in pdu_ids.iter().enumerate() {
                if let Some(&src) = free_ports(p, pdu, &[PortKind::PowerIn], false).first() {
                    connect_to_any(
                        p,
                        src,
                        &rotated(&ups_ids, i),
                        &[PortKind::PowerOut],
                        false,
                        &mut made,
                    );
                }
            }
            // Équipements : PSU n sur la voie n (PDU), repli sur les onduleurs.
            for &(d, ..) in &devs {
                if category_of(p, d) == Some(Category::Power) {
                    continue;
                }
                for (i, src) in free_ports(p, d, &[PortKind::PowerIn], false)
                    .into_iter()
                    .enumerate()
                {
                    let mut targets = rotated(&pdu_ids, i);
                    targets.extend(rotated(&ups_ids, i));
                    connect_to_any(p, src, &targets, &[PortKind::PowerOut], false, &mut made);
                }
            }
        }
    }
    recolor_all(p);
    recompute_lengths(p);
    crate::labels::apply_naming(p);
    made
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Error,
    Warning,
    Info,
}

impl Severity {
    pub fn label(self) -> &'static str {
        match self {
            Severity::Error => "Erreur",
            Severity::Warning => "Alerte",
            Severity::Info => "Info",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Issue {
    pub severity: Severity,
    pub message: String,
    pub device: Option<Id>,
    pub cable: Option<Id>,
}

/// Capacité d'un PDU 16 A sous 230 V (W).
pub const PDU_MAX_W: f32 = 3680.0;
/// Puissance active d'un onduleur 3 kVA (W).
pub const UPS_MAX_W: f32 = 2700.0;

pub fn validate(p: &Project) -> Vec<Issue> {
    let mut out = Vec::new();
    let mut push = |severity, message: String, device, cable| {
        out.push(Issue {
            severity,
            message,
            device,
            cable,
        })
    };

    // Cohérence VLAN de part et d'autre des câbles de données (hors brassage passif).
    for c in &p.cables {
        if c.kind == CableKind::Power {
            continue;
        }
        if [c.a, c.b]
            .iter()
            .any(|e| category_of(p, e.device) == Some(Category::Patch))
        {
            continue;
        }
        let (Some(da), Some(db)) = (p.device(c.a.device), p.device(c.b.device)) else {
            continue;
        };
        let (ma, mb) = (da.port_mode(c.a.port), db.port_mode(c.b.port));
        let pair = format!("{} ↔ {}", p.port_name(c.a), p.port_name(c.b));
        match (&ma, &mb) {
            (PortMode::Access(x), PortMode::Access(y)) if x != y => push(
                Severity::Error,
                format!("VLAN différents ({x} / {y}) : {pair}"),
                None,
                Some(c.id),
            ),
            (PortMode::Access(x), t @ PortMode::Trunk { native, .. })
            | (t @ PortMode::Trunk { native, .. }, PortMode::Access(x)) => {
                if native != x && !t.carries(*x) {
                    push(
                        Severity::Error,
                        format!("Le trunk ne porte pas le VLAN {x} : {pair}"),
                        None,
                        Some(c.id),
                    );
                } else if native != x {
                    push(
                        Severity::Warning,
                        format!("Accès VLAN {x} face à un trunk (natif {native}) : {pair}"),
                        None,
                        Some(c.id),
                    );
                }
            }
            (PortMode::Trunk { native: n1, .. }, PortMode::Trunk { native: n2, .. })
                if n1 != n2 =>
            {
                push(
                    Severity::Warning,
                    format!("VLAN natifs différents ({n1} / {n2}) : {pair}"),
                    None,
                    Some(c.id),
                )
            }
            _ => {}
        }
        for (d, port) in [(da, c.a.port), (db, c.b.port)] {
            if let PortMode::Access(v) | PortMode::Trunk { native: v, .. } = d.port_mode(port)
                && p.vlan(v).is_none()
            {
                push(
                    Severity::Warning,
                    format!("VLAN {v} non déclaré ({})", d.name),
                    Some(d.id),
                    Some(c.id),
                );
            }
        }
    }

    // Alimentation : présence, redondance, charge.
    let mut load: std::collections::BTreeMap<Id, f32> = Default::default();
    for (_, d) in p.all_devices() {
        let m = d.model();
        let psus: Vec<PortRef> = m
            .ports
            .iter()
            .enumerate()
            .filter(|(_, pd)| pd.kind == PortKind::PowerIn)
            .map(|(i, _)| PortRef {
                device: d.id,
                port: i as u16,
            })
            .collect();
        if psus.is_empty() || m.category == Category::Power {
            continue;
        }
        let connected: Vec<Id> = psus
            .iter()
            .filter_map(|pr| p.cable_on(*pr).map(|c| c.other(*pr).device))
            .collect();
        if connected.is_empty() {
            push(
                Severity::Warning,
                format!("{} n'est pas alimenté", d.name),
                Some(d.id),
                None,
            );
        } else if psus.len() > 1 && connected.len() < psus.len() {
            push(
                Severity::Info,
                format!("{} : une seule alimentation branchée", d.name),
                Some(d.id),
                None,
            );
        } else if psus.len() > 1 && connected.windows(2).all(|w| w[0] == w[1]) {
            push(
                Severity::Warning,
                format!("{} : les deux PSU sont sur la même source", d.name),
                Some(d.id),
                None,
            );
        }
        // Charge répartie sur les sources réellement branchées.
        if !connected.is_empty() {
            let share = m.power_w / connected.len() as f32;
            for s in &connected {
                *load.entry(*s).or_default() += share;
            }
        }
    }
    // Les PDU reportent leur charge sur l'onduleur amont.
    let pdu_loads: Vec<(Id, f32)> = load.iter().map(|(k, v)| (*k, *v)).collect();
    for (pdu, w) in pdu_loads {
        let Some(d) = p.device(pdu) else { continue };
        if !d.model.starts_with("pdu") {
            continue;
        }
        if let Some((i, _)) = d
            .model()
            .ports
            .iter()
            .enumerate()
            .find(|(_, pd)| pd.kind == PortKind::PowerIn)
        {
            if let Some(c) = p.cable_on(PortRef {
                device: pdu,
                port: i as u16,
            }) {
                *load
                    .entry(
                        c.other(PortRef {
                            device: pdu,
                            port: i as u16,
                        })
                        .device,
                    )
                    .or_default() += w;
            } else if w > 0.0 {
                push(
                    Severity::Warning,
                    format!("{} n'a pas d'arrivée électrique", d.name),
                    Some(pdu),
                    None,
                );
            }
        }
    }
    for (id, w) in &load {
        let Some(d) = p.device(*id) else { continue };
        let max = if d.model.starts_with("ups") {
            UPS_MAX_W
        } else {
            PDU_MAX_W
        };
        if *w > max {
            push(
                Severity::Error,
                format!("{} surchargé : {w:.0} W / {max:.0} W", d.name),
                Some(*id),
                None,
            );
        } else if *w > max * 0.8 {
            push(
                Severity::Warning,
                format!("{} chargé à {:.0} %", d.name, w / max * 100.0),
                Some(*id),
                None,
            );
        }
    }

    // Ports d'administration non raccordés.
    for (_, d) in p.all_devices() {
        for (i, pd) in d.model().ports.iter().enumerate() {
            if pd.kind == PortKind::Mgmt
                && p.cable_on(PortRef {
                    device: d.id,
                    port: i as u16,
                })
                .is_none()
            {
                push(
                    Severity::Info,
                    format!("{} : port {} non raccordé", d.name, pd.name),
                    Some(d.id),
                    None,
                );
            }
        }
    }

    // Longueurs suspectes et cordons qui traversent la baie.
    for c in &p.cables {
        if c.length_m > 5.0 && p.rack_index_of(c.a.device) == p.rack_index_of(c.b.device) {
            push(
                Severity::Info,
                format!(
                    "Cordon de {} m dans une même baie : {}",
                    c.length_m,
                    p.port_name(c.a)
                ),
                None,
                Some(c.id),
            );
        }
    }
    let crossing = p
        .cables
        .iter()
        .filter(|c| c.kind != CableKind::Power)
        .filter(|c| {
            let face = |e: &PortRef| {
                p.device(e.device)
                    .and_then(|d| d.model().ports.get(e.port as usize))
                    .map(|x| x.face)
            };
            face(&c.a).is_some() && face(&c.a) != face(&c.b)
        })
        .count();
    if crossing > 0 {
        push(
            Severity::Info,
            format!(
                "{crossing} cordons passent de l'avant à l'arrière : prévoir des guides verticaux latéraux"
            ),
            None,
            None,
        );
    }
    out.sort_by_key(|i| i.severity);
    out
}

/// Nomenclature des cordons : (type, couleur, longueur) → quantité.
pub fn bill_of_materials(p: &Project) -> Vec<(CableKind, CableColor, f32, usize)> {
    let mut v: Vec<(CableKind, CableColor, f32, usize)> = Vec::new();
    for c in &p.cables {
        match v
            .iter_mut()
            .find(|e| e.0 == c.kind && e.1 == c.color && e.2 == c.length_m)
        {
            Some(e) => e.3 += 1,
            None => v.push((c.kind, c.color, c.length_m, 1)),
        }
    }
    v.sort_by(|a, b| a.0.label().cmp(b.0.label()).then(a.2.total_cmp(&b.2)));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stock_lengths_round_up() {
        assert_eq!(stock_length(0.1), 0.25);
        assert_eq!(stock_length(0.26), 0.5);
        assert_eq!(stock_length(2.1), 3.0);
    }

    #[test]
    fn demo_is_cabled_cleanly() {
        let p = Project::demo();
        assert!(p.cables.len() > 60, "{} câbles seulement", p.cables.len());
        let issues = validate(&p);
        let errors: Vec<_> = issues
            .iter()
            .filter(|i| i.severity == Severity::Error)
            .collect();
        assert!(errors.is_empty(), "{errors:#?}");
        let unpowered: Vec<_> = issues
            .iter()
            .filter(|i| i.message.contains("pas alimenté"))
            .collect();
        assert!(unpowered.is_empty(), "{unpowered:#?}");
        // Patch → switch juste en dessous : cordons courts.
        let pp = p
            .all_devices()
            .find(|(_, d)| d.model == "patch-24-cat6")
            .unwrap()
            .1
            .id;
        let c = p
            .cable_on(PortRef {
                device: pp,
                port: 0,
            })
            .unwrap();
        assert!(c.length_m <= 1.0, "cordon de brassage de {} m", c.length_m);
        // Redondance A/B : PSU1 noir, PSU2 rouge.
        let srv = p
            .all_devices()
            .find(|(_, d)| d.model == "server-2u")
            .unwrap()
            .1;
        let m = srv.model();
        let psu2 = m.ports.iter().position(|x| x.name == "PSU2").unwrap();
        let c2 = p
            .cable_on(PortRef {
                device: srv.id,
                port: psu2 as u16,
            })
            .unwrap();
        assert_eq!(c2.color, CableColor::Red);
    }

    #[test]
    fn vlan_mismatch_detected() {
        let mut p = Project::default();
        let r = p.racks[0].id;
        let a = p.add_device(r, "server-1u", 1).unwrap();
        let b = p.add_device(r, "switch-24", 3).unwrap();
        p.device_mut(a).unwrap().ports.insert(
            0,
            PortConfig {
                mode: PortMode::Access(20),
                description: String::new(),
            },
        );
        p.device_mut(b).unwrap().ports.insert(
            0,
            PortConfig {
                mode: PortMode::Access(30),
                description: String::new(),
            },
        );
        p.connect(
            PortRef { device: a, port: 0 },
            PortRef { device: b, port: 0 },
        )
        .unwrap();
        assert!(validate(&p).iter().any(|i| i.severity == Severity::Error));
    }
}
