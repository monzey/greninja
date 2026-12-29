# Contrat de l’adaptateur Hyprland

## Transport et autorité

Utiliser les sockets de l’instance désignée par HYPRLAND_INSTANCE_SIGNATURE dans `$XDG_RUNTIME_DIR/hypr/INSTANCE/`. `.socket.sock` reçoit les requêtes ponctuelles et commandes ; `.socket2.sock` est le flux événementiel. Référence : [IPC officiel](https://wiki.hypr.land/ipc/).

Les sorties Wayland déterminent les surfaces existantes. La réponse JSON des moniteurs Hyprland associe les noms de sortie et leurs espaces actifs ; celle des espaces fournit identité numérique, nom et écran. L’IPC ne commande jamais le cycle des surfaces. Si la jointure échoue pour un écran, seule sa navigation est indisponible sans retirer son horloge ; les écrans correctement associés restent utilisables en Ready. Cette absence de correspondance entre les deux sources ne rend pas le snapshot invalide. En revanche, un champ de sortie obligatoire absent ou des identifiants incohérents dans les données JSON invalident le snapshot entier. Un moniteur Hyprland sans sortie Wayland correspondante ne crée aucune surface. Recalculer les associations au prochain snapshot ou événement de sortie.

## Opérations

- Lire monitors et workspaces au format JSON, avec les commandes documentées par [hyprctl](https://wiki.hypr.land/configuring/core/advanced-configuration/using-hyprctl/). Établir les fixtures du schéma exact de la version de référence au jalon IPC.
- Demander l’activation d’un espace par son identité confirmée (numéro ou adresse nommée) via le dispatcher workspace ; ne pas interpoler son nom. L’espace doit toujours appartenir au snapshot courant de la barre ciblée. Un changement d’écran ou une suppression pendant la demande peut conduire à un refus ou une nouvelle synchronisation, jamais à une fausse sélection locale.
- L’acquittement de commande confirme sa réception, pas l’espace actif. Recharger le snapshot après commande et événements ; l’état affiché vient des données confirmées.

## Synchronisation

Ouvrir le flux d’événements avant le premier snapshot ; un événement pertinent pendant sa lecture marque une nouvelle lecture nécessaire. Regrouper les invalidations d’espaces créés, détruits, déplacés, renommés, d’espace actif, de moniteur et de reconfiguration. Analyser le nom d’événement avant `>>` ; éviter de dépendre du découpage intégral des noms dans les charges utiles. Événements inconnus ignorés.

Une seule lecture/commande en cours ; regrouper les rafales sur une fenêtre maximale de 50 ms. Si une incohérence ou un événement apparaît pendant la lecture monitors/workspaces, ne pas publier comme certain un snapshot partiel ; recharger. Un événement immédiatement après publication déclenche une nouvelle synchronisation. Hyprland n’offrant pas ici de transaction de snapshot globale, les tests doivent couvrir cette course et la convergence vers la dernière confirmation.

Connexion de requête ouverte juste avant écriture et fermée dès la réponse ou tout échec ; jamais gardée inactive. Délai de requête 500 ms. Réponse maximale 1 Mio, ligne événementielle maximale 64 Kio, file de 256 notifications d’invalidation au maximum, sans conserver les charges utiles des événements après analyse. À la 257e notification en attente, vider la file et poser un indicateur de resynchronisation complète conservé hors de cette file ; invalider la lecture en cours et recharger avant de publier Ready. Une rafale ne doit ni bloquer le lecteur ni perdre cet indicateur. Tester exactement les seuils 256/257 avec un consommateur suspendu. Tout transport invalide ou temporisation rend les données indisponibles.

Une vérification de santé toutes les 2 s au plus confirme que le canal de requêtes répond même si le flux reste ouvert mais silencieux ; elle ne concurrence pas les requêtes utiles. EOF du flux invalide immédiatement. Reconnexion toutes les secondes au maximum, sans boucle active ; génération incrémentée à la perte, réponses anciennes ignorées. Retour Ready seulement après flux et snapshot valides.

## Erreurs et tests

Diagnostics distincts : configuration IPC absente, connexion perdue, réponse invalide, commande refusée, cible disparue. L’UI désactive uniquement la navigation dépendante, jamais l’horloge.

Tests avec sockets Unix factices : lecture fragmentée, événements inconnus/rafales, EOF, réponse excessive, timeout, refus, noms avec virgules, changement pendant snapshot, reprise et ancienne génération. Aucun test automatisé ne se connecte au socket Hyprland personnel. La recette dédiée confirme le schéma et le comportement du dispatcher sur la version réellement utilisée.

## Schémas et encodage de commande

Le schéma historique utilise les IDs JSON. Le schéma récent expose aussi des adresses, parfois sans ID pour les espaces nommés ; le libellé `name` n’est pas utilisé comme cible. Lorsque activeWorkspace expose une adresse, l’adaptateur encode la cible dans `dispatch hl.dsp.focus({ workspace = ... })`, avec une chaîne Lua échappée, jamais du code fourni par les données. Le schéma historique conserve `dispatch workspace ...`, en refusant les contrôles non représentables. Une erreur ne déclenche pas un second dispatch automatique.

Ce choix est fondé sur les [commandes IPC amont](https://github.com/hyprwm/Hyprland/blob/main/src/ipc/s1/Commands.cpp) et la [documentation de dispatch](https://wiki.hypr.land/configuring/core/advanced-configuration/using-hyprctl/#dispatch), consultées le 2026-11-10. Les deux formes sont testées avec des données synthétiques ; la version réelle de recette reste à relever.
