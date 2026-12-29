# Validation R2 — implémentation technique vérifiée

2026-11-06 : T034–T057 réalisées ; T058–T059 ouvertes. La fonctionnalité n’est pas déclarée clôturée : la recette réelle manque ; l’apparence R2 est approuvée par l’utilisateur. Les tâches et preuves R1 restent historiques, sans approbation des anciens candidats refusés.

Preuves : [environnement](environment.md), [activation](activation.md), [survol](hover.md), [réduction](reduced-motion.md), [accessibilité](accessibility.md), [rendu](rendering.md), [commandes et résultats](checks.md), [décisions candidates](design-decisions.md), [recette non exécutée](manual-wayland.md).

## Couverture actuelle

| Exigence/critère | Preuve technique ou porte encore ouverte |
| --- | --- |
| FR-001 | activation.md, hover.md |
| FR-002 | hover.md |
| FR-003 | activation.md |
| FR-004 | activation.md |
| FR-005 | activation.md, hover.md |
| FR-006 | design-decisions.md (approbation utilisateur obtenue) |
| FR-007 | reduced-motion.md |
| FR-008 | reduced-motion.md, hover.md |
| FR-009 | accessibility.md, rendering.md (recette native ouverte) |
| FR-010 | activation.md, reduced-motion.md |
| FR-011 | rendering.md, checks.md (revue artistique distincte) |
| FR-012 | accessibility.md (recette réelle ouverte) |
| FR-013 | activation.md, rendering.md |
| SC-001 | activation.md |
| SC-002 | activation.md |
| SC-003 | activation.md, hover.md |
| SC-004 | hover.md, reduced-motion.md |
| SC-005 | reduced-motion.md |
| SC-006 | rendering.md, design-decisions.md (approbation utilisateur obtenue) |
| SC-007 | activation.md |
| SC-008 | activation.md |
| SC-009 | activation.md, hover.md, rendering.md |

Les fichiers cités appartiennent à ce dossier. Une preuve technique n’efface pas les réserves artistiques et natives mentionnées. T056 est approuvée explicitement le 2026-11-06 ; le comparateur réexécuté ensuite pour T057 passe sans remplacement de référence. T059 reste ouverte jusqu’à la clôture effective des portes restantes.
