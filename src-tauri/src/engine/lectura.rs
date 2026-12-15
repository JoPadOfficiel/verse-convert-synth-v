//! Backend-only pronunciation and contextual reading lookup.
mod english_clitics;
mod ipa;
mod traffic;

#[cfg(test)]
mod reading_alignment_tests {
    use super::*;

    #[test]
    fn liaison_and_pronunciation_share_one_response_and_validate_independently() {
        let body = r#"{"resultat":[{"mots":[
          {"forme":"les","debut":0,"fin":3,"phone":"le.z‿","jonction":"liaison"},
          {"forme":"yeux","debut":4,"fin":8,"phone":"jø","jonction":"espace"}
        ]}]}"#
            .to_owned();
        let (origin, requests, worker) = tests::response_sequence_server(vec![body]);
        let mut client = Client::loopback(&origin);
        let usage = Arc::new(tests::UsageCounts::default());
        client.set_usage_observer(usage.clone());
        let words = vec!["les".into(), "yeux".into()];
        assert_eq!(client.predict(&words).unwrap(), [Label::Lz, Label::None]);
        assert_eq!(
            client.predict_pronunciations(&words, "fr").unwrap(),
            ["fr/l fr/eh", "fr/y fr/ee"]
        );
        assert_eq!(usage.lire.load(std::sync::atomic::Ordering::Relaxed), 1);
        assert!(requests.recv().unwrap().starts_with("POST /v1/lire "));
        worker.join().unwrap();

        // A valid liaison response does not imply a valid pronunciation.
        let invalid = r#"{"resultat":[{"mots":[
          {"forme":"les","debut":0,"fin":3,"phone":"le.z‿","jonction":"liaison"},
          {"forme":"yeux","debut":4,"fin":8,"phone":"?","jonction":"espace"}
        ]}]}"#
            .to_owned();
        let (origin, _requests, worker) = tests::response_sequence_server(vec![invalid]);
        let client = Client::loopback(&origin);
        assert!(client.predict(&words).is_ok());
        assert_eq!(
            client.predict_pronunciations(&words, "fr"),
            Err(Failure::InvalidResponse)
        );
        worker.join().unwrap();
    }

    #[test]
    fn response_cache_evicts_old_entries_and_caps_bytes() {
        let client = Client::status_probe();
        let mut data = Readings {
            hints: Ok(vec!["fr/ah".into()]),
            labels: Ok(vec![Label::None]),
            grammar: Err(Failure::Unavailable),
        };
        for i in 0..300 {
            client.remember("fr", &format!("word{i}"), &data);
        }
        let cache = client.responses.lock().unwrap();
        assert_eq!(cache.len(), 256);
        assert_eq!(cache.front().unwrap().0 .1, "word44");
        drop(cache);
        data.hints = Ok(vec!["x".repeat(4 * 1024 * 1024)]);
        client.remember("fr", "large", &data);
        assert_eq!(client.responses.lock().unwrap().len(), 256);
        data.hints = Ok(vec!["x".repeat(4 * 1024 * 1024 - 256)]);
        client.remember("fr", "large", &data);
        assert!(client.responses.lock().unwrap().len() <= 2);
        {
            let batch = BudgetedPredictor::new(&client, Duration::from_secs(8));
            batch.clear_french_phrases();
            assert!(client.responses.lock().unwrap().is_empty());
            client.remember("en", "new", &data);
        }
        assert!(client.responses.lock().unwrap().is_empty());
    }

    #[test]
    fn limits_count_unicode_scalars_and_serialized_bytes() {
        assert!(reading_request_fits(&["été".into(), "ici".into()], "fr", 7));
        assert!(!reading_request_fits(
            &["été".into(), "ici".into()],
            "fr",
            6
        ));
        assert!(!reading_request_fits(
            &vec!["a".into(); MAX_TOKENS + 1],
            "en",
            MAX_CHARACTERS
        ));
    }

    #[test]
    fn english_contractions_reject_unmarked_splits() {
        let tokens = vec!["don't".into()];
        let exact = r#"{"resultat":[{"mots":[{"forme":"don't","debut":0,"fin":5,"phone_mot":"doʊnt","jonction":"espace"}]}]}"#;
        assert_eq!(
            validate_pronunciations("don't", &tokens, "en", serde_json::from_str(exact).unwrap())
                .unwrap(),
            ["en/d en/ow en/n en/t"]
        );
        let split = r#"{"resultat":[{"mots":[{"forme":"do","debut":0,"fin":2,"phone_mot":"du","jonction":"colle"},{"forme":"n't","debut":2,"fin":5,"phone_mot":"nt","jonction":"espace"}]}]}"#;
        assert!(validate_pronunciations(
            "don't",
            &tokens,
            "en",
            serde_json::from_str(split).unwrap()
        )
        .is_err());
    }

    #[test]
    fn french_elision_segments_join_only_inside_the_source_word() {
        let response = r#"{"resultat":[{"mots":[
          {"forme":"l'","debut":0,"fin":2,"phone":"l‿","jonction":"elision"},
          {"forme":"amour","debut":2,"fin":7,"phone":"a.mu.ʁ‿","jonction":"enchainement"},
          {"forme":"et","debut":8,"fin":10,"phone":"e","jonction":"espace"}
        ]}]}"#;
        let tokens = vec!["l'amour".into(), "et".into()];
        let hints = validate_pronunciations(
            "l'amour et",
            &tokens,
            "fr",
            serde_json::from_str(response).unwrap(),
        )
        .unwrap();
        assert_eq!(hints, ["fr/l fr/ah fr/m fr/ou fr/r", "fr/eh"]);
        let malformed = response.replace("\"debut\":2", "\"debut\":1");
        assert!(validate_pronunciations(
            "l'amour et",
            &tokens,
            "fr",
            serde_json::from_str(&malformed).unwrap()
        )
        .is_err());
        let merged = r#"{"resultat":[{"mots":[{"forme":"l'amour et","debut":0,"fin":10,"phone":"lamuʁe","jonction":"espace"}]}]}"#;
        assert!(validate_pronunciations(
            "l'amour et",
            &tokens,
            "fr",
            serde_json::from_str(merged).unwrap()
        )
        .is_err());
    }

    #[test]
    fn batch_circuit_stays_open_after_rate_limit() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        struct RateLimited(AtomicUsize);
        impl LiaisonPredictor for RateLimited {
            fn predict(&self, _: &[String]) -> Result<Vec<Label>, Failure> {
                self.0.fetch_add(1, Ordering::Relaxed);
                Err(Failure::http(429, Some(60)))
            }
        }
        let inner = RateLimited(AtomicUsize::new(0));
        let batch = BudgetedPredictor::new(&inner, Duration::from_secs(8));
        let words = vec!["les".into(), "yeux".into()];
        assert_eq!(batch.predict(&words).unwrap_err().http_status, Some(429));
        batch.clear_french_phrases(); // Next file in the same batch.
        assert_eq!(batch.predict(&words), Err(Failure::Unavailable));
        assert_eq!(inner.0.load(Ordering::Relaxed), 1);
    }
}

#[cfg(test)]
pub(crate) mod test_metrics {
    use std::{
        collections::BTreeMap,
        sync::{Mutex, OnceLock},
    };
    static COUNTS: OnceLock<Mutex<BTreeMap<&'static str, usize>>> = OnceLock::new();
    pub fn record(key: &'static str) {
        add(key, 1);
    }
    pub fn add(key: &'static str, count: usize) {
        *COUNTS
            .get_or_init(Default::default)
            .lock()
            .unwrap()
            .entry(key)
            .or_default() += count;
    }
    pub fn snapshot() -> BTreeMap<&'static str, usize> {
        COUNTS.get_or_init(Default::default).lock().unwrap().clone()
    }
}

#[cfg(test)]
mod private_pronunciation_comparison {
    use super::*;
    use crate::engine::{convert, projection::ProjectedLyric, target};
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};

    fn discover(dir: &Path, paths: &mut Vec<PathBuf>, excluded: &mut usize) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            *excluded += 1;
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            let Ok(kind) = entry.file_type() else {
                *excluded += 1;
                continue;
            };
            if name.starts_with('.') || kind.is_symlink() || name.ends_with(".versebundle") {
                *excluded += 1;
            } else if kind.is_dir() {
                discover(&path, paths, excluded);
            } else if kind.is_file() {
                let extension = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if matches!(
                    extension.as_str(),
                    "mid" | "midi" | "kar" | "xml" | "musicxml" | "mxl" | "mscx" | "mscz"
                ) {
                    paths.push(path);
                } else {
                    *excluded += 1;
                }
            }
        }
    }

    /// Opt in with a local directory. Only aggregate counts are printed.
    #[test]
    #[ignore = "requires explicit authorization and a local private corpus directory"]
    fn compare_private_scores_with_validated_lectura() {
        let dir =
            std::env::var_os("VERSE_COMPARISON_DIR").expect("private corpus directory required");
        let mut paths = Vec::new();
        let mut excluded = 0;
        discover(Path::new(&dir), &mut paths, &mut excluded);
        paths.sort();
        if let Some(extra) = std::env::var_os("VERSE_COMPARISON_REFERENCE") {
            let extra = PathBuf::from(extra);
            assert!(
                extra.is_file() && !extra.is_symlink(),
                "invalid reference file"
            );
            if !paths.contains(&extra) {
                paths.push(extra);
            }
        }
        let total = paths.len();
        assert!(total > 0, "private corpus empty");
        let status = Client::status_probe().status().expect("status unavailable");
        assert!(status.validated_versions.iter().any(|v| v == "v1") && status.state == "available");
        let client = Client::production(true, status.max_characters_per_request);
        let mut parsed = 0;
        let mut converted = 0;
        let mut failed = 0;
        let mut compared = 0usize;
        let mut changed = 0usize;
        let mut diagnostics = BTreeMap::new();
        let mut added = 0usize;
        for (index, path) in paths.iter().enumerate() {
            let before = test_metrics::snapshot();
            let (prior_compared, prior_changed, prior_added) = (compared, changed, added);
            let Ok(bytes) = std::fs::read(path) else {
                failed += 1;
                continue;
            };
            let extension = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let Ok(midi) = crate::parse_source_snapshot(&bytes, &extension) else {
                failed += 1;
                continue;
            };
            parsed += 1;
            let local = convert::convert_midi_with_profile(
                &midi,
                "english",
                None,
                target::ExportTarget::Ustx,
                target::PronunciationProfile::Automatic,
            );
            let budget = BudgetedPredictor::new(&client, Duration::from_secs(8));
            let remote = convert::convert_midi_with_predictor(
                &midi,
                "english",
                None,
                target::ExportTarget::Ustx,
                target::PronunciationProfile::Automatic,
                Some(&budget),
            );
            if !local.ok || !remote.ok {
                failed += 1;
                continue;
            }
            for diagnostic in remote.tracks.iter().flat_map(|t| &t.warnings) {
                *diagnostics.entry(diagnostic.code.clone()).or_insert(0usize) += 1;
            }
            let local = local.svp.expect("local project missing");
            let remote = remote.svp.expect("remote project missing");
            assert_eq!(local.tracks.len(), remote.tracks.len());
            for (a, b) in local.tracks.iter().zip(&remote.tracks) {
                assert_eq!(a.notes.len(), b.notes.len());
                for (a, b) in a.notes.iter().zip(&b.notes) {
                    assert!(
                        a.onset_ticks == b.onset_ticks
                            && a.duration_ticks == b.duration_ticks
                            && a.pitch == b.pitch
                            && a.source_evidence == b.source_evidence
                    );
                    let sa = crate::engine::target::lexical::source(&a.lyric);
                    let sb = crate::engine::target::lexical::source(&b.lyric);
                    assert!(sa.map(|s| (&s.id, &s.raw)) == sb.map(|s| (&s.id, &s.raw)));
                    if sa.is_some() {
                        compared += 1;
                        if matches!(a.lyric, ProjectedLyric::Source(_))
                            && matches!(b.lyric, ProjectedLyric::Pronounced { .. })
                        {
                            added += 1;
                        }
                        if let (
                            ProjectedLyric::Pronounced { phonemes: x, .. },
                            ProjectedLyric::Pronounced { phonemes: y, .. },
                        ) = (&a.lyric, &b.lyric)
                        {
                            changed += usize::from(x != y);
                        }
                    }
                }
            }
            if target::serialize_to(target::ExportTarget::Ustx, &remote).is_err() {
                failed += 1;
                continue;
            }
            assert!(std::fs::read(path).expect("private score unreadable") == bytes);
            converted += 1;
            let after = test_metrics::snapshot();
            let delta = |k| {
                after.get(k).copied().unwrap_or_default()
                    - before.get(k).copied().unwrap_or_default()
            };
            eprintln!("file={} notes={} sends={} chars={} hits={} fr_words={} en_words={} accepted={} changed={} added={} rate_limited={} refused_budget={}",
                index + 1, compared-prior_compared,delta("read_sends"),delta("submitted_characters"),delta("cache_hit"),delta("fr_candidate_words"),delta("en_candidate_words"),delta("accepted_words"),changed-prior_changed,added-prior_added,delta("http_429"),delta("budget_exhausted"));
            // Never reopen the circuit on the next independent score after a 429.
            if delta("http_429") != 0 {
                break;
            }
        }
        eprintln!("eligible={total}, parsed={parsed}, exported={converted}, failed={failed}, excluded entries={excluded}, source notes compared={compared}, changed shared hints={changed}, new hints={added}, diagnostic counts={diagnostics:?}, causes={:?}", test_metrics::snapshot());
        assert_eq!(converted, total, "comparison incomplete");
        let counters = test_metrics::snapshot();
        assert!(
            !counters.contains_key("http_429"),
            "service throttled the comparison"
        );
        assert!(
            counters.contains_key("accepted_words"),
            "no provider words applied"
        );
        assert_eq!(
            failed, 0,
            "one or more private sources could not be compared"
        );
    }
}
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    io::Read,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

pub const LOOKUP_FAILED: &str = "FRENCH_LIAISON_LOOKUP_FAILED";
pub const PHRASE_LIMIT: &str = "FRENCH_LIAISON_PHRASE_LIMIT";
pub const ENGLISH_LOOKUP_FAILED: &str = "ENGLISH_READING_LOOKUP_FAILED";
pub const ENGLISH_PHRASE_LIMIT: &str = "ENGLISH_READING_PHRASE_LIMIT";
pub const STATUS_ENDPOINT: &str = "https://api.lectura.world/v1";
pub const READ_ENDPOINT: &str = "https://api.lectura.world/v1/lire";
pub const MAX_TOKENS: usize = 128;
pub const MAX_CHARACTERS: usize = 2_000;
pub const MAX_ENGLISH_CONTEXT_TOKENS: usize = 8;
pub const MAX_ENGLISH_CONTEXT_CHARACTERS: usize = 256;
const MAX_REQUEST_BYTES: usize = 16 * 1024;
const MAX_RESPONSE_BYTES: u64 = 256 * 1024;
pub(crate) fn reading_request_fits(
    tokens: &[String],
    language: &'static str,
    limit: usize,
) -> bool {
    let phrase = tokens.join(" ");
    tokens.len() <= MAX_TOKENS
        && phrase.chars().count() <= limit.min(MAX_CHARACTERS)
        && serde_json::to_vec(&Request {
            texte: phrase,
            langue: language,
            options: None,
        })
        .is_ok_and(|body| body.len() <= MAX_REQUEST_BYTES)
}
const MAX_CACHED_FRENCH_PHRASES: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Label {
    /// The provider combined multiple source words and supplied no separate boundary label.
    Unspecified,
    None,
    Lz,
    Lt,
    Ln,
    Lr,
    Lp,
}
impl Label {
    pub fn phone(self) -> Option<&'static str> {
        match self {
            Self::Unspecified | Self::None => None,
            Self::Lz => Some("fr/z"),
            Self::Lt => Some("fr/t"),
            Self::Ln => Some("fr/n"),
            Self::Lr => Some("fr/r"),
            Self::Lp => Some("fr/p"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailureKind {
    BudgetExhausted,
    Unavailable,
    Timeout,
    Network,
    Http,
    InvalidResponse,
    Limit,
}

/// Safe request metadata only. Response bodies and lyric text never enter this value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Failure {
    pub kind: FailureKind,
    pub http_status: Option<u16>,
    pub retry_after_seconds: Option<u64>,
}
impl Failure {
    const BUDGET_EXHAUSTED: Self = Self::new(FailureKind::BudgetExhausted);
    #[allow(non_upper_case_globals)]
    pub const Unavailable: Self = Self::new(FailureKind::Unavailable);
    #[allow(non_upper_case_globals)]
    pub const Timeout: Self = Self::new(FailureKind::Timeout);
    #[allow(non_upper_case_globals)]
    pub const Network: Self = Self::new(FailureKind::Network);
    #[allow(non_upper_case_globals)]
    pub const Http: Self = Self::new(FailureKind::Http);
    #[allow(non_upper_case_globals)]
    pub const InvalidResponse: Self = Self::new(FailureKind::InvalidResponse);
    #[allow(non_upper_case_globals)]
    pub const Limit: Self = Self::new(FailureKind::Limit);

    const fn new(kind: FailureKind) -> Self {
        Self {
            kind,
            http_status: None,
            retry_after_seconds: None,
        }
    }

    fn http(status: u16, retry_after_seconds: Option<u64>) -> Self {
        Self {
            kind: FailureKind::Http,
            http_status: Some(status),
            retry_after_seconds,
        }
    }

    pub fn message(self) -> String {
        let base = match self.kind {
            FailureKind::BudgetExhausted => "Lectura reached the analysis time limit. Verse kept local readings for the remaining phrases.".to_owned(),
            FailureKind::Http if self.http_status == Some(429) => "Lectura limited requests (HTTP 429). Verse paused new readings and kept local pronunciation.".to_owned(),
            FailureKind::Unavailable => {
                "Lectura is unavailable. Verse kept local French pronunciation.".to_owned()
            }
            FailureKind::Timeout => {
                "Lectura timed out. Verse kept local French pronunciation.".to_owned()
            }
            FailureKind::Network => {
                "Lectura lookup failed. Verse kept local French pronunciation.".to_owned()
            }
            FailureKind::Http => format!(
                "Lectura returned HTTP {}; local French pronunciation retained.",
                self.http_status
                    .map_or_else(|| "error".to_owned(), |status| status.to_string())
            ),
            FailureKind::InvalidResponse => {
                "The Lectura reading did not match the words, available sounds or syllable layout. Verse kept local French pronunciation."
                    .to_owned()
            }
            FailureKind::Limit => {
                "Lectura liaison phrase exceeds v1 request limits; local French pronunciation retained."
                    .to_owned()
            }
        };
        self.retry_after_seconds.map_or(base.clone(), |seconds| {
            format!("{base} Retry after {seconds} seconds.")
        })
    }

    pub fn english_message(self) -> String {
        let base = match self.kind {
            FailureKind::BudgetExhausted => "Lectura reached the analysis time limit. Verse kept local readings for the remaining phrases.".to_owned(),
            FailureKind::Http if self.http_status == Some(429) => "Lectura limited requests (HTTP 429). Verse paused new readings and kept local pronunciation.".to_owned(),
            FailureKind::Unavailable => {
                "Lectura English reading service unavailable; local dictionary readings retained."
                    .to_owned()
            }
            FailureKind::Timeout => {
                "Lectura English reading lookup timed out; local dictionary readings retained."
                    .to_owned()
            }
            FailureKind::Network => {
                "Lectura English reading network lookup failed; local dictionary readings retained."
                    .to_owned()
            }
            FailureKind::Http => format!(
                "Lectura English reading lookup returned HTTP {}; local dictionary readings retained.",
                self.http_status
                    .map_or_else(|| "error".to_owned(), |status| status.to_string())
            ),
            FailureKind::InvalidResponse => {
                "The Lectura reading did not match the words, available sounds or syllable layout. Verse kept local English pronunciation."
                    .to_owned()
            }
            FailureKind::Limit => {
                "Lectura English reading phrase exceeds v1 request limits; local dictionary readings retained."
                    .to_owned()
            }
        };
        self.retry_after_seconds.map_or(base.clone(), |seconds| {
            format!("{base} Retry after {seconds} seconds.")
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnglishPartOfSpeech {
    Adjective,
    Adverb,
    Noun,
    Verb,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnglishTense {
    Past,
    Present,
}

/// Narrow provider evidence only. Raw Lectura fields and pronunciation data are discarded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EnglishEvidence {
    pub part_of_speech: EnglishPartOfSpeech,
    pub tense: Option<EnglishTense>,
}

pub trait LiaisonPredictor: Send + Sync {
    fn clear_response_cache(&self) {}
    /// Reading already paid for in this score. Never initiates a request.
    fn cached_pronunciations(
        &self,
        _tokens: &[String],
        _language: &'static str,
    ) -> Option<Result<Vec<String>, Failure>> {
        None
    }
    fn character_limit(&self) -> usize {
        MAX_CHARACTERS
    }
    /// Legacy liaison-only test predictors do not supply word readings.
    fn supports_pronunciations(&self) -> bool {
        false
    }
    /// Return complete, validated OpenUtau hints. A failure applies to the whole phrase.
    fn predict_pronunciations(
        &self,
        _tokens: &[String],
        _language: &'static str,
    ) -> Result<Vec<String>, Failure> {
        Err(Failure::Unavailable)
    }
    fn predict_pronunciations_with_timeout(
        &self,
        tokens: &[String],
        language: &'static str,
        _timeout: Duration,
    ) -> Result<Vec<String>, Failure> {
        self.predict_pronunciations(tokens, language)
    }
    fn predict(&self, tokens: &[String]) -> Result<Vec<Label>, Failure>;
    fn predict_with_timeout(
        &self,
        tokens: &[String],
        _timeout: Duration,
    ) -> Result<Vec<Label>, Failure> {
        self.predict(tokens)
    }
    fn predict_english(&self, _tokens: &[String]) -> Result<Vec<EnglishEvidence>, Failure> {
        Err(Failure::Unavailable)
    }
    fn predict_english_with_timeout(
        &self,
        tokens: &[String],
        _timeout: Duration,
    ) -> Result<Vec<EnglishEvidence>, Failure> {
        self.predict_english(tokens)
    }
}

pub trait UsageObserver: Send + Sync {
    fn status_request_submitted(&self, utc_day: i64);
    fn lire_request_submitted(&self, character_count: u64, utc_day: i64);
}

fn current_utc_day() -> i64 {
    let days = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        / 86_400;
    i64::try_from(days).unwrap_or(i64::MAX)
}

struct Budget {
    remaining: Duration,
    available: bool,
    french_phrases: HashMap<Vec<String>, Vec<Label>>,
}
impl Budget {
    fn record<T>(&mut self, elapsed: Duration, result: &Result<T, Failure>) {
        self.remaining = self.remaining.saturating_sub(elapsed);
        if result.as_ref().is_err_and(|failure| {
            matches!(
                failure.kind,
                FailureKind::Unavailable
                    | FailureKind::Timeout
                    | FailureKind::Network
                    | FailureKind::Http
            )
        }) {
            self.available = false;
        }
    }
}

/// One budget/circuit per analysis batch; it never survives into export.
pub(crate) struct BudgetedPredictor<'a> {
    inner: &'a dyn LiaisonPredictor,
    budget: Mutex<Budget>,
}
impl<'a> BudgetedPredictor<'a> {
    pub(crate) fn new(inner: &'a dyn LiaisonPredictor, limit: Duration) -> Self {
        Self {
            inner,
            budget: Mutex::new(Budget {
                remaining: limit,
                available: true,
                french_phrases: HashMap::new(),
            }),
        }
    }

    pub(crate) fn clear_french_phrases(&self) {
        self.inner.clear_response_cache();
        if let Ok(mut budget) = self.budget.lock() {
            budget.french_phrases.clear();
        }
    }

    fn with_budget<T>(
        &self,
        budget: &mut Budget,
        timeout: Duration,
        call: impl FnOnce(&dyn LiaisonPredictor, Duration) -> Result<T, Failure>,
    ) -> Result<T, Failure> {
        #[cfg(test)]
        if budget.remaining.is_zero() {
            test_metrics::record("budget_exhausted");
        } else if !budget.available {
            test_metrics::record("circuit_open");
        }
        if budget.remaining.is_zero() {
            return Err(Failure::BUDGET_EXHAUSTED);
        }
        if !budget.available || crate::pronunciation::check_work().is_err() {
            return Err(Failure::Unavailable);
        }
        let timeout = budget.remaining.min(timeout);
        let started = Instant::now();
        let result = call(self.inner, timeout);
        #[cfg(test)]
        if let Err(failure) = &result {
            match failure.kind {
                FailureKind::BudgetExhausted => test_metrics::record("budget_exhausted"),
                FailureKind::Timeout => test_metrics::record("transport_timeout"),
                FailureKind::Network => test_metrics::record("transport_network"),
                FailureKind::Http => test_metrics::record(match failure.http_status {
                    Some(400) => "http_400",
                    Some(429) => "rate_limited_lookups",
                    Some(500..=599) => "http_5xx",
                    _ => "http_other",
                }),
                FailureKind::InvalidResponse => test_metrics::record("invalid_response"),
                FailureKind::Limit => test_metrics::record("request_limit"),
                FailureKind::Unavailable => test_metrics::record("unavailable"),
            }
        }
        if result
            .as_ref()
            .is_err_and(|e| e.kind == FailureKind::BudgetExhausted)
        {
            budget.remaining = Duration::ZERO;
        }
        budget.record(started.elapsed(), &result);
        result
    }
}
impl Drop for BudgetedPredictor<'_> {
    fn drop(&mut self) {
        self.inner.clear_response_cache();
    }
}
impl LiaisonPredictor for BudgetedPredictor<'_> {
    fn character_limit(&self) -> usize {
        self.inner.character_limit()
    }
    fn supports_pronunciations(&self) -> bool {
        self.inner.supports_pronunciations()
    }
    fn predict_pronunciations(
        &self,
        tokens: &[String],
        language: &'static str,
    ) -> Result<Vec<String>, Failure> {
        self.predict_pronunciations_with_timeout(tokens, language, Duration::from_secs(4))
    }

    fn predict_pronunciations_with_timeout(
        &self,
        tokens: &[String],
        language: &'static str,
        timeout: Duration,
    ) -> Result<Vec<String>, Failure> {
        let mut budget = self.budget.lock().map_err(|_| Failure::Unavailable)?;
        crate::pronunciation::check_work().map_err(|_| Failure::Unavailable)?;
        if let Some(hints) = self.inner.cached_pronunciations(tokens, language) {
            return hints;
        }
        self.with_budget(
            &mut budget,
            timeout.min(Duration::from_secs(4)),
            |inner, timeout| inner.predict_pronunciations_with_timeout(tokens, language, timeout),
        )
    }
    fn predict(&self, tokens: &[String]) -> Result<Vec<Label>, Failure> {
        self.predict_with_timeout(tokens, Duration::from_secs(4))
    }

    fn predict_with_timeout(
        &self,
        tokens: &[String],
        timeout: Duration,
    ) -> Result<Vec<Label>, Failure> {
        let mut budget = self.budget.lock().map_err(|_| Failure::Unavailable)?;
        if let Some(labels) = budget.french_phrases.get(tokens) {
            crate::pronunciation::check_work().map_err(|_| Failure::Unavailable)?;
            return Ok(labels.clone());
        }
        let labels = self.with_budget(
            &mut budget,
            timeout.min(Duration::from_secs(4)),
            |inner, timeout| inner.predict_with_timeout(tokens, timeout),
        )?;
        // The same words often occur in multiple voices and repeat passes.
        // Reuse a successful response within this score, then validate each
        // use against that voice's musical and pronunciation boundaries.
        if budget.french_phrases.len() < MAX_CACHED_FRENCH_PHRASES
            && tokens.len() <= MAX_TOKENS
            && tokens
                .iter()
                .map(|token| token.chars().count())
                .sum::<usize>()
                <= MAX_CHARACTERS
            && labels.len() == tokens.len()
        {
            budget
                .french_phrases
                .insert(tokens.to_vec(), labels.clone());
        }
        Ok(labels)
    }

    fn predict_english(&self, tokens: &[String]) -> Result<Vec<EnglishEvidence>, Failure> {
        self.predict_english_with_timeout(tokens, Duration::from_secs(4))
    }

    fn predict_english_with_timeout(
        &self,
        tokens: &[String],
        timeout: Duration,
    ) -> Result<Vec<EnglishEvidence>, Failure> {
        let mut budget = self.budget.lock().map_err(|_| Failure::Unavailable)?;
        self.with_budget(
            &mut budget,
            timeout.min(Duration::from_secs(4)),
            |inner, timeout| inner.predict_english_with_timeout(tokens, timeout),
        )
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LecturaStatus {
    pub state: String,
    pub version: Option<String>,
    pub validated_versions: Vec<String>,
    pub read_unit: Option<String>,
    pub max_characters_per_request: Option<u64>,
    pub daily_characters_per_ip: Option<u64>,
    pub reset: Option<String>,
    pub message: Option<String>,
    pub services: Vec<LecturaServiceLimit>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LecturaServiceLimit {
    pub name: String,
    pub state: String,
    pub unit: String,
    pub max_per_request: u64,
    pub max_per_request_unit: Option<String>,
    pub daily_quota_per_ip: u64,
}
impl LecturaStatus {
    pub fn unavailable(message: String) -> Self {
        Self {
            state: "unavailable".into(),
            version: None,
            validated_versions: Vec::new(),
            read_unit: None,
            max_characters_per_request: None,
            daily_characters_per_ip: None,
            reset: None,
            message: Some(message),
            services: Vec::new(),
        }
    }
}

// Cache only validated native hints, liaison labels and grammatical evidence.
// An invalid reading does not invalidate independent evidence from the same reply.
#[derive(Clone)]
struct Readings {
    hints: Result<Vec<String>, Failure>,
    labels: Result<Vec<Label>, Failure>,
    grammar: Result<Vec<EnglishEvidence>, Failure>,
}
impl Readings {
    fn size(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.hints.as_ref().map_or(0, |h| {
                h.capacity() * std::mem::size_of::<String>()
                    + h.iter().map(String::capacity).sum::<usize>()
            })
            + self
                .labels
                .as_ref()
                .map_or(0, |l| l.capacity() * std::mem::size_of::<Label>())
            + self
                .grammar
                .as_ref()
                .map_or(0, |g| g.capacity() * std::mem::size_of::<EnglishEvidence>())
    }
}
type CachedReading = ((&'static str, String), Readings);

pub struct Client {
    http: Result<reqwest::blocking::Client, Failure>,
    status_endpoint: String,
    read_endpoint: String,
    max_characters: usize,
    usage: Option<Arc<dyn UsageObserver>>,
    traffic: Option<traffic::Gate>,
    responses: Mutex<std::collections::VecDeque<CachedReading>>,
}
impl Client {
    pub fn status_probe() -> Self {
        Self::new("https://api.lectura.world", Duration::from_secs(4))
    }

    pub fn production(version_validated: bool, max_characters: Option<u64>) -> Self {
        let mut client = Self::new("https://api.lectura.world", Duration::from_secs(4));
        client.traffic = Some(traffic::production_gate());
        if !version_validated || max_characters.is_none_or(|limit| limit == 0) {
            client.http = Err(Failure::Unavailable);
        } else if let Some(limit) = max_characters {
            client.max_characters = usize::try_from(limit)
                .unwrap_or(MAX_CHARACTERS)
                .min(MAX_CHARACTERS);
        }
        client
    }

    #[cfg(test)]
    pub(crate) fn loopback(origin: &str) -> Self {
        assert!(origin.starts_with("http://127.0.0.1:"));
        Self::new(origin, Duration::from_secs(4))
    }

    fn new(origin: &str, timeout: Duration) -> Self {
        let origin = origin.trim_end_matches('/');
        Self {
            http: reqwest::blocking::Client::builder()
                .http1_only()
                .connect_timeout(Duration::from_secs(2).min(timeout))
                .timeout(timeout)
                .redirect(reqwest::redirect::Policy::none())
                .retry(reqwest::retry::never())
                .build()
                .map_err(|_| Failure::Unavailable),
            status_endpoint: format!("{origin}/v1"),
            read_endpoint: format!("{origin}/v1/lire"),
            max_characters: MAX_CHARACTERS,
            usage: None,
            traffic: None,
            responses: Mutex::new(std::collections::VecDeque::new()),
        }
    }

    fn remember(&self, language: &'static str, phrase: &str, value: &Readings) {
        const MAX_BYTES: usize = 4 * 1024 * 1024;
        let size = phrase.len() + value.size();
        if size > MAX_BYTES {
            return;
        }
        if let Ok(mut cache) = self.responses.lock() {
            let mut used: usize = cache.iter().map(|((_, k), v)| k.len() + v.size()).sum();
            while cache.len() >= 256 || used + size > MAX_BYTES {
                let Some(((_, key), old)) = cache.pop_front() else {
                    break;
                };
                used -= key.len() + old.size();
            }
            cache.push_back(((language, phrase.to_owned()), value.clone()));
        }
    }

    fn cached(&self, phrase: &str, language: &str) -> Option<Readings> {
        let cache = self.responses.lock().ok()?;
        let (_, value) = cache
            .iter()
            .find(|((lang, key), _)| *lang == language && key == phrase)?;
        #[cfg(test)]
        test_metrics::record("cache_hit");
        Some(value.clone())
    }

    fn readings(
        &self,
        tokens: &[String],
        language: &'static str,
        timeout: Option<Duration>,
    ) -> Result<Readings, Failure> {
        let phrase = tokens.join(" ");
        if let Some(value) = self.cached(&phrase, language) {
            return Ok(value);
        }
        let bytes = self.post_read(&phrase, language, timeout)?;
        let parse =
            || serde_json::from_slice::<Response>(&bytes).map_err(|_| Failure::InvalidResponse);
        let hints = parse().and_then(|r| validate_pronunciations(&phrase, tokens, language, r));
        let labels = if language == "fr" {
            parse().and_then(|r| validate_alignment(&phrase, tokens, r))
        } else {
            Err(Failure::Unavailable)
        };
        let grammar = if language == "en" && tokens.len() <= MAX_ENGLISH_CONTEXT_TOKENS {
            serde_json::from_slice::<EnglishResponse>(&bytes)
                .map_err(|_| Failure::InvalidResponse)
                .and_then(|r| validate_english_alignment(&phrase, tokens, r))
        } else {
            Err(Failure::Unavailable)
        };
        let value = Readings {
            hints,
            labels,
            grammar,
        };
        self.remember(language, &phrase, &value);
        Ok(value)
    }

    pub fn set_usage_observer(&mut self, usage: Arc<dyn UsageObserver>) {
        self.usage = Some(usage);
    }

    /// Fetches only `/v1`. It never adds the optional bearer token.
    pub fn status(&self) -> Result<LecturaStatus, Failure> {
        let http = self.http.as_ref().map_err(|failure| *failure)?;
        let request_day = current_utc_day();
        let response = match http.get(&self.status_endpoint).send() {
            Ok(response) => {
                if let Some(usage) = &self.usage {
                    usage.status_request_submitted(request_day);
                }
                response
            }
            Err(error) => {
                if !error.is_connect() {
                    if let Some(usage) = &self.usage {
                        usage.status_request_submitted(request_day);
                    }
                }
                return Err(Self::transport_failure(error));
            }
        };
        if !response.status().is_success() {
            return Err(Failure::http(
                response.status().as_u16(),
                retry_after(&response),
            ));
        }
        let bytes = read_bounded(response)?;
        let envelope: StatusEnvelope =
            serde_json::from_slice(&bytes).map_err(|_| Failure::InvalidResponse)?;
        let read: ApiService = envelope
            .resultat
            .services
            .get("lire")
            .cloned()
            .ok_or(Failure::InvalidResponse)
            .and_then(|value| {
                serde_json::from_value(value).map_err(|_| Failure::InvalidResponse)
            })?;
        let services = if envelope.resultat.version == "v1" {
            advertised_services(&envelope.resultat.services)
        } else {
            Vec::new()
        };
        let validated = envelope.resultat.version == "v1"
            && read.unite == "caracteres"
            && read
                .max_par_requete_unite
                .as_deref()
                .is_none_or(|unit| unit == read.unite)
            && read.max_par_requete > 0
            && read.quota_par_jour_et_par_ip > 0
            && matches!(read.etat.as_str(), "ouvert" | "ferme" | "fermé");
        if !validated {
            return Ok(LecturaStatus {
                state: "unvalidated".into(),
                version: Some(envelope.resultat.version),
                validated_versions: Vec::new(),
                read_unit: None,
                max_characters_per_request: None,
                daily_characters_per_ip: None,
                reset: envelope.resultat.remise_a_zero,
                message: Some(
                    "Unrecognized Lectura contract. Update Verse to support this service version. Local readings remain available.".into(),
                ),
                services: Vec::new(),
            });
        }
        let open = read.etat == "ouvert";
        Ok(LecturaStatus {
            state: if open { "available" } else { "unavailable" }.into(),
            version: Some(envelope.resultat.version),
            validated_versions: vec!["v1".into()],
            read_unit: Some(read.unite),
            max_characters_per_request: Some(read.max_par_requete),
            daily_characters_per_ip: Some(read.quota_par_jour_et_par_ip),
            reset: envelope.resultat.remise_a_zero,
            message: (!open)
                .then(|| "Lectura Read is closed. Local readings remain available.".into()),
            services,
        })
    }

    fn transport_failure(error: reqwest::Error) -> Failure {
        if error.is_timeout() {
            Failure::Timeout
        } else {
            Failure::Network
        }
    }

    fn post_read(
        &self,
        phrase: &str,
        language: &'static str,
        timeout: Option<Duration>,
    ) -> Result<Vec<u8>, Failure> {
        if phrase.chars().count() > self.max_characters {
            return Err(Failure::Limit);
        }
        let body = serde_json::to_vec(&Request {
            texte: phrase.to_owned(),
            langue: language,
            options: None,
        })
        .map_err(|_| Failure::Limit)?;
        if body.len() > MAX_REQUEST_BYTES {
            return Err(Failure::Limit);
        }
        let http = self.http.as_ref().map_err(|failure| *failure)?;
        let mut request = http
            .post(&self.read_endpoint)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(body);
        let mut permit = None;
        if let Some(gate) = &self.traffic {
            let (guard, remaining) =
                traffic::admit(gate, timeout.unwrap_or(Duration::from_secs(4)))?;
            permit = Some(guard);
            request = request.timeout(remaining);
        } else if let Some(timeout) = timeout {
            request = request.timeout(timeout);
        }
        #[cfg(test)]
        test_metrics::record("read_sends");
        let character_count = phrase.chars().count() as u64;
        #[cfg(test)]
        test_metrics::add("submitted_characters", character_count as usize);
        let request_day = current_utc_day();
        let response = match request.send() {
            Ok(response) => {
                if let Some(usage) = &self.usage {
                    usage.lire_request_submitted(character_count, request_day);
                }
                response
            }
            Err(error) => {
                if !error.is_connect() {
                    if let Some(usage) = &self.usage {
                        usage.lire_request_submitted(character_count, request_day);
                    }
                }
                return Err(Self::transport_failure(error));
            }
        };
        if !response.status().is_success() {
            let status = response.status().as_u16();
            let seconds = retry_after(&response);
            if status == 429 {
                if let Some(guard) = permit.as_mut() {
                    guard.limit(Instant::now(), seconds);
                }
                #[cfg(test)]
                {
                    test_metrics::record("http_429");
                    eprintln!(
                        "Lectura read throttled (HTTP 429), Retry-After seconds: {seconds:?}"
                    );
                }
            }
            return Err(Failure::http(status, seconds));
        }
        drop(permit);
        read_bounded(response)
    }
}

#[derive(Serialize)]
struct Request<'a> {
    texte: String,
    langue: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    options: Option<&'a serde_json::Value>,
}

#[derive(Deserialize)]
struct Response {
    resultat: Vec<ReadResult>,
}
#[derive(Deserialize)]
struct ReadResult {
    mots: Vec<ReadWord>,
}
#[derive(Deserialize)]
struct ReadWord {
    forme: String,
    debut: usize,
    fin: usize,
    jonction: String,
    phone: Option<String>,
    phone_mot: Option<String>,
}

/// Require a one-to-one source alignment before exposing any pronunciation.
/// A French liaison belongs to the following attack and is applied separately
/// by the existing liaison pass.
fn rejected_reading(_reason: &'static str) -> Failure {
    #[cfg(test)]
    test_metrics::record(_reason);
    Failure::InvalidResponse
}

/// Join provider clitics only when every segment lies inside one source word
/// and the provider explicitly marks each internal boundary as an elision or
/// attachment. A provider expression spanning source words cannot be split
/// safely from its combined phone string and is refused.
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
            let part = word.phone.as_deref().ok_or(Failure::InvalidResponse)?;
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
            phone: Some(phone),
            phone_mot: None,
        });
        start = end.checked_add(1).ok_or(Failure::InvalidResponse)?;
    }
    if segments.next().is_some() || start.saturating_sub(1) != source.len() {
        return Err(Failure::InvalidResponse);
    }
    Ok(result)
}

fn validate_pronunciations(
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
            word.phone_mot
                .as_deref()
                .or(word.phone.as_deref())
                .ok_or_else(|| rejected_reading("missing_phone"))?
        } else {
            let phone = word
                .phone
                .as_deref()
                .ok_or_else(|| rejected_reading("missing_phone"))?;
            match word.jonction.as_str() {
                "liaison" if index + 1 < tokens.len() => {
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
                    phone
                        .trim_end_matches('‿')
                        .strip_suffix(suffix)
                        .ok_or(Failure::InvalidResponse)?
                        .trim_end_matches('.')
                }
                "enchainement" | "colle" => phone.trim_end_matches('‿'),
                "espace" => phone,
                _ => return Err(rejected_reading("french_junction")),
            }
        };
        let Some(hint) = ipa::to_hint(phone, language) else {
            return Err(rejected_reading("unsupported_ipa"));
        };
        hints.push(hint);
        cursor = end;
    }
    if cursor != source.len() {
        return Err(rejected_reading("source_length"));
    }
    Ok(hints)
}

#[derive(Deserialize)]
struct EnglishResponse {
    resultat: Vec<EnglishReadResult>,
}
#[derive(Deserialize)]
struct EnglishReadResult {
    ortho: String,
    mots: Vec<EnglishReadWord>,
}
#[derive(Deserialize)]
struct EnglishReadWord {
    forme: String,
    debut: usize,
    fin: usize,
    jonction: String,
    analyse: EnglishReadAnalysis,
}
#[derive(Deserialize)]
struct EnglishReadAnalysis {
    upos: String,
    confiance: f64,
    #[serde(default)]
    traits: HashMap<String, String>,
}

#[derive(Deserialize)]
struct StatusEnvelope {
    resultat: StatusBody,
}
#[derive(Deserialize)]
struct StatusBody {
    version: String,
    services: HashMap<String, serde_json::Value>,
    #[serde(default)]
    remise_a_zero: Option<String>,
}
#[derive(Clone, Deserialize)]
struct ApiService {
    etat: String,
    unite: String,
    max_par_requete: u64,
    quota_par_jour_et_par_ip: u64,
    #[serde(default)]
    max_par_requete_unite: Option<String>,
}

fn advertised_services(values: &HashMap<String, serde_json::Value>) -> Vec<LecturaServiceLimit> {
    [
        "lexique",
        "lire",
        "ecrire",
        "corriger",
        "traduction",
        "synthese",
        "reconnaissance",
    ]
    .into_iter()
    .filter_map(|name| {
        let service: ApiService = serde_json::from_value(values.get(name)?.clone()).ok()?;
        let valid_unit = |unit: &str| matches!(unit, "requetes" | "caracteres" | "secondes");
        if !matches!(service.etat.as_str(), "ouvert" | "ferme" | "fermé")
            || !valid_unit(&service.unite)
            || service.max_par_requete == 0
            || service.quota_par_jour_et_par_ip == 0
            || service
                .max_par_requete_unite
                .as_deref()
                .is_some_and(|unit| !valid_unit(unit))
        {
            return None;
        }
        Some(LecturaServiceLimit {
            name: name.into(),
            state: service.etat,
            unit: service.unite,
            max_per_request: service.max_par_requete,
            max_per_request_unit: service.max_par_requete_unite,
            daily_quota_per_ip: service.quota_par_jour_et_par_ip,
        })
    })
    .collect()
}

fn retry_after(response: &reqwest::blocking::Response) -> Option<u64> {
    response
        .headers()
        .get(reqwest::header::RETRY_AFTER)?
        .to_str()
        .ok()?
        .parse::<u64>()
        .ok()
}

fn read_bounded(response: reqwest::blocking::Response) -> Result<Vec<u8>, Failure> {
    if response
        .content_length()
        .is_some_and(|length| length > MAX_RESPONSE_BYTES)
    {
        return Err(Failure::InvalidResponse);
    }
    let mut bytes = Vec::new();
    response
        .take(MAX_RESPONSE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Failure::Network)?;
    if bytes.len() as u64 > MAX_RESPONSE_BYTES {
        return Err(Failure::InvalidResponse);
    }
    Ok(bytes)
}

fn alignment_chars(text: &str) -> Vec<char> {
    text.chars()
        .flat_map(|ch| match ch {
            '\u{2018}' | '\u{2019}' | '\u{02bc}' => vec!['\''],
            other => other.to_lowercase().collect(),
        })
        .collect()
}

pub(crate) fn spelling_liaison(token: &str) -> Option<Label> {
    if token.eq_ignore_ascii_case("et") {
        return None;
    }
    let last_letter = token
        .chars()
        .rev()
        .find(|character| character.is_alphabetic())?
        .to_lowercase()
        .next()?;
    match last_letter {
        's' | 'x' | 'z' => Some(Label::Lz),
        't' | 'd' => Some(Label::Lt),
        'n' => Some(Label::Ln),
        'r' => Some(Label::Lr),
        'p' => Some(Label::Lp),
        _ => None,
    }
}

fn liaison_label(phone: Option<&str>, source_word: &str) -> Result<Label, Failure> {
    let phone = phone.ok_or(Failure::InvalidResponse)?.trim_end_matches('‿');
    let consonant = phone.rsplit('.').next().ok_or(Failure::InvalidResponse)?;
    let label = match consonant {
        "z" => Label::Lz,
        "t" => Label::Lt,
        "n" => Label::Ln,
        "r" | "ʁ" => Label::Lr,
        "p" => Label::Lp,
        _ => return Err(Failure::InvalidResponse),
    };
    if spelling_liaison(source_word) == Some(label) {
        Ok(label)
    } else {
        Err(Failure::InvalidResponse)
    }
}

fn validate_alignment(
    phrase: &str,
    tokens: &[String],
    response: Response,
) -> Result<Vec<Label>, Failure> {
    if response.resultat.len() != 1 {
        return Err(Failure::InvalidResponse);
    }
    let words = response.resultat.into_iter().next().unwrap().mots;
    let source: Vec<char> = phrase.chars().collect();
    // The provider can split elisions and clitics, or combine a fixed
    // expression. Consume its spans in source order without moving any word
    // boundary in Verse. A covered internal space has no separate label.
    let mut ends = tokens.iter().scan(0usize, |start, token| {
        let end = *start + token.chars().count();
        *start = end + 1;
        Some(end)
    });
    let mut token_end = ends.next().ok_or(Failure::InvalidResponse)?;
    let mut result = Vec::with_capacity(tokens.len());
    let mut cursor = 0usize;
    for word in &words {
        if word.debut != cursor || word.fin <= cursor || word.fin > source.len() {
            return Err(Failure::InvalidResponse);
        }
        let span = &source[word.debut..word.fin];
        let source_form: String = span.iter().collect();
        if span[0] == ' '
            || span[span.len() - 1] == ' '
            || french_alignment_chars(&source_form) != french_alignment_chars(&word.forme)
        {
            return Err(Failure::InvalidResponse);
        }
        while token_end < word.fin {
            result.push(Label::Unspecified);
            token_end = ends.next().ok_or(Failure::InvalidResponse)?;
        }
        cursor = word.fin;
        if cursor < token_end {
            validate_internal_join(word, &source, &source_form)?;
            continue;
        }
        let label = match word.jonction.as_str() {
            "espace" => Label::None,
            "enchainement" if cursor < source.len() => Label::None,
            "liaison" if cursor < source.len() => {
                let token = tokens.get(result.len()).ok_or(Failure::InvalidResponse)?;
                liaison_label(word.phone.as_deref(), token)?
            }
            _ => return Err(Failure::InvalidResponse),
        };
        result.push(label);
        if let Some(end) = ends.next() {
            if source.get(cursor) != Some(&' ') {
                return Err(Failure::InvalidResponse);
            }
            token_end = end;
            cursor += 1;
        }
    }
    if result.len() != tokens.len() || cursor != source.len() {
        return Err(Failure::InvalidResponse);
    }
    Ok(result)
}

fn french_alignment_chars(text: &str) -> Vec<char> {
    alignment_chars(text)
        .into_iter()
        .map(|ch| match ch {
            '‐' | '‑' => '-',
            other => other,
        })
        .collect()
}

fn validate_internal_join(word: &ReadWord, source: &[char], form: &str) -> Result<(), Failure> {
    let before = source[word.fin - 1];
    let after = source[word.fin];
    match word.jonction.as_str() {
        "elision" if matches!(before, '\'' | '‘' | '’' | 'ʼ') => Ok(()),
        "espace" if "-‐‑‒–—".contains(before) => Ok(()),
        "clitique" | "enchainement" if "-‐‑".contains(after) => Ok(()),
        "liaison" if "-‐‑".contains(after) => {
            liaison_label(word.phone.as_deref(), form).map(|_| ())
        }
        _ => Err(Failure::InvalidResponse),
    }
}

fn validate_english_analysis(analysis: EnglishReadAnalysis) -> Result<EnglishEvidence, Failure> {
    if !analysis.confiance.is_finite()
        || !(0.0..=1.0).contains(&analysis.confiance)
        || analysis
            .traits
            .iter()
            .any(|(name, value)| name.trim().is_empty() || value.trim().is_empty())
    {
        return Err(Failure::InvalidResponse);
    }
    let part_of_speech = match analysis.upos.as_str() {
        "ADJ" => EnglishPartOfSpeech::Adjective,
        "ADV" => EnglishPartOfSpeech::Adverb,
        "NOUN" => EnglishPartOfSpeech::Noun,
        "VERB" => EnglishPartOfSpeech::Verb,
        "ADP" | "AUX" | "CCONJ" | "DET" | "INTJ" | "NUM" | "PART" | "PRON" | "PROPN" | "PUNCT"
        | "SCONJ" | "SYM" | "X" => EnglishPartOfSpeech::Other,
        _ => return Err(Failure::InvalidResponse),
    };
    // A minority-confidence tag cannot decide a dictionary variant.
    if analysis.confiance <= 0.5 {
        return Ok(EnglishEvidence {
            part_of_speech: EnglishPartOfSpeech::Other,
            tense: None,
        });
    }
    let tense = match analysis.traits.get("Tense").map(String::as_str) {
        Some("Past") => Some(EnglishTense::Past),
        Some("Pres" | "Present") => Some(EnglishTense::Present),
        _ => None,
    };
    Ok(EnglishEvidence {
        part_of_speech,
        tense,
    })
}

fn validate_english_alignment(
    phrase: &str,
    tokens: &[String],
    response: EnglishResponse,
) -> Result<Vec<EnglishEvidence>, Failure> {
    if response.resultat.len() != 1 {
        return Err(Failure::InvalidResponse);
    }
    let result = response.resultat.into_iter().next().unwrap();
    if result.mots.len() != tokens.len()
        || alignment_chars(&result.ortho) != alignment_chars(phrase)
    {
        return Err(Failure::InvalidResponse);
    }

    let source: Vec<char> = phrase.chars().collect();
    let mut cursor = 0usize;
    let mut evidence = Vec::with_capacity(tokens.len());
    for (index, (token, word)) in tokens.iter().zip(result.mots).enumerate() {
        if index > 0 {
            if source.get(cursor) != Some(&' ') {
                return Err(Failure::InvalidResponse);
            }
            cursor = cursor.checked_add(1).ok_or(Failure::InvalidResponse)?;
        }
        let start = cursor;
        let end = start
            .checked_add(token.chars().count())
            .ok_or(Failure::InvalidResponse)?;
        if word.debut != start || word.fin != end || word.jonction != "espace" {
            return Err(Failure::InvalidResponse);
        }
        let source_form = source.get(start..end).ok_or(Failure::InvalidResponse)?;
        if alignment_chars(&source_form.iter().collect::<String>()) != alignment_chars(token)
            || alignment_chars(&word.forme) != alignment_chars(token)
        {
            return Err(Failure::InvalidResponse);
        }
        evidence.push(validate_english_analysis(word.analyse)?);
        cursor = end;
    }
    if cursor != source.len() {
        return Err(Failure::InvalidResponse);
    }
    Ok(evidence)
}

impl LiaisonPredictor for Client {
    fn cached_pronunciations(
        &self,
        tokens: &[String],
        language: &'static str,
    ) -> Option<Result<Vec<String>, Failure>> {
        // Match token boundaries as well as spelling. Never let a malformed
        // single token containing spaces borrow another phrase's hints.
        if tokens.iter().any(|token| token.contains(' ')) {
            return None;
        }
        self.cached(&tokens.join(" "), language)
            .map(|value| value.hints)
    }
    fn clear_response_cache(&self) {
        if let Ok(mut cache) = self.responses.lock() {
            cache.clear();
        }
    }
    fn character_limit(&self) -> usize {
        self.max_characters
    }
    fn supports_pronunciations(&self) -> bool {
        true
    }
    fn predict_pronunciations(
        &self,
        tokens: &[String],
        language: &'static str,
    ) -> Result<Vec<String>, Failure> {
        self.pronunciations(tokens, language, None)
    }
    fn predict_pronunciations_with_timeout(
        &self,
        tokens: &[String],
        language: &'static str,
        timeout: Duration,
    ) -> Result<Vec<String>, Failure> {
        self.pronunciations(tokens, language, Some(timeout))
    }
    fn predict(&self, tokens: &[String]) -> Result<Vec<Label>, Failure> {
        self.lookup(tokens, None)
    }
    fn predict_with_timeout(
        &self,
        tokens: &[String],
        timeout: Duration,
    ) -> Result<Vec<Label>, Failure> {
        self.lookup(tokens, Some(timeout))
    }
    fn predict_english(&self, tokens: &[String]) -> Result<Vec<EnglishEvidence>, Failure> {
        self.lookup_english(tokens, None)
    }
    fn predict_english_with_timeout(
        &self,
        tokens: &[String],
        timeout: Duration,
    ) -> Result<Vec<EnglishEvidence>, Failure> {
        self.lookup_english(tokens, Some(timeout))
    }
}
impl Client {
    fn pronunciations(
        &self,
        tokens: &[String],
        language: &'static str,
        timeout: Option<Duration>,
    ) -> Result<Vec<String>, Failure> {
        if !matches!(language, "fr" | "en")
            || tokens.is_empty()
            || tokens.len() > MAX_TOKENS
            || tokens.iter().any(|token| {
                token.is_empty()
                    || !token.chars().any(char::is_alphabetic)
                    || !token
                        .chars()
                        .all(|ch| ch.is_alphabetic() || "'’ʼ-‐‑".contains(ch))
            })
        {
            return Err(Failure::Limit);
        }
        let result = self.readings(tokens, language, timeout)?.hints;
        #[cfg(test)]
        if result.is_err() {
            test_metrics::record("pronunciation_validation_failure");
        }
        result
    }
    fn lookup(&self, tokens: &[String], timeout: Option<Duration>) -> Result<Vec<Label>, Failure> {
        if tokens.len() < 2
            || tokens.len() > MAX_TOKENS
            || tokens.iter().any(|token| {
                token.trim() != token
                    || token.is_empty()
                    || !token.chars().any(char::is_alphabetic)
                    || !token
                        .chars()
                        .all(|ch| ch.is_alphabetic() || "'’ʼ-‐‑‒–—".contains(ch))
            })
        {
            return Err(Failure::Limit);
        }
        let result = self.readings(tokens, "fr", timeout)?.labels;
        #[cfg(test)]
        if result.is_err() {
            test_metrics::record("liaison_alignment_failure");
        }
        result
    }

    fn lookup_english(
        &self,
        tokens: &[String],
        timeout: Option<Duration>,
    ) -> Result<Vec<EnglishEvidence>, Failure> {
        if tokens.len() < 2
            || tokens.len() > MAX_ENGLISH_CONTEXT_TOKENS
            || tokens.iter().any(|token| {
                token.trim() != token
                    || token.is_empty()
                    || !token.chars().any(char::is_alphabetic)
                    || !token
                        .chars()
                        .all(|ch| ch.is_alphabetic() || "'’".contains(ch))
            })
        {
            return Err(Failure::Limit);
        }
        let phrase = tokens.join(" ");
        if phrase.chars().count() > MAX_ENGLISH_CONTEXT_CHARACTERS {
            return Err(Failure::Limit);
        }
        self.readings(tokens, "en", timeout)?.grammar
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::{
        io::Write,
        net::{TcpListener, TcpStream},
        sync::{
            atomic::{AtomicUsize, Ordering},
            mpsc, Arc,
        },
        thread,
    };

    #[test]
    fn pronunciation_alignment_and_liaison_are_strict() {
        let tokens = vec!["Les".to_owned(), "amis".to_owned()];
        let response = || {
            serde_json::from_value::<Response>(serde_json::json!({
                "resultat": [{"mots": [
                    {"forme":"Les","debut":0,"fin":3,"jonction":"liaison","phone":"le.z‿"},
                    {"forme":"amis","debut":4,"fin":8,"jonction":"espace","phone":"a.mi"}
                ]}]
            }))
            .unwrap()
        };
        assert_eq!(
            validate_pronunciations("Les amis", &tokens, "fr", response()).unwrap(),
            vec!["fr/l fr/eh", "fr/ah fr/m fr/ih"]
        );
        let mut bad = response();
        bad.resultat[0].mots[1].debut = 3;
        assert_eq!(
            validate_pronunciations("Les amis", &tokens, "fr", bad),
            Err(Failure::InvalidResponse)
        );
        for right in ["chats", "héros"] {
            let phrase = format!("Les {right}");
            let words = vec!["Les".into(), right.into()];
            let mut bad = response();
            bad.resultat[0].mots[1].forme = right.into();
            bad.resultat[0].mots[1].fin = phrase.chars().count();
            assert_eq!(
                validate_pronunciations(&phrase, &words, "fr", bad),
                Err(Failure::InvalidResponse)
            );
        }
        let mut bad = response();
        bad.resultat[0].mots[0].phone = Some("le.t‿".into());
        assert_eq!(
            validate_pronunciations("Les amis", &tokens, "fr", bad),
            Err(Failure::InvalidResponse)
        );
    }

    #[test]
    fn english_pronunciation_prefers_word_phone() {
        let tokens = vec!["children".to_owned()];
        let response = serde_json::from_value::<Response>(serde_json::json!({
            "resultat": [{"mots": [
                {"forme":"children","debut":0,"fin":8,"jonction":"enchainement",
                 "phone":"ˈtʃɪl.dɹə.n", "phone_mot":"ˈtʃɪl.dɹən"}
            ]}]
        }))
        .unwrap();
        assert_eq!(
            validate_pronunciations("children", &tokens, "en", response).unwrap(),
            vec!["en/ch en/ih en/l en/d en/r en/ah en/n"]
        );
    }

    #[derive(Default)]
    pub(crate) struct UsageCounts {
        status: AtomicUsize,
        pub(crate) lire: AtomicUsize,
        characters: AtomicUsize,
    }
    impl UsageObserver for UsageCounts {
        fn status_request_submitted(&self, _utc_day: i64) {
            self.status.fetch_add(1, Ordering::Relaxed);
        }
        fn lire_request_submitted(&self, character_count: u64, _utc_day: i64) {
            self.lire.fetch_add(1, Ordering::Relaxed);
            self.characters
                .fetch_add(character_count as usize, Ordering::Relaxed);
        }
    }

    fn read_request(socket: &mut TcpStream) -> String {
        socket
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let mut bytes = Vec::new();
        let mut buffer = [0; 1024];
        loop {
            let n = socket.read(&mut buffer).unwrap();
            assert!(n > 0);
            bytes.extend_from_slice(&buffer[..n]);
            let text = String::from_utf8_lossy(&bytes);
            if let Some((headers, body)) = text.split_once("\r\n\r\n") {
                let length: usize = headers
                    .lines()
                    .find_map(|line| {
                        line.to_ascii_lowercase()
                            .strip_prefix("content-length: ")
                            .map(str::to_owned)
                    })
                    .and_then(|length| length.parse().ok())
                    .unwrap_or_default();
                if body.len() >= length {
                    break;
                }
            }
        }
        String::from_utf8(bytes).unwrap()
    }

    fn server(
        path: &str,
        status: &str,
        headers: &str,
        body: &str,
        delay: Duration,
    ) -> (String, mpsc::Receiver<String>, thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let redirect = if status.starts_with("302") {
            "Location: http://127.0.0.1:1/redirect\r\n"
        } else {
            ""
        };
        let reply = format!(
            "HTTP/1.1 {status}\r\n{redirect}{headers}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let (tx, rx) = mpsc::channel();
        let worker = thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            tx.send(read_request(&mut socket)).unwrap();
            thread::sleep(delay);
            let _ = socket.write_all(reply.as_bytes());
        });
        (format!("{origin}{path}"), rx, worker)
    }

    pub(crate) fn response_sequence_server(
        bodies: Vec<String>,
    ) -> (String, mpsc::Receiver<String>, thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let (tx, rx) = mpsc::channel();
        let worker = thread::spawn(move || {
            for body in bodies {
                let (mut socket, _) = listener.accept().unwrap();
                tx.send(read_request(&mut socket)).unwrap();
                let reply = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                socket.write_all(reply.as_bytes()).unwrap();
            }
        });
        (origin, rx, worker)
    }

    fn status_body(version: &str) -> String {
        r#"{"resultat":{"version":"v1","services":{"lexique":{"etat":"ouvert","unite":"requetes","max_par_requete":1,"quota_par_jour_et_par_ip":3000},"lire":{"etat":"ouvert","unite":"caracteres","max_par_requete":2000,"quota_par_jour_et_par_ip":200000},"ecrire":{"etat":"ouvert","unite":"caracteres","max_par_requete":2000,"quota_par_jour_et_par_ip":100000},"corriger":{"etat":"ouvert","unite":"caracteres","max_par_requete":1000,"quota_par_jour_et_par_ip":20000},"traduction":{"etat":"ouvert","unite":"caracteres","max_par_requete":2000,"quota_par_jour_et_par_ip":50000},"synthese":{"etat":"ouvert","unite":"secondes","max_par_requete":300,"quota_par_jour_et_par_ip":300,"max_par_requete_unite":"caracteres"},"reconnaissance":{"etat":"ouvert","unite":"secondes","max_par_requete":60,"quota_par_jour_et_par_ip":600}},"remise_a_zero":"chaque jour à minuit UTC"}}"#
            .replacen("\"version\":\"v1\"", &format!("\"version\":\"{version}\""), 1)
    }

    fn tokens() -> Vec<String> {
        vec!["on".into(), "entend".into()]
    }

    #[test]
    fn v1_request_uses_text_and_language_and_only_aligned_local_labels() {
        let body = r#"{"resultat":[{"ortho":"on entend","phone":"IGNORED","mots":[{"forme":"on","debut":0,"fin":2,"jonction":"liaison","phone":"ɔ̃.n‿"},{"forme":"entend","debut":3,"fin":9,"jonction":"espace","phone":"IGNORED"}]}]}"#;
        let (endpoint, request, worker) = server("/v1/lire", "200 OK", "", body, Duration::ZERO);
        let mut client = Client::new(
            &endpoint[..endpoint.len() - "/v1/lire".len()],
            Duration::from_secs(1),
        );
        let usage = Arc::new(UsageCounts::default());
        client.set_usage_observer(usage.clone());
        let result = client.predict(&tokens()).unwrap();
        assert_eq!(result, [Label::Ln, Label::None]);
        assert_eq!(usage.lire.load(Ordering::Relaxed), 1);
        assert_eq!(usage.characters.load(Ordering::Relaxed), 9);
        let request = request.recv().unwrap();
        assert!(request.starts_with("POST /v1/lire HTTP/1.1"));
        let payload: serde_json::Value =
            serde_json::from_str(request.split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(
            payload,
            serde_json::json!({"texte":"on entend", "langue":"fr"})
        );
        worker.join().unwrap();
    }

    #[test]
    fn english_request_uses_only_en_text_and_returns_narrow_pos_evidence() {
        let body = r#"{"resultat":[{"ortho":"Please close","mots":[{"forme":"Please","debut":0,"fin":6,"jonction":"espace","analyse":{"upos":"INTJ","confiance":0.92}},{"forme":"close","debut":7,"fin":12,"jonction":"espace","phone":"NEVER IMPORT","analyse":{"upos":"VERB","confiance":0.6856,"traits":{"Mood":"Imp"}}}]}]}"#;
        let (endpoint, request, worker) = server("/v1/lire", "200 OK", "", body, Duration::ZERO);
        let origin = endpoint.strip_suffix("/v1/lire").unwrap();
        let mut client = Client::new(origin, Duration::from_secs(1));
        let usage = Arc::new(UsageCounts::default());
        client.set_usage_observer(usage.clone());
        let evidence = client
            .predict_english(&["Please".into(), "close".into()])
            .unwrap();
        assert_eq!(
            evidence,
            [
                EnglishEvidence {
                    part_of_speech: EnglishPartOfSpeech::Other,
                    tense: None,
                },
                EnglishEvidence {
                    part_of_speech: EnglishPartOfSpeech::Verb,
                    tense: None,
                },
            ]
        );
        assert_eq!(usage.lire.load(Ordering::Relaxed), 1);
        assert_eq!(usage.characters.load(Ordering::Relaxed), 12);
        let request = request.recv().unwrap();
        assert!(request.starts_with("POST /v1/lire HTTP/1.1"));
        let payload: serde_json::Value =
            serde_json::from_str(request.split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(
            payload,
            serde_json::json!({"texte":"Please close", "langue":"en"})
        );
        worker.join().unwrap();
    }

    #[test]
    fn english_alignment_checks_scalar_offsets_count_and_every_analysis() {
        let tokens = vec!["Please".into(), "close".into()];
        for body in [
            r#"{"resultat":[{"ortho":"Please closes","mots":[{"forme":"Please","debut":0,"fin":6,"jonction":"espace","analyse":{"upos":"INTJ","confiance":0.9}},{"forme":"close","debut":7,"fin":12,"jonction":"espace","analyse":{"upos":"VERB","confiance":0.9}}]}]}"#,
            r#"{"resultat":[{"ortho":"Please close","mots":[{"forme":"Wrong","debut":0,"fin":6,"jonction":"espace","analyse":{"upos":"INTJ","confiance":0.9}},{"forme":"close","debut":7,"fin":12,"jonction":"espace","analyse":{"upos":"VERB","confiance":0.9}}]}]}"#,
            r#"{"resultat":[{"ortho":"Please close","mots":[{"forme":"Please","debut":0,"fin":6,"jonction":"espace","analyse":{"upos":"INTJ","confiance":0.9}}]}]}"#,
            r#"{"resultat":[{"ortho":"Please close","mots":[{"forme":"Please","debut":0,"fin":6,"jonction":"espace","analyse":{"upos":"NOT_A_UPOS","confiance":0.9}},{"forme":"close","debut":7,"fin":12,"jonction":"espace","analyse":{"upos":"VERB","confiance":0.9}}]}]}"#,
            r#"{"resultat":[{"ortho":"Please close","mots":[{"forme":"Please","debut":0,"fin":6,"jonction":"espace","analyse":{"upos":"INTJ","confiance":0.9}},{"forme":"close","debut":7,"fin":12,"jonction":"espace","analyse":{"upos":"VERB","confiance":1.1}}]}]}"#,
            r#"{"resultat":[{"ortho":"Please close","mots":[{"forme":"Please","debut":0,"fin":6,"jonction":"espace","analyse":{"upos":"INTJ","confiance":0.9}},{"forme":"close","debut":7,"fin":12,"jonction":"liaison","analyse":{"upos":"VERB","confiance":0.9}}]}]}"#,
        ] {
            let parsed: Result<EnglishResponse, _> = serde_json::from_str(body);
            let result = parsed
                .map_err(|_| Failure::InvalidResponse)
                .and_then(|response| validate_english_alignment("Please close", &tokens, response));
            assert_eq!(result, Err(Failure::InvalidResponse));
        }

        let unicode_tokens = vec!["é".into(), "close".into()];
        let byte_offsets = r#"{"resultat":[{"ortho":"é close","mots":[{"forme":"é","debut":0,"fin":2,"jonction":"espace","analyse":{"upos":"INTJ","confiance":0.9}},{"forme":"close","debut":3,"fin":8,"jonction":"espace","analyse":{"upos":"VERB","confiance":0.9}}]}]}"#;
        let response: EnglishResponse = serde_json::from_str(byte_offsets).unwrap();
        assert_eq!(
            validate_english_alignment("é close", &unicode_tokens, response),
            Err(Failure::InvalidResponse)
        );
    }

    #[test]
    fn scalar_offsets_and_apostrophe_normalization_align_exactly() {
        let tokens = vec!["l’ami".into(), "écoute".into()];
        let phrase = tokens.join(" ");
        let body = r#"{"resultat":[{"mots":[{"forme":"l'","debut":0,"fin":2,"jonction":"elision"},{"forme":"ami","debut":2,"fin":5,"jonction":"espace"},{"forme":"écoute","debut":6,"fin":12,"jonction":"espace"}]}]}"#;
        let envelope: Response = serde_json::from_str(body).unwrap();
        assert_eq!(
            validate_alignment(&phrase, &tokens, envelope).unwrap(),
            [Label::None, Label::None]
        );
    }

    #[test]
    fn french_fixed_expression_and_enchainement_keep_later_liaison_aligned() {
        let phrase = "bonne année notre ami deux amis";
        let tokens: Vec<_> = phrase.split_whitespace().map(str::to_owned).collect();
        let body = r#"{"resultat":[{"mots":[
          {"forme":"bonne année","debut":0,"fin":11,"jonction":"espace"},
          {"forme":"notre","debut":12,"fin":17,"jonction":"enchainement","phone":"ignored"},
          {"forme":"ami","debut":18,"fin":21,"jonction":"espace"},
          {"forme":"deux","debut":22,"fin":26,"jonction":"liaison","phone":"dø.z‿"},
          {"forme":"amis","debut":27,"fin":31,"jonction":"espace"}
        ]}]}"#;
        let align =
            |body: &str| validate_alignment(phrase, &tokens, serde_json::from_str(body).unwrap());
        assert_eq!(
            align(body).unwrap(),
            [
                Label::Unspecified,
                Label::None,
                Label::None,
                Label::None,
                Label::Lz,
                Label::None
            ],
        );
        for malformed in [
            body.replace("bonne année", "bonne annee"),
            body.replace("\"fin\":11", "\"fin\":12"),
            body.replace("\"debut\":12", "\"debut\":11"),
            body.replace("enchainement", "unknown"),
        ] {
            assert_eq!(align(&malformed), Err(Failure::InvalidResponse));
        }
    }

    #[test]
    fn french_internal_clitic_stays_on_its_word_and_rhotic_liaison_is_local() {
        let phrase = "qu’est-ce vient‑il ici premier ami";
        let tokens: Vec<_> = phrase.split_whitespace().map(str::to_owned).collect();
        let body = r#"{"resultat":[{"mots":[
          {"forme":"qu'","debut":0,"fin":3,"jonction":"elision"},
          {"forme":"est","debut":3,"fin":6,"jonction":"clitique"},
          {"forme":"-ce","debut":6,"fin":9,"jonction":"espace"},
          {"forme":"vient","debut":10,"fin":15,"jonction":"liaison","phone":"vjɛ̃.t‿"},
          {"forme":"-il","debut":15,"fin":18,"jonction":"enchainement"},
          {"forme":"ici","debut":19,"fin":22,"jonction":"espace"},
          {"forme":"premier","debut":23,"fin":30,"jonction":"liaison","phone":"pʁə.mje.ʁ‿"},
          {"forme":"ami","debut":31,"fin":34,"jonction":"espace"}
        ]}]}"#;
        let align =
            |body: &str| validate_alignment(phrase, &tokens, serde_json::from_str(body).unwrap());
        assert_eq!(
            align(body).unwrap(),
            [
                Label::None,
                Label::None,
                Label::None,
                Label::Lr,
                Label::None
            ],
        );
        assert_eq!(
            align(&body.replace("vjɛ̃.t‿", "vjɛ̃.z‿")),
            Err(Failure::InvalidResponse)
        );
        assert_eq!(
            align(&body.replace("enchainement", "clitique")),
            Err(Failure::InvalidResponse)
        );
    }

    #[test]
    fn liaison_consonants_are_narrowly_decoded_and_unknown_shapes_fail_closed() {
        for body in [
            "not JSON PRIVATE LYRIC",
            r#"{"resultat":[{"mots":[{"forme":"on","debut":1,"fin":3,"jonction":"liaison"},{"forme":"entend","debut":3,"fin":9,"jonction":"espace"}]}]}"#,
            r#"{"resultat":[{"mots":[{"forme":"two","debut":0,"fin":2,"jonction":"liaison"},{"forme":"entend","debut":3,"fin":9,"jonction":"espace"}]}]}"#,
            r#"{"resultat":[{"mots":[{"forme":"on","debut":0,"fin":2,"jonction":"unknown"},{"forme":"entend","debut":3,"fin":9,"jonction":"espace"}]}]}"#,
            r#"{"resultat":[{"mots":[{"forme":"on","debut":0,"fin":2,"jonction":"liaison"}]}]}"#,
            r#"{"resultat":[{"mots":[{"forme":"on","debut":0,"fin":2,"jonction":"liaison","phone":"ɔ̃.z‿"},{"forme":"entend","debut":3,"fin":9,"jonction":"espace"}]}]}"#,
            r#"{"resultat":[{"mots":[{"forme":"on","debut":0,"fin":2,"jonction":"liaison","phone":"ɔ̃.g‿"},{"forme":"entend","debut":3,"fin":9,"jonction":"espace"}]}]}"#,
        ] {
            let envelope = serde_json::from_str(body).unwrap_or(Response { resultat: vec![] });
            assert_eq!(
                validate_alignment("on entend", &tokens(), envelope),
                Err(Failure::InvalidResponse)
            );
        }
    }

    #[test]
    fn a_final_phrase_word_cannot_claim_a_liaison_without_a_receiver() {
        let body = r#"{"resultat":[{"mots":[{"forme":"on","debut":0,"fin":2,"jonction":"espace"},{"forme":"entend","debut":3,"fin":9,"jonction":"liaison","phone":"d‿"}]}]}"#;
        let response: Response = serde_json::from_str(body).unwrap();
        assert_eq!(
            validate_alignment("on entend", &tokens(), response),
            Err(Failure::InvalidResponse)
        );
    }

    #[test]
    fn et_un_conjunction_boundary_rejects_an_injected_t_liaison() {
        let tokens = vec!["et".into(), "un".into()];
        let body = r#"{"resultat":[{"mots":[{"forme":"et","debut":0,"fin":2,"jonction":"liaison","phone":"e.t‿"},{"forme":"un","debut":3,"fin":5,"jonction":"espace"}]}]}"#;
        let response: Response = serde_json::from_str(body).unwrap();
        assert_eq!(
            validate_alignment("et un", &tokens, response),
            Err(Failure::InvalidResponse)
        );
    }

    #[test]
    fn status_is_get_without_bearer_and_validates_only_known_v1_contract() {
        let body = r#"{"resultat":{"version":"v1","services":{"lexique":{"etat":"ouvert","unite":"requetes","max_par_requete":1,"quota_par_jour_et_par_ip":3000},"lire":{"etat":"ouvert","unite":"caracteres","max_par_requete":2000,"quota_par_jour_et_par_ip":200000},"ecrire":{"etat":"ouvert","unite":"caracteres","max_par_requete":2000,"quota_par_jour_et_par_ip":100000},"corriger":{"etat":"ouvert","unite":"caracteres","max_par_requete":1000,"quota_par_jour_et_par_ip":20000},"traduction":{"etat":"ouvert","unite":"caracteres","max_par_requete":2000,"quota_par_jour_et_par_ip":50000},"synthese":{"etat":"ouvert","unite":"secondes","max_par_requete":300,"quota_par_jour_et_par_ip":300,"max_par_requete_unite":"caracteres"},"reconnaissance":{"etat":"ouvert","unite":"secondes","max_par_requete":60,"quota_par_jour_et_par_ip":600}},"remise_a_zero":"chaque jour à minuit UTC"}}"#;
        let (endpoint, request, worker) = server("/v1", "200 OK", "", body, Duration::ZERO);
        let origin = endpoint.strip_suffix("/v1").unwrap();
        let mut client = Client::new(origin, Duration::from_secs(1));
        let usage = Arc::new(UsageCounts::default());
        client.set_usage_observer(usage.clone());
        let status = client.status().unwrap();
        assert_eq!(usage.status.load(Ordering::Relaxed), 1);
        assert_eq!(status.validated_versions, ["v1"]);
        assert_eq!(status.max_characters_per_request, Some(2000));
        assert_eq!(status.services.len(), 7);
        assert_eq!(
            status
                .services
                .iter()
                .find(|service| service.name == "synthese")
                .unwrap()
                .max_per_request_unit
                .as_deref(),
            Some("caracteres")
        );
        let request = request.recv().unwrap();
        assert!(request.starts_with("GET /v1 HTTP/1.1"));
        assert!(!request.to_ascii_lowercase().contains("authorization:"));
        worker.join().unwrap();
    }

    #[test]
    fn unknown_status_version_disables_analysis_without_posting() {
        let body = status_body("v2");
        let (endpoint, request, worker) = server("/v1", "200 OK", "", &body, Duration::ZERO);
        let origin = endpoint.strip_suffix("/v1").unwrap();
        let status = Client::new(origin, Duration::from_secs(1))
            .status()
            .unwrap();
        assert_eq!(status.state, "unvalidated");
        assert_eq!(status.version.as_deref(), Some("v2"));
        assert!(status.validated_versions.is_empty());
        assert_eq!(status.max_characters_per_request, None);
        assert!(request.recv().unwrap().starts_with("GET /v1 HTTP/1.1"));
        worker.join().unwrap();

        let mut analysis = Client::production(
            status
                .validated_versions
                .iter()
                .any(|version| version == "v1"),
            status.max_characters_per_request,
        );
        analysis.read_endpoint = format!("{origin}/v1/lire");
        assert_eq!(
            analysis.predict(&["tes".into(), "yeux".into()]),
            Err(Failure::Unavailable)
        );
    }

    #[test]
    fn usage_omits_preconnect_failures_but_counts_possible_timeout_sends() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        drop(listener);
        let mut client = Client::new(&origin, Duration::from_millis(100));
        let usage = Arc::new(UsageCounts::default());
        client.set_usage_observer(usage.clone());
        assert!(client.predict(&tokens()).is_err());
        assert_eq!(usage.lire.load(Ordering::Relaxed), 0);

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let (tx, request) = mpsc::channel();
        let (release, wait_for_release) = mpsc::channel();
        let worker = thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            tx.send(read_request(&mut socket)).unwrap();
            let _ = wait_for_release.recv_timeout(Duration::from_secs(5));
            let _ = socket
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        });
        let mut client = Client::new(&origin, Duration::from_secs(1));
        let usage = Arc::new(UsageCounts::default());
        client.set_usage_observer(usage.clone());
        assert_eq!(
            client.predict_with_timeout(&tokens(), Duration::from_millis(250)),
            Err(Failure::Timeout)
        );
        assert!(request.recv_timeout(Duration::from_secs(1)).is_ok());
        assert_eq!(usage.lire.load(Ordering::Relaxed), 1);
        assert_eq!(usage.characters.load(Ordering::Relaxed), 9);
        release.send(()).unwrap();
        worker.join().unwrap();
    }

    #[test]
    fn status_rejects_a_read_limit_whose_explicit_unit_contradicts_caracters() {
        let body = r#"{"resultat":{"version":"v1","services":{"lire":{"etat":"ouvert","unite":"caracteres","max_par_requete":2000,"quota_par_jour_et_par_ip":200000,"max_par_requete_unite":"secondes"}}}}"#;
        let (endpoint, request, worker) = server("/v1", "200 OK", "", body, Duration::ZERO);
        let client = Client::new(
            endpoint.strip_suffix("/v1").unwrap(),
            Duration::from_secs(1),
        );
        assert_eq!(client.status().unwrap().state, "unvalidated");
        assert!(request.recv().unwrap().starts_with("GET /v1 HTTP/1.1"));
        worker.join().unwrap();
    }

    #[test]
    fn throttled_client_blocks_following_batch_without_submitting_more_text() {
        let (endpoint, request, worker) = server(
            "/v1/lire",
            "429 Too Many Requests",
            "Retry-After: 30\r\n",
            "private",
            Duration::ZERO,
        );
        let gate = traffic::Gate::default();
        let usage = Arc::new(UsageCounts::default());
        for _ in 0..2 {
            let mut client = Client::loopback(endpoint.strip_suffix("/v1/lire").unwrap());
            client.traffic = Some(gate.clone());
            client.set_usage_observer(usage.clone());
            let batch = BudgetedPredictor::new(&client, Duration::from_secs(8));
            assert_eq!(batch.predict(&tokens()).unwrap_err().http_status, Some(429));
        }
        worker.join().unwrap();
        assert_eq!(request.iter().count(), 1);
        assert_eq!(usage.lire.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn exact_english_reading_is_reused_but_never_shared_with_french() {
        let english = r#"{"resultat":[{"ortho":"love","mots":[{"forme":"love","debut":0,"fin":4,"jonction":"espace","phone_mot":"lʌv"}]}]}"#;
        let french = english.replace("phone_mot", "phone").replace("lʌv", "lov");
        let (origin, requests, worker) = response_sequence_server(vec![english.to_owned(), french]);
        let client = Client::loopback(&origin);
        for _ in 0..2 {
            assert_eq!(
                client
                    .predict_pronunciations(&["love".into()], "en")
                    .unwrap(),
                ["en/l en/ah en/v"]
            );
        }
        assert_eq!(
            client
                .predict_pronunciations(&["love".into()], "fr")
                .unwrap(),
            ["fr/l fr/oh fr/v"]
        );
        worker.join().unwrap();
        assert_eq!(requests.iter().count(), 2);
    }

    #[test]
    fn cached_readings_survive_network_exhaustion_but_not_file_change() {
        let body = r#"{"resultat":[{"mots":[{"forme":"love","debut":0,"fin":4,"jonction":"espace","phone_mot":"lʌv"}]}]}"#;
        let (origin, requests, worker) = response_sequence_server(vec![body.into()]);
        let client = Client::loopback(&origin);
        let batch = BudgetedPredictor::new(&client, Duration::from_secs(8));
        let words = ["love".into()];
        let first = batch.predict_pronunciations(&words, "en").unwrap();
        batch.budget.lock().unwrap().remaining = Duration::ZERO;
        assert_eq!(batch.predict_pronunciations(&words, "en").unwrap(), first);
        assert_eq!(
            batch.predict_pronunciations(&words, "fr"),
            Err(Failure::BUDGET_EXHAUSTED)
        );
        batch.clear_french_phrases();
        assert!(batch.predict_pronunciations(&words, "en").is_err());
        worker.join().unwrap();
        assert_eq!(requests.iter().count(), 1);
    }

    #[test]
    fn errors_keep_only_status_and_server_retry_after() {
        let (endpoint, request, worker) = server(
            "/v1/lire",
            "429 Too Many Requests",
            "Retry-After: 12\r\n",
            "PRIVATE LYRIC RESPONSE",
            Duration::ZERO,
        );
        let origin = endpoint.strip_suffix("/v1/lire").unwrap();
        let error = Client::new(origin, Duration::from_secs(1))
            .predict(&tokens())
            .unwrap_err();
        assert_eq!(error.kind, FailureKind::Http);
        assert_eq!(error.http_status, Some(429));
        assert_eq!(error.retry_after_seconds, Some(12));
        assert!(!error.message().contains("PRIVATE"));
        assert!(error.message().contains("Retry after 12 seconds"));
        assert!(error.english_message().contains("HTTP 429"));
        assert!(error.english_message().contains("Retry after 12 seconds"));
        assert!(!error.english_message().contains("PRIVATE"));
        request.recv().unwrap();
        worker.join().unwrap();
    }

    #[test]
    fn phrase_and_response_bounds_fail_safely() {
        let client = Client::new("http://127.0.0.1:1", Duration::from_secs(1));
        assert_eq!(client.predict(&["a".into()]), Err(Failure::Limit));
        assert_eq!(
            client.predict_english(&["close".into()]),
            Err(Failure::Limit)
        );
        assert_eq!(
            client.predict_english(&vec!["word".into(); MAX_ENGLISH_CONTEXT_TOKENS + 1]),
            Err(Failure::Limit)
        );
        assert_eq!(
            client.predict(&["a".repeat(MAX_CHARACTERS + 1), "amis".into()]),
            Err(Failure::Limit)
        );
        let (endpoint, request, worker) = server(
            "/v1/lire",
            "200 OK",
            "",
            &"a".repeat(MAX_RESPONSE_BYTES as usize + 1),
            Duration::ZERO,
        );
        let origin = endpoint.strip_suffix("/v1/lire").unwrap();
        assert_eq!(
            Client::new(origin, Duration::from_secs(1)).predict(&tokens()),
            Err(Failure::InvalidResponse)
        );
        request.recv().unwrap();
        worker.join().unwrap();
    }

    #[test]
    fn invalid_alignment_keeps_the_batch_client_available_for_next_lookup() {
        let invalid = r#"{"resultat":[{"mots":[{"forme":"wrong","debut":0,"fin":2,"jonction":"liaison"},{"forme":"entend","debut":3,"fin":9,"jonction":"espace"}]}]}"#.to_owned();
        let valid = r#"{"resultat":[{"mots":[{"forme":"tes","debut":0,"fin":3,"jonction":"espace"},{"forme":"yeux","debut":4,"fin":8,"jonction":"espace"}]}]}"#.to_owned();
        let (origin, requests, worker) = response_sequence_server(vec![invalid, valid]);
        let client = Client::new(&origin, Duration::from_secs(1));
        let batch = BudgetedPredictor::new(&client, Duration::from_secs(8));
        let followup = vec!["tes".into(), "yeux".into()];
        assert_eq!(batch.predict(&tokens()), Err(Failure::InvalidResponse));
        assert_eq!(batch.predict(&followup), Ok(vec![Label::None; 2]));
        for _ in 0..2 {
            assert!(requests
                .recv()
                .unwrap()
                .starts_with("POST /v1/lire HTTP/1.1"));
        }
        worker.join().unwrap();
    }

    #[test]
    fn response_without_content_length_is_bounded_before_peer_closes() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let (tx, request) = mpsc::channel();
        let (release, wait_for_release) = mpsc::channel();
        let worker = thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            tx.send(read_request(&mut socket)).unwrap();
            socket
                .write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: keep-alive\r\n\r\n",
                )
                .unwrap();
            socket
                .write_all(&vec![b'x'; MAX_RESPONSE_BYTES as usize + 1])
                .unwrap();
            socket.flush().unwrap();
            let _ = wait_for_release.recv_timeout(Duration::from_secs(5));
        });
        let result = Client::new(&origin, Duration::from_secs(2)).predict(&tokens());
        assert_eq!(result, Err(Failure::InvalidResponse));
        assert!(request
            .recv_timeout(Duration::from_secs(1))
            .unwrap()
            .starts_with("POST /v1/lire HTTP/1.1"));
        release.send(()).unwrap();
        worker.join().unwrap();
    }

    #[test]
    fn redirects_return_http_status_without_forwarding_request() {
        let destination = TcpListener::bind("127.0.0.1:0").unwrap();
        destination.set_nonblocking(true).unwrap();
        let destination_url = format!("http://{}/v1/lire", destination.local_addr().unwrap());
        let location = format!("Location: {destination_url}\r\n");
        let (endpoint, request, worker) = server(
            "/v1/lire",
            "307 Temporary Redirect",
            &location,
            "",
            Duration::ZERO,
        );
        let origin = endpoint.strip_suffix("/v1/lire").unwrap();
        let error = Client::new(origin, Duration::from_secs(1))
            .predict(&tokens())
            .unwrap_err();
        assert!(matches!(
            destination.accept(),
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock
        ));
        assert_eq!(error.kind, FailureKind::Http);
        assert_eq!(error.http_status, Some(307));
        assert!(request
            .recv()
            .unwrap()
            .starts_with("POST /v1/lire HTTP/1.1"));
        worker.join().unwrap();
    }

    #[test]
    fn batch_budget_clamps_remaining_timeout_and_stops_after_service_failure() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        struct Capture {
            calls: AtomicUsize,
            failure: Option<Failure>,
            timeouts: Mutex<Vec<Duration>>,
        }
        impl LiaisonPredictor for Capture {
            fn predict(&self, _: &[String]) -> Result<Vec<Label>, Failure> {
                unreachable!()
            }
            fn predict_with_timeout(
                &self,
                tokens: &[String],
                timeout: Duration,
            ) -> Result<Vec<Label>, Failure> {
                self.calls.fetch_add(1, Ordering::Relaxed);
                self.timeouts.lock().unwrap().push(timeout);
                self.failure
                    .map_or_else(|| Ok(vec![Label::None; tokens.len()]), Err)
            }
        }
        let inner = Capture {
            calls: AtomicUsize::new(0),
            failure: None,
            timeouts: Mutex::new(vec![]),
        };
        let predictor = BudgetedPredictor::new(&inner, Duration::from_secs(8));
        predictor
            .budget
            .lock()
            .unwrap()
            .record(Duration::from_secs(7), &Ok::<Vec<Label>, Failure>(vec![]));
        assert!(predictor.predict(&tokens()).is_ok());
        assert_eq!(
            *inner.timeouts.lock().unwrap(),
            vec![Duration::from_secs(1)]
        );
        predictor
            .budget
            .lock()
            .unwrap()
            .record(Duration::from_secs(1), &Ok::<Vec<Label>, Failure>(vec![]));
        assert_eq!(predictor.predict(&tokens()), Ok(vec![Label::None; 2]));
        assert_eq!(
            predictor.predict(&["les".into(), "amis".into()]),
            Err(Failure::BUDGET_EXHAUSTED)
        );
        assert_eq!(inner.calls.load(Ordering::Relaxed), 1);
        for failure in [
            Failure::Unavailable,
            Failure::Timeout,
            Failure::Network,
            Failure::Http,
        ] {
            let inner = Capture {
                calls: AtomicUsize::new(0),
                failure: Some(failure),
                timeouts: Mutex::new(vec![]),
            };
            let predictor = BudgetedPredictor::new(&inner, Duration::from_secs(8));
            assert_eq!(predictor.predict(&tokens()), Err(failure));
            for _ in 0..3 {
                assert_eq!(predictor.predict(&tokens()), Err(Failure::Unavailable));
            }
            assert_eq!(inner.calls.load(Ordering::Relaxed), 1);
        }
    }

    #[test]
    fn english_and_french_share_budget_timeout_and_failure_circuit() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        struct EnglishFailure {
            calls: AtomicUsize,
            timeout: Mutex<Vec<Duration>>,
        }
        impl LiaisonPredictor for EnglishFailure {
            fn predict(&self, _: &[String]) -> Result<Vec<Label>, Failure> {
                self.calls.fetch_add(1, Ordering::Relaxed);
                Ok(vec![])
            }
            fn predict_english_with_timeout(
                &self,
                _: &[String],
                timeout: Duration,
            ) -> Result<Vec<EnglishEvidence>, Failure> {
                self.calls.fetch_add(1, Ordering::Relaxed);
                self.timeout.lock().unwrap().push(timeout);
                Err(Failure::Timeout)
            }
        }

        let inner = EnglishFailure {
            calls: AtomicUsize::new(0),
            timeout: Mutex::new(vec![]),
        };
        let predictor = BudgetedPredictor::new(&inner, Duration::from_secs(8));
        predictor
            .budget
            .lock()
            .unwrap()
            .record(Duration::from_secs(7), &Ok::<Vec<Label>, Failure>(vec![]));
        assert_eq!(
            predictor.predict_english(&["we".into(), "close".into()]),
            Err(Failure::Timeout)
        );
        assert_eq!(*inner.timeout.lock().unwrap(), vec![Duration::from_secs(1)]);
        assert_eq!(predictor.predict(&tokens()), Err(Failure::Unavailable));
        assert_eq!(inner.calls.load(Ordering::Relaxed), 1);
    }
}
