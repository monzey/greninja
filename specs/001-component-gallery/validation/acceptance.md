# Recette d’acceptation — première galerie

**État : accepté par l’utilisateur le 2026-11-05, prêt pour commit.**

L’utilisateur a approuvé les dix images (« toutes les images sont bonnes »), puis
confirmé l’acceptation globale : « tout est validé pour moi on peut commit ».
Cette dernière déclaration constitue la validation manuelle utilisateur. Elle ne
constitue pas une nouvelle exécution des contrôles par l’agent ni un journal manuel
pas à pas. T033/T035 sont clôturées sur cette acceptation et les preuves existantes.

| Critère | Preuves exécutées et acceptation |
| --- | --- |
| SC-001 | Cinq composants ; tests de widgets, quatre parcours E2E et observations natives ciblées ; acceptation utilisateur |
| SC-002 | Comparaison, candidats et références ; parcours E2E et relevé us2.md ; acceptation utilisateur |
| SC-003 | Clavier/focus, remise en vue, activation et désactivation ; tests et relevé us4.md ; acceptation utilisateur |
| SC-004 | Courbes, dix inversions, réduction pendant transition et repos du widget vérifiés par tests ; portail débloqué ; acceptation manuelle utilisateur |
| SC-005 | Indépendance, reset et reconstruction vérifiés ; sources de marque inchangées |
| SC-006 | Dix images à 100 %/200 % approuvées puis comparaison automatisée réussie ; mesures de contraste et contexte Linux consignés ; acceptation utilisateur |

## Vérifications de l’agent

- **28 tests réussis, aucun ignoré**, dont quatre E2E et la comparaison exacte des
  dix références approuvées. Voir [headless.md](headless.md).
- Formatage et Clippy vérifiés ; dépendances verrouillées.
- Références approuvées et empreintes sous `milotic/apps/component-gallery/tests/visual/`.
- Le portail exposant désormais NoPreference a été observé dans la galerie ;
  voir [desktop-motion.md](desktop-motion.md).
- Contexte réel de rendu : [environment.md](environment.md).

## Portée des preuves

Les captures couvrent les cinq vues focalisées aux deux échelles, pas une matrice
cartésienne automatisée de tous les candidats/états. La campagne native automatisée
interrompue n’est pas reprise comme une réussite. Les relevés us1–us4 conservent les
observations et limites de leur campagne ; l’acceptation finale est celle déclarée
par l’utilisateur. Aucune nouvelle mesure globale du compositeur/GPU n’a été faite.
Les demandes de redraw du widget sont instrumentées dans les tests ciblés.

Les lecteurs d’écran et l’exposition aux technologies d’assistance restent reportés
pour cette première version ; cette exclusion n’est pas un résultat de test réussi.
Les associations artistiques restent expérimentales, même si les rendus de cette
version sont approuvés. Aucun pilotage supplémentaire du bureau n’est requis pour ce commit.
