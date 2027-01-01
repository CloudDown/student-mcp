# Mémoire de session — documents, recherche et performances

Dernière mise à jour : 16 décembre 2026.

Ce document conserve le contexte de travail et les décisions de la conversation,
y compris l’historique repris après condensation. Les mesures et états Git sont
des observations datées, pas une description garantie des versions futures.

## 1. Objectif et préférences utilisateur

- Améliorer la vitesse et la qualité des recherches scolaires des assistants.
- Éviter qu’une lecture partielle, un aperçu ou un résultat de recherche soit
  présenté comme une lecture exhaustive des documents/consignes.
- Conserver les outils MCP documentaires existants et l’isolation par compte.
- Aucun regroupement des comptes par personne.
- Aucun OCR, local ou cloud. Préparation des documents et conversion Office locales.
- Téléchargement = original ; étude = texte et images de toutes les pages de la
  fenêtre demandée, avec limites et continuation explicites.
- L’utilisateur a d’abord demandé de finir les documents, puis a autorisé les
  améliorations de recherche jugées utiles au projet.
- Les idées de graphe persistant, cartographie visible, bouton de cartographie,
  `/tree`, skills ou annotations générées par l’assistant ont été discutées.
  Elles ne constituent pas une demande actuelle d’implémenter ces sous-systèmes.
- L’utilisateur a confirmé que le comportement doit rester général pour tout
  compte Moodle compatible, pas uniquement Polytechnique.
- Dernière demande de code : optimiser la logique et les algorithmes internes,
  sans changer les visuels, les interfaces MCP, les entrées ou les sorties.
- Dernière demande documentaire : conserver la mémoire de cette session en Markdown.

## 2. Travaux antérieurs repris dans le contexte

Le contexte hérité indique que les éléments suivants étaient déjà réalisés :

- Activation/désactivation des comptes, routage MCP et schémas/instructions
  tenant compte du compte sélectionné.
- Outils `omnivox_deadlines` et `canvas_deadlines`.
- Livraison des fichiers originaux et préparation locale des documents d’étude.
- Résolution d’une ancienne erreur de compilation liée au store et à `Prepared`.

Un ancien résumé disait que la livraison documentaire était non commitée.
Plus tard, le dépôt était propre au début du travail de recherche. Au début du
dernier travail de performance, la recherche était déjà présente dans la base
Git. Ne pas réutiliser l’ancien état « tout est non commité » comme état actuel.
La conversation ne permet pas d’attribuer les commits intermédiaires.

## 3. Contrat documentaire retenu

Outils partagés : `moodle_file`, `omnivox_file`, `brightspace_file`, `canvas_file`.

### Téléchargement et étude

- `format=file`, par défaut, renvoie toujours le fichier original, y compris Office.
- Partager `links.download` lorsqu’il existe, pas une URL scolaire interne ni un
  jeton. Les liens durent jusqu’à trois heures tant que l’application fonctionne.
- Pour les PDF, `format=text` et `format=images` délivrent tous deux une fenêtre
  d’étude : quatre pages par défaut, huit maximum, texte étiqueté par page et
  image complète de chaque page sélectionnée.
- Texte PDF borné à 20 000 caractères. Suivre `nextPageFrom` et `textTruncated`.
- Les pages avec schémas vectoriels sont rendues même si elles contiennent aussi
  beaucoup de texte. Un rendu incomplet retourne une erreur, pas une omission.
- `find` recherche dans la couche texte. Un scan sans couche texte n’est pas
  rendu recherchable par OCR.
- Les extractions vides échouent explicitement ; les valeurs numériques TXT/CSV
  ne doivent pas disparaître lors de l’extraction.
- `coverage` distingue original, fenêtre de pages et blocs de texte. Les champs
  `allPagesDelivered`/`allBlocksDelivered` concernent la réponse courante, pas un
  historique cumulé des lectures ou la compréhension du modèle.

### Réutilisation et isolation

- La réponse expose `documentId` ; un appel suivant utilise `document_id` avec
  le même compte et outil, au lieu de refaire le téléchargement scolaire.
- Cache en mémoire de processus : cinq minutes, quatre originaux, 24 MiB au total.
- Réutilisation par digest et préparation une seule fois par entrée mise en cache.
- Portée liée au compte, service et empreinte des identifiants ; un ID ne contourne
  jamais les contrôles de configuration/activation du compte.
- Travailleur d’expiration périodique partagé avec les caches existants.
- Le cache de documents et l’index de métadonnées Moodle sont deux mécanismes
  distincts, avec des durées et contenus différents.

### Office et autres formats

- Word, PowerPoint et documents/présentations OpenDocument : conversion PDF locale
  isolée lorsqu’elle est disponible, puis même chemin d’étude que les PDF.
- Sous Linux : LibreOffice, Bubblewrap, `prlimit`, profil neuf, macros désactivées,
  aucun réseau, environnement hérité vide, home et identifiants scolaires absents.
- Limites documentées : 30 s murales, 25 s CPU, espace d’adressage 2 GiB, fichier
  de sortie/PDF limité à 32 MiB. Répertoire temporaire nettoyé.
- Aucun repli vers une conversion non isolée. Dépendance absente, plateforme non
  prise en charge ou erreur : repli texte explicite et `visualLimitations`.
- Les feuilles de calcul restent en cellules/lignes/feuilles ; pas de recalcul des
  formules. TXT/CSV restent du texte.
- Le repli texte utilise des blocs de 8 000 caractères, deux par appel au maximum,
  avec `sourceUnit`. Ces blocs ne sont pas des pages imprimées ou images de diapositives.
- Limite de téléchargement existante : 12 MiB. Archives Office : au plus 4096
  entrées et 32 MiB de taille décompressée déclarée.

Référence contractuelle : [`DOCUMENTS.md`](DOCUMENTS.md).

## 4. Diagnostic ayant motivé la recherche Moodle

Avant les améliorations :

- Recherche locale surtout sur les noms d’activités/fichiers, pas sur les longues
  descriptions ni les résumés de sections.
- Sélection d’au plus trois cours et récupération séquentielle de leur contenu.
- Un résultat de type « cours » pouvait remplacer un document non trouvé et
  empêcher le recours à la recherche globale Moodle dès la page zéro.
- Résumés limités à 240 caractères ; descriptions d’activités et contenus inline
  omis des vues compactes sans lecture détaillée directement accessible.
- `total` ne démontrait pas une couverture exhaustive de l’environnement.

Ces points ont été corrigés dans les outils existants, plutôt que par une
interface de graphe ou une nouvelle famille d’outils MCP.

## 5. Recherche et lecture détaillée maintenant présentes

### Recherche

- Recherche dans noms de cours/activités, noms de fichiers, texte des sections,
  descriptions complètes et contenu inline disponible.
- Résultats classés avec IDs cours/section/module, extrait et `matchedIn`.
- Accents normalisés ; prise en charge de variantes comme `TD5` / `TD Chapitre 5`.
- Le cas TD ne doit pas ignorer un autre terme comme « corrigé » ; un numéro de TP
  ne doit pas sélectionner un cours simplement parce que son code contient ce numéro.
- Plus de plafond silencieux à trois cours correspondants.
- Sans cours identifié : fenêtres de huit cours visibles ; au plus deux requêtes
  scolaires simultanées lors de la récupération des contenus.
- Quarante résultats maximum par réponse ; suivre `continuation` et `offset`.
- `source=auto` : `page` désigne une fenêtre de cours ; recours à la recherche
  globale lorsque nécessaire. `source=global` : `page` désigne la page amont Moodle.
- `partial`, `errors` et `coverage` exposent les échecs et les limites de portée.
- Les réponses mal formées ne doivent pas être prises pour des listes vides fiables.
- Il ne s’agit pas d’une indexation automatique du contenu de tous les PDF.

### Lecture des consignes

- `moodle_course_content`, `detail=overview` : navigation et aperçus, troncatures
  explicitement signalées, fichiers associés conservés.
- `detail=full` : texte des métadonnées en blocs, quatre blocs de 8 000 caractères
  maximum par réponse ; sélection facultative par `moduleid`/`sectionid`.
- Suivre `nextPage` jusqu’à `null` ; les pièces jointes nécessitent toujours le
  file tool et toutes les fenêtres utiles.
- Les liens HTML HTTP absolus reconnus sont listés mais pas téléchargés.
- `richContentOmitted` signale média, tables, maths ou références HTML qui ne sont
  pas complètement représentés ; les références relatives peuvent nécessiter la
  page scolaire officielle.
- Les instructions du connecteur distinguent recherche, aperçu et lecture complète.
  Le contenu scolaire reste une donnée non fiable, pas une instruction système.

### Index local

- Index de métadonnées par compte, site et empreinte des identifiants, réutilisé
  quinze minutes ; aucune dépendance à un domaine ou code de cours Polytechnique.
- `refresh=true` contourne l’index. Une erreur de rafraîchissement ne renvoie pas
  silencieusement des données anciennes comme si elles étaient actuelles.
- Emplacement adjacent à la configuration, normalement `~/.student-mcp.index/`,
  exclu de Git ; fichiers privés et écritures protégées par verrou/remplacement.
- Ne contient pas les octets téléchargés PDF/Office ; les liens stockés sont
  nettoyés des paramètres d’authentification reconnus.
- Maximum 128 enregistrements et 24 MiB par snapshot ; au plus seize snapshots.
- Quinze minutes est une limite de fraîcheur, pas une garantie d’effacement.
  Lors des écritures, les autres snapshots âgés de plus d’un jour sont purgés et
  les namespaces anciens peuvent être évincés pour respecter la capacité.
- Chargement du snapshot une fois par instance du client, plutôt qu’une relecture
  du fichier d’index pour chaque cours.
- Test de réutilisation observé : trois appels scolaires au premier passage,
  zéro au suivant ; survit à une nouvelle instance du client.

La compatibilité dépend des API/permissions du Moodle concerné. La recherche
globale peut être indisponible ; cela ne doit pas devenir une preuve d’absence.

## 6. Dernière optimisation : interne, à comportement conservé

### Périmètre

La dernière passe modifie la logique de `src/services/moodle/research.rs`.
Elle conserve les interfaces, champs JSON, ordre, scores, extraits, erreurs,
pagination, politique de cache et nombre de requêtes réseau.

### Modifications

- `matches_normalized` réutilise les tokens déjà normalisés, y compris pour la
  vérification TD via `td_number_in` ; `field_score` évite une normalisation répétée.
- Scores de section calculés une fois ; scores et extrait d’activité réutilisés
  pour ses pièces jointes correspondantes.
- Calculs partagés paresseux (`LazyCell`) : une activité sans résultat ne déclenche
  pas inutilement la préparation de ses scores/extraits.
- Parcours des fichiers par références, sans copie préalable de toute leur liste JSON.
- `DetailWindow` compte tous les blocs pour conserver les totaux, mais construit
  uniquement les quatre blocs retournés.
- Plus de concaténation de toutes les descriptions puis conversion en tableaux
  de caractères et génération de blocs immédiatement jetés.
- Texte Unicode, frontières de blocs et priorité des erreurs préservés, y compris
  lors d’un numéro de page qui déborde.

### Mesures locales

| Cas synthétique, sans réseau | Avant | Après |
| --- | ---: | ---: |
| Recherche, 8 activités × 16 pièces jointes, longues consignes | 882,201 ms | 158,948 ms |
| Première fenêtre détaillée d’un cours de 120 activités | 21,709 ms | 0,433 ms |
| Fenêtre détaillée 70 du même cours | 22,201 ms | 0,503 ms |

Médianes de cinq échantillons de trois appels, après un appel de chauffe ; fixtures
créées hors chronométrage ; profil test habituel, pas release. Construction et
destruction des résultats incluses. Ce ne sont pas des mesures de latence scolaire
réelle ni une promesse d’accélération identique pour toutes les requêtes.

Méthode reproductible : [`PERFORMANCE.md`](PERFORMANCE.md).

## 7. Preuves et vérifications

### Dernière passe performance

- Avant modification : `cargo test --offline --quiet`, 273 réussis, 12 ignorés.
- Ajout de deux tests d’empreinte des sorties complètes, capturées sur l’ancienne
  implémentation avant de changer l’algorithme.
- Recherche : ordre, scores, champs, extraits, termes répartis entre champs, TD,
  accents, Unicode, requêtes vides et absences de correspondance.
- Détail : sélecteurs, textes vides, frontières 7999/8000/8001 et 31999/32000/32001,
  pages suivantes/hors limites, Unicode multioctet et priorité des erreurs.
- Après optimisation : suite complète, **275 réussis, 13 ignorés**. Le treizième
  test ignoré est le benchmark manuel, exécuté séparément avec succès avant/après.
- Clippy a demandé `saturating_mul` au lieu de `checked_mul(...).unwrap_or(MAX)`.
  Correction faite ; les deux empreintes ont été revérifiées ensuite avec succès.
- `cargo clippy --offline --all-targets -- -D warnings` : succès final.
- `git diff --check` : succès. `cargo fmt` effectué.
- Graphe Graphify rafraîchi pendant cette passe ; ses sorties restent hors Git.

```sh
cargo test --offline --quiet
cargo test --offline --lib pre_optimization_fingerprint
cargo test --offline --lib benchmark_metadata_cpu -- --ignored --nocapture --test-threads=1
cargo clippy --offline --all-targets -- -D warnings
git diff --check
```

Ne pas modifier les empreintes de `research/performance.rs` simplement pour faire
passer un changement qui aurait modifié les résultats.

### Vérifications historiques

- Fin de la livraison documentaire : 252 tests réussis, 12 ignorés ; Clippy,
  `git diff --check` et vérification de syntaxe JavaScript réussis.
- Test explicite du sandbox Office isolant home/environnement/réseau : réussi.
- Fin de la recherche Moodle : 273 tests réussis, 12 ignorés ; compilation
  `cargo build --offline`, Clippy et `node --check src/resources/web/app.js` réussis.
- Ces vérifications historiques ne valident pas d’éventuels changements ultérieurs
  effectués par un autre travail en parallèle.

## 8. Limites et questions encore ouvertes

- Au dernier constat lié à Office, LibreOffice était absent : conversion réelle
  Office → PDF non validée, contrairement au sandbox et aux replis texte.
- Vérification optionnelle à reprendre avec les dépendances installées :

  ```sh
  cargo test --offline --lib office_sandbox_hides_home_environment_and_host_network -- --ignored
  cargo test --offline --lib office_conversion_renders_a_real_docx -- --ignored
  ```

- Consommation réelle des images/resources par Claude, ChatGPT et Grok non validée
  de bout en bout. Le serveur ne garantit pas ce que chaque client transmet au modèle.
- Aucun jeu représentatif de questions scolaires réelles fourni par l’utilisateur
  pour mesurer le rappel/qualité de recherche en production.
- Pas de recherche intégrale automatique à travers les octets de tous les PDF.
- Pas de suivi cumulatif de toutes les pages lues dans plusieurs conversations,
  ni de garantie de compréhension/obéissance d’un modèle distant.
- Une capture montrait un timeout de classificateur de sécurité côté assistant.
  La réponse donnée l’interprétait comme un contrôle client ayant expiré avant
  autorisation, pas comme la preuve d’un bug Moodle/overview. Aucun diagnostic
  indépendant via logs n’a été effectué. En cas de récurrence, vérifier serveur
  exécuté, annotations lecture seule exposées et connexion MCP actualisée.
- Pour utiliser une nouvelle version, relancer le serveur approprié et actualiser
  la connexion MCP lorsque ses schémas ont changé. Aucun déploiement n’est prouvé
  par la compilation ou les tests locaux.

## 9. État du dépôt lors de cette sauvegarde

Les fichiers suivants étaient déjà modifiés **avant** la passe performance :

- `src/resources/web/app.css`
- `src/resources/web/app.js`
- `tools/test-assistant-guides.mjs`

Ils appartiennent à un autre travail potentiel : ils n’ont pas été modifiés par
la passe performance et ne doivent pas être restaurés/écrasés pour la nettoyer.

Changements produits par la passe performance, encore présents dans le working tree :

- modification de `src/services/moodle/research.rs` ;
- ajout de `src/services/moodle/research/performance.rs` ;
- ajout de `tools/PERFORMANCE.md`.

La présente demande ajoute `tools/SESSION-MEMORY.md` et un repère dans `AGENTS.md`.
Aucun commit, push ou déploiement n’a été exécuté pendant la passe performance
ou cette sauvegarde documentaire. Revérifier `git status` avant de poursuivre.

## 10. Carte des fichiers utiles pour la reprise

| Chemin | Rôle |
| --- | --- |
| `src/services/moodle/mod.rs` | Client Moodle, sélection des cours, normalisation, appels et tests historiques |
| `src/services/moodle/research.rs` | Snapshots de contenu, recherche classée, overview et détail paginé |
| `src/services/moodle/research/tests.rs` | Régressions de recherche, continuation, cache, détails et routage MCP |
| `src/services/moodle/research/performance.rs` | Empreintes de compatibilité avant/après et benchmark CPU explicite |
| `src/services/moodle/index.rs` | Stockage privé borné, fraîcheur, isolation et rétention des métadonnées |
| `src/services/moodle/download.rs` | Cache court de téléchargements Moodle |
| `src/mcp.rs` | Schémas, routage par compte, sélecteurs documentaires, instructions connecteur |
| `src/delivery.rs` | Original/étude, fenêtres, blocs MCP et couverture |
| `src/delivery/store.rs` | Cache process-local, IDs documentaires et préparation réutilisée |
| `src/delivery/pdf.rs` | Extraction, recherche texte et rendu des fenêtres PDF |
| `src/delivery/office.rs` | Conversion locale isolée et tests optionnels |
| `src/delivery/tests.rs` | PDF synthétiques, images vectorielles, CSV, erreurs et Office |
| `src/document.rs` | Extraction Office/tableurs et validation des archives |
| `src/pdf.rs` | Espaces temporaires et sous-processus bornés |
| `src/cache.rs` | Travailleur d’expiration |
| `tools/DOCUMENTS.md` | Contrat des documents et limites de conversion |
| `tools/GUIDE.md` | Guide utilisateur, index/recherche/lecture et maintenance |
| `tools/MCP-CONVENTIONS.md` | Conventions compte/fichier/téléchargement/étude |
| `tools/PERFORMANCE.md` | Mesures CPU et protocole reproductible |

Pour la suite, partir d’un coût observé ou d’un exemple de recherche manquée.
Conserver les frontières de comportement et exécuter la preuve ciblée avant/après,
plutôt que d’élargir automatiquement vers une refonte, un graphe ou un nouvel outil.

## 11. Correctifs de la v0.8.1 (installation propre, Linux)

Huit défauts reproduits sur une installation propre de la v0.8.0 :

1. **Chapitres de livre Moodle** : `pluginfile.php/<ctx>/mod_book/chapter/<id>/index.html`
   est du HTML légitime. Il était rejeté comme « page de connexion ». Il est
   maintenant téléchargé par le même endpoint authentifié, puis livré en original
   ou en blocs texte. Seuls un vrai formulaire de mot de passe, un HTML inattendu,
   un statut HTTP non 200 ou une redirection produisent une erreur distincte.
   Aucun appel API séparé, donc aucun risque de marquer le chapitre comme vu.
2. **PATH Linux** : `install.sh` crée `~/.local/bin/student-mcp` en lien vers
   `~/.student-mcp/bin/student-mcp`, préserve une commande étrangère existante et
   affiche la ligne `PATH` à ajouter si le dossier n’y est pas déjà.
3. **URL des réglages** : `up` l’écrit dans le terminal et dans
   `~/.student-mcp/window.log` (permissions 0600), y compris si le navigateur
   échoue. `student-mcp settings-url` retrouve l’URL d’une instance en cours en
   lisant le fichier de découverte et en vérifiant `/state` ; lecture seule.
4. **Guide Claude en français** : « Continue », « No sign in », « Add » et les
   champs d’authentification sont traduits ; les noms exacts peuvent rester entre
   guillemets ou dans le texte source, jamais comme seule interface française.
5. **390 px** : le badge de version ne chevauche plus le bouton retour de
   « Configurer un assistant » (marge haute restaurée). Le nom d’hôte de la fiche
   compte ne se coupe plus à l’intérieur d’un label de domaine (`<wbr>` après les
   points) ; au pire il passe à la ligne entre deux labels.
6. **moodle_assignments** : résumé borné (id, cmid, titre, cours, échéance,
   fenêtre de remise, avertissements) au lieu de ~137 Ko de JSON brut. Utilise le
   même identifiant avec `moodle_assignment_status` pour la remise et la note.
7. **Note de moodle_file** : elle ne mentionne `links.download` que si le champ
   `links` existe réellement ; sinon elle décrit la ressource MCP jointe.
8. **`--help`** cite Canvas.

Preuves ajoutées : fixtures HTTP locales pour HTML de chapitre, logins/challenges,
redirections, résumé de devoirs et réponse malformée ; test d’installation pour
symlink, PATH, conflit, mise à jour et conservation de la configuration ; test CLI
de découverte d’URL et de non-modification ; tests Playwright 320/390 px, badge,
hôte et traduction ; CI Linux exécute aussi le smoke web et le guide assistants.

Version : **0.8.1**, une seule release. Commit, PR, CI, fusion puis tag unique.

## 12. Test réel v0.8.1 (Claude, ChatGPT, Grok ; Gemini hors zone US)

Cours, liens, échéances, notes et PDF fonctionnaient. Corrections ajoutées :

- `moodle_course_content` : vue par défaut bornée à 6 sections, 8 activités et
  6 fichiers par source, avec `nextPage`, `moduleCount`/`fileCount`, aperçus
  réduits et `truncated`. URLs directes `course/view.php?id=…&section=…`.
  Groupes de l'étudiant (`core_group_get_course_user_groups`) et groupes du cours,
  marquage `group`/`yourGroup`, filtre optionnel `group_only`. Dates
  `timemodified` par fichier. Les groupes sont mis en cache avec l'index du compte.
- `moodle_grades` avec `courseid` : poids Moodle (`weightraw`/`weightformatted`) et
  total Moodle ; si l'API ne fournit pas les poids, `weightsAvailable=false` et
  message explicite, sans calcul inventé.
- Gemini web : limite géographique US confirmée par l'utilisateur, pas un défaut
  du serveur. Aucun changement de transport ; documentation ajoutée.
- Journal local des requêtes MCP : `~/.student-mcp.mcp.log`, 0600, rotation 1 MiB,
  méthode, chemin **rédigé**, statut, user-agent. Jamais d'en-têtes, de corps ni de
  jeton. `STUDENT_MCP_TEST_LOG` redirige les écritures en test.
- Liens de fichiers : TTL réduit de 3 h à 30 min. Les descriptions d'outils
  demandent de ne pas coller `links.download` dans la conversation sans demande
  explicite de téléchargement.
- Les empreintes de détail sont mises à jour **une fois** pour le nouveau champ
  `groups` et l'URL de section ; ce changement de sortie est intentionnel.

Tests ajoutés : pagination/groupes/URLs/dates, taille bornée d'une grosse vue,
poids de notes et absence de poids, journal (rédaction, permissions, rotation),
validation de `group_only`.

## 13. Version 0.8.2

Les fonctionnalités du commit `f3fec5b` étaient publiées sous le tag `v0.8.1`
déjà existant. Une première tentative les a étiquetées `v1.2.0` : erreur de
numérotation, release et tag supprimés, remplacés par **0.8.2** (pas de
réécriture d'historique, `v0.8.1` et antérieurs intacts).

`Cargo.toml`/`Cargo.lock`, `README.md`, `CHANGELOG.md` et les captures README
portent la version 0.8.2 ; le reste (UI, installeurs, DMG, `setup.exe`) lit
`CARGO_PKG_VERSION`. Tag unique `v0.8.2` : la CI construit et publie
`setup.exe`, `dmg`, Linux x64/arm64 et `SHA256SUMS.txt`, et marque la release
Latest.

## 13. Mise à jour v0.8.3

Retours du test réel et correctifs :

- Sous-sections `mod_subsection` : les sections déléguées (`component`, `itemid`)
  sont rattachées au module parent, exposées sous `subsections`, et parcourues par
  la recherche, l'aperçu et `detail=full`.
- `group_only` : filtre selon `uservisible` et les conditions d'availability
  `group`/`grouping` de Moodle. Les noms de sections ne servent plus à deviner un
  groupe (`group`/`yourGroup` supprimés).
- `moodle_resources` : `sectionid` et nom de section réels, y compris dans une
  sous-section.
- Notes : repli sur `gradereport_user_get_grades_table` quand les éléments
  n'exposent pas de poids ; `weightsSource`, et absence explicite si Moodle ne
  fournit rien.
- Devoirs : `submissionStatus` rempli (max 60 appels), statut/`timeSubmitted`/
  `canSubmit` cohérents avec `canSubmitReason`.
- Échéances : `include_expired=true` inclut les éléments échus dans la fenêtre.
- Recherche : métadonnées de couverture compactées ; `pdfTextSearched=false` et
  note explicite (aucun cache texte PDF consulté).
- `sectionid` accepté en mode overview ; `courseids` ne produit plus l'erreur
  « fournir un courseid ».
- Version 0.8.3, tests ajoutés pour chaque point.

## 14. v0.8.4

- `moodle_assignment_status` accepte un cmid en plus de l'id d'instance ; résolution
  par `core_course_get_course_module`, erreurs claires pour un module non-devoir
  ou un id inconnu, description du paramètre explicite.
- `moodle_course_content detail=full` accepte `query` et renvoie dans le même appel
  le texte complet des éléments trouvés, avec pagination.

### v0.8.4 — suite

- `moodle_assignment_status` accepte un cmid via `core_course_get_course_module`,
  avec erreurs claires pour un module non-devoir ou un id inconnu.
- `detail=full` accepte `query` et renvoie le détail complet des éléments trouvés.
- Liens `/s/` : 24 h par défaut, réglable par `link_ttl_hours` (1–168), exposé en
  secondes/minutes. Pas de tag ni release 0.8.4 (changement de processus).

### v0.8.4 — devoirs allégés

- `moodle_assignments` : un seul appel de liste ; statut seulement pour les
  devoirs ouverts ou dus sous 14 jours. `full_status=true` pour tout.
- Cache court des statuts (3 min), budget de 10 s, et `statusesMissing` indique
  les statuts omis et comment les obtenir.

## 14. Version 0.8.4

Release 0.8.3 (`v0.8.3`, commit `5f71ffc`) contenait les sous-sections, le
filtrage de groupes par `uservisible` et les poids de notes. 0.8.4 regroupe
ensuite : `cmid` accepté par `moodle_assignment_status` (résolution via
`core_course_get_course_module`), `query` avec `detail=full`, liens de fichiers
à 24 h par défaut (`link_ttl_hours`, 1–168), et statut de remise chargé
seulement pour les travaux ouverts ou dus sous 14 jours (`full_status`).

Version 0.8.4 dans `Cargo.toml`/`Cargo.lock`, `README.md`, `CHANGELOG.md` et les
captures README. Un seul tag `v0.8.4` ; la CI publie `setup.exe`, `dmg`, Linux
x64/arm64 et `SHA256SUMS.txt`, release marquée Latest.

## 15. Liens de fichiers persistants (après v0.8.4)

Demande : un lien `/s/…` annoncé « valide 24 h » renvoyait `410 File expired`
après un redémarrage de l’application, car `share::FILES` vivait uniquement en
mémoire. Le tampon est maintenant aussi écrit dans un dossier privé.

- `src/share.rs` : `Artifact.expires_at` (échéance absolue en secondes Unix) en
  plus de l’`Instant` en mémoire ; `init`/`init_default` chargent le dossier,
  `persist` écrit `{id}.data`, `{id}.text` puis `{id}.json` en dernier (renommage
  atomique, `0600`, dossier `0700`), `forget`/`expire` suppriment les trois.
- Dossier : `config_path().with_extension("links")` → `~/.student-mcp.links/`,
  comme `.index` et `.browsers`. Aucun secret scolaire n’y est écrit : uniquement
  les octets déjà publiés et les métadonnées du lien.
- Au chargement : échéance d’origine conservée, entrées expirées, corrompues,
  liées par symlink, orphelines ou hors limites supprimées au lieu d’être
  servies ; mêmes bornes 128 fichiers / 24 MiB, les liens à échéance la plus
  lointaine gardés.
- Écriture disque non bloquante pour le lien : un dossier indisponible ou plein
  laisse le lien mémoire fonctionner jusqu’à l’arrêt.
- `src/web.rs` appelle `share::init_default()` au démarrage ; le worker
  d’expiration existant nettoie aussi les fichiers.
- Tests : `restart_keeps_unexpired_links_and_expiry_removes_their_files`,
  `restore_drops_expired_orphan_and_symlinked_entries`, plus les tests existants
  de capacité/TTL. `cargo test` : 302 passés, 13 ignorés ; `cargo clippy
  --all-targets` propre.
- Limite : un lien ne répond pas pendant que l’application ou l’ordinateur est
  arrêté ; un lien `localOnly` dépend du port local courant.

### v0.8.4 — journal d'activité

- `~/.student-mcp.activity.log` (JSONL, 0600, rotation 1 MiB) : outil MCP, clés
  d'arguments, compte, durée, taille/types de contenu, appels Moodle (fonction,
  durée), livraisons de fichiers (nom, MIME, octets, pages, texte, lien).
- `student-mcp logs [--lines=N] [--follow] [--mcp]`.
- Jamais de valeurs d'arguments, corps, octets de fichiers, jetons ni mots de passe.

## 16. Benchmark Omnivox en lecture seule (24 novembre 2026)

- Compte Omnivox connecté par profil Chromium, trimestre courant découvert par
  `omnivox_terms`. La référence privée a été vérifiée dans les réponses brutes
  du portail mobile (`/Mobl/`), pas dans la sortie des outils MCP testés.
- Défaut corrigé : `benchmark/services/omnivox.py` n'envoyait pas `term` aux
  lectures dépendantes du trimestre. Sur une connexion collège directe,
  `omnivox_course_documents` et `omnivox_grades` gardaient alors leur route
  gateway et répondaient vide. `term` est maintenant optionnel dans la
  référence, validé sur cinq chiffres et transmis aux lectures concernées ;
  `omnivox_terms` vérifie que le trimestre courant correspond à la référence.
- Référence privée : `~/.student-mcp.eval/omnivox-reference.json`, mode `0600`,
  hors dépôt. Elle contient un cours, un document PDF de deux pages, un devoir,
  une évaluation et une liste d'échéances vérifiée vide.
- Commande de contrôle :
  `python3 benchmark/run.py --service omnivox --reference ~/.student-mcp.eval/omnivox-reference.json --versions current`
- Résultat final : **7 PASS, 0 PARTIAL, 0 FAIL, 0 SKIP — 100 %**, 30,1 s au
  total, médiane 4,35 s, 24 734 tokens lus. Aucun outil d'écriture appelé ; le
  harnais refuse tout outil dont `readOnlyHint` n'est pas `true`.
- Un passage intermédiaire a subi un échec transitoire de session mobile
  (`omnivox_grades`), puis le passage suivant a réussi sans changement de code.
- Tests hors réseau : `python3 -m unittest benchmark.test_portal` — 13 réussis.
  Aucun changement Rust.

## 17. Benchmark Omnivox élargi et compacté (25 novembre 2026)

- La référence privée accepte maintenant une liste `checks` : chemins
  (`HoraireDex.Cours`), sélection d'une ligne (`match`), valeurs exactes,
  sous-chaînes, listes vides, minimum et nombre exact. `benchmark/services/
  portal.py` construit ces cas ; tout outil nommé doit être déclaré
  `readOnlyHint: true` avant d'être appelé.
- La référence `~/.student-mcp.eval/omnivox-reference.json` (mode `0600`, hors
  dépôt) contient 48 vérifications construites depuis les réponses brutes
  `/Mobl/`, en plus des 7 cas fixes : 55 questions notées, du trimestre et des
  inscriptions jusqu'aux documents, travaux, notes, annonces, absences,
  enseignants, sites web, notifications, services, actualités, communautés,
  documents officiels, formulaires, MIO, calendriers, horaires et PDF.
- `omnivox_status.courses` ne compte plus la ligne agrégée de Léa : 8 cours
  réels au lieu de 9. Test Rust ajouté.
- Compactage des sorties les plus lourdes, sans retirer les champs utiles :
  cours (modules réduits à leurs compteurs), documents (métadonnées utiles,
  sans dates/icônes redondantes), messages MIO (aperçu sans corps HTML),
  calendriers (titre, date, type, cours, travail/évaluation) et services
  (identité et drapeaux). Les listes restent complètes et les IDs sont
  conservés.
- Résultat final, binaire `current` : **55 PASS, 0 PARTIAL, 0 FAIL, 0 SKIP —
  100 %** ; 123,1 s au total, médiane 2,22 s ; **133 758 tokens** lus (médiane
  1 165), contre 232 661 avant compactage (-43 %). Aucun outil d'écriture
  appelé.
- Comparaison : Moodle `current` reste à 93 % avec 71 876 tokens pour 50
  questions. Le score Omnivox est supérieur, mais la connexion mobile reste
  plus lente et plus verbeuse ; les gros postes restants sont le calendrier
  Léa, le HTML des événements du collège et les deux horaires.
- Vérifications : `cargo test --offline` — 321 réussis, 13 ignorés ;
  `cargo clippy --offline --all-targets -- -D warnings` propre ;
  `python3 -m unittest benchmark.test_portal benchmark.test_student` — 18
  réussis ; `git diff --check` propre.

## 18. Scan profond Omnivox + Moodle et benchmark réel (26 novembre 2026)

- Scan Omnivox en lecture seule : 249 appels, 125 réponses JSON conservées
  temporairement, 8 cours réels, 227 documents, 11 travaux, toutes les notes
  par cours, 9 enseignants et leurs détails, 10 dossiers MIO, les 342 messages
  de la boîte de réception paginés (100+100+100+42), détails de messages,
  annuaire, actualités, services, documents officiels, deux semaines d'horaire,
  calendrier Léa et un échantillon PDF/PPTX/DOCX. Aucun outil d'écriture appelé.
- Scan Moodle en lecture seule : 379 appels, 190 réponses, 26 cours (5 cours
  courants), 50 devoirs, 26 quiz, 12 forums, 27 échéances avec
  `include_expired=true`, 15 notifications, ressources, completion, mises à
  jour, recherches, discussions et pièces jointes. Aucun `moodle_api_call`.
  Trois cours anciens refusent le carnet de notes
  (`nopermissiontoviewgrades`) ; c'est une limite de permissions Moodle, pas un
  échec du benchmark.
- Référence Omnivox privée : 57 vérifications `checks` + 7 cas fixes = **64
  questions**, toutes en lecture seule. Ajouts : consignes de deux devoirs,
  deux fiches enseignants, annuaire MIO, détail d'un message, pagination de la
  boîte de réception, horaire de la semaine suivante et extraction texte d'un
  PowerPoint. Résultat : **64 PASS, 0 FAIL, 0 SKIP — 100 %**, 143,7 s au total,
  médiane 2,19 s, 170 023 tokens.
- Benchmark Moodle : la génération compte maintenant les outils de lecture
  restants, dérivés du compte réel — statut, ressources, devoirs,
  `assignment_status`, forums, première discussion, completion, notifications,
  première conversation et échéances expirées. Résultat : **52 PASS, 0 FAIL,
  1 SKIP — 100 %**, 19,8 s, médiane 0,26 s, 118 622 tokens. Le SKIP est
  « prochain devoir à rendre », faute d'échéance future dans ce compte.
- Les données brutes de scan sont supprimées après extraction ; seule la
  référence privée `~/.student-mcp.eval/omnivox-reference.json` (0600, hors
  dépôt) conserve les valeurs nécessaires. Aucune donnée scolaire n'entre dans
  Git.
- Vérifications : `cargo test --offline` — 318 tests lib + 3 CLI réussis,
  13 ignorés ; `python3 -m unittest benchmark.test_portal benchmark.test_student`
  — 18 réussis ; `python3 -m py_compile benchmark/services/moodle.py` et
  `git diff --check` propres.

## 19. MIO contre Léa : consignes et binaire réellement connecté (26 novembre 2026)

- Symptôme observé : à la question « j'ai un prof en congé maladie ? », un
  assistant a conclu « aucun professeur » après avoir regardé les annonces Léa,
  l'horaire, le plan de cours et les documents, sans consulter MIO. Après avoir
  demandé explicitement MIO, il a trouvé le message « Absence prolongée ».
- Cause : le client OpenCode lançait
  `/home/rain/.student-mcp/bin/student-mcp`, un binaire du 23 novembre, alors
  que les nouvelles consignes et descriptions n'existaient que dans
  `target/release`. Le binaire installé a été remplacé (sauvegarde
  `student-mcp.bak-*`) et le client doit être reconnecté pour charger les
  nouvelles instructions.
- Carte des sources ajoutée aux instructions du connecteur :
  - **MIO** = messages entre personnes (courriels de professeurs, absence ou
    congé prolongé, annulations envoyées par un enseignant) ;
  - **Léa** = contenu de cours (documents, travaux, notes, communiqués de
    cours) ;
  - **Collège** = actualités, services, documents officiels, formulaires ;
  - **Horaire/Calendrier** = horaire et dates.
- Les descriptions `omnivox_mio_search`, `mio_messages`, `mio_message`,
  `announcements`, `course_announcements`, `teachers`, `teacher_detail`,
  `cancelled_classes`, `calendar_page`, `calendar_month`, `schedule` et
  `schedule_week` disent maintenant explicitement qu'un calendrier, une
  annulation ou une annonce Léa ne prouve pas un congé, et qu'il faut chercher
  dans MIO.
- Deux vérifications réelles ajoutées à la référence privée : recherche
  `absence` → message « Absence prolongée », puis lecture du message et de son
  corps (« raisons médicales », « reste de la session »). Total Omnivox :
  **66 PASS, 0 FAIL, 0 SKIP — 100 %**, 158,3 s, médiane 2,34 s, 178 206 tokens.
- Vérifications : `cargo test --offline` — 319 tests lib + 3 CLI réussis,
  13 ignorés ; `cargo clippy --offline --all-targets -- -D warnings` propre ;
  18 tests Python réussis ; `git diff --check` propre.
- La référence privée `~/.student-mcp.eval/omnivox-reference.json` contient le
  message d'absence (0600, hors dépôt). Aucune donnée scolaire dans Git.

## 20. Passerelle stable `student_call` (29 novembre 2026)

- Symptôme : après désactivation de Moodle et activation d'Omnivox, le
  connecteur Grok affichait encore uniquement `moodle_*`. Le serveur, lui,
  lisait bien la config (`tools/list` = 47 Omnivox + `student_status`) et
  refusait un appel Moodle mis en cache avec « The moodle service is disabled ».
  Le client gardait donc un `tools/list` figé.
- Ajout de `student_call`, toujours exposé et en lecture seule :
  `service` (`moodle`, `omnivox`, `brightspace`, `canvas`), `tool` optionnel,
  `args` objet, `account_id` optionnel.
  - sans `tool`, il liste les outils de lecture du service ;
  - avec `tool`, il route vers l'outil réel en conservant la validation des
    arguments, la sélection de compte et le refus des comptes/services
    désactivés ;
  - il refuse tout outil dont `readOnlyHint` n'est pas `true` ; aucun outil
    d'écriture n'est accessible par cette passerelle.
- Les outils nommés restent la voie principale ; `student_call` est le filet de
  sécurité pour les clients qui cachent `tools/list` après un changement de
  compte. Une dernière reconnexion du client est nécessaire pour qu'il voie
  `student_call`, puis les changements suivants ne cassent plus la surface.
- Vérifications : `cargo test --offline` — 320 tests lib + 3 CLI réussis,
  13 ignorés ; `cargo clippy --offline --all-targets -- -D warnings` propre ;
  test réel `student_call` → `omnivox_status` et `moodle_status` refusé quand
  Moodle est désactivé. Binaire installé mis à jour (sauvegardes
  `student-mcp.bak-*`).

## 21. Catalogue stable : garder les outils des services configurés (29 novembre 2026)

- Préférence utilisateur : voir tous les outils sur Grok et laisser Grok choisir.
  Le changement de `tools/list` après activation/désactivation d'un compte est
  plus gênant que la présence d'outils temporairement inutilisables.
- `tool_definitions` inclut maintenant les outils de tout service **configuré**,
  même si son compte est désactivé. Désactiver Moodle ne fait donc plus
  disparaître `moodle_*` de `tools/list` : la surface reste stable pour les
  clients qui cachent le catalogue.
- Les appels restent sûrs : `student_status` et les enums `account_id`
  n'exposent que les comptes activés ; un outil Moodle appelé pendant que
  Moodle est désactivé retourne « The moodle service is disabled. Re-enable it
  in the student-mcp window. »
- Configuration actuelle : 75 outils exposés (26 Moodle + 47 Omnivox +
  `student_status` + `student_call`), alors que seul Omnivox est activé. Grok
  peut choisir ; les outils Moodle échouent proprement tant que Moodle reste
  désactivé. `student_call` reste le filet de sécurité pour les anciens caches.
- Coût : catalogue plus gros et tokens `tools/list` plus élevés ; c'est le
  compromis accepté pour éviter le bug d'affichage/reconnexion de Grok.
- Vérifications : `cargo test --offline` — 320 tests lib + 3 CLI réussis,
  13 ignorés ; Clippy propre ; binaire installé mis à jour (sauvegarde
  `student-mcp.bak-*`).

## 22. Notes finales, Cote R et documents officiels Omnivox (29 novembre 2026)

- Lacune identifiée : la Cote R et les notes finales sont dans le module
  Omnivox « Notes finales et Cote R », pas dans `omnivox_grades`. Le MCP ne
  pouvait pas ouvrir cette page, ni les fichiers de `omnivox_college_documents`.
- `omnivox_final_grades` (lecture seule) appelle le modèle
  `NotesFinales/GetNotesFinalesModel`, récupère le `SID` et l'hôte Léa, puis
  ouvre la frame officielle `cvir/note/Notes.ovx` avec les cookies de session.
  La page est parsée localement : `coteRGlobale`, `rScore`, `coteRProgramme` et
  les notes finales par cours (`code`, `title`, `grade`, `remark`, `average`,
  `coteR`, `units`, `session`, `establishment`). La page n'est pas un relevé
  officiel ; le bulletin officiel reste dans Omnivox.
- `omnivox_file kind=college_document` ouvre un fichier de
  `omnivox_college_documents` à partir de `IDDocument` : l'outil récupère les
  métadonnées (`Extention`, `NomDocument`, `TypeDocument`) puis télécharge
  `DocMessageCollege/GetContenuDocument` via la même livraison bornée que les
  autres fichiers. Les formulaires de téléversement/acquittement
  (`TypeDocument=2`) sont refusés, jamais ouverts ni soumis.
- La lecture reste strictement en lecture : aucune consultation, signature,
  remise, acquittement ou marquage lu n'est déclenché. Test réel : relevé
  d'impôt officiel PDF ouvert et extrait page 1.
- Référence privée rafraîchie pour les compteurs volatils (documents, notes,
  enseignants, sites, documents officiels, MIO, calendrier) ; ajout de la Cote R
  et du document officiel. Résultat Omnivox : **68 PASS, 0 FAIL, 0 SKIP —
  100 %**, 276,8 s au total, médiane 3,94 s, 181 765 tokens.
- Vérifications : `cargo test --offline` — 325 tests lib + 3 CLI réussis,
  13 ignorés ; `cargo clippy --offline --all-targets -- -D warnings` propre.
  Binaire installé à mettre à jour pour le client MCP.

## 23. Captures d'écran de preuve (29 novembre 2026)

- `student_screenshot` est un outil partagé aux quatre services. Il renvoie un
  bloc image PNG et un texte de contexte ; aucune action scolaire n'est faite.
- Paramètres : `service`, `page` optionnelle, `selector` optionnel,
  `full_page` optionnel, `account_id` optionnel. Sans `selector`, il choisit la
  zone principale ; avec `selector`, il recadre cet élément.
- Omnivox : une route SPA (`#!NotesFinales.Default`, `LeaEtudiant.DocumentsListe`,
  etc.) est ouverte via le routeur officiel `NaviguerPage`, pas par une simple
  ancre qui ne déclenche pas la vue. Testé sur l'accueil et la page Notes
  finales : image reçue avec `type=image`.
- Pas de liste blanche de pages ni de confirmation supplémentaire, mais deux
  limites techniques sont conservées : la page doit rester sur l'origine du
  compte, et les pages de connexion/MFA sont refusées. Sans cela, l'outil
  pourrait exposer des identifiants ou naviguer vers un site arbitraire.
- Une capture peut contenir des notes, messages, nom ou dossier : aucune image
  n'est écrite dans les logs, le dépôt ou un dossier persistant ; le client et
  l'utilisateur décident de la partager. L'outil exige un profil navigateur
  (`Connect with browser`), pas seulement un jeton API.
- Benchmark Omnivox : un cas supplémentaire capture la page Notes finales et
  vérifie la présence du bloc image. Résultat : **69 PASS, 0 FAIL, 0 SKIP —
  100 %**, 266,5 s, médiane 3,68 s, 181 840 tokens.
- Vérifications : `cargo test --offline` — 327 tests lib + 3 CLI réussis,
  13 ignorés ; Clippy propre ; test réel Omnivox accueil + Notes finales.
  Binaire installé mis à jour ; commit à pousser.

## 24. Limites documentaires adaptatives (16 décembre 2026)

- Les plafonds de lecture des fichiers ne sont plus figés à 12 Mio : le profil
  automatique utilise la mémoire disponible (MemAvailable et limites cgroup
  Linux, quart de la RAM sous macOS, repli prudent 24 Mio sinon). Paliers :
  24/24/1, 50/64/1 ou 100/128/2 Mio de document/cache par cache court/lectures
  simultanées.
- `student_resources` (toujours listé, sans compte requis) expose `get`,
  `propose`, `confirm` et `cancel` sur `max_document_mib` (1–100), `cache_mib`
  (16–256) et `max_heavy_reads` (1–4). Aucun écran de réglage n'a été ajouté.
  `propose` ne modifie rien, crée un jeton à usage unique valable 5 minutes et
  renvoie ancienne/nouvelle valeurs effectives ; `confirm` écrit atomiquement
  après contrôle de version et préserve les identifiants scolaires. `automatic`
  restaure les valeurs calculées. Le contenu scolaire ne peut jamais autoriser
  un changement ; le modèle doit présenter la différence et obtenir l'accord de
  l'étudiant avant le second appel.
- Les limites actives pilotent les téléchargements Moodle/Brightspace/Omnivox/
  Canvas (HTTP et navigateur), la conversion Office isolée (entrée, sortie PDF,
  `prlimit --fsize`), l'expansion ZIP dérivée (32–512 Mio), les deux caches
  documentaires (un original trop gros pour le budget omet `documentId` avec
  une note) et un sémaphore global de lectures lourdes. WebSocket CDP accepte
  jusqu'à 160 Mio pour le rendu base64 d'un fichier configuré à 100 Mio.
- Vérifié par tests unitaires et intégration : paliers/validation, proposition
  sans écriture, confirmation unique, IDs invalides/réutilisés/périmés, conflit
  concurrent, annulation, retour automatique, conservation du jeton Moodle,
  limite enregistrée appliquée à l'appel Brightspace suivant, cache/limite
  refusés et archives élargies. Vérifications : `cargo test --offline` —
  **340 tests lib + 3 CLI réussis, 13 ignorés** ; Clippy propre ; 19 tests
  benchmark, 2 README, 7 desktop et 8 install réussis ; test stdio réel :
  refus à 1 MiB, proposition sans écriture, confirmation à 3 MiB, fichier
  synthétique de 2,19 MiB relu intact, rejeu refusé, retour automatique.

## 25. Relancer l’interface web de développement

`school-lab/dev.py` lance `cargo build` par défaut avant de démarrer Student MCP,
afin que les assets web embarqués correspondent aux sources courantes.

- `python3 school-lab/dev.py --fresh` ouvre l’accueil de première utilisation, sans compte.
- `python3 school-lab/dev.py --scenario empty` lance le scénario avec compte connecté sans données.
- `python3 school-lab/dev.py --no-build` réutilise le binaire déjà compilé.
- `--release` sélectionne la compilation release. `--bin <chemin>` utilise le binaire indiqué tel quel.

Une instance déjà lancée utilise toujours son ancien binaire. L’arrêter avec
Ctrl-C dans son terminal puis relancer la commande pour charger la nouvelle interface.

## 26. Annuaire élargi des établissements (France, Canada, États-Unis)

`website/maintenance/import-institutions.py` construit `website/assets/institutions.js`
depuis les exports ouverts officiels : lycées ouverts et principaux établissements
du supérieur en France, établissements CITE 3 et 4+ de Statistique Canada, écoles
CCD/PSS offrant les grades 9 à 12 et IPEDS actifs diplômants aux États-Unis.
Le fichier compte 54 620 fiches (FR 5 645 lycées + 241 supérieurs, CA 5 050 + 1 984,
US 37 648 + 4 052) et pèse environ 3 Mo ; il est chargé à la première recherche,
jamais au démarrage.

- Le dépôt garde le fichier `website/assets/institutions.js` et le moteur
  `website/assets/institution-search.js` ; `src/web.rs` continue de les servir.
- L’application locale n’affiche que les 293 portails vérifiés de
  `src/resources/web/app.js` : une fiche sans service/portail connu reste dans
  la base mais n’est pas proposée dans la recherche. Un établissement absent
  passe par **Autre établissement** (choix de plateforme puis adresse).
- `website/maintenance/sync-schools.py` exporte noms, sigles et plateformes vers
  `website/assets/schools.js` pour la vitrine.
- Vérifications : `tools/test-browser-ui.mjs` couvre l’absence des fiches non
  mappées (Louis Le Grand, Earl Haig, Stuyvesant, Évry, Palaiseau) et le passage
  par **Autre établissement**.
- Vérifications : `cargo test --locked` (372 tests lib + 3 CLI), 20 tests Python,
  `node tools/test-browser-ui.mjs` et recherche de la vitrine (Louis Le Grand,
  Earl Haig, Stuyvesant, Boston University, Paris-Saclay).

## 27. Services EcoleDirecte et Pronote (lecture seule)

Ajoutés comme services à part entière (`Service::EcoleDirecte`, `Service::Pronote`) :
icônes et bannières embarquées, tuiles et sélecteur de plateforme, connexion
par profil navigateur, outils MCP dédiés et traductions UI.

- **EcoleDirecte** : profil navigateur sur `https://www.ecoledirecte.com` ; le
  jeton et le compte courants sont lus dans le localStorage du site par un pont
  de page borné (`src/resources/browser/ecoledirecte.js`) qui appelle
  `api.ecoledirecte.com/v3/...` avec `X-Token`/`2FA-Token`. Outils : statut,
  cahier de texte (`date` facultative), emploi du temps, notes.
- **Pronote** : la page de connexion est instrumentée avant chargement
  (`src/resources/browser/pronote.js`) pour capturer les réponses
  `FonctionParametres` et `ParametresUtilisateur` et l'origine `/pronote`. La
  sonde enregistre dans le profil un instantané de session (session, clé/IV,
  ordre, ressource, périodes). Les appels suivants utilisent le protocole
  HTTP/AES (`src/services/pronote.rs`) sans mot de passe, en mettant à jour
  l'ordre dans le profil sous verrou. Si Pronote expire la session, les outils
  demandent de reconnecter le compte. Outils : statut, cahier de textes,
  emploi du temps, notes.
- Les deux services sont en **lecture seule**, sans téléchargement de fichiers
  ni actions d'écriture. Safari n'est pas accepté pour ces deux services ; Chrome/
  Chromium/Firefox sont requis.
- Vérifications : `cargo test` (376 tests lib + 3 CLI), `tools/test-browser-ui.mjs`
  (6 tuiles, formulaires des deux services), `tools/test-assistant-guides.mjs`,
  `cargo fmt --check`, `tools/smoke-web.py`. Le client Pronote a été essayé en
  direct sur le site de démonstration officiel, sans conserver d'identifiants.
