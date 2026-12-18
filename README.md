# RackPlan

Outil de bureau pour **planifier une baie informatique** : élévation 2D avant/arrière, vue 3D, câblage
réseau et électrique, VLAN, nommage et étiquettes, avec un import de photo pour retranscrire une baie
existante.

Écrit en Rust ([egui](https://github.com/emilk/egui) / eframe), un seul exécutable, sans GPU dédié requis.

![Élévation 2D](docs/rack.png)

## Fonctionnalités

| | |
|---|---|
| **Élévation 2D** | Faces avant et arrière côte à côte, glisser-déposer depuis le catalogue, déplacement à la souris, contrôle des chevauchements, photo en calque semi-transparent. |
| **Vue 3D** | Caméra orbitale, façades détaillées (ports, baies disque, aérations, écrans), cordons routés dans les guides latéraux, panneaux latéraux, mode « sortir l'appareil ». |
| **Catalogue** | 134 modèles avec façades avant/arrière dessinées : 21 génériques (routeur, pare-feu, switches, brassage, serveurs, NAS, KVM, onduleurs, PDU, passifs) et 113 références du marché (Dell PowerEdge R240 → R760, HPE ProLiant, Lenovo, Fujitsu, Supermicro, Cisco Catalyst/Nexus/ISR/UCS/Firepower, Ubiquiti UniFi, Aruba, Juniper, MikroTik, Dell, TP-Link, Netgear, Fortinet FortiGate séries E et F, Palo Alto, Sophos, Stormshield, Netgate, WatchGuard, Synology, QNAP, PowerVault, APC, Eaton, Aten). Recherche, filtre par marque et par catégorie, vignette de chaque façade. |
| **Câblage** | Clic sur deux ports pour relier, compatibilité des connecteurs vérifiée, longueur commerciale calculée d'après le cheminement, **proposition automatique d'un câblage propre**. |
| **Réseau & VLAN** | VLAN (ID, nom, sous-réseau, couleur), mode accès/trunk par port, matrice VLAN × équipement, schéma logique par couches, export Graphviz. |
| **Contrôles** | VLAN incohérents de part et d'autre d'un lien, VLAN non déclarés, alimentations non branchées ou non redondantes, charge des PDU et onduleurs, ports d'administration oubliés. |
| **Nommage & étiquettes** | Convention par gabarit (`{site}-{rack}-{role}{n}` → `PAR1-R01-SW01`), noms verrouillables, étiquettes de cordons (une par extrémité), d'appareils et de ports de brassage, planche A4 en SVG. |
| **Import photo** | Cadrage de la zone utile, découpage en U, détection des appareils et proposition de modèles à valider. |
| **Exports** | Projet JSON, inventaire, plan de câblage et nomenclature des cordons en CSV (Excel FR), étiquettes SVG, topologie `.dot`. |

### Câblage proposé

La proposition automatique applique les règles d'une baie bien tenue :

- panneau de brassage → switch juste en dessous, port N vers port N, cordons courts via le passe-câbles ;
- switches d'accès → cœur en **double uplink** SFP+, cœur → pare-feu en double lien, pare-feu → routeur WAN ;
- serveurs et NAS : SFP+ vers le cœur (DAC), RJ45 vers l'accès (VLAN serveurs), le VLAN du port de switch est
  aligné sur celui de l'hôte ;
- administration hors bande (iDRAC, Mgmt, carte réseau d'onduleur) dans le VLAN admin ;
- énergie : PSU1 sur la voie A, PSU2 sur la voie B, chaque PDU sur un onduleur distinct.

Code couleur : trunks jaunes, admin violet, fibre OM4 turquoise, voie A noire, voie B rouge, accès à la couleur
du VLAN.

![Câblage](docs/cablage.png)
![Vue 3D](docs/3d.png)
![Réseau](docs/reseau.png)
![Étiquettes](docs/etiquettes.png)

### Import photo : ce qu'il faut en attendre

L'analyse découpe la zone cadrée en tranches de 1U et mesure pour chacune le détail (gradient), le contraste,
la périodicité au pas d'un port RJ45 (~15 mm) ou d'une baie 2,5" (~31 mm) et les joints sombres entre
appareils. Elle **retrouve bien les emplacements occupés et les hauteurs** ; le modèle proposé n'est qu'une
hypothèse (switch, panneau, serveur, onduleur…) assortie d'un indice de confiance, à corriger dans la liste
avant d'appliquer. Une photo prise bien de face, porte ouverte, donne de loin les meilleurs résultats.

## Utilisation

```powershell
cargo run --release
```

- Le projet de démonstration s'ouvre au démarrage ; menu ☰ › Nouveau projet pour partir d'une baie vide.
- `RackPlan.exe mon-projet.rackplan.json` ouvre un fichier ; `--tab 3d|cablage|reseau|etiquettes|photo` choisit
  l'onglet initial ; `--no-splash` saute l'écran d'ouverture.
- Raccourcis : `Ctrl+Z` / `Ctrl+Y` annuler/rétablir, `Ctrl+S` enregistrer, `Suppr` retirer la sélection,
  `Échap` annuler un câblage en cours.
- Double-clic sur un modèle du catalogue : pose au premier U libre en partant du haut.

## Architecture

```
src/
  catalog.rs        modèles génériques, rôles, géométrie des faces en mm
  catalog_data.rs   chargement des fiches constructeur (assets/catalog/*.json)
  model.rs          projet, baies, appareils, ports, câbles, VLAN (serde)
  cabling.rs        couleurs, longueurs, proposition automatique, contrôles, nomenclature
  labels.rs         convention de nommage, étiquettes, exports CSV/SVG
  photo.rs          analyse d'image et propositions
  render/face.rs    dessin d'une face, commun à la 2D et à la 3D
  render/view2d.rs  élévation et interactions
  render/view3d.rs  rendu 3D logiciel (algorithme du peintre)
  ui/theme.rs       thème sombre, police, icônes Phosphor, composants (cartes, pastilles)
  ui/               onglets et panneaux egui
```

Les fiches constructeur sont des fichiers JSON embarqués à la compilation ; leur format est décrit dans
[docs/catalog-format.md](docs/catalog-format.md). Ajouter un modèle ne demande pas de toucher au code. Les cotes
et positions de ports sont reconstituées à partir des documentations publiques et de photos, sans garantie :
chaque fiche le précise dans ses notes, et les corrections sont bienvenues.

Le dessin de chaque façade est décrit une seule fois, en millimètres (dans `catalog.rs` ou une fiche JSON) ; la 2D le projette en
affine, la 3D en perspective. Un appareil a donc la même tête dans les deux vues.

## Développement

```powershell
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

Essai de l'analyse photo sur une vraie image :

```powershell
$env:RACKPLAN_PHOTO="baie.jpg"; $env:RACKPLAN_UNITS="42"; cargo test photo_reelle -- --ignored --nocapture
```

## Licence

MIT, voir [LICENSE](LICENSE).
