# Written contractions in Spanish, Portuguese and German

This document records the earlier index. See the [local edition extension](local-contractions.md)
for the current totals, bank qualification and additional sources.

The French and English indexes retain priority and their existing behavior.
The new indexes apply only after the existing language decision. They do not
supply language anchors. German adds contextual evidence for the single
qualified spelling, with independent German context required. Shared words
keep their existing route. No new service, model or runtime download is used.
Lectura remains restricted to its existing French and English paths.

## Qualified output

| Language | Distinct candidates | Explicit hints | USTX example in the matching profile |
|---|---:|---:|---|
| Spanish | 6,711 | 9, including 1 existing spelling reactivated | `pa'l[p a l]` |
| Portuguese | 6,449 | 2 | `d'ocê[d o s e]` |
| German | 3,376 after case filtering | 0 | `geht's` with native German G2P |

The Spanish hint uses the native Spanish inventory. Portuguese uses the
native Portuguese inventory. Automatic writes the corresponding per-note
phonemizer name on qualified attacks. Explicit profiles use their track
phonemizer. The original spelling remains before the hint. The serializer
preserves the note clock. Full forms `para`, `você` and `geht` retain their
existing behavior.

The German source `geht's` lists /ɡeːts/ and agrees with the pinned stock
OpenUtau `g ee ts` reading. A real installed bank rejected the manual
`ee` alias. Its native G2P mapped the word to `de/g de/eh de/ts` and rendered
successfully. Verse does not know the selected bank at export time, so it
retains the original word and emits an explicit warning. Other German
contractions without a qualified reading also retain native fallback.
The verified source reading is recorded in
[verified German evidence](multilingual-contractions/verified-fallback-de.jsonl).

The Spanish `pa'` source spelling becomes reachable with its final apostrophe.
The Spanish `pa'l` source lists a single vowel. The Portuguese `d'ocê` source
lists /doˈse/. Accepted spellings and exact source transcriptions are listed in
the [evidence](multilingual-contractions/).

These entries are not a general rule for dropping vowels or changing
pronunciation. The importer rejects conflicting IPA, unsupported phones,
capitalized German source entries, ordinary German spellings, and unconfirmed
German mappings. For instance, `gibt's` has no qualified IPA in the snapshot.
Its text is retained with a warning. Portuguese `pra` has differing regional
vowels, and the existing MFA policy remains in force. No dialect is selected
from an ambiguous response. Normal grammatical contractions already handled by
the existing dictionaries are not counted as new entries.

The spelling `mija` also occurs in the Portuguese routing lexicon. Its Spanish
reading is only available after Spanish ownership has been established.

## Provenance

The [audit](multilingual-contractions/audit.json) records source and snapshot
hashes, counts and exclusions. Reduced public snapshots are retained in
[snapshots](multilingual-contractions/snapshots/) to support offline regeneration.
The live Kaikki URLs may change. The download script rejects a changed hash. Kaikki extracts English Wiktionary data for
[Spanish](https://kaikki.org/dictionary/Spanish/),
[Portuguese](https://kaikki.org/dictionary/Portuguese/) and
[German](https://kaikki.org/dictionary/German/). The source word page is
`https://en.wiktionary.org/wiki/` followed by the URL-encoded word and its
language section. Wiktionary contributors retain attribution. Adapted indexes
and evidence are distributed under [CC BY-SA 4.0](../public/licenses/cc-by-sa-4.0.txt).

The [OpenUtau 0.1.569 source](https://github.com/openutau/OpenUtau/tree/3f213e8993ca792c3e6f8958c92ab27eae78eac5/OpenUtau.Core/G2p/Data)
was inspected to verify the native inventories and the German reading.
The upstream packs are not redistributed. The German match requires the
transcribed reading to match the unique native reading of the spelling
without its apostrophe. See the pinned pack hashes in the audit.

## Reproduce

From the repository root, set `PUBLIC_DIR` to a new directory outside the
repository. Download only public data.

```sh
# Optional verification of the original public exports, which may have changed:
# python3 -B scripts/index-multilingual-contractions.py "$PUBLIC_DIR"
for lang in es pt de; do
  curl -fL "https://raw.githubusercontent.com/openutau/OpenUtau/3f213e8993ca792c3e6f8958c92ab27eae78eac5/OpenUtau.Core/G2p/Data/g2p-$lang.zip" -o "$PUBLIC_DIR/g2p-$lang.zip"
done
python3 -B scripts/import-multilingual-contractions.py \
  --source docs/multilingual-contractions/snapshots --native "$PUBLIC_DIR" --output "$PUBLIC_DIR/derived"
```

The importer verifies the source snapshots and native pack hashes. Compare
`written-*.tsv` and `refused-*.tsv` with `src-tauri/src/engine/target/`.
Compare the evidence and audit with `docs/multilingual-contractions/`.

## Verification

The Rust integration suite checks the serialized USTX lyrics, phonemes,
phonemizer selection and timing for all five languages. It also checks mixed
automatic routing and SVP output. The pinned OpenUtau compatibility gate
exercises representative native hints in a synthetic singer. The private
French score is checked offline with no predictor. These checks do not prove
acoustic quality for every voicebank. A bank must contain the selected
phonemes and support the chosen language. Real audio rendering requires a
compatible installed singer and vocoder.

## Real acoustic rendering

The optional [native render probe](../scripts/test-openutau-real-render.sh)
uses five synthetic USTX files exported by Verse, an installed DiffSinger
bank and a local vocoder. It checks the native phoneme sequence and requires
finite, nonzero audio. Set `VERSE_RENDER_BANK` and `VERSE_RENDER_VOCODER` to
absolute local directories. Set `VERSE_RENDER_OUTPUT` to a new absolute
directory. The script isolates OpenUtau state and caches and never uses the
private score. The source checkout may be supplied through
`VERSE_OPENUTAU_SOURCE`. The test requires the existing .NET 10 native gate
environment and its build dependencies.

The local qualification rendered all five examples with one installed
multilingual bank. The native outputs were `fr/sh fr/p fr/ee`,
`en/g en/ow en/ah en/n`, `es/p es/a es/l`, `pt/d pt/o pt/s pt/e` and
`de/g de/eh de/ts`. The German alias was selected by the native bank
dictionary. These results do not guarantee pronunciation or rendering on
other banks. Listening remains necessary for acoustic quality assessment.
