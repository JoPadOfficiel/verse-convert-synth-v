//! Explicit DIFFS EN / CMU ARPAbet policy. No runtime G2P or language guessing.
use std::collections::HashMap;
use std::sync::OnceLock;

use super::lexical;
use crate::engine::convert::{Diagnostic, DiagnosticSeverity};
use crate::engine::lectura::{
    EnglishEvidence, EnglishPartOfSpeech, EnglishTense, Failure, LiaisonPredictor,
    ENGLISH_LOOKUP_FAILED, ENGLISH_PHRASE_LIMIT, MAX_ENGLISH_CONTEXT_CHARACTERS,
    MAX_ENGLISH_CONTEXT_TOKENS,
};
use crate::engine::midi::Syllabic;
use crate::engine::projection::{ProjectedLyric, ProjectedNote, PronunciationLanguage};
use crate::engine::syllable::{preserve_bracketed_melismas, touches};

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
        .or_else(|| super::written_data::lookup("en", key))
}

/// Permit a pinned CMU vowel variant of a protected full spelling only when
/// its phone positions and consonants match the full reading. In particular,
/// a reduced syllable or an /ng/ to /n/ change is not a full variant here.
pub(crate) fn full_variant_allowed(word: &str, hint: &str, full: &str) -> bool {
    let dictionary = DICTIONARY.get_or_init(|| lexical::index(DATA));
    let full_phones: Vec<_> = full.split_whitespace().collect();
    let phones: Vec<_> = hint.split_whitespace().collect();
    if full_phones.len() != phones.len()
        || !full_phones
            .iter()
            .zip(&phones)
            .all(|(a, b)| a == b || (lexical::vowel_count(a) == 1 && lexical::vowel_count(b) == 1))
    {
        return false;
    }
    if dictionary.get(word).copied() == Some(hint) {
        return true;
    }
    let mut variant = 2;
    while let Some(reading) = dictionary.get(format!("{word}({variant})").as_str()) {
        if *reading == hint {
            return true;
        }
        variant += 1;
    }
    false
}

/// Read-only lexical evidence for the automatic FR/EN/ES/PT router. This deliberately
/// ignores semantic ambiguity: ambiguity is resolved by surrounding text and the
/// existing pronunciation pass still refuses unsafe dictionary variants.
pub(crate) fn contains_lexeme(key: &str) -> bool {
    let key = lexical::normalize(key);
    key == "ev'ry" || (!key.is_empty() && lookup(&key).is_some())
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
            | "use"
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

fn contextual_variant(key: &str, evidence: EnglishEvidence) -> Option<&'static str> {
    use EnglishPartOfSpeech::{Adjective, Adverb, Noun, Verb};
    let variant = match (key, evidence.part_of_speech, evidence.tense) {
        ("close", Verb, _) => "close(2)",
        ("close", Adjective | Adverb, _) => "close",
        ("wind", Verb, _) => "wind",
        ("wind", Noun, _) => "wind(2)",
        ("live", Verb, _) => "live(2)",
        ("live", Adjective | Adverb, _) => "live",
        ("lead", Verb, _) => "lead(2)",
        ("read", Verb, Some(EnglishTense::Past)) => "read",
        ("read", Verb, Some(EnglishTense::Present)) => "read(2)",
        ("use", Verb, _) => "use(2)",
        ("use", Noun, _) => "use",
        ("content", Noun, _) => "content",
        ("content", Adjective | Verb, _) => "content(2)",
        ("record", Noun, _) => "record(2)",
        ("record", Verb, _) => "record",
        ("present", Verb, _) => "present(2)",
        ("present", Noun | Adjective, _) => "present",
        ("object", Noun, _) => "object",
        ("object", Verb, _) => "object(2)",
        ("minute", Noun | Verb, _) => "minute",
        ("minute", Adjective, _) => "minute(2)",
        ("desert", Noun, _) => "desert",
        ("desert", Verb, _) => "desert(2)",
        _ => return None,
    };
    lookup(variant).filter(|hint| valid_hint(hint))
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

fn group_diagnostic(
    code: &str,
    message: String,
    note_ids: &[String],
    members: &[usize],
) -> Diagnostic {
    let source_ids = members
        .iter()
        .map(|&index| note_ids[index].as_str())
        .collect::<Vec<_>>()
        .join(", ");
    diagnostic(
        code,
        format!("{message} Source note IDs: [{source_ids}]."),
        &note_ids[members[0]],
    )
}

fn supports_context(key: &str) -> bool {
    ambiguous(key) && !matches!(key, "wound" | "bow" | "tear" | "bass")
}

fn context_words_touch(notes: &[ProjectedNote], left: usize, right: usize) -> bool {
    right == left + 1
        && touches(&notes[left], &notes[right])
        && lexical::adjacent_complete_words(&notes[left].lyric, &notes[right].lyric)
}

fn lookup_failure(failure: Failure, source_id: &str) -> Diagnostic {
    Diagnostic {
        code: if failure.kind == crate::engine::lectura::FailureKind::Limit {
            ENGLISH_PHRASE_LIMIT.into()
        } else {
            ENGLISH_LOOKUP_FAILED.into()
        },
        severity: DiagnosticSeverity::Warning,
        message: failure.english_message(),
        source_id: Some(source_id.into()),
    }
}

fn predict_contextual_hints(
    notes: &[ProjectedNote],
    note_ids: &[String],
    automatic: bool,
    predictor: &dyn LiaisonPredictor,
) -> (HashMap<usize, &'static str>, Vec<Diagnostic>) {
    assert_eq!(notes.len(), note_ids.len());
    let mut hints = HashMap::new();
    let mut diagnostics = Vec::new();
    let protected = super::written::protected(notes);
    let keys: Vec<_> = notes
        .iter()
        .map(|note| lexical::candidate(&note.lyric))
        .collect();
    if !keys.iter().flatten().any(|key| supports_context(key)) {
        return (hints, diagnostics);
    }
    // A user-selected phonemizer controls rendering. It cannot establish
    // ownership of the words sent to the service.
    let route = (!automatic).then(|| crate::engine::language::route(notes, note_ids));
    let mut fragments = lexical::fragments(notes);
    for member in lexical::encoded_word_groups(notes).into_iter().flatten() {
        fragments[member] = true;
    }
    let eligible = |index: usize| {
        let note = &notes[index];
        let language = route
            .as_ref()
            .map_or(note.pronunciation_language, |r| r.languages[index]);
        language == Some(PronunciationLanguage::English)
            && !protected[index]
            && !fragments[index]
            && !note
                .source_evidence
                .as_ref()
                .and_then(|e| e.origin.as_ref())
                .is_some_and(|o| o.lyric_conflict)
            && lexical::standalone_word(&note.lyric)
            && keys[index].as_deref().is_some_and(|key| {
                crate::engine::language::safe_for_lectura(key)
                    && key.chars().all(|c| c.is_alphabetic() || c == '\'')
                    && lookup(key).is_some()
            })
    };
    let is_target = |index: usize| {
        keys[index].as_deref().is_some_and(|key| {
            supports_context(key)
                && !(automatic
                    && contextual_automatic_hint(key, notes, &keys, &fragments, index).is_some())
        })
    };
    let mut cursor = 0;
    while cursor < notes.len() {
        if !eligible(cursor) {
            cursor += 1;
            continue;
        }
        let start = cursor;
        cursor += 1;
        while cursor < notes.len()
            && eligible(cursor)
            && context_words_touch(notes, cursor - 1, cursor)
        {
            cursor += 1;
        }
        if cursor - start < 2 {
            continue;
        }
        let mut pending = (start..cursor).filter(|&index| is_target(index)).peekable();
        while let Some(&first) = pending.peek() {
            if crate::pronunciation::check_work().is_err() {
                return (hints, diagnostics);
            }
            let mut left = first.saturating_sub(3).max(start);
            let mut right = (left + MAX_ENGLISH_CONTEXT_TOKENS).min(cursor);
            let fits = |left: usize, right: usize| {
                let tokens: Vec<_> = keys[left..right].iter().flatten().cloned().collect();
                tokens.join(" ").chars().count() <= MAX_ENGLISH_CONTEXT_CHARACTERS
                    && crate::engine::lectura::reading_request_fits(
                        &tokens,
                        "en",
                        predictor.character_limit(),
                    )
            };
            // Keep the target and prefer nearby context. Trim the far edge
            // first; if necessary, remove the oldest preceding words.
            while right > first + 1 && !fits(left, right) {
                right -= 1;
            }
            while left < first && !fits(left, right) {
                left += 1;
            }
            let tokens: Vec<_> = keys[left..right].iter().flatten().cloned().collect();
            let result = if !fits(left, right) || tokens.len() < 2 {
                Err(Failure::Limit)
            } else {
                predictor.predict_english(&tokens).and_then(|evidence| {
                    (evidence.len() == tokens.len())
                        .then_some(evidence)
                        .ok_or(Failure::InvalidResponse)
                })
            };
            while let Some(index) = pending.next_if(|&index| index < right) {
                match &result {
                    Ok(evidence) => {
                        let offset = index - left;
                        if let Some(hint) = contextual_variant(&tokens[offset], evidence[offset]) {
                            hints.insert(index, hint);
                        }
                    }
                    Err(failure) => diagnostics.push(lookup_failure(*failure, &note_ids[index])),
                }
            }
        }
    }
    (hints, diagnostics)
}

pub(crate) fn reading(key: &str) -> Result<&'static str, (&'static str, String)> {
    // Wiktionary attests the written poetic form /ɛvɹi/. CMU's literal
    // every(2) supplies the corresponding two-vowel sequence.
    if key == "ev'ry" {
        return reading("every(2)");
    }
    if ambiguous(key) {
        return Err((AMBIGUOUS, format!("English ARPAbet: {key:?} needs a grammatical or semantic reading; select an explicit dictionary variant or manual hint. Source text and attacks were retained.")));
    }
    let hint = lookup(key).ok_or_else(|| (UNSUPPORTED, format!("English ARPAbet has no pinned dictionary reading for {key:?}; source text and attacks were retained.")))?;
    if !valid_hint(hint) {
        return Err((UNSUPPORTED, format!("English ARPAbet: {key:?} has no complete CMU39 reading with a sung vowel; source text and attacks were retained.")));
    }
    Ok(hint)
}

// The contracted spelling explicitly selects the two-vowel CMU reading.
// Keep the original text on the head and both source attacks intact.
fn sung_reading(key: &str, attacks: usize) -> Result<&'static str, (&'static str, String)> {
    if attacks == 2 && matches!(key, "ev'ry" | "evry") {
        return reading("every(2)");
    }
    reading(key)
}

/// Called separately for each source voice and repeat occurrence. A complete
/// coherent word may use native `+` allocation only when the specified reading
/// has exactly as many vowels as the source states attacks. Holds consume none.
fn apply_inner(
    notes: &mut [ProjectedNote],
    note_ids: &[String],
    automatic_recovery: bool,
    remote_hints: &HashMap<usize, &'static str>,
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
            let result = sung_reading(&key, members.len()).and_then(|hint| {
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
                    diagnostics.push(group_diagnostic(code, message, note_ids, &members));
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
        let result = sung_reading(&key, members.len()).and_then(|hint| {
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
            let local = automatic_recovery
                .then(|| contextual_automatic_hint(&key, notes, &source_keys, &fragments, index))
                .flatten();
            local
                .or_else(|| remote_hints.get(&index).copied())
                .ok_or(error)
        });
        match result {
            Ok(hint) => {
                let display = if key == "ev'ry" || super::written_data::lookup("en", &key).is_some()
                {
                    super::written::display(&notes[index]).unwrap_or_else(|| key.clone())
                } else {
                    key.clone()
                };
                lexical::pronounce(&mut notes[index], &display, hint);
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
    apply_inner(notes, note_ids, false, &HashMap::new())
}

#[cfg(test)]
pub(crate) fn apply_automatic(notes: &mut [ProjectedNote], note_ids: &[String]) -> Vec<Diagnostic> {
    apply_inner(notes, note_ids, true, &HashMap::new())
}

pub(crate) fn apply_with_predictor(
    notes: &mut [ProjectedNote],
    note_ids: &[String],
    automatic: bool,
    predictor: Option<&dyn LiaisonPredictor>,
) -> Vec<Diagnostic> {
    let original = predictor.map(|_| notes.to_vec());
    let (hints, mut lookup_diagnostics) = predictor.map_or_else(
        || (HashMap::new(), Vec::new()),
        |predictor| predict_contextual_hints(notes, note_ids, automatic, predictor),
    );
    let mut diagnostics = apply_inner(notes, note_ids, automatic, &hints);
    diagnostics.append(&mut lookup_diagnostics);
    if let (Some(predictor), Some(original)) = (predictor, original.as_deref()) {
        let route = (!automatic).then(|| crate::engine::language::route(original, note_ids));
        let eligible: Vec<_> = original
            .iter()
            .enumerate()
            .map(|(i, note)| {
                route
                    .as_ref()
                    .map_or(note.pronunciation_language, |r| r.languages[i])
                    == Some(PronunciationLanguage::English)
                    && !note
                        .source_evidence
                        .as_ref()
                        .and_then(|e| e.origin.as_ref())
                        .is_some_and(|o| o.lyric_conflict)
            })
            .collect();
        let provider_diagnostics = lexical::apply_provider_readings(
            notes,
            original,
            note_ids,
            &eligible,
            "en",
            predictor,
            &mut diagnostics,
        );
        diagnostics.extend(provider_diagnostics);
        // Report the final hints rather than the earlier local readings.
        diagnostics.retain(|d| d.code != APPLIED);
        for (index, note) in notes.iter().enumerate() {
            let rendered = match &note.lyric {
                ProjectedLyric::Pronounced { text, phonemes, .. } => format!("{text}[{phonemes}]"),
                ProjectedLyric::PronouncedSplit { .. } => "+".into(),
                _ => continue,
            };
            diagnostics.push(diagnostic(APPLIED, format!(
                "English ARPAbet: source lyric {:?} is rendered as {rendered}; original lyric evidence and musical identity are preserved.",
                lexical::source(&note.lyric).map(|source| source.raw.as_str()).unwrap_or_default()
            ), &note_ids[index]));
        }
    }
    diagnostics
}

#[cfg(test)]
mod tests {
    use super::{apply_automatic, apply_with_predictor, valid_hint, MAX_ENGLISH_CONTEXT_TOKENS};
    use crate::engine::lectura::{
        EnglishEvidence, EnglishPartOfSpeech, EnglishTense, Failure, Label, LiaisonPredictor,
        ENGLISH_LOOKUP_FAILED, ENGLISH_PHRASE_LIMIT,
    };
    use crate::engine::midi::{LineBreak, Lyric, LyricState, Syllabic};
    use crate::engine::projection::{ProjectedLyric, ProjectedNote, PronunciationLanguage};
    use std::sync::Mutex;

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
    fn provider_keeps_attested_full_vowel_variants_without_reducing_words() {
        struct Reading;
        impl LiaisonPredictor for Reading {
            fn predict(&self, _: &[String]) -> Result<Vec<Label>, Failure> {
                Err(Failure::Unavailable)
            }
            fn supports_pronunciations(&self) -> bool {
                true
            }
            fn predict_pronunciations(
                &self,
                tokens: &[String],
                _: &'static str,
            ) -> Result<Vec<String>, Failure> {
                assert_eq!(tokens, &["getting"]);
                Ok(vec!["en/g en/ih en/t en/ih en/ng".into()])
            }
        }
        let mut notes = [
            source_note(0, "get", Syllabic::Begin),
            source_note(480, "ting", Syllabic::End),
        ];
        for note in &mut notes {
            note.pronunciation_language = Some(PronunciationLanguage::English);
        }
        let diagnostics =
            apply_with_predictor(&mut notes, &["a".into(), "b".into()], true, Some(&Reading));
        assert!(
            matches!(&notes[0].lyric, ProjectedLyric::Pronounced { phonemes, .. }
            if phonemes == "en/g en/ih en/t en/ih en/ng"),
            "{:?} {diagnostics:?}",
            notes[0].lyric
        );
        assert!(matches!(
            &notes[1].lyric,
            ProjectedLyric::PronouncedSplit { .. }
        ));
    }

    #[test]
    fn contextual_pos_and_tense_choose_only_pinned_cmu_readings() {
        use EnglishPartOfSpeech::{Adjective, Adverb, Noun, Other, Verb};
        for (word, pos, tense, variant) in [
            ("close", Verb, None, "close(2)"),
            ("close", Adjective, None, "close"),
            ("close", Adverb, None, "close"),
            ("wind", Verb, None, "wind"),
            ("wind", Noun, None, "wind(2)"),
            ("live", Verb, None, "live(2)"),
            ("live", Adjective, None, "live"),
            ("lead", Verb, None, "lead(2)"),
            ("read", Verb, Some(EnglishTense::Past), "read"),
            ("read", Verb, Some(EnglishTense::Present), "read(2)"),
            ("record", Verb, None, "record"),
            ("record", Noun, None, "record(2)"),
            ("present", Verb, None, "present(2)"),
            ("present", Noun, None, "present"),
            ("object", Verb, None, "object(2)"),
            ("object", Noun, None, "object"),
            ("minute", Adjective, None, "minute(2)"),
            ("minute", Noun, None, "minute"),
            ("desert", Verb, None, "desert(2)"),
            ("desert", Noun, None, "desert"),
            ("use", Verb, None, "use(2)"),
            ("use", Noun, None, "use"),
            ("content", Adjective, None, "content(2)"),
            ("content", Noun, None, "content"),
        ] {
            let predicted = super::contextual_variant(word, evidence(pos, tense));
            assert_eq!(predicted, super::lookup(variant), "{word} as {pos:?}");
        }
        for key in ["lead", "close"] {
            assert_eq!(super::contextual_variant(key, evidence(Noun, None)), None);
        }
        assert_eq!(
            super::contextual_variant("read", evidence(Verb, None)),
            None,
            "read without a definite tense remains ambiguous"
        );
        assert_eq!(
            super::contextual_variant("bow", evidence(Verb, None)),
            None,
            "POS cannot resolve bow's same-class readings"
        );
        assert_eq!(
            super::contextual_variant("wind", evidence(Other, None)),
            None
        );
    }

    #[test]
    fn reduced_service_limit_keeps_homograph_and_nearby_context() {
        struct Small(Mutex<Vec<Vec<String>>>);
        impl LiaisonPredictor for Small {
            fn character_limit(&self) -> usize {
                10
            }
            fn predict(&self, _: &[String]) -> Result<Vec<Label>, Failure> {
                Err(Failure::Unavailable)
            }
            fn predict_english(&self, tokens: &[String]) -> Result<Vec<EnglishEvidence>, Failure> {
                self.0.lock().unwrap().push(tokens.to_vec());
                Ok(tokens
                    .iter()
                    .map(|word| {
                        evidence(
                            if word == "close" {
                                EnglishPartOfSpeech::Verb
                            } else {
                                EnglishPartOfSpeech::Other
                            },
                            None,
                        )
                    })
                    .collect())
            }
        }
        let mut notes = english_phrase(&["they", "close", "doors"]);
        let predictor = Small(Mutex::new(Vec::new()));
        let diagnostics = apply_with_predictor(
            &mut notes,
            &["a".into(), "b".into(), "c".into()],
            true,
            Some(&predictor),
        );
        assert_eq!(*predictor.0.lock().unwrap(), vec![vec!["they", "close"]]);
        assert_eq!(
            rendered(&notes[1]),
            ("close", super::lookup("close(2)").unwrap())
        );
        assert!(!diagnostics
            .iter()
            .any(|d| d.code == super::ENGLISH_PHRASE_LIMIT));
    }

    #[test]
    fn predictor_resolves_only_unresolved_words_from_bounded_source_context() {
        let mut notes = english_phrase(&["they", "close", "doors"]);
        let predictor = MockPredictor::new(vec![
            evidence(EnglishPartOfSpeech::Other, None),
            evidence(EnglishPartOfSpeech::Verb, None),
            evidence(EnglishPartOfSpeech::Noun, None),
        ]);
        let ids = ["they".into(), "close".into(), "doors".into()];

        let diagnostics = apply_with_predictor(&mut notes, &ids, true, Some(&predictor));

        assert_eq!(
            *predictor.requests.lock().unwrap(),
            vec![vec![
                "they".to_owned(),
                "close".to_owned(),
                "doors".to_owned()
            ]]
        );
        assert_eq!(
            rendered(&notes[1]),
            ("close", super::lookup("close(2)").unwrap())
        );
        assert!(diagnostics.iter().any(|item| item.code == super::APPLIED));
        assert!(!diagnostics.iter().any(|item| item.code == super::AMBIGUOUS));
    }

    #[test]
    fn ambiguous_nouns_unsupported_targets_and_karaoke_fragments_are_protected() {
        let predictor = MockPredictor::new(vec![]);
        for (phrase, automatic) in [
            (vec!["la", "porte", "close"], false),
            (vec!["they", "bow"], true),
        ] {
            let mut notes = english_phrase(&phrase);
            let ids = vec![String::new(); notes.len()];
            apply_with_predictor(&mut notes, &ids, automatic, Some(&predictor));
        }
        let mut notes = [
            encoded_note(0, "go", "go ", None),
            encoded_note(480, "close", "close", None),
            encoded_note(1440, "ly", "ly ", None),
        ];
        for note in &mut notes {
            note.pronunciation_language = Some(PronunciationLanguage::English);
        }
        apply_with_predictor(
            &mut notes,
            &["a".into(), "b".into(), "c".into()],
            true,
            Some(&predictor),
        );
        assert!(predictor.requests.lock().unwrap().is_empty());
    }

    #[test]
    fn predictor_skips_clear_lyrics_and_caps_context_phrases() {
        let mut clear = english_phrase(&["they", "went"]);
        let predictor = MockPredictor::new(vec![
            evidence(EnglishPartOfSpeech::Other, None),
            evidence(EnglishPartOfSpeech::Verb, None),
        ]);
        apply_with_predictor(
            &mut clear,
            &["they".into(), "went".into()],
            true,
            Some(&predictor),
        );
        assert!(predictor.requests.lock().unwrap().is_empty());

        let mut notes = english_phrase(&[
            "the", "dog", "that", "we", "close", "to", "the", "tree", "today",
        ]);
        let mut analyses = vec![evidence(EnglishPartOfSpeech::Other, None); 8];
        analyses[3] = evidence(EnglishPartOfSpeech::Verb, None);
        let predictor = MockPredictor::new(analyses);
        apply_with_predictor(
            &mut notes,
            &[
                "the".into(),
                "dog".into(),
                "that".into(),
                "we".into(),
                "close".into(),
                "to".into(),
                "the-later".into(),
                "tree".into(),
                "today".into(),
            ],
            true,
            Some(&predictor),
        );
        let requests = predictor.requests.lock().unwrap();
        assert_eq!(requests.len(), 1);
        assert!(requests[0].len() <= MAX_ENGLISH_CONTEXT_TOKENS);
        assert_eq!(requests[0].len(), MAX_ENGLISH_CONTEXT_TOKENS);
        assert_eq!(
            rendered(&notes[4]),
            ("close", super::lookup("close(2)").unwrap())
        );
    }

    #[test]
    fn predictor_does_not_cross_punctuation_rests_rows_languages_or_split_words() {
        let ids = ["first".into(), "target".into(), "tail".into()];
        let evidence = vec![evidence(EnglishPartOfSpeech::Other, None); 3];

        let mut punctuated = english_phrase(&["they.", "close"]);
        let predictor = MockPredictor::new(evidence.clone());
        apply_with_predictor(
            &mut punctuated,
            &["first".into(), "target".into()],
            true,
            Some(&predictor),
        );
        assert!(predictor.requests.lock().unwrap().is_empty());

        let mut gapped = english_phrase(&["they", "close"]);
        gapped[1].onset_ticks = 960;
        let predictor = MockPredictor::new(evidence.clone());
        apply_with_predictor(
            &mut gapped,
            &["first".into(), "target".into()],
            true,
            Some(&predictor),
        );
        assert!(predictor.requests.lock().unwrap().is_empty());

        let mut other_row = english_phrase(&["they", "close"]);
        let ProjectedLyric::Source(previous) = &mut other_row[0].lyric else {
            unreachable!()
        };
        previous.lane = "other-row".into();
        let predictor = MockPredictor::new(evidence.clone());
        apply_with_predictor(
            &mut other_row,
            &["first".into(), "target".into()],
            true,
            Some(&predictor),
        );
        assert!(predictor.requests.lock().unwrap().is_empty());

        let mut other_language = english_phrase(&["they", "close"]);
        other_language[0].pronunciation_language = Some(PronunciationLanguage::French);
        let predictor = MockPredictor::new(evidence.clone());
        apply_with_predictor(
            &mut other_language,
            &["first".into(), "target".into()],
            true,
            Some(&predictor),
        );
        assert!(predictor.requests.lock().unwrap().is_empty());

        let mut split = english_phrase(&["they", "clo", "se"]);
        let ProjectedLyric::Source(head) = &mut split[1].lyric else {
            unreachable!()
        };
        head.syllabic = Some(Syllabic::Begin);
        let ProjectedLyric::Source(tail) = &mut split[2].lyric else {
            unreachable!()
        };
        tail.syllabic = Some(Syllabic::End);
        let predictor = MockPredictor::new(evidence);
        let diagnostics = apply_with_predictor(&mut split, &ids, true, Some(&predictor));
        assert!(predictor.requests.lock().unwrap().is_empty());
        assert!(diagnostics.iter().any(|item| item.code == super::AMBIGUOUS));
        assert!(matches!(split[1].lyric, ProjectedLyric::Source(_)));
        assert!(matches!(split[2].lyric, ProjectedLyric::Source(_)));
    }

    #[test]
    fn local_wind_and_manual_readings_are_never_overridden_or_sent() {
        let mut notes = wind_pair("the", "wind");
        notes[0].pronunciation_language = Some(PronunciationLanguage::English);
        notes[1].pronunciation_language = Some(PronunciationLanguage::English);
        let predictor = MockPredictor::new(vec![]);
        let diagnostics = apply_with_predictor(
            &mut notes,
            &["the".into(), "wind".into()],
            true,
            Some(&predictor),
        );
        assert!(predictor.requests.lock().unwrap().is_empty());
        assert!(matches!(
            &notes[1].lyric,
            ProjectedLyric::Pronounced { phonemes, .. }
                if phonemes == "en/w en/ih en/n en/d"
        ));
        assert!(!diagnostics.iter().any(|item| item.code == super::AMBIGUOUS));

        let mut manual = [source_note(
            0,
            "close[en/k en/l en/ow en/s]",
            Syllabic::Single,
        )];
        let original = manual[0].lyric.clone();
        let predictor = MockPredictor::new(vec![]);
        let diagnostics =
            apply_with_predictor(&mut manual, &["manual".into()], true, Some(&predictor));
        assert_eq!(manual[0].lyric, original);
        assert!(predictor.requests.lock().unwrap().is_empty());
        assert!(diagnostics.is_empty());
    }

    #[test]
    fn lookup_failure_keeps_ambiguous_source_and_reports_safe_english_diagnostic() {
        let mut notes = english_phrase(&["they", "close"]);
        let predictor = MockPredictor::failing(Failure::Timeout);
        let diagnostics = apply_with_predictor(
            &mut notes,
            &["they".into(), "close".into()],
            true,
            Some(&predictor),
        );
        assert!(matches!(notes[1].lyric, ProjectedLyric::Source(_)));
        assert!(diagnostics.iter().any(|item| item.code == super::AMBIGUOUS));
        let failure = diagnostics
            .iter()
            .find(|item| item.code == ENGLISH_LOOKUP_FAILED)
            .unwrap();
        assert_eq!(failure.source_id.as_deref(), Some("close"));
        assert!(failure.message.contains("English reading lookup timed out"));
        assert!(!failure.message.contains("close"));

        let mut limited_notes = english_phrase(&["they", "close"]);
        let limited = MockPredictor::failing(Failure::Limit);
        let diagnostics = apply_with_predictor(
            &mut limited_notes,
            &["they".into(), "close".into()],
            true,
            Some(&limited),
        );
        assert!(diagnostics
            .iter()
            .any(|item| item.code == ENGLISH_PHRASE_LIMIT));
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

    fn english_phrase(words: &[&str]) -> Vec<ProjectedNote> {
        words
            .iter()
            .enumerate()
            .map(|(index, word)| {
                let mut note = source_note(index as u32 * 480, word, Syllabic::Single);
                note.pronunciation_language = Some(PronunciationLanguage::English);
                note
            })
            .collect()
    }

    fn evidence(
        part_of_speech: EnglishPartOfSpeech,
        tense: Option<EnglishTense>,
    ) -> EnglishEvidence {
        EnglishEvidence {
            part_of_speech,
            tense,
        }
    }

    struct MockPredictor {
        evidence: Vec<EnglishEvidence>,
        failure: Option<Failure>,
        requests: Mutex<Vec<Vec<String>>>,
    }

    impl MockPredictor {
        fn new(evidence: Vec<EnglishEvidence>) -> Self {
            Self {
                evidence,
                failure: None,
                requests: Mutex::new(Vec::new()),
            }
        }

        fn failing(failure: Failure) -> Self {
            Self {
                evidence: Vec::new(),
                failure: Some(failure),
                requests: Mutex::new(Vec::new()),
            }
        }
    }

    impl LiaisonPredictor for MockPredictor {
        fn predict(&self, _: &[String]) -> Result<Vec<Label>, Failure> {
            Err(Failure::Unavailable)
        }

        fn predict_english(&self, tokens: &[String]) -> Result<Vec<EnglishEvidence>, Failure> {
            self.requests.lock().unwrap().push(tokens.to_vec());
            self.failure.map_or_else(|| Ok(self.evidence.clone()), Err)
        }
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
        let diagnostics = apply_automatic(&mut notes, &["head-id".into(), "tail-id".into()]);
        assert!(notes
            .iter()
            .all(|note| matches!(note.lyric, ProjectedLyric::Source(_))));
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].code, super::VOWEL_MISMATCH);
        assert_eq!(diagnostics[0].source_id.as_deref(), Some("head-id"));
        assert!(diagnostics[0]
            .message
            .contains("Source note IDs: [head-id, tail-id]"));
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
