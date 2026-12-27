//! Shared lookup and source-word guards for explicit DiffSinger profiles.
//! A dictionary supplies a reading, never a missing note or a word boundary.
use std::collections::HashMap;

use unicode_normalization::UnicodeNormalization;

use crate::engine::midi::{Lyric, LyricState, Syllabic};
use crate::engine::projection::{ProjectedLyric, ProjectedNote};
use crate::engine::syllable::{hyphen_markers, touches, SYLLABLE_HYPHENS};

pub(super) fn index(data: &'static str) -> HashMap<&'static str, &'static str> {
    data.lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| {
            let mut fields = line.split('\t');
            Some((fields.next()?, fields.next()?))
        })
        .collect()
}

fn edge(c: char) -> bool {
    c.is_whitespace() || ",.;:!?…\"«»“”„".contains(c)
}

fn trim_edges(text: &str) -> &str {
    let mut text = text.trim_start_matches(|c: char| edge(c) || c == '(');
    loop {
        text = text.trim_end_matches(edge);
        if !text.ends_with(')') {
            return text;
        }
        if let Some((base, variant)) = text[..text.len() - 1].rsplit_once('(') {
            if !base.is_empty()
                && !variant.is_empty()
                && variant.bytes().all(|b| b.is_ascii_digit())
            {
                return text;
            }
        }
        text = &text[..text.len() - 1];
    }
}

fn safe_read_token(text: &str) -> bool {
    !text.is_empty()
        && text.chars().any(char::is_alphabetic)
        && text
            .chars()
            .all(|ch| ch.is_alphabetic() || "'’ʼ".contains(ch) || SYLLABLE_HYPHENS.contains(&ch))
}

fn lectura_spelling(text: &str) -> Option<String> {
    let prefix_end = text
        .char_indices()
        .take_while(|(_, ch)| ch.is_ascii_digit() || *ch == '.')
        .map(|(index, ch)| index + ch.len_utf8())
        .last()
        .unwrap_or(0);
    let has_numbered_prefix = prefix_end > 0
        && text[..prefix_end].chars().any(|ch| ch.is_ascii_digit())
        && text[..prefix_end].contains('.')
        && prefix_end < text.len();
    let spelling = if has_numbered_prefix {
        &text[prefix_end..]
    } else {
        text
    };
    safe_read_token(spelling).then(|| spelling.to_owned())
}

/// Preserve literal dictionary variants `word(2)` and internal apostrophes.
pub(crate) fn normalize(text: &str) -> String {
    let text = trim_edges(text);
    // A final apostrophe in an attested English -in' spelling is lexical.
    // Unrecognized closing quotes keep the ordinary punctuation behavior.
    let written = text
        .trim_end_matches([',', '.', ';', ':', '!', '?', '…'])
        .to_lowercase()
        .replace('’', "'");
    if written.ends_with("in'") && super::written_data::lookup("en", &written).is_some() {
        return written.nfc().collect();
    }
    let text =
        if text.chars().count() > 2 && text.starts_with(['\'', '‘']) && text.ends_with(['\'', '’'])
        {
            &text[text.chars().next().unwrap().len_utf8()
                ..text.len() - text.chars().last().unwrap().len_utf8()]
        } else {
            text
        };
    let text = trim_edges(text);
    // A bare elision is a source fragment, not the name of a letter (`l'`/L).
    let apostrophe_key = text.to_lowercase().replace(['‘', '’'], "'");
    let text = if matches!(
        apostrophe_key.as_str(),
        "l'" | "d'" | "j'" | "t'" | "m'" | "n'" | "s'" | "c'" | "qu'"
    ) {
        text
    } else {
        trim_edges(text.trim_end_matches(|c: char| edge(c) || "'’".contains(c)))
    };
    hyphen_markers(text)
        .2
        .trim()
        .to_lowercase()
        .replace(['‘', '’'], "'")
        .nfc()
        .collect()
}

pub(crate) fn source(lyric: &ProjectedLyric) -> Option<&Lyric> {
    match lyric {
        ProjectedLyric::Source(source)
        | ProjectedLyric::Pronounced { source, .. }
        | ProjectedLyric::PronouncedSplit { source } => Some(source),
        _ => None,
    }
}

pub(crate) fn raw_text(lyric: &ProjectedLyric) -> Option<&str> {
    match &source(lyric)?.state {
        LyricState::Text(text) => Some(text),
        _ => None,
    }
}

pub(crate) fn candidate(lyric: &ProjectedLyric) -> Option<String> {
    if !matches!(lyric, ProjectedLyric::Source(_)) {
        return None;
    }
    let text = raw_text(lyric)?;
    if matches!(
        text.trim(),
        "-" | "br" | "AP" | "EP" | "SP" | "cl" | "q" | "gs" | "R"
    ) {
        return None;
    }
    if text.contains(['[', ']']) || text.trim_start().starts_with(['+', '?']) {
        return None;
    }
    let source = source(lyric)?;
    if source.verse_from_score {
        if let Some((number, remainder)) = text.split_once('.') {
            if number == source.verse.to_string() {
                let key = normalize(remainder);
                if super::written_data::lookup("fr", &key).is_some()
                    || super::written_data::lookup("en", &key).is_some()
                {
                    return Some(key);
                }
            }
        }
    }
    let key = normalize(text);
    (!key.is_empty()).then_some(key)
}

fn ends_phrase(text: &str) -> bool {
    text.trim_end_matches(|c: char| c.is_whitespace() || "'’\"»”)]}".contains(c))
        .ends_with([',', '.', ';', ':', '!', '?', '…'])
}

pub(crate) fn ends_source_phrase(lyric: &ProjectedLyric) -> bool {
    raw_text(lyric).is_some_and(ends_phrase)
}

fn encoded_lyric(lyric: &ProjectedLyric) -> Option<&Lyric> {
    source(lyric).filter(|s| !s.raw_bytes.is_empty() && s.syllabic.is_none())
}

fn has_encoded_word_spacing(notes: &[ProjectedNote]) -> bool {
    let has_lines = notes
        .iter()
        .any(|n| encoded_lyric(&n.lyric).is_some_and(|s| s.line_break.is_some()));
    let has_word_spaces = notes.iter().any(|n| {
        encoded_lyric(&n.lyric).is_some_and(|s| {
            s.raw.starts_with(char::is_whitespace) || s.raw.ends_with(char::is_whitespace)
        })
    });
    has_lines && has_word_spaces
}

fn same_source_row(left: &Lyric, right: &Lyric) -> bool {
    left.lane == right.lane
        && left.verse == right.verse
        && left.time_only == right.time_only
        && right.line_break.is_none()
}

fn same_recovery_domain(left: &ProjectedNote, right: &ProjectedNote) -> bool {
    let conflicted = |note: &ProjectedNote| {
        note.source_evidence
            .as_ref()
            .and_then(|e| e.origin.as_ref())
            .is_some_and(|origin| origin.lyric_conflict)
    };
    !conflicted(left)
        && !conflicted(right)
        && crate::engine::language::same_continuation_domain(left, right)
}

fn encoded_word_continues(left: &ProjectedLyric, right: &ProjectedLyric) -> bool {
    let (Some(left_source), Some(right_source)) = (encoded_lyric(left), encoded_lyric(right))
    else {
        return false;
    };
    same_source_row(left_source, right_source)
        && !right_source.raw.starts_with(char::is_whitespace)
        && !left_source.raw.ends_with(char::is_whitespace)
        && raw_text(left).is_some_and(|text| !text.is_empty() && !ends_phrase(text))
        && raw_text(right).is_some_and(|text| !text.is_empty())
}

/// A local context may use only two independently complete, same-row words.
/// Encoded karaoke needs an explicit source space; score lyrics use their
/// separate standalone lyric objects. Manual and syllabic fragments fail this
/// gate before context can affect a dictionary variant.
pub(crate) fn adjacent_complete_words(left: &ProjectedLyric, right: &ProjectedLyric) -> bool {
    let (Some(left_source), Some(right_source)) = (source(left), source(right)) else {
        return false;
    };
    if !same_source_row(left_source, right_source)
        || !standalone_word(left)
        || !standalone_word(right)
        || ends_source_phrase(left)
        || raw_text(right).is_some_and(|text| {
            text.trim_start()
                .starts_with([',', '.', ';', ':', '!', '?', '…'])
        })
    {
        return false;
    }
    if !left_source.raw_bytes.is_empty() || !right_source.raw_bytes.is_empty() {
        left_source.raw.ends_with(char::is_whitespace)
            || right_source.raw.starts_with(char::is_whitespace)
    } else {
        true
    }
}

pub(crate) fn standalone_word(lyric: &ProjectedLyric) -> bool {
    matches!(binding(lyric), Some((false, false)))
        && source(lyric)
            .is_some_and(|source| matches!(source.syllabic, None | Some(Syllabic::Single)))
}

fn binding(lyric: &ProjectedLyric) -> Option<(bool, bool)> {
    let lyric = source(lyric)?;
    let LyricState::Text(text) = &lyric.state else {
        return None;
    };
    Some(match lyric.syllabic {
        Some(Syllabic::Begin) => (false, true),
        Some(Syllabic::Middle) => (true, true),
        Some(Syllabic::End) => (true, false),
        Some(Syllabic::Single) => (false, false),
        None => {
            let (previous, next, _) = hyphen_markers(text);
            (previous, next)
        }
    })
}

fn next_attack(notes: &[ProjectedNote], head: usize) -> Option<usize> {
    let lane = &source(&notes[head].lyric)?.lane;
    let mut next = head + 1;
    while next < notes.len() && touches(&notes[next - 1], &notes[next]) {
        if source(&notes[next].lyric).is_some_and(|lyric| &lyric.lane != lane) {
            return None;
        }
        match &notes[next].lyric {
            ProjectedLyric::Extension => {}
            ProjectedLyric::Source(lyric) if lyric.state == LyricState::Continuation => {}
            _ => return Some(next),
        }
        next += 1;
    }
    None
}

/// Even incomplete coherent bindings protect a fragment from whole-word lookup.
pub(crate) fn fragments(notes: &[ProjectedNote]) -> Vec<bool> {
    let mut result: Vec<bool> = notes
        .iter()
        .map(|note| {
            source(&note.lyric).is_some_and(|lyric| {
                lyric.syllabic.is_none()
                    && raw_text(&note.lyric).is_some_and(|text| {
                        let (left, right, _) = hyphen_markers(text);
                        left || right
                    })
            })
        })
        .collect();
    // Qualified MIDI/KAR text retains its encoded payload and line controls.
    // When the source demonstrates a whitespace-delimited word convention,
    // records without a boundary are fragments even across performed gaps.
    // This is only a lookup guard: native + cannot bridge those gaps without
    // changing the source duration. XML lyrics have no encoded MIDI payload.
    if has_encoded_word_spacing(notes) {
        for (head, pair) in notes.windows(2).enumerate() {
            if encoded_word_continues(&pair[0].lyric, &pair[1].lyric) {
                result[head] = true;
                result[head + 1] = true;
            }
        }
    }
    for head in 0..notes.len() {
        if raw_text(&notes[head].lyric).is_none_or(ends_phrase) {
            continue;
        }
        if let Some(next) = next_attack(notes, head) {
            let Some((_, right)) = binding(&notes[head].lyric) else {
                continue;
            };
            let Some((left, _)) = binding(&notes[next].lyric) else {
                continue;
            };
            let first = source(&notes[head].lyric).unwrap();
            let second = source(&notes[next].lyric).unwrap();
            if right && second.syllabic.is_none() && same_source_row(first, second) {
                result[head] = true;
                result[next] = true;
            }
            let dashed_pair = first.syllabic != Some(Syllabic::Single)
                && second.syllabic != Some(Syllabic::Single)
                && ((first.syllabic.is_none() && right) || (second.syllabic.is_none() && left));
            if (right && left) || dashed_pair {
                result[head] = true;
                result[next] = true;
            }
        }
    }
    result
}

fn push_if_gapped(notes: &[ProjectedNote], groups: &mut Vec<Vec<usize>>, members: Vec<usize>) {
    if members.len() > 1
        && members
            .windows(2)
            .any(|pair| !touches(&notes[pair[0]], &notes[pair[1]]))
    {
        groups.push(members);
    }
}

/// Finds complete source words whose attacks have a performed gap. These
/// groups are eligible only for separate per-attack readings; they must never
/// be serialized as a syllable-split marker across the gap.
pub(crate) fn automatic_gapped_words(notes: &[ProjectedNote]) -> Vec<Vec<usize>> {
    let mut groups = Vec::new();

    // MusicXML and MuseScore provide explicit syllabic ownership. Require a
    // complete Begin/Middle/End sequence in one source row; a gap does not
    // weaken that evidence, but no blank, boundary, or unmarked tail is bridged.
    for head in 0..notes.len() {
        let Some(first) = source(&notes[head].lyric) else {
            continue;
        };
        if first.syllabic != Some(Syllabic::Begin) || candidate(&notes[head].lyric).is_none() {
            continue;
        }
        let mut members = vec![head];
        let mut complete = false;
        for next in head + 1..notes.len() {
            let Some(previous_source) = source(&notes[next - 1].lyric) else {
                break;
            };
            let Some(current_source) = source(&notes[next].lyric) else {
                break;
            };
            if !same_source_row(previous_source, current_source)
                || ends_source_phrase(&notes[next - 1].lyric)
                || candidate(&notes[next].lyric).is_none()
            {
                break;
            }
            match current_source.syllabic {
                Some(Syllabic::Middle) => members.push(next),
                Some(Syllabic::End) => {
                    members.push(next);
                    complete = true;
                    break;
                }
                _ => break,
            }
        }
        if complete {
            push_if_gapped(notes, &mut groups, members);
        }
    }

    for members in encoded_word_groups(notes) {
        push_if_gapped(notes, &mut groups, members);
    }
    groups
}

/// A karaoke stream can delimit words with whitespace rather than dashes.
/// Never promote a partial run around a manual hint to a different word.
pub(super) fn encoded_word_groups(notes: &[ProjectedNote]) -> Vec<Vec<usize>> {
    let mut groups = Vec::new();
    let marked_stream = has_encoded_word_spacing(notes);
    let mut head = 0;
    while head < notes.len() {
        let mut end = head + 1;
        while end < notes.len() && encoded_word_continues(&notes[end - 1].lyric, &notes[end].lyric)
        {
            end += 1;
        }
        // Some MIDI lyric streams delimit every word with trailing spaces
        // and have no line control. Require both written edges in that case.
        let delimited = head > 0
            && encoded_lyric(&notes[head - 1].lyric).is_some_and(|previous| {
                previous.raw.ends_with(char::is_whitespace)
                    && encoded_lyric(&notes[head].lyric)
                        .is_some_and(|first| same_source_row(previous, first))
            })
            && encoded_lyric(&notes[end - 1].lyric)
                .is_some_and(|last| last.raw.ends_with(char::is_whitespace));
        let complete_candidates = (head..end).all(|i| candidate(&notes[i].lyric).is_some());
        let standalone = (head..end).all(|i| standalone_word(&notes[i].lyric));
        // A marked karaoke row can attest a contiguous fragment run such as
        // hel- / lo even when one encoded syllable is not standalone.
        if end - head > 1 && complete_candidates && (marked_stream || (delimited && standalone)) {
            groups.push((head..end).collect());
        }
        head = end;
    }
    groups
}

fn words_impl(notes: &[ProjectedNote], allow_unmarked_tail: bool) -> Vec<Vec<usize>> {
    let mut result = Vec::new();
    for head in 0..notes.len() {
        if candidate(&notes[head].lyric).is_none()
            || binding(&notes[head].lyric) != Some((false, true))
        {
            continue;
        }
        let mut members = vec![head];
        let mut current = head;
        loop {
            if raw_text(&notes[current].lyric).is_none_or(ends_phrase) {
                break;
            }
            let Some(next) = next_attack(notes, current) else {
                break;
            };
            if candidate(&notes[next].lyric).is_none() {
                break;
            }
            if !source(&notes[current].lyric)
                .zip(source(&notes[next].lyric))
                .is_some_and(|(left, right)| same_source_row(left, right))
            {
                break;
            }
            match binding(&notes[next].lyric) {
                Some((true, continues)) => {
                    members.push(next);
                    if !continues {
                        result.push(members);
                        break;
                    }
                    current = next;
                }
                Some((false, false))
                    if allow_unmarked_tail
                        && same_recovery_domain(&notes[head], &notes[next])
                        && members
                            .iter()
                            .all(|&member| same_recovery_domain(&notes[head], &notes[member]))
                        && source(&notes[next].lyric)
                            .is_some_and(|lyric| lyric.syllabic.is_none())
                        && source(&notes[current].lyric).is_some_and(|lyric| {
                            matches!(lyric.syllabic, Some(Syllabic::Begin | Syllabic::Middle))
                        }) =>
                {
                    if !ends_source_phrase(&notes[next].lyric)
                        && next_attack(notes, next).is_some_and(|after| {
                            same_recovery_domain(&notes[head], &notes[after])
                                && binding(&notes[after].lyric).is_some_and(|(left, _)| left)
                        })
                    {
                        // The unmarked token is inside a still-bound fragment run,
                        // so it is not safe to treat it as the terminal syllable.
                        break;
                    }
                    // Some score writers emit an explicit Begin but omit the
                    // matching End on the touching tail. The Begin is still
                    // source evidence that the word continues; automatic
                    // routing may recover that terminal fragment without
                    // changing the source lyric objects themselves.
                    members.push(next);
                    let key = preferred_joined_key(
                        notes,
                        &members,
                        crate::engine::language::known_lexeme,
                    );
                    if crate::engine::language::known_lexeme(&key) {
                        result.push(members);
                    }
                    break;
                }
                _ => break,
            }
        }
    }
    result
}

/// Complete bilateral Begin/Middle/End (or bilateral dashes), same source row.
/// Callers isolate score voice and repeat domains before entering this function.
pub(crate) fn words(notes: &[ProjectedNote]) -> Vec<Vec<usize>> {
    words_impl(notes, false)
}

/// Local routing and French rendering share attested repairs. Remote
/// pronunciation still requires the stricter source bindings in `words`.
pub(crate) fn automatic_words(notes: &[ProjectedNote]) -> Vec<Vec<usize>> {
    let mut groups = words_impl(notes, true);
    groups.extend(recovered_french_words(notes));
    for members in encoded_word_groups(notes) {
        if members
            .windows(2)
            .all(|w| touches(&notes[w[0]], &notes[w[1]]))
            && members.iter().all(|&i| standalone_word(&notes[i].lyric))
            && super::english::contains_lexeme(&joined_key(notes, &members))
        {
            groups.push(members);
        }
    }
    groups.sort_by_key(|members| members[0]);
    groups
}

/// A malformed Middle/End pair is locally recoverable only after an
/// independent preceding word and when the complete spelling is attested.
/// This evidence is not sufficient for transfer to a provider.
pub(crate) fn recovered_french_words(notes: &[ProjectedNote]) -> Vec<Vec<usize>> {
    let mut groups = Vec::new();
    for head in 1..notes.len() {
        let Some(first) = source(&notes[head].lyric) else {
            continue;
        };
        if first.syllabic != Some(Syllabic::Middle) || ends_source_phrase(&notes[head].lyric) {
            continue;
        }
        let mut previous = head - 1;
        while notes[previous].lyric.continues_previous_note() {
            if previous == 0
                || !touches(&notes[previous - 1], &notes[previous])
                || !same_recovery_domain(&notes[head], &notes[previous])
            {
                break;
            }
            previous -= 1;
        }
        if !standalone_word(&notes[previous].lyric)
            || !touches(&notes[head - 1], &notes[head])
            || !same_recovery_domain(&notes[previous], &notes[head])
            || !source(&notes[previous].lyric)
                .is_some_and(|previous| same_source_row(previous, first))
            || candidate(&notes[head].lyric).is_none()
        {
            continue;
        }
        let Some(tail) = next_attack(notes, head) else {
            continue;
        };
        if !source(&notes[tail].lyric).is_some_and(|last| {
            last.syllabic == Some(Syllabic::End) && same_source_row(first, last)
        }) || !same_recovery_domain(&notes[head], &notes[tail])
            || candidate(&notes[tail].lyric).is_none()
            || raw_text(&notes[tail].lyric).is_some_and(|t| {
                t.trim_start()
                    .starts_with([',', '.', ';', ':', '!', '?', '…'])
            })
            || (head + 1..tail).any(|i| !same_recovery_domain(&notes[head], &notes[i]))
        {
            continue;
        }
        let members = vec![head, tail];
        if super::french::lexical(&joined_key(notes, &members)).is_some() {
            groups.push(members);
        }
    }
    groups
}

pub(crate) fn joined_key(notes: &[ProjectedNote], members: &[usize]) -> String {
    members
        .iter()
        .map(|&index| normalize(raw_text(&notes[index].lyric).unwrap_or_default()))
        .collect()
}

fn hyphenated_joined_key(notes: &[ProjectedNote], members: &[usize]) -> Option<String> {
    (members.len() > 1).then(|| {
        members
            .iter()
            .map(|&index| normalize(raw_text(&notes[index].lyric).unwrap_or_default()))
            .collect::<Vec<_>>()
            .join("-")
    })
}

fn overlapped_joined_key(notes: &[ProjectedNote], members: &[usize]) -> Option<String> {
    let mut parts = members
        .iter()
        .map(|&index| normalize(raw_text(&notes[index].lyric).unwrap_or_default()));
    let mut result = parts.next()?;
    let plain = joined_key(notes, members);
    for part in parts {
        let left: Vec<char> = result.chars().collect();
        let right: Vec<char> = part.chars().collect();
        let max_overlap = left.len().min(right.len()).min(2);
        let overlap = (1..=max_overlap)
            .rev()
            .find(|&size| left[left.len() - size..] == right[..size])
            .unwrap_or(0);
        result.extend(right.into_iter().skip(overlap));
    }
    (result != plain).then_some(result)
}

/// Prefer the literal source-fragment concatenation. Only if it has no known
/// reading may a hyphenated compound spelling or an overlapping-boundary
/// spelling be used for lookup, e.g. source fragments `suis` + `moi` can
/// resolve to `suis-moi`, while `Beat` + `tles` can resolve to `beatles`.
/// This is a lookup key recovery only; raw source lyrics and note identities
/// remain unchanged.
pub(crate) fn preferred_joined_key(
    notes: &[ProjectedNote],
    members: &[usize],
    known: impl Fn(&str) -> bool,
) -> String {
    let plain = joined_key(notes, members);
    if known(&plain) {
        return plain;
    }
    if let Some(hyphenated) =
        hyphenated_joined_key(notes, members).filter(|candidate| known(candidate))
    {
        return hyphenated;
    }
    overlapped_joined_key(notes, members)
        .filter(|candidate| known(candidate))
        .unwrap_or(plain)
}

pub(crate) fn vowel_count(hint: &str) -> usize {
    hint.split_whitespace()
        .filter(|phone| {
            matches!(
                *phone,
                "fr/ah"
                    | "fr/eh"
                    | "fr/ae"
                    | "fr/ee"
                    | "fr/oe"
                    | "fr/ih"
                    | "fr/oh"
                    | "fr/oo"
                    | "fr/ou"
                    | "fr/uh"
                    | "fr/en"
                    | "fr/in"
                    | "fr/on"
                    | "en/aa"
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
            )
        })
        .count()
}

pub(super) fn pronounce(note: &mut ProjectedNote, text: &str, hint: &str) {
    if let ProjectedLyric::Source(source) = &note.lyric {
        note.lyric = ProjectedLyric::Pronounced {
            source: source.clone(),
            text: text.into(),
            phonemes: hint.into(),
        };
    }
}

pub(super) fn pronounce_word(
    notes: &mut [ProjectedNote],
    members: &[usize],
    key: &str,
    hint: &str,
) {
    let Some((&head, tail)) = members.split_first() else {
        return;
    };
    pronounce(&mut notes[head], key, hint);
    for &index in tail {
        if let ProjectedLyric::Source(source) = &notes[index].lyric {
            notes[index].lyric = ProjectedLyric::PronouncedSplit {
                source: source.clone(),
            };
        }
    }
}

/// Overlay validated provider readings only on complete source words. The
/// caller supplies the original notes and the locally established language
/// ownership; local results remain intact for every rejected phrase.
pub(super) fn apply_provider_readings(
    notes: &mut [ProjectedNote],
    original: &[ProjectedNote],
    note_ids: &[String],
    eligible: &[bool],
    language: &'static str,
    predictor: &dyn crate::engine::lectura::LiaisonPredictor,
    local_diagnostics: &mut Vec<crate::engine::convert::Diagnostic>,
) -> Vec<crate::engine::convert::Diagnostic> {
    use crate::engine::convert::{Diagnostic, DiagnosticSeverity};
    use crate::engine::lectura::Failure;
    use crate::engine::syllable::touches;
    if !predictor.supports_pronunciations() {
        return Vec::new();
    }
    let mut groups = words(original);
    groups.extend(automatic_gapped_words(original));
    let fragments = fragments(original);
    let protected = super::written::protected(original);
    let mut by_head = std::collections::BTreeMap::new();
    let mut refused = std::collections::BTreeSet::new();
    let mut claimed = vec![false; original.len()];
    for members in groups {
        if members.iter().all(|&i| eligible[i] && !protected[i])
            && members
                .windows(2)
                .all(|p| p[1] == p[0] + 1 && touches(&original[p[0]], &original[p[1]]))
        {
            let key = joined_key(original, &members);
            let reading = lectura_spelling(&key);
            if reading
                .as_ref()
                .is_none_or(|word| !crate::engine::language::safe_for_lectura(word))
            {
                refused.insert(members[0]);
            }
            #[cfg(test)]
            if reading
                .as_ref()
                .is_none_or(|word| !crate::engine::language::safe_for_lectura(word))
            {
                crate::engine::lectura::test_metrics::record("context_spelling_refused");
            }
            if let Some(reading) =
                reading.filter(|word| crate::engine::language::safe_for_lectura(word))
            {
                for &index in &members {
                    claimed[index] = true;
                }
                by_head.insert(members[0], (members, reading));
            }
        }
    }
    for i in 0..original.len() {
        if eligible[i]
            && !protected[i]
            && !fragments[i]
            && standalone_word(&original[i].lyric)
            && !claimed[i]
        {
            if let Some(key) = candidate(&original[i].lyric) {
                let reading = lectura_spelling(&key);
                if reading
                    .as_ref()
                    .is_none_or(|word| !crate::engine::language::safe_for_lectura(word))
                {
                    refused.insert(i);
                }
                #[cfg(test)]
                if reading
                    .as_ref()
                    .is_none_or(|word| !crate::engine::language::safe_for_lectura(word))
                {
                    crate::engine::lectura::test_metrics::record("context_spelling_refused");
                }
                if let Some(reading) =
                    reading.filter(|word| crate::engine::language::safe_for_lectura(word))
                {
                    by_head.insert(i, (vec![i], reading));
                }
            }
        }
    }
    let groups: Vec<_> = by_head.into_values().collect();
    let mut superseded_ids = std::collections::HashSet::new();
    let mut diagnostics: Vec<_> = refused.into_iter().map(|i| Diagnostic {
        code: "LECTURA_CONTEXT_REFUSED".into(),
        severity: DiagnosticSeverity::Warning,
        message: "Local pronunciation retained because the source spelling cannot be safely sent to the selected language service.".into(),
        source_id: Some(note_ids[i].clone()),
    }).collect();
    let mut start = 0;
    while start < groups.len() {
        let mut end = start + 1;
        while end < groups.len() && end - start < crate::engine::lectura::MAX_TOKENS {
            let left = *groups[end - 1].0.last().unwrap();
            let right = groups[end].0[0];
            let left_source = source(&original[left].lyric);
            let right_source = source(&original[right].lyric);
            let same_row = left_source.zip(right_source).is_some_and(|(l, r)| {
                same_source_row(l, r)
                    && (l.raw_bytes.is_empty() && r.raw_bytes.is_empty()
                        || l.raw.ends_with(char::is_whitespace)
                        || r.raw.starts_with(char::is_whitespace))
            });
            if right != left + 1
                || !touches(&original[left], &original[right])
                || !same_row
                || ends_source_phrase(&original[left].lyric)
            {
                break;
            }
            let candidate: Vec<_> = groups[start..=end]
                .iter()
                .map(|(_, key)| key.clone())
                .collect();
            if !crate::engine::lectura::reading_request_fits(
                &candidate,
                language,
                predictor.character_limit(),
            ) {
                break;
            }
            end += 1;
        }
        let tokens: Vec<_> = groups[start..end]
            .iter()
            .map(|(_, key)| key.clone())
            .collect();
        #[cfg(test)]
        crate::engine::lectura::test_metrics::add(
            if language == "fr" {
                "fr_candidate_words"
            } else {
                "en_candidate_words"
            },
            tokens.len(),
        );
        let result = if !crate::engine::lectura::reading_request_fits(
            &tokens,
            language,
            predictor.character_limit(),
        ) {
            Err(Failure::Limit)
        } else if crate::pronunciation::check_work().is_err() {
            Err(Failure::Unavailable)
        } else {
            predictor.predict_pronunciations(&tokens, language)
        };
        match result {
            Ok(hints) if hints.len() == tokens.len() => {
                for ((members, key), hint) in groups[start..end].iter().zip(hints) {
                    if (language == "fr" && !super::written::full_reading_allowed(key, &hint))
                        || (language == "en"
                            && !super::written_data::full_english_allowed(key, &hint))
                        || vowel_count(&hint) != members.len()
                        || !hint
                            .split_whitespace()
                            .all(|p| p.starts_with(if language == "fr" { "fr/" } else { "en/" }))
                    {
                        #[cfg(test)]
                        crate::engine::lectura::test_metrics::record(
                            "note_layout_or_hint_rejected",
                        );
                        diagnostics.push(Diagnostic {
                            code: if language == "fr" {
                                crate::engine::lectura::FRENCH_WORD_FALLBACK
                            } else {
                                crate::engine::lectura::ENGLISH_WORD_FALLBACK
                            }.into(),
                            severity: DiagnosticSeverity::Warning,
                            message: if hint.is_empty() {
                                "Lectura did not provide a usable phonetic reading. The existing note text and pronunciation were retained."
                            } else {
                                "The Lectura reading does not fit the sung syllables. The existing note text and pronunciation were retained."
                            }.into(),
                            source_id: Some(note_ids[members[0]].clone()),
                        });
                        continue;
                    }
                    #[cfg(test)]
                    crate::engine::lectura::test_metrics::add("accepted_words", 1);
                    for &i in members {
                        notes[i].lyric = original[i].lyric.clone();
                    }
                    pronounce_word(notes, members, key, &hint);
                    for &index in members {
                        superseded_ids.insert(note_ids[index].as_str());
                    }
                }
            }
            failure => {
                #[cfg(test)]
                if failure.is_ok() {
                    crate::engine::lectura::test_metrics::record("note_layout_or_hint_rejected");
                }
                let error = failure.err().unwrap_or(Failure::InvalidResponse);
                diagnostics.push(Diagnostic {
                    code: if error == Failure::Limit && language == "fr" {
                        crate::engine::lectura::PHRASE_LIMIT
                    } else if error == Failure::Limit {
                        crate::engine::lectura::ENGLISH_PHRASE_LIMIT
                    } else if language == "fr" {
                        crate::engine::lectura::LOOKUP_FAILED
                    } else {
                        crate::engine::lectura::ENGLISH_LOOKUP_FAILED
                    }
                    .into(),
                    severity: DiagnosticSeverity::Warning,
                    message: if language == "fr" {
                        error.message()
                    } else {
                        error.english_message()
                    },
                    source_id: Some(note_ids[groups[start].0[0]].clone()),
                });
            }
        }
        start = end;
    }
    local_diagnostics.retain(|d: &Diagnostic| {
        let superseded = if language == "fr" {
            d.code == super::french::UNSUPPORTED
        } else {
            matches!(
                d.code.as_str(),
                super::english::UNSUPPORTED
                    | super::english::AMBIGUOUS
                    | super::english::VOWEL_MISMATCH
            )
        };
        !superseded
            || !d
                .source_id
                .as_deref()
                .is_some_and(|id| superseded_ids.contains(id))
    });
    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::midi::{LineBreak, Syllabic};

    #[test]
    fn numbered_lyric_prefixes_are_removed_only_from_lectura_input() {
        assert_eq!(lectura_spelling("1.4.ce").as_deref(), Some("ce"));
        assert_eq!(lectura_spelling("2.demain").as_deref(), Some("demain"));
        assert_eq!(lectura_spelling("3.c'est").as_deref(), Some("c'est"));
        assert_eq!(lectura_spelling("1.4.").as_deref(), None);
        assert_eq!(lectura_spelling("word.2").as_deref(), None);
    }

    #[test]
    fn provider_keeps_valid_words_when_neighbor_layout_fails() {
        use crate::engine::convert::{Diagnostic, DiagnosticSeverity};
        use crate::engine::lectura::{Failure, Label, LiaisonPredictor};
        struct Mixed;
        impl LiaisonPredictor for Mixed {
            fn supports_pronunciations(&self) -> bool {
                true
            }
            fn predict(&self, _: &[String]) -> Result<Vec<Label>, Failure> {
                Err(Failure::Unavailable)
            }
            fn predict_pronunciations(
                &self,
                words: &[String],
                _: &'static str,
            ) -> Result<Vec<String>, Failure> {
                assert_eq!(words, ["one", "two"]);
                Ok(vec!["en/w en/ah".into(), "en/t en/uw en/ah".into()])
            }
        }
        let notes = vec![
            source_note(0, "one", Some(Syllabic::Single)),
            source_note(480, "two", Some(Syllabic::Single)),
        ];
        let mut output = notes.clone();
        let mut local = vec![Diagnostic {
            code: super::super::english::AMBIGUOUS.into(),
            severity: DiagnosticSeverity::Warning,
            message: String::new(),
            source_id: Some("two".into()),
        }];
        let warnings = apply_provider_readings(
            &mut output,
            &notes,
            &["one".into(), "two".into()],
            &[true; 2],
            "en",
            &Mixed,
            &mut local,
        );
        assert!(matches!(output[0].lyric, ProjectedLyric::Pronounced { .. }));
        assert_eq!(output[1], notes[1]);
        assert_eq!(local.len(), 1);
        assert_eq!(warnings.len(), 1);
        assert_eq!(
            warnings[0].code,
            crate::engine::lectura::ENGLISH_WORD_FALLBACK
        );
        assert_eq!(warnings[0].source_id.as_deref(), Some("two"));
    }

    #[test]
    fn two_provider_vowels_do_not_replace_three_sung_attacks() {
        use crate::engine::lectura::{Failure, Label, LiaisonPredictor};
        struct Spoken;
        impl LiaisonPredictor for Spoken {
            fn supports_pronunciations(&self) -> bool {
                true
            }
            fn predict(&self, _: &[String]) -> Result<Vec<Label>, Failure> {
                Err(Failure::Unavailable)
            }
            fn predict_pronunciations(
                &self,
                _: &[String],
                _: &'static str,
            ) -> Result<Vec<String>, Failure> {
                Ok(vec!["fr/p fr/r fr/in fr/s fr/ae fr/s".into()])
            }
        }
        let notes = vec![
            source_note(0, "prin", Some(Syllabic::Begin)),
            source_note(480, "ces", Some(Syllabic::Middle)),
            source_note(960, "se", Some(Syllabic::End)),
        ];
        let mut output = notes.clone();
        pronounce_word(
            &mut output,
            &[0, 1, 2],
            "princesse",
            "fr/p fr/r fr/in fr/s fr/ae fr/s fr/ee",
        );
        let expected = output.clone();
        let warnings = apply_provider_readings(
            &mut output,
            &notes,
            &["a".into(), "b".into(), "c".into()],
            &[true; 3],
            "fr",
            &Spoken,
            &mut vec![],
        );
        assert_eq!(output, expected);
        assert_eq!(
            warnings[0].code,
            crate::engine::lectura::FRENCH_WORD_FALLBACK
        );
    }

    #[test]
    fn provider_chunks_at_effective_limit_and_clears_only_replaced_warnings() {
        use crate::engine::convert::{Diagnostic, DiagnosticSeverity};
        use crate::engine::lectura::{Failure, Label, LiaisonPredictor};
        use std::sync::Mutex;
        struct Predictor(Mutex<Vec<Vec<String>>>);
        impl LiaisonPredictor for Predictor {
            fn supports_pronunciations(&self) -> bool {
                true
            }
            fn character_limit(&self) -> usize {
                7
            }
            fn predict(&self, _: &[String]) -> Result<Vec<Label>, Failure> {
                Err(Failure::Unavailable)
            }
            fn predict_pronunciations(
                &self,
                words: &[String],
                _: &'static str,
            ) -> Result<Vec<String>, Failure> {
                self.0.lock().unwrap().push(words.to_vec());
                Ok(vec!["en/m en/ah".into(); words.len()])
            }
        }
        let notes: Vec<_> = ["one", "two", "six"]
            .iter()
            .enumerate()
            .map(|(i, word)| source_note(i as u32 * 480, word, Some(Syllabic::Single)))
            .collect();
        let mut output = notes.clone();
        let ids = vec!["a".into(), "b".into(), "c".into()];
        let mut diagnostics: Vec<_> = ["a", "b", "c", "other"]
            .iter()
            .map(|id| Diagnostic {
                code: super::super::english::UNSUPPORTED.into(),
                severity: DiagnosticSeverity::Warning,
                message: String::new(),
                source_id: Some((*id).into()),
            })
            .collect();
        for (code, id) in [
            (super::super::english::AMBIGUOUS, "a"),
            (super::super::english::VOWEL_MISMATCH, "b"),
            (super::super::english::AMBIGUOUS, "other"),
            (super::super::english::VOWEL_MISMATCH, "other"),
            ("UNRELATED_DIAGNOSTIC", "a"),
        ] {
            diagnostics.push(Diagnostic {
                code: code.into(),
                severity: DiagnosticSeverity::Warning,
                message: String::new(),
                source_id: Some(id.into()),
            });
        }
        let predictor = Predictor(Mutex::new(Vec::new()));
        apply_provider_readings(
            &mut output,
            &notes,
            &ids,
            &[true; 3],
            "en",
            &predictor,
            &mut diagnostics,
        );
        assert_eq!(
            *predictor.0.lock().unwrap(),
            vec![vec!["one", "two"], vec!["six"]]
        );
        assert_eq!(diagnostics.len(), 4);
        assert!(diagnostics
            .iter()
            .any(|d| d.code == "UNRELATED_DIAGNOSTIC" && d.source_id.as_deref() == Some("a")));
        assert_eq!(
            diagnostics
                .iter()
                .filter(|d| d.source_id.as_deref() == Some("other"))
                .count(),
            3
        );
    }

    #[test]
    fn english_provider_splits_at_the_word_limit() {
        use crate::engine::lectura::{Failure, LiaisonPredictor, MAX_TOKENS};
        use std::sync::Mutex;
        struct Predictor(Mutex<Vec<Vec<String>>>);
        impl LiaisonPredictor for Predictor {
            fn supports_pronunciations(&self) -> bool {
                true
            }
            fn character_limit(&self) -> usize {
                usize::MAX
            }
            fn predict(&self, _: &[String]) -> Result<Vec<crate::engine::lectura::Label>, Failure> {
                unreachable!("English pronunciation does not request liaison labels")
            }
            fn predict_pronunciations(
                &self,
                words: &[String],
                _: &'static str,
            ) -> Result<Vec<String>, Failure> {
                self.0.lock().unwrap().push(words.to_vec());
                Ok(vec!["en/m en/ah".into(); words.len()])
            }
        }
        let notes: Vec<_> = (0..=MAX_TOKENS)
            .map(|index| source_note(index as u32 * 480, "one", Some(Syllabic::Single)))
            .collect();
        let ids: Vec<_> = (0..notes.len()).map(|index| index.to_string()).collect();
        let mut output = notes.clone();
        let predictor = Predictor(Mutex::new(Vec::new()));
        apply_provider_readings(
            &mut output,
            &notes,
            &ids,
            &vec![true; notes.len()],
            "en",
            &predictor,
            &mut Vec::new(),
        );
        let chunks = predictor.0.lock().unwrap();
        assert_eq!(
            chunks.iter().map(Vec::len).collect::<Vec<_>>(),
            vec![MAX_TOKENS, 1]
        );
        assert!(chunks.iter().all(|chunk| chunk.len() <= MAX_TOKENS));
    }

    #[test]
    fn refused_language_spelling_warns_without_transferring() {
        use crate::engine::lectura::{Failure, Label, LiaisonPredictor};
        struct Never;
        impl LiaisonPredictor for Never {
            fn supports_pronunciations(&self) -> bool {
                true
            }
            fn predict(&self, _: &[String]) -> Result<Vec<Label>, Failure> {
                panic!("unexpected lookup")
            }
            fn predict_pronunciations(
                &self,
                _: &[String],
                _: &'static str,
            ) -> Result<Vec<String>, Failure> {
                panic!("unexpected transfer")
            }
        }
        let notes = vec![source_note(0, "Liebe", Some(Syllabic::Single))];
        let mut output = notes.clone();
        let warnings = apply_provider_readings(
            &mut output,
            &notes,
            &["id".into()],
            &[true],
            "en",
            &Never,
            &mut Vec::new(),
        );
        assert_eq!(output, notes);
        assert_eq!(warnings[0].code, "LECTURA_CONTEXT_REFUSED");
        assert_eq!(warnings[0].source_id.as_deref(), Some("id"));
    }

    fn source_note(onset: u32, text: &str, syllabic: Option<Syllabic>) -> ProjectedNote {
        let mut lyric = Lyric::text(onset.to_string(), text.into());
        lyric.syllabic = syllabic;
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
    fn automatic_words_can_recover_explicit_begin_with_unmarked_tail() {
        let notes = [
            source_note(0, "At", Some(Syllabic::Begin)),
            source_note(480, "tlas", None),
        ];
        assert!(words(&notes).is_empty());
        assert_eq!(automatic_words(&notes), vec![vec![0, 1]]);
    }

    #[test]
    fn unrelated_verse_fragment_does_not_block_recovered_tail() {
        let mut notes = [
            source_note(0, "At", Some(Syllabic::Begin)),
            source_note(480, "tlas", None),
            source_note(960, "s", Some(Syllabic::End)),
        ];
        if let ProjectedLyric::Source(lyric) = &mut notes[2].lyric {
            lyric.verse = 2;
        }
        assert_eq!(automatic_words(&notes), vec![vec![0, 1]]);
    }

    #[test]
    fn middle_end_recovery_follows_a_touching_proven_hold() {
        let mut hold = source_note(480, "unused", None);
        hold.lyric = ProjectedLyric::Extension;
        let mut notes = [
            source_note(0, "au", Some(Syllabic::Single)),
            hold,
            source_note(960, "ma", Some(Syllabic::Middle)),
            source_note(1440, "rais", Some(Syllabic::End)),
        ];
        assert_eq!(recovered_french_words(&notes), vec![vec![2, 3]]);
        notes[0].duration_ticks = 240;
        assert!(recovered_french_words(&notes).is_empty());
    }

    #[test]
    fn middle_end_recovery_respects_punctuation_inside_the_pair() {
        for (start, end) in [("ma,", "rais"), ("ma", ".rais")] {
            let notes = [
                source_note(0, "au", Some(Syllabic::Single)),
                source_note(480, start, Some(Syllabic::Middle)),
                source_note(960, end, Some(Syllabic::End)),
            ];
            assert!(recovered_french_words(&notes).is_empty());
        }
    }

    #[test]
    fn recovered_unmarked_tail_never_transfers_as_a_word() {
        use crate::engine::lectura::{Failure, Label, LiaisonPredictor};
        struct Never;
        impl LiaisonPredictor for Never {
            fn supports_pronunciations(&self) -> bool {
                true
            }
            fn predict(&self, _: &[String]) -> Result<Vec<Label>, Failure> {
                panic!("unexpected lookup")
            }
            fn predict_pronunciations(
                &self,
                _: &[String],
                _: &'static str,
            ) -> Result<Vec<String>, Failure> {
                panic!("recovered fragments must not be sent")
            }
        }
        let notes = vec![
            source_note(0, "prin", Some(Syllabic::Begin)),
            source_note(480, "ces", Some(Syllabic::Middle)),
            source_note(960, "se,", None),
            source_note(1440, "autre", Some(Syllabic::End)),
        ];
        assert_eq!(automatic_words(&notes), vec![vec![0, 1, 2]]);
        let mut output = notes.clone();
        apply_provider_readings(
            &mut output,
            &notes,
            &["a".into(), "b".into(), "c".into(), "d".into()],
            &[true; 4],
            "fr",
            &Never,
            &mut vec![],
        );
    }

    #[test]
    fn automatic_words_do_not_stop_before_a_bound_fragment_tail() {
        let notes = [
            source_note(0, "At", Some(Syllabic::Begin)),
            source_note(480, "la", None),
            source_note(960, "s", Some(Syllabic::End)),
        ];
        assert!(automatic_words(&notes).is_empty());
    }

    #[test]
    fn unmarked_tail_requires_an_attested_complete_spelling() {
        let notes = [
            source_note(0, "zzqq", Some(Syllabic::Begin)),
            source_note(480, "xyz,", None),
        ];
        assert!(automatic_words(&notes).is_empty());
        assert!(fragments(&notes).iter().all(|fragment| *fragment));
    }

    #[test]
    fn overlap_spelling_is_only_used_when_literal_join_has_no_known_reading() {
        let notes = [
            source_note(0, "At", Some(Syllabic::Begin)),
            source_note(480, "tlas", Some(Syllabic::End)),
        ];
        assert_eq!(joined_key(&notes, &[0, 1]), "attlas");
        assert_eq!(
            preferred_joined_key(&notes, &[0, 1], |key| key == "atlas"),
            "atlas"
        );
        assert_eq!(
            preferred_joined_key(&notes, &[0, 1], |key| key == "attlas" || key == "atlas"),
            "attlas"
        );
    }

    #[test]
    fn encoded_karaoke_fragments_are_not_dictionary_words_even_across_a_gap() {
        let mut notes: Vec<_> = [("Li", "/Li"), ("ving", "ving"), ("with", " with")]
            .into_iter()
            .enumerate()
            .map(|(i, (text, raw))| {
                let mut lyric = Lyric::text(i.to_string(), text.into());
                lyric.raw = raw.into();
                lyric.raw_bytes = raw.as_bytes().to_vec();
                lyric.line_break = (i == 0).then_some(LineBreak::Line);
                ProjectedNote {
                    performance: None,
                    pronunciation_language: None,
                    source_evidence: None,
                    onset_ticks: i as u32 * 480,
                    duration_ticks: 240,
                    pitch: 60,
                    lyric: ProjectedLyric::Source(Box::new(lyric)),
                }
            })
            .collect();
        assert_eq!(fragments(&notes), [true, true, false]);
        let original = notes.clone();
        let diagnostics =
            super::super::english::apply(&mut notes, &["0".into(), "1".into(), "2".into()]);
        assert_eq!(notes[..2], original[..2]);
        assert_eq!(
            diagnostics
                .iter()
                .filter(|d| d.code == super::super::english::UNSUPPORTED)
                .count(),
            2
        );
        // A non-KAR score spelling the actual proper name Li has no such claim.
        for note in &mut notes {
            if let ProjectedLyric::Source(source) = &mut note.lyric {
                source.raw_bytes.clear();
            }
        }
        assert_eq!(fragments(&notes), [false, false, false]);
    }

    #[test]
    fn marked_karaoke_word_keeps_dashed_and_spaced_gapped_readings() {
        let mut notes = [source_note(0, "hel-", None), source_note(360, "lo", None)];
        notes[0].duration_ticks = 120;
        notes[1].duration_ticks = 120;
        for (index, raw, line_break) in [(0, "hel-", Some(LineBreak::Line)), (1, "lo ", None)] {
            let ProjectedLyric::Source(source) = &mut notes[index].lyric else {
                unreachable!()
            };
            source.raw = raw.into();
            source.raw_bytes = raw.as_bytes().to_vec();
            source.line_break = line_break;
        }

        assert_eq!(automatic_gapped_words(&notes), vec![vec![0, 1]]);
        let original_geometry: Vec<_> = notes
            .iter()
            .map(|note| (note.onset_ticks, note.duration_ticks, note.pitch))
            .collect();
        let diagnostics =
            super::super::english::apply_automatic(&mut notes, &["head".into(), "tail".into()]);

        assert!(notes
            .iter()
            .all(|note| matches!(&note.lyric, ProjectedLyric::Pronounced { .. })));
        for (note, expected_raw) in notes.iter().zip(["hel-", "lo "]) {
            let ProjectedLyric::Pronounced { source, .. } = &note.lyric else {
                unreachable!()
            };
            assert_eq!(source.raw, expected_raw);
            assert_eq!(source.raw_bytes.as_slice(), expected_raw.as_bytes());
        }
        assert_eq!(
            notes
                .iter()
                .map(|note| (note.onset_ticks, note.duration_ticks, note.pitch))
                .collect::<Vec<_>>(),
            original_geometry
        );
        assert_eq!(diagnostics.len(), 2);
        assert!(diagnostics
            .iter()
            .all(|diagnostic| diagnostic.code == super::super::english::APPLIED));
    }
}
