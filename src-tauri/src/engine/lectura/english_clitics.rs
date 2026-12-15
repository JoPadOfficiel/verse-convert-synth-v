use super::{alignment_chars, Failure, ReadWord};

/// Fold a provider's two clitic segments into one source word. Other words
/// remain untouched for the normal pronunciation validator.
pub(super) fn align(
    phrase: &str,
    tokens: &[String],
    words: Vec<ReadWord>,
) -> Result<Vec<ReadWord>, Failure> {
    let source: Vec<char> = phrase.chars().collect();
    if tokens.join(" ") != phrase {
        return Err(Failure::InvalidResponse);
    }
    let mut segments = words.into_iter();
    let mut result = Vec::with_capacity(tokens.len());
    let mut start = 0usize;
    for token in tokens {
        let end = start
            .checked_add(token.chars().count())
            .ok_or(Failure::InvalidResponse)?;
        let first = segments.next().ok_or(Failure::InvalidResponse)?;
        if first.jonction != "clitique" {
            result.push(first);
        } else {
            let second = segments.next().ok_or(Failure::InvalidResponse)?;
            let split = first.fin;
            if first.debut != start
                || split <= start
                || split >= end
                || second.debut != split
                || second.fin != end
                || second.jonction != "espace"
            {
                return Err(Failure::InvalidResponse);
            }
            let stem: String = source[start..split].iter().collect();
            let suffix: String = source[split..end].iter().collect();
            let suffix_normalized: String = alignment_chars(&suffix).into_iter().collect();
            if !stem.chars().all(char::is_alphabetic)
                || !matches!(
                    suffix_normalized.as_str(),
                    "n't" | "'m" | "'s" | "'re" | "'ve" | "'ll" | "'d"
                )
                || alignment_chars(&first.forme) != alignment_chars(&stem)
                || alignment_chars(&second.forme) != alignment_chars(&suffix)
            {
                return Err(Failure::InvalidResponse);
            }
            let head = first.phone_mot.as_deref().ok_or(Failure::InvalidResponse)?;
            let tail = second
                .phone_mot
                .as_deref()
                .ok_or(Failure::InvalidResponse)?;
            if head.is_empty() || head.contains('‿') {
                return Err(Failure::InvalidResponse);
            }
            let tail = if suffix_normalized == "n't" && tail == "n‿t" {
                "nt"
            } else {
                tail.strip_prefix('‿').ok_or(Failure::InvalidResponse)?
            };
            let justified = match suffix_normalized.as_str() {
                "n't" => tail == "nt",
                "'m" => tail == "m",
                "'s" => matches!(tail, "s" | "z" | "ɪz" | "əz"),
                "'re" => matches!(tail, "r" | "ɹ" | "ɚ" | "ɝ" | "əɹ" | "ə"),
                "'ve" => tail == "v",
                "'ll" => tail == "l",
                "'d" => matches!(tail, "d" | "əd" | "ɪd"),
                _ => false,
            };
            if !justified {
                return Err(Failure::InvalidResponse);
            }
            result.push(ReadWord {
                forme: token.clone(),
                debut: start,
                fin: end,
                jonction: "espace".into(),
                phone: None,
                phone_mot: Some(format!("{head}{tail}")),
            });
        }
        start = end.checked_add(1).ok_or(Failure::InvalidResponse)?;
    }
    if segments.next().is_some() {
        return Err(Failure::InvalidResponse);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(forme: &str, debut: usize, fin: usize, jonction: &str, phone: &str) -> ReadWord {
        ReadWord {
            forme: forme.into(),
            debut,
            fin,
            jonction: jonction.into(),
            phone: None,
            phone_mot: Some(phone.into()),
        }
    }

    #[test]
    fn folds_only_exact_clitics() {
        for (token, stem, suffix, head, tail, expected) in [
            ("don't", "do", "n't", "ˈdoʊ", "n‿t", "ˈdoʊnt"),
            ("I'm", "I", "'m", "aɪ", "‿m", "aɪm"),
            ("she's", "she", "'s", "ˈʃi", "‿z", "ˈʃiz"),
            ("she’s", "she", "’s", "ˈʃi", "‿z", "ˈʃiz"),
        ] {
            let split = stem.chars().count();
            let words = vec![
                word(stem, 0, split, "clitique", head),
                word(suffix, split, token.chars().count(), "espace", tail),
            ];
            let aligned = align(token, &[token.into()], words).unwrap();
            assert_eq!(aligned[0].phone_mot.as_deref(), Some(expected));
        }
    }

    #[test]
    fn rejects_wrong_boundaries_markers_and_join_types() {
        for (split, junction, tail) in [
            (1, "espace", "‿m"),
            (1, "colle", "‿m"),
            (2, "clitique", "‿m"),
            (1, "clitique", "m"),
            (1, "clitique", "‿‿m"),
        ] {
            let words = vec![
                word("I", 0, split, junction, "aɪ"),
                word("'m", split, 3, "espace", tail),
            ];
            assert!(align("I'm", &["I'm".into()], words).is_err());
        }
    }

    #[test]
    fn preserves_other_words_and_scalar_offsets() {
        let words = vec![
            word("été", 0, 3, "espace", "ete"),
            word("I", 4, 5, "clitique", "aɪ"),
            word("'m", 5, 7, "espace", "‿m"),
        ];
        let aligned = align("été I'm", &["été".into(), "I'm".into()], words).unwrap();
        assert_eq!(aligned[0].forme, "été");
        assert_eq!((aligned[1].debut, aligned[1].fin), (4, 7));
    }
}
