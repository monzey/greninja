# Activation — preuves hors écran

Date : 2026-11-06. Vrai constructeur Button, sans fenêtre.

Tests dans `milotic/crates/milotic-iced/tests/button_motion.rs` : dix Enter, dix Space et dix clics valides ; message produit pendant le traitement du relâchement ; répétitions, annulations et disabled n’ajoutent aucune action. Les reconstructions à identité stable gardent le focus. Remplacer l’identité annule l’ancien feedback/focus ; le test a échoué avant cette correction (`target/button-motion-identity-red.log`).

Clic gauche/droite et clavier produisent le même feedback à état de focus/survol identique. Une seconde immobile après extinction conserve les pixels et ne demande plus NextFrame. Deux vrais exemples de galerie gardent des compteurs indépendants. Les tests privés de l’enveloppe couvrent dix renouvellements, les deux courbes, trois durées et un renouvellement au pic sans saut.

L’enveloppe a d’abord échoué avec un résultat constant à zéro, avant implémentation. Les autres tests d’intégration ont été ajoutés à l’adaptation déjà écrite : ne pas présenter chaque tâche comme un cycle rouge/vert initial complet.

Captures aux temps 0/20/40/60/80/100 ms et après extinction dans `target/button-motion-candidates/`. Les APNG répètent ces images avec une pause pour la revue, sans animation permanente dans le composant. Apparence candidate, approbation non acquise.
