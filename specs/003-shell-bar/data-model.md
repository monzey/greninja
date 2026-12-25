# Modèle de données — Shell bar

Les types ci-dessous décrivent l’état cible, sans imposer une API publique Milotic.

## Entités

| Entité | Champs | Invariants |
|---|---|---|
| ShellState | sorties, espaces, connexion, heure, génération, surface engagée | Un seul état confirmé partagé ; aucune persistance |
| Output | clé Wayland, nom du connecteur, taille logique, échelle | Autorité de présence : Wayland ; nom utilisé pour joindre Hyprland, pas un index de liste |
| BarSurface | identifiant interne, clé de sortie, hauteur logique, état Pending/Ready/Closing, focus natif | Au plus une surface par sortie ; zone réservée égale à la hauteur ; aucun focus passif |
| Workspace | identité numérotée ou adresse nommée, nom complet, nom de sortie, actif | Identité unique dans un snapshot ; espaces spéciaux filtrés ; nom non utilisé pour générer une commande |
| Snapshot | génération, espaces, espaces actifs par sortie, instant de confirmation | Publication cohérente après lecture réussie des espaces et moniteurs ; pas de fusion partielle sur erreur |
| ConnectionState | Disconnected/Connecting/Syncing/Ready, diagnostic, prochaine tentative | Actions autorisées uniquement en Ready et pour une sortie associée ; horloge indépendante |
| ClockState | heure locale HH:MM, instant échantillonné | Valeur partagée entre surfaces ; changement d’heure autorisé dans les deux sens |
| KeyboardSession | surface cible, focus widget, demande native en cours | Zéro ou une surface engagée ; demande native ne vaut pas focus obtenu |
| PendingActivation | identité espace, génération, échéance | Une commande en vol à la fois ; aucune activation optimiste ; abandon si périmée |
| AccessibleSurface | identifiant surface, racine, nœuds stables, état de focus | Identités distinctes entre surfaces ; nœuds supprimés avec leur surface ; actions périmées rejetées |

Les identifiants d’espace et de sortie fournis par Hyprland sont adaptés au schéma de la version de référence lors du jalon IPC. Conserver l’identité canonique : numéro pour un espace numéroté, adresse pour un espace nommé. Ne pas fabriquer de numéro pour une adresse ; le libellé affiché ne constitue pas une identité.

## Événements et effets

- Événements : OutputAdded/Changed/Removed, SurfaceReady/Closed, NativeFocusChanged, ClockSampled, IpcLost, SnapshotReceived, WorkspaceRequested, CommandAcknowledged/Rejected, FocusRequested, Escape, Quit.
- Effets : créer/retirer/configurer une surface, changer son mode clavier, lire un snapshot, envoyer une activation numérique, publier un arbre accessible, arrêter les services.
- Le réducteur pur accepte état + événement et produit état + effets. Les événements IPC portent une génération ; une réponse d’une ancienne connexion ou d’une ancienne demande ne peut réactiver des données invalidées.

## Transitions

1. Démarrage : connexion Disconnected ; heure lue ; chaque sortie Wayland crée une surface sans clavier. L’IPC passe Connecting, puis Syncing, puis Ready après snapshot complet.
2. Invalidation IPC : Ready → Syncing ; abonnements suivis, demandes regroupées ; une lecture échouée passe Disconnected. Les espaces en cours de resynchronisation ne sont pas présentés comme fraîchement confirmés ; les actions attendent Ready.
3. Perte : invalider génération et commandes, afficher indisponibilité, désactiver navigation ; conserver surfaces et horloge. Reprise → snapshot complet avant réactivation.
4. Activation : vérifier génération, présence de l’espace et association à la sortie ; envoyer son identité numérotée ou son adresse nommée confirmée. Un acquittement ne change pas seul l’état actif ; attendre un snapshot confirmé. Délai de confirmation 1 s avant signalement et resynchronisation.
5. Ajout/retrait de sortie : création ou nettoyage idempotent. Retrait annule engagement clavier et commandes ciblées, supprime l’arbre accessible ; ignorer une réponse tardive de création ou fermer immédiatement sa surface.
6. FocusRequested : quitter une autre session clavier éventuelle, engager le mode natif sur la cible puis focaliser le contrôle après confirmation. Échap/perte de focus/retrait → mode None et abandon de l’état pressed.
7. Quit : fermer surfaces et adaptateurs, retirer socket de contrôle ; aucune écriture de configuration.

## Validation des frontières

- JSON malformé, doublons, identifiants incompatibles ou champ de sortie obligatoire absent : snapshot refusé avec diagnostic ; aucune mutation partielle.
- Une sortie Wayland sans moniteur Hyprland correspondant est un défaut d’association local, pas un snapshot invalide : désactiver uniquement sa navigation et conserver son horloge. Les sorties correctement associées restent utilisables si la connexion est Ready. Un moniteur Hyprland sans sortie Wayland correspondante ne crée aucune surface. Refaire les associations au prochain snapshot ou changement de sorties.
- Un libellé affiché ne sert jamais de code ou de sélecteur. Une adresse nommée canonique est encodée comme chaîne Lua (guillemets, antislashs et contrôles échappés) ; les contrôles non représentables en protocole historique sont refusés. Aucun shell système n’est invoqué.
- Les événements inconnus sont ignorés ; les lignes et réponses excessives sont refusées selon les bornes du contrat IPC.
- Un nœud accessible ou un contrôle ne désigne jamais un index instable : clé de surface + identifiant d’espace + génération validée à l’activation.
- Le débordement est une propriété de vue ; il ne supprime ni espaces du modèle ni noms complets accessibles.
