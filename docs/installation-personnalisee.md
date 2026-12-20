# Installer Kitten Harness 1.0.0 sous Windows

Lancez **Kitten-Harness-1.0.0-Setup-x64.exe**, puis cliquez sur **Installer**. L’installateur est une application Rust autonome. Il contient les exécutables, deux modèles Mini et les exemples. L’installation est prévue pour le compte Windows courant et ne demande pas les droits administrateur.

Le dossier d’installation est `%LOCALAPPDATA%\Programs\Kitten Harness Desktop`. Le raccourci **Kitten Harness 1.0.0** apparaît dans le menu Démarrer. Le raccourci Bureau est facultatif. En fin d’installation, **Ouvrir Kitten Harness** lance l’Assistant.

Le sélecteur de l’écran d’accueil propose les 20 langues du Harness. Il traduit le parcours d’installation, de réparation et de désinstallation. Le désinstallateur réutilise la langue choisie lors de l’installation. Une première installation l’utilise aussi pour le Harness. Si des préférences du Harness existent, elles sont conservées. Les détails d’erreur du système restent dans leur langue d’origine.

## Données et entretien

Le nouvel installateur utilise son propre dossier. Une ancienne installation MSI reste enregistrée séparément et ses données restent à leur emplacement. Si vous transférez vos discussions, préférences ou sessions, fermez d’abord les deux applications. Copiez seulement les fichiers personnels souhaités de l’ancien dossier `runs` dans le nouveau.

Pour réparer une installation, relancez le programme d’installation. Pour la retirer, ouvrez **Paramètres → Applications → Applications installées**, cherchez **Kitten Harness**, puis choisissez **Désinstaller**. Le programme conserve les données personnelles et les fichiers installés que vous avez modifiés. Le programme de maintenance reste disponible dans `%LOCALAPPDATA%\KittenCode\Kitten Harness Setup`.

L’installateur n’est pas signé. Son empreinte SHA-256 figure dans le fichier `SHA256SUMS.txt` adjacent.

## Créer le fichier de distribution

Depuis la racine du projet, exécutez `pwsh -NoProfile -File packaging/windows/package-custom.ps1`. Le script vérifie l’archive portable de référence et intègre ses deux démos aux exécutables assemblés. Il produit le programme d’installation dans `dist/1.0.0-custom`.
