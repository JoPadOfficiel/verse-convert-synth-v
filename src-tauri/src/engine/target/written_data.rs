//! Exact, offline readings from the audited written-form indexes.
use std::{collections::HashMap, sync::OnceLock};

static FR: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
static EN: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
static FR_FAMILY: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
static EN_FAMILY: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();

pub(crate) fn lookup(language: &str, key: &str) -> Option<&'static str> {
    let (index, data) = match language {
        "fr" => (&FR, include_str!("written-fr.tsv")),
        "en" => (&EN, include_str!("written-en.tsv")),
        _ => return None,
    };
    let original = index
        .get_or_init(|| super::lexical::index(data))
        .get(key)
        .copied();
    if original.is_some() {
        return original;
    }
    let (family, data) = match language {
        "fr" => (&FR_FAMILY, include_str!("families-fr.tsv")),
        "en" => (&EN_FAMILY, include_str!("families-en.tsv")),
        _ => return None,
    };
    family
        .get_or_init(|| super::lexical::index(data))
        .get(key)
        .copied()
}

static FULL_FR: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
static FULL_EN: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();

pub(crate) fn full_french(word: &str) -> Option<&'static str> {
    FULL_FR
        .get_or_init(|| super::lexical::index(include_str!("protected-full-fr.tsv")))
        .get(word)
        .copied()
}

pub(crate) fn full_english_allowed(word: &str, hint: &str) -> bool {
    FULL_EN
        .get_or_init(|| super::lexical::index(include_str!("protected-full-en.tsv")))
        .get(word)
        .is_none_or(|full| *full == hint || super::english::full_variant_allowed(word, hint, full))
}

#[cfg(test)]
mod tests {
    #[test]
    fn report_prior_french_lexical_coverage() {
        let mut same = 0;
        let mut changed = 0;
        let mut new = 0;
        for data in [
            include_str!("written-fr.tsv"),
            include_str!("families-fr.tsv"),
        ] {
            for line in data
                .lines()
                .filter(|l| !l.starts_with('#') && !l.is_empty())
            {
                let (word, hint) = line.split_once('\t').unwrap();
                match super::super::french::audited_lexical(word) {
                    Some(previous) if previous == hint => same += 1,
                    Some(_) => changed += 1,
                    None => new += 1,
                }
            }
        }
        eprintln!("French prior lexical coverage: equivalent={same} changed={changed} new={new}");
        assert_eq!((same, changed, new), (251, 53, 101));
    }

    #[test]
    fn full_forms_reject_reduced_provider_readings() {
        assert_eq!(
            super::full_french("venir"),
            Some("fr/v fr/ee fr/n fr/ih fr/r")
        );
        assert_eq!(super::full_french("demain"), Some("fr/d fr/ee fr/m fr/in"));
        assert!(!super::full_english_allowed(
            "going",
            "en/g en/ow en/ih en/n"
        ));
        assert!(super::full_english_allowed(
            "going",
            "en/g en/ow en/ih en/ng"
        ));
        assert!(super::full_english_allowed(
            "getting",
            "en/g en/ih en/t en/ih en/ng"
        ));
        assert!(!super::full_english_allowed(
            "going",
            "en/g en/ow en/ih en/n"
        ));
        assert!(!super::full_english_allowed(
            "family",
            "en/f en/ae en/m en/l en/iy"
        ));
    }
}
