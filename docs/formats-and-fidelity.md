# Formats and Fidelity

## Fidelity contract

Verse projects only source-backed musical evidence. It never invents lyrics,
notes, pitches, voices, tracks, instruments, or audio.

- A genuine source lyric such as `la` is retained.
- Without an explicit vocal override, a note without a lyric is not written
  into the vocal project; it stays in the preserved source and its rendered stem.
- A continuation is emitted only when the source contains continuation or
  extension evidence.
- Percussion is never serialized as vocal-shaped notes in either target,
  including when it has lyrics or a vocal override. Pitched accompaniment
  remains in source/audio unless explicitly selected for vocal export.
- Ambiguous ownership remains source-only or causes an explicit failure.
- The byte-identical source remains the final authority inside a complete
  bundle.

Neither `.svp` nor `.ustx` is a lossless notation container. “Source-faithful”
means exact source preservation, evidence-backed projection, an auditable
disposition ledger, and fail-closed handling of unrepresentable semantics.

### Source instrument ownership

The same ownership gate covers `.mid`, `.midi`, `.kar`, `.xml`, `.musicxml`,
`.mxl`, `.mscx`, and `.mscz`, through analysis, batch export, direct export,
and both SVP/USTX writers. Classification follows the instruments actually
owning each note. An unused drum declaration does not suppress a proven pitched
voice, guitar or bass. Multiple references, unknown owners and contradictory
declarations never select the first available instrument as a substitute.

Explicit unpitched notation, percussion staff/clef evidence and MIDI percussion
channel 10 remain non-vocal. The shared IR retains source instrument references
alongside the resolved per-note role. `SOURCE_PERCUSSION_NOT_VOCAL` explains an
exclusion; `SOURCE_INSTRUMENT_OWNERSHIP_UNRESOLVED` identifies uncertain ownership
or a refused declaration. Both target validators and writers also reject
projected notes carrying non-vocal source evidence with
`SOURCE_INSTRUMENT_NOT_VOCAL`.

Present malformed channel, program, bank, port or drum mappings are not treated
as absent metadata. MusicXML one-based values and native MuseScore zero-based
values are retained separately from normalized values. Native `midiChannel`,
`midiPort`, attribute/text program forms and unassigned `-1` values are handled
explicitly. The initial channel of one native Instrument is channel index zero;
unused channel variants do not take ownership of its notes.

## Which source carries the most

Every supported format is parsed with the same care and none is second class.
They do not state the same things, though, and Verse never guesses what a source
leaves unsaid — so the completeness of a conversion is decided by the source,
not by the converter.

| Evidence | MuseScore / MusicXML | `.kar` | `.mid` / `.midi` |
| --- | --- | --- | --- |
| Which note owns a syllable | stated on the note | resolved conservatively | none |
| Verse lanes and numbering | stated | one text stream | none |
| Held syllable (melisma) | `<extend>`, extension length, or a note bracketed inside one word | only when karaoke evidence qualifies | none |
| Part identity for the chord reading | `<instrumentId>` / `<instrument-sound>` | GM program | GM program |
| Measures, for the per-measure verse reading | stated | none | none |
| Repeats, voltas, D.S./Coda | stated and unrolled | none | none |
| Exact rational durations | stated | PPQ ticks | PPQ ticks |

None of this makes a MIDI conversion wrong. It makes it smaller: the same song
yields fewer bound syllables, no melisma, and the conservative verse reading.
Where a score is available, it is the better source, and MuseScore exports
`.mxl` for every other program.

## Export targets

Verse writes two project formats. The **Export target** selector chooses one;
`ExportTarget` serializes as the stable lowercase values `"svp"` and `"ustx"`,
and Synthesizer V is the default.

| | Synthesizer V | OpenUtau |
|---|---|---|
| Output | `.svp`, project version 113 | `.ustx`, `ustx_version` 0.6 |
| Time unit | blicks | integer ticks |
| One quarter note | 705,600,000 blicks | 480 ticks |
| Held syllable | `-` | `+~` |
| Syllable split | `+` | `+` |
| Inside a `.versebundle` | yes | yes |
| Bundle audio reference | instrumental track, `blickOffset = 0` | `wave_parts` entry, all offsets `0` |

Both targets read the same `engine/projection.rs` output, which stays in
source-exact IR ticks and carries the source's `LyricState` rather than a
rendered marker. A target owns its own grid, marker vocabulary, cosmetics and
schema version, and cannot reach back into the conversion engine or change what
the other target writes.

### Automatic French + English + Spanish + Portuguese + German

Automatic pronunciation is the default for fresh or invalid preference state.
It handles monolingual songs as well as language changes inside one performed
lyric lane. The router runs locally and offline. The application bundles Lingua
1.8 with English, French, Spanish and Portuguese models; there is no runtime
model download, external binary or network classification service. Verse
reconstructs complete source-attested words first, combines Lingua confidence
with local lexical evidence and neighboring words, then decodes one
deterministic language sequence across the passage. Shared words are checked
against both membership and pronunciation dictionaries so inflected ES/PT forms
are not mistaken for exclusive French anchors. Established phrase context
constrains ambiguous switches, including text without punctuation. Neutral
technical chord-member tracks can inherit context only from their original
Part/staff/voice, playback occurrence/segment and lyric row. Only complete word
heads provide donor evidence; every syllable and proven continuation retains
its owning word's decision. Manual hints and conflicting source text bound the
context search.
For a low-confidence word isolated by a rest or source-domain boundary, the
router also consults confident complete words on both sides within eight source
words of the same part/staff, playback occurrence/segment and lyric row. A
source-voice bookkeeping restart may still share that row context. Agreement
stabilizes a monolingual row; disagreement leaves the local decision intact so
genuine language switches remain possible. A low-confidence word with independent
lexical/model evidence for its current language is also left intact, including
proper names and real single-word switches.
At the edge of a row, two agreeing words with exclusive lexical membership can
provide one-sided context within the same eight-complete-word bound. Neutral
vocalises do not consume this fallback's radius or supply proper-name phrase
evidence. Independent word evidence, manual hints, conflicting text and source
ownership barriers still protect real language switches. Incomplete fragments
retain their original markers and diagnostics even when their language is settled.
This routing does not copy lyrics or notes between tracks.

Lingua is a statistical language detector, not a generative LLM. Its scores are
context evidence, not calibrated guarantees of correct pronunciation. A comparison
with the previously investigated compact fastText model is recorded in
[Automatic language models](automatic-language-models.md).

French and English lexical resources also contain pinned pronunciation data for
Verse's existing explicit pronunciation passes. The generated Spanish and
Portuguese community TSVs record only normalized lexical membership
(`word<TAB>es` and `word<TAB>br|pt|br+pt`) for routing evidence. Separate
`spanish-pronunciation.tsv` and `portuguese-pronunciation.tsv` retain the pinned
Montreal Forced Aligner dictionary readings with Spain/Latin-America and
Brazil/Portugal provenance. They are external phonetic evidence, not
Verse-authored pronunciations. Portuguese remains one language owner; regional
readings stay distinct and are never collapsed heuristically.

Genuinely incomplete syllables are not scored as independent words. A malformed
syllabic marker on an otherwise complete standalone function word can still be
recovered from that explicit token; otherwise split-word chains, touching
continuations and proven holds inherit one language owner. Manual phonetic hints
stay source-owned. A low-confidence decision still completes automatically and
emits `AUTOMATIC_LANGUAGE_LOW_CONFIDENCE` for audit; there is no language-review
dialog in the export path.

After routing, French domains run the existing Millefeuille pronunciation pass
and English domains run the existing ARPAbet pass. Spanish and Portuguese
domains query the pinned MFA pronunciation dictionaries, then lower a reading
only through reviewed one-to-one mappings into OpenUtau's documented base
Spanish/Portuguese DiffSinger phone inventories. A complete hint is emitted only
when every applicable source reading is representable and converges on the same
target sequence. Unknown words, regional disagreements, multiple target
readings, and richer IPA distinctions that the target inventory cannot express
preserve the source word and raise a stable warning. French contextual readings
and liaison are filtered to the already-selected French domain, so they cannot
cross an automatic language boundary. Geometry, source identity, expression and
stem ownership remain independent of language assignment.

OpenUtau 0.1.569 and newer persist a per-note `phonemizer` override. Verse uses
that field on complete word heads while retaining one musical lane; split and
continuation notes inherit their owner's override. The track-level phonemizer is
kept as a deterministic first-language fallback for older consumers, but older
OpenUtau versions cannot reproduce mixed per-word switching correctly. Use
OpenUtau 0.1.569 or newer for Automatic FR+EN+ES+PT+DE. On current OpenUtau every
classified word receives the corresponding French Millefeuille, English,
Spanish, Portuguese or German DiffSinger route. A
compatible multilingual singer still has to be assigned in OpenUtau.

[Written contractions in Spanish, Portuguese and German](multilingual-contractions.md)
documents the qualified native hints, German bank-dependent fallback and
the optional acoustic check. These indexes run after language ownership.
The [local edition extension](local-contractions.md) records the current
counts, bank qualification and source licenses.

German uses local lexical and phrase cues. Verse delegates its pronunciations
to the native [German DiffSinger phonemizer](https://github.com/openutau/OpenUtau/blob/0.1.576/OpenUtau.Core/DiffSinger/Phonemizers/DiffSingerGermanPhonemizer.cs).
The German route covers a narrower vocabulary than the four statistical models.

Synthesizer V shares the same five-language automatic ownership decision for
analysis and diagnostics but retains the existing SVP lyric/phoneme
serialization. Verse does not inject OpenUtau `phonemizer`, `fr/…`, `en/…` or
other OpenUtau aliases into SVP, and it does not claim that a Synthesizer V
singer will switch languages acoustically without the corresponding native
singer/database configuration.

### French DiffSinger Millefeuille

Written contractions use an exact local table with per-attack hints. See
[Written French contractions and English readings](written-contractions.md) for
coverage, source licenses, fallback and Lectura boundaries.

An incompatible individual Lectura word reading retains the local reading and
emits `FRENCH_READING_WORD_FALLBACK` or `ENGLISH_READING_WORD_FALLBACK`.
It does not require export approval or another lookup. A service failure still
uses the corresponding lookup-failure code and requires an explicit choice.
Source-attested malformed word boundaries may be recovered locally when the
written evidence and dictionary support them; recovery alone does not permit
transferring those fragments to Lectura. French sung variants require a
dictionary-attested reading and a matching written attack layout. For example,
the three written attacks of `prin/ces/se` can select an attested nasal
reading with a final schwa. A two-vowel spoken reading cannot replace it.
For a separate final `me`, `ne`, `le`, `se`, `te` or `re` attack, the
consonant must match the end of the base reading and the dictionary must
attest the exact extension with `fr/ee`. A held note adds no vowel.

Choose **Settings → Pronunciation → French DiffSinger Millefeuille**
for French lyrics intended for a compatible DiffSinger bank. Every vocal lane,
including Bass and additional voices, selects
`OpenUtau.Core.DiffSinger.DiffSingerFrenchMillfeuillePhonemizer` (the spelling
matches OpenUtau's type). Singer assignment stays with the user. Default and
Synthesizer V output retain their previous behavior; the legacy `language`
argument does not activate this profile.

The profile prepares bundled dictionary readings before word joining. Supported lexical layouts such
as `chan`/`ger`, `mê`/`me`, `pres`/`se`, `tem`/`pê`/`tes`, and
`rê`/`ê`/`ves` receive one explicit `fr/` hint per sung syllable. Repeated vowels
remain attacks. Sung final schwas are selected only by a validated layout;
true extensions remain `+~`. Empty notes bracketed by bilateral syllabic
metadata retain their melisma. Missing metadata is accepted only for the exact
curated layouts. The audited `rê`/`ê`/`ves` and `mur`/`mu`/`u`/`ure(s)`
layouts also tolerate incomplete repeated `begin` metadata, without joining
notes. An isolated `end` never invents `mesrê` or `levent`.
An explicit `end` or phrase-ending punctuation before the last attack blocks
a layout, including punctuation followed by a closing quote. Whole-word
dictionary readings are also withheld from bilaterally connected fragments
of an unrecognized word. A recognized `des(begin)`/`tin(end)` uses the
complete `destin` reading; `des` is never interpreted as a separate determiner.

The bounded layouts include `m'ar`/`rê`/`te`, `m'ar`/`rête`,
`mu`/`u`/`ur(s)` and `ju`/`ure`. Repeated `u` attacks keep their vowel;
`ure(s)` does not acquire a final schwa without a separate stated syllable.
The source variant `rêves`/`ê`/`ves` places its `v` on the final attack,
despite the whole-word spelling on the first note.
An isolated `rê` receives only `fr/r fr/ae`, without inventing a missing
`v` or final schwa.

Known word readings remove verified silent endings without a general
consonant-deletion rule. Reviewed plurals such as `jardins` and `pieds` use
the singular pronunciation. Lookup also checks the dictionary's `oe` spelling
for `œ`. For missing regular `-es` and `-ons` readings, Verse checks the
present stem against an infinitive or a matching `-ez` form. Future readings
can use a matching `-ront` form corroborated by the infinitive or singular
future. For regular `-erons` forms, the infinitive and the corresponding
`-era` form can also supply the stem.
These derived readings apply after language selection. An explicitly linked
final syllable can carry a schwa in `chan/tes` or `en/co/re` when a dictionary
variant matches the base phones plus that vowel. Lexical consonants in
`ours`, `danses` and `roses` remain audible.

Lookup normalizes case, whitespace and edge
punctuation and canonical Unicode while preserving accents and internal elisions. Closing
apostrophes in `rêves',` or `rêves’,` are punctuation; the internal
apostrophe in `d'un` is retained. `un` receives `[fr/in]`; `d'un` includes
`[fr/d fr/in]`. The raw word `in` is never substituted.
Supported touching pairs include `tout au/à`, `est un`, selected plural
determiners (including `ces`) before `ami(s)`, `amours`, `enfant(s)`, `homme(s)`
or `yeux`, and `un/mon/ton/son` before `ami` or `enfant`. Local rules also
provide /t/ in `petit enfant` and `petit ami`, and /z/ in their plurals.
French and Automatic use a sung reading for supported plural pronouns before
verbs and selected first-person plural verb boundaries. In `nous irons encore`
the first /z/ starts `irons` and the optional second /z/ starts `encore`.
These local rules take precedence over a spoken space returned by Lectura.
For unmarked `i/rons` and `chan/tons`, recovery requires a touching independent
`nous` on the same row. The recovered pair stays local. A plural noun ending in
`-ons` alone supplies no verb evidence.
Liaison is placed on
the next attack. A contiguous source-proven hold chain belonging to the preceding
word can carry its boundary, as in held `tes` followed by `yeux`; every link must
retain its owner, predecessor and source domain, or retain a complete written
start/continue/stop lyric-extension chain in that domain. Bare hold markers, rests, source
rows, voices, conflicting lyrics and repeat boundaries cannot authorize a liaison.
Existing spelling `tau` and manual
hints do not receive a second consonant. Ambiguous h and unknown vocabulary or
layouts retain the original text with a source-linked diagnostic. The profile
includes 104,943 community dictionary keys, indexed once and imported from a
pinned revision with original-symbol provenance and its redistribution license.
The original 59 curated readings and source-aware sung layouts take priority.
Literal numbered variants remain distinct; their numbers do not define grammar.
New entries cannot reinterpret orphan syllabic fragments. Complete bilateral
source words can use a whole-word hint followed by native `+` syllable markers
when their vowel count matches the source attacks; holds do not consume a vowel.
No variant is selected merely to manufacture enough vowels for the score.
Bare elisions, ambiguous base homographs and audited fragments such as `rai`,
`J'i` and `ure` remain unforced outside a recognized word or layout.
OpenUtau still processes those retained lyrics through its own phonemizer.
Liaison uses recognized word boundaries: `mes`/`a`/`mours` adds z on `a`,
while the `tes` syllable in `tem`/`pê`/`tes` cannot act as a determiner.

Coverage is word- and layout-dependent, not dependent on a vocal Part's order.
Audited literal inflections include `regardes`, `mords`, `soupçonnes` and
`aboie`; no general final-consonant removal is applied. The contracted sung
`rgar`/`des` keeps the first attack's reduced spelling and gives the stated
second attack its schwa without a final s. Bounded `que`/`tu`,
`mon`/`tre`/`rai`, `fris`/`sonne`, `u`/`ne`, `ra`/`ge`, `som`/`meille`,
`j'a`/`boie`, written vowel echoes, source-spelled liaison and packed
`vil`/`lebla`/`far`/`de` layouts preserve their source notes and raw lyric
records. Explicit French and Automatic share the audited `suis-moi` reading;
unreviewed compounds remain unsupported. Unknown or
incompatible fragments still raise `FRENCH_PRONUNCIATION_UNSUPPORTED`.
Layouts cannot start inside a bound unknown word or consume the head of a
longer audited layout. Explicit syllabic metadata takes precedence over typed
hyphens when deciding whether the preceding word ends. The ambiguous
`crois`/`a` echo additionally requires
the written, touching `tu` context in the same lyric row and verse. Automatic
classifies exact audited complete layouts as words, including unmarked
`gre`/`nad`, rather than classifying their fragments independently. Audited
question compounds accept the existing supported Unicode hyphen set, and
explicit elisions can reuse the same literal inflection aliases.
An explicit hint on a complete word head followed by native `+` markers is
also a fully pronounced allocation; a bracket is not required on every note.

Source-linked `sif`/`fle`, `souf`/`fle` and `clo`/`ches` use a whole-word
hint with one vowel and a native `+` on the second pitch. OpenUtau assigns
the consonant timing. Reviewed silent endings in `neige`, `sage`, `canne`,
`chaque`, `romance`, `chantent`, `j'aime`, `d'autres`, `s'achève` and `rêves`
can also span one extra attack. The
`sif`/`flant` `sifflant` layout keeps `fl` together on the second attack and
omits latent final t after phrase punctuation. A sung-vowel witness such as
`sif`/`flé` retains both dictionary nuclei. These hand-authored layouts ship no
new lexicon dataset or model weights; OpenUtau timing and audible output remain
separate qualification.

Unmarked neighboring fragments require an audited layout and French context.
Examples include `No`/`el`, `bou`/`gies`, `chan`/`tent` and `dhi`/`ver`.
Both source records survive a whole-word hint. A word crossing an alternate
ending requires a touching, explicit start and end on the same row and voice,
with the same written start and ending text already attested on a previous
pass. Verse applies that reading locally, preserving both playback identities.

Automatic English can use independent per-note readings for a complete word
qualified by score syllables or karaoke spacing across a rest. Each attack
requires one dictionary vowel. The gap stays silent. The article in `the wind`
selects the noun reading. An isolated `wind` still needs context.

The source score and lyric objects (raw text, fragments, metadata, ownership
and bytes) remain unchanged. Supported target spelling and phonemes live in a
separate projection variant. Same-lane blank/text duplicates select the
first nonblank eligible lyric while both records remain in the preserved source
and ledger. Continuations, syllable-split markers and other meaningful states
keep their original priority. Conflicting eligible nonblank entries receive
`FRENCH_DUPLICATE_LYRIC_CONFLICT`; playback-specific records retain precedence
over unrestricted records. Notes keep onset, duration and tone; pitch points, interpolation,
offsets and vibrato emitted for matching notes are unchanged. Expressive pitch
import and automatic vibrato are outside this feature.

The curated community dictionary data in `french-lexicon.tsv` pins v1.6 by
SHA-256 `b4560adb8e5e2145f7b8a25f810db4c2f798d7db518f1d814d0dbae9728f7d34`,
with original line numbers and symbols beside the Millefeuille translation.
Its source URL names immutable commit
`1e11bbe4df10bd4df03dfbf90ace92924c56e5b0`.
The [redistribution license](../public/licenses/french-community-dictionary.txt)
is included in the app's public assets and accessible from Settings. Literal
numbered variants are internal data keys, not a general source-lyric syntax.
No installed bank is edited or required during conversion.

### Lectura reading service

USTX analysis in Automatic, French Millefeuille and English ARPAbet may send
complete, contiguous, source-owned words to `POST https://api.lectura.world/v1/lire`.
The request contains only `texte` and `langue` for one language. Language
selection and pronunciation dictionaries stay local. Provider lyric retention
is unknown.

- French (`fr`) and English (`en`) prefer aligned provider readings when
  every phone maps to the native inventory and the vowel count fits the
  source attacks. Unsupported phrases retain the local result with a warning.
  French liaison is placed on the following attack without duplicating its
  consonant. English grammatical evidence can also select a supported local
  CMU reading. For example, *close* as a verb selects the
  local `en/z` ending. The adjective takes `en/s`. Uncertain readings retain
  their source spelling and warning. [Lectura NLP-EN](https://huggingface.co/lecturaworld/lectura-nlp-en-v1)

English grammatical context windows contain at most eight dictionary words
and 256 characters. Full pronunciation requests use the general limits below.
When Lectura splits an English contraction, Verse accepts the two segments
only when their spans cover the source word exactly and the clitic marker,
suffix and sounds agree.
Local routing checks the language even with an explicit English rendering profile.
Conflicting lyric records, manual hints, split words, pauses and row changes
bound each window. Confirmed English readings take priority. Verse ignores
tags with confidence at or below 0.5 and keeps ambiguous noun senses such as
*lead* unresolved. A tense tag can select the past or present reading of *read*.

At startup and on **Refresh status**, Verse may make only
`GET https://api.lectura.world/v1`. It has no body, authorization header, lyric
or identifier. The status reader validates the known v1 `lire` contract before
offering v1 beside Automatic. Unknown versions or status shapes are not selected
by Automatic. An invalid individual reading response rejects that phrase and
keeps local readings. Contract selection survives a single malformed response.

Verse aligns every response word's `forme`, `debut` and `fin` against the
submitted phrase using Unicode scalar offsets. The French reader accepts
documented elisions and clitics inside a source word when their spans match
the submitted spelling. Lectura may group a fixed expression such as
*bonne année*. Verse preserves each original word and keeps its local rules
at boundaries inside the group. An aligned `enchainement` adds no liaison
phone because the consonant already belongs to the preceding word. For
`liaison`, Verse decodes one final aligned consonant suffix, converts it to a
local label (`Lz`, `Lt`, `Ln`, `Lr` or `Lp`), checks it against the source
spelling. A strict mapping converts recognized IPA into native hint symbols;
raw provider fields never enter USTX or diagnostics. A form, offset, boundary, count, order,
suffix or `jonction` mismatch rejects the entire phrase.

One blocking client is reused per analysis batch. Connect timeout is two seconds,
request timeout four seconds, with no redirects. Phrases are bounded
by a twenty-minute analysis and network budget per batch, 128 tokens, the current
published v1 request character limit and 16 KiB serialized bodies; responses
are capped at 256 KiB. Service unavailability stops later calls in the batch.
Pronunciation requests use contiguous, locally identified French or English
words. Phrase boundaries include punctuation, silence, source row and voice
changes, manual hints and language switches. Source-proven touching syllables
can form one word; unsupported note allocations retain local treatment.
Verse spaces public read submissions at least 350 ms apart within the running
app. This local precaution counts toward the batch budget. Reads enter a
cancellable FIFO, with one active request. On HTTP 429, the queue waits for
numeric `Retry-After` or 60 seconds when it is absent, then retries once.
Status checks cannot clear the pause. A rate limit alone does not establish
daily quota exhaustion.

The client caches converted hints, labels, grammatical evidence and validation
outcomes by exact phrase and language for one score (256 entries, 4 MiB).
It discards the raw response. Repeated voices can reuse hints after the
network budget expires. Each use rechecks the note allocation. File changes
and batch completion clear the cache.
HTTP failures retain only the supplied status code
and numeric `Retry-After` when present. `FRENCH_LIAISON_LOOKUP_FAILED` and `ENGLISH_READING_LOOKUP_FAILED`
messages exclude request and response text. Both languages share the same
budget and `lire` counters.

The sealed in-memory analysis retains its complete projection and warnings.
Preparing a complete project from that analysis has a separate 120-second
budget for validation, project preparation and renderer discovery. Audio
rendering has its own aggregate limit. Cancellation remains active throughout.
Direct, batch and bundle exports reuse it without remote calls, while source,
settings, memory, digest, cancellation and deadline checks remain authoritative.
Retained analysis outcomes have a 256 MiB aggregate fingerprint-size budget in
addition to the 128-snapshot limit. Their identity includes the actual ordered
engine inputs and diagnostics, so matching output bytes cannot substitute an
older warning outcome. Releasing snapshots clears the retained observer references.
Reanalysis may obtain a different provider result. SVP, Default,
Spanish, Portuguese and German profiles never call Lectura. Library/test callers use
an explicit injectable seam; the existing conversion API remains offline.

Automatic FR+EN+ES+PT+DE classifies full source-owned words locally. French local
rules cover attested liaison contexts and preserve phrase, source, row, voice,
pass, silence, manual-hint and written-consonant barriers. An unresolved complete
word stays source-owned and receives one word-level diagnostic; source fragments
are never rewritten.

The status panel lists units and limits advertised for recognized v1 services.
The seven-day UTC history stores only aggregate status checks, `lire` request and
character counts, analyses, retries and successful exports. A local-only read
refreshes these counters after operations without refreshing public status. It
contains no lyrics, titles, paths or source IDs. Counts describe this Verse
installation. Other apps or devices may share the public IP, so remaining server quota is
unknown. The displayed limits are the service's current announcement, not a
reservation or guarantee.
Request counts exclude failures proven to happen before connecting, but may
include sends that timed out after they could have reached the service; those
totals are estimates.
Each event is bucketed by UTC day; network requests use the day the request
starts, even if its response arrives after midnight.

After a lookup failure, **Retry analysis** verifies the current source hash,
settings, confirmed memory and cancellation state, builds a new sealed outcome,
then atomically replaces the previous snapshot for that affected file. Failure
leaves the old snapshot intact. **Convert anyway** approves the current
snapshot for export. Successful phrase results are retained. The remaining
phrases use local rules. Direct, batch and bundle exports never call Lectura.

Serializer and source regressions establish text, allocation inputs and
musical invariants. They do not establish audible pronunciation. Listening
validation with a compatible singer is a separate step.

#### Status, versions and local use

The status panel offers Automatic and only versions whose response contract is
validated. Unknown service versions remain unavailable for selection. A status
check cannot verify reading semantics by itself; the per-response alignment
gate remains authoritative. [Lectura public API](https://www.lectura.world/developpement/api/)

The status panel shows each recognized service's announced unit, daily allowance
and per-request limit. Verse counts its own submitted `lire` requests and
characters, separately from lyric-free status checks. Other apps or devices may
share the IP, so Verse does not calculate remaining server quota. On
10 December 2026 the reading service advertised 2,000 characters per request and
200,000 per IP per UTC day. [Current service limits](https://api.lectura.world/v1)

If a lookup fails, the affected file shows the safe HTTP cause and a
server-supplied retry time when available. **Retry analysis** reruns only that
file. Phrases exceeding the local request limits receive
`FRENCH_LIAISON_PHRASE_LIMIT` or `ENGLISH_READING_PHRASE_LIMIT` and stay local.
A retry can recover other
phrases in the same file. Each affected snapshot requires approval before
export, including in a batch.

#### Lectura resources and licenses

| Resource | Published terms | Relevance to Verse |
| --- | --- | --- |
| Public v1 API | Free, keyless access with service quotas. Lectura offers commercial terms separately. | French and English pronunciation, French liaison and English grammatical context. [API terms](https://www.lectura.world/developpement/api/) |
| NLP-FR and NLP-EN v1 | Module code under AGPL-3.0-or-later. Published rule tables under CC BY-SA 4.0. Local v1 weights and ready-to-use databases supplied under commercial terms. | Verse uses the hosted service. Redistributing local models requires separate rights. [NLP-FR terms](https://github.com/maxcarriere/lectura-modules-v1/tree/main/NLP-FR#licence) · [NLP-EN terms](https://huggingface.co/lecturaworld/lectura-nlp-en-v1) |
| French G2P v0 | Public weights under CC BY-NC 4.0 or a commercial license. | Candidate for separate evaluation. [Model license](https://huggingface.co/lecturaworld/lectura-g2p-v0/blob/main/MODEL_LICENCE.md) |
| LeXiK | French phonetic and grammatical data under CC BY-SA 4.0. Commercial reuse is permitted with attribution and applicable share-alike obligations for adapted data. | Candidate lexical resource. Preserve attribution to Maxime Carrière and the dataset version and license if distributed. [Dataset and citation](https://huggingface.co/datasets/lecturaworld/lexik) |

The v1 API integration ships no Lectura model weights, Python modules, datasets
or third-party code. The listed LeXiK and G2P resources remain evaluation-only;
their data, weights and code licenses are separate decisions.

### One word, one syllable per note (Default profile)

A vocal score writes one syllable under each note and states which syllables
spell one word. `engine/syllable.rs` reads that statement and writes the word
whole on the first note of its run, with a syllable-split marker on every note
that follows — the shape OpenUtau's own MusicXML importer produces
(`Format/MusicXML.cs:147-149` appends each following syllable to the note that
opened the word and writes `+` on the note itself). It matters because a
phonemizer looks the lyric up in a pronunciation dictionary: `mê` and `me` sung
as two words are not the word `même` under any reading, and a dictionary that
holds neither leaves the notes unphonemized.

Three notations state the binding, and all three are read:

| Notation | Example | Written by |
| --- | --- | --- |
| `<syllabic>` begin/middle/end | `mê` + `me` | MuseScore, MusicXML |
| A hyphen that runs on | `mi-` `nu-` `te` | MIDI exporters, hand-typed lyrics |
| A hyphen that continues | `mi` `-nu` `-te` | the mirror convention |

One side is enough: `<syllabic>` states both, while each hyphen convention marks
only one of the two syllables. Eleven dash characters count as that hyphen,
including the en dash and the non-breaking hyphen a word processor substitutes
for the ASCII one. A dash that binds is a marker and never reaches the file; a
token that is nothing but dashes, or that spells no letter at all, states
nothing and is left exactly as written.

`<syllabic>single</syllabic>` is the source saying this note carries a whole
word, and it is believed over a stray dash inside the same text. Nothing else is
guessed: a lane whose words already sit one per note is written unchanged, and
mixing both notations in one phrase changes neither.

Reported per lane as `SYLLABLES_JOINED_INTO_WORDS`.

A word whose syllables a rest separates is **not** joined. Neither target can
state a marker across silence — OpenUtau wires an extension only where the
previous note ends exactly where this one begins, and would otherwise sing the
marker as a word — so both syllables stay words of their own and the lane
reports `WORD_NOT_JOINED_ACROSS_A_GAP`, naming the word the score spells.

### Notes the source never texts

A lane the source texts usually also carries notes it never texts: an
instrumental doubling, an introduction, a harmony line the words do not reach.
Those are not vocal material, and they are not written into the vocal project.

Writing them is not merely untidy. OpenUtau's phonemizer cannot phonemize an
empty lyric and marks every such note `error`; measured on one reported score,
505 of them, which is a file that reads as a failed conversion. Synthesizer V
draws the same note as a greyed-out unsung `la`, which reads like an invented
syllable even though it is not.

Nothing is lost. Those notes stay byte-exact in the bundle's preserved source and
are audible in their Part's stem — the same way every instrumental note has
always been kept. Each lane reports how many it left out,
under `UNTEXTED_NOTES_LEFT_OUT`.

Two rules bound what counts as untexted.

- A note is sung whenever the source asks for it to be. That includes a `humming`
  or `laughing` vocalization no target can spell — a sound the score asks for —
  and every note of a melisma the source states: a MusicXML `<extend>`, a
  MuseScore extension length, a note the source brackets *inside* one word with
  `<syllabic>` (between the syllable that opens it and the one that closes it,
  with no word of its own — the notes MuseScore draws its continuation dash
  over; a hyphen inside free text states that a syllable runs on, never where
  its word ends, so it never brackets one), or a qualified
  Soft Karaoke phrase. Those notes carry a continuation, and leaving them out
  would shorten a word the score sustains. A wordless note is bracketed only by a
  word that actually closes and whose notes all touch, so a lane's instrumental
  tail is never absorbed into the syllable in front of it.
- A note also stays when it is the note a continuation marker leans on: the note
  immediately before that marker in time, whether or not the two touch. A marker
  carries the *previous* note's syllable, so which note precedes it decides which
  word is held. OpenUtau refuses the export outright when the two do not touch;
  Synthesizer V checks nothing and would silently rebind the hold to whatever
  note was left in front of it, sustaining a different syllable with no
  diagnostic. The second is the worse failure, and it is why the predecessor is
  kept in both cases.

A lane with nothing left to sing is returned whole rather than emptied: that is
what a user override projects from a wordless track, and emptying it would delete
the only thing the override asked for.

A melisma is a source claim, not a guess. Where a source states no continuation —
most Standard MIDI files, and any `.kar` whose karaoke evidence does not qualify —
Verse has never read a wordless note following a syllable as a held one, and does
not invent a hold now. A note *inside* a word is not that case: the syllables
either side of it are the source stating that the word runs over it, which is why
MuseScore draws its continuation dash there and why the note is held.

### The 480-tick grid, and why a septuplet splits the two targets

`UProject.resolution` is `[YamlIgnore] => 480` (`Ustx/UProject.cs:42`), so the
`resolution:` Verse emits is ignored on load and rescaling is impossible. 480
integer ticks per quarter note is a property of the format.

`705,600,000 / 480 = 1,470,000`, an exact integer. Every position OpenUtau can
state is therefore also a Synthesizer V position — but not the reverse. `480 =
2^5 × 3 × 5` has no factor 7, so a septuplet has no exact representation at 480
ticks per quarter while blicks state it exactly. A septuplet score exports to
`.svp` and is **refused** for `.ustx`.

That is why the export target is part of the convertibility verdict rather than
a write-time detail: `engine::target::validate_for` runs the chosen target's own
arithmetic during analysis, and changing the target re-analyses every loaded
file. Asking one target on behalf of another would clear a source the other must
refuse, and the refusal would resurface at export.

Refusing is not a shortfall. OpenUtau's own MusicXML importer computes
`int durTick = (int)note.Duration * uproject.resolution / divisions;`
(`Format/MusicXML.cs:128`) — truncating integer division with no exactness
check, so any duration that does not divide evenly is silently shortened.
Refusing the same case is strictly more faithful than the software's native
behaviour.

### Two marker vocabularies that must never be swapped

Synthesizer V spells a held syllable `-` and a syllable split `+`. OpenUtau
spells the hold `+~` and the split `+`:

- `Format/MusicXML.cs:157-160` writes `+~` for a slur, commented “OpenUtau uses
  +~ for extending the current syllable”;
- `Format/MusicXML.cs:147-149` writes `+` for the following syllables of a
  multi-syllable word, and `NotePresets.SplittedLyric` is `"+"`;
- `Format/MidiWriter.cs:209-211` converts an imported MIDI `-` into `+~`, and
  `:272-274` converts it back on export.

So `+` means the split in both targets, while `-` and `+~` mean the hold in one
each. A naive string substitution would turn every hold into a split. Verse
avoids that by never carrying rendered marker text through the projection: the
neutral projection carries `LyricState`, and each target renders it. The split is
what a multi-syllable word projects to — see “One word, one syllable per note” —
and the hold is what a stated melisma projects to; nothing else produces either.

`UVoicePart.Validate` sets `Extends` on any lyric starting with `"+"`, which
covers both OpenUtau markers, and wires it only when `Prev.End == position`. A
marker on a note that does not touch its predecessor would reach the phonemizer
as a lyric and be sung as a word, so Verse refuses that case instead. The test
is on provenance, not on the emitted string: a source word may itself spell `+`
or `+~`, and such a word is text.

Text OpenUtau reinterprets before singing it is written byte-exactly and
diagnosed under `LYRIC_REINTERPRETED_BY_TARGET`: a source word beginning with
`+` (read as a continuation by `UVoicePart.Validate`) and bracketed text (taken
as a phonetic hint and stripped by `UNote.ToPhonemizerNote`).

### What each target refuses

Both targets refuse a position or duration that does not divide exactly into
their own grid, and report the offending MIDI tick and PPQ. Verse leaves the
source untouched and never rounds.

Before either target is asked, the projection refuses a lane holding two notes
that sound at once. A vocal lane is monophonic in both, and every adapter
decomposes simultaneity into lanes precisely so this cannot reach a target, so a
lane that still overlaps means an adapter stopped doing that — not that one
format is stricter than the other. The refusal names the lane and both ticks
rather than blaming timing.

A project whose tempo map does not open at tick 0, or whose meter map does not
open at bar 0, is refused before it can be written. OpenUtau's
`TimeAxis.BuildSegments` throws `First tempo must be at tick 0.` and refuses to
open such a file at all, saying nothing about why. No converted source reaches
that state: a score whose first tempo mark sits after the start plays at 120
until it states otherwise, and the projection now says so — the same default it
has always applied to a source stating no tempo at all. Measured: 25 of the 2645
projected corpus scores wrote a tempo map that would not open.

OpenUtau additionally refuses:

- a note whose duration falls under the 10-tick floor. `UNote.Validate` does
  `duration = Math.Max(10, duration)` and would silently lengthen it.
- two overlapping notes in one voice part. One `voice_part` is monophonic and
  OpenUtau sets `OverlapError` on the later note instead of singing it. The
  projection refuses this first, so the check stands for a project built through
  the public API rather than for a converted source.
- a held syllable or syllable split on a note that does not begin exactly where
  its predecessor ends, including such a marker on the first note of a lane.
- a position or a position-plus-duration beyond the C# `int` range every USTX
  tick field uses.

Notes are emitted at strictly increasing positions, because `UNote.CompareTo`
falls back to `GetHashCode()` at equal positions and OpenUtau's load order would
otherwise be undefined.

### Structural defaults that assert nothing

A `.ustx` note carries `pitch.data` with two `y: 0` points at `x: -40` and
`x: 40`, shape `io`, and a true `snap_first`. Those are the values
`UProject.CreateNote` gives every note a user draws, from
`NotePresets.Default.DefaultPortamento = ("Standard", 80, -40)`, so a projected
note behaves under the pointer exactly like a hand-drawn one. The list may not
be empty: `UNote.Validate` dereferences `pitch.data[0]` with no guard whenever
`snap_first` is set.

Narrower points are a different claim, not a smaller one. `±1` is OpenUtau's own
`Snap` preset, which deliberately removes portamento; measured against a built
0.1.568, the rendered f0 steps in a single sample where the default glides over
about 83 ms, beginning 40 ms before the note. That f0 is the tensor DiffSinger
sings from, so the difference is heard rather than seen. `vibrato.length: 0` disables vibrato and every other vibrato field is the
value OpenUtau's own `UVibrato` initializes. A track names
`OpenUtau.Core.DefaultPhonemizer` because a track must carry one.

`singer` and `renderer_settings` are deliberately absent: `URenderSettings`
resolves the renderer from whatever singer the user assigns, and naming one
would assert something about a voicebank Verse has never seen. `expressions`
need not be authored — `Ustx.Load` calls `AddDefaultExpressions` on every load.

Explicit MIDI/KAR pitch timelines are the exception to the default pitch preset:
mapped notes use a nonempty flat base (`x: 0`, `y: 0`, `snap_first: false`) and
disabled vibrato so PITD is applied once. Files without authored timelines keep
the existing defaults and empty curves byte-for-byte. See the mapping below.

`ustx_version` is emitted as `0.6` and never lower. For a project declaring
less than `0.6`, `Ustx.Load` replaces the whole `time_signatures` and `tempos`
lists with one entry each taken from the obsolete `bpm`/`beat_per_bar`/
`beat_unit` scalars, destroying every tempo and meter change in the score. Those
obsolete scalars are still written, set from the first tempo and meter, so that a
mistaken downgrade loses the later changes rather than corrupting the opening of
the score.

### The YAML emitter

`.ustx` is written by a hand-written deterministic emitter rather than a YAML
dependency: the schema is closed and small, and byte-exact output is testable.
Every string scalar is unconditionally double-quoted, which removes every YAML
ambiguity for arbitrary lyric text — a `:`, a `#`, a quote, a backslash, a
leading space — with no plain-scalar heuristic. Inside double quotes only `"`,
`\` and the code points a YAML 1.1 reader may treat as a line break are escaped;
every other code point, including all non-ASCII, is written literally as UTF-8.

Keys are `snake_case` because OpenUtau's `Util/Yaml.cs` uses
`UnderscoredNamingConvention`.

## Format detection

The UI filters by extension, then Rust verifies the content:

- XML is classified as MusicXML or native MuseScore XML.
- ZIP input is inspected for MusicXML or an MSCX master score.
- Remaining inputs must be valid Standard MIDI Files.
- A `.kar` extension enables the conservative cross-track karaoke ownership
  resolver but does not turn generic Text into lyrics.

All application paths—analysis, vocal-only export, and complete bundle
export—use the same extension-aware snapshot parser.

## MIDI and KAR

### Supported evidence

- SMF format 0 and 1.
- PPQ timing.
- Note on/off, including note-on velocity zero as note-off.
- FIFO pairing by channel and key when no richer source identity exists.
- Tempo and time signature.
- Track names, channel, port, program, bank, controls, pressure, pitch bend,
  SysEx, and unknown meta data retained in the source model/ledger.
- Lyric meta events (`0x05`).
- Generic Text meta events (`0x01`) as metadata.
- UTF-8 text with Windows-1252 fallback while retaining raw bytes.

### Editable MIDI performance in USTX (EXP-002)

Native MIDI/KAR performance is normalized once in source ticks, with held values
and original event/note IDs. State belongs to the original MIDI port/channel;
physical tracks and polyphonic projection siblings share the applicable state.
Nominal pitch, timing, lyrics, rests, tempo and velocity are unchanged.

| Source | Editable USTX mapping |
| --- | --- |
| Explicit RPN 0 via CC101/100 and CC6/38 | Sensitivity in semitones plus cents; null selection is respected |
| Pitch bend | `(raw14-8192)*(100*semitones+cents)/8192` cents, recomputed when sensitivity changes; center needs no range assumption |
| CC7 and CC11 | Linear gain `(CC7/127)*(CC11/127)`, each absent contributor neutral |
| Nonzero gain | DYN `round(200*log10(gain))`, at most 0.05 dB value rounding |
| Gain zero | DYN `-240`, the consumer's exact-mute sentinel, with subsequent restoration retained |

The linear gain law is an explicit conversion policy. It is **not** a universal
GM response or a promise of identical soundfont acoustics. EXP-003 adds nonzero
MIDI NoteOn velocity through the shared intensity contributor described below;
it never writes velocity into OpenUtau VEL. The CC interpretation above is unchanged.

PITD rounds to integer cents (at most 0.5 cent error) within `[-1200,1200]`.
Positive gains that round to the mute sentinel or fall outside usable DYN range
are reported, never clipped or changed to mute. Target event times must land
exactly on the 480-PPQ grid, using the same refusal as notes and tempos.

Guard points retain the old value at `t-1` and the new value at `t`; they prevent
long invented ramps. The final held value covers the region endpoint. OpenUtau
samples every five ticks from a phonemizer-dependent phrase origin. Transitions
can therefore shift by one sample interval; its flat nominal-note base can step
up to four ticks early. A positive held span shorter than five ticks, including
the final span before a region/part endpoint, is a representation limit. Sounding
spans are half-open: a controller exactly at the exclusive endpoint does not
invalidate the preceding curve; its raw evidence is accounted for separately.

Unknown sensitivity, conflicting same-tick physical-track state, unknown
parameter entry, MPE, tuning/reset ambiguity, source portamento, SysEx, and
14-bit CC39/43 are conservatively diagnosed. Selecting an RPN/NRPN alone is not
a parameter write. MPE requires applicable RPN 0/6 selection plus data entry;
unknown NRPN writes block both pitch and gain. Later unambiguous writes can
resolve the particular conflicting controller or establish a new explicit
sensitivity/bend state. Opaque protocol hazards remain unsupported.

Unknown state divides an owner run into local spans, allowing valid earlier and
explicitly recovered later state to transfer. A range or sampling failure omits
its continuous known-state segment; this is deliberately conservative, not a
promise of maximal transfer. Neutral state is restored at omitted/ownership
boundaries. Different owners whose default pitch templates overlap, including
short rests, receive a pitch limit. The check integrates the tempo map and
uses the actual -40/+40 ms template extents; it preserves the other owner's
defaults.

Diagnostics distinguish `MIDI_PERFORMANCE_MAPPED`,
`MIDI_PERFORMANCE_UNSUPPORTED`, and `MIDI_PERFORMANCE_REPRESENTATION_LIMIT`,
with source event/note IDs, affected source spans and mapping policy. SVP retains
raw evidence and reports unsupported editable transfer; it receives no USTX
parameter assumptions. References intersect each event's held interval and the
actual affected notes. Historical/future events and channels with no eligible
editable ownership receive source-level accounting with an empty note list;
they do not acquire invented vocal ownership. Raw source and reference audio are
not editable curves.

Indexed interval traversal avoids repeated whole-channel scans. Each adaptation
and accounting pass has explicit work/reference/text budgets (two million work
units, 250,000 reference charges and 32 MiB of text); exceeding them refuses
conversion with `MIDI_PERFORMANCE_LIMIT` before a partial report is published.
Structured ledger span tables avoid copying every affected note ID per event.

The native verification pins OpenUtau Core revision
`3f213e8993ca792c3e6f8958c92ab27eae78eac5` by assembly metadata and SHA-256.
The [native probe](../scripts/probe-midi-performance-consumer.py) verifies real
`Ustx.Load`, synchronous validation and the generated 0.6 migration, checks
saved note/curve data, and rejects empty/missing-curve fixtures. It also executes
native curve sampling and an extracted, hash-checked flat-base calculation.
Full renderer pitch composition remains source-inspected: the probe does not
claim an acoustic render or executed protection against double application.

### Score and attack intensity (EXP-003)

MusicXML/XML/MXL and MuseScore MSCX/MSCZ use the portable policy
`verse-score-intensity-v1`. Standard dynamics use the declared legacy table
(pppppp=1, p=49, mf=80, f=96, fff=126, ffff and stronger aliases=127), with
positive level L mapped to `(L-80)/4` dB. Numeric MusicXML dynamics uses the exact
written decimal times 0.9; a numeric sound value replaces its printed level,
while an authored compound retains its transition or next-attack behavior.
Explicit note velocity is an absolute attack anchor, including native MIDI/KAR
NoteOn velocity, and preserves subsequent relative score motion. Score mute
wins over a positive anchor. This is a relative musical interpretation, not
MuseScore playback emulation or an acoustic velocity law.

Matched wedges and HairPins produce continuous ramps in musical time. The
resolver honors held levels, endpoint dynamics, instance velocity changes,
known easing methods, attack-only transition settings, compound dynamics and
an exact allowlist of crescendo/diminuendo/fade text. Missing endpoints use a
following same-scope dynamic or one adjacent table rung with policy provenance.
An ordinary diminuendo does not become silence. Explicit niente/fades interpolate
linear gain to/from zero. Their positive tail uses DYN -239 only below the
smallest positive target value, with a localized representation-limit record;
the authored zero endpoint is DYN -240. Other range failures retain their intent
and report the affected span without compression or clipping.

Ownership follows source part/staff/voice, never invented MIDI channels.
MuseScore 3 dynType and MuseScore 4 voiceAssignment retain their distinct source
contracts; absent Dynamic assignment uses a declared part/instrument default.
Recognized StaffText defaults to its staff and SystemText to the system; explicit
assignments take precedence and retain their provenance. Unknown
scopes remain unsupported locally. Written score timing comes from the actual
loaders, including divisions, backups, tuplets and measure stretch. MusicXML
sound offsets and time-only repeat passes affect playback; visual-only offsets
do not. Each repeat destination re-evaluates written state for its pass. Ties
retain their head's attack context, and ordinary rests preserve held score state.
Optional exact expression-tempo decoding preserves the nominal parser's tempo
acceptance. Unsupported exact precision limits only the timed expression that
needs it. An attack-only transition keeps one reference throughout a sustain
and its held endpoint. A prior velocity anchor can reuse the transition's
already-declared L80 start; an unknown or muted reference is never guessed.

The target composes intensity with the existing CC7/CC11 gain once. Manual
master volume remains separate. Smooth DYN curves use deterministic rounding
(nearest, ties away from zero), exact authored bounds in evidence, and integer
target samples for the five-tick consumer phases. Supported smooth values have
at most 0.1 dB error; short spans and range limits are explicit. Nominal notes,
lyrics, pronunciation, pitch templates and vibrato remain unchanged. SVP retains
source intent and reports unsupported expression transfer without assigning DYN
numbers to SVP loudness. Authored score pitch/tuning/vibrato import remains a
separate follow-up.

Every derived span retains the policy, source version/layout, original field
IDs, scope, occurrence, raw fields and explicit-versus-derived interpretation.
Velocity has a separate field reference linked to the original NoteOn, so an
unsupported expression mapping cannot override nominal-note preservation evidence.
No newly interpreted instruction means no new score automation.

### Two encodings on one track

A Soft Karaoke exporter may write the same words twice: once as MIDI lyric
events, and once as the Text stream the format is built around. The lyric events
are the ones sung — that is the event MIDI defines for words, while Text is
generic and a track qualifies as karaoke on a line control plus two payloads,
which a pair of section markers satisfies on its own. The other stream stays in
the preserved source. The words are counted once, so a file no longer reports
twice the words it holds, and the choice is reported under
`TWO_LYRIC_ENCODINGS` rather than made in silence.

### Soft Karaoke qualification

Text events become karaoke lyrics only when their own physical source track
contains a qualified Soft Karaoke profile, such as `@KMIDI` and recognized
line controls. A marker on another track or the `.kar` extension alone does
not qualify generic Text.

Detached lyrics may bind to a melody only when:

- the source is a `.kar` container;
- all real lyric tokens are mapped;
- the mapping is monotonic and injective;
- the temporal tolerance is at most half a quarter note;
- exactly one non-percussion target satisfies the evidence;
- target-owned lyrics are not replaced;
- polyphonic onset ambiguity is absent.

If two targets qualify, two streams compete for one target, or only a partial
mapping exists, the words stay source-only.

### Valid lyric-free MIDI

A standard MIDI file commonly has no lyrics. This is valid. Verse preserves
its events and topology, produces zero generated words, and does not create a
synthetic C4 lyric track.

### Voices inside one track

A Synthesizer V vocal track is monophonic, and so is one OpenUtau `voice_part`,
so a source track that sounds two notes at once is split into one lane per
simultaneous voice — the same decomposition score importers apply to a chord.
Splitting is driven by sounding overlap alone: a track that never overlaps is
projected unchanged, byte for byte.

The split runs on the projected lane, not on the source track: only a lane that
is actually sung has to be monophonic. Splitting every source track instead
added lanes to 449 corpus scores, 418 of which gained no sung note at all — a
piano part decomposed into voices nobody will sing.

A score adapter buckets by staff, voice and chord member, none of which stops one
bucket from stacking two notes: a MusicXML `<backup>` written without `<voice>`,
a MuseScore `<location>` that rewinds inside a voice, and a tie whose merged head
passes the following onset all produce one.

A continuation marker follows the note it leans on into whatever lane that note
took, because both targets need the two to touch. Where that lane is already
sounding, the source has stacked a marker on its own predecessor; the marker
takes a free lane and the target reports it rather than the whole projection
being refused.

Each split lane is reported under `SIMULTANEOUS_VOICES_SPLIT`. A note moves lane
and changes in no other way — same pitch, instant, length and word.

This matters beyond tidiness. A karaoke syllable landing on a stack of notes has
no single note to own, and used to be dropped as ambiguous. Split into voices,
each voice owns the syllable it sounds.

Lane 0 keeps the source track's identity and every non-note record — tempo,
controls, program changes and lyrics belong to the track, not to one of its
voices, and are never duplicated into another lane.

### Audio stems

Every stem reproduces what its source Part or track contributes to the
MuseScore reference mix.

A score stem is rendered from the whole source score. Verse inserts
`<play>0</play>` into every note and chord symbol of the other Parts'
main-score staves; apart from the qualified renderer compatibility exception
below, it changes no other byte. Excerpts and every other container
entry stay untouched. Tempo marks, fermatas, breaths and every other timing
mark therefore stay in each stem exactly as in the reference mix, including
when only some Parts write them. Rendering a Part on its own would lose that
timing: an explicitly timed fermata on one Part holds every Part. Undefined
fermata durations follow the written-timing policy below in both reference and
stems. A MusicXML or MXL source is first converted by MuseScore to `.mscz`,
then uses the same private written-timing preparation for reference and every
isolated Part; raw importer-default playback is not claimed as source timing. A native MuseScore
score with nothing else audible uses the same private timing preparation when
required; its original bytes remain preserved unchanged.

For MuseScore 4 only, a source-proven Standard drumset carrying a legacy
`piano` template may use a private render copy with that single template ID
changed to `drumset`. Qualification requires explicit percussion staff,
`useDrumset`, drum map, channel 9, bank 128 and program 0, without an overriding
playback sound ID or unsupported ownership layout. Reference and stems consume
the same prepared master, including applicable imports. The byte-identical
source snapshot remains authoritative. Stable diagnostics distinguish
`MUSESCORE_DRUM_TEMPLATE_MAPPED` from the fail-closed
`MUSESCORE_DRUM_TEMPLATE_UNPROVEN`; no kit is inferred from display names.
See [the renderer contract](musescore-renderer.md#qualified-legacy-drum-template-compatibility)
for the exact bounds and acoustic limitations.

Each score stem maps onto exactly one source Part, by position and, for a native
score, by Part ID. A Part count, Part identity or staff count that differs from
the source topology, MusicXML Parts not written in `part-list` order, a staff
holding notes or chord symbols that no Part owns, or a master score that is not
UTF-8 is refused before rendering. The manifest records these stems as
`musescore-silenced-score`.

A note-free Part whose chord symbols MuseScore plays receives its own
accompaniment stem. `playable_chord_symbols` counts, per source Part, the
MuseScore `<Harmony>` elements whose own `play` property is not off and the
MusicXML `<harmony>` elements other than `none` (N.C.). MuseScore 4 plays
MuseScore 3 chord symbols even under a 3.x `harmonyPlay` style of `0`, so that
style is not read as silence. Such a stem has no source notes and may have no
projection lane; its manifest record carries `sourceChordSymbolCount`.

MuseScore does not mix Parts linearly (the residual of a stem sum against the
reference is typically -12 to -30 dB), so the stems sum to the reference mix
closely but not bit for bit.

A MIDI or KAR stem is rendered from MuseScore's own import of the whole file.
MuseScore quantizes each imported track with evidence from the whole file:
measured with MuseScore 4.7.5 on seven KAR files, eight tracks imported alone
placed notes a grid step away from their import inside the file. Verse
therefore hands the source bytes to MuseScore once as a Standard MIDI File
(MuseScore aborts on a `.kar` path), converts them to `.mscz`, and silences
every other Part's notes exactly as for a score. That conversion renders
identically to the direct MIDI render, so the stems carry the reference mix's
own import of their track.

The imported Parts are MuseScore's decomposition, not the source's, so Verse
proves the mapping before using it: one Part per note-bearing source track, in
file order, and each named track's raw name is the `, <name>` suffix of its
Part's `<trackName>`. Every Part must also hold a playable note. The manifest
records these stems as `musescore-silenced-midi-import`.

When the mapping is unproven — a merged, split or dropped track, a Part named
after another track, or a conversion MuseScore does not complete — each stem
falls back to its source track: a context track carrying the file's tempo,
meter, key and SMPTE marks, followed by the source `MTrk` copied byte for byte.
The manifest records these stems as `midi-track-split` and carries a stable
`MIDI_STEM_IMPORT_MAPPING_UNPROVEN` warning with the reason. MuseScore applies
MIDI channel state per imported track, so another track's program or CC7 does
not change how a track renders and no channel event of another track is
injected. The whole-file quantization above is the one difference this
fallback can show. Neither path transposes, quantises or assigns a replacement
instrument.

Tracks may sound the same port/channel/key at overlapping or identical
instants. In the whole file one track's note-off can then end another track's
note, which a per-track stem cannot reproduce and a silenced import may render
differently from the whole file. Such routes are exported with a
stable `MIDI_STEM_SHARED_NOTE_ROUTE` manifest warning per set of tracks and
port/channel, naming the tracks, the route and its keys; sequential reuse of a
key is not reported. Extraction still refuses SMF
format 2 (`MIDI_STEM_INDEPENDENT_SEQUENCES`), an invalid port declaration
(`MIDI_STEM_PORT_UNRESOLVED`), conflicting simultaneous global marks in
different tracks (`MIDI_STEM_GLOBAL_STATE_ORDER_UNRESOLVED`) and an
unrepresentable context delta (`MIDI_STEM_TIMING_UNREPRESENTABLE`). Raw source
events preserve the full program/bank/port timeline; a single initial
instrument summary is not a claim that the timbre stays constant throughout the
track.

A stem may be shorter than the reference mix when its track or Part falls
silent before the end. Both start at zero, so it stays in step for every frame
it has; a stem running past the end of the whole score is still refused.

### Explicit refusals

- SMF format 2 independent sequences are not flattened.
- SMPTE timing is parsed/preserved but is not projected to either target.
- More than 4,096 tracks or 2,000,000 events is rejected.
- Malformed running status, chunks, lengths, ticks, or channel events is
  rejected.
- A physical track reusing a channel/key on overlapping MIDI ports is refused
  because the channel/key note queues cannot prove that ownership. Independent
  and sequential routes retain separate port/channel instrument summaries.

## MusicXML and MXL

### Supported

- Raw `.xml`/`.musicxml` and compressed `.mxl`.
- `score-partwise`.
- UTF-8/ASCII, UTF-16 LE/BE, ISO-8859-1, and Windows-1252.
- Declared Parts, staves, voices, instruments, channels/programs, and
  percussion mapping.
- Multiple lyric lanes/verses, syllabic state (read *and* projected — the
  syllables of one word are written as one word, see “One word, one syllable per
  note”), elisions, `time-only`, and
  extension state.
- Chords represented as technical monophonic lanes under one source voice.
- Lyric extensions stated as a tick count, as an exact fraction of a whole note,
  or as both. A fraction alone is derived on the relationship every score
  stating both units agrees on, and refused rather than rounded where the
  division cannot state it exactly.
- Grace-note and unpitched evidence preserved without fallback pitch.
- MusicXML start/stop tie chains merged into the editable projection, and only
  where the head ends exactly where the tail begins. A `<tie>` reopened across a
  rest or a repeat jump states no sustain, so the two stay separate notes rather
  than the head being stretched over the silence between them — the same
  contiguity evidence the MuseScore adapter requires. A `<tie type="stop">` whose
  start never arrived keeps its own pitch: nothing sustains it, so it is a note
  of its own.
- Repeats, voltas, and supported D.S./D.C./Coda/Fine playback expansion.
- Exact common PPQ derived from local `<divisions>` values when it fits the
  supported range.

### Not supported

- `score-timewise`.
- DTD/internal entity input.
- XML encodings outside the documented set.
- A timing grid whose exact common PPQ exceeds the supported `u16` range.
- Ambiguous or non-convergent playback navigation.
- A `<sound>` `midi-instrument` or `instrument-change` that can alter
  percussion identity is refused: a MIDI channel 10 or `midi-unpitched`
  mapping, or a percussion `instrument-sound`, whose role differs from the
  instrument it names (or from every declared instrument when it names none).
  A `midi-device` change and every other playback change keep the part's
  initial owner, as they did before ownership was checked. Initial declarations and used note-level instrument
  references remain supported.

## Native MuseScore

### Supported

- Raw `.mscx` and packaged `.mscz`.
- Historical MuseScore 2 data and MuseScore 3/4 score structures used by the
  current parser.
- Strict master-score selection from `META-INF/container.xml`.
- Part names, instruments, staves, voices, rests, locations, chords, tuplets,
  graces, tempo, meter, navigation, and all source lyric lanes.
- Declared rest-only topology retained even when no editable projection lane
  exists.

The parser rejects archive traversal, ambiguous masters, a package containing
only Excerpts, malformed XML, and unsafe timing/pitch values.

Native `InstrumentChange`, `channelSwitch` and `StaffTypeChange` inside the
master score's staff bodies keep the staff's initial owner, because their
ownership timeline is not represented. That is safe only while the change
cannot turn pitched material into percussion or back, so these are refused
with `SOURCE_INSTRUMENT_OWNERSHIP_UNRESOLVED`:

- an `InstrumentChange` to or from a drumset, percussion-taxonomy or channel-10
  instrument, or one whose `<Instrument>` cannot be read;
- a `StaffTypeChange` to or from a `percussion` (or `unpitched`) staff type, or
  one without a readable group;
- a `channelSwitch` in an instrument whose channels mix percussion and pitched
  roles.

Changes between pitched instruments, channels or staff types parse as they did
before ownership was checked. `articulationChange` alters playback only.
Excerpt-only changes do not change the selected master score's ownership.

Native `<pitch>` is the source's sounding MIDI pitch. Concert-pitch display
settings, octave clefs and instrument transposition metadata do not transpose
that value again in USTX. Low-tone regressions inspect actual output tones
48, 57 and 60 under concert/transposed displays and ±12-semitone instrument
metadata; no singer-specific pitch correction is performed.

### Lyrics on chords

A word written under a chord means one of two things, and they are opposites.

In a choir it is a **harmony**: the members are simultaneous voices of one line,
each sings that word, and each can be given its own voice database. A passage
harmonised in thirds keeps both voices and both carry the text.

In a reduction it is an **accompaniment**: one singer over chords no singer could
produce, since a voice sounds one note at a time. Reading such a chord as a
harmony asks one written syllable to be sung several times at once — measured on
one reported piano score, 491 sung syllables where the score writes 363, two of
them asked for nine times over.

Verse does not guess between the two. It reads what the part declares itself to
be, using the language-independent instrument identifier every notation program
writes — MuseScore `<instrumentId>`, MusicXML `<instrument-sound>`, a General MIDI
program. `voice.*` and `vocal.*`, and GM programs 52–54, are singing instruments
and select the harmony reading; anything else selects the reduction, where the
chord's highest note takes the word and the notes below it are kept without one.
Matching on the identifier and never on a display name is not a detail: the score
that exposed this names its instrument `Piano, Фортепиано`.

A part that declares no instrument at all is measured against its own chords: a
harmony if at least half of its chords carrying a word hold more than one note, a
reduction otherwise. A choir harmonises throughout; a reduction carries the
occasional chord under an otherwise single-note melody.

Both readings are reported under `CHORD_READING`, with the evidence that decided
them, whenever a source writes a word over a chord at all.

Under either reading, Verse never picks a note as "the melody" in order to *drop*
the others: the notes that do not take the word are kept, without one. And the
older failure must never return — reading a chord as ambiguous and leaving its
lyric source-only deleted whole sung phrases, such as an entire refrain line of a
score whose banjo doubles the melody a sixth below. Only a chord with no note at
all has nothing to carry its lyric, and that lyric stays source-only with a
diagnostic.

### Verse numbers

MuseScore numbers a verse with `<no>`, and omits it only for the first one. Two
`<Lyrics>` elements that both omit it are therefore one verse written twice —
something real files contain — and not a second verse. Reading the second
element's position among its siblings as a verse number copied every lane of a
score out a second time, note for note, and doubled its sung syllables.

### Native fermata playback

A fermata symbol states a musical hold but does not state its numerical playback
length. MuseScore3 and4 choose different software defaults (normal native3 uses1,
normal native4 uses2). Verse does not turn an omitted duration into a new numerical
tempo change: the symbol remains byte-exact in the source, while the explicit
written tempo and nominal note ticks stay unchanged. This prevents an ordinary
3-to4 open/save from introducing55BPM where the score explicitly states110BPM.
This is a deliberate source-timing policy, not a guess about the editor's history.
Native4 symbol spelling and unsupported native versions still fail closed.

Explicit positive `timeStretch` and `play` declarations retain their established
source meaning. Qualified numeric holds/speedups use the score-global tempo map,
including repeat occurrences; they never move nominal note ticks. Simultaneous
marks use the longest stated stretch and the next qualified score segment bounds
the hold. Malformed or unrepresentable declarations produce `SOURCE_PLAYBACK_*`.
Do not remove explicit tempo changes or stretches to suppress visual label overlap.

Private native3/4 reference/stem render inputs disable playback only for omitted
fermata durations (with neutral1 stored for compatibility), including masters imported from MusicXML/MXL, so the renderer cannot
reintroduce an unrequested default pause. Original archives, including notes, voices, lyrics and authored numeric values,
remain untouched. Qualified legacy lowering may neutralize numeric properties
only in a private copy while carrying their exact timing in tempo annotations. The stable
`MUSESCORE_IMPLICIT_FERMATA_TIMING_PRESERVED` renderer diagnostic explains the
native4 policy; the existing legacy default diagnostic remains stable for native3.
Explicit legacy holds over implicit gaps still use the qualified source-native
written tempo plan and exact annotations inside existing voices, without adding
notes/rests. Unqualified native4 metrical gap decomposition with an active explicit
hold remains refused rather than guessed.

An already saved USTX can retain old numerical tempos independently of a later
lyric edit or Verse update. A migrated4 source without its old3 reference cannot
prove the provenance of missing numeric properties. Verse's omitted-duration rule
preserves written timing and symbol evidence, not every interpretation another
program assigns to an indefinite symbol. An explicit number in the current source
remains authoritative.

### Native ties

Native MuseScore tie spanners are merged into one sustained projected note, as
MusicXML tie chains already were. The tail of a chain keeps its source identity
and loses only its played pitch, so the ledger still accounts for every source
note while the target application sees a single attack held for the whole chain.

A pairing is accepted only when MuseScore's own back reference confirms it: the
notes must be adjacent in time and the head must sit exactly where the tail's
`<location>` says it does. Pairing on pitch alone mis-merges measurably, so a
contradicted pairing is refused and both notes stay separate. Cross-staff ties,
ties ending on a grace note, and chains broken by a repeat jump are likewise
left unmerged rather than guessed.

A tie tail that carries its own syllable is not a plain sustain either: the
score asks for that word to be sung, so the note keeps its own attack. An
explicitly empty lyric is the opposite signal — both formats write one on a tied
note to state that nothing is sung there — and does not block the merge. Both
the MuseScore and the MusicXML path follow this rule, so the same score exported
either way projects identically.

### Repeat structure

Repeat barlines, voltas and jumps describe the score, not one staff or one Part,
and exporters usually write them under the first one only. Verse therefore
unrolls a single playback order, built from the union of every staff's marks in
MuseScore and every Part's marks in MusicXML, and applies it to all of them. Two
containers stating different values for the same mark, or disagreeing on measure
count, are rejected instead of arbitrated.

MusicXML leaves "al Fine" and "al Coda" implicit: the jump is only complete once
the To Coda and Fine marks are known. Those marks belong to the score too, so
they are resolved after the Parts have been merged — an exporter can write the
jump under one Part and its target under another, and reading them apart turns a
`D.S. al Coda` into a plain `D.S.`.

### Stacked verses

Verses stacked under one melody are alternatives, not simultaneous voices: the
score replays the music and sings the next verse. When the repeat structure
provides a pass per verse, Verse projects one track and sings verse N on pass N.
When there are more verses than passes there is nowhere to put the extra ones,
so each keeps a track of its own at the same instants and a
`LYRIC_VERSES_EXCEED_REPEAT_PASSES` diagnostic says so.

A row count is only evidence of stacked verses when the rows compete for a
moment of the music. On a score played once whose rows never do — no note
carries two of them, and no two notes sounding together carry different ones —
the rows are one sung line written in several places, not verses, and they are
projected as a single track under the staff's own name; a
`LYRIC_LANES_READ_AS_ONE_LINE` diagnostic records the reading. Only words count
here: an empty or placeholder entry spells nothing and claims no moment. A score
that is replayed keeps the pass-per-verse reading above, which cannot be
second-guessed from where the words happen to be written.

A score stacks verses only under the passage whose words differ. The refrain
that follows is normally written on a single lyric line meant for every pass.
Verse therefore reads a verse's silence per measure: where the pass's own verse
carries no word anywhere in the measure, the line that is written is common text
and every pass sings it. Where that verse does sing elsewhere in the same
measure, its silence on one note is the verses dividing a word into different
syllables, and the note stays wordless rather than borrowing a neighbouring
verse's syllable. A borrowed word can finish in the next measure on its own
row. If the pass skipped that row's word head, the remaining syllables stay
source-only. A lone end marker on common written text does not by itself
prove that a head was skipped. This distinction preserves shared vocalises
and syllables separated by a source-authored melisma.

One shared refrain can change printed rows within a bar. Verse accepts a
row change across a rest when the first row ends a phrase continued from
the preceding single-row bar and the new pickup begins a word completed in
the next single-row bar. Both attacks must be unambiguous and belong to the
same performed voice. A competing row on either surrounding bar prevents
this recovery.

MIDI has no measures and cannot supply that evidence, so a replayed MIDI note
whose verse says nothing keeps its empty lyric.

## Source topology and projection lanes

Score formats preserve:

```text
Part → staff → voice → technical projection lanes
```

A Part is a score-owned musical unit. A voice is a source-owned notational
voice. A projection lane is an internal monophonic lane required to represent
polyphony in a target whose vocal lane is monophonic. Reporting and UI counts
use Parts and source voices; technical lanes remain visible only in detailed
track contracts.

Parts containing only metadata or rests remain in topology and the exact
source. Note-bearing Parts, and note-free Parts with playable chord symbols,
require WAV stems.

## Timing and target defaults

The projection keeps every position in source-exact IR ticks, whose PPQ is
derived from the source itself — MuseScore's `Division`, or the LCM of the
MusicXML `<divisions>` values — so no source duration is lost before a target
sees it. Each target then converts once:

- Synthesizer V: one quarter note equals exactly 705,600,000 blicks;
- OpenUtau: one quarter note equals exactly 480 integer ticks.

Every projected note boundary and tempo position must divide exactly into the
selected target's grid. Verse rejects an inexact position instead of rounding
it, and the message names the MIDI tick and the source PPQ. See
[Export targets](#export-targets) for why OpenUtau's grid accepts a strict
subset of what blicks accept.

Both targets require a usable timeline. If the source declares no meter or
tempo, Verse supplies target defaults of 4/4 and 120 BPM at position zero.
These are serializer defaults, not claims that the source contained those
events; the preservation ledger does not mark them as source evidence.

Meter changes are accepted only on exact measure boundaries. A change inside a
measure is rejected because both formats index meter by integer bar: SVP
`Meter{index, numerator, denominator}` and USTX
`time_signatures[{bar_position, beat_per_bar, beat_unit}]`. No arithmetic
converts between them.

## Source language and pronunciation profiles

Verse does not guess the source language. The Default profile retains the
existing language-independent lyric behavior, including source-directed word
joining. `src-tauri/tests/language_fidelity.rs` checks unsplit source text in
French, Spanish, English, Portuguese, German, Polish and Turkish, deliberately
passing an unrelated legacy language argument to show that it has no effect.

Verse does not fill `database.language` in a `.svp`, and the OpenUtau target
does not write a language field. The manual French Millefeuille and English
ARPAbet profiles select a pronunciation convention and supply dictionary hints.
The manual Spanish and Portuguese profiles select OpenUtau's corresponding
DiffSinger phonemizers but use the same bundled MFA pronunciation authority and
strict mapping gate as Automatic. When no exact unique mapping exists, Verse
keeps the complete source word instead of inventing a pronunciation. None of
these profiles selects a singer or modifies source text, role or ownership. No
profile translates lyrics.

The manual German profile selects OpenUtau's native DiffSinger German
phonemizer. Verse joins source-proven syllables into words and supplies no
German phone hints. Assign a compatible German singer in OpenUtau.

The English profile uses `OpenUtau.Core.DiffSinger.DiffSingerEnglishPhonemizer`
(DIFFS EN) and `en/` CMU ARPAbet symbols. Its pinned corpus has 135,166 keys,
including 9,114 numbered variants and 126,052 base words. Stress digits remain
in provenance but are removed from acoustic aliases. Eight consonant-only
readings stay in the corpus for provenance and are excluded from sung hints.
Case, edge punctuation, canonical Unicode and curly apostrophes normalize for
lookup, fixing dictionary misses such as `She’s` and `Debt,`. English plural and
past-tense consonants are retained. Unresolved homographs receive a warning.
Literal dictionary variants take priority over contextual readings.
Explicit words spanning multiple notes use the same source-boundary and vowel
allocation checks as French; unknown fragments keep their text and diagnostics.
Karaoke text with encoded line controls and whitespace word boundaries receives
an additional fragment guard, including when performed notes are separated by
gaps. Such gaps are preserved. [EN-002](../_bmad-output/initiative-plugin-synth-v/archive-v6/spec-en-002-karaoke-word-articulation.md)
tracks articulation across them; an independent dictionary reading of a fragment
such as `Li` in `Living` is not accepted as a correction.

All lexical assets are offline. Reproduce the French and English pronunciation
corpora using
`scripts/import-french-lexicon.py --source SOURCE --check` and
`scripts/import-english-lexicon.py --source SOURCE --check`; hashes, immutable
source URLs, accepted/excluded counts and mapping rules are in the corresponding
`docs/*-lexicon-provenance.json` files. Reproduce the Spanish and combined
Brazil/Portugal Portuguese routing and pronunciation TSVs with
`scripts/import-romance-lexicons.py --download --check`, or use
`--routing-source-root` with the pinned `wooorm/dictionaries` checkout together
with `--mfa-source-root` for the pinned `mfa-models` checkout. Their provenance
reports record exact source hashes, counts and licenses. The community TSV
membership columns remain routing-only; the separate pronunciation TSVs retain
MFA phone strings and dialect membership verbatim after Unicode normalization.
The runtime mapping accepts only reviewed exact correspondences into OpenUtau's
base DiffSinger alphabets. A matching alphabet establishes symbol compatibility,
not perfect pronunciation or acoustic quality for every bank.
Spanish `B`/`D`/`G` hints preserve the allophones explicitly attested in the
pinned MFA word reading; Verse does not run the separate community Spanish+
contextual rewrite algorithm. The stock OpenUtau Spanish phonemizer accepts
those symbols but does not select them from neighboring-word context.

Verse exports without selecting a singer or knowing its inventories. Once the
user assigns a singer in OpenUtau, the native consumer checks explicit hints
against both dictionary symbol definitions and the duration model's vocabulary,
trying the bare symbol before its `es/` or `pt/` form. A missing symbol makes
public phonemization fail with an unrecognized-phoneme error; an explicit hint
does not fall back to the word dictionary or an approximate replacement. The
acoustic model has an independent vocabulary and can reject a symbol even after
phonemization succeeds. Verse therefore cannot promise an exact fallback for
missing bank symbols and does not suppress evidence-backed hints based on a
hypothetical singer. This differs from an MFA reading that Verse cannot lower
exactly: that case retains source spelling without an explicit hint and reports
a stable diagnostic.

These behaviors are pinned to OpenUtau
[`3f213e8993ca792c3e6f8958c92ab27eae78eac5`](https://github.com/openutau/OpenUtau/tree/3f213e8993ca792c3e6f8958c92ab27eae78eac5):
[`DiffSingerSpanishPhonemizer`](https://github.com/openutau/OpenUtau/blob/3f213e8993ca792c3e6f8958c92ab27eae78eac5/OpenUtau.Core/DiffSinger/Phonemizers/DiffSingerSpanishPhonemizer.cs),
[`DiffSingerBasePhonemizer`](https://github.com/openutau/OpenUtau/blob/3f213e8993ca792c3e6f8958c92ab27eae78eac5/OpenUtau.Core/DiffSinger/DiffSingerBasePhonemizer.cs),
[`MachineLearningPhonemizer.Process`](https://github.com/openutau/OpenUtau/blob/3f213e8993ca792c3e6f8958c92ab27eae78eac5/OpenUtau.Core/MachineLearningPhonemizer.cs),
and [`DiffSingerSinger.PhonemeTokenize`](https://github.com/openutau/OpenUtau/blob/3f213e8993ca792c3e6f8958c92ab27eae78eac5/OpenUtau.Core/DiffSinger/DiffSingerSinger.cs).
The native compatibility gate exercises `SetSinger`, `SetUp`, and `Process`
with Verse's actual MFA hint results and a synthetic singer inventory. Tiny,
untrained ONNX fixtures supply timing scaffolding only. This verifies symbol
consumption and inventory errors, not real-bank audio, natural timing, regional
accent, or singing quality; no speaker or acoustic models are downloaded.

See [the DiffSinger guide](openutau-diffsinger-guide.fr.md) for bank selection,
GENC, voice colours and the remaining expression-fidelity scope.

## User overrides

The Part-level “Vocal SVP” / “Vocal USTX” control applies one explicit Boolean
decision to all eligible projection lanes in that Part. It may request pitched
notes as a vocal track or leave them in the reference audio. It never copies
lyrics from another Part or changes the source classification.

## Preservation outcomes

Each item represented in the current rich source model receives one of:

- `projectedExact`
- `projectedMapped` (explicit performance conversion policy and optional limits)
- `renderedStem`
- `sourceOnly`
- `metadataOnly`

The original source preserves constructs that are not individually represented
by the current model. See [Bundle format](bundle-format.md) for the complete
ledger contract.

## Editing one OpenUtau pronunciation safely

Select the leading note of the complete word and choose its per-note phonemizer,
for example `DiffSinger French Millefeuille Phonemizer`. The track phonemizer is
fallback metadata. Reset stale manual phoneme aliases by right-clicking precisely
on each alias label; timing handles reset timing instead. Then let OpenUtau
regenerate the word or enter a complete, inventory-supported inline hint:
`ciel[fr/s fr/y fr/ae fr/l]`, standalone `yeux[fr/y fr/ee]`, or
`blancs[fr/b fr/l fr/en]`. Keep source syllable `+` and held `+~` notes.
In touching `tes yeux clairs`, the contextual hint is `yeux[fr/z fr/y fr/ee]`:
the liaison z starts the next word, while the attested y/ee reading remains.
No final z is added to `yeux` before `clairs`.
The `en` in French `fr/en` names a French vowel. Replacing every `en/` prefix
with `fr/` does not convert the underlying English phoneme alphabet.

Both duration and acoustic inventories must support a hint. A generated alias
edit changes one phone after phonemization; it does not choose the word's language
or rebuild the complete pronunciation. Dictionary/inventory and native processing
checks do not establish audible singing quality.

OpenUtau application version and USTX schema version are separate. Verse writes
USTX 0.6. A consumer supporting USTX 0.9 rejects a project containing the newer
0.10 `MaskedCurve` expression type, even when its application label is 0.1.569.
Recover such an edited project into a new copy only after auditing every newer
field and reference. Empty masked curves and unused descriptors can be removed
with a receipt; active curves, selected expressions, unknown fields and references
must be refused. Keep the original edited project, manual work and verified audio.
