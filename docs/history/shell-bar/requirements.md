# Barre et espaces

Contrat historique. Les identifiants relient les scénarios aux preuves du dossier de validation.

## Comportements

- FR-001 · Le shell doit permettre un lancement et un arrêt explicites, sans modifier de configuration système, de shell existant ou de démarrage automatique.
- FR-002 · Chaque instance doit afficher une seule barre en haut de chaque écran actif, réserver son espace et le libérer à la fermeture.
- FR-003 · L’horloge doit afficher l’heure locale au format 24 heures, heures et minutes, suivre les changements de minute et se corriger après changement d’heure ou veille.
- FR-004 · Chaque barre doit présenter les espaces ordinaires existants de son écran, triés par numéro croissant, puis par adresse pour les espaces nommés, avec leur nom et l’espace actif confirmé, identifiable sans couleur seule.
- FR-005 · L’activation d’un espace doit être possible par clic et clavier ; seul un état confirmé par Hyprland doit apparaître comme actif. Un refus doit être signalé sans interrompre le shell.
- FR-006 · Les changements externes d’espaces et d’écrans doivent être reflétés sans redémarrage, doublon ni surface orpheline.
- FR-007 · L’indisponibilité de Hyprland doit être signalée, désactiver les actions dépendantes et laisser fonctionner l’heure ; la reprise et le rechargement des données doivent être automatiques.
- FR-008 · Le démarrage et les actualisations passives NE doivent PAS voler le focus. La navigation clavier doit pouvoir être engagée explicitement, suivre un ordre cohérent, afficher le focus et permettre de revenir aux applications.
- FR-009 · Les contrôles doivent exposer noms, rôles et états aux technologies d’assistance, y compris l’espace actif et l’indisponibilité. Les limites constatées doivent être documentées ; le report propre à la galerie ne s’applique pas ici.
- FR-010 · La présentation doit réutiliser composants et tokens Milotic, rester utilisable à 100 % et 200 %, et respecter la réduction du mouvement. Une préférence inconnue impose le mouvement réduit.
- FR-011 · Composition visuelle, cycle de vie des surfaces et communication Hyprland doivent rester séparés. Les composants réutilisables Milotic NE doivent PAS dépendre du shell ou de Hyprland.
- FR-012 · Un lancement impossible doit produire un diagnostic distinguant une session d’affichage inaccessible de l’indisponibilité des espaces.
- FR-013 · Cette version exclut notifications, lanceur, zone de notification, réglages rapides, espaces spéciaux et création d’espaces vides depuis la barre.

## Critères de recette

- SC-001 · Dans une session de référence à un puis deux écrans, les barres et l’heure apparaissent en moins de 3 secondes après lancement ; l’arrêt restitue l’espace en moins de 2 secondes.
- SC-002 · Pour 20 changements d’espace, dont 10 depuis la barre et 10 externes, les barres reflètent chaque état confirmé en moins d’une seconde sans fausse indication d’espace actif.
- SC-003 · Dix cycles d’ajout et retrait d’un second écran ne laissent aucun doublon ni barre résiduelle ; l’affichage se stabilise en moins de 3 secondes après chaque événement.
- SC-004 · Une interruption de communication de 30 secondes, démarrée entre les secondes 40 et 45 d’une minute afin de traverser son changement, désactive visiblement la navigation en moins de 3 secondes ; l’horloge continue à suivre les minutes et la navigation reprend en moins de 5 secondes après rétablissement.
- SC-005 · Tous les espaces sont atteignables et activables au clavier avec focus visible et sortie possible ; noms, rôles et états sont vérifiés avec les technologies d’assistance de la session de référence.
- SC-006 · Aux largeurs logiques 640 et 1920, à 100 % et 200 %, heure et actions restent utilisables sans chevauchement ; l’état actif reste identifiable sans animation ni couleur seule.
- SC-007 · Aucun scénario de lancement, reconnexion ou arrêt ne modifie les fichiers de configuration système, du shell existant ou du démarrage automatique.
