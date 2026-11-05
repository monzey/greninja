# Milotic Constitution

## Core Principles

### I. Autorité des sources visuelles

Toute décision visuelle DOIT respecter les règles de
[brand-director](../../.agents/skills/brand-director/SKILL.md).
La [direction artistique](../../.agents/skills/brand-director/references/art-direction.md)
est la source de vérité des faits de marque ; le
[contrat de tokens](../../.agents/skills/brand-director/references/token-contract.md)
est celle des règles de format ; les [tokens existants](../../tokens/brand.tokens.json)
portent les valeurs et alias de design. Les spécifications DOIVENT référencer ces fichiers
et les chemins de tokens pertinents plutôt que dupliquer leur contenu.
Toute contradiction DOIT être documentée et résolue dans la source concernée, sans décision
visuelle implicite dans une implémentation.

### II. Contrats natifs, multiplateformes et indépendants des frameworks

Milotic est un design system natif et multiplateforme. Les spécifications des composants
DOIVENT décrire leur rôle, leurs états, leurs interactions, leur accessibilité et leurs
critères d'acceptation sans dépendre d'un framework. Rust et Iced constituent la première
implémentation ; leurs types et mécanismes DOIVENT rester dans la documentation et le code
propres à cette implémentation. Toute adaptation de plateforme DOIT préserver le contrat
fonctionnel et visuel, et documenter les limitations constatées.

### III. Composition, sémantique et réutilisation

Les composants DOIVENT privilégier la composition de capacités réutilisables.
Leurs API publiques DOIVENT exprimer des intentions, des rôles et des états sémantiques.
Avant de créer un composant ou une variante, l'implémentation DOIT vérifier si une
composition existante satisfait le besoin. Une abstraction nouvelle DOIT répondre à un
besoin identifié dans la spécification ; une généralisation hypothétique ne la justifie pas.

### IV. Réutilisation des tokens et décisions explicites

Toute propriété visuelle couverte par un token DOIT utiliser le token sémantique approprié.
Aucune valeur de design arbitraire ne DOIT être introduite lorsqu'un token existant couvre
le besoin. Un rôle manquant ou une valeur hors échelle DOIT être documenté comme décision
non résolue, puis traité selon brand-director avant intégration de la décision visuelle.
Le dossier de la fonctionnalité DOIT préciser la question, les sources concernées,
l'impact et le statut de résolution. Une décision ouverte ne DOIT pas être présentée
comme une règle acquise.

### V. Validation visuelle, fonctionnelle et accessible

Chaque composant DOIT être validé visuellement contre les sources de marque et
fonctionnellement contre sa spécification, pour ses états et interactions applicables.
Toute action interactive DOIT être accessible au clavier, avec un ordre de focus cohérent,
un focus visible et aucune capture involontaire de la navigation.
La validation DOIT couvrir la lisibilité, les contrastes, la mise à l'échelle et la
réduction du mouvement. Une information essentielle ne DOIT reposer uniquement sur la
couleur ou l'animation.

L'exposition des noms, rôles, états et valeurs aux technologies d'assistance et la prise
en charge des lecteurs d'écran restent des exigences de Milotic, à l'exception de la
première Component Gallery selon le report défini dans les contraintes de périmètre.
Les limites d'accessibilité de l'implémentation DOIVENT être explicites ; elles ne valent
pas conformité aux exigences applicables. Une livraison bénéficiant de ce report ne DOIT
pas être présentée comme accessible aux lecteurs d'écran ni comme intégralement accessible.

## Contraintes de périmètre

La première implémentation DOIT utiliser Rust sur le canal stable et Iced pour l'interface.
Le code Rust DOIT être organisé dans un workspace Cargo. L'environnement de développement
DOIT être déclaré avec Nix et devenv. Ces choix ne DOIVENT pas enfermer les contrats
Milotic dans ces technologies. La portabilité des spécifications n'impose pas de développer
d'autres implémentations avant qu'un besoin soit défini.

La plateforme cible initiale est Linux avec Wayland ; Hyprland est le compositeur de
référence pour les validations. Cette cible ne limite pas la portée multiplateforme des
spécifications et n'implique pas une compatibilité déjà validée avec d'autres plateformes
ou compositeurs.

Les fonctionnalités Layer Shell, Generative UI et de génération de tokens sont hors du
périmètre initial. Leur développement DOIT attendre un besoin explicite, une spécification
dédiée et une justification de leur nécessité. La consommation des tokens existants
n'autorise pas implicitement la création d'un générateur.

Pour la première Component Gallery uniquement, la prise en charge des lecteurs d'écran
et l'exposition aux technologies d'assistance sont reportées hors du périmètre de cette
version. Ce report est motivé par l'absence d'une intégration complète établie pour la
première adaptation Iced ; il n'autorise pas à supprimer ces exigences des contrats des
versions ultérieures ou des autres fonctionnalités sans décision explicite.

La navigation clavier complète de la galerie et de ses composants interactifs, le focus
visible, l'ordre de focus cohérent, l'absence de piège clavier, les contrastes, la mise à
l'échelle et la réduction du mouvement restent obligatoires. Les comportements clavier
manquants dans les widgets utilisés DOIVENT être implémentés et vérifiés. Le report des
technologies d'assistance ne constitue pas une dérogation à ces obligations.

## Processus de conception et de validation

1. Toute spécification DOIT identifier les sources existantes et les tokens concernés,
   définir le contrat indépendant du framework et recenser les décisions ouvertes.
2. Tout plan DOIT distinguer ce contrat de son adaptation Rust/Iced et justifier les
   nouveaux composants ou abstractions par le besoin spécifié.
3. Toute implémentation DOIT respecter brand-director et résoudre les décisions visuelles
   nécessaires avant de considérer les composants concernés comme terminés.
4. Toute revue DOIT vérifier la conformité aux cinq principes et au périmètre initial.
   Elle DOIT fournir des preuves de validation visuelle et fonctionnelle, y compris clavier
   et exigences d'accessibilité applicables, en précisant les états, plateformes et limites
   effectivement vérifiés. Pour la première Component Gallery, la revue DOIT distinguer
   les exigences maintenues du report des lecteurs d'écran et des technologies d'assistance.
   Les contrôles non exécutés DOIVENT être identifiés comme tels.
5. Les validations d'intégration de la première implémentation DOIVENT inclure Linux/Wayland
   sous Hyprland. Les preuves DOIVENT identifier les versions effectivement utilisées de
   Rust stable, d'Iced et du compositeur, ainsi que l'environnement Nix/devenv employé.

## Governance

Cette constitution régit les spécifications, plans, tâches, implémentations et revues de
Milotic. Les décisions visuelles restent définies dans les sources citées au principe I.
Les documents dépendants DOIVENT consulter ces sources et cette constitution sans en
maintenir une copie normative concurrente.

Tout amendement DOIT préciser sa motivation, les principes affectés et les conséquences
sur les travaux existants. Il DOIT faire l'objet d'une revue et d'une approbation explicite
du responsable du projet avant adoption. Toute incompatibilité DOIT inclure les adaptations
requises ; une modification de cette constitution ne modifie pas implicitement les autres
sources de vérité.

La version suit le versionnement sémantique : MAJOR pour une suppression ou une redéfinition
incompatible d'un principe ou d'une règle de gouvernance ; MINOR pour un nouveau principe
ou un élargissement substantiel ; PATCH pour une clarification sans changement normatif.
Chaque amendement DOIT mettre à jour la version et la date de modification, en conservant
la date de ratification initiale.

Chaque revue DOIT signaler les écarts de conformité. Un écart non résolu ne DOIT pas être
déclaré conforme ; si une dérogation est nécessaire, elle DOIT être encadrée par un
amendement explicite avant acceptation.

**Version**: 2.0.0 | **Ratified**: 2026-11-04 | **Last Amended**: 2026-11-04
