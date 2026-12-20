# Kitten Harness 1.0.0

L’édition Windows à installateur personnalisé reprend les fonctionnalités de la version de développement 1.5.0. [Guide d’installation](installation-personnalisee.md)

## Langue de l’interface

Dans **Paramètres → Langue de l’interface**, choisissez parmi 20 langues. Le choix s’applique aux menus et aux commandes principales, puis reste enregistré sur ce PC. Certains textes d’aide et messages techniques utilisent encore le français. Ce réglage porte sur l’application. La langue des réponses dépend de la demande et du modèle.

Les demandes destinées à Kitten Mini passent par l’entrée standard du moteur. La [revue de sécurité](audit-harness-1.5.0.md) détaille les limites de lecture et les vérifications des dépendances.

## Utiliser un modèle tiers

- **Sur ce PC.** Depuis **Assistant**, cliquez sur **Ajouter un modèle**. Choisissez **Ollama** ou **LM Studio**, démarrez son serveur, puis cliquez sur **Détecter les modèles locaux**. Sélectionnez un modèle de discussion, par exemple un Qwen ou un DeepSeek compatible avec votre moteur, puis cliquez sur **Enregistrer et utiliser**. [Ollama](https://docs.ollama.com/api/openai-compatibility) · [LM Studio](https://lmstudio.ai/docs/developer/openai-compat)
- **Depuis un fichier GGUF.** Avec **Ollama** lancé sur ce PC, sélectionnez **Importer un fichier GGUF** et choisissez un modèle contenu dans un seul fichier. Le Harness envoie le fichier uniquement au serveur Ollama sur ce PC. Ollama utilise son propre stockage. Une fois l’import terminé, cliquez sur **Enregistrer et utiliser**. Pour un modèle en plusieurs parties, chargez les fichiers avec votre moteur, puis utilisez **Détecter les modèles locaux**. [Import de modèles dans Ollama](https://docs.ollama.com/import)
- **Avec une clé API.** Choisissez le fournisseur, saisissez sa clé et cliquez sur **Tester et lister les modèles**. Filtrez les résultats ou saisissez l’identifiant exact, puis cliquez sur **Enregistrer et utiliser**. Pour un fournisseur compatible avec Chat Completions, choisissez **Personnalisé**.

## Discussion et rédaction

La réponse s’affiche pendant le calcul avec Kitten Mini et les API qui proposent un flux SSE. **Interrompre** conserve la demande et les fragments reçus. Pour une API, le Harness cesse d’afficher le résultat. Le fournisseur peut encore terminer et facturer sa requête. Si le serveur exige une réponse complète en JSON, décochez **Afficher les réponses en direct** dans son profil.

Dans **Discussion**, les messages exclus du prochain envoi portent la mention **Hors contexte**. Kitten Mini tient compte de la taille de la demande et de la limite de tokens choisie. Les profils connectés reçoivent au plus six messages précédents. Générer, Corriger et Expliquer traitent la demande courante.

**Consignes** permet de sauvegarder un texte réutilisable avec des champs comme `{{langage}}`. **Joindre un extrait** ouvre un fichier UTF-8 et permet de choisir les lignes à insérer. **Citer** insère la sélection d’une réponse. Vérifiez le contenu dans la zone de saisie avant d’envoyer.

Les brouillons des discussions enregistrées sont retrouvés pendant la session. **Conserver les brouillons sur ce PC**, dans **Paramètres**, les conserve aussi après fermeture dans `runs/drafts.json`. **Copier vers un modèle** ouvre une variante liée à une autre sauvegarde Mini. Les blocs de code balisés affichent une coloration pour les langages reconnus et un bouton de copie. **Préparer un nouvel essai** ouvre une variante et relève la limite quand le modèle le permet.

## Les dix premières améliorations · 18 décembre 2026

**Assistant.** À l’ouverture d’une discussion, consultez les limites du modèle et cliquez sur un des exemples du panneau gauche pour remplir le champ. **Modifier** sur une demande copie le début de la conversation et permet de corriger cette demande avant de la renvoyer. Les boutons **Original** et **Variante** permettent de passer d’une version à l’autre. Avec l’historique activé, chaque variante envoyée obtient son propre fichier. En mode privé, le retour à l’original reste disponible en mémoire pendant l’édition de la variante en cours.

**Historique.** La recherche porte sur les titres, les modèles et les messages des échanges enregistrés. Cliquez sur un extrait pour rejoindre le message. **Supprimer** déplace le fichier dans `runs/trash` après confirmation. Dans **Corbeille**, choisissez **Restaurer** ou confirmez la suppression définitive. Il n’y a pas de purge automatique. La corbeille contient les mêmes données en clair que l’historique.

**Entraîner l’IA.** **Aperçu du corpus** valide les partitions et affiche jusqu’à dix exemples après déduplication. **Vérifier le poste** teste l’accès au corpus, l’écriture dans `runs`, l’espace libre sous Windows et le moteur avec un jeton sur une sauvegarde Mini disponible. Sans sauvegarde, le contrôle CPU inspecte la configuration. Le contrôle est répété au lancement. Ce test ne prédit pas la mémoire GPU requise par un entraînement complet.

Après cinq pas, le Harness estime une plage de fin à partir du temps moyen et des cent derniers pas au plus, pauses de sauvegarde déjà observées comprises. La marge de 10 % est indicative. Après trois validations consécutives sans meilleure perte, un conseil apparaît. Le calcul continue sauf si vous cliquez sur **Arrêter et sauvegarder**.

**Modèles.** Cliquez sur **Comparer**, choisissez deux sauvegardes Mini distinctes et un outil, puis lancez une demande commune. Les deux calculs se succèdent dans l’ordre A puis B. Les réponses apparaissent côte à côte sans modifier l’historique et sans contacter d’API.

**Fenêtre.** À la fermeture normale, la taille, la position, l’état agrandi et les largeurs de panneaux par page sont enregistrés dans `runs/layout.json`. Si l’écran manque, le Harness demande à Windows de recentrer la fenêtre. Pour réinitialiser la disposition, renommez ce fichier une fois le Harness fermé.

## Connexions IA · 18 décembre 2026

Le Harness démarre avec Kitten Mini. Il ne contacte aucun fournisseur au démarrage ni à l’ouverture de l’historique.

1. Ouvrez **Connexions**. Choisissez un préréglage ou **Personnalisé** pour indiquer une autre base compatible avec Chat Completions. Pour utiliser un serveur local, démarrez-le et chargez un modèle dans son application.
2. Nommez le profil et vérifiez l’adresse. Saisissez votre clé personnelle dans **Clé API** si nécessaire. Ne mettez jamais la clé dans l’URL, le nom ou la discussion.
3. **Tester et lister les modèles** effectue une requête GET vers `/models` avec la clé éventuelle, sans envoyer de message. Sélectionnez un modèle de discussion ou saisissez son identifiant exact si le serveur ne propose pas de liste. La liste peut contenir des modèles incompatibles avec le chat.
4. Cliquez sur **Enregistrer et utiliser**. Dans **Assistant**, changez de profil via **Modèle actif**. Un changement de serveur ou de modèle ouvre une nouvelle discussion. Pour retrouver un échange, sélectionnez-le dans **Historique**.
5. Pour remplacer la clé, utilisez **Modifier**. Un champ vide conserve la clé existante. Pour changer l’adresse ou passer à un profil sans clé, créez un nouveau profil. **Retirer** supprime le profil et sa clé après confirmation. Les discussions liées restent consultables en lecture seule.

| Préréglage | Base proposée | Accès |
|---|---|---|
| [Ollama](https://docs.ollama.com/api/openai-compatibility) | `http://127.0.0.1:11434/v1` | Serveur sur ce PC |
| [LM Studio](https://lmstudio.ai/docs/developer/openai-compat) | `http://127.0.0.1:1234/v1` | Serveur sur ce PC |
| [GPT · OpenAI](https://developers.openai.com/api/reference/resources/chat/subresources/completions/methods/create) | `https://api.openai.com/v1` | Clé API |
| [GLM · Z.ai](https://docs.z.ai/api-reference/introduction) | `https://api.z.ai/api/paas/v4` | Clé API |
| [DeepSeek](https://api-docs.deepseek.com/) | `https://api.deepseek.com` | Clé API |
| [OpenRouter](https://openrouter.ai/docs/api/api-reference/chat/create-a-chat-completion) | `https://openrouter.ai/api/v1` | Clé API |
| [Gemini](https://ai.google.dev/gemini-api/docs/openai) | `https://generativelanguage.googleapis.com/v1beta/openai` | Clé API |
| Personnalisé | Adresse de base sans `/models` ni `/chat/completions` | HTTPS obligatoire hors du PC, clé Bearer facultative |

**Données envoyées.** Pour un profil connecté, le bouton d’envoi appelle `POST /chat/completions`. Discussion inclut jusqu’à six messages précédents de la conversation active. Générer, Corriger et Expliquer envoient la demande courante avec une courte consigne. Les échanges sont textuels, sans outils ni exécution de code. Les services peuvent facturer les requêtes et conserver les données. Un serveur local peut aussi les relayer. Désactiver l’historique local ne modifie pas les pratiques du fournisseur. CPU, CUDA, l’entraînement et Évaluer concernent uniquement Kitten Mini.

**Clés et profils.** Les clés sont enregistrées dans le Gestionnaire d’identifiants Windows et liées à l’identifiant du profil et à son adresse de base. Le fichier `runs/connections.json` contient uniquement les métadonnées des profils. Deux copies du même profil dans le même compte Windows partagent la clé. Sur un autre PC, saisissez-la à nouveau si elle est indisponible. Retirez les profils avant désinstallation si vous souhaitez effacer leurs clés. Le client ne suit pas les redirections et ne passe pas par un proxy système.

## Correctif 1.0.1 du 18 décembre 2026

La fenêtre garde sa barre de titre personnalisée pendant l’export d’une discussion et la sélection d’un fichier JSONL. Sur les systèmes où Windows ne gère pas les coins arrondis, l’application adapte leur découpe au redimensionnement de la fenêtre.

## Nouveautés de la 1.0.0

L’historique classe les échanges par dernière modification. Le champ de recherche filtre les titres et les noms de modèles. **Exporter (.txt)** enregistre les messages de la discussion active dans un fichier texte sans les diagnostics du moteur. Le fichier exporté reste indépendant de l’historique. Dans la zone de saisie, **Ctrl + Entrée** envoie la demande et **Entrée** ajoute une ligne. Si le fichier de préférences est illisible, l’enregistrement automatique des conversations reste désactivé par précaution.

Cette version concerne le Harness. Le moteur 0.1.0 et les deux démonstrations de Kitten Mini gardent leurs capacités et leurs limites.

## Installation avec les anciens paquets MSI

Les fichiers à distribuer se trouvent dans `dist/1.5.0`. Fermez l’application et sauvegardez le dossier `runs` avant la mise à jour. Pour une installation MSI de la 1.4.0, de la 1.3.0, de la 1.2.0, de la 1.1.0, de la série 1.0.x ou de l’alpha, exécutez le MSI 1.5.0 sous le même compte. Pour une mise à jour portable, extrayez le ZIP dans un nouveau dossier et copiez vos préférences, l’historique et vos sessions personnelles de `runs` sans remplacer les modèles fournis.

Sous Windows x64, lancez le fichier MSI puis utilisez le raccourci du menu Démarrer. L’installation par utilisateur place le moteur, le Harness, trois corpus et deux sauvegardes dans `%LOCALAPPDATA%\Programs\Kitten Harness`. La version ZIP doit être entièrement extraite dans un dossier accessible en écriture. Les fichiers ne sont pas signés. La désinstallation du MSI conserve les fichiers personnels créés dans `runs`.

L’application Windows en Rust démarre sur **Assistant**. Double-cliquez sur `Kitten Harness.exe` dans le dossier du projet. Gardez à cet emplacement les répertoires `configs`, `data`, `runs` et le moteur `target/release/kitten.exe`. Le moteur peut également être placé à côté de l’exécutable à la racine du projet. Kitten Mini fonctionne sans compte et sans connexion à Modal.

## Interface

La barre du haut permet de passer entre **Assistant**, **Entraîner l’IA**, **Modèles** et **Connexions**. Dans **Paramètres**, réglez le thème, le mode compact, la page de démarrage, le moteur, la génération et l’historique. Le thème sombre reprend celui de KittenBot Studio. Cliquez sur **Mode clair** ou **Mode sombre** en haut à droite pour basculer. Le choix est enregistré dans `runs/harness-theme.txt`.

Faites glisser les bords intérieurs des panneaux pour régler leur largeur. Dans une fenêtre étroite, les commandes de droite passent sous celles de gauche. Faites défiler le panneau pour les retrouver. Pour garder cette disposition dans une grande fenêtre, cochez **Mode compact** dans **Panneaux** en bas à gauche.

## Entraîner l’IA

1. Choisissez **CPU** ou **CUDA**. Commencez avec le CPU pour Mini. Le premier lancement CUDA peut prendre plusieurs secondes pour la compilation des kernels. Cette option exige un moteur compilé avec la fonctionnalité CUDA. Le Harness utilise le répertoire local `target/cuda` s'il est présent et ne change pas les réglages système.
2. Choisissez un point de départ. Le modèle proposé est **Mini**, le seul qualifié pour ces essais sur ce poste.
3. Choisissez `demo.jsonl`, `arithmetic.jsonl` ou un fichier JSONL autorisé avec le bouton **…**. Le [format attendu](../data/README.md) comporte les partitions train, validation et test. Le chemin du corpus, relatif pour les données du projet, est enregistré dans `corpus.path` pour retrouver le fichier à la reprise.
4. Choisissez l'objectif. **Mixte** combine les exemples de code, de remplissage et de dialogue. Les trois autres modes ciblent une phase donnée. Modifiez une valeur numérique par glissement ou cliquez dessus pour la saisir. « Sauver tous les » donne l’intervalle entre deux sauvegardes, en pas. Le dernier pas est toujours sauvegardé.
5. Cliquez sur **Lancer l’entraînement**. La courbe violette montre des moyennes de perte d’entraînement. Les points orange sont les mesures de validation. Survolez la courbe pour consulter une perte brute. Le débit est la moyenne depuis le début de la session, sauvegardes incluses. Une perte de validation qui monte tandis que la perte d’entraînement baisse peut signaler un surapprentissage.

| Point de départ | Ce qui est conservé | Nombre de pas |
|---|---|---|
| Depuis zéro | Aucun poids, nouveau tokenizer et nouvel optimiseur | Nombre total |
| Reprendre une sauvegarde | Modèle, tokenizer, paramètres, corpus, AdamW et position | Pas supplémentaires |
| Nouvelle phase | Poids et tokenizer, optimiseur réinitialisé | Nombre total de la phase |

**Arrêter et sauvegarder** demande au moteur de finir le pas courant, valider, écrire une sauvegarde, puis s’arrêter. Fermer la fenêtre durant l’entraînement demande aussi cet arrêt. L’attente peut se prolonger pendant la préparation des données ou un appel GPU. Évitez de forcer la fermeture du processus. Chaque lancement crée un nouveau dossier `runs/studio-…` sans remplacer les fichiers précédents. Un arrêt brutal peut nécessiter de revenir à la dernière sauvegarde complète. Le journal est dans `metrics.jsonl`. Le moteur vérifie l’empreinte du corpus à la reprise.

## Modèles et assistant

Pour tester les salutations en français, ouvrez **Modèles**, cliquez sur **Actualiser**, puis sur **Utiliser** à la ligne **dialogue-fr · 4000 pas**. Commencez par « salut », puis « ça va ? ». Cette sauvegarde spécialisée est indépendante des poids de programmation. Revenez à **documents · 6000 pas** pour les exemples de code. Changer de modèle ouvre une nouvelle discussion.

Pour recréer les poids en local dans un nouveau dossier, exécutez `kitten train --out runs/dialogue-fr-repro --data data/dialogue-fr.jsonl --stage instruct --documents --seq 160 --batch 1 --steps 4000 --lr 0.0017 --save-every 500`. Parmi dix sauvegardes évaluées de 500 à 5 000 pas, celle de 4 000 pas donne 8 réponses exactes sur 9 en validation. Elle atteint aussi 8 sur 9 sur les formulations de test réservées. Les réponses possibles sont très répétitives et une question hors sujet peut entraîner une réponse incohérente.

**Modèles** affiche les sauvegardes Mini détectées. Sélectionnez une session à gauche pour filtrer la liste. Survolez le nom d’une sauvegarde pour lire le chemin du dossier. **Utiliser** sélectionne le modèle, ouvre l’assistant et réinitialise la discussion. **Reprendre** préremplit la configuration sans démarrer le calcul. Un export sans état AdamW sert à l’inférence uniquement. **Actualiser** recharge les fichiers.

**Assistant** propose la discussion, la complétion d’un préfixe, la correction, l’explication et l’évaluation. Choisissez un outil à gauche. Cliquez sur un exemple pour remplir la zone de saisie puis sur **Envoyer**. Activer **Expression Rust guidée** restreint la génération aux petites expressions entières décrites dans le [guide du moteur](../README.md). L’évaluation locale utilise rustc et présente les résultats des cinq tâches. Elle ne modifie aucun fichier source. Le modèle est expérimental et une sortie qui compile peut donner un résultat incorrect.

Le dernier modèle entraîné est sélectionné à la fin du calcul. Le choix est enregistré dans `runs/preferences.json`. Par défaut, l’assistant privilégie `dialogue-fr` à 4 000 pas. L'historique du graphique affiche la dernière session Harness sauvegardée. 

## Historique local

Par défaut, les messages envoyés et les réponses sont enregistrés en clair dans `runs/history`. Les brouillons ne sont pas enregistrés. Cliquez sur un titre pour retrouver la discussion et le modèle correspondant. Si la sauvegarde manque, la discussion reste consultable en lecture seule. Pour supprimer une discussion, ouvrez-la puis confirmez **Supprimer**. Pour désactiver l’enregistrement, décochez **Enregistrer les discussions sur ce PC** dans **Paramètres**. Cela ouvre une nouvelle discussion, sans effacer les anciens fichiers. Le moteur Kitten Mini reçoit les demandes par son entrée standard.

## Recompiler sous Windows

Fermez l’application avant de remplacer son exécutable. Depuis PowerShell, à la racine du projet, exécutez les commandes suivantes.

```powershell
cargo build --release --locked -p kitten-cli --features cuda
cargo build --release --locked -p kitten-harness
Copy-Item -LiteralPath 'target/release/kitten.exe' -Destination 'kitten.exe' -Force
Copy-Item -LiteralPath 'target/release/kitten-harness.exe' -Destination 'Kitten Harness.exe' -Force
```

Omettez `--features cuda` pour une installation CPU uniquement. Le backend de calcul reste dans le processus du moteur. L’interface eframe lit progressivement son journal et affiche les erreurs renvoyées. Une seule tâche à la fois peut être lancée dans une même fenêtre.


## Ancien empaquetage MSI

Si les deux démos manquent dans le projet, extrayez un ZIP portable vérifié d’une version précédente qui utilise les mêmes corpus. Passez son dossier à `-DemoRoot` dans `packaging/windows/package.ps1`. Le script vérifie les empreintes des corpus avant d’intégrer ces démos.

Depuis la racine, utilisez PowerShell 7 sur Windows x64 avec la chaîne MSVC, le SDK Windows et Rust. Exécutez `pwsh -NoProfile -File packaging/windows/package.ps1`. Le script récupère WiX 3.14.1 au premier lancement, vérifie l’archive, compile les deux exécutables, sélectionne uniquement les fichiers de démonstration attendus et produit le MSI, le ZIP et leurs empreintes dans un sous-dossier de `dist` portant le numéro de version du Harness. Les sauvegardes de démonstration doivent être présentes localement. Le script ne téléverse rien.

Pour vérifier l’archive, exécutez `pwsh -NoProfile -File packaging/windows/test-package.ps1`. Sur un poste de test sans installation du Harness, ajoutez `-Install` pour contrôler l’installation et la désinstallation, puis `-Upgrade` pour tester la mise à jour avec les MSI des versions 1.1.0, 1.0.1, 1.0.0 et de l’alpha conservés dans `dist`. Ces deux options lancent Windows Installer pour le compte courant dans un dossier de test.
