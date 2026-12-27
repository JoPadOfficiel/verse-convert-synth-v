//! French Millefeuille pronunciation with indexed, pinned community readings.
//!
//! `french-lexicon.tsv` pins the community readings and their original symbols.
//! Layouts below choose sung variants only from source note evidence. Numbers
//! in dictionary keys are literal variants, never a general schwa convention.
use std::{collections::HashMap, sync::OnceLock};

use super::lexical as shared;
use crate::engine::convert::{Diagnostic, DiagnosticSeverity};
use crate::engine::lectura::{
    spelling_liaison, Failure, Label, LiaisonPredictor, LOOKUP_FAILED, MAX_TOKENS,
};
use crate::engine::midi::{Lyric, LyricExtension, LyricState, Syllabic};
use crate::engine::projection::{ProjectedLyric, ProjectedNote, PronunciationLanguage};
use crate::engine::syllable::{preserve_bracketed_melismas, touches, SYLLABLE_HYPHENS};
use unicode_normalization::UnicodeNormalization;

// The misspelling is the actual installed OpenUtau type name.
pub const PHONEMIZER: &str = "OpenUtau.Core.DiffSinger.DiffSingerFrenchMillfeuillePhonemizer";
pub const UNSUPPORTED: &str = "FRENCH_PRONUNCIATION_UNSUPPORTED";
pub const APPLIED: &str = "FRENCH_PRONUNCIATION_APPLIED";
pub const LIAISON: &str = "FRENCH_LIAISON_APPLIED";

const LEXICON: &str = include_str!("french-lexicon.tsv");

const COMMUNITY: &str = include_str!("french-community.tsv");
static CURATED_INDEX: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
static COMMUNITY_INDEX: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();

// Audited homophonous inflections missing from the pinned dictionary. These
// literal aliases do not establish a general rule for written final s/t.
const LEXICAL_ALIASES: &[(&str, &str)] = &[
    ("regardes", "regarde"),
    ("mords", "mord"),
    ("soupçonnes", "soupçonne"),
    ("aboie", "abois"),
    // These inflections share the attested spoken form of the cited base.
    // The pinned community readings add an unspoken vowel to chantent and
    // omit chantai, so use the exact spoken-equivalent forms.
    ("chantent", "chante"),
    ("chantai", "chanté"),
    ("cries", "crie"),
    ("bourdonnent", "bourdonne"),
    // The first community entry spells out the ending. Use the singular
    // or a reviewed variant for the pronunciation before liaison.
    ("actuelles", "actuelle"),
    ("apaches", "apache"),
    ("bains", "bain"),
    ("broderies", "broderie"),
    ("buttes", "butte"),
    ("cites", "cite"),
    ("festins", "festin"),
    ("jardins", "jardin"),
    ("maries", "marie"),
    ("photos", "photo"),
    ("pieds", "pied"),
    ("solidaires", "solidaire"),
    ("transports", "transports(2)"),
    ("unes", "une"),
    ("villas", "villa"),
    ("avez", "avez(2)"),
    ("gardez", "gardez(2)"),
    ("sachez", "sachez(2)"),
    // Missing spellings with an attested homophone.
    ("chouchous", "chouchou"),
    ("loulous", "loulou"),
    ("bossé", "bosser"),
    ("disquaire", "disquaires"),
    ("pries", "prie"),
];

fn normalize(text: &str) -> String {
    shared::normalize(text)
}

/// These base forms need grammatical context. Numbered source variants remain
/// explicit choices; their number is never interpreted as a general rule.
fn ambiguous(key: &str) -> bool {
    matches!(
        key,
        "bus" | "fils" | "as" | "tous" | "os" | "plus" | "couvent"
        | "content" | "portions" | "président" | "résident" | "sens" | "est"
        // These audited isolated fragments also collide with rare dictionary
        // lexemes; only a complete word/layout can disambiguate their use.
        | "rai" | "ur" | "urs" | "ure" | "ures"
    )
}

pub(crate) fn lexical(key: &str) -> Option<String> {
    if let Some((_, reading)) = LEXICAL_ALIASES.iter().find(|(alias, _)| *alias == key) {
        return lexical(reading);
    }
    if question_compound(key) {
        return Some("fr/k fr/ae fr/s".into());
    }
    let special = match key {
        "l'an" => Some("fr/l fr/en"),
        "courons" => Some("fr/k fr/ou fr/r fr/on"),
        "taff" => Some("fr/t fr/ah fr/f"),
        "thunes" => Some("fr/t fr/uh fr/n"),
        "p'tite" => Some("fr/p fr/t fr/ih fr/t"),
        "zik" => Some("fr/z fr/ih fr/k"),
        "d'un" => Some("fr/d fr/in"),
        "ouh" => Some("fr/ou"),
        "tau" => Some("fr/t fr/oh"),
        "rê" => Some("fr/r fr/ae"),
        "laisses" => return lexical("laisse"),
        "qu'est" => Some("fr/k fr/ae"),
        "montrerai" => Some("fr/m fr/on fr/t fr/r fr/ee fr/r fr/eh"),
        _ => None,
    };
    if let Some(hint) = special {
        return Some(hint.into());
    }
    // The original curated grammatical reading of est supports the verified
    // est/un liaison. Other ambiguous base forms remain unforced.
    if let Some(hint) = CURATED_INDEX
        .get_or_init(|| shared::index(LEXICON))
        .get(key)
    {
        return Some((*hint).into());
    }
    if ambiguous(key) {
        return None;
    }
    let dictionary = COMMUNITY_INDEX.get_or_init(|| shared::index(COMMUNITY));
    if let Some(hint) = dictionary.get(key) {
        return Some((*hint).into());
    }
    if key.contains('œ') {
        if let Some(hint) = dictionary.get(key.replace('œ', "oe").as_str()) {
            return Some((*hint).into());
        }
    }
    // An explicit elision contributes its consonant only when its remainder
    // is itself known. It does not create a liaison at another word boundary.
    for (prefix, phone) in [
        ("l'", "fr/l"),
        ("d'", "fr/d"),
        ("j'", "fr/j"),
        ("t'", "fr/t"),
        ("m'", "fr/m"),
        ("n'", "fr/n"),
        ("s'", "fr/s"),
        ("c'", "fr/s"),
        ("qu'", "fr/k"),
    ] {
        if let Some(remainder) = key.strip_prefix(prefix) {
            if !remainder.contains('\'')
                && !ambiguous(remainder)
                && (remainder.chars().count() > 1 || matches!(remainder, "a" | "y"))
            {
                let hint = lexical(remainder);
                if let Some(hint) = hint {
                    return Some(format!("{phone} {hint}"));
                }
            }
        }
    }
    None
}

fn question_compound(key: &str) -> bool {
    key.split(SYLLABLE_HYPHENS).collect::<Vec<_>>().as_slice() == ["qu'est", "ce"]
}

fn audited_compound_lexical(key: &str) -> Option<String> {
    let parts: Vec<_> = key.split(SYLLABLE_HYPHENS).collect();
    if parts.as_slice() != ["suis", "moi"] {
        return None;
    }
    parts
        .into_iter()
        .map(lexical)
        .collect::<Option<Vec<_>>>()
        .map(|hints| hints.join(" "))
}

pub(crate) fn audited_lexical(key: &str) -> Option<String> {
    // Missing accents are a rendering repair after French ownership is
    // established. They must not count as extra language evidence.
    match key {
        "reves" => return lexical("rêves"),
        "frissonn" => {
            return lexical("frissonner")?
                .strip_suffix(" fr/eh")
                .map(str::to_owned)
        }
        "qu'j'aurais" => return lexical("aurais").map(|phones| format!("fr/k fr/j {phones}")),
        "t'bou-ches" => return lexical("t'bouches"),
        _ => {}
    }
    lexical(key)
        .or_else(|| audited_compound_lexical(key))
        .or_else(|| regular_inflection(key))
}

// Rendering only. Require agreement between two dictionary forms before
// reusing a regular stem. Spelling changes and homographs stay unresolved.
fn regular_inflection(key: &str) -> Option<String> {
    if ambiguous(key) || !key.chars().all(char::is_alphabetic) {
        return None;
    }
    let stem = key.strip_suffix("es").or_else(|| key.strip_suffix("ons"))?;
    if stem.chars().count() < 3 {
        return None;
    }
    // The two plural futures share a pronunciation (liront / lirons).
    // Require an infinitive or a matching singular future as corroboration.
    if key.ends_with("rons") {
        if let Some(plural) = lexical(&format!("{stem}ont")) {
            if let Some(base) = plural.strip_suffix(" fr/r fr/on") {
                if lexical(stem).is_some()
                    || lexical(&format!("{stem}a")) == Some(format!("{base} fr/r fr/ah"))
                {
                    return Some(plural);
                }
            }
        }
    }
    if key.ends_with("erons") && lexical(stem).is_some() {
        let future = lexical(&format!("{stem}a"))?;
        let base = future.strip_suffix(" fr/r fr/ah")?;
        return Some(format!("{base} fr/r fr/on"));
    }
    // mangeons keeps the soft g of mange / manger.
    let stem = if key.ends_with("geons") {
        stem.strip_suffix('e')?
    } else {
        stem
    };
    let present = lexical(&format!("{stem}e"))?;
    let agrees = |suffix: &str| {
        lexical(&format!("{stem}{suffix}"))
            .is_some_and(|form| form.strip_suffix(" fr/eh") == Some(present.as_str()))
    };
    if !agrees("er") && !agrees("ez") {
        return None;
    }
    if key.ends_with("es") {
        return Some(present);
    }
    if stem.ends_with(['c', 'i', 'y'])
        || key.ends_with("gons")
        || (stem.ends_with('u') && !stem.ends_with("ou"))
    {
        return None;
    }
    Some(format!("{present} fr/on"))
}

fn automatic_word_key(notes: &[ProjectedNote], members: &[usize]) -> String {
    let parts = members
        .iter()
        .map(|&i| candidate(&notes[i].lyric))
        .collect::<Option<Vec<_>>>();
    if let Some(parts) = parts {
        if parts == ["suis", "moi"] {
            return "suis-moi".into();
        }
        let key = parts.concat();
        if contains_lexeme(&key) {
            return key;
        }
    }
    shared::preferred_joined_key(notes, members, contains_lexeme)
}

/// Read-only lexical evidence for the automatic FR/EN/ES/PT router. Membership says
/// a spelling exists in the French resources; it does not choose a pronunciation
/// or override ambiguity safeguards used by the actual pronunciation pass.
pub(crate) fn contains_lexeme(key: &str) -> bool {
    let key = normalize(key);
    if key.is_empty() {
        return false;
    }
    if matches!(
        key.as_str(),
        "d'un"
            | "ouh"
            | "tau"
            | "rê"
            | "laisses"
            | "qu'est"
            | "qu'est-ce"
            | "montrerai"
            | "sifflant"
    ) || question_compound(&key)
        || LEXICAL_ALIASES.iter().any(|(alias, _)| *alias == key)
    {
        return true;
    }
    CURATED_INDEX
        .get_or_init(|| shared::index(LEXICON))
        .contains_key(key.as_str())
        || COMMUNITY_INDEX
            .get_or_init(|| shared::index(COMMUNITY))
            .contains_key(key.as_str())
        || lexical(&key).is_some()
}

/// Automatic routing may use the same narrowly audited compound readings.
/// Ordinary membership remains a literal dictionary/alias lookup.
pub(crate) fn contains_automatic_lexeme(key: &str) -> bool {
    contains_lexeme(key) || audited_compound_lexical(&normalize(key)).is_some()
}

fn standalone_allowed(lyric: &ProjectedLyric, key: &str) -> bool {
    // FR-001 explicitly audited these isolated spellings despite orphan score
    // metadata. New community entries need a complete word or an independent
    // source token, not an unfinished Begin/Middle/End fragment.
    source(lyric).is_some_and(|source| {
        matches!(source.syllabic, None | Some(Syllabic::Single))
            || CURATED_INDEX
                .get_or_init(|| shared::index(LEXICON))
                .contains_key(key)
            || matches!(key, "d'un" | "tau" | "rê" | "laisses")
    })
}

struct Layout {
    // An empty identity denotes the independent words in `syllables`.
    word: &'static str,
    syllables: &'static [&'static str],
    hints: &'static [&'static str],
    // Only explicitly audited sung layouts can override a premature End.
    orphan_end_slots: &'static [usize],
}

impl Layout {
    fn whole_word(&self) -> bool {
        matches!(
            self.word,
            "siffle" | "siffle(2)" | "souffle" | "cloches" | "d'hier" | "d'hiver"
        )
    }
}

// Each slot is an attack, including repeated vowels;
// only an actual source extension (or a bracketed empty slot) becomes a hold.
const LAYOUTS: &[Layout] = &[
    // The source writes two attacks of one nasal vowel, not a final n or a
    // continuation. These literal repairs require bilateral score evidence.
    Layout {
        word: "blanc",
        syllables: &["blanc", "an"],
        hints: &["fr/b fr/l fr/en", "fr/en"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "blanc",
        syllables: &["blan", "an"],
        hints: &["fr/b fr/l fr/en", "fr/en"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "ville blafarde",
        syllables: &["vil", "lebla", "far", "de"],
        hints: &[
            "fr/v fr/ih",
            "fr/l fr/b fr/l fr/ah",
            "fr/f fr/ah fr/r",
            "fr/d fr/ee",
        ],
        orphan_end_slots: &[],
    },
    // The first n is explicitly written on the attack (a source-spelled
    // liaison); it is not inferred from a preceding word.
    Layout {
        word: "animal",
        syllables: &["na", "ni", "mal"],
        hints: &["fr/n fr/ah", "fr/n fr/ih", "fr/m fr/ah fr/l"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "",
        syllables: &["crois", "a"],
        hints: &["fr/k fr/r fr/w fr/ah", "fr/ah"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "regarde",
        syllables: &["re", "garde"],
        hints: &["fr/r fr/ee", "fr/g fr/ah fr/r fr/d"],
        orphan_end_slots: &[],
    },
    // Source-sung contractions and final schwas need separate attacks, not an
    // independent dictionary reading of the ending (e.g. determiner des).
    Layout {
        word: "regardes",
        syllables: &["rgar", "des"],
        hints: &["fr/r fr/g fr/ah fr/r", "fr/d fr/ee"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "",
        syllables: &["que", "tu"],
        hints: &["fr/k fr/ee", "fr/t fr/uh"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "montrerai",
        syllables: &["mon", "tre", "rai"],
        hints: &["fr/m fr/on", "fr/t fr/r fr/ee", "fr/r fr/eh"],
        orphan_end_slots: &[1],
    },
    Layout {
        word: "frissonne",
        syllables: &["fris", "sonne"],
        hints: &["fr/f fr/r fr/ih", "fr/s fr/oo fr/n"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "une",
        syllables: &["u", "ne"],
        hints: &["fr/uh", "fr/n fr/ee"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "rage",
        syllables: &["ra", "ge"],
        hints: &["fr/r fr/ah", "fr/j fr/ee"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "sommeille",
        syllables: &["som", "meille"],
        hints: &["fr/s fr/oo", "fr/m fr/ae fr/y"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "j'aboie",
        syllables: &["j'a", "boie"],
        hints: &["fr/j fr/ah", "fr/b fr/w fr/ah"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "là",
        syllables: &["là", "a"],
        hints: &["fr/l fr/ah", "fr/ah"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "",
        syllables: &["sais", "tu"],
        hints: &["fr/s fr/ae", "fr/t fr/uh"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "grenade",
        syllables: &["gre", "nad"],
        hints: &["fr/g fr/r fr/ee", "fr/n fr/ah fr/d"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "murmures",
        syllables: &["mur", "mu", "u", "ures"],
        hints: &["fr/m fr/uh fr/r", "fr/m fr/uh", "fr/uh", "fr/uh fr/r"],
        orphan_end_slots: &[1],
    },
    Layout {
        word: "murmure",
        syllables: &["mur", "mu", "u", "ure"],
        hints: &["fr/m fr/uh fr/r", "fr/m fr/uh", "fr/uh", "fr/uh fr/r"],
        orphan_end_slots: &[1],
    },
    Layout {
        word: "j'effacerai",
        syllables: &["j'ef", "fa", "ce", "rai"],
        hints: &["fr/j fr/ae", "fr/f fr/ah", "fr/s fr/ee", "fr/r fr/ae"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "courants",
        syllables: &["cou", "rant", "an", "an"],
        hints: &["fr/k fr/ou", "fr/r fr/en", "fr/en", "fr/en"],
        orphan_end_slots: &[1],
    },
    Layout {
        word: "courants",
        syllables: &["cou", "rants", "an", "an"],
        hints: &["fr/k fr/ou", "fr/r fr/en", "fr/en", "fr/en"],
        orphan_end_slots: &[1],
    },
    Layout {
        word: "partir",
        syllables: &["par", "ti", "i", "ir"],
        hints: &["fr/p fr/ah fr/r", "fr/t fr/ih", "fr/ih", "fr/ih fr/r"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "espace",
        syllables: &["es", "pa", "a", "ace"],
        hints: &["fr/ae fr/s", "fr/p fr/ah", "fr/ah", "fr/ah fr/s"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "amours",
        syllables: &["a", "mou", "ou", "ours"],
        hints: &["fr/ah", "fr/m fr/ou", "fr/ou", "fr/ou fr/r"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "amours",
        syllables: &["a", "mou", "ou", "our"],
        hints: &["fr/ah", "fr/m fr/ou", "fr/ou", "fr/ou fr/r"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "m'arrête",
        syllables: &["m'ar", "rê", "te"],
        hints: &["fr/m fr/ah", "fr/r fr/ae", "fr/t fr/ee"],
        orphan_end_slots: &[1],
    },
    Layout {
        word: "murs",
        syllables: &["mu", "u", "urs"],
        hints: &["fr/m fr/uh", "fr/uh", "fr/uh fr/r"],
        orphan_end_slots: &[0],
    },
    Layout {
        word: "mur",
        syllables: &["mu", "u", "ur"],
        hints: &["fr/m fr/uh", "fr/uh", "fr/uh fr/r"],
        orphan_end_slots: &[0],
    },
    Layout {
        word: "rêves",
        syllables: &["rê", "ê", "ves"],
        hints: &["fr/r fr/ae", "fr/ae", "fr/v fr/ee"],
        orphan_end_slots: &[0],
    },
    Layout {
        word: "rêves",
        syllables: &["rêves", "ê", "ves"],
        hints: &["fr/r fr/ae", "fr/ae", "fr/v fr/ee"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "rêve",
        syllables: &["rê", "ê", "ve"],
        hints: &["fr/r fr/ae", "fr/ae", "fr/v fr/ee"],
        orphan_end_slots: &[0],
    },
    Layout {
        word: "vent",
        syllables: &["vent", "en", "ent"],
        hints: &["fr/v fr/en", "fr/en", "fr/en"],
        orphan_end_slots: &[0],
    },
    Layout {
        word: "court",
        syllables: &["court", "ou", "ourt"],
        hints: &["fr/k fr/ou", "fr/ou", "fr/ou fr/r"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "fond",
        syllables: &["fond", "on", "on"],
        hints: &["fr/f fr/on", "fr/on", "fr/on"],
        orphan_end_slots: &[0, 1],
    },
    Layout {
        word: "tempêtes",
        syllables: &["tem", "pê", "tes"],
        hints: &["fr/t fr/en", "fr/p fr/ae", "fr/t fr/ee"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "tempête",
        syllables: &["tem", "pê", "te"],
        hints: &["fr/t fr/en", "fr/p fr/ae", "fr/t fr/ee"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "blessures",
        syllables: &["bles", "su", "res"],
        hints: &["fr/b fr/l fr/ae", "fr/s fr/uh", "fr/r fr/ee"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "raison s'achève",
        syllables: &["rai", "sons'a", "chève"],
        hints: &["fr/r fr/ae", "fr/z fr/on fr/s fr/ah", "fr/sh fr/ae fr/v"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "garderai",
        syllables: &["gar", "de", "rai"],
        hints: &["fr/g fr/ah fr/r", "fr/d fr/ee", "fr/r fr/ae"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "trompettes",
        syllables: &["trom", "pet", "te"],
        hints: &["fr/t fr/r fr/on", "fr/p fr/ae", "fr/t fr/ee"],
        orphan_end_slots: &[1],
    },
    Layout {
        word: "trompettes",
        syllables: &["trom", "pet", "tes"],
        hints: &["fr/t fr/r fr/on", "fr/p fr/ae", "fr/t fr/ee"],
        orphan_end_slots: &[1],
    },
    Layout {
        word: "presse",
        syllables: &["pre", "sse", "e"],
        hints: &["fr/p fr/r fr/ae", "fr/s fr/ee", "fr/ee"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "trace",
        syllables: &["tra", "a", "ce"],
        hints: &["fr/t fr/r fr/ah", "fr/ah", "fr/s fr/ee"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "l'exil",
        syllables: &["l'e", "xi", "il"],
        hints: &["fr/l fr/ae", "fr/g fr/z fr/ih", "fr/ih fr/l"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "l'empreinte",
        syllables: &["l'em", "prein", "te"],
        hints: &["fr/l fr/en", "fr/p fr/r fr/in", "fr/t fr/ee"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "blessure",
        syllables: &["bles", "su", "re"],
        hints: &["fr/b fr/l fr/ae", "fr/s fr/uh", "fr/r fr/ee"],
        orphan_end_slots: &[1],
    },
    Layout {
        word: "jours",
        syllables: &["jours", "ou", "our"],
        hints: &["fr/j fr/ou", "fr/ou", "fr/ou fr/r"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "jours",
        syllables: &["jours", "ou", "ours"],
        hints: &["fr/j fr/ou", "fr/ou", "fr/ou fr/r"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "espace",
        syllables: &["es", "pa", "ace"],
        hints: &["fr/ae fr/s", "fr/p fr/ah", "fr/ah fr/s"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "",
        syllables: &["au", "bout", "de"],
        hints: &["fr/oh", "fr/b fr/ou", "fr/d fr/ee"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "m'arrête",
        syllables: &["m'ar", "rête"],
        hints: &["fr/m fr/ah", "fr/r fr/ae fr/t"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "jure",
        syllables: &["ju", "ure"],
        hints: &["fr/j fr/uh", "fr/uh fr/r"],
        orphan_end_slots: &[0],
    },
    Layout {
        word: "changer",
        syllables: &["chan", "ger"],
        hints: &["fr/sh fr/en", "fr/j fr/eh"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "même",
        syllables: &["mê", "me"],
        hints: &["fr/m fr/ae", "fr/m fr/ee"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "presse",
        syllables: &["pres", "se"],
        hints: &["fr/p fr/r fr/ae", "fr/s fr/ee"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "rêves",
        syllables: &["rê", "ves"],
        hints: &["fr/r fr/ae", "fr/v fr/ee"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "rêve",
        syllables: &["rê", "ve"],
        hints: &["fr/r fr/ae", "fr/v fr/ee"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "blessures",
        syllables: &["bles", "sures"],
        hints: &["fr/b fr/l fr/ae", "fr/s fr/uh fr/r"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "blessure",
        syllables: &["bles", "sure"],
        hints: &["fr/b fr/l fr/ae", "fr/s fr/uh fr/r"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "amours",
        syllables: &["a", "mours"],
        hints: &["fr/ah", "fr/m fr/ou fr/r"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "laisses",
        syllables: &["lais", "ses"],
        hints: &["fr/l fr/ae", "fr/s fr/ee"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "genoux",
        syllables: &["ge", "noux"],
        hints: &["fr/j fr/ee", "fr/n fr/ou"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "ferons",
        syllables: &["fe", "rons"],
        hints: &["fr/f fr/ee", "fr/r fr/on"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "moments",
        syllables: &["mo", "ments"],
        hints: &["fr/m fr/oo", "fr/m fr/en"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "j'irai",
        syllables: &["j'i", "rai"],
        hints: &["fr/j fr/ih", "fr/r fr/ae"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "raison",
        syllables: &["rai", "son"],
        hints: &["fr/r fr/ae", "fr/z fr/on"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "s'achève",
        syllables: &["s'a", "chève"],
        hints: &["fr/s fr/ah", "fr/sh fr/ae fr/v"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "garde",
        syllables: &["gar", "de"],
        hints: &["fr/g fr/ah fr/r", "fr/d fr/ee"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "force",
        syllables: &["for", "ce"],
        hints: &["fr/f fr/oo fr/r", "fr/s fr/ee"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "tempête",
        syllables: &["tem", "pête"],
        hints: &["fr/t fr/en", "fr/p fr/ae fr/t"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "courant",
        syllables: &["cou", "rant"],
        hints: &["fr/k fr/ou", "fr/r fr/en"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "plier",
        syllables: &["pli", "er"],
        hints: &["fr/p fr/l fr/ih", "fr/y fr/eh"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "années",
        syllables: &["an", "nées"],
        hints: &["fr/ah", "fr/n fr/eh"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "laisse",
        syllables: &["lais", "se"],
        hints: &["fr/l fr/ae", "fr/s fr/ee"],
        orphan_end_slots: &[0],
    },
    Layout {
        word: "minutes",
        syllables: &["mi", "nutes"],
        hints: &["fr/m fr/ih", "fr/n fr/uh fr/t"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "soufflant",
        syllables: &["souf", "flant"],
        hints: &["fr/s fr/ou", "fr/f fr/l fr/en"],
        orphan_end_slots: &[],
    },
    // The local French lexical corpus lacks `sifflant`. The source layout and
    // standard French reading are explicit here: the doubled f is one phone,
    // and the written final t is latent at a phrase-ending comma.
    Layout {
        word: "sifflant",
        syllables: &["sif", "flant"],
        hints: &["fr/s fr/ih", "fr/f fr/l fr/en"],
        orphan_end_slots: &[],
    },
    // These monosyllabic words may be written across two lyric attacks. Their
    // known phones form one word group, with the original second attack marked
    // as a split so OpenUtau allocates the single nucleus across both pitches.
    Layout {
        word: "siffle",
        syllables: &["sif", "fle"],
        hints: &["fr/s fr/ih", "fr/f fr/l"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "siffle(2)",
        syllables: &["sif", "fle(2)"],
        hints: &["fr/s fr/ih fr/f fr/l fr/ee", "fr/ee"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "souffle",
        syllables: &["souf", "fle"],
        hints: &["fr/s fr/ou", "fr/f fr/l"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "cloches",
        syllables: &["clo", "ches"],
        hints: &["fr/k fr/l fr/oo", "fr/sh"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "d'hiver",
        syllables: &["dhi", "ver"],
        hints: &["fr/d fr/ih", "fr/v fr/ae fr/r"],
        orphan_end_slots: &[],
    },
    // The source-proven split `d'hi` / `er` spells the one-syllable elision
    // `d'hier`. Keep its source attacks in one phonetic word group.
    Layout {
        word: "d'hier",
        syllables: &["d'hi", "er"],
        hints: &["fr/d fr/y", "fr/ae fr/r"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "courber",
        syllables: &["cour", "ber"],
        hints: &["fr/k fr/ou fr/r", "fr/b fr/eh"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "tête",
        syllables: &["tê", "te"],
        hints: &["fr/t fr/ae", "fr/t fr/ee"],
        orphan_end_slots: &[0],
    },
    Layout {
        word: "teste",
        syllables: &["tes", "te"],
        hints: &["fr/t fr/ae fr/s", "fr/t fr/ee"],
        orphan_end_slots: &[0],
    },
    Layout {
        word: "briser",
        syllables: &["bri", "ser"],
        hints: &["fr/b fr/r fr/ih", "fr/z fr/eh"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "chercher",
        syllables: &["cher", "cher"],
        hints: &["fr/sh fr/ae fr/r", "fr/sh fr/eh"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "genou",
        syllables: &["ge", "nou"],
        hints: &["fr/j fr/ee", "fr/n fr/ou"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "dessus",
        syllables: &["des", "sus"],
        hints: &["fr/d fr/ee", "fr/s fr/uh"],
        orphan_end_slots: &[],
    },
];

// Exact unmarked attacks stay local. Keep them out of LAYOUTS so they cannot
// become eligible for cross-member Lectura liaison lookup.
const LOCAL_ATTACK_LAYOUTS: &[Layout] = &[
    Layout {
        word: "chantons",
        syllables: &["chan", "tons"],
        hints: &["fr/sh fr/en", "fr/t fr/on"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "irons",
        syllables: &["i", "rons"],
        hints: &["fr/ih", "fr/r fr/on"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "études",
        syllables: &["étu", "des"],
        hints: &["fr/eh", "fr/t fr/uh fr/d"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "travail",
        syllables: &["tra", "vail"],
        hints: &["fr/t fr/r fr/ah", "fr/v fr/ah fr/y"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "dépenses",
        syllables: &["dépen", "ses"],
        hints: &["fr/d fr/ae", "fr/p fr/en fr/s"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "crédit",
        syllables: &["cré", "dit"],
        hints: &["fr/k fr/r fr/ae", "fr/d fr/ih"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "créance",
        syllables: &["cré", "ance"],
        hints: &["fr/k fr/r fr/ae", "fr/en fr/s"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "toujours",
        syllables: &["tou", "jours"],
        hints: &["fr/t fr/ou", "fr/j fr/ou fr/r"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "problèmes",
        syllables: &["prob", "lèmes"],
        hints: &["fr/p fr/r fr/oo", "fr/b fr/l fr/ae fr/m"],
        orphan_end_slots: &[],
    },
    Layout {
        word: "divorce",
        syllables: &["di", "vorce"],
        hints: &["fr/d fr/ih", "fr/v fr/oo fr/r fr/s"],
        orphan_end_slots: &[],
    },
];

fn source(lyric: &ProjectedLyric) -> Option<&Lyric> {
    match lyric {
        ProjectedLyric::Source(source)
        | ProjectedLyric::Pronounced { source, .. }
        | ProjectedLyric::PronouncedSplit { source } => Some(source),
        _ => None,
    }
}

fn text(lyric: &ProjectedLyric) -> Option<&str> {
    match &source(lyric)?.state {
        LyricState::Text(text) => Some(text),
        _ => None,
    }
}

fn manual(text: &str) -> bool {
    text.contains('[') || text.contains(']') || text.trim_start().starts_with(['+', '?'])
}

fn candidate(lyric: &ProjectedLyric) -> Option<String> {
    let key = shared::candidate(lyric)?;
    let source = source(lyric)?;
    // A prefix is notation only when the explicit verse proves its number.
    // Literal dictionary variants such as word(2) never enter this branch.
    if let Some((number, remainder)) = key.split_once('.') {
        if source.verse_from_score && number == source.verse.to_string() && !remainder.is_empty() {
            return Some(normalize(remainder));
        }
    }
    Some(key)
}

fn source_candidate(lyric: &ProjectedLyric) -> Option<String> {
    candidate(&ProjectedLyric::Source(Box::new(source(lyric)?.clone())))
}

fn same_lane(left: &ProjectedLyric, right: &ProjectedLyric) -> bool {
    match (source(left), source(right)) {
        (Some(left), Some(right)) => left.lane == right.lane && left.verse == right.verse,
        _ => false,
    }
}

fn ends_phrase(text: &str) -> bool {
    text.trim_end_matches(|c: char| c.is_whitespace() || "'’\"»”)]}".contains(c))
        .ends_with([',', '.', ';', ':', '!', '?', '…'])
}

fn phrase_break_before(text: &str) -> bool {
    text.trim_start_matches(|c: char| c.is_whitespace() || "'’\"«“(".contains(c))
        .starts_with([',', '.', ';', ':', '!', '?', '…'])
}

const MUTE_H_WORDS: &[&str] = &["hélicoptère", "hélicoptères", "homme", "hommes"];
const ON_VERB_FORMS: &[&str] = &[
    "a",
    "aime",
    "allait",
    "arrive",
    "attend",
    "avait",
    "aura",
    "écoute",
    "entend",
    "entendait",
    "entendra",
    "est",
    "était",
    "ouvre",
    "oublie",
    "observe",
    "obéit",
    "ira",
    "irait",
    "entre",
];
const VIEUX_NOUNS: &[&str] = &[
    "ami", "amis", "enfant", "enfants", "homme", "hommes", "yeux",
];

fn liaison_target_is_vowel_initial(word: &str) -> bool {
    let key = normalize(word);
    let Some(first) = key.chars().find(|character| character.is_alphabetic()) else {
        return false;
    };
    match first {
        'a' | 'à' | 'â' | 'e' | 'é' | 'è' | 'ê' | 'ë' | 'i' | 'î' | 'ï' | 'o' | 'ô' | 'u' | 'ù'
        | 'û' | 'ü' | 'y' | 'ÿ' => true,
        // Unknown h words are barriers. Only local entries with positive
        // liaison evidence may authorize an h-muet onset.
        'h' => MUTE_H_WORDS.contains(&key.as_str()),
        _ => false,
    }
}

pub(crate) fn on_precedes_verb(word: &str) -> bool {
    let key = normalize(word);
    contains_lexeme(&key) && ON_VERB_FORMS.contains(&key.as_str())
}

fn first_person_plural(word: &str) -> bool {
    matches!(
        word,
        "avons"
            | "étions"
            | "aurons"
            | "allons"
            | "irons"
            | "serons"
            | "ferons"
            | "verrons"
            | "attendons"
            | "entendons"
            | "ouvrons"
            | "oublions"
            | "courons"
            | "avions"
            | "vivons"
            | "voulons"
            | "pouvons"
            | "devons"
            | "partons"
            | "faisons"
            | "venons"
    ) || (word.ends_with("ons") && regular_inflection(word).is_some())
}

// Subject pronouns and their vowel-initial verbs are linked even in speech.
fn subject_liaison(left: &str, right: &str) -> bool {
    match left {
        "nous" => first_person_plural(right),
        "vous" => matches!(
            right,
            "avez"
                | "êtes"
                | "étiez"
                | "aurez"
                | "allez"
                | "irez"
                | "aimez"
                | "écoutez"
                | "attendez"
                | "entendez"
                | "arrivez"
                | "ouvrez"
                | "oubliez"
        ),
        "ils" | "elles" => matches!(
            right,
            "ont"
                | "avaient"
                | "étaient"
                | "auront"
                | "iront"
                | "aiment"
                | "écoutent"
                | "attendent"
                | "entendent"
                | "arrivent"
                | "ouvrent"
                | "oublient"
        ),
        _ => false,
    }
}

// In sung French, retain the optional second /z/ even when Lectura marks
// a spoken space. A subject distinguishes forms like "bouchons" from nouns.
fn sung_verb_liaison(notes: &[ProjectedNote], head: usize, left: &str, right: &str) -> bool {
    matches!(
        right,
        "encore" | "ensemble" | "aussi" | "enfin" | "ailleurs" | "en" | "au" | "aux" | "à"
    ) && (matches!(
        left,
        "irons" | "allons" | "serons" | "aurons" | "ferons" | "verrons"
    ) || (first_person_plural(left) && preceded_by_word(notes, head, "nous")))
}

/// Deterministic local liaison rules retained when Lectura is unavailable.
fn local_liaison(left: &str, right: &str) -> Option<Label> {
    if !liaison_target_is_vowel_initial(right) {
        return None;
    }
    let right = normalize(right);
    match (left, right.as_str()) {
        ("tout", "au" | "à" | "est") | ("est", "un") => Some(Label::Lt),
        ("petit", "enfant" | "ami") => Some(Label::Lt),
        ("petits", "enfants" | "amis") => Some(Label::Lz),
        (
            "mes" | "tes" | "ses" | "les" | "des" | "nos" | "vos" | "ces",
            "ami" | "amis" | "amie" | "amies" | "amours" | "anges" | "ans" | "arbres" | "étoiles"
            | "oiseaux" | "enfant" | "enfants" | "hélicoptère" | "hélicoptères" | "homme"
            | "hommes" | "yeux",
        ) => Some(Label::Lz),
        (
            "un" | "mon" | "ton" | "son",
            "ami" | "enfant" | "air" | "arbre" | "avion" | "homme" | "oiseau",
        ) => Some(Label::Ln),
        ("on", _) if on_precedes_verb(right.as_str()) => Some(Label::Ln),
        ("vieux", _) if VIEUX_NOUNS.contains(&right.as_str()) => Some(Label::Lz),
        _ => None,
    }
}

pub(crate) fn provider_label_is_allowed(left: &str, right: &str, label: Label) -> bool {
    matches!(label, Label::None | Label::Unspecified)
        || (liaison_target_is_vowel_initial(right) && spelling_liaison(left) == Some(label))
}

/// Next attack inside this source row, allowing only touching genuine holds.
pub(crate) fn next_attack(notes: &[ProjectedNote], head: usize) -> Option<usize> {
    let mut index = head + 1;
    while index < notes.len() && touches(&notes[index - 1], &notes[index]) {
        if source(&notes[index].lyric).is_some()
            && !same_lane(&notes[head].lyric, &notes[index].lyric)
        {
            return None;
        }
        match &notes[index].lyric {
            ProjectedLyric::Extension => {}
            ProjectedLyric::Source(lyric) if lyric.state == LyricState::Continuation => {}
            _ => return Some(index),
        }
        index += 1;
    }
    None
}

fn same_lane_or_hold(left: &ProjectedLyric, right: &ProjectedLyric) -> bool {
    matches!(right, ProjectedLyric::Extension) || same_lane(left, right)
}

fn ends_word(lyric: &ProjectedLyric) -> bool {
    source(lyric).is_some_and(|s| match s.syllabic {
        Some(Syllabic::Begin | Syllabic::Middle) => false,
        Some(Syllabic::End | Syllabic::Single) => true,
        None => !text(lyric).is_some_and(|s| s.trim_end().ends_with(SYLLABLE_HYPHENS)),
    })
}

fn previous_attack(notes: &[ProjectedNote], head: usize) -> Option<usize> {
    let mut index = head;
    while index > 0 {
        index -= 1;
        match &notes[index].lyric {
            ProjectedLyric::Extension => {}
            ProjectedLyric::Source(lyric) if lyric.state == LyricState::Continuation => {}
            _ => return Some(index),
        }
    }
    None
}

fn same_source_domain(left: &ProjectedNote, right: &ProjectedNote) -> bool {
    let domain = |note: &ProjectedNote| {
        note.source_evidence
            .as_ref()
            .and_then(|e| e.origin.as_ref())
            .map(|o| {
                (
                    o.track_id.clone(),
                    o.source.part_id.clone(),
                    o.source.staff_id.clone(),
                    o.source.voice.clone(),
                    o.source.occurrence,
                    o.source.continuity.as_ref().map(|c| c.playback_segment),
                )
            })
    };
    // Real provenance never borrows from another Part, voice or repeat pass.
    // Two absent origins are reserved for hand-built analysis fixtures.
    domain(left) == domain(right)
        && [left, right].iter().all(|n| {
            n.source_evidence
                .as_ref()
                .and_then(|e| e.origin.as_ref())
                .is_none_or(|o| !o.lyric_conflict)
        })
}

pub(crate) fn same_reading_domain(left: &ProjectedNote, right: &ProjectedNote) -> bool {
    same_lane(&left.lyric, &right.lyric) && same_source_domain(left, right)
}

/// A proven continuation may retain its original technical chord-member track.
/// Only complete musical ownership can qualify that planner-authenticated move.
fn same_moved_continuation_domain(left: &ProjectedNote, right: &ProjectedNote) -> bool {
    let origins = [left, right].map(|note| {
        note.source_evidence
            .as_ref()
            .and_then(|e| e.origin.as_ref())
    });
    let [Some(left), Some(right)] = origins else {
        return false;
    };
    right.continuation.is_some()
        && !left.lyric_conflict
        && !right.lyric_conflict
        && left.source.part_id.is_some()
        && left.source.staff_id.is_some()
        && left.source.voice.is_some()
        && left.source.part_id == right.source.part_id
        && left.source.staff_id == right.source.staff_id
        && left.source.voice == right.source.voice
        && left.source.occurrence == right.source.occurrence
        && left.source.continuity.as_ref().map(|c| c.playback_segment)
            == right.source.continuity.as_ref().map(|c| c.playback_segment)
}

/// Only an explicitly owned, touching hold chain can extend a word's boundary.
/// Bare extension markers never authorize a liaison through unproven notes.
pub(crate) fn liaison_contact(notes: &[ProjectedNote], tail: usize, next: usize) -> bool {
    if tail >= next
        || !same_reading_domain(&notes[tail], &notes[next])
        || source(&notes[next].lyric).is_some_and(|s| s.line_break.is_some())
    {
        return false;
    }
    if next == tail + 1 {
        return touches(&notes[tail], &notes[next]);
    }
    let Some(evidence) = &notes[tail].source_evidence else {
        return false;
    };
    let Some(owner) = source(&notes[tail].lyric).map(|s| s.id.as_str()) else {
        return false;
    };
    let mut predecessor = evidence.note_id.as_str();
    let mut destination = None;
    // Older source adapters retain explicit start/continue/stop lyric evidence
    // instead of ContinuationOwner links. Require the complete written pair;
    // an unmarked continuation is not enough to infer its word owner.
    let written_chain = evidence.origin.is_some()
        && source(&notes[tail].lyric).is_some_and(|s| s.extension == Some(LyricExtension::Start))
        && (tail + 1..next).all(|index| {
            same_lane(&notes[tail].lyric, &notes[index].lyric)
                && source(&notes[index].lyric).is_some_and(|s| {
                    s.state == LyricState::Continuation
                        && s.extension
                            == Some(if index + 1 == next {
                                LyricExtension::Stop
                            } else {
                                LyricExtension::Continue
                            })
                })
                || index + 1 < next && matches!(&notes[index].lyric, ProjectedLyric::Extension)
        });
    for index in tail + 1..next {
        let note = &notes[index];
        if !matches!(&note.lyric, ProjectedLyric::Extension)
            && !matches!(&note.lyric, ProjectedLyric::Source(s) if s.state == LyricState::Continuation)
        {
            return false;
        }
        if !touches(&notes[index - 1], note)
            || !(same_source_domain(&notes[tail], note)
                || same_moved_continuation_domain(&notes[tail], note))
            || source(&note.lyric).is_some_and(|s| s.line_break.is_some())
        {
            return false;
        }
        let Some(evidence) = &note.source_evidence else {
            return false;
        };
        let Some(origin) = evidence.origin.as_ref() else {
            return false;
        };
        if let Some(link) = &origin.continuation {
            if link.predecessor_id != predecessor
                || link.lyric_owner_id != owner
                || link.destination_track_id.is_empty()
                || destination.is_some_and(|track| track != link.destination_track_id)
            {
                return false;
            }
            destination = Some(link.destination_track_id.as_str());
        } else if !written_chain {
            return false;
        }
        predecessor = evidence.note_id.as_str();
    }
    touches(&notes[next - 1], &notes[next])
}

/// Adjacent complete words supply context, never the fragments being repaired.
/// A written English hint or independent English word blocks this local repair.
fn nasal_context(notes: &[ProjectedNote], head: usize, tail: usize) -> (bool, bool) {
    let mut french = false;
    let mut conflict = false;
    let words = shared::automatic_words(notes);
    let fragments = shared::fragments(notes);
    for index in head
        .checked_sub(1)
        .into_iter()
        .chain((tail + 1 < notes.len()).then_some(tail + 1))
    {
        let neighbor = &notes[index];
        let edge = if index < head { head } else { tail };
        if !same_reading_domain(&notes[edge], neighbor)
            || !touches(&notes[index.min(edge)], &notes[index.max(edge)])
            || source(&notes[index.max(edge)].lyric).is_some_and(|s| s.line_break.is_some())
        {
            continue;
        }
        let Some(raw) = text(&neighbor.lyric) else {
            continue;
        };
        if manual(raw)
            || neighbor
                .pronunciation_language
                .is_some_and(|l| l != PronunciationLanguage::French)
        {
            conflict = true;
            continue;
        }
        let key = if let Some(members) = words.iter().find(|members| {
            if index < head {
                members.last() == Some(&index)
            } else {
                members.first() == Some(&index)
            }
        }) {
            if !members
                .iter()
                .all(|&member| same_reading_domain(&notes[edge], &notes[member]))
            {
                continue;
            }
            automatic_word_key(notes, members)
        } else {
            if source(&neighbor.lyric)
                .is_none_or(|s| !matches!(s.syllabic, None | Some(Syllabic::Single)))
                || fragments[index]
            {
                continue;
            }
            let Some(key) = source_candidate(&neighbor.lyric) else {
                continue;
            };
            key
        };
        if text(&notes[index.min(edge)].lyric).is_some_and(ends_phrase) {
            continue;
        }
        let fr = contains_lexeme(&key);
        let en = super::english::contains_lexeme(&key);
        // The audited Christmas wording also writes NO/EL without the accent.
        // This is local context for blan with attestation/French ownership,
        // never a lexical alias or a language override for a standalone name.
        french |= fr && (!en || key == "noel") && lexical(&key).is_some();
        conflict |= en && !fr;
    }
    (french, conflict)
}

/// These fragment layouts are attested as a unit. Never concatenate
/// arbitrary neighbors just because the result is in the dictionary.
fn unlinked_word_groups(notes: &[ProjectedNote], automatic: bool) -> Vec<(Vec<usize>, String)> {
    let patterns: &[(&[&str], &str)] = &[
        (&["ro", "man", "ce"], "romance"),
        (&["chan", "tent"], "chantent"),
        (&["bou", "gies"], "bougies"),
        (&["no", "el"], "noel"),
        (&["can", "ne"], "canne"),
        (&["chan", "tai"], "chantai"),
    ];
    let candidates: Vec<_> = notes.iter().map(|note| candidate(&note.lyric)).collect();
    let mut groups = Vec::new();
    let mut next = 0;
    for head in 0..notes.len() {
        if head < next || candidates[head].is_none() {
            continue;
        }
        for &(parts, key) in patterns {
            let end = head + parts.len();
            if end > notes.len()
                || !candidates[head..end]
                    .iter()
                    .map(Option::as_deref)
                    .eq(parts.iter().copied().map(Some))
            {
                continue;
            }
            let group = &notes[head..end];
            let safe = group.iter().enumerate().all(|(i, note)| {
                let Some(lyric) = source(&note.lyric) else {
                    return false;
                };
                let Some(raw) = text(&note.lyric) else {
                    return false;
                };
                let marker_ok = lyric.syllabic.is_none()
                    || (key == "romance"
                        && matches!(
                            (i, &lyric.syllabic),
                            (1, Some(Syllabic::Begin)) | (2, Some(Syllabic::End))
                        ));
                marker_ok
                    && !manual(raw)
                    && lyric.raw.trim() == lyric.raw
                    && lyric.line_break.is_none()
                    && !phrase_break_before(raw)
                    && (i + 1 == parts.len() || !ends_phrase(raw))
                    && (i == 0
                        || (same_reading_domain(&group[i - 1], note)
                            && touches(&group[i - 1], note)))
                    && (!automatic
                        || note.pronunciation_language == Some(PronunciationLanguage::French))
            });
            if !safe {
                continue;
            }
            if !automatic {
                let (french, conflict) = nasal_context(notes, head, end - 1);
                if !french || conflict {
                    continue;
                }
            }
            groups.push(((head..end).collect(), key.to_owned()));
            next = end;
            break;
        }
    }
    groups
}

fn matches_french_attack_count(key: &str, vowels: usize, attacks: usize) -> bool {
    vowels == attacks
        || (attacks.checked_sub(vowels) == Some(1)
            && matches!(
                key,
                "neige"
                    | "sage"
                    | "canne"
                    | "chaque"
                    | "romance"
                    | "chantent"
                    | "l'an"
                    | "j'aime"
                    | "d'autres"
                    | "s'achève"
                    | "reves"
                    | "rêves"
            ))
}

/// Keep one refusal for an unlinked `No`/`el` pair when no French context can
/// choose the complete Christmas word. The warning remains attached to the
/// original head; individual fragments are left untouched.
fn unlinked_noel_candidates(notes: &[ProjectedNote]) -> Vec<(usize, usize)> {
    let fragments = shared::fragments(notes);
    (0..notes.len().saturating_sub(1))
        .filter_map(|head| {
            let tail = head + 1;
            let (left, right) = (source(&notes[head].lyric)?, source(&notes[tail].lyric)?);
            let left_text = text(&notes[head].lyric)?;
            let right_text = text(&notes[tail].lyric)?;
            (candidate(&notes[head].lyric).as_deref() == Some("no")
                && candidate(&notes[tail].lyric).as_deref() == Some("el")
                && left.syllabic.is_none()
                && right.syllabic.is_none()
                && !fragments[head]
                && !fragments[tail]
                && !manual(left_text)
                && !manual(right_text)
                && !left.raw.ends_with(char::is_whitespace)
                && !right.raw.starts_with(char::is_whitespace)
                && !ends_phrase(left_text)
                && right.line_break.is_none()
                && same_reading_domain(&notes[head], &notes[tail])
                && same_lane(&notes[head].lyric, &notes[tail].lyric)
                && touches(&notes[head], &notes[tail]))
            .then_some((head, tail))
        })
        .collect()
}

fn contextual_blan(notes: &[ProjectedNote], head: usize) -> bool {
    let note = &notes[head];
    if candidate(&note.lyric).as_deref() != Some("blan")
        || shared::fragments(notes)[head]
        || source(&note.lyric).is_none_or(|s| !matches!(s.syllabic, None | Some(Syllabic::Single)))
        || note
            .pronunciation_language
            .is_some_and(|l| l != PronunciationLanguage::French)
    {
        return false;
    }
    let (french, conflict) = nasal_context(notes, head, head);
    // Automatic has already resolved the French owner before splitting the
    // domain into language runs. Its local French context must still agree;
    // the attesting word may live outside this run and cannot be copied here.
    let already_french = note.pronunciation_language == Some(PronunciationLanguage::French);
    french
        && !conflict
        && (already_french
            || notes.iter().enumerate().any(|(index, other)| {
                same_reading_domain(note, other)
                    && other
                        .pronunciation_language
                        .is_none_or(|l| l == PronunciationLanguage::French)
                    && source_candidate(&other.lyric).as_deref() == Some("blanc")
                    && (source(&other.lyric)
                        .is_some_and(|s| matches!(s.syllabic, None | Some(Syllabic::Single)))
                        && !shared::fragments(notes)[index]
                        || layout_members(notes, index, &LAYOUTS[0]).is_some())
            }))
}

fn layout_members_raw(notes: &[ProjectedNote], head: usize, layout: &Layout) -> Option<Vec<usize>> {
    let head_source = source(&notes[head].lyric)?;
    if layout.word == "blanc" {
        let tail = head + 1;
        let next = notes.get(tail)?;
        if candidate(&notes[head].lyric).as_deref() != layout.syllables.first().copied()
            || head_source.syllabic != Some(Syllabic::Begin)
            || source(&next.lyric)?.syllabic != Some(Syllabic::End)
            || !touches(&notes[head], next)
            || !same_reading_domain(&notes[head], next)
            || [head, tail].iter().any(|&i| {
                notes[i]
                    .pronunciation_language
                    .is_some_and(|l| l != PronunciationLanguage::French)
            })
            || nasal_context(notes, head, tail).1
        {
            return None;
        }
    }
    // A predecessor's binding also protects an unmarked tail. An explicit
    // Begin/Single on the head instead establishes a new source word.
    if !matches!(
        head_source.syllabic,
        Some(Syllabic::Begin | Syllabic::Single)
    ) && previous_attack(notes, head).is_some_and(|previous| {
        same_lane(&notes[previous].lyric, &notes[head].lyric)
            && !ends_word(&notes[previous].lyric)
            && text(&notes[previous].lyric).is_some_and(|text| !ends_phrase(text))
    }) {
        return None;
    }
    // The bare fragments could also spell the past-tense word croisa. Only
    // the written, touching tu context qualifies this audited sung echo.
    if layout.syllables == ["crois", "a"]
        && !previous_attack(notes, head).is_some_and(|previous| {
            source(&notes[previous].lyric)
                .and_then(|source| candidate(&ProjectedLyric::Source(Box::new(source.clone()))))
                .as_deref()
                == Some("tu")
                && same_lane(&notes[previous].lyric, &notes[head].lyric)
                && next_attack(notes, previous) == Some(head)
                && text(&notes[previous].lyric).is_some_and(|text| !ends_phrase(text))
        })
    {
        return None;
    }
    let mut members = Vec::new();
    let mut index = head;
    let mut crossed_gap = false;
    for (slot, expected) in layout.syllables.iter().enumerate() {
        if slot > 0 {
            loop {
                let next = index + 1;
                let note = notes.get(next)?;
                let end =
                    u64::from(notes[index].onset_ticks) + u64::from(notes[index].duration_ticks);
                let onset = u64::from(note.onset_ticks);
                if end > onset || !same_lane_or_hold(&notes[head].lyric, &note.lyric) {
                    return None;
                }
                let held = matches!(&note.lyric, ProjectedLyric::Extension)
                    || matches!(&note.lyric, ProjectedLyric::Source(s) if s.state == LyricState::Continuation);
                // A true hold must touch its predecessor; only the next text
                // attack may follow a rest inside a completely bound word.
                if held && end != onset {
                    return None;
                }
                crossed_gap |= end < onset;
                index = next;
                if !held {
                    break;
                }
            }
            if !same_lane(&notes[head].lyric, &notes[index].lyric) {
                return None;
            }
        }
        if candidate(&notes[index].lyric).as_deref() != Some(expected) {
            return None;
        }
        // `single` explicitly asks for an independent word. Repeated `begin`
        // metadata also occurs inside the audited rê/ê/ves and mur/mu/u/ures
        // layouts. Exact curated layouts can supply pronunciation despite that
        // incomplete binding: each syllable still has its own original attack,
        // text and metadata, and no words are joined.
        let syllabic = source(&notes[index].lyric)?.syllabic.clone();
        if syllabic == Some(Syllabic::Single)
            || (slot + 1 == layout.syllables.len() && !ends_word(&notes[index].lyric))
            || (slot + 1 < layout.syllables.len()
                && ((syllabic == Some(Syllabic::End) && !layout.orphan_end_slots.contains(&slot))
                    || ends_phrase(text(&notes[index].lyric)?)))
        {
            return None;
        }
        members.push(index);
    }
    if layout.word == "d'hiver" {
        let tail = *members.last()?;
        if !liaison_contact(notes, head, tail)
            || text(&notes[tail].lyric).is_some_and(phrase_break_before)
            || members.iter().any(|&i| {
                notes[i]
                    .pronunciation_language
                    .is_some_and(|language| language != PronunciationLanguage::French)
            })
        {
            return None;
        }
    }
    // A rest needs a complete written word, not only an exact surface echo.
    // Emit independent hints below; native + must never bridge the silence.
    if crossed_gap
        && (layout.whole_word()
            || layout.word.is_empty()
            || layout.word.contains(' ')
            || members.iter().enumerate().any(|(slot, &member)| {
                source(&notes[member].lyric).map(|s| &s.syllabic)
                    != Some(&Some(if slot == 0 {
                        Syllabic::Begin
                    } else if slot + 1 == members.len() {
                        Syllabic::End
                    } else {
                        Syllabic::Middle
                    }))
            }))
    {
        return None;
    }
    Some(members)
}

fn layout_members(notes: &[ProjectedNote], head: usize, layout: &Layout) -> Option<Vec<usize>> {
    let members = layout_members_raw(notes, head, layout)?;
    let tail = *members.last()?;
    // A short echo cannot consume the first syllable of a longer, complete
    // audited word. This also protects scores with omitted syllabic metadata.
    for &interior in members.iter().skip(1) {
        if LAYOUTS.iter().any(|other| {
            !other.word.is_empty()
                && layout_members_raw(notes, interior, other).is_some_and(|other_members| {
                    other_members.last().is_some_and(|&last| last > tail)
                })
        }) {
            return None;
        }
    }
    Some(members)
}

fn local_attack_layout_members(
    notes: &[ProjectedNote],
    head: usize,
    layout: &Layout,
    automatic: Option<bool>,
) -> Option<Vec<usize>> {
    // Both "I" and "irons" are English words, and "tons" can stand alone.
    // Require a touching independent subject before regrouping these attacks.
    let requires_subject = matches!(layout.word, "irons" | "chantons");
    if requires_subject && !preceded_by_word(notes, head, "nous") {
        return None;
    }
    if !contains_lexeme(layout.word) && !requires_subject {
        return None;
    }
    let members = layout_members_raw(notes, head, layout)?;
    if members.len() != layout.syllables.len()
        || members
            .iter()
            .enumerate()
            .any(|(slot, &member)| head.checked_add(slot) != Some(member))
    {
        return None;
    }
    let fragments: Vec<_> = members
        .iter()
        .map(|&member| candidate(&notes[member].lyric))
        .collect::<Option<_>>()?;
    if fragments.concat() != layout.word
        || (!requires_subject && fragments.iter().all(|fragment| contains_lexeme(fragment)))
    {
        return None;
    }
    for (slot, &member) in members.iter().enumerate() {
        let lyric = source(&notes[member].lyric)?;
        let raw = text(&notes[member].lyric)?;
        // Closing punctuation belongs to the last attack. It still blocks
        // liaison with the following word through the original lyric.
        let letters = |s: &str| {
            let spelling = if slot + 1 == members.len() {
                s.trim_end_matches([',', '.', ';', ':', '!', '?', '…'])
            } else {
                s
            };
            spelling.nfc().all(char::is_alphabetic)
        };
        if lyric.syllabic.is_some()
            || lyric.line_break.is_some()
            || !letters(raw)
            || !letters(&lyric.raw)
            || manual(raw)
            || phrase_break_before(raw)
            || (slot + 1 < members.len() && ends_phrase(raw))
            || !same_lane(&notes[head].lyric, &notes[member].lyric)
            || !same_reading_domain(&notes[head], &notes[member])
            || (slot > 0 && !touches(&notes[member - 1], &notes[member]))
            || notes[member]
                .pronunciation_language
                .is_some_and(|language| language != PronunciationLanguage::French)
        {
            return None;
        }
    }
    match automatic {
        Some(true)
            if members.iter().any(|&member| {
                notes[member].pronunciation_language != Some(PronunciationLanguage::French)
            }) =>
        {
            return None;
        }
        Some(false) if !requires_subject => {
            let (french, conflict) = nasal_context(notes, head, *members.last()?);
            let plural_determiner =
                layout.word.ends_with('s') && preceded_by_word(notes, head, "les");
            if conflict || !(french || plural_determiner) {
                return None;
            }
        }
        _ => {}
    }
    Some(members)
}

fn preceded_by_word(notes: &[ProjectedNote], head: usize, word: &str) -> bool {
    let Some(previous) = head.checked_sub(1) else {
        return false;
    };
    let left = &notes[previous];
    liaison_contact(notes, previous, head)
        && shared::standalone_word(&left.lyric)
        && left
            .pronunciation_language
            .is_none_or(|lang| lang == PronunciationLanguage::French)
        && text(&left.lyric).is_some_and(|s| !ends_phrase(s) && !manual(s) && normalize(s) == word)
        && text(&notes[head].lyric).is_some_and(|s| !phrase_break_before(s))
}

/// Read-only canonical identities for exact audited layouts. The router can
/// classify an entire source-owned word rather than independent fragments.
pub(crate) fn audited_layout_words(notes: &[ProjectedNote]) -> Vec<(Vec<usize>, &'static str)> {
    let mut claimed = vec![false; notes.len()];
    let mut result = Vec::new();
    for head in 0..notes.len() {
        // This is a pronunciation identity only: the displayed token remains
        // blan and the original lyric object is never rewritten to blanc.
        if contextual_blan(notes, head) {
            claimed[head] = true;
            result.push((vec![head], "blanc"));
            continue;
        }
        for layout in LAYOUTS {
            if layout.word.is_empty() || layout.word.contains(' ') || !contains_lexeme(layout.word)
            {
                continue;
            }
            let Some(members) = layout_members(notes, head, layout) else {
                continue;
            };
            if members.iter().any(|&member| claimed[member]) {
                continue;
            }
            for &member in &members {
                claimed[member] = true;
            }
            result.push((members, layout.word));
            break;
        }
    }
    for head in 0..notes.len() {
        for layout in LOCAL_ATTACK_LAYOUTS {
            let Some(members) = local_attack_layout_members(notes, head, layout, None) else {
                continue;
            };
            if members.iter().any(|&member| claimed[member]) {
                continue;
            }
            for &member in &members {
                claimed[member] = true;
            }
            result.push((members, layout.word));
            break;
        }
    }
    result
}

/// Exact independent readings for a caller that has proved source provenance.
/// Returned groups let it require that a layout actually spans polyphonic members.
pub(crate) fn contextual_readings(notes: &[ProjectedNote]) -> Vec<Vec<(usize, String)>> {
    // Evaluate the proven source chronology before extracting hints, retaining
    // complete word identity for liaison on split polyphonic words.
    let mut pronounced = notes.to_vec();
    apply(&mut pronounced, &vec![String::new(); notes.len()]);
    let mut claimed = vec![false; notes.len()];
    let mut result = Vec::new();
    for group in super::written::matches(notes) {
        if group.members.len() > 1 && group.hints.len() == group.members.len() {
            result.push(
                group
                    .members
                    .into_iter()
                    .zip(group.hints.iter().map(|hint| (*hint).to_owned()))
                    .collect(),
            );
        }
    }
    for head in 0..notes.len() {
        for layout in LAYOUTS.iter().filter(|layout| !layout.whole_word()) {
            let Some(members) = layout_members(notes, head, layout) else {
                continue;
            };
            if members.iter().any(|&member| claimed[member]) {
                continue;
            }
            for &member in &members {
                claimed[member] = true;
            }
            result.push(
                members
                    .into_iter()
                    .map(|index| {
                        let ProjectedLyric::Pronounced { phonemes, .. } = &pronounced[index].lyric
                        else {
                            unreachable!("matched independent layout")
                        };
                        (index, phonemes.clone())
                    })
                    .collect(),
            );
            break;
        }
    }
    result
}

/// Prepare the complete proven chronology before projecting chord members back.
pub(crate) fn contextual_projection(
    notes: &[ProjectedNote],
    predictor: &dyn LiaisonPredictor,
    authorized: &[Vec<(usize, String)>],
    boundaries: &std::collections::BTreeSet<usize>,
    automatic: bool,
) -> (Vec<(usize, String)>, Vec<Diagnostic>) {
    let mut pronounced = notes.to_vec();
    // Cross-member lookup may annotate complete standalone heads and only the
    // multi-attack groups already authorized by the source chronology filter.
    // Mask other fragments for lookup, not for their existing local rendering.
    let allowed: std::collections::BTreeSet<_> =
        authorized.iter().flatten().map(|(i, _)| *i).collect();
    let forbidden: std::collections::BTreeSet<_> = contextual_readings(notes)
        .into_iter()
        .filter(|reading| {
            !authorized.iter().any(|group| {
                group
                    .iter()
                    .map(|(i, _)| i)
                    .eq(reading.iter().map(|(i, _)| i))
            })
        })
        .flatten()
        .map(|(i, _)| i)
        .collect();
    let fragments = shared::fragments(notes);
    for (index, note) in pronounced.iter_mut().enumerate() {
        let standalone = source(&note.lyric)
            .is_some_and(|s| matches!(s.syllabic, None | Some(Syllabic::Single)))
            && !fragments[index];
        if forbidden.contains(&index) || (!standalone && !allowed.contains(&index)) {
            note.lyric = ProjectedLyric::Absent;
        }
    }
    let diagnostics = apply_inner(
        &mut pronounced,
        &vec![String::new(); notes.len()],
        automatic,
        Some(predictor),
        Some(boundaries),
    );
    let hints = pronounced
        .iter()
        .enumerate()
        .filter_map(|(index, note)| {
            if !boundaries.contains(&index) && !allowed.contains(&index) {
                return None;
            }
            if let ProjectedLyric::Pronounced { phonemes, .. } = &note.lyric {
                Some((index, phonemes.clone()))
            } else {
                None
            }
        })
        .collect();
    (
        hints,
        diagnostics
            .into_iter()
            .filter(|d| d.code == LOOKUP_FAILED || d.code == crate::engine::lectura::PHRASE_LIMIT)
            .collect(),
    )
}

pub(crate) fn apply_contextual_reading(
    note: &mut ProjectedNote,
    hint: &str,
    id: &str,
) -> Diagnostic {
    if super::written::is_fragment(note) {
        let display = super::written::display(note).unwrap_or_default();
        shared::pronounce(note, &display, hint);
    } else {
        pronounce(note, hint);
    }
    diagnose(APPLIED, format!(
        "French Millefeuille: matching written lyric provenance across polyphonic members supplies [{hint}]; original lyric ownership and note geometry are preserved."
    ), id)
}

fn diagnose(code: &str, message: String, id: &str) -> Diagnostic {
    Diagnostic {
        code: code.into(),
        severity: if code == UNSUPPORTED {
            DiagnosticSeverity::Warning
        } else {
            DiagnosticSeverity::Info
        },
        message,
        source_id: Some(id.into()),
    }
}

fn pronounce(note: &mut ProjectedNote, hint: &str) {
    let ProjectedLyric::Source(source) = &note.lyric else {
        return;
    };
    let Some(text) = text(&note.lyric) else {
        return;
    };
    note.lyric = ProjectedLyric::Pronounced {
        source: source.clone(),
        text: candidate(&note.lyric).unwrap_or_else(|| normalize(text)),
        phonemes: hint.into(),
    };
}

// A separately written final syllable (chan/tes, en/co/re) can carry a
// schwa only if the dictionary attests exactly that extension of the base.
fn bound_reading(notes: &[ProjectedNote], members: &[usize], key: &str) -> Option<String> {
    let hint = audited_lexical(key)?;
    let vowels = shared::vowel_count(&hint);
    // Accept only dictionary-attested nasal variants that correspond to a
    // written in/im attack, optionally followed by an explicitly sung e/es.
    let nasal_written = candidate(&notes[members[0]].lyric)
        .is_some_and(|part| part.ends_with("in") || part.ends_with("im"));
    let nasal_prefix = hint.split_once("fr/ih fr/n").map(|(prefix, _)| prefix);
    if nasal_written
        && hint.matches("fr/ih fr/n").count() == 1
        && nasal_prefix.is_some_and(|prefix| shared::vowel_count(prefix) == 0)
    {
        let nasal = hint.replace("fr/ih fr/n", "fr/in");
        let ending = source(&notes[*members.last()?].lyric).map(|s| normalize(&s.raw))?;
        for variant in 2..=8 {
            let Some(reading) = lexical(&format!("{key}({variant})")) else {
                continue;
            };
            let sung = reading == format!("{nasal} fr/ee")
                && (ending.ends_with('e') || ending.ends_with("es"));
            if (reading == nasal || sung) && shared::vowel_count(&reading) == members.len() {
                return Some(reading);
            }
        }
    }
    if matches_french_attack_count(key, vowels, members.len()) {
        return Some(hint);
    }
    let tail = source(&notes[*members.last()?].lyric)?;
    if tail.syllabic != Some(Syllabic::End) || members.len() != vowels + 1 {
        return None;
    }
    let ending = normalize(&tail.raw);
    // A separate written consonant + e can carry a documented schwa.
    // Require the exact final consonant and the attested extended reading.
    let consonant = match ending.as_str() {
        "me" => Some("fr/m"),
        "ne" => Some("fr/n"),
        "le" => Some("fr/l"),
        "se" => Some("fr/s"),
        "te" => Some("fr/t"),
        "re" => Some("fr/r"),
        _ => None,
    };
    let base = if (key == "encore" && matches!(ending.as_str(), "re" | "e"))
        || (key.ends_with(&ending)
            && consonant.is_some_and(|c| hint.split_whitespace().last() == Some(c)))
    {
        key
    } else if ending.ends_with("es") && ending.chars().count() > 2 {
        key.strip_suffix('s')?
    } else {
        return None;
    };
    let sung = format!("{hint} fr/ee");
    [key, base]
        .iter()
        .any(|form| lexical(&format!("{form}(2)")).as_ref() == Some(&sung))
        .then_some(sung)
}

fn apply_inner(
    notes: &mut [ProjectedNote],
    note_ids: &[String],
    automatic_recovery: bool,
    predictor: Option<&dyn LiaisonPredictor>,
    cross_lane_boundaries: Option<&std::collections::BTreeSet<usize>>,
) -> Vec<Diagnostic> {
    assert_eq!(notes.len(), note_ids.len());
    preserve_bracketed_melismas(notes);
    let source_notes = predictor.map(|_| notes.to_vec());
    let mut diagnostics = Vec::new();
    let mut changed = vec![false; notes.len()];
    let mut unresolved_word_heads = vec![None; notes.len()];
    let mut unresolved_words = HashMap::<usize, (String, Vec<usize>)>::new();
    let mut written_members = vec![false; notes.len()];
    for group in super::written::matches(notes) {
        if automatic_recovery
            && !group
                .members
                .iter()
                .all(|&i| super::written::french_owner(&notes[i]))
        {
            continue;
        }
        let head = group.members[0];
        let available = group
            .members
            .iter()
            .all(|&i| matches!(notes[i].lyric, ProjectedLyric::Source(_)));
        if !available {
            continue;
        }
        for &i in &group.members {
            written_members[i] = true;
        }
        if group.hints.len() != group.members.len() {
            diagnostics.push(diagnose(UNSUPPORTED, "Written French contraction has no qualified allocation for this layout; source text was retained.".into(), &note_ids[head]));
            continue;
        }
        for (&i, hint) in group.members.iter().zip(&group.hints) {
            let display = super::written::display(&notes[i]).unwrap_or_default();
            shared::pronounce(&mut notes[i], &display, hint);
            changed[i] = true;
        }
        diagnostics.push(diagnose(
            APPLIED,
            "Verified written French contraction applied without changing source attacks.".into(),
            &note_ids[head],
        ));
    }
    let fragments = shared::fragments(notes);
    let contextual_blans: Vec<_> = (0..notes.len())
        .filter(|&head| contextual_blan(notes, head))
        .collect();
    // Word boundaries are independent of the surface syllable under a note.
    // In particular, the `tes` tail of tempêtes is never a determiner.
    let mut words: Vec<(usize, usize, String)> = Vec::new();
    for head in 0..notes.len() {
        if candidate(&notes[head].lyric).as_deref() != Some("laisse")
            || !text(&notes[head].lyric).is_some_and(ends_phrase)
        {
            continue;
        }
        let Some(tail) = next_attack(notes, head) else {
            continue;
        };
        if candidate(&notes[tail].lyric).as_deref() == Some("se")
            && same_lane(&notes[head].lyric, &notes[tail].lyric)
            && ends_word(&notes[tail].lyric)
        {
            // This is an independent written schwa attack after punctuation.
            // Keep the preceding word's full consonant; never redistribute it.
            pronounce(&mut notes[tail], "fr/s fr/ee");
            changed[tail] = true;
        }
    }
    for head in 0..notes.len() {
        if written_members[head] {
            continue;
        }
        for layout in LAYOUTS {
            let Some(members) = layout_members(notes, head, layout) else {
                continue;
            };
            if members.iter().any(|&i| written_members[i]) {
                continue;
            }
            if layout.word.is_empty() {
                words.extend(
                    members
                        .iter()
                        .zip(layout.syllables)
                        .map(|(&member, word)| (member, member, (*word).into())),
                );
            } else {
                words.push((head, *members.last().unwrap(), layout.word.into()));
            }
            if layout.whole_word() {
                let hint = audited_lexical(layout.word).unwrap_or_else(|| layout.hints.join(" "));
                shared::pronounce_word(notes, &members, layout.word, &hint);
                if layout.word == "siffle(2)" {
                    if let ProjectedLyric::Pronounced { text, .. } = &mut notes[head].lyric {
                        *text = "siffle".into();
                    }
                }
                for member in members {
                    changed[member] = true;
                }
            } else {
                for (member, hint) in members.into_iter().zip(layout.hints) {
                    pronounce(&mut notes[member], hint);
                    changed[member] = true;
                }
            }
            break;
        }
    }
    for head in 0..notes.len() {
        for layout in LOCAL_ATTACK_LAYOUTS {
            let Some(members) =
                local_attack_layout_members(notes, head, layout, Some(automatic_recovery))
            else {
                continue;
            };
            if members.iter().any(|&member| changed[member]) {
                continue;
            }
            words.push((head, *members.last().unwrap(), layout.word.into()));
            for (&member, hint) in members.iter().zip(layout.hints) {
                pronounce(&mut notes[member], hint);
                changed[member] = true;
            }
            break;
        }
    }
    let noel_candidates = unlinked_noel_candidates(notes);
    let unlinked = unlinked_word_groups(notes, automatic_recovery);
    let unresolved_noel: Vec<_> = noel_candidates
        .into_iter()
        .filter(|(head, tail)| {
            !unlinked.iter().any(|(members, key)| {
                normalize(key) == "noel" && members.as_slice() == [*head, *tail]
            })
        })
        .collect();
    for (members, key) in unlinked {
        if members.iter().any(|&i| written_members[i]) {
            continue;
        }
        let Some(hint) = audited_lexical(&key) else {
            continue;
        };
        shared::pronounce_word(notes, &members, &key, &hint);
        words.push((members[0], *members.last().unwrap(), key));
        for member in members {
            changed[member] = true;
        }
    }
    // Curated sung layouts take priority. Other complete source words use the
    // native phonemizer's syllable allocation only when every attack has a vowel.
    let complete_words = shared::automatic_words(notes);
    for members in complete_words {
        if members.iter().any(|&i| written_members[i]) {
            continue;
        }
        if !members
            .iter()
            .all(|&member| same_lane(&notes[members[0]].lyric, &notes[member].lyric))
        {
            continue;
        }
        let key = if automatic_recovery {
            automatic_word_key(notes, &members)
        } else {
            let Some(parts) = members
                .iter()
                .map(|&i| candidate(&notes[i].lyric))
                .collect::<Option<Vec<_>>>()
            else {
                continue;
            };
            if parts.as_slice() == ["suis", "moi"] {
                "suis-moi".into()
            } else {
                parts.concat()
            }
        };
        let hint = bound_reading(notes, &members, &key);
        // Unresolved bound words may supply context. Register each word only once.
        if predictor.is_some() || hint.is_some() {
            words.push((members[0], *members.last().unwrap(), key.clone()));
        }
        if let Some(hint) = hint {
            shared::pronounce_word(notes, &members, &key, &hint);
            for member in members {
                changed[member] = true;
            }
        } else {
            let head = members[0];
            for &member in &members {
                unresolved_word_heads[member] = Some(head);
            }
            unresolved_words.insert(head, (key, members));
        }
    }
    for index in 0..notes.len() {
        if written_members[index] {
            continue;
        }
        if let Some((head, tail)) = unresolved_noel
            .iter()
            .copied()
            .find(|(head, tail)| *head == index || *tail == index)
        {
            if index == head {
                diagnostics.push(diagnose(
                    UNSUPPORTED,
                    format!(
                        "French Millefeuille cannot decide whether source fragments {:?} and {:?} form one word or two; both rows and attacks remain separate for passage verification.",
                        text(&notes[head].lyric).unwrap_or_default(),
                        text(&notes[tail].lyric).unwrap_or_default(),
                    ),
                    &note_ids[head],
                ));
            }
            continue;
        }
        if let Some(head) = unresolved_word_heads[index] {
            if head == index {
                let (key, members) = &unresolved_words[&head];
                let raw_fragments: Vec<_> = members
                    .iter()
                    .map(|&member| text(&notes[member].lyric).unwrap_or_default())
                    .collect();
                let ids: Vec<_> = members
                    .iter()
                    .map(|&member| note_ids[member].as_str())
                    .collect();
                diagnostics.push(diagnose(
                    UNSUPPORTED,
                    format!(
                        "French Millefeuille could not resolve complete source word {key:?} from fragments {raw_fragments:?} on notes {ids:?}; original lyric fragments and attacks were retained."
                    ),
                    &note_ids[index],
                ));
            }
            continue;
        }
        if let Some(key) = candidate(&notes[index].lyric) {
            if contextual_blans.contains(&index) {
                let display = text(&notes[index].lyric).unwrap().to_owned();
                pronounce(&mut notes[index], "fr/b fr/l fr/en");
                if let ProjectedLyric::Pronounced { text, .. } = &mut notes[index].lyric {
                    *text = display;
                }
                changed[index] = true;
                words.push((index, index, "blanc".into()));
                continue;
            }
            // A variant is looked up literally, never selected from a guessed
            // grammatical or sung-schwa rule.
            if (!fragments[index] || key == "rê") && standalone_allowed(&notes[index].lyric, &key)
            {
                let hint = match key.as_str() {
                    "tous"
                        if next_attack(notes, index).is_some_and(|next| {
                            liaison_contact(notes, index, next)
                                && shared::adjacent_complete_words(
                                    &notes[index].lyric,
                                    &notes[next].lyric,
                                )
                                && matches!(
                                    candidate(&notes[next].lyric).as_deref(),
                                    Some(
                                        "les"
                                            | "ces"
                                            | "mes"
                                            | "tes"
                                            | "ses"
                                            | "nos"
                                            | "vos"
                                            | "leurs"
                                    )
                                )
                        }) =>
                    {
                        lexical("tout")
                    }
                    "as" if preceded_by_word(notes, index, "tu") => Some("fr/ah".into()),
                    "sens"
                        if preceded_by_word(notes, index, "tu")
                            || preceded_by_word(notes, index, "je") =>
                    {
                        Some("fr/s fr/en".into())
                    }
                    _ => audited_lexical(&key),
                };
                if let Some(hint) = hint {
                    pronounce(&mut notes[index], &hint);
                    changed[index] = true;
                    if key != "rê" {
                        words.push((index, index, key));
                    }
                    continue;
                }
            }
            if predictor.is_some()
                && !fragments[index]
                && source(&notes[index].lyric)
                    .is_some_and(|s| matches!(s.syllabic, None | Some(Syllabic::Single)))
            {
                words.push((index, index, key));
            }
            diagnostics.push(diagnose(UNSUPPORTED, format!(
                "French Millefeuille has no unambiguous reading compatible with the source syllable layout for lyric {:?} in this layout; text and attacks were retained.", text(&notes[index].lyric).unwrap_or_default()
            ), &note_ids[index]));
        }
    }
    // Liaison belongs to the next attack, never a trailing phone attached to the
    // preceding vowel. Only source-proven same-word holds can bridge attacks.
    words.sort_by_key(|word| word.0);
    // The sung plural rules below take precedence over a spoken space.
    let predicted = predict_phrases(
        source_notes.as_deref().unwrap_or(notes),
        &words,
        predictor,
        note_ids,
        &mut diagnostics,
        automatic_recovery,
        cross_lane_boundaries,
    );
    if let (Some(predictor), Some(original)) = (
        predictor.filter(|_| cross_lane_boundaries.is_none()),
        source_notes.as_deref(),
    ) {
        let route =
            (!automatic_recovery).then(|| crate::engine::language::route(original, note_ids));
        let eligible: Vec<_> = original
            .iter()
            .enumerate()
            .map(|(i, note)| {
                route
                    .as_ref()
                    .map_or(note.pronunciation_language, |r| r.languages[i])
                    == Some(PronunciationLanguage::French)
                    && !text(&note.lyric).is_some_and(manual)
                    && !note
                        .source_evidence
                        .as_ref()
                        .and_then(|e| e.origin.as_ref())
                        .is_some_and(|o| o.lyric_conflict)
            })
            .collect();
        let previous: Vec<_> = notes.iter().map(|note| note.lyric.clone()).collect();
        let provider_diagnostics = shared::apply_provider_readings(
            notes,
            original,
            note_ids,
            &eligible,
            "fr",
            predictor,
            &mut diagnostics,
        );
        for (index, note) in notes.iter().enumerate() {
            if note.lyric != previous[index]
                && matches!(
                    note.lyric,
                    ProjectedLyric::Pronounced { .. } | ProjectedLyric::PronouncedSplit { .. }
                )
            {
                changed[index] = true;
            }
        }
        diagnostics.extend(provider_diagnostics);
    }
    for (pair_index, pair) in words.windows(2).enumerate() {
        let (head, tail, left) = &pair[0];
        let (index, _, right) = &pair[1];
        let (tail, index) = (*tail, *index);
        if !liaison_contact(notes, tail, index)
            || text(&notes[index].lyric).is_some_and(phrase_break_before)
        {
            continue;
        }
        // A provider label can select among local French liaison phones, but
        // it cannot turn a consonant or aspirated-h onset into a liaison site.
        if !liaison_target_is_vowel_initial(right) {
            continue;
        }
        let Some(left_text) = text(&notes[tail].lyric) else {
            continue;
        };
        if manual(left_text) || ends_phrase(left_text) {
            continue;
        }
        let label = if subject_liaison(left, right) || sung_verb_liaison(notes, *head, left, right)
        {
            Some(Label::Lz)
        } else {
            predicted
                .get(&pair_index)
                .copied()
                .or_else(|| local_liaison(left, right))
        };
        let Some(consonant) = label.and_then(Label::phone) else {
            continue;
        };
        let left_reading = match &notes[tail].lyric {
            ProjectedLyric::PronouncedSplit { .. } => &notes[*head].lyric,
            lyric => lyric,
        };
        if matches!(left_reading, ProjectedLyric::Pronounced { phonemes, .. }
            if phonemes.split_whitespace().last() == Some(consonant))
        {
            continue;
        }
        let ProjectedLyric::Pronounced { phonemes, .. } = &mut notes[index].lyric else {
            continue;
        };
        if phonemes.split_whitespace().next() == Some(consonant) {
            continue;
        }
        *phonemes = format!("{consonant} {phonemes}");
        diagnostics.push(diagnose(LIAISON, format!(
            "French Millefeuille: {left} / {right} adds {consonant} on the next touching attack in the same source lane, allowing only source-owned word continuations."
        ), &note_ids[index]));
    }
    for index in 0..notes.len() {
        if changed[index] {
            let ProjectedLyric::Pronounced {
                source,
                text,
                phonemes,
            } = &notes[index].lyric
            else {
                if let ProjectedLyric::PronouncedSplit { source } = &notes[index].lyric {
                    diagnostics.push(diagnose(APPLIED, format!(
                        "French Millefeuille: {:?} remains a separate source-owned syllable of the preceding dictionary word; rendered as +.", source.raw
                    ), &note_ids[index]));
                }
                continue;
            };
            diagnostics.push(diagnose(APPLIED, format!(
                "French Millefeuille: {:?} is rendered as {text}[{phonemes}]; original lyric evidence is preserved.", source.raw
            ), &note_ids[index]));
        }
    }
    diagnostics
}

/// Apply once to one source voice / repeat occurrence before default joining.
/// Original source objects remain immutable. Running again adds nothing.
pub fn apply(notes: &mut [ProjectedNote], note_ids: &[String]) -> Vec<Diagnostic> {
    apply_inner(notes, note_ids, false, None, None)
}

/// Only callers preparing French USTX spans may supply a predictor.
pub fn apply_with_predictor(
    notes: &mut [ProjectedNote],
    note_ids: &[String],
    automatic_recovery: bool,
    predictor: Option<&dyn LiaisonPredictor>,
) -> Vec<Diagnostic> {
    apply_inner(notes, note_ids, automatic_recovery, predictor, None)
}

fn predict_phrases(
    notes: &[ProjectedNote],
    words: &[(usize, usize, String)],
    predictor: Option<&dyn LiaisonPredictor>,
    note_ids: &[String],
    diagnostics: &mut Vec<Diagnostic>,
    automatic: bool,
    cross_lane_boundaries: Option<&std::collections::BTreeSet<usize>>,
) -> HashMap<usize, Label> {
    let mut result = HashMap::new();
    let Some(predictor) = predictor else {
        return result;
    };
    // Dictionary/layout identities may repair pronunciation (blan -> blanc),
    // but remote tokens must retain the actual source-owned spelling.
    let fragments = shared::fragments(notes);
    let protected = super::written::protected(notes);
    let tokens: Vec<Option<String>> = words
        .iter()
        .map(|(head, tail, word)| {
            if (*head..=*tail).any(|i| protected[i]) {
                return None;
            }
            let attacks: Vec<_> = (*head..=*tail)
                .filter(|&i| source_candidate(&notes[i].lyric).is_some())
                .collect();
            if attacks.first() != Some(head)
                || attacks.last() != Some(tail)
                || attacks
                    .windows(2)
                    .any(|p| !liaison_contact(notes, p[0], p[1]))
            {
                return None;
            }
            let token = if head == tail {
                if fragments[*head]
                    || source(&notes[*head].lyric)
                        .is_none_or(|s| !matches!(s.syllabic, None | Some(Syllabic::Single)))
                {
                    return None;
                }
                source_candidate(&notes[*head].lyric)?
            } else {
                let layout = LAYOUTS.iter().any(|layout| {
                    layout.word == word
                        && layout_members(notes, *head, layout).as_ref() == Some(&attacks)
                });
                let complete = shared::words(notes)
                    .iter()
                    .any(|members| members == &attacks);
                if !layout && !complete {
                    return None;
                }
                let head_text = source_candidate(&notes[*head].lyric)?;
                // A source-spelled complete head can include sung echoes such
                // as blanc/an. Otherwise only the literal complete spelling is
                // transferable; lookup repairs (suis/moi -> suis-moi) stay local.
                if layout && head_text == *word {
                    head_text
                } else {
                    attacks
                        .iter()
                        .filter_map(|&i| source_candidate(&notes[i].lyric))
                        .collect()
                }
            };
            if token.is_empty()
                || !crate::engine::language::safe_for_lectura(&token)
                || !token
                    .chars()
                    .all(|c| c.is_alphabetic() || c == '\'' || SYLLABLE_HYPHENS.contains(&c))
            {
                return None;
            }
            // A reconstructed fragment concatenation must itself be an attested
            // complete spelling, even when Automatic owns its source attacks.
            if head != tail && !contains_automatic_lexeme(&token) {
                return None;
            }
            let owned = attacks
                .iter()
                .all(|&i| notes[i].pronunciation_language == Some(PronunciationLanguage::French));
            if automatic {
                return owned.then_some(token);
            }
            let evidenced = contains_automatic_lexeme(&token)
                || (head == tail && contextual_blan(notes, *head));
            evidenced.then_some(token)
        })
        .collect();
    let safe_word = |index: usize| {
        let (head, tail, _) = &words[index];
        tokens[index].is_some()
            && (*head..=*tail).all(|i| {
                same_source_domain(&notes[*head], &notes[i])
                    && !text(&notes[i].lyric).is_some_and(manual)
                    && (i == *head || touches(&notes[i - 1], &notes[i]))
                    && (i == *head
                        || source(&notes[i].lyric).is_none_or(|s| s.line_break.is_none()))
                    && (i == *head || !text(&notes[i].lyric).is_some_and(phrase_break_before))
                    && (i == *tail || !text(&notes[i].lyric).is_some_and(ends_phrase))
            })
    };
    let connected = |left: &(usize, usize, String), right: &(usize, usize, String)| {
        liaison_contact(notes, left.1, right.0)
            && !text(&notes[right.0].lyric).is_some_and(phrase_break_before)
            && !text(&notes[left.1].lyric).is_some_and(ends_phrase)
            && (left.0..=left.1).all(|i| !text(&notes[i].lyric).is_some_and(ends_phrase))
    };
    let mut start = 0;
    while start < words.len() {
        if !safe_word(start) {
            start += 1;
            continue;
        }
        let mut end = start + 1;
        while end < words.len() && safe_word(end) && connected(&words[end - 1], &words[end]) {
            end += 1;
        }
        // Explicit French is a rendering choice, not permission to transfer
        // foreign text. Read-only local routing uses this guarded source phrase
        // so shared French words retain their context. Automatic ownership is
        // already authoritative and is never recomputed here.
        let french = if automatic {
            vec![true; end - start]
        } else {
            let first = words[start].0;
            let last = words[end - 1].1;
            let route =
                crate::engine::language::route(&notes[first..=last], &note_ids[first..=last]);
            words[start..end]
                .iter()
                .map(|(head, tail, _)| {
                    (*head..=*tail)
                        .filter(|&i| source_candidate(&notes[i].lyric).is_some())
                        .all(|i| route.languages[i - first] == Some(PronunciationLanguage::French))
                })
                .collect()
        };
        let mut lookup_start = start;
        while lookup_start < end {
            if !french[lookup_start - start] {
                lookup_start += 1;
                continue;
            }
            let mut lookup_end = lookup_start + 1;
            while lookup_end < end
                && french[lookup_end - start]
                && lookup_end - lookup_start < MAX_TOKENS
            {
                let candidate: Vec<_> = tokens[lookup_start..=lookup_end]
                    .iter()
                    .filter_map(Clone::clone)
                    .collect();
                if !crate::engine::lectura::reading_request_fits(
                    &candidate,
                    "fr",
                    predictor.character_limit(),
                ) {
                    break;
                }
                lookup_end += 1;
            }
            if lookup_end == lookup_start + 1
                && lookup_end < end
                && french[lookup_end - start]
                && tokens[lookup_start..=lookup_end]
                    .iter()
                    .all(Option::is_some)
            {
                let left = tokens[lookup_start].as_deref().unwrap();
                let right = tokens[lookup_end].as_deref().unwrap();
                if spelling_liaison(left).is_some() && liaison_target_is_vowel_initial(right) {
                    diagnostics.push(Diagnostic {
                        code: crate::engine::lectura::PHRASE_LIMIT.into(),
                        severity: DiagnosticSeverity::Warning,
                        message: Failure::Limit.message(),
                        source_id: Some(note_ids[words[lookup_start].0].clone()),
                    });
                }
            }
            // A phrase without any usable boundary cannot change the local
            // reading. Keep whole context in requests for the remaining phrases.
            if tokens[lookup_start..lookup_end].windows(2).any(|pair| {
                let left = pair[0].as_deref().unwrap();
                let right = pair[1].as_deref().unwrap();
                spelling_liaison(left).is_some() && liaison_target_is_vowel_initial(right)
            }) && cross_lane_boundaries.is_none_or(|boundaries| {
                words[lookup_start..lookup_end]
                    .iter()
                    .any(|(head, tail, _)| boundaries.range(*head..=*tail).next().is_some())
            }) {
                let labels = if lookup_end - lookup_start > MAX_TOKENS {
                    Err(Failure::Limit)
                } else if crate::pronunciation::check_work().is_err() {
                    Err(Failure::Unavailable)
                } else {
                    let phrase: Vec<_> = tokens[lookup_start..lookup_end]
                        .iter()
                        .map(|token| token.clone().unwrap())
                        .collect();
                    predictor.predict(&phrase).and_then(|labels| {
                        if labels.len() == lookup_end - lookup_start {
                            let invalid_final =
                                labels.last().is_some_and(|label| *label != Label::None);
                            let invalid_boundary = labels
                                .iter()
                                .take(labels.len().saturating_sub(1))
                                .enumerate()
                                .any(|(offset, label)| {
                                    let left = tokens[lookup_start + offset].as_deref().unwrap();
                                    let right =
                                        tokens[lookup_start + offset + 1].as_deref().unwrap();
                                    !provider_label_is_allowed(left, right, *label)
                                });
                            if invalid_final || invalid_boundary {
                                Err(Failure::InvalidResponse)
                            } else {
                                Ok(labels)
                            }
                        } else {
                            Err(Failure::InvalidResponse)
                        }
                    })
                };
                match labels {
                    Ok(labels) => {
                        for (offset, label) in labels
                            .into_iter()
                            .take(lookup_end - lookup_start - 1)
                            .enumerate()
                        {
                            if label != Label::Unspecified {
                                result.insert(lookup_start + offset, label);
                            }
                        }
                    }
                    Err(error) => diagnostics.push(Diagnostic {
                        code: if error == Failure::Limit {
                            crate::engine::lectura::PHRASE_LIMIT
                        } else {
                            LOOKUP_FAILED
                        }
                        .into(),
                        severity: DiagnosticSeverity::Warning,
                        message: error.message(),
                        source_id: Some(note_ids[words[lookup_start].0].clone()),
                    }),
                }
            }
            // Repeat one word at a size boundary so the liaison between the
            // last word of this request and the first new word is evaluated.
            lookup_start = if lookup_end < end
                && french[lookup_end - start]
                && lookup_end > lookup_start + 1
            {
                lookup_end - 1
            } else {
                lookup_end
            };
        }
        start = end;
    }
    result
}

#[cfg(test)]
mod local_attack_layout_tests {
    use super::*;
    use crate::engine::midi::NoteSource;
    use crate::engine::projection::{NoteEvidence, NoteOrigin};
    use std::sync::Mutex;

    fn attack(index: usize, raw: &str, language: Option<PronunciationLanguage>) -> ProjectedNote {
        ProjectedNote {
            performance: None,
            pronunciation_language: language,
            source_evidence: None,
            onset_ticks: index as u32 * 480,
            duration_ticks: 480,
            pitch: 60 + index as u8,
            lyric: ProjectedLyric::Source(Box::new(Lyric::text(
                format!("lyric-{index}"),
                raw.into(),
            ))),
        }
    }

    fn source_mut(note: &mut ProjectedNote) -> &mut Lyric {
        match &mut note.lyric {
            ProjectedLyric::Source(source) => source.as_mut(),
            _ => panic!("expected a source lyric"),
        }
    }

    #[test]
    fn dictionary_nasal_and_sung_schwa_follow_written_attacks() {
        let mut notes = vec![
            attack(0, "prin", None),
            attack(1, "ces", None),
            attack(2, "se,", None),
        ];
        source_mut(&mut notes[0]).syllabic = Some(Syllabic::Begin);
        source_mut(&mut notes[1]).syllabic = Some(Syllabic::Middle);
        let groups = shared::automatic_words(&notes);
        assert_eq!(groups, vec![vec![0, 1, 2]]);
        assert_eq!(
            bound_reading(&notes, &groups[0], "princesse").as_deref(),
            Some("fr/p fr/r fr/in fr/s fr/ae fr/s fr/ee")
        );
        let ids = vec!["a".into(), "b".into(), "c".into()];
        apply_with_predictor(&mut notes, &ids, false, None);
        assert!(
            matches!(&notes[0].lyric, ProjectedLyric::Pronounced { text, phonemes, .. }
            if text == "princesse" && phonemes.contains("fr/in") && phonemes.ends_with("fr/ee"))
        );
    }

    #[test]
    fn middle_end_recovery_preserves_the_complete_word() {
        let mut notes = vec![
            attack(0, "au", None),
            attack(1, "ma", None),
            attack(2, "rais", None),
        ];
        source_mut(&mut notes[0]).syllabic = Some(Syllabic::Single);
        source_mut(&mut notes[1]).syllabic = Some(Syllabic::Middle);
        source_mut(&mut notes[2]).syllabic = Some(Syllabic::End);
        assert_eq!(shared::recovered_french_words(&notes), vec![vec![1, 2]]);
        let ids = vec!["a".into(), "b".into(), "c".into()];
        apply_with_predictor(&mut notes, &ids, false, None);
        assert!(
            matches!(&notes[1].lyric, ProjectedLyric::Pronounced { text, phonemes, .. }
            if text == "marais" && phonemes == "fr/m fr/ah fr/r fr/ae")
        );
    }

    #[test]
    fn middle_end_recovery_refuses_an_interruption() {
        let mut notes = vec![
            attack(0, "au", None),
            attack(1, "ma", None),
            attack(2, "rais", None),
        ];
        source_mut(&mut notes[0]).syllabic = Some(Syllabic::Single);
        source_mut(&mut notes[1]).syllabic = Some(Syllabic::Middle);
        source_mut(&mut notes[2]).syllabic = Some(Syllabic::End);
        notes[0].duration_ticks = 240;
        assert!(shared::recovered_french_words(&notes).is_empty());
    }

    fn assert_not_recovered(mut notes: Vec<ProjectedNote>, word: &str) {
        assert!(!audited_layout_words(&notes)
            .iter()
            .any(|(_, candidate)| *candidate == word));
        let note_ids: Vec<_> = (0..notes.len())
            .map(|index| format!("note-{index}"))
            .collect();
        apply_with_predictor(&mut notes, &note_ids, true, None);
        assert!(!notes.iter().any(|note| matches!(
            &note.lyric,
            ProjectedLyric::Pronounced { text, .. } if text == word
        )));
        assert!(!notes
            .iter()
            .any(|note| matches!(&note.lyric, ProjectedLyric::PronouncedSplit { .. })));
    }

    #[test]
    fn local_layout_phones_equal_the_pinned_dictionary_readings() {
        for layout in LOCAL_ATTACK_LAYOUTS {
            let dictionary = audited_lexical(layout.word).expect("pinned dictionary key");
            assert_eq!(layout.hints.join(" "), dictionary, "{}", layout.word);
        }
    }

    #[test]
    fn exact_unmarked_attacks_keep_phones_and_source_geometry() {
        const CASES: &[(&str, &[&str], &[&str])] = &[
            ("études", &["étu", "des"], &["fr/eh", "fr/t fr/uh fr/d"]),
            (
                "travail",
                &["tra", "vail"],
                &["fr/t fr/r fr/ah", "fr/v fr/ah fr/y"],
            ),
            (
                "dépenses",
                &["dépen", "ses"],
                &["fr/d fr/ae", "fr/p fr/en fr/s"],
            ),
            (
                "crédit",
                &["cré", "dit"],
                &["fr/k fr/r fr/ae", "fr/d fr/ih"],
            ),
            (
                "créance",
                &["cré", "ance"],
                &["fr/k fr/r fr/ae", "fr/en fr/s"],
            ),
            (
                "toujours",
                &["tou", "jours"],
                &["fr/t fr/ou", "fr/j fr/ou fr/r"],
            ),
            (
                "problèmes",
                &["prob", "lèmes"],
                &["fr/p fr/r fr/oo", "fr/b fr/l fr/ae fr/m"],
            ),
            (
                "divorce",
                &["di", "vorce"],
                &["fr/d fr/ih", "fr/v fr/oo fr/r fr/s"],
            ),
        ];

        for &(word, fragments, expected_phones) in CASES {
            let mut notes: Vec<_> = fragments
                .iter()
                .enumerate()
                .map(|(index, fragment)| {
                    attack(index, fragment, Some(PronunciationLanguage::French))
                })
                .collect();
            let layout: Vec<usize> = (0..fragments.len()).collect();
            assert_eq!(audited_layout_words(&notes), vec![(layout, word)]);
            let original_lyrics: Vec<_> = notes
                .iter()
                .map(|note| source(&note.lyric).unwrap().clone())
                .collect();
            let geometry: Vec<_> = notes
                .iter()
                .map(|note| (note.onset_ticks, note.duration_ticks, note.pitch))
                .collect();
            let note_ids: Vec<_> = (0..notes.len())
                .map(|index| format!("note-{index}"))
                .collect();

            let diagnostics = apply_with_predictor(&mut notes, &note_ids, true, None);

            for (index, note) in notes.iter().enumerate() {
                let ProjectedLyric::Pronounced {
                    source, phonemes, ..
                } = &note.lyric
                else {
                    panic!("attack {} was not pronounced for {word}", index);
                };
                assert_eq!(source.as_ref(), &original_lyrics[index]);
                assert_eq!(source.raw, fragments[index]);
                assert_eq!(source.id, format!("lyric-{index}"));
                assert_eq!(phonemes, expected_phones[index]);
            }
            assert_eq!(
                notes
                    .iter()
                    .map(|note| (note.onset_ticks, note.duration_ticks, note.pitch))
                    .collect::<Vec<_>>(),
                geometry
            );
            assert_eq!(
                diagnostics
                    .iter()
                    .filter(|diagnostic| diagnostic.code == APPLIED)
                    .count(),
                fragments.len()
            );
        }
    }

    #[test]
    fn local_layouts_reject_source_and_text_boundaries() {
        let french = Some(PronunciationLanguage::French);

        let mut gap = vec![attack(0, "tra", french), attack(1, "vail", french)];
        gap[1].onset_ticks = 960;
        assert_not_recovered(gap, "travail");

        let mut row = vec![attack(0, "tra", french), attack(1, "vail", french)];
        source_mut(&mut row[1]).lane = "2".into();
        assert_not_recovered(row, "travail");

        let mut verse = vec![attack(0, "tra", french), attack(1, "vail", french)];
        source_mut(&mut verse[1]).verse = 2;
        assert_not_recovered(verse, "travail");

        let mut voice = vec![attack(0, "tra", french), attack(1, "vail", french)];
        for (index, note) in voice.iter_mut().enumerate() {
            note.source_evidence = Some(NoteEvidence {
                note_id: format!("source-{index}"),
                note_on_event_id: format!("on-{index}"),
                note_off_event_id: format!("off-{index}"),
                lyric_id: Some(format!("lyric-{index}")),
                lyric_event_id: Some(format!("event-{index}")),
                origin: Some(NoteOrigin {
                    track_id: "track-1".into(),
                    note_on_order: index as u32,
                    note_off_order: index as u32 + 1,
                    source: NoteSource {
                        part_id: Some("part-1".into()),
                        staff_id: Some("staff-1".into()),
                        voice: Some(format!("voice-{}", index + 1)),
                        ..NoteSource::default()
                    },
                    lyric_conflict: false,
                    continuation: None,
                }),
            });
        }
        assert_not_recovered(voice, "travail");

        let mut single = vec![attack(0, "tra", french), attack(1, "vail", french)];
        source_mut(&mut single[1]).syllabic = Some(Syllabic::Single);
        assert_not_recovered(single, "travail");

        let whitespace = vec![attack(0, "tra ", french), attack(1, "vail", french)];
        assert_not_recovered(whitespace, "travail");

        let punctuation = vec![attack(0, "tra,", french), attack(1, "vail", french)];
        assert_not_recovered(punctuation, "travail");

        let manual_hint = vec![
            attack(0, "tra[fr/t fr/r fr/ah]", french),
            attack(1, "vail", french),
        ];
        assert_not_recovered(manual_hint, "travail");

        let language_change = vec![
            attack(0, "tra", french),
            attack(1, "vail", Some(PronunciationLanguage::English)),
        ];
        assert_not_recovered(language_change, "travail");

        let unrelated_words = vec![attack(0, "ses", french), attack(1, "des", french)];
        assert_not_recovered(unrelated_words, "sesdes");
    }

    #[derive(Default)]
    struct RecordingPredictor(Mutex<Vec<Vec<String>>>);

    impl LiaisonPredictor for RecordingPredictor {
        fn predict(&self, tokens: &[String]) -> Result<Vec<Label>, Failure> {
            self.0.lock().unwrap().push(tokens.to_vec());
            Ok(vec![Label::None; tokens.len()])
        }
    }

    #[test]
    fn local_attack_layouts_do_not_enter_remote_liaison_lookup() {
        let notes = vec![
            attack(0, "tra", Some(PronunciationLanguage::French)),
            attack(1, "vail", Some(PronunciationLanguage::French)),
            attack(2, "on", Some(PronunciationLanguage::French)),
            attack(3, "entend", Some(PronunciationLanguage::French)),
        ];
        let predictor = RecordingPredictor::default();
        let words = vec![
            (0, 1, "travail".into()),
            (2, 2, "on".into()),
            (3, 3, "entend".into()),
        ];
        let note_ids = vec![String::new(); notes.len()];
        let mut diagnostics = Vec::new();

        predict_phrases(
            &notes,
            &words,
            Some(&predictor),
            &note_ids,
            &mut diagnostics,
            true,
            None,
        );

        assert_eq!(*predictor.0.lock().unwrap(), vec![vec!["on", "entend"]]);
        assert!(contextual_readings(&notes).is_empty());
    }

    #[test]
    fn doubtful_contractions_stay_source_owned_but_attested_tokens_work() {
        assert_eq!(lexical("oh").as_deref(), Some("fr/oh"));
        assert!(lexical("t'imagine").is_some());

        assert_eq!(lexical("c'que").as_deref(), Some("fr/s fr/k fr/ee"));
        for raw in ["s’rait", "r’gardes", "comm’"] {
            let mut note = vec![attack(0, raw, Some(PronunciationLanguage::French))];
            let diagnostics = apply_with_predictor(&mut note, &["note-0".into()], true, None);
            assert!(matches!(&note[0].lyric, ProjectedLyric::Source(_)), "{raw}");
            assert!(
                diagnostics
                    .iter()
                    .any(|diagnostic| diagnostic.code == UNSUPPORTED),
                "{raw}"
            );
        }

        let mut accepted = vec![
            attack(0, "t’imagine", Some(PronunciationLanguage::French)),
            attack(1, "oh", Some(PronunciationLanguage::French)),
        ];
        apply_with_predictor(
            &mut accepted,
            &["note-0".into(), "note-1".into()],
            true,
            None,
        );
        assert!(matches!(
            &accepted[0].lyric,
            ProjectedLyric::Pronounced { phonemes, .. }
                if phonemes == "fr/t fr/ih fr/m fr/ah fr/j fr/ih fr/n"
        ));
        assert!(matches!(
            &accepted[1].lyric,
            ProjectedLyric::Pronounced { phonemes, .. } if phonemes == "fr/oh"
        ));
    }

    #[test]
    fn fatigue_fragments_remain_ambiguous() {
        let mut notes = vec![
            attack(0, "fati", Some(PronunciationLanguage::French)),
            attack(1, "gue", Some(PronunciationLanguage::French)),
        ];
        assert!(audited_layout_words(&notes).is_empty());
        let diagnostics =
            apply_with_predictor(&mut notes, &["note-0".into(), "note-1".into()], true, None);
        assert!(notes
            .iter()
            .all(|note| matches!(&note.lyric, ProjectedLyric::Source(_))));
        assert!(diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == UNSUPPORTED));
    }
}

#[cfg(test)]
mod local_liaison_tests {
    use super::*;

    #[test]
    fn local_fallback_requires_attested_grammatical_context_and_safe_onsets() {
        assert_eq!(local_liaison("on", "entend"), Some(Label::Ln));
        assert_eq!(local_liaison("petit", "enfant"), Some(Label::Lt));
        assert_eq!(local_liaison("petits", "enfants"), Some(Label::Lz));
        assert_eq!(local_liaison("petit", "ami"), Some(Label::Lt));
        assert_eq!(local_liaison("petits", "amis"), Some(Label::Lz));
        assert_eq!(local_liaison("petit", "amis"), None);
        assert_eq!(local_liaison("petits", "ami"), None);
        assert_eq!(local_liaison("vieux", "enfants"), Some(Label::Lz));
        assert_eq!(local_liaison("vieux", "hommes"), Some(Label::Lz));
        assert_eq!(local_liaison("les", "hommes"), Some(Label::Lz));
        assert_eq!(local_liaison("les", "hélicoptères"), Some(Label::Lz));
        assert_eq!(local_liaison("vieux", "héros"), None);
        assert_eq!(local_liaison("vieux", "aide"), None);
        assert_eq!(local_liaison("on", "enfants"), None);
        assert_eq!(local_liaison("les", "chats"), None);
    }
}
