# Réduction R2 — preuves hors écran

`reduction_clears_the_interrupted_field_for_every_profile` couvre trois durées et deux courbes : activation, interruption à nouvelle origine, réduction immédiate, suppression de la photographie, aucune animation active ni rejeu après réautorisation.

`ten_mouse_interruptions_keep_actions_and_reduction_settles_without_a_tick` vérifie dix actions immédiates sur le vrai Button, réduction par diff sans tick puis image statique et Wait à 1 000 et 2 000 ms, même après réautorisation. Les tests existants couvrent aussi réduction pendant extinction de survol, focus, génération et identité.

Le parcours de galerie `reduction_profiles_replay_and_reset_keep_real_activations` injecte Reduce/Unknown/NoPreference et les profils existants, vérifie les comptes et le replay sans fausse action. Les tests settings conservent la priorité système. Aucun portail réel ni réglage du bureau n’a été modifié.

Voir [checks.md](checks.md) pour l’exécution finale. Recette réelle séparée et non exécutée.
