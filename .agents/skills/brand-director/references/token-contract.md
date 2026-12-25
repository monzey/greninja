# Contrat de tokens

Source unique : `tokens/brand.tokens.json`.

Format : [Design Tokens Format Module 2025.10](https://www.designtokens.org/TR/2025.10/format/). Couleur : [Color Module 2025.10](https://www.designtokens.org/TR/2025.10/color/).

Le fichier commence par `"$schema": "https://www.designtokens.org/schemas/2025.10/format.json"`.

## Couches

Dans ce document :

- Un primitif a une valeur littérale. Il n'alias rien.
- Un sémantique a pour `$value` un alias `{chemin.du.token}`. Il n'a pas de littéral.
- Un token sous `component` alias un sémantique, jamais un primitif. Il n'existe que si la décision est vraie pour ce composant et fausse pour le rôle en général.

Les alias restent dans ce document, donc ils se résolvent sans resolver. On ne coupe le fichier qu'au deuxième mode (sombre, autre marque). Avant de couper, lire le [Resolver Module 2025.10](https://www.designtokens.org/TR/2025.10/resolver/) et suivre son schéma.

Les primitifs sont écrits avant les alias. Un groupe n'est créé qu'avec son premier token.

## Noms

Minuscules, `[a-z0-9-]`. Le chemin vient des groupes. Le point sépare l'alias, il n'entre pas dans un nom. Un nom ne commence pas par `$` et ne contient ni `{` ni `}`.

`$type` est posé sur le groupe le plus bas dont tous les tokens partagent le type.

Les rôles viennent de `art-direction.md`. Chemin : `{domaine}.{rôle}.{modificateur}`.

Les littéraux de couleur vivent sous `color.ramp`, pour laisser les noms de rôles libres à côté (`color.text.primary` alias `{color.ramp.ink}`). Même idée pour les autres échelles : `space.scale.2`, puis `space.inset.m` qui l'alias.

Aucun nom ne porte une techno (`css`, `tailwind`, `ios`, `android`, `flutter`).

## Valeurs

La couleur s'écrit en `oklch`, avec `alpha` (0 à 1) et un `hex` de repli calculé depuis les composantes. Les composantes suivent l'intervalle du color module. L'objet noir ci-dessous montre la forme, pas une couleur de marque.

```json
{
  "color": {
    "$type": "color",
    "ramp": {
      "ink": {
        "$value": {
          "colorSpace": "oklch",
          "components": [0, 0, 0],
          "alpha": 1,
          "hex": "#000000"
        }
      }
    },
    "text": {
      "primary": {
        "$value": "{color.ramp.ink}",
        "$description": "Texte courant sur le canvas."
      }
    }
  }
}
```

Dimension : `{ "value": 1, "unit": "rem" }`. L'unité `px` est réservée aux filets physiques : 1, 2, 3 et 4.
Durée : `{ "value": 200, "unit": "ms" }`.
`fontWeight` : un nombre de 1 à 1000.
`fontFamily` : une chaîne, ou une liste de repli.
`lineHeight` dans une typography : un `number` sans unité.

Les autres types suivent le format module. Pas de hex nu, pas de `"16px"`, pas de clé `value` ou `type` sans `$`.

## Description et échelles

Tout sémantique et tout token de composant a un `$description` : le rôle, une phrase.
Un primitif n'a un `$description` que si son nom ne dit pas sa place dans l'échelle.

Une échelle par sujet : espace, taille de texte, rayon, graisse. Un sémantique choisit un cran. Une valeur hors échelle est un nouveau cran, justifié dans la direction.
