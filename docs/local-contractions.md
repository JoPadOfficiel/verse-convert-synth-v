# Contractions écrites : espagnol, portugais et allemand

## Résultat et périmètre

Cette passe complète les [index précédents](multilingual-contractions.md). Les règles
s'appliquent après l'attribution de langue. Elles ne raccourcissent aucun mot plein,
ne créent aucune note et ne modifient ni durée, ni tenue, ni texte source. Un fragment
lié à une attaque précédente ne reçoit pas de hint indépendant. Les autres mots
gardent les chemins existants. Lectura reste limité au français et à l'anglais.

| Langue | Avant : hints écrits | Ajouts de hints | Replis qualifiés ajoutés | Total après |
|---|---:|---|---|---|
| ES | 9 (dont 1 réactivation) | 1 : `jodí'o` | 0 | 10 hints |
| PT | 2 | 1 : `brigado` | 1 : `tendeu` | 3 hints, 1 repli |
| DE | 0 ; 1 repli `geht's` | 0 | 2 nouveaux : `mach's`, `wenn's` ; 1 réactivation : `ich's` | 4 replis, 0 hint |

« Nouveau » désigne une entrée d'index de cette passe. Cela ne signifie pas
nécessairement que la banque ne savait pas déjà prononcer le mot. `brigado`
figurait dans le lexique MFA portugais en lecture portugaise avec des phones non
représentables par le mapping strict ; le hint ajouté correspond à la lecture
phonémique brésilienne attestée. Les trois replis allemands qualifiés ici et `tendeu`
conservent le mot sans hint : ils qualifient le chemin natif et son diagnostic,
pas une modification garantie du son. `ich's` était déjà dans les refus.

| Graphie | Profil USTX | Texte exporté / phonèmes natifs observés |
|---|---|---|
| `j'peux` | French Millefeuille | `j'peux[fr/sh fr/p fr/ee]` → `fr/sh fr/p fr/ee` |
| `goin’` | English ARPAbet | `goin’[en/g en/ow en/ah en/n]` → `en/g en/ow en/ah en/n` |
| `jodí'o` | Spanish DiffSinger | `jodí'o[x o D i o]` → `es/x es/o es/D es/i es/o` |
| `brigado` | Portuguese DiffSinger | `brigado[b r i g a d u]` → `pt/b pt/r pt/i pt/g pt/a pt/d pt/u` |
| `tendeu` | Portuguese DiffSinger | `tendeu` → `pt/t pt/en pt/d pt/e pt/w` |
| `ich's` | German DiffSinger | `ich's` → `de/q de/i de/ch de/s` |
| `wenn's` | German DiffSinger | `wenn's` → `de/v de/e de/n de/s` |
| `mach's` | German DiffSinger | `mach's` → `de/m de/a de/xh de/s` |

Les sorties à droite proviennent d'une banque DiffSinger locale testée, pas de
la seule sérialisation USTX. En mode automatique, Verse écrit le phonémiseur
natif par attaque qualifiée après attribution de langue. Les alias dépendent de
la banque. Sur cette banque, le hint stock de `tendeu` échoue alors que son G2P
produit la voyelle nasale attendue. Les hints allemands du dictionnaire stock
ne sont pas portables vers toutes les banques. Le repli natif est donc explicite.
`'ne` et `'nen` donnent `de/e` là où la source donne /ə/ : aucun hint ni
qualification de lecture n'est ajouté. Un avertissement conserve le texte
original. `wird's` et `tut's` ont aussi échoué à la comparaison phonétique sur
la banque testée ; aucune entrée de repli qualifié n'est ajoutée.

## Recherche et décompte

Les éditions locales Wiktionnaire ont été téléchargées pendant le développement :
[ES](https://kaikki.org/eswiktionary/raw-wiktextract-data.jsonl.gz),
[PT](https://kaikki.org/ptwiktionary/raw-wiktextract-data.jsonl.gz),
[DE](https://kaikki.org/dewiktionary/raw-wiktextract-data.jsonl.gz).
Les SHA des fichiers compressés et des extraits figurent dans
[audit.json](local-contractions/audit.json) et les
[manifestes](local-contractions/snapshots/). Les extractions sélectionnent
les graphies à apostrophe ou marquées comme alternatives, familières ou
poétiques. Les lignes incluent aussi des mots ordinaires et plusieurs sens :
ce ne sont pas des nombres de contractions nouvelles.

| Étape | ES | PT | DE |
|---|---:|---:|---:|
| Lignes des éditions complètes | 1 021 395 | 631 759 | 1 349 311 |
| Lignes extraites | 6 569 | 1 311 | 8 193 |
| Graphies distinctes après filtre de forme | 5 058 | 951 | 2 487 |
| Lecture MFA exacte déjà disponible parmi ces graphies | 932 | 126 | — |
| Lecture MFA présente mais non résolue | 857 | 382 | — |
| Graphie présente dans le dictionnaire G2P allemand | — | — | 378 uniques, 2 multiples |
| Nouvelle lecture explicite qualifiée | 1 | 1 | 0 |
| Repli natif qualifié dans cette passe | 0 | 1 | 3 |

Les nombres de couverture MFA sont indépendants des anciens index de contractions
et incluent des mots pleins. La passe de sélection plus stricte trouve 1 293
graphies ES et 283 PT avec au moins une lecture représentable dans l'index
MFA utilisé pour rechercher des bases ; cela ne prouve pas une résolution
unique. Les comptes exacts ci-dessus tiennent compte de toutes les variantes
et des phones refusés. Les anciennes et nouvelles entrées sont comparées avant
ajout. En allemand, la casse est filtrée pour éviter de confondre noms et
formes grammaticales. Une graphie seule ne suffit pas à choisir sa langue.
En DE, les 380 graphies présentes dans le dictionnaire G2P ne constituent
pas 380 contractions qualifiées : 2 107 graphies extraites y sont absentes,
et les replis retenus demandent aussi une correspondance IPA et un rendu.

L'index espagnol demande une élision écrite de `d` et une correspondance
phonétique avec un mot plein attesté. La source locale donne `jodí'o` et
sa transcription ; la lecture de `jodido` fournit le contrôle de base. Pour
le portugais, les relations de l'édition anglaise complètent l'édition
portugaise : `brigado` est relié à `obrigado`, `tendeu` à `entendeu`.
Le suffixe phonémique doit correspondre à une lecture native de la base.
Pour l'allemand, la lecture de la forme contractée doit correspondre à une
lecture unique du dictionnaire OpenUtau sans apostrophe, puis au contrôle
de banque. Aucun mécanisme ne supprime librement des lettres à l'exécution.

Les [preuves par entrée](local-contractions/) enregistrent les transcriptions,
les bases et les raisons de repli. La [sonde de banque](local-contractions/native-bank-probe.json)
consigne les sorties observées. Les homographes, graphies ambiguës, transcriptions
absentes ou non représentables et variantes régionales incompatibles restent
sur le chemin existant. `pa`, `na`, `to` et les contractions grammaticales
portugaises ont déjà des lectures natives ; ils ne sont pas de nouveaux ajouts.
`pra` présente des lectures régionales différentes. Les formes partagées ne
forcent pas une langue. Il ne s'agit pas d'une couverture exhaustive du parler.

## Sources et licences

- Wiktionnaire et ses contributeurs : éditions locales ci-dessus et édition
  anglaise [portugaise](https://kaikki.org/dictionary/Portuguese/), dont les
  extraits adaptés sont attribués sous [CC BY-SA 4.0](../public/licenses/cc-by-sa-4.0.txt).
  Les liens par entrée désignent les pages sources. Les snapshots sont des
  extractions sélectionnées, les index sont des adaptations.
- [OpenUtau, révision 3f213e8](https://github.com/openutau/OpenUtau/tree/3f213e8993ca792c3e6f8958c92ab27eae78eac5/OpenUtau.Core/G2p/Data) :
  packs G2P et inventaires natifs ; SHA dans le script d'import précédent.
  Les lexiques MFA existants dans Verse servent de contrôle supplémentaire.
- [pt-lex](https://github.com/msamribeiro/pt-lex/tree/c3fe7b3f53dd7f0388716277fb1996d91ca98dee)
  : lexique manuel portugais européen, 1 024 entrées, 49 recoupements de
  graphies avec l'extrait local. Licence MIT du dépôt et attribution dans
  [le snapshot](local-contractions/snapshots/pt-lex-LICENSE.txt). Ce lexique
  ne sert pas à sélectionner une prononciation brésilienne. Les espaces de fin
  de ligne du fichier `pt-lex-phoneset.yaml` ont été retirés ; SHA-256 du
  fichier amont : `be34c59948d4dd799ece3f43c3d901caa6ef002f2fa866defb94ea953051226a`.
- [german-ipa-dict](https://github.com/devio-at/german-ipa-dict/tree/a08113e0ab80f049b625fc360196491f56243ca1)
  : édition anglaise, SHA du CSV épinglé par le script. Corrobore `ich's` et
  `wenn's` après retrait de l'apostrophe ; la source locale et OpenUtau
  restent nécessaires. Le dépôt indique CC BY-SA sans version explicite.
  Le CSV complet n'est pas redistribué.
- [FundéuRAE](https://www.fundeu.es/recomendacion/las-contracciones-pa-to-y-na-se-escriben-sin-tilde/)
  confirme les apocopes espagnoles et distingue le nom `pa` de la préposition
  réduite. Les règles ne réécrivent pas ces mots.

## Reproduction

Les scripts ne sont pas appelés par l'application. À la racine du dépôt,
utiliser un répertoire externe et neuf pour les téléchargements :

```sh
PUBLIC_DIR=/path/to/new-public-directory
mkdir "$PUBLIC_DIR"
for lang in es pt de; do
  curl -fL "https://raw.githubusercontent.com/openutau/OpenUtau/3f213e8993ca792c3e6f8958c92ab27eae78eac5/OpenUtau.Core/G2p/Data/g2p-$lang.zip" -o "$PUBLIC_DIR/g2p-$lang.zip"
done
curl -fL https://raw.githubusercontent.com/devio-at/german-ipa-dict/a08113e0ab80f049b625fc360196491f56243ca1/de_enwikt.csv -o "$PUBLIC_DIR/de_enwikt.csv"
python3 -B scripts/import-local-edition-contractions.py \
  --source docs/local-contractions/snapshots \
  --prior-pt docs/multilingual-contractions/snapshots/Portuguese.jsonl \
  --native "$PUBLIC_DIR" --german-ipa "$PUBLIC_DIR/de_enwikt.csv" \
  --pt-lex docs/local-contractions/snapshots/pt-lex.man --output "$PUBLIC_DIR/derived"
```

Le script vérifie les empreintes des sources. Comparer les fichiers `local-*.tsv`
avec `src-tauri/src/engine/target/` et les preuves avec
`docs/local-contractions/`. Pour reconstruire les extraits depuis les
éditions publiques, lancer `scripts/index-local-edition-contractions.py` avec
un nouveau répertoire externe. Les éditions Kaikki évoluent : une empreinte
différente arrête la reconstruction. Les snapshots conservés permettent la
reproduction hors ligne de la sélection.
L'import exige une observation de banque compatible avec les phones de référence.
Les nouveaux alias nécessitent une nouvelle qualification du rendu avant ajout.

## Vérification et limites

Les tests Rust contrôlent les exports USTX, les profils explicites et
automatiques, les frontières de langues, les mots pleins, les fragments et
les métadonnées des notes, ainsi que l'absence de métadonnées OpenUtau en SVP.
Le test natif OpenUtau exerce le cycle des hints avec une banque synthétique.
Les replis allemands et portugais sont qualifiés séparément sur la banque locale ;
le test synthétique ne garantit pas leur prononciation acoustique.
La sonde de rendu optionnelle vérifie les phones et un signal fini non nul
avec une banque et un vocodeur installés. Elle ne démontre pas à elle seule
la qualité acoustique ou la fidélité de toutes les banques.

La référence FR/EN créée avant cette passe compare les exports complets USTX
et SVP, profils français, anglais et automatique : 164 fichiers synthétiques
identiques octet pour octet après intégration. Le test
`fr_en_export_reference` permet de refaire ces exports dans un nouveau
répertoire externe. La partition privée reste hors dépôt et est contrôlée
localement sans appel au fournisseur de lecture.
Le manifeste initial des empreintes a pour SHA-256
`e5121394d0b695e45b0e1d8347d7aa82f1ee2b6415079db657152a3c3c334e21`.
Le rendu final porte sur 13 exports synthétiques, dont les deux
contre-exemples allemands ; les métriques et les fichiers audio restent externes.
