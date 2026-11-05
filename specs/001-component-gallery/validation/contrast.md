# Mesures de contraste

Calcul à partir des composantes OKLCH de la source ; ratios non arrondis utilisés pour la décision.

| Premier plan | Fond | Ratio | Seuil applicable | Résultat |
| --- | --- | --- | --- | --- |
| `color.text.primary` | `color.canvas.default` | 11.8673:1 | 4.5:1 | réussi |
| `color.text.primary` | `color.surface.default` | 9.1912:1 | 4.5:1 | réussi |
| `color.text.primary` | `color.surface.raised` | 6.8782:1 | 4.5:1 | réussi |
| `color.text.muted` | `color.canvas.default` | 8.0801:1 | 4.5:1 | réussi |
| `color.text.muted` | `color.surface.default` | 6.2580:1 | 4.5:1 | réussi |
| `color.text.muted` | `color.surface.raised` | 4.6832:1 | 4.5:1 | réussi |
| `color.accent.default` | `color.canvas.default` | 8.0434:1 | 3.0:1 | réussi |
| `color.accent.default` | `color.surface.default` | 6.2296:1 | 3.0:1 | réussi |
| `color.accent.default` | `color.surface.raised` | 4.6619:1 | 3.0:1 | réussi |
| `color.contour.default` | `color.canvas.default` | 3.1377:1 | 3.0:1 | réussi |
| `color.contour.default` | `color.surface.default` | 2.4302:1 | 3.0:1 | sous le seuil si essentiel |
| `color.contour.default` | `color.surface.raised` | 1.8186:1 | 3.0:1 | sous le seuil si essentiel |
| `color.etat.erreur` | `color.canvas.default` | 7.7705:1 | 4.5:1 | réussi |
| `color.etat.erreur` | `color.surface.default` | 6.0182:1 | 4.5:1 | réussi |
| `color.etat.erreur` | `color.surface.raised` | 4.5037:1 | 4.5:1 | réussi |

## États interactifs composés — recette du 2026-11-05

L’overlay `color.accent.quiet` est dessiné sur le contrôle, y compris son texte.
Mesures après composition sur les deux couleurs, à l’alpha maximal 0,16 de l’appui :

| Indicateur ou texte | Fond | Ratio après overlay | Seuil | Résultat |
| --- | --- | --- | --- | --- |
| text.primary | canvas | 7.81472 | 4.5 | réussi |
| text.primary | surface.default | 6.19546 | 4.5 | réussi |
| text.primary | surface.raised | 4.86538 | 4.5 | réussi |
| contour.strong | canvas | 5.63942 | 3 | réussi |
| contour.strong | surface.default | 4.47090 | 3 | réussi |
| contour.strong | surface.raised | 3.51106 | 3 | réussi |
| contour.default | canvas | 2.59752 | 3 si essentiel | rejeté pour la poignée Switch |

Le rail du Slider et le repère du Switch utilisent désormais le contour fort pour
préserver le contraste fonctionnel. Les textes muted informatifs et les erreurs
restent hors de cet overlay ; les contenus disabled ne sont pas teintés et ne
sont pas soumis à un seuil numérique. Le contour discret des cartes est décoratif.
Les états intermédiaires de l’overlay sont bornés entre alpha 0 et 0,16, y compris
avec la courbe direct. Aucun token de marque n’a été modifié.
