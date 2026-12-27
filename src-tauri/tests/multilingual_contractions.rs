//! Check actual USTX notes and overrides against independent native examples.
use verse_lib::engine::convert::convert_midi_with_profile;
use verse_lib::engine::target::{self, ExportTarget, PronunciationProfile};
use verse_lib::engine::{musicxml, projection::PronunciationLanguage};

fn score(words: &[&str]) -> verse_lib::engine::midi::Midi {
    let notes: String = words.iter().map(|w| {
        let w = w.replace('&', "&amp;").replace('<', "&lt;");
        format!("<note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><lyric><text>{w}</text></lyric></note>")
    }).collect();
    let xml = format!("<score-partwise version=\"4.0\"><part-list><score-part id=\"P1\"><part-name>Voice</part-name></score-part></part-list><part id=\"P1\"><measure number=\"1\"><attributes><divisions>1</divisions></attributes>{notes}</measure></part></score-partwise>");
    musicxml::parse(xml.as_bytes()).unwrap()
}

fn exported(
    words: &[&str],
    profile: PronunciationProfile,
    target: ExportTarget,
) -> serde_yaml::Value {
    let midi = score(words);
    let result = convert_midi_with_profile(&midi, "english", None, target, profile);
    assert!(result.ok, "{:?}", result.msg);
    let bytes = target::serialize_to(target, result.svp.as_ref().unwrap()).unwrap();
    if target == ExportTarget::Svp {
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert!(!String::from_utf8(bytes).unwrap().contains("phonemizer"));
        return serde_yaml::to_value(json).unwrap();
    }
    serde_yaml::from_slice(&bytes).unwrap()
}

fn notes(value: &serde_yaml::Value) -> &Vec<serde_yaml::Value> {
    value["voice_parts"][0]["notes"].as_sequence().unwrap()
}

#[test]
fn explicit_profiles_serialize_native_hints_without_changing_full_words() {
    for (profile, word, full, hint, phonemizer) in [
        (
            PronunciationProfile::FrenchMillefeuille,
            "j'peux",
            "peux",
            "fr/sh fr/p fr/ee",
            "DiffSingerFrenchMillfeuillePhonemizer",
        ),
        (
            PronunciationProfile::EnglishArpabet,
            "goin’",
            "going",
            "en/g en/ow en/ah en/n",
            "DiffSingerEnglishPhonemizer",
        ),
        (
            PronunciationProfile::SpanishDiffSinger,
            "pa'l",
            "para",
            "p a l",
            "DiffSingerSpanishPhonemizer",
        ),
        (
            PronunciationProfile::PortugueseDiffSinger,
            "d'ocê",
            "você",
            "d o s e",
            "DiffSingerPortuguesePhonemizer",
        ),
        (
            PronunciationProfile::GermanDiffSinger,
            "geht's",
            "geht",
            "",
            "DiffSingerGermanPhonemizer",
        ),
    ] {
        let yaml = exported(&[word, full], profile, ExportTarget::Ustx);
        let n = notes(&yaml);
        assert_eq!(
            n[0]["lyric"].as_str(),
            Some(
                if hint.is_empty() {
                    word.to_owned()
                } else {
                    format!("{word}[{hint}]")
                }
                .as_str()
            )
        );
        assert!(yaml["tracks"][0]["phonemizer"]
            .as_str()
            .unwrap()
            .ends_with(phonemizer));
        assert_eq!(n[0]["position"].as_i64(), Some(0));
        assert_eq!(n[0]["duration"].as_i64(), Some(480));
        assert_eq!(n[0]["tone"].as_i64(), Some(60));
        assert!(n[1]["lyric"].as_str().unwrap().starts_with(full));
        assert!(!n[1]["lyric"]
            .as_str()
            .unwrap()
            .starts_with(&format!("{word}[")));
    }
}

#[test]
fn automatic_keeps_language_ownership_and_native_override_for_each_head() {
    let words = [
        "bonjour", "j'peux", "merci.", "hello", "goin’", "world.", "quiero", "pa'l", "gracias.",
        "você", "d'ocê", "não.", "ich", "geht's", "nicht.",
    ];
    let midi = score(&words);
    let result = convert_midi_with_profile(
        &midi,
        "english",
        None,
        ExportTarget::Ustx,
        PronunciationProfile::Automatic,
    );
    assert!(result.ok);
    let project = result.svp.as_ref().unwrap();
    let source = &project.tracks[0].notes;
    let yaml: serde_yaml::Value =
        serde_yaml::from_slice(&target::serialize_to(ExportTarget::Ustx, project).unwrap())
            .unwrap();
    let rendered = notes(&yaml);
    for (index, language, hint, name) in [
        (
            1,
            PronunciationLanguage::French,
            "fr/sh fr/p fr/ee",
            "DiffSinger French Millefeuille Phonemizer",
        ),
        (
            4,
            PronunciationLanguage::English,
            "en/g en/ow en/ah en/n",
            "DiffSinger English Phonemizer",
        ),
        (
            7,
            PronunciationLanguage::Spanish,
            "p a l",
            "DiffSinger Spanish Phonemizer",
        ),
        (
            10,
            PronunciationLanguage::Portuguese,
            "d o s e",
            "DiffSinger Portuguese Phonemizer",
        ),
        (
            13,
            PronunciationLanguage::German,
            "",
            "DiffSinger German Phonemizer",
        ),
    ] {
        assert_eq!(
            source[index].pronunciation_language,
            Some(language),
            "index {index}"
        );
        assert_eq!(
            rendered[index]["lyric"].as_str(),
            Some(
                if hint.is_empty() {
                    words[index].to_owned()
                } else {
                    format!("{}[{hint}]", words[index])
                }
                .as_str()
            )
        );
        assert!(rendered[index]["phonemizer"]
            .as_str()
            .unwrap()
            .ends_with(name));
    }
    let svp = exported(&words, PronunciationProfile::Automatic, ExportTarget::Svp);
    let json = serde_json::to_string(&svp).unwrap();
    assert!(!json.contains("fr/sh") && !json.contains("g ee ts") && !json.contains("phonemizer"));
}

#[test]
#[ignore = "Writes synthetic USTX fixtures to a new external directory for native rendering"]
fn export_native_render_fixtures() {
    use std::io::Write;
    let dir = std::path::PathBuf::from(
        std::env::var_os("VERSE_SYNTH_RENDER_DIR").expect("output directory"),
    );
    std::fs::create_dir(&dir).expect("new output directory");
    for (name, word, profile) in [
        ("fr", "j'peux", PronunciationProfile::FrenchMillefeuille),
        ("en", "goin’", PronunciationProfile::EnglishArpabet),
        ("es", "pa'l", PronunciationProfile::SpanishDiffSinger),
        ("pt", "d'ocê", PronunciationProfile::PortugueseDiffSinger),
        ("de", "geht's", PronunciationProfile::GermanDiffSinger),
        (
            "es-jodio",
            "jodí'o",
            PronunciationProfile::SpanishDiffSinger,
        ),
        (
            "pt-brigado",
            "brigado",
            PronunciationProfile::PortugueseDiffSinger,
        ),
        (
            "pt-tendeu",
            "tendeu",
            PronunciationProfile::PortugueseDiffSinger,
        ),
        ("de-ich", "ich's", PronunciationProfile::GermanDiffSinger),
        ("de-wenn", "wenn's", PronunciationProfile::GermanDiffSinger),
        ("de-mach", "mach's", PronunciationProfile::GermanDiffSinger),
        ("de-ne", "'ne", PronunciationProfile::GermanDiffSinger),
        ("de-nen", "'nen", PronunciationProfile::GermanDiffSinger),
    ] {
        let midi = score(&[word]);
        let result = convert_midi_with_profile(&midi, "english", None, ExportTarget::Ustx, profile);
        assert!(result.ok);
        let bytes = target::serialize_to(ExportTarget::Ustx, result.svp.as_ref().unwrap()).unwrap();
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(dir.join(format!("{name}.ustx")))
            .unwrap();
        file.write_all(&bytes).unwrap();
    }
}

#[test]
fn committed_native_consumer_fixtures_match_verse_exports() {
    for (word, profile, expected) in [
        (
            "j'peux",
            PronunciationProfile::FrenchMillefeuille,
            include_bytes!("../../compat/openutau/fixtures/multilingual/fr.ustx").as_slice(),
        ),
        (
            "goin’",
            PronunciationProfile::EnglishArpabet,
            include_bytes!("../../compat/openutau/fixtures/multilingual/en.ustx").as_slice(),
        ),
        (
            "pa'l",
            PronunciationProfile::SpanishDiffSinger,
            include_bytes!("../../compat/openutau/fixtures/multilingual/es.ustx").as_slice(),
        ),
        (
            "d'ocê",
            PronunciationProfile::PortugueseDiffSinger,
            include_bytes!("../../compat/openutau/fixtures/multilingual/pt.ustx").as_slice(),
        ),
        (
            "geht's",
            PronunciationProfile::GermanDiffSinger,
            include_bytes!("../../compat/openutau/fixtures/multilingual/de.ustx").as_slice(),
        ),
    ] {
        let result = convert_midi_with_profile(
            &score(&[word]),
            "english",
            None,
            ExportTarget::Ustx,
            profile,
        );
        assert!(result.ok);
        let actual =
            target::serialize_to(ExportTarget::Ustx, result.svp.as_ref().unwrap()).unwrap();
        assert_eq!(actual, expected, "{word}");
    }
}

#[test]
fn every_multilingual_index_entry_serializes_in_its_selected_profile() {
    for (data, profile, language) in [
        (
            include_str!("../src/engine/target/written-es.tsv"),
            PronunciationProfile::SpanishDiffSinger,
            "es",
        ),
        (
            include_str!("../src/engine/target/written-pt.tsv"),
            PronunciationProfile::PortugueseDiffSinger,
            "pt",
        ),
        (
            include_str!("../src/engine/target/written-de.tsv"),
            PronunciationProfile::GermanDiffSinger,
            "de",
        ),
        (
            include_str!("../src/engine/target/local-written-es.tsv"),
            PronunciationProfile::SpanishDiffSinger,
            "es local",
        ),
        (
            include_str!("../src/engine/target/local-written-pt.tsv"),
            PronunciationProfile::PortugueseDiffSinger,
            "pt local",
        ),
    ] {
        for line in data
            .lines()
            .filter(|l| !l.starts_with('#') && !l.is_empty())
        {
            let (word, hint) = line.split_once('\t').unwrap();
            let yaml = exported(&[word], profile, ExportTarget::Ustx);
            assert_eq!(
                notes(&yaml)[0]["lyric"].as_str(),
                Some(format!("{word}[{hint}]").as_str()),
                "{language} {word}"
            );
        }
    }
}

#[test]
fn local_editions_preserve_native_fallbacks_and_full_words() {
    for (profile, word, full, expected, warning) in [
        (
            PronunciationProfile::SpanishDiffSinger,
            "jodí'o",
            "jodido",
            "jodí'o[x o D i o]",
            None,
        ),
        (
            PronunciationProfile::PortugueseDiffSinger,
            "brigado",
            "obrigado",
            "brigado[b r i g a d u]",
            None,
        ),
        (
            PronunciationProfile::PortugueseDiffSinger,
            "tendeu",
            "entendeu",
            "tendeu",
            Some("bank_dependent_alias"),
        ),
        (
            PronunciationProfile::GermanDiffSinger,
            "ich's",
            "ich",
            "ich's",
            Some("bank_dependent_alias"),
        ),
        (
            PronunciationProfile::GermanDiffSinger,
            "wenn's",
            "wenn",
            "wenn's",
            Some("bank_dependent_alias"),
        ),
        (
            PronunciationProfile::GermanDiffSinger,
            "mach's",
            "mach",
            "mach's",
            Some("bank_dependent_alias"),
        ),
        (
            PronunciationProfile::GermanDiffSinger,
            "'ne",
            "eine",
            "'ne",
            Some("native_output_mismatch"),
        ),
    ] {
        let midi = score(&[word, full]);
        let result = convert_midi_with_profile(&midi, "english", None, ExportTarget::Ustx, profile);
        assert!(result.ok, "{word}: {:?}", result.msg);
        if let Some(reason) = warning {
            assert!(
                result
                    .tracks
                    .iter()
                    .flat_map(|t| &t.warnings)
                    .any(|d| d.message.contains(reason)),
                "{word}"
            );
        }
        let project = result.svp.as_ref().unwrap();
        let yaml: serde_yaml::Value =
            serde_yaml::from_slice(&target::serialize_to(ExportTarget::Ustx, project).unwrap())
                .unwrap();
        let n = notes(&yaml);
        assert_eq!(n[0]["lyric"].as_str(), Some(expected), "{word}");
        assert!(!n[1]["lyric"]
            .as_str()
            .unwrap()
            .starts_with(&format!("{word}[")));
        for (i, note) in n.iter().enumerate() {
            assert_eq!(note["position"].as_i64(), Some(i as i64 * 480));
            assert_eq!(note["duration"].as_i64(), Some(480));
            assert_eq!(note["tone"].as_i64(), Some(60));
        }
        let svp = exported(&[word, full], profile, ExportTarget::Svp);
        assert!(!serde_json::to_string(&svp).unwrap().contains("phonemizer"));
    }
}

#[test]
fn local_editions_follow_automatic_ownership_across_language_boundaries() {
    let words = [
        "bonjour", "j'peux", "merci.", "hello", "goin’", "world.", "quiero", "jodí'o", "gracias.",
        "você", "brigado", "tendeu", "não.", "ich", "ich's", "wenn's", "mach's", "nicht.",
    ];
    let midi = score(&words);
    let result = convert_midi_with_profile(
        &midi,
        "english",
        None,
        ExportTarget::Ustx,
        PronunciationProfile::Automatic,
    );
    assert!(result.ok, "{:?}", result.msg);
    let project = result.svp.as_ref().unwrap();
    let yaml: serde_yaml::Value =
        serde_yaml::from_slice(&target::serialize_to(ExportTarget::Ustx, project).unwrap())
            .unwrap();
    for (index, language, lyric, phonemizer) in [
        (
            7,
            PronunciationLanguage::Spanish,
            "jodí'o[x o D i o]",
            "DiffSinger Spanish Phonemizer",
        ),
        (
            10,
            PronunciationLanguage::Portuguese,
            "brigado[b r i g a d u]",
            "DiffSinger Portuguese Phonemizer",
        ),
        (
            11,
            PronunciationLanguage::Portuguese,
            "tendeu",
            "DiffSinger Portuguese Phonemizer",
        ),
        (
            14,
            PronunciationLanguage::German,
            "ich's",
            "DiffSinger German Phonemizer",
        ),
        (
            15,
            PronunciationLanguage::German,
            "wenn's",
            "DiffSinger German Phonemizer",
        ),
        (
            16,
            PronunciationLanguage::German,
            "mach's",
            "DiffSinger German Phonemizer",
        ),
    ] {
        assert_eq!(
            project.tracks[0].notes[index].pronunciation_language,
            Some(language),
            "{index}"
        );
        let note = &notes(&yaml)[index];
        assert_eq!(note["lyric"].as_str(), Some(lyric), "{index}");
        assert!(
            note["phonemizer"].as_str().unwrap().ends_with(phonemizer),
            "{index}"
        );
        assert_eq!(note["position"].as_i64(), Some(index as i64 * 480));
        assert_eq!(note["duration"].as_i64(), Some(480));
    }
}

#[test]
fn rejected_german_and_shared_portuguese_words_remain_source_owned() {
    let midi = score(&["gibt's", "geht's"]);
    let result = convert_midi_with_profile(
        &midi,
        "english",
        None,
        ExportTarget::Ustx,
        PronunciationProfile::GermanDiffSinger,
    );
    assert!(result.ok);
    assert!(result
        .tracks
        .iter()
        .flat_map(|t| &t.warnings)
        .any(|d| d.code == "DIFFSINGER_PRONUNCIATION_UNMAPPABLE"));
    let yaml: serde_yaml::Value = serde_yaml::from_slice(
        &target::serialize_to(ExportTarget::Ustx, result.svp.as_ref().unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(notes(&yaml)[0]["lyric"].as_str(), Some("gibt's"));
    assert_eq!(notes(&yaml)[1]["lyric"].as_str(), Some("geht's"));
    let midi = score(&["você", "não", "mija", "agora", "obrigado."]);
    let result = convert_midi_with_profile(
        &midi,
        "english",
        None,
        ExportTarget::Ustx,
        PronunciationProfile::Automatic,
    );
    assert!(result.ok);
    let note = &result.svp.as_ref().unwrap().tracks[0].notes[2];
    assert_eq!(
        note.pronunciation_language,
        Some(PronunciationLanguage::Portuguese)
    );
    assert!(
        !matches!(&note.lyric, verse_lib::engine::projection::ProjectedLyric::Pronounced { phonemes, .. } if phonemes == "m i x a")
    );
}

#[test]
fn repeated_german_contraction_cannot_anchor_its_own_language() {
    let midi = score(&["geht's", "geht's", "geht's"]);
    let result = convert_midi_with_profile(
        &midi,
        "english",
        None,
        ExportTarget::Ustx,
        PronunciationProfile::Automatic,
    );
    assert!(result.ok);
    assert!(result.svp.unwrap().tracks[0]
        .notes
        .iter()
        .all(|n| n.pronunciation_language != Some(PronunciationLanguage::German)));
}

#[test]
fn unmarked_tail_cannot_be_claimed_as_a_standalone_contraction() {
    use verse_lib::engine::midi::{Kind, Syllabic};
    let mut midi = score(&["ma", "pa'"]);
    let mut first = true;
    for track in &mut midi.tracks {
        for event in &mut track.events {
            if let Kind::NoteOn(note) = &mut event.kind {
                if first && !note.lyrics.is_empty() {
                    note.lyrics[0].syllabic = Some(Syllabic::Begin);
                    first = false;
                }
            }
        }
    }
    let result = convert_midi_with_profile(
        &midi,
        "english",
        None,
        ExportTarget::Ustx,
        PronunciationProfile::SpanishDiffSinger,
    );
    assert!(result.ok);
    assert!(result
        .tracks
        .iter()
        .flat_map(|t| &t.warnings)
        .any(|d| d.code == "DIFFSINGER_PRONUNCIATION_INCOMPLETE_WORD"));
    let yaml: serde_yaml::Value = serde_yaml::from_slice(
        &target::serialize_to(ExportTarget::Ustx, result.svp.as_ref().unwrap()).unwrap(),
    )
    .unwrap();
    assert!(!notes(&yaml)[1]["lyric"].as_str().unwrap().contains("[p a]"));
}

#[test]
fn dashed_source_fragment_cannot_be_claimed_as_a_contraction() {
    let midi = score(&["o-", "brigado"]);
    for profile in [
        PronunciationProfile::PortugueseDiffSinger,
        PronunciationProfile::Automatic,
    ] {
        let result = convert_midi_with_profile(&midi, "english", None, ExportTarget::Ustx, profile);
        assert!(result.ok);
        let yaml: serde_yaml::Value = serde_yaml::from_slice(
            &target::serialize_to(ExportTarget::Ustx, result.svp.as_ref().unwrap()).unwrap(),
        )
        .unwrap();
        let n = notes(&yaml);
        assert!(
            !n[1]["lyric"].as_str().unwrap().starts_with("brigado["),
            "{profile:?}"
        );
    }
}

#[test]
fn explicitly_single_word_does_not_inherit_a_previous_begin() {
    use verse_lib::engine::midi::{Kind, Syllabic};
    let mut midi = score(&["ma", "pa'"]);
    for track in &mut midi.tracks {
        let mut words = 0;
        for event in &mut track.events {
            if let Kind::NoteOn(note) = &mut event.kind {
                if let Some(lyric) = note.lyrics.first_mut() {
                    lyric.syllabic = Some(if words == 0 {
                        Syllabic::Begin
                    } else {
                        Syllabic::Single
                    });
                    words += 1;
                }
            }
        }
    }
    let result = convert_midi_with_profile(
        &midi,
        "english",
        None,
        ExportTarget::Ustx,
        PronunciationProfile::SpanishDiffSinger,
    );
    assert!(result.ok);
    let yaml: serde_yaml::Value = serde_yaml::from_slice(
        &target::serialize_to(ExportTarget::Ustx, result.svp.as_ref().unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(notes(&yaml)[1]["lyric"].as_str(), Some("pa'[p a]"));
}

#[test]
fn explicitly_new_begin_does_not_inherit_a_previous_begin() {
    use verse_lib::engine::midi::{Kind, Syllabic};
    let mut midi = score(&["ma", "maint’", "nant"]);
    for track in &mut midi.tracks {
        let mut words = 0;
        for event in &mut track.events {
            if let Kind::NoteOn(note) = &mut event.kind {
                if let Some(lyric) = note.lyrics.first_mut() {
                    lyric.syllabic = Some(if words < 2 {
                        Syllabic::Begin
                    } else {
                        Syllabic::End
                    });
                    words += 1;
                }
            }
        }
    }
    let result = convert_midi_with_profile(
        &midi,
        "english",
        None,
        ExportTarget::Ustx,
        PronunciationProfile::FrenchMillefeuille,
    );
    assert!(result.ok);
    let yaml: serde_yaml::Value = serde_yaml::from_slice(
        &target::serialize_to(ExportTarget::Ustx, result.svp.as_ref().unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        notes(&yaml)[1]["lyric"].as_str(),
        Some("maint’[fr/m fr/in fr/t]")
    );
    assert_eq!(notes(&yaml)[2]["lyric"].as_str(), Some("nant[fr/n fr/en]"));
}
