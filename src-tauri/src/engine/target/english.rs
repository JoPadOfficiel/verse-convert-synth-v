//! Explicit DIFFS EN / CMU ARPAbet policy. No runtime G2P or language guessing.
use std::collections::HashMap;
use std::sync::OnceLock;

use super::lexical;
use crate::engine::convert::{Diagnostic, DiagnosticSeverity};
use crate::engine::midi::Syllabic;
use crate::engine::projection::{ProjectedLyric, ProjectedNote};
use crate::engine::syllable::preserve_bracketed_melismas;

pub const PHONEMIZER: &str = "OpenUtau.Core.DiffSinger.DiffSingerEnglishPhonemizer";
pub const APPLIED: &str = "ENGLISH_PRONUNCIATION_APPLIED";
pub const UNSUPPORTED: &str = "ENGLISH_PRONUNCIATION_UNSUPPORTED";
pub const AMBIGUOUS: &str = "ENGLISH_PRONUNCIATION_AMBIGUOUS";
pub const VOWEL_MISMATCH: &str = "ENGLISH_PRONUNCIATION_VOWEL_MISMATCH";

const DATA: &str = include_str!("english-lexicon.tsv");
static DICTIONARY: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();

fn lookup(key: &str) -> Option<&'static str> {
    DICTIONARY
        .get_or_init(|| lexical::index(DATA))
        .get(key)
        .copied()
}

/// Read-only lexical evidence for the automatic FR/EN/ES/PT router. This deliberately
/// ignores semantic ambiguity: ambiguity is resolved by surrounding text and the
/// existing pronunciation pass still refuses unsafe dictionary variants.
pub(crate) fn contains_lexeme(key: &str) -> bool {
    let key = lexical::normalize(key);
    !key.is_empty() && lookup(&key).is_some()
}

fn ambiguous(key: &str) -> bool {
    // Identical vowel counts do not resolve grammar or meaning. Literal CMU
    // numbered keys are explicit requests and deliberately do not match here.
    matches!(
        key,
        "read"
            | "wound"
            | "lead"
            | "live"
            | "bow"
            | "tear"
            | "wind"
            | "bass"
            | "close"
            | "desert"
            | "present"
            | "object"
            | "record"
            | "content"
            | "minute"
    )
}

fn valid_hint(hint: &str) -> bool {
    // Validate the complete reading: OpenUtau silently filtering an unknown
    // symbol would not constitute a valid pronunciation of the source word.
    lexical::vowel_count(hint) > 0
        && hint.split_whitespace().all(|phone| {
            matches!(
                phone,
                "en/aa"
                    | "en/ae"
                    | "en/ah"
                    | "en/ao"
                    | "en/aw"
                    | "en/ay"
                    | "en/eh"
                    | "en/er"
                    | "en/ey"
                    | "en/ih"
                    | "en/iy"
                    | "en/ow"
                    | "en/oy"
                    | "en/uh"
                    | "en/uw"
                    | "en/b"
                    | "en/ch"
                    | "en/d"
                    | "en/dh"
                    | "en/f"
                    | "en/g"
                    | "en/hh"
                    | "en/jh"
                    | "en/k"
                    | "en/l"
                    | "en/m"
                    | "en/n"
                    | "en/ng"
                    | "en/p"
                    | "en/r"
                    | "en/s"
                    | "en/sh"
                    | "en/t"
                    | "en/th"
                    | "en/v"
                    | "en/w"
                    | "en/y"
                    | "en/z"
                    | "en/zh"
            )
        })
}

fn independent_attack_readings(hint: &str, members: &[usize]) -> Option<Vec<String>> {
    let phones: Vec<_> = hint.split_whitespace().collect();
    let nuclei: Vec<_> = phones
        .iter()
        .enumerate()
        .filter_map(|(index, phone)| (lexical::vowel_count(phone) == 1).then_some(index))
        .collect();
    if members.len() < 2 || nuclei.len() != members.len() {
        return None;
    }

    // Put the consonant run before each nucleus on that attack. Leading
    // consonants stay with the first nucleus; final consonants stay with the
    // last. This keeps every CMU phone and gives each source attack one vowel.
    let mut attacks = Vec::with_capacity(members.len());
    for (syllable, &nucleus) in nuclei.iter().enumerate() {
        let start = if syllable == 0 {
            0
        } else {
            nuclei[syllable - 1] + 1
        };
        attacks.push(phones[start..=nucleus].to_vec());
    }
    attacks
        .last_mut()?
        .extend_from_slice(&phones[nuclei.last()? + 1..]);

    let readings: Vec<_> = attacks.into_iter().map(|phones| phones.join(" ")).collect();
    readings
        .iter()
        .all(|reading| valid_hint(reading) && lexical::vowel_count(reading) == 1)
        .then_some(readings)
}

fn contextual_automatic_hint(
    key: &str,
    notes: &[ProjectedNote],
    source_keys: &[Option<String>],
    fragments: &[bool],
    index: usize,
) -> Option<&'static str> {
    if key != "wind" || index == 0 {
        return None;
    }
    let previous = index - 1;
    if fragments[previous]
        || fragments[index]
        || notes[previous].pronunciation_language != notes[index].pronunciation_language
        || source_keys[previous].as_deref() != Some("the")
        || !lexical::adjacent_complete_words(&notes[previous].lyric, &notes[index].lyric)
    {
        return None;
    }
    let hint = lookup("wind(2)")?;
    valid_hint(hint).then_some(hint)
}

fn diagnostic(code: &str, message: String, source_id: &str) -> Diagnostic {
    Diagnostic {
        code: code.into(),
        severity: if code == APPLIED {
            DiagnosticSeverity::Info
        } else {
            DiagnosticSeverity::Warning
        },
        message,
        source_id: Some(source_id.into()),
    }
}

pub(crate) fn reading(key: &str) -> Result<&'static str, (&'static str, String)> {
    if ambiguous(key) {
        return Err((AMBIGUOUS, format!("English ARPAbet: {key:?} needs a grammatical or semantic reading; select an explicit dictionary variant or manual hint. Source text and attacks were retained.")));
    }
    let hint = lookup(key).ok_or_else(|| (UNSUPPORTED, format!("English ARPAbet has no pinned dictionary reading for {key:?}; source text and attacks were retained.")))?;
    if !valid_hint(hint) {
        return Err((UNSUPPORTED, format!("English ARPAbet: {key:?} has no complete CMU39 reading with a sung vowel; source text and attacks were retained.")));
    }
    Ok(hint)
}

/// Called separately for each source voice and repeat occurrence. A complete
/// coherent word may use native `+` allocation only when the specified reading
/// has exactly as many vowels as the source states attacks. Holds consume none.
fn apply_inner(
    notes: &mut [ProjectedNote],
    note_ids: &[String],
    automatic_recovery: bool,
) -> Vec<Diagnostic> {
    assert_eq!(notes.len(), note_ids.len());
    preserve_bracketed_melismas(notes);
    let fragments = lexical::fragments(notes);
    let source_keys: Vec<_> = notes
        .iter()
        .map(|note| lexical::candidate(&note.lyric))
        .collect();
    let mut handled = vec![false; notes.len()];
    let mut changed = vec![false; notes.len()];
    let mut diagnostics = Vec::new();

    if automatic_recovery {
        for members in lexical::automatic_gapped_words(notes) {
            let key = lexical::preferred_joined_key(notes, &members, contains_lexeme);
            let result = reading(&key).and_then(|hint| {
                let vowels = lexical::vowel_count(hint);
                if vowels != members.len() {
                    return Err((VOWEL_MISMATCH, format!("English ARPAbet: {key:?} has {vowels} dictionary vowel(s) for {} source syllable attacks; no independent attack readings were assigned, and source text and attacks were retained.", members.len())));
                }
                independent_attack_readings(hint, &members).ok_or_else(|| {
                    (UNSUPPORTED, format!("English ARPAbet: {key:?} has a complete dictionary reading, but it cannot be assigned safely across {} separate source attacks; source text and attacks were retained.", members.len()))
                })
            });
            match result {
                Ok(readings) => {
                    for (&index, phones) in members.iter().zip(readings) {
                        let text = lexical::normalize(
                            lexical::raw_text(&notes[index].lyric).unwrap_or_default(),
                        );
                        lexical::pronounce(&mut notes[index], &text, &phones);
                        changed[index] = true;
                    }
                }
                Err((code, message)) => {
                    for &index in &members {
                        diagnostics.push(diagnostic(code, message.clone(), &note_ids[index]));
                    }
                }
            }
            for index in members {
                handled[index] = true;
            }
        }
    }

    let words = if automatic_recovery {
        lexical::automatic_words(notes)
    } else {
        lexical::words(notes)
    };
    for members in words {
        let key = if automatic_recovery {
            lexical::preferred_joined_key(notes, &members, contains_lexeme)
        } else {
            lexical::joined_key(notes, &members)
        };
        let result = reading(&key).or_else(|error| {
            if automatic_recovery && members.len() == 1 {
                contextual_automatic_hint(
                    &key,
                    notes,
                    &source_keys,
                    &fragments,
                    members[0],
                )
                .ok_or(error)
            } else {
                Err(error)
            }
        }).and_then(|hint| {
            let vowels = lexical::vowel_count(hint);
            if vowels == members.len() {
                Ok(hint)
            } else {
                Err((VOWEL_MISMATCH, format!("English ARPAbet: {key:?} has {vowels} dictionary vowel(s) for {} source syllable attacks; no alternative variant was inferred, and source text and attacks were retained.", members.len())))
            }
        });
        match result {
            Ok(hint) => {
                lexical::pronounce_word(notes, &members, &key, hint);
                for &index in &members {
                    changed[index] = true;
                }
            }
            Err((code, message)) => {
                for &index in &members {
                    diagnostics.push(diagnostic(code, message.clone(), &note_ids[index]));
                }
            }
        }
        for index in members {
            handled[index] = true;
        }
    }

    for index in 0..notes.len() {
        if handled[index] {
            continue;
        }
        let Some(key) = lexical::candidate(&notes[index].lyric) else {
            continue;
        };
        if fragments[index]
            || lexical::source(&notes[index].lyric)
                .is_some_and(|source| !matches!(source.syllabic, None | Some(Syllabic::Single)))
        {
            diagnostics.push(diagnostic(UNSUPPORTED, format!("English ARPAbet: source fragment {:?} belongs to an unrecognized or incomplete connected word; no independent whole-word reading was applied.", lexical::raw_text(&notes[index].lyric).unwrap_or_default()), &note_ids[index]));
            continue;
        }
        let result = reading(&key).or_else(|error| {
            if automatic_recovery {
                contextual_automatic_hint(&key, notes, &source_keys, &fragments, index).ok_or(error)
            } else {
                Err(error)
            }
        });
        match result {
            Ok(hint) => {
                lexical::pronounce(&mut notes[index], &key, hint);
                changed[index] = true;
            }
            Err((code, message)) => diagnostics.push(diagnostic(code, message, &note_ids[index])),
        }
    }

    for (index, was_changed) in changed.into_iter().enumerate() {
        if !was_changed {
            continue;
        }
        let rendered = match &notes[index].lyric {
            ProjectedLyric::Pronounced { text, phonemes, .. } => format!("{text}[{phonemes}]"),
            ProjectedLyric::PronouncedSplit { .. } => "+".into(),
            _ => continue,
        };
        diagnostics.push(diagnostic(APPLIED, format!("English ARPAbet: source lyric {:?} is rendered as {rendered}; original lyric evidence and musical identity are preserved.", lexical::source(&notes[index].lyric).map(|source| source.raw.as_str()).unwrap_or_default()), &note_ids[index]));
    }
    diagnostics
}

pub fn apply(notes: &mut [ProjectedNote], note_ids: &[String]) -> Vec<Diagnostic> {
    apply_inner(notes, note_ids, false)
}

pub(crate) fn apply_automatic(notes: &mut [ProjectedNote], note_ids: &[String]) -> Vec<Diagnostic> {
    apply_inner(notes, note_ids, true)
}

#[cfg(test)]
mod tests {
    use super::{apply_automatic, valid_hint};
    use crate::engine::midi::{LineBreak, Lyric, LyricState, Syllabic};
    use crate::engine::projection::{ProjectedLyric, ProjectedNote, PronunciationLanguage};

    fn source_note(onset: u32, text: &str, syllabic: Syllabic) -> ProjectedNote {
        let mut lyric = Lyric::text(onset.to_string(), text.into());
        lyric.syllabic = Some(syllabic);
        ProjectedNote {
            performance: None,
            pronunciation_language: None,
            source_evidence: None,
            onset_ticks: onset,
            duration_ticks: 480,
            pitch: 60,
            lyric: ProjectedLyric::Source(Box::new(lyric)),
        }
    }

    #[test]
    fn english_reading_validation_rejects_the_entire_invalid_or_vowelless_hint() {
        assert!(valid_hint("en/d en/eh en/t"));
        for hint in [
            "",
            "en/d en/t",
            "en/d en/eh en/not-a-phone",
            "en/d en/eh fr/t",
            "en/d en/eh1 en/t",
        ] {
            assert!(!valid_hint(hint), "unsafe complete reading: {hint}");
        }
    }

    #[test]
    fn overlap_recovery_changes_only_the_dictionary_lookup_key() {
        let mut notes = [
            source_note(0, "Beat", Syllabic::Begin),
            source_note(480, "tles", Syllabic::End),
        ];
        let diagnostics = apply_automatic(&mut notes, &["0".into(), "1".into()]);
        assert!(
            diagnostics
                .iter()
                .all(|diagnostic| diagnostic.code == super::APPLIED),
            "unexpected recovery diagnostics: {diagnostics:?}"
        );
        let ProjectedLyric::Pronounced { text, .. } = &notes[0].lyric else {
            panic!("recovered word head should be pronounced");
        };
        assert_eq!(
            text, "beatles",
            "recovered spelling renders the complete word"
        );
        let ProjectedLyric::Pronounced { source, .. } = &notes[0].lyric else {
            unreachable!();
        };
        assert_eq!(source.raw, "Beat", "raw source evidence stays unchanged");
        assert!(matches!(
            &notes[1].lyric,
            ProjectedLyric::PronouncedSplit { source } if source.raw == "tles"
        ));
    }

    fn encoded_note(onset: u32, text: &str, raw: &str, line: Option<LineBreak>) -> ProjectedNote {
        let mut note = source_note(onset, text, Syllabic::Single);
        note.duration_ticks = 240;
        let ProjectedLyric::Source(source) = &mut note.lyric else {
            unreachable!()
        };
        source.syllabic = None;
        source.raw = raw.into();
        source.raw_bytes = raw.as_bytes().to_vec();
        source.line_break = line;
        note
    }

    fn rendered(note: &ProjectedNote) -> (&str, &str) {
        let ProjectedLyric::Pronounced { text, phonemes, .. } = &note.lyric else {
            panic!(
                "expected an independent pronunciation, got {:?}",
                note.lyric
            );
        };
        (text, phonemes)
    }

    #[test]
    fn automatic_complete_syllables_across_rests_get_independent_attack_readings() {
        let mut notes = [
            source_note(0, "No", Syllabic::Begin),
            source_note(600, "thing", Syllabic::End),
        ];
        for note in &mut notes {
            note.duration_ticks = 240;
        }
        let before = notes.clone();
        let diagnostics = apply_automatic(&mut notes, &["no".into(), "thing".into()]);

        assert_eq!(rendered(&notes[0]), ("no", "en/n en/ah"));
        assert_eq!(rendered(&notes[1]), ("thing", "en/th en/ih en/ng"));
        assert!(notes
            .iter()
            .all(|note| !matches!(note.lyric, ProjectedLyric::PronouncedSplit { .. })));
        assert_eq!(
            notes
                .iter()
                .map(|note| (note.onset_ticks, note.duration_ticks, note.pitch))
                .collect::<Vec<_>>(),
            before
                .iter()
                .map(|note| (note.onset_ticks, note.duration_ticks, note.pitch))
                .collect::<Vec<_>>()
        );
        for (note, original) in notes.iter().zip(&before) {
            assert_eq!(
                super::lexical::source(&note.lyric),
                super::lexical::source(&original.lyric),
                "the source lyric object remains unchanged"
            );
        }
        assert_eq!(diagnostics.len(), 2);
        assert!(diagnostics.iter().all(|item| item.code == super::APPLIED));
    }

    #[test]
    fn automatic_karaoke_words_can_use_dictionary_phones_per_gapped_syllable() {
        let mut notes = [
            encoded_note(0, "cab", " cab", Some(LineBreak::Line)),
            encoded_note(400, "a", "a", None),
            encoded_note(800, "ret", "ret", None),
        ];
        let original_raw: Vec<_> = notes
            .iter()
            .map(|note| super::lexical::source(&note.lyric).unwrap().raw.clone())
            .collect();
        let diagnostics = apply_automatic(&mut notes, &["cab".into(), "a".into(), "ret".into()]);

        assert_eq!(rendered(&notes[0]), ("cab", "en/k en/ae"));
        assert_eq!(rendered(&notes[1]), ("a", "en/b en/er"));
        assert_eq!(rendered(&notes[2]), ("ret", "en/ey"));
        assert!(notes
            .iter()
            .all(|note| !matches!(note.lyric, ProjectedLyric::PronouncedSplit { .. })));
        assert_eq!(
            notes
                .iter()
                .map(|note| super::lexical::source(&note.lyric).unwrap().raw.clone())
                .collect::<Vec<_>>(),
            original_raw
        );
        assert_eq!(diagnostics.len(), 3);
        assert!(diagnostics.iter().all(|item| item.code == super::APPLIED));
    }

    #[test]
    fn automatic_karaoke_no_thing_and_easy_keep_separate_rest_gapped_readings() {
        for (parts, expected) in [
            (
                ["No", "thing"],
                [("no", "en/n en/ah"), ("thing", "en/th en/ih en/ng")],
            ),
            (["ea", "sy."], [("ea", "en/iy"), ("sy", "en/z en/iy")]),
        ] {
            let mut notes: Vec<_> = parts
                .iter()
                .enumerate()
                .map(|(index, part)| {
                    let raw = if index == 0 {
                        format!(" {part}")
                    } else {
                        (*part).into()
                    };
                    encoded_note(
                        index as u32 * 600,
                        part,
                        &raw,
                        (index == 0).then_some(LineBreak::Line),
                    )
                })
                .collect();
            let ids = ["first".into(), "second".into()];
            let diagnostics = apply_automatic(&mut notes, &ids);

            assert_eq!(rendered(&notes[0]), expected[0]);
            assert_eq!(rendered(&notes[1]), expected[1]);
            assert!(notes
                .iter()
                .all(|note| !matches!(note.lyric, ProjectedLyric::PronouncedSplit { .. })));
            assert_eq!(diagnostics.len(), 2);
            assert!(diagnostics.iter().all(|item| item.code == super::APPLIED));
        }
    }

    #[test]
    fn automatic_gapped_word_with_the_wrong_attack_count_stays_source_owned() {
        let mut notes = [
            source_note(0, "He", Syllabic::Begin),
            source_note(600, "lp", Syllabic::End),
        ];
        for note in &mut notes {
            note.duration_ticks = 240;
        }
        let diagnostics = apply_automatic(&mut notes, &["he".into(), "lp".into()]);
        assert!(notes
            .iter()
            .all(|note| matches!(note.lyric, ProjectedLyric::Source(_))));
        assert_eq!(diagnostics.len(), 2);
        assert!(diagnostics
            .iter()
            .all(|item| item.code == super::VOWEL_MISMATCH));
    }

    fn wind_pair(previous: &str, current: &str) -> [ProjectedNote; 2] {
        [
            encoded_note(0, previous, previous, Some(LineBreak::Line)),
            encoded_note(600, current, &format!(" {current}"), None),
        ]
    }

    #[test]
    fn automatic_resolves_wind_after_an_article_but_keeps_real_ambiguity() {
        let mut notes = wind_pair("the", "wind");
        assert!(super::lexical::adjacent_complete_words(
            &notes[0].lyric,
            &notes[1].lyric
        ));
        assert_eq!(
            super::lexical::candidate(&notes[0].lyric).as_deref(),
            Some("the")
        );
        let diagnostics = apply_automatic(&mut notes, &["the".into(), "wind".into()]);
        assert!(
            matches!(
                &notes[1].lyric,
                ProjectedLyric::Pronounced { text, phonemes, .. }
                    if text == "wind" && phonemes == "en/w en/ih en/n en/d"
            ),
            "{:?} {:?}",
            diagnostics,
            notes[1].lyric
        );
        assert!(diagnostics.iter().any(|item| item.code == super::APPLIED));
        assert!(!diagnostics.iter().any(|item| item.code == super::AMBIGUOUS));

        let mut alone = [source_note(0, "wind", Syllabic::Single)];
        let diagnostics = apply_automatic(&mut alone, &["wind".into()]);
        assert!(matches!(alone[0].lyric, ProjectedLyric::Source(_)));
        assert_eq!(diagnostics[0].code, super::AMBIGUOUS);

        let mut close = [source_note(0, "close", Syllabic::Single)];
        let diagnostics = apply_automatic(&mut close, &["close".into()]);
        assert!(matches!(close[0].lyric, ProjectedLyric::Source(_)));
        assert_eq!(diagnostics[0].code, super::AMBIGUOUS);
    }

    #[test]
    fn automatic_wind_context_respects_manual_phrase_row_and_language_boundaries() {
        let mut punctuated = wind_pair("the.", "wind");
        let diagnostics = apply_automatic(&mut punctuated, &["the".into(), "wind".into()]);
        assert!(
            diagnostics.iter().any(|item| item.code == super::AMBIGUOUS),
            "{diagnostics:?}"
        );

        let mut other_row = wind_pair("the", "wind");
        let ProjectedLyric::Source(current) = &mut other_row[1].lyric else {
            unreachable!()
        };
        current.lane = "2".into();
        let diagnostics = apply_automatic(&mut other_row, &["the".into(), "wind".into()]);
        assert!(diagnostics.iter().any(|item| item.code == super::AMBIGUOUS));

        let mut other_language = wind_pair("the", "wind");
        other_language[0].pronunciation_language = Some(PronunciationLanguage::French);
        other_language[1].pronunciation_language = Some(PronunciationLanguage::English);
        let diagnostics = apply_automatic(&mut other_language, &["the".into(), "wind".into()]);
        assert!(diagnostics.iter().any(|item| item.code == super::AMBIGUOUS));

        let mut manual_context = wind_pair("the", "wind");
        let ProjectedLyric::Source(previous) = &mut manual_context[0].lyric else {
            unreachable!()
        };
        previous.state = LyricState::Text("the[en/dh en/iy]".into());
        let diagnostics = apply_automatic(&mut manual_context, &["the".into(), "wind".into()]);
        assert!(diagnostics.iter().any(|item| item.code == super::AMBIGUOUS));

        let mut manual_wind = [source_note(
            0,
            "wind[en/w en/ay en/n en/d]",
            Syllabic::Single,
        )];
        let original = manual_wind[0].lyric.clone();
        let diagnostics = apply_automatic(&mut manual_wind, &["wind".into()]);
        assert_eq!(manual_wind[0].lyric, original);
        assert!(diagnostics.is_empty());
    }
}
