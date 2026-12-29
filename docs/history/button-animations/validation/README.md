> Suivi R2 : [preuves actuelles](r2/README.md). Les résultats ci-dessous retracent R1 ; ils ne valident pas la nouvelle diffusion. Les anciens candidats restent refusés.

# État des preuves — Button animé

Date : 2026-11-06. Code des animations et pont accessible Linux implémentés et vérifiés hors écran. La fonctionnalité n’est pas déclarée entièrement terminée : approbation artistique et recette manuelle restent ouvertes.

## Preuves

- [Environnement](environment.md) : devenv, versions et dépendances verrouillées ; 26 paquets ajoutés pour l’accès natif, aucune version existante supprimée.
- [Activation](activation.md) : message immédiat, centrage, renouvellements et identité.
- [Survol](hover.md) : localisation, interruptions, géométrie et repos.
- [Réduction](reduced-motion.md) : application immédiate, profils et préférences injectées.
- [Accessibilité](accessibility.md) : opérations, schéma et transport AT-SPI isolé ; limites d’une recette lecteur d’écran non effectuée.
- [Rendu](rendering.md) : tiny-skia et wgpu déterministes, références préservées.
- [Contrôles](checks.md) : commandes réussies et limites ; [décisions visuelles](design-decisions.md) encore candidates.
- [Recette Wayland](manual-wayland.md) : non exécutée.

## Couverture actuelle

| Exigences / critères | Preuves | Statut |
| --- | --- | --- |
| FR-001 à FR-005 ; SC-001 à SC-003 | Activation, survol, tests d’enveloppe et événements réels | Vérifiés hors écran |
| FR-006 | Sources/tokens existants, opacité plafonnée par contraste, décisions candidates tracées | Vérification technique faite ; approbation artistique ouverte |
| FR-007 / FR-008 ; SC-004 / SC-005 | Réduction, NextFrame→Wait, stabilité pendant une seconde | Vérifiés hors écran ; portail réel non testé |
| FR-009 ; SC-006 | Contraste, focus, navigation, layout, captures 100/200 %, corpus existant | Contrôles hors écran réussis ; revue artistique et confort natif ouverts |
| FR-010 ; SC-007 | Deux instances, suppression/remplacement d’identité, annulations | Vérifiés hors écran |
| FR-011 | Exemples existants réutilisés, captures candidates, guides et journaux | Preuves produites, statuts distingués |
| FR-012 | Nom/rôle/focus/disabled/actions sur schéma et bus isolé | Pont Button vérifié ; lecteur d’écran réel/Wayland non testé |

Les coches de journal de réalisation désignent les contrôles réellement exécutés. Aucun fichier de référence ni token approuvé n’a été créé ou remplacé. Les limites ci-dessus ne sont pas des dérogations à la constitution.
