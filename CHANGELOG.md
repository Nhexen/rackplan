# Journal des modifications

## [0.3.0] — 2026-12-18

- Glisser-déposer précis : la carte du catalogue ne masque plus la baie (seule une pastille suit le curseur),
  le fantôme montre la vraie façade de l'appareil et se cale sur l'emplacement libre le plus proche, avec les U
  visés ; tolérance sur la colonne avant/arrière ; même calage pour le déplacement d'un appareil posé.
- Logo, icône de l'exécutable et de la fenêtre, exécutable renommé `RackPlan.exe` avec ses propriétés Windows.
- Écran d'ouverture animé (cliquer pour passer, `--no-splash` pour s'en passer).
- Animations : fondu entre onglets, repère glissant du rail, survols, pulsation à la pose, notifications
  qui glissent en bas à droite, entrée de caméra à la première ouverture de la vue 3D.
- Catalogue : 134 modèles. Sécurité : FortiGate 100E à 1800F (façades claires corrigées), FortiSwitch,
  Palo Alto, Sophos XGS, Cisco Firepower/ASA, Stormshield, Netgate, WatchGuard. Réseau : Catalyst 9200/9300/9500,
  ISR 4331, CBS350, Aruba CX, UniFi Pro Max, UXG, MikroTik CRS/CCR, Dell, Juniper, TP-Link, Netgear.
  Serveurs et stockage : Dell R240 → R660, HPE DL20/DL325/DL360 Gen11/DL385, Lenovo V2, Fujitsu, Cisco UCS,
  PowerVault ME5024, Synology RS822+, onduleurs APC SRT et Eaton 9PX, KVM Aten.
- Catalogue groupé par catégorie avec icônes ; cartes avec marque, profondeur, consommation et ports.
- Élévation : icône de catégorie et modèle à côté du nom, sélection et survol plus lisibles.
- Démo équipée de Cisco (Catalyst 9300/9200L, Nexus 93180YC-FX) en plus du reste.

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
