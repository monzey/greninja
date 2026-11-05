# Contrat technique de l'adaptation Iced

Ce document décrit le HOW propre à Rust/Iced. Le [contrat utilisateur](gallery.md) reste la référence portable.

## Frontière de bibliothèque

`milotic-iced` fournit les cinq composants et les fonctions communes de style, focus et mouvement effectivement requises. Les valeurs de Text Input, Switch et Slider appartiennent au consommateur et leurs modifications émettent des messages. Les pressions, hover et transitions visuelles vivent dans l'état de widget. L'application de galerie conserve catalogue, essais, compteurs et comparaison ; ils ne font pas partie de la bibliothèque publique.

Composer les widgets Iced existants ; ajouter de petits adaptateurs `Widget` pour les capacités manquantes de Button, Switch et Slider. Enregistrer leur état auprès des opérations `Focusable`, avec identifiant stable et limites réelles. Text Input garde son widget d'édition, ses opérations et son presse-papiers ; un adaptateur filtre l'enregistrement focusable du champ désactivé, car retirer on_input ne suffit pas à l'exclure de Tab. Panel compose un conteneur et ses enfants. Ne pas créer de moteur UI parallèle ni de fork du runtime.

## Événements et focus

- Un seul état de focus effectif. Le routage Tab/Maj+Tab utilise les opérations de traversée Iced ; les contrôles désactivés ne s'enregistrent pas comme focusables.
- Les adaptateurs traitent leurs touches seulement s'ils sont focalisés. Capturer les événements traités ; éviter qu'un raccourci global duplique un événement local ou vole les touches d'édition.
- L'adaptateur ne publie pas une deuxième action quand son enfant a déjà traité le clic. Si la composition ne permet pas cette garantie ou la désactivation réelle du Slider, remplacer uniquement le comportement concerné par un widget spécifique utilisant les primitives Iced, avec tests de transitions.
- Le transfert de focus rend visibles les bornes de la cible par opération de défilement. Ce mécanisme doit fonctionner pour les champs natifs et les contrôles adaptés, et préserver leur position de curseur.
- Les contrôles de navigation et de réglage de la galerie utilisent les mêmes composants adaptés. Privilégier des boutons et switches déjà couverts plutôt qu'introduire des menus dont le clavier resterait incomplet.

## Tokens en lecture seule

Charger `tokens/brand.tokens.json` embarqué à la compilation par `include_str!` ; lire via serde_json, hériter les types, résoudre récursivement les alias locaux, y compris dans les valeurs composites. Détecter référence absente, cycle, type inattendu ou unité non supportée. Pas de résolution réseau, de génération de code ni de fichier de thème dupliquant les valeurs. Une recompilation est nécessaire après modification de la source.

Conversion rem → unités logiques : racine de compatibilité de 16 unités logiques par rem, convention d'adaptation et non nouveau token de marque ; les facteurs d'échelle système/Iced s'appliquent ensuite une seule fois. Le filet px est adapté en trait physique d'un pixel selon le facteur effectif. Le lineHeight est relatif à la taille de texte. Conserver chemin sémantique et valeur résolue pour l'inspection.

Couleurs : calculer sRGB depuis OKLCH en conservant alpha ; l'objet hex existant sert à vérifier le repli, pas à effacer la transparence. Documenter les écarts d'arrondi et les couleurs hors gamut ; borner les canaux pour le rendu et signaler toute différence significative. Tests sur les neutres, accent transparent et couleurs d'état réelles. Aucun changement des valeurs source.

Charger explicitement Instrument Sans et IBM Plex Mono fournies par l'environnement Nix, avec graisses nécessaires ; fournir leurs chemins à l'application via variables déclarées dans devenv. Vérifier les familles chargées ; échec visible plutôt qu'un repli silencieux. Les licences restent dans les paquets de polices ; aucune police récupérée implicitement sur le réseau au lancement.

## Mouvement et portail

Module de transition limité aux valeurs nécessaires : interpolation à horloge monotone, inversion à partir de la valeur courante, courbe cubique évaluée depuis les quatre coefficients des tokens. Résoudre x(t)=progression avant de calculer y(t) ; ne pas remplacer par y(progression) ni une courbe prédéfinie approximative. Permettre le léger dépassement de la courbe direct dans les positions ; borner opacité/canaux, jamais modifier la valeur fonctionnelle hors bornes.

Demander le prochain redraw seulement pendant une transition active. Aucun timer permanent au repos, aucun délai avant publication d'une action. En réduction effective, passer immédiatement à la cible et annuler les redraws propres à la transition.

L'application utilise ashpd Settings pour lire et suivre reduced-motion, sans accès Hyprland. Exécuteur asynchrone Tokio commun avec Iced ; arrêt du flux à la fermeture. Une erreur de lecture ou de suivi produit l'état Unknown et un diagnostic, avec possibilité de nouvelle tentative. L'état système reste distinct du réglage local.

## Validation de l'adaptation

Tests ciblés des transitions clavier/pointeur et des événements doublés, focus désactivé, alias cycliques, conversions, courbes exactes aux bornes, inversion et priorité système. Tests de composants utilisant les événements Iced et opérations réelles, en plus des tests de logique pure. Validation graphique Linux exigée avant livraison : ces contrats ne constituent pas une preuve de fonctionnement exécuté.
