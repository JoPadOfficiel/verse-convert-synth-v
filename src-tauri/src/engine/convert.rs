//! Evidence-only projection of the musical IR onto singable vocal material.
//! Decides *what* the source asks to be sung and hands it to a target as
//! `projection::ProjectedProject`, in source-exact IR ticks. Originally a 1:1
//! port of kar2svp_core.py, whose Synthesizer V output remains the contract.
use crate::engine::midi::{
    self, Kind, LineBreak, Lyric, Midi, MidiTextProfile, NoteOn, SourceTopology, TimeBase, Track,
    TrackRoleHint,
};
use crate::engine::projection::{
    NoteEvidence, NoteOrigin, ProjectedLyric, ProjectedMeter, ProjectedNote, ProjectedProject,
    ProjectedTempo, ProjectedTrack,
};
use crate::engine::target::{ExportTarget, PronunciationProfile};
#[path = "continuity.rs"]
mod continuity;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SourceRole {
    Vocal,
    Instrumental,
    Percussion,
    Mixed,
    LyricsOnly,
    Metadata,
    Ambiguous,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LyricStatusState {
    SourceOwned,
    ExplicitEmpty,
    MetadataOnly,
    None,
    Ambiguous,
    Unsupported,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricStatus {
    pub state: LyricStatusState,
    pub source_text_count: usize,
    pub projected_text_count: usize,
    pub explicit_empty_count: usize,
    pub continuation_count: usize,
    pub unsupported_count: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ExportRepresentation {
    VocalNotes,
    ReferenceMixMember,
    VocalNotesAndReferenceMix,
    SourceOnly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DiagnosticSeverity {
    Info,
    Warning,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostic {
    pub code: String,
    pub severity: DiagnosticSeverity,
    pub message: String,
    pub source_id: Option<String>,
}

#[derive(Clone, Debug)]
pub struct TrackReport {
    pub id: usize, // stable track identifier (original order), used for overrides
    pub source_id: String,
    pub track: String,
    pub notes: usize,
    /// Compatibility summary for older callers. New UI code uses
    /// `source_role` and `export_representation`, which deliberately separate
    /// source evidence from a user-selected vocal projection.
    pub role: String,
    pub placed: usize,
    pub source_role: SourceRole,
    pub lyric_status: LyricStatus,
    pub export_representation: ExportRepresentation,
    pub requires_voice_assignment: bool,
    pub warnings: Vec<Diagnostic>,
}

#[derive(Clone, Debug)]
pub struct ConvertOutcome {
    pub(crate) engine_inputs: Option<String>,
    pub pronunciation_words: Vec<crate::pronunciation::source_map::Word>,
    pub ok: bool,
    pub msg: Option<String>,
    /// The target-neutral projection, in source-exact IR ticks. An export
    /// target turns this into its own file shape; the converter never does.
    pub svp: Option<ProjectedProject>,
    pub topology: SourceTopology,
    /// Source-level diagnostics without an asserted musical-track owner.
    pub source_warnings: Vec<Diagnostic>,
    pub tracks: Vec<TrackReport>,
    pub n_tracks: usize,
    pub placed: usize,
    /// Whether a complete preservation bundle can be written for this source.
    ///
    /// A bundle carries the requested target's own project, so this follows that
    /// target: the webview asks one question and never has to re-derive which
    /// format's rules apply to the bundle.
    pub bundle_ready: bool,
    pub projection: ProjectionEvidence,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProjectionEvidence {
    /// IDs use the exact namespace consumed by the preservation ledger:
    /// `track:…`, `event:…`, `note:…`, and `lyric:…`.
    pub source_ids: BTreeSet<String>,
    /// Editable expression is a mapped target policy, never `ProjectedExact`.
    /// Kept separate so a source snapshot/stem cannot imply an active curve.
    pub performance_mapped: BTreeMap<String, String>,
    pub performance_unmapped: BTreeMap<String, String>,
    pub performance_spans: Vec<crate::engine::performance::PerformanceReference>,
    pub performance_refs: BTreeMap<String, Vec<usize>>,
    /// Independent final note ownership, built before reading mapped span IDs.
    pub intensity_note_owners: Vec<crate::engine::projection::IntensityNoteProjection>,
}

pub(crate) fn note_instance_id(
    track_id: &str,
    source: &midi::NoteSource,
    note_on_order: u32,
) -> String {
    format!(
        "note:{track_id}:{}:occurrence:{}:event:{note_on_order}",
        source.id, source.occurrence
    )
}

pub(crate) fn attached_lyric_instance_id(
    lyric: &Lyric,
    source: &midi::NoteSource,
    note_on_order: u32,
) -> String {
    format!(
        "lyric:{}:occurrence:{}:note-event:{note_on_order}",
        lyric.id, source.occurrence
    )
}

pub(crate) fn standalone_lyric_instance_id(lyric: &Lyric, track_id: &str, order: u32) -> String {
    format!("lyric:{}:event:{track_id}:{order}", lyric.id)
}

#[derive(Clone, Debug)]
pub(crate) struct SourceNote {
    pub(crate) onset: u32,
    pub(crate) duration: u32,
    pub(crate) pitch: Option<u8>,
    pub(crate) source_order: u32,
    pub(crate) end_order: u32,
    pub(crate) source: midi::NoteSource,
    pub(crate) lyrics: Vec<Lyric>,
}

impl SourceNote {
    pub(crate) fn allows_vocal(&self) -> bool {
        self.source.instrument_role.allows_vocal() && self.source.unpitched.is_none()
    }

    fn projectable(&self) -> bool {
        self.allows_vocal() && self.pitch.is_some() && self.duration > 0
    }
}

/// Native MIDI notes are paired FIFO by `(channel, key)`. XML adapters also
/// supply an exact source ID so overlapping same-key voices close correctly.
pub(crate) fn extract_notes(track: &Track) -> Vec<SourceNote> {
    let mut active: HashMap<String, (u32, u32, NoteOn)> = HashMap::new();
    let mut by_key: HashMap<(Option<u8>, Option<u8>), Vec<String>> = HashMap::new();
    let mut out = Vec::new();
    for event in &track.events {
        match &event.kind {
            Kind::NoteOn(note) if note.velocity == Some(0) => {
                close_fifo_note(
                    &mut active,
                    &mut by_key,
                    note.channel,
                    note.key,
                    event.tick,
                    event.order,
                    &mut out,
                );
            }
            Kind::NoteOn(note) => {
                let id = note.source.id.clone();
                let mut owned = note.clone();
                owned.source.instrument_role = track.note_instrument_role(note);
                active.insert(id.clone(), (event.tick, event.order, owned));
                by_key.entry((note.channel, note.key)).or_default().push(id);
            }
            Kind::NoteOff(note) => {
                if let Some(source_id) = &note.source_id {
                    if let Some((onset, source_order, start)) = active.remove(source_id) {
                        if let Some(ids) = by_key.get_mut(&(note.channel, note.key)) {
                            ids.retain(|id| id != source_id);
                        }
                        finish_note(
                            onset,
                            source_order,
                            start,
                            event.tick,
                            event.order,
                            &mut out,
                        );
                    }
                } else {
                    close_fifo_note(
                        &mut active,
                        &mut by_key,
                        note.channel,
                        note.key,
                        event.tick,
                        event.order,
                        &mut out,
                    );
                }
            }
            _ => {}
        }
    }
    out.sort_by_key(|note| (note.onset, note.source_order, note.pitch));
    out
}

fn close_fifo_note(
    active: &mut HashMap<String, (u32, u32, NoteOn)>,
    by_key: &mut HashMap<(Option<u8>, Option<u8>), Vec<String>>,
    channel: Option<u8>,
    key: Option<u8>,
    end: u32,
    end_order: u32,
    out: &mut Vec<SourceNote>,
) {
    let Some(ids) = by_key.get_mut(&(channel, key)) else {
        return;
    };
    while !ids.is_empty() {
        let id = ids.remove(0);
        if let Some((onset, source_order, start)) = active.remove(&id) {
            finish_note(onset, source_order, start, end, end_order, out);
            break;
        }
    }
}

fn finish_note(
    onset: u32,
    source_order: u32,
    start: NoteOn,
    end: u32,
    end_order: u32,
    out: &mut Vec<SourceNote>,
) {
    if end >= onset {
        out.push(SourceNote {
            onset,
            duration: end - onset,
            pitch: start.key,
            source_order,
            end_order,
            source: start.source,
            lyrics: start.lyrics,
        });
    }
}

#[derive(Clone, Debug)]
struct TimedLyric {
    track_id: String,
    tick: u32,
    order: u32,
    lyric: Lyric,
    origin: TimedLyricOrigin,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TimedLyricOrigin {
    MidiLyric,
    KaraokeText,
}

pub(crate) fn karaoke_text_lyric(
    track_id: &str,
    tick: u32,
    order: u32,
    text: &midi::TextEvent,
) -> Option<Lyric> {
    let raw = text.text.as_str();
    if midi::is_soft_karaoke_text_control(raw) {
        return None;
    }
    let (line_break, value) = if let Some(rest) = raw.strip_prefix('\\') {
        (Some(LineBreak::Paragraph), rest)
    } else if let Some(rest) = raw.strip_prefix('/') {
        (Some(LineBreak::Line), rest)
    } else {
        (None, raw)
    };
    let mut lyric = Lyric::text(format!("{track_id}-text-{tick}-{order}"), value.to_string());
    lyric.raw = raw.to_string();
    lyric.raw_bytes = text.raw.clone();
    lyric.line_break = line_break;
    Some(lyric)
}

/// The one encoding a track's own words are read from, when it states two.
///
/// A Soft Karaoke exporter may add a Lyric meta event carrying the same words a
/// track already states as Text, so one track can hold both and every syllable
/// would be counted twice — a file reporting twice the words it holds, and a
/// project singing all of them still reading as having dropped half.
///
/// The Lyric meta event is the one read. It is the event the MIDI standard
/// defines for words, while Text is generic and a track qualifies as karaoke on
/// a line control and two payloads — which a pair of section markers satisfies.
/// Preferring Text there sang `Chorus` and left seven of eight real words out.
/// Where both carry the song, they carry it identically and the choice costs
/// nothing. Reported under [`TWO_LYRIC_ENCODINGS`].
fn own_lyric_tokens(tokens: &[TimedLyric]) -> Vec<&TimedLyric> {
    let karaoke_text = tokens
        .iter()
        .any(|token| token.origin == TimedLyricOrigin::KaraokeText);
    let midi_lyric = tokens
        .iter()
        .any(|token| token.origin == TimedLyricOrigin::MidiLyric);
    tokens
        .iter()
        .filter(|token| {
            !(karaoke_text && midi_lyric) || token.origin == TimedLyricOrigin::MidiLyric
        })
        .collect()
}

/// Whether a track states its own words twice, once in each MIDI encoding.
fn states_two_lyric_encodings(tokens: &[TimedLyric]) -> bool {
    tokens
        .iter()
        .any(|token| token.origin == TimedLyricOrigin::KaraokeText)
        && tokens
            .iter()
            .any(|token| token.origin == TimedLyricOrigin::MidiLyric)
}

/// Reported when one track writes its words in both MIDI lyric encodings.
pub const TWO_LYRIC_ENCODINGS: &str = "TWO_LYRIC_ENCODINGS";

/// Generic MIDI Text is metadata. It is considered lyric material only under
/// evidence carried by this exact track.
fn track_tokens(track: &Track) -> Vec<TimedLyric> {
    let mut tokens = Vec::new();
    for event in &track.events {
        let (lyric, origin) = match &event.kind {
            Kind::Lyrics(lyric) if !midi::is_midi_lyric_line_break(&lyric.raw) => {
                (Some(lyric.clone()), TimedLyricOrigin::MidiLyric)
            }
            Kind::Text(text) if track.text_profile == MidiTextProfile::KaraokeLyrics => (
                karaoke_text_lyric(&track.id, event.tick, event.order, text),
                TimedLyricOrigin::KaraokeText,
            ),
            _ => (None, TimedLyricOrigin::MidiLyric),
        };
        if let Some(lyric) = lyric {
            tokens.push(TimedLyric {
                track_id: track.id.clone(),
                tick: event.tick,
                order: event.order,
                lyric,
                origin,
            });
        }
    }
    tokens.sort_by_key(|token| (token.tick, token.order));
    tokens
}

/// Tempo in IR ticks. Every event is carried in discovery order with duplicates
/// intact, because a target validates each one in that order before collapsing
/// the map, and that order decides which event a refusal names. Deduplicating by
/// tick is the same decision as deduplicating by a target position — the
/// conversion is strictly increasing — so the surviving entry and its evidence ID
/// are unchanged either way.
fn read_tempo(midi: &Midi) -> (Vec<ProjectedTempo>, BTreeSet<String>) {
    let mut seen: BTreeMap<u32, (f64, String, String, usize)> = BTreeMap::new();
    let mut discovered = 0usize;
    for track in &midi.tracks {
        for event in &track.events {
            if let Kind::Tempo(us) = event.kind {
                if us > 0 {
                    let bpm = (60_000_000.0 / us as f64 * 1e6).round() / 1e6;
                    let evidence = format!("event:{}:{}", track.id, event.order);
                    let source = format!("{}:{}", track.id, event.order);
                    match seen.entry(event.tick) {
                        // A later event at the same tick takes effect and owns
                        // the evidence, but the refusal keeps naming the first
                        // event at that tick and its place in discovery order,
                        // because that is the event the source revealed first.
                        std::collections::btree_map::Entry::Occupied(mut slot) => {
                            let held = slot.get_mut();
                            held.0 = bpm;
                            held.1 = evidence;
                        }
                        std::collections::btree_map::Entry::Vacant(slot) => {
                            slot.insert((bpm, evidence, source, discovered));
                            discovered += 1;
                        }
                    }
                }
            }
        }
    }
    if seen.is_empty() {
        return (
            vec![ProjectedTempo {
                tick: 0,
                bpm: 120.0,
                source: None,
                discovery_index: 0,
            }],
            BTreeSet::new(),
        );
    }
    // A source whose first tempo event is after the start plays at 120 until it
    // states otherwise — the same default this function already applies to a
    // source stating no tempo at all, so nothing new is claimed. Stating it is
    // not optional: `TimeAxis.BuildSegments` throws "First tempo must be at tick
    // 0." and OpenUtau then refuses to open the file, while Synthesizer V leaves
    // the opening bars at its own default. Discovered last so every stated event
    // keeps the place a refusal names it by; tick 0 is exact in both targets and
    // can never be the event that refuses.
    if let std::collections::btree_map::Entry::Vacant(slot) = seen.entry(0) {
        slot.insert((120.0, String::new(), String::new(), discovered));
    }
    let evidence = seen
        .values()
        .filter(|(_, id, _, _)| !id.is_empty())
        .map(|(_, id, _, _)| id.clone())
        .collect();
    let tempo = seen
        .into_iter()
        .map(|(tick, (bpm, _, source, discovery_index))| ProjectedTempo {
            tick,
            bpm,
            // `None` states that the source named no event here, which is what
            // the implied opening tempo is.
            source: (!source.is_empty()).then_some(source),
            discovery_index,
        })
        .collect();
    (tempo, evidence)
}

/// Meter is already target-neutral: it is stated as a bar index, which is what
/// every target's time-signature list wants, so no arithmetic converts it and a
/// change inside a bar is rejected here rather than rounded anywhere.
fn read_meter(
    midi: &Midi,
    ticks_per_beat: u16,
) -> Result<(Vec<ProjectedMeter>, BTreeSet<String>), String> {
    if ticks_per_beat == 0 {
        return Err("MIDI PPQ division must be non-zero".into());
    }
    let mut changes = BTreeMap::new();
    for track in &midi.tracks {
        for event in &track.events {
            if let Kind::TimeSig { num, den, .. } = event.kind {
                changes.insert(
                    event.tick,
                    (
                        num,
                        den,
                        Some(format!("event:{}:{}", track.id, event.order)),
                    ),
                );
            }
        }
    }
    changes.entry(0).or_insert((4, 4, None));
    let mut out = Vec::with_capacity(changes.len());
    let mut evidence = BTreeSet::new();
    let mut previous_tick = 0u32;
    let mut previous_meter = (4u8, 4u16);
    let mut measure_index = 0u64;
    for (tick, (num, den, source_id)) in changes {
        if num == 0 || den == 0 {
            return Err(format!(
                "invalid time signature {num}/{den} at MIDI tick {tick}"
            ));
        }
        let delta = u64::from(tick.saturating_sub(previous_tick));
        let bar_numerator = u128::from(ticks_per_beat) * 4 * u128::from(previous_meter.0);
        let elapsed_numerator = u128::from(delta) * u128::from(previous_meter.1);
        if elapsed_numerator % bar_numerator != 0 {
            let source = source_id
                .as_deref()
                .map(|id| format!(" ({id})"))
                .unwrap_or_default();
            return Err(format!(
                "time signature change at MIDI tick {tick}{source} falls inside a \
                 {}/{} measure; Synthesizer V meter changes require a measure boundary",
                previous_meter.0, previous_meter.1
            ));
        }
        let elapsed_measures = u64::try_from(elapsed_numerator / bar_numerator)
            .map_err(|_| "MIDI meter position exceeds the supported range".to_string())?;
        measure_index = measure_index
            .checked_add(elapsed_measures)
            .ok_or_else(|| "MIDI meter position exceeds the supported range".to_string())?;
        let index = u32::try_from(measure_index)
            .map_err(|_| "MIDI meter position exceeds the supported range".to_string())?;
        out.push(ProjectedMeter {
            bar_index: index,
            numerator: u32::from(num),
            denominator: u32::from(den),
        });
        if let Some(source_id) = source_id {
            evidence.insert(source_id);
        }
        previous_tick = tick;
        previous_meter = (num, den);
    }
    Ok((out, evidence))
}

/// Picks the lyric a note sings. `lanes` is indexed by repeat pass: a single
/// entry pins one lane for the whole track, while several entries mean verse N
/// is sung on pass N, which is what a score with stacked verses under one
/// melody actually notates. A pass beyond the last verse reuses the last one.
/// Source note ids that the playback order reaches more than once, so a note
/// can tell whether another pass will sing it again.
fn replayed_note_ids(notes: &[SourceNote]) -> BTreeSet<&str> {
    let mut seen: HashMap<&str, usize> = HashMap::new();
    for note in notes {
        *seen.entry(note.source.id.as_str()).or_default() += 1;
    }
    seen.into_iter()
        .filter(|(_, count)| *count > 1)
        .map(|(id, _)| id)
        .collect()
}

/// Every `(measure, lane)` pair on which some note carries an actual word. A
/// verse is written under the passage it belongs to, so a lane absent from a
/// whole measure has nothing to say there and the text written under that
/// measure is common to every pass — a refrain notated once. A lane that does
/// sing elsewhere in the same measure is a real alternative, and its silence on
/// one note is the verses dividing a word into different syllables.
fn lane_words_by_measure(notes: &[SourceNote]) -> BTreeSet<(u32, &str)> {
    let mut lanes: BTreeSet<_> = notes
        .iter()
        .filter_map(|note| Some((note.source.measure?, note)))
        .flat_map(|(measure, note)| word_lanes(note).map(move |lane| (measure, lane)))
        .collect();
    // A shared refrain can move to another printed row at a pickup after
    // a rest. Both sides of the break belong to every pass when the row
    // change is confirmed by the surrounding bars and a bound word.
    let shared: BTreeSet<_> = notes
        .windows(4)
        .filter_map(|window| {
            let measure = shared_refrain_transition(window)?;
            let only_one_lane = |bar| {
                lanes
                    .range((bar, "")..)
                    .take_while(|(m, _)| *m == bar)
                    .take(2)
                    .count()
                    == 1
            };
            (only_one_lane(measure - 1) && only_one_lane(measure + 1)).then_some(measure)
        })
        .collect();
    lanes.retain(|(measure, _)| !shared.contains(measure));
    lanes
}

fn shared_refrain_transition(window: &[SourceNote]) -> Option<u32> {
    let [before, ending, pickup, tail] = window else {
        return None;
    };
    let measure = ending.source.measure?;
    if pickup.source.measure != Some(measure)
        || before.source.measure?.checked_add(1)? != measure
        || tail.source.measure? != measure.checked_add(1)?
        || ending.onset.checked_add(ending.duration)? >= pickup.onset
        || pickup.onset.checked_add(pickup.duration)? != tail.onset
        || before.onset.checked_add(before.duration)? != ending.onset
        || window.iter().any(|note| {
            !note.projectable()
                || note.source.occurrence != ending.source.occurrence
                || note.source.part_id != ending.source.part_id
                || note.source.staff_id != ending.source.staff_id
                || note.source.voice != ending.source.voice
                || note.source.continuity.as_ref().map(|c| c.playback_segment)
                    != ending
                        .source
                        .continuity
                        .as_ref()
                        .map(|c| c.playback_segment)
        })
    {
        return None;
    }
    fn single_row(note: &SourceNote) -> Option<&Lyric> {
        let [lyric] = note.lyrics.as_slice() else {
            return None;
        };
        (lyric.verse_from_score
            && lyric.time_only.is_empty()
            && lyric.extension.is_none()
            && lyric.extend_ticks.is_none()
            && matches!(&lyric.state, midi::LyricState::Text(text) if !text.trim().is_empty()))
        .then_some(lyric)
    }
    let left = single_row(before)?;
    let last = single_row(ending)?;
    let head = single_row(pickup)?;
    let right = single_row(tail)?;
    (left.lane == last.lane
        && left.verse == last.verse
        && last.lane != head.lane
        && head.lane == right.lane
        && head.verse == right.verse
        && !continues_to_next(left)
        && !is_continuation_fragment(last)
        && !continues_to_next(last)
        && head.syllabic == Some(midi::Syllabic::Begin)
        && right.syllabic == Some(midi::Syllabic::End))
    .then_some(measure)
}

/// The lanes writing an actual word on this note. An empty or placeholder entry
/// spells nothing, so it claims no instant and competes for none.
fn word_lanes(note: &SourceNote) -> impl Iterator<Item = &str> {
    note.lyrics
        .iter()
        .filter(move |_| note.allows_vocal())
        .filter(
            |lyric| matches!(&lyric.state, midi::LyricState::Text(text) if !text.trim().is_empty()),
        )
        .map(|lyric| lyric.lane.as_str())
}

fn blank_lyric(lyric: &Lyric) -> bool {
    matches!(&lyric.state, midi::LyricState::ExplicitEmpty)
        || matches!(&lyric.state, midi::LyricState::Text(text) if text.trim().is_empty())
}

/// One source row and one playback priority class, shared by selection and
/// diagnostics. Different time-only lists can be eligible on the same pass.
fn eligible_attached_lyrics<'a>(note: &'a SourceNote, lane: &str) -> Vec<&'a Lyric> {
    if !note.allows_vocal() {
        return Vec::new();
    }
    let playback = note.source.occurrence + 1;
    let specific = note
        .lyrics
        .iter()
        .any(|lyric| lyric.lane == lane && lyric.time_only.contains(&playback));
    note.lyrics
        .iter()
        .filter(move |lyric| {
            lyric.lane == lane
                && if specific {
                    lyric.time_only.contains(&playback)
                } else {
                    lyric.time_only.is_empty()
                }
        })
        .collect()
}

fn pick_attached_lyric<'a>(
    note: &'a SourceNote,
    lane: &str,
    profile: PronunciationProfile,
) -> Option<&'a Lyric> {
    let mut eligible = eligible_attached_lyrics(note, lane).into_iter();
    let first = eligible.next()?;
    if profile != PronunciationProfile::Default && blank_lyric(first) {
        eligible.find(|lyric| !blank_lyric(lyric)).or(Some(first))
    } else {
        Some(first)
    }
}

fn is_continuation_fragment(lyric: &Lyric) -> bool {
    match &lyric.state {
        midi::LyricState::Continuation => true,
        midi::LyricState::Text(text) => match lyric.syllabic {
            Some(midi::Syllabic::Middle | midi::Syllabic::End) => true,
            None => crate::engine::syllable::hyphen_markers(text).0,
            _ => false,
        },
        _ => false,
    }
}

#[derive(PartialEq, Eq)]
struct LyricOwnerDomain {
    part: Option<String>,
    staff: Option<String>,
    voice: Option<String>,
    occurrence: u32,
    playback_segment: Option<u32>,
}

struct ActiveLyricWord {
    lane: String,
    verse: u32,
    next_onset: u32,
}

#[derive(Default)]
struct ActiveLyricWordState {
    active: Option<ActiveLyricWord>,
    domain: Option<LyricOwnerDomain>,
    skipped: BTreeSet<(String, u32)>,
}

fn continues_to_next(lyric: &Lyric) -> bool {
    let midi::LyricState::Text(text) = &lyric.state else {
        return false;
    };
    match lyric.syllabic {
        Some(midi::Syllabic::Begin | midi::Syllabic::Middle) => true,
        Some(midi::Syllabic::End | midi::Syllabic::Single) => false,
        None => crate::engine::syllable::hyphen_markers(text).1,
    }
}

impl ActiveLyricWordState {
    fn enter_domain(&mut self, note: &SourceNote) {
        let domain = LyricOwnerDomain {
            part: note.source.part_id.clone(),
            staff: note.source.staff_id.clone(),
            voice: note.source.voice.clone(),
            occurrence: note.source.occurrence,
            playback_segment: note.source.continuity.as_ref().map(|c| c.playback_segment),
        };
        if self.domain.as_ref() != Some(&domain) {
            self.active = None;
            self.skipped.clear();
            self.domain = Some(domain);
        }
    }

    fn can_continue(&self, note: &SourceNote, lyric: &Lyric) -> bool {
        self.active.as_ref().is_some_and(|active| {
            active.lane == lyric.lane
                && active.verse == lyric.verse
                && (active.next_onset == note.onset
                    || (active.next_onset < note.onset
                        && matches!(
                            lyric.syllabic,
                            Some(midi::Syllabic::Middle | midi::Syllabic::End)
                        )))
        })
    }

    fn update(&mut self, note: &SourceNote, selected: Option<&Lyric>) {
        // A shared passage can contain incomplete notation. Suppress a borrowed
        // text fragment only when its own row actually lost the preceding head.
        // Untexted notes neither close a written word nor become inferred holds.
        for lyric in &note.lyrics {
            let row = (lyric.lane.clone(), lyric.verse);
            let selected_row = selected.is_some_and(|selected| {
                selected.lane == lyric.lane && selected.verse == lyric.verse
            });
            let playback_excluded = !lyric.time_only.is_empty()
                && !lyric.time_only.contains(&(note.source.occurrence + 1));
            if playback_excluded {
                // A hidden Begin/Middle still owns its later tail on this pass.
                if matches!(lyric.state, midi::LyricState::Text(_))
                    && continues_to_next(lyric)
                    && !selected_row
                {
                    self.skipped.insert(row);
                }
                continue;
            }
            if matches!(lyric.state, midi::LyricState::Text(_)) {
                if continues_to_next(lyric) && !selected_row {
                    self.skipped.insert(row);
                } else {
                    self.skipped.remove(&row);
                }
            }
        }
        if self
            .active
            .as_ref()
            .is_some_and(|active| self.skipped.contains(&(active.lane.clone(), active.verse)))
        {
            self.active = None;
        }
        let Some(lyric) = selected else { return };
        let open = continues_to_next(lyric)
            || (lyric.state == midi::LyricState::Continuation && self.can_continue(note, lyric));
        self.active = open.then(|| ActiveLyricWord {
            lane: lyric.lane.clone(),
            verse: lyric.verse,
            next_onset: note.onset.saturating_add(note.duration),
        });
    }
}

fn conflicting_lyric(lyric: &Lyric, selected: &Lyric) -> bool {
    !blank_lyric(lyric)
        && (lyric.state != selected.state
            || lyric.syllabic != selected.syllabic
            || lyric.verse != selected.verse
            || lyric.extension != selected.extension
            || lyric.extend_ticks != selected.extend_ticks
            || lyric.extend_fraction != selected.extend_fraction)
}

fn duplicate_lyric_diagnostics(
    note: &SourceNote,
    selected: &Lyric,
    id: &str,
    profile: PronunciationProfile,
) -> Vec<Diagnostic> {
    let (blank_code, conflict_code) = match profile {
        PronunciationProfile::Default => return Vec::new(),
        PronunciationProfile::FrenchMillefeuille => (
            "FRENCH_DUPLICATE_BLANK_RESOLVED",
            "FRENCH_DUPLICATE_LYRIC_CONFLICT",
        ),
        PronunciationProfile::EnglishArpabet => (
            "ENGLISH_DUPLICATE_BLANK_RESOLVED",
            "ENGLISH_DUPLICATE_LYRIC_CONFLICT",
        ),
        PronunciationProfile::SpanishDiffSinger => (
            "SPANISH_DUPLICATE_BLANK_RESOLVED",
            "SPANISH_DUPLICATE_LYRIC_CONFLICT",
        ),
        PronunciationProfile::PortugueseDiffSinger => (
            "PORTUGUESE_DUPLICATE_BLANK_RESOLVED",
            "PORTUGUESE_DUPLICATE_LYRIC_CONFLICT",
        ),
        PronunciationProfile::GermanDiffSinger => (
            "GERMAN_DUPLICATE_BLANK_RESOLVED",
            "GERMAN_DUPLICATE_LYRIC_CONFLICT",
        ),
        PronunciationProfile::Automatic => (
            "AUTOMATIC_DUPLICATE_BLANK_RESOLVED",
            "AUTOMATIC_DUPLICATE_LYRIC_CONFLICT",
        ),
    };
    let candidates = eligible_attached_lyrics(note, &selected.lane);
    let mut diagnostics = Vec::new();
    if !blank_lyric(selected) && candidates.iter().any(|lyric| blank_lyric(lyric)) {
        diagnostics.push(report_warning(blank_code, DiagnosticSeverity::Info,
            "Selected the first nonblank lyric among same-lane playback-eligible duplicates; all original lyric records remain in the preserved source.", id));
    }
    if candidates
        .iter()
        .any(|lyric| conflicting_lyric(lyric, selected))
    {
        diagnostics.push(report_warning(conflict_code, DiagnosticSeverity::Warning,
            "Conflicting nonblank lyrics in the same source row are eligible for this playback; original priority is retained and all records remain in the preserved source.", id));
    }
    diagnostics
}

#[cfg(test)]
fn selected_attached_lyric<'a>(
    note: &'a SourceNote,
    lanes: &[String],
    replayed: &BTreeSet<&str>,
    lane_words: &BTreeSet<(u32, &str)>,
    profile: PronunciationProfile,
) -> Option<&'a Lyric> {
    selected_attached_lyric_with_state(
        note,
        lanes,
        replayed,
        lane_words,
        profile,
        &mut ActiveLyricWordState::default(),
    )
}

fn selected_attached_lyric_with_state<'a>(
    note: &'a SourceNote,
    lanes: &[String],
    replayed: &BTreeSet<&str>,
    lane_words: &BTreeSet<(u32, &str)>,
    profile: PronunciationProfile,
    active_word: &mut ActiveLyricWordState,
) -> Option<&'a Lyric> {
    active_word.enter_domain(note);
    let pick = |lane: &String| pick_attached_lyric(note, lane, profile);
    let this_pass = usize::try_from(note.source.occurrence)
        .ok()
        .and_then(|pass| lanes.get(pass))
        .or_else(|| lanes.last())?;
    // A row's own selected lyric remains source-authoritative even when its
    // partner lies beyond a Volta. The owner check below applies only when a
    // different row is borrowed as common refrain text.
    let direct = pick(this_pass);
    // This pass's verse says nothing here. Sing what the score does write only
    // when doing so cannot steal another pass's verse:
    //   - the playback order reaches this note once, so every stacked verse
    //     lands on that single instant and the other verses are the only text
    //     there is — verse markers and pickup syllables are commonly written on
    //     a later verse alone, exactly at such a spot;
    //   - or this pass's verse is absent from the whole measure, so the text
    //     written there is common to every pass. A refrain under a repeated
    //     passage is notated once and sung on every pass; dropping it would
    //     silence the passage instead of repeating it.
    // Otherwise the verse does sing in this measure and its silence on this
    // note is deliberate: the verses divide the word differently, and the
    // neighbouring verse belongs to its own pass, never to this one.
    let verse_is_silent_here = note
        .source
        .measure
        .is_some_and(|measure| !lane_words.contains(&(measure, this_pass.as_str())));
    let carried_word_tail = lanes.iter().find_map(|lane| {
        pick(lane).filter(|lyric| {
            is_continuation_fragment(lyric) && active_word.can_continue(note, lyric)
        })
    });
    let selected = direct.or(carried_word_tail).or_else(|| {
        if lanes.len() > 1 && (!replayed.contains(note.source.id.as_str()) || verse_is_silent_here)
        {
            // Unpaired written text in a common measure is still source
            // material. An actual continuation always requires its owner.
            return lanes.iter().find_map(|lane| {
                pick(lane).filter(|lyric| {
                    !is_continuation_fragment(lyric)
                        || active_word.can_continue(note, lyric)
                        || (matches!(&lyric.state, midi::LyricState::Text(text) if !text.trim().is_empty())
                            && !active_word
                                .skipped
                                .contains(&(lyric.lane.clone(), lyric.verse)))
                })
            });
        }
        None
    });
    active_word.update(note, selected);
    selected
}

type FrenchSourceKey = (String, u32, String);

fn projected_french_source_key(note: &ProjectedNote) -> Option<FrenchSourceKey> {
    let evidence = note.source_evidence.as_ref()?;
    let origin = evidence.origin.as_ref()?;
    let lyric = crate::engine::target::lexical::source(&note.lyric)?;
    Some((
        origin.track_id.clone(),
        origin.note_on_order,
        lyric.id.clone(),
    ))
}

/// Recover pronunciation context lost when adapters separate chord members.
/// The map can only annotate an already selected original lyric; it cannot
/// change lyric selection, lane membership, or the source objects themselves.
fn french_source_context(
    midi: &Midi,
    notes_by_track: &[Vec<SourceNote>],
    allowed: Option<&BTreeSet<FrenchSourceKey>>,
    routed: Option<&BTreeSet<FrenchSourceKey>>,
    predictor: Option<&dyn crate::engine::lectura::LiaisonPredictor>,
    lookup_warnings: &mut Vec<Diagnostic>,
) -> HashMap<FrenchSourceKey, String> {
    type Domain = (String, String, String, u32, Option<u32>);
    type Entry<'a> = (usize, &'a SourceNote);
    let mut domains: BTreeMap<Domain, Vec<Entry<'_>>> = BTreeMap::new();
    for (track, notes) in notes_by_track.iter().enumerate() {
        for note in notes {
            let (Some(part), Some(staff), Some(voice)) = (
                &note.source.part_id,
                &note.source.staff_id,
                &note.source.voice,
            ) else {
                continue;
            };
            // Every source note supplies chronology, even with no lyric in this
            // verse. Silence cannot hide a competing attack or sustained note.
            domains
                .entry((
                    part.clone(),
                    staff.clone(),
                    voice.clone(),
                    note.source.occurrence,
                    note.source.continuity.as_ref().map(|c| c.playback_segment),
                ))
                .or_default()
                .push((track, note));
        }
    }
    let mut result = HashMap::new();
    for domain in domains.into_values() {
        if domain.iter().map(|e| e.0).collect::<BTreeSet<_>>().len() < 2 {
            continue;
        }
        let rows: BTreeSet<_> = domain
            .iter()
            .flat_map(|(_, n)| &n.lyrics)
            .map(|l| (l.lane.clone(), l.verse))
            .collect();
        for (row, verse) in rows {
            let mut onsets =
                BTreeMap::<u32, Vec<(usize, &SourceNote, Option<&Lyric>, bool)>>::new();
            for &(track, note) in &domain {
                let selected =
                    pick_attached_lyric(note, &row, PronunciationProfile::FrenchMillefeuille)
                        .filter(|lyric| {
                            allowed.is_none_or(|allowed| {
                                allowed.contains(&(
                                    midi.tracks[track].id.clone(),
                                    note.source_order,
                                    lyric.id.clone(),
                                ))
                            })
                        });
                let conflict = selected.is_some_and(|selected| {
                    eligible_attached_lyrics(note, &row)
                        .iter()
                        .any(|other| conflicting_lyric(other, selected))
                });
                onsets.entry(note.onset).or_default().push((
                    track,
                    note,
                    selected.filter(|l| l.verse == verse && !blank_lyric(l)),
                    conflict,
                ));
            }
            let groups: Vec<_> = onsets.into_values().collect();
            let mut notes: Vec<_> = groups
                .iter()
                .map(|entries| {
                    let (_, first, lyric, _) = entries
                        .iter()
                        .find(|e| e.2.is_some())
                        .unwrap_or(&entries[0]);
                    // Untexted members of the identical written chord are harmless,
                    // but never acquire lyric ownership. Missing/different chord IDs
                    // and competing nonblank records cannot establish a copy.
                    let unambiguous = entries.iter().all(|(_, note, other, conflict)| {
                        !conflict
                            && (entries.len() == 1
                                || (first.source.chord_id.is_some()
                                    && note.source.chord_id == first.source.chord_id
                                    && note.duration == first.duration
                                    && other.is_none_or(|other| Some(other) == *lyric)))
                    });
                    ProjectedNote {
                        performance: None,
                        pronunciation_language: allowed
                            .filter(|_| predictor.is_some())
                            .map(|_| crate::engine::projection::PronunciationLanguage::French),
                        source_evidence: None,
                        onset_ticks: first.onset,
                        duration_ticks: first.duration,
                        pitch: first.pitch.unwrap_or(60),
                        lyric: if unambiguous && first.pitch.is_some() && first.duration > 0 {
                            lyric.map_or(ProjectedLyric::Absent, |l| {
                                ProjectedLyric::Source(Box::new(l.clone()))
                            })
                        } else {
                            ProjectedLyric::Absent
                        },
                    }
                })
                .collect();
            let mut latest_end = 0u64;
            for (index, entries) in groups.iter().enumerate() {
                let onset = u64::from(notes[index].onset_ticks);
                let end = entries
                    .iter()
                    .map(|(_, n, _, _)| u64::from(n.onset) + u64::from(n.duration))
                    .max()
                    .unwrap();
                if latest_end > onset
                    || notes
                        .get(index + 1)
                        .is_some_and(|next| end > u64::from(next.onset_ticks))
                {
                    // Mask before evaluating pronunciation, including liaison
                    // from a preceding word whose geometry is ambiguous.
                    notes[index].lyric = ProjectedLyric::Absent;
                }
                latest_end = latest_end.max(end);
            }
            let written_groups: BTreeSet<_> = crate::engine::target::written::matches(&notes)
                .into_iter()
                .map(|group| group.members)
                .collect();
            let mut readings: Vec<_> = crate::engine::target::french::contextual_readings(&notes)
                .into_iter()
                .filter(|reading| {
                    !(reading.windows(2).any(|pair| {
                        pair[0].0 + 1 != pair[1].0
                            || !crate::engine::syllable::touches(
                                &notes[pair[0].0],
                                &notes[pair[1].0],
                            )
                    }) || reading
                        .iter()
                        .flat_map(|(index, _)| &groups[*index])
                        .filter(|e| e.2.is_some())
                        .map(|e| e.0)
                        .collect::<BTreeSet<_>>()
                        .len()
                        < 2)
                })
                .collect();
            let attested: BTreeSet<_> = if routed.is_some() || predictor.is_some() {
                crate::engine::target::lexical::automatic_words(&notes)
                    .into_iter()
                    .collect()
            } else {
                BTreeSet::new()
            };
            if let Some(routed) = routed {
                // In the local ownership pass, only reconsider an exact
                // cross-member word followed by two complete French words.
                // The chronology above already excludes overlapping attacks.
                use crate::engine::target::{french, lexical};
                let french_at = |i: usize| {
                    let lyric = &notes[i].lyric;
                    lexical::standalone_word(lyric)
                        && lexical::candidate(lyric)
                            .is_some_and(|key| french::contains_lexeme(&key))
                        && lexical::source(lyric).is_some_and(|l| l.line_break.is_none())
                        && groups[i].iter().all(|(track, note, selected, conflict)| {
                            !conflict
                                && selected.is_none_or(|l| {
                                    routed.contains(&(
                                        midi.tracks[*track].id.clone(),
                                        note.source_order,
                                        l.id.clone(),
                                    ))
                                })
                        })
                };
                readings.retain(|reading| {
                    let Some(&(last, _)) = reading.last() else {
                        return false;
                    };
                    let indices: Vec<_> = reading.iter().map(|(i, _)| *i).collect();
                    // A known layout with an incomplete tail can be recovered
                    // locally. Two independently valid words (for / ce) cannot.
                    let incomplete_tail = indices.iter().skip(1).any(|&i| {
                        lexical::candidate(&notes[i].lyric).is_some_and(|part| {
                            !french::contains_lexeme(&part)
                                && !crate::engine::target::english::contains_lexeme(&part)
                        })
                    });
                    if written_groups.contains(&indices) {
                        return indices.iter().all(|&i| {
                            groups[i].iter().all(|(track, note, lyric, conflict)| {
                                !conflict
                                    && lyric.is_none_or(|lyric| {
                                        routed.contains(&(
                                            midi.tracks[*track].id.clone(),
                                            note.source_order,
                                            lyric.id.clone(),
                                        ))
                                    })
                            })
                        });
                    }
                    if reading.len() < 2 || last + 2 >= notes.len() {
                        return false;
                    }
                    (attested.contains(&indices) || incomplete_tail)
                        && french::contains_lexeme(&lexical::joined_key(&notes, &indices))
                        && (last + 1..=last + 2).all(|i| {
                            crate::engine::syllable::touches(&notes[i - 1], &notes[i])
                                && !lexical::ends_source_phrase(&notes[i - 1].lyric)
                                && french_at(i)
                        })
                });
            }
            if readings.is_empty() && predictor.is_none() {
                continue;
            }
            if let Some(predictor) = predictor {
                let authorized: Vec<_> = readings
                    .iter()
                    .filter(|group| {
                        let indices = group.iter().map(|(i, _)| *i).collect::<Vec<_>>();
                        attested.contains(&indices) || written_groups.contains(&indices)
                    })
                    .cloned()
                    .collect();
                // Only a boundary split across technical lanes needs a
                // projected correction. Leave ordinary words to their lane's
                // full local context, even when the network is unavailable.
                let crosses_lane = |index: usize| {
                    if index == 0 {
                        return false;
                    }
                    let owners = |i: usize| {
                        groups[i]
                            .iter()
                            .filter(|entry| entry.2.is_some())
                            .map(|entry| entry.0)
                            .collect::<BTreeSet<_>>()
                    };
                    let left = owners(index - 1);
                    let right = owners(index);
                    !left.is_empty() && !right.is_empty() && left.is_disjoint(&right)
                };
                let boundaries: BTreeSet<_> =
                    (1..groups.len()).filter(|&i| crosses_lane(i)).collect();
                let (hints, warnings) = crate::engine::target::french::contextual_projection(
                    &notes,
                    predictor,
                    &authorized,
                    &boundaries,
                    allowed.is_some(),
                );
                lookup_warnings.extend(warnings.into_iter().map(|mut warning| {
                    warning.source_id = None;
                    warning
                }));
                readings.push(hints);
            }
            for reading in readings {
                for (index, hint) in reading {
                    for &(track, note, lyric, _) in &groups[index] {
                        if let Some(lyric) = lyric {
                            result.insert(
                                (
                                    midi.tracks[track].id.clone(),
                                    note.source_order,
                                    lyric.id.clone(),
                                ),
                                hint.clone(),
                            );
                        }
                    }
                }
            }
        }
    }
    result
}

struct TrackProjection<'a> {
    source_track_id: &'a str,
    performance: &'a crate::engine::performance::PerformanceIndex,
    lanes: &'a [String],
    standalone: &'a HashMap<usize, TimedLyric>,
    /// Retain existing profile-specific eligible blank duplicate selection.
    profile: PronunciationProfile,
    /// Per-note diagnostics raised while projecting this lane, merged into the
    /// source track's `TrackReport.warnings` by the caller.
    diagnostics: &'a mut Vec<Diagnostic>,
}

/// Projects one monophonic lane. Positions stay in IR ticks and the lyric is
/// carried whole, so no target decision is taken here — including which marker
/// text a continuation gets, which is not the same string in every target.
fn prepare_track(
    name: &str,
    notes: &[SourceNote],
    projection: TrackProjection<'_>,
) -> ProjectedTrack {
    let context = TrackLyricContext::new(notes);
    prepare_track_indices(name, notes, 0..notes.len(), &context, projection)
}

/// Borrow the complete track's verse context once, even when only a few
/// identity-selected notes need a candidate projection.
struct TrackLyricContext<'a> {
    replayed: BTreeSet<&'a str>,
    lane_words: BTreeSet<(u32, &'a str)>,
}
impl<'a> TrackLyricContext<'a> {
    fn new(notes: &'a [SourceNote]) -> Self {
        Self {
            replayed: replayed_note_ids(notes),
            lane_words: lane_words_by_measure(notes),
        }
    }
}

struct CandidateTrackContext<'a> {
    lyrics: TrackLyricContext<'a>,
    by_order: BTreeMap<u32, Vec<usize>>,
}

#[cfg(test)]
mod candidate_preparation_review_tests {
    use super::*;

    fn source(id: &str, order: u32, occurrence: u32, lyrics: Vec<Lyric>) -> SourceNote {
        SourceNote {
            onset: order * 480,
            duration: 480,
            pitch: Some(64),
            source_order: order,
            end_order: order + 1,
            source: midi::NoteSource {
                id: id.into(),
                occurrence,
                measure: Some(0),
                ..Default::default()
            },
            lyrics,
        }
    }

    #[test]
    fn an_active_borrowed_word_keeps_its_tail_when_the_pass_has_later_measure_text() {
        let lyric = |id: &str, text: &str, lane: &str, syllabic| {
            let mut lyric = Lyric::text(id, text.into());
            lyric.lane = lane.into();
            lyric.verse = lane.parse().unwrap();
            lyric.syllabic = syllabic;
            lyric
        };
        let mut head = source(
            "borrowed-head",
            1,
            0,
            vec![lyric("row-2-head", "bon", "2", Some(midi::Syllabic::Begin))],
        );
        head.source.measure = Some(36);
        let mut tail = source(
            "borrowed-tail",
            2,
            0,
            vec![lyric("row-2-tail", "jour", "2", Some(midi::Syllabic::End))],
        );
        tail.source.measure = Some(37);
        let mut later = source(
            "selected-pass-later",
            3,
            0,
            vec![lyric(
                "row-1-later",
                "ailleurs",
                "1",
                Some(midi::Syllabic::Single),
            )],
        );
        later.source.measure = Some(37);

        let lanes = vec!["1".into(), "2".into()];
        let replayed = BTreeSet::new();
        let lane_words = BTreeSet::from([(37, "1")]);
        let mut active = ActiveLyricWordState::default();
        assert_eq!(
            selected_attached_lyric_with_state(
                &head,
                &lanes,
                &replayed,
                &lane_words,
                PronunciationProfile::Automatic,
                &mut active,
            )
            .unwrap()
            .id,
            "row-2-head"
        );
        assert_eq!(
            selected_attached_lyric_with_state(
                &tail,
                &lanes,
                &replayed,
                &lane_words,
                PronunciationProfile::Automatic,
                &mut active,
            )
            .unwrap()
            .id,
            "row-2-tail"
        );
        assert_eq!(
            selected_attached_lyric_with_state(
                &later,
                &lanes,
                &replayed,
                &lane_words,
                PronunciationProfile::Automatic,
                &mut active,
            )
            .unwrap()
            .id,
            "row-1-later"
        );
    }

    #[test]
    fn a_repeat_skips_a_tail_when_its_time_only_head_is_hidden_on_this_pass() {
        let mut hidden_head = Lyric::text("row-1-head", "bon".into());
        hidden_head.lane = "1".into();
        hidden_head.verse = 1;
        hidden_head.syllabic = Some(midi::Syllabic::Begin);
        hidden_head.time_only = vec![1];
        let mut head = source("hidden-head", 0, 1, vec![hidden_head]);
        head.source.measure = Some(0);

        let mut common_tail = Lyric::text("row-1-tail", "jour".into());
        common_tail.lane = "1".into();
        common_tail.verse = 1;
        common_tail.syllabic = Some(midi::Syllabic::End);
        let mut tail = source("common-tail", 1, 1, vec![common_tail]);
        tail.source.measure = Some(1);

        let lanes = vec!["1".into(), "2".into()];
        let replayed = BTreeSet::from(["common-tail"]);
        let lane_words = BTreeSet::from([(1, "1")]);
        let mut first_pass_head = head.clone();
        first_pass_head.source.occurrence = 0;
        let mut first_pass_active = ActiveLyricWordState::default();
        assert_eq!(
            selected_attached_lyric_with_state(
                &first_pass_head,
                &lanes,
                &replayed,
                &lane_words,
                PronunciationProfile::Automatic,
                &mut first_pass_active,
            )
            .unwrap()
            .id,
            "row-1-head",
            "the time-only head remains visible on its authored pass"
        );

        let mut active = ActiveLyricWordState::default();
        assert!(selected_attached_lyric_with_state(
            &head,
            &lanes,
            &replayed,
            &lane_words,
            PronunciationProfile::Automatic,
            &mut active,
        )
        .is_none());
        assert!(selected_attached_lyric_with_state(
            &tail,
            &lanes,
            &replayed,
            &lane_words,
            PronunciationProfile::Automatic,
            &mut active,
        )
        .is_none());

        let mut unpaired_active = ActiveLyricWordState::default();
        assert_eq!(
            selected_attached_lyric_with_state(
                &tail,
                &lanes,
                &replayed,
                &lane_words,
                PronunciationProfile::Automatic,
                &mut unpaired_active,
            )
            .unwrap()
            .id,
            "row-1-tail",
            "a genuinely shared unpaired ending remains eligible"
        );
    }

    #[test]
    fn candidates_keep_complete_verse_context_without_unrelated_notes_or_diagnostics() {
        let mut other_verse = Lyric::text("verse-2", "other verse".into());
        other_verse.lane = "2".into();
        other_verse.verse = 2;
        let mut unrelated = Lyric::text("verse-1", "word".into());
        unrelated.lane = "1".into();
        let mut conflicting = unrelated.clone();
        conflicting.id = "conflict".into();
        conflicting.state = midi::LyricState::Text("conflicting word".into());
        let notes = vec![
            source("repeated", 0, 0, vec![other_verse.clone()]),
            source("unrelated", 1, 0, vec![unrelated, conflicting]),
            source("repeated", 2, 1, vec![other_verse]),
        ];
        let budget = continuity::Budget::default();
        let context = CandidateTrackContext::new(&notes, &budget).unwrap();
        let performance = crate::engine::performance::PerformanceIndex::default();
        let lanes = vec!["1".into(), "2".into()];
        let standalone = HashMap::new();
        let mut diagnostics = Vec::new();
        let projection = TrackProjection {
            source_track_id: "original",
            performance: &performance,
            lanes: &lanes,
            standalone: &standalone,
            profile: PronunciationProfile::FrenchMillefeuille,
            diagnostics: &mut diagnostics,
        };
        let indices = context
            .selected_indices(&notes, &BTreeSet::from([0]), &projection, &budget)
            .unwrap();
        let track = prepare_track_indices(
            "Voice",
            &notes,
            indices.into_iter(),
            &context.lyrics,
            projection,
        );
        assert_eq!(track.notes.len(), 1);
        assert!(
            matches!(track.notes[0].lyric, ProjectedLyric::Absent),
            "verse2 cannot steal verse1's deliberate gap"
        );
        assert_eq!(
            track.notes[0]
                .source_evidence
                .as_ref()
                .unwrap()
                .origin
                .as_ref()
                .unwrap()
                .note_on_order,
            0
        );
        assert!(
            diagnostics.is_empty(),
            "unselected conflicting lyrics must not emit candidate warnings"
        );
    }

    #[test]
    fn excluded_non_vocal_note_does_not_break_source_lyric_extension() {
        let mut head = Lyric::text("head", "word".into());
        head.extension = Some(midi::LyricExtension::Start);
        let mut notes = vec![
            source("head", 0, 0, vec![head]),
            source("excluded", 1, 0, vec![]),
            source("tail", 2, 0, vec![]),
        ];
        notes[1].source.instrument_role = midi::NoteInstrumentRole::Percussion;
        let performance = crate::engine::performance::PerformanceIndex::default();
        let standalone = HashMap::new();
        let mut diagnostics = Vec::new();
        let lanes = vec!["1".into()];
        let projection = TrackProjection {
            source_track_id: "mixed",
            performance: &performance,
            lanes: &lanes,
            standalone: &standalone,
            profile: PronunciationProfile::Default,
            diagnostics: &mut diagnostics,
        };
        let track = prepare_track("Voice", &notes, projection);
        assert_eq!(track.notes.len(), 2);
        assert!(matches!(track.notes[0].lyric, ProjectedLyric::Source(_)));
        assert!(matches!(track.notes[1].lyric, ProjectedLyric::Extension));
        assert_eq!(track.notes[1].onset_ticks, 960);
    }

    #[test]
    fn candidate_selection_reuses_large_track_context_across_small_groups() {
        let notes: Vec<_> = (0..4096)
            .map(|i| source(&format!("source-{i}"), i, 0, vec![]))
            .collect();
        let budget = continuity::Budget::default();
        let context = CandidateTrackContext::new(&notes, &budget).unwrap();
        let performance = crate::engine::performance::PerformanceIndex::default();
        let standalone = HashMap::new();
        for _ in 0..256 {
            let mut diagnostics = Vec::new();
            let projection = TrackProjection {
                source_track_id: "original",
                performance: &performance,
                lanes: &[],
                standalone: &standalone,
                profile: PronunciationProfile::Default,
                diagnostics: &mut diagnostics,
            };
            let indices = context
                .selected_indices(&notes, &BTreeSet::from([4000]), &projection, &budget)
                .unwrap();
            let track = prepare_track_indices(
                "Voice",
                &notes,
                indices.into_iter(),
                &context.lyrics,
                projection,
            );
            assert_eq!(track.notes.len(), 1);
            assert_eq!(track.notes[0].onset_ticks, 4000 * 480);
        }
        // The same budget must also reject further preparation before allocation.
        budget.charge(1_970_000).unwrap();
        assert!(CandidateTrackContext::new(&notes, &budget).is_err());
    }

    #[test]
    fn candidate_preparation_rejects_storage_before_note_and_lyric_copies() {
        let notes = vec![source(
            "source",
            0,
            0,
            vec![Lyric::text("lyric", "word".into())],
        )];
        let budget = continuity::Budget::default();
        let context = CandidateTrackContext::new(&notes, &budget).unwrap();
        budget.reserve(128 * 1024 * 1024 - 1024).unwrap();
        let performance = crate::engine::performance::PerformanceIndex::default();
        let standalone = HashMap::new();
        let mut diagnostics = Vec::new();
        let projection = TrackProjection {
            source_track_id: "original",
            performance: &performance,
            lanes: &["1".into()],
            standalone: &standalone,
            profile: PronunciationProfile::FrenchMillefeuille,
            diagnostics: &mut diagnostics,
        };
        assert!(context
            .selected_indices(&notes, &BTreeSet::from([0]), &projection, &budget)
            .unwrap_err()
            .contains("bounded storage"));
        assert!(diagnostics.is_empty());
    }
}

impl<'a> CandidateTrackContext<'a> {
    fn new(notes: &'a [SourceNote], budget: &continuity::Budget) -> Result<Self, String> {
        // Three borrowed indices and their transient construction state. Build
        // once per source track, not once per candidate lyric group.
        budget.charge(notes.len().saturating_mul(4))?;
        budget.reserve(notes.len().saturating_mul(256))?;
        for note in notes {
            budget.charge(
                note.lyrics
                    .len()
                    .saturating_add(note.source.id.len().div_ceil(64)),
            )?;
            budget.reserve(note.lyrics.len().saturating_mul(64))?;
            for lyric in &note.lyrics {
                let text_work = match &lyric.state {
                    midi::LyricState::Text(text) => text.len().div_ceil(64),
                    _ => 0,
                };
                budget.charge(lyric.lane.len().div_ceil(64).saturating_add(text_work))?;
            }
        }
        let mut by_order: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
        for (index, note) in notes.iter().enumerate() {
            by_order.entry(note.source_order).or_default().push(index);
        }
        Ok(Self {
            lyrics: TrackLyricContext::new(notes),
            by_order,
        })
    }

    fn selected_indices(
        &self,
        notes: &[SourceNote],
        orders: &BTreeSet<u32>,
        projection: &TrackProjection<'_>,
        budget: &continuity::Budget,
    ) -> Result<BTreeSet<usize>, String> {
        budget.charge(orders.len())?;
        let mut selected = BTreeSet::new();
        let mut active_word = ActiveLyricWordState::default();
        for order in orders {
            if let Some(indices) = self.by_order.get(order) {
                budget.charge(indices.len())?;
                budget.reserve(indices.len().saturating_mul(64))?;
                for &index in indices {
                    let note = &notes[index];
                    budget.charge(
                        note.lyrics
                            .len()
                            .saturating_mul(projection.lanes.len().saturating_add(4)),
                    )?;
                    budget.reserve(
                        note.lyrics
                            .len()
                            .saturating_mul(std::mem::size_of::<&Lyric>())
                            .saturating_mul(4),
                    )?;
                    // Original continuity and performance timelines are shared
                    // Arcs. Charge copied identity strings, selected lyric and
                    // bounded diagnostic records before preparing any note.
                    let mut bytes = 1024usize
                        .saturating_add(std::mem::size_of::<ProjectedNote>())
                        .saturating_add(std::mem::size_of::<Lyric>())
                        .saturating_add(2 * std::mem::size_of::<Diagnostic>())
                        .saturating_add(projection.source_track_id.len().saturating_mul(8))
                        .saturating_add(note.source.id.len().saturating_mul(4));
                    for field in [
                        &note.source.part_id,
                        &note.source.staff_id,
                        &note.source.voice,
                        &note.source.chord_id,
                        &note.source.instrument_id,
                    ] {
                        bytes = bytes.saturating_add(field.as_ref().map_or(0, String::len));
                    }
                    if let Some(unpitched) = &note.source.unpitched {
                        bytes = bytes
                            .saturating_add(unpitched.instrument_id.as_ref().map_or(0, String::len))
                            .saturating_add(unpitched.display_step.as_ref().map_or(0, String::len));
                    }
                    if let Some(lyric) = selected_attached_lyric_with_state(
                        note,
                        projection.lanes,
                        &self.lyrics.replayed,
                        &self.lyrics.lane_words,
                        projection.profile,
                        &mut active_word,
                    ) {
                        bytes = bytes
                            .saturating_add(lyric.id.len().saturating_mul(2))
                            .saturating_add(lyric.raw.len())
                            .saturating_add(lyric.raw_bytes.len())
                            .saturating_add(lyric.lane.len())
                            .saturating_add(lyric.time_only.len().saturating_mul(4));
                        if let midi::LyricState::Text(text) | midi::LyricState::Unsupported(text) =
                            &lyric.state
                        {
                            bytes = bytes.saturating_add(text.len());
                        }
                        budget.charge(lyric.fragments.len())?;
                        for fragment in &lyric.fragments {
                            let (midi::LyricFragment::Text(text)
                            | midi::LyricFragment::Elision(text)) = fragment;
                            bytes = bytes
                                .saturating_add(std::mem::size_of::<midi::LyricFragment>())
                                .saturating_add(text.len());
                        }
                    }
                    budget.reserve(projection.source_track_id.len())?;
                    if let Some(binding) = projection
                        .performance
                        .bindings
                        .get(&(projection.source_track_id.to_owned(), note.source_order))
                    {
                        bytes = bytes.saturating_add(binding.source_id.len());
                        if let crate::engine::performance::PerformanceOwner::Score { voice } =
                            &binding.owner
                        {
                            bytes = bytes
                                .saturating_add(voice.part.len())
                                .saturating_add(voice.staff.len())
                                .saturating_add(voice.voice.len())
                                .saturating_add(voice.instrument.as_ref().map_or(0, String::len));
                        }
                    }
                    budget.reserve(bytes)?;
                    selected.insert(index);
                }
            }
        }
        Ok(selected)
    }
}

fn prepare_track_indices(
    name: &str,
    notes: &[SourceNote],
    indices: impl ExactSizeIterator<Item = usize>,
    context: &TrackLyricContext<'_>,
    projection: TrackProjection<'_>,
) -> ProjectedTrack {
    let mut projected_notes = Vec::with_capacity(indices.len());
    let mut explicit_extension_end = None;
    let mut musicxml_extension_open = false;
    let mut active_word = ActiveLyricWordState::default();
    for index in indices {
        let source_note = &notes[index];
        if !source_note.allows_vocal() {
            // Instrument ownership is orthogonal to lyric continuity. A drum
            // or unresolved source note interleaved in the same source lane is
            // excluded from vocals, but it cannot erase a source-authored
            // extension carried by the surrounding vocal notes.
            active_word.active = None;
            continue;
        }
        let mut lyric_source_id = None;
        let mut lyric_event_id = None;
        let attached = selected_attached_lyric_with_state(
            source_note,
            projection.lanes,
            &context.replayed,
            &context.lane_words,
            projection.profile,
            &mut active_word,
        );
        let lyric = if let Some(attached) = attached {
            if let Some(ticks) = attached
                .extend_ticks
                .filter(|ticks| *ticks > 0 && source_note.source.continuity.is_none())
            {
                explicit_extension_end = u32::try_from(ticks)
                    .ok()
                    .and_then(|ticks| source_note.onset.checked_add(ticks));
            } else {
                explicit_extension_end = None;
            }
            let carried = ProjectedLyric::Source(Box::new(attached.clone()));
            match attached.extension {
                Some(midi::LyricExtension::Start)
                | Some(midi::LyricExtension::Continue)
                | Some(midi::LyricExtension::Unspecified) => {
                    musicxml_extension_open = true;
                }
                Some(midi::LyricExtension::Stop) => {
                    musicxml_extension_open = false;
                }
                None if !matches!(attached.state, midi::LyricState::Continuation) => {
                    musicxml_extension_open = false;
                }
                None => {}
            }
            lyric_source_id = Some(attached_lyric_instance_id(
                attached,
                &source_note.source,
                source_note.source_order,
            ));
            carried
        } else if let Some(standalone) = projection.standalone.get(&index) {
            lyric_source_id = Some(standalone_lyric_instance_id(
                &standalone.lyric,
                &standalone.track_id,
                standalone.order,
            ));
            lyric_event_id = Some(format!(
                "event:{}:{}",
                standalone.track_id, standalone.order
            ));
            ProjectedLyric::Source(Box::new(standalone.lyric.clone()))
        } else if musicxml_extension_open
            // MuseScore measures a melisma from its syllable to the *onset* of
            // the last note the melisma line covers, so that note lies exactly
            // at `end` and belongs to the melisma. Reading the bound as
            // exclusive dropped the final note of every melisma in the score.
            || explicit_extension_end.is_some_and(|end| source_note.onset <= end)
        {
            // Continuation is emitted only from a source lyric extension.
            ProjectedLyric::Extension
        } else {
            ProjectedLyric::Absent
        };
        let Some(pitch) = source_note.pitch else {
            continue;
        };
        if source_note.duration == 0 {
            continue;
        }
        let note_id = note_instance_id(
            projection.source_track_id,
            &source_note.source,
            source_note.source_order,
        );
        if projection.profile != PronunciationProfile::Default {
            if let Some(selected) = attached {
                projection.diagnostics.extend(duplicate_lyric_diagnostics(
                    source_note,
                    selected,
                    &note_id,
                    projection.profile,
                ));
            }
        }
        projected_notes.push(ProjectedNote {
            performance: projection
                .performance
                .bindings
                .get(&(
                    projection.source_track_id.to_string(),
                    source_note.source_order,
                ))
                .cloned(),
            pronunciation_language: None,
            onset_ticks: source_note.onset,
            duration_ticks: source_note.duration,
            pitch,
            lyric,
            source_evidence: Some(NoteEvidence {
                note_id,
                note_on_event_id: format!(
                    "event:{}:{}",
                    projection.source_track_id, source_note.source_order
                ),
                note_off_event_id: format!(
                    "event:{}:{}",
                    projection.source_track_id, source_note.end_order
                ),
                lyric_id: lyric_source_id,
                lyric_event_id,
                origin: Some(NoteOrigin {
                    track_id: projection.source_track_id.to_string(),
                    note_on_order: source_note.source_order,
                    note_off_order: source_note.end_order,
                    source: source_note.source.clone(),
                    lyric_conflict: attached.is_some_and(|selected| {
                        eligible_attached_lyrics(source_note, &selected.lane)
                            .iter()
                            .any(|other| conflicting_lyric(other, selected))
                    }),
                    continuation: None,
                }),
            }),
        });
    }
    ProjectedTrack {
        name: name.to_string(),
        source_track_id: projection.source_track_id.to_string(),
        muted: false,
        notes: projected_notes,
    }
}

/// A forward jump can land on a different ending of a word already sung
/// on a previous pass. Require the exact same written head and ending text.
/// Evaluate only that pair locally, keeping each original playback identity.
fn pronounce_repeated_endings(
    notes: &mut [ProjectedNote],
    note_ids: &[String],
    profile: PronunciationProfile,
    diagnostics: &mut Vec<Diagnostic>,
) {
    use crate::engine::projection::PronunciationLanguage;
    use crate::engine::syllable::touches;

    let mut ordinary = HashMap::new();
    for index in 0..notes.len().saturating_sub(1) {
        let pair = &notes[index..=index + 1];
        let (ProjectedLyric::Source(begin), ProjectedLyric::Source(end)) =
            (&pair[0].lyric, &pair[1].lyric)
        else {
            continue;
        };
        if begin.syllabic != Some(midi::Syllabic::Begin)
            || end.syllabic != Some(midi::Syllabic::End)
            || !touches(&pair[0], &pair[1])
            || begin.lane != end.lane
            || begin.verse != end.verse
            || [begin, end].iter().any(|lyric| {
                !lyric.verse_from_score
                    || lyric.line_break.is_some()
                    || lyric
                        .raw
                        .contains(['[', ']', '?', '+', ',', '.', '!', ';', ':', '…'])
            })
            || (profile == PronunciationProfile::Automatic
                && pair
                    .iter()
                    .any(|note| note.pronunciation_language != Some(PronunciationLanguage::French)))
        {
            continue;
        }
        let [Some(left), Some(right)] =
            [&pair[0], &pair[1]].map(|note| note.source_evidence.as_ref()?.origin.as_ref())
        else {
            continue;
        };
        let (a, b) = (&left.source, &right.source);
        if left.lyric_conflict
            || right.lyric_conflict
            || left.track_id != right.track_id
            || a.part_id.is_none()
            || a.part_id != b.part_id
            || a.staff_id.is_none()
            || a.staff_id != b.staff_id
            || a.voice.is_none()
            || a.voice != b.voice
        {
            continue;
        }
        let (Some(first), Some(last), Some(from), Some(to)) =
            (&a.continuity, &b.continuity, a.measure, b.measure)
        else {
            continue;
        };
        let key = (
            left.track_id.clone(),
            a.id.clone(),
            begin.id.clone(),
            begin.raw.clone(),
            end.raw.clone(),
        );
        if first.playback_segment == last.playback_segment
            && a.occurrence == b.occurrence
            && from.checked_add(1) == Some(to)
        {
            ordinary.insert(key, a.occurrence);
            continue;
        }
        if first.playback_segment >= last.playback_segment
            || to <= from.saturating_add(1)
            || ordinary
                .get(&key)
                .is_none_or(|prior| *prior >= a.occurrence)
        {
            continue;
        }

        let mut candidate = pair.to_vec();
        let applied =
            crate::engine::target::french::apply(&mut candidate, &note_ids[index..=index + 1]);
        if matches!(
            (&candidate[0].lyric, &candidate[1].lyric),
            (
                ProjectedLyric::Pronounced { .. },
                ProjectedLyric::PronouncedSplit { .. }
            )
        ) {
            for (note, pronounced) in notes[index..=index + 1].iter_mut().zip(candidate) {
                note.lyric = pronounced.lyric;
            }
            diagnostics.extend(applied);
        }
    }
}

/// Linguistic transforms run only after the source continuity plan has moved
/// complete notes to their proven predecessor's lane.
fn finish_track(
    mut track: ProjectedTrack,
    target: ExportTarget,
    profile: PronunciationProfile,
    contextual_french: &HashMap<(String, u32, String), String>,
    diagnostics: &mut Vec<Diagnostic>,
    predictor: Option<&dyn crate::engine::lectura::LiaisonPredictor>,
) -> ProjectedTrack {
    let projected_notes = &mut track.notes;
    let mut note_ids = Vec::with_capacity(projected_notes.len());
    let mut domains = Vec::with_capacity(projected_notes.len());
    for note in projected_notes.iter() {
        let evidence = note.source_evidence.as_ref().expect("prepared source note");
        let origin = evidence.origin.as_ref().expect("prepared source origin");
        let source = &origin.source;
        domains.push((
            source.part_id.clone(),
            source.staff_id.clone(),
            source.voice.clone(),
            source.occurrence,
            source.continuity.as_ref().map(|c| c.playback_segment),
        ));
        note_ids.push(evidence.note_id.clone());
    }
    if target == ExportTarget::Ustx
        && matches!(
            profile,
            PronunciationProfile::FrenchMillefeuille | PronunciationProfile::Automatic
        )
    {
        pronounce_repeated_endings(projected_notes, &note_ids, profile, diagnostics);
        for (note, note_id) in projected_notes.iter_mut().zip(&note_ids) {
            if profile == PronunciationProfile::Automatic
                && note.pronunciation_language
                    != Some(crate::engine::projection::PronunciationLanguage::French)
            {
                continue;
            }
            let evidence = note.source_evidence.as_ref().expect("prepared source note");
            let origin = evidence.origin.as_ref().expect("prepared source origin");
            if let ProjectedLyric::Source(lyric) = &note.lyric {
                if let Some(hint) = contextual_french.get(&(
                    origin.track_id.clone(),
                    origin.note_on_order,
                    lyric.id.clone(),
                )) {
                    diagnostics.push(crate::engine::target::french::apply_contextual_reading(
                        note, hint, note_id,
                    ));
                }
            }
        }
    }
    // Before anything is diagnosed: the syllables a score spreads over several
    // notes are the word it writes, and it is that word the file will state.
    let words = if target == ExportTarget::Ustx && profile != PronunciationProfile::Default {
        // A source voice or repeat occurrence boundary must not supply lexical
        // context, even when playback makes the two notes touch.
        let mut start = 0;
        while start < projected_notes.len() {
            let mut end = start + 1;
            while end < domains.len() && domains[end] == domains[start] {
                end += 1;
            }
            let notes = &mut projected_notes[start..end];
            let ids = &note_ids[start..end];
            match profile {
                PronunciationProfile::FrenchMillefeuille => {
                    diagnostics.extend(crate::engine::target::french::apply_with_predictor(
                        notes, ids, false, predictor,
                    ));
                }
                PronunciationProfile::EnglishArpabet => {
                    diagnostics.extend(crate::engine::target::english::apply_with_predictor(
                        notes, ids, false, predictor,
                    ));
                }
                PronunciationProfile::SpanishDiffSinger => {
                    diagnostics.extend(crate::engine::target::diffsinger::apply(
                        notes,
                        ids,
                        crate::engine::projection::PronunciationLanguage::Spanish,
                        false,
                    ));
                }
                PronunciationProfile::PortugueseDiffSinger => {
                    diagnostics.extend(crate::engine::target::diffsinger::apply(
                        notes,
                        ids,
                        crate::engine::projection::PronunciationLanguage::Portuguese,
                        false,
                    ));
                }
                PronunciationProfile::GermanDiffSinger => {
                    diagnostics.extend(crate::engine::target::multilingual_written::apply_german(
                        notes, ids,
                    ));
                    // OpenUtau owns German pronunciation. Join only source-proven words.
                    for members in crate::engine::target::lexical::words(notes) {
                        if let (Some(&head), Some(&tail)) = (members.first(), members.last()) {
                            crate::engine::syllable::join_words(&mut notes[head..=tail]);
                        }
                    }
                }
                PronunciationProfile::Automatic => {
                    let mut language_start = 0;
                    while language_start < notes.len() {
                        let Some(language) = notes[language_start].pronunciation_language else {
                            language_start += 1;
                            continue;
                        };
                        let mut language_end = language_start + 1;
                        while language_end < notes.len()
                            && notes[language_end].pronunciation_language == Some(language)
                        {
                            language_end += 1;
                        }
                        let language_notes = &mut notes[language_start..language_end];
                        let language_ids = &ids[language_start..language_end];
                        diagnostics.extend(match language {
                            crate::engine::projection::PronunciationLanguage::French => {
                                crate::engine::target::french::apply_with_predictor(
                                    language_notes,
                                    language_ids,
                                    true,
                                    predictor,
                                )
                            }
                            crate::engine::projection::PronunciationLanguage::English => {
                                crate::engine::target::english::apply_with_predictor(
                                    language_notes,
                                    language_ids,
                                    true,
                                    predictor,
                                )
                            }
                            crate::engine::projection::PronunciationLanguage::German => {
                                let diagnostics =
                                    crate::engine::target::multilingual_written::apply_german(
                                        language_notes,
                                        language_ids,
                                    );
                                for members in crate::engine::target::lexical::words(language_notes)
                                {
                                    if let (Some(&head), Some(&tail)) =
                                        (members.first(), members.last())
                                    {
                                        crate::engine::syllable::join_words(
                                            &mut language_notes[head..=tail],
                                        );
                                    }
                                }
                                diagnostics
                            }
                            crate::engine::projection::PronunciationLanguage::Spanish
                            | crate::engine::projection::PronunciationLanguage::Portuguese => {
                                crate::engine::target::diffsinger::apply(
                                    language_notes,
                                    language_ids,
                                    language,
                                    true,
                                )
                            }
                        });
                        language_start = language_end;
                    }
                }
                PronunciationProfile::Default => {}
            }
            start = end;
        }
        crate::engine::syllable::JoinedWords::default()
    } else {
        crate::engine::syllable::join_words(projected_notes)
    };
    if !words.joined.is_empty() {
        diagnostics.push(report_warning(
            crate::engine::syllable::SYLLABLES_JOINED_INTO_WORDS,
            DiagnosticSeverity::Info,
            format!(
                "{} word{} this lane spells one syllable per note {} written whole on the first \
                 note of the word, with a syllable-split marker on every note that follows — the \
                 shape a phonemizer looks up. For example: {}.{}",
                words.joined.len(),
                if words.joined.len() == 1 { "" } else { "s" },
                if words.joined.len() == 1 { "is" } else { "are" },
                examples(&words.joined),
                match words.sustained {
                    0 => String::new(),
                    count => format!(
                        " {count} note{} the score writes inside one of those words with no word \
                         of {} own {} held on the syllable in front of {}, rather than left out \
                         of the lane.",
                        if count == 1 { "" } else { "s" },
                        if count == 1 { "its" } else { "their" },
                        if count == 1 { "is" } else { "are" },
                        if count == 1 { "it" } else { "them" },
                    ),
                }
            ),
            &track.source_track_id,
        ));
    }
    if !words.separated.is_empty() {
        diagnostics.push(report_warning(
            crate::engine::syllable::WORD_NOT_JOINED_ACROSS_A_GAP,
            DiagnosticSeverity::Warning,
            format!(
                "{} word{} of this lane {} syllables the score binds but a rest separates. No \
                 target can carry a syllable-split marker across silence, so each syllable is \
                 written as a word of its own and will be pronounced on its own. Close the rest \
                 in the score to have them sung as one word. For example: {}.",
                words.separated.len(),
                if words.separated.len() == 1 { "" } else { "s" },
                if words.separated.len() == 1 {
                    "holds"
                } else {
                    "hold"
                },
                examples(&words.separated)
            ),
            &track.source_track_id,
        ));
    }
    // The file will state this word exactly; the application that opens it may
    // still read it as something else, and staying quiet about that would be
    // silent loss. Only `LyricState::Text` is asked, so a marker Verse rendered
    // itself is never diagnosed as a source word, and asking after the join
    // means the text diagnosed is the text written.
    for (note, note_id) in projected_notes.iter().zip(&note_ids) {
        let ProjectedLyric::Source(carried) = &note.lyric else {
            continue;
        };
        let midi::LyricState::Text(text) = &carried.state else {
            continue;
        };
        if let Some(message) = crate::engine::target::lyric_reinterpretation(target, text) {
            diagnostics.push(report_warning(
                crate::engine::target::LYRIC_REINTERPRETED_BY_TARGET,
                DiagnosticSeverity::Warning,
                message,
                note_id,
            ));
        }
    }
    track
}

/// Splits one projected lane into monophonic lanes, one per simultaneous voice.
///
/// A vocal lane is monophonic in both targets: Synthesizer V sings one note of a
/// stack and OpenUtau marks the later note `OverlapError` and sings neither. The
/// source states staff, voice and chord member, none of which stops one of them
/// from sounding two notes at once — a `<backup>` written without a `<voice>`, a
/// `<location>` that rewinds inside a voice, a tie whose merged head passes the
/// following onset.
///
/// Done on the projected lane rather than on the source track because only a
/// lane that is actually sung has to be monophonic. Splitting every source track
/// instead added lanes to 449 corpus scores, 418 of which gained no sung note at
/// all: a piano part decomposed into voices nobody will sing.
///
/// A note moves lane and changes in no other way — same pitch, instant, length
/// and word.
fn split_simultaneous_voices(track: ProjectedTrack) -> Vec<ProjectedTrack> {
    let mut lanes: Vec<Vec<ProjectedNote>> = Vec::new();
    let mut previous_lane: Option<usize> = None;
    let mut retained_lanes: HashMap<String, usize> = HashMap::new();
    for note in track.notes {
        // Widened because a lane's last note may end past the tick range.
        let onset = u64::from(note.onset_ticks);
        // A continuation marker carries the previous note's syllable, and every
        // target needs the two to touch — OpenUtau refuses the export outright
        // and Synthesizer V would rebind the hold to whatever note was left in
        // front of it. So the marker follows the note it leans on into whatever
        // lane that note took, rather than the first lane that happens to be
        // free. A source that stacks the marker on top of its own predecessor
        // is contradictory, and the target says so.
        let held = note.lyric.continues_previous_note();
        let fits = |lane: &Vec<ProjectedNote>| {
            lane.last().is_none_or(|last| {
                u64::from(last.onset_ticks) + u64::from(last.duration_ticks) <= onset
            })
        };
        // Where that lane is already sounding, the source has stacked a marker
        // on its own predecessor. Forcing it there would leave the lane holding
        // two notes at once, which is the one thing this function exists to
        // prevent, so it takes a free lane and the target reports the marker.
        let linked = note
            .source_evidence
            .as_ref()
            .and_then(|e| e.origin.as_ref())
            .and_then(|o| o.continuation.as_ref());
        let predecessor_lane =
            linked.and_then(|link| retained_lanes.get(&link.predecessor_id).copied());
        let free = predecessor_lane
            .or_else(|| {
                previous_lane
                    .filter(|lane| held && lanes.get(*lane).is_some_and(fits))
                    .filter(|_| linked.is_none())
            })
            .or_else(|| lanes.iter().position(fits));
        let source_id = note.source_evidence.as_ref().map(|e| e.note_id.clone());
        previous_lane = Some(match free {
            Some(lane) => {
                lanes[lane].push(note);
                lane
            }
            None => {
                lanes.push(vec![note]);
                lanes.len() - 1
            }
        });
        if let Some(id) = source_id {
            retained_lanes.insert(id, previous_lane.unwrap());
        }
    }
    if lanes.len() <= 1 {
        return vec![ProjectedTrack {
            notes: lanes.pop().unwrap_or_default(),
            ..track
        }];
    }
    lanes
        .into_iter()
        .enumerate()
        .map(|(index, notes)| ProjectedTrack {
            name: if index == 0 {
                track.name.clone()
            } else {
                format!("{} — voice {}", track.name, index + 1)
            },
            source_track_id: track.source_track_id.clone(),
            muted: track.muted,
            notes,
        })
        .collect()
}

/// Reported when a projected lane sounded two notes at once and was decomposed.
pub const SIMULTANEOUS_VOICES_SPLIT: &str = "SIMULTANEOUS_VOICES_SPLIT";

/// The suffix that names a lane's untexted companion, in the same shape as the
/// verse-lane suffix `project_track`'s caller builds.
/// Reported when a lane left notes out of the project because the source never
/// texted them, naming where they are still preserved.
pub const UNTEXTED_NOTES_LEFT_OUT: &str = "UNTEXTED_NOTES_LEFT_OUT";

/// Reported whenever a source wrote a word over a chord, naming which of the two
/// readings was taken and the evidence that decided it.
pub const CHORD_READING: &str = "CHORD_READING";

/// Reported when one note carries two different words for the same verse, which
/// no target can sing and which would otherwise lose one of them silently.
pub const LYRIC_VERSE_CLAIMED_TWICE: &str = "LYRIC_VERSE_CLAIMED_TWICE";

/// Leaves out the notes the source does not text, so a sung lane holds only
/// notes a singer can actually be asked to sing.
///
/// A note with no lyric is not vocal material. Written into a project anyway it
/// is not merely blank: OpenUtau's phonemizer cannot phonemize an empty string
/// and marks every such note `error`, so a file full of them reads as a broken
/// conversion. Measured on one reported score, 505 of them. Those notes are not
/// lost — they stay byte-exact in the bundle's source and are audible in the
/// stem MuseScore renders from it, which is how every instrumental note has
/// always been preserved.
///
/// A note stays when the source asks for it to be sung, which includes both
/// continuation markers and a vocalization no target can spell — see
/// [`ProjectedLyric::is_sung`]. Removing a melisma's held notes would shorten a
/// word the score sustains, which is loss, not tidying.
///
/// A note also stays when it is the note a continuation marker leans on, that is
/// the note immediately before a marker in time. A marker carries the *previous*
/// note's syllable, so which note precedes it decides which word is held, and the
/// two targets punish removing it in different ways: OpenUtau refuses the whole
/// export when a marker does not begin exactly where its predecessor ends
/// (`ustx.rs`, `serialize_voice_part`), while Synthesizer V checks nothing and
/// would quietly rebind the hold to whatever note is left in front of it — a
/// different syllable, sung, with no diagnostic. The second is the worse failure,
/// which is why the predecessor is kept whether or not it touches the marker.
///
/// A lane with nothing left to sing is returned whole: there is no sung line to
/// keep clean, so the source's own notes stay exactly as they were projected.
/// The same early return covers a lane with nothing to leave out, which is not
/// copied at all.
///
/// Returns the lane and how many notes it left out, for the diagnostic that
/// tells the user where they went.
fn drop_untexted(track: ProjectedTrack) -> (ProjectedTrack, usize) {
    // The onset every marker leans on: the greatest onset strictly below it.
    // Collected once against a sorted index rather than rescanned per note, so a
    // lane of a hundred thousand notes costs a sort and not a square.
    let mut onsets: Vec<u32> = track.notes.iter().map(|note| note.onset_ticks).collect();
    onsets.sort_unstable();
    onsets.dedup();
    let leaned_on: std::collections::BTreeSet<u32> = track
        .notes
        .iter()
        .filter(|note| note.lyric.continues_previous_note())
        .filter(|note| {
            note.source_evidence
                .as_ref()
                .and_then(|e| e.origin.as_ref())
                .and_then(|o| o.continuation.as_ref())
                .is_none()
        })
        .filter_map(|marker| {
            let after = onsets.partition_point(|onset| *onset < marker.onset_ticks);
            after.checked_sub(1).map(|previous| onsets[previous])
        })
        .collect();
    let linked_predecessors: BTreeSet<&str> = track
        .notes
        .iter()
        .filter_map(|note| {
            note.source_evidence
                .as_ref()?
                .origin
                .as_ref()?
                .continuation
                .as_ref()
        })
        .map(|link| link.predecessor_id.as_str())
        .collect();
    let left_out = |note: &ProjectedNote| {
        !note.lyric.is_sung()
            && !leaned_on.contains(&note.onset_ticks)
            && !note
                .source_evidence
                .as_ref()
                .is_some_and(|e| linked_predecessors.contains(e.note_id.as_str()))
    };
    let count = track.notes.iter().filter(|note| left_out(note)).count();
    if count == 0 || count == track.notes.len() {
        return (track, 0);
    }
    let keep: Vec<bool> = track.notes.iter().map(|note| !left_out(note)).collect();
    let mut track = track;
    let mut keep = keep.into_iter();
    track.notes.retain(|_| keep.next().unwrap());
    (track, count)
}

/// Detects the format (MIDI / MusicXML / MuseScore) and converts.
pub fn convert_auto(data: &[u8], language: &str) -> ConvertOutcome {
    convert_auto_with(data, language, None)
}

/// Like `convert_auto`, with explicit per-track vocal-export overrides.
pub fn convert_auto_with(
    data: &[u8],
    language: &str,
    overrides: Option<&HashMap<usize, bool>>,
) -> ConvertOutcome {
    use crate::engine::musescore as ms;
    use crate::engine::musicxml as mx;
    let fail = |m: String| ConvertOutcome {
        engine_inputs: None,
        pronunciation_words: Vec::new(),
        ok: false,
        msg: Some(m),
        svp: None,
        topology: SourceTopology::default(),
        source_warnings: Vec::new(),
        tracks: vec![],
        n_tracks: 0,
        placed: 0,
        bundle_ready: false,
        projection: ProjectionEvidence::default(),
    };
    if mx::is_zip(data) {
        match (mx::zip_has_musicxml(data), ms::zip_has_mscx(data)) {
            (true, true) => {
                return fail(
                    "archive contains ambiguous score formats (MusicXML and MuseScore)".into(),
                )
            }
            (true, false) => {
                return match mx::parse(data) {
                    Ok(midi) => convert_midi_with(&midi, language, overrides),
                    Err(e) => fail(format!("unreadable MusicXML ({})", e)),
                };
            }
            (false, true) => {
                return match ms::parse(data) {
                    Ok(midi) => convert_midi_with(&midi, language, overrides),
                    Err(e) => fail(format!("unreadable MuseScore ({})", e)),
                };
            }
            (false, false) => {}
        }
        return fail(
            "archive contains no recognized score (neither MusicXML nor MuseScore)".into(),
        );
    }
    if mx::looks_like_xml(data) {
        if ms::is_musescore_xml(data) {
            return match ms::parse(data) {
                Ok(midi) => convert_midi_with(&midi, language, overrides),
                Err(e) => fail(format!("unreadable MuseScore ({})", e)),
            };
        }
        return match mx::parse(data) {
            Ok(midi) => convert_midi_with(&midi, language, overrides),
            Err(e) => fail(format!("unreadable MusicXML ({})", e)),
        };
    }
    let midi = match midi::parse(data) {
        Ok(m) => m,
        Err(e) => return fail(format!("unreadable file ({})", e)),
    };
    convert_midi_with(&midi, language, overrides)
}

pub fn convert_bytes(data: &[u8], language: &str) -> ConvertOutcome {
    let midi = match midi::parse(data) {
        Ok(m) => m,
        Err(e) => {
            return ConvertOutcome {
                engine_inputs: None,
                pronunciation_words: Vec::new(),
                ok: false,
                msg: Some(format!("unreadable file ({})", e)),
                svp: None,
                topology: SourceTopology::default(),
                source_warnings: Vec::new(),
                tracks: vec![],
                n_tracks: 0,
                placed: 0,
                bundle_ready: false,
                projection: ProjectionEvidence::default(),
            }
        }
    };
    convert_midi(&midi, language)
}

/// Conversion from an intermediate MIDI structure (shared by native MIDI and
/// MusicXML, which produces the same structure).
pub fn convert_midi(midi: &Midi, language: &str) -> ConvertOutcome {
    convert_midi_with(midi, language, None)
}

/// Like `convert_midi`, with user overrides: `overrides[track_id] = true`
/// requests a vocal-note projection, while `false` leaves the track in the
/// full-score reference mix only. Source roles never change.
///
/// Gates on the default target. A caller exporting anything else must use
/// [`convert_midi_with_target`], because the timing a target accepts is part of
/// the analysis verdict this returns.
pub fn convert_midi_with(
    midi: &Midi,
    language: &str,
    overrides: Option<&HashMap<usize, bool>>,
) -> ConvertOutcome {
    convert_midi_with_target(midi, language, overrides, ExportTarget::default())
}

/// Like `convert_midi_with`, gating on the target the caller will export to.
///
/// The target belongs here rather than at the write boundary because a target's
/// refusal to represent this timing is observable at *analysis* time: the
/// frontend's "convertible" verdict comes from this function, and 480 USTX ticks
/// accept a strictly smaller set of sources than Synthesizer V blicks do.
pub fn convert_midi_with_target(
    midi: &Midi,
    language: &str,
    overrides: Option<&HashMap<usize, bool>>,
    target: ExportTarget,
) -> ConvertOutcome {
    convert_midi_with_profile(
        midi,
        language,
        overrides,
        target,
        PronunciationProfile::Default,
    )
}

/// Shared analysis/direct/bundle policy entry point. SVP always retains the
/// default behavior, irrespective of a saved OpenUtau pronunciation selection.
pub fn convert_midi_with_profile(
    midi: &Midi,
    language: &str,
    overrides: Option<&HashMap<usize, bool>>,
    target: ExportTarget,
    profile: PronunciationProfile,
) -> ConvertOutcome {
    let snapshot = crate::pronunciation::current_snapshot();
    convert_midi_with_snapshot(
        midi,
        language,
        overrides,
        target,
        profile,
        snapshot.as_deref(),
    )
}

pub fn convert_midi_with_snapshot(
    midi: &Midi,
    language: &str,
    overrides: Option<&HashMap<usize, bool>>,
    target: ExportTarget,
    profile: PronunciationProfile,
    snapshot: Option<&crate::pronunciation::Snapshot>,
) -> ConvertOutcome {
    convert_midi_with_snapshot_and_predictor(
        midi, language, overrides, target, profile, snapshot, None,
    )
}

/// Injectable French liaison seam; ordinary library conversion stays offline.
pub fn convert_midi_with_predictor(
    midi: &Midi,
    language: &str,
    overrides: Option<&HashMap<usize, bool>>,
    target: ExportTarget,
    profile: PronunciationProfile,
    predictor: Option<&dyn crate::engine::lectura::LiaisonPredictor>,
) -> ConvertOutcome {
    let snapshot = crate::pronunciation::current_snapshot();
    convert_midi_with_snapshot_and_predictor(
        midi,
        language,
        overrides,
        target,
        profile,
        snapshot.as_deref(),
        predictor,
    )
}

fn convert_midi_with_snapshot_and_predictor(
    midi: &Midi,
    language: &str,
    overrides: Option<&HashMap<usize, bool>>,
    target: ExportTarget,
    profile: PronunciationProfile,
    snapshot: Option<&crate::pronunciation::Snapshot>,
    predictor: Option<&dyn crate::engine::lectura::LiaisonPredictor>,
) -> ConvertOutcome {
    let profile = profile.for_target(target);
    let fail = |msg: String| ConvertOutcome {
        engine_inputs: None,
        pronunciation_words: Vec::new(),
        ok: false,
        msg: Some(msg),
        svp: None,
        // Parsing succeeded, so a projection refusal must not erase the
        // source Part/staff/voice evidence from diagnostics or manifests.
        topology: midi.topology.clone(),
        source_warnings: staff_link_warnings(midi),
        tracks: vec![],
        n_tracks: 0,
        placed: 0,
        bundle_ready: false,
        projection: ProjectionEvidence::default(),
    };
    let engine_inputs = if snapshot.is_some() {
        // Midi and its nested source evidence contain only ordered Vec/BTree
        // collections. Stream them; never build a whole-source debug string.
        let ordered: BTreeMap<_, _> = overrides
            .into_iter()
            .flatten()
            .map(|(k, v)| (*k, *v))
            .collect();
        match crate::pronunciation::bounded_debug_digest(
            &(
                midi,
                language,
                ordered,
                target,
                profile,
                snapshot.map(|s| s.corrections.identity()),
            ),
            crate::pronunciation::MAX_RETAINED_BYTES,
        ) {
            Ok((digest, _)) => Some(digest),
            Err(error) => return fail(error.to_string()),
        }
    } else {
        None
    };
    if let Some(snapshot) = snapshot.filter(|s| s.sealed) {
        if let Err(error) = snapshot.work.check() {
            return fail(error.to_string());
        }
        if let Some(cached) = &snapshot.analysis_outcome {
            if cached.engine_inputs != engine_inputs || engine_inputs.is_none() {
                let mut refused = fail("PRONUNCIATION_SNAPSHOT_STALE: engine inputs differ from analysis; analyse again".into());
                refused.source_warnings.push(Diagnostic {
                    code: "PRONUNCIATION_SNAPSHOT_STALE".into(),
                    severity: DiagnosticSeverity::Warning,
                    message: "Engine inputs differ from analysis; analyse again".into(),
                    source_id: None,
                });
                return refused;
            }
            return (**cached).clone();
        }
    }
    let tpb = match midi.time_base {
        TimeBase::PulsesPerQuarter(0) => {
            return fail("MIDI PPQ division must be non-zero".into());
        }
        TimeBase::PulsesPerQuarter(ppq) if midi.ticks_per_beat == 0 => {
            return fail(format!(
                "MIDI PPQ division must be non-zero (time base declares {ppq})"
            ));
        }
        TimeBase::PulsesPerQuarter(ppq) if midi.ticks_per_beat != ppq => {
            return fail(format!(
                "inconsistent MIDI PPQ values: time base declares {ppq}, \
                 ticks_per_beat declares {}",
                midi.ticks_per_beat
            ));
        }
        TimeBase::PulsesPerQuarter(ppq) => ppq,
        TimeBase::Smpte { .. } => {
            return fail(
                "SMPTE-timed MIDI is preserved but SVP projection is not supported yet".into(),
            );
        }
    };
    if midi.format == 2 {
        return fail(
            "MIDI format 2 contains independent sequences and cannot be flattened safely".into(),
        );
    }
    let (meter, meter_evidence) = match read_meter(midi, tpb) {
        Ok(meter) => meter,
        Err(error) => {
            return fail(format!("MIDI meter cannot be projected safely: {error}"));
        }
    };

    let mut projected_tracks: Vec<ProjectedTrack> = Vec::new();
    let mut pending_tracks: Vec<(usize, Vec<String>, ProjectedTrack)> = Vec::new();
    let mut report: Vec<TrackReport> = Vec::new();
    let mut total_placed = 0usize;
    let mut projection = ProjectionEvidence::default();
    let performance = match crate::engine::performance::normalize(midi) {
        Ok(performance) => performance,
        Err(error) => return fail(error),
    };
    let notes_by_track: Vec<_> = midi.tracks.iter().map(extract_notes).collect();
    let tokens_by_track: Vec<_> = midi.tracks.iter().map(track_tokens).collect();
    let external = resolve_external_lyrics(midi, &notes_by_track, &tokens_by_track, tpb);

    for (index, track) in midi.tracks.iter().enumerate() {
        let notes = &notes_by_track[index];
        let source_note_count = source_note_count(track);
        let all_tokens = &tokens_by_track[index];
        let two_encodings = states_two_lyric_encodings(all_tokens);
        let own_tokens: Vec<TimedLyric> =
            own_lyric_tokens(all_tokens).into_iter().cloned().collect();
        let own_tokens = &own_tokens;
        let source_binding = external.binding_for_source(index);
        let source_binding_active = source_binding.filter(|binding| {
            overrides.and_then(|map| map.get(&binding.target_track).copied()) != Some(false)
        });
        let source_projected = source_binding_active
            .map(|binding| binding.assignment.len())
            .unwrap_or_default();
        let name = if track.name.is_empty() {
            format!("Track {}", track.source.source_track)
        } else {
            track.name.clone()
        };
        if notes.is_empty() {
            let lyric_status = lyric_status(track, source_projected);
            let source_role = source_role(
                track,
                !own_tokens.is_empty(),
                source_note_count,
                &lyric_status,
            );
            let mut warnings = track_warnings(
                track,
                &lyric_status,
                source_role,
                TrackNoteCounts {
                    source: source_note_count,
                    projectable: 0,
                    merged_ties: 0,
                },
                !own_tokens.is_empty(),
                overrides.and_then(|map| map.get(&index).copied()),
            );
            append_external_warnings(
                &mut warnings,
                midi,
                &external,
                index,
                source_binding_active.is_some(),
            );
            report.push(TrackReport {
                id: index,
                source_id: track.id.clone(),
                track: name,
                notes: source_note_count,
                role: if own_tokens.is_empty() {
                    "metadata".into()
                } else {
                    "lyrics".into()
                },
                placed: 0,
                source_role,
                lyric_status,
                export_representation: ExportRepresentation::SourceOnly,
                requires_voice_assignment: false,
                warnings,
            });
            continue;
        }
        let lanes = ordered_lanes(&attached_lanes(notes));
        let attached = !lanes.is_empty();
        let mut unplaced_verses = 0usize;
        let mut merged_lanes = 0usize;
        let target_binding = external.binding_for_target(index).filter(|binding| {
            overrides.and_then(|map| map.get(&binding.target_track).copied()) != Some(false)
        });
        let assignment = if let Some(binding) = target_binding {
            binding.assignment.clone()
        } else if source_binding_active.is_some() {
            // The source tokens have proven ownership on another track. Do
            // not also duplicate them onto this track's unrelated notes.
            HashMap::new()
        } else if track.text_profile == MidiTextProfile::KaraokeLyrics {
            karaoke_assignment(own_tokens, notes, tpb)
        } else {
            exact_assignment(own_tokens, notes)
        };

        let source_vocal = attached || !assignment.is_empty();
        let explicit_override = overrides.and_then(|map| map.get(&index).copied());
        let sing = explicit_override.unwrap_or(source_vocal) && projectable_note_count(notes) > 0;
        let mut placed = 0usize;
        let mut lyric_diagnostics: Vec<Diagnostic> = Vec::new();
        if sing {
            let no_assignment = HashMap::new();
            // Stacked verses under one melody are alternatives, not simultaneous
            // voices: the score plays the music again and sings the next verse.
            // When the repeat provides a pass per verse, project one track that
            // follows that reading. On a score played once, rows that never
            // want the same instant are not stacked at all -- one line written
            // in several rows -- so they also belong together. Otherwise there
            // is no place to put the extra verses, so keep a track each and say
            // so.
            let groups: Vec<Vec<String>> = if lanes.is_empty() {
                vec![Vec::new()]
            } else if lanes.len() > 1 && repeat_passes(notes) >= lanes.len() {
                vec![lanes.clone()]
            } else if lanes.len() > 1
                && repeat_passes(notes) == 1
                && !lanes_compete_for_an_instant(notes)
            {
                merged_lanes = lanes.len();
                vec![lanes.clone()]
            } else {
                lanes.iter().map(|lane| vec![lane.clone()]).collect()
            };
            if groups.len() > 1 {
                unplaced_verses = groups.len() - 1;
            }
            for group in &groups {
                let standalone = if group.is_empty() {
                    &assignment
                } else {
                    &no_assignment
                };
                placed += projected_lyric_count(notes, group, standalone, profile);
                let lane_name = match group.as_slice() {
                    [lane] if lanes.len() > 1 => format!("{name} — lyric lane {lane}"),
                    _ => name.clone(),
                };
                let projected_track = prepare_track(
                    &lane_name,
                    notes,
                    TrackProjection {
                        source_track_id: &track.id,
                        performance: &performance,
                        lanes: group,
                        standalone,
                        profile,
                        diagnostics: &mut lyric_diagnostics,
                    },
                );
                pending_tracks.push((index, group.clone(), projected_track));
            }
        }
        total_placed += placed;
        let projectable_notes = projectable_note_count(notes);
        let standalone_with_attached_lanes = attached && !own_tokens.is_empty();
        let status_projected = if source_binding_active.is_some() {
            source_projected
        } else if target_binding.is_some() {
            0
        } else {
            placed
        };
        let mut lyric_status = lyric_status(track, status_projected);
        if standalone_with_attached_lanes {
            lyric_status.state = LyricStatusState::Ambiguous;
        }
        let source_role = source_role(track, source_vocal, source_note_count, &lyric_status);
        let requires_voice_assignment = sing && projectable_notes > 0;
        let export_representation = if requires_voice_assignment {
            ExportRepresentation::VocalNotesAndReferenceMix
        } else {
            ExportRepresentation::ReferenceMixMember
        };
        let mut warnings = track_warnings(
            track,
            &lyric_status,
            source_role,
            TrackNoteCounts {
                source: source_note_count,
                projectable: projectable_notes,
                merged_ties: if sing {
                    notes
                        .iter()
                        .filter(|note| {
                            if !note.allows_vocal()
                                || note.pitch.is_some()
                                || note.duration == 0
                                || note.source.unpitched.is_some()
                            {
                                return false;
                            }
                            let typed_tie = note.source.continuity.as_ref().is_some_and(|proof| {
                                proof.incoming_tie.as_ref().is_some_and(|tie| {
                                    tie.tail.source_id == note.source.id
                                        && tie.tail.occurrence == note.source.occurrence
                                        && tie.tail.playback_segment == proof.playback_segment
                                        && tie.contact_tick == note.onset
                                })
                            });
                            typed_tie
                                || midi.score_intensity.as_ref().is_some_and(|input| {
                                    input.ties.contains_key(&(
                                        note.source.id.clone(),
                                        note.source.occurrence,
                                        note.onset,
                                    ))
                                })
                        })
                        .count()
                } else {
                    0
                },
            },
            source_vocal,
            explicit_override,
        );
        append_external_warnings(
            &mut warnings,
            midi,
            &external,
            index,
            source_binding_active.is_some() || target_binding.is_some(),
        );
        // A chord carrying one word can mean two different things, and which one
        // was read decides how many notes sing it. Never leave that silent: the
        // reading is a decision about the music, and the evidence behind it is
        // what lets a user tell a wrong call from a badly written score.
        // Two lyric elements claiming the same verse is the source contradicting
        // itself. An exact duplicate is a notation artefact and harmless — the
        // projector sings it once — but two *different* words cannot both be
        // sung, and the one that loses would vanish with nothing said.
        let contradicting = track
            .events
            .iter()
            .filter(|event| matches!(&event.kind, Kind::NoteOn(note) if note.velocity != Some(0)))
            .filter(|event| {
                let Kind::NoteOn(note) = &event.kind else {
                    return false;
                };
                let mut claimed: HashMap<&str, &str> = HashMap::new();
                note.lyrics.iter().any(|lyric| {
                    let midi::LyricState::Text(text) = &lyric.state else {
                        return false;
                    };
                    claimed
                        .insert(lyric.lane.as_str(), text.as_str())
                        .is_some_and(|previous| previous != text)
                })
            })
            .count();
        if contradicting > 0 {
            warnings.push(report_warning(
                LYRIC_VERSE_CLAIMED_TWICE,
                DiagnosticSeverity::Warning,
                format!(
                    "{contradicting} note(s) carry two different words for the same verse. \
                     The source numbers a verse with its own field and omits it only for the \
                     first, so both words claim verse 1 and only the first is sung; the other \
                     stays in the source. Number the second verse in the score to sing it."
                ),
                &track.id,
            ));
        }
        if two_encodings {
            warnings.push(report_warning(
                TWO_LYRIC_ENCODINGS,
                DiagnosticSeverity::Info,
                "This track writes its words twice, once as Soft Karaoke text and once as MIDI                  lyric events. The karaoke stream is the one this file is built around and the                  one carrying its line controls, so it is the one sung; the duplicate stays in                  the preserved source. Where the two disagree, the karaoke text is what you                  will hear.",
                &track.id,
            ));
        }
        if let Some((reading, evidence)) = &track.chord_reading {
            let message = match reading {
                midi::ChordReading::Harmonised => format!(
                    "Chords here are read as harmony, so every note of a chord sings the word \
                     written under it: {evidence}."
                ),
                midi::ChordReading::Reduction => format!(
                    "Chords here are read as an accompaniment under one singer, so the highest \
                     note of a chord sings the word written under it and the notes below it are \
                     kept without one: {evidence}."
                ),
            };
            warnings.push(report_warning(
                CHORD_READING,
                DiagnosticSeverity::Info,
                message,
                &track.id,
            ));
        }
        if merged_lanes > 1 {
            warnings.push(report_warning(
                "LYRIC_LANES_READ_AS_ONE_LINE",
                DiagnosticSeverity::Info,
                format!(
                    "The words of this melody are written across {merged_lanes} lyric rows, but \
                     no note carries more than one of them and no two of them are ever sung at \
                     the same instant. They are one sung line written in several rows, not \
                     stacked verses, so they are projected as a single track."
                ),
                &track.id,
            ));
        }
        if unplaced_verses > 0 {
            warnings.push(report_warning(
                "LYRIC_VERSES_EXCEED_REPEAT_PASSES",
                DiagnosticSeverity::Info,
                "The source stacks more verses under this melody than the repeat structure \
                 plays it back, so the extra verses keep a track of their own at the same \
                 instants instead of being sung one pass after the other.",
                &track.id,
            ));
        }
        if standalone_with_attached_lanes {
            warnings.push(report_warning(
                "STANDALONE_LYRICS_LEFT_SOURCE_ONLY",
                DiagnosticSeverity::Warning,
                "Standalone lyric events coexist with note-owned lyric lanes. They remain \
                 source-only because choosing a lane or duplicating vocal notes would guess.",
                &track.id,
            ));
        }
        if sing
            && placed == 0
            && matches!(
                lyric_status.state,
                LyricStatusState::SourceOwned | LyricStatusState::Unsupported
            )
        {
            lyric_status.state = LyricStatusState::Ambiguous;
            warnings.push(report_warning(
                "LYRIC_PROJECTION_AMBIGUOUS",
                DiagnosticSeverity::Warning,
                "Source lyrics were preserved but could not be assigned to vocal notes without guessing.",
                &track.id,
            ));
        }
        // Appended last, and per note rather than aggregated, because each one
        // names the exact note whose word the target's application will read
        // differently. Empty for every target that reinterprets nothing.
        // One vector is shared by every lane group of this source track, and each
        // group walks the same notes. With verses stacked under one melody and no
        // repeat pass per verse, a word common to several passes is therefore
        // reported once per group with an identical code, message and note ID, so
        // the per-note audit would overstate how many notes are affected. Keep the
        // first of each identical triple; a genuinely different message on the same
        // note is a different reinterpretation and must survive.
        let mut seen: BTreeSet<(String, Option<String>, String)> = BTreeSet::new();
        warnings.extend(lyric_diagnostics.into_iter().filter(|diagnostic| {
            seen.insert((
                diagnostic.code.clone(),
                diagnostic.source_id.clone(),
                diagnostic.message.clone(),
            ))
        }));
        report.push(TrackReport {
            id: index,
            source_id: track.id.clone(),
            track: name,
            notes: source_note_count,
            role: if sing {
                "vocal".into()
            } else {
                "backing".into()
            },
            placed,
            source_role,
            lyric_status,
            export_representation,
            requires_voice_assignment,
            warnings,
        });
    }

    let disabled: BTreeSet<_> = overrides
        .into_iter()
        .flat_map(|map| map.iter())
        .filter_map(|(index, sing)| (!*sing).then_some(*index))
        .collect();
    let mut candidate_budget = continuity::Budget::default();
    let candidates = match continuity::candidate_projections(
        &pending_tracks,
        &notes_by_track,
        &disabled,
        &candidate_budget,
    ) {
        Ok(candidates) => candidates,
        Err(error) => return fail(error),
    };
    let candidate_start = pending_tracks.len();
    let mut candidate_contexts = BTreeMap::new();
    for (index, group, orders) in candidates {
        if let std::collections::btree_map::Entry::Vacant(entry) = candidate_contexts.entry(index) {
            let context =
                match CandidateTrackContext::new(&notes_by_track[index], &candidate_budget) {
                    Ok(context) => context,
                    Err(error) => return fail(error),
                };
            entry.insert(context);
        }
        let context = &candidate_contexts[&index];
        let mut diagnostics = Vec::new();
        let assignment = HashMap::new();
        let projection = TrackProjection {
            source_track_id: &midi.tracks[index].id,
            performance: &performance,
            lanes: &group,
            standalone: &assignment,
            profile,
            diagnostics: &mut diagnostics,
        };
        let indices = match context.selected_indices(
            &notes_by_track[index],
            &orders,
            &projection,
            &candidate_budget,
        ) {
            Ok(indices) => indices,
            Err(error) => return fail(error),
        };
        let track = prepare_track_indices(
            &midi.tracks[index].name,
            &notes_by_track[index],
            indices.into_iter(),
            &context.lyrics,
            projection,
        );
        report[index].warnings.extend(diagnostics);
        pending_tracks.push((index, group, track));
    }
    if let Err(error) = continuity::resolve_bounded(
        &mut pending_tracks,
        &notes_by_track,
        &mut report,
        &performance,
        &mut candidate_budget,
    ) {
        return fail(error);
    }
    // Recovery moves admitted atoms to an existing sung owner. Unresolved
    // candidate frames never create vocals or empty technical output lanes.
    for (_, _, track) in &mut pending_tracks[candidate_start..] {
        track.notes.clear();
    }
    if let Err(error) = crate::engine::performance::bind_selected_score_attacks(
        midi,
        &performance,
        &mut pending_tracks,
    ) {
        return fail(error);
    }
    let mut pronunciation_words = Vec::new();
    if profile == PronunciationProfile::Automatic {
        let mut tracks: Vec<_> = pending_tracks
            .iter_mut()
            .map(|(_, _, track)| track)
            .collect();
        let diagnostics =
            crate::engine::language::route_tracks_with_snapshot(&mut tracks, snapshot);
        // A chord can put the first syllable on technical members and the
        // next on the original lane. Qualify those words from selected source
        // attacks only. Confirmed memory still has the last word below.
        let mut selected = BTreeSet::new();
        let mut routed = BTreeSet::new();
        for note in tracks.iter().flat_map(|track| &track.notes) {
            use crate::engine::projection::PronunciationLanguage::{English, French};
            if !matches!(note.pronunciation_language, Some(English | French)) {
                continue;
            }
            if let Some(key) = projected_french_source_key(note) {
                if note.pronunciation_language == Some(French) {
                    routed.insert(key.clone());
                }
                selected.insert(key);
            }
        }
        if selected.len() > routed.len() && !routed.is_empty() {
            let recovered = french_source_context(
                midi,
                &notes_by_track,
                Some(&selected),
                Some(&routed),
                None,
                &mut Vec::new(),
            );
            if !recovered.is_empty() {
                for note in tracks.iter_mut().flat_map(|track| &mut track.notes) {
                    if projected_french_source_key(note)
                        .is_some_and(|key| recovered.contains_key(&key))
                    {
                        note.pronunciation_language =
                            Some(crate::engine::projection::PronunciationLanguage::French);
                    }
                }
            }
        }
        pronunciation_words = tracks
            .iter()
            .flat_map(|track| crate::engine::language::complete_words(track))
            .collect();
        if let Some(snapshot) = snapshot {
            let memory_diagnostics = crate::pronunciation::memory::apply_languages(
                &mut tracks,
                snapshot,
                &pronunciation_words,
            );
            if let Some((index, _, _)) = pending_tracks.first() {
                report[*index].warnings.extend(memory_diagnostics);
            }
        }
        for ((index, _, _), diagnostics) in pending_tracks.iter().zip(diagnostics) {
            report[*index].warnings.extend(diagnostics);
        }
    }
    let automatic_french: BTreeSet<(String, u32, String)> =
        if profile == PronunciationProfile::Automatic {
            pending_tracks
                .iter()
                .flat_map(|(_, _, track)| &track.notes)
                .filter(|note| {
                    note.pronunciation_language
                        == Some(crate::engine::projection::PronunciationLanguage::French)
                })
                .filter_map(projected_french_source_key)
                .collect()
        } else {
            BTreeSet::new()
        };
    let mut lookup_warnings = Vec::new();
    let contextual_predictor = (target == ExportTarget::Ustx)
        .then_some(predictor)
        .flatten();
    let contextual_french = match profile {
        PronunciationProfile::FrenchMillefeuille => french_source_context(
            midi,
            &notes_by_track,
            None,
            None,
            contextual_predictor,
            &mut lookup_warnings,
        ),
        PronunciationProfile::Automatic => french_source_context(
            midi,
            &notes_by_track,
            Some(&automatic_french),
            None,
            contextual_predictor,
            &mut lookup_warnings,
        ),
        _ => HashMap::new(),
    };
    let mut left_out_by_track = vec![0usize; midi.tracks.len()];
    let mut voices_by_track = vec![0usize; midi.tracks.len()];
    let reading_snapshot = snapshot
        .filter(|_| target == ExportTarget::Ustx && profile == PronunciationProfile::Automatic);
    for (index, _, mut track) in pending_tracks {
        if let Some(snapshot) = reading_snapshot {
            report[index]
                .warnings
                .extend(crate::pronunciation::reading::apply(
                    &mut track,
                    snapshot,
                    &pronunciation_words,
                    true,
                ));
        }
        let mut track = finish_track(
            track,
            target,
            profile,
            &contextual_french,
            &mut report[index].warnings,
            predictor,
        );
        if let Some(snapshot) = reading_snapshot {
            report[index]
                .warnings
                .extend(crate::pronunciation::reading::apply(
                    &mut track,
                    snapshot,
                    &pronunciation_words,
                    false,
                ));
        }
        let (sung_track, left_out) = drop_untexted(track);
        left_out_by_track[index] += left_out;
        if !sung_track.notes.is_empty() {
            let voices = split_simultaneous_voices(sung_track);
            voices_by_track[index] = voices_by_track[index].max(voices.len());
            projected_tracks.extend(voices);
        }
    }
    for (index, track) in midi.tracks.iter().enumerate() {
        let warnings = &mut report[index].warnings;
        let simultaneous_voices = voices_by_track[index];
        let untexted_left_out = left_out_by_track[index];
        if simultaneous_voices > 1 {
            warnings.push(report_warning(
                SIMULTANEOUS_VOICES_SPLIT,
                DiagnosticSeverity::Info,
                format!(
                    "This line sounds up to {simultaneous_voices} notes at once, so it is sung as \
                     {simultaneous_voices} lanes of one voice each. A vocal track sings one note \
                     at a time in both targets: Synthesizer V would sing one note of the stack \
                     and OpenUtau would mark the others as overlapping and sing none. Every note \
                     keeps its own pitch, instant, length and word."
                ),
                &track.id,
            ));
        }
        if untexted_left_out > 0 {
            warnings.push(report_warning(
                UNTEXTED_NOTES_LEFT_OUT,
                DiagnosticSeverity::Info,
                format!(
                    "{untexted_left_out} note(s) of this track carry no lyric, so they are not \
                     written into the vocal project: a note with no word is not something a \
                     singer can be asked to sing, and OpenUtau marks an empty lyric as an error. \
                     They remain byte-exact in the preserved source and audible in this Part's \
                     rendered stem."
                ),
                &track.id,
            ));
        }
        let mut seen = BTreeSet::new();
        warnings.retain(|diagnostic| {
            seen.insert((
                diagnostic.code.clone(),
                diagnostic.source_id.clone(),
                diagnostic.message.clone(),
            ))
        });
    }

    // Only final editable notes establish note/lyric ownership. Union retained
    // records across every lyric lane; an exclusion in one lane cannot erase a
    // representation in another. The existing retention predicate is authoritative.
    projection.source_ids.extend(
        projected_tracks
            .iter()
            .flat_map(|track| &track.notes)
            .filter_map(|note| note.source_evidence.as_ref())
            .flat_map(NoteEvidence::source_ids)
            .map(str::to_owned),
    );
    let (tempo, tempo_evidence) = read_tempo(midi);
    projection.source_ids.extend(meter_evidence);
    projection.source_ids.extend(tempo_evidence);
    let projected = ProjectedProject {
        pronunciation_profile: profile,
        ticks_per_beat: tpb,
        language: language.to_string(),
        meters: meter,
        tempos: tempo,
        tracks: projected_tracks,
    };
    // A target's refusal to represent this timing is observable behaviour, not
    // an export detail: `convert_files(write=false)` is the analysis path, and
    // its verdict is what the frontend reports as "convertible". Letting the
    // refusal wait until a file is written would make Verse call an
    // unprojectable source fine and then fail at export. So the target is asked
    // now and its answer discarded; the write boundary rebuilds it
    // deterministically from the same projection.
    //
    // The target asked is the caller's, and it is the single place the seam is
    // not one-directional. It has to be the caller's: Synthesizer V positions a
    // quarter note at 705_600_000 blicks while OpenUtau fixes 480 integer ticks,
    // and 705_600_000 / 480 is exact, so the set of sources OpenUtau can
    // represent is a strict subset — `480 = 2^5 * 3 * 5` cannot express a
    // septuplet. Asking one target on behalf of another would clear a source the
    // other must refuse, and the refusal would resurface at export, which is the
    // very thing the paragraph above exists to prevent.
    // A complete bundle now carries the chosen target's own project, so its
    // availability follows that target too. It was asked of Synthesizer V while a
    // bundle could only hold a `.svp`; keeping that would offer a bundle button for
    // a source the bundle then refuses, which is the failure this whole block
    // exists to prevent.
    // Asked before any target, and with its own wording, because a lane that
    // sounds two notes at once is neither target's doing: both are monophonic,
    // and the adapters decompose simultaneity into lanes so this cannot reach
    // them. Only Synthesizer V would accept it, and it would sing one note of
    // the stack.
    if let Some(violation) = projected.monophony_violation() {
        return fail(format!("a projection lane is not monophonic: {violation}"));
    }
    if let Err(error) = crate::engine::target::validate_for(target, &projected) {
        // Synthesizer V keeps 0.4.9's wording verbatim, because every refusal it
        // can raise really is a timing refusal. OpenUtau also refuses a syllable
        // split, a chord in one monophonic lane and a held syllable across a gap,
        // none of which is about timing, so telling the user to fix timing would
        // send them after the wrong thing.
        return fail(match target {
            ExportTarget::Svp => format!("source timing cannot be projected safely: {error}"),
            ExportTarget::Ustx => format!(
                "the source cannot be projected safely to {}: {error}",
                target.display_name()
            ),
        });
    }
    let mut transfers = match crate::engine::target::performance_report(target, &projected) {
        Ok(transfers) => transfers,
        Err(error) => {
            return fail(format!(
                "source performance cannot be projected safely to {}: {error}",
                target.display_name()
            ))
        }
    };
    let mut performance_budget = crate::engine::target::performance::Budget::default();
    let accounting = (|| -> Result<(), String> {
        use crate::engine::performance::{Dimension, PerformanceTransfer, TransferStatus};
        let source_issues = crate::engine::target::performance::source_only_issue_reports(
            &performance,
            &transfers,
            midi.ticks_per_beat,
            &mut performance_budget,
        )?;
        transfers.extend(source_issues);
        if transfers
            .iter()
            .any(|transfer| transfer.intensity.is_some())
        {
            for (target_track, track) in projected.tracks.iter().enumerate() {
                performance_budget.work(track.notes.len())?;
                for note in &track.notes {
                    let Some(evidence) = &note.source_evidence else {
                        continue;
                    };
                    let Some(origin) = &evidence.origin else {
                        continue;
                    };
                    performance_budget.references(1)?;
                    performance_budget.text(
                        evidence
                            .note_id
                            .len()
                            .saturating_add(origin.track_id.len())
                            .saturating_add(track.source_track_id.len())
                            .saturating_add(std::mem::size_of::<
                                crate::engine::projection::IntensityNoteProjection,
                            >()),
                    )?;
                    let intensity_attack_note_id = origin
                        .continuation
                        .as_ref()
                        .filter(|link| {
                            link.kind == crate::engine::projection::ContinuationKind::Tie
                        })
                        .and_then(|link| link.intensity_attack_note_id.as_deref());
                    if let Some(id) = intensity_attack_note_id {
                        performance_budget.text(id.len())?;
                    }
                    projection.intensity_note_owners.push(
                        crate::engine::projection::IntensityNoteProjection {
                            note_id: evidence.note_id.clone(),
                            intensity_attack_note_id: intensity_attack_note_id.map(str::to_owned),
                            source_track_id: origin.track_id.clone(),
                            target_track,
                            destination_track_id: track.source_track_id.clone(),
                            start_tick: note.onset_ticks,
                            end_tick: note
                                .onset_ticks
                                .checked_add(note.duration_ticks)
                                .ok_or("Intensity projection ownership interval overflows")?,
                        },
                    );
                }
            }
        }
        let mut accounted = BTreeSet::new();
        for transfer in &transfers {
            performance_budget.ids(&transfer.source_ids)?;
            accounted.extend(transfer.source_ids.iter().cloned());
        }
        performance_budget.work(performance.events.len())?;
        let mut unowned =
            std::collections::BTreeMap::<(String, Dimension), (u32, u32, Vec<String>)>::new();
        for (id, event) in &performance.events {
            if accounted.contains(id) {
                continue;
            }
            performance_budget.references(1)?;
            performance_budget.text(id.len())?;
            let entry = unowned
                .entry((event.track_id.clone(), event.dimension))
                .or_insert((event.tick, event.tick, Vec::new()));
            entry.0 = entry.0.min(event.tick);
            entry.1 = entry.1.max(event.tick);
            entry.2.push(id.clone());
        }
        for ((track_id, dimension), (start_tick, end_tick, source_ids)) in unowned {
            transfers.push(PerformanceTransfer { intensity: None, track_id, target_track: None, dimension, start_tick, end_tick,
                source_ids, note_ids: Vec::new(), status: TransferStatus::Unsupported,
                message: "Source performance has no eligible editable ownership span. This includes unprojected channels, superseded state and endpoint/post-note events; source/stem retention does not imply an active vocal curve.".into() });
        }
        Ok(())
    })();
    if let Err(error) = accounting {
        return fail(error);
    }
    let mut seen_performance = BTreeSet::new();
    for transfer in transfers {
        use crate::engine::performance::TransferStatus;
        let mapped = transfer.status == TransferStatus::Mapped;
        let code = match transfer.status {
            TransferStatus::Mapped => "MIDI_PERFORMANCE_MAPPED",
            TransferStatus::Unsupported => "MIDI_PERFORMANCE_UNSUPPORTED",
            TransferStatus::RepresentationLimit => "MIDI_PERFORMANCE_REPRESENTATION_LIMIT",
        };
        // Charge references and formatted text before constructing strings or
        // event-to-span links. Structured spans store the note list only once.
        if let Err(error) = performance_budget
            .ids(&transfer.note_ids)
            .and_then(|_| performance_budget.ids(&transfer.source_ids))
            .and_then(|_| {
                performance_budget.text(
                    transfer
                        .message
                        .len()
                        .saturating_mul(transfer.source_ids.len().saturating_add(1)),
                )
            })
        {
            return fail(error);
        }
        let message = format!(
            "{} {:?}, target track {:?}, source ticks {}..{}, affected notes [{}], source events [{}]: {}",
            target.display_name(),
            transfer.dimension,
            transfer.target_track,
            transfer.start_tick,
            transfer.end_tick,
            transfer.note_ids.join(", "),
            transfer.source_ids.join(", "),
            transfer.message
        );
        // The diagnostic names all affected notes once. An event-level ledger
        // entry already has its own source ID; repeating the complete event and
        // note inventory in every entry would grow quadratically on dense MIDI.
        // A concise first summary per event; all target/span-specific policies
        // remain in the shared structured table. Repeated string searching and
        // concatenation per contributor would be quadratic for dense curves.
        let policy = format!(
            "{} {:?}: {}",
            target.display_name(),
            transfer.dimension,
            transfer.message
        );
        let span_index = projection.performance_spans.len();
        projection
            .performance_spans
            .push(crate::engine::performance::PerformanceReference {
                intensity: transfer.intensity,
                target: target.extension().into(),
                target_track: transfer.target_track,
                source_track_id: transfer.track_id.clone(),
                dimension: transfer.dimension,
                start_tick: transfer.start_tick,
                end_tick: transfer.end_tick,
                note_ids: transfer.note_ids,
                status: transfer.status,
                detail: transfer.message,
            });
        for source_id in &transfer.source_ids {
            projection
                .performance_refs
                .entry(source_id.clone())
                .or_default()
                .push(span_index);
            let records = if mapped {
                &mut projection.performance_mapped
            } else {
                &mut projection.performance_unmapped
            };
            records
                .entry(source_id.clone())
                .or_insert_with(|| policy.clone());
        }
        if seen_performance.insert((transfer.track_id.clone(), code, message.clone())) {
            if let Some(track_report) = report.iter_mut().find(|r| r.source_id == transfer.track_id)
            {
                track_report.warnings.push(Diagnostic {
                    code: code.into(),
                    severity: if mapped {
                        DiagnosticSeverity::Info
                    } else {
                        DiagnosticSeverity::Warning
                    },
                    message,
                    source_id: transfer.source_ids.first().cloned(),
                });
            }
        }
    }
    let n_tracks = midi.topology.voice_count();
    ConvertOutcome {
        engine_inputs,
        pronunciation_words,
        ok: true,
        msg: None,
        svp: Some(projected),
        topology: midi.topology.clone(),
        source_warnings: staff_link_warnings(midi)
            .into_iter()
            .chain(lookup_warnings)
            .collect(),
        tracks: report,
        n_tracks,
        placed: total_placed,
        // The gate above cleared this target, which is the target the bundle
        // carries, so the bundle is available for exactly the sources the vocal
        // export is.
        bundle_ready: true,
        projection,
    }
}

fn exact_assignment(tokens: &[TimedLyric], notes: &[SourceNote]) -> HashMap<usize, TimedLyric> {
    let mut notes_by_tick: HashMap<u32, Vec<usize>> = HashMap::new();
    let mut tokens_by_tick: HashMap<u32, Vec<&TimedLyric>> = HashMap::new();
    for (index, note) in notes.iter().enumerate() {
        if note.projectable() {
            notes_by_tick.entry(note.onset).or_default().push(index);
        }
    }
    for token in tokens {
        tokens_by_tick.entry(token.tick).or_default().push(token);
    }
    let mut assignment = HashMap::new();
    for (tick, tick_tokens) in tokens_by_tick {
        if tick_tokens.len() != 1 {
            continue;
        }
        let Some(tick_notes) = notes_by_tick.get(&tick) else {
            continue;
        };
        if tick_notes.len() == 1 {
            assignment.insert(tick_notes[0], tick_tokens[0].clone());
        }
    }
    assignment
}

/// Soft Karaoke stores words and melody in separate SMF tracks and commonly
/// offsets lyric events slightly before note-on events. This qualified-profile
/// rule aligns monotonically within half a quarter note. It never creates a
/// token and never applies to generic MIDI Text.
fn karaoke_assignment(
    tokens: &[TimedLyric],
    notes: &[SourceNote],
    ticks_per_beat: u16,
) -> HashMap<usize, TimedLyric> {
    let tolerance = u32::from(ticks_per_beat).div_ceil(2);
    let distance = |left: u32, right: u32| (i64::from(left) - i64::from(right)).unsigned_abs();
    let mut assignment = HashMap::new();
    let mut note_index = 0usize;
    for token in tokens {
        while note_index < notes.len() && !notes[note_index].projectable() {
            note_index += 1;
        }
        if note_index >= notes.len() {
            break;
        }
        while note_index + 1 < notes.len() {
            let mut next = note_index + 1;
            while next < notes.len() && !notes[next].projectable() {
                next += 1;
            }
            if next >= notes.len()
                || distance(notes[next].onset, token.tick)
                    >= distance(notes[note_index].onset, token.tick)
            {
                break;
            }
            note_index = next;
        }
        if distance(notes[note_index].onset, token.tick) <= u64::from(tolerance) {
            assignment.insert(note_index, token.clone());
            note_index += 1;
        }
    }
    assignment
}

#[derive(Clone, Debug)]
struct ExternalLyricBinding {
    source_track: usize,
    target_track: usize,
    assignment: HashMap<usize, TimedLyric>,
    chord_ambiguities: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ExternalLyricStatus {
    Bound {
        target_track: usize,
        chord_ambiguities: usize,
    },
    NoCompleteCandidate,
    AmbiguousCandidates {
        count: usize,
    },
    TargetClaimConflict,
}

#[derive(Default)]
struct ExternalLyricResolution {
    bindings: Vec<ExternalLyricBinding>,
    status_by_source: HashMap<usize, ExternalLyricStatus>,
}

impl ExternalLyricResolution {
    fn binding_for_source(&self, source_track: usize) -> Option<&ExternalLyricBinding> {
        self.bindings
            .iter()
            .find(|binding| binding.source_track == source_track)
    }

    fn binding_for_target(&self, target_track: usize) -> Option<&ExternalLyricBinding> {
        self.bindings
            .iter()
            .find(|binding| binding.target_track == target_track)
    }
}

/// Resolve a lyrics-only KAR stream against source melody notes. A binding is
/// accepted only when every real token maps monotonically and injectively,
/// exactly one non-percussion candidate satisfies that contract, and no other
/// lyric stream claims the same target. Track names and GM programs never
/// participate in the decision.
fn resolve_external_lyrics(
    midi: &Midi,
    notes_by_track: &[Vec<SourceNote>],
    tokens_by_track: &[Vec<TimedLyric>],
    ticks_per_beat: u16,
) -> ExternalLyricResolution {
    // Cross-track lyric ownership is a narrowly qualified KAR repair. Plain
    // MIDI, MusicXML, and MuseScore lyrics remain owned by their source lane;
    // rebinding them would invent score semantics that those formats did not
    // declare.
    if midi.source_format != midi::SourceFormat::KaraokeMidi {
        return ExternalLyricResolution::default();
    }

    let mut resolution = ExternalLyricResolution::default();
    let mut proposals = Vec::new();

    for (source_index, tokens) in tokens_by_track.iter().enumerate() {
        if tokens.is_empty() {
            continue;
        }
        // A drum's words are not a detached vocal lyric stream. Keep them on
        // their source even when another instrument happens to share its timing.
        if notes_by_track[source_index]
            .iter()
            .any(|note| !note.allows_vocal())
        {
            continue;
        }
        let has_text = tokens
            .iter()
            .any(|token| token.origin == TimedLyricOrigin::KaraokeText);
        let has_midi_lyric = tokens
            .iter()
            .any(|token| token.origin == TimedLyricOrigin::MidiLyric);
        if has_text && has_midi_lyric {
            resolution.status_by_source.insert(
                source_index,
                ExternalLyricStatus::AmbiguousCandidates { count: 0 },
            );
            continue;
        }

        // Qualified KAR Text can be transferred only from a lyrics-only
        // source track. A genuine MIDI Lyric stream may coexist with notes,
        // but it stays on its own track when that track already gives a full
        // source-owned assignment.
        if has_text && projectable_note_count(&notes_by_track[source_index]) > 0 {
            continue;
        }
        if has_midi_lyric {
            let owned = karaoke_assignment(tokens, &notes_by_track[source_index], ticks_per_beat);
            if !tokens.is_empty() && owned.len() == tokens.len() {
                continue;
            }
        }

        // A candidate is a source track, not one of its voices. Splitting a
        // harmonised melody into monophonic voices means no single voice holds
        // every syllable any more, and judging voices separately would reject
        // the very track that sings the words. The voices of one source track
        // are therefore weighed together, and a syllable is owned by each voice
        // that sounds it — two voices harmonising a word both sing that word.
        let mut by_source_track: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (target_index, notes) in notes_by_track.iter().enumerate() {
            if target_index == source_index
                || projectable_note_count(notes) == 0
                || !tokens_by_track[target_index].is_empty()
                || !attached_lanes(notes).is_empty()
            {
                continue;
            }
            by_source_track
                .entry(midi.tracks[target_index].source.source_track)
                .or_default()
                .push(target_index);
        }

        let mut candidates = Vec::new();
        for voices in by_source_track.into_values() {
            // The syllables are matched against everything the source track
            // sounds, not against one voice at a time: the matcher consumes one
            // note per syllable, so a voice holding a third of the melody could
            // never account for all of them however well it lines up.
            let mut sounded: Vec<(usize, usize, SourceNote)> = voices
                .iter()
                .flat_map(|target| {
                    notes_by_track[*target]
                        .iter()
                        .enumerate()
                        .map(move |(index, note)| (*target, index, note.clone()))
                })
                .collect();
            sounded.sort_by_key(|(_, _, note)| (note.onset, note.source_order, note.pitch));
            let flattened: Vec<SourceNote> = sounded
                .iter()
                .map(|(_, _, note)| note.clone())
                .collect::<Vec<_>>();
            let matched = karaoke_assignment(tokens, &flattened, ticks_per_beat);
            if matched.len() != tokens.len() {
                continue;
            }

            let mut per_voice: BTreeMap<usize, HashMap<usize, TimedLyric>> = BTreeMap::new();
            for (position, token) in matched {
                let (voice, index, note) = &sounded[position];
                per_voice
                    .entry(*voice)
                    .or_default()
                    .insert(*index, token.clone());
                // Every other voice sounding at that same instant sings the
                // same word. Nothing is chosen between them and nothing is
                // dropped, which is what a harmonised line actually asks for.
                for (other, other_index, other_note) in &sounded {
                    if other != voice && other_note.onset == note.onset {
                        per_voice
                            .entry(*other)
                            .or_default()
                            .insert(*other_index, token.clone());
                    }
                }
            }
            candidates.push(per_voice.into_iter().collect::<Vec<_>>());
        }

        match candidates.len() {
            0 => {
                resolution
                    .status_by_source
                    .insert(source_index, ExternalLyricStatus::NoCompleteCandidate);
            }
            1 => {
                let voices = candidates.pop().expect("one candidate was measured");
                for (target_track, mut assignment) in voices {
                    if assignment.is_empty() {
                        continue;
                    }
                    let chord_ambiguities =
                        remove_chord_ambiguities(&mut assignment, &notes_by_track[target_track]);
                    proposals.push(ExternalLyricBinding {
                        source_track: source_index,
                        target_track,
                        assignment,
                        chord_ambiguities,
                    });
                }
            }
            count => {
                resolution.status_by_source.insert(
                    source_index,
                    ExternalLyricStatus::AmbiguousCandidates { count },
                );
            }
        }
    }

    let mut claims: HashMap<usize, usize> = HashMap::new();
    for proposal in &proposals {
        *claims.entry(proposal.target_track).or_default() += 1;
    }
    for proposal in proposals {
        if claims.get(&proposal.target_track).copied() != Some(1) {
            resolution.status_by_source.insert(
                proposal.source_track,
                ExternalLyricStatus::TargetClaimConflict,
            );
            continue;
        }
        // One source now binds to every voice of the chosen track, so several
        // proposals share a source. A conflict on any of them is the source's
        // status and must not be overwritten by a later clean one, and the
        // ambiguity count is the sum over the voices rather than the last one.
        let previous = resolution.status_by_source.get(&proposal.source_track);
        if matches!(previous, Some(ExternalLyricStatus::TargetClaimConflict)) {
            continue;
        }
        let carried = match previous {
            Some(ExternalLyricStatus::Bound {
                chord_ambiguities, ..
            }) => *chord_ambiguities,
            _ => 0,
        };
        resolution.status_by_source.insert(
            proposal.source_track,
            ExternalLyricStatus::Bound {
                target_track: proposal.target_track,
                chord_ambiguities: carried + proposal.chord_ambiguities,
            },
        );
        resolution.bindings.push(proposal);
    }
    resolution
}

fn projectable_note_count(notes: &[SourceNote]) -> usize {
    notes.iter().filter(|note| note.projectable()).count()
}

fn remove_chord_ambiguities(
    assignment: &mut HashMap<usize, TimedLyric>,
    notes: &[SourceNote],
) -> usize {
    let mut notes_per_onset: HashMap<u32, usize> = HashMap::new();
    for note in notes.iter().filter(|note| note.projectable()) {
        *notes_per_onset.entry(note.onset).or_default() += 1;
    }
    let ambiguous: Vec<usize> = assignment
        .keys()
        .copied()
        .filter(|index| {
            notes_per_onset
                .get(&notes[*index].onset)
                .copied()
                .unwrap_or_default()
                > 1
        })
        .collect();
    for index in &ambiguous {
        assignment.remove(index);
    }
    ambiguous.len()
}

fn projected_lyric_count(
    notes: &[SourceNote],
    lanes: &[String],
    assignment: &HashMap<usize, TimedLyric>,
    profile: PronunciationProfile,
) -> usize {
    let replayed = replayed_note_ids(notes);
    let lane_words = lane_words_by_measure(notes);
    let mut active_word = ActiveLyricWordState::default();
    notes
        .iter()
        .enumerate()
        .filter(|(index, note)| {
            if !note.allows_vocal() {
                active_word.active = None;
                return false;
            }
            let selected = selected_attached_lyric_with_state(
                note,
                lanes,
                &replayed,
                &lane_words,
                profile,
                &mut active_word,
            );
            note.projectable()
                && selected
                    .or_else(|| assignment.get(index).map(|timed| &timed.lyric))
                    .is_some_and(|lyric| {
                        matches!(
                            lyric.state,
                            midi::LyricState::Text(_)
                                | midi::LyricState::Continuation
                                | midi::LyricState::SyllableSplit
                        )
                    })
        })
        .count()
}

fn source_note_count(track: &Track) -> usize {
    track
        .events
        .iter()
        .filter(|event| !matches!(&event.kind, Kind::NoteOn(note) if note.velocity == Some(0)))
        .filter(|event| matches!(event.kind, Kind::NoteOn(_)))
        .count()
}

fn lyric_status(track: &Track, projected_text_count: usize) -> LyricStatus {
    // Counted once even when the track writes its words twice, or the file
    // would report source words the project then appears to have dropped.
    let duplicated_encoding = states_two_lyric_encodings(&track_tokens(track));
    let mut source_text_count = 0usize;
    let mut explicit_empty_count = 0usize;
    let mut continuation_count = 0usize;
    let mut unsupported_count = 0usize;
    let mut generic_text_count = 0usize;

    let mut count = |lyric: &Lyric| match lyric.state {
        midi::LyricState::Text(_) => source_text_count += 1,
        midi::LyricState::Continuation | midi::LyricState::SyllableSplit => continuation_count += 1,
        midi::LyricState::ExplicitEmpty => explicit_empty_count += 1,
        midi::LyricState::Unsupported(_) => unsupported_count += 1,
    };

    for event in &track.events {
        match &event.kind {
            Kind::NoteOn(note) if note.velocity != Some(0) => {
                for lyric in &note.lyrics {
                    count(lyric);
                }
            }
            Kind::Lyrics(lyric) if !midi::is_midi_lyric_line_break(&lyric.raw) => count(lyric),
            Kind::Text(_) if track.text_profile == MidiTextProfile::Generic => {
                generic_text_count += 1
            }
            // Counted once even when the track writes its words twice; the Lyric
            // meta event is the one read, so it is the one counted.
            Kind::Text(_)
                if duplicated_encoding && track.text_profile == MidiTextProfile::KaraokeLyrics => {}
            Kind::Text(_) if track.text_profile == MidiTextProfile::KaraokeLyrics => {
                if let Some(lyric) = match &event.kind {
                    Kind::Text(text) => {
                        karaoke_text_lyric(&track.id, event.tick, event.order, text)
                    }
                    _ => None,
                } {
                    count(&lyric);
                }
            }

            _ => {}
        }
    }

    let state = if source_text_count > 0 || continuation_count > 0 {
        LyricStatusState::SourceOwned
    } else if unsupported_count > 0 {
        LyricStatusState::Unsupported
    } else if explicit_empty_count > 0 {
        LyricStatusState::ExplicitEmpty
    } else if generic_text_count > 0 {
        LyricStatusState::MetadataOnly
    } else {
        LyricStatusState::None
    };

    LyricStatus {
        state,
        source_text_count,
        projected_text_count,
        explicit_empty_count,
        continuation_count,
        unsupported_count,
    }
}

fn source_role(
    track: &Track,
    has_source_vocal_evidence: bool,
    source_notes: usize,
    lyric_status: &LyricStatus,
) -> SourceRole {
    if source_notes == 0 {
        return if matches!(
            lyric_status.state,
            LyricStatusState::SourceOwned
                | LyricStatusState::ExplicitEmpty
                | LyricStatusState::Unsupported
        ) {
            SourceRole::LyricsOnly
        } else {
            SourceRole::Metadata
        };
    }
    match track.role_hint {
        TrackRoleHint::Vocal => SourceRole::Vocal,
        TrackRoleHint::Instrumental => SourceRole::Instrumental,
        TrackRoleHint::Percussion => SourceRole::Percussion,
        TrackRoleHint::Mixed => SourceRole::Mixed,
        TrackRoleHint::Ambiguous if has_source_vocal_evidence => SourceRole::Vocal,
        TrackRoleHint::Ambiguous => SourceRole::Ambiguous,
    }
}

/// The first few of a list, quoted, so a message names what it counted without
/// growing with the score.
fn examples(words: &[String]) -> String {
    words
        .iter()
        .take(3)
        .map(|word| format!("\"{word}\""))
        .collect::<Vec<_>>()
        .join(", ")
}

fn report_warning(
    code: &str,
    severity: DiagnosticSeverity,
    message: impl Into<String>,
    source_id: &str,
) -> Diagnostic {
    Diagnostic {
        code: code.into(),
        severity,
        message: message.into(),
        source_id: Some(source_id.into()),
    }
}

fn staff_link_warnings(midi: &Midi) -> Vec<Diagnostic> {
    midi.staff_links.iter().map(|link| {
        let (code, severity, message) = match &link.canonical_staff_id {
            Some(target) => ("MUSESCORE_LINKED_VIEW_COLLAPSED", DiagnosticSeverity::Info,
                format!("Staff {} is an equivalent local view of retained staff {target} in the same Part. Its raw linkage and notation remain in the preserved source.", link.staff_id)),
            None => {
                let preservation = if link.has_body_measures {
                    "Its source measures and staff identity are retained."
                } else {
                    "The declaration remains in the preserved source; no score-body measures were found for this staff."
                };
                ("MUSESCORE_STAFF_LINK_UNRESOLVED", DiagnosticSeverity::Warning,
                    format!("Staff {} declares linkedTo {:?}, but no equivalent retained local target was proven in the same Part. {preservation}", link.staff_id, link.linked_to))
            }
        };
        report_warning(code, severity, message, &format!("mscx:staff:{}", link.staff_id))
    }).collect()
}

struct TrackNoteCounts {
    source: usize,
    projectable: usize,
    merged_ties: usize,
}

fn track_warnings(
    track: &Track,
    status: &LyricStatus,
    source_role: SourceRole,
    notes: TrackNoteCounts,
    source_vocal: bool,
    explicit_override: Option<bool>,
) -> Vec<Diagnostic> {
    let mut warnings = Vec::new();
    for (role, code, message) in [
        (midi::NoteInstrumentRole::Percussion, "SOURCE_PERCUSSION_NOT_VOCAL", "Source percussion remains in the source evidence and applicable reference audio. Lyrics and vocal overrides do not turn drum keys into vocal pitches."),
        (midi::NoteInstrumentRole::Unresolved, "SOURCE_INSTRUMENT_OWNERSHIP_UNRESOLVED", "Missing or conflicting source instrument references prevent vocal projection. Original notes and instrument declarations remain in the source evidence."),
    ] {
        if track.events.iter().any(|event| matches!(&event.kind, Kind::NoteOn(note) if note.velocity != Some(0) && track.note_instrument_role(note) == role)) {
            warnings.push(report_warning(code, DiagnosticSeverity::Warning, message, &track.id));
        }
    }
    if status.state == LyricStatusState::MetadataOnly {
        warnings.push(report_warning(
            "GENERIC_MIDI_TEXT_NOT_LYRICS",
            DiagnosticSeverity::Info,
            "Generic MIDI Text was preserved as metadata and was not converted into lyrics.",
            &track.id,
        ));
    }
    if status.unsupported_count > 0 {
        warnings.push(report_warning(
            "UNSUPPORTED_LYRIC_CONTENT",
            DiagnosticSeverity::Warning,
            format!(
                "{} source lyric item(s) cannot be represented as vocal-project text.",
                status.unsupported_count
            ),
            &track.id,
        ));
    }
    if notes.merged_ties > 0 {
        warnings.push(report_warning(
            "SOURCE_TIE_TAILS_MERGED",
            DiagnosticSeverity::Info,
            format!(
                "{} source tie continuation(s) are represented by the sustained duration of their original attack, without a new attack. Original note identities remain in the source inventory.",
                notes.merged_ties
            ),
            &track.id,
        ));
    }
    let unprojectable = notes
        .source
        .saturating_sub(notes.projectable)
        .saturating_sub(notes.merged_ties);
    if unprojectable > 0 {
        warnings.push(report_warning(
            // Retain the historical code consumed by existing diagnostic clients.
            "SOURCE_NOTES_NOT_IN_VOCAL_SVP",
            DiagnosticSeverity::Info,
            format!(
                "{unprojectable} source note(s) are not separate pitched, positive-duration vocal attacks. Their notation remains in the source and applicable reference audio; no merge is inferred without retained source evidence."
            ),
            &track.id,
        ));
    }
    if explicit_override == Some(true) && !source_vocal && notes.projectable > 0 {
        warnings.push(report_warning(
            "USER_VOCAL_OVERRIDE",
            DiagnosticSeverity::Info,
            "This track is exported as vocal notes only because of the explicit user override; no lyrics were invented.",
            &track.id,
        ));
    }
    if source_role == SourceRole::Ambiguous {
        warnings.push(report_warning(
            "AMBIGUOUS_SOURCE_ROLE",
            DiagnosticSeverity::Info,
            "The source does not identify this musical track as vocal or instrumental.",
            &track.id,
        ));
    }
    warnings
}

fn append_external_warnings(
    warnings: &mut Vec<Diagnostic>,
    midi: &Midi,
    resolution: &ExternalLyricResolution,
    track_index: usize,
    binding_active: bool,
) {
    let track = &midi.tracks[track_index];
    let control_count = track
        .events
        .iter()
        .filter(|event| {
            matches!(
                &event.kind,
                Kind::Lyrics(lyric) if midi::is_midi_lyric_line_break(&lyric.raw)
            ) || matches!(
                &event.kind,
                Kind::Text(text)
                    if track.text_profile != MidiTextProfile::Generic
                        && midi::is_soft_karaoke_text_control(&text.text)
            )
        })
        .count();
    if control_count > 0 {
        warnings.push(report_warning(
            "KARAOKE_CONTROLS_PRESERVED_AS_METADATA",
            DiagnosticSeverity::Info,
            format!(
                "{control_count} karaoke control record(s) were preserved as metadata and not sung."
            ),
            &track.id,
        ));
    }

    if let Some(status) = resolution.status_by_source.get(&track_index) {
        match status {
            ExternalLyricStatus::Bound {
                target_track,
                chord_ambiguities,
            } if binding_active => {
                warnings.push(report_warning(
                    "EXTERNAL_KARAOKE_LYRICS_BOUND",
                    DiagnosticSeverity::Info,
                    format!(
                        "The complete source lyric stream was bound to source track {} by timing evidence.",
                        midi.tracks[*target_track].id
                    ),
                    &track.id,
                ));
                if *chord_ambiguities > 0 {
                    warnings.push(report_warning(
                        "KARAOKE_CHORD_PITCH_AMBIGUOUS",
                        DiagnosticSeverity::Warning,
                        format!(
                            "{chord_ambiguities} lyric item(s) coincide with multi-pitch chord onsets and remain source-only."
                        ),
                        &track.id,
                    ));
                }
            }
            ExternalLyricStatus::Bound { .. } => {}
            ExternalLyricStatus::NoCompleteCandidate => warnings.push(report_warning(
                "EXTERNAL_KARAOKE_LYRICS_UNRESOLVED",
                DiagnosticSeverity::Warning,
                "This karaoke file has words but no sung melody to put them on: no source \
                 track plays a note under every syllable. The words are kept in the source \
                 and the preservation report, and no melody is invented for them.",
                &track.id,
            )),
            ExternalLyricStatus::AmbiguousCandidates { count } => warnings.push(report_warning(
                "EXTERNAL_KARAOKE_LYRICS_AMBIGUOUS",
                DiagnosticSeverity::Warning,
                format!(
                    "{count} complete melody candidate(s) were found without unique ownership; the stream remains source-only."
                ),
                &track.id,
            )),
            ExternalLyricStatus::TargetClaimConflict => warnings.push(report_warning(
                "EXTERNAL_KARAOKE_TARGET_CONFLICT",
                DiagnosticSeverity::Warning,
                "Multiple lyric streams claim the same melody track; all remain source-only.",
                &track.id,
            )),
        }
    }
    if binding_active {
        if let Some(binding) = resolution.binding_for_target(track_index) {
            warnings.push(report_warning(
                "EXTERNAL_KARAOKE_MELODY_TARGET",
                DiagnosticSeverity::Info,
                format!(
                    "Vocal lyrics are source-owned by track {} and were bound here by complete monotonic timing.",
                    midi.tracks[binding.source_track].id
                ),
                &track.id,
            ));
        }
    }
}

fn attached_lanes(notes: &[SourceNote]) -> BTreeSet<String> {
    notes
        .iter()
        .filter(|note| note.allows_vocal())
        .flat_map(|note| note.lyrics.iter().map(|lyric| lyric.lane.clone()))
        .collect()
}

/// Verse order, not label order: lanes are numbered in both source formats, and
/// sorting them as text would place verse 10 between verse 1 and verse 2.
/// Non-numeric labels keep a stable place after the numbered ones.
fn ordered_lanes(lanes: &BTreeSet<String>) -> Vec<String> {
    let mut ordered: Vec<String> = lanes.iter().cloned().collect();
    ordered.sort_by(|a, b| {
        let key = |lane: &String| (lane.parse::<u32>().ok().is_none(), lane.parse::<u32>().ok());
        key(a).cmp(&key(b)).then_with(|| a.cmp(b))
    });
    ordered
}

/// Whether two lanes ever want the same instant: one note carrying words from
/// two lanes, or two notes sounding together under different lanes -- a chord
/// or a second voice in the staff puts rival verses on one moment without ever
/// sharing a note. Only then do the rows read as stacked verses; rows that
/// never meet are a single sung line written across two of them.
fn lanes_compete_for_an_instant(notes: &[SourceNote]) -> bool {
    let mut edges: Vec<(u32, bool, &str)> = Vec::with_capacity(notes.len() * 2);
    for note in notes {
        let mut lanes = word_lanes(note);
        let Some(lane) = lanes.next() else { continue };
        if lanes.any(|other| other != lane) {
            return true;
        }
        // A grace note lasts no ticks yet sounds with the note it leans on, so
        // give every word at least one tick of presence.
        edges.push((note.onset, true, lane));
        edges.push((note.onset.saturating_add(note.duration.max(1)), false, lane));
    }
    // Ends before starts at the same tick: notes that merely touch do not sound
    // together.
    edges.sort_unstable_by_key(|(tick, start, _)| (*tick, *start));
    let mut sounding: HashMap<&str, usize> = HashMap::new();
    for (_, start, lane) in edges {
        if start {
            *sounding.entry(lane).or_insert(0) += 1;
            if sounding.len() > 1 {
                return true;
            }
        } else if let Some(count) = sounding.get_mut(lane) {
            *count -= 1;
            if *count == 0 {
                sounding.remove(lane);
            }
        }
    }
    false
}

/// How many times the source is played back, counting repeat unrolling. A score
/// with two verses needs two passes for both to be singable in place.
fn repeat_passes(notes: &[SourceNote]) -> usize {
    notes
        .iter()
        .map(|note| note.source.occurrence as usize + 1)
        .max()
        .unwrap_or(1)
}

#[cfg(test)]
pub(crate) const RETAINED_SPLIT_FIXTURE: &str = r#"<?xml version="1.0"?>
<score-partwise version="4.0">
  <part-list><score-part id="P1"><part-name>Voice</part-name></score-part></part-list>
  <part id="P1"><measure number="1">
    <attributes><divisions>480</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes>
    <direction><sound tempo="120"/></direction>
    <note><pitch><step>C</step><octave>4</octave></pitch><duration>960</duration><voice>1</voice>
      <lyric number="1"><text>one</text></lyric><lyric number="2"><text>un</text></lyric></note>
    <backup><duration>480</duration></backup>
    <note><pitch><step>E</step><octave>4</octave></pitch><duration>960</duration><voice>1</voice>
      <lyric number="1"><text>two</text></lyric><lyric number="2"><text>deux</text></lyric></note>
    <note><pitch><step>G</step><octave>4</octave></pitch><duration>480</duration><voice>1</voice></note>
    <note><pitch><step>D</step><octave>4</octave></pitch><duration>480</duration><voice>1</voice>
      <lyric number="1"><text>end</text></lyric><lyric number="2"><text></text></lyric></note>
  </measure></part>
</score-partwise>"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merged_tie_diagnostics_distinguish_source_only_notes_in_both_targets() {
        let head = r#"<note><pitch><step>C</step><octave>4</octave></pitch><duration>480</duration><tie type="start"/><lyric><text>hold</text></lyric></note>"#;
        let middle = r#"<note><pitch><step>C</step><octave>4</octave></pitch><duration>480</duration><tie type="stop"/><tie type="start"/></note>"#;
        let tail = r#"<note><pitch><step>C</step><octave>4</octave></pitch><duration>480</duration><tie type="stop"/></note>"#;
        let unmapped = "<note><unpitched><display-step>C</display-step><display-octave>5</display-octave></unpitched><duration>480</duration></note>";
        for extra in ["", unmapped] {
            let xml = format!(
                r#"<score-partwise version="4.0"><part-list><score-part id="P1"><part-name>Voice</part-name></score-part></part-list><part id="P1"><measure><attributes><divisions>480</divisions></attributes><direction><direction-type><dynamics><p/></dynamics></direction-type></direction>{head}{middle}{tail}{extra}</measure></part></score-partwise>"#
            );
            let source = crate::engine::musicxml::parse(xml.as_bytes()).unwrap();
            for target in [ExportTarget::Svp, ExportTarget::Ustx] {
                let outcome = convert_midi_with_target(&source, "english", None, target);
                assert!(outcome.ok, "{:?}", outcome.msg);
                let project = outcome.svp.as_ref().unwrap();
                assert_eq!(project.tracks[0].notes.len(), 1);
                assert_eq!(project.tracks[0].notes[0].duration_ticks, 1440);
                let warnings: Vec<_> = outcome.tracks.iter().flat_map(|t| &t.warnings).collect();
                let merged = warnings
                    .iter()
                    .find(|w| w.code == "SOURCE_TIE_TAILS_MERGED")
                    .unwrap();
                assert!(merged.message.starts_with("2 source tie continuation(s)"));
                let missing = warnings
                    .iter()
                    .find(|w| w.code == "SOURCE_NOTES_NOT_IN_VOCAL_SVP");
                assert_eq!(missing.is_some(), !extra.is_empty());
                if let Some(missing) = missing {
                    assert!(missing.message.starts_with("1 source note(s)"));
                    assert!(!missing.message.contains("SVP"));
                }
            }
        }
    }

    #[test]
    fn merged_tie_diagnostic_requires_an_actual_vocal_projection() {
        let head = r#"<note><pitch><step>C</step><octave>4</octave></pitch><duration>480</duration><tie type="start"/></note>"#;
        let tail = r#"<note><pitch><step>C</step><octave>4</octave></pitch><duration>480</duration><tie type="stop"/></note>"#;
        let xml = format!(
            r#"<score-partwise version="4.0"><part-list><score-part id="P1"><part-name>Instrument</part-name></score-part></part-list><part id="P1"><measure><attributes><divisions>480</divisions></attributes>{head}{tail}</measure></part></score-partwise>"#
        );
        let source = crate::engine::musicxml::parse(xml.as_bytes()).unwrap();
        for target in [ExportTarget::Svp, ExportTarget::Ustx] {
            let outcome = convert_midi_with_target(&source, "instrumental", None, target);
            assert!(outcome.ok, "{:?}", outcome.msg);
            let warnings: Vec<_> = outcome.tracks.iter().flat_map(|t| &t.warnings).collect();
            assert!(
                !warnings
                    .iter()
                    .any(|warning| warning.code == "SOURCE_TIE_TAILS_MERGED"),
                "source tie evidence must not claim a vocal merge when no vocal track was projected"
            );
        }
    }

    #[test]
    fn expression_free_diagnostics_use_retained_tie_proof_without_guessing() {
        let score = r#"<museScore version="2.06"><Score><Division>480</Division><Part><trackName>Voice</trackName><Staff id="1"/></Part><Staff id="1"><Measure len="2/4"><Chord><durationType>quarter</durationType><Lyrics><text>hold</text></Lyrics><Note><pitch>60</pitch><Tie id="t"/></Note></Chord><Chord><durationType>quarter</durationType><Note><pitch>60</pitch><endSpanner id="t"/></Note></Chord></Measure></Staff></Score></museScore>"#;
        let mut source = crate::engine::musescore::parse(score.as_bytes()).unwrap();
        source.score_intensity = None;
        for proof in [true, false] {
            if !proof {
                for track in &mut source.tracks {
                    for event in &mut track.events {
                        if let Kind::NoteOn(note) = &mut event.kind {
                            note.source.continuity = None;
                        }
                    }
                }
            }
            for target in [ExportTarget::Svp, ExportTarget::Ustx] {
                let outcome = convert_midi_with_target(&source, "english", None, target);
                assert!(outcome.ok, "{:?}", outcome.msg);
                let warnings: Vec<_> = outcome.tracks.iter().flat_map(|t| &t.warnings).collect();
                assert_eq!(
                    warnings.iter().any(|w| w.code == "SOURCE_TIE_TAILS_MERGED"),
                    proof
                );
                assert_eq!(
                    warnings
                        .iter()
                        .any(|w| w.code == "SOURCE_NOTES_NOT_IN_VOCAL_SVP"),
                    !proof
                );
                assert_eq!(
                    outcome.svp.as_ref().unwrap().tracks[0].notes[0].duration_ticks,
                    960
                );
            }
        }
    }

    /// One lane, built directly, so the split can be exercised on shapes no
    /// parser needs to be talked into producing — above all a wordless note a
    /// continuation marker leans on, which the targets refuse to write across a
    /// gap.
    fn lane(notes: &[(u32, u32, ProjectedLyric)]) -> ProjectedTrack {
        ProjectedTrack {
            name: "Voice".into(),
            source_track_id: "voice".into(),
            muted: false,
            notes: notes
                .iter()
                .enumerate()
                .map(|(index, (onset, duration, lyric))| ProjectedNote {
                    performance: None,
                    pronunciation_language: None,
                    source_evidence: None,
                    onset_ticks: *onset,
                    duration_ticks: *duration,
                    pitch: 60 + index as u8,
                    lyric: lyric.clone(),
                })
                .collect(),
        }
    }

    fn stated(state: midi::LyricState) -> ProjectedLyric {
        let mut lyric = Lyric::text("id", "word".into());
        lyric.state = state;
        ProjectedLyric::Source(Box::new(lyric))
    }

    fn word() -> ProjectedLyric {
        stated(midi::LyricState::Text("word".into()))
    }

    /// `(onset, pitch)` per lane, which is enough to say where every note went
    /// without restating the lyric that decided it.
    fn placement(track: &ProjectedTrack) -> Vec<(u32, u8)> {
        track
            .notes
            .iter()
            .map(|note| (note.onset_ticks, note.pitch))
            .collect()
    }

    /// A score whose first tempo mark sits after the start plays at 120 until it
    /// states otherwise, and both targets need that said out loud: OpenUtau's
    /// `TimeAxis.BuildSegments` throws "First tempo must be at tick 0." and
    /// refuses to open the file at all, while Synthesizer V leaves the opening
    /// bars at its own default. 25 of the 2645 projected corpus scores do this.
    #[test]
    fn a_score_stating_its_first_tempo_late_still_opens_at_the_start() {
        let mut track = pitched_track("melody", &[(0, 480, 60, 64)]);
        track.events.push(midi::Event::new(
            960,
            track.events.len() as u32,
            Kind::Tempo(500_000),
        ));
        let midi = midi_with(vec![track]);
        let outcome = convert_midi(&midi, "english");
        assert!(outcome.ok, "{:?}", outcome.msg);
        let projected = outcome.svp.as_ref().expect("a projection");
        let opening = projected
            .tempos
            .iter()
            .min_by_key(|tempo| tempo.tick)
            .expect("a tempo");
        assert_eq!(opening.tick, 0);
        assert_eq!(opening.bpm, 120.0);
        assert_eq!(
            opening.source, None,
            "the source named no event here, and saying so is what `None` means"
        );
        assert!(
            projected.tempos.iter().any(|tempo| tempo.tick == 960),
            "the tempo the source does state is still carried"
        );
        for target in [
            crate::engine::target::ExportTarget::Svp,
            crate::engine::target::ExportTarget::Ustx,
        ] {
            crate::engine::target::validate_for(target, projected)
                .unwrap_or_else(|error| panic!("{target:?} must accept this: {error}"));
        }
    }

    /// A source that does state a tempo at the start keeps it, evidence and all.
    #[test]
    fn an_opening_tempo_the_source_states_is_not_replaced() {
        let mut track = pitched_track("melody", &[(0, 480, 60, 64)]);
        track.events.push(midi::Event::new(
            0,
            track.events.len() as u32,
            Kind::Tempo(500_000),
        ));
        let midi = midi_with(vec![track]);
        let outcome = convert_midi(&midi, "english");
        let projected = outcome.svp.as_ref().expect("a projection");
        let opening = projected
            .tempos
            .iter()
            .min_by_key(|tempo| tempo.tick)
            .expect("a tempo");
        assert_eq!((opening.tick, opening.bpm), (0, 120.0));
        assert!(opening.source.is_some(), "the source named this event");
    }

    /// The concrete BPM values used by a regression fixture are examples, not
    /// a supported-pattern list. Tempo events may speed up, slow down, and be
    /// discovered on different physical source tracks; one project-level map
    /// must preserve all of them for both output targets.
    #[test]
    fn arbitrary_multi_tempo_sequences_are_project_global_in_both_targets() {
        let mut first = Track::new("tempo-a", 0);
        first.events = vec![
            midi::Event::new(0, 0, Kind::Tempo(800_000)), // 75 BPM
            midi::Event::new(960, 1, Kind::Tempo(1_000_000)), // 60 BPM
            midi::Event::new(1_920, 2, Kind::Tempo(625_000)), // 96 BPM
        ];
        let mut second = Track::new("tempo-b", 1);
        second.events = vec![
            midi::Event::new(480, 0, Kind::Tempo(500_000)), // 120 BPM
            midi::Event::new(1_440, 1, Kind::Tempo(300_000)), // 200 BPM
        ];
        let midi = midi_with(vec![first, second]);

        let outcome = convert_midi(&midi, "english");
        assert!(outcome.ok, "{:?}", outcome.msg);
        let projected = outcome.svp.as_ref().expect("a projection");
        assert_eq!(
            projected
                .tempos
                .iter()
                .map(|tempo| (tempo.tick, tempo.bpm))
                .collect::<Vec<_>>(),
            vec![
                (0, 75.0),
                (480, 120.0),
                (960, 60.0),
                (1_440, 200.0),
                (1_920, 96.0),
            ]
        );

        let svp = crate::engine::target::svp::serialize(projected).expect("SVP tempo map");
        assert_eq!(
            svp.time
                .tempo
                .iter()
                .map(|tempo| (tempo.position, tempo.bpm))
                .collect::<Vec<_>>(),
            vec![
                (0, 75.0),
                (705_600_000, 120.0),
                (1_411_200_000, 60.0),
                (2_116_800_000, 200.0),
                (2_822_400_000, 96.0),
            ]
        );

        let ustx = crate::engine::target::ustx::serialize(projected).expect("USTX tempo map");
        assert_eq!(
            ustx.tempos
                .iter()
                .map(|tempo| (tempo.position, tempo.bpm))
                .collect::<Vec<_>>(),
            vec![
                (0, 75.0),
                (480, 120.0),
                (960, 60.0),
                (1_440, 200.0),
                (1_920, 96.0),
            ]
        );
    }

    /// A vocal lane is monophonic in both targets, so a lane that sounds two
    /// notes at once is decomposed into one lane per voice. Nothing about a note
    /// changes: it moves lane, keeping its pitch, instant, length and word.
    #[test]
    fn a_lane_sounding_two_notes_at_once_is_decomposed_into_one_lane_per_voice() {
        let stacked = ProjectedTrack {
            name: "Voice".into(),
            source_track_id: "voice".into(),
            muted: false,
            notes: vec![
                ProjectedNote {
                    performance: None,
                    pronunciation_language: None,
                    source_evidence: None,
                    onset_ticks: 0,
                    duration_ticks: 480,
                    pitch: 60,
                    lyric: word(),
                },
                ProjectedNote {
                    performance: None,
                    pronunciation_language: None,
                    source_evidence: None,
                    onset_ticks: 0,
                    duration_ticks: 480,
                    pitch: 64,
                    lyric: word(),
                },
                ProjectedNote {
                    performance: None,
                    pronunciation_language: None,
                    source_evidence: None,
                    onset_ticks: 480,
                    duration_ticks: 480,
                    pitch: 67,
                    lyric: word(),
                },
            ],
        };
        let lanes = split_simultaneous_voices(stacked);
        assert_eq!(lanes.len(), 2);
        assert_eq!(lanes[0].name, "Voice");
        assert_eq!(lanes[1].name, "Voice — voice 2");
        assert_eq!(placement(&lanes[0]), vec![(0, 60), (480, 67)]);
        assert_eq!(placement(&lanes[1]), vec![(0, 64)]);
        for lane in &lanes {
            assert_eq!(lane.source_track_id, "voice", "provenance is unchanged");
            assert!(lane.notes.iter().all(|note| note.lyric == word()));
        }
    }

    /// Touching is not overlapping. A sung line is a chain of notes that end
    /// where the next begins, and every continuation marker needs exactly that,
    /// so splitting there would break the hold the source states.
    #[test]
    fn notes_that_touch_stay_in_one_lane() {
        let line = lane(&[(0, 480, word()), (480, 480, word()), (960, 480, word())]);
        let lanes = split_simultaneous_voices(line);
        assert_eq!(lanes.len(), 1);
        assert_eq!(lanes[0].notes.len(), 3);
    }

    /// Three notes at one instant need three lanes, and the third must not be
    /// folded back onto a lane that is still sounding.
    #[test]
    fn a_three_note_stack_becomes_three_lanes() {
        let chord = lane(&[(0, 480, word()), (0, 480, word()), (0, 480, word())]);
        let lanes = split_simultaneous_voices(chord);
        assert_eq!(lanes.len(), 3);
        assert!(lanes.iter().all(|lane| lane.notes.len() == 1));
    }

    #[test]
    fn a_lane_keeps_its_words_and_leaves_its_wordless_notes_out() {
        let (sung, left_out) = drop_untexted(lane(&[
            (0, 480, word()),
            (480, 480, ProjectedLyric::Absent),
            (960, 480, word()),
        ]));
        assert_eq!(placement(&sung), vec![(0, 60), (960, 62)]);
        assert!(!sung.muted);
        assert_eq!(left_out, 1);
        // Not a companion lane, not an empty lyric: OpenUtau's phonemizer marks
        // an empty lyric `error`, so a project holding them reads as a broken
        // conversion. The note stays in the preserved source and its stem.
        assert!(sung.notes.iter().all(|note| note.lyric.is_sung()));
    }

    #[test]
    fn a_fully_texted_lane_is_returned_untouched() {
        let original = lane(&[
            (0, 480, word()),
            (480, 480, stated(midi::LyricState::SyllableSplit)),
        ]);
        let (sung, left_out) = drop_untexted(original.clone());
        assert_eq!(sung, original);
        assert_eq!(left_out, 0);
    }

    /// A humming or laughing vocalization is a sound the score asks for, only one
    /// no target can spell. Leaving it out would silence a passage the singer is
    /// meant to perform.
    #[test]
    fn a_melisma_and_a_vocalization_stay_on_the_sung_lane() {
        let original = lane(&[
            (0, 480, word()),
            (480, 480, ProjectedLyric::Extension),
            (
                960,
                480,
                stated(midi::LyricState::Unsupported("humming".into())),
            ),
            (1440, 480, stated(midi::LyricState::Continuation)),
        ]);
        let (sung, left_out) = drop_untexted(original.clone());
        assert_eq!(sung, original);
        assert_eq!(left_out, 0);
    }

    /// The guard, where the marker touches the note it leans on. `ustx.rs`
    /// refuses the whole export when a continuation marker does not begin where
    /// its predecessor ends, so removing that note would turn a score that
    /// converts today into a hard failure.
    #[test]
    fn an_untexted_note_a_marker_leans_on_stays_where_it_is() {
        let (sung, left_out) = drop_untexted(lane(&[
            (0, 480, word()),
            (480, 480, ProjectedLyric::Absent),
            (960, 480, ProjectedLyric::Extension),
            (1440, 480, ProjectedLyric::Absent),
        ]));
        assert_eq!(
            placement(&sung),
            vec![(0, 60), (480, 61), (960, 62)],
            "the note the extension begins on top of is kept"
        );
        assert_eq!(left_out, 1);

        // OpenUtau still accepts the lane. Synthesizer V accepts either — it
        // performs no adjacency check — so its half of the loop is a regression
        // guard on the writer, not the reason the rule exists; that is covered
        // by `a_wordless_note_a_marker_leans_on_across_a_gap_is_kept_too`.
        let project = ProjectedProject {
            pronunciation_profile: Default::default(),
            ticks_per_beat: 480,
            language: "english".into(),
            meters: vec![ProjectedMeter {
                bar_index: 0,
                numerator: 4,
                denominator: 4,
            }],
            tempos: vec![ProjectedTempo {
                tick: 0,
                bpm: 120.0,
                source: None,
                discovery_index: 0,
            }],
            tracks: vec![sung],
        };
        for target in [
            crate::engine::target::ExportTarget::Svp,
            crate::engine::target::ExportTarget::Ustx,
        ] {
            assert_eq!(
                crate::engine::target::validate_for(target, &project),
                Ok(()),
                "{target:?} must still accept the guarded lane"
            );
        }
    }

    /// The same guard across a gap, which is the case that decides its shape.
    /// Synthesizer V performs no adjacency check at all, so removing the note
    /// would leave the hold sitting behind `word` and quietly sustain *that*
    /// syllable instead, sung, with no diagnostic anywhere.
    #[test]
    fn a_wordless_note_a_marker_leans_on_across_a_gap_is_kept_too() {
        let (sung, left_out) = drop_untexted(lane(&[
            (0, 480, word()),
            (480, 240, ProjectedLyric::Absent),
            (960, 480, ProjectedLyric::Extension),
            (1440, 480, ProjectedLyric::Absent),
        ]));
        assert_eq!(
            placement(&sung),
            vec![(0, 60), (480, 61), (960, 62)],
            "the note the marker leans on stays even though it does not touch it"
        );
        assert_eq!(left_out, 1);
    }

    /// A marker with nothing before it is already broken and already refused by
    /// OpenUtau. Nothing is pinned, so an unrelated wordless note after it must
    /// still be free to go.
    #[test]
    fn a_marker_that_opens_a_lane_pins_nothing() {
        let (sung, left_out) = drop_untexted(lane(&[
            (0, 480, ProjectedLyric::Extension),
            (480, 480, word()),
            (960, 480, ProjectedLyric::Absent),
        ]));
        assert_eq!(placement(&sung), vec![(0, 60), (480, 61)]);
        assert_eq!(left_out, 1);
    }

    /// An explicitly empty lyric is the source stating that nothing is sung here,
    /// which is the same silence as saying nothing at all.
    #[test]
    fn an_explicitly_empty_lyric_is_left_out_with_the_wordless_notes() {
        let (sung, left_out) = drop_untexted(lane(&[
            (0, 480, word()),
            (480, 480, stated(midi::LyricState::ExplicitEmpty)),
        ]));
        assert_eq!(placement(&sung), vec![(0, 60)]);
        assert_eq!(left_out, 1);
    }

    /// Nothing to keep clean. This is the lane a user override projects from a
    /// track that binds no word at all, and emptying it would delete the only
    /// thing the override asked for.
    #[test]
    fn a_lane_with_nothing_to_sing_is_returned_whole() {
        let original = lane(&[
            (0, 480, ProjectedLyric::Absent),
            (480, 480, stated(midi::LyricState::ExplicitEmpty)),
        ]);
        let (sung, left_out) = drop_untexted(original.clone());
        assert_eq!(sung, original);
        assert!(!sung.muted);
        assert_eq!(left_out, 0);
    }

    /// Whatever the shape, what stays plus what was left out is what went in,
    /// and nothing that stays is wordless.
    #[test]
    fn what_stays_and_what_is_left_out_account_for_the_whole_lane() {
        let shapes: Vec<Vec<(u32, u32, ProjectedLyric)>> = vec![
            vec![(0, 480, word()), (480, 480, ProjectedLyric::Absent)],
            vec![
                (0, 480, ProjectedLyric::Absent),
                (480, 480, word()),
                (960, 480, ProjectedLyric::Extension),
                (1440, 480, stated(midi::LyricState::ExplicitEmpty)),
            ],
            vec![(480, u32::MAX, ProjectedLyric::Absent), (0, 480, word())],
            Vec::new(),
        ];
        for shape in shapes {
            let original = lane(&shape);
            let (sung, left_out) = drop_untexted(original.clone());
            assert_eq!(
                sung.notes.len() + left_out,
                original.notes.len(),
                "every note is either kept or accounted for"
            );
            assert!(
                sung.notes.iter().all(|note| original.notes.contains(note)),
                "no note is invented or rewritten"
            );
        }
    }

    fn midi_with(mut tracks: Vec<Track>) -> Midi {
        // A real file numbers its SMF tracks, and lyric binding now weighs the
        // voices of one source track together. Leaving every fixture track on
        // source track 0 would merge unrelated melodies into a single candidate
        // and hide the ambiguity a test is asserting.
        for (index, track) in tracks.iter_mut().enumerate() {
            if track.source.source_track == 0 {
                track.source.source_track = index;
            }
        }
        Midi {
            score_intensity: None,
            staff_links: Vec::new(),
            ticks_per_beat: 480,
            time_base: TimeBase::PulsesPerQuarter(480),
            format: 1,
            source_format: midi::SourceFormat::StandardMidi,
            topology: midi::SourceTopology::from_tracks(&tracks),
            tracks,
        }
    }

    fn kar_with(tracks: Vec<Track>) -> Midi {
        let mut midi = midi_with(tracks);
        midi.source_format = midi::SourceFormat::KaraokeMidi;
        midi
    }

    fn note_events(
        track_id: &str,
        onset: u32,
        duration: u32,
        lyrics: Vec<Lyric>,
    ) -> Vec<midi::Event> {
        let source_id = format!("{track_id}-note");
        vec![
            midi::Event::new(
                onset,
                0,
                Kind::NoteOn(NoteOn {
                    channel: Some(0),
                    key: Some(60),
                    velocity: Some(90),
                    source: midi::NoteSource {
                        id: source_id.clone(),
                        ..midi::NoteSource::default()
                    },
                    lyrics,
                }),
            ),
            midi::Event::new(
                onset + duration,
                1,
                Kind::NoteOff(midi::NoteOff {
                    channel: Some(0),
                    key: Some(60),
                    velocity: Some(0),
                    source_id: Some(source_id),
                }),
            ),
        ]
    }

    fn pitched_track(id: &str, notes: &[(u32, u32, u8, u8)]) -> Track {
        let mut track = Track::new(id, 0);
        track.name = id.into();
        for (index, (onset, duration, pitch, channel)) in notes.iter().copied().enumerate() {
            let source_id = format!("{id}-note-{index}");
            let order = u32::try_from(index * 2).expect("test order fits");
            track.events.push(midi::Event::new(
                onset,
                order,
                Kind::NoteOn(NoteOn {
                    channel: Some(channel),
                    key: Some(pitch),
                    velocity: Some(90),
                    source: midi::NoteSource {
                        id: source_id.clone(),
                        ..midi::NoteSource::default()
                    },
                    lyrics: Vec::new(),
                }),
            ));
            track.events.push(midi::Event::new(
                onset + duration,
                order + 1,
                Kind::NoteOff(midi::NoteOff {
                    channel: Some(channel),
                    key: Some(pitch),
                    velocity: Some(0),
                    source_id: Some(source_id),
                }),
            ));
        }
        track
    }

    fn karaoke_text_track(id: &str, values: &[(u32, &str)]) -> Track {
        let mut track = Track::new(id, 0);
        track.name = id.into();
        track.text_profile = MidiTextProfile::KaraokeLyrics;
        for (order, (tick, value)) in values.iter().enumerate() {
            track.events.push(midi::Event::new(
                *tick,
                u32::try_from(order).expect("test order fits"),
                Kind::Text(midi::TextEvent {
                    text: (*value).into(),
                    raw: value.as_bytes().to_vec(),
                }),
            ));
        }
        track
    }

    /// The Synthesizer V project the seam builds from an outcome. A test that
    /// asserts rendered lyric text or blick timing asserts it on the shape that
    /// is written out, not on the target-neutral projection.
    fn svp(outcome: &ConvertOutcome) -> crate::engine::target::svp::SvpProject {
        crate::engine::target::svp::serialize(outcome.svp.as_ref().expect("conversion succeeds"))
            .expect("the projection is exactly representable")
    }

    fn evidence_for_note(track: &Track, index: usize) -> [String; 3] {
        let note = &extract_notes(track)[index];
        [
            note_instance_id(&track.id, &note.source, note.source_order),
            format!("event:{}:{}", track.id, note.source_order),
            format!("event:{}:{}", track.id, note.end_order),
        ]
    }

    fn attach(track: &mut Track, index: usize, lyrics: Vec<Lyric>) {
        let Kind::NoteOn(note) = &mut track.events[index * 2].kind else {
            panic!("fixture note-on")
        };
        note.lyrics = lyrics;
    }

    fn assert_note_evidence(outcome: &ConvertOutcome, track: &Track, retained: &[bool]) {
        assert!(outcome.ok, "{:?}", outcome.msg);
        for (index, retained) in retained.iter().enumerate() {
            for id in evidence_for_note(track, index) {
                assert_eq!(
                    outcome.projection.source_ids.contains(&id),
                    *retained,
                    "{id}"
                );
            }
        }
        let actual: BTreeSet<_> = outcome
            .svp
            .as_ref()
            .unwrap()
            .tracks
            .iter()
            .flat_map(|lane| &lane.notes)
            .flat_map(|note| {
                note.source_evidence
                    .as_ref()
                    .expect("source ownership")
                    .source_ids()
            })
            .map(str::to_owned)
            .collect();
        let mut domain = BTreeSet::new();
        for note in extract_notes(track) {
            domain.extend([
                note_instance_id(&track.id, &note.source, note.source_order),
                format!("event:{}:{}", track.id, note.source_order),
                format!("event:{}:{}", track.id, note.end_order),
            ]);
            domain.extend(
                note.lyrics.iter().map(|lyric| {
                    attached_lyric_instance_id(lyric, &note.source, note.source_order)
                }),
            );
        }
        for token in track_tokens(track) {
            domain.insert(standalone_lyric_instance_id(
                &token.lyric,
                &token.track_id,
                token.order,
            ));
            domain.insert(format!("event:{}:{}", token.track_id, token.order));
        }
        assert_eq!(
            outcome
                .projection
                .source_ids
                .intersection(&domain)
                .cloned()
                .collect::<BTreeSet<_>>(),
            actual
                .intersection(&domain)
                .cloned()
                .collect::<BTreeSet<_>>(),
        );
    }

    #[test]
    fn retained_evidence_excludes_untexted_notes_and_dropped_attached_lyrics() {
        let mut track = pitched_track(
            "voice",
            &[(0, 480, 60, 0), (480, 480, 62, 0), (960, 480, 64, 0)],
        );
        attach(&mut track, 0, vec![Lyric::text("sung", "word".into())]);
        attach(&mut track, 1, vec![Lyric::text("empty", String::new())]);
        for target in [ExportTarget::Svp, ExportTarget::Ustx] {
            let outcome =
                convert_midi_with_target(&midi_with(vec![track.clone()]), "english", None, target);
            assert_note_evidence(&outcome, &track, &[true, false, false]);
            assert!(!outcome
                .projection
                .source_ids
                .contains("lyric:empty:occurrence:0:note-event:2"));
            assert!(outcome
                .projection
                .source_ids
                .contains("lyric:sung:occurrence:0:note-event:0"));
            assert_eq!(outcome.svp.as_ref().unwrap().tracks[0].notes.len(), 1);
        }
    }

    #[test]
    fn retained_evidence_keeps_holds_and_their_untexted_predecessors() {
        for duration in [240, 480] {
            let mut track = pitched_track(
                "voice",
                &[
                    (0, 480, 60, 0),
                    (480, duration, 62, 0),
                    (960, 480, 64, 0),
                    (1440, 480, 65, 0),
                ],
            );
            attach(&mut track, 0, vec![Lyric::text("sung", "word".into())]);
            let mut hold = Lyric::text("hold", "-".into());
            hold.state = midi::LyricState::Continuation;
            attach(&mut track, 2, vec![hold]);
            for target in [ExportTarget::Svp, ExportTarget::Ustx] {
                let outcome = convert_midi_with_target(
                    &midi_with(vec![track.clone()]),
                    "english",
                    None,
                    target,
                );
                if duration == 240 && target == ExportTarget::Ustx {
                    assert!(!outcome.ok, "existing gap refusal must remain");
                    assert_eq!(outcome.msg.as_deref(), Some(
                        "the source cannot be projected safely to OpenUtau: the note at MIDI tick 960 on source track voice carries the marker \"+~\", which continues the previous note, but does not begin where that note ends; OpenUtau only carries a syllable across notes that touch and would sing the marker as a word instead"
                    ));
                    continue;
                }
                assert_note_evidence(&outcome, &track, &[true, true, true, false]);
            }
        }
    }

    #[test]
    fn retained_evidence_unions_lyric_lanes_without_geometry_joins() {
        // Two indistinguishable geometries have different source identities.
        // Each verse keeps a different one; a third equal note is never sung.
        let mut track = pitched_track(
            "voice",
            &[
                (0, 480, 60, 0),
                (0, 480, 60, 0),
                (0, 480, 60, 0),
                (480, 480, 62, 0),
            ],
        );
        attach(&mut track, 0, vec![verse("first", "one", "1")]);
        attach(&mut track, 1, vec![verse("second", "two", "2")]);
        attach(
            &mut track,
            3,
            vec![verse("shared-1", "end", "1"), verse("shared-2", "fin", "2")],
        );
        for target in [ExportTarget::Svp, ExportTarget::Ustx] {
            let outcome =
                convert_midi_with_target(&midi_with(vec![track.clone()]), "english", None, target);
            assert_note_evidence(&outcome, &track, &[true, true, false, true]);
            let lanes = &outcome.svp.as_ref().unwrap().tracks;
            assert_eq!(lanes.len(), 2);
            for (index, lane) in lanes.iter().enumerate() {
                assert_eq!(lane.notes.len(), 2);
                assert_eq!(
                    lane.notes[0].source_evidence.as_ref().unwrap().note_id,
                    evidence_for_note(&track, index)[0]
                );
            }
        }
    }

    #[test]
    fn retained_evidence_survives_actual_same_verse_splitting_and_metadata() {
        let midi = crate::engine::musicxml::parse(RETAINED_SPLIT_FIXTURE.as_bytes()).unwrap();
        let track = midi
            .tracks
            .iter()
            .find(|track| source_note_count(track) > 0)
            .unwrap();
        let notes = extract_notes(track);
        assert_eq!(notes.len(), 4);
        assert!(notes[0].onset + notes[0].duration > notes[1].onset);
        for target in [ExportTarget::Svp, ExportTarget::Ustx] {
            let outcome = convert_midi_with_target(&midi, "english", None, target);
            assert_note_evidence(&outcome, track, &[true, true, false, true]);
            assert!(raises(&outcome, SIMULTANEOUS_VOICES_SPLIT));
            let lanes = &outcome.svp.as_ref().unwrap().tracks;
            assert_eq!(
                lanes.len(),
                4,
                "two overlapping voices in each of two verses"
            );
            for (lane, expected) in lanes.iter().zip([vec![0, 3], vec![1], vec![0], vec![1]]) {
                assert_eq!(lane.notes.len(), expected.len());
                for (note, index) in lane.notes.iter().zip(expected) {
                    let original = &notes[index];
                    let evidence = note.source_evidence.as_ref().unwrap();
                    let ids = evidence_for_note(track, index);
                    assert_eq!(
                        [
                            &evidence.note_id,
                            &evidence.note_on_event_id,
                            &evidence.note_off_event_id
                        ],
                        [&ids[0], &ids[1], &ids[2]]
                    );
                    let ProjectedLyric::Source(lyric) = &note.lyric else {
                        panic!("untransformed words")
                    };
                    assert_eq!(
                        evidence.lyric_id,
                        Some(attached_lyric_instance_id(
                            lyric,
                            &original.source,
                            original.source_order
                        ))
                    );
                    assert!(evidence
                        .source_ids()
                        .all(|id| outcome.projection.source_ids.contains(id)));
                }
            }
            let metadata: Vec<_> = midi
                .tracks
                .iter()
                .flat_map(|track| {
                    track
                        .events
                        .iter()
                        .filter(|event| matches!(event.kind, Kind::Tempo(_) | Kind::TimeSig { .. }))
                        .map(|event| format!("event:{}:{}", track.id, event.order))
                })
                .collect();
            assert_eq!(metadata.len(), 2, "independent tempo and meter evidence");
            for id in metadata {
                assert!(outcome.projection.source_ids.contains(&id), "{id}");
            }
        }
    }

    #[test]
    fn retained_original_ids_survive_french_and_english_word_allocation() {
        for (profile, words, whole) in [
            (
                PronunciationProfile::FrenchMillefeuille,
                vec!["bon", "", "jour"],
                "bonjour",
            ),
            (
                PronunciationProfile::EnglishArpabet,
                vec!["beau", "", "ti", "ful"],
                "beautiful",
            ),
        ] {
            let geometry: Vec<_> = (0..words.len())
                .map(|i| (i as u32 * 480, 480, 60 + i as u8, 0))
                .collect();
            let mut track = pitched_track("voice", &geometry);
            for (index, word) in words
                .iter()
                .enumerate()
                .filter(|(_, word)| !word.is_empty())
            {
                let mut lyric = Lyric::text(format!("original-{index}"), (*word).into());
                lyric.syllabic = Some(if index == 0 {
                    midi::Syllabic::Begin
                } else if index + 1 == words.len() {
                    midi::Syllabic::End
                } else {
                    midi::Syllabic::Middle
                });
                attach(&mut track, index, vec![lyric]);
            }
            let original = extract_notes(&track);
            let outcome = convert_midi_with_profile(
                &midi_with(vec![track.clone()]),
                "english",
                None,
                ExportTarget::Ustx,
                profile,
            );
            assert_note_evidence(&outcome, &track, &vec![true; words.len()]);
            let project = outcome.svp.as_ref().unwrap();
            let notes = &project.tracks[0].notes;
            assert!(
                matches!(&notes[0].lyric, ProjectedLyric::Pronounced { text, phonemes, .. } if text == whole && !phonemes.is_empty())
            );
            assert_eq!(notes[1].lyric, ProjectedLyric::Extension);
            for (index, (note, source)) in notes.iter().zip(&original).enumerate() {
                let ids = evidence_for_note(&track, index);
                let expected = NoteEvidence {
                    note_id: ids[0].clone(),
                    note_on_event_id: ids[1].clone(),
                    note_off_event_id: ids[2].clone(),
                    lyric_id: source.lyrics.first().map(|lyric| {
                        attached_lyric_instance_id(lyric, &source.source, source.source_order)
                    }),
                    lyric_event_id: None,
                    origin: Some(NoteOrigin {
                        track_id: track.id.clone(),
                        note_on_order: source.source_order,
                        note_off_order: source.end_order,
                        source: source.source.clone(),
                        lyric_conflict: false,
                        continuation: None,
                    }),
                };
                assert_eq!(note.source_evidence.as_ref(), Some(&expected));
                assert_eq!(
                    (note.onset_ticks, note.duration_ticks, note.pitch),
                    (source.onset, source.duration, source.pitch.unwrap())
                );
                if index > 1 {
                    assert!(matches!(note.lyric, ProjectedLyric::PronouncedSplit { .. }));
                }
                if let ProjectedLyric::Pronounced { source: lyric, .. }
                | ProjectedLyric::PronouncedSplit { source: lyric } = &note.lyric
                {
                    assert_eq!(
                        lyric.as_ref(),
                        &source.lyrics[0],
                        "original lyric bytes and identity"
                    );
                }
            }
        }
    }

    #[test]
    fn retained_evidence_tracks_standalone_lyric_and_event_removal() {
        let mut track = pitched_track("voice", &[(0, 480, 60, 0), (480, 480, 62, 0)]);
        track.events.push(midi::Event::new(
            0,
            4,
            Kind::Lyrics(Lyric::text("sung", "word".into())),
        ));
        track.events.push(midi::Event::new(
            480,
            5,
            Kind::Lyrics(Lyric::text("empty", String::new())),
        ));
        for target in [ExportTarget::Svp, ExportTarget::Ustx] {
            let outcome =
                convert_midi_with_target(&midi_with(vec![track.clone()]), "english", None, target);
            assert_note_evidence(&outcome, &track, &[true, false]);
            for id in ["lyric:empty:event:voice:5", "event:voice:5"] {
                assert!(!outcome.projection.source_ids.contains(id), "{id}");
            }
            for id in ["lyric:sung:event:voice:4", "event:voice:4"] {
                assert!(outcome.projection.source_ids.contains(id), "{id}");
            }
        }
    }

    #[test]
    fn retained_evidence_preserves_the_whole_explicit_no_lyrics_override() {
        let track = pitched_track("voice", &[(0, 480, 60, 0), (480, 480, 62, 0)]);
        for target in [ExportTarget::Svp, ExportTarget::Ustx] {
            let midi = midi_with(vec![track.clone()]);
            let automatic = convert_midi_with_target(&midi, "english", None, target);
            assert_note_evidence(&automatic, &track, &[false, false]);
            let forced = convert_midi_with_target(
                &midi,
                "english",
                Some(&HashMap::from([(0, true)])),
                target,
            );
            assert_note_evidence(&forced, &track, &[true, true]);
            assert!(forced.svp.as_ref().unwrap().tracks[0]
                .notes
                .iter()
                .all(|note| note.lyric == ProjectedLyric::Absent));
        }
    }

    #[test]
    fn public_conversion_rejects_zero_or_inconsistent_ppq() {
        let mut zero_time_base = midi_with(Vec::new());
        zero_time_base.time_base = TimeBase::PulsesPerQuarter(0);
        let outcome = convert_midi(&zero_time_base, "english");
        assert!(!outcome.ok);
        assert!(outcome
            .msg
            .as_deref()
            .is_some_and(|message| message.contains("non-zero")));

        let mut zero_compatibility_field = midi_with(Vec::new());
        zero_compatibility_field.ticks_per_beat = 0;
        let outcome = convert_midi(&zero_compatibility_field, "english");
        assert!(!outcome.ok);
        assert!(outcome
            .msg
            .as_deref()
            .is_some_and(|message| message.contains("non-zero")));

        let mut inconsistent = midi_with(Vec::new());
        inconsistent.ticks_per_beat = 960;
        let outcome = convert_midi(&inconsistent, "english");
        assert!(!outcome.ok);
        assert!(outcome
            .msg
            .as_deref()
            .is_some_and(|message| message.contains("inconsistent")));
    }

    #[test]
    fn meter_index_comes_from_elapsed_bars_not_change_ordinal() {
        let mut track = Track::new("meter", 0);
        track.events = vec![
            midi::Event::new(
                0,
                0,
                Kind::TimeSig {
                    num: 4,
                    den: 4,
                    clocks_per_click: None,
                    notated_32nds: None,
                },
            ),
            midi::Event::new(
                3_840,
                1,
                Kind::TimeSig {
                    num: 3,
                    den: 4,
                    clocks_per_click: None,
                    notated_32nds: None,
                },
            ),
            midi::Event::new(
                5_280,
                2,
                Kind::TimeSig {
                    num: 5,
                    den: 8,
                    clocks_per_click: None,
                    notated_32nds: None,
                },
            ),
        ];
        let (meter, evidence) =
            read_meter(&midi_with(vec![track]), 480).expect("meter changes are bar-aligned");
        assert_eq!(
            meter
                .iter()
                .map(|meter| meter.bar_index)
                .collect::<Vec<_>>(),
            vec![0, 2, 3]
        );
        assert_eq!(evidence.len(), 3);
    }

    #[test]
    fn mid_measure_meter_change_fails_instead_of_claiming_an_exact_projection() {
        let mut track = Track::new("meter", 0);
        track.events = vec![
            midi::Event::new(
                0,
                0,
                Kind::TimeSig {
                    num: 4,
                    den: 4,
                    clocks_per_click: None,
                    notated_32nds: None,
                },
            ),
            midi::Event::new(
                480,
                1,
                Kind::TimeSig {
                    num: 3,
                    den: 4,
                    clocks_per_click: None,
                    notated_32nds: None,
                },
            ),
        ];
        let midi = midi_with(vec![track]);
        let error = match read_meter(&midi, 480) {
            Err(error) => error,
            Ok(_) => panic!("tick 480 is inside the 4/4 measure"),
        };
        assert!(error.contains("falls inside"), "unexpected error: {error}");

        let outcome = convert_midi(&midi, "english");
        assert!(!outcome.ok);
        assert!(outcome.svp.is_none());
        assert!(outcome
            .msg
            .as_deref()
            .is_some_and(|message| message.contains("cannot be projected safely")));
        assert_eq!(outcome.topology, midi.topology);
    }

    #[test]
    fn tempo_and_meter_evidence_names_only_the_deduplicated_winner() {
        let mut first = Track::new("first", 0);
        first.events = vec![
            midi::Event::new(0, 0, Kind::Tempo(500_000)),
            midi::Event::new(
                0,
                1,
                Kind::TimeSig {
                    num: 4,
                    den: 4,
                    clocks_per_click: Some(24),
                    notated_32nds: Some(8),
                },
            ),
        ];
        let mut second = Track::new("second", 1);
        second.events = vec![
            midi::Event::new(0, 0, Kind::Tempo(666_667)),
            midi::Event::new(
                0,
                1,
                Kind::TimeSig {
                    num: 3,
                    den: 4,
                    clocks_per_click: None,
                    notated_32nds: None,
                },
            ),
        ];
        let midi = midi_with(vec![first, second]);
        let (tempo, tempo_evidence) = read_tempo(&midi);
        let (meter, meter_evidence) =
            read_meter(&midi, 480).expect("same-tick meter changes are bar-aligned");
        assert_eq!(tempo.len(), 1);
        assert_eq!(tempo[0].bpm, 89.999955);
        assert_eq!(
            tempo_evidence,
            BTreeSet::from(["event:second:0".to_string()])
        );
        assert_eq!(meter[0].numerator, 3);
        assert_eq!(
            meter_evidence,
            BTreeSet::from(["event:second:1".to_string()])
        );
    }

    #[test]
    fn inexact_svp_blick_positions_fail_instead_of_rounding() {
        let mut track = Track::new("voice", 0);
        track.events = note_events("voice", 1, 1, vec![Lyric::text("word", "word".into())]);
        let mut midi = midi_with(vec![track]);
        midi.ticks_per_beat = 1024;
        midi.time_base = TimeBase::PulsesPerQuarter(1024);

        let outcome = convert_midi(&midi, "english");
        assert!(!outcome.ok);
        assert!(outcome.svp.is_none());
        assert!(outcome.msg.as_deref().is_some_and(|message| {
            message.contains("cannot be represented exactly in Synthesizer V blicks")
        }));
        assert_eq!(outcome.topology, midi.topology);
    }

    #[test]
    fn every_attached_lyric_lane_gets_its_own_svp_track() {
        let mut first = Lyric::text("lane-1", "one".into());
        first.lane = "1".into();
        let mut second = Lyric::text("lane-2", "two".into());
        second.lane = "2".into();
        second.verse = 2;
        let mut track = Track::new("voice", 0);
        track.name = "Voice".into();
        track.events = note_events("voice", 0, 480, vec![first, second]);

        let outcome = convert_midi(&midi_with(vec![track]), "english");
        let project = svp(&outcome);
        assert_eq!(project.tracks.len(), 2);
        assert_eq!(project.tracks[0].main_group.notes[0].lyrics, "one");
        assert_eq!(project.tracks[1].main_group.notes[0].lyrics, "two");
        assert_eq!(outcome.placed, 2);
        assert!(outcome
            .projection
            .source_ids
            .contains("lyric:lane-1:occurrence:0:note-event:0"));
        assert!(outcome
            .projection
            .source_ids
            .contains("lyric:lane-2:occurrence:0:note-event:0"));
    }

    /// Two occurrences of the same note, as repeat unrolling produces them:
    /// one source id, two `occurrence` values. Both carry every verse, so the
    /// projector has to pick one per pass.
    fn repeated_note_events(track_id: &str, lyrics: Vec<Lyric>) -> Vec<midi::Event> {
        let mut events = Vec::new();
        let source_id = format!("{track_id}-note");
        for (pass, onset) in [0u32, 480].into_iter().enumerate() {
            let source = midi::NoteSource {
                id: source_id.clone(),
                occurrence: pass as u32,
                ..midi::NoteSource::default()
            };
            events.push(midi::Event::new(
                onset,
                events.len() as u32,
                Kind::NoteOn(NoteOn {
                    channel: Some(0),
                    key: Some(60),
                    velocity: Some(90),
                    source,
                    lyrics: lyrics.clone(),
                }),
            ));
            events.push(midi::Event::new(
                onset + 480,
                events.len() as u32,
                Kind::NoteOff(midi::NoteOff {
                    channel: Some(0),
                    key: Some(60),
                    velocity: Some(0),
                    source_id: Some(source_id.clone()),
                }),
            ));
        }
        events
    }

    fn verse(id: &str, text: &str, lane: &str) -> Lyric {
        let mut lyric = Lyric::text(id, text.into());
        lyric.lane = lane.into();
        lyric
    }

    #[test]
    fn stacked_verses_are_sung_one_repeat_pass_after_the_other() {
        // A score that stacks two verses under one melody means "play it again
        // and sing the next verse", not "sing both at once".
        let mut track = Track::new("voice", 0);
        track.name = "Voice".into();
        track.events = repeated_note_events(
            "voice",
            vec![verse("lane-1", "one", "1"), verse("lane-2", "two", "2")],
        );

        let outcome = convert_midi(&midi_with(vec![track]), "english");
        let project = svp(&outcome);
        assert_eq!(project.tracks.len(), 1);
        let sung: Vec<_> = project.tracks[0]
            .main_group
            .notes
            .iter()
            .map(|note| note.lyrics.as_str())
            .collect();
        assert_eq!(sung, vec!["one", "two"]);
    }

    #[test]
    fn a_word_only_a_later_verse_carries_is_still_sung_on_a_note_played_once() {
        // Verse markers and pickup syllables are commonly written on one verse
        // alone, at a spot outside the repeat. That note is played once, so
        // every verse is stacked on it and the later verse is the only text
        // there is: dropping it would lose a source word.
        let mut track = Track::new("voice", 0);
        track.name = "Voice".into();
        let mut events = repeated_note_events(
            "voice",
            vec![verse("lane-1", "one", "1"), verse("lane-2", "two", "2")],
        );
        let played_once = midi::NoteSource {
            id: "voice-tail".into(),
            ..midi::NoteSource::default()
        };
        events.push(midi::Event::new(
            960,
            events.len() as u32,
            Kind::NoteOn(NoteOn {
                channel: Some(0),
                key: Some(60),
                velocity: Some(90),
                source: played_once,
                lyrics: vec![verse("lane-2-only", "3.", "2")],
            }),
        ));
        events.push(midi::Event::new(
            1440,
            events.len() as u32,
            Kind::NoteOff(midi::NoteOff {
                channel: Some(0),
                key: Some(60),
                velocity: Some(0),
                source_id: Some("voice-tail".into()),
            }),
        ));
        track.events = events;

        let outcome = convert_midi(&midi_with(vec![track]), "english");
        let project = svp(&outcome);
        assert_eq!(project.tracks.len(), 1);
        let sung: Vec<_> = project.tracks[0]
            .main_group
            .notes
            .iter()
            .map(|note| note.lyrics.as_str())
            .collect();
        assert_eq!(sung, vec!["one", "two", "3."]);
    }

    #[test]
    fn a_replayed_note_never_borrows_another_verses_word() {
        // The first note is reached twice, so verse 2 owns its second pass.
        // MIDI has no measures, so nothing here can prove verse 2 is absent
        // from the whole passage rather than deliberately silent on this note;
        // borrowing verse 1's syllable would risk singing a word from the wrong
        // verse. The last note is played once, so every verse lands on it.
        let mut track = Track::new("voice", 0);
        track.name = "Voice".into();
        let mut events = repeated_note_events("voice", vec![verse("lane-1", "one", "1")]);
        let played_once = midi::NoteSource {
            id: "voice-tail".into(),
            ..midi::NoteSource::default()
        };
        events.push(midi::Event::new(
            960,
            events.len() as u32,
            Kind::NoteOn(NoteOn {
                channel: Some(0),
                key: Some(60),
                velocity: Some(90),
                source: played_once,
                lyrics: vec![verse("lane-2", "two", "2")],
            }),
        ));
        events.push(midi::Event::new(
            1440,
            events.len() as u32,
            Kind::NoteOff(midi::NoteOff {
                channel: Some(0),
                key: Some(60),
                velocity: Some(0),
                source_id: Some("voice-tail".into()),
            }),
        ));
        track.events = events;

        let outcome = convert_midi(&midi_with(vec![track]), "english");
        let project = svp(&outcome);
        let sung: Vec<_> = project.tracks[0]
            .main_group
            .notes
            .iter()
            .map(|note| note.lyrics.as_str())
            .collect();
        assert_eq!(sung, vec!["one", "two"]);
        // The replayed note is still not given verse 2's word, and it is not
        // written into the project as a wordless note either: it is preserved in
        // the source and the rendered stem, where an unsung note belongs.
        assert_eq!(project.tracks.len(), 1);
        assert!(project.tracks[0]
            .main_group
            .notes
            .iter()
            .all(|note| !note.lyrics.is_empty()));
    }

    #[test]
    fn verses_with_nowhere_to_go_keep_a_track_each_and_say_so() {
        // Without a repeat there is no second pass to put verse 2 on, so the
        // old shape is kept rather than silently dropping a verse.
        let mut track = Track::new("voice", 0);
        track.name = "Voice".into();
        track.events = note_events(
            "voice",
            0,
            480,
            vec![verse("lane-1", "one", "1"), verse("lane-2", "two", "2")],
        );

        let outcome = convert_midi(&midi_with(vec![track]), "english");
        let project = svp(&outcome);
        assert_eq!(project.tracks.len(), 2);
        assert!(outcome.tracks.iter().any(|report| report
            .warnings
            .iter()
            .any(|warning| warning.code == "LYRIC_VERSES_EXCEED_REPEAT_PASSES")));
    }

    /// One note per entry, placed and measured explicitly, so lanes can be
    /// written side by side, stacked in a chord, or replayed on a second pass.
    struct PlacedNote {
        onset: u32,
        pitch: u8,
        measure: u32,
        occurrence: u32,
        lyrics: Vec<Lyric>,
    }

    impl PlacedNote {
        fn new(onset: u32, measure: u32, lyrics: Vec<Lyric>) -> Self {
            Self {
                onset,
                pitch: 60,
                measure,
                occurrence: 0,
                lyrics,
            }
        }

        fn pitch(mut self, pitch: u8) -> Self {
            self.pitch = pitch;
            self
        }

        fn occurrence(mut self, occurrence: u32) -> Self {
            self.occurrence = occurrence;
            self
        }
    }

    fn placed_note_events(track_id: &str, notes: Vec<PlacedNote>) -> Vec<midi::Event> {
        let mut events = Vec::new();
        for note in notes {
            // Stable across passes, distinct within a chord: the replay reading
            // asks whether this very source note is played again.
            let source_id = format!("{track_id}-m{}-p{}", note.measure, note.pitch);
            events.push(midi::Event::new(
                note.onset,
                events.len() as u32,
                Kind::NoteOn(NoteOn {
                    channel: Some(0),
                    key: Some(note.pitch),
                    velocity: Some(90),
                    source: midi::NoteSource {
                        id: source_id.clone(),
                        measure: Some(note.measure),
                        occurrence: note.occurrence,
                        ..midi::NoteSource::default()
                    },
                    lyrics: note.lyrics,
                }),
            ));
            events.push(midi::Event::new(
                note.onset + 480,
                events.len() as u32,
                Kind::NoteOff(midi::NoteOff {
                    channel: Some(0),
                    key: Some(note.pitch),
                    velocity: Some(0),
                    source_id: Some(source_id),
                }),
            ));
        }
        events
    }

    fn raises(outcome: &ConvertOutcome, code: &str) -> bool {
        outcome
            .tracks
            .iter()
            .any(|report| report.warnings.iter().any(|warning| warning.code == code))
    }

    #[test]
    fn rows_that_never_share_an_instant_are_one_sung_lane() {
        // Row 2 takes over where row 1 stops writing: that is one vocal line
        // typed across two rows, not two singers.
        let mut track = Track::new("voice", 0);
        track.name = "Voice".into();
        track.events = placed_note_events(
            "voice",
            vec![
                PlacedNote::new(0, 1, vec![verse("lane-1a", "one", "1")]),
                PlacedNote::new(480, 2, vec![verse("lane-2a", "two", "2")]),
                PlacedNote::new(960, 3, vec![verse("lane-1b", "three", "1")]),
            ],
        );

        let outcome = convert_midi(&midi_with(vec![track]), "english");
        let project = svp(&outcome);
        assert_eq!(project.tracks.len(), 1);
        assert_eq!(project.tracks[0].name, "Voice");
        let sung: Vec<_> = project.tracks[0]
            .main_group
            .notes
            .iter()
            .map(|note| note.lyrics.as_str())
            .collect();
        assert_eq!(sung, vec!["one", "two", "three"]);
        assert!(raises(&outcome, "LYRIC_LANES_READ_AS_ONE_LINE"));
        assert!(!raises(&outcome, "LYRIC_VERSES_EXCEED_REPEAT_PASSES"));
    }

    #[test]
    fn rows_sharing_one_note_still_split_without_a_repeat() {
        // The same two rows, but now competing for a note: nothing says which
        // pass sings which, so the old split and its diagnostic stand.
        let mut track = Track::new("voice", 0);
        track.name = "Voice".into();
        track.events = placed_note_events(
            "voice",
            vec![
                PlacedNote::new(0, 1, vec![verse("lane-1a", "one", "1")]),
                PlacedNote::new(
                    480,
                    2,
                    vec![verse("lane-1b", "two", "1"), verse("lane-2a", "deux", "2")],
                ),
            ],
        );

        let outcome = convert_midi(&midi_with(vec![track]), "english");
        let project = svp(&outcome);
        assert_eq!(project.tracks.len(), 2);
        assert!(project.tracks[0].name.contains("lyric lane"));
        assert!(raises(&outcome, "LYRIC_VERSES_EXCEED_REPEAT_PASSES"));
        assert!(!raises(&outcome, "LYRIC_LANES_READ_AS_ONE_LINE"));
    }

    #[test]
    fn a_replayed_word_tail_stays_with_its_head_verse_across_measures() {
        let lyric = |id: &str, text: &str, verse_number: &str, syllabic| {
            let mut lyric = verse(id, text, verse_number);
            lyric.syllabic = syllabic;
            lyric
        };
        let mut track = Track::new("voice", 0);
        track.name = "Voice".into();
        track.events = placed_note_events(
            "voice",
            vec![
                PlacedNote::new(
                    0,
                    36,
                    vec![
                        lyric("m36-v1", "mère", "1", Some(midi::Syllabic::Single)),
                        lyric("m36-v2", "Joy", "2", Some(midi::Syllabic::Begin)),
                    ],
                ),
                PlacedNote::new(
                    480,
                    37,
                    vec![lyric("m37-v2", "eux,", "2", Some(midi::Syllabic::End))],
                ),
                PlacedNote::new(
                    960,
                    36,
                    vec![
                        lyric("m36-v1", "mère", "1", Some(midi::Syllabic::Single)),
                        lyric("m36-v2", "Joy", "2", Some(midi::Syllabic::Begin)),
                    ],
                )
                .occurrence(1),
                PlacedNote::new(
                    1440,
                    37,
                    vec![lyric("m37-v2", "eux,", "2", Some(midi::Syllabic::End))],
                )
                .occurrence(1),
                PlacedNote::new(
                    1920,
                    38,
                    vec![lyric("m38-v1", "joyeux", "1", Some(midi::Syllabic::Single))],
                )
                .occurrence(1),
            ],
        );
        track.events.sort_by_key(|event| (event.tick, event.order));
        let midi = midi_with(vec![track]);
        let outcome = convert_midi_with_profile(
            &midi,
            "english",
            None,
            ExportTarget::Svp,
            PronunciationProfile::Automatic,
        );
        let project = svp(&outcome);
        let notes = &project.tracks[0].main_group.notes;
        assert_eq!(
            notes.len(),
            4,
            "the first-pass `eux` tail stays source-only"
        );
        let lyrics: Vec<_> = notes.iter().map(|note| note.lyrics.as_str()).collect();
        assert_eq!(lyrics[0], "mère");
        assert_eq!(lyrics[1], "Joyeux,");
        assert_eq!(lyrics[2], "+");
        assert_eq!(lyrics[3], "joyeux");
        assert_eq!(
            outcome.svp.as_ref().unwrap().tracks[0].notes[1].pronunciation_language,
            Some(crate::engine::projection::PronunciationLanguage::French)
        );
        assert_eq!(
            notes.iter().map(|note| note.onset).collect::<Vec<_>>(),
            [0, 960 * 1_470_000, 1440 * 1_470_000, 1920 * 1_470_000]
        );
    }

    #[test]
    fn a_common_refrain_borrows_a_head_and_keeps_its_row_owned_tail() {
        let lyric = |id: &str, text: &str, verse_number: &str, syllabic| {
            let mut lyric = verse(id, text, verse_number);
            lyric.syllabic = syllabic;
            lyric
        };
        let mut track = Track::new("voice", 0);
        track.name = "Voice".into();
        track.events = placed_note_events(
            "voice",
            vec![
                PlacedNote::new(
                    0,
                    1,
                    vec![
                        verse("lane-1-intro", "one", "1"),
                        verse("lane-2-intro", "un", "2"),
                    ],
                ),
                PlacedNote::new(
                    480,
                    36,
                    vec![lyric("m36-v2", "bon", "2", Some(midi::Syllabic::Begin))],
                ),
                PlacedNote::new(
                    960,
                    37,
                    vec![lyric("m37-v2", "jour", "2", Some(midi::Syllabic::End))],
                ),
                PlacedNote::new(
                    1440,
                    36,
                    vec![lyric("m36-v2", "bon", "2", Some(midi::Syllabic::Begin))],
                )
                .occurrence(1),
                PlacedNote::new(
                    1920,
                    37,
                    vec![lyric("m37-v2", "jour", "2", Some(midi::Syllabic::End))],
                )
                .occurrence(1),
                PlacedNote::new(2400, 38, vec![verse("m38-v1", "joyeux", "1")]).occurrence(1),
            ],
        );
        track.events.sort_by_key(|event| (event.tick, event.order));
        let outcome = convert_midi_with_profile(
            &midi_with(vec![track]),
            "english",
            None,
            ExportTarget::Svp,
            PronunciationProfile::Automatic,
        );
        let project = svp(&outcome);
        let lyrics: Vec<_> = project.tracks[0]
            .main_group
            .notes
            .iter()
            .map(|note| note.lyrics.as_str())
            .collect();
        assert_eq!(lyrics, ["one", "bonjour", "+", "bonjour", "+", "joyeux"]);
        assert_eq!(outcome.placed, 6);
        let projected = &outcome.svp.as_ref().unwrap().tracks[0].notes;
        assert_eq!(
            projected[1].pronunciation_language,
            Some(crate::engine::projection::PronunciationLanguage::French)
        );
        assert_eq!(
            projected[2].pronunciation_language,
            Some(crate::engine::projection::PronunciationLanguage::French)
        );
    }

    #[test]
    fn rows_on_two_notes_of_one_chord_still_split_without_a_repeat() {
        // No note carries both rows, yet both sound at the same instant: the
        // rows are rivals for that moment, so they stay apart.
        let mut track = Track::new("voice", 0);
        track.name = "Voice".into();
        track.events = placed_note_events(
            "voice",
            vec![
                PlacedNote::new(0, 1, vec![verse("lane-1a", "one", "1")]),
                PlacedNote::new(0, 1, vec![verse("lane-2a", "deux", "2")]).pitch(64),
            ],
        );

        let outcome = convert_midi(&midi_with(vec![track]), "english");
        assert!(raises(&outcome, "LYRIC_VERSES_EXCEED_REPEAT_PASSES"));
        assert!(!raises(&outcome, "LYRIC_LANES_READ_AS_ONE_LINE"));
        let project = svp(&outcome);
        assert!(project
            .tracks
            .iter()
            .all(|projected| projected.name.contains("lyric lane")));
    }

    #[test]
    fn three_rows_over_a_two_pass_repeat_keep_a_track_each() {
        // Two passes cannot carry three verses even when the rows never meet:
        // the pass-indexed reading has nowhere to sing the third, so the split
        // and its diagnostic stand.
        let mut track = Track::new("voice", 0);
        track.name = "Voice".into();
        let mut notes = Vec::new();
        for pass in 0..2u32 {
            for measure in 1..=3u32 {
                notes.push(
                    PlacedNote::new(
                        pass * 1440 + (measure - 1) * 480,
                        measure,
                        vec![verse(
                            &format!("lane-{measure}"),
                            &format!("w{measure}"),
                            &measure.to_string(),
                        )],
                    )
                    .occurrence(pass),
                );
            }
        }
        track.events = placed_note_events("voice", notes);

        let outcome = convert_midi(&midi_with(vec![track]), "english");
        let project = svp(&outcome);
        assert_eq!(project.tracks.len(), 3);
        assert!(raises(&outcome, "LYRIC_VERSES_EXCEED_REPEAT_PASSES"));
        assert!(!raises(&outcome, "LYRIC_LANES_READ_AS_ONE_LINE"));
    }

    #[test]
    fn a_blank_second_row_under_every_note_does_not_block_the_merge() {
        // An exporter that writes an empty entry on every note of a second row
        // claims no word there, so the rows still read as one line.
        let mut track = Track::new("voice", 0);
        track.name = "Voice".into();
        let mut blank = verse("lane-2a", "", "2");
        blank.state = midi::LyricState::ExplicitEmpty;
        track.events = placed_note_events(
            "voice",
            vec![
                PlacedNote::new(0, 1, vec![verse("lane-1a", "one", "1"), blank]),
                PlacedNote::new(480, 2, vec![verse("lane-2b", "two", "2")]),
            ],
        );

        let outcome = convert_midi(&midi_with(vec![track]), "english");
        let project = svp(&outcome);
        assert_eq!(project.tracks.len(), 1);
        assert!(raises(&outcome, "LYRIC_LANES_READ_AS_ONE_LINE"));
    }

    #[test]
    fn verse_order_follows_the_number_not_the_label() {
        // Sorting lane labels as text would sing verse 10 on the second pass.
        let lanes: BTreeSet<String> = ["1", "2", "10"].iter().map(|s| s.to_string()).collect();
        assert_eq!(ordered_lanes(&lanes), vec!["1", "2", "10"]);
    }

    fn sung_lyrics(xml: &str) -> Vec<String> {
        let outcome = convert_auto(xml.as_bytes(), "english");
        assert!(outcome.ok, "{:?}", outcome.msg);
        svp(&outcome)
            .tracks
            .first()
            .expect("one vocal track")
            .main_group
            .notes
            .iter()
            .map(|note| note.lyrics.clone())
            .collect()
    }

    /// Every projected lane as it reaches the target: its name, whether it opens
    /// muted, and each note's rendered lyric. `sung_lyrics` reads the first lane
    /// only; a test that cares *where* an untexted note went reads this.
    fn lanes(xml: &str) -> Vec<(String, bool, Vec<String>)> {
        let outcome = convert_auto(xml.as_bytes(), "english");
        assert!(outcome.ok, "{:?}", outcome.msg);
        svp(&outcome)
            .tracks
            .iter()
            .map(|track| {
                (
                    track.name.clone(),
                    track.mixer.mute,
                    track
                        .main_group
                        .notes
                        .iter()
                        .map(|note| note.lyrics.clone())
                        .collect(),
                )
            })
            .collect()
    }

    #[test]
    fn a_shared_refrain_can_change_rows_after_a_rest_before_the_barline() {
        let score = r#"<museScore version="3.02"><Score>
          <Division>480</Division>
          <Part><trackName>Voice</trackName><Staff id="1"/></Part>
          <Staff id="1">
            <Measure><startRepeat/><voice>
              <Chord><durationType>whole</durationType>
                <Lyrics><text>one</text></Lyrics><Lyrics><no>1</no><text>two</text></Lyrics>
                <Note><pitch>60</pitch></Note></Chord>
            </voice></Measure>
            <Measure><voice><Chord><durationType>whole</durationType>
              <Lyrics><text>grand</text></Lyrics><Note><pitch>62</pitch></Note>
            </Chord></voice></Measure>
            <Measure><voice>
              <Chord><durationType>half</durationType>
                <Lyrics><text>mère</text></Lyrics><Note><pitch>64</pitch></Note></Chord>
              <Rest><durationType>quarter</durationType></Rest>
              <Chord><durationType>quarter</durationType>
                <Lyrics><no>1</no><syllabic>begin</syllabic><text>Joy</text></Lyrics>
                <Note><pitch>65</pitch></Note></Chord>
            </voice></Measure>
            <Measure><voice><Chord><durationType>whole</durationType>
              <Lyrics><no>1</no><syllabic>end</syllabic><text>eux</text></Lyrics>
              <Note><pitch>67</pitch></Note></Chord></voice><endRepeat>2</endRepeat></Measure>
          </Staff></Score></museScore>"#;
        assert_eq!(
            sung_lyrics(score),
            ["one", "grand", "mère", "Joyeux", "+", "two", "grand", "mère", "Joyeux", "+"]
        );
        let competing = score.replace(
            "<Lyrics><text>grand</text></Lyrics>",
            "<Lyrics><text>grand</text></Lyrics><Lyrics><no>1</no><text>autre</text></Lyrics>",
        );
        assert_eq!(
            sung_lyrics(&competing),
            ["one", "grand", "mère", "two", "autre", "Joyeux", "+"]
        );
    }

    #[test]
    fn a_refrain_written_once_under_a_repeat_is_sung_on_every_pass() {
        // Verses stack only under the passage whose words differ. The refrain
        // that follows carries one line of text for both passes, and the score
        // repeats it verbatim. Reading the second pass as "verse 2 is silent
        // here" would delete the refrain from half the piece.
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<museScore version="3.02">
  <Score>
    <Division>480</Division>
    <Part><trackName>Voice</trackName><Staff id="1"/></Part>
    <Staff id="1">
      <Measure><startRepeat/><voice>
        <Chord><durationType>whole</durationType>
          <Lyrics><text>one</text></Lyrics>
          <Lyrics><no>1</no><text>two</text></Lyrics>
          <Note><pitch>60</pitch></Note>
        </Chord>
      </voice></Measure>
      <Measure><voice>
        <Chord><durationType>whole</durationType>
          <Lyrics><text>bam</text></Lyrics>
          <Note><pitch>62</pitch></Note>
        </Chord>
      </voice><endRepeat>2</endRepeat></Measure>
    </Staff>
  </Score>
</museScore>"#;
        assert_eq!(sung_lyrics(xml), vec!["one", "bam", "two", "bam"]);
    }

    #[test]
    fn a_melisma_holds_the_last_note_its_line_reaches() {
        // MuseScore states a melisma as the distance from its syllable to the
        // *onset* of the last note the line covers: `<ticks>960</ticks>` on a
        // quarter-note syllable reaches the note two quarters later, and that
        // note is the one the line ends on. Read as an exclusive bound it was
        // left wordless and dropped from the sung lane, which is one note of
        // every melisma in a score lost.
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<museScore version="3.02">
  <Score>
    <Division>480</Division>
    <Part><trackName>Voice</trackName><Staff id="1"/></Part>
    <Staff id="1">
      <Measure><voice>
        <Chord><durationType>quarter</durationType>
          <Lyrics><text>court</text><ticks>960</ticks></Lyrics>
          <Note><pitch>60</pitch></Note>
        </Chord>
        <Chord><durationType>quarter</durationType><Note><pitch>62</pitch></Note></Chord>
        <Chord><durationType>quarter</durationType><Note><pitch>64</pitch></Note></Chord>
        <Chord><durationType>quarter</durationType><Note><pitch>65</pitch></Note></Chord>
      </voice></Measure>
    </Staff>
  </Score>
</museScore>"#;
        // Three notes sung: the syllable and the two the melisma line reaches.
        // The fourth begins past the line and stays wordless.
        assert_eq!(sung_lyrics(xml), vec!["court", "-", "-"]);
    }

    #[test]
    fn a_verse_that_sings_elsewhere_in_the_measure_stays_silent_where_it_says_nothing() {
        // Both verses sing in this measure but divide the words differently:
        // verse 1 spends two notes on "o-pened" where verse 2 spends one on
        // "ne" and then holds. Verse 2's silence on the second note is what the
        // score writes, and borrowing verse 1's syllable would sing a word from
        // the wrong verse.
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<museScore version="3.02">
  <Score>
    <Division>480</Division>
    <Part><trackName>Voice</trackName><Staff id="1"/></Part>
    <Staff id="1">
      <Measure><startRepeat/><voice>
        <Chord><durationType>half</durationType>
          <Lyrics><text>o</text></Lyrics>
          <Lyrics><no>1</no><text>ne</text></Lyrics>
          <Note><pitch>60</pitch></Note>
        </Chord>
        <Chord><durationType>half</durationType>
          <Lyrics><text>pened</text></Lyrics>
          <Note><pitch>62</pitch></Note>
        </Chord>
      </voice><endRepeat>2</endRepeat></Measure>
    </Staff>
  </Score>
</museScore>"#;
        // Verse 2's silence on the second note is preserved as silence, not
        // borrowed from verse 1 — and the note itself survives on the muted
        // wordless, and a wordless note is not written into a vocal project.
        assert_eq!(
            lanes(xml),
            vec![(
                "Voice".to_string(),
                false,
                vec!["o".to_string(), "pened".into(), "ne".into()],
            )]
        );
    }

    #[test]
    fn standalone_lyrics_remain_source_only_when_attached_lanes_exist() {
        let mut attached = Lyric::text("attached", "owned".into());
        attached.lane = "1".into();
        let standalone = Lyric::text("standalone", "event".into());
        let mut track = Track::new("mixed-lyrics", 0);
        track.events = note_events("mixed-lyrics", 0, 480, vec![attached]);
        track.events[1].order = 2;
        track
            .events
            .insert(1, midi::Event::new(0, 1, Kind::Lyrics(standalone.clone())));

        let outcome = convert_midi(&midi_with(vec![track]), "english");
        let project = svp(&outcome);
        assert_eq!(project.tracks.len(), 1);
        assert_eq!(project.tracks[0].main_group.notes.len(), 1);
        assert_eq!(project.tracks[0].main_group.notes[0].lyrics, "owned");
        assert_eq!(outcome.placed, 1);
        assert_eq!(
            outcome.tracks[0].lyric_status.state,
            LyricStatusState::Ambiguous
        );
        assert!(outcome.tracks[0]
            .warnings
            .iter()
            .any(|warning| warning.code == "STANDALONE_LYRICS_LEFT_SOURCE_ONLY"));
        assert!(!outcome
            .projection
            .source_ids
            .contains(&standalone_lyric_instance_id(
                &standalone,
                "mixed-lyrics",
                1
            )));
        assert!(!outcome
            .projection
            .source_ids
            .contains("event:mixed-lyrics:1"));
    }

    #[test]
    fn unique_complete_external_lyric_stream_binds_without_name_evidence() {
        let mut lyrics = Track::new("lyrics", 0);
        lyrics.events.push(midi::Event::new(
            0,
            0,
            Kind::Lyrics(Lyric::text("word", "let".into())),
        ));
        let mut melody = Track::new("melody", 1);
        melody.name = "Soprano Vocal Melody".into();
        melody.events = note_events("melody", 0, 480, Vec::new());

        let midi = kar_with(vec![lyrics, melody]);
        let automatic = convert_midi(&midi, "english");
        let project = svp(&automatic);
        assert_eq!(project.tracks.len(), 1);
        assert_eq!(project.tracks[0].main_group.notes[0].lyrics, "let");
        assert_eq!(automatic.placed, 1);
        assert_eq!(automatic.tracks[1].role, "vocal");
        assert_eq!(automatic.tracks[1].source_role, SourceRole::Vocal);
        assert!(automatic
            .projection
            .source_ids
            .contains("lyric:word:event:lyrics:0"));
        assert_eq!(
            automatic.tracks[1].export_representation,
            ExportRepresentation::VocalNotesAndReferenceMix
        );
        assert!(automatic.tracks[1]
            .warnings
            .iter()
            .any(|warning| warning.code == "EXTERNAL_KARAOKE_MELODY_TARGET"));
    }

    #[test]
    fn ordinary_midi_never_rebinds_a_detached_lyric_stream() {
        let mut lyrics = Track::new("lyrics", 0);
        lyrics.events.push(midi::Event::new(
            0,
            0,
            Kind::Lyrics(Lyric::text("word", "let".into())),
        ));
        let melody = pitched_track("melody", &[(0, 480, 60, 0)]);

        let outcome = convert_midi(&midi_with(vec![lyrics, melody]), "english");
        let project = svp(&outcome);
        assert_eq!(outcome.placed, 0);
        assert!(project.tracks.is_empty());
        assert!(!outcome
            .projection
            .source_ids
            .contains("lyric:word:event:lyrics:0"));
    }

    #[test]
    fn kar_binding_never_replaces_a_target_owned_lyric_stream() {
        let mut detached = Track::new("detached", 0);
        detached.events.push(midi::Event::new(
            0,
            0,
            Kind::Lyrics(Lyric::text("detached-word", "external".into())),
        ));
        let mut melody = pitched_track("melody", &[(0, 480, 60, 0)]);
        melody.events.insert(
            0,
            midi::Event::new(
                0,
                0,
                Kind::Lyrics(Lyric::text("owned-word", "owned".into())),
            ),
        );
        for (order, event) in melody.events.iter_mut().enumerate() {
            event.order = order as u32;
        }

        let outcome = convert_midi(&kar_with(vec![detached, melody]), "english");
        assert_eq!(outcome.placed, 1);
        let project = svp(&outcome);
        assert_eq!(project.tracks.len(), 1);
        assert_eq!(project.tracks[0].main_group.notes[0].lyrics, "owned");
        assert!(!outcome
            .projection
            .source_ids
            .contains("lyric:detached-word:event:detached:0"));
    }

    #[test]
    fn ambiguous_external_lyric_streams_remain_unassigned_even_with_override() {
        let mut lyrics_a = Track::new("lyrics-a", 0);
        lyrics_a.events.push(midi::Event::new(
            0,
            0,
            Kind::Lyrics(Lyric::text("word-a", "first".into())),
        ));
        let mut lyrics_b = Track::new("lyrics-b", 1);
        lyrics_b.events.push(midi::Event::new(
            0,
            0,
            Kind::Lyrics(Lyric::text("word-b", "second".into())),
        ));
        let mut melody = Track::new("melody", 2);
        melody.events = note_events("melody", 0, 480, Vec::new());

        let outcome = convert_midi_with(
            &kar_with(vec![lyrics_a, lyrics_b, melody]),
            "english",
            Some(&HashMap::from([(2usize, true)])),
        );
        let project = svp(&outcome);
        assert_eq!(project.tracks.len(), 1);
        assert_eq!(project.tracks[0].main_group.notes[0].lyrics, "");
        assert_eq!(outcome.placed, 0);
    }

    #[test]
    fn soft_karaoke_controls_are_metadata_and_never_sung() {
        let lyrics = karaoke_text_track(
            "words",
            &[(0, "\\let"), (120, "."), (240, "/...."), (480, "/it")],
        );
        let melody = pitched_track("melody", &[(0, 240, 60, 0), (480, 240, 62, 0)]);

        let outcome = convert_midi(&kar_with(vec![lyrics, melody]), "english");
        let project = svp(&outcome);
        assert_eq!(outcome.placed, 2);
        assert_eq!(
            project.tracks[0]
                .main_group
                .notes
                .iter()
                .map(|note| note.lyrics.as_str())
                .collect::<Vec<_>>(),
            vec!["let", "it"]
        );
        assert_eq!(outcome.tracks[0].lyric_status.source_text_count, 2);
        assert!(outcome.tracks[0].warnings.iter().any(|warning| {
            warning.code == "KARAOKE_CONTROLS_PRESERVED_AS_METADATA"
                && warning.message.starts_with('2')
        }));
    }

    #[test]
    fn incomplete_or_non_unique_external_matches_remain_source_only() {
        let partial_words =
            karaoke_text_track("partial", &[(0, "\\one"), (480, "two"), (960, "three")]);
        let partial_melody = pitched_track("short", &[(0, 240, 60, 0), (480, 240, 62, 0)]);
        let partial = convert_midi(&kar_with(vec![partial_words, partial_melody]), "english");
        assert_eq!(partial.placed, 0);
        assert!(svp(&partial).tracks.is_empty());

        let ambiguous_words = karaoke_text_track("ambiguous", &[(0, "\\one"), (480, "two")]);
        let first = pitched_track("first", &[(0, 240, 60, 0), (480, 240, 62, 0)]);
        let second = pitched_track("second", &[(0, 240, 65, 1), (480, 240, 67, 1)]);
        let ambiguous = convert_midi(&kar_with(vec![ambiguous_words, first, second]), "english");
        assert_eq!(ambiguous.placed, 0);
        assert!(svp(&ambiguous).tracks.is_empty());
        assert!(ambiguous.tracks[0]
            .warnings
            .iter()
            .any(|warning| warning.code == "EXTERNAL_KARAOKE_LYRICS_AMBIGUOUS"));
    }

    #[test]
    fn percussion_candidates_are_excluded_and_chord_pitches_stay_unassigned() {
        let percussion_words = karaoke_text_track("drum-words", &[(0, "\\hit")]);
        let percussion = pitched_track("drums", &[(0, 240, 36, 9)]);
        let rejected = convert_midi(&kar_with(vec![percussion_words, percussion]), "english");
        assert_eq!(rejected.placed, 0);
        assert!(svp(&rejected).tracks.is_empty());

        let words = karaoke_text_track("words", &[(0, "\\one"), (480, "two")]);
        let chord = pitched_track(
            "melody",
            &[(0, 240, 60, 0), (0, 240, 64, 0), (480, 240, 67, 0)],
        );
        let outcome = convert_midi(&kar_with(vec![words, chord]), "english");
        let project = svp(&outcome);
        assert_eq!(outcome.placed, 1);
        assert_eq!(
            project.tracks[0]
                .main_group
                .notes
                .iter()
                .filter(|note| note.lyrics == "two")
                .count(),
            1
        );
        assert!(project.tracks[0]
            .main_group
            .notes
            .iter()
            .filter(|note| note.onset == 0)
            .all(|note| note.lyrics.is_empty()));
        assert!(outcome.tracks[0].warnings.iter().any(|warning| {
            warning.code == "KARAOKE_CHORD_PITCH_AMBIGUOUS" && warning.message.starts_with('1')
        }));
    }

    #[test]
    fn midi_lyric_line_breaks_are_controls_not_tokens() {
        let mut lyrics = Track::new("lyrics", 0);
        for (order, (tick, value)) in [(0, (0, "\r")), (1, (0, "let")), (2, (480, "it"))] {
            lyrics.events.push(midi::Event::new(
                tick,
                order,
                Kind::Lyrics(Lyric::text(format!("lyric-{order}"), value.into())),
            ));
        }
        let melody = pitched_track("melody", &[(0, 240, 60, 0), (480, 240, 62, 0)]);
        let outcome = convert_midi(&kar_with(vec![lyrics, melody]), "english");
        let project = svp(&outcome);
        assert_eq!(outcome.placed, 2);
        assert_eq!(
            project.tracks[0]
                .main_group
                .notes
                .iter()
                .map(|note| note.lyrics.as_str())
                .collect::<Vec<_>>(),
            vec!["let", "it"]
        );
        assert_eq!(outcome.tracks[0].lyric_status.source_text_count, 2);
    }

    #[test]
    fn explicit_profiles_duplicate_selection_retains_meaningful_priority_and_reports_conflicts() {
        for (profile, prefix) in [
            (PronunciationProfile::FrenchMillefeuille, "FRENCH"),
            (PronunciationProfile::EnglishArpabet, "ENGLISH"),
            (PronunciationProfile::Automatic, "AUTOMATIC"),
            (PronunciationProfile::SpanishDiffSinger, "SPANISH"),
            (PronunciationProfile::PortugueseDiffSinger, "PORTUGUESE"),
            (PronunciationProfile::GermanDiffSinger, "GERMAN"),
        ] {
            for state in [
                midi::LyricState::Continuation,
                midi::LyricState::SyllableSplit,
                midi::LyricState::Unsupported("opaque".into()),
                midi::LyricState::Text("vent".into()),
            ] {
                for blank_first in [false, true] {
                    let mut first = Lyric::text("first-meaningful", "original".into());
                    first.state = state.clone();
                    let mut lyrics = vec![first, Lyric::text("second", "rêves".into())];
                    if blank_first {
                        lyrics.insert(0, Lyric::text("blank", " ".into()));
                    }
                    let note = SourceNote {
                        onset: 0,
                        duration: 480,
                        pitch: Some(60),
                        source_order: 0,
                        end_order: 1,
                        source: midi::NoteSource::default(),
                        lyrics,
                    };
                    let before = note.lyrics.clone();
                    let lanes = vec!["1".into()];
                    let selected = selected_attached_lyric(
                        &note,
                        &lanes,
                        &BTreeSet::new(),
                        &BTreeSet::new(),
                        profile,
                    )
                    .unwrap();
                    assert_eq!(selected.id, "first-meaningful");
                    let diagnostics = duplicate_lyric_diagnostics(&note, selected, "note", profile);
                    assert!(diagnostics
                        .iter()
                        .any(|w| w.code == format!("{prefix}_DUPLICATE_LYRIC_CONFLICT")));
                    assert_eq!(
                        diagnostics
                            .iter()
                            .any(|w| w.code == format!("{prefix}_DUPLICATE_BLANK_RESOLVED")),
                        blank_first
                    );
                    assert_eq!(note.lyrics, before);
                    let default = selected_attached_lyric(
                        &note,
                        &lanes,
                        &BTreeSet::new(),
                        &BTreeSet::new(),
                        PronunciationProfile::Default,
                    )
                    .unwrap();
                    assert_eq!(
                        default.id,
                        if blank_first {
                            "blank"
                        } else {
                            "first-meaningful"
                        }
                    );
                }
            }
        }
    }

    #[test]
    fn explicit_profiles_duplicate_diagnostics_follow_playback_eligibility_and_specific_priority() {
        for (profile, prefix) in [
            (PronunciationProfile::FrenchMillefeuille, "FRENCH"),
            (PronunciationProfile::EnglishArpabet, "ENGLISH"),
            (PronunciationProfile::Automatic, "AUTOMATIC"),
            (PronunciationProfile::SpanishDiffSinger, "SPANISH"),
            (PronunciationProfile::PortugueseDiffSinger, "PORTUGUESE"),
            (PronunciationProfile::GermanDiffSinger, "GERMAN"),
        ] {
            let mut blank = Lyric::text("blank", String::new());
            blank.time_only = vec![1];
            let mut text = Lyric::text("specific", "rêves".into());
            text.time_only = vec![1, 2];
            let unrestricted = Lyric::text("unrestricted", "vent".into());
            let mut other_row = Lyric::text("other-row", "court".into());
            other_row.lane = "2".into();
            let mut note = SourceNote {
                onset: 0,
                duration: 480,
                pitch: Some(60),
                source_order: 0,
                end_order: 1,
                source: midi::NoteSource::default(),
                lyrics: vec![unrestricted, blank, text, other_row],
            };
            for (occurrence, expected, resolved) in [
                (0, "specific", true),
                (1, "specific", false),
                (2, "unrestricted", false),
            ] {
                note.source.occurrence = occurrence;
                let selected = selected_attached_lyric(
                    &note,
                    &["1".into()],
                    &BTreeSet::new(),
                    &BTreeSet::new(),
                    profile,
                )
                .unwrap();
                assert_eq!(selected.id, expected);
                let diagnostics = duplicate_lyric_diagnostics(&note, selected, "note", profile);
                assert_eq!(diagnostics.len(), usize::from(resolved));
                assert_eq!(
                    diagnostics
                        .iter()
                        .any(|w| w.code == format!("{prefix}_DUPLICATE_BLANK_RESOLVED")),
                    resolved
                );
            }
            note.source.occurrence = 0;
            note.lyrics.retain(|lyric| lyric.id != "specific");
            let selected = selected_attached_lyric(
                &note,
                &["1".into()],
                &BTreeSet::new(),
                &BTreeSet::new(),
                profile,
            )
            .unwrap();
            assert_eq!(
                selected.id, "blank",
                "unrestricted text cannot replace a playback-specific blank"
            );
            assert!(duplicate_lyric_diagnostics(&note, selected, "note", profile).is_empty());
        }
    }

    #[test]
    fn karaoke_tokens_skip_zero_duration_and_unpitched_notes() {
        let source_note = |id: &str, onset, duration, pitch| SourceNote {
            onset,
            duration,
            pitch,
            source_order: 0,
            end_order: 1,
            source: midi::NoteSource {
                id: id.into(),
                ..midi::NoteSource::default()
            },
            lyrics: Vec::new(),
        };
        let token = TimedLyric {
            track_id: "lyrics".into(),
            tick: 0,
            order: 0,
            lyric: Lyric::text("token", "word".into()),
            origin: TimedLyricOrigin::KaraokeText,
        };
        let notes = vec![
            source_note("zero-duration", 0, 0, Some(60)),
            source_note("unpitched", 0, 480, None),
            source_note("projectable", 10, 480, Some(62)),
        ];

        let assignment = karaoke_assignment(&[token], &notes, 480);
        assert_eq!(assignment.len(), 1);
        assert_eq!(
            assignment.get(&2).map(|timed| &timed.lyric.state),
            Some(&midi::LyricState::Text("word".into()))
        );
    }

    #[test]
    fn grace_note_is_counted_but_never_given_an_invented_svp_duration() {
        let mut lyric = Lyric::text("grace-lyric", "let".into());
        lyric.lane = "1".into();
        let mut track = Track::new("grace", 0);
        track.events = note_events("grace", 0, 0, vec![lyric]);

        let outcome = convert_midi(&midi_with(vec![track]), "english");
        assert_eq!(outcome.tracks[0].notes, 1);
        assert_eq!(outcome.placed, 0);
        assert!(svp(&outcome).tracks.is_empty());
        assert!(!outcome
            .projection
            .source_ids
            .contains("note:grace:grace-note:occurrence:0:event:0"));
    }
    /// A source lyric track plus one note per word, so a projected note carries
    /// the exact text the source states.
    fn worded_melody(words: &[(u32, &str)]) -> Midi {
        let mut lyrics = Track::new("lyrics", 0);
        for (order, (tick, value)) in words.iter().enumerate() {
            lyrics.events.push(midi::Event::new(
                *tick,
                u32::try_from(order).expect("test order fits"),
                Kind::Lyrics(Lyric::text(format!("lyric-{order}"), (*value).into())),
            ));
        }
        let notes: Vec<(u32, u32, u8, u8)> = words
            .iter()
            .enumerate()
            .map(|(index, (tick, _))| (*tick, 240, 60 + u8::try_from(index).expect("fits"), 0))
            .collect();
        kar_with(vec![lyrics, pitched_track("melody", &notes)])
    }

    fn ustx_of(outcome: &ConvertOutcome) -> String {
        let bytes = crate::engine::target::serialize_to(
            ExportTarget::Ustx,
            outcome.svp.as_ref().expect("conversion succeeds"),
        )
        .expect("the projection is representable");
        String::from_utf8(bytes).expect("USTX is UTF-8")
    }

    fn reinterpretations(outcome: &ConvertOutcome) -> Vec<&Diagnostic> {
        outcome
            .tracks
            .iter()
            .flat_map(|report| &report.warnings)
            .filter(|warning| warning.code == crate::engine::target::LYRIC_REINTERPRETED_BY_TARGET)
            .collect()
    }

    /// `UVoicePart.Validate` sets `Extends` on any lyric starting with `"+"`, so a
    /// source word that genuinely begins with `+` is written byte-faithfully and
    /// still read as a continuation of the previous note. The format offers no
    /// escape, so refusing a whole score over one word would be disproportionate
    /// — but silence would be silent loss. Diagnose the note and export anyway.
    #[test]
    fn a_source_word_starting_with_plus_is_diagnosed_for_openutau_and_written_unchanged() {
        let midi = worded_melody(&[(0, "+plus"), (480, "ok")]);
        let outcome = convert_midi_with_target(&midi, "english", None, ExportTarget::Ustx);
        assert!(
            outcome.ok,
            "the export must still succeed: {:?}",
            outcome.msg
        );
        assert_eq!(outcome.placed, 2);

        let raised = reinterpretations(&outcome);
        assert_eq!(raised.len(), 1, "one note, one diagnostic: {raised:?}");
        assert_eq!(raised[0].severity, DiagnosticSeverity::Warning);
        assert_eq!(
            raised[0].source_id.as_deref(),
            Some("note:melody:melody-note-0:occurrence:0:event:0"),
            "the diagnostic must name the note whose word is reinterpreted"
        );
        assert!(
            raised[0].message.contains("\"+plus\""),
            "the message must name the affected lyric text: {}",
            raised[0].message
        );
        assert!(
            raised[0].message.contains("continuation"),
            "the message must say how OpenUtau will read it: {}",
            raised[0].message
        );

        // The word itself is written exactly as the source states it.
        let yaml = ustx_of(&outcome);
        assert!(yaml.contains("lyric: \"+plus\"\n"), "{yaml}");
        assert!(yaml.contains("lyric: \"ok\"\n"), "{yaml}");
    }

    /// `UNote.ToPhonemizerNote` replaces `\[(.*)\]` in the lyric, so bracketed
    /// source text is taken for a phonetic hint and stripped before the phonemizer
    /// sees it. Same contract: exact bytes, one diagnostic, export succeeds.
    #[test]
    fn a_bracketed_source_word_is_diagnosed_for_openutau_and_written_unchanged() {
        let midi = worded_melody(&[(0, "sing [hint] it"), (480, "ok")]);
        let outcome = convert_midi_with_target(&midi, "english", None, ExportTarget::Ustx);
        assert!(
            outcome.ok,
            "the export must still succeed: {:?}",
            outcome.msg
        );

        let raised = reinterpretations(&outcome);
        assert_eq!(raised.len(), 1, "one note, one diagnostic: {raised:?}");
        assert_eq!(raised[0].severity, DiagnosticSeverity::Warning);
        assert_eq!(
            raised[0].source_id.as_deref(),
            Some("note:melody:melody-note-0:occurrence:0:event:0")
        );
        assert!(
            raised[0].message.contains("\"sing [hint] it\""),
            "the message must name the affected lyric text: {}",
            raised[0].message
        );
        assert!(
            raised[0].message.contains("phonetic hint"),
            "the message must say how OpenUtau will read it: {}",
            raised[0].message
        );

        let yaml = ustx_of(&outcome);
        assert!(yaml.contains("lyric: \"sing [hint] it\"\n"), "{yaml}");
    }

    /// The diagnostic belongs to the target, not to the source: the same score
    /// analysed for Synthesizer V must report exactly what release 0.4.9 reported.
    #[test]
    fn the_reinterpretation_diagnostic_is_scoped_to_the_target_that_reinterprets() {
        for words in [
            [(0u32, "+plus"), (480, "ok")],
            [(0, "sing [hint] it"), (480, "ok")],
        ] {
            let midi = worded_melody(&words);
            let synthesizer_v = convert_midi_with_target(&midi, "english", None, ExportTarget::Svp);
            assert!(synthesizer_v.ok);
            assert!(
                reinterpretations(&synthesizer_v).is_empty(),
                "Synthesizer V analysis must be unchanged from 0.4.9"
            );
            assert!(
                reinterpretations(&convert_midi_with(&midi, "english", None)).is_empty(),
                "naming no target must be unchanged too"
            );
        }
    }

    /// The `"+"` Verse writes for a continuation is Verse's own marker, not a word
    /// the source carries, so it must never be diagnosed. Only `LyricState::Text`
    /// is inspected, which is what makes that distinction.
    #[test]
    fn a_continuation_marker_verse_rendered_itself_is_never_diagnosed() {
        let mut lyrics = Track::new("lyrics", 0);
        lyrics.events.push(midi::Event::new(
            0,
            0,
            Kind::Lyrics(Lyric::text("lyric-0", "sing".into())),
        ));
        let mut held = Lyric::text("lyric-1", "held".into());
        held.state = midi::LyricState::Continuation;
        lyrics
            .events
            .push(midi::Event::new(480, 1, Kind::Lyrics(held)));
        // The held note must begin exactly where its predecessor ends: OpenUtau
        // wires `Extends` only on notes that touch, so a gap here would make the
        // projection unrepresentable rather than exercise the diagnostic.
        let melody = pitched_track("melody", &[(0, 480, 60, 0), (480, 240, 62, 0)]);
        let outcome = convert_midi_with_target(
            &kar_with(vec![lyrics, melody]),
            "english",
            None,
            ExportTarget::Ustx,
        );
        assert!(outcome.ok, "{:?}", outcome.msg);
        let yaml = ustx_of(&outcome);
        assert!(
            yaml.contains("lyric: \"+~\"\n"),
            "the held-syllable marker is still written: {yaml}"
        );
        assert!(
            reinterpretations(&outcome).is_empty(),
            "Verse's own marker is not a source word"
        );
    }
}

#[cfg(test)]
mod source_word_bridge_tests {
    use super::*;

    fn projected_note(
        id: &str,
        text: &str,
        syllabic: midi::Syllabic,
        onset: u32,
        duration: u32,
        occurrence: u32,
        playback_segment: u32,
    ) -> ProjectedNote {
        let mut lyric = Lyric::text(id, text.into());
        lyric.lane = "1".into();
        lyric.verse = 1;
        lyric.verse_from_score = true;
        lyric.syllabic = Some(syllabic);
        let source = midi::NoteSource {
            id: id.into(),
            part_id: Some("part".into()),
            staff_id: Some("staff".into()),
            voice: Some("voice".into()),
            chord_id: Some(id.into()),
            instrument_role: midi::NoteInstrumentRole::Pitched,
            occurrence,
            continuity: Some(std::sync::Arc::new(midi::SourceContinuity {
                evidence: midi::SourceEvidenceRef {
                    source_format: midi::SourceFormat::MuseScore,
                    source_version: Some(std::sync::Arc::from("3.02")),
                    program_version: Some(std::sync::Arc::from("3.6.2")),
                    source_id: id.into(),
                    raw_xml: std::sync::Arc::from("<Note/>"),
                },
                chord_id: id.into(),
                playback_segment,
                extensions: Vec::new(),
                incoming_tie: None,
                issues: Vec::new(),
            })),
            ..Default::default()
        };
        ProjectedNote {
            performance: None,
            pronunciation_language: None,
            onset_ticks: onset,
            duration_ticks: duration,
            pitch: 60,
            lyric: ProjectedLyric::Source(Box::new(lyric.clone())),
            source_evidence: Some(NoteEvidence {
                note_id: id.into(),
                note_on_event_id: format!("event:{id}:on"),
                note_off_event_id: format!("event:{id}:off"),
                lyric_id: Some(lyric.id.clone()),
                lyric_event_id: None,
                origin: Some(NoteOrigin {
                    track_id: "track".into(),
                    note_on_order: onset,
                    note_off_order: onset + duration,
                    source,
                    lyric_conflict: false,
                    continuation: None,
                }),
            }),
        }
    }

    #[test]
    fn alternate_ending_requires_a_previous_complete_word_in_the_same_voice() {
        use midi::Syllabic::{Begin, End};
        let mut original = vec![
            projected_note("head", "d'hi", Begin, 0, 480, 0, 0),
            projected_note("first", "er", End, 480, 480, 0, 0),
            projected_note("head", "d'hi", Begin, 960, 480, 1, 1),
            projected_note("second", "er", End, 1440, 480, 0, 2),
        ];
        for (note, measure) in original.iter_mut().zip([10, 11, 10, 12]) {
            note.source_evidence
                .as_mut()
                .unwrap()
                .origin
                .as_mut()
                .unwrap()
                .source
                .measure = Some(measure);
        }
        for case in [
            "matching",
            "no witness",
            "gap",
            "backward",
            "conflict",
            "different voice",
            "different row",
            "manual",
        ] {
            let mut notes = original.clone();
            let origin = notes[3]
                .source_evidence
                .as_mut()
                .unwrap()
                .origin
                .as_mut()
                .unwrap();
            match case {
                "no witness" => notes[0].lyric = ProjectedLyric::Absent,
                "gap" => notes[3].onset_ticks += 1,
                "backward" => origin.source.measure = Some(1),
                "conflict" => origin.lyric_conflict = true,
                "different voice" => origin.source.voice = Some("other".into()),
                "different row" | "manual" => {
                    let ProjectedLyric::Source(lyric) = &mut notes[3].lyric else {
                        unreachable!()
                    };
                    if case == "manual" {
                        lyric.raw.push_str("[fr/r]");
                    } else {
                        lyric.lane = "other".into();
                    }
                }
                _ => {}
            }
            let before = notes.clone();
            let mut diagnostics = Vec::new();
            pronounce_repeated_endings(
                &mut notes,
                &[String::new(), String::new(), "a".into(), "b".into()],
                PronunciationProfile::FrenchMillefeuille,
                &mut diagnostics,
            );
            if case == "matching" {
                assert!(
                    matches!(&notes[2].lyric,ProjectedLyric::Pronounced{phonemes,..} if phonemes=="fr/d fr/y fr/ae fr/r")
                );
                assert!(matches!(
                    &notes[3].lyric,
                    ProjectedLyric::PronouncedSplit { .. }
                ));
                assert_eq!(notes[3].source_evidence, before[3].source_evidence);
            } else {
                assert_eq!(notes, before, "{case}");
            }
        }
    }
}
