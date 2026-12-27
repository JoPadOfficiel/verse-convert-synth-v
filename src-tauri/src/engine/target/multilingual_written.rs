//! Qualified written contractions for the selected native DiffSinger language.
//! Local edition indexes do not participate in language detection or Lectura requests.
use super::{lexical, written};
use crate::engine::convert::{Diagnostic, DiagnosticSeverity};
use crate::engine::midi::Syllabic;
use crate::engine::projection::{ProjectedLyric, ProjectedNote, PronunciationLanguage};
use std::{collections::HashMap, sync::OnceLock};
use unicode_normalization::UnicodeNormalization;

type Index = HashMap<&'static str, &'static str>;
static ES: OnceLock<Index> = OnceLock::new();
static PT: OnceLock<Index> = OnceLock::new();
static DE: OnceLock<Index> = OnceLock::new();
static ES_NO: OnceLock<Index> = OnceLock::new();
static PT_NO: OnceLock<Index> = OnceLock::new();
static DE_NO: OnceLock<Index> = OnceLock::new();
static DE_CONTEXT: OnceLock<Index> = OnceLock::new();

fn indexes(language: PronunciationLanguage) -> Option<(&'static Index, &'static Index)> {
    let (yes, no, data, refused) = match language {
        PronunciationLanguage::Spanish => (
            &ES,
            &ES_NO,
            concat!(
                include_str!("written-es.tsv"),
                "\n",
                include_str!("local-written-es.tsv")
            ),
            concat!(
                include_str!("refused-es.tsv"),
                "\n",
                include_str!("local-refused-es.tsv")
            ),
        ),
        PronunciationLanguage::Portuguese => (
            &PT,
            &PT_NO,
            concat!(
                include_str!("written-pt.tsv"),
                "\n",
                include_str!("local-written-pt.tsv")
            ),
            concat!(
                include_str!("refused-pt.tsv"),
                "\n",
                include_str!("local-refused-pt.tsv")
            ),
        ),
        PronunciationLanguage::German => (
            &DE,
            &DE_NO,
            concat!(
                include_str!("written-de.tsv"),
                "\n",
                include_str!("local-written-de.tsv")
            ),
            concat!(
                include_str!("refused-de.tsv"),
                "\n",
                include_str!("local-refused-de.tsv")
            ),
        ),
        _ => return None,
    };
    Some((
        yes.get_or_init(|| lexical::index(data)),
        no.get_or_init(|| lexical::index(refused)),
    ))
}

/// Returns a diagnostic only when an exact source spelling is in the audit.
/// A rejected entry retains its original text for the native phonemizer.
pub(crate) fn apply_one(
    note: &mut ProjectedNote,
    language: PronunciationLanguage,
    id: &str,
    standalone: bool,
) -> Option<Diagnostic> {
    let (yes, no) = indexes(language)?;
    let ProjectedLyric::Source(source) = &note.lyric else {
        return None;
    };
    if !matches!(source.syllabic, None | Some(Syllabic::Single))
        || note
            .source_evidence
            .as_ref()
            .and_then(|e| e.origin.as_ref())
            .is_some_and(|o| o.lyric_conflict)
    {
        return None;
    }
    let display = written::display(note)?;
    let key: String = display
        .trim()
        .trim_end_matches([',', '.', ';', ':', '!', '?', '…'])
        .to_lowercase()
        .replace('’', "'")
        .nfc()
        .collect();
    if !standalone && (yes.contains_key(key.as_str()) || no.contains_key(key.as_str())) {
        return Some(Diagnostic {
            code: super::diffsinger::INCOMPLETE.into(),
            severity: DiagnosticSeverity::Warning,
            message: "Written contraction belongs to a preceding source syllable; no independent hint was applied.".into(),
            source_id: Some(id.into()),
        });
    }
    let (code, severity, message) = if let Some(hint) = yes.get(key.as_str()) {
        lexical::pronounce(note, &display, hint);
        (
            super::diffsinger::APPLIED,
            DiagnosticSeverity::Info,
            "Verified written contraction applied using the selected language inventory."
                .to_owned(),
        )
    } else if let Some(reason) = no.get(key.as_str()) {
        (super::diffsinger::UNMAPPABLE, DiagnosticSeverity::Warning,
         format!("Written contraction has no qualified native reading ({reason}); source text retained."))
    } else {
        return None;
    };
    Some(Diagnostic {
        code: code.into(),
        severity,
        message,
        source_id: Some(id.into()),
    })
}

/// A missing syllabic marker does not make the tail of a written word
/// independent. Check the original chronology before applying any hints.
pub(crate) fn standalone_slots(notes: &[ProjectedNote]) -> Vec<bool> {
    // Textual syllable markers and encoded word boundaries carry the same
    // ownership evidence as explicit XML syllabic markers.
    let fragments = lexical::fragments(notes);
    let mut previous = None;
    let mut slots = Vec::with_capacity(notes.len());
    for (index, note) in notes.iter().enumerate() {
        let source = lexical::source(&note.lyric);
        let hold = matches!(note.lyric, ProjectedLyric::Extension)
            || source.is_some_and(|s| s.state == crate::engine::midi::LyricState::Continuation);
        if hold {
            slots.push(false);
            continue;
        }
        let bound = !source
            .is_some_and(|s| matches!(s.syllabic, Some(Syllabic::Single | Syllabic::Begin)))
            && previous.is_some_and(|p: usize| {
                lexical::source(&notes[p].lyric)
                    .is_some_and(|s| matches!(s.syllabic, Some(Syllabic::Begin | Syllabic::Middle)))
                    && super::french::liaison_contact(notes, p, index)
            });
        // An explicitly marked Begin may be the head of a qualified layout.
        // Only unmarked fragments need the additional textual/encoded guard.
        let unmarked_fragment = source.is_some_and(|s| s.syllabic.is_none()) && fragments[index];
        slots.push(!bound && !unmarked_fragment);
        previous = source
            .filter(|s| matches!(s.state, crate::engine::midi::LyricState::Text(_)))
            .map(|_| index);
    }
    slots
}

pub(crate) fn german_context_evidence(key: &str) -> bool {
    // Keep the existing routing cues stable. New local edition entries are
    // pronunciation evidence only, after language ownership is established.
    DE_CONTEXT
        .get_or_init(|| lexical::index(include_str!("refused-de.tsv")))
        .get(key)
        .is_some_and(|reason| *reason == "bank_dependent_alias")
}

pub(crate) fn apply_german(notes: &mut [ProjectedNote], ids: &[String]) -> Vec<Diagnostic> {
    let allowed = standalone_slots(notes);
    notes
        .iter_mut()
        .zip(ids)
        .enumerate()
        .filter_map(|(i, (note, id))| {
            apply_one(note, PronunciationLanguage::German, id, allowed[i])
        })
        .collect()
}
