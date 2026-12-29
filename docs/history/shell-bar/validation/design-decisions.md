# Revue de composition — 2026-11-11

Sources : direction artistique et contrat de tokens brand-director, `tokens/brand.tokens.json`. Barre utilitaire sobre, typographie Instrument Sans, accent réservé aux interactions. Aucun nouveau rôle ni token introduit ; les alias existants sont résolus par `Design` depuis leur chemin sémantique, sans duplication de valeurs primitives.

| Rôle | Chemin utilisé |
| --- | --- |
| Surface et horloge opaque | color.surface.default |
| Texte et état indisponible | color.text.primary / color.text.muted |
| Focus et poignée de défilement | color.accent.default |
| Refus | color.etat.erreur |
| Espacement et rail | space.compact / space.micro |
| Arrondi et contour | radius.compact / border.width.hairline |
| Libellés et hauteur calculée | font.label |

Boutons Milotic partagés ; état actif signalé par le texte « actif », nom accessible complet, infobulle au survol et nom complet au focus. La limite de 24 caractères est une politique de contenu. La hauteur découle de la police, de l’interligne et des espaces.

Revue des candidats finaux consignée dans headless.md. La protection opaque de l’horloge corrige un débordement observé ; les styles de rail et d’infobulle utilisent les rôles existants. Aucun écart nécessitant un nouveau rôle constaté. Cette revue de code et de captures ne constitue pas une approbation artistique de l’utilisateur. Aucun token ni référence visuelle de galerie modifié.
