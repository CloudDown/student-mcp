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
télécharge le fichier. Sur les autres appareils, il mène directement au choix
du système. Les consignes pour Windows et macOS se déplient sous le bouton de
téléchargement. Le sélecteur de système reste utilisable même sans JavaScript.

## Versions de la vitrine

La page principale utilise la palette Papier de la **V14**. Les 15 versions
restent disponibles par leurs liens directs et dans [le comparateur](versions.html).
Aucun sélecteur de couleurs n’est affiché dans l’en-tête des pages.
Dans [le comparateur](versions.html), la navigation et la mise en page restent
identiques. Seules les couleurs changent. Les flèches et la liste permettent
de parcourir les 15 versions sans recharger l’aperçu. Chaque palette possède
son lien, comme [V6 Miel](versions.html#v6). **Ouvrir** affiche la version seule.
Le comparateur utilise le serveur local ; les liens directs fonctionnent aussi
depuis le disque.

| Version | Accueil | Démo | Papier des exemples |
| --- | --- | --- | --- |
| [V1 · Originale](version-1/index.html) | Jaune vif | Turquoise | Bleu nuit |
| [V2 · Vanille](version-2/index.html) | Jaune pâle | Bleu ciel | Bleu glacier |
| [V3 · Ciel](version-3/index.html) | Bleu ciel | Abricot | Jaune pâle |
| [V4 · Pêche](version-4/index.html) | Pêche | Bleu d’origine | Pêche clair |
| [V5 · Vanille](version-5/index.html) | Jaune pâle | Bleu ciel | Bleu glacier |
| [V6 · Miel](version-6/index.html) | Miel | Bleu clair | Bleu pâle |
| [V7 · Riviera](version-7/index.html) | Turquoise | Abricot | Crème |
| [V8 · Sorbet](version-8/index.html) | Corail | Menthe | Vert pâle |
| [V9 · Lavande](version-9/index.html) | Lilas | Pêche | Bleu pâle |
| [V10 · Soleil](version-10/index.html) | Jaune doré | Turquoise | Menthe |
| [V11 · Lagon](version-11/index.html) | Bleu lagon | Jaune | Vanille |
| [V12 · Pistache](version-12/index.html) | Pistache | Bleu clair | Bleu glacier |
| [V13 · Framboise](version-13/index.html) | Rose | Bleu ciel | Bleu pâle |
| [V14 · Papier](version-14/index.html) | Ivoire | Bleu brume | Sable |
| [V15 · Crépuscule](version-15/index.html) | Abricot | Mauve | Bleu nuit |

Toutes les versions utilisent la même navigation en bulles, le même contenu,
`site.css` et `site.js` à la racine de `website/`. Seul `palette.css` varie.
Elles se terminent sur le téléchargement, sans pied de page, avec une flèche
discrète pour revenir en haut. V2 et V5 ont actuellement la même palette Vanille.
Les copies `site.css` et `site.js` dans `version-5/` sont des instantanés à
synchroniser avec ceux de la racine après une modification.

À chaque changement majeur, réserver le numéro suivant dans `website/` :

```sh
python3 website/maintenance/save-version.py 16
```

Le script copie la page principale, sa palette, `site.css` et `site.js` dans
`version-16/` puis on travaille dans ce dossier. Il refuse d’écraser une version.
Les images et l’annuaire restent dans `assets/`. Pour une version
qui ne change que les couleurs, ajouter `--palette-only` : les versions
partagent ainsi la mise en page et les interactions. Si `palette.css` existe
déjà dans le nouveau dossier, le script le conserve et lit `--banner` pour la
couleur de l’onglet.

Pour publier une version, reporter son HTML dans `website/index.html` en
gardant le titre sans numéro et en retirant `noindex`. Utiliser `assets/`
pour les médias et les chemins de la version pour ses feuilles de style et
son script. Aligner la balise `theme-color` sur `--banner`.

Déclarer le numéro, le nom et les deux couleurs de chaque nouvelle palette
dans `assets/palettes.js`, partagé par le comparateur. Pour une
refonte de la mise en page, ajouter un cinquième champ avec un identifiant
distinct de `commun`. Entre deux mises en page,
le comparateur recharge la page et retrouve la section et les choix radio.

## Direction artistique

La palette par défaut est **Papier** (V14) : fond ivoire quadrillé, bleu
historique (`#0066cc`) et touches de jaune surligneur. Le quadrillage est une
mosaïque SVG claire, posée sur le bandeau d’accueil et le téléchargement. Les
autres palettes restent disponibles dans les dossiers `version-1/` à
`version-15/` et dans le comparateur. Sur les V1 et V15, le papier incliné
placé derrière les exemples prend la teinte bleu nuit `--guides`.

Le rouge est réservé au téléchargement et à la copie de la commande. Milo 3D,
les bulles et les accessoires accompagnent les étapes ; le favicon reprend le
Milo souriant. La police variable DM Sans (latin, `@fontsource-variable/dm-sans@6.0.1`)
est hébergée avec le site sous [licence SIL OFL 1.1](assets/dm-sans/LICENSE).
Les conversations reprennent les codes de ChatGPT (texte sans empattement) et
de Claude (texte à empattement), sans imiter une vraie fenêtre de l’application.

Le parcours tient en trois étapes numérotées.

1. **Trouve ton école**. La recherche vérifie le nom ou le sigle dans l’annuaire
   intégré. Une entrée reconnue affiche une coche verte animée, le portail de
   l’école sur la carte étudiante et sa consigne de connexion. Un simple préfixe
   reste une suggestion ; un sigle ou un nom exact confirme l’école. La coche
   atteste seulement la présence dans l’annuaire, jamais une connexion réussie.
2. **Copie ton lien MCP**. Le schéma relie les portails aux assistants. Après
   le choix de l’école, il ne montre que son portail et les quatre assistants.
   Le lien public est un exemple, à coller dans les réglages de l’assistant.
3. **Pose ta question**. Les quatre sujets (Devoirs, Horaire, Notes, Oral)
   changent la conversation. Le curseur de l’exemple « Notes » fait varier la
   note finale visée.

La FAQ et le téléchargement viennent ensuite. La conversation d’accueil, les
quatre exemples et la FAQ sont inclus dans le HTML et restent lisibles sans
JavaScript. La recherche d’école, le curseur de note et le comparateur
nécessitent JavaScript. Le terminal Linux garde un fond clair
sur toutes les palettes et ne reprend jamais une couleur sombre de palette.

## Actualiser le contenu

- **Établissements**. Lancer `python3 website/maintenance/sync-schools.py` à la
  racine après une modification de l’annuaire dans `src/resources/web/app.js`.
  Seuls les noms, sigles et plateformes sont exportés. La recherche se fait dans
  le navigateur, sans connexion à une école. La coche verte confirme uniquement
  que l’école figure dans l’annuaire ; une entrée n’atteste pas que
  l’établissement autorise toutes les fonctions du connecteur.
- **Questions par sujet**. Les capacités sont documentées dans
  `tools/{GUIDE,DOCUMENTS,OMNIVOX-TOOLS}.md`. Les devoirs, l’horaire, les notes
  et l’oral sont fictifs et indépendants de l’école sélectionnée. Le calcul des
  notes suppose 47 points acquis sur 60 et un examen sur 40. En cas de
  changement, mettre à jour `#grades` et `showGrade()` ensemble.
- **MCP**. L’exemple masqué de `.mcp-link` suit le format public de l’app
  (`https://<identifiant>.student-mcp.win/mcp/<jeton>`). Ne jamais y insérer
  de lien réel. La FAQ reprend les termes des assistants (connecteur, plugin,
  intégration). Pour le schéma, garder les noms des logos de `.bridge` et de
  `#card-portals` alignés sur le portail de l’école et sur `assets/schools.js`.
- **Palette par défaut**. La page principale charge `version-14/palette.css`
  (Papier). Pour changer le thème par défaut, modifier le lien `#palette` de
  `website/index.html` et la balise `theme-color`, puis reporter le HTML dans
  les versions avec le même chemin de palette.
- **Téléchargement**. Le terminal Linux reste sur fond blanc et la commande
  complète est copiée par `#copy`. Ne pas reprendre une couleur de palette pour
  son fond, même sur les V1 et V15.

Après une retouche visuelle, si l’outillage est présent, vérifier chaque version
séparément depuis la racine du dépôt, par exemple pour la V5 :

```sh
node ../.agents/skills/design-taste-frontend/scripts/lint.mjs website/version-5
node ../.agents/skills/design-taste-frontend/scripts/inspect.mjs website/version-5/index.html
```
