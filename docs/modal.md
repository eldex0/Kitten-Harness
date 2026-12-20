# Essai Modal sur un seul GPU

**Aucun calcul distant effectué.** Docker et la CLI Modal étaient absents du poste. Cette recette reste à valider sous Linux. L'application, le modèle et l'entraînement sont écrits en Rust. L'outil Modal est externe au projet. L'image utilise [CUDA de NVIDIA](https://hub.docker.com/r/nvidia/cuda/tags) et le chargement dynamique de NVRTC. La compilation ne demande aucun GPU. La version de Rust de l'image de construction suit le tag bookworm et doit être figée par digest après qualification.

## Estimer le plafond avant de décider

Les [tarifs affichés par Modal](https://modal.com/pricing) donnent 0,000206 USD par seconde pour un L4. Pour une [Sandbox](https://modal.com/docs/guide/sandbox-resources), compter aussi 0,00003942 USD par cœur physique et par seconde ainsi que 0,00000667 USD par Gio et par seconde. Exemple avec un L4, un cœur et 4 Gio constants, soit 0,00027210 USD/s ou 0,97956 USD/h. Dix minutes dans ces conditions coûteraient environ 0,1633 USD. Ce calcul exclut les dépassements CPU/RAM, l'image, les volumes, le réseau, les suppléments régionaux et les crédits. Il ne garantit aucun plafond de facturation. Revoir les prix et les limites du compte avant un essai.

Les temps du CPU et de la RTX locale ne permettent pas de prédire le débit d'un L4. Les deux pas de vérification CUDA locaux ont pris 15,37 s en mode debug, initialisation comprise dans la boucle. Un pilote distant doit mesurer séparément le démarrage, les compilations de kernels, le débit stabilisé, les sauvegardes et la consommation facturée. La CLI additionne les secondes de la boucle du processus courant au tarif fourni. Une reprise redémarre ce chronomètre.

## Procédure manuelle susceptible d'engendrer des frais

Depuis la racine, contrôler le contexte Docker, le compte et les données, puis suivre les instructions de [configuration](https://modal.com/docs/guide/getting-started). Le fichier .dockerignore exclut les sorties, les données privées et les secrets. Les seules données copiées sont les corpus synthétiques. Ne pas importer le répertoire de travail entier comme volume.

```text
modal image build --name kitten-rust:pilot -f Dockerfile .
modal volume create kitten-checkpoints
modal shell --image kitten-rust:pilot --gpu L4 --cpu 1 --memory 4096 --volume kitten-checkpoints --no-pty --cmd "kitten train --cuda --config /kitten/configs/mini.json --data /kitten/data/demo.jsonl --out /mnt/kitten-checkpoints/pilot --steps 100 --save-every 25 --hourly-usd 0.97956"
```

La commande [image build](https://modal.com/docs/cli/latest/image) publie une image dans l'espace Modal. [modal shell](https://modal.com/docs/cli/latest/shell) crée une Sandbox temporaire. Vérifier la visibilité des dossiers de sauvegarde sur le [volume](https://modal.com/docs/guide/volumes) après fermeture, puis tester une reprise avec le dernier dossier complet. Éviter les écrivains concurrents. Un renommage local ne garantit pas la persistance distante. Le conteneur final est prévu pour l'entraînement. L'évaluation via rustc se fait sur le poste de développement.

Calculer le coût de calcul du même profil à partir de son débit mesuré, pour un objectif de T tokens et un tarif horaire H, avec `kitten cost --tokens T --measured-tps D --hourly-usd H`. Ajouter les coûts hors boucle. Pour chaque changement d'architecture ou de matériel, refaire un essai. Aucun coût total 5B crédible sans nombre de tokens, mesures du profil correspondant et stratégie de parallélisme.

## Conditions avant de monter en taille

Le 1B représente environ 14,7 Gio de poids, gradients et moments AdamW en FP32, avant activations, temporaires et sauvegarde. Le 3B atteint 43,6 Gio et le 5B 76,0 Gio pour ces seuls états. La garde de la CLI est plus prudente. Les dimensions 5B demandent de revoir la précision, le partitionnement des états, la mémoire d'attention et la sauvegarde. Le moteur actuel est mono-GPU. Suspendre la montée en taille tant que qualité, mémoire de pointe et reprise n'ont pas été validées au palier précédent.
