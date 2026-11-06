# Activation R2 — preuves hors écran

Le test initial `cargo test --locked -p milotic-iced --test button_motion feedback_uses_click_origin_and_centers_keyboard` a échoué sur R1 : clics gauche et droite identiques. Il a été remplacé/renforcé par `feedback_uses_release_origin_and_centers_keyboard` : trois origines diagonales, déplacement entre press et release sans CursorMoved, comparaison avec centre Entrée/Espace, survol final identique pour isoler la diffusion.

`accessible_activation_and_replay_use_the_keyboard_center_without_stale_pointer` applique l’opération publique accessible au vrai widget : même rendu que le clavier, sans pointeur périmé ; replay centré sans message. Ce test ciblé a réussi avant la passe finale.

`diffusion_is_spatial_continuous_bounded_and_expires` vérifie les trois durées/deux courbes, les étendues à 10/30/60 % de la durée, dix interruptions et renouvellements au même instant : champ conservé aux 2 736 nœuds à 1e-5 près, une seule photographie, extinction à la fin du dernier profil. Seuil de contribution du champ : 0,05 constant. La photographie occupe au plus 10 944 octets de valeurs, avec un seul tampon temporaire de même taille ; aucune liste d’activations.

`rendered_light_has_local_peaks_and_growing_extent_for_three_origins` confirme sur pixels tiny-skia (320 × 48) une surface strictement croissante pour les trois origines à 10/30/60 %, puis un rendu égal au repos à la fin. Contribution = différence RGB maximale par rapport au rendu sans effet ; seuil fixe de deux unités sur 255. Le seul rayon mathématique ne constitue pas la preuve.

Les parcours de galerie alternent dix positions de clic et conservent dix actions, puis activent indépendamment la seconde instance. Les tests existants de clipping et resize restent actifs.

Résultat définitif et commandes communes : [checks.md](checks.md). Ces mesures ne remplacent pas la revue artistique.
