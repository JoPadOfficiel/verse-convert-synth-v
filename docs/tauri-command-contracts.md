# Tauri Command Contracts

## Boundary

`src/lib/tauri.ts` is the frontend adapter. Snapshot-aware Rust command adapters
live in `src-tauri/src/pronunciation/commands.rs` and are registered in
`src-tauri/src/lib.rs`, which retains private orchestration helpers. The webview
exchanges compact
JSON-compatible DTOs; source bytes, parsed musical IR, and audio never cross
IPC.

Rust DTOs use camelCase serialization and are mirrored explicitly in
TypeScript. Any shape change must update both sides and tests together.

## `exportTarget`

`exportTarget` names the project format an export writes:

```text
"svp"   // Synthesizer V, project version 113
"ustx"  // OpenUtau, ustx_version 0.6
```

These serde values are a protocol contract with the webview. It is optional
everywhere and defaults to `"svp"`, so a caller that names no target keeps
0.4.9's behaviour exactly. An unknown value is a deserialization error, not a
silent fallback.

`language` is a vestigial parameter. It is still accepted for compatibility and
still defaults to `"english"`, but no serializer reads it: the Synthesizer V
target writes an empty `database.language` and the OpenUtau target writes no
language at all. The frontend passes the constant `"english"`; there is no
language selector, and nothing about lyric text depends on it.

## `pronunciationProfile`

All three conversion/export commands accept the optional `pronunciationProfile`.
It defaults to `"automatic"`; the legacy input alias `"automaticFrenchEnglish"` is still accepted. Automatic means
automatic French + English + Spanish + Portuguese + German routing. Unknown values fail
deserialization. The legacy `language` parameter remains ignored.
`"frenchMillefeuille"`, `"englishArpabet"`, `"spanishDiffSinger"` and
`"portugueseDiffSinger"` apply only when `exportTarget` is `"ustx"`.
`"automatic"` is target-neutral analysis. The same five-language
ownership is computed for USTX and SVP, while SVP retains its existing
lyric/phoneme serialization and receives no OpenUtau-only pronunciation
metadata.

Settings exposes the choice as **Pronunciation**. Automatic FR+EN+ES+PT+DE and
Default are available for both targets; the explicit French, English, Spanish
and Portuguese profiles are OpenUtau-only. Changing the choice reanalyzes all
loaded files through the same
guarded workflow as a target change. The
selection is installed when the reanalysis command returns its per-file verdicts,
including `ok=false` results and unsupported-pronunciation warnings. A rejected
command preserves the previous selection and diagnostics. Direct, batch and
bundle exports pass the same selection to `convert_midi_with_profile`.

The profile selects pronunciation policy. Automatic FR+EN+ES+PT+DE
routes languages locally. It reconstructs complete source-owned
words, combines the bundled four-language detector with local lexical evidence
and phrase context, and smooths ambiguous short words and vocalises without a
manual language-confirmation step. Classified French words use
`OpenUtau.Core.DiffSinger.DiffSingerFrenchMillfeuillePhonemizer`; classified
English words use `OpenUtau.Core.DiffSinger.DiffSingerEnglishPhonemizer` on
OpenUtau 0.1.569+ word heads. German words select
`OpenUtau.Core.DiffSinger.DiffSingerGermanPhonemizer` for native readings.
Spanish and Portuguese use pinned MFA lexical
pronunciation dictionaries and select `DiffSingerSpanishPhonemizer` or
`DiffSingerPortuguesePhonemizer`. Verse writes an ES/PT phonetic hint only when
the complete MFA reading maps exactly to the verified OpenUtau base DiffSinger
inventory and all bundled regional/variant readings converge. Unknown,
ambiguous or unmappable readings retain source spelling and emit a stable
diagnostic rather than an approximation. Split/hold continuations inherit the
word choice.
The explicit French profile selects
`OpenUtau.Core.DiffSinger.DiffSingerFrenchMillfeuillePhonemizer`; English selects
`OpenUtau.Core.DiffSinger.DiffSingerEnglishPhonemizer` (DIFFS EN, stressless CMU39
phones in the `en/` namespace); Spanish and Portuguese select the corresponding
DiffSinger consumer types while using Verse's bundled MFA readings as lexical
pronunciation evidence. Compatible singer assignment remains manual. Portuguese
is one language route for both Portugal and Brazil; Verse retains regional
readings separately and refuses to pick a dialect-specific reading when the
source provides no reliable selector.

Diagnostics include `FRENCH_PRONUNCIATION_APPLIED`, `FRENCH_LIAISON_APPLIED`,
`FRENCH_PRONUNCIATION_UNSUPPORTED`, `FRENCH_DUPLICATE_BLANK_RESOLVED`,
`FRENCH_DUPLICATE_LYRIC_CONFLICT`, `ENGLISH_PRONUNCIATION_APPLIED`,
`ENGLISH_PRONUNCIATION_UNSUPPORTED`, `ENGLISH_PRONUNCIATION_AMBIGUOUS`,
`ENGLISH_PRONUNCIATION_VOWEL_MISMATCH`, `ENGLISH_DUPLICATE_BLANK_RESOLVED`, and
`ENGLISH_DUPLICATE_LYRIC_CONFLICT`. Spanish/Portuguese pronunciation additionally
uses `DIFFSINGER_PRONUNCIATION_APPLIED`, `DIFFSINGER_PRONUNCIATION_UNKNOWN`,
`DIFFSINGER_PRONUNCIATION_UNMAPPABLE`, `DIFFSINGER_PRONUNCIATION_AMBIGUOUS`,
`DIFFSINGER_PRONUNCIATION_INCOMPLETE_WORD`, and
`DIFFSINGER_PRONUNCIATION_SYLLABLE_MISMATCH`. Automatic routing additionally emits
`AUTOMATIC_LANGUAGE_ROUTED` and, when context had to settle weak local evidence,
`AUTOMATIC_LANGUAGE_LOW_CONFIDENCE`.
They retain source note IDs; bundle manifests preserve the same codes,
messages and source IDs. Unsupported vocabulary is a warning, not an export
refusal. Manual hints remain unchanged. For a recognized complete English source
word on touching notes with one dictionary vowel per source syllable attack, its first
note carries the whole-word hint and later syllables use native `+`; real holds
use `+~`. Automatic can assign separate hints to the attacks of a complete
English word spanning a rest. Original lyric evidence remains attached to every projected note.
Unknown fragments, orphan syllabic metadata, mismatches and ambiguous base
homographs retain source text instead of inventing a reading or choosing a
numbered variant by vowel count.

## Commands

`pronunciation_lectura_status` takes no arguments and returns the checked
service contract and seven UTC days of local usage. The frontend calls it on
startup and explicit refresh. `pronunciation_usage_history` reads local totals
without a network request. `pronunciation_set_lectura_version` accepts
`auto` or a validated version. Unknown contracts stay unavailable.
`pronunciation_retry_analysis` checks the affected file's previous snapshot,
settings and correction revision before replacing its result. **Convert anyway**
approves the saved analysis for that file. `FRENCH_LIAISON_LOOKUP_FAILED` and
`ENGLISH_READING_LOOKUP_FAILED` offer retry. `FRENCH_LIAISON_PHRASE_LIMIT` and
`ENGLISH_READING_PHRASE_LIMIT` mark local size limits and permit approval of
the fallback. [Transfer and quota contract](formats-and-fidelity.md#lectura-reading-service)

Only `pronunciation_convert_files`, `pronunciation_export_svp` and
`pronunciation_export_bundle` expose conversion/project export over IPC. The
legacy `convert_files`, `export_svp` and `export_bundle` RPC names are not
registered. Private baseline helpers do not provide an alternative IPC path.
`pronunciation_release_snapshots` retires explicit analysis IDs when the UI
clears or reanalyses loaded sources. Identical complete previews reuse quota;
draft or failed analyses are never published as exportable plans. Batch results
retain each successful file and each per-file error, including stale snapshots.

### `pronunciation_convert_files`

```text
request:
  paths: string[]
  write: boolean
  outDir?: string
  language?: "english" | "french"     // vestigial; see above
  overrides?: Record<sourcePath, Record<trackIdString, boolean>>
  exportTarget?: "svp" | "ustx"
  pronunciationProfile?: "default" | "frenchMillefeuille" | "englishArpabet" | "spanishDiffSinger" | "portugueseDiffSinger" | "automatic"
  snapshotIds?: Record<sourcePath, string> // required for every path when write=true

response:
  FileResult[]
```

The current UI always passes `write=false`; direct output is handled by the
dedicated export commands. Analysis runs on a blocking worker and returns a
`pronunciationSnapshotId` per successful file. Batch writes require the matching
analysis ID for every path; they do not create a replacement analysis plan.

Analysis is target-dependent: the exactness gate runs the selected target's own
arithmetic, so `ok`, `msg`, and the diagnostics can differ between targets for
the same source. Changing the export target in the UI therefore re-analyses every
file rather than updating state locally.

### `pronunciation_export_svp`

```text
request:
  path: string
  target: string
  snapshotId: string // matching successful analysis
  language?: "english" | "french"     // vestigial; see above
  overrides?: Record<trackIdString, boolean>
  exportTarget?: "svp" | "ustx"
  pronunciationProfile?: "default" | "frenchMillefeuille" | "englishArpabet" | "spanishDiffSinger" | "portugueseDiffSinger" | "automatic"

response:
  string  // committed target path
```

The command name is historical: it writes whichever format `exportTarget` names.
`target` is the **output file path**, not a format — the two parameters are
independent and must not be confused.

The output path must be new and must not be the source, and its extension must
match `exportTarget` (`.svp` or `.ustx`). A mismatch returns `INVALID_OUTPUT`:
the save dialog's filter is advisory, and writing OpenUtau YAML into a `.svp`
would produce a file neither application opens.

The default filename is `<source stem>_LYRICS.<target extension>`. The `_LYRICS`
stem is unchanged from 0.4.9; only the extension follows the target.
`vocal_out_path` in Rust and `defaultVocalPath` in `src/lib/file-utils.ts` must
stay in agreement.

### `pronunciation_export_bundle`

```text
request:
  path: string
  target: string
  snapshotId: string // matching successful analysis
  language?: "english" | "french"     // vestigial; see above
  overrides?: Record<trackIdString, boolean>
  rendererPath?: string
  exportTarget?: "svp" | "ustx"
  pronunciationProfile?: "default" | "frenchMillefeuille" | "englishArpabet" | "spanishDiffSinger" | "portugueseDiffSinger" | "automatic"
  onProgress: Channel<BundleProgressEvent>

response:
  BundleResult
```

`exportTarget` selects the project format written into `project/`. Both variants
reference the same stems, by the same relative paths, with the same hashes. As
with `pronunciation_export_svp`, `target` is the destination path, not a format.

The manifest schema is unchanged at version 2, with every key's name intact.
`svpGroupId` holds the Synthesizer V group UUID for a `.svp` and must be the
empty string for a `.ustx`, which verification enforces so no invented identity
can slip in. `alignment.svpBlickOffset` stays `0` under its existing key.

The command uses Tauri's blocking worker pool for parsing, rendering, and
publication. It returns only after the bundle is committed and verified.

### `renderer_status`

```text
request:
  rendererPath?: string

response:
  RendererStatusDto
```

The probe runs on the blocking worker pool.

## `FileResult`

Important fields:

| Field | Meaning |
|---|---|
| `path`, `name` | Display/source identity for the current process |
| `ok` | Analysis/projection succeeded |
| `pronunciationSnapshotId` | Frozen analysis ID for registered direct/batch/bundle exports; null when unavailable |
| `error` | Structured error when `ok=false` |
| `msg` | Historical compatibility summary |
| `nParts` | Source topology Part count |
| `nVoices` | Source topology voice count |
| `nTracks` | Number of detailed projection/source report lanes |
| `placed` | Count of projected lyric occurrences |
| `parts` | Part-level UI summaries |
| `tracks` | Detailed source/projection lane reports |
| `audioStatus` | Initially `notRendered`; UI enriches after bundle export |
| `requiresVoiceAssignment` | At least one vocal track needs a Synthesizer V voice database or an OpenUtau singer |
| `bundleReady` | Whether a complete bundle can be written. Now **equals `ok`**: a bundle carries the selected target's own project, so a source that target refuses has no bundle either. Retained for protocol stability, not because the two can differ |
| `warnings` | Aggregated diagnostics |
| `out` | Last successful output path in the UI session |

### `PartInfo`

`PartInfo` aggregates all source lanes owned by one source Part:

- stable Part/source IDs;
- staff/voice counts;
- detailed track IDs;
- vocal-candidate lane IDs;
- source track IDs;
- source note/projected lyric counts;
- source role, lyric status, export representation;
- expected stem presence;
- diagnostics.

The Part toggle sends every `vocalCandidateTrackId` atomically.

### `TrackInfo`

`sourceRole`, `lyricStatus`, and `exportRepresentation` are authoritative.
The `role` string is retained only for compatibility.

Source roles:

```text
vocal | instrumental | percussion | mixed |
lyricsOnly | metadata | ambiguous
```

Export representations:

```text
vocalNotes | referenceMixMember |
vocalNotesAndReferenceMix | sourceOnly
```

## `BundleResult`

The response includes:

- bundle/project/source/manifest/full-score paths;
- all audio paths and stem count;
- renderer identity and capabilities;
- full-score duration, sample rate, and channel count;
- persisted warnings.

The bundle itself, not this response, is the durable authority.

## Structured errors

```ts
type CommandError = {
  code: string;
  message: string;
  remediation?: string | null;
};
```

Primary codes:

| Area | Codes |
|---|---|
| Source | `UNSUPPORTED_FILE`, `SOURCE_TOO_LARGE`, `SOURCE_READ_FAILED`, `SOURCE_PARSE_FAILED` |
| Projection | `CONVERSION_FAILED`, `SERIALIZE_FAILED` |
| Direct output | `INVALID_OUTPUT`, `WRITE_FAILED` |
| Renderer | `RENDERER_NOT_FOUND`, `RENDERER_UNSUPPORTED`, `RENDERER_TIMEOUT`, `RENDERER_FAILED` |
| Stem/ledger | `STEM_PLAN_INVALID`, `PRESERVATION_INCOMPLETE` |
| Bundle | `INVALID_DESTINATION`, `DESTINATION_EXISTS`, `BUNDLE_IO_FAILED`, `BUNDLE_SERIALIZE_FAILED`, `BUNDLE_INTEGRITY_FAILED`, `BUNDLE_COMMIT_FAILED`, `BUNDLE_TASK_FAILED` |

Frontend logic may branch on stable codes, never on English message text.

## Current authority model

The current commands accept user-selected path strings and re-read/reparse the
source during export. All registered project exports require the frozen
analysis snapshot and verify source content, requested options, correction
memory and the analysed projection. Missing, unknown or stale IDs are refused
with `PRONUNCIATION_SNAPSHOT_STALE`; no silent reanalysis or baseline export is
available through a legacy RPC name. The renderer accepts a selected executable
path, but
never arbitrary arguments.

Pronunciation snapshots, projection hashes, model-operation cancellation and
typed bundle progress Channels are implemented. General backend-issued
source/destination handles and recoverable durable jobs remain target
architecture and must not be treated as public API.

## Frontend workflow behavior

- `busyRef` plus `busy` permits only one UI operation at a time.
- Batch complete-project exports run sequentially.
- Changing the export target reanalyzes all files, because the exactness gate is
  target-dependent.
- A failed override reanalysis restores the previous frontend override map.
- Renderer path and theme are stored in localStorage; output folder remains
  session-only.
- Tauri dialogs supply source, destination, directory, and renderer choices.

## Change checklist

A command/DTO change requires:

1. Rust DTO/command update;
2. matching TypeScript type and invocation;
3. serialization or frontend helper regression;
4. updated structured error mapping;
5. architecture/contract documentation update;
6. all frontend and Rust gates.
