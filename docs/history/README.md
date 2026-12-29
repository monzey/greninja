# Contrats et preuves historiques

Les dossiers conservent le contexte des décisions, les mesures et les captures
d’origine. Certaines recettes décrivent Milotic et des prototypes retirés. Les
règles de travail actuelles figurent dans [AGENTS.md](../../AGENTS.md). Les
références d’intégration de Greninja sont les lots de [design](../design/) et le
[catalogue](../../shell/README.md#catalogue-interactif).

## Contrats à conserver

Les matrices d’exigences couvrent [la galerie](component-gallery/requirements.md),
[les effets de bouton](button-animations/requirements.md) et
[les surfaces par sortie](shell-bar/requirements.md). Les révisions précédentes,
les hypothèses et mesures datées servent à interpréter les preuves originales.


- Dans la [galerie](component-gallery/contracts/gallery.md), nommer chaque
  variante, afficher son résultat, permettre la comparaison et réinitialiser
  localement. Pour les contrôles applicables, conserver Tab et Maj+Tab, focus
  visible et défilement au focus, valeurs pendant la désactivation, erreur en
  texte, annulation sur perte de focus, édition et sélection natives. Tester les
  bornes, le pas et l’activation au clavier. Vérifier 4,5:1 pour le texte courant,
  3:1 pour le grand texte et les repères fonctionnels.
- Pour le [bouton](button-animations/contracts/button-motion.md), une activation
  valide produit immédiatement une seule action. Le survol suit le pointeur, la
  diffusion part du relâchement ou du centre au clavier. Les interruptions
  conservent la continuité, les instances restent indépendantes et la mémoire
  bornée. Tester répétition, annulation, défilement, changement d’identité,
  désactivation, réduction en cours et arrêt des images au repos. Les anciens
  essais visuels restent des candidats de la galerie historique.
- Pour la [barre](shell-bar/contracts/bar-ui.md), séparer présentation, surfaces
  et [transport Hyprland](shell-bar/contracts/hyprland-adapter.md). Réserver et
  libérer l’espace par sortie, traiter branchement et retrait, horloge locale,
  état dégradé et reconnexion. Trier les espaces ordinaires et conserver leur
  identité. Seule la confirmation du compositeur change l’état actif. Préserver
  le focus pendant les actualisations passives et le restituer après interaction.
  Couvrir noms, rôles, états, actions, erreurs et arrêt dans les
  [tests d’intégration](../../shell/tests/). Les contrôles privés du transport
  ont une portée distincte de la [recette Wayland](shell-bar/validation/manual-wayland.md).

Les décisions de mise en œuvre et leurs limites sont consultables par lot dans
les dossiers de validation de la [galerie](component-gallery/validation/),
du [bouton](button-animations/validation/) et de la [barre](shell-bar/validation/).
