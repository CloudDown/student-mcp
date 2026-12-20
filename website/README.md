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
Le bouton d’accueil mène directement au fichier sur Windows et macOS lorsque
le système est reconnu. « Obtenir l’app » ouvre la fiche d’installation, où
le sélecteur reste utilisable même sans JavaScript. Sur mobile, en HTTPS, le
partage natif propose l’adresse de cette fiche si le navigateur le permet.

## Direction artistique

Les logos et les extraits vidéo des guides viennent de
`src/resources/assets/`. Les captures montrent l’interface
`src/resources/web/` en français, avec les données de démonstration de
`tools/capture-readme.mjs`. Les trois réponses de l’accueil et leurs extraits
renvoient à la même fiche de labo fictive.

`site.css` reprend le bleu, le gris et le blanc de
`src/resources/web/app.css`. La bulle de conversation sert de cadre à la
démo et aux réponses. Le diplômé du logo (`diplome.webp`, `clin-doeil.webp`),
le réveil, le crayon, la fiole et les livres sont des rendus 3D créés pour le site.

Les ressources sont incluses dans le site pour permettre un déploiement
indépendant. Sans JavaScript, la démo ouvre directement le PDF, les sélecteurs
et les extraits par plateforme restent utilisables et les liens vidéo ouvrent
les guides complets. Avec JavaScript, le passage pertinent est surligné et les
guides disposent de chapitres. Les vidéos se chargent à la demande.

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
- **Fiche de démonstration** : imprimer `maintenance/laboratoire-2.html` en PDF
  (A4, arrière-plans activés, sans en-têtes) pour actualiser
  `assets/laboratoire-2.pdf`. `assets/fiche.webp` en est une vignette.
  L’extrait lisible dans `index.html` (dialog `#excerpt`) reprend les passages
  de cette fiche ; le garder synchronisé avec le PDF et les exemples de
  `site.js`.

Après une retouche visuelle, si l’outillage est présent, lancer
`node ../.agents/skills/design-taste-frontend/scripts/lint.mjs website` puis
`node ../.agents/skills/design-taste-frontend/scripts/inspect.mjs website/index.html`.
