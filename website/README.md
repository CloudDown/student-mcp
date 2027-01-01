# Site vitrine de student-mcp

La vitrine est une page statique. Ouvrir `index.html` ou lancer le serveur
depuis la racine du dépôt puis visiter <http://127.0.0.1:8000>.

```sh
python3 -m http.server 8000 --bind 127.0.0.1 --directory website
```

Pour publier, déployer `index.html`, `site.css`, `site.js` et le dossier
`assets/` sur un hébergement statique HTTPS. Aucune compilation nécessaire.

## Présentation

La palette **Papier** est définie dans `:root` au début de `site.css`.
L’accueil et le téléchargement partagent un fond ivoire quadrillé. Le bleu
historique (`#0066cc`) accompagne les étapes. Le rouge signale les actions
d’installation. Garder la balise `theme-color` en accord avec `--banner`.

Les [rendus de Milo](assets/masquotte/README.md), les illustrations et la
police variable DM Sans (latin, `@fontsource-variable/dm-sans@6.0.1`,
[licence SIL OFL 1.1](assets/dm-sans/LICENSE)) sont hébergés avec le site.

Sur téléphone, la bulle **Menu** regroupe les quatre liens. Sans JavaScript,
ils restent visibles. Jusqu’à 37 rem de large, le titre occupe toute la
largeur, Milo dépasse de la conversation et le château devient un accent à
côté du titre de l’étape 1. Sur un téléphone détecté, la section de
téléchargement renvoie vers `student-mcp.win` à ouvrir sur ordinateur au lieu
d’afficher les installeurs. La hauteur du clavier et de la barre d’adresse ne
détermine plus la disposition de l’accueil en portrait.

## Parcours et maintenance

1. **Trouve ton école** recherche un nom, un sigle ou un nom suivi de la ville.
   La coche verte sur le campus indique qu’un portail est renseigné dans l’app.
   Une fiche issue des données ouvertes affiche sa localisation et indique
   que l’adresse du portail reste à configurer.
   Après une modification de l’annuaire dans `src/resources/web/app.js`,
   lancer `python3 website/maintenance/sync-schools.py` depuis la racine.
   Seuls les noms, sigles et plateformes sont exportés.
2. **Copie ton lien MCP** relie les portails aux assistants. La sélection
   d’une école adapte le schéma à son portail. Les logos de `.bridge` servent
   aussi aux résultats de recherche. Leurs attributs `data-portal` doivent
   correspondre aux identifiants de `assets/schools.js`. L’exemple masqué
   dans `.mcp-link` suit le format `https://<identifiant>.student-mcp.win/mcp/<jeton>`.
   Ne jamais y insérer de lien réel.
3. **Pose ta question** propose quatre conversations fictives sur les devoirs,
   l’horaire, les notes et un oral. L’exemple des notes suppose 47 points
   acquis sur 60 et un examen sur 40. Si le calcul change, mettre à jour
   `#grades`. Les capacités des connecteurs sont
   documentées dans `tools/{GUIDE,DOCUMENTS,OMNIVOX-TOOLS}.md`.

Les conversations et la FAQ restent lisibles sans JavaScript. Le menu
repliable, la recherche d’école et le curseur de note utilisent `site.js`.

La page se termine sur le téléchargement et la flèche de retour en haut.
Sous Windows et macOS, le bouton d’accueil télécharge le fichier de la
dernière publication stable. Ailleurs, il mène au sélecteur de système,
qui fonctionne aussi sans JavaScript. Le terminal Linux reste clair et
`#copy` copie la même commande que celle du README du projet.

Après une retouche visuelle, si l’outillage est présent, lancer ces
vérifications depuis la racine du dépôt.

```sh
node ../.agents/skills/design-taste-frontend/scripts/lint.mjs website/index.html website/site.css website/site.js
node ../.agents/skills/design-taste-frontend/scripts/inspect.mjs website/index.html
```

## Données de l’annuaire

L’application locale et la vitrine chargent le même fichier `assets/institutions.js`
à la première recherche. Il contient les noms, lieux et, selon la source, sigles
ou identifiants publics. Les adresses de connexion viennent de la liste de
portails dans `src/resources/web/app.js`.

- **France**. Ministère de l’Éducation nationale, [Annuaire de l’éducation](https://www.data.gouv.fr/datasets/annuaire-de-leducation), lycées ouverts. Ministère de l’Enseignement supérieur, [Principaux établissements d’enseignement supérieur](https://data.enseignementsup-recherche.gouv.fr/explore/dataset/fr-esr-principaux-etablissements-enseignement-superieur/), établissements situés en France. Exports du 1er janvier 2027, [Licence Ouverte v2.0](https://www.etalab.gouv.fr/licence-ouverte-open-licence/).
- **Canada**. Adapté de Statistique Canada, [Base de données ouvertes sur les établissements d’enseignement](https://www150.statcan.gc.ca/n1/pub/37-26-0001/372600012022001-fra.htm), version 3.0.1. Niveaux CITE 3 et 4 ou plus, [Licence du gouvernement ouvert – Canada](https://open.canada.ca/fr/licence-du-gouvernement-ouvert-canada).
- **États-Unis**. NCES, [CCD](https://nces.ed.gov/ccd/psu_rev.asp) 2025–26 préliminaire et [PSS](https://nces.ed.gov/surveys/pss/pssdata.asp) 2023–24, écoles offrant au moins l’un des grades 9 à 12. [IPEDS](https://nces.ed.gov/ipeds/datacenter/DataFiles.aspx?year=2024) HD2024, établissements actifs qui délivrent des diplômes.

Pour régénérer le fichier depuis la racine du dépôt, utiliser un nouveau
répertoire de cache pour télécharger les exports. Réutiliser le même cache
pour rejouer la transformation sur les mêmes fichiers.

```sh
python3 website/maintenance/import-institutions.py --cache /tmp/student-mcp-institutions
```
