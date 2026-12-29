# Vérifications R2 — 2026-11-06

État final : commandes ci-dessous terminées avec code 0 dans devenv et dépendances verrouillées.

```sh
devenv shell -- cargo fmt --all -- --check
devenv shell -- cargo clippy --locked --workspace --all-targets -- -D warnings
devenv shell -- cargo test --locked --workspace --all-targets
```

La passe complète contient 57 noms de tests distincts réussis ; les workers isolés réimpriment certains résultats, qui ne sont pas recomptés. Elle couvre le composant, les calculs de diffusion et pixels réels, les parcours de galerie, les références visuelles, les paramètres système injectés, les opérations accessibles et leur transport sur bus privé, les autres contrôles et Aurora. Aucun test ignoré signalé dans cette passe.

Logs exacts : `target/button-motion-r2-candidates/checks-final.log` et `clippy-final.log`. Le premier échec R2 attendu sur comportement R1 est relaté dans [activation.md](activation.md). Les erreurs intermédiaires de fixture/import et l’avertissement Clippy ont été corrigés avant cette passe. La correction d’orientation du gradient a motivé une nouvelle passe complète et la régénération des candidats.

`sha256sum -c SHA256SUMS` exécuté dans `milotic/apps/component-gallery/tests/visual/` : dix références OK. Aucun changement dans ce dossier. Le comparateur des références et le générateur déterministe de galerie passent.

Matrices R2 : 112 PNG/APNG au total, deux moteurs et deux échelles. Temps complet encodage compris : tiny-skia environ 113,50 s ; wgpu environ 10,26 s. Ce ne sont pas des temps par image interactive ni une validation de fluidité native.

Approbation artistique obtenue explicitement le 2026-11-06. Aucun remplacement de référence nécessaire. Restent ouverts : recette réelle Linux/Wayland/portail/lecteur d’écran et consolidation de clôture. Aucun test de bureau exécuté. La réussite technique ne vaut pas approbation artistique ni accessibilité intégrale attestée.

Après approbation utilisateur : `devenv shell -- cargo test --locked -p component-gallery --test gallery_visual compare_approved_visual_references` exécuté de nouveau, code 0, environ 7,82 s. T057 réalisée sans remplacement de référence.
