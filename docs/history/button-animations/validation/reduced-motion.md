# Réduction — preuves hors écran

Date : 2026-11-06.

Tests de la bibliothèque : réduction activée avant/pendant un feedback, application dans diff avant un tick supplémentaire, conservation du focus et des messages, passage NextFrame→Wait. Sortie du survol puis réduction pendant l’extinction : l’ancien pointeur mémorisé ne restaure pas le halo. Réautoriser le mouvement ne rejoue pas les activations passées.

Tests de galerie : préférences injectées Reduce/Unknown/NoPreference, réduction locale, trois durées/deux courbes, replay sans fausse activation et reset. La politique système prioritaire et Unknown réduit est couverte aussi par les tests settings existants.

La bibliothèque ne se connecte pas au portail par bouton. Le portail personnel et la préférence réelle de la session Wayland n’ont pas été testés ; cette preuve reste une injection hors écran.
