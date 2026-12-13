use verse_lib::engine::language;
use verse_lib::engine::midi::{Lyric, NoteSource, Syllabic};
use verse_lib::engine::projection::{
    NoteEvidence, NoteOrigin, ProjectedLyric, ProjectedNote, ProjectedTrack, PronunciationLanguage,
};

fn note(text: &str, onset: u32, syllabic: Option<Syllabic>) -> ProjectedNote {
    let mut lyric = Lyric::text(format!("lyric-{onset}"), text.to_owned());
    lyric.syllabic = syllabic;
    ProjectedNote {
        performance: None,
        pronunciation_language: None,
        onset_ticks: onset,
        duration_ticks: 240,
        pitch: 60,
        lyric: ProjectedLyric::Source(Box::new(lyric)),
        source_evidence: None,
    }
}

fn route(notes: &[ProjectedNote]) -> Vec<Option<PronunciationLanguage>> {
    let ids = (0..notes.len())
        .map(|index| format!("note-{index}"))
        .collect::<Vec<_>>();
    language::route(notes, &ids).languages
}

fn set_source_domain(note: &mut ProjectedNote, note_id: &str, track_id: &str) {
    note.source_evidence = Some(NoteEvidence {
        note_id: note_id.to_owned(),
        note_on_event_id: format!("{note_id}-on"),
        note_off_event_id: format!("{note_id}-off"),
        lyric_id: Some(format!("{note_id}-lyric")),
        lyric_event_id: Some(format!("{note_id}-event")),
        origin: Some(NoteOrigin {
            track_id: track_id.to_owned(),
            note_on_order: 0,
            note_off_order: 1,
            source: NoteSource {
                id: note_id.to_owned(),
                part_id: Some("part-1".into()),
                staff_id: Some("staff-1".into()),
                voice: Some("voice-1".into()),
                occurrence: 1,
                ..NoteSource::default()
            },
            lyric_conflict: false,
            continuation: None,
        }),
    });
}

#[test]
fn homophonous_cries_uses_french_context_without_flipping_english() {
    let french = [note("tu", 0, None), note("cries", 240, None)];
    assert_eq!(
        route(&french),
        [Some(PronunciationLanguage::French); 2],
        "French tu cries uses the local homophone reading"
    );

    let english = [note("she", 0, None), note("cries", 240, None)];
    assert_eq!(
        route(&english),
        [Some(PronunciationLanguage::English); 2],
        "English she cries retains English ownership"
    );
}

#[test]
fn short_french_anchor_yields_to_complete_english_phrase_evidence() {
    let notes = [
        note("she", 0, None),
        note("loves", 240, None),
        note("ta", 480, None),
        note("my", 720, None),
        note("song", 960, None),
    ];
    assert_eq!(
        route(&notes),
        [Some(PronunciationLanguage::English); 5],
        "two exclusive English words and a strong English phrase outweigh isolated ta"
    );

    let fragment = [
        note("she", 0, None),
        note("loves", 240, None),
        note("ta", 480, Some(Syllabic::End)),
    ];
    assert_eq!(
        route(&fragment),
        [Some(PronunciationLanguage::English); 3],
        "an incomplete source fragment inherits its source-row owner"
    );
}

#[test]
fn english_fragment_in_technical_lane_inherits_only_source_domain_language() {
    let mut original_notes = [
        note("she", 0, None),
        note("loves", 240, None),
        note("my", 720, None),
        note("song", 960, None),
    ];
    for (index, note) in original_notes.iter_mut().enumerate() {
        set_source_domain(note, &format!("original-{index}"), "original-track");
    }
    let mut fragment_note = note("ta", 480, Some(Syllabic::End));
    set_source_domain(&mut fragment_note, "fragment-ta", "polyphonic-member-1");
    let mut original = ProjectedTrack {
        name: "original".into(),
        source_track_id: "original-track".into(),
        muted: false,
        notes: original_notes.into(),
    };
    let mut technical = ProjectedTrack {
        name: "polyphonic member 1".into(),
        source_track_id: "polyphonic-member-1".into(),
        muted: false,
        notes: vec![fragment_note],
    };

    language::route_tracks(&mut [&mut original, &mut technical]);

    assert_eq!(
        technical.notes[0].pronunciation_language,
        Some(PronunciationLanguage::English)
    );
    let ProjectedLyric::Source(source) = &technical.notes[0].lyric else {
        panic!("source fragment remains source text")
    };
    assert_eq!(source.raw, "ta");
}

#[test]
fn exact_audited_changer_layout_routes_the_complete_word_as_french() {
    let notes = [
        note("chan", 0, Some(Syllabic::Begin)),
        note("ger", 240, Some(Syllabic::End)),
    ];
    assert_eq!(
        route(&notes),
        [Some(PronunciationLanguage::French); 2],
        "an exact French layout owns the whole spelled word"
    );
}

#[test]
fn audited_changer_routes_syllables_on_both_polyphonic_members() {
    let mut original_notes = [
        note("chan", 0, Some(Syllabic::Begin)),
        note("ger", 240, Some(Syllabic::End)),
    ];
    for (index, note) in original_notes.iter_mut().enumerate() {
        set_source_domain(
            note,
            if index == 0 {
                "source-chan"
            } else {
                "source-ger"
            },
            "original-track",
        );
    }
    let mut member_one_note = note("chan", 0, Some(Syllabic::Begin));
    let mut member_two_note = note("chan", 0, Some(Syllabic::Begin));
    set_source_domain(&mut member_one_note, "source-chan", "original-track");
    set_source_domain(&mut member_two_note, "source-chan", "original-track");
    let mut original = ProjectedTrack {
        name: "original".into(),
        source_track_id: "original-track".into(),
        muted: false,
        notes: original_notes.into(),
    };
    let mut member_one = ProjectedTrack {
        name: "polyphonic member 1".into(),
        source_track_id: "member-one".into(),
        muted: false,
        notes: vec![member_one_note],
    };
    let mut member_two = ProjectedTrack {
        name: "polyphonic member 2".into(),
        source_track_id: "member-two".into(),
        muted: false,
        notes: vec![member_two_note],
    };

    language::route_tracks(&mut [&mut original, &mut member_one, &mut member_two]);

    assert_eq!(
        original.notes[1].pronunciation_language,
        Some(PronunciationLanguage::French),
        "the original ger syllable belongs to the audited changer layout"
    );
    assert_eq!(
        member_one.notes[0].pronunciation_language,
        Some(PronunciationLanguage::French)
    );
    assert_eq!(
        member_two.notes[0].pronunciation_language,
        Some(PronunciationLanguage::French)
    );
    for note in member_one.notes.iter().chain(&member_two.notes) {
        let ProjectedLyric::Source(source) = &note.lyric else {
            panic!("source syllable remains source text")
        };
        assert_eq!(source.raw, "chan");
    }
}
