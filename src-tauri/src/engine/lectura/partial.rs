//! Validate all source boundaries before returning any word readings.
use super::*;

pub(super) fn decode(
    phrase: &str,
    tokens: &[String],
    language: &str,
    response: Response,
) -> Result<Vec<String>, Failure> {
    if response.resultat.len() != 1 {
        return Err(rejected_reading("result_count"));
    }
    let words = response.resultat.into_iter().next().unwrap().mots;
    let words = if language == "en" && words.len() != tokens.len() {
        english_clitics::align(phrase, tokens, words)
            .map_err(|_| rejected_reading("english_contraction_alignment"))?
    } else if language == "fr" && words.len() != tokens.len() {
        align_french_reading_words(phrase, tokens, words)
            .map_err(|_| rejected_reading("word_count"))?
    } else {
        words
    };
    if words.len() != tokens.len() {
        return Err(rejected_reading("word_count"));
    }
    let source: Vec<char> = phrase.chars().collect();
    let mut cursor = 0usize;
    let mut hints = Vec::with_capacity(tokens.len());
    for (index, (token, word)) in tokens.iter().zip(words).enumerate() {
        if index > 0 {
            if source.get(cursor) != Some(&' ') {
                return Err(rejected_reading("source_separator"));
            }
            cursor += 1;
        }
        let end = cursor
            .checked_add(token.chars().count())
            .ok_or(Failure::InvalidResponse)?;
        let span: String = source
            .get(cursor..end)
            .ok_or(Failure::InvalidResponse)?
            .iter()
            .collect();
        if word.debut != cursor
            || word.fin != end
            || french_alignment_chars(&span) != french_alignment_chars(token)
            || french_alignment_chars(&word.forme) != french_alignment_chars(token)
        {
            return Err(rejected_reading("word_alignment"));
        }
        let phone = if language == "en" {
            if !matches!(word.jonction.as_str(), "espace" | "enchainement" | "colle") {
                return Err(rejected_reading("english_junction"));
            }
            word.phone_mot.as_deref().or(word.phone.as_deref())
        } else {
            let phone = word.phone.as_deref();
            match word.jonction.as_str() {
                "liaison" if index + 1 < tokens.len() => {
                    let phone = phone.ok_or_else(|| rejected_reading("missing_liaison_phone"))?;
                    let label = liaison_label(Some(phone), token)
                        .map_err(|_| rejected_reading("liaison_spelling_or_suffix"))?;
                    if !crate::engine::target::french::provider_label_is_allowed(
                        token,
                        &tokens[index + 1],
                        label,
                    ) {
                        return Err(rejected_reading("liaison_onset"));
                    }
                    let suffix = match label {
                        Label::Lz => "z",
                        Label::Lt => "t",
                        Label::Ln => "n",
                        Label::Lr if phone.trim_end_matches('‿').ends_with('ʁ') => "ʁ",
                        Label::Lr => "r",
                        Label::Lp => "p",
                        _ => return Err(Failure::InvalidResponse),
                    };
                    Some(
                        phone
                            .trim_end_matches('‿')
                            .strip_suffix(suffix)
                            .ok_or(Failure::InvalidResponse)?
                            .trim_end_matches('.'),
                    )
                }
                "enchainement" | "colle" => phone.map(|p| p.trim_end_matches('‿')),
                "espace" => phone,
                _ => return Err(rejected_reading("french_junction")),
            }
        };
        // An unknown phone invalidates this word only. All source alignment
        // and liaison checks still run for the entire phrase.
        let hint = phone
            .and_then(|phone| ipa::to_hint(phone, language))
            .unwrap_or_default();
        hints.push(hint);
        cursor = end;
    }
    if cursor != source.len() {
        return Err(rejected_reading("source_length"));
    }
    Ok(hints)
}

/// Join clitics only when segments cover one source word with verified
/// internal boundaries. Never split a combined expression across words.
fn align_french_reading_words(
    phrase: &str,
    tokens: &[String],
    words: Vec<ReadWord>,
) -> Result<Vec<ReadWord>, Failure> {
    let source: Vec<char> = phrase.chars().collect();
    let mut segments = words.into_iter();
    let mut result = Vec::with_capacity(tokens.len());
    let mut start = 0usize;
    for token in tokens {
        let end = start
            .checked_add(token.chars().count())
            .ok_or(Failure::InvalidResponse)?;
        let mut cursor = start;
        let mut phone = String::new();
        let mut missing_phone = false;
        let mut junction = None;
        while cursor < end {
            let word = segments.next().ok_or(Failure::InvalidResponse)?;
            if word.debut != cursor || word.fin <= cursor || word.fin > end {
                return Err(Failure::InvalidResponse);
            }
            let span: String = source
                .get(cursor..word.fin)
                .ok_or(Failure::InvalidResponse)?
                .iter()
                .collect();
            if french_alignment_chars(&span) != french_alignment_chars(&word.forme) {
                return Err(Failure::InvalidResponse);
            }
            let part = word.phone.as_deref().unwrap_or_else(|| {
                missing_phone = true;
                ""
            });
            if word.fin < end && !matches!(word.jonction.as_str(), "elision" | "colle") {
                return Err(Failure::InvalidResponse);
            }
            phone.push_str(if word.fin < end {
                part.trim_end_matches('‿')
            } else {
                part
            });
            cursor = word.fin;
            junction = Some(word.jonction);
        }
        result.push(ReadWord {
            forme: token.clone(),
            debut: start,
            fin: end,
            jonction: junction.ok_or(Failure::InvalidResponse)?,
            phone: (!missing_phone).then_some(phone),
            phone_mot: None,
        });
        start = end.checked_add(1).ok_or(Failure::InvalidResponse)?;
    }
    if segments.next().is_some() || start.saturating_sub(1) != source.len() {
        return Err(Failure::InvalidResponse);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_phone_is_local_unless_needed_to_verify_liaison() {
        let tokens = vec!["les".into(), "amis".into()];
        let body = r#"{"resultat":[{"mots":[
          {"forme":"les","debut":0,"fin":3,"jonction":"liaison","phone":"le.z‿"},
          {"forme":"amis","debut":4,"fin":8,"jonction":"espace"}
        ]}]}"#;
        assert_eq!(
            decode(
                "les amis",
                &tokens,
                "fr",
                serde_json::from_str(body).unwrap()
            )
            .unwrap(),
            ["fr/l fr/eh", ""]
        );
        let bad = body.replace(r#""phone":"le.z‿""#, r#""unused":true"#);
        assert_eq!(
            decode(
                "les amis",
                &tokens,
                "fr",
                serde_json::from_str(&bad).unwrap()
            ),
            Err(Failure::InvalidResponse)
        );
    }

    #[test]
    fn unmapped_word_does_not_hide_valid_neighbors_but_bad_alignment_rejects_all() {
        let tokens = vec!["les".into(), "amis".into(), "ici".into()];
        let body = r#"{"resultat":[{"mots":[
          {"forme":"les","debut":0,"fin":3,"jonction":"liaison","phone":"le.z‿"},
          {"forme":"amis","debut":4,"fin":8,"jonction":"espace","phone":"?"},
          {"forme":"ici","debut":9,"fin":12,"jonction":"espace","phone":"isi"}
        ]}]}"#;
        let result = decode(
            "les amis ici",
            &tokens,
            "fr",
            serde_json::from_str(body).unwrap(),
        )
        .unwrap();
        assert_eq!(result, ["fr/l fr/eh", "", "fr/ih fr/s fr/ih"]);
        let bad = body.replace("\"debut\":9", "\"debut\":8");
        assert_eq!(
            decode(
                "les amis ici",
                &tokens,
                "fr",
                serde_json::from_str(&bad).unwrap()
            ),
            Err(Failure::InvalidResponse)
        );
        let bad = body
            .replace("amis", "chats")
            .replace("\"fin\":8", "\"fin\":9")
            .replace("\"debut\":9", "\"debut\":10")
            .replace("\"fin\":12", "\"fin\":13");
        let tokens = vec!["les".into(), "chats".into(), "ici".into()];
        assert_eq!(
            decode(
                "les chats ici",
                &tokens,
                "fr",
                serde_json::from_str(&bad).unwrap()
            ),
            Err(Failure::InvalidResponse)
        );
    }
}
