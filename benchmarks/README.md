# Mesures locales du 17 décembre 2026

Windows x64, 16,87 Go de mémoire physique, RTX 3050 Laptop 4 096 Mio, pilote NVIDIA 621.47. Compilation Rust 1.100.1 optimisée sauf mention contraire. Mesures exploratoires sur une machine utilisée en parallèle pour compiler. Elles ne constituent ni un classement ni une prévision pour un autre modèle.

## Que sait faire Mini ?

Le [premier essai](baseline.json) avec 43 exemples d'entraînement et 400 pas échoue aux cinq tâches. Le corpus enrichi porte le nombre d'exemples d'entraînement à 171. Un nouvel entraînement par document de 6 000 pas, 200 002 tokens présentés avec répétitions, a pris 53,29 s sur CPU. Les exemples de démonstration sont bien reproduits, mais la perte de validation sur le flux mixte passe de 3,64 au pas 1 000 à 5,68 au pas 6 000. Le modèle surapprend. Ces pertes portent sur trois documents seulement. La validation concatène les documents, même quand l'entraînement les isole.

| Même Mini à 6 000 pas | Compilation | Fonctions correctes | Diffs exacts | Tokens totaux | Tokens par réussite |
|---|---:|---:|---:|---:|---:|
| [Libre, FP32](quality-006000.json) | 0/3 | 0/3 | 0/2 | 196 | indéfini |
| [Rust contraint, FP32](rust-expr.json) | 3/3 | 1/3 | 2/2 | 200 | 66,7 |
| [Rust contraint, Q8 restauré](q8-rust-expr.json) | 3/3 | 1/3 | 2/2 | 200 | 66,7 |
| [Rust contraint, Q4 restauré](q4-rust-expr.json) | 3/3 | 0/3 | 2/2 | 200 | 100 |

Le modèle complète les signatures de `next`, `twice` et `product`. La réponse FP32 guidée donne respectivement `n + 1`, `n - n` et `a - b - b * 0`. Seule la première passe les assertions. Les erreurs montrent qu'un programme peut compiler tout en donnant le mauvais résultat. Pour les deux corrections, la grammaire recopie la ligne à enlever depuis la demande et le modèle propose le remplacement. Le jeu était connu pendant le développement de la grammaire. Ce sont des contrôles de régression proches des exemples d'entraînement, sans valeur statistique générale.

L'évaluateur accepte uniquement de courtes expressions arithmétiques sur une liste de caractères autorisés, puis demande à rustc de produire des métadonnées et d'évaluer des assertions constantes. Les réponses rejetées sont comptées comme échecs. Aucun binaire généré n'est exécuté. La correction est comparée textuellement au diff attendu après suppression des blancs aux extrémités. Le ratio divise tous les tokens d'entrée et de sortie, échecs compris, par le nombre de tâches réussies. En mode guidé, le préfixe imposé est compté comme entrée.

## Stockage et tokenizer

Le fichier FP32 de Mini fait 429 024 octets. L'export [Q8](q8.json) fait 117 612 octets avec une erreur quadratique moyenne sous racine de 0,000796 sur les poids. Le [Q4](q4.json) fait 64 196 octets avec une erreur de 0,014394. Le format Kitten utilise des blocs symétriques de 64 éléments, une échelle FP32 par bloc et des codes décalés empaquetés dans des octets Safetensors. Les résultats après restauration utilisent le calcul FP32. La quantification lit tout le fichier en RAM et réserve des buffers temporaires. Elle est destinée à Mini sur cette machine. Le résultat Q4 invite à tester des méthodes de calibration et un traitement distinct des couches sensibles.

BPE par octets, sans normalisation Unicode, avec six contrôles hors du texte ordinaire. Apprentissage sur train seulement. Sur [99 octets de validation](tokenizer.txt) du premier corpus, les tailles effectives 262, 288, 320 et 360 produisent 99, 73, 64 et 61 tokens. La cible de 384 s'arrête faute de paires assez fréquentes. À 320, la réduction est de 35,4 % par rapport aux octets bruts, hors contrôles. Le même essai sur le [corpus élargi](tokenizer-arithmetic.txt) donne 99, 83, 64 et 60 tokens. Le code BPE recalcule les fréquences à chaque fusion. Aucune mesure ne justifie encore 49 152 tokens.

## Inférence locale avec et sans cache

Mini FP32 au pas 400, lot 1, préfixe synthétique BOS suivi de caractères a. Une passe de chauffe dans chaque mode, puis trois répétitions à 64 tokens et deux aux longueurs supérieures. Décodage glouton à longueur imposée sans EOS. Le débit inclut la lecture du préfixe et les transferts de logits, hors chargement des poids et décodage du texte. Les séquences des deux passes de chauffe concordent. Les chiffres dépendent des formes des tenseurs et des charges de fond.

| Calcul | Entrée + sortie | Tokens/s sans cache | Tokens/s avec cache | Premier token avec cache | Pic RAM processus | Pic VRAM global |
|---|---:|---:|---:|---:|---:|---:|
| [CPU](cpu-64.jsonl) | 64 + 12 | 171,5 | 730,8 | 4,57 ms | 7,9 Mio | — |
| [CUDA](gpu-64.jsonl) | 64 + 12 | 98,5 | 77,3 | 11,72 ms | 248,1 Mio | 575 Mio |
| [CUDA](gpu-1024.jsonl) | 1 016 + 8 | 128,9 | 149,4 | 5,92 ms | 261,1 Mio | 645 Mio |
| [CUDA](gpu-2048.jsonl) | 2 040 + 8 | 54,2 | 144,7 | 16,58 ms | 246,1 Mio | 997 Mio |

La RAM est le maximum du working set du processus pour les deux modes. La VRAM correspond au plus grand échantillon de nvidia-smi toutes les 100 ms sur le GPU 0, applications tierces et compilation des kernels incluses. Des pointes peuvent échapper à cet échantillonnage. Le cache conserve uniquement les têtes KV, concatène les nouveaux éléments et limite la projection finale à la dernière position. Le gain varie selon la longueur. La concaténation recopie encore des données.

## Entraînement et reprise

Le [premier entraînement CPU](train-cpu.jsonl) a traité 38 400 tokens en 6,98 s, validation et sauvegardes comprises. En reprenant le pas 300 avec AdamW, les poids obtenus au pas 400 étaient identiques. La comparaison automatisée vérifie les valeurs de métadonnées et les octets des tenseurs séparément, car l'ordre des champs JSON peut varier. Les [mesures par document](train-documents.jsonl) et les [50 pas CUDA](train-cuda.jsonl) sont fournis. Sur la RTX en release, les 4 800 tokens d'entraînement ont pris 10,73 s avec deux validations et deux sauvegardes. Le premier pas a absorbé 5,77 s, dont la compilation à la volée. Aucun débit cloud mesuré. Les tarifs et le calcul d'un essai court figurent dans [le plan Modal](../docs/modal.md).

## Dimensions et mémoire

| Profil | Couches | Largeur | Têtes Q / KV | MLP | Vocabulaire | Contexte | Paramètres |
|---|---:|---:|---:|---:|---:|---:|---:|
| Mini | 2 | 64 | 4 / 2 | 160 | 320 | 2 048 | 106 816 |
| 1B | 20 | 2 048 | 16 / 4 | 5 504 | 49 152 | 16 384 | 986 793 984 |
| 3B | 28 | 3 072 | 24 / 6 | 8 192 | 49 152 | 16 384 | 2 925 702 144 |
| 5B | 36 | 3 584 | 28 / 7 | 9 728 | 49 152 | 16 384 | 5 097 913 856 |

Le visiteur Burn additionne les formes des paramètres du réseau implémenté avant matérialisation. Vérification croisée avec le comptage des poids alloués sur un petit modèle de test et avec la taille des tenseurs Mini. Pour une largeur D, L couches, V entrées, K canaux KV et une largeur intermédiaire F, le calcul est `D × [V + 1 + L × (2D + 2K + 3F + 2)]`. K vaut le nombre de têtes KV multiplié par la largeur d'une tête. Une seule table d'embeddings, aucune projection avec biais, deux RMSNorm par bloc et une finale. RoPE n'a aucun poids appris. Le modèle est causal, avec GQA et SwiGLU. Les dérivées sont vérifiées sur les embeddings, Q, K et la branche de porte.

Pour le 5B, les poids FP32 représenteraient 20 391 655 424 octets. En Q4 avec échelles FP32, prévoir environ 2 735 Mio avant en-têtes. Pour une séquence, le cache FP16 hypothétique ajouterait 126, 252 ou 2 016 Mio à 1 024, 2 048 ou 16 384 tokens. Le cache FP32 actuel en demanderait le double. À 2 048 tokens, une seule matrice de scores de 28 têtes en FP32 occupe déjà 448 Mio. Il faut encore prévoir les autres allocations, le pilote et le bureau. **Aucune inférence 5B sur cette carte n'a été validée.** Le chargement quantifié direct, l'attention fusionnée et le déchargement partiel en RAM restent à réaliser.
