# Préférence de mouvement du bureau — 2026-11-05

Le blocage initial du portail a été résolu après la première recette.
Le GTK portal 1.15.3 actif ne fournissait pas la clé standard reduced-motion.
Bonsly contient un correctif ciblé (Read, ReadAll et SettingChanged) qui traduit
la préférence enable-animations : true → uint32 0, false → uint32 1.

Vérifications réalisées :

- Paquet GTK corrigé et configuration NixOS gardevoir compilés.
- Lecture du portail : true → `v v u 0`, false → `v v u 1`.
- Signal SettingChanged reduced-motion observé lors du changement.
- Préférence remise à true après le test.
- Service GTK actif avec le correctif et une surcharge utilisateur persistante.
- Fenêtre native Milotic : `Système : NoPreference · réduction effective : false`.
  Preuve : captures/motion-system-normal-wide.png.

La session interdit sudo via no-new-privileges : la génération NixOS construite
n'a pas été activée. Une surcharge utilisateur persistante et une racine GC Nix
appliquent le correctif dès maintenant. Bonsly documente leur retrait après le
prochain `update -s` dans nixos/packages/README.md. La préférence est également
déclarée dans le profil Home Manager gardevoir, et écrite dans dconf actuellement.

Cette vérification débloque les animations normales ; elle ne remplace pas la
revue visuelle exhaustive des transitions et n'achève pas T033/T035.
