# Site vitrine de student-mcp

Ouvrir `index.html` dans un navigateur, ou lancer depuis la racine du dépôt :

```sh
python3 -m http.server 8000 --bind 127.0.0.1 --directory website
```

Visiter <http://127.0.0.1:8000>. Pour publier, déployer le contenu de `website/`
sur un hébergement statique HTTPS. Aucun serveur applicatif ni compilation.

Les boutons Windows et macOS utilisent les fichiers de la dernière release stable.
Sous Linux, la commande utilise le même script que le README du projet.
Les visiteurs n’ont pas à ouvrir le dépôt pour installer l’application.
Lorsque Windows ou macOS est reconnu, le bouton au centre du premier écran
télécharge le fichier et un lien juste dessous donne accès au guide et aux
autres versions. Sinon, le bouton ouvre le guide. Son sélecteur de système
reste utilisable même sans JavaScript. Sur mobile, en HTTPS, le
partage natif propose l’adresse de cette fiche si le navigateur le permet.

## Versions de la vitrine

La page principale utilise la palette Vanille de la **V5**. Dans
[le comparateur](versions.html), la navigation et la mise en page restent
identiques : seules les couleurs changent. **Ouvrir** affiche la version seule.
Le comparateur utilise le serveur local ; les liens directs fonctionnent aussi
depuis le disque.

| Version | Accueil | Démo | Assistants |
| --- | --- | --- | --- |
| [V1 · Originale](version-1/index.html) | Jaune vif | Turquoise | Bleu nuit |
| [V2 · Vanille](version-2/index.html) | Jaune pâle | Bleu ciel | Bleu glacier |
| [V3 · Ciel](version-3/index.html) | Bleu ciel | Abricot | Jaune pâle |
| [V4 · Pêche](version-4/index.html) | Pêche | Bleu d’origine | Pêche clair |
| [V5 · Vanille actuelle](version-5/index.html) | Jaune pâle | Bleu ciel | Bleu glacier |

Toutes les versions utilisent la même navigation en bulles, le même contenu,
`site.css` et `site.js` à la racine de `website/`. Seul `palette.css` varie.
Elles se terminent sur le téléchargement, sans pied de page, avec une flèche
discrète pour revenir en haut. V2 et V5 ont actuellement la même palette Vanille.

À chaque changement majeur, réserver le numéro suivant dans `website/` :

```sh
python3 website/maintenance/save-version.py 6
```

Le script copie la page principale, sa palette, `site.css` et `site.js` dans
`version-6/` puis on travaille dans ce dossier. Il refuse d’écraser une version.
Les images, les vidéos et l’annuaire restent dans `assets/`. Pour une version
qui ne change que les couleurs, ajouter `--palette-only` : les versions
partagent ainsi la mise en page et les interactions. Si `palette.css` existe
déjà dans le nouveau dossier, le script le conserve et lit `--banner` pour la
couleur de l’onglet.

Pour publier une version, reporter son HTML dans `website/index.html` en
gardant le titre sans numéro et en retirant `noindex`. Utiliser `assets/`
pour les médias et les chemins de la version pour ses feuilles de style et
son script. Aligner la balise `theme-color` sur `--banner`.

Dans `versions.html`, donner un nouveau `data-layout` au lien de chaque
refonte. Deux variantes de couleur d’une même page partagent cet attribut
pour changer de palette sans recharger la démo. Entre deux mises en page,
le comparateur recharge la page et retrouve la section et les choix radio.

## Direction artistique

Les logos et les extraits vidéo des guides viennent de
`src/resources/assets/`. Les captures montrent l’interface
`src/resources/web/` en français, avec les données de démonstration de
`tools/capture-readme.mjs`. L’accueil présente un échange fictif sur un labo
d’osmose. Milo précise quoi remettre, où le déposer et pour quand.

Le rouge est réservé à l’installation. À partir de la V2, le bleu d’origine
(`#0066cc`) relie les titres et les sélections. Les fonds restent clairs, y
compris pour les guides. La bulle de conversation sert de cadre à la
démo et aux réponses. Le diplômé du logo (`diplome.webp`, `clin-doeil.webp`),
le réveil, le crayon, la fiole et les livres sont des rendus 3D créés pour le site.
L’en-tête des anciennes versions utilise les variantes 3D de Milo dans
`assets/masquotte/`, dérivées de `clin-doeil.webp` et `diplome.webp`, sans
ajout d’accessoire ni modification du visage. L’onglet du site reprend le Milo
souriant via `assets/favicon-64.png`, lui aussi généré depuis ce rendu 3D.

Les ressources sont incluses dans le site pour permettre un déploiement
indépendant. La conversation est directement dans le HTML. Sans JavaScript,
les sélecteurs et les exemples par plateforme restent utilisables et les liens
vidéo ouvrent les guides complets. Avec JavaScript, les guides disposent de
chapitres. Les vidéos se chargent à la demande.

## Actualiser le contenu

- **Établissements** : lancer `python3 website/maintenance/sync-schools.py` à la
  racine après une modification de l’annuaire dans `src/resources/web/app.js`.
  Seuls les noms, sigles et plateformes sont exportés. La recherche se fait dans
  le navigateur, sans connexion à une école. Une entrée n’atteste pas que
  l’établissement autorise toutes les fonctions du connecteur.
- **Exemples par plateforme** : les capacités sont documentées dans
  `tools/{GUIDE,DOCUMENTS,OMNIVOX-TOOLS}.md`. Les notes, le MIO, le commentaire
  et la grille sont fictifs et indépendants de l’école sélectionnée. Le calcul
  Moodle suppose 47 points acquis sur 60 et un examen sur 40. En cas de
  changement, mettre à jour `#grades` et `showGrade()` ensemble.
- **Guides** : pour chaque assistant, `assets/guide-{assistant}.mp4` assemble
  les trois clips `menu`, `form`, `chat` de `src/resources/assets/guides/`,
  dans cet ordre (FFmpeg, démultiplexeur `concat`, `-c copy -movflags +faststart`).
  Le poster `.webp` associe le logo à un agrandissement du menu filmé. Dans
  `index.html`, `data-form` et `data-chat` donnent les débuts des chapitres
  en secondes, cumulés depuis le début du guide. Vérifier les légendes dans
  `index.html` et `site.js` après chaque modification. Servir les MP4 avec les
  requêtes HTTP Range si possible ; sinon, un saut peut nécessiter une copie
  du guide en mémoire.

Après une retouche visuelle, si l’outillage est présent, vérifier chaque version
séparément, par exemple pour la V5 :

```sh
node ../.agents/skills/design-taste-frontend/scripts/lint.mjs website/version-5
node ../.agents/skills/design-taste-frontend/scripts/inspect.mjs website/version-5/index.html
```
