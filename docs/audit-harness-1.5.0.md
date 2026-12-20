# Audit ciblé de Kitten Harness 1.5.0

La revue couvre la version Windows x64, les échanges avec le moteur Mini, les connexions HTTP, les clés API, le chargement des fichiers locaux et le suivi d’entraînement.

## Problèmes corrigés

| Problème | Correction |
|---|---|
| Les demandes de l’Assistant et de la comparaison figuraient dans les arguments du processus Kitten. | Le Harness transmet désormais la demande et son contexte par l’entrée standard. Les anciennes commandes du moteur gardent leur fonctionnement. |
| Des fichiers de métadonnées surdimensionnés pouvaient provoquer des allocations excessives. | Le lecteur impose des limites pendant la lecture des profils, des préférences, de la disposition, des sauvegardes, des brouillons et des conversations. Les mesures d’entraînement traitent aussi les lignes de taille excessive. |
| Une mesure antérieure au point de reprise pouvait faire déborder le calcul de progression. | Le calcul ramène la progression dans l’intervalle entre le début et la fin. |
| La valeur temporaire utilisée pour préparer l’en-tête d’authentification était libérée comme une chaîne ordinaire. | La valeur temporaire est effacée à la libération. L’en-tête conserve le marquage sensible du client HTTP. |

## Dépendances et périmètre

`cargo audit` a relevé huit avis pour la dépendance facultative `zip 7.4.0` dans le fichier Cargo.lock. Le graphe des dépendances normales des deux exécutables Windows distribués, vérifié avec la fonctionnalité CUDA, ne contient ni `candle-core` ni `zip`. Aucun des huit avis ne correspond à ce graphe. Les autres configurations de compilation demandent leur propre vérification. [Base d’avis RustSec](https://rustsec.org/)

Les contrôles locaux couvrent la confidentialité des arguments, les limites de lecture, la protection des clés dans les réponses et le chargement d’un GGUF avec un serveur simulé. La revue ne couvre pas les serveurs des fournisseurs, les pilotes GPU, les clés personnelles ni les architectures GGUF prises en charge par Ollama.

Le graphe Windows contient encore des dépendances faisant l’objet d’alertes de maintenance. Burn utilise `bincode 2.0.1`, et la pile d’interface utilise `ttf-parser 0.25.1` et `owned_ttf_parser 0.25.1`. Les deux premières sont signalées comme non maintenues. La version d’`owned_ttf_parser` est retirée de la résolution des nouvelles installations, mais reste verrouillée ici. Leur remplacement implique de mettre à jour les bibliothèques qui les utilisent et de vérifier à nouveau les sauvegardes et le rendu des polices.
