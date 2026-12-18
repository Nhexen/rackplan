# Journal des modifications

## [0.2.0] — 2026-12-18

- Nouvelle interface : thème sombre façon outils de conception réseau, rail de navigation à icônes,
  barre supérieure (projet, site › salle, baies en pastilles, annuler/rétablir, enregistrer), panneaux en cartes,
  barre d'outils flottante sur l'élévation et la vue 3D, barre d'état avec jauge d'occupation.
- Police Segoe UI / Cascadia Mono (système) et icônes Phosphor.
- Catalogue de marques : 44 modèles du marché (Dell, HPE, Lenovo, Supermicro, Cisco, Ubiquiti, Aruba, Juniper,
  MikroTik, Fortinet, Netgear, Synology, QNAP, APC, Eaton) décrits en JSON (`assets/catalog`, format documenté).
- Catalogue : recherche, filtre par marque et par catégorie, vignette de façade pour chaque modèle.
- Inspecteur : aperçu des faces avant et arrière de l'appareil sélectionné, caractéristiques et notes de la fiche.
- Rôle fonctionnel des modèles (cœur, accès, routeur, PDU, onduleur…) déduit ou déclaré : le câblage automatique
  et le nommage fonctionnent avec les modèles de marque.
- Projet de démonstration équipé de matériel réel (Dell R640/R740, FortiGate 100F, Synology, APC).
- Correction : l'orbite de la vue 3D tournait à l'envers.

## [0.1.0] — 2026-12-18

Première version.

- Élévation 2D avant/arrière avec glisser-déposer, déplacement et calque photo.
- Vue 3D logicielle (caméra orbitale, façades détaillées, cordons routés).
- Catalogue de 21 modèles génériques dessinés aux cotes.
- Câblage manuel et proposition automatique, longueurs commerciales, code couleur.
- VLAN, modes accès/trunk, matrice VLAN, schéma logique et export Graphviz.
- Contrôles de cohérence (VLAN, alimentation, charge électrique).
- Convention de nommage, étiquettes cordons/appareils/brassage, planche A4 SVG.
- Import photo : cadrage, détection des appareils par U, propositions à valider.
- Exports JSON, CSV (inventaire, câblage, nomenclature).
