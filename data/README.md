# Données de démonstration

Exemples synthétiques créés pour ce projet, sans récupération de dépôts externes. Les exemples des fichiers JSONL sont proposés sous [CC0-1.0](https://creativecommons.org/publicdomain/zero/1.0/). Cette indication concerne les exemples uniquement.

## `assistant.jsonl` (nouveau corpus, modèle Small/Medium)

Généré par `python tools/generate_assistant_corpus.py`. Il ne faut pas le concaténer avec les fichiers ci-dessous.

- 1 655 exemples : 1 076 d'entraînement, 336 de validation, 243 de test.
- Code Rust : fonctions seules (`fn …`) pour la complétion, paires `Corrige\n…` avec un diff `- …\n+ …`, et paires `Explique\n…` avec une phrase en français.
- Dialogue français : paires `instruction`/`text` sur 14 thèmes (salutations, identité, capacités, limites, code, heure, météo, blague, etc.).
- La partition est fixée par famille de fonction ou par thème de dialogue. Une famille ou un thème n'apparaît que dans une seule partition.
- Les corrections existent dans les trois partitions (16 / 6 / 7).
- Le tokenizer BPE sur ce corpus atteint 975 tokens (cible configurée : 2 048).

## Anciens corpus

- `demo.jsonl` contient 43 exemples d'entraînement, 3 de validation et 3 de test.
- `arithmetic.jsonl` reprend ces exemples et ajoute 128 variantes d'entraînement en Rust portant sur les opérandes, les types et les corrections. Ne pas concaténer les deux fichiers.
- `dialogue-fr.jsonl` contient 210 exemples d'entraînement, 9 de validation et 9 de test. Il couvre sept réponses courtes en français, avec des variantes de formulation et quelques échanges sur plusieurs tours. Cet exercice évalue la reconnaissance de formulations proches, sans mesurer la conversation générale.

Chaque ligne porte `source`, `license`, `split`, `text` et éventuellement `instruction`. Une instruction décrit la demande et le texte fournit la réponse. Les trois complétions Rust de test ont leurs assertions dans kitten-evaluation. Deux corrections supplémentaires sont réservées dans le code d'évaluation. Les exemples apparentés rendent ce jeu trop petit et trop homogène pour conclure à une généralisation.

Pour un nouveau corpus, documenter l'origine, la révision, l'auteur, les autorisations et obligations, puis conserver les notices. Vérifier manuellement les droits avant import. Isoler les projets apparentés avant de définir les partitions. Retirer secrets et données privées. La vérification logicielle contrôle la présence d'une source et une liste restreinte d'identifiants SPDX (CC0-1.0, MIT, Apache-2.0). Elle ne prouve aucun droit. Elle normalise les fins de ligne CRLF du texte, rejette les contenus vides et les octets nuls, déduplique les paires instruction et texte après suppression des blancs périphériques du texte, et refuse les doublons entre partitions. Elle ne détecte pas les quasi-doublons.
