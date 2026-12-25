# Contrat de lancement et de contrôle

## Interface utilisateur cible

```sh
milotic-shell
milotic-shell --help
milotic-shell --version
milotic-shell focus --output NOM
milotic-shell quit
```

Sans argument, lancer les surfaces et rester au premier plan. SIGINT/SIGTERM ou `quit` déclenchent la fermeture propre ; arrêter après échec d’affichage. Les commandes `focus` et `quit` contrôlent une instance existante ; elles n’en démarrent pas implicitement une.

- `focus --output NOM` est une action volontaire : engager le clavier sur la barre de cet écran, avec le premier espace activable focalisé (l’espace actif si disponible). Une sortie inconnue ou une navigation indisponible produit un refus explicite.
- Tab et Maj+Tab déplacent le focus ; Entrée/Espace activent ; Échap libère le clavier. L’action Focus d’une technologie d’assistance suit le même chemin vers le contrôle ciblé.
- Aucun raccourci, service, autostart ou réglage Hyprland n’est installé. L’utilisateur peut appeler la commande depuis un terminal ; la recette dédiée vérifie que cela engage effectivement la barre et que la sortie restitue le focus.
- Codes de sortie : 0 succès/aide/version, 1 échec d’affichage ou d’exécution, 2 argument invalide, 3 instance ou sortie de contrôle indisponible. Diagnostic lisible sur stderr ; aucune garantie de format machine pour les logs.

## Contrôle local interne

Socket Unix `$XDG_RUNTIME_DIR/milotic-shell/control.sock`, dans un répertoire privé 0700 appartenant à l’utilisateur ; socket 0600. Une connexion par commande, requête et réponse JSON sur une ligne, taille maximale 4096 octets, délai maximal 2 secondes. Version du protocole `1`.

Requêtes : `{"version":1,"command":"focus","output":"DP-1"}` ou `{"version":1,"command":"quit"}`.
Réponse : `{"ok":true}` ou `{"ok":false,"error":"output-unavailable"}`. Erreurs prévues : invalid-request, unsupported-version, output-unavailable, navigation-unavailable, focus-failed, shutting-down.

Le serveur valide propriétaire et répertoire, refuse chemins symboliques ou permissions dangereuses et n’évalue jamais les données comme une commande système. Un endpoint déjà actif refuse une deuxième instance ; il ne l’arrête pas. Un socket périmé n’est retiré qu’après échec de connexion et vérification qu’il appartient à l’utilisateur. Aucun balayage d’autres sockets de session.

La réponse à focus confirme l’engagement natif observé, pas seulement la réception du message. L’attente interne du focus est limitée à 1 seconde après réception complète de la requête, dans le délai de transport de 2 secondes. À l’échéance interne, envoyer focus-failed et demander immédiatement le retour à None, sans attendre l’expiration cliente ; ignorer une confirmation tardive et réaffirmer None si nécessaire. Tester avec temps contrôlé l’erreur reçue avant l’échéance cliente et l’absence de réengagement après une confirmation tardive. `quit` acquitte la demande ; le client attend fermeture de la connexion/endpoint avant de déclarer l’arrêt terminé.

## Variables et effets

WAYLAND_DISPLAY et XDG_RUNTIME_DIR sélectionnent l’affichage ; HYPRLAND_INSTANCE_SIGNATURE identifie l’IPC Hyprland. Absence d’affichage : échec fatal. Absence d’IPC : barre en état dégradé, reprise automatique. Aucune découverte d’une autre session Hyprland ni modification de variables globales. Le runtime et la socket sont temporaires ; aucun stockage de préférences.
