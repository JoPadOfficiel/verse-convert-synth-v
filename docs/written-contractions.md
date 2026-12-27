# Written contractions in French and English

## Behavior and scope

OpenUtau French Millefeuille and Automatic French apply exact written forms
from the local indexes. English ARPAbet and Automatic English use the English
index and the existing CMU dictionary. No full word is shortened because it
has fewer notes. The source lyrics, attack positions, durations, pitches and
proven holds remain intact. Synthesizer V receives no OpenUtau phoneme hints.
The existing Lectura v1 path remains available for ordinary eligible words.
Recognized local contractions cut its request windows. An unavailable service
retains local readings and the existing file-level recovery choice. Export
does not call the service.

The original handwritten French table still handles `p'tit`, `p'tits`,
`p'tite`, `p'tites` and the linked `maint'` / `nant` layout. A single
`maint'nant` attack remains unallocated. Source-proven holds consume no
additional vowel. The new tables use literal source spellings, including
straight and right curly apostrophes. They do not generate words from a
user's input. Ambiguous source fragments, manual hints and conflicts retain
the existing safeguards.

## Measured coverage

The audit compares distinct spellings after normalization. Counts describe
lexical coverage, not acoustic quality or every possible pronunciation.

| Scope | French | English |
|---|---:|---:|
| Public candidate records from the dictionary snapshots | 32,983 | 114,811 |
| Distinct candidate keys after removing nonwords | 13,950 | 85,803 |
| Distinct example tokens in the family index | 56,423 | 1,121 |
| Combined English family candidates, including dictionary entries | — | 1,375 |
| Accepted dictionary spellings | 5 | 18 |
| Accepted family spellings newly indexed | 400 | 827 |
| Existing CMU spellings made reachable with final apostrophe | — | 39 |
| Total indexed spellings | 405 | 884 |

For the 405 French entries, the test
`report_prior_french_lexical_coverage` compares the previous local lexical
resolver with the new hints. It found 251 equivalent readings, 53 changed
readings and 101 previously unresolved spellings. Thus 154 entries change
the lexical result. Some French pronoun
elisions already worked through the local prefix rules. Their presence in the
index does not imply a new pronunciation. Run the test with `--nocapture` to
inspect those counts. The index also establishes exact source ownership for
these forms. English excludes existing native spellings from the new count.
Ordinary elisions, possessives, punctuation, ambiguous homographs, unsupported
phones and unproven accent spellings are excluded. In particular,
`bowin'`, `windin'`, `readin'` and `tearin'` are not assigned a
single new reading.

French family evidence combines a written token attested in Wiktionnaire with
a native reading. Prefix forms use Lexique's verb category and phonemes.
The `j'` prefix uses /ʒ/ before a voiced onset and /ʃ/ before a voiceless
stop or /f/. Uncertain sibilant assimilation is excluded. Internal forms
require an exact full spelling with one written `e` at the apostrophe,
one Lexique schwa, and agreement with the native full reading. The retained
schwa deletion is licensed by the attested spelling. No full form is
converted to a contracted form. The English `-in'` family requires an
attested written token and a native `-ing` reading ending in /ɪŋ/. The
qualified /ɪn/ ending replaces that final phone. Conflicting CMU variants and
known ambiguous stems are excluded. A small additional English set uses
explicit multiword contractions or independently matching vowel omissions.
`ev'ry` keeps its existing poetic reading from CMU `every(2)`.

## Sources and licenses

- [Kaikki](https://kaikki.org/) extracts Wiktionary data. English Wiktionary
  contributors and French Wiktionnaire contributors are credited through the
  source page titles in the word-level evidence files. Source pages can be
  opened at `https://en.wiktionary.org/wiki/` or
  `https://fr.wiktionary.org/wiki/` followed by the URL-encoded title.
  Dictionary text and adaptations are distributed under
  [CC BY-SA 4.0](../public/licenses/cc-by-sa-4.0.txt). The derived indexes and
  evidence retain that license. The extraction retains spelling and page
  identifiers, not example sentences or audio.
- [Lexique 3.83](https://www.lexique.org/databases/Lexique383/) by Boris New,
  Christophe Pallier, Marc Brysbaert and Ludovic Ferrand supplies French
  grammatical categories and phonemic evidence. It is distributed under
  CC BY-SA 4.0. The source TSV SHA-256 is
  `637ba37a767a66679c48371d673ece50cbf541b49a4e40e598963d4f3fbce52b`.
  Verse maps supported symbols to Millefeuille phones and selects only
  spellings independently attested in the public index.
- [CMUdict](https://github.com/cmusphinx/cmudict/tree/74790861f652b15e4ac49015a90074ad62a27690)
  remains the English pronunciation authority for the family derivation.
  The existing [CMU notice](../public/licenses/cmudict.txt) applies.
- The previous [IPA Dictionary](https://github.com/open-dict-data/ipa-dict/tree/972cd67dd5f96bc5660e28070cde26e3928abcd7)
  comparison is recorded in the source audit. Its
  [MIT notice](../public/licenses/ipa-dict.txt) is retained. GLÀFF 1.2.2 was
  evaluated separately under CC BY-SA 3.0 and is not included in the indexes.

The [word evidence](written-contractions/) records source spellings,
transcriptions or relations, native bases and source page titles. The
[family audit](written-contractions/families-audit.json) and
[dictionary audit](written-contractions/written-audit.json) record counts,
exclusions and input hashes. The source snapshots were downloaded outside the
repository. Kaikki's live URLs can change. A changed hash stops regeneration.

## Public snapshot hashes

| Input | SHA-256 |
|---|---|
| [English Wiktionary French extract](https://kaikki.org/dictionary/French/kaikki.org-dictionary-French.jsonl) | `9053b1845fb3e045fa1fbe3f749122fa43e21b49bfa741cadd50255ae6ca0126` |
| [English Wiktionary English extract](https://kaikki.org/dictionary/English/kaikki.org-dictionary-English.jsonl) | `ce2b80e5ad1132f14cedd2f531a606e1f0c6aeab422d50515e88db13a16a59a7` |
| [French Wiktionnaire raw extract](https://kaikki.org/frwiktionary/raw-wiktextract-data.jsonl.gz) | `ae220d95994abb63b7d74746af3cf17533c1286ddb8e51dc743b699b3bc66951` |
| French candidate snapshot | `9b39afb635fcef1775bf54c00b991fa9a02949bb0aca8144d9777debb92ef291` |
| French edition candidate snapshot | `e59f1fd9b595cba95a1bd6927f2ab7981e1345d18f26f08b37e81946a862cfac` |
| English candidate snapshot | `af62339b795e9b2923019111c914dfe84cc8828e88cbd22b2ef640480835e0ce` |
| French example token index | `ffda2c886fb513b8e74aef842ab200930dbbaaeeec3ede240f487e256bb5d815` |
| English example token index | `9b0ff9586fa1dde359e643add82504fb80d3f95e1f46163fd1f6b6ca0429c5a5` |

## Reproduction

Run these development commands from the repository root. Set `PUBLIC_DIR`
to a new directory outside the repository. These explicit download commands
are never invoked by the application or its tests.

```sh
mkdir -p "$PUBLIC_DIR"
python3 -B scripts/index-written-dictionaries.py "$PUBLIC_DIR"
python3 -B scripts/index-written-families.py "$PUBLIC_DIR" fr
python3 -B scripts/index-written-families.py "$PUBLIC_DIR" en
curl -fL https://www.lexique.org/databases/Lexique383/Lexique383.tsv -o "$PUBLIC_DIR/Lexique383.tsv"
python3 -B scripts/import-written-contractions.py \
  --fr "$PUBLIC_DIR/French-candidates.jsonl" --fr "$PUBLIC_DIR/French-edition-candidates.jsonl" \
  --en "$PUBLIC_DIR/English-candidates.jsonl" --output "$PUBLIC_DIR/written-output"
python3 -B scripts/import-contraction-families.py \
  --lexique "$PUBLIC_DIR/Lexique383.tsv" \
  --fr "$PUBLIC_DIR/families-fr.jsonl" --en "$PUBLIC_DIR/families-en.jsonl" \
  --en-entries "$PUBLIC_DIR/English-candidates.jsonl" --output "$PUBLIC_DIR/family-output"
```

Compare the output with `src-tauri/src/engine/target/` and the evidence in
`docs/written-contractions/`. The family importer reads the checked-in
written indexes and evidence to avoid duplicate counts and to protect full
forms. Regeneration after a deliberate source update requires reviewing the
new hashes, counts and exclusions.

## Verification and limits

The integration suite checks every indexed entry against its expected hint and
source geometry. Separate tests check representative phonetic decisions,
bilingual routing, provider failure, full-form protection, source boundaries,
manual hints, holds and Synthesizer V isolation. The private score check uses
`VERSE_PRIVATE_CONTRACTIONS_SOURCE` with no predictor and stays outside Git.
The OpenUtau compatibility gate checks synthetic native consumers. Listening
with a real singer remains necessary for acoustic qualification.

Examples in Wiktionary can be dialectal or informal. A token occurrence alone
does not prove a pronunciation. The importer requires a compatible native base,
checks Lexique for French verbs or schwa, and rejects ambiguous English bases.
The source corpus is not a complete record of spoken French or English.
