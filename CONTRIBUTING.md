# Contribuer

- Une branche courte par sujet (`feat/…`, `fix/…`), fusionnée en squash dans `main` par pull request.
- Messages de commit en [Conventional Commits](https://www.conventionalcommits.org/fr/), en français :
  `feat(cablage): …`, `fix(3d): …`, `docs: …`.
- Avant de pousser : `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, `cargo test`.
- Les clés de modèles du catalogue (`switch-24`, `server-1u`…) sont enregistrées dans les projets : ne jamais
  renommer une clé existante, en ajouter une nouvelle.
- Versions : `version` de `Cargo.toml`, entrée dans `CHANGELOG.md`, tag `vX.Y.Z`.
