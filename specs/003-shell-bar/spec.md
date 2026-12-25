# Feature Specification: Première barre du shell Milotic

**Feature Branch**: Aucune créée ; branche courante `master`.

**Created**: 2026-11-09

**Status**: Draft — prête pour planification

**Input**: Créer la première barre du shell Milotic pour Hyprland : lancement et arrêt explicites, barre supérieure Wayland réservant son espace, horloge, espaces de travail et changement par clic. Réutiliser Milotic ; séparer composition, surfaces et communication Hyprland ; gérer déconnexions et plusieurs écrans. Ne modifier aucune configuration ni démarrage automatique, ne remplacer aucun shell. Exclure notifications, lanceur, zone de notification et réglages rapides. Automatiser les compositions hors écran avec iced_test ; distinguer ces preuves de la recette manuelle Wayland/Hyprland.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Afficher et arrêter la barre (Priority: P1)

L’utilisateur lance volontairement le shell et consulte l’heure sans recouvrir ses fenêtres. Il peut arrêter le shell et retrouver l’espace disponible.

**Why this priority**: Une première surface réelle, utile et réversible constitue un usage autonome.

**Independent Test**: Composer une barre avec une heure simulée ; vérifier séparément le démarrage, la réservation d’espace et l’arrêt dans une session de recette dédiée.

**Acceptance Scenarios**:

1. **Given** une session compatible, **When** l’utilisateur lance le shell, **Then** une barre apparaît en haut de chaque écran actif avec l’heure locale, en heures et minutes.
2. **Given** une barre affichée, **When** une fenêtre est maximisée, **Then** son contenu reste hors de l’espace réservé.
3. **Given** le shell actif, **When** il est arrêté, **Then** toutes ses surfaces disparaissent et leur espace est libéré, sans changement de configuration persistante.
4. **Given** une application au premier plan, **When** la barre démarre ou actualise l’heure, **Then** l’application conserve le focus.

---

### User Story 2 - Consulter et changer d’espace (Priority: P2)

L’utilisateur identifie les espaces de son écran, repère l’espace actif et sélectionne celui qu’il veut rejoindre.

**Why this priority**: La barre devient un moyen de navigation quotidien.

**Independent Test**: Fournir des espaces simulés, vérifier leur représentation et la destination des actions ; confirmer séparément le changement réel avec Hyprland.

**Acceptance Scenarios**:

1. **Given** plusieurs espaces ordinaires associés à un écran, **When** sa barre apparaît, **Then** elle affiche leurs noms dans un ordre stable et distingue l’espace actif autrement que par la couleur seule.
2. **Given** un espace inactif, **When** il est cliqué, **Then** son activation est demandée et l’état affiché reflète ensuite la confirmation de Hyprland.
3. **Given** un changement depuis un autre outil, **When** Hyprland confirme l’espace actif, **Then** la barre s’actualise sans redémarrage.
4. **Given** une navigation clavier volontairement engagée dans la barre, **When** l’utilisateur parcourt puis active un espace, **Then** le focus est visible, l’action équivaut au clic et le retour aux applications reste possible sans piège clavier.

---

### User Story 3 - Supporter les changements de session (Priority: P3)

L’utilisateur conserve une barre compréhensible lors d’un changement d’écrans ou d’une perte de communication avec Hyprland.

**Why this priority**: Les événements courants de session ne doivent pas rendre la navigation trompeuse.

**Independent Test**: Simuler ajout et retrait d’écrans, déconnexion et reprise ; vérifier séparément les surfaces réelles dans la recette manuelle.

**Acceptance Scenarios**:

1. **Given** deux écrans, **When** leurs barres sont consultées, **Then** chacune montre les espaces et l’espace actif de son écran, avec la même heure locale.
2. **Given** le shell actif, **When** un écran est ajouté ou retiré, **Then** sa barre est créée ou supprimée sans doublon et les autres restent fonctionnelles.
3. **Given** une perte de communication, **When** les espaces ne peuvent plus être confirmés, **Then** leur indisponibilité est indiquée, leurs actions sont désactivées et l’horloge continue à fonctionner.
4. **Given** une communication indisponible, **When** elle revient, **Then** les espaces et leur état sont rechargés automatiquement.

### Edge Cases

- Session d’affichage absente ou incompatible : sortie avec diagnostic exploitable, sans processus résiduel ni modification de configuration.
- Hyprland indisponible au lancement : barre et horloge disponibles si l’affichage le permet, navigation indisponible et reprise automatique.
- Aucun écran actif : aucune surface ; création des barres lorsque des écrans deviennent disponibles.
- Nom long ou écran étroit : troncature identifiable, nom complet accessible, horloge conservée et tous les espaces atteignables.
- Espace supprimé avant activation ou commande refusée : aucun état actif inventé ; actualisation et indication de l’échec.
- Changement d’heure, de fuseau ou sortie de veille : recalcul de l’heure locale courante.
- Échelles différentes : texte, focus et actions lisibles sans chevauchement à 100 % et 200 %.
- Barre existante : respecter les réservations du compositeur sans fermer ni reconfigurer cette barre. La recette de référence utilise une session dédiée sans barre concurrente.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Le shell DOIT permettre un lancement et un arrêt explicites, sans modifier de configuration système, de shell existant ou de démarrage automatique.
- **FR-002**: Chaque instance DOIT afficher une seule barre en haut de chaque écran actif, réserver son espace et le libérer à la fermeture.
- **FR-003**: L’horloge DOIT afficher l’heure locale au format 24 heures, heures et minutes, suivre les changements de minute et se corriger après changement d’heure ou veille.
- **FR-004**: Chaque barre DOIT présenter les espaces ordinaires existants de son écran, triés par numéro croissant, puis par adresse pour les espaces nommés, avec leur nom et l’espace actif confirmé, identifiable sans couleur seule.
- **FR-005**: L’activation d’un espace DOIT être possible par clic et clavier ; seul un état confirmé par Hyprland DOIT apparaître comme actif. Un refus DOIT être signalé sans interrompre le shell.
- **FR-006**: Les changements externes d’espaces et d’écrans DOIVENT être reflétés sans redémarrage, doublon ni surface orpheline.
- **FR-007**: L’indisponibilité de Hyprland DOIT être signalée, désactiver les actions dépendantes et laisser fonctionner l’heure ; la reprise et le rechargement des données DOIVENT être automatiques.
- **FR-008**: Le démarrage et les actualisations passives NE DOIVENT PAS voler le focus. La navigation clavier DOIT pouvoir être engagée explicitement, suivre un ordre cohérent, afficher le focus et permettre de revenir aux applications.
- **FR-009**: Les contrôles DOIVENT exposer noms, rôles et états aux technologies d’assistance, y compris l’espace actif et l’indisponibilité. Les limites constatées DOIVENT être documentées ; le report propre à la galerie ne s’applique pas ici.
- **FR-010**: La présentation DOIT réutiliser composants et tokens Milotic, rester utilisable à 100 % et 200 %, et respecter la réduction du mouvement. Une préférence inconnue impose le mouvement réduit.
- **FR-011**: Composition visuelle, cycle de vie des surfaces et communication Hyprland DOIVENT rester séparés. Les composants réutilisables Milotic NE DOIVENT PAS dépendre du shell ou de Hyprland.
- **FR-012**: Un lancement impossible DOIT produire un diagnostic distinguant une session d’affichage inaccessible de l’indisponibilité des espaces.
- **FR-013**: Cette version exclut notifications, lanceur, zone de notification, réglages rapides, espaces spéciaux et création d’espaces vides depuis la barre.

### Key Entities *(include if feature involves data)*

- **Écran** : identité de sortie, disponibilité et échelle ; associé à une barre tant qu’il est actif.
- **Barre** : surface supérieure, écran associé, réservation d’espace et état de navigation.
- **Espace de travail** : identité numérotée ou adresse nommée, nom, écran associé et état actif confirmé.
- **Connexion** : disponibilité déterminant la validité des données et des actions.
- **Heure locale** : valeur courante commune aux horloges, sans historique conservé.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Dans une session de référence à un puis deux écrans, les barres et l’heure apparaissent en moins de 3 secondes après lancement ; l’arrêt restitue l’espace en moins de 2 secondes.
- **SC-002**: Pour 20 changements d’espace, dont 10 depuis la barre et 10 externes, les barres reflètent chaque état confirmé en moins d’une seconde sans fausse indication d’espace actif.
- **SC-003**: Dix cycles d’ajout et retrait d’un second écran ne laissent aucun doublon ni barre résiduelle ; l’affichage se stabilise en moins de 3 secondes après chaque événement.
- **SC-004**: Une interruption de communication de 30 secondes, démarrée entre les secondes 40 et 45 d’une minute afin de traverser son changement, désactive visiblement la navigation en moins de 3 secondes ; l’horloge continue à suivre les minutes et la navigation reprend en moins de 5 secondes après rétablissement.
- **SC-005**: Tous les espaces sont atteignables et activables au clavier avec focus visible et sortie possible ; noms, rôles et états sont vérifiés avec les technologies d’assistance de la session de référence.
- **SC-006**: Aux largeurs logiques 640 et 1920, à 100 % et 200 %, heure et actions restent utilisables sans chevauchement ; l’état actif reste identifiable sans animation ni couleur seule.
- **SC-007**: Aucun scénario de lancement, reconnexion ou arrêt ne modifie les fichiers de configuration système, du shell existant ou du démarrage automatique.

## Assumptions

- Hypothèse d’identité corrigée à l’implémentation : Hyprland récent peut exposer une adresse sans ID numérique pour les espaces nommés. Les espaces numérotés restent triés numériquement, suivis des espaces nommés triés par adresse ; leur libellé peut changer sans changer leur identité.

- Choix par défaut : une barre par écran actif, limitée aux espaces ordinaires existants de cet écran ; espaces spéciaux hors périmètre.
- Horloge locale au format 24 heures sans secondes, calendrier ni réglage de format pour cette version.
- La session de référence est Linux/Wayland sous Hyprland. Le besoin explicite de cette première surface justifie l’introduction de Layer Shell prévue par la constitution, sans élargir les fonctions de Milotic.
- Un lancement correspond à une instance ; la gestion de plusieurs instances simultanées n’est pas une fonctionnalité de cette version.
- Backend, engagement clavier, reprise de connexion et accessibilité effective seront étudiés au plan. Une limitation bloquant une exigence doit être résolue ou soumise à décision explicite avant acceptation.

### Sources de référence

- [Constitution](../../.specify/memory/constitution.md), notamment accessibilité, séparation des contrats et justification d’une surface dédiée.
- [Direction artistique](../../.agents/skills/brand-director/references/art-direction.md), [contrat de tokens](../../.agents/skills/brand-director/references/token-contract.md), [tokens existants](../../tokens/brand.tokens.json). Rôles concernés : `color.surface`, `color.text`, `space`, `radius`, `border`, `motion`. Le plan identifiera les alias applicables sans dupliquer leurs valeurs ; tout rôle manquant restera une décision explicite à résoudre avant intégration.
- [État initial du shell](../../shell/README.md) : composition hors écran sans exécutable ni connexion au bureau.

### Stratégie de validation imposée

- Automatiser compositions et interactions dans `shell/tests/` avec `iced_test`, données et horloge simulées, sans connexion au bureau personnel.
- Fixer rendu, polices, viewport et échelle des contrôles visuels. Captures candidates sous `target/`, sans les présenter comme références approuvées.
- Réserver surfaces réelles, réservation d’espace, focus Wayland, communication Hyprland, écrans physiques et technologies d’assistance à une recette manuelle explicitement déclenchée dans une session dédiée.
- Le plan reliera chaque exigence à ses preuves automatisées ou manuelles et signalera les contrôles non exécutés. Les tests hors écran ne prouvent pas l’intégration au bureau ; cette spécification n’autorise pas à piloter le bureau personnel.
