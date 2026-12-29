# Validation US3 — mouvement et portail

## Vérifié

- Tests de cubique résolvant x avant y, bornes exactes et inversion depuis la valeur visible.
- Dix inversions à horloge contrôlée aboutissent à la dernière cible sans rester actives.
- Réduction effective : les six combinaisons Unknown/NoPreference/Reduce × réglage local
  activé/désactivé sont vérifiées par tests.
- Les trois durées et les deux courbes sont sélectionnables au clavier ; cycle complet
  revenu aux rôles feedback et standard, réduction locale activée :
  captures/motion-controls.png.
- Les erreurs du flux, une nouvelle tentative et la libération de la source à l’annulation
  sont vérifiées avec un flux contrôlé.
- La préférence inconnue est réellement rendue avec le diagnostic du portail ; la galerie
  reste utilisable avec réduction effective.

## Limite de l’environnement lors de la première campagne

La commande réelle de lecture du portail Settings retourne :

```text
Call failed: Requested setting not found
```

Aucun réglage système n'a été modifié. La préférence Unknown impose la réduction selon
la spécification ; il n'existe pas de contournement qui la désactiverait silencieusement.

Le suivi réel de changements NoPreference/Reduce et la revue visuelle du mouvement normal
ne sont donc pas vérifiés sur ce bureau. Un test du widget avec Shell instrumenté vérifie une demande NextFrame pendant une
transition et Wait après stabilisation ; les deux courbes existantes sont consommées
exactement. Cette mesure est celle du widget, pas une mesure globale du compositeur. T033 était alors ouverte pour compléter ces preuves sur un portail compatible.

## Mise à jour du portail

Le blocage initial est résolu : le bureau expose maintenant NoPreference et Milotic
affiche une réduction effective false. Voir [la vérification du bureau](desktop-motion.md).
La revue exhaustive du mouvement reste à réaliser.

## Acceptation finale

Le 2026-11-05, l’utilisateur déclare la validation globale de la galerie et autorise
le commit. T033 est clôturée sur cette acceptation et les tests existants ; aucune
nouvelle mesure native de mouvement n’est attribuée à l’agent. Voir acceptance.md.
