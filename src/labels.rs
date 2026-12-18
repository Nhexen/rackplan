//! Convention de nommage, étiquettes et exports texte (CSV, SVG).
//!
//! Noms d'appareils par gabarit (`{site}-{rack}-{role}{n}` par défaut, ex.
//! `PAR1-R01-SW01`), numérotés du haut vers le bas de la baie par rôle.
//! Étiquettes de câbles en drapeau, identiques aux deux bouts, avec le
//! repère local en premier (norme d'usage TIA-606 : identifiant unique +
//! extrémités).

use crate::catalog::Category;
use crate::model::*;
use std::collections::HashMap;
use std::fmt::Write as _;

/// Remplace les jetons `{clé}` d'un gabarit.
pub fn render_template(tpl: &str, vars: &[(&str, String)]) -> String {
    let mut out = tpl.to_owned();
    for (k, v) in vars {
        out = out.replace(&format!("{{{k}}}"), v);
    }
    out
}

/// Numéro de cordon court et stable (ordre de création).
pub fn cable_number(p: &Project, id: Id) -> String {
    let mut ids: Vec<Id> = p.cables.iter().map(|c| c.id).collect();
    ids.sort_unstable();
    let n = ids
        .iter()
        .position(|&x| x == id)
        .map(|i| i + 1)
        .unwrap_or(0);
    format!("C{n:04}")
}

/// Renomme les appareils (sauf noms verrouillés) et réétiquette les câbles.
pub fn apply_naming(p: &mut Project) {
    let tpl = p.naming.device_template.clone();
    let site = p.site.clone();
    let room = p.room.clone();
    for rack in &mut p.racks {
        let mut order: Vec<usize> = (0..rack.devices.len()).collect();
        order.sort_by_key(|&i| std::cmp::Reverse(rack.devices[i].u));
        let mut counters: HashMap<&'static str, u32> = HashMap::new();
        for i in order {
            let d = &rack.devices[i];
            let m = d.model();
            if matches!(m.category, Category::Passive) && !m.key.starts_with("shelf") {
                // Obturateurs et guides : pas de nom d'inventaire.
                if !d.name_locked {
                    rack.devices[i].name = format!("{} U{:02}", short_kind(m.key), d.u);
                }
                continue;
            }
            let role = role_of(m.key, m.category);
            let n = counters.entry(role).or_insert(0);
            *n += 1;
            if d.name_locked {
                continue;
            }
            let name = render_template(
                &tpl,
                &[
                    ("site", site.clone()),
                    ("room", room.clone()),
                    ("rack", rack.name.clone()),
                    ("role", role.to_owned()),
                    ("n", format!("{:02}", *n)),
                    ("u", format!("{:02}", d.u)),
                ],
            );
            rack.devices[i].name = name;
        }
    }
    let ctpl = p.naming.cable_template.clone();
    let labels: Vec<String> = p
        .cables
        .iter()
        .map(|c| {
            let (an, ap) = split_port_name(p, c.a);
            let (bn, bp) = split_port_name(p, c.b);
            render_template(
                &ctpl,
                &[
                    ("id", cable_number(p, c.id)),
                    ("a", an),
                    ("ap", ap),
                    ("b", bn),
                    ("bp", bp),
                ],
            )
        })
        .collect();
    for (c, l) in p.cables.iter_mut().zip(labels) {
        c.label = l;
    }
}

fn short_kind(key: &str) -> &'static str {
    if key.starts_with("blank") {
        "Obturateur"
    } else {
        "Guide"
    }
}

/// Rôle court d'un modèle (plus fin que la catégorie).
pub fn role_of(key: &str, cat: Category) -> &'static str {
    match key {
        k if k.starts_with("switch-core") => "CS",
        k if k.starts_with("switch") => "SW",
        k if k.starts_with("router") => "RT",
        k if k.starts_with("fiber") => "FO",
        k if k.starts_with("pdu") => "PDU",
        k if k.starts_with("ups") => "UPS",
        k if k.starts_with("kvm") => "KVM",
        k if k.starts_with("shelf") => "TAB",
        _ => cat.role_prefix(),
    }
}

fn split_port_name(p: &Project, r: PortRef) -> (String, String) {
    match p.device(r.device) {
        Some(d) => (
            d.name.clone(),
            d.model()
                .ports
                .get(r.port as usize)
                .map(|x| x.name.clone())
                .unwrap_or_default(),
        ),
        None => ("?".into(), "?".into()),
    }
}

/// Une étiquette prête à imprimer.
#[derive(Clone, Debug)]
pub struct Label {
    pub title: String,
    pub lines: Vec<String>,
    pub color: CableColor,
}

pub fn cable_labels(p: &Project) -> Vec<Label> {
    let mut v = Vec::new();
    for c in &p.cables {
        let a = p.port_name(c.a);
        let b = p.port_name(c.b);
        // Une étiquette par extrémité, repère local d'abord.
        for (here, there) in [(&a, &b), (&b, &a)] {
            v.push(Label {
                title: c.label.clone(),
                lines: vec![here.to_string(), format!("→ {there}")],
                color: c.color,
            });
        }
    }
    v
}

pub fn device_labels(p: &Project) -> Vec<Label> {
    p.all_devices()
        .filter(|(_, d)| d.model().category != Category::Passive)
        .map(|(r, d)| {
            let mut lines = vec![format!("{} · U{:02}", r.name, d.u)];
            if !d.mgmt_ip.is_empty() {
                lines.push(format!("IP {}", d.mgmt_ip));
            }
            if !d.asset_tag.is_empty() {
                lines.push(format!("Inv. {}", d.asset_tag));
            }
            Label {
                title: d.name.clone(),
                lines,
                color: CableColor::White,
            }
        })
        .collect()
}

/// Étiquettes de ports de panneaux de brassage (ce qui est derrière chaque port).
pub fn patch_port_labels(p: &Project) -> Vec<Label> {
    let mut v = Vec::new();
    for (_, d) in p.all_devices() {
        if d.model().category != Category::Patch {
            continue;
        }
        for (i, pd) in d.model().ports.iter().enumerate() {
            let me = PortRef {
                device: d.id,
                port: i as u16,
            };
            if let Some(c) = p.cable_on(me) {
                v.push(Label {
                    title: format!("{}-{:0>2}", d.name, pd.name),
                    lines: vec![format!("→ {}", p.port_name(c.other(me)))],
                    color: c.color,
                });
            }
        }
    }
    v
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn hex(c: egui::Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}

/// Planche A4 d'étiquettes (SVG en mm), avec liseré de couleur du cordon.
pub fn labels_svg(labels: &[Label], w_mm: f32, h_mm: f32) -> String {
    let (page_w, page_h, margin, gap) = (210.0_f32, 297.0_f32, 8.0_f32, 2.0_f32);
    let cols = (((page_w - 2.0 * margin + gap) / (w_mm + gap)).floor() as usize).max(1);
    let rows = (((page_h - 2.0 * margin + gap) / (h_mm + gap)).floor() as usize).max(1);
    let per_page = cols * rows;
    let pages = labels.len().div_ceil(per_page).max(1);
    let total_h = page_h * pages as f32;
    let mut s = String::new();
    let _ = writeln!(
        s,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{page_w}mm" height="{total_h}mm" viewBox="0 0 {page_w} {total_h}" font-family="DejaVu Sans Mono, Consolas, monospace">"#
    );
    for pg in 0..pages {
        let oy = pg as f32 * page_h;
        let _ = writeln!(
            s,
            r##"<rect x="0" y="{oy}" width="{page_w}" height="{page_h}" fill="#fff" stroke="#ccc" stroke-width="0.2"/>"##
        );
    }
    for (i, l) in labels.iter().enumerate() {
        let pg = i / per_page;
        let k = i % per_page;
        let x = margin + (k % cols) as f32 * (w_mm + gap);
        let y = pg as f32 * page_h + margin + (k / cols) as f32 * (h_mm + gap);
        let _ = writeln!(
            s,
            r##"<g><rect x="{x}" y="{y}" width="{w_mm}" height="{h_mm}" rx="1" fill="#fff" stroke="#333" stroke-width="0.25"/>"##
        );
        let _ = writeln!(
            s,
            r#"<rect x="{x}" y="{y}" width="3" height="{h_mm}" fill="{}" stroke="none"/>"#,
            hex(l.color.rgb())
        );
        let fs = (h_mm / (l.lines.len() as f32 + 1.6)).min(4.2);
        let _ = writeln!(
            s,
            r#"<text x="{}" y="{}" font-size="{}" font-weight="bold">{}</text>"#,
            x + 4.5,
            y + fs * 1.15,
            fs,
            xml_escape(&l.title)
        );
        for (j, line) in l.lines.iter().enumerate() {
            let _ = writeln!(
                s,
                r#"<text x="{}" y="{}" font-size="{}">{}</text>"#,
                x + 4.5,
                y + fs * (2.25 + j as f32 * 1.1),
                fs * 0.85,
                xml_escape(line)
            );
        }
        s.push_str("</g>\n");
    }
    s.push_str("</svg>\n");
    s
}

fn csv_field(s: &str) -> String {
    if s.contains([';', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_owned()
    }
}

/// CSV séparé par des points-virgules (ouverture directe dans Excel FR).
pub fn cables_csv(p: &Project) -> String {
    let mut s = String::from(
        "Repère;Extrémité A;Port A;Extrémité B;Port B;Type;Couleur;Longueur (m);VLAN\n",
    );
    for c in &p.cables {
        let (an, ap) = split_port_name(p, c.a);
        let (bn, bp) = split_port_name(p, c.b);
        let vlan = [c.a, c.b]
            .iter()
            .filter_map(|e| p.device(e.device).map(|d| d.port_mode(e.port)))
            .find(|m| *m != PortMode::Unset)
            .map(|m| m.summary())
            .unwrap_or_default();
        let row = [
            c.label.clone(),
            an,
            ap,
            bn,
            bp,
            c.kind.label().into(),
            c.color.label().into(),
            format!("{}", c.length_m).replace('.', ","),
            vlan,
        ];
        let row: Vec<String> = row.iter().map(|f| csv_field(f)).collect();
        s.push_str(&row.join(";"));
        s.push('\n');
    }
    s
}

pub fn devices_csv(p: &Project) -> String {
    let mut s = String::from("Nom;Baie;U;Hauteur;Modèle;IP admin;N° inventaire;Notes\n");
    for (r, d) in p.all_devices() {
        let m = d.model();
        let row = [
            d.name.clone(),
            r.name.clone(),
            d.u.to_string(),
            format!("{}U", m.height_u),
            m.name.to_owned(),
            d.mgmt_ip.clone(),
            d.asset_tag.clone(),
            d.notes.clone(),
        ];
        let row: Vec<String> = row.iter().map(|f| csv_field(f)).collect();
        s.push_str(&row.join(";"));
        s.push('\n');
    }
    s
}

pub fn bom_csv(p: &Project) -> String {
    let mut s = String::from("Type;Couleur;Longueur (m);Quantité\n");
    for (k, c, l, n) in crate::cabling::bill_of_materials(p) {
        let _ = writeln!(
            s,
            "{};{};{};{}",
            k.label(),
            c.label(),
            format!("{l}").replace('.', ","),
            n
        );
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_naming_numbers_top_down() {
        let mut p = Project::default();
        let r = p.racks[0].id;
        let low = p.add_device(r, "switch-24", 10).unwrap();
        let high = p.add_device(r, "switch-24", 30).unwrap();
        assert_eq!(p.device(high).unwrap().name, "PAR1-R01-SW01");
        assert_eq!(p.device(low).unwrap().name, "PAR1-R01-SW02");
    }

    #[test]
    fn locked_names_survive() {
        let mut p = Project::default();
        let r = p.racks[0].id;
        let id = p.add_device(r, "server-1u", 5).unwrap();
        let d = p.device_mut(id).unwrap();
        d.name = "ESX-PROD-01".into();
        d.name_locked = true;
        apply_naming(&mut p);
        assert_eq!(p.device(id).unwrap().name, "ESX-PROD-01");
    }

    #[test]
    fn svg_is_well_formed_enough() {
        let p = Project::demo();
        let svg = labels_svg(&cable_labels(&p), 60.0, 14.0);
        assert!(svg.starts_with("<svg"));
        assert_eq!(svg.matches("<g>").count(), p.cables.len() * 2);
    }

    #[test]
    fn csv_escapes() {
        assert_eq!(csv_field("a;b"), "\"a;b\"");
        assert_eq!(csv_field("ab"), "ab");
    }
}
