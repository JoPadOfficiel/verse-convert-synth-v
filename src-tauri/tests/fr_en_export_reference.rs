//! Reproducible complete exports for French and English regression comparisons.
use std::io::Write;
use verse_lib::engine::convert::convert_midi_with_profile;
use verse_lib::engine::musicxml;
use verse_lib::engine::target::{self, ExportTarget, PronunciationProfile};

#[test]
#[ignore = "Writes synthetic regression exports to a new external directory"]
fn export_fr_en_reference() {
    let dir = std::path::PathBuf::from(
        std::env::var_os("VERSE_FR_EN_REFERENCE_DIR").expect("output directory"),
    );
    std::fs::create_dir(&dir).expect("new output directory");
    let mut fr = vec![
        "p'tit".to_owned(),
        "maint’".into(),
        "nant".into(),
        "petit".into(),
        "maintenant".into(),
        "nous".into(),
        "irons".into(),
        "encore".into(),
    ];
    let mut en = vec![
        "ev'ry".to_owned(),
        "every".into(),
        "goin’".into(),
        "can't".into(),
        "read".into(),
        "world".into(),
    ];
    for data in [
        include_str!("../src/engine/target/written-fr.tsv"),
        include_str!("../src/engine/target/families-fr.tsv"),
    ] {
        fr.extend(
            data.lines()
                .filter(|l| !l.starts_with('#') && !l.is_empty())
                .map(|l| l.split_once('\t').unwrap().0.to_owned()),
        );
    }
    for data in [
        include_str!("../src/engine/target/written-en.tsv"),
        include_str!("../src/engine/target/families-en.tsv"),
    ] {
        en.extend(
            data.lines()
                .filter(|l| !l.starts_with('#') && !l.is_empty())
                .map(|l| l.split_once('\t').unwrap().0.to_owned()),
        );
    }
    let mut mixed = fr.clone();
    mixed.extend(en.clone());
    for (name, words, profile) in [
        ("fr", &fr, PronunciationProfile::FrenchMillefeuille),
        ("en", &en, PronunciationProfile::EnglishArpabet),
        ("automatic", &mixed, PronunciationProfile::Automatic),
    ] {
        for (batch, chunk) in words.chunks(32).enumerate() {
            let notes: String = chunk.iter().map(|w| {
                let w = w.replace('&', "&amp;").replace('<', "&lt;");
                format!("<note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><lyric><text>{w}</text></lyric></note>")
            }).collect();
            let xml = format!("<score-partwise version=\"4.0\"><part-list><score-part id=\"P1\"><part-name>Voice</part-name></score-part></part-list><part id=\"P1\"><measure number=\"1\"><attributes><divisions>1</divisions></attributes>{notes}</measure></part></score-partwise>");
            let midi = musicxml::parse(xml.as_bytes()).unwrap();
            for target in [ExportTarget::Ustx, ExportTarget::Svp] {
                let result = convert_midi_with_profile(&midi, "english", None, target, profile);
                assert!(result.ok);
                let bytes = target::serialize_to(target, result.svp.as_ref().unwrap()).unwrap();
                let ext = if target == ExportTarget::Ustx {
                    "ustx"
                } else {
                    "svp"
                };
                let mut out = std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(dir.join(format!("{name}-{batch:03}.{ext}")))
                    .unwrap();
                out.write_all(&bytes).unwrap();
            }
        }
    }
}
