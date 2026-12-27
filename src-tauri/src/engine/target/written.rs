//! Exact written French contractions. Never derive a contraction from a full word.
//! Evidence and review scope are recorded in docs/written-contractions.md.
use unicode_normalization::UnicodeNormalization;

use super::{french, lexical};
use crate::engine::midi::Syllabic;
use crate::engine::projection::{ProjectedNote, PronunciationLanguage};

struct Entry {
    fragments: &'static [&'static str],
    hints: &'static [&'static str],
}

// Each slot is one written attack. Empty hints mean recognition without allocation.
const ENTRIES: &[Entry] = &[
    Entry {
        fragments: &["p'tit"],
        hints: &["fr/p fr/t fr/ih"],
    },
    Entry {
        fragments: &["p'tits"],
        hints: &["fr/p fr/t fr/ih"],
    },
    Entry {
        fragments: &["p'tite"],
        hints: &["fr/p fr/t fr/ih fr/t"],
    },
    Entry {
        fragments: &["p'tites"],
        hints: &["fr/p fr/t fr/ih fr/t"],
    },
    Entry {
        fragments: &["maint'", "nant"],
        hints: &["fr/m fr/in fr/t", "fr/n fr/en"],
    },
    Entry {
        fragments: &["maint'nant"],
        hints: &[],
    },
];

pub(crate) struct Match {
    pub members: Vec<usize>,
    pub hints: Vec<&'static str>,
}

// Keep a trailing apostrophe for an explicitly written fragment. A leading
// quotation mark is never interpreted as an internal apostrophe.
fn raw_spelling(note: &ProjectedNote) -> Option<String> {
    let source = lexical::source(&note.lyric)?;
    let crate::engine::midi::LyricState::Text(raw) = &source.state else {
        return None;
    };
    if raw.contains(['[', ']']) || raw.trim_start().starts_with(['+', '?']) {
        return None;
    }
    let raw = if source.verse_from_score {
        raw.split_once('.')
            .filter(|(number, rest)| *number == source.verse.to_string() && !rest.is_empty())
            .map_or(raw.as_str(), |(_, rest)| rest)
    } else {
        raw.as_str()
    };
    Some(raw.to_lowercase().replace('’', "'").nfc().collect())
}

fn spelling(note: &ProjectedNote) -> Option<String> {
    let raw = raw_spelling(note)?;
    // A leading quotation mark never becomes an internal apostrophe.
    Some(
        raw.trim()
            .trim_end_matches([',', '.', ';', ':', '!', '?', '…'])
            .to_owned(),
    )
}

pub(crate) fn matches(notes: &[ProjectedNote]) -> Vec<Match> {
    let mut result = Vec::new();
    let standalone = super::multilingual_written::standalone_slots(notes);
    for head in 0..notes.len() {
        if !standalone[head] {
            continue;
        }
        let Some(first) = spelling(&notes[head]) else {
            continue;
        };
        if let Some(hint) = super::written_data::lookup("fr", &first) {
            let source = lexical::source(&notes[head].lyric).unwrap();
            let conflict = notes[head]
                .source_evidence
                .as_ref()
                .and_then(|e| e.origin.as_ref())
                .is_some_and(|o| o.lyric_conflict);
            if !conflict && matches!(source.syllabic, None | Some(Syllabic::Single)) {
                result.push(Match {
                    members: vec![head],
                    hints: vec![hint],
                });
                continue;
            }
        }
        for entry in ENTRIES.iter().filter(|e| e.fragments[0] == first) {
            let mut members = vec![head];
            let mut valid = true;
            for expected in entry.fragments.iter().skip(1) {
                let previous = *members.last().unwrap();
                // Require an exact prefix without trailing punctuation or space.
                if raw_spelling(&notes[previous]).as_deref()
                    != Some(entry.fragments[members.len() - 1])
                {
                    valid = false;
                    break;
                }
                let Some(next) = french::next_attack(notes, previous) else {
                    valid = false;
                    break;
                };
                if spelling(&notes[next]).as_deref() != Some(*expected)
                    || !french::liaison_contact(notes, previous, next)
                    || lexical::source(&notes[previous].lyric)
                        .is_some_and(|s| s.line_break.is_some())
                {
                    valid = false;
                    break;
                }
                members.push(next);
            }
            if !valid {
                continue;
            }
            let metadata: Vec<_> = members
                .iter()
                .map(|&i| lexical::source(&notes[i].lyric).and_then(|s| s.syllabic.clone()))
                .collect();
            if !(metadata.iter().all(Option::is_none)
                || metadata.as_slice() == [None] && members.len() == 1
                || metadata.as_slice() == [Some(Syllabic::Single)]
                || metadata.as_slice() == [Some(Syllabic::Begin), Some(Syllabic::End)])
            {
                continue;
            }
            if members.iter().any(|&i| {
                notes[i]
                    .source_evidence
                    .as_ref()
                    .and_then(|e| e.origin.as_ref())
                    .is_some_and(|o| o.lyric_conflict)
            }) {
                continue;
            }
            result.push(Match {
                members,
                hints: entry.hints.to_vec(),
            });
            break;
        }
    }
    result
}

/// Network exclusion is independent of permission to pronounce. Even an
/// interrupted explicit prefix must stay local. Other languages remain eligible.
pub(crate) fn protected(notes: &[ProjectedNote]) -> Vec<bool> {
    let mut mask = vec![false; notes.len()];
    for group in matches(notes) {
        for i in group.members {
            mask[i] = true;
        }
    }
    for (i, note) in notes.iter().enumerate() {
        if spelling(note).is_some_and(|word| {
            ENTRIES.iter().any(|entry| entry.fragments[0] == word)
                || super::written_data::lookup("fr", &word).is_some()
                || super::written_data::lookup("en", &word).is_some()
        }) {
            mask[i] = true;
        }
    }
    mask
}

pub(crate) fn display(note: &ProjectedNote) -> Option<String> {
    let source = lexical::source(&note.lyric)?;
    let crate::engine::midi::LyricState::Text(raw) = &source.state else {
        return None;
    };
    let display = if source.verse_from_score {
        raw.split_once('.')
            .filter(|(number, rest)| *number == source.verse.to_string() && !rest.is_empty())
            .map_or(raw.as_str(), |(_, rest)| rest)
    } else {
        raw.as_str()
    };
    Some(display.to_owned())
}

pub(crate) fn full_word_is_protected(word: &str) -> bool {
    matches!(
        word,
        "petit" | "petits" | "petite" | "petites" | "maintenant"
    ) || super::written_data::full_french(word).is_some()
}

pub(crate) fn full_reading_allowed(word: &str, hint: &str) -> bool {
    if !full_word_is_protected(word) {
        return true;
    }
    let expected = match word {
        "petit" | "petits" => "fr/p fr/ee fr/t fr/ih",
        "petite" | "petites" => "fr/p fr/ee fr/t fr/ih fr/t",
        "maintenant" => "fr/m fr/in fr/t fr/ee fr/n fr/en",
        _ => return super::written_data::full_french(word).is_none_or(|full| full == hint),
    };
    hint == expected
}

pub(crate) fn french_owner(note: &ProjectedNote) -> bool {
    note.pronunciation_language == Some(PronunciationLanguage::French)
}

/// Whether a contextual fragment belongs to the reviewed table.
pub(crate) fn is_fragment(note: &ProjectedNote) -> bool {
    spelling(note).is_some_and(|word| {
        ENTRIES
            .iter()
            .any(|entry| entry.fragments.contains(&word.as_str()))
            || super::written_data::lookup("fr", &word).is_some()
    })
}
