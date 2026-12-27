//! Source-owned sung attacks, pronunciation policy, and musical invariants.
use std::sync::Mutex;
use verse_lib::engine::convert::{
    convert_midi_with_predictor, convert_midi_with_profile, convert_midi_with_target,
    ConvertOutcome,
};
use verse_lib::engine::lectura::{Failure, Label, LiaisonPredictor, LOOKUP_FAILED, PHRASE_LIMIT};
use verse_lib::engine::midi::{Kind, Midi, Syllabic};
use verse_lib::engine::projection::ProjectedLyric;
use verse_lib::engine::target::{self, french, ustx, ExportTarget, PronunciationProfile};
use verse_lib::engine::{musescore, musicxml};

struct MockLiaison {
    calls: Mutex<Vec<Vec<String>>>,
    response: Result<Label, Failure>,
}
impl MockLiaison {
    fn new(response: Result<Label, Failure>) -> Self {
        Self {
            calls: Mutex::new(Vec::new()),
            response,
        }
    }
}
impl LiaisonPredictor for MockLiaison {
    fn predict(&self, tokens: &[String]) -> Result<Vec<Label>, Failure> {
        self.calls.lock().unwrap().push(tokens.to_vec());
        self.response.map(|label| {
            let mut labels = vec![label; tokens.len()];
            if let Some(last) = labels.last_mut() {
                *last = Label::None;
            }
            labels
        })
    }
}

fn predict(
    notes: &mut [verse_lib::engine::projection::ProjectedNote],
    predictor: &dyn LiaisonPredictor,
) -> Vec<verse_lib::engine::convert::Diagnostic> {
    french::apply_with_predictor(
        notes,
        &(0..notes.len())
            .map(|i| format!("note-{i}"))
            .collect::<Vec<_>>(),
        false,
        Some(predictor),
    )
}

#[test]
fn lectura_labels_keep_base_phones_and_none_overrides_local_pairs() {
    for (label, phone, words) in [
        (Label::Lz, "fr/z", ["tes", "yeux"]),
        (Label::Lt, "fr/t", ["est", "un"]),
        (Label::Ln, "fr/n", ["on", "entend"]),
        (Label::Lr, "fr/r", ["premier", "ami"]),
        (Label::Lp, "fr/p", ["beaucoup", "ami"]),
    ] {
        let mut notes = direct_notes(&words);
        let original = notes.clone();
        let predictor = MockLiaison::new(Ok(label));
        predict(&mut notes, &predictor);
        assert!(
            phones(&notes[1]).is_some_and(|value| value.starts_with(&format!("{phone} "))),
            "{words:?}/{label:?}: {:?}",
            phones(&notes[1])
        );
        assert_eq!(*predictor.calls.lock().unwrap(), vec![words.to_vec()]);
        predict(&mut notes, &predictor);
        assert!(phones(&notes[1]).is_some_and(|value| value.starts_with(&format!("{phone} "))));
        assert_eq!(predictor.calls.lock().unwrap().len(), 1);
        for (before, after) in original.iter().zip(&notes) {
            assert_eq!(
                (before.onset_ticks, before.duration_ticks, before.pitch),
                (after.onset_ticks, after.duration_ticks, after.pitch)
            );
            if let ProjectedLyric::Pronounced { source, .. } = &after.lyric {
                assert_eq!(ProjectedLyric::Source(source.clone()), before.lyric);
            }
        }
    }
    for pair in [["tes", "yeux"], ["et", "un"], ["des", "héros"]] {
        let mut notes = direct_notes(&pair);
        let predictor = MockLiaison::new(Ok(Label::None));
        let diagnostics = predict(&mut notes, &predictor);
        assert!(!diagnostics.iter().any(|d| d.code == french::LIAISON));
        assert_eq!(
            predictor.calls.lock().unwrap().len(),
            usize::from(pair[0] == "tes")
        );
        if pair[1] == "yeux" {
            assert_eq!(phones(&notes[1]), Some("fr/y fr/ee"));
        }
        if pair[1] == "un" {
            assert_eq!(phones(&notes[1]), Some("fr/in"));
        }
    }
}

#[test]
fn liaison_does_not_repeat_an_already_pronounced_final_consonant() {
    let mut notes = direct_notes(&["pour", "ami"]);
    predict(&mut notes, &MockLiaison::new(Ok(Label::Lr)));
    assert_eq!(phones(&notes[0]), Some("fr/p fr/ou fr/r"));
    assert_eq!(phones(&notes[1]), Some("fr/ah fr/m fr/ih"));
}

#[test]
fn local_liaison_covers_vowel_initial_nouns_and_verbs() {
    for (pair, phone) in [
        (["tout", "est"], "fr/t "),
        (["un", "air"], "fr/n "),
        (["un", "arbre"], "fr/n "),
        (["un", "avion"], "fr/n "),
        (["un", "homme"], "fr/n "),
        (["un", "oiseau"], "fr/n "),
        (["nous", "avons"], "fr/z "),
        (["vous", "êtes"], "fr/z "),
        (["ils", "ont"], "fr/z "),
        (["elles", "étaient"], "fr/z "),
    ] {
        let mut notes = direct_notes(&pair);
        direct_apply(&mut notes);
        assert!(
            phones(&notes[1]).is_some_and(|p| p.starts_with(phone)),
            "{pair:?}"
        );
    }
}

#[test]
fn sung_plural_links_survive_spoken_spaces_without_duplicating_consonants() {
    struct Spoken;
    impl LiaisonPredictor for Spoken {
        fn predict(&self, tokens: &[String]) -> Result<Vec<Label>, Failure> {
            assert_eq!(tokens, ["nous", "irons", "encore"]);
            Ok(vec![Label::Lz, Label::None, Label::None])
        }
    }
    let failed = MockLiaison::new(Err(Failure::Timeout));
    let linked = MockLiaison::new(Ok(Label::Lz));
    for service in [
        None,
        Some(&Spoken as &dyn LiaisonPredictor),
        Some(&failed),
        Some(&linked),
    ] {
        let mut notes = direct_notes(&["nous", "irons", "encore"]);
        french::apply_with_predictor(&mut notes, &vec![String::new(); 3], false, service);
        assert_eq!(phones(&notes[0]), Some("fr/n fr/ou"));
        assert_eq!(phones(&notes[1]), Some("fr/z fr/ih fr/r fr/on"));
        assert_eq!(phones(&notes[2]), Some("fr/z fr/en fr/k fr/oo fr/r"));
    }
}

#[test]
fn sung_plural_links_require_contact_and_a_supported_grammatical_pair() {
    for verb in [
        "chantons",
        "portons",
        "jouons",
        "partirons",
        "lirons",
        "dormirons",
    ] {
        let mut notes = direct_notes(&["nous", verb, "encore"]);
        direct_apply(&mut notes);
        assert!(
            phones(&notes[1]).is_some_and(|p| p.ends_with("fr/on")),
            "{verb}"
        );
        assert_eq!(
            phones(&notes[2]),
            Some("fr/z fr/en fr/k fr/oo fr/r"),
            "{verb}"
        );
    }
    for pair in [
        ["irons,", "encore"],
        ["irons", "demain"],
        ["chansons", "encore"],
        ["avions", "ensemble"],
        ["bouchons", "en"],
        ["chansons", "aussi"],
        ["irons", "héros"],
        ["nous", "enfants"],
    ] {
        let mut notes = direct_notes(&pair);
        assert!(
            !direct_apply(&mut notes)
                .iter()
                .any(|d| d.code == french::LIAISON),
            "{pair:?}"
        );
    }
    for boundary in ["gap", "row", "manual", "line"] {
        let mut notes = direct_notes(&["nous", "irons", "encore"]);
        match boundary {
            "gap" => notes[2].onset_ticks += 1,
            "row" => edit_source(&mut notes[2]).verse += 1,
            "manual" => notes[2] = direct_notes(&["nous", "irons", "encore[fr/en]"]).remove(2),
            _ => {
                edit_source(&mut notes[2]).line_break =
                    Some(verse_lib::engine::midi::LineBreak::Line)
            }
        }
        let original = notes[2].lyric.clone();
        direct_apply(&mut notes);
        assert_eq!(phones(&notes[1]), Some("fr/z fr/ih fr/r fr/on"));
        if boundary == "manual" {
            assert_eq!(notes[2].lyric, original);
        } else {
            assert_eq!(
                phones(&notes[2]),
                Some("fr/en fr/k fr/oo fr/r"),
                "{boundary}"
            );
        }
    }
}

#[test]
fn determiner_context_and_bound_endings_do_not_expose_raw_syllable_tails() {
    let mut notes = direct_notes(&["tous", "les", "jours", "tous", "dans", "la", "rue"]);
    direct_apply(&mut notes);
    assert_eq!(phones(&notes[0]), Some("fr/t fr/ou"));
    assert_eq!(phones(&notes[3]), None);
    for (first, last, expected) in [
        ("lou", "lous", "fr/l fr/ou fr/l fr/ou"),
        ("bos", "sé", "fr/b fr/oo fr/s fr/eh"),
        ("fris", "sonn’", "fr/f fr/r fr/ih fr/s fr/oo fr/n"),
        ("l’dis", "quaire", "fr/l fr/d fr/ih fr/s fr/k fr/ae fr/r"),
        ("qu’j’au", "rais", "fr/k fr/j fr/oo fr/r fr/ae"),
    ] {
        let mut notes = direct_notes(&[first, last]);
        edit_source(&mut notes[0]).syllabic = Some(Syllabic::Begin);
        edit_source(&mut notes[1]).syllabic = Some(Syllabic::End);
        direct_apply(&mut notes);
        assert_eq!(phones(&notes[0]), Some(expected), "{first}/{last}");
        assert!(matches!(
            notes[1].lyric,
            ProjectedLyric::PronouncedSplit { .. }
        ));
    }
    let mut notes = direct_notes(&["les", "prob", "lèmes?", "encore"]);
    direct_apply(&mut notes);
    assert_eq!(phones(&notes[2]), Some("fr/b fr/l fr/ae fr/m"));
    assert_eq!(phones(&notes[3]), Some("fr/en fr/k fr/oo fr/r"));
}

#[test]
fn silent_endings_use_attested_stems_and_keep_lexical_sibilants() {
    for (word, expected) in [
        ("chantes", "fr/sh fr/en fr/t"),
        ("pries", "fr/p fr/r fr/ih"),
        ("chantons", "fr/sh fr/en fr/t fr/on"),
        ("chanterons", "fr/sh fr/en fr/t fr/ee fr/r fr/on"),
        ("mangeons", "fr/m fr/en fr/j fr/on"),
        ("dansons", "fr/d fr/en fr/s fr/on"),
        ("jardins", "fr/j fr/ah fr/r fr/d fr/in"),
        ("pieds", "fr/p fr/y fr/eh"),
        ("chœurs", "fr/k fr/oe fr/r"),
        ("avez", "fr/ah fr/v fr/eh"),
        ("ours", "fr/ou fr/r fr/s"),
        ("roses", "fr/r fr/oh fr/z"),
        ("danses", "fr/d fr/en fr/s"),
        ("irons(2)", "fr/ih fr/r fr/on fr/z"),
    ] {
        let mut notes = direct_notes(&[word]);
        direct_apply(&mut notes);
        assert_eq!(phones(&notes[0]), Some(expected), "{word}");
    }
    let mut notes = direct_notes(&["tu", "as", "un", "as"]);
    direct_apply(&mut notes);
    assert_eq!(phones(&notes[1]), Some("fr/ah"));
    assert_eq!(phones(&notes[3]), None);
}

#[test]
fn petit_enfant_liaison_respects_provider_and_punctuation() {
    use verse_lib::engine::midi::Syllabic::{Begin, End};
    let split_pair = || {
        let mut notes = direct_notes(&["pe", "tit", "en", "fant"]);
        for (note, syllabic) in notes.iter_mut().zip([Begin, End, Begin, End]) {
            edit_source(note).syllabic = Some(syllabic);
        }
        notes
    };
    let mut notes = split_pair();
    direct_apply(&mut notes);
    assert_eq!(phones(&notes[2]), Some("fr/t fr/en fr/f fr/en"));
    for (prediction, expected) in [
        (Ok(Label::Lt), "fr/t fr/en fr/f fr/en"),
        (Err(Failure::Timeout), "fr/t fr/en fr/f fr/en"),
        (Ok(Label::None), "fr/en fr/f fr/en"),
    ] {
        let mut notes = split_pair();
        let predictor = MockLiaison::new(prediction);
        predict(&mut notes, &predictor);
        assert_eq!(phones(&notes[2]), Some(expected));
        assert_eq!(
            *predictor.calls.lock().unwrap(),
            vec![vec!["petit", "enfant"]]
        );
    }
    for pair in [["petit,", "enfant"], ["petit", ",enfant"]] {
        let mut notes = direct_notes(&pair);
        direct_apply(&mut notes);
        assert_eq!(phones(&notes[1]), Some("fr/en fr/f fr/en"));
    }
    let mut notes = split_pair();
    notes[1].duration_ticks -= 1;
    direct_apply(&mut notes);
    assert_eq!(phones(&notes[2]), Some("fr/en fr/f fr/en"));
}

#[test]
fn provider_liaison_cannot_cross_a_source_proven_h_aspire_onset() {
    let mut notes = direct_notes(&["des", "héros"]);
    let diagnostics = predict(&mut notes, &MockLiaison::new(Ok(Label::Lz)));
    assert!(!diagnostics.iter().any(|d| d.code == french::LIAISON));
    assert!(phones(&notes[1]).is_none_or(|value| !value.starts_with("fr/z ")));

    let mut notes = direct_notes(&["les", "hommes"]);
    let diagnostics = predict(&mut notes, &MockLiaison::new(Ok(Label::Lz)));
    assert!(diagnostics.iter().any(|d| d.code == french::LIAISON));
    assert!(phones(&notes[1]).is_some_and(|value| value.starts_with("fr/z ")));

    let mut notes = direct_notes(&["et", "un"]);
    let diagnostics = predict(&mut notes, &MockLiaison::new(Ok(Label::Lt)));
    assert!(!diagnostics.iter().any(|d| d.code == french::LIAISON));
    assert!(phones(&notes[1]).is_none_or(|value| !value.starts_with("fr/t ")));

    struct InvalidHLink;
    impl LiaisonPredictor for InvalidHLink {
        fn predict(&self, tokens: &[String]) -> Result<Vec<Label>, Failure> {
            assert_eq!(tokens, ["on", "entend", "des", "héros"]);
            Ok([Label::None, Label::None, Label::Lz, Label::None].into())
        }
    }
    let mut notes = direct_notes(&["on", "entend", "des", "héros"]);
    let diagnostics = predict(&mut notes, &InvalidHLink);
    assert!(diagnostics.iter().any(|d| d.code == LOOKUP_FAILED));
    assert!(diagnostics
        .iter()
        .any(|d| d.code == french::LIAISON && d.source_id.as_deref() == Some("note-1")));
    assert!(phones(&notes[1]).is_some_and(|value| value.starts_with("fr/n ")));
    assert!(phones(&notes[3]).is_none_or(|value| !value.starts_with("fr/z ")));
}

#[test]
fn lectura_failures_retain_local_liaison_with_safe_stable_warning() {
    for error in [
        Failure::Timeout,
        Failure::Network,
        Failure::Http,
        Failure::InvalidResponse,
        Failure::Unavailable,
    ] {
        let mut notes = direct_notes(&["tes", "yeux"]);
        let diagnostics = predict(&mut notes, &MockLiaison::new(Err(error)));
        assert_eq!(phones(&notes[1]), Some("fr/z fr/y fr/ee"));
        let warning = diagnostics
            .iter()
            .find(|d| d.code == LOOKUP_FAILED)
            .unwrap();
        assert_eq!(
            warning.severity,
            verse_lib::engine::convert::DiagnosticSeverity::Warning
        );
        assert!(!warning.message.contains("tes"));
        assert!(!warning.message.contains("yeux"));
    }
}

#[test]
fn invalid_provider_phrase_falls_back_while_next_phrase_uses_its_valid_result() {
    struct InvalidThenValid {
        calls: Mutex<Vec<Vec<String>>>,
    }
    impl LiaisonPredictor for InvalidThenValid {
        fn predict(&self, tokens: &[String]) -> Result<Vec<Label>, Failure> {
            let mut calls = self.calls.lock().unwrap();
            calls.push(tokens.to_vec());
            if calls.len() == 1 {
                Err(Failure::InvalidResponse)
            } else {
                Ok(vec![Label::None; tokens.len()])
            }
        }
    }

    let mut notes = direct_notes(&["tes", "yeux,", "des", "hommes"]);
    let predictor = InvalidThenValid {
        calls: Mutex::new(Vec::new()),
    };
    let diagnostics = predict(&mut notes, &predictor);
    assert_eq!(
        *predictor.calls.lock().unwrap(),
        vec![vec!["tes", "yeux"], vec!["des", "hommes"]]
    );
    assert!(diagnostics.iter().any(|d| d.code == LOOKUP_FAILED));
    assert_eq!(phones(&notes[1]), Some("fr/z fr/y fr/ee"));
    assert!(phones(&notes[3]).is_none_or(|value| !value.starts_with("fr/z ")));
}

#[test]
fn lectura_requests_complete_phrases_and_preserves_source_spelling() {
    let mut notes = direct_notes(&["tes", "yeux", "clairs,", "les", "a", "mours"]);
    use verse_lib::engine::midi::Syllabic;
    edit_source(&mut notes[4]).syllabic = Some(Syllabic::Begin);
    edit_source(&mut notes[5]).syllabic = Some(Syllabic::End);
    let predictor = MockLiaison::new(Ok(Label::None));
    predict(&mut notes, &predictor);
    assert_eq!(
        *predictor.calls.lock().unwrap(),
        vec![vec!["tes", "yeux", "clairs"], vec!["les", "amours"]]
    );
    let mut notes = direct_notes(&["les", "blan", "yeux"]);
    for note in &mut notes {
        note.pronunciation_language =
            Some(verse_lib::engine::projection::PronunciationLanguage::French);
    }
    let predictor = MockLiaison::new(Ok(Label::None));
    french::apply_with_predictor(&mut notes, &vec![String::new(); 3], true, Some(&predictor));
    let calls = predictor.calls.lock().unwrap();
    assert!(
        calls.iter().flatten().any(|token| token == "blan"),
        "{calls:?}"
    );
    assert!(!calls.iter().flatten().any(|token| token == "blanc"));
}

#[test]
fn lectura_never_crosses_manual_phrase_or_unproven_hold_boundaries() {
    use verse_lib::engine::midi::{LineBreak, LyricState};
    for boundary in [
        "manual_left",
        "manual_right",
        "gap",
        "line",
        "row",
        "verse",
        "punctuation",
        "hold",
    ] {
        let mut notes = direct_notes(&["tes", "yeux"]);
        match boundary {
            "manual_left" => {
                edit_source(&mut notes[0]).state = LyricState::Text("tes[fr/t fr/ae]".into())
            }
            "manual_right" => {
                edit_source(&mut notes[1]).state = LyricState::Text("yeux[fr/y fr/ee]".into())
            }
            "gap" => notes[0].duration_ticks -= 1,
            "line" => edit_source(&mut notes[1]).line_break = Some(LineBreak::Line),
            "row" => edit_source(&mut notes[1]).lane = "other".into(),
            "verse" => edit_source(&mut notes[1]).verse += 1,
            "punctuation" => edit_source(&mut notes[0]).state = LyricState::Text("tes,".into()),
            "hold" => {
                let mut hold = direct_notes(&[""]).remove(0);
                hold.onset_ticks = 480;
                hold.lyric = ProjectedLyric::Extension;
                notes[1].onset_ticks = 960;
                notes.insert(1, hold);
            }
            _ => unreachable!(),
        }
        let predictor = MockLiaison::new(Ok(Label::Lz));
        predict(&mut notes, &predictor);
        assert!(predictor.calls.lock().unwrap().is_empty(), "{boundary}");
        assert_ne!(
            phones(notes.last().unwrap()),
            Some("fr/z fr/y fr/ee"),
            "{boundary}"
        );
    }
}

#[test]
fn lectura_complete_unknown_words_supply_context_without_remote_phones() {
    let mut notes = direct_notes(&["tes", "yeux", "zyx"]);
    let original = notes[2].lyric.clone();
    let predictor = MockLiaison::new(Ok(Label::Lz));
    // Unknown text is transferable only with authoritative Automatic ownership.
    for note in &mut notes {
        note.pronunciation_language =
            Some(verse_lib::engine::projection::PronunciationLanguage::French);
    }
    french::apply_with_predictor(&mut notes, &vec![String::new(); 3], true, Some(&predictor));
    assert_eq!(
        *predictor.calls.lock().unwrap(),
        vec![vec!["tes", "yeux", "zyx"]]
    );
    assert_eq!(notes[2].lyric, original);
    assert_eq!(phones(&notes[1]), Some("fr/z fr/y fr/ee"));
}

#[test]
fn lectura_explicit_transfer_requires_complete_french_evidence_without_changing_local_readings() {
    use verse_lib::engine::midi::Syllabic;
    for words in [
        ["beautiful", "always"],
        ["hola", "amigo"],
        ["obrigado", "saudade"],
    ] {
        let mut notes = direct_notes(&words);
        let mut local = notes.clone();
        direct_apply(&mut local);
        let predictor = MockLiaison::new(Ok(Label::Lr));
        predict(&mut notes, &predictor);
        assert!(predictor.calls.lock().unwrap().is_empty(), "{words:?}");
        assert_eq!(notes, local, "{words:?}");
    }
    let mut notes = direct_notes(&["tes", "yeux"]);
    edit_source(&mut notes[0]).syllabic = Some(Syllabic::Begin);
    edit_source(&mut notes[1]).syllabic = Some(Syllabic::Single);
    let mut local = notes.clone();
    direct_apply(&mut local);
    let predictor = MockLiaison::new(Ok(Label::None));
    predict(&mut notes, &predictor);
    assert!(predictor.calls.lock().unwrap().is_empty());
    assert_eq!(notes, local);
    for language in [
        verse_lib::engine::projection::PronunciationLanguage::English,
        verse_lib::engine::projection::PronunciationLanguage::Spanish,
        verse_lib::engine::projection::PronunciationLanguage::Portuguese,
    ] {
        let mut notes = direct_notes(&["tes", "yeux"]);
        for note in &mut notes {
            note.pronunciation_language = Some(language);
        }
        let predictor = MockLiaison::new(Ok(Label::Lr));
        french::apply_with_predictor(&mut notes, &vec![String::new(); 2], true, Some(&predictor));
        assert!(predictor.calls.lock().unwrap().is_empty(), "{language:?}");
    }
}

#[test]
fn lectura_explicit_french_shared_words_keep_guarded_phrase_evidence() {
    for pair in [["grand", "arbre"], ["un", "ami"], ["les", "enfants"]] {
        let mut notes = direct_notes(&pair);
        let predictor = MockLiaison::new(Ok(Label::None));
        predict(&mut notes, &predictor);
        assert_eq!(
            *predictor.calls.lock().unwrap(),
            vec![pair.to_vec()],
            "{pair:?}"
        );
    }
    let mut notes = direct_notes(&["tes", "yeux", "beautiful", "always", "les", "enfants"]);
    let predictor = MockLiaison::new(Ok(Label::None));
    predict(&mut notes, &predictor);
    assert_eq!(
        *predictor.calls.lock().unwrap(),
        vec![vec!["tes", "yeux"], vec!["les", "enfants"]]
    );
}

#[test]
fn lectura_preserves_qualified_echo_spelling_and_refuses_repairs_or_leading_punctuation() {
    use verse_lib::engine::midi::Syllabic;
    let mut notes = direct_notes(&["les", "blanc", "an", "deux", "amis"]);
    edit_source(&mut notes[1]).syllabic = Some(Syllabic::Begin);
    edit_source(&mut notes[2]).syllabic = Some(Syllabic::End);
    let predictor = MockLiaison::new(Ok(Label::None));
    predict(&mut notes, &predictor);
    assert_eq!(
        *predictor.calls.lock().unwrap(),
        vec![vec!["les", "blanc", "deux", "amis"]]
    );
    let mut notes = direct_notes(&["tes", "suis", "moi", "yeux"]);
    edit_source(&mut notes[1]).syllabic = Some(Syllabic::Begin);
    edit_source(&mut notes[2]).syllabic = Some(Syllabic::End);
    let mut local = notes.clone();
    direct_apply(&mut local);
    let predictor = MockLiaison::new(Ok(Label::None));
    predict(&mut notes, &predictor);
    assert!(predictor.calls.lock().unwrap().is_empty());
    assert_eq!(notes, local);
    let mut notes = direct_notes(&["tes", ",yeux"]);
    let mut local = notes.clone();
    direct_apply(&mut local);
    let predictor = MockLiaison::new(Ok(Label::Lr));
    predict(&mut notes, &predictor);
    assert!(predictor.calls.lock().unwrap().is_empty());
    assert_eq!(notes, local);
}

#[test]
fn lectura_internal_word_holds_need_the_same_owned_chain_as_word_boundaries() {
    use verse_lib::engine::midi::Syllabic;
    let mut midi = sab_with_extension(&["mes", "a", "", "mours"], true, false, Some(1));
    for track in &mut midi.tracks {
        for event in &mut track.events {
            if let Kind::NoteOn(note) = &mut event.kind {
                for lyric in &mut note.lyrics {
                    lyric.syllabic = match lyric.raw.as_str() {
                        "a" => Some(Syllabic::Begin),
                        "mours" => Some(Syllabic::End),
                        _ => None,
                    };
                }
            }
        }
    }
    let base = convert_midi_with_profile(
        &midi,
        "english",
        None,
        ExportTarget::Ustx,
        PronunciationProfile::Default,
    );
    for qualified in [false, true] {
        let mut notes = base.svp.as_ref().unwrap().tracks[0].notes.clone();
        // Default joining has rewritten the projection's head state. Restore
        // the unchanged source lyrics so this exercises French before joining.
        for (note, raw) in notes.iter_mut().zip(["mes", "a", "", "mours"]) {
            if raw.is_empty() {
                continue;
            }
            let lyric = midi.tracks[0]
                .events
                .iter()
                .filter_map(|event| {
                    if let Kind::NoteOn(n) = &event.kind {
                        Some(n)
                    } else {
                        None
                    }
                })
                .flat_map(|n| &n.lyrics)
                .find(|l| l.raw == raw)
                .unwrap()
                .clone();
            note.lyric = ProjectedLyric::Source(Box::new(lyric));
        }
        if !qualified {
            notes[2].source_evidence = None;
            notes[2].lyric = ProjectedLyric::Extension;
        }
        let mut local = notes.clone();
        direct_apply(&mut local);
        let predictor = MockLiaison::new(Ok(Label::None));
        predict(&mut notes, &predictor);
        let calls = predictor.calls.lock().unwrap().clone();
        assert_eq!(!calls.is_empty(), qualified, "calls={calls:?}");
        if qualified {
            assert_eq!(
                *predictor.calls.lock().unwrap(),
                vec![vec!["mes", "amours"]]
            );
        }
        // Only liaison changes; dictionary syllables and holds remain local.
        for index in [0, 2, 3] {
            assert_eq!(notes[index].lyric, local[index].lyric);
        }
    }
}

#[test]
fn lectura_nonuniform_outgoing_labels_are_applied_to_exact_successor_heads() {
    struct Sequence;
    impl LiaisonPredictor for Sequence {
        fn predict(&self, tokens: &[String]) -> Result<Vec<Label>, Failure> {
            assert_eq!(tokens, ["tes", "yeux", "les", "enfants", "un", "ami"]);
            Ok(vec![
                Label::Lz,
                Label::None,
                Label::Lz,
                Label::Lz,
                Label::Ln,
                Label::None,
            ])
        }
    }
    let mut notes = direct_notes(&["tes", "yeux", "les", "enfants", "un", "ami"]);
    let mut local = notes.clone();
    direct_apply(&mut local);
    french::apply_with_predictor(&mut notes, &vec![String::new(); 6], false, Some(&Sequence));
    assert_eq!(phones(&notes[0]), Some("fr/t fr/ae"));
    assert_eq!(phones(&notes[1]), Some("fr/z fr/y fr/ee"));
    assert_eq!(phones(&notes[2]), Some("fr/l fr/eh"));
    assert_eq!(phones(&notes[3]), Some("fr/z fr/en fr/f fr/en"));
    assert_eq!(phones(&notes[4]), Some("fr/z fr/in"));
    assert_eq!(phones(&notes[5]), Some("fr/n fr/ah fr/m fr/ih"));
}

#[test]
fn provider_only_reading_reports_applied_and_removes_only_its_local_warning() {
    struct Reading;
    impl LiaisonPredictor for Reading {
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
            assert_eq!(words, ["zibou"]);
            Ok(vec!["fr/z fr/ih".into()])
        }
    }
    let mut notes = direct_notes(&["zibou"]);
    notes[0].pronunciation_language =
        Some(verse_lib::engine::projection::PronunciationLanguage::French);
    let diagnostics =
        french::apply_with_predictor(&mut notes, &["note".into()], true, Some(&Reading));
    assert_eq!(phones(&notes[0]), Some("fr/z fr/ih"));
    assert!(diagnostics
        .iter()
        .any(|d| d.code == french::APPLIED && d.source_id.as_deref() == Some("note")));
    assert!(!diagnostics
        .iter()
        .any(|d| d.code == french::UNSUPPORTED && d.source_id.as_deref() == Some("note")));
}

#[test]
fn liaison_boundary_that_cannot_fit_reports_limit() {
    struct Tiny;
    impl LiaisonPredictor for Tiny {
        fn character_limit(&self) -> usize {
            7
        }
        fn predict(&self, _: &[String]) -> Result<Vec<Label>, Failure> {
            panic!("a liaison requires both words in one request")
        }
    }
    let mut notes = direct_notes(&["les", "amis"]);
    let diagnostics = predict(&mut notes, &Tiny);
    assert!(diagnostics.iter().any(|d| d.code == PHRASE_LIMIT));
    assert_eq!(phones(&notes[1]), Some("fr/z fr/ah fr/m fr/ih"));
}

#[test]
fn lectura_oversized_phrase_overlaps_at_the_liaison_boundary() {
    let mut notes = direct_notes(&["tes", "yeux"]);
    let plain = direct_notes(&["la"]).remove(0);
    while notes.len() < verse_lib::engine::lectura::MAX_TOKENS - 1 {
        let mut note = plain.clone();
        note.onset_ticks = notes.len() as u32 * 480;
        notes.push(note);
    }
    for mut note in direct_notes(&["tes", "yeux"]) {
        note.onset_ticks = notes.len() as u32 * 480;
        notes.push(note);
    }
    struct Boundary {
        calls: Mutex<Vec<Vec<String>>>,
    }
    impl LiaisonPredictor for Boundary {
        fn predict(&self, words: &[String]) -> Result<Vec<Label>, Failure> {
            self.calls.lock().unwrap().push(words.to_vec());
            Ok(words
                .iter()
                .enumerate()
                .map(|(i, word)| {
                    if word == "tes" && words.get(i + 1).is_some_and(|next| next == "yeux") {
                        Label::Lz
                    } else {
                        Label::None
                    }
                })
                .collect())
        }
    }
    let predictor = Boundary {
        calls: Mutex::new(Vec::new()),
    };
    let diagnostics = predict(&mut notes, &predictor);
    let calls = predictor.calls.lock().unwrap();
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0].len(), verse_lib::engine::lectura::MAX_TOKENS);
    assert_eq!(calls[0].last().unwrap(), "tes");
    assert_eq!(calls[1], ["tes", "yeux"]);
    assert_eq!(phones(&notes[1]), Some("fr/z fr/y fr/ee"));
    assert_eq!(phones(notes.last().unwrap()), Some("fr/z fr/y fr/ee"));
    assert!(!diagnostics.iter().any(|d| d.code == PHRASE_LIMIT));

    let mut notes = direct_notes(&["tes", "yeux"]);
    let predictor = MockLiaison::new(Err(Failure::Limit));
    let diagnostics = predict(&mut notes, &predictor);
    assert_eq!(*predictor.calls.lock().unwrap(), vec![vec!["tes", "yeux"]]);
    assert_eq!(phones(&notes[1]), Some("fr/z fr/y fr/ee"));
    assert!(diagnostics.iter().any(|d| d.code == PHRASE_LIMIT));
    assert!(!diagnostics.iter().any(|d| d.code == LOOKUP_FAILED));
}

#[test]
fn lectura_injection_is_limited_to_french_ustx_and_owned_holds() {
    use verse_lib::engine::convert::convert_midi_with_predictor;
    for target in [ExportTarget::Svp, ExportTarget::Ustx] {
        for profile in [
            FR,
            PronunciationProfile::Automatic,
            PronunciationProfile::Default,
            PronunciationProfile::EnglishArpabet,
            PronunciationProfile::SpanishDiffSinger,
            PronunciationProfile::PortugueseDiffSinger,
        ] {
            let midi = sab_with_extension(&["tes", "", "yeux", "clairs"], true, false, Some(0));
            let predictor = MockLiaison::new(Ok(Label::Lz));
            let result = convert_midi_with_predictor(
                &midi,
                "english",
                None,
                target,
                profile,
                Some(&predictor),
            );
            assert!(result.ok, "{:?}", result.msg);
            let eligible = target == ExportTarget::Ustx
                && matches!(profile, FR | PronunciationProfile::Automatic);
            assert_eq!(
                !predictor.calls.lock().unwrap().is_empty(),
                eligible,
                "{target:?} {profile:?}"
            );
            if eligible {
                for track in &result.svp.unwrap().tracks {
                    assert_eq!(phones(&track.notes[2]), Some("fr/z fr/y fr/ee"));
                    assert!(matches!(
                        track.notes[1].lyric,
                        ProjectedLyric::Extension | ProjectedLyric::Source(_)
                    ));
                }
            }
        }
    }
}

#[test]
#[ignore = "live Lectura v1 with a synthetic French phrase"]
fn live_lectura_sung_plural_keeps_two_distinct_onsets() {
    use verse_lib::engine::lectura::{Client, LOOKUP_FAILED};
    let status = Client::status_probe().status().unwrap();
    assert_eq!(status.state, "available");
    let client = Client::production(true, status.max_characters_per_request);
    let mut midi = sab(&["nous", "irons", "encore"], true, false);
    midi.tracks.truncate(1);
    let result = verse_lib::engine::convert::convert_midi_with_predictor(
        &midi,
        "english",
        None,
        ExportTarget::Ustx,
        PronunciationProfile::Automatic,
        Some(&client),
    );
    assert!(result.ok);
    // The spoken readings contain more vowels than the source attacks.
    // The entire phrase retains local hints and reports the refusal.
    assert!(result
        .tracks
        .iter()
        .flat_map(|t| &t.warnings)
        .chain(&result.source_warnings)
        .any(|d| d.code == LOOKUP_FAILED));
    let native = ustx::serialize(result.svp.as_ref().unwrap()).unwrap();
    assert_eq!(
        native.voice_parts[0].notes[1].lyric,
        "irons[fr/z fr/ih fr/r fr/on]"
    );
    assert_eq!(
        native.voice_parts[0].notes[2].lyric,
        "encore[fr/z fr/en fr/k fr/oo fr/r]"
    );
}

#[test]
#[ignore = "explicit live Lectura check; synthetic French tokens only"]
fn live_lectura_synthetic_phrases_keep_millefeuille_phones() {
    use std::io::Write;
    use verse_lib::engine::convert::convert_midi_with_predictor;
    use verse_lib::engine::lectura::Client;
    let client = Client::production(true, Some(2_000));
    let output = std::env::var_os("VERSE_LECTURA_PROBE_OUTPUT_DIR").map(std::path::PathBuf::from);
    if let Some(output) = &output {
        std::fs::create_dir(output).unwrap();
    }
    for (name, pair, expected, fallback) in [
        ("tes-yeux", ["tes", "yeux"], "yeux[fr/z fr/y fr/ee]", false),
        ("et-un", ["et", "un"], "un[fr/in]", true),
        (
            "des-heros",
            ["des", "héros"],
            "héros[fr/eh fr/r fr/oh]",
            true,
        ),
    ] {
        let notes: String = pair.iter().map(|word| format!("<note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><lyric><text>{word}</text></lyric></note>")).collect();
        let xml = format!("<score-partwise><part-list><score-part id=\"P1\"><part-name>Synthetic</part-name></score-part></part-list><part id=\"P1\"><measure number=\"1\"><attributes><divisions>1</divisions></attributes>{notes}</measure></part></score-partwise>");
        let midi = musicxml::parse(xml.as_bytes()).unwrap();
        let result = convert_midi_with_predictor(
            &midi,
            "english",
            None,
            ExportTarget::Ustx,
            FR,
            Some(&client),
        );
        assert!(result.ok, "{:?}", result.msg);
        let failure = result
            .tracks
            .iter()
            .flat_map(|t| &t.warnings)
            .chain(&result.source_warnings)
            .find(|d| d.code == LOOKUP_FAILED);
        assert_eq!(failure.is_some(), fallback, "{name}");
        assert_eq!(model(&result).voice_parts[0].notes[1].lyric, expected);
        let bytes = target::serialize_to(ExportTarget::Ustx, result.svp.as_ref().unwrap()).unwrap();
        if let Some(output) = &output {
            std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(output.join(format!("{name}.ustx")))
                .unwrap()
                .write_all(&bytes)
                .unwrap();
        }
    }
}

const FR: PronunciationProfile = PronunciationProfile::FrenchMillefeuille;

#[test]
fn contracted_regardes_and_question_words_are_hinted_in_every_score_voice() {
    use verse_lib::engine::midi::Syllabic;
    let expected = [
        "qu'est-ce[fr/k fr/ae fr/s]",
        "que[fr/k fr/ee]",
        "tu[fr/t fr/uh]",
        "rgar[fr/r fr/g fr/ah fr/r]",
        "des[fr/d fr/ee]",
        "regardes[fr/r fr/ee fr/g fr/ah fr/r fr/d]",
    ];
    for native in [false, true] {
        let mut midi = sab(
            &["qu'est-ce", "que", "tu", "rgar", "des,", "regardes"],
            native,
            false,
        );
        for track in &mut midi.tracks {
            for event in &mut track.events {
                if let Kind::NoteOn(note) = &mut event.kind {
                    for lyric in &mut note.lyrics {
                        lyric.syllabic = match lyric.raw.as_str() {
                            "que" => Some(Syllabic::Middle),
                            "tu" => Some(Syllabic::End),
                            "rgar" => Some(Syllabic::Begin),
                            "des," => Some(Syllabic::End),
                            _ => None,
                        };
                    }
                }
            }
        }
        assert_lanes(&midi, &expected);
        let before = format!("{midi:?}");
        let automatic = convert_midi_with_profile(
            &midi,
            "english",
            None,
            ExportTarget::Ustx,
            PronunciationProfile::Automatic,
        );
        assert!(automatic.ok, "{:?}", automatic.msg);
        for part in &model(&automatic).voice_parts {
            assert_eq!(
                part.notes
                    .iter()
                    .map(|note| note.lyric.as_str())
                    .collect::<Vec<_>>(),
                expected
            );
        }
        assert_eq!(format!("{midi:?}"), before);
        let svp = convert_midi_with_profile(&midi, "english", None, ExportTarget::Svp, FR);
        let serialized = String::from_utf8(
            target::serialize_to(ExportTarget::Svp, svp.svp.as_ref().unwrap()).unwrap(),
        )
        .unwrap();
        assert!(!serialized.contains("fr/"));
        assert!(!serialized.contains("phonemizer"));
    }
}

#[test]
fn contracted_regardes_layout_keeps_manual_hints_and_source_boundaries() {
    use verse_lib::engine::midi::Syllabic;
    for boundary in [
        "single",
        "row",
        "verse",
        "manual",
        "unknown",
        "punctuation",
        "overlap",
    ] {
        let mut notes = direct_notes(&["rgar", "des,"]);
        edit_source(&mut notes[0]).syllabic = Some(Syllabic::Begin);
        edit_source(&mut notes[1]).syllabic = Some(Syllabic::End);
        match boundary {
            "single" => edit_source(&mut notes[0]).syllabic = Some(Syllabic::Single),
            "row" => edit_source(&mut notes[1]).lane = "other".into(),
            "verse" => edit_source(&mut notes[1]).verse = 2,
            "manual" => {
                edit_source(&mut notes[0]).state =
                    verse_lib::engine::midi::LyricState::Text("rgar[fr/r fr/ah]".into())
            }
            "unknown" => {
                edit_source(&mut notes[0]).state =
                    verse_lib::engine::midi::LyricState::Text("zyx".into())
            }
            "punctuation" => {
                edit_source(&mut notes[0]).state =
                    verse_lib::engine::midi::LyricState::Text("rgar,".into())
            }
            "overlap" => notes[1].onset_ticks -= 1,
            _ => unreachable!(),
        }
        let original = notes.clone();
        direct_apply(&mut notes);
        assert_eq!(notes[0], original[0], "{boundary}");
        assert_ne!(phones(&notes[1]), Some("fr/d fr/ee"), "{boundary}");
        // An independent des may retain its existing determiner reading.
        if let ProjectedLyric::Pronounced { source, .. } = &notes[1].lyric {
            assert_eq!(ProjectedLyric::Source(source.clone()), original[1].lyric);
        } else {
            assert_eq!(notes[1], original[1], "{boundary}");
        }
    }
}

#[test]
fn explicit_french_suis_moi_uses_the_audited_reading() {
    let mut notes = direct_notes(&["suis-moi"]);
    let original = notes.clone();
    let diagnostics = direct_apply(&mut notes);
    assert_eq!(phones(&notes[0]), Some("fr/s fr/uy fr/ih fr/m fr/w fr/ah"));
    let ProjectedLyric::Pronounced { source, .. } = &notes[0].lyric else {
        panic!("missing audited hint")
    };
    assert_eq!(ProjectedLyric::Source(source.clone()), original[0].lyric);
    assert!(diagnostics
        .iter()
        .all(|diagnostic| diagnostic.code == french::APPLIED));
}

#[test]
fn unaudited_known_word_compounds_do_not_invent_a_combined_reading() {
    let mut notes = direct_notes(&["bonjour-merci"]);
    let original = notes.clone();
    let diagnostics = direct_apply(&mut notes);
    assert_eq!(notes, original);
    assert!(diagnostics
        .iter()
        .any(|diagnostic| diagnostic.code == french::UNSUPPORTED));
}

#[test]
fn audited_layouts_never_start_inside_a_bound_unknown_word() {
    use verse_lib::engine::midi::Syllabic;
    for gap in [0, 240] {
        let mut notes = direct_notes(&["zyx", "u", "ne"]);
        for (note, syllabic) in
            notes
                .iter_mut()
                .zip([Syllabic::Begin, Syllabic::Middle, Syllabic::End])
        {
            edit_source(note).syllabic = Some(syllabic);
        }
        for note in &mut notes[1..] {
            note.onset_ticks += gap;
        }
        let original = notes.clone();
        let diagnostics = direct_apply(&mut notes);
        assert_eq!(notes, original);
        assert_eq!(
            diagnostics
                .iter()
                .filter(|d| d.code == french::UNSUPPORTED)
                .count(),
            if gap == 0 { 1 } else { 3 }
        );
    }
    for words in [["zyx-", "u", "ne"], ["zyx‐", "‐u‐", "‐ne"]] {
        let mut notes = direct_notes(&words);
        let original = notes.clone();
        direct_apply(&mut notes);
        assert_eq!(&notes[..2], &original[..2], "{words:?}");
        if words[2].starts_with('‐') {
            assert_eq!(notes[2], original[2], "{words:?}");
        } else {
            // Independent unmarked ne keeps its existing dictionary reading.
            assert_eq!(phones(&notes[2]), Some("fr/n fr/ee"));
        }
        for native in [false, true] {
            let midi = sab(&words, native, false);
            let before = format!("{midi:?}");
            for profile in [FR, PronunciationProfile::Automatic] {
                let result =
                    convert_midi_with_profile(&midi, "english", None, ExportTarget::Ustx, profile);
                assert!(result.ok);
                for part in &model(&result).voice_parts {
                    assert!(
                        part.notes.iter().all(|note| !note.lyric.contains("fr/uh")),
                        "{words:?}/{profile:?}: {:?}",
                        part.notes
                    );
                }
            }
            assert_eq!(format!("{midi:?}"), before);
        }
    }
}

#[test]
fn a_previously_pronounced_context_keeps_the_echo_eligible() {
    use verse_lib::engine::midi::Syllabic;
    let mut notes = direct_notes(&["que", "tu", "crois", "a"]);
    edit_source(&mut notes[2]).syllabic = Some(Syllabic::Begin);
    edit_source(&mut notes[3]).syllabic = Some(Syllabic::End);
    direct_apply(&mut notes);
    assert_eq!(phones(&notes[2]), Some("fr/k fr/r fr/w fr/ah"));
    assert_eq!(phones(&notes[3]), Some("fr/ah"));
    for native in [false, true] {
        let mut midi = sab(&["que", "tu", "crois", "a"], native, false);
        for track in &mut midi.tracks {
            for event in &mut track.events {
                if let Kind::NoteOn(note) = &mut event.kind {
                    for lyric in &mut note.lyrics {
                        lyric.syllabic = match lyric.raw.as_str() {
                            "crois" => Some(Syllabic::Begin),
                            "a" => Some(Syllabic::End),
                            _ => None,
                        };
                    }
                }
            }
        }
        assert_lanes(
            &midi,
            &[
                "que[fr/k fr/ee]",
                "tu[fr/t fr/uh]",
                "crois[fr/k fr/r fr/w fr/ah]",
                "a[fr/ah]",
            ],
        );
    }
    let xml = r#"<score-partwise version="4.0"><part-list><score-part id="P1"><part-name>Choir</part-name></score-part></part-list><part id="P1"><measure number="1"><attributes><divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes><note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice></note><note><chord/><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><lyric><text>que</text></lyric></note><note><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><lyric><text>tu</text></lyric></note><note><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><lyric><syllabic>begin</syllabic><text>crois</text></lyric></note><note><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><lyric><syllabic>end</syllabic><text>a</text></lyric></note></measure></part></score-partwise>"#;
    let midi = musicxml::parse(xml.as_bytes()).unwrap();
    let before = format!("{midi:?}");
    let result = convert(&midi);
    let notes: Vec<_> = result
        .svp
        .as_ref()
        .unwrap()
        .tracks
        .iter()
        .flat_map(|track| &track.notes)
        .collect();
    assert_eq!(notes.len(), 4);
    assert_eq!(
        phones(
            notes
                .iter()
                .find(|note| note.onset_ticks == 2 * u32::from(midi.ticks_per_beat))
                .unwrap()
        ),
        Some("fr/k fr/r fr/w fr/ah")
    );
    assert_eq!(
        phones(
            notes
                .iter()
                .find(|note| note.onset_ticks == 3 * u32::from(midi.ticks_per_beat))
                .unwrap()
        ),
        Some("fr/ah")
    );
    assert_eq!(format!("{midi:?}"), before);
}

#[test]
fn explicit_word_end_metadata_overrides_a_typed_trailing_dash() {
    use verse_lib::engine::midi::Syllabic;
    for prefix in ["tu-", "tu‐"] {
        for metadata in [Syllabic::Single, Syllabic::End] {
            let mut notes = direct_notes(&[prefix, "rgar", "des"]);
            edit_source(&mut notes[0]).syllabic = Some(metadata.clone());
            direct_apply(&mut notes);
            assert_eq!(phones(&notes[1]), Some("fr/r fr/g fr/ah fr/r"));
            assert_eq!(phones(&notes[2]), Some("fr/d fr/ee"));
            for native in [false, true] {
                let mut midi = sab(&[prefix, "rgar", "des"], native, false);
                for track in &mut midi.tracks {
                    for event in &mut track.events {
                        if let Kind::NoteOn(note) = &mut event.kind {
                            if note.lyrics[0].raw == prefix {
                                note.lyrics[0].syllabic = Some(metadata.clone());
                            }
                        }
                    }
                }
                let before = format!("{midi:?}");
                for profile in [FR, PronunciationProfile::Automatic] {
                    let result = convert_midi_with_profile(
                        &midi,
                        "english",
                        None,
                        ExportTarget::Ustx,
                        profile,
                    );
                    assert!(result.ok);
                    for part in &model(&result).voice_parts {
                        assert_eq!(part.notes[1].lyric, "rgar[fr/r fr/g fr/ah fr/r]");
                        assert_eq!(part.notes[2].lyric, "des[fr/d fr/ee]");
                    }
                }
                assert_eq!(format!("{midi:?}"), before);
            }
        }
    }
}

#[test]
fn short_echoes_cannot_claim_the_head_of_a_longer_audited_word() {
    let mut notes = direct_notes(&["tu", "crois", "a", "mou", "ou", "ours"]);
    direct_apply(&mut notes);
    assert_eq!(phones(&notes[5]), Some("fr/ou fr/r"));
}

#[test]
fn crois_a_requires_the_written_present_tense_context() {
    use verse_lib::engine::midi::Syllabic;
    let mut unknown = direct_notes(&["crois", "a"]);
    edit_source(&mut unknown[0]).syllabic = Some(Syllabic::Begin);
    edit_source(&mut unknown[1]).syllabic = Some(Syllabic::End);
    let before = unknown.clone();
    direct_apply(&mut unknown);
    assert_eq!(unknown, before, "croisa could be a different written word");
    for boundary in ["none", "row", "verse", "gap", "punctuation", "manual"] {
        let mut notes = direct_notes(&["tu", "crois", "a"]);
        edit_source(&mut notes[1]).syllabic = Some(Syllabic::Begin);
        edit_source(&mut notes[2]).syllabic = Some(Syllabic::End);
        match boundary {
            "row" => edit_source(&mut notes[0]).lane = "other".into(),
            "verse" => edit_source(&mut notes[0]).verse = 2,
            "gap" => notes[0].duration_ticks -= 1,
            "punctuation" => {
                edit_source(&mut notes[0]).state =
                    verse_lib::engine::midi::LyricState::Text("tu,".into())
            }
            "manual" => {
                edit_source(&mut notes[0]).state =
                    verse_lib::engine::midi::LyricState::Text("tu[fr/t fr/uh]".into())
            }
            _ => {}
        }
        let before = notes.clone();
        direct_apply(&mut notes);
        if boundary == "none" {
            assert_eq!(phones(&notes[1]), Some("fr/k fr/r fr/w fr/ah"));
            assert_eq!(phones(&notes[2]), Some("fr/ah"));
        } else {
            assert_eq!(&notes[1..], &before[1..], "{boundary}");
        }
    }
}

#[test]
fn audited_elisions_and_question_hyphens_are_profile_consistent() {
    for word in ["j'aboie", "qu'est‐ce", "qu'est‑ce", "qu’est—ce"] {
        let expected = if word.starts_with("j'") {
            "fr/j fr/ah fr/b fr/w fr/ah"
        } else {
            "fr/k fr/ae fr/s"
        };
        for native in [false, true] {
            let midi = sab(&[word], native, false);
            for profile in [FR, PronunciationProfile::Automatic] {
                let result =
                    convert_midi_with_profile(&midi, "english", None, ExportTarget::Ustx, profile);
                assert!(result.ok);
                for part in &model(&result).voice_parts {
                    assert!(
                        part.notes[0].lyric.ends_with(&format!("[{expected}]")),
                        "{word}: {:?}",
                        part.notes
                    );
                }
            }
        }
    }
}

#[test]
fn automatic_keeps_an_unmarked_audited_word_in_one_language() {
    for native in [false, true] {
        let midi = sab(&["une", "gre", "nad'"], native, false);
        let result = convert_midi_with_profile(
            &midi,
            "english",
            None,
            ExportTarget::Ustx,
            PronunciationProfile::Automatic,
        );
        assert!(result.ok);
        for part in &model(&result).voice_parts {
            assert_eq!(part.notes[1].lyric, "gre[fr/g fr/r fr/ee]");
            assert_eq!(part.notes[2].lyric, "nad[fr/n fr/ah fr/d]");
        }
    }
}

#[test]
fn contextual_sung_layout_matrix_in_both_score_formats() {
    // Synthetic isolated words: expected phones come from the FR-004 contract,
    // including contexts that previously received a wrong dictionary reading.
    let cases: &[(&[&str], &[&str])] = &[
        (
            &["vil", "lebla", "far", "de"],
            &["v ih", "l b l ah", "f ah r", "d ee"],
        ),
        (&["na", "ni", "mal"], &["n ah", "n ih", "m ah l"]),
        (&["tu", "crois", "a"], &["t uh", "k r w ah", "ah"]),
        (&["re", "garde"], &["r ee", "g ah r d"]),
        (&["rgar", "des"], &["r g ah r", "d ee"]),
        (&["que", "tu"], &["k ee", "t uh"]),
        (&["mon", "tre", "rai"], &["m on", "t r ee", "r eh"]),
        (&["fris", "sonne"], &["f r ih", "s oo n"]),
        (&["u", "ne"], &["uh", "n ee"]),
        (&["ra", "ge"], &["r ah", "j ee"]),
        (&["som", "meille"], &["s oo", "m ae y"]),
        (&["j'a", "boie"], &["j ah", "b w ah"]),
        (&["là", "a"], &["l ah", "ah"]),
        (&["sais", "tu"], &["s ae", "t uh"]),
        (&["gre", "nad"], &["g r ee", "n ah d"]),
        (&["regardes"], &["r ee g ah r d"]),
        (&["mords"], &["m oo r"]),
        (&["soupçonnes"], &["s ou p s oo n"]),
        (&["qu'est-ce"], &["k ae s"]),
        (&["qu'est"], &["k ae"]),
        (&["aboie"], &["ah b w ah"]),
        (&["j'i", "rai"], &["j ih", "r ae"]),
        (&["rai", "son"], &["r ae", "z on"]),
        (&["s'a", "chève"], &["s ah", "sh ae v"]),
        (&["gar", "de", "rai"], &["g ah r", "d ee", "r ae"]),
        (
            &["j'ef", "fa", "ce", "rai"],
            &["j ae", "f ah", "s ee", "r ae"],
        ),
        (&["for", "ce"], &["f oo r", "s ee"]),
        (&["tê", "te"], &["t ae", "t ee"]),
        (&["bles", "su", "re"], &["b l ae", "s uh", "r ee"]),
        (&["cou", "rants", "an", "an"], &["k ou", "r en", "en", "en"]),
        (&["cou", "rant", "an", "an"], &["k ou", "r en", "en", "en"]),
        (&["jours", "ou", "ours"], &["j ou", "ou", "ou r"]),
        (&["jours", "ou", "our"], &["j ou", "ou", "ou r"]),
        (&["par", "ti", "i", "ir"], &["p ah r", "t ih", "ih", "ih r"]),
        (&["tra", "a", "ce"], &["t r ah", "ah", "s ee"]),
        (&["es", "pa", "a", "ace"], &["ae s", "p ah", "ah", "ah s"]),
        (&["pre", "sse", "e"], &["p r ae", "s ee", "ee"]),
        (&["l'e", "xi", "il"], &["l ae", "g z ih", "ih l"]),
        (&["l'em", "prein", "te"], &["l en", "p r in", "t ee"]),
        (&["trom", "pet", "tes"], &["t r on", "p ae", "t ee"]),
        (&["trom", "pet", "te"], &["t r on", "p ae", "t ee"]),
        (&["a", "mou", "ou", "ours"], &["ah", "m ou", "ou", "ou r"]),
        (&["a", "mou", "ou", "our"], &["ah", "m ou", "ou", "ou r"]),
        (&["gar", "de"], &["g ah r", "d ee"]),
        (&["tem", "pête"], &["t en", "p ae t"]),
        (&["cou", "rant"], &["k ou", "r en"]),
        (&["pli", "er"], &["p l ih", "y eh"]),
        (&["an", "nées"], &["ah", "n eh"]),
        (&["lais", "se"], &["l ae", "s ee"]),
        (&["mi", "nutes"], &["m ih", "n uh t"]),
        (&["souf", "flant"], &["s ou", "f l en"]),
        (&["cour", "ber"], &["k ou r", "b eh"]),
        (&["tes", "te"], &["t ae s", "t ee"]),
        (&["bri", "ser"], &["b r ih", "z eh"]),
        (&["cher", "cher"], &["sh ae r", "sh eh"]),
        (&["ge", "nou"], &["j ee", "n ou"]),
        (&["des", "sus"], &["d ee", "s uh"]),
        (&["Ouh"], &["ou"]),
    ];
    for &(words, phones) in cases {
        let expected: Vec<_> = words
            .iter()
            .zip(phones)
            .map(|(word, phones)| {
                format!(
                    "{}[{}]",
                    word.to_lowercase(),
                    phones
                        .split_whitespace()
                        .map(|p| format!("fr/{p}"))
                        .collect::<Vec<_>>()
                        .join(" ")
                )
            })
            .collect();
        let expected: Vec<_> = expected.iter().map(String::as_str).collect();
        for native in [false, true] {
            assert_lanes(&sab(words, native, false), &expected);
        }
    }
}

fn direct_notes(words: &[&str]) -> Vec<verse_lib::engine::projection::ProjectedNote> {
    use verse_lib::engine::{midi::Lyric, projection::ProjectedNote};
    words
        .iter()
        .enumerate()
        .map(|(i, word)| ProjectedNote {
            performance: None,
            pronunciation_language: None,
            source_evidence: None,
            onset_ticks: i as u32 * 480,
            duration_ticks: 480,
            pitch: 60 + i as u8,
            lyric: ProjectedLyric::Source(Box::new(Lyric::text(
                format!("lyric-{i}"),
                (*word).into(),
            ))),
        })
        .collect()
}

fn direct_apply(
    notes: &mut [verse_lib::engine::projection::ProjectedNote],
) -> Vec<verse_lib::engine::convert::Diagnostic> {
    french::apply(
        notes,
        &(0..notes.len())
            .map(|i| format!("note-{i}"))
            .collect::<Vec<_>>(),
    )
}

fn edit_source(
    note: &mut verse_lib::engine::projection::ProjectedNote,
) -> &mut verse_lib::engine::midi::Lyric {
    let ProjectedLyric::Source(source) = &mut note.lyric else {
        panic!("expected original")
    };
    source
}

fn phones(note: &verse_lib::engine::projection::ProjectedNote) -> Option<&str> {
    match &note.lyric {
        ProjectedLyric::Pronounced { phonemes, .. } => Some(phonemes),
        _ => None,
    }
}

#[test]
fn only_audited_end_slots_can_support_sung_echoes_and_schwas() {
    use verse_lib::engine::midi::Syllabic;
    for (words, slot, expected) in [
        (vec!["rê", "ê", "ve"], 0, "fr/v fr/ee"),
        (vec!["mu", "u", "ur"], 0, "fr/uh fr/r"),
        (vec!["mur", "mu", "u", "ure"], 1, "fr/uh fr/r"),
        (vec!["vent", "en", "ent"], 0, "fr/en"),
        (vec!["fond", "on", "on"], 1, "fr/on"),
        (vec!["ju", "ure"], 0, "fr/uh fr/r"),
        (vec!["m'ar", "rê", "te"], 1, "fr/t fr/ee"),
        (vec!["bles", "su", "re"], 1, "fr/r fr/ee"),
        (vec!["trom", "pet", "tes"], 1, "fr/t fr/ee"),
        (vec!["tê", "te"], 0, "fr/t fr/ee"),
        (vec!["lais", "se"], 0, "fr/s fr/ee"),
        (vec!["cou", "rants", "an", "an"], 1, "fr/en"),
    ] {
        let mut notes = direct_notes(&words);
        edit_source(&mut notes[slot]).syllabic = Some(Syllabic::End);
        let before = notes.clone();
        let diagnostics = direct_apply(&mut notes);
        assert_eq!(phones(notes.last().unwrap()), Some(expected), "{words:?}");
        assert!(!diagnostics.iter().any(|d| d.code == french::UNSUPPORTED));
        for (note, original) in notes.iter().zip(&before) {
            assert_eq!(
                (note.onset_ticks, note.duration_ticks, note.pitch),
                (
                    original.onset_ticks,
                    original.duration_ticks,
                    original.pitch
                )
            );
            let ProjectedLyric::Pronounced { source, .. } = &note.lyric else {
                panic!("{note:?}")
            };
            assert_eq!(ProjectedLyric::Source(source.clone()), original.lyric);
        }
    }
    for (words, slot) in [(vec!["rê", "ê", "ve"], 1), (vec!["j'i", "rai"], 0)] {
        let mut notes = direct_notes(&words);
        edit_source(&mut notes[slot]).syllabic = Some(Syllabic::End);
        assert!(direct_apply(&mut notes)
            .iter()
            .any(|d| d.code == french::UNSUPPORTED));
    }
}

#[test]
fn exact_layouts_reject_independent_rows_verses_manual_hints_and_unknowns() {
    use verse_lib::engine::midi::Syllabic;
    for boundary in [
        "single",
        "row",
        "verse",
        "manual",
        "unknown",
        "rest",
        "punctuation",
    ] {
        let mut notes = direct_notes(&["j'i", "rai"]);
        match boundary {
            "single" => edit_source(&mut notes[0]).syllabic = Some(Syllabic::Single),
            "row" => edit_source(&mut notes[1]).lane = "2".into(),
            "verse" => edit_source(&mut notes[1]).verse = 2,
            "manual" => notes[0] = direct_notes(&["j'i[fr/j fr/ih]"]).remove(0),
            "unknown" => notes[0] = direct_notes(&["zyx"]).remove(0),
            "rest" => notes[1].onset_ticks += 240,
            "punctuation" => notes[0] = direct_notes(&["j'i,"]).remove(0),
            _ => unreachable!(),
        }
        let original = notes.clone();
        direct_apply(&mut notes);
        assert_eq!(notes, original, "{boundary}");
    }
    let mut other_verse = direct_notes(&["bon", "jour"]);
    edit_source(&mut other_verse[0]).syllabic = Some(Syllabic::Begin);
    edit_source(&mut other_verse[1]).syllabic = Some(Syllabic::End);
    edit_source(&mut other_verse[1]).verse = 2;
    let original = other_verse.clone();
    direct_apply(&mut other_verse);
    assert_eq!(
        other_verse, original,
        "whole-word fallback must also respect the verse"
    );
}

#[test]
fn complete_written_layout_across_rest_uses_independent_hints() {
    use verse_lib::engine::midi::Syllabic;
    let mut notes = direct_notes(&["fond", "on", "on"]);
    for (note, syllabic) in notes
        .iter_mut()
        .zip([Syllabic::Begin, Syllabic::Middle, Syllabic::End])
    {
        edit_source(note).syllabic = Some(syllabic);
    }
    notes[0].duration_ticks = 240;
    let original = notes.clone();
    assert!(!direct_apply(&mut notes)
        .iter()
        .any(|d| d.code == french::UNSUPPORTED));
    assert_eq!(
        notes.iter().map(phones).collect::<Vec<_>>(),
        [Some("fr/f fr/on"), Some("fr/on"), Some("fr/on")]
    );
    for (a, b) in notes.iter().zip(original) {
        assert_eq!(
            (a.onset_ticks, a.duration_ticks, a.pitch),
            (b.onset_ticks, b.duration_ticks, b.pitch)
        );
        assert!(!a.lyric.continues_previous_note());
    }
}

#[test]
fn packed_vowels_and_explicit_echoes_keep_real_holds_in_both_formats() {
    for native in [false, true] {
        for (words, expected) in [
            (
                vec!["rai", "sons'a", "", "chève"],
                vec![
                    "rai[fr/r fr/ae]",
                    "sons'a[fr/z fr/on fr/s fr/ah]",
                    "+~",
                    "chève[fr/sh fr/ae fr/v]",
                ],
            ),
            (
                vec!["es", "pa", "", "ace"],
                vec!["es[fr/ae fr/s]", "pa[fr/p fr/ah]", "+~", "ace[fr/ah fr/s]"],
            ),
        ] {
            // Author native evidence in the source, so adapter-owned continuity
            // and the selected lyric agree. MusicXML retains its legacy seam.
            let mut midi = sab_with_extension(&words, native, false, Some(1));
            for track in midi.tracks.iter_mut().filter(|_| !native) {
                for (i, note) in track
                    .events
                    .iter_mut()
                    .filter_map(|event| {
                        if let Kind::NoteOn(note) = &mut event.kind {
                            Some(note)
                        } else {
                            None
                        }
                    })
                    .enumerate()
                {
                    if i == 1 {
                        note.lyrics[0].extend_ticks = Some(480);
                    } else if i == 2 {
                        note.lyrics.clear();
                    }
                }
            }
            assert_lanes(&midi, &expected);
        }
    }
}

#[test]
fn proven_phrase_and_punctuation_evidence_never_relocate_a_consonant() {
    use verse_lib::engine::midi::Syllabic;
    let mut notes = direct_notes(&["tout", "au", "bout", "de"]);
    edit_source(&mut notes[2]).syllabic = Some(Syllabic::Begin);
    edit_source(&mut notes[3]).syllabic = Some(Syllabic::End);
    direct_apply(&mut notes);
    assert_eq!(
        notes.iter().map(phones).collect::<Vec<_>>(),
        [
            Some("fr/t fr/ou"),
            Some("fr/t fr/oh"),
            Some("fr/b fr/ou"),
            Some("fr/d fr/ee")
        ]
    );
    let mut unknown = direct_notes(&["bout", "de"]);
    edit_source(&mut unknown[0]).syllabic = Some(Syllabic::Begin);
    edit_source(&mut unknown[1]).syllabic = Some(Syllabic::End);
    let before = unknown.clone();
    direct_apply(&mut unknown);
    assert_eq!(unknown, before);
    let mut punctuation = direct_notes(&["laisse,", "se,"]);
    edit_source(&mut punctuation[1]).syllabic = Some(Syllabic::End);
    direct_apply(&mut punctuation);
    assert_eq!(phones(&punctuation[0]), Some("fr/l fr/ae fr/s"));
    assert_eq!(phones(&punctuation[1]), Some("fr/s fr/ee"));
}

#[test]
fn verse_labels_require_matching_explicit_verse_and_keep_literal_variants() {
    for (word, verse, expected) in [
        ("1.Et", 1, Some("fr/eh")),
        ("2.Et", 2, Some("fr/eh")),
        ("3.Et", 1, None),
        ("02.Et", 2, None),
        ("2.rêves(2)", 2, Some("fr/r fr/ae fr/v fr/ee")),
        ("rêves(2)", 1, Some("fr/r fr/ae fr/v fr/ee")),
        ("2.Et[manual]", 2, None),
    ] {
        let mut notes = direct_notes(&[word]);
        edit_source(&mut notes[0]).verse = verse;
        edit_source(&mut notes[0]).verse_from_score = true;
        let original = notes[0].lyric.clone();
        direct_apply(&mut notes);
        assert_eq!(phones(&notes[0]), expected, "{word}");
        if let ProjectedLyric::Pronounced { source, .. } = &notes[0].lyric {
            assert_eq!(ProjectedLyric::Source(source.clone()), original);
        } else {
            assert_eq!(notes[0].lyric, original);
        }
    }
}

fn divided_word() -> Midi {
    divided_phrase(&["chan", "ger"])
}

fn divided_phrase(words: &[&str]) -> Midi {
    let mut midi = sab(words, true, false);
    let original = midi.tracks[0].clone();
    let mut head = original.clone();
    let mut tail = original;
    head.events.retain(|e| match &e.kind {
        Kind::NoteOn(_) => e.tick == 0,
        Kind::NoteOff(_) => e.tick == 480,
        _ => false,
    });
    tail.events.retain(|e| match &e.kind {
        Kind::NoteOn(_) => e.tick >= 480,
        Kind::NoteOff(_) => e.tick >= 960,
        _ => false,
    });
    head.id = "separated-chord-member-a".into();
    tail.id = "continuing-source-line".into();
    let mut copy = head.clone();
    copy.id = "separated-chord-member-b".into();
    for event in &mut copy.events {
        match &mut event.kind {
            Kind::NoteOn(note) => {
                note.source.id.push_str("-copy");
                note.key = Some(67);
            }
            Kind::NoteOff(note) => {
                note.source_id.as_mut().unwrap().push_str("-copy");
                note.key = Some(67);
            }
            _ => {}
        }
    }
    midi.tracks = vec![tail, head, copy];
    // Deliberately identical display names cannot establish a context domain.
    for track in &mut midi.tracks {
        track.name = "Same display name".into();
    }
    midi.topology = verse_lib::engine::midi::SourceTopology::from_tracks(&midi.tracks);
    midi
}

fn mark_explicit_changer(midi: &mut Midi) {
    for track in &mut midi.tracks {
        for event in &mut track.events {
            let Kind::NoteOn(note) = &mut event.kind else {
                continue;
            };
            for lyric in &mut note.lyrics {
                lyric.syllabic = match lyric.raw.as_str() {
                    "chan" => Some(Syllabic::Begin),
                    "ger" => Some(Syllabic::End),
                    _ => lyric.syllabic.clone(),
                };
            }
        }
    }
}

#[test]
fn automatic_cross_member_word_uses_the_following_french_phrase() {
    use verse_lib::engine::projection::PronunciationLanguage;
    let midi = divided_phrase(&["chan", "ger", "de", "terre", "ou", "de", "ville"]);
    for target in [ExportTarget::Ustx, ExportTarget::Svp] {
        let result = convert_midi_with_profile(
            &midi,
            "english",
            None,
            target,
            PronunciationProfile::Automatic,
        );
        assert!(result.ok, "{:?}", result.msg);
        let tracks = result.svp.unwrap().tracks;
        assert_eq!(tracks.len(), 3);
        for (track, expected) in tracks
            .iter()
            .zip(["fr/j fr/eh", "fr/sh fr/en", "fr/sh fr/en"])
        {
            let note = &track.notes[0];
            assert_eq!(
                note.pronunciation_language,
                Some(PronunciationLanguage::French)
            );
            if target == ExportTarget::Ustx {
                assert_eq!(phones(note), Some(expected));
            }
        }
    }
}

#[test]
fn automatic_cross_member_context_does_not_absorb_english_word_or_query_it() {
    use verse_lib::engine::projection::PronunciationLanguage;
    let midi = divided_phrase(&["for", "ce", "que", "tu"]);
    let predictor = MockLiaison::new(Ok(Label::None));
    let result = convert_midi_with_predictor(
        &midi,
        "english",
        None,
        ExportTarget::Ustx,
        PronunciationProfile::Automatic,
        Some(&predictor),
    );
    assert!(result.ok, "{:?}", result.msg);
    let tracks = result.svp.unwrap().tracks;
    for track in &tracks[1..] {
        assert_eq!(
            track.notes[0].pronunciation_language,
            Some(PronunciationLanguage::English),
            "an unmarked English head remains English across French context"
        );
    }
    let calls = predictor.calls.lock().unwrap();
    assert!(
        calls
            .iter()
            .all(|phrase| !phrase.iter().any(|word| word == "for" || word == "force")),
        "English source text cannot enter a French provider request: {calls:?}"
    );
}

#[test]
fn lectura_complete_tes_yeux_across_technical_members_does_not_need_a_layout() {
    use verse_lib::engine::midi::{LyricState, Syllabic};
    for response in [Ok(Label::Lz), Ok(Label::None), Err(Failure::Limit)] {
        let mut midi = divided_word();
        for (index, track) in midi.tracks.iter_mut().enumerate() {
            for event in &mut track.events {
                if let Kind::NoteOn(note) = &mut event.kind {
                    for lyric in &mut note.lyrics {
                        let word = if index == 0 { "yeux" } else { "tes" };
                        lyric.raw = word.into();
                        lyric.state = LyricState::Text(word.into());
                        lyric.syllabic = Some(Syllabic::Single);
                    }
                }
            }
        }
        let predictor = MockLiaison::new(response);
        let outcome = verse_lib::engine::convert::convert_midi_with_predictor(
            &midi,
            "english",
            None,
            ExportTarget::Ustx,
            FR,
            Some(&predictor),
        );
        assert!(outcome.ok, "{:?}", outcome.msg);
        assert_eq!(*predictor.calls.lock().unwrap(), vec![vec!["tes", "yeux"]]);
        assert_eq!(
            outcome
                .source_warnings
                .iter()
                .any(|d| d.code == "FRENCH_LIAISON_PHRASE_LIMIT"),
            response.is_err()
        );
        assert_eq!(
            phones(&outcome.svp.unwrap().tracks[0].notes[0]),
            Some(if response != Ok(Label::None) {
                "fr/z fr/y fr/ee"
            } else {
                "fr/y fr/ee"
            })
        );
    }
}

#[test]
fn lectura_context_keeps_chan_ger_authorization_without_borrowing_a_gap_spanning_word() {
    use verse_lib::engine::midi::Syllabic;
    let mut midi = divided_word();
    mark_explicit_changer(&mut midi);
    let extra = sab(&["a", "mours"], true, false).tracks.remove(0);
    for (index, word) in ["a", "mours"].iter().enumerate() {
        let mut track = extra.clone();
        track.id = format!("gap-member-{index}");
        track.events.retain(|event| match &event.kind {
            Kind::NoteOn(n) => n.lyrics.iter().any(|l| l.raw == *word),
            Kind::NoteOff(_) => event.tick == (index as u32 + 1) * 480,
            _ => false,
        });
        for event in &mut track.events {
            event.tick += if index == 0 { 1440 } else { 1920 };
            match &mut event.kind {
                Kind::NoteOn(note) => {
                    note.source.id.push_str("-gap");
                    for lyric in &mut note.lyrics {
                        lyric.id.push_str("-gap");
                        lyric.syllabic = Some(if index == 0 {
                            Syllabic::Begin
                        } else {
                            Syllabic::End
                        });
                    }
                }
                Kind::NoteOff(note) => note.source_id.as_mut().unwrap().push_str("-gap"),
                _ => {}
            }
        }
        midi.tracks.push(track);
    }
    midi.topology = verse_lib::engine::midi::SourceTopology::from_tracks(&midi.tracks);
    let local = convert(&midi);
    let predictor = MockLiaison::new(Ok(Label::None));
    let remote = verse_lib::engine::convert::convert_midi_with_predictor(
        &midi,
        "english",
        None,
        ExportTarget::Ustx,
        FR,
        Some(&predictor),
    );
    assert!(local.ok && remote.ok, "{:?}", remote.msg);
    let before = local.svp.unwrap();
    let after = remote.svp.unwrap();
    assert_eq!(phones(&after.tracks[1].notes[0]), Some("fr/sh fr/en"));
    for (original, actual) in before.tracks.iter().zip(&after.tracks) {
        assert_eq!(original.notes, actual.notes);
    }
    assert!(!predictor
        .calls
        .lock()
        .unwrap()
        .iter()
        .flatten()
        .any(|word| word == "amours"));
}

#[test]
fn divided_word_uses_written_provenance_without_changing_ownership_or_geometry() {
    for explicit in [false, true] {
        let mut midi = divided_word();
        if explicit {
            for (i, track) in midi.tracks.iter_mut().enumerate() {
                for event in &mut track.events {
                    if let Kind::NoteOn(note) = &mut event.kind {
                        note.lyrics[0].syllabic = Some(if i == 0 {
                            verse_lib::engine::midi::Syllabic::End
                        } else {
                            verse_lib::engine::midi::Syllabic::Begin
                        });
                    }
                }
            }
        }
        let before = format!("{midi:?}");
        let result = convert(&midi);
        let default = convert_midi_with_target(&midi, "english", None, ExportTarget::Ustx);
        let project = result.svp.as_ref().unwrap();
        assert_eq!(project.tracks.len(), 3);
        assert_eq!(
            project
                .tracks
                .iter()
                .flat_map(|t| &t.notes)
                .map(phones)
                .collect::<Vec<_>>(),
            [Some("fr/j fr/eh"), Some("fr/sh fr/en"), Some("fr/sh fr/en")]
        );
        assert_eq!(result.projection, default.projection);
        assert_eq!(result.topology, default.topology);
        assert_eq!(format!("{midi:?}"), before);
        for (actual, original) in model(&result)
            .voice_parts
            .iter()
            .zip(model(&default).voice_parts)
        {
            assert_eq!(actual.name, original.name);
            for (actual, original) in actual.notes.iter().zip(original.notes) {
                assert_eq!(
                    (actual.position, actual.duration, actual.tone),
                    (original.position, original.duration, original.tone)
                );
                assert_eq!(actual.pitch, original.pitch);
                assert_eq!(actual.vibrato, original.vibrato);
            }
        }
        for track in &result.tracks {
            assert_eq!(
                track
                    .warnings
                    .iter()
                    .filter(|d| d.code == french::APPLIED)
                    .count(),
                1
            );
            assert!(!track.warnings.iter().any(|d| d.code == french::UNSUPPORTED));
            assert!(track
                .warnings
                .iter()
                .filter(|d| d.code == french::APPLIED)
                .all(|d| d
                    .source_id
                    .as_ref()
                    .is_some_and(|id| id.contains(&track.source_id))));
        }
    }
}

#[test]
fn divided_context_rejects_other_domains_competing_identity_and_manual_input() {
    use verse_lib::engine::midi::Syllabic;
    for boundary in [
        "part",
        "staff",
        "voice",
        "row",
        "verse",
        "repeat",
        "identity",
        "single",
        "manual",
        "gap",
        "duration",
        "missing-provenance",
    ] {
        let mut midi = divided_word();
        if boundary == "identity" {
            for event in &mut midi.tracks[2].events {
                if let Kind::NoteOn(note) = &mut event.kind {
                    note.lyrics[0].id.push_str("-unrelated");
                }
            }
        } else if boundary == "duration" {
            for event in &mut midi.tracks[2].events {
                if matches!(event.kind, Kind::NoteOff(_)) {
                    event.tick -= 240;
                }
            }
        } else {
            for event in &mut midi.tracks[0].events {
                if boundary == "gap" {
                    event.tick += 240;
                }
                if let Kind::NoteOn(note) = &mut event.kind {
                    match boundary {
                        "part" => note.source.part_id = Some("another".into()),
                        "staff" => note.source.staff_id = Some("another".into()),
                        "voice" => note.source.voice = Some("another".into()),
                        "missing-provenance" => note.source.voice = None,
                        "row" => note.lyrics[0].lane = "2".into(),
                        "verse" => note.lyrics[0].verse = 2,
                        "repeat" => note.source.occurrence = 1,
                        "single" => note.lyrics[0].syllabic = Some(Syllabic::Single),
                        "manual" => {
                            note.lyrics[0].state =
                                verse_lib::engine::midi::LyricState::Text("ger[manual]".into())
                        }
                        "gap" => {}
                        _ => unreachable!(),
                    }
                }
            }
        }
        let result = convert(&midi);
        assert!(
            result
                .svp
                .as_ref()
                .unwrap()
                .tracks
                .iter()
                .flat_map(|t| &t.notes)
                .all(|note| phones(note) != Some("fr/sh fr/en")),
            "{boundary}"
        );
        assert!(
            !result
                .tracks
                .iter()
                .flat_map(|t| &t.warnings)
                .any(|d| d.message.contains("matching written lyric provenance")),
            "{boundary}"
        );
    }
}

#[test]
fn overlapping_source_material_blocks_cross_member_context() {
    let mut midi = divided_word();
    // A different written lyric is still sounding when the supposed successor
    // begins; onset order alone cannot establish an independent lexical chain.
    let mut rival = midi.tracks[1].clone();
    rival.id = "competing-material".into();
    for event in &mut rival.events {
        event.tick += 240;
        match &mut event.kind {
            Kind::NoteOn(note) => {
                note.source.id.push_str("-rival");
                note.source.chord_id = Some("other-chord".into());
                note.lyrics[0].id = "different-written-lyric".into();
            }
            Kind::NoteOff(note) => note.source_id.as_mut().unwrap().push_str("-rival"),
            _ => {}
        }
    }
    midi.tracks.push(rival);
    let result = convert(&midi);
    assert!(!result
        .tracks
        .iter()
        .flat_map(|t| &t.warnings)
        .any(|d| d.message.contains("matching written lyric provenance")));
}

#[test]
fn short_layouts_and_punctuation_cannot_consume_a_longer_explicit_word() {
    use verse_lib::engine::midi::Syllabic;
    let mut notes = direct_notes(&["gar", "de", "ra"]);
    for (note, binding) in notes
        .iter_mut()
        .zip([Syllabic::Begin, Syllabic::Middle, Syllabic::End])
    {
        edit_source(note).syllabic = Some(binding);
    }
    direct_apply(&mut notes);
    assert_ne!(phones(&notes[1]), Some("fr/d fr/ee"));
    assert_ne!(phones(&notes[0]), Some("fr/g fr/ah fr/r"));
    let mut notes = direct_notes(&["laisse,", "se", "cret"]);
    edit_source(&mut notes[1]).syllabic = Some(Syllabic::Begin);
    edit_source(&mut notes[2]).syllabic = Some(Syllabic::End);
    direct_apply(&mut notes);
    assert_ne!(phones(&notes[1]), Some("fr/s fr/ee"));
    assert_eq!(phones(&notes[0]), Some("fr/l fr/ae fr/s"));
}

#[test]
fn a_true_hold_before_a_rest_keeps_independent_complete_layout_attacks() {
    use verse_lib::engine::midi::Syllabic;
    let mut notes = direct_notes(&["gar", "", "de"]);
    edit_source(&mut notes[0]).syllabic = Some(Syllabic::Begin);
    edit_source(&mut notes[2]).syllabic = Some(Syllabic::End);
    notes[1].lyric = ProjectedLyric::Extension;
    notes[2].onset_ticks += 480;
    let geometry: Vec<_> = notes
        .iter()
        .map(|n| (n.onset_ticks, n.duration_ticks, n.pitch))
        .collect();
    direct_apply(&mut notes);
    assert_eq!(phones(&notes[0]), Some("fr/g fr/ah fr/r"));
    assert_eq!(phones(&notes[2]), Some("fr/d fr/ee"));
    assert_eq!(notes[1].lyric, ProjectedLyric::Extension);
    assert_eq!(
        notes
            .iter()
            .map(|n| (n.onset_ticks, n.duration_ticks, n.pitch))
            .collect::<Vec<_>>(),
        geometry
    );
}

#[test]
fn explicit_different_verses_cannot_absorb_a_blank_as_a_melisma() {
    use verse_lib::engine::midi::Syllabic;
    let mut notes = direct_notes(&["gar", "", "de"]);
    edit_source(&mut notes[0]).syllabic = Some(Syllabic::Begin);
    edit_source(&mut notes[2]).syllabic = Some(Syllabic::End);
    edit_source(&mut notes[2]).verse = 2;
    notes[1].lyric = ProjectedLyric::Absent;
    direct_apply(&mut notes);
    assert_eq!(notes[1].lyric, ProjectedLyric::Absent);
}

#[test]
fn score_verse_labels_cover_joined_words_and_exact_ustx_text_but_not_midi_defaults() {
    use verse_lib::engine::midi::{LyricState, Syllabic};
    for native in [false, true] {
        let mut midi = sab(&["2.Et", "2.bon", "jour"], native, false);
        for track in &mut midi.tracks {
            for event in &mut track.events {
                if let Kind::NoteOn(note) = &mut event.kind {
                    let lyric = &mut note.lyrics[0];
                    assert!(lyric.verse_from_score);
                    lyric.verse = 2;
                    lyric.lane = "2".into();
                    lyric.syllabic = match lyric.raw.as_str() {
                        "2.bon" => Some(Syllabic::Begin),
                        "jour" => Some(Syllabic::End),
                        _ => None,
                    };
                }
            }
        }
        assert_lanes(
            &midi,
            &["et[fr/eh]", "bonjour[fr/b fr/on fr/j fr/ou fr/r]", "+"],
        );
        for track in &mut midi.tracks {
            for event in &mut track.events {
                if let Kind::NoteOn(note) = &mut event.kind {
                    if note.lyrics[0].raw == "2.Et" {
                        note.lyrics[0].raw = "1.Et".into();
                        note.lyrics[0].state = LyricState::Text("1.Et".into());
                        note.lyrics[0].verse = 1;
                        note.lyrics[0].verse_from_score = false;
                    }
                }
            }
        }
        let result = convert(&midi);
        for part in model(&result).voice_parts {
            assert_eq!(part.notes[0].lyric, "1.Et");
        }
    }
    let mut midi_default = direct_notes(&["1.Et"]);
    assert!(!edit_source(&mut midi_default[0]).verse_from_score);
    direct_apply(&mut midi_default);
    assert_eq!(phones(&midi_default[0]), None);
}

#[test]
fn score_adapters_establish_numbered_verse_evidence_without_source_id_heuristics() {
    let mscx = r#"<museScore version="4.0"><Score><Division>480</Division><Part><Staff id="1"/><trackName>Voice</trackName></Part><Staff id="1"><Measure><voice><Chord><durationType>quarter</durationType><Lyrics><no>1</no><text>2.Et</text></Lyrics><Note><pitch>60</pitch><tpc>14</tpc></Note></Chord></voice></Measure></Staff></Score></museScore>"#;
    let xml = r#"<score-partwise version="4.0"><part-list><score-part id="P1"><part-name>Voice</part-name></score-part></part-list><part id="P1"><measure number="1"><attributes><divisions>1</divisions></attributes><note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><lyric number="2"><text>2.Et</text></lyric></note></measure></part></score-partwise>"#;
    for midi in [
        musescore::parse(mscx.as_bytes()).unwrap(),
        musicxml::parse(xml.as_bytes()).unwrap(),
    ] {
        let lyric = midi
            .tracks
            .iter()
            .flat_map(|t| &t.events)
            .find_map(|e| match &e.kind {
                Kind::NoteOn(n) => n.lyrics.first(),
                _ => None,
            })
            .unwrap();
        assert_eq!(lyric.verse, 2);
        assert!(lyric.verse_from_score);
        assert_eq!(
            model(&convert(&midi)).voice_parts[0].notes[0].lyric,
            "et[fr/eh]"
        );
    }
    let named = musicxml::parse(
        xml.replace("number=\"2\"", "number=\"chorus\"")
            .replace("2.Et", "1.Et")
            .as_bytes(),
    )
    .unwrap();
    assert_eq!(
        model(&convert(&named)).voice_parts[0].notes[0].lyric,
        "1.Et"
    );
}

#[test]
fn cross_member_context_respects_untexted_geometry_chord_ids_and_blank_priority() {
    use verse_lib::engine::midi::{Lyric, LyricState};
    for case in [
        "untexted-chord",
        "blank-duplicate",
        "conflict",
        "untexted-overlap",
        "untexted-other-chord",
        "missing-chord",
        "different-chord",
    ] {
        let mut midi = divided_word();
        for event in &mut midi.tracks[2].events {
            if case == "untexted-overlap" {
                event.tick += 240;
            }
            if let Kind::NoteOn(note) = &mut event.kind {
                match case {
                    "untexted-chord" | "untexted-overlap" => note.lyrics.clear(),
                    "untexted-other-chord" => {
                        note.lyrics.clear();
                        note.source.chord_id = Some("other".into());
                    }
                    "missing-chord" => note.source.chord_id = None,
                    "different-chord" => note.source.chord_id = Some("other".into()),
                    "blank-duplicate" | "conflict" => {
                        let mut duplicate = Lyric::text("duplicate", "".into());
                        if case == "conflict" {
                            duplicate.state = LyricState::Text("other".into());
                        }
                        note.lyrics.insert(0, duplicate);
                    }
                    _ => unreachable!(),
                }
            }
        }
        let result = convert(&midi);
        let accepted = ["untexted-chord", "blank-duplicate"].contains(&case);
        assert_eq!(
            result
                .tracks
                .iter()
                .flat_map(|t| &t.warnings)
                .any(|d| d.message.contains("matching written lyric provenance")),
            accepted,
            "{case}"
        );
        if case.starts_with("untexted") {
            assert!(
                result
                    .svp
                    .as_ref()
                    .unwrap()
                    .tracks
                    .iter()
                    .filter(|t| t.source_track_id == midi.tracks[2].id)
                    .flat_map(|t| &t.notes)
                    .all(|n| matches!(n.lyric, ProjectedLyric::Absent)),
                "{case}"
            );
        }
        if accepted {
            assert_eq!(
                phones(&result.svp.as_ref().unwrap().tracks[0].notes[0]),
                Some("fr/j fr/eh")
            );
            assert_eq!(
                phones(&result.svp.as_ref().unwrap().tracks[1].notes[0]),
                Some("fr/sh fr/en")
            );
        }
    }
}

#[test]
fn cross_member_liaison_uses_the_whole_source_word_and_its_boundaries() {
    use verse_lib::engine::midi::{LyricState, Syllabic};
    for boundary in [
        "les",
        "mes",
        "punctuation",
        "rest",
        "verse",
        "manual",
        "competing",
    ] {
        let mut midi = divided_word();
        for (i, track) in midi.tracks.iter_mut().enumerate() {
            for event in &mut track.events {
                event.tick += 480;
                if let Kind::NoteOn(note) = &mut event.kind {
                    let text = if i == 0 { "mours" } else { "a" };
                    note.lyrics[0].raw = text.into();
                    note.lyrics[0].state = LyricState::Text(text.into());
                    note.lyrics[0].syllabic = Some(if i == 0 {
                        Syllabic::End
                    } else {
                        Syllabic::Begin
                    });
                }
            }
        }
        let mut preceding = sab(
            &[if boundary == "mes" { "mes" } else { "les" }],
            true,
            false,
        )
        .tracks
        .remove(0);
        preceding.id = "preceding-word".into();
        for event in &mut preceding.events {
            if boundary == "rest" && matches!(event.kind, Kind::NoteOff(_)) {
                event.tick -= 240;
            }
            if let Kind::NoteOn(note) = &mut event.kind {
                note.source.id.push_str("-preceding");
                note.source.chord_id = Some("preceding-chord".into());
                note.lyrics[0].id.push_str("-preceding");
                match boundary {
                    "punctuation" => {
                        note.lyrics[0].raw = "les,".into();
                        note.lyrics[0].state = LyricState::Text("les,".into());
                    }
                    "manual" => {
                        note.lyrics[0].raw = "les[fr/l fr/eh]".into();
                        note.lyrics[0].state = LyricState::Text(note.lyrics[0].raw.clone());
                    }
                    "verse" => note.lyrics[0].verse = 2,
                    _ => {}
                }
            }
            if let Kind::NoteOff(note) = &mut event.kind {
                note.source_id.as_mut().unwrap().push_str("-preceding");
            }
        }
        if boundary == "competing" {
            let mut rival = preceding.clone();
            rival
                .events
                .retain(|e| matches!(e.kind, Kind::NoteOn(_) | Kind::NoteOff(_)));
            rival.id = "untexted-competing".into();
            for event in &mut rival.events {
                event.tick += 240;
                if let Kind::NoteOn(note) = &mut event.kind {
                    note.lyrics.clear();
                }
            }
            midi.tracks.push(rival);
        }
        midi.tracks.push(preceding);
        let predictor = MockLiaison::new(Ok(Label::None));
        let remote = verse_lib::engine::convert::convert_midi_with_predictor(
            &midi,
            "english",
            None,
            ExportTarget::Ustx,
            FR,
            Some(&predictor),
        );
        assert!(remote.ok, "{:?}", remote.msg);
        for index in [1, 2] {
            assert_ne!(
                phones(&remote.svp.as_ref().unwrap().tracks[index].notes[0]),
                Some("fr/z fr/ah"),
                "remote none: {boundary}"
            );
        }
        if ["les", "mes"].contains(&boundary) {
            assert_eq!(
                *predictor.calls.lock().unwrap(),
                vec![vec![boundary, "amours"]]
            );
        }
        let result = convert(&midi);
        for index in [1, 2] {
            let phone = phones(&result.svp.as_ref().unwrap().tracks[index].notes[0]);
            if ["les", "mes"].contains(&boundary) {
                assert_eq!(phone, Some("fr/z fr/ah"), "{boundary}");
            } else {
                assert_ne!(phone, Some("fr/z fr/ah"), "{boundary}");
            }
        }
    }
}

#[test]
fn real_mscx_and_musicxml_chords_recover_split_word_readings() {
    let mscx = r#"<museScore version="4.0"><Score><Division>480</Division><Part><Staff id="1"/><trackName>Choir</trackName></Part><Staff id="1"><Measure><voice><TimeSig><sigN>2</sigN><sigD>4</sigD></TimeSig><Chord><durationType>quarter</durationType><Lyrics><syllabic>begin</syllabic><text>chan</text></Lyrics><Note><pitch>60</pitch><tpc>14</tpc></Note><Note><pitch>64</pitch><tpc>18</tpc></Note></Chord><Chord><durationType>quarter</durationType><Lyrics><syllabic>end</syllabic><text>ger</text></Lyrics><Note><pitch>62</pitch><tpc>16</tpc></Note></Chord></voice></Measure></Staff></Score></museScore>"#;
    let xml = r#"<score-partwise version="4.0"><part-list><score-part id="P1"><part-name>Choir</part-name></score-part></part-list><part id="P1"><measure number="1"><attributes><divisions>1</divisions><time><beats>2</beats><beat-type>4</beat-type></time></attributes><note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice></note><note><chord/><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><lyric><syllabic>begin</syllabic><text>chan</text></lyric></note><note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><lyric><syllabic>end</syllabic><text>ger</text></lyric></note></measure></part></score-partwise>"#;
    for (midi, expected_notes) in [
        (musescore::parse(mscx.as_bytes()).unwrap(), 3),
        (musicxml::parse(xml.as_bytes()).unwrap(), 2),
    ] {
        let original = format!("{midi:?}");
        let result = convert(&midi);
        let notes: Vec<_> = result
            .svp
            .as_ref()
            .unwrap()
            .tracks
            .iter()
            .flat_map(|t| &t.notes)
            .collect();
        assert_eq!(notes.len(), expected_notes);
        let default = convert_midi_with_target(&midi, "english", None, ExportTarget::Ustx);
        assert_eq!(result.projection, default.projection);
        assert_eq!(
            midi.tracks
                .iter()
                .flat_map(|t| &t.events)
                .filter(|e| matches!(e.kind, Kind::NoteOn(_)))
                .count(),
            3
        );
        let heads: Vec<_> = notes
            .iter()
            .filter(|n| n.onset_ticks == 0 && phones(n).is_some())
            .collect();
        assert!(!heads.is_empty());
        assert!(heads.iter().all(|n| phones(n) == Some("fr/sh fr/en")));
        assert_eq!(
            phones(
                notes
                    .iter()
                    .find(|n| n.onset_ticks == midi.ticks_per_beat as u32)
                    .unwrap()
            ),
            Some("fr/j fr/eh")
        );
        assert!(result
            .tracks
            .iter()
            .flat_map(|t| &t.warnings)
            .any(|d| d.message.contains("matching written lyric provenance")));
        assert_eq!(format!("{midi:?}"), original);
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;")
}

/// Three independent voices, all touching quarter notes. None of the source
/// lyrics has syllabic metadata, as in the original chant arrangement.
fn sab(words: &[&str], native: bool, repeat: bool) -> Midi {
    sab_with_extension(words, native, repeat, None)
}

fn sab_with_extension(
    words: &[&str],
    native: bool,
    repeat: bool,
    extension: Option<usize>,
) -> Midi {
    let mut parts = String::new();
    let mut staves = String::new();
    for (index, name) in ["Soprano", "Alto", "Bass"].iter().enumerate() {
        let id = index + 1;
        let octave = if index == 2 { 3 } else { 4 };
        let pitch = if index == 2 { 48 } else { 60 };
        if native {
            parts.push_str(&format!("<Part><Staff id=\"{id}\"/><trackName>{name}</trackName><Instrument><trackName>{name}</trackName></Instrument></Part>"));
            let notes: String = words.iter().enumerate().map(|(i, word)| {
                let lyrics = if extension.is_some() && word.is_empty() {
                    String::new()
                } else {
                    format!("<Lyrics><text>{}</text>{}</Lyrics>", escape(word),
                        if extension == Some(i) { "<ticks>480</ticks>" } else { "" })
                };
                format!("<Chord><durationType>quarter</durationType>{lyrics}<Note><pitch>{pitch}</pitch><tpc>14</tpc></Note></Chord>")
            }).collect();
            staves.push_str(&format!("<Staff id=\"{id}\"><Measure len=\"{}/4\">{}<voice><TimeSig><sigN>{}</sigN><sigD>4</sigD></TimeSig>{notes}</voice>{}</Measure></Staff>", words.len(), if repeat { "<startRepeat/>" } else { "" }, words.len(), if repeat { "<endRepeat>2</endRepeat>" } else { "" }));
        } else {
            parts.push_str(&format!(
                "<score-part id=\"P{id}\"><part-name>{name}</part-name></score-part>"
            ));
            let notes: String = words.iter().map(|word| format!("<note><pitch><step>C</step><octave>{octave}</octave></pitch><duration>1</duration><lyric><text>{}</text></lyric></note>", escape(word))).collect();
            staves.push_str(&format!("<part id=\"P{id}\"><measure number=\"1\"><attributes><divisions>1</divisions><time><beats>{}</beats><beat-type>4</beat-type></time></attributes>{}{notes}{}</measure></part>", words.len(), if repeat { "<barline location=\"left\"><repeat direction=\"forward\"/></barline>" } else { "" }, if repeat { "<barline location=\"right\"><repeat direction=\"backward\"/></barline>" } else { "" }));
        }
    }
    if native {
        musescore::parse(format!("<museScore version=\"4.0\"><Score><Division>480</Division>{parts}{staves}</Score></museScore>").as_bytes()).unwrap()
    } else {
        musicxml::parse(format!("<score-partwise version=\"4.0\"><part-list>{parts}</part-list>{staves}</score-partwise>").as_bytes()).unwrap()
    }
}

fn convert(midi: &Midi) -> ConvertOutcome {
    let result = convert_midi_with_profile(midi, "english", None, ExportTarget::Ustx, FR);
    assert!(result.ok, "{:?}", result.msg);
    result
}

fn model(result: &ConvertOutcome) -> ustx::UstxProject {
    ustx::serialize(result.svp.as_ref().unwrap()).unwrap()
}

fn assert_lanes(midi: &Midi, expected: &[&str]) {
    let snapshot = format!("{midi:?}");
    let corrected = convert(midi);
    let output = model(&corrected);
    assert_eq!(output.voice_parts.len(), 3);
    for part in &output.voice_parts {
        assert_eq!(
            part.notes
                .iter()
                .map(|note| note.lyric.as_str())
                .collect::<Vec<_>>(),
            expected,
            "{}",
            part.name
        );
    }
    assert!(output
        .tracks
        .iter()
        .all(|track| track.phonemizer == french::PHONEMIZER));
    let baseline = convert_midi_with_target(midi, "english", None, ExportTarget::Ustx);
    let baseline_model = model(&baseline);
    for (actual, original) in output.voice_parts.iter().zip(&baseline_model.voice_parts) {
        assert_eq!(actual.notes.len(), original.notes.len());
        for (actual, original) in actual.notes.iter().zip(&original.notes) {
            assert_eq!(
                (actual.position, actual.duration, actual.tone),
                (original.position, original.duration, original.tone)
            );
            assert_eq!(actual.pitch, original.pitch);
            assert_eq!(actual.vibrato, original.vibrato);
        }
    }
    assert_eq!(output.tempos, baseline_model.tempos);
    assert_eq!(output.time_signatures, baseline_model.time_signatures);
    assert_eq!(corrected.topology, baseline.topology);
    assert_eq!(corrected.projection, baseline.projection);
    assert_eq!(format!("{midi:?}"), snapshot, "the source IR is immutable");
    let source_lyrics: Vec<_> = midi
        .tracks
        .iter()
        .flat_map(|track| &track.events)
        .filter_map(|event| match &event.kind {
            Kind::NoteOn(note) => Some(&note.lyrics),
            _ => None,
        })
        .flatten()
        .collect();
    for track in &corrected.svp.as_ref().unwrap().tracks {
        for note in &track.notes {
            if let ProjectedLyric::Source(source)
            | ProjectedLyric::Pronounced { source, .. }
            | ProjectedLyric::PronouncedSplit { source } = &note.lyric
            {
                assert!(
                    source_lyrics.iter().any(|original| **original == **source),
                    "every original field survives"
                );
            }
        }
    }
    let mut again = corrected.svp.clone().unwrap();
    for track in &mut again.tracks {
        let ids: Vec<_> = track
            .notes
            .iter()
            .enumerate()
            .map(|(i, _)| i.to_string())
            .collect();
        french::apply(&mut track.notes, &ids);
    }
    assert_eq!(
        again,
        corrected.svp.unwrap(),
        "reprocessing must be idempotent"
    );
    let repeated_conversion = convert(midi);
    assert_eq!(output, model(&repeated_conversion));
}

#[test]
fn phrase_boundaries_cannot_relocate_a_word_consonant() {
    for native in [false, true] {
        for head in ["court.", "court.’", "court!\"", "court,»"] {
            assert_lanes(
                &sab(&[head, "ou", "ourt"], native, false),
                &["court[fr/k fr/ou fr/r]", "ou[fr/ou]", "ourt"],
            );
        }
    }
}

#[test]
fn liaison_uses_whole_layout_identity_and_only_its_head_and_tail() {
    for native in [false, true] {
        assert_lanes(
            &sab(
                &["mes", "a", "mours", "tem", "pê", "tes", "amis"],
                native,
                false,
            ),
            &[
                "mes[fr/m fr/eh]",
                "a[fr/z fr/ah]",
                "mours[fr/m fr/ou fr/r]",
                "tem[fr/t fr/en]",
                "pê[fr/p fr/ae]",
                "tes[fr/t fr/ee]",
                "amis[fr/ah fr/m fr/ih]",
            ],
        );
    }
}

#[test]
fn an_eligible_liaison_pair_at_the_repeat_jump_stays_separate() {
    for native in [false, true] {
        assert_lanes(
            &sab(&["au", "tout"], native, true),
            &[
                "au[fr/oh]",
                "tout[fr/t fr/ou]",
                "au[fr/oh]",
                "tout[fr/t fr/ou]",
            ],
        );
    }
}

#[test]
fn another_source_row_inside_a_melisma_prevents_blank_absorption() {
    use verse_lib::engine::midi::{Lyric, LyricState, Syllabic};
    use verse_lib::engine::projection::ProjectedNote;
    let mut left = Lyric::text("left", "mê".into());
    left.syllabic = Some(Syllabic::Begin);
    let mut right = Lyric::text("right", "me".into());
    right.syllabic = Some(Syllabic::End);
    let mut other_row = Lyric::text("other-row", "+".into());
    other_row.state = LyricState::Continuation;
    other_row.lane = "2".into();
    let mut notes: Vec<_> = [
        ProjectedLyric::Source(Box::new(left)),
        ProjectedLyric::Absent,
        ProjectedLyric::Source(Box::new(other_row)),
        ProjectedLyric::Absent,
        ProjectedLyric::Source(Box::new(right)),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, lyric)| ProjectedNote {
        performance: None,
        pronunciation_language: None,
        source_evidence: None,
        onset_ticks: i as u32 * 480,
        duration_ticks: 480,
        pitch: 60,
        lyric,
    })
    .collect();
    let before = notes.clone();
    french::apply(
        &mut notes,
        &(0..5).map(|i| i.to_string()).collect::<Vec<_>>(),
    );
    assert_eq!(
        notes, before,
        "the other row is a boundary even between blank notes"
    );
}

#[test]
fn missing_metadata_sab_layouts_preserve_every_attack_in_both_adapters() {
    let words = [
        "chan-", "ger", "mê", "me", "pres", "se", "rê", "ves,", "tem", "pê", "tes", "rê", "ê",
        "ve,", "vent", "en", "ent,", "court", "ou", "ourt,", "fond", "on", "on,",
    ];
    let expected = [
        "chan[fr/sh fr/en]",
        "ger[fr/j fr/eh]",
        "mê[fr/m fr/ae]",
        "me[fr/m fr/ee]",
        "pres[fr/p fr/r fr/ae]",
        "se[fr/s fr/ee]",
        "rê[fr/r fr/ae]",
        "ves[fr/v fr/ee]",
        "tem[fr/t fr/en]",
        "pê[fr/p fr/ae]",
        "tes[fr/t fr/ee]",
        "rê[fr/r fr/ae]",
        "ê[fr/ae]",
        "ve[fr/v fr/ee]",
        "vent[fr/v fr/en]",
        "en[fr/en]",
        "ent[fr/en]",
        "court[fr/k fr/ou]",
        "ou[fr/ou]",
        "ourt[fr/ou fr/r]",
        "fond[fr/f fr/on]",
        "on[fr/on]",
        "on[fr/on]",
    ];
    for native in [false, true] {
        assert_lanes(&sab(&words, native, false), &expected);
    }
}

#[test]
fn lexical_endings_punctuation_nasals_and_elisions() {
    let words = [
        "blessures,",
        "murs!",
        "amours,",
        "laisses",
        "genoux.",
        "vent,",
        "court?",
        "un",
        "Un,",
        "d'un",
        "D’un!",
        "Hou",
    ];
    let expected = [
        "blessures[fr/b fr/l fr/ae fr/s fr/uh fr/r]",
        "murs[fr/m fr/uh fr/r]",
        "amours[fr/ah fr/m fr/ou fr/r]",
        "laisses[fr/l fr/ae fr/s]",
        "genoux[fr/j fr/ee fr/n fr/ou]",
        "vent[fr/v fr/en]",
        "court[fr/k fr/ou fr/r]",
        "un[fr/in]",
        "un[fr/in]",
        "d'un[fr/d fr/in]",
        "d'un[fr/d fr/in]",
        "hou[fr/ou]",
    ];
    for native in [false, true] {
        assert_lanes(&sab(&words, native, false), &expected);
    }
}

#[test]
fn closing_apostrophes_are_punctuation_but_internal_elisions_remain() {
    for native in [false, true] {
        assert_lanes(
            &sab(
                &[
                    "rêves',",
                    "RÊVES’,",
                    "d'un",
                    "D’UN’,",
                    "Tout,'",
                    "au",
                    "l'",
                    "rê'ves",
                    "J'i",
                    "rai",
                    "la",
                ],
                native,
                false,
            ),
            &[
                "rêves[fr/r fr/ae fr/v]",
                "rêves[fr/r fr/ae fr/v]",
                "d'un[fr/d fr/in]",
                "d'un[fr/d fr/in]",
                "tout[fr/t fr/ou]",
                "au[fr/oh]",
                "l'",
                "rê'ves",
                "j'i[fr/j fr/ih]",
                "rai[fr/r fr/ae]",
                "la[fr/l fr/ah]",
            ],
        );
    }
}

#[test]
fn audited_word_layouts_preserve_repeated_vowels_and_only_stated_consonants() {
    for native in [false, true] {
        assert_lanes(
            &sab(&["rêves", "ê", "ves,"], native, false),
            &["rêves[fr/r fr/ae]", "ê[fr/ae]", "ves[fr/v fr/ee]"],
        );
        assert_lanes(
            &sab(
                &[
                    "m'ar", "rê", "te,", "m’ar", "rête", "mur", "mu", "u", "ures,", "mu", "u",
                    "urs,", "ju", "ure,", "rê",
                ],
                native,
                false,
            ),
            &[
                "m'ar[fr/m fr/ah]",
                "rê[fr/r fr/ae]",
                "te[fr/t fr/ee]",
                "m'ar[fr/m fr/ah]",
                "rête[fr/r fr/ae fr/t]",
                "mur[fr/m fr/uh fr/r]",
                "mu[fr/m fr/uh]",
                "u[fr/uh]",
                "ures[fr/uh fr/r]",
                "mu[fr/m fr/uh]",
                "u[fr/uh]",
                "urs[fr/uh fr/r]",
                "ju[fr/j fr/uh]",
                "ure[fr/uh fr/r]",
                "rê[fr/r fr/ae]",
            ],
        );
        assert_lanes(
            &sab(&["mur", "mu", "u", "ure,", "mu", "u", "ur,"], native, false),
            &[
                "mur[fr/m fr/uh fr/r]",
                "mu[fr/m fr/uh]",
                "u[fr/uh]",
                "ure[fr/uh fr/r]",
                "mu[fr/m fr/uh]",
                "u[fr/uh]",
                "ur[fr/uh fr/r]",
            ],
        );
    }
}

#[test]
fn vowel_fragments_outside_the_audited_layouts_stay_unsupported() {
    let midi = sab(
        &["u", "ure,", "urs,", "la", "J'i", "zyx", "rai"],
        false,
        false,
    );
    assert_lanes(
        &midi,
        &["u", "ure,", "urs,", "la[fr/l fr/ah]", "J'i", "zyx", "rai"],
    );
    for track in convert(&midi)
        .tracks
        .iter()
        .filter(|track| track.placed > 0)
    {
        assert_eq!(
            track
                .warnings
                .iter()
                .filter(|w| w.code == french::UNSUPPORTED)
                .count(),
            6
        );
    }
}

#[test]
fn yeux_keeps_its_dictionary_vowel_and_receives_only_the_attested_leading_liaison() {
    let expected = [
        "tes[fr/t fr/ae]",
        "yeux[fr/z fr/y fr/ee]",
        "clairs[fr/k fr/l fr/ae fr/r]",
    ];
    for native in [false, true] {
        let midi = sab(&["tes", "yeux", "clairs"], native, false);
        let source = format!("{midi:?}");
        assert_lanes(&midi, &expected);
        for profile in [FR, PronunciationProfile::Automatic] {
            let outcome =
                convert_midi_with_profile(&midi, "english", None, ExportTarget::Ustx, profile);
            assert!(outcome.ok, "{:?}", outcome.msg);
            for part in &model(&outcome).voice_parts {
                assert_eq!(
                    part.notes
                        .iter()
                        .map(|note| note.lyric.as_str())
                        .collect::<Vec<_>>(),
                    expected
                );
            }
            assert!(outcome
                .tracks
                .iter()
                .flat_map(|t| &t.warnings)
                .any(|d| d.code == french::LIAISON));
        }
        assert_eq!(format!("{midi:?}"), source);
    }
    for (word, hint) in [
        ("yeux", "fr/y fr/ee"),
        ("jeu", "fr/j fr/ee"),
        ("jeux", "fr/j fr/ee"),
    ] {
        let mut notes = direct_notes(&[word]);
        direct_apply(&mut notes);
        assert_eq!(phones(&notes[0]), Some(hint));
    }
}

#[test]
fn yeux_liaison_follows_source_owned_held_tes_in_every_voice() {
    for native in [false, true] {
        let expected = if native {
            vec![
                "tes[fr/t fr/ae]",
                "+~",
                "yeux[fr/z fr/y fr/ee]",
                "clairs[fr/k fr/l fr/ae fr/r]",
            ]
        } else {
            vec![
                "tes[fr/t fr/ae]",
                "+~",
                "+~",
                "yeux[fr/z fr/y fr/ee]",
                "clairs[fr/k fr/l fr/ae fr/r]",
            ]
        };
        let midi = if native {
            sab_with_extension(&["tes", "", "yeux", "clairs"], true, false, Some(0))
        } else {
            let mut parts = String::new();
            let mut staves = String::new();
            for (index, name) in ["Soprano", "Alto", "Bass"].iter().enumerate() {
                let id = index + 1;
                parts.push_str(&format!(
                    "<score-part id=\"P{id}\"><part-name>{name}</part-name></score-part>"
                ));
                staves.push_str(&format!(r#"<part id="P{id}"><measure number="1"><attributes><divisions>2</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes>
<note><pitch><step>C</step><octave>4</octave></pitch><duration>2</duration><lyric><text>tes</text><extend type="start"/></lyric></note>
<note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration></note>
<note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><lyric><extend type="stop"/></lyric></note>
<note><pitch><step>C</step><octave>4</octave></pitch><duration>2</duration><lyric><text>yeux</text></lyric></note>
<note><pitch><step>C</step><octave>4</octave></pitch><duration>2</duration><lyric><text>clairs</text></lyric></note>
</measure></part>"#));
            }
            musicxml::parse(format!("<score-partwise version=\"4.0\"><part-list>{parts}</part-list>{staves}</score-partwise>").as_bytes()).unwrap()
        };
        assert_lanes(&midi, &expected);
        let automatic = convert_midi_with_profile(
            &midi,
            "english",
            None,
            ExportTarget::Ustx,
            PronunciationProfile::Automatic,
        );
        assert!(automatic.ok, "{:?}", automatic.msg);
        for part in &model(&automatic).voice_parts {
            assert_eq!(
                part.notes
                    .iter()
                    .map(|n| n.lyric.as_str())
                    .collect::<Vec<_>>(),
                expected
            );
        }
    }
}

#[test]
fn yeux_liaison_refuses_unowned_holds_and_source_boundaries() {
    use verse_lib::engine::midi::LineBreak;
    let midi = sab_with_extension(&["tes", "", "yeux", "clairs"], true, false, Some(0));
    let baseline = convert_midi_with_profile(
        &midi,
        "english",
        None,
        ExportTarget::Ustx,
        PronunciationProfile::Default,
    );
    for boundary in [
        "gap",
        "unknown_hold",
        "missing_link",
        "wrong_owner",
        "wrong_predecessor",
        "other_part",
        "other_voice",
        "other_occurrence",
        "conflict",
        "line_break",
        "text_instead_of_hold",
        "manual_left",
    ] {
        let mut notes = baseline.svp.as_ref().unwrap().tracks[0].notes.clone();
        match boundary {
            "gap" => notes[1].duration_ticks -= 1,
            "unknown_hold" => notes[1].source_evidence = None,
            "missing_link" => {
                notes[1]
                    .source_evidence
                    .as_mut()
                    .unwrap()
                    .origin
                    .as_mut()
                    .unwrap()
                    .continuation = None
            }
            "wrong_owner" => {
                notes[1]
                    .source_evidence
                    .as_mut()
                    .unwrap()
                    .origin
                    .as_mut()
                    .unwrap()
                    .continuation
                    .as_mut()
                    .unwrap()
                    .lyric_owner_id = "other-owner".into()
            }
            "wrong_predecessor" => {
                notes[1]
                    .source_evidence
                    .as_mut()
                    .unwrap()
                    .origin
                    .as_mut()
                    .unwrap()
                    .continuation
                    .as_mut()
                    .unwrap()
                    .predecessor_id = "other-note".into()
            }
            "other_part" => {
                notes[1]
                    .source_evidence
                    .as_mut()
                    .unwrap()
                    .origin
                    .as_mut()
                    .unwrap()
                    .source
                    .part_id = Some("other-part".into())
            }
            "other_voice" => {
                notes[1]
                    .source_evidence
                    .as_mut()
                    .unwrap()
                    .origin
                    .as_mut()
                    .unwrap()
                    .source
                    .voice = Some("other-voice".into())
            }
            "other_occurrence" => {
                notes[1]
                    .source_evidence
                    .as_mut()
                    .unwrap()
                    .origin
                    .as_mut()
                    .unwrap()
                    .source
                    .occurrence += 1
            }
            "conflict" => {
                notes[1]
                    .source_evidence
                    .as_mut()
                    .unwrap()
                    .origin
                    .as_mut()
                    .unwrap()
                    .lyric_conflict = true
            }
            "line_break" => edit_source(&mut notes[2]).line_break = Some(LineBreak::Line),
            "text_instead_of_hold" => {
                notes[1].lyric = ProjectedLyric::Source(Box::new(
                    verse_lib::engine::midi::Lyric::text("other", "mot".into()),
                ))
            }
            "manual_left" => {
                edit_source(&mut notes[0]).state =
                    verse_lib::engine::midi::LyricState::Text("tes[fr/t fr/ae]".into())
            }
            _ => unreachable!(),
        }
        let original = notes.clone();
        let predictor = MockLiaison::new(Ok(Label::None));
        let mut remote = notes.clone();
        predict(&mut remote, &predictor);
        assert_eq!(phones(&remote[2]), Some("fr/y fr/ee"), "remote {boundary}");
        assert!(
            !predictor
                .calls
                .lock()
                .unwrap()
                .iter()
                .any(|words| words.windows(2).any(|pair| pair == ["tes", "yeux"])),
            "remote {boundary}"
        );
        let diagnostics = direct_apply(&mut notes);
        assert_eq!(phones(&notes[2]), Some("fr/y fr/ee"), "{boundary}");
        assert!(
            !diagnostics.iter().any(|d| d.code == french::LIAISON),
            "{boundary}"
        );
        assert_eq!(
            (
                notes[2].onset_ticks,
                notes[2].duration_ticks,
                notes[2].pitch
            ),
            (
                original[2].onset_ticks,
                original[2].duration_ticks,
                original[2].pitch
            )
        );
    }
    let mut notes = direct_notes(&["tes", "yeux[fr/y fr/ee]"]);
    let manual = notes[1].clone();
    direct_apply(&mut notes);
    assert_eq!(notes[1], manual);
}

#[test]
fn every_supported_plural_determiner_can_link_to_yeux_without_a_written_z() {
    for left in ["mes", "tes", "ses", "les", "des", "nos", "vos", "ces"] {
        let mut notes = direct_notes(&[left, "Yeux!"]);
        let original = notes.clone();
        let diagnostics = direct_apply(&mut notes);
        assert_eq!(phones(&notes[1]), Some("fr/z fr/y fr/ee"), "{left}");
        assert!(
            diagnostics.iter().any(|d| d.code == french::LIAISON),
            "{left}"
        );
        for (note, before) in notes.iter().zip(&original) {
            assert_eq!(
                (note.onset_ticks, note.duration_ticks, note.pitch),
                (before.onset_ticks, before.duration_ticks, before.pitch)
            );
            let ProjectedLyric::Pronounced { source, .. } = &note.lyric else {
                panic!("missing hint")
            };
            assert_eq!(ProjectedLyric::Source(source.clone()), before.lyric);
        }
    }
}

#[test]
fn liaison_is_bounded_and_already_spelled_consonants_are_not_doubled() {
    let words = [
        "Tout", "au", "tout", "à", "tout", "tau", "mes", "amis", "un", "ami", "est", "un", "les",
        "hommes", "tout,", "au", "mes", "haricots",
    ];
    let expected = [
        "tout[fr/t fr/ou]",
        "au[fr/t fr/oh]",
        "tout[fr/t fr/ou]",
        "à[fr/t fr/ah]",
        "tout[fr/t fr/ou]",
        "tau[fr/t fr/oh]",
        "mes[fr/m fr/eh]",
        "amis[fr/z fr/ah fr/m fr/ih]",
        "un[fr/in]",
        "ami[fr/n fr/ah fr/m fr/ih]",
        "est[fr/ae]",
        "un[fr/t fr/in]",
        "les[fr/l fr/eh]",
        "hommes[fr/z fr/oo fr/m]",
        "tout[fr/t fr/ou]",
        "au[fr/oh]",
        "mes[fr/m fr/eh]",
        "haricots[fr/ah fr/r fr/ih fr/k fr/oh]",
    ];
    assert_lanes(&sab(&words, false, false), &expected);
}

#[test]
fn unknowns_pronounced_consonants_and_manual_hints_are_retained() {
    let midi = sab(
        &[
            "bus",
            "gaz,",
            "sud",
            "net",
            "Xylophonie!",
            "un[fr/un]",
            "rêves(2)",
        ],
        false,
        false,
    );
    assert_lanes(
        &midi,
        &[
            "bus",
            "gaz[fr/g fr/ah fr/z]",
            "sud[fr/s fr/uh fr/d]",
            "net[fr/n fr/ae fr/t]",
            "Xylophonie!",
            "un[fr/un]",
            "rêves(2)[fr/r fr/ae fr/v fr/ee]",
        ],
    );
    let outcome = convert(&midi);
    assert_eq!(
        outcome
            .tracks
            .iter()
            .flat_map(|track| &track.warnings)
            .filter(|warning| warning.code == french::UNSUPPORTED)
            .count(),
        6
    );
}

#[test]
fn repeats_reapply_from_original_source_and_preserve_musical_data() {
    for native in [false, true] {
        let midi = sab(&["mê", "me", "Tout", "au"], native, true);
        assert_lanes(
            &midi,
            &[
                "mê[fr/m fr/ae]",
                "me[fr/m fr/ee]",
                "tout[fr/t fr/ou]",
                "au[fr/t fr/oh]",
                "mê[fr/m fr/ae]",
                "me[fr/m fr/ee]",
                "tout[fr/t fr/ou]",
                "au[fr/t fr/oh]",
            ],
        );
    }
}

#[test]
fn selected_french_profile_cannot_change_svp() {
    let midi = sab(&["chan-", "ger", "Un,", "vent"], false, false);
    let default = convert_midi_with_target(&midi, "french", None, ExportTarget::Svp);
    let selected = convert_midi_with_profile(&midi, "french", None, ExportTarget::Svp, FR);
    assert_eq!(default.svp, selected.svp);
    assert_eq!(
        target::serialize_to(ExportTarget::Svp, default.svp.as_ref().unwrap()),
        target::serialize_to(ExportTarget::Svp, selected.svp.as_ref().unwrap())
    );
    assert_eq!(
        default
            .tracks
            .iter()
            .map(|t| &t.warnings)
            .collect::<Vec<_>>(),
        selected
            .tracks
            .iter()
            .map(|t| &t.warnings)
            .collect::<Vec<_>>()
    );
}

#[test]
fn broad_dictionary_normalizes_unicode_and_keeps_pronounced_exceptions() {
    for native in [false, true] {
        assert_lanes(
            &sab(
                &[
                    "FLEURS!",
                    "grand",
                    "chats",
                    "parfum",
                    "gagner",
                    "montagne",
                    "ABI\u{302}ME",
                    "d’abîme",
                    "bus(2)",
                    "fils(4)",
                ],
                native,
                false,
            ),
            &[
                "fleurs[fr/f fr/l fr/oe fr/r]",
                "grand[fr/g fr/r fr/en]",
                "chats[fr/sh fr/ah]",
                "parfum[fr/p fr/ah fr/r fr/f fr/in]",
                "gagner[fr/g fr/ah fr/n fr/y fr/eh]",
                "montagne[fr/m fr/on fr/t fr/ah fr/n fr/y]",
                "abîme[fr/ah fr/b fr/ih fr/m]",
                "d'abîme[fr/d fr/ah fr/b fr/ih fr/m]",
                "bus(2)[fr/b fr/uh fr/s]",
                "fils(4)[fr/f fr/ih fr/s]",
            ],
        );
    }
}

#[test]
fn ambiguous_homographs_and_forced_input_remain_unforced() {
    let words = [
        "bus",
        "fils",
        "président",
        "couvent",
        "plus",
        "tous",
        "?vent",
        "l'",
        "j’",
        "SP",
        "AP",
        "br",
        "R",
    ];
    assert_lanes(&sab(&words, false, false), &words);
}

#[test]
fn punctuation_parentheses_do_not_hide_words_or_erase_literal_variants() {
    assert_lanes(
        &sab(
            &["(le", "vent)", "(rêves.)", "(rêves(2))", "(l')"],
            false,
            false,
        ),
        &[
            "le[fr/l fr/ee]",
            "vent[fr/v fr/en]",
            "rêves[fr/r fr/ae fr/v]",
            "rêves(2)[fr/r fr/ae fr/v fr/ee]",
            "(l')",
        ],
    );
}

#[test]
fn dangling_dashes_protect_fragments_and_a_split_marker_is_not_a_hold() {
    assert_lanes(&sab(&["chan-", "ter"], false, false), &["chan", "ter"]);
    // The marker consumes a syllable; it cannot be skipped to find the curated
    // two-syllable rê/ves layout and leave a native + without a vowel.
    let midi = sab(&["rê", "+", "ves"], false, false);
    let result = model(&convert(&midi));
    for part in result.voice_parts {
        assert_eq!(part.notes[2].lyric, "ves");
    }
}

#[test]
fn dictionary_words_use_native_syllable_allocation_without_losing_source_evidence() {
    use verse_lib::engine::midi::{Lyric, Syllabic};
    use verse_lib::engine::projection::ProjectedNote;
    let mut left = Lyric::text("a", "bon".into());
    left.syllabic = Some(Syllabic::Begin);
    let mut right = Lyric::text("b", "jour".into());
    right.syllabic = Some(Syllabic::End);
    let mut notes = vec![
        ProjectedNote {
            performance: None,
            pronunciation_language: None,
            source_evidence: None,
            onset_ticks: 0,
            duration_ticks: 480,
            pitch: 60,
            lyric: ProjectedLyric::Source(Box::new(left.clone())),
        },
        ProjectedNote {
            performance: None,
            pronunciation_language: None,
            source_evidence: None,
            onset_ticks: 480,
            duration_ticks: 240,
            pitch: 62,
            lyric: ProjectedLyric::Absent,
        },
        ProjectedNote {
            performance: None,
            pronunciation_language: None,
            source_evidence: None,
            onset_ticks: 720,
            duration_ticks: 480,
            pitch: 64,
            lyric: ProjectedLyric::Source(Box::new(right.clone())),
        },
    ];
    for (index, note) in notes.iter_mut().enumerate() {
        let lyric_id = match &note.lyric {
            ProjectedLyric::Source(lyric) => Some(format!(
                "lyric:{}:occurrence:0:note-event:{}",
                lyric.id,
                index * 2
            )),
            _ => None,
        };
        note.source_evidence = Some(verse_lib::engine::projection::NoteEvidence {
            origin: None,
            note_id: format!("note:voice:source-{index}:occurrence:0:event:{}", index * 2),
            note_on_event_id: format!("event:voice:{}", index * 2),
            note_off_event_id: format!("event:voice:{}", index * 2 + 1),
            lyric_id,
            lyric_event_id: None,
        });
    }
    let original_evidence: Vec<_> = notes
        .iter()
        .map(|note| note.source_evidence.clone())
        .collect();
    french::apply(&mut notes, &["0".into(), "1".into(), "2".into()]);
    assert_eq!(
        notes
            .iter()
            .map(|note| note.source_evidence.clone())
            .collect::<Vec<_>>(),
        original_evidence
    );
    assert_eq!(
        notes[0].lyric,
        ProjectedLyric::Pronounced {
            source: Box::new(left),
            text: "bonjour".into(),
            phonemes: "fr/b fr/on fr/j fr/ou fr/r".into()
        }
    );
    assert_eq!(notes[1].lyric, ProjectedLyric::Extension);
    assert_eq!(
        notes[2].lyric,
        ProjectedLyric::PronouncedSplit {
            source: Box::new(right)
        }
    );
    assert!(notes[2].lyric.continues_previous_note());
    let once = notes.clone();
    french::apply(&mut notes, &["0".into(), "1".into(), "2".into()]);
    assert_eq!(notes, once);
    // A rest or another lyric row cannot be traversed by the dictionary word.
    for row in [false, true] {
        let mut broken = once.clone();
        for note in &mut broken {
            note.lyric = match &note.lyric {
                ProjectedLyric::Pronounced { source, .. }
                | ProjectedLyric::PronouncedSplit { source } => {
                    ProjectedLyric::Source(source.clone())
                }
                _ => note.lyric.clone(),
            };
        }
        if row {
            if let ProjectedLyric::Source(source) = &mut broken[2].lyric {
                source.lane = "other".into();
            }
        } else {
            broken[2].onset_ticks += 1;
        }
        french::apply(&mut broken, &["0".into(), "1".into(), "2".into()]);
        assert!(!matches!(
            broken[2].lyric,
            ProjectedLyric::PronouncedSplit { .. }
        ));
    }
}

#[test]
fn edge_separators_keep_known_attacks_with_and_without_syllabic_metadata() {
    use verse_lib::engine::midi::Syllabic;
    let expected = [
        "chan[fr/sh fr/en]",
        "ger[fr/j fr/eh]",
        "pres[fr/p fr/r fr/ae]",
        "se[fr/s fr/ee]",
        "mê[fr/m fr/ae]",
        "me[fr/m fr/ee]",
        "rê[fr/r fr/ae]",
        "ves[fr/v fr/ee]",
    ];
    for native in [false, true] {
        assert_lanes(
            &sab(
                &["chan-", "ger", "pres–", "se", "mê—", "me", "rê-", "ves"],
                native,
                false,
            ),
            &expected,
        );
        let mut midi = sab(
            &["chan", "ger", "pres", "se", "mê", "me", "rê", "ves"],
            native,
            false,
        );
        for track in &mut midi.tracks {
            for (i, note) in track
                .events
                .iter_mut()
                .filter_map(|event| match &mut event.kind {
                    Kind::NoteOn(note) => Some(note),
                    _ => None,
                })
                .enumerate()
            {
                for lyric in &mut note.lyrics {
                    lyric.syllabic = Some(if i % 2 == 0 {
                        Syllabic::Begin
                    } else {
                        Syllabic::End
                    });
                }
            }
        }
        assert_lanes(&midi, &expected);
    }
}

#[test]
fn unknown_edge_separators_are_spelling_only_in_direct_and_bundle_exports() {
    use verse_lib::bundle::BundleProject;
    for native in [false, true] {
        for dash in ['-', '‐', '‑', '‒', '–', '—', '―', '−', '﹘', '﹣', '－'] {
            let left = format!("zyx{dash}");
            let right = format!("{dash}qwv");
            let midi = sab(&[&left, &right], native, true);
            assert_lanes(&midi, &["zyx", "qwv", "zyx", "qwv"]);
            let outcome = convert(&midi);
            for track in outcome.tracks.iter().filter(|track| track.placed > 0) {
                assert_eq!(
                    track
                        .warnings
                        .iter()
                        .filter(|w| w.code == french::UNSUPPORTED)
                        .count(),
                    2
                );
            }
            let projected = outcome.svp.as_ref().unwrap();
            let before = projected.clone();
            assert!(projected
                .tracks
                .iter()
                .flat_map(|t| &t.notes)
                .all(|n| matches!(n.lyric, ProjectedLyric::Source(_))));
            let direct = target::serialize_to(ExportTarget::Ustx, projected).unwrap();
            let BundleProject::Ustx(bundle) =
                BundleProject::from_projection(ExportTarget::Ustx, projected).unwrap()
            else {
                panic!("expected USTX");
            };
            assert_eq!(direct, ustx::to_yaml(&bundle).into_bytes());
            assert_eq!(
                target::serialize_to(ExportTarget::Ustx, projected).unwrap(),
                direct
            );
            assert_eq!(projected, &before);

            // Existing Default/SVP word joining remains exactly as before.
            let default = convert_midi_with_target(&midi, "english", None, ExportTarget::Ustx);
            for part in model(&default).voice_parts {
                assert_eq!(
                    part.notes
                        .iter()
                        .map(|n| n.lyric.as_str())
                        .collect::<Vec<_>>(),
                    ["zyxqwv", "+", "zyxqwv", "+"]
                );
            }
            let svp = convert_midi_with_target(&midi, "english", None, ExportTarget::Svp);
            let selected = convert_midi_with_profile(&midi, "english", None, ExportTarget::Svp, FR);
            assert_eq!(svp.svp, selected.svp);
            assert_eq!(
                target::serialize_to(ExportTarget::Svp, svp.svp.as_ref().unwrap()),
                target::serialize_to(ExportTarget::Svp, selected.svp.as_ref().unwrap())
            );
        }
    }
}

#[test]
fn unknown_punctuation_internal_hyphens_and_manual_controls_survive_conversion() {
    let words = [
        " «Zyx-,» ",
        " (-Qwv!) ",
        "arc-en-ciel",
        "zyx-qwv",
        "-",
        "+",
        "+~",
        "?alias-",
        "mot-[phones]",
        "mot[phones]-",
    ];
    let expected = [
        " «Zyx,» ",
        " (Qwv!) ",
        "arc-en-ciel[fr/ah fr/r fr/k fr/en fr/s fr/y fr/ae fr/l]",
        "zyx-qwv",
        "-",
        "+",
        "+~",
        "?alias-",
        "mot-[phones]",
        "mot[phones]-",
    ];
    for native in [false, true] {
        // MuseScore already trims outer whitespace while parsing; the target
        // must preserve the spelling that actually reaches the source IR.
        let expected: Vec<_> = expected
            .iter()
            .map(|text| if native { text.trim() } else { *text })
            .collect();
        assert_lanes(&sab(&words, native, false), &expected);
    }
}

#[test]
fn a_dictionary_cannot_invent_a_third_vowel_for_a_three_note_word() {
    use verse_lib::engine::midi::{Lyric, Syllabic};
    use verse_lib::engine::projection::ProjectedNote;
    let mut notes: Vec<_> = [
        ("mon", Syllabic::Begin),
        ("ta", Syllabic::Middle),
        ("gne", Syllabic::End),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (text, syllabic))| {
        let mut lyric = Lyric::text(i.to_string(), text.into());
        lyric.syllabic = Some(syllabic);
        ProjectedNote {
            performance: None,
            pronunciation_language: None,
            source_evidence: None,
            onset_ticks: i as u32 * 480,
            duration_ticks: 480,
            pitch: 60,
            lyric: ProjectedLyric::Source(Box::new(lyric)),
        }
    })
    .collect();
    let before = notes.clone();
    let diagnostics = french::apply(&mut notes, &["0".into(), "1".into(), "2".into()]);
    assert_eq!(notes, before);
    assert_eq!(
        diagnostics
            .iter()
            .filter(|d| d.code == french::UNSUPPORTED)
            .count(),
        1
    );
    let unresolved = diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == french::UNSUPPORTED)
        .unwrap();
    assert!(unresolved.message.contains("montagne"));
    assert!(unresolved.message.contains("notes"));
}

#[test]
fn colloquial_french_spellings_have_local_pronunciations() {
    let mut notes = direct_notes(&["taff", "thunes", "p'tite", "zik", "bourdonnent"]);
    direct_apply(&mut notes);
    assert_eq!(phones(&notes[0]), Some("fr/t fr/ah fr/f"));
    assert_eq!(phones(&notes[1]), Some("fr/t fr/uh fr/n"));
    assert_eq!(phones(&notes[2]), Some("fr/p fr/t fr/ih fr/t"));
    assert_eq!(phones(&notes[3]), Some("fr/z fr/ih fr/k"));
    assert_eq!(phones(&notes[4]), Some("fr/b fr/ou fr/r fr/d fr/oo fr/n"));
}

#[test]
fn linked_french_words_use_complete_readings_across_source_attacks() {
    use verse_lib::engine::midi::Syllabic;
    for (fragments, expected_text, expected_phones) in [
        (vec!["j'ai", "me"], "j'aime", "fr/j fr/ae fr/m"),
        (vec!["d'au", "tres"], "d'autres", "fr/d fr/oh fr/t fr/r"),
        (
            vec!["s'a", "chè", "ve"],
            "s'achève",
            "fr/s fr/ah fr/sh fr/ae fr/v",
        ),
        (vec!["re", "ves"], "reves", "fr/r fr/ae fr/v"),
        (vec!["chan", "tent"], "chantent", "fr/sh fr/en fr/t"),
        (vec!["bou", "gies"], "bougies", "fr/b fr/ou fr/j fr/ih"),
        (
            vec!["ro", "man", "ce"],
            "romance",
            "fr/r fr/oo fr/m fr/en fr/s",
        ),
        (vec!["No", "el"], "noel", "fr/n fr/oo fr/ae fr/l"),
        (vec!["dhi", "ver"], "d'hiver", "fr/d fr/ih fr/v fr/ae fr/r"),
        (vec!["can", "ne"], "canne", "fr/k fr/ah fr/n"),
        (vec!["nei", "ge"], "neige", "fr/n fr/ae fr/j"),
        (vec!["sa", "ge"], "sage", "fr/s fr/ah fr/j"),
        (vec!["cha", "que"], "chaque", "fr/sh fr/ah fr/k"),
        (vec!["chan", "tai"], "chantai", "fr/sh fr/en fr/t fr/eh"),
        (vec!["l'", "an"], "l'an", "fr/l fr/en"),
    ] {
        let mut notes = direct_notes(&fragments);
        let note_count = notes.len();
        for (index, note) in notes.iter_mut().enumerate() {
            edit_source(note).syllabic = Some(if index == 0 {
                Syllabic::Begin
            } else if index + 1 == note_count {
                Syllabic::End
            } else {
                Syllabic::Middle
            });
        }
        let before = notes.clone();
        let diagnostics = direct_apply(&mut notes);
        assert_eq!(phones(&notes[0]), Some(expected_phones), "{fragments:?}");
        assert!(matches!(notes[0].lyric, ProjectedLyric::Pronounced { .. }));
        assert!(
            notes[1..]
                .iter()
                .all(|note| matches!(note.lyric, ProjectedLyric::PronouncedSplit { .. })),
            "{fragments:?}"
        );
        assert!(
            !diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == french::UNSUPPORTED),
            "{fragments:?}"
        );
        assert!(
            matches!(&notes[0].lyric,
            ProjectedLyric::Pronounced { text, .. } if text == expected_text),
            "{fragments:?}"
        );
        for (note, original) in notes.iter().zip(&before) {
            assert_eq!(
                (note.onset_ticks, note.duration_ticks, note.pitch),
                (
                    original.onset_ticks,
                    original.duration_ticks,
                    original.pitch
                ),
                "{fragments:?}"
            );
            let original_raw = match &original.lyric {
                ProjectedLyric::Source(source) => source.raw.as_str(),
                _ => unreachable!(),
            };
            let source = match &note.lyric {
                ProjectedLyric::Pronounced { source, .. }
                | ProjectedLyric::PronouncedSplit { source } => source,
                other => panic!("{fragments:?}: {other:?}"),
            };
            assert_eq!(source.raw, original_raw, "{fragments:?}");
        }
    }
}

#[test]
fn unlinked_word_recovery_needs_attested_french_context_and_keeps_source_text() {
    for (fragments, expected_text, expected_phones) in [
        (vec!["No", "el"], "noel", "fr/n fr/oo fr/ae fr/l"),
        (vec!["bou", "gies"], "bougies", "fr/b fr/ou fr/j fr/ih"),
        (
            vec!["ro", "man", "ce"],
            "romance",
            "fr/r fr/oo fr/m fr/en fr/s",
        ),
        (vec!["dhi", "ver"], "d'hiver", "fr/d fr/ih fr/v fr/ae fr/r"),
        (vec!["can", "ne"], "canne", "fr/k fr/ah fr/n"),
        (vec!["chan", "tent"], "chantent", "fr/sh fr/en fr/t"),
        (vec!["chan", "tai"], "chantai", "fr/sh fr/en fr/t fr/eh"),
    ] {
        let mut words = vec!["joyeux"];
        words.extend(fragments.iter().copied());
        words.push("aux");
        let mut notes = direct_notes(&words);
        let head = 1;
        let tail = head + fragments.len() - 1;
        let before = notes.clone();
        let diagnostics = direct_apply(&mut notes);
        assert_eq!(
            phones(&notes[head]),
            Some(expected_phones),
            "{fragments:?}: {:?}; {diagnostics:?}",
            notes[head].lyric
        );
        assert!(
            matches!(&notes[head].lyric,
            ProjectedLyric::Pronounced { text, .. } if text == expected_text),
            "{fragments:?}"
        );
        assert!(
            notes[head + 1..=tail]
                .iter()
                .all(|note| matches!(note.lyric, ProjectedLyric::PronouncedSplit { .. })),
            "{fragments:?}"
        );
        assert!(
            !diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == french::UNSUPPORTED),
            "{fragments:?}"
        );
        for index in head..=tail {
            assert_eq!(
                (
                    notes[index].onset_ticks,
                    notes[index].duration_ticks,
                    notes[index].pitch
                ),
                (
                    before[index].onset_ticks,
                    before[index].duration_ticks,
                    before[index].pitch
                ),
                "{fragments:?}"
            );
            let original_raw = match &before[index].lyric {
                ProjectedLyric::Source(source) => source.raw.as_str(),
                _ => unreachable!(),
            };
            let source = match &notes[index].lyric {
                ProjectedLyric::Pronounced { source, .. }
                | ProjectedLyric::PronouncedSplit { source } => source,
                other => panic!("{fragments:?}: {other:?}"),
            };
            assert_eq!(source.raw, original_raw, "{fragments:?}");
        }
    }

    use verse_lib::engine::midi::LyricState;
    for boundary in [
        "no-context",
        "english",
        "punctuation",
        "gap",
        "row",
        "manual",
    ] {
        let mut notes = match boundary {
            "no-context" => direct_notes(&["No", "el"]),
            "english" => direct_notes(&["the", "No", "el", "aux"]),
            "punctuation" => direct_notes(&["bonjour", "No,", "el", "aux"]),
            _ => direct_notes(&["bonjour", "No", "el", "aux"]),
        };
        match boundary {
            "gap" => notes[1].duration_ticks -= 1,
            "row" => edit_source(&mut notes[2]).lane = "other".into(),
            "manual" => {
                edit_source(&mut notes[1]).state = LyricState::Text("No[fr/n fr/oo]".into())
            }
            _ => {}
        }
        let before = notes.clone();
        let diagnostics = direct_apply(&mut notes);
        assert!(
            !notes.iter().any(|note| matches!(&note.lyric,
            ProjectedLyric::Pronounced { text, .. } if text == "noel")),
            "{boundary}"
        );
        if boundary == "no-context" || boundary == "english" {
            assert!(
                diagnostics
                    .iter()
                    .any(|diagnostic| diagnostic.code == french::UNSUPPORTED),
                "unsafe or ambiguous fragments retain a pronunciation warning: {boundary}"
            );
        }
        if boundary == "manual" {
            assert_eq!(notes[1], before[1], "manual phonemes stay untouched");
        }
        if boundary == "gap" {
            assert_eq!(notes[1].duration_ticks, before[1].duration_ticks);
        }
    }
}

#[test]
fn repeated_french_repairs_survive_each_voice_and_preserve_holds() {
    use Syllabic::{Begin, End, Middle};
    let mut midi = sab_with_extension(
        &[
            "la", "prin", "ces", "se,", "autre", "au", "ma", "rais", "", "bru", "me,",
        ],
        true,
        true,
        Some(7),
    );
    for track in &mut midi.tracks {
        for event in &mut track.events {
            if let Kind::NoteOn(note) = &mut event.kind {
                for lyric in &mut note.lyrics {
                    lyric.syllabic = match lyric.raw.as_str() {
                        "prin" | "bru" => Some(Begin),
                        "ces" | "ma" => Some(Middle),
                        "autre" | "rais" | "me," => Some(End),
                        _ => None,
                    };
                }
            }
        }
    }
    let original = format!("{midi:?}");
    let baseline = model(&convert_midi_with_target(
        &midi,
        "english",
        None,
        ExportTarget::Ustx,
    ));
    for profile in [FR, PronunciationProfile::Automatic] {
        let result = convert_midi_with_profile(&midi, "english", None, ExportTarget::Ustx, profile);
        let project = model(&result);
        assert_eq!(project.voice_parts.len(), 3);
        for (part, before) in project.voice_parts.iter().zip(&baseline.voice_parts) {
            assert_eq!(part.notes.len(), 22);
            for (note, source) in part.notes.iter().zip(&before.notes) {
                assert_eq!(
                    (note.position, note.duration, note.tone),
                    (source.position, source.duration, source.tone)
                );
            }
            for pass in part.notes.chunks_exact(11) {
                let text: Vec<_> = pass.iter().map(|n| n.lyric.as_str()).collect();
                assert_eq!(
                    &text[1..4],
                    ["princesse[fr/p fr/r fr/in fr/s fr/ae fr/s fr/ee]", "+", "+"]
                );
                assert!(text[4].starts_with("autre"));
                assert_eq!(&text[6..9], ["marais[fr/m fr/ah fr/r fr/ae]", "+", "+~"]);
                assert_eq!(&text[9..11], ["brume[fr/b fr/r fr/uh fr/m fr/ee]", "+"]);
            }
        }
        assert_eq!(format!("{midi:?}"), original);
    }
}

#[test]
fn written_contractions_preserve_each_attack_and_full_words() {
    use verse_lib::engine::midi::Syllabic;
    for (word, expected) in [
        ("p’tit", "fr/p fr/t fr/ih"),
        ("P'TITS,", "fr/p fr/t fr/ih"),
        ("p’tite", "fr/p fr/t fr/ih fr/t"),
    ] {
        let mut notes = direct_notes(&[word]);
        let before = notes.clone();
        direct_apply(&mut notes);
        assert_eq!(phones(&notes[0]), Some(expected), "{word}");
        let ProjectedLyric::Pronounced { source, text, .. } = &notes[0].lyric else {
            panic!("missing reading")
        };
        assert_eq!(text, word);
        assert_eq!(ProjectedLyric::Source(source.clone()), before[0].lyric);
        assert_eq!(
            (
                notes[0].onset_ticks,
                notes[0].duration_ticks,
                notes[0].pitch
            ),
            (
                before[0].onset_ticks,
                before[0].duration_ticks,
                before[0].pitch
            )
        );
    }
    let mut notes = direct_notes(&["maint’", "nant"]);
    edit_source(&mut notes[0]).syllabic = Some(Syllabic::Begin);
    edit_source(&mut notes[1]).syllabic = Some(Syllabic::End);
    direct_apply(&mut notes);
    assert_eq!(phones(&notes[0]), Some("fr/m fr/in fr/t"));
    assert_eq!(phones(&notes[1]), Some("fr/n fr/en"));
    for (note, expected) in notes.iter().zip(["maint’", "nant"]) {
        assert!(matches!(&note.lyric, ProjectedLyric::Pronounced { text, .. } if text == expected));
    }
    let mut full = direct_notes(&["petit", "petits", "petite", "petites", "maintenant"]);
    direct_apply(&mut full);
    assert_eq!(phones(&full[0]), Some("fr/p fr/ee fr/t fr/ih"));
    assert_eq!(phones(&full[1]), Some("fr/p fr/ee fr/t fr/ih"));
    assert_eq!(phones(&full[4]), Some("fr/m fr/in fr/t fr/ee fr/n fr/en"));
}

#[test]
fn written_contractions_refuse_unproven_layouts() {
    use verse_lib::engine::midi::Syllabic;
    for words in [
        vec!["maint’nant"],
        vec!["maint’", "nant"],
        vec!["s’rait"],
        vec!["r’gardes"],
        vec!["comm’"],
    ] {
        let mut notes = direct_notes(&words);
        if words.len() == 2 {
            notes[1].onset_ticks += 480;
            edit_source(&mut notes[0]).syllabic = Some(Syllabic::Begin);
            edit_source(&mut notes[1]).syllabic = Some(Syllabic::End);
        }
        let before = notes.clone();
        direct_apply(&mut notes);
        assert_eq!(notes, before, "{words:?}");
    }
}

#[test]
fn written_contractions_keep_lectura_context_on_both_sides() {
    struct Readings(Mutex<Vec<(String, Vec<String>)>>);
    impl LiaisonPredictor for Readings {
        fn supports_pronunciations(&self) -> bool {
            true
        }
        fn predict(&self, tokens: &[String]) -> Result<Vec<Label>, Failure> {
            self.0
                .lock()
                .unwrap()
                .push(("liaison".into(), tokens.to_vec()));
            Ok(vec![Label::None; tokens.len()])
        }
        fn predict_pronunciations(
            &self,
            tokens: &[String],
            language: &'static str,
        ) -> Result<Vec<String>, Failure> {
            self.0
                .lock()
                .unwrap()
                .push((language.into(), tokens.to_vec()));
            Ok(tokens
                .iter()
                .map(|_| {
                    if language == "fr" {
                        "fr/ah".into()
                    } else {
                        "en/ah".into()
                    }
                })
                .collect())
        }
        fn predict_english(
            &self,
            tokens: &[String],
        ) -> Result<Vec<verse_lib::engine::lectura::EnglishEvidence>, Failure> {
            self.0
                .lock()
                .unwrap()
                .push(("en-context".into(), tokens.to_vec()));
            Err(Failure::Unavailable)
        }
    }
    for (profile, words) in [
        (
            PronunciationProfile::FrenchMillefeuille,
            vec!["salut", "p’tit", "merci"],
        ),
        (
            PronunciationProfile::EnglishArpabet,
            vec!["hello", "can't", "world"],
        ),
        (
            PronunciationProfile::Automatic,
            vec!["bonjour", "p’tits", "merci", "hello", "can't", "world"],
        ),
    ] {
        let midi = sab(&words, true, false);
        let provider = Readings(Mutex::new(Vec::new()));
        let result = convert_midi_with_predictor(
            &midi,
            "english",
            None,
            ExportTarget::Ustx,
            profile,
            Some(&provider),
        );
        assert!(result.ok);
        let calls = provider.0.lock().unwrap();
        let requested = |language: &str, word: &str| {
            calls
                .iter()
                .any(|(lang, tokens)| lang == language && tokens.iter().any(|w| w == word))
        };
        if profile != PronunciationProfile::EnglishArpabet {
            assert!(
                requested(
                    "fr",
                    if profile == PronunciationProfile::Automatic {
                        "bonjour"
                    } else {
                        "salut"
                    }
                ),
                "{calls:?}"
            );
            assert!(requested("fr", "merci"), "{calls:?}");
        }
        if profile != PronunciationProfile::FrenchMillefeuille {
            for word in ["hello", "can't", "world"] {
                assert!(requested("en", word), "{calls:?}");
            }
        }
        assert!(calls.iter().all(|(_, tokens)| tokens
            .iter()
            .all(|w| !w.contains("p'tit") && !w.contains("p’tit"))));
        assert!(calls
            .iter()
            .all(|(language, tokens)| language == "en-context"
                || language == "liaison"
                || !(tokens.iter().any(|w| w == "merci") && tokens.iter().any(|w| w == "hello"))));
    }
}

#[test]
#[ignore = "Private local score supplied through VERSE_PRIVATE_CONTRACTIONS_SOURCE"]
fn private_written_contractions_preserve_nine_sources() {
    use verse_lib::engine::projection::PronunciationLanguage;
    let path = std::env::var_os("VERSE_PRIVATE_CONTRACTIONS_SOURCE")
        .expect("private source path required");
    let bytes = std::fs::read(path).expect("read private source");
    let midi = musescore::parse(&bytes).expect("parse private source");
    for profile in [
        PronunciationProfile::FrenchMillefeuille,
        PronunciationProfile::Automatic,
    ] {
        let result = convert_midi_with_profile(&midi, "english", None, ExportTarget::Ustx, profile);
        assert!(result.ok, "private conversion failed");
        let project = result.svp.expect("private projection");
        let mut ids = std::collections::BTreeSet::new();
        for note in project.tracks.iter().flat_map(|t| &t.notes) {
            let ProjectedLyric::Pronounced {
                source,
                text,
                phonemes,
            } = &note.lyric
            else {
                continue;
            };
            if text.to_lowercase().replace('’', "'") != "p'tits" {
                continue;
            }
            assert_eq!(phonemes, "fr/p fr/t fr/ih");
            if profile == PronunciationProfile::Automatic {
                assert_eq!(
                    note.pronunciation_language,
                    Some(PronunciationLanguage::French)
                );
            }
            ids.insert(source.id.clone());
        }
        assert_eq!(ids.len(), 9, "private source coverage");
    }
}

#[test]
fn english_cmu_contractions_remain_distinct_from_full_forms() {
    for profile in [
        PronunciationProfile::EnglishArpabet,
        PronunciationProfile::Automatic,
    ] {
        let midi = sab(
            &[
                "gonna", "wanna", "can't", "don't", "I'm", "couldn't", "the", "words",
            ],
            true,
            false,
        );
        let result = convert_midi_with_profile(&midi, "english", None, ExportTarget::Ustx, profile);
        assert!(result.ok);
        let project = result.svp.unwrap();
        for note in project.tracks.iter().flat_map(|t| &t.notes) {
            if let ProjectedLyric::Pronounced { source, text, .. } = &note.lyric {
                if let verse_lib::engine::midi::LyricState::Text(raw) = &source.state {
                    assert_eq!(text.to_lowercase(), raw.to_lowercase());
                }
            }
        }
        let first = &project.tracks[0].notes;
        for (index, expected) in [
            (0, "en/g en/aa en/n en/ah"),
            (1, "en/w en/aa en/n en/ah"),
            (2, "en/k en/ae en/n en/t"),
            (3, "en/d en/ow en/n en/t"),
        ] {
            assert_eq!(phones(&first[index]), Some(expected), "{profile:?} {index}");
        }
    }
}

#[test]
fn full_french_words_reject_remote_schwa_deletion_and_service_failure() {
    struct Provider {
        fail: bool,
    }
    impl LiaisonPredictor for Provider {
        fn supports_pronunciations(&self) -> bool {
            true
        }
        fn predict(&self, tokens: &[String]) -> Result<Vec<Label>, Failure> {
            Ok(vec![Label::None; tokens.len()])
        }
        fn predict_pronunciations(
            &self,
            tokens: &[String],
            _: &'static str,
        ) -> Result<Vec<String>, Failure> {
            if self.fail {
                return Err(Failure::Unavailable);
            }
            Ok(tokens
                .iter()
                .map(|w| {
                    if w == "petit" {
                        "fr/p fr/t fr/ih".into()
                    } else if w == "maintenant" {
                        "fr/m fr/in fr/t fr/n fr/en".into()
                    } else {
                        "fr/sh fr/ah".into()
                    }
                })
                .collect())
        }
    }
    for fail in [false, true] {
        let mut notes = direct_notes(&["petit", "maintenant", "p’tit", "chat"]);
        for note in &mut notes {
            note.pronunciation_language =
                Some(verse_lib::engine::projection::PronunciationLanguage::French);
        }
        let d = french::apply_with_predictor(
            &mut notes,
            &["a".into(), "b".into(), "c".into(), "d".into()],
            true,
            Some(&Provider { fail }),
        );
        assert_eq!(phones(&notes[0]), Some("fr/p fr/ee fr/t fr/ih"));
        assert_eq!(phones(&notes[1]), Some("fr/m fr/in fr/t fr/ee fr/n fr/en"));
        assert_eq!(phones(&notes[2]), Some("fr/p fr/t fr/ih"));
        if fail {
            assert!(d.iter().any(|d| d.code == LOOKUP_FAILED));
        } else {
            assert!(d.iter().any(|d| d.code == "FRENCH_READING_WORD_FALLBACK"));
            assert_eq!(phones(&notes[3]), Some("fr/sh fr/ah"));
        }
    }
}

#[test]
fn written_contractions_leave_other_language_profiles_unchanged() {
    let midi = sab(
        &["hola", "gracias", "não", "você", "hallo", "danke"],
        true,
        false,
    );
    for profile in [
        PronunciationProfile::SpanishDiffSinger,
        PronunciationProfile::PortugueseDiffSinger,
        PronunciationProfile::GermanDiffSinger,
        PronunciationProfile::Default,
    ] {
        let result = convert_midi_with_profile(&midi, "english", None, ExportTarget::Ustx, profile);
        assert!(result.ok);
        assert!(result
            .svp
            .unwrap()
            .tracks
            .iter()
            .flat_map(|t| &t.notes)
            .all(|n| !phones(n).is_some_and(|p| p.starts_with("fr/"))));
    }
}

#[test]
fn written_contractions_respect_boundaries_and_keep_proven_holds() {
    use verse_lib::engine::midi::Syllabic;
    for first in ["maint’,", "maint’ ", "maint’!"] {
        let mut notes = direct_notes(&[first, "nant"]);
        let before = notes.clone();
        direct_apply(&mut notes);
        assert_eq!(notes, before);
    }
    let mut notes = direct_notes(&["maint’", "nant"]);
    edit_source(&mut notes[1]).line_break = Some(verse_lib::engine::midi::LineBreak::Line);
    let before = notes.clone();
    direct_apply(&mut notes);
    assert_eq!(notes, before);
    let mut notes = direct_notes(&["1.p’tit?"]);
    edit_source(&mut notes[0]).verse = 1;
    edit_source(&mut notes[0]).verse_from_score = true;
    edit_source(&mut notes[0]).syllabic = Some(Syllabic::Single);
    direct_apply(&mut notes);
    assert_eq!(phones(&notes[0]), Some("fr/p fr/t fr/ih"));
}

#[test]
fn written_english_every_uses_attested_cmu_variant_only_for_its_spelling() {
    let midi = sab(&["ev'ry", "every", "ne'er"], true, false);
    for profile in [
        PronunciationProfile::EnglishArpabet,
        PronunciationProfile::Automatic,
    ] {
        let result = convert_midi_with_profile(&midi, "english", None, ExportTarget::Ustx, profile);
        assert!(result.ok);
        let notes = &result.svp.as_ref().unwrap().tracks[0].notes;
        assert_eq!(phones(&notes[0]), Some("en/eh en/v en/r en/iy"));
        assert_eq!(phones(&notes[1]), Some("en/eh en/v en/er en/iy"));
        assert_eq!(phones(&notes[2]), Some("en/n en/eh en/r"));
    }
}

#[test]
fn written_contraction_across_source_proven_hold_and_technical_tracks() {
    use verse_lib::engine::midi::Syllabic;
    let mut midi = sab_with_extension(&["maint’", "", "nant"], true, false, Some(0));
    for track in &mut midi.tracks {
        for event in &mut track.events {
            if let Kind::NoteOn(note) = &mut event.kind {
                for lyric in &mut note.lyrics {
                    lyric.syllabic = match lyric.raw.as_str() {
                        "maint’" => Some(Syllabic::Begin),
                        "nant" => Some(Syllabic::End),
                        _ => None,
                    };
                }
            }
        }
    }
    for profile in [
        PronunciationProfile::FrenchMillefeuille,
        PronunciationProfile::Automatic,
    ] {
        let result = convert_midi_with_profile(&midi, "english", None, ExportTarget::Ustx, profile);
        assert!(result.ok);
        let notes = &result.svp.as_ref().unwrap().tracks[0].notes;
        assert_eq!(phones(&notes[0]), Some("fr/m fr/in fr/t"));
        assert_eq!(phones(&notes[2]), Some("fr/n fr/en"));
        assert!(!matches!(notes[1].lyric, ProjectedLyric::Pronounced { .. }));
    }
    let midi = divided_phrase(&["maint’", "nant"]);
    for profile in [
        PronunciationProfile::FrenchMillefeuille,
        PronunciationProfile::Automatic,
    ] {
        let result = convert_midi_with_profile(&midi, "english", None, ExportTarget::Ustx, profile);
        assert!(result.ok);
        let tracks = result.svp.unwrap().tracks;
        assert_eq!(phones(&tracks[0].notes[0]), Some("fr/n fr/en"));
        assert_eq!(phones(&tracks[1].notes[0]), Some("fr/m fr/in fr/t"));
        assert!(
            matches!(&tracks[1].notes[0].lyric, ProjectedLyric::Pronounced { text, .. } if text == "maint’")
        );
        assert!(
            matches!(&tracks[0].notes[0].lyric, ProjectedLyric::Pronounced { text, .. } if text == "nant")
        );
    }
}

#[test]
fn public_written_family_indexes_render_every_entry_without_changing_attacks() {
    use verse_lib::engine::target::english;
    for (language, data) in [
        ("fr", include_str!("../src/engine/target/families-fr.tsv")),
        ("en", include_str!("../src/engine/target/families-en.tsv")),
        ("fr", include_str!("../src/engine/target/written-fr.tsv")),
        ("en", include_str!("../src/engine/target/written-en.tsv")),
    ] {
        let entries: Vec<_> = data
            .lines()
            .filter(|l| !l.starts_with('#') && !l.is_empty())
            .map(|l| l.split_once('\t').unwrap())
            .collect();
        assert!(!entries.is_empty());
        for chunk in entries.chunks(32) {
            let words: Vec<_> = chunk.iter().map(|(word, _)| *word).collect();
            let mut notes = direct_notes(&words);
            let original = notes.clone();
            let ids: Vec<_> = (0..notes.len()).map(|i| format!("n{i}")).collect();
            if language == "fr" {
                french::apply(&mut notes, &ids);
            } else {
                english::apply(&mut notes, &ids);
            }
            for (i, ((word, expected), note)) in chunk.iter().zip(&notes).enumerate() {
                assert_eq!(phones(note), Some(*expected), "{language} {word}");
                let ProjectedLyric::Pronounced { source, text, .. } = &note.lyric else {
                    panic!("no reading")
                };
                assert_eq!(text, word, "{language} {word}");
                assert_eq!(ProjectedLyric::Source(source.clone()), original[i].lyric);
                assert_eq!(
                    (note.onset_ticks, note.duration_ticks, note.pitch),
                    (
                        original[i].onset_ticks,
                        original[i].duration_ticks,
                        original[i].pitch
                    )
                );
            }
        }
    }
}

#[test]
fn public_written_families_do_not_reduce_full_forms_or_cross_language_boundaries() {
    let mut notes = direct_notes(&[
        "j'vais",
        "vais",
        "j'peux",
        "peux",
        "maint'nant",
        "s'rait",
        "r'gardes",
    ]);
    direct_apply(&mut notes);
    assert_eq!(phones(&notes[0]), Some("fr/j fr/v fr/ae"));
    assert_eq!(phones(&notes[1]), Some("fr/v fr/ae"));
    assert_eq!(phones(&notes[2]), Some("fr/sh fr/p fr/ee"));
    assert_eq!(phones(&notes[3]), Some("fr/p fr/ee"));
    for note in &notes[4..] {
        assert!(matches!(note.lyric, ProjectedLyric::Source(_)));
    }
    let midi = sab(
        &["bonjour", "j'vais", "merci", "hello", "goin’", "world"],
        true,
        false,
    );
    let predictor = MockLiaison::new(Ok(Label::None));
    let out = convert_midi_with_predictor(
        &midi,
        "english",
        None,
        ExportTarget::Ustx,
        PronunciationProfile::Automatic,
        Some(&predictor),
    );
    assert!(out.ok);
    assert!(predictor.calls.lock().unwrap().iter().all(|p| p
        .iter()
        .all(|w| !w.contains("j'vais") && !w.contains("goin"))));
    let svp = convert_midi_with_profile(
        &midi,
        "english",
        None,
        ExportTarget::Svp,
        PronunciationProfile::Automatic,
    );
    assert!(svp.ok);
    assert!(svp
        .svp
        .unwrap()
        .tracks
        .iter()
        .flat_map(|t| &t.notes)
        .all(|n| !phones(n).is_some_and(|p| p.starts_with("fr/") || p.starts_with("en/"))));
}

#[test]
fn public_family_provider_preserves_full_forms_and_bilingual_ownership() {
    use verse_lib::engine::projection::PronunciationLanguage;
    struct Provider {
        calls: Mutex<Vec<(String, Vec<String>)>>,
        fail: bool,
    }
    impl LiaisonPredictor for Provider {
        fn supports_pronunciations(&self) -> bool {
            true
        }
        fn predict(&self, tokens: &[String]) -> Result<Vec<Label>, Failure> {
            Ok(vec![Label::None; tokens.len()])
        }
        fn predict_pronunciations(
            &self,
            tokens: &[String],
            lang: &'static str,
        ) -> Result<Vec<String>, Failure> {
            self.calls
                .lock()
                .unwrap()
                .push((lang.into(), tokens.to_vec()));
            if self.fail {
                return Err(Failure::Unavailable);
            }
            Ok(tokens
                .iter()
                .map(|w| match (lang, w.as_str()) {
                    ("fr", "demain") => "fr/d fr/m fr/in".into(),
                    ("fr", "venir") => "fr/v fr/n fr/ih fr/r".into(),
                    ("fr", "chat") => "fr/sh fr/ah".into(),
                    ("en", "world") => "en/w en/er en/l en/d".into(),
                    _ => String::new(),
                })
                .collect())
        }
    }
    for fail in [false, true] {
        let provider = Provider {
            calls: Mutex::new(Vec::new()),
            fail,
        };
        let mut notes = direct_notes(&["demain", "venir", "chat"]);
        for n in &mut notes {
            n.pronunciation_language = Some(PronunciationLanguage::French);
        }
        let diagnostics = french::apply_with_predictor(
            &mut notes,
            &["a".into(), "b".into(), "c".into()],
            true,
            Some(&provider),
        );
        assert_eq!(phones(&notes[0]), Some("fr/d fr/ee fr/m fr/in"));
        assert_eq!(phones(&notes[1]), Some("fr/v fr/ee fr/n fr/ih fr/r"));
        if !fail {
            assert!(diagnostics
                .iter()
                .any(|d| d.code == "FRENCH_READING_WORD_FALLBACK"));
        }
        let midi = sab(
            &["bonjour", "j'vais", "merci", "world", "goin’", "day"],
            true,
            false,
        );
        let result = convert_midi_with_predictor(
            &midi,
            "english",
            None,
            ExportTarget::Ustx,
            PronunciationProfile::Automatic,
            Some(&provider),
        );
        assert!(result.ok);
        let notes = &result.svp.as_ref().unwrap().tracks[0].notes;
        assert_eq!(
            notes[1].pronunciation_language,
            Some(PronunciationLanguage::French)
        );
        assert_eq!(phones(&notes[1]), Some("fr/j fr/v fr/ae"));
        assert_eq!(
            notes[4].pronunciation_language,
            Some(PronunciationLanguage::English)
        );
        assert_eq!(phones(&notes[4]), Some("en/g en/ow en/ah en/n"));
        let calls = provider.calls.lock().unwrap();
        assert!(calls
            .iter()
            .any(|(l, w)| l == "fr" && w.iter().any(|s| s == "chat")));
        assert!(calls
            .iter()
            .any(|(l, w)| l == "en" && w.iter().any(|s| s == "world")));
        assert!(calls
            .iter()
            .all(|(_, w)| w.iter().all(|s| s != "j'vais" && s != "goin'")));
    }
}

#[test]
fn ambiguous_english_ing_families_are_not_silently_selected() {
    for word in ["bowin'", "windin'", "readin'", "tearin'"] {
        let mut notes = direct_notes(&[word]);
        verse_lib::engine::target::english::apply(&mut notes, &["n".into()]);
        assert!(phones(&notes[0]).is_none(), "{word}");
    }
}

#[test]
fn written_poetic_english_and_numbered_verse_keep_display_text() {
    let mut notes = direct_notes(&["Ev’ry,", "1.Goin’", "1.J’vais"]);
    for note in &mut notes[1..] {
        let lyric = edit_source(note);
        lyric.verse = 1;
        lyric.verse_from_score = true;
    }
    verse_lib::engine::target::english::apply(&mut notes[..2], &["a".into(), "b".into()]);
    direct_apply(&mut notes[2..]);
    for (note, expected) in notes.iter().zip(["Ev’ry,", "Goin’", "J’vais"]) {
        assert!(matches!(&note.lyric, ProjectedLyric::Pronounced { text, .. } if text == expected));
    }
}
