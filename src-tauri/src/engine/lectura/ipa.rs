//! Strict IPA to the pinned OpenUtau DiffSinger alphabets. Unknown symbols
//! invalidate the entire reading rather than silently dropping a phone.

const FRENCH: &[(&str, &str, bool)] = &[
    ("ɛ̃", "in", true),
    ("ɑ̃", "en", true),
    ("ɔ̃", "on", true),
    ("i", "ih", true),
    ("y", "uh", true),
    ("u", "ou", true),
    ("e", "eh", true),
    ("ɛ", "ae", true),
    ("ə", "ee", true),
    ("ø", "ee", true),
    ("œ", "oe", true),
    ("o", "oh", true),
    ("ɔ", "oo", true),
    ("a", "ah", true),
    ("ɑ", "ah", true),
    ("p", "p", false),
    ("b", "b", false),
    ("t", "t", false),
    ("d", "d", false),
    ("k", "k", false),
    ("ɡ", "g", false),
    ("g", "g", false),
    ("f", "f", false),
    ("v", "v", false),
    ("s", "s", false),
    ("z", "z", false),
    ("ʃ", "sh", false),
    ("ʒ", "j", false),
    ("m", "m", false),
    ("n", "n", false),
    ("l", "l", false),
    ("ʁ", "r", false),
    ("r", "r", false),
    ("j", "y", false),
    ("w", "w", false),
    ("ɥ", "uy", false),
];

const ENGLISH: &[(&str, &str, bool)] = &[
    ("tʃ", "ch", false),
    ("dʒ", "jh", false),
    ("eɪ", "ey", true),
    ("aɪ", "ay", true),
    ("ɔɪ", "oy", true),
    ("aʊ", "aw", true),
    ("oʊ", "ow", true),
    ("əʊ", "ow", true),
    ("ɝ", "er", true),
    ("ɚ", "er", true),
    ("æ", "ae", true),
    ("ɛ", "eh", true),
    ("ɪ", "ih", true),
    ("i", "iy", true),
    ("ɑ", "aa", true),
    ("ɔ", "ao", true),
    ("ʌ", "ah", true),
    ("ə", "ah", true),
    ("ʊ", "uh", true),
    ("u", "uw", true),
    ("p", "p", false),
    ("b", "b", false),
    ("t", "t", false),
    ("d", "d", false),
    ("k", "k", false),
    ("ɡ", "g", false),
    ("g", "g", false),
    ("f", "f", false),
    ("v", "v", false),
    ("θ", "th", false),
    ("ð", "dh", false),
    ("s", "s", false),
    ("z", "z", false),
    ("ʃ", "sh", false),
    ("ʒ", "zh", false),
    ("h", "hh", false),
    ("m", "m", false),
    ("n", "n", false),
    ("ŋ", "ng", false),
    ("l", "l", false),
    ("ɹ", "r", false),
    ("r", "r", false),
    ("j", "y", false),
    ("w", "w", false),
];

pub(super) fn to_hint(mut phone: &str, language: &str) -> Option<String> {
    let symbols = match language {
        "fr" => FRENCH,
        "en" => ENGLISH,
        _ => return None,
    };
    let mut hints = Vec::new();
    let mut has_vowel = false;
    while !phone.is_empty() {
        let ch = phone.chars().next()?;
        // These mark stress, syllables or duration, not separate phones.
        if matches!(ch, '.' | 'ˈ' | 'ˌ' | 'ː') {
            phone = &phone[ch.len_utf8()..];
            continue;
        }
        let &(ipa, symbol, vowel) = symbols.iter().find(|(ipa, _, _)| phone.starts_with(ipa))?;
        has_vowel |= vowel;
        hints.push(format!("{language}/{symbol}"));
        phone = &phone[ipa.len()..];
    }
    has_vowel.then(|| hints.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_syllables_and_english_diphthongs() {
        assert_eq!(
            to_hint("a.ʁiv", "fr").as_deref(),
            Some("fr/ah fr/r fr/ih fr/v")
        );
        assert_eq!(
            to_hint("əˈɹaɪvd", "en").as_deref(),
            Some("en/ah en/r en/ay en/v en/d")
        );
        assert_eq!(
            to_hint("ʃɑ̃.sɔ̃", "fr").as_deref(),
            Some("fr/sh fr/en fr/s fr/on")
        );
    }

    #[test]
    fn rejects_unknown_or_vowelless_readings() {
        assert_eq!(to_hint("ɥit", "fr").as_deref(), Some("fr/uy fr/ih fr/t"));
        // The qualified inventory merges /œ̃/ with /ɛ̃/ as fr/in. Keep
        // the distinction when a provider explicitly supplies /œ̃/.
        for phone in ["", "str", "a?", "ã", "a‿", "a b", "œ̃"] {
            assert!(to_hint(phone, "fr").is_none(), "{phone}");
        }
        assert!(to_hint("ɲ", "en").is_none());
    }
}
