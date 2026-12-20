# Kitten Harness · 100 idées d’amélioration

Base de départ — Kitten Harness 1.0.1 pour Windows, 18 décembre 2026.

Les idées 001 à 010 sont intégrées à la 1.2.0. Les idées 011 à 020 sont intégrées à la 1.3.0. La prochaine série commence à la proposition 021. Les autres sont classées par thème. Coche les idées que tu veux retenir. Certaines, comme l’affichage progressif des réponses, nécessitent aussi une modification du moteur local. Aucun réentraînement de Mini n’est prévu dans cette liste.

## 001 à 010 · Intégrées dans la 1.2.0

- [x] **001 · Afficher les capacités du modèle actif** — Montrer deux exemples adaptés et une limite concrète avant la première demande. Pour dialogue-fr, préciser qu’il reconnaît quelques échanges courts et ne sait pas écrire un poème de façon fiable.
- [x] **002 · Modifier et renvoyer une demande** — Corriger une consigne passée et conserver les deux versions de la discussion.
- [x] **003 · Rechercher dans les messages** — Retrouver une phrase dans les questions et les réponses, avec un extrait et un lien vers le passage.
- [x] **004 · Prévisualiser un fichier JSONL** — Afficher dix exemples lisibles, avec l’instruction, la réponse et la répartition des données avant de lancer un calcul.
- [x] **005 · Vérifier le poste avant un entraînement** — Tester le moteur, le périphérique choisi, le dossier de sortie et l’espace disque. Expliquer comment résoudre chaque échec.
- [x] **006 · Estimer l’heure de fin** — Recalculer une fourchette après les premiers pas, en tenant compte des pauses de sauvegarde.
- [x] **007 · Suggérer quand arrêter** — Signaler que la validation ne progresse plus après plusieurs mesures. Montrer les valeurs et laisser le choix de continuer ou de sauvegarder.
- [x] **008 · Comparer deux sauvegardes** — Envoyer les mêmes demandes aux deux modèles à tour de rôle et afficher leurs réponses côte à côte.
- [x] **009 · Restaurer une discussion supprimée** — Conserver temporairement les discussions dans une corbeille locale, avec une commande de suppression définitive.
- [x] **010 · Mémoriser la disposition des fenêtres** — Restaurer la taille, la position et la largeur des panneaux. Recentrer la fenêtre si un écran a été débranché.

## 011 à 020 · Discussion et rédaction · Intégrées dans la 1.3.0

- [x] **011 · Interrompre une réponse** — Arrêter la génération en cours sans fermer la discussion ni perdre la demande.
- [x] **012 · Afficher la réponse progressivement** — Faire apparaître les mots à mesure que le moteur les produit, avec un indicateur quand le calcul démarre.
- [x] **013 · Prévenir quand le contexte déborde** — Surligner les anciens messages qui sortiront du contexte si la demande est envoyée.
- [x] **014 · Préparer un brouillon par discussion** — Retrouver le texte non envoyé après un changement d’onglet, avec conservation sur disque facultative.
- [x] **015 · Créer une bibliothèque de consignes** — Enregistrer ses demandes récurrentes avec des champs à remplir, par exemple le langage et le nom de la fonction.
- [x] **016 · Joindre un extrait de fichier** — Choisir les lignes d’un fichier texte local et vérifier le contenu exact qui sera transmis.
- [x] **017 · Citer une réponse** — Insérer uniquement le passage sélectionné dans la prochaine question.
- [x] **018 · Essayer une autre sauvegarde en cours de discussion** — Ouvrir une copie avec le nouveau modèle et indiquer les messages repris.
- [x] **019 · Afficher les blocs de code en couleur** — Détecter le langage annoncé et proposer un bouton de copie par bloc.
- [x] **020 · Signaler une réponse tronquée** — Expliquer qu’une génération a atteint la limite de tokens et proposer de réessayer avec une limite adaptée.

## Historique et organisation

- [ ] **021 · Renommer une discussion** — Remplacer le titre automatique sans toucher au premier message.
- [ ] **022 · Épingler une discussion** — Garder les échanges importants en haut de la liste même après de nouvelles conversations.
- [ ] **023 · Créer des dossiers de travail** — Séparer les essais Rust, les dialogues et les évaluations avec un modèle préféré par dossier.
- [ ] **024 · Ajouter des étiquettes** — Filtrer les conversations par plusieurs mots-clés, comme « à vérifier » et « exemple réussi ».
- [ ] **025 · Archiver les anciennes discussions** — Alléger la liste principale en gardant les échanges accessibles depuis la recherche.
- [ ] **026 · Mettre un message en favori** — Regrouper les réponses utiles dans une vue qui permet de retrouver leur contexte.
- [ ] **027 · Parcourir les variantes d’un échange** — Afficher les différentes branches créées par les modifications et revenir à une version précédente.
- [ ] **028 · Exporter une sélection en Markdown** — Choisir les messages à conserver et préserver les blocs de code dans un fichier .md.
- [ ] **029 · Transférer des discussions entre deux PC** — Créer une archive importable avec les titres et les références des modèles, puis prévisualiser les doublons à l’arrivée.
- [ ] **030 · Retrouver un modèle déplacé** — Réassocier une conversation en lecture seule à sa sauvegarde après vérification de son empreinte.

## Atelier de code

- [ ] **031 · Ouvrir un dossier de projet en lecture seule** — Parcourir son arborescence en excluant les dépendances, les fichiers secrets et les répertoires de compilation.
- [ ] **032 · Rechercher un symbole dans le projet** — Repérer les définitions et les usages d’une fonction Rust avant de sélectionner un extrait.
- [ ] **033 · Afficher les numéros de ligne** — Permettre de désigner précisément la partie du code à corriger ou à expliquer.
- [ ] **034 · Comparer une correction à l’original** — Montrer les suppressions et les ajouts ligne par ligne avant toute modification.
- [ ] **035 · Appliquer les changements choisis** — Valider chaque bloc et refuser l’écriture si le fichier a changé depuis la comparaison.
- [ ] **036 · Annuler une modification de code** — Garder une copie locale du fichier avant modification et vérifier les changements ultérieurs avant restauration.
- [ ] **037 · Formater un extrait Rust** — Prévisualiser le résultat de rustfmt sur une copie temporaire de l’extrait.
- [ ] **038 · Afficher les diagnostics du compilateur** — Relier chaque erreur à la ligne concernée dans l’éditeur intégré.
- [ ] **039 · Lancer les tests d’un projet approuvé** — Afficher la commande, le dossier et les risques d’exécution avant confirmation, puis séparer les succès des échecs.
- [ ] **040 · Préparer un résumé des modifications Git** — Lister les fichiers modifiés et proposer une sélection de différences à joindre à une demande, sans créer de commit.

## Préparation des données

- [ ] **041 · Créer un corpus par formulaire** — Saisir une instruction, une réponse, une source et une licence sans écrire de JSON à la main.
- [ ] **042 · Importer un tableau CSV** — Associer les colonnes aux champs attendus et prévisualiser les caractères accentués.
- [ ] **043 · Localiser les lignes invalides** — Afficher le numéro de ligne, le champ fautif et une proposition de correction avant export.
- [ ] **044 · Repérer les quasi-doublons** — Regrouper les exemples très proches et laisser choisir lesquels garder.
- [ ] **045 · Détecter les fuites entre partitions** — Signaler les variantes d’un même exemple ou les fichiers d’un même projet dispersés entre entraînement, validation et test.
- [ ] **046 · Répartir les exemples par groupe** — Générer les trois partitions de façon reproductible en gardant ensemble les exemples d’une même source.
- [ ] **047 · Visualiser les longueurs en tokens** — Tracer la distribution et lister les exemples qui dépassent la séquence choisie.
- [ ] **048 · Repérer les données sensibles** — Proposer de masquer les adresses, identifiants et clés probables dans une copie à vérifier.
- [ ] **049 · Documenter la provenance du corpus** — Regrouper auteurs, licences, révisions et autorisations, puis exporter une fiche avec le jeu de données.
- [ ] **050 · Versionner les corpus** — Comparer deux versions et retrouver les exemples ajoutés, retirés ou modifiés depuis une session.

## Pilotage des entraînements

- [ ] **051 · Enregistrer des profils d’entraînement** — Réutiliser les réglages d’un essai court, d’une phase dialogue ou d’un entraînement de nuit.
- [ ] **052 · Proposer un essai de quelques pas** — Vérifier le chargement, le calcul et la sauvegarde dans un dossier temporaire avant une longue session.
- [ ] **053 · Estimer la mémoire nécessaire** — Afficher une estimation de la RAM ou de la VRAM selon le modèle, le lot et la séquence, avec une marge d’incertitude.
- [ ] **054 · Mettre les sessions en file d’attente** — Enchaîner plusieurs configurations sans lancer deux calculs simultanés sur le même GPU.
- [ ] **055 · Programmer un démarrage** — Choisir une heure de lancement et signaler si le PC doit rester éveillé et le Harness ouvert.
- [ ] **056 · Mettre en pause après sauvegarde** — Libérer les ressources au prochain point de reprise et proposer de repartir du même état.
- [ ] **057 · Définir un arrêt automatique sur validation** — Choisir le nombre de mesures sans progrès et le gain minimal requis, avec sauvegarde avant arrêt.
- [ ] **058 · Limiter la durée d’un calcul** — Fixer une heure limite et réserver du temps pour écrire la dernière sauvegarde.
- [ ] **059 · Récupérer une session interrompue** — Au démarrage, repérer un arrêt inattendu et proposer la dernière sauvegarde complète vérifiée.
- [ ] **060 · Recevoir une notification Windows** — Prévenir en fin de session, sur erreur ou quand une décision est attendue, sans afficher de texte privé.

## Mesures et performances

- [ ] **061 · Suivre les ressources en direct** — Afficher CPU, RAM, GPU et VRAM disponibles pendant le calcul, en marquant les mesures indisponibles.
- [ ] **062 · Superposer plusieurs courbes** — Comparer les sessions sur une même échelle de temps ou de pas.
- [ ] **063 · Zoomer sur une portion du graphique** — Examiner une hausse brutale de perte et revenir à la vue complète en un clic.
- [ ] **064 · Annoter les événements** — Marquer les sauvegardes, reprises et changements de phase sur le graphique.
- [ ] **065 · Mesurer le coût des sauvegardes** — Afficher leur durée moyenne et la part du temps passée à écrire sur le disque.
- [ ] **066 · Historiser le débit** — Tracer les tokens par seconde sur une fenêtre glissante pour repérer les ralentissements.
- [ ] **067 · Détecter les valeurs anormales** — Signaler les pertes non finies ou les mesures qui cessent d’arriver, avec accès au dernier journal.
- [ ] **068 · Exporter les mesures en CSV** — Choisir les colonnes et la plage de pas à analyser dans un tableur.
- [ ] **069 · Comparer CPU et CUDA sur ce PC** — Exécuter le même essai court sur chaque périphérique disponible et séparer le démarrage du calcul continu.
- [ ] **070 · Mesurer la latence des réponses** — Distinguer le temps de chargement, le délai avant le premier token et la durée totale.

## Bibliothèque de modèles

- [ ] **071 · Donner un nom aux sauvegardes** — Afficher un alias lisible sans renommer le dossier dont dépendent les discussions.
- [ ] **072 · Rédiger une fiche modèle** — Consigner les données utilisées, les usages conseillés, les limites observées et les résultats des tests.
- [ ] **073 · Afficher la filiation des modèles** — Visualiser les reprises et les nouvelles phases sous forme d’arbre.
- [ ] **074 · Repérer la meilleure validation** — Mettre en évidence la sauvegarde complète qui obtient la plus faible perte sur une même validation.
- [ ] **075 · Vérifier l’intégrité des fichiers** — Contrôler les poids et les métadonnées avant chargement et identifier les fichiers manquants.
- [ ] **076 · Importer une sauvegarde externe** — Inspecter son format et sa compatibilité avant de la copier dans la bibliothèque.
- [ ] **077 · Exporter un modèle pour l’inférence** — Créer depuis l’interface une archive légère sans état d’optimiseur et préciser qu’elle ne permet pas une reprise complète.
- [ ] **078 · Protéger certaines sauvegardes** — Empêcher leur suppression lors d’un nettoyage tant qu’elles sont marquées comme protégées.
- [ ] **079 · Planifier le nettoyage du disque** — Prévisualiser les sauvegardes superflues, les discussions liées et l’espace récupérable avant confirmation.
- [ ] **080 · Choisir un modèle par outil** — Associer par exemple dialogue-fr à Discussion et documents à Générer, avec confirmation avant de changer de contexte.

## Évaluation et qualité

- [ ] **081 · Créer ses propres scénarios de test** — Définir des demandes, des résultats attendus et un critère de réussite par cas.
- [ ] **082 · Évaluer des échanges sur plusieurs tours** — Rejouer une suite de questions pour vérifier si les réponses utilisent le contexte précédent.
- [ ] **083 · Noter une réponse depuis le chat** — Marquer un résultat correct, incomplet ou hors sujet et joindre une remarque locale.
- [ ] **084 · Transformer une erreur en test** — Convertir une réponse ratée en cas de régression après saisie de la correction attendue.
- [ ] **085 · Comparer les réponses à l’aveugle** — Masquer et mélanger les noms des deux modèles jusqu’au vote de l’utilisateur.
- [ ] **086 · Ventiler les résultats par catégorie** — Séparer les scores de dialogue, de génération et de correction avec le nombre d’exemples évalués.
- [ ] **087 · Repérer les régressions** — Lister les tâches réussies par une ancienne version et ratées par la nouvelle.
- [ ] **088 · Tester les variantes de formulation** — Regrouper les demandes avec accents, fautes ou reformulations et mesurer la stabilité des réponses.
- [ ] **089 · Réserver le jeu de test final** — Distinguer les essais de validation des évaluations finales et consigner chaque utilisation du jeu réservé.
- [ ] **090 · Générer un rapport reproductible** — Rassembler les empreintes des modèles, la version du moteur, les réglages, les scores et les échecs dans un rapport local.

## Interface, confidentialité et maintenance

- [ ] **091 · Ajouter une palette de commandes** — Retrouver une action au clavier avec Ctrl + K, y compris les commandes peu visibles dans les panneaux.
- [ ] **092 · Créer un mode de lecture sans distractions** — Masquer les panneaux latéraux et élargir la conversation sans perdre la disposition précédente.
- [ ] **093 · Adapter la taille du texte** — Régler séparément le texte de l’interface et le code, avec aperçu avant validation.
- [ ] **094 · Proposer un thème à contraste élevé** — Distinguer les états par des symboles et des libellés en plus des couleurs.
- [ ] **095 · Tester l’affichage après une mise à jour** — Vérifier automatiquement les bordures, les boîtes de dialogue et les boutons de fenêtre à plusieurs niveaux de mise à l’échelle.
- [ ] **096 · Ouvrir une discussion temporaire** — Désactiver l’historique, les brouillons persistants et la corbeille pour un seul échange.
- [ ] **097 · Transmettre les demandes par l’entrée standard** — Éviter de placer le texte des conversations dans les arguments visibles du processus moteur.
- [ ] **098 · Chiffrer l’historique local** — Protéger les conversations enregistrées avec le compte Windows et expliquer les contraintes de récupération sur un autre PC.
- [ ] **099 · Préparer un diagnostic partageable** — Masquer les noms d’utilisateur et les chemins personnels, exclure les conversations et prévisualiser le rapport avant export.
- [ ] **100 · Vérifier les mises à jour à la demande** — Afficher les changements et contrôler la signature du paquet avant de proposer son installation.
