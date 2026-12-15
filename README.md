# Verse

Verse is a desktop application for macOS and Windows that converts karaoke,
MIDI and score files into singing-synthesis projects without inventing lyrics
or notes. It writes two project formats — Synthesizer V `.svp` and OpenUtau
`.ustx` — selected with the **Export target** control. Linux packages are built
for release qualification but are not yet an officially supported user platform.
A complete export keeps the original file, renders one real audio stem per
note-bearing source score Part, and retains a muted full-score reference mix.

![Verse converts scores and MIDI into multilingual vocal-synthesizer projects](docs/verse-overview.jpeg)

## Why this exists

Neither target application imports a score's words reliably.

**Synthesizer V Studio 1.x** does not reliably import lyrics from MIDI.
Depending on the import/conversion path, users can end up with `la la la`,
altered Western text, missing lyrics or instrumental notes represented as
silent vocal tracks.

**OpenUtau** can already open MIDI and MusicXML itself, and doing so is worse
than it looks. `UNote.lyric` is declared `public string lyric =
NotePresets.Default.DefaultLyric;` (`Ustx/UNote.cs`), and that default is `"a"`
(`Util/NotePresets.cs:61`), so every note an importer leaves untouched keeps
`a`:

- its MusicXML importer sets a lyric only for a real `<lyric>` or for a slur
  continuation, with no `else` branch (`Format/MusicXML.cs:141-161`). Opening
  one real `.musicxml` in OpenUtau 0.1.568 put the lyric `a` on **319 of 319
  notes**, and imported instrument parts as singing tracks.
- its MIDI reader substitutes the same default for any note it cannot match
  (`Format/MidiWriter.cs:205-208`), and it builds its lyric dictionary from
  `LyricEvent` only (`:190-192`). It never reads the MIDI `TextEvent` where a
  Soft Karaoke `.kar` actually stores its words, and a `.kar` loads as plain
  MIDI (`Format/Formats.cs:16`), so **every note in a `.kar` becomes `a`**.
- `int durTick = (int)note.Duration * uproject.resolution / divisions;`
  (`Format/MusicXML.cs:128`) is truncating integer division with no exactness
  check, so a duration that does not divide evenly is silently shortened. It
  also reads `<divisions>` from the first measure only (`:96`), and pairs ties
  by pitch alone (`:100`, `:168-186`).

Verse uses only evidence present in the source:

- a genuine source lyric such as `la` remains `la`;
- a note the source never texted is not written into the vocal project — OpenUtau
  marks an empty lyric `error` and cannot sing one — and it stays byte-exact in
  the bundle's source and audible in its rendered stem;
- generic MIDI Text is metadata, not a lyric;
- a normal MIDI file without lyrics succeeds with zero generated words;
- no fallback pitch, lyric, track, instrument or audio is fabricated; the audio
  tracks a `.versebundle` adds reference WAVs MuseScore rendered from the source
  itself;
- timing is exact or refused, never truncated to fit.

## Supported input formats

| Format | Extensions | Notes |
| --- | --- | --- |
| MuseScore | `.mscz`, `.mscx` | Native MuseScore score parsing |
| MusicXML | `.mxl`, `.xml`, `.musicxml` | Parts, voices, lyric lanes and unpitched percussion are inventoried |
| Karaoke MIDI | `.kar` | Qualified Soft Karaoke text and MIDI lyric events |
| Standard MIDI | `.mid`, `.midi` | Lyric-free MIDI is valid |

### Bring a score if you have one

All four are supported and all four are converted with the same care. They do
not carry the same evidence, and because Verse never guesses what a source does
not state, the same song converts more completely from a score.

A notated score states, and a MIDI file cannot:

- **which note owns a syllable.** A score attaches the word to the note. A
  `.kar` states words and notes separately, so ownership is resolved
  conservatively and an ambiguous word stays source-only rather than being
  guessed onto a note.
- **which syllables spell one word.** `mê-me`, `mi-nu-te`, `j'i-rai`: a score
  binds them with `<syllabic>`, and files a MIDI exporter writes bind them with a
  hyphen inside the lyric. Verse reads both and writes the word whole on the
  first note of its run, with the syllable-split marker on the notes that follow
  — the shape a phonemizer can look up in a pronunciation dictionary. A lane
  whose words already sit one per note is written unchanged, and the two
  notations mix freely inside one phrase.
- **which verse a word belongs to.** Scores stack verses under one line and
  number them, so a repeat can sing verse 2 on the second pass. MIDI has one
  stream of text.
- **where a word is held.** A melisma is a source claim: a MusicXML `<extend>`,
  a MuseScore extension length, or a note the score writes *inside* one word with
  no word of its own. Standard MIDI states no continuation, so a wordless note
  after a syllable is read as untexted, not as a hold.
- **what the part is.** `<instrumentId>` and `<instrument-sound>` decide whether
  a word under a chord is a choir harmony or a piano reduction — opposite
  readings. MIDI offers only the GM program.
- **where the bars are.** A verse's silence is read per measure, which is how a
  refrain notated once survives a repeat. MIDI has no measures, so that reading
  falls back to the conservative one.

MuseScore exports `.mxl` for every other program, so authoring there and
exporting a score costs nothing and keeps all of the above.

## Export targets

One **Export target** selector chooses the project format the vocals-only export
writes. Both targets read the same target-neutral projection, so neither can
change what the other writes.

| Target | Output | Time grid | Held syllable | Syllable split |
| --- | --- | --- | --- | --- |
| Synthesizer V | `.svp`, project version 113 | 705,600,000 blicks per quarter note | `-` | `+` |
| OpenUtau | `.ustx`, `ustx_version` 0.6 | 480 integer ticks per quarter note | `+~` | `+` |

The two marker vocabularies do not agree, so they are never swapped: in
OpenUtau, `+` alone is the syllable split and `+~` is the hold
(`Format/MusicXML.cs:147-149` and `:157-160`; `Format/MidiWriter.cs:209-211`
turns an imported MIDI `-` into `+~`). Verse carries the source's lyric state,
not a rendered marker, and each target spells it in its own words.

Because `705,600,000 / 480 = 1,470,000` exactly, every position OpenUtau can
state is also a Synthesizer V position — but not the reverse. `480 = 2^5 × 3 ×
5` has no factor 7, so a septuplet exports to `.svp` and is **refused** for
`.ustx`. Changing the export target therefore re-analyses every file, because
the convertibility verdict depends on the target.

Each target refuses what it cannot state exactly, and says which note:

- **Both** refuse a position or duration that does not divide exactly into
  their grid, a time-signature change inside a measure, and a timing graph that
  cannot be proven.
- **OpenUtau** additionally refuses a note under its 10-tick floor
  (`UNote.Validate` does `duration = Math.Max(10, duration)` and would silently
  lengthen it), two overlapping notes in one monophonic voice part, and a held
  syllable or syllable split on a note that does not begin exactly where its
  predecessor ends — `UVoicePart.Validate` wires a continuation only when
  `Prev.End == position`, so across a gap OpenUtau would sing the marker itself
  as a word.

Refusing is the point. OpenUtau's own MusicXML importer truncates the same
timing at `Format/MusicXML.cs:128`, so a refusal is strictly more faithful than
the software's native behaviour.

Verse preserves the original lyric text as source evidence. For an OpenUtau
export, **Automatic FR + EN + ES + PT + DE** chooses a phonemizer for each supported
word using local dictionaries and passage context. During analysis, Verse can
send short, single-language phrases to Lectura's public v1 `lire` service for
French and English pronunciation, including French liaisons. Verse prefers
readings that match the source words, the singer's phoneme alphabet and the
written syllable attacks. Lectura's retention of lyrics is unknown.

A lyric-free status check runs at startup and on refresh. If a lookup fails, Verse reports
the cause and applies local rules to the affected phrases. Choose **Retry
analysis** for a service error or **Convert anyway** to approve the saved
result for that file. A rate limit (HTTP 429) pauses new requests across
analyses before one bounded retry. The analysis budget is twenty minutes for
the batch, with files and requests processed in order.
Long scores can therefore include both Lectura and local readings. Batch export skips
files awaiting approval. Exports reuse the saved analysis without another lookup.
Settings shows validated versions, published per-IP limits and seven UTC days
of local usage. The current adapter supports v1. A new contract requires a
compatible Verse update. Other clients on the same IP can also consume quota.
See the [Lectura API contract](docs/formats-and-fidelity.md#lectura-reading-service).

## Complete preservation bundle

The primary export is a new `.versebundle` directory:

```text
Song.versebundle/
├── manifest.json
├── preservation.json
├── source/
│   └── Song.mscz
├── project/
│   └── Song.svp        # or Song.ustx, per the export target
└── audio/
    ├── full-score.wav
    └── stems/
        ├── part-0001-…-voice.wav
        └── part-0002-…-piano.wav
```

- `source/` contains a byte-identical copy of the input.
- `preservation.json` records the disposition of inventoried source items.
- `manifest.json` contains hashes, sizes, renderer identity, source ownership,
  exact Part coverage and audio metadata.
- `project/` holds the project in the format the Export target names. It contains
  only evidence-backed vocal-note projections plus the real, audio-backed
  instrumental material: SVP instrumental tracks in a `.svp`, OpenUtau
  `wave_parts` in a `.ustx`.
- `audio/stems/*.wav` contains one source-owned stem per note-bearing MuseScore
  Part. Technical chord lanes stay grouped inside their Part.
- `audio/full-score.wav` is rendered from the original file by MuseScore
  Studio and retained as a muted reference track.

Both project variants reference the same stems, by the same relative paths, with
the same hashes. Because the bundle now carries the chosen target's own project,
its availability follows that target: a source the selected target refuses no
longer offers a bundle either, since offering one would only move the refusal to
export time. Such a source is still bundleable — by selecting Synthesizer V.

Nobody has yet opened a `.ustx` bundle in OpenUtau. The audio references are
written and verified against the manifest and the WAVs; confirming by ear that
the instruments play in the application is still outstanding.

The bundle is staged and committed transactionally. Verse never silently
falls back to a mixed-only or audio-less bundle and never overwrites an
existing bundle. Publication fails and rolls back if a required Part stem,
hash, WAV header or project audio reference is missing or inconsistent.

“Source-faithful” means that the original bytes and a disposition ledger are
preserved. It does not mean every notation or MIDI concept has a lossless
equivalent in either project format.

## Audio renderer and important limits

Complete bundle export requires **one** user-installed **MuseScore Studio
3.6.2+ or 4.x** executable whose `--score-parts` capability passes Verse's
probe. You do not need to install both major versions. Install the
[current MuseScore Studio 4 release](https://musescore.org/en/download) or the
[official MuseScore 3.6.2 release](https://github.com/musescore/MuseScore/releases/tag/v3.6.2),
then configure its executable in Settings or let Verse try to detect it.
MuseScore is not bundled with Verse. Analysis and the secondary vocals-only
export do not need MuseScore; complete bundles do. A native MuseScore 4
score requires a MuseScore 4 renderer. MuseScore 4 can render older MuseScore
sources; MuseScore 3 cannot render a native MuseScore 4 source. Unknown major
versions are rejected until their CLI contract is qualified.

Common executable locations are:

- macOS 4: `/Applications/MuseScore 4.app/Contents/MacOS/mscore` or
  `/Applications/MuseScore Studio 4.app/Contents/MacOS/mscore`;
- macOS 3: `/Applications/MuseScore 3.app/Contents/MacOS/mscore`;
- Windows 4: `C:\Program Files\MuseScore 4\bin\MuseScore4.exe` or the
  equivalent `MuseScore Studio 4` installation folder;
- Linux: `mscore4`, `musescore4`, `mscore3`, `musescore3`, `mscore` or
  `musescore` on `PATH`.

MuseScore renders every note-bearing source Part separately and also renders
the original full score. Accompaniment Part stems start active; Parts that own an
editable vocal projection start muted to avoid doubling the singer; the
full-score reference always starts muted. That applies to both project formats —
OpenUtau has no per-part mute, so the state sits on the wave part's own track,
which is where Synthesizer V keeps it too. These are score-Part stems, not AI
vocal-removal stems. Renderer absence, timeout, invalid output, incomplete Part
coverage or write failure blocks the bundle and leaves no fake or partial result.

The secondary **Vocals only** action writes editable vocal notes in the selected
export target's format — `.svp` or `.ustx`. It does not contain piano or
instrumental audio; use the complete bundle when those parts must be audible.

## Lyrics, tracks and voices

- MusicXML and MuseScore preserve a stable
  Part → staff → voice → projection-lane topology. Chord-member lanes are not
  reported as fake source tracks.
- Soft Karaoke text is accepted only after its karaoke profile is qualified
  and the complete lyric stream has one unique, injective, monotonic melody
  mapping. Ambiguous or partial mappings remain source-only.
- Generic MIDI Text is preserved as metadata.
- Continuation and syllable-split markers are emitted only from source
  evidence: a stated lyric extension, or the syllables a source binds into one
  word. A word whose syllables a rest separates is left as written and
  reported, because no target can state a marker across silence.
- Unpitched percussion and data no target can represent remain in the source,
  ledger and Part/full-score audio.
- UTF-8, UTF-16, ISO-8859-1 and Windows-1252 score XML are decoded from their
  declared encoding; unsupported declarations fail explicitly.
- A manual “Vocal SVP”/“Vocal USTX” override changes only the requested export
  representation. It does not change the reported source role and does not
  invent or copy words from another track.

Verse stops instead of guessing when the selected target cannot express a source
timing graph exactly. Current explicit failures include time-signature changes
inside a measure and advanced score navigation with nested repeats, multiple
jumps, or ambiguous segno/coda targets. Native MuseScore tie/spanner graphs
remain preserved in the original score and Part/reference audio; MusicXML
start/stop tie chains are merged in the editable vocal projection.

Verse does not embed or select a commercial Synthesizer V voice database or an
OpenUtau singer. After opening the project, assign a voice to every vocal
track; without that assignment neither application can sing the notes. The
instrumental WAV in a bundle does not need one.

## Usage

1. Install Verse from the
   [Releases page](https://github.com/JoPadOfficiel/verse-convert-synth-v/releases)
   (`.dmg` on macOS, `.exe` or `.msi` on Windows).
   Linux ARM64/x86_64 packages are build-qualified but currently experimental.
2. Install either MuseScore Studio 3.6.2+ or MuseScore Studio 4 if you want
   complete bundles.
3. Choose the **Export target**: Synthesizer V or OpenUtau. Changing it
   re-analyses every loaded file, because the two targets accept different
   timings.
4. **Pronunciation** defaults to **Automatic French + English + Spanish +
   Portuguese + German**. Detection runs offline. Verse reconstructs complete
   source-owned words, combines its bundled four-language detector with local
   lexical evidence and passage context, and handles both monolingual songs and
   language changes inside one vocal lane. French uses Millefeuille, English
   uses ARPAbet, and Spanish/Portuguese use bundled, pinned Montreal Forced
   Aligner pronunciation dictionaries for Spain/Latin America and
   Brazil/Portugal. German routing uses local language cues and delegates the
   reading to OpenUtau's German DiffSinger phonemizer. Short shared words can
   remain ambiguous. Verse emits a Spanish or Portuguese hint only when every applicable MFA
   reading maps exactly to the verified OpenUtau base phone inventory and
   converges on one result; otherwise it preserves the source spelling and
   reports the unresolved pronunciation. No per-song language confirmation or
   separate model install is required. Manual French, English, Spanish and
   Portuguese profiles remain available for OpenUtau when a language should be
   forced explicitly.
5. Drop one or more supported files into Verse.
6. Expand a file to inspect source Parts, staff/voice counts, source roles,
   lyric status, stem state and warnings.
7. Optionally change a Part’s eligible projection lanes with “Vocal SVP” /
   “Vocal USTX”.
8. Click **Vocals only** for a bare project in the selected format, or
   **Complete project** (or **Export all complete projects**) for the bundle.
9. Open the project — from inside a bundle it is under `project/` — and assign a
   Synthesizer V voice database or an OpenUtau singer to the vocal tracks.

Automatic FR+EN+ES+PT+DE preserves source words, identities, repeats and verse
selection. With OpenUtau 0.1.569 or newer, Verse keeps each mixed-language
vocal lane intact and writes
the selected phonemizer on complete word heads; continuations inherit their
word's choice. The bundled Spanish and Portuguese community TSVs are routing
evidence only; separate MFA-derived TSVs retain external pronunciation readings
and dialect provenance. Assign a compatible multilingual singer after opening
the file. Verse does not silently collapse Spain/Latin-America or
Brazil/Portugal differences: ambiguous or unrepresentable readings keep the
source word and a diagnostic instead of an approximate phonetic hint.
Synthesizer V receives the same automatic language ownership diagnostics but
keeps Verse's existing SVP lyric/phoneme conventions and receives no OpenUtau
phonemizer metadata.

### Opening an unsigned build

Released binaries are not code-signed with paid Apple/Microsoft developer
certificates, so the operating system may ask for one-time confirmation.

**Windows:** on the SmartScreen dialog, select **More info > Run anyway**.

**macOS:** if Gatekeeper reports that Verse is damaged, remove the download
quarantine flag:

```sh
sudo xattr -rd com.apple.quarantine "/Applications/Verse.app"
```

Adjust the path if Verse is installed elsewhere.

## Documentation

Start with the [documentation index](docs/index.md). The maintained project
documentation includes:

- [project overview](docs/project-overview.md) and
  [source tree](docs/source-tree-analysis.md);
- [current architecture](docs/architecture.md) and
  [component inventory](docs/component-inventory.md);
- [format and fidelity rules](docs/formats-and-fidelity.md),
  [bundle schema](docs/bundle-format.md), and
  [Tauri command contracts](docs/tauri-command-contracts.md);
- [MuseScore renderer setup](docs/musescore-renderer.md),
  [development](docs/development-guide.md), and [testing](docs/testing.md);
- [security and limits](docs/security-and-limits.md),
  [troubleshooting](docs/troubleshooting.md), and
  [deployment](docs/deployment-guide.md);
- [contribution rules](docs/contribution-guide.md) and
  [corpus testing/licensing](docs/test-corpora.md).

## Development

Prerequisites:

- Rust stable (CI uses Rust 1.93.0);
- Node.js 20.19+ or 22.12+ (CI uses Node.js 22);
- Chrome or Chromium for the rendered pronunciation regression in `npm test`;
- .NET SDK 10 for the pinned OpenUtau compatibility gate;
- either MuseScore Studio 3.6.2+ or 4.x for real audio-rendering gates.

```sh
npm ci
npm run version:check
npm test
npm run test:openutau:compat
npm run build
npm run tauri dev

cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --locked -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --locked
```

Optional local gates for the two reported real-world regressions use:

```sh
VERSE_MSCZ_GATE="/path/to/score.mscz" \
VERSE_MULTI_TEMPO_MSCZ_GATE="/path/to/multi-tempo-score.mscz" \
VERSE_MXL_GATE="/path/to/score.mxl" \
cargo test \
  --manifest-path src-tauri/Cargo.toml \
  --locked \
  --test source_fidelity
```

The private multi-format regression matrix is opt-in and never committed:

```sh
VERSE_CORPUS_DIR="/path/to/private-corpus" \
cargo test \
  --manifest-path src-tauri/Cargo.toml \
  --locked \
  --test corpus \
  -- \
  --ignored
```

The pinned CC0 OpenScore Lieder runner parses the full vocal-score corpus and
can render a deterministic bounded sample:

```sh
VERSE_MUSESCORE_GATE="/path/to/mscore" \
scripts/run-openscore-corpus.sh --full-parse --render-sample
```

It writes a machine-readable report under `src-tauri/target/corpus-reports/`.
At the pinned commit the corpus contains 1,352 canonical `.mscx` files. The
current gate projects 1,277 exactly, records 75 narrowly classified
source-evidence limitations, and has zero unexpected or render errors.
See [Testing](docs/testing.md) and
[Corpus testing and licensing](docs/test-corpora.md) for the source audit,
rights policy and additional datasets that were evaluated.

### Releases

Release Please maintains synchronized versions and `CHANGELOG.md`, creates a
draft release, and creates its `vMAJOR.MINOR.PATCH` tag before the reusable
six-platform build starts. The build verifies that exact tag/commit pair,
assembles stable asset names and checksums, replaces draft assets
idempotently, and only then publishes.

Repository administrators must enforce immutable/protected `v*` tags in
GitHub. The workflow revalidates the tag immediately before and after
publication, but a repository rule is the atomic protection against an
external force-push during that final API operation.

See the [deployment guide](docs/deployment-guide.md) for the complete CI,
artifact, checksum, platform-support, and unsigned-package contract.

### Architecture

- `src-tauri/src/engine/` parses MIDI, MusicXML and MuseScore into a
  provenance-rich source model and projects evidence-backed vocal material.
- `src-tauri/src/engine/projection.rs` is the target-neutral projection, kept in
  source-exact IR ticks so no target's grid reaches back into the engine.
- `src-tauri/src/engine/target/svp.rs` and `target/ustx.rs` are the two
  serializers; `target/mod.rs` owns the `ExportTarget` selector, the one write
  boundary and the analysis gate both targets answer.
- `src-tauri/src/stems.rs` maps each audible source Part (with notes, or with
  playable chord symbols only) to one stable audio stem and its default mute
  policy.
- `src-tauri/src/renderer.rs` probes MuseScore 3/4 capabilities, converts
  MusicXML and MIDI to `.mscz` and bounds every render.
- `src-tauri/src/score_stems.rs` silences every other Part of the whole source
  score, or of MuseScore's MIDI import, to isolate one stem.
- `src-tauri/src/bundle.rs` creates the transactional preservation bundle,
  validates exact Part coverage, WAVs, hashes and project audio references.
- `src-tauri/src/lib.rs` exposes validated Tauri commands and structured
  errors.
- `src/` is the React interface for analysis, target selection, renderer
  settings, overrides and bundle/vocals-only export.

The SVP serializer targets project format version 113 and expresses time in
blicks; one quarter note is 705,600,000 blicks. The USTX serializer targets
`ustx_version` 0.6 and 480 integer ticks per quarter note — `resolution` is
`[YamlIgnore] => 480` in `Ustx/UProject.cs:42`, so that grid is a property of
the format and cannot be rescaled.

The tracked [architecture document](docs/architecture.md) describes the
implementation that exists today. The BMAD architecture artifacts under
`_bmad-output/` also contain explicitly labelled convergence targets; do not
mistake those future application/domain seams for already shipped modules.

## License

Verse source code is distributed under the [MIT license](LICENSE). Bundled
pronunciation dictionaries carry their own [attribution and license
notices](public/licenses). Access to the Lectura service and rights to
redistribute its code, datasets and model weights are separate. See
[Lectura resources and licenses](docs/formats-and-fidelity.md#lectura-resources-and-licenses).
