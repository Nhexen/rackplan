# Format des fiches matériel (`assets/catalog/*.json`)

Chaque fichier contient un tableau JSON de modèles. Les fiches sont embarquées dans l'exécutable à la
compilation et s'ajoutent aux modèles génériques.

## Repère

Toutes les cotes sont en **millimètres**, dans le repère de la face **vue de face** (y compris la face
arrière, vue depuis l'arrière de la baie) :

- origine en haut à gauche, `x` vers la droite, `y` vers le bas ;
- largeur 482,6 mm (19" oreilles comprises) : oreilles de 0 à 16,3 et de 466,3 à 482,6 ;
- hauteur `u × 44,45` mm ;
- à l'arrière, le corps de l'appareil occupe x ≈ 21,3 → 461,3 (pas d'oreilles).

Un élément ne doit jamais sortir de sa face.

## Modèle

```json
{
  "key": "dell-r710",
  "brand": "Dell",
  "model": "PowerEdge R710",
  "category": "Server",
  "u": 2,
  "depth_mm": 680,
  "power_w": 570,
  "colors": { "panel": "#2b2d31", "body": "#6b6e73" },
  "front": [ ... ],
  "rear":  [ ... ],
  "sources": ["https://…"],
  "notes": "Variante 6 × 3,5\" ; existe aussi en 8 × 2,5\"."
}
```

- `key` : identifiant stable en kebab-case, préfixé par la marque. **Ne jamais renommer une clé publiée**
  (elle est enregistrée dans les projets).
- `category` : `Server`, `Storage`, `Network`, `Security`, `Power`, `Patch`, `Passive`, `Other`.
- `power_w` : consommation typique, pas la puissance des alimentations.
- `colors.panel` : façade ; `colors.body` : capot et arrière.

## Éléments

Chaque élément a un champ `t` (type). Couleurs en `#rrggbb`.

| `t` | Champs | Rendu |
|---|---|---|
| `rect` | `x y w h fill [stroke]` | aplat (bandeau, cache, poignée, logo neutre) |
| `vents` | `x y w h` | grille d'aération |
| `bays` | `x y w h cols rows [orientation]` | grille de baies disque remplissant la zone ; `orientation` = `vertical` (2,5" debout) ou `horizontal` |
| `ports` | `kind x y cols rows pitch_x pitch_y w h name [first] [numbering] [group_every group_gap]` | grille de ports |
| `port` | `kind x y w h name` | port isolé |
| `psu` | `x y w h name` | alimentation enfichable avec prise C14 (crée un port `PowerIn`) |
| `led` | `x y [color]` | voyant |
| `lcd` | `x y w h` | écran |
| `text` | `x y text [size]` | sérigraphie (nom de gamme, numéros) ; **pas de logo** |

### Rôle (facultatif)

`role` précise la fonction quand la catégorie ne suffit pas : `router`, `firewall`, `core-switch`,
`access-switch`, `patch`, `fiber`, `host`, `kvm`, `pdu`, `ups`, `shelf`, `blank`, `cable-manager`, `other`.
Sans lui, RackPlan le déduit : switch majoritairement SFP/QSFP → cœur, sinon accès ; `Security` → pare-feu ;
`Power` de 2U et plus → onduleur, sinon PDU ; `Server`/`Storage` → hôte. Il pilote le câblage automatique,
le nommage (CS, SW, RT, PDU, UPS…) et le schéma logique.

### Ports

- `kind` : `rj45`, `sfp` (SFP/SFP+/SFP28), `qsfp` (QSFP+/QSFP28), `lc` (fibre), `console`, `mgmt`
  (iDRAC, iLO, XCC, IPMI, port d'admin), `c13` (prise de PDU/onduleur), `c14` (entrée secteur hors `psu`).
- `name` : gabarit, `{n}` est remplacé par le numéro (`"Gi1/0/{n}"`, `"Port {n}"`).
- `first` : premier numéro (1 par défaut).
- `numbering` : `odd-top` (1 en haut, 2 en bas, 3 en haut…, convention des switches, `rows` = 2) ou `row`
  (ligne par ligne, par défaut).
- `group_every` / `group_gap` : espace supplémentaire toutes les N **colonnes** de la grille (avec `odd-top` sur 2 rangées, 6 colonnes = 12 ports).
- Tailles usuelles : RJ45 ≈ 12 × 13 au pas de 14,5–16 ; SFP ≈ 14,5 × 11 au pas de 17 ; QSFP ≈ 21 × 11,5.

Les noms de ports doivent être uniques dans un modèle.
