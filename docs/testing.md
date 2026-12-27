# Testing

Verse tests source fidelity, projection safety, target representability,
renderer behavior, bundle integrity, and the desktop frontend separately. A
successful test run is not defined only by producing a project file: every
emitted lyric and note must retain source evidence, source topology must remain
stable, timing must be exact or refused, and a complete bundle must contain
exactly the audio assets declared by its manifest.

## Current verified baseline

The authoritative count is whatever the gate commands below report on the
revision under test; the suite grows with every change, so no fixed total is
recorded here.

Some Rust tests are ignored by design:

- private KAR parity fixtures;
- private-corpus gates;
- child-process helpers launched by their parent renderer tests.

Ignored private tests are not optional once explicitly requested. They fail if
their required fixtures are missing. Copyrighted fixtures remain outside Git.

The five-language pronunciation integration gate is
`src-tauri/tests/mixed_languages.rs`. Its committed fixtures cover MIDI, Soft
Karaoke, MusicXML and native MuseScore with French, English, Spanish, Portuguese
and German routing, OpenUtau per-note phonemizer overrides and track fallback,
SynthV split-word/metadata isolation, geometry conservation and a
French-liaison language boundary. Spanish/Portuguese cases verify pinned MFA
pronunciation lookup, exact-only lowering into the documented DiffSinger base
inventories, fail-closed regional/phone ambiguity, per-note phonemizer routing,
and source-word preservation when no exact hint can be emitted. The router's
focused unit suite in `engine/language.rs`
covers monolingual passages in all five languages, mixed passages, ambiguous
short words, proper names, neutral vocalises, malformed/incomplete fragments,
continuations and context across source-domain boundaries. The private
development oracle is ignored because the two supplied MSCZ masters are
copyrighted and are not checked into the repository.

To run that private gate, point Verse at the directory containing the exact two
masters and request the ignored test explicitly:

```sh
VERSE_MIXED_LANGUAGE_CORPUS_DIR=/path/to/private-masters \
  cargo test --manifest-path src-tauri/Cargo.toml --locked \
  --test mixed_languages supplied_private_scores_match_the_frozen_automatic_language_oracle \
  -- --ignored
```

Corrective acceptance also covers shared inflected words (`une` in Spanish and
Portuguese), punctuation-free four-language switches, and same-source sibling
context for neutral technical chord lanes. `output_tests::automatic_acceptance`
executes the private baseline multi-file `convert_files` helper in reordered batches and
checks independent Parts/verse rows, direct exports and bundle exports for both
SVP and USTX. These tests compare source geometry and language metadata rather
than treating a successful command as sufficient proof.

The full native gate resolves Verse's German override between Portuguese
and French notes, then round-trips the override and its source text.
The native compatibility gate additionally calls the pinned phonemizer's
`SetSinger`, `SetUp` and `Process` using exact hints produced by Verse. Synthetic
bank inventories exercise bare/prefixed Spanish allophones and Portuguese phones,
plus missing duration/acoustic symbols. Tiny untrained model fixtures supply
timing scaffolding; this gate does not assert audible quality or regional accent.

The private masters are SHA-256 pinned and the gate compares eligible sung lyric
records, including unresolved fragments, against a human-readable editorial oracle derived from each master's
source staff, measure, verse and lyric ownership. Continuation and geometry
conservation are covered separately by committed structural regressions. Audible
multilingual quality still requires opening the exported project with compatible
DiffSinger banks and listening across the language boundaries. Portuguese
Brazil/Portugal acoustic differences are singer-dependent and are not claimed by
the structural gate.

The separate White Christmas regression requires its exact private master and
must be explicitly activated. It checks the four French shared-word heads,
three unresolved fragment owners, source-proven holds and all 713 projected
notes without changing the source file:

```sh
VERSE_WHITE_CHRISTMAS_SOURCE="/path/to/OPEN White Christmas-SATB Pno TAB Do.mscz" \
  cargo test --manifest-path src-tauri/Cargo.toml --locked \
  --test mixed_languages white_christmas_french_refrain_preserves_fragment_ownership \
  -- --ignored
```

Public synthetic tests cover row-edge ownership, genuine English `noel`,
capitalized neutral vocalises, conflicting reliable neighbors and source/manual
barriers. The native compatibility suite also exercises French whole-word hints
and absent aliases with synthetic timing graphs; real-bank pronunciation and
listening remain separate evidence.

## Required quality gates

Fermata rhythm regressions cover omitted-duration symbols, explicit numeric holds,
score-global ownership, repeated occurrences, exact segment boundaries and
both target tempo maps. Renderer preparation tests verify that the full-score
reference and all isolated Part inputs use the same explicit timing policy:
omitted `timeStretch` is neutral, and positive authored numeric values remain
authoritative. Symbols alone do not authorize derived slowdowns.
The private real-renderer gate compares the vocal tempo map with independently
exported MuseScore MIDI and retains a rendered WAV:

```sh
VERSE_MUSESCORE_GATE=/path/to/MuseScore \
VERSE_FERMATA_SOURCE=/path/to/private-legacy-score.mscz \
VERSE_FERMATA_OUTPUT_DIR=/path/to/new-receipt-directory \
  cargo test --manifest-path src-tauri/Cargo.toml --locked \
  supplied_legacy_fermata_render_preserves_the_vocal_tempo_map -- --ignored
```

`private_rhythm_corpus` additionally requires `VERSE_RHYTHM_CORPUS_DIR` and a
new `VERSE_RHYTHM_REPORT_DIR`. Request it with `--test private_rhythm_corpus --
--ignored`; all supported source files outside existing bundles are included.
Its source/serializer assertions are structural evidence; independent renderer
MIDI and audio remain separate checks.

Pronunciation feedback adds `src-tauri/tests/pronunciation_feedback.rs` and
`pronunciation::commands::tests`. These exercise explicit listening approval,
SQLite restart/migration/backup, JSON pending import/deduplication/revocation,
scope/manual barriers, emitted geometry associations, source/memory snapshot
staleness, delayed export, command cancellation and bounded snapshot retention.
`tests/pronunciation-contract.test.mjs` audits the actual `generate_handler!`
registration, rejects legacy conversion/export RPC exposure and exercises the
frontend's registered direct/batch/bundle adapters with an analysis snapshot.
Command tests also reject missing, unknown and mismatched export snapshot IDs.
`tests/pronunciation-removal.test.mjs` checks tracked product and build surfaces
for removed candidate integration and compares the retained Rust/frontend memory
DTO fields. Automatic routing uses only the bundled deterministic baseline and
validated human corrections. Cancellation and deadline failures use
`PRONUNCIATION_CANCELLED` and `PRONUNCIATION_DEADLINE`.

Export references are retained explicitly in application user data. The UI
does not remove references or original snapshots when a correction is revoked.
Phone corrections without qualified voice inventories remain stored evidence;
they do not become automatic hints or claimed acoustic improvements.

Run the following commands from the repository root:

```sh
npm ci
npm run version:check
npm test
npm run test:openutau:compat
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --locked -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --locked
```

These are the same core gates used by CI. `npm test` includes the rendered
pronunciation regression and therefore needs Chrome or Chromium. The separate
OpenUtau compatibility gate needs .NET SDK 10 and network access to fetch the
two allowlisted immutable OpenUtau revisions. Before applying the repository
patch, the gate
also asserts that native `UNote` YAML still exposes the per-note `phonemizer`
override and that `UPart` resolves that override through `PhonemizerFactory`.
The default full gate targets `3f213e8993ca792c3e6f8958c92ab27eae78eac5`
(0.1.569). CI runs the full qualification gate for both that baseline and
`ec7ba520583173c67aabfc5feab33390b4f720a4` (exact 0.1.571-beta):

```sh
bash scripts/test-openutau-clean-lyrics.sh --native-only \
  --revision 3f213e8993ca792c3e6f8958c92ab27eae78eac5
bash scripts/test-openutau-clean-lyrics.sh --native-only \
  --revision ec7ba520583173c67aabfc5feab33390b4f720a4
```

`--native-only` does not run Cargo or synthesize with models. Its explicit
synthetic input exercises native USTX 0.6 load/save/reload, distinct Part/voice
ownership, French/English/Spanish/Portuguese per-note overrides and inline hints,
continuation markers, declared expression descriptors, expression values and
ordinary curves. The real native lyric command changes a word, saves/reloads it
and undoes it while preserving both a single explicit tempo and an authored
three-entry tempo map. TimeAxis values are checked at transition boundaries and
against an independent piecewise clock expectation. The exact beta additionally
round-trips supplied RPIT/PITO masked values and absent intervals, and verifies
that old input without graphs retains native defaults without graph selection or
invented automation. Nonempty user graph execution and acoustic playback are not
qualified by this sidecar; no daily alpha revision is selected or tested.

Only the two complete SHA values above are accepted; tags, branches, abbreviated
hashes and arbitrary revisions fail before checkout. Caption patches are mapped
per revision and checked before application. The beta uses its native xUnit v3
4.0 / Microsoft.Testing.Platform invocation, while the baseline retains VSTest.
A separate **test-host-only** path patch isolates native preferences, caches and
data; never include that isolation patch in a distributed OpenUtau application.
The sidecar requires Python 3 to check TRX outcomes and required test coverage;
successful execution with missing or skipped selected cases fails qualification.

For retained evidence, pass `--results /path/to/new-directory`. It retains TRX and
`qualification.txt` with the exact consumer tree and test/patch blob hashes;
existing directories are rejected. Hashes identify the disposable patch/test
copies and snapshotted fixture inputs actually consumed. CI retains both
consumer receipts as `openutau-qualification`, including available failure
receipts. `--source-checkout /path/to/local/git-clone`
fetches the selected immutable commit locally, ignoring checkout modifications.
Neither option opens or changes the installed consumer or private projects.

`--fixtures-only` runs the existing pronunciation lifecycle tests without Cargo
when both `VERSE_OPENUTAU_EXACT_HINT_FIXTURE` (Verse-generated TSV) and
`VERSE_OPENUTAU_PRONUNCIATION_FIXTURE` (Verse-generated USTX) already exist.
It uses the five committed synthetic multilingual USTX fixtures; a Rust test
checks those fixtures against current Verse exports.
The default full mode retains their existing Cargo generation and untrained
timing scaffolds. These are separate from the model-free native sidecar; passing
the latter does not establish DiffSinger acoustic quality or beta real-bank
pronunciation.

The CI
environment uses Node 22, .NET 10, Rust 1.93.0, an immutable npm install, the
locked Cargo dependency graph, and Ubuntu 22.04 native Tauri dependencies.

The browser gate retains all 67 rendered application cases and six full page
reloads, with native Tauri IPC/dialogs mocked. It requires a complete passing
receipt; assertion, navigation, receipt, startup, and cleanup failures remain
blocking. The lifecycle regression tests also exercise slow startup, process
exit/spawn errors, delayed profile writes, forced shutdown, and timeout release.

Browser environment controls (all durations are positive integer milliseconds):

- `VERSE_BROWSER_STARTUP_TIMEOUT_MS`: total deadline for the DevTools endpoint,
  connection, and test-page readiness (default `30000`).
- `VERSE_BROWSER_TIMEOUT_MS`: test receipt deadline after starting the cases
  (default `60000`).
- `VERSE_BROWSER_STOP_TIMEOUT_MS`: each graceful/forced process shutdown wait
  and the Vite shutdown deadline (default `5000`).
- `VERSE_TEST_CHROME`, `VERSE_BROWSER_BIN`, or `CHROME_BIN`: Chromium executable,
  in precedence order; otherwise the harness locates the platform default.
- `VERSE_BROWSER_REPORT`: receipt path (default
  `src-tauri/target/pronunciation-browser/results.json`).

Chromium keeps its sandbox enabled. Failures include the startup stage and the
last 16 KiB of browser stderr when available. Cleanup waits for the owned child
and its stderr pipe to close before removing its isolated profile, retries
transient filesystem removal errors, and reports any remaining cleanup failure.
If SIGTERM times out, it logs the escalation, sends SIGKILL only to that child,
and waits again. If the child cannot be confirmed closed, its profile is retained.

`npm run version:check` verifies that the strict SemVer value is synchronized
across:

- `package.json`;
- the root package entries in `package-lock.json`;
- `src-tauri/Cargo.toml`;
- the Verse package in `src-tauri/Cargo.lock`;
- `src-tauri/tauri.conf.json`;
- `.release-please-manifest.json`;
- the latest dated heading in `CHANGELOG.md`.

For a release tag, also validate the exact `vVERSION` value:

```sh
node scripts/check-version.mjs --tag v0.4.0
```

Replace `v0.4.0` with the release being validated.

## What the active suites cover

### Rust unit and integration tests

The Rust suites exercise:

- MIDI SMF 0/1 parsing, event ordering, Windows-1252 text, lyric events,
  Soft Karaoke qualification, note-on velocity zero, and malformed input;
- source-faithful KAR lyric ownership, detached-lyric ambiguity, percussion,
  chord ambiguity, and lyric-free MIDI;
- MusicXML/MXL Parts, staves, voices, lyric lanes, ties, tuplets, repeats,
  encodings, percussion, archive safety, and exact rational timing;
- native MuseScore 2/3/4 parsing, master-score selection, styled lyrics,
  voice topology, grace notes, local meters, and malformed archives;
- SVP serialization and validation, including that the blick grid refuses an
  inexact position rather than rounding it;
- USTX serialization: byte-exact YAML output, the 480-tick exactness gate
  refusing a septuplet, the 10-tick duration floor, the `+~`/`+` marker
  vocabulary, `lyric: ""` for an untexted note, monophonic overlap refusal, and a
  marker refused across a gap;
- the projection seam: that a lane sounding two notes at once is reported with
  both ticks, that notes which merely touch are not, and that the order a
  projection was built in cannot hide a stack;
- cross-format parity: that a MusicXML and a MuseScore voice each sounding two
  notes at one instant become two monophonic lanes both targets accept;
- target dispatch: that the analysis gate refuses exactly what the write boundary
  refuses, that the two marker vocabularies agree on `+` for a split and never on
  the hold, that `ExportTarget`'s serde values are the stable `"svp"`/`"ustx"`
  protocol strings with Synthesizer V as the default, and that a refusal stays
  distinguishable from an encoder fault;
- that lyric text of any language reaches the output byte-exactly with nothing
  configured (`tests/language_fidelity.rs`, covering fr, es, en, pt, de, pl, tr);
- Part-level stem planning, including an accompaniment stem for a note-free
  Part with playable chord symbols;
- MIDI/KAR stems: MuseScore's import of the whole file (a `.kar` handed over as
  `.mid`) silenced to one Part per stem when the Part mapping is proven by
  count, order and track-name suffix; the per-track fallback (the
  byte-identical `MTrk` after the global marks, no channel state from another
  track) with `MIDI_STEM_IMPORT_MAPPING_UNPROVEN` for a merged or renamed Part,
  an unreadable import or a renderer without conversion;
  `MIDI_STEM_SHARED_NOTE_ROUTE` reported rather than refused; and SMF 2,
  invalid port, conflicting global mark and unrepresentable-delta refusals;
- silenced-score stems: only `<play>0</play>` inserted into other Parts'
  notes and chord symbols, fermatas, breaths and excerpts untouched, a score
  with nothing else audible passed through byte for byte, and Part-count,
  Part-identity, staff-count and ownerless-staff refusals for native and
  converted MusicXML/MXL scores;
- mid-score MuseScore instrument, channel and staff-type changes and MusicXML
  `<sound>` changes: kept with the initial owner between pitched roles, refused
  with `SOURCE_INSTRUMENT_OWNERSHIP_UNRESOLVED` when they can alter percussion
  identity;
- contextual MIDI gain contributors (port declarations, SysEx, CC120–127)
  authenticated in the preservation ledger by lane or route and time, while
  unrelated IDs stay rejected and context alone never supports a curve;
- renderer probing, fixed arguments, timeouts, process-tree termination,
  output validation, the `--score-parts` API (not used by bundles),
  score-to-`.mscz` conversion with its 32 MiB cap, and the bounded macOS retry
  policy;
- preservation-ledger completeness, hashes, audio references, staging,
  rollback, destination races, and atomic no-replace bundle publication;
- both bundle project variants: that a `.ustx` bundle references the same stems
  as its `.svp` counterpart, that `svpGroupId` is empty in a `.ustx` bundle and
  verification refuses a non-empty one, that a wave part's offsets are all zero
  and its `file_duration_ms` matches the validated WAV, and that the committed
  `.ustx` re-reads through the strict reader;
- public-corpus auditing and deterministic render sampling.

The integration tests also lock these behaviors:

- a lyric-free MIDI file succeeds with no synthetic vocal track;
- generic MIDI Text is not silently promoted to lyrics;
- the first note of the supplied “This Little” score is pitch 65 with an empty
  lyric, and the first non-empty source lyric is `let`;
- every projected `la` has a corresponding source lyric;
- source percussion inventory and channel metadata survive MusicXML parsing;
- equivalent MusicXML and MuseScore sources retain stable Part/staff/voice
  topology.

### Frontend tests

The Node tests cover frontend utilities, structured error parsing, the
distinction between renderer/audio errors and other export failures, vocal
override state, per-target default output paths, and version-check behavior.

## Real-file fidelity gates

The real-file tests return early when their environment variables are absent.
Provide the audited score paths to activate them:

```sh
VERSE_MSCZ_GATE="/path/to/This Little S_Pno Melodie.mscz" \
VERSE_MXL_GATE="/path/to/Help SAB PB MZ4.mxl" \
cargo test \
  --manifest-path src-tauri/Cargo.toml \
  --locked \
  --test source_fidelity
```

These files are evidence gates, not snapshots committed to the repository. The
MSCZ fixture currently proves 924 source notes and 171 source lyrics. The MXL
fixture proves 695 unpitched source percussion notes for Part `P6`, including
the source MIDI channel metadata.

## Private regression corpus

Run both ignored corpus tests with the audited private directory:

```sh
VERSE_CORPUS_DIR="/path/to/private-corpus" \
cargo test \
  --manifest-path src-tauri/Cargo.toml \
  --locked \
  --test corpus \
  -- \
  --ignored
```

The private KAR expectations are exact:

| Fixture | Projected source-backed lyrics |
|---|---:|
| Beatles — All You Need Is Love | 207 |
| Beatles — HELP | 314 |
| Dirty Dancing — She's Like the Wind | 218 |
| Elvis Presley — Heartbreak Hotel | 276 |
| Elvis Presley — Hound Dog | 244 |
| Cabaret | 178 (170 distinct source lyrics) |
| Queen — Crazy Little Thing Called Love | 0 |

The Queen result is intentionally empty because the source does not prove a
safe melody binding. Cabaret preserves source-proven harmony copies across two
singing voices. Neither case may be “repaired” by inventing lyrics or a fallback C4.

The private score fixtures lock:

- “This Little”: 2 Parts and 3 source voices;
- “Help” MXL: 6 Parts and 10 source voices;
- “Help” MSCZ: 6 Parts and 10 source voices;
- “Iko Iko”: 8 Parts and 9 source voices;
- exactly one stem per audible Part (notes, or playable chord symbols only);
- no empty vocal track in the generated project.

## Public OpenScore corpus

The reproducible public corpus is OpenScore Lieder at the pinned commit
`6b2dc542ce2e8aa4b78c8ee62103b210efc07015` under CC0-1.0.

Parse and project the complete pinned corpus:

```sh
scripts/run-openscore-corpus.sh --full-parse
```

Also render the default deterministic sample of three scores and one stem per
source Part, each the whole score with every other Part silenced, as bundles
render them:

```sh
VERSE_MUSESCORE_GATE="/path/to/mscore" \
scripts/run-openscore-corpus.sh --full-parse --render-sample
```

The current accepted baseline is:

- 1,352 score files discovered;
- 1,343 files parsed;
- 1,277 files projected exactly;
- 75 files classified as evidence-ineligible;
- 0 unexpected errors;
- 0 evidence-invariant failures;
- 2,893 Parts and 7,154 voices;
- 1,442,554 source notes;
- 284,314 source lyrics;
- 244,645 projected lyrics;
- 3 deterministically selected scores rendered;
- 6 expected Part stems rendered, each the whole score with the other Part
  silenced;
- 0 render errors;
- MuseScore 4.7.5 used for the render sample.

The runner verifies the repository URL, exact commit, clean checkout, and
license evidence before auditing. Unknown errors fail the run. Only a narrow,
typed set of structures that cannot be projected exactly may be classified as
evidence-ineligible. Drift in the file counts also fails; the Part, voice, note
and lyric totals are recorded for comparison but not enforced.

## Full renderer integration

MuseScore-dependent integration can be activated with:

```sh
VERSE_MUSESCORE_GATE="/path/to/mscore" \
VERSE_SCORE_PARTS_GATE="/path/to/score.mscz" \
VERSE_BUNDLE_GATE="/path/to/score.mscz" \
VERSE_PART_MAPPING_GATE="/path/to/mapping-fixture-or-directory" \
cargo test --manifest-path src-tauri/Cargo.toml --locked
```

Use a supported MuseScore 3.6.2+ or MuseScore 4 executable that advertises
`--score-parts`. MuseScore 4 is required when the native input itself is a
MuseScore 4 score.

### Complete bundles

Use the complete-bundle gate to verify Part isolation through rendering and
transactional publication:

```sh
VERSE_MUSESCORE_GATE="/path/to/mscore" \
VERSE_BUNDLE_GATE="/path/to/private-score.mscz" \
VERSE_BUNDLE_OUTPUT_DIR="$PWD/_bmad-output/bundle-part-gap-verification" \
cargo test --manifest-path src-tauri/Cargo.toml --locked --lib \
  configured_real_renderer_exports_one_verified_stem_per_source_part -- --nocapture
```

The output directory must not exist and its parent must already exist. This
gate exports both English-profile USTX and SVP bundles, checks the full manifest
and ledger, verifies byte-identical source snapshots and unchanged vocal content,
and checks one audio track per required Part plus the full-score reference.
It writes `verification-ustx.json` and `verification-svp.json` alongside the
bundles, recording source hashes, source Part identities, and track counts.
Without `VERSE_BUNDLE_OUTPUT_DIR`, successful outputs are removed after testing.
Keep scores, audio, bundles, and verification receipts in ignored local paths.

`VERSE_PART_MAPPING_GATE` (a file or a directory of sources) runs
`configured_real_renderer_maps_every_stem_onto_one_source_part`: every stem of
every source must map onto exactly one source Part, and each silenced score or
MIDI import must leave only that Part audible. MusicXML/MXL and MIDI/KAR
sources are converted by the configured MuseScore first; a MIDI source prints
which isolation method its import proved.

Native MuseScore score stems may retain a quiet overrun of at most two seconds
at the actual, matching sample rate. Verse checks every excess sample strictly
after the full-score reference end: floats must be finite with absolute value
at most `1e-4`, and integer PCM must be zero. Audible, oversized, wrong-rate,
and other-source overruns fail. Tail inspection uses bounded memory and the
configured output byte limit. Renderer hashes are always verified before any
allowance; WAV headers and samples remain byte-identical, including opening
rests and ordinary float format tag 3 required by OpenUtau's audio reader. No
samples are removed, shifted, rewritten, or padded. Accepted tails produce a
`MUSESCORE_QUIET_TAIL` diagnostic; length and tail checks do not establish exact
musical alignment. Deterministic `bundle::tests::quiet_tail_` tests cover these
checks through WAV inspection and transactional SVP/USTX bundle publication.

### Manual real-file stem fidelity check

This is not an in-repo gate and cannot be reproduced from the repository. It is
a manual procedure run with an out-of-repo harness, private source files and
local audio audits, none of which are committed. Length checks cannot show
that a stem is in time or complete, so before a release that changes stem
isolation, export a complete USTX bundle for each private MIDI, KAR, MusicXML,
MXL and MuseScore source through the public `pronunciation_export_bundle` RPC
with its matching analysis snapshot, render with
the installed MuseScore, and check that:

- every source produces a bundle and no drum note appears in a vocal track;
- every audible stem has a global offset of 0 ms (±25 ms) against the reference
  mix, found by cross-correlating its envelope with the mix;
- the stems sum to the reference mix with a residual of at most -10 dB. MuseScore
  does not mix Parts linearly, so a bit-exact sum is not expected;
- a stem's note onsets match its own source track or Part better than any
  other stem's;
- for KAR sources, the notes each stem plays are the notes MuseScore's import of
  the whole file gives that track: same onsets, keys, durations and velocities.
  A stem cut from the silenced import satisfies this by construction; a
  per-track fallback stem is checked against the whole-file import.

A native score without a Part-specific timing modifier is expected to render
stems identical to MuseScore's own Part render; a fermata or breath on only
some Parts is the case the whole-score stem exists for.

## Offline French dictionary inspection

Run `python3 scripts/check-french-dictionary.py yeux jeu clairs` to inspect
complete literal dictionary keys in the shipped French corpora. The JSON report
retains source line numbers, original symbols, curated and community readings.
Add `--millefeuille-pack /local/g2p-fr-millefeuille.zip` to compare against a local
OpenUtau dictionary pack; pack, dictionary, inventory and corpus hashes are
recorded, with source headers and row coordinates. Its ONNX graph is never run.
The inspector follows the pinned native separator, inventory filtering and
last-entry precedence; malformed rows and filtered symbols stay explicit.
The tool distinguishes missing keys, absent native readings and conflicting
readings without changing the input or guessing a replacement.

This reports dictionary evidence only. Runtime aliases, ambiguous words, source
syllables, language ownership, liaison and audible singing need separate checks.
Inspect score-export `FRENCH_LIAISON_APPLIED` and
`FRENCH_PRONUNCIATION_UNSUPPORTED` diagnostics for context. The `french_phonetics`
integration suite covers `tes yeux clairs` in all vocal Parts, explicit French
and Automatic, with direct contact and source-owned held syllables. It also
refuses unowned, broken or conflicting hold chains and source-boundary crossing.
Native qualification verifies both the embedded `yeux`/`jeu` readings and the
contextual `fr/z fr/y fr/ee` hint; neither establishes acoustic quality.

## Interpreting a failure

A parser or projection refusal is not automatically a regression. Verse
deliberately fails closed when ownership or timing cannot be represented
exactly. A regression exists when one of these occurs:

- source evidence disappears from the inventory or preservation ledger;
- an emitted note or lyric has no source evidence;
- an empty lyric becomes `la`, `a`, or another fabricated syllable;
- an arbitrary source pitch becomes a fallback pitch;
- Parts or source voices are merged unexpectedly;
- a timing that does not divide exactly into the selected target's grid is
  rounded, truncated, or lengthened instead of refused;
- a hold marker is emitted in the other target's vocabulary, turning a hold into
  a split or a split into a hold;
- a refusal appears for the first time at export instead of at analysis;
- changing the export target changes the bytes the other target writes;
- a renderer failure leaves a published or partial destination;
- a manifest, hash, stem identity, WAV, or project audio reference passes despite being
  inconsistent.

When adding support for a previously ineligible construct, add a focused unit
test, a fidelity assertion, and—where legally possible—a corpus case. Do not
broaden an allowlist merely to make a corpus total green.

## Lectura reading verification

Word-level fallback warnings must not block export or mask a simultaneous
service failure. Check both profiles with repeated source-owned split words,
and verify that uncertain recovered fragments are never transferred. A sung
schwa must be present in the pinned dictionary and have a written attack.

The ignored private comparison requires explicit authorization to transfer
eligible French and English phrases to Lectura. Run it with:

```sh
VERSE_COMPARISON_DIR="/path/to/private-corpus" \
  cargo test --manifest-path src-tauri/Cargo.toml --locked --lib \
  compare_private_scores_with_validated_lectura -- --ignored --nocapture
```

Set `VERSE_COMPARISON_REFERENCE` to append one authorized score outside the
directory. A real HTTP 429 stops the run before the next file and fails the
comparison. Do not retry until the service permits it. The test also fails
on a missing conversion or if no provider reading was applied across the run.
The harness traverses supported source files, skips hidden entries, symlinks
and bundles, and compares local and provider assisted projections by source
note. Files run in order with the shared twenty-minute batch budget. The report contains only
anonymous file ordinals, counts and diagnostic codes. The `accepted` count
measures word occurrences assigned provider hints, including cache reuse.
The `changed` count compares hints present in both outputs. The `added` count
tracks source notes newly given hints. It checks input bytes and note geometry;
it does not establish audible quality. Test counters distinguish transport,
budget, response validation, unsupported IPA and note allocation. IPA counts
are a subset of validation failures; circuit and budget counts are refused
attempts, not additional HTTP requests.

The pronunciation overlay maps validated IPA into native hints only when each
source attack has a compatible vowel. The multilingual integration tests cover
local FR/EN/ES/DE/PT boundaries, refusal of transfers outside French and English,
phrase context and liaison placement. A failed or incompatible reading keeps
the local projection and emits a warning. Native compatibility checks establish
schema and phonemizer behavior; listening with an installed compatible bank
remains necessary to assess sung pronunciation.

`engine::lectura::tests` uses a loopback HTTP server, never the public provider,
to verify the lyric-free `/v1` status GET, all advertised v1 service-limit units,
the unauthenticated `/v1/lire` body (`texte` and `langue`), strict Unicode-scalar
form/offset alignment, apostrophe elision and clitic spans, French fixed
expressions, `enchainement`, and the five
locally mapped consonant labels, malformed/unknown response data, HTTP status
and `Retry-After`, network/timeout failures, redirect refusal and response/request
bounds. Validated provider readings can be mapped to native USTX hints; raw
provider fields are not serialized. `french_phonetics`
injects deterministic predictors for source-owned
phrase grouping, manual hints, punctuation, line breaks, provenance barriers,
owned/unproven holds, split words, phone preservation and target/profile isolation.
English fixtures cover local homograph selection from aligned grammar, fallback
on rejected responses, and isolation of the two languages. French and English
share the request budget and usage counters.
Command tests exercise sealed analysis through direct, batch and bundle exports,
retry snapshot replacement with source/revision checks, and status-free exports.
The pronunciation memory suite checks local aggregate counters across restart,
seven UTC days and rollover with no stored lyrics or source IDs. Ordinary test
and library conversion stays offline; public-service probes use synthetic words
only and remain separate from the required deterministic gates.

The rendered browser suite checks the startup and refreshed status IPC contains
no lyric or source arguments, the selector exposes only Automatic and validated
versions, and Settings displays announced limits and local seven-day counts. It
also exercises Retry analysis and Convert anyway on separate files, verifies
that the new snapshot replaces only the retried file, and checks that batch
export skips unapproved files. It verifies the snapshot IDs used for both
vocal and bundle exports without further Lectura calls.

Manual acoustic qualification still requires opening generated USTX in the
pinned OpenUtau version with a compatible French bank and listening to `tes yeux`,
`et un` and `des héros`. HTTP labels, YAML and native compatibility do not prove
audible liaison quality.

An explicit synthetic live check is available:

```sh
VERSE_LECTURA_PROBE_OUTPUT_DIR=/path/to/new-output-directory \
  cargo test --manifest-path src-tauri/Cargo.toml --locked --test french_phonetics \
  live_lectura_synthetic_phrases_keep_millefeuille_phones -- --ignored
```

The optional output directory must not exist. It retains three USTX projects,
never the HTTP request or response payloads. This test is ignored by the normal
suite because it depends on the public provider's availability and behavior.

The French sung liaison test uses a synthetic MuseScore phrase to check the
two /z/ onsets in *nous irons encore* with the public service. Offline tests
cover the same phrase across four adapters, source syllables, punctuation,
manual hints, rests and provider failure. Native tests exercise the explicit
French hints with a synthetic singer. The English live test checks status,
analyzes a synthetic phrase in Automatic, then verifies the verb ending of
*close* in the serialized USTX. Run the live
tests with the following command.

```sh
cargo test --manifest-path src-tauri/Cargo.toml --locked --no-fail-fast \
  --test english_phonetics --test french_phonetics live_lectura -- --ignored
```
