//! IPC adapters. Pronunciation and database work runs on blocking workers, never webview.
use super::{
    exchange::Package,
    feedback::{compare, Review},
    files::read_bounded,
    hash,
    memory::{DailyUsage, HistoryRecord, Memory, Scope, UsageDelta},
    source_map::Reference,
    with_snapshot, Error, Snapshot, Work,
};
use crate::{
    engine::target::{ExportTarget, PronunciationProfile},
    CommandErrorDto, FileResult,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tauri::State;

#[derive(Clone)]
struct Plan {
    signature: String,
    snapshot: Arc<Snapshot>,
}
struct LecturaRuntime {
    validated_versions: BTreeSet<String>,
    preference: String,
    available: bool,
    max_characters: Option<u64>,
}
pub struct AppState {
    pub root: PathBuf,
    plans: Mutex<HashMap<String, Plan>>,
    lectura: Mutex<LecturaRuntime>,
    usage_persistence_failed: AtomicBool,
    active: Mutex<HashMap<u64, Arc<AtomicBool>>>,
    next_operation: AtomicU64,
    retained_limit: usize,
    #[cfg(test)]
    test_lire_origin: Option<String>,
    #[cfg(test)]
    test_before_publish: Option<Arc<std::sync::Barrier>>,
    #[cfg(test)]
    test_renderer: Option<Arc<dyn crate::renderer::AudioRenderer>>,
    #[cfg(test)]
    test_liaison: Option<Arc<dyn crate::engine::lectura::LiaisonPredictor>>,
}
struct Operation {
    state: Arc<AppState>,
    id: u64,
    work: Work,
}
const PRONUNCIATION_TIMEOUT: Duration = Duration::from_secs(30);
// A sealed bundle also validates its preservation ledger and probes the
// renderer before audio starts. Keep this admission budget independent.
const BUNDLE_PREPARATION_TIMEOUT: Duration = Duration::from_secs(120);
const LECTURA_ANALYSIS_TIMEOUT: Duration = Duration::from_secs(20 * 60);
#[derive(Default)]
struct UsageAccumulator(Mutex<BTreeMap<i64, UsageDelta>>);
const USAGE_PERSISTENCE_WARNING: &str =
    "Some local usage counts could not be saved; history may be incomplete. Analysis and exports remain available.";

fn current_utc_day() -> i64 {
    let days = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        / 86_400;
    i64::try_from(days).unwrap_or(i64::MAX)
}

impl UsageAccumulator {
    fn record(&self, delta: UsageDelta) {
        self.record_on(current_utc_day(), delta);
    }

    fn record_on(&self, day: i64, delta: UsageDelta) {
        if delta == UsageDelta::default() {
            return;
        }
        if let Ok(mut days) = self.0.lock() {
            let usage = days.entry(day).or_default();
            usage.status_requests = usage.status_requests.saturating_add(delta.status_requests);
            usage.lire_requests = usage.lire_requests.saturating_add(delta.lire_requests);
            usage.lire_characters = usage.lire_characters.saturating_add(delta.lire_characters);
            usage.sources_analyzed = usage
                .sources_analyzed
                .saturating_add(delta.sources_analyzed);
            usage.retries = usage.retries.saturating_add(delta.retries);
            usage.exports = usage.exports.saturating_add(delta.exports);
        }
    }

    fn snapshot(&self) -> Vec<(i64, UsageDelta)> {
        self.0
            .lock()
            .map(|days| days.iter().map(|(day, delta)| (*day, *delta)).collect())
            .unwrap_or_default()
    }

    fn persist(&self, root: &Path) -> bool {
        let Ok(memory) = Memory::open(root) else {
            return false;
        };
        self.snapshot()
            .into_iter()
            .all(|(day, delta)| memory.record_usage_on(day, delta).is_ok())
    }
}

impl crate::engine::lectura::UsageObserver for UsageAccumulator {
    fn status_request_submitted(&self, utc_day: i64) {
        self.record_on(
            utc_day,
            UsageDelta {
                status_requests: 1,
                ..UsageDelta::default()
            },
        );
    }

    fn lire_request_submitted(&self, character_count: u64, utc_day: i64) {
        self.record_on(
            utc_day,
            UsageDelta {
                lire_requests: 1,
                lire_characters: character_count,
                ..UsageDelta::default()
            },
        );
    }
}
impl Drop for Operation {
    fn drop(&mut self) {
        if let Ok(mut active) = self.state.active.lock() {
            active.remove(&self.id);
        }
    }
}
impl AppState {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            plans: Mutex::new(HashMap::new()),
            lectura: Mutex::new(LecturaRuntime {
                validated_versions: BTreeSet::new(),
                preference: "auto".into(),
                available: false,
                max_characters: None,
            }),
            usage_persistence_failed: AtomicBool::new(false),
            active: Mutex::new(HashMap::new()),
            next_operation: AtomicU64::new(0),
            retained_limit: super::MAX_RETAINED_BYTES,
            #[cfg(test)]
            test_lire_origin: None,
            #[cfg(test)]
            test_before_publish: None,
            #[cfg(test)]
            test_renderer: None,
            #[cfg(test)]
            test_liaison: None,
        }
    }
    fn operation(self: &Arc<Self>) -> Result<Operation, Error> {
        self.operation_with_timeout(PRONUNCIATION_TIMEOUT)
    }
    fn operation_with_timeout(self: &Arc<Self>, timeout: Duration) -> Result<Operation, Error> {
        let id = self.next_operation.fetch_add(1, Ordering::Relaxed);
        let work = Work::new(timeout);
        self.active
            .lock()
            .map_err(|_| Error::new("PRONUNCIATION_STATE", "Cancellation registry unavailable"))?
            .insert(id, work.cancelled.clone());
        Ok(Operation {
            state: self.clone(),
            id,
            work,
        })
    }
    fn set_lectura_status(
        &self,
        status: &mut crate::engine::lectura::LecturaStatus,
    ) -> Result<(), Error> {
        let mut lectura = self
            .lectura
            .lock()
            .map_err(|_| Error::new("PRONUNCIATION_STATE", "Lectura state unavailable"))?;
        if status.version.is_none() && status.state == "unavailable" {
            // A failed probe does not revoke a previously validated contract.
            status.validated_versions = lectura.validated_versions.iter().cloned().collect();
        } else {
            lectura.validated_versions = status.validated_versions.iter().cloned().collect();
        }
        if lectura.preference != "auto" && !lectura.validated_versions.contains(&lectura.preference)
        {
            lectura.preference = "auto".into();
        }
        lectura.available = status.state == "available";
        lectura.max_characters = status.max_characters_per_request;
        Ok(())
    }
    #[cfg(not(test))]
    fn lectura_client_config(&self, version: &str) -> (bool, Option<u64>) {
        self.lectura
            .lock()
            .map(|lectura| {
                let max_characters = lectura.max_characters;
                let validated = lectura.available
                    && lectura.validated_versions.contains(version)
                    && (lectura.preference == "auto" || lectura.preference == version)
                    && max_characters.is_some();
                (validated, max_characters)
            })
            .unwrap_or((false, None))
    }
    fn set_lectura_preference(&self, preference: &str) -> Result<(), Error> {
        let mut lectura = self
            .lectura
            .lock()
            .map_err(|_| Error::new("PRONUNCIATION_STATE", "Lectura state unavailable"))?;
        if preference != "auto" && !lectura.validated_versions.contains(preference) {
            return Err(Error::new(
                "LECTURA_VERSION_UNVALIDATED",
                "Only Automatic and validated Lectura versions are available",
            ));
        }
        lectura.preference = preference.into();
        Ok(())
    }
    fn note_usage_persistence(&self, saved: bool) {
        if !saved {
            self.usage_persistence_failed.store(true, Ordering::Relaxed);
        }
    }
    pub fn cancel_running(&self) -> Result<(), Error> {
        for token in self
            .active
            .lock()
            .map_err(|_| Error::new("PRONUNCIATION_STATE", "Cancellation registry unavailable"))?
            .values()
        {
            token.store(true, Ordering::Relaxed);
        }
        Ok(())
    }
    fn release(&self, ids: &[String]) -> Result<(), Error> {
        let mut plans = self
            .plans
            .lock()
            .map_err(|_| Error::new("PRONUNCIATION_STATE", "Snapshot state unavailable"))?;
        for id in ids {
            plans.remove(id);
        }
        super::OBSERVED_OUTCOME.with(|s| s.replace(None));
        super::OBSERVED.with(|s| s.replace(None));
        Ok(())
    }
    fn publish_plan(
        &self,
        signature: String,
        snapshot: Snapshot,
        digest: String,
    ) -> Result<Arc<Snapshot>, Error> {
        self.publish_plan_replacing(signature, snapshot, digest, None, None)
    }
    fn publish_plan_replacing(
        &self,
        signature: String,
        mut snapshot: Snapshot,
        digest: String,
        replace_id: Option<&str>,
        source_path: Option<&Path>,
    ) -> Result<Arc<Snapshot>, Error> {
        snapshot.expected_projection_sha256 = Some(digest);
        let retained = super::OBSERVED_OUTCOME.with(|s| s.take());
        let outcome_identity = retained.as_ref().map(|r| &r.identity);
        snapshot.retained_bytes = retained.as_ref().map_or(0, |r| r.bytes);
        snapshot.sealed = true;
        snapshot.id = hash(&serde_json::to_vec(&(
            &snapshot.id,
            &snapshot.expected_projection_sha256,
            outcome_identity,
        ))?);
        snapshot.analysis_outcome = retained.map(|r| r.value);
        #[cfg(test)]
        if let Some(gate) = &self.test_before_publish {
            gate.wait();
        }
        let mut plans = self
            .plans
            .lock()
            .map_err(|_| Error::new("PRONUNCIATION_STATE", "Snapshot state unavailable"))?;
        // Recheck after acquiring the publication lock: cancellation may land
        // while a replacement waits for another plan operation.
        snapshot.work.check()?;
        if let Some(replace_id) = replace_id {
            let previous = plans.get(replace_id).ok_or_else(|| {
                Error::new(
                    "PRONUNCIATION_SNAPSHOT_STALE",
                    "The prior analysis snapshot is no longer available; analyse again",
                )
            })?;
            if previous.signature != signature
                || previous.snapshot.source_sha256 != snapshot.source_sha256
                || previous.snapshot.corrections.identity() != snapshot.corrections.identity()
            {
                return Err(Error::new(
                    "PRONUNCIATION_SNAPSHOT_STALE",
                    "Source, options or confirmed memory changed; analyse again",
                ));
            }
            let source_path = source_path.ok_or_else(|| {
                Error::new("PRONUNCIATION_STATE", "Replacement source path unavailable")
            })?;
            let source_sha256 = hash(&read_bounded(source_path, crate::MAX_INPUT_BYTES)?);
            let current_corrections = Memory::open(&self.root)?.trusted_snapshot()?;
            if source_sha256 != snapshot.source_sha256
                || current_corrections.identity() != snapshot.corrections.identity()
            {
                return Err(Error::new(
                    "PRONUNCIATION_SNAPSHOT_STALE",
                    "Source or confirmed memory changed during analysis; retry again",
                ));
            }
        }
        if let Some(existing) = plans.get(&snapshot.id) {
            let existing = existing.snapshot.clone();
            if replace_id.is_some_and(|id| id != snapshot.id) {
                plans.remove(replace_id.unwrap());
            }
            return Ok(existing);
        }
        let remaining_count = plans
            .len()
            .saturating_sub(if replace_id.is_some() { 1 } else { 0 });
        if remaining_count >= 128 {
            return Err(Error::new(
                "PRONUNCIATION_SNAPSHOT_LIMIT",
                "Release unused analyses before publishing another preview",
            ));
        }
        let retained_bytes = plans
            .iter()
            .filter(|(id, _)| replace_id != Some(id.as_str()))
            .map(|(_, plan)| plan)
            .try_fold(snapshot.retained_bytes, |bytes, plan| {
                bytes.checked_add(plan.snapshot.retained_bytes)
            });
        if retained_bytes.is_none_or(|bytes| bytes > self.retained_limit) {
            return Err(Error::new(
                "PRONUNCIATION_SNAPSHOT_LIMIT",
                "Retained analysis byte budget exceeded; release unused analyses",
            ));
        }
        snapshot.work.check()?;
        let snapshot = Arc::new(snapshot);
        if let Some(replace_id) = replace_id {
            plans.remove(replace_id);
        }
        plans.insert(
            snapshot.id.clone(),
            Plan {
                signature,
                snapshot: snapshot.clone(),
            },
        );
        Ok(snapshot)
    }
    fn signature(
        path: &str,
        language: &Option<String>,
        overrides: &Option<HashMap<String, bool>>,
        target: Option<ExportTarget>,
        profile: Option<PronunciationProfile>,
    ) -> Result<String, Error> {
        let ordered: std::collections::BTreeMap<_, _> =
            overrides.clone().unwrap_or_default().into_iter().collect();
        Ok(hash(&serde_json::to_vec(&(
            path,
            language.as_deref().unwrap_or("english"),
            ordered,
            target.unwrap_or_default(),
            profile.unwrap_or_default(),
        ))?))
    }
    fn new_plan(
        &self,
        path: &str,
        signature: String,
        corrections: Arc<super::memory::CorrectionSet>,
        work: Work,
    ) -> Result<Arc<Snapshot>, Error> {
        let data = read_bounded(Path::new(path), crate::MAX_INPUT_BYTES)?;
        let mut snapshot = Snapshot::with_corrections(hash(&data), corrections)?;
        snapshot.memory_root = Some(self.root.clone());
        snapshot.source_label = Path::new(path)
            .file_name()
            .and_then(|name| name.to_str())
            .map(str::to_owned);
        snapshot.work = work;
        snapshot.id = hash(&serde_json::to_vec(&(&signature, &snapshot.id))?);
        Ok(Arc::new(snapshot))
    }

    fn export_plan(
        &self,
        id: Option<&str>,
        path: &str,
        signature: &str,
        work: Work,
    ) -> Result<Arc<Snapshot>, Error> {
        let plans = self
            .plans
            .lock()
            .map_err(|_| Error::new("PRONUNCIATION_STATE", "Snapshot state unavailable"))?;
        let plan = id
            .and_then(|id| plans.get(id))
            .filter(|p| {
                p.signature == signature
                    && p.snapshot.sealed
                    && p.snapshot.expected_projection_sha256.is_some()
            })
            .ok_or_else(|| {
                Error::new(
                    "PRONUNCIATION_SNAPSHOT_STALE",
                    "Missing or stale analysis snapshot; analyse again",
                )
            })?;
        if hash(&read_bounded(Path::new(path), crate::MAX_INPUT_BYTES)?)
            != plan.snapshot.source_sha256
            || Memory::open(&self.root)?.trusted_snapshot()?.identity()
                != plan.snapshot.corrections.identity()
        {
            return Err(Error::new(
                "PRONUNCIATION_SNAPSHOT_STALE",
                "Source or confirmed memory changed; analyse again",
            ));
        }
        let mut snapshot = (*plan.snapshot).clone();
        snapshot.work = work;
        snapshot.sealed = true;
        Ok(Arc::new(snapshot))
    }
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn pronunciation_convert_files(
    state: State<'_, Arc<AppState>>,
    paths: Vec<String>,
    write: bool,
    out_dir: Option<String>,
    language: Option<String>,
    overrides: Option<HashMap<String, HashMap<String, bool>>>,
    export_target: Option<ExportTarget>,
    pronunciation_profile: Option<PronunciationProfile>,
    snapshot_ids: Option<HashMap<String, String>>,
    use_lectura: Option<bool>,
) -> Result<Vec<FileResult>, CommandErrorDto> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        convert_batch_mode_with_lectura(
            state,
            paths,
            write,
            out_dir,
            language,
            overrides,
            export_target,
            pronunciation_profile,
            snapshot_ids,
            false,
            use_lectura.unwrap_or(true),
        )
    })
    .await
    .map_err(|e| CommandErrorDto::new("PRONUNCIATION_WORKER", e.to_string()))?
    .map_err(CommandErrorDto::from)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn pronunciation_retry_analysis(
    state: State<'_, Arc<AppState>>,
    path: String,
    language: Option<String>,
    overrides: Option<HashMap<String, bool>>,
    export_target: Option<ExportTarget>,
    pronunciation_profile: Option<PronunciationProfile>,
    snapshot_id: String,
) -> Result<FileResult, CommandErrorDto> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let prior = HashMap::from([(path.clone(), snapshot_id)]);
        let overrides = overrides.map(|values| HashMap::from([(path.clone(), values)]));
        convert_batch_mode(
            state,
            vec![path],
            false,
            None,
            language,
            overrides,
            export_target,
            pronunciation_profile,
            Some(prior),
            true,
        )
        .map(|mut results| results.remove(0))
    })
    .await
    .map_err(|e| CommandErrorDto::new("PRONUNCIATION_WORKER", e.to_string()))?
    .map_err(CommandErrorDto::from)
}

fn file_error(path: &str, error: Error) -> FileResult {
    FileResult {
        pronunciation_snapshot_id: None,
        path: path.into(),
        name: Path::new(path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(path)
            .into(),
        ok: false,
        error: Some(CommandErrorDto::new(&error.code, error.message.clone())),
        msg: Some(error.message),
        n_parts: 0,
        n_voices: 0,
        n_tracks: 0,
        placed: 0,
        parts: vec![],
        tracks: vec![],
        audio_status: crate::AudioStatusDto::NotRendered,
        requires_voice_assignment: false,
        bundle_ready: false,
        warnings: vec![],
        out: None,
    }
}

fn lookup_failure_warning(result: &FileResult) -> Option<&crate::engine::convert::Diagnostic> {
    result
        .warnings
        .iter()
        .chain(result.parts.iter().flat_map(|part| &part.warnings))
        .chain(result.tracks.iter().flat_map(|track| &track.warnings))
        .find(|warning| {
            warning.code == crate::engine::lectura::LOOKUP_FAILED
                || warning.code == crate::engine::lectura::ENGLISH_LOOKUP_FAILED
        })
}

fn lectura_enabled(write: bool, target: ExportTarget, profile: PronunciationProfile) -> bool {
    !write
        && target == ExportTarget::Ustx
        && matches!(
            profile,
            PronunciationProfile::FrenchMillefeuille
                | PronunciationProfile::EnglishArpabet
                | PronunciationProfile::Automatic
        )
}
#[allow(clippy::too_many_arguments)]
#[cfg(test)]
fn convert_batch(
    state: Arc<AppState>,
    paths: Vec<String>,
    write: bool,
    out_dir: Option<String>,
    language: Option<String>,
    overrides: Option<HashMap<String, HashMap<String, bool>>>,
    export_target: Option<ExportTarget>,
    pronunciation_profile: Option<PronunciationProfile>,
    snapshot_ids: Option<HashMap<String, String>>,
) -> Result<Vec<FileResult>, Error> {
    convert_batch_mode(
        state,
        paths,
        write,
        out_dir,
        language,
        overrides,
        export_target,
        pronunciation_profile,
        snapshot_ids,
        false,
    )
}

#[allow(clippy::too_many_arguments)]
fn convert_batch_mode(
    state: Arc<AppState>,
    paths: Vec<String>,
    write: bool,
    out_dir: Option<String>,
    language: Option<String>,
    overrides: Option<HashMap<String, HashMap<String, bool>>>,
    export_target: Option<ExportTarget>,
    pronunciation_profile: Option<PronunciationProfile>,
    snapshot_ids: Option<HashMap<String, String>>,
    retry: bool,
) -> Result<Vec<FileResult>, Error> {
    convert_batch_mode_with_lectura(
        state,
        paths,
        write,
        out_dir,
        language,
        overrides,
        export_target,
        pronunciation_profile,
        snapshot_ids,
        retry,
        true,
    )
}

#[allow(clippy::too_many_arguments)]
fn convert_batch_mode_with_lectura(
    state: Arc<AppState>,
    paths: Vec<String>,
    write: bool,
    out_dir: Option<String>,
    language: Option<String>,
    overrides: Option<HashMap<String, HashMap<String, bool>>>,
    export_target: Option<ExportTarget>,
    pronunciation_profile: Option<PronunciationProfile>,
    snapshot_ids: Option<HashMap<String, String>>,
    retry: bool,
    allow_lectura: bool,
) -> Result<Vec<FileResult>, Error> {
    if paths.len() > 128 {
        return Err(Error::new(
            "PRONUNCIATION_FILE_LIMIT",
            "Too many files in one analysis batch",
        ));
    }
    let use_lectura = allow_lectura
        && lectura_enabled(
            write,
            export_target.unwrap_or_default(),
            pronunciation_profile.unwrap_or_default(),
        );
    let operation = if use_lectura {
        state.operation_with_timeout(LECTURA_ANALYSIS_TIMEOUT)?
    } else {
        state.operation()?
    };
    let corrections = Memory::open(&state.root)?.trusted_snapshot()?;
    let mut results = Vec::new();
    let usage_observer = Arc::new(UsageAccumulator::default());
    #[cfg(not(test))]
    let mut lectura = use_lectura.then(|| {
        let (validated, max_characters) = state.lectura_client_config("v1");
        crate::engine::lectura::Client::production(validated, max_characters)
    });
    #[cfg(test)]
    let mut lectura = state
        .test_lire_origin
        .as_deref()
        .filter(|_| use_lectura)
        .map(crate::engine::lectura::Client::loopback);
    if let Some(client) = lectura.as_mut() {
        client.set_usage_observer(usage_observer.clone());
    }
    let predictor = lectura
        .as_ref()
        .map(|c| c as &dyn crate::engine::lectura::LiaisonPredictor);
    #[cfg(test)]
    let predictor = predictor.or(state.test_liaison.as_deref().filter(|_| use_lectura));
    // One circuit and network budget for the entire ordered batch. The work
    // deadline also includes local processing and time spent waiting for reads.
    let budgeted = predictor
        .map(|p| crate::engine::lectura::BudgetedPredictor::new(p, LECTURA_ANALYSIS_TIMEOUT));
    let predictor = budgeted
        .as_ref()
        .map(|p| p as &dyn crate::engine::lectura::LiaisonPredictor);
    for path in paths {
        if let Some(budgeted) = &budgeted {
            budgeted.clear_french_phrases();
        }
        if retry {
            usage_observer.record(UsageDelta {
                retries: 1,
                ..UsageDelta::default()
            });
        }
        let ov = overrides.as_ref().and_then(|m| m.get(&path)).cloned();
        let signature =
            AppState::signature(&path, &language, &ov, export_target, pronunciation_profile)?;
        let attempt = (|| -> Result<FileResult, Error> {
            operation.work.check()?;
            let replacement = if retry {
                Some(
                    state.export_plan(
                        snapshot_ids
                            .as_ref()
                            .and_then(|ids| ids.get(&path))
                            .map(String::as_str),
                        &path,
                        &signature,
                        operation.work.clone(),
                    )?,
                )
            } else {
                None
            };
            let snapshot = if write {
                state.export_plan(
                    snapshot_ids
                        .as_ref()
                        .and_then(|ids| ids.get(&path))
                        .map(String::as_str),
                    &path,
                    &signature,
                    operation.work.clone(),
                )?
            } else {
                state.new_plan(
                    &path,
                    signature.clone(),
                    corrections.clone(),
                    operation.work.clone(),
                )?
            };
            let result = with_snapshot(snapshot, || {
                let parsed = ov.map(|m| {
                    m.into_iter()
                        .filter_map(|(k, v)| k.parse().ok().map(|k| (k, v)))
                        .collect()
                });
                let mut result = crate::process_one_with_predictor(
                    &path,
                    write,
                    out_dir.as_deref(),
                    language.as_deref().unwrap_or("english"),
                    parsed.as_ref(),
                    export_target.unwrap_or_default(),
                    pronunciation_profile.unwrap_or_default(),
                    predictor,
                );
                if retry && result.ok {
                    if let Some((code, message)) = lookup_failure_warning(&result)
                        .map(|warning| (warning.code.clone(), warning.message.clone()))
                    {
                        result.ok = false;
                        result.msg = Some(message.clone());
                        result.error = Some(CommandErrorDto::new(code, message));
                        result.pronunciation_snapshot_id = snapshot_ids
                            .as_ref()
                            .and_then(|ids| ids.get(&path))
                            .cloned();
                        return Ok::<_, Error>(result);
                    }
                }
                if !write && result.ok {
                    let active = super::current_snapshot().ok_or_else(|| {
                        Error::new(
                            "PRONUNCIATION_PROJECTION_INVALID",
                            "Analysis snapshot was released before publication",
                        )
                    })?;
                    active.work.check()?;
                    if hash(&read_bounded(Path::new(&path), crate::MAX_INPUT_BYTES)?)
                        != active.source_sha256
                        || Memory::open(&state.root)?.trusted_snapshot()?.identity()
                            != active.corrections.identity()
                    {
                        return Err(Error::new(
                            "PRONUNCIATION_SNAPSHOT_STALE",
                            "Source or confirmed memory changed during analysis; retry again",
                        ));
                    }
                    let (_, _, digest) = super::observed_projection().ok_or_else(|| {
                        Error::new(
                            "PRONUNCIATION_PROJECTION_INVALID",
                            "Analysis did not produce a complete projection",
                        )
                    })?;
                    let draft = (*active).clone();
                    let published = if let Some(previous) = &replacement {
                        state.publish_plan_replacing(
                            signature.clone(),
                            draft,
                            digest,
                            Some(previous.id.as_str()),
                            Some(Path::new(&path)),
                        )?
                    } else {
                        state.publish_plan(signature.clone(), draft, digest)?
                    };
                    result.pronunciation_snapshot_id = Some(published.id.clone());
                } else if !result.ok {
                    result.pronunciation_snapshot_id = if retry {
                        snapshot_ids
                            .as_ref()
                            .and_then(|ids| ids.get(&path))
                            .cloned()
                    } else {
                        None
                    };
                }
                Ok::<_, Error>(result)
            })?;
            Ok(result)
        })();
        let result = attempt.unwrap_or_else(|error| file_error(&path, error));
        if write {
            if result.ok {
                usage_observer.record(UsageDelta {
                    exports: 1,
                    ..UsageDelta::default()
                });
            }
        } else {
            usage_observer.record(UsageDelta {
                sources_analyzed: 1,
                ..UsageDelta::default()
            });
        }
        results.push(result);
    }
    // Usage persistence is auxiliary. A full/busy local database must not turn
    // a published output or new sealed snapshot into a reported failure.
    let usage_saved = usage_observer.persist(&state.root);
    state.note_usage_persistence(usage_saved);
    Ok::<_, Error>(results)
}
#[tauri::command]
pub async fn pronunciation_release_snapshots(
    state: State<'_, Arc<AppState>>,
    snapshot_ids: Vec<String>,
) -> Result<(), CommandErrorDto> {
    state.release(&snapshot_ids).map_err(CommandErrorDto::from)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn pronunciation_export_svp(
    state: State<'_, Arc<AppState>>,
    path: String,
    target: String,
    language: Option<String>,
    overrides: Option<HashMap<String, bool>>,
    export_target: Option<ExportTarget>,
    pronunciation_profile: Option<PronunciationProfile>,
    snapshot_id: Option<String>,
) -> Result<String, CommandErrorDto> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        export_vocals(
            state,
            path,
            target,
            language,
            overrides,
            export_target,
            pronunciation_profile,
            snapshot_id,
        )
    })
    .await
    .map_err(|e| CommandErrorDto::new("PRONUNCIATION_WORKER", e.to_string()))?
}

#[allow(clippy::too_many_arguments)]
fn export_vocals(
    state: Arc<AppState>,
    path: String,
    target: String,
    language: Option<String>,
    overrides: Option<HashMap<String, bool>>,
    export_target: Option<ExportTarget>,
    pronunciation_profile: Option<PronunciationProfile>,
    snapshot_id: Option<String>,
) -> Result<String, CommandErrorDto> {
    let operation = state.operation()?;
    let signature = AppState::signature(
        &path,
        &language,
        &overrides,
        export_target,
        pronunciation_profile,
    )?;
    let snapshot = state.export_plan(
        snapshot_id.as_deref(),
        &path,
        &signature,
        operation.work.clone(),
    )?;
    let output = with_snapshot(snapshot, || {
        crate::export_svp(
            path,
            target,
            language,
            overrides,
            export_target,
            pronunciation_profile,
        )
    })?;
    let usage_saved = Memory::open(&state.root)
        .and_then(|memory| {
            memory.record_usage(UsageDelta {
                exports: 1,
                ..UsageDelta::default()
            })
        })
        .is_ok();
    state.note_usage_persistence(usage_saved);
    Ok(output)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn pronunciation_export_bundle(
    state: State<'_, Arc<AppState>>,
    path: String,
    target: String,
    language: Option<String>,
    overrides: Option<HashMap<String, bool>>,
    renderer_path: Option<String>,
    export_target: Option<ExportTarget>,
    pronunciation_profile: Option<PronunciationProfile>,
    snapshot_id: Option<String>,
    on_progress: tauri::ipc::Channel<crate::bundle::BundleProgressEvent>,
) -> Result<crate::bundle::BundleResult, CommandErrorDto> {
    let state = state.inner().clone();
    #[cfg(test)]
    let test_renderer = state.test_renderer.clone();
    tauri::async_runtime::spawn_blocking(move || {
        export_bundle_service(
            state,
            path,
            target,
            language,
            overrides,
            renderer_path,
            export_target,
            pronunciation_profile,
            snapshot_id,
            on_progress,
            #[cfg(test)]
            test_renderer,
        )
    })
    .await
    .map_err(|e| CommandErrorDto::new("PRONUNCIATION_WORKER", e.to_string()))?
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryView {
    pub history: Vec<HistoryRecord>,
    pub references: Vec<super::memory::ReferenceInfo>,
    pub baseline: String,
}
#[allow(clippy::too_many_arguments)]
fn export_bundle_service(
    state: Arc<AppState>,
    path: String,
    target: String,
    language: Option<String>,
    overrides: Option<HashMap<String, bool>>,
    renderer_path: Option<String>,
    export_target: Option<ExportTarget>,
    pronunciation_profile: Option<PronunciationProfile>,
    snapshot_id: Option<String>,
    on_progress: tauri::ipc::Channel<crate::bundle::BundleProgressEvent>,
    #[cfg(test)] test_renderer: Option<Arc<dyn crate::renderer::AudioRenderer>>,
) -> Result<crate::bundle::BundleResult, CommandErrorDto> {
    let operation = state.operation_with_timeout(BUNDLE_PREPARATION_TIMEOUT)?;
    let signature = AppState::signature(
        &path,
        &language,
        &overrides,
        export_target,
        pronunciation_profile,
    )?;
    let snapshot = state.export_plan(
        snapshot_id.as_deref(),
        &path,
        &signature,
        operation.work.clone(),
    )?;
    let result = with_snapshot(snapshot, || {
        crate::export_bundle_blocking(
            path,
            target,
            language,
            overrides,
            renderer_path,
            export_target,
            pronunciation_profile,
            &|event| {
                let _ = on_progress.send(event);
            },
            #[cfg(test)]
            test_renderer,
        )
    })?;
    let usage_saved = Memory::open(&state.root)
        .and_then(|memory| {
            memory.record_usage(UsageDelta {
                exports: 1,
                ..UsageDelta::default()
            })
        })
        .is_ok();
    state.note_usage_persistence(usage_saved);
    Ok(result)
}

#[tauri::command]
pub async fn pronunciation_memory(
    state: State<'_, Arc<AppState>>,
) -> Result<MemoryView, CommandErrorDto> {
    let state = state.inner().clone();
    worker(move || {
        let memory = Memory::open(&state.root)?;
        Ok(MemoryView {
            history: memory.history()?,
            references: memory.references()?,
            baseline: super::BASELINE.into(),
        })
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LecturaServiceView {
    pub lectura: crate::engine::lectura::LecturaStatus,
    pub usage: Vec<DailyUsage>,
    pub usage_available: bool,
    pub usage_warning: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PronunciationUsageView {
    pub usage: Vec<DailyUsage>,
    pub usage_available: bool,
    pub usage_warning: Option<String>,
}

#[tauri::command]
pub async fn pronunciation_usage_history(
    state: State<'_, Arc<AppState>>,
) -> Result<PronunciationUsageView, CommandErrorDto> {
    let state = state.inner().clone();
    worker(move || {
        let persistence_failed = state.usage_persistence_failed.load(Ordering::Relaxed);
        match Memory::open(&state.root).and_then(|memory| memory.usage_history()) {
            Ok(usage) => Ok(PronunciationUsageView {
                usage,
                usage_available: !persistence_failed,
                usage_warning: persistence_failed.then(|| USAGE_PERSISTENCE_WARNING.into()),
            }),
            Err(_) => Ok(PronunciationUsageView {
                usage: Vec::new(),
                usage_available: false,
                usage_warning: Some(
                    "Local usage history is unavailable; analysis and exports remain available."
                        .into(),
                ),
            }),
        }
    })
    .await
}

#[tauri::command]
pub async fn pronunciation_lectura_status(
    state: State<'_, Arc<AppState>>,
) -> Result<LecturaServiceView, CommandErrorDto> {
    let state = state.inner().clone();
    worker(move || {
        let usage_observer = Arc::new(UsageAccumulator::default());
        let mut client = crate::engine::lectura::Client::status_probe();
        client.set_usage_observer(usage_observer.clone());
        let mut status = client.status().unwrap_or_else(|failure| {
            crate::engine::lectura::LecturaStatus::unavailable(failure.message())
        });
        let usage_saved = usage_observer.persist(&state.root);
        state.note_usage_persistence(usage_saved);
        let mut usage_available =
            usage_saved && !state.usage_persistence_failed.load(Ordering::Relaxed);
        state.set_lectura_status(&mut status)?;
        let usage = match Memory::open(&state.root).and_then(|memory| memory.usage_history()) {
            Ok(history) => history,
            Err(_) => {
                usage_available = false;
                Vec::new()
            }
        };
        Ok(LecturaServiceView {
            lectura: status,
            usage,
            usage_available,
            usage_warning: (!usage_available).then(|| {
                if state.usage_persistence_failed.load(Ordering::Relaxed) {
                    USAGE_PERSISTENCE_WARNING.into()
                } else {
                    "Local usage history is unavailable; analysis and exports remain available."
                        .into()
                }
            }),
        })
    })
    .await
}

#[tauri::command]
pub fn pronunciation_set_lectura_version(
    state: State<'_, Arc<AppState>>,
    version: String,
) -> Result<(), CommandErrorDto> {
    state
        .set_lectura_preference(&version)
        .map_err(CommandErrorDto::from)
}

async fn worker<T: Send + 'static>(
    action: impl FnOnce() -> Result<T, Error> + Send + 'static,
) -> Result<T, CommandErrorDto> {
    tauri::async_runtime::spawn_blocking(action)
        .await
        .map_err(|e| CommandErrorDto::new("PRONUNCIATION_WORKER", e.to_string()))?
        .map_err(CommandErrorDto::from)
}

#[tauri::command]
pub async fn pronunciation_compare(
    state: State<'_, Arc<AppState>>,
    reference_id: String,
    corrected_path: String,
) -> Result<Review, CommandErrorDto> {
    let root = state.root.clone();
    worker(move || {
        let reference = Memory::open(&root)?.reference(&reference_id)?;
        let (digest, tracks) = Reference::read_corrected(Path::new(&corrected_path))?;
        compare(&reference, digest, &tracks)
    })
    .await
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Confirmation {
    pub correction_id: String,
    pub scope: Scope,
    pub listened: bool,
}
#[tauri::command]
pub async fn pronunciation_confirm(
    state: State<'_, Arc<AppState>>,
    reference_id: String,
    corrected_path: String,
    selections: Vec<Confirmation>,
) -> Result<(), CommandErrorDto> {
    let root = state.root.clone();
    worker(move || confirm_review(&root, &reference_id, &corrected_path, selections)).await
}
fn confirm_review(
    root: &Path,
    reference_id: &str,
    corrected_path: &str,
    selections: Vec<Confirmation>,
) -> Result<(), Error> {
    let mut memory = Memory::open(root)?;
    let reference = memory.reference(reference_id)?;
    let (digest, tracks) = Reference::read_corrected(Path::new(&corrected_path))?;
    let review = compare(&reference, digest, &tracks)?;
    let mut records = Vec::new();
    let mut selected = std::collections::BTreeSet::new();
    for selection in selections {
        if !selection.listened || !selected.insert(selection.correction_id.clone()) {
            return Err(Error::new(
                "PRONUNCIATION_CONFIRMATION_REQUIRED",
                "Each selected correction needs explicit confirmation after listening",
            ));
        }
        let mut record = review
            .proposals
            .iter()
            .find(|c| c.id == selection.correction_id)
            .cloned()
            .ok_or_else(|| {
                Error::new(
                    "PRONUNCIATION_SNAPSHOT_STALE",
                    "Correction proposal changed; compare again",
                )
            })?;
        record.scope = selection.scope;
        record.provenance.confirmed_after_listening = true;
        record.seal()?;
        record.validate()?;
        records.push(record);
    }
    memory.store(&records, true)
}

#[tauri::command]
pub async fn pronunciation_set_status(
    state: State<'_, Arc<AppState>>,
    id: String,
    status: String,
    confirmed: bool,
) -> Result<(), CommandErrorDto> {
    let root = state.root.clone();
    worker(move || {
        if status == "active" && !confirmed {
            return Err(Error::new(
                "PRONUNCIATION_CONFIRMATION_REQUIRED",
                "Imported correction needs explicit local confirmation",
            ));
        }
        Memory::open(&root)?.set_status(&id, &status)
    })
    .await
}
#[tauri::command]
pub async fn pronunciation_exchange(
    state: State<'_, Arc<AppState>>,
    path: String,
    import: bool,
) -> Result<(), CommandErrorDto> {
    let root = state.root.clone();
    worker(move || {
        let mut memory = Memory::open(&root)?;
        if import {
            Package::read(Path::new(&path))?.import_pending(&mut memory)
        } else {
            Package::confirmed(&memory)?.write(Path::new(&path))
        }
    })
    .await
}
#[tauri::command]
pub fn pronunciation_cancel(state: State<'_, Arc<AppState>>) -> Result<(), CommandErrorDto> {
    state.cancel_running().map_err(CommandErrorDto::from)
}

#[cfg(test)]
mod tests {
    use super::super::memory::Correction;
    use super::*;

    #[test]
    fn malformed_status_preserves_contract_but_disables_reads() {
        use crate::engine::lectura::LecturaStatus;
        let state = AppState::new(PathBuf::new());
        let mut valid = LecturaStatus::unavailable(String::new());
        valid.state = "available".into();
        valid.version = Some("v1".into());
        valid.validated_versions = vec!["v1".into()];
        valid.max_characters_per_request = Some(2000);
        state.set_lectura_status(&mut valid).unwrap();
        state.set_lectura_preference("v1").unwrap();
        let mut failed = LecturaStatus::unavailable("Invalid response".into());
        state.set_lectura_status(&mut failed).unwrap();
        assert_eq!(failed.validated_versions, ["v1"]);
        assert_eq!(state.lectura.lock().unwrap().preference, "v1");
        assert!(!state.lectura.lock().unwrap().available);
        let mut unknown = LecturaStatus::unavailable("Unknown version".into());
        unknown.state = "unvalidated".into();
        unknown.version = Some("v99".into());
        state.set_lectura_status(&mut unknown).unwrap();
        assert!(unknown.validated_versions.is_empty());
        assert_eq!(state.lectura.lock().unwrap().preference, "auto");
    }
    use tauri::Manager;

    #[test]
    fn usage_events_straddling_midnight_keep_their_own_utc_day() {
        let usage = UsageAccumulator::default();
        usage.record_on(
            20_000,
            UsageDelta {
                sources_analyzed: 2,
                ..UsageDelta::default()
            },
        );
        usage.record_on(
            20_001,
            UsageDelta {
                lire_requests: 1,
                lire_characters: 9,
                ..UsageDelta::default()
            },
        );
        assert_eq!(
            usage.snapshot(),
            vec![
                (
                    20_000,
                    UsageDelta {
                        sources_analyzed: 2,
                        ..UsageDelta::default()
                    }
                ),
                (
                    20_001,
                    UsageDelta {
                        lire_requests: 1,
                        lire_characters: 9,
                        ..UsageDelta::default()
                    }
                ),
            ]
        );
    }

    #[test]
    fn lectura_batch_gate_includes_english_arpabet_only_for_nonwrite_ustx_analysis() {
        for profile in [
            PronunciationProfile::FrenchMillefeuille,
            PronunciationProfile::EnglishArpabet,
            PronunciationProfile::Automatic,
        ] {
            assert!(lectura_enabled(false, ExportTarget::Ustx, profile));
            assert!(!lectura_enabled(true, ExportTarget::Ustx, profile));
            assert!(!lectura_enabled(false, ExportTarget::Svp, profile));
        }
        for profile in [
            PronunciationProfile::Default,
            PronunciationProfile::SpanishDiffSinger,
            PronunciationProfile::PortugueseDiffSinger,
        ] {
            assert!(!lectura_enabled(false, ExportTarget::Ustx, profile));
        }
    }

    #[test]
    fn lectura_analysis_has_long_deadline_and_remains_cancellable() {
        use crate::engine::lectura::{Failure, Label, LiaisonPredictor};
        struct CheckDeadline(AtomicBool);
        impl LiaisonPredictor for CheckDeadline {
            fn predict(&self, tokens: &[String]) -> Result<Vec<Label>, Failure> {
                let work = super::super::current_snapshot().unwrap().work.clone();
                let remaining = work
                    .deadline
                    .saturating_duration_since(std::time::Instant::now());
                assert!(remaining > PRONUNCIATION_TIMEOUT);
                assert!(remaining <= LECTURA_ANALYSIS_TIMEOUT);
                self.0.store(true, Ordering::Relaxed);
                Ok(vec![Label::None; tokens.len()])
            }
        }
        let (root, mut state, path, _) = french_state();
        let predictor = Arc::new(CheckDeadline(AtomicBool::new(false)));
        Arc::get_mut(&mut state).unwrap().test_liaison = Some(predictor.clone());
        let result = convert_batch(
            state.clone(),
            vec![path],
            false,
            None,
            None,
            None,
            Some(ExportTarget::Ustx),
            Some(PronunciationProfile::FrenchMillefeuille),
            None,
        )
        .unwrap()
        .remove(0);
        assert!(result.ok, "{:?}", result.msg);
        assert!(predictor.0.load(Ordering::Relaxed));
        let operation = state
            .operation_with_timeout(LECTURA_ANALYSIS_TIMEOUT)
            .unwrap();
        state.cancel_running().unwrap();
        assert_eq!(
            operation.work.check().unwrap_err().code,
            "PRONUNCIATION_CANCELLED"
        );
        drop(operation);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn english_lookup_failure_is_retryable_ahead_of_mixed_phrase_limits() {
        use crate::engine::convert::{Diagnostic, DiagnosticSeverity};

        let result = FileResult {
            pronunciation_snapshot_id: None,
            path: "song.mscz".into(),
            name: "song.mscz".into(),
            ok: true,
            error: None,
            msg: None,
            n_parts: 0,
            n_voices: 0,
            n_tracks: 0,
            placed: 0,
            parts: Vec::new(),
            tracks: Vec::new(),
            audio_status: crate::AudioStatusDto::NotRendered,
            requires_voice_assignment: false,
            bundle_ready: false,
            warnings: vec![
                Diagnostic {
                    code: crate::engine::lectura::FRENCH_WORD_FALLBACK.into(),
                    severity: DiagnosticSeverity::Warning,
                    message: "Incompatible word".into(),
                    source_id: None,
                },
                Diagnostic {
                    code: crate::engine::lectura::PHRASE_LIMIT.into(),
                    severity: DiagnosticSeverity::Warning,
                    message: "French phrase limit".into(),
                    source_id: None,
                },
                Diagnostic {
                    code: crate::engine::lectura::ENGLISH_PHRASE_LIMIT.into(),
                    severity: DiagnosticSeverity::Warning,
                    message: "English phrase limit".into(),
                    source_id: None,
                },
                Diagnostic {
                    code: crate::engine::lectura::ENGLISH_LOOKUP_FAILED.into(),
                    severity: DiagnosticSeverity::Warning,
                    message: "English lookup failed".into(),
                    source_id: None,
                },
            ],
            out: None,
        };

        assert_eq!(
            lookup_failure_warning(&result).map(|warning| warning.code.as_str()),
            Some(crate::engine::lectura::ENGLISH_LOOKUP_FAILED),
            "an English service failure must stay retryable when mixed phrase limits are also present",
        );
    }

    #[test]
    fn submitted_loopback_lire_request_is_persisted_with_its_character_count() {
        let (root, mut state, path, _) = french_state();
        let xml = std::fs::read_to_string(&path)
            .unwrap()
            .replace("<text>tes</text>", "<text>on</text>")
            .replace("<text>yeux</text>", "<text>entend</text>");
        std::fs::write(&path, xml).unwrap();
        let body = r#"{"resultat":[{"mots":[{"forme":"on","debut":0,"fin":2,"jonction":"espace","phone":"ɔ̃"},{"forme":"entend","debut":3,"fin":9,"jonction":"espace","phone":"ɑ̃"}]}]}"#;
        let (origin, requests, worker) =
            crate::engine::lectura::tests::response_sequence_server(vec![body.into()]);
        Arc::get_mut(&mut state).unwrap().test_lire_origin = Some(origin);
        let result = convert_batch(
            state.clone(),
            vec![path],
            false,
            None,
            None,
            None,
            Some(ExportTarget::Ustx),
            Some(PronunciationProfile::FrenchMillefeuille),
            None,
        )
        .unwrap()
        .remove(0);
        assert!(result.ok, "{:?}", result.msg);
        assert!(lookup_failure_warning(&result).is_none());
        let request = requests.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(request.starts_with("POST /v1/lire HTTP/1.1"));
        assert!(request.contains("on entend"));
        worker.join().unwrap();
        let usage = Memory::open(&state.root).unwrap().usage_history().unwrap();
        assert_eq!(usage.iter().map(|day| day.lire_requests).sum::<u64>(), 1);
        assert_eq!(usage.iter().map(|day| day.lire_characters).sum::<u64>(), 9);
        std::fs::remove_dir_all(root).unwrap();
    }

    fn state() -> (PathBuf, Arc<AppState>, String, String) {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "verse-pronunciation-command-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&root).unwrap();
        let path = root.join("source.xml");
        std::fs::write(&path,b"<score-partwise><part-list><score-part id=\"P1\"><part-name>Voice</part-name></score-part></part-list><part id=\"P1\"><measure number=\"1\"><attributes><divisions>480</divisions></attributes><note><pitch><step>C</step><octave>4</octave></pitch><duration>480</duration><lyric><text>hello</text></lyric></note></measure></part></score-partwise>").unwrap();
        let state = Arc::new(AppState::new(root.join("memory")));
        let path = path.to_string_lossy().to_string();
        let signature = AppState::signature(
            &path,
            &None,
            &None,
            Some(ExportTarget::Ustx),
            Some(PronunciationProfile::Automatic),
        )
        .unwrap();
        (root, state, path, signature)
    }
    fn analysed(state: &Arc<AppState>, path: &str) -> Arc<Snapshot> {
        let result = convert_batch(
            state.clone(),
            vec![path.into()],
            false,
            None,
            None,
            None,
            Some(ExportTarget::Ustx),
            Some(PronunciationProfile::Automatic),
            None,
        )
        .unwrap()
        .remove(0);
        assert!(result.ok, "{:?}", result.msg);
        state.plans.lock().unwrap()[result.pronunciation_snapshot_id.as_ref().unwrap()]
            .snapshot
            .clone()
    }

    fn french_state() -> (PathBuf, Arc<AppState>, String, String) {
        let result = state();
        let xml = std::fs::read_to_string(&result.2).unwrap().replace("<text>hello</text>", "<text>tes</text>")
            .replace("</measure>", "<note><pitch><step>D</step><octave>4</octave></pitch><duration>480</duration><lyric><text>yeux</text></lyric></note></measure>");
        std::fs::write(&result.2, xml).unwrap();
        result
    }

    fn english_state() -> (PathBuf, Arc<AppState>, String, String) {
        let (root, state, path, _) = state();
        let xml = std::fs::read_to_string(&path)
            .unwrap()
            .replace("<text>hello</text>", "<text>the</text>")
            .replace("</measure>", "<note><pitch><step>D</step><octave>4</octave></pitch><duration>480</duration><lyric><text>wind</text></lyric></note></measure>");
        std::fs::write(&path, xml).unwrap();
        let signature = AppState::signature(
            &path,
            &None,
            &None,
            Some(ExportTarget::Ustx),
            Some(PronunciationProfile::EnglishArpabet),
        )
        .unwrap();
        (root, state, path, signature)
    }

    #[test]
    fn english_export_reuses_the_analyzed_dictionary_variant_without_a_second_lookup() {
        for (tense, vowel) in [("Past", "en/eh"), ("Pres", "en/iy")] {
            let (root, mut state, path, _) = english_state();
            let xml = std::fs::read_to_string(&path)
                .unwrap()
                .replace(">the<", ">they<")
                .replace(">wind<", ">read<");
            std::fs::write(&path, xml).unwrap();
            let body = serde_json::json!({"resultat": [{
                "ortho": "they read",
                "mots": [
                    {"forme":"they", "debut":0, "fin":4, "jonction":"espace",
                     "analyse":{"upos":"PRON","confiance":0.99}},
                    {"forme":"read", "debut":5, "fin":9, "jonction":"espace",
                     "analyse":{"upos":"VERB","confiance":0.95,"traits":{"Tense":tense}}}
                ]
            }]});
            let (origin, requests, worker) =
                crate::engine::lectura::tests::response_sequence_server(vec![body.to_string()]);
            Arc::get_mut(&mut state).unwrap().test_lire_origin = Some(origin);
            let run = |write, snapshots| {
                let result = convert_batch(
                    state.clone(),
                    vec![path.clone()],
                    write,
                    None,
                    None,
                    None,
                    Some(ExportTarget::Ustx),
                    Some(PronunciationProfile::EnglishArpabet),
                    snapshots,
                )
                .unwrap()
                .remove(0);
                assert!(result.ok, "{:?}", result.msg);
                result
            };
            let id = run(false, None).pronunciation_snapshot_id.unwrap();
            let exported = run(true, Some(HashMap::from([(path.clone(), id)])));
            let bytes = std::fs::read_to_string(exported.out.unwrap()).unwrap();
            assert!(
                bytes.contains(&format!("read[en/r {vowel} en/d]")),
                "{bytes}"
            );
            worker.join().unwrap();
            assert_eq!(requests.iter().count(), 1);
            let history = Memory::open(&state.root).unwrap().usage_history().unwrap();
            assert_eq!(history.iter().map(|day| day.lire_requests).sum::<u64>(), 1);
            std::fs::remove_dir_all(root).unwrap();
        }
    }

    #[test]
    fn english_retry_returns_english_failure_and_keeps_the_prior_snapshot() {
        use crate::engine::lectura::{
            EnglishEvidence, Failure, Label, LiaisonPredictor, ENGLISH_LOOKUP_FAILED,
        };

        struct Fails;
        impl LiaisonPredictor for Fails {
            fn predict(&self, _tokens: &[String]) -> Result<Vec<Label>, Failure> {
                Err(Failure::Unavailable)
            }

            fn predict_english(&self, tokens: &[String]) -> Result<Vec<EnglishEvidence>, Failure> {
                assert_eq!(tokens, ["the", "wind"]);
                Err(Failure::Timeout)
            }
        }

        let (root, mut state, path, _) = english_state();
        Arc::get_mut(&mut state).unwrap().test_liaison = Some(Arc::new(Fails));
        let analysis = convert_batch(
            state.clone(),
            vec![path.clone()],
            false,
            None,
            None,
            None,
            Some(ExportTarget::Ustx),
            Some(PronunciationProfile::EnglishArpabet),
            None,
        )
        .unwrap()
        .remove(0);
        assert!(analysis.ok, "{:?}", analysis.msg);
        assert_eq!(
            lookup_failure_warning(&analysis).map(|warning| warning.code.as_str()),
            Some(ENGLISH_LOOKUP_FAILED)
        );
        let old_id = analysis.pronunciation_snapshot_id.clone().unwrap();
        let old_snapshot = state.plans.lock().unwrap()[&old_id].snapshot.clone();

        let retry = convert_batch_mode(
            state.clone(),
            vec![path.clone()],
            false,
            None,
            None,
            None,
            Some(ExportTarget::Ustx),
            Some(PronunciationProfile::EnglishArpabet),
            Some(HashMap::from([(path.clone(), old_id.clone())])),
            true,
        )
        .unwrap()
        .remove(0);

        assert!(!retry.ok);
        assert_eq!(
            retry.error.as_ref().map(|error| error.code.as_str()),
            Some(ENGLISH_LOOKUP_FAILED)
        );
        assert_eq!(
            retry.pronunciation_snapshot_id.as_deref(),
            Some(old_id.as_str())
        );
        let plans = state.plans.lock().unwrap();
        assert!(plans.contains_key(&old_id));
        assert!(Arc::ptr_eq(&old_snapshot, &plans[&old_id].snapshot));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn identical_native_bytes_keep_distinct_success_and_fallback_diagnostics_in_either_order() {
        use crate::engine::lectura::{Failure, Label, LiaisonPredictor, LOOKUP_FAILED};
        struct Switch(AtomicBool);
        impl LiaisonPredictor for Switch {
            fn predict(&self, words: &[String]) -> Result<Vec<Label>, Failure> {
                assert_eq!(words, ["tes", "yeux"]);
                if self.0.load(Ordering::Relaxed) {
                    Err(Failure::Http)
                } else {
                    Ok(vec![Label::Lz, Label::None])
                }
            }
        }
        for failure_first in [false, true] {
            let (root, mut state, path, signature) = french_state();
            let predictor = Arc::new(Switch(AtomicBool::new(failure_first)));
            Arc::get_mut(&mut state).unwrap().test_liaison = Some(predictor.clone());
            let first = analysed(&state, &path);
            predictor.0.store(!failure_first, Ordering::Relaxed);
            let second = analysed(&state, &path);
            assert_eq!(
                first.expected_projection_sha256,
                second.expected_projection_sha256
            );
            assert_ne!(first.id, second.id);
            for (approved, failed) in [(&first, failure_first), (&second, !failure_first)] {
                let exported = state
                    .export_plan(
                        Some(&approved.id),
                        &path,
                        &signature,
                        Work::new(Duration::from_secs(30)),
                    )
                    .unwrap();
                let outcome = exported.analysis_outcome.as_ref().unwrap();
                assert_eq!(
                    outcome
                        .tracks
                        .iter()
                        .flat_map(|t| &t.warnings)
                        .any(|d| d.code == LOOKUP_FAILED),
                    failed
                );
            }
            assert!(super::super::OBSERVED_OUTCOME.with(|s| s.borrow().is_none()));
            std::fs::remove_dir_all(root).unwrap();
        }
    }

    #[test]
    fn retry_replaces_only_the_affected_export_snapshot_and_keeps_old_outcome_sealed() {
        use crate::engine::lectura::{Failure, Label, LiaisonPredictor, LOOKUP_FAILED};
        struct Sequence(AtomicU64);
        impl LiaisonPredictor for Sequence {
            fn predict(&self, tokens: &[String]) -> Result<Vec<Label>, Failure> {
                assert_eq!(tokens, ["tes", "yeux"]);
                match self.0.fetch_add(1, Ordering::Relaxed) {
                    0 => Ok(vec![Label::Lz, Label::None]),
                    1 => Err(Failure::Timeout),
                    _ => Ok(vec![Label::None; tokens.len()]),
                }
            }
        }
        let (root, mut state, path, _) = french_state();
        let unaffected_path = root.join("unaffected.xml").to_string_lossy().to_string();
        std::fs::copy(&path, &unaffected_path).unwrap();
        let predictor = Arc::new(Sequence(AtomicU64::new(0)));
        Arc::get_mut(&mut state).unwrap().test_liaison = Some(predictor.clone());
        let analysed = convert_batch(
            state.clone(),
            vec![unaffected_path.clone(), path.clone()],
            false,
            None,
            None,
            None,
            Some(ExportTarget::Ustx),
            Some(PronunciationProfile::FrenchMillefeuille),
            None,
        )
        .unwrap();
        assert!(analysed.iter().all(|result| result.ok));
        let unaffected_id = analysed[0].pronunciation_snapshot_id.clone().unwrap();
        let old_id = analysed[1].pronunciation_snapshot_id.clone().unwrap();
        let unaffected = state.plans.lock().unwrap()[&unaffected_id].snapshot.clone();
        let old = state.plans.lock().unwrap()[&old_id].snapshot.clone();
        assert!(!unaffected
            .analysis_outcome
            .as_ref()
            .unwrap()
            .tracks
            .iter()
            .flat_map(|track| &track.warnings)
            .any(|warning| warning.code == LOOKUP_FAILED));
        assert!(old
            .analysis_outcome
            .as_ref()
            .unwrap()
            .tracks
            .iter()
            .flat_map(|track| &track.warnings)
            .any(|warning| warning.code == LOOKUP_FAILED));

        let retried = convert_batch_mode(
            state.clone(),
            vec![path.clone()],
            false,
            None,
            None,
            None,
            Some(ExportTarget::Ustx),
            Some(PronunciationProfile::FrenchMillefeuille),
            Some(HashMap::from([(path.clone(), old_id.clone())])),
            true,
        )
        .unwrap()
        .remove(0);
        assert!(retried.ok, "{:?}", retried.msg);
        let new_id = retried.pronunciation_snapshot_id.unwrap();
        assert_ne!(new_id, old_id);
        let plans = state.plans.lock().unwrap();
        assert!(!plans.contains_key(&old_id));
        assert!(plans.contains_key(&unaffected_id));
        assert!(Arc::ptr_eq(&unaffected, &plans[&unaffected_id].snapshot));
        assert!(old
            .analysis_outcome
            .as_ref()
            .unwrap()
            .tracks
            .iter()
            .flat_map(|track| &track.warnings)
            .any(|warning| warning.code == LOOKUP_FAILED));
        assert_eq!(predictor.0.load(Ordering::Relaxed), 3);
        assert!(!plans[&new_id]
            .snapshot
            .analysis_outcome
            .as_ref()
            .unwrap()
            .tracks
            .iter()
            .flat_map(|track| &track.warnings)
            .any(|warning| warning.code == LOOKUP_FAILED));
        drop(plans);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn retry_that_still_has_lookup_failure_keeps_the_prior_snapshot() {
        use crate::engine::lectura::{Failure, Label, LiaisonPredictor, LOOKUP_FAILED};
        struct Fails;
        impl LiaisonPredictor for Fails {
            fn predict(&self, _tokens: &[String]) -> Result<Vec<Label>, Failure> {
                Err(Failure::Timeout)
            }
        }
        let (root, mut state, path, _) = french_state();
        Arc::get_mut(&mut state).unwrap().test_liaison = Some(Arc::new(Fails));
        let analysis = convert_batch(
            state.clone(),
            vec![path.clone()],
            false,
            None,
            None,
            None,
            Some(ExportTarget::Ustx),
            Some(PronunciationProfile::FrenchMillefeuille),
            None,
        )
        .unwrap()
        .remove(0);
        assert!(analysis.ok);
        let old_id = analysis.pronunciation_snapshot_id.unwrap();

        let retry = convert_batch_mode(
            state.clone(),
            vec![path.clone()],
            false,
            None,
            None,
            None,
            Some(ExportTarget::Ustx),
            Some(PronunciationProfile::FrenchMillefeuille),
            Some(HashMap::from([(path.clone(), old_id.clone())])),
            true,
        )
        .unwrap()
        .remove(0);
        assert!(!retry.ok);
        assert_eq!(
            retry.error.as_ref().map(|error| error.code.as_str()),
            Some(LOOKUP_FAILED)
        );
        assert!(retry.msg.as_deref().unwrap().contains("timed out"));
        assert_eq!(
            retry.pronunciation_snapshot_id.as_deref(),
            Some(old_id.as_str())
        );
        assert!(state.plans.lock().unwrap().contains_key(&old_id));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn retry_rejects_source_modified_by_a_successful_predictor_and_keeps_old_plan() {
        use crate::engine::lectura::{Failure, Label, LiaisonPredictor};

        struct ChangesSource(PathBuf);
        impl LiaisonPredictor for ChangesSource {
            fn predict(&self, tokens: &[String]) -> Result<Vec<Label>, Failure> {
                assert_eq!(tokens, ["tes", "yeux"]);
                std::fs::write(&self.0, b"changed while pronunciation was being analyzed").unwrap();
                Ok(vec![Label::None; tokens.len()])
            }
        }

        let (root, mut state, path, _) = french_state();
        let analysis = convert_batch(
            state.clone(),
            vec![path.clone()],
            false,
            None,
            None,
            None,
            Some(ExportTarget::Ustx),
            Some(PronunciationProfile::FrenchMillefeuille),
            None,
        )
        .unwrap()
        .remove(0);
        assert!(analysis.ok, "{:?}", analysis.msg);
        let old_id = analysis.pronunciation_snapshot_id.unwrap();
        let old_snapshot = state.plans.lock().unwrap()[&old_id].snapshot.clone();
        Arc::get_mut(&mut state).unwrap().test_liaison =
            Some(Arc::new(ChangesSource(PathBuf::from(&path))));

        let retry = convert_batch_mode(
            state.clone(),
            vec![path.clone()],
            false,
            None,
            None,
            None,
            Some(ExportTarget::Ustx),
            Some(PronunciationProfile::FrenchMillefeuille),
            Some(HashMap::from([(path, old_id.clone())])),
            true,
        )
        .unwrap()
        .remove(0);

        assert!(!retry.ok);
        assert_eq!(
            retry.error.as_ref().map(|error| error.code.as_str()),
            Some("PRONUNCIATION_SNAPSHOT_STALE")
        );
        let plans = state.plans.lock().unwrap();
        assert!(plans.contains_key(&old_id));
        assert!(Arc::ptr_eq(&old_snapshot, &plans[&old_id].snapshot));
        drop(plans);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn cancellation_in_the_publication_critical_section_preserves_the_old_plan() {
        let (root, mut state, path, _) = state();
        let analysis = convert_batch(
            state.clone(),
            vec![path.clone()],
            false,
            None,
            None,
            None,
            Some(ExportTarget::Svp),
            Some(PronunciationProfile::Automatic),
            None,
        )
        .unwrap()
        .remove(0);
        let old_id = analysis.pronunciation_snapshot_id.unwrap();
        let gate = Arc::new(std::sync::Barrier::new(2));
        Arc::get_mut(&mut state).unwrap().test_before_publish = Some(gate.clone());
        let plans = state.plans.lock().unwrap();
        let plan = plans[&old_id].clone();
        let replacement = (*plan.snapshot).clone();
        let cancelled = replacement.work.cancelled.clone();
        let worker_state = state.clone();
        let prior = old_id.clone();
        let worker = std::thread::spawn(move || {
            worker_state
                .publish_plan_replacing(
                    plan.signature,
                    replacement,
                    "new-projection".into(),
                    Some(&prior),
                    Some(Path::new(&path)),
                )
                .err()
        });
        gate.wait();
        cancelled.store(true, Ordering::Relaxed);
        drop(plans);
        let error = worker
            .join()
            .unwrap()
            .expect("cancelled publication must fail");
        assert_eq!(error.code, "PRONUNCIATION_CANCELLED");
        assert!(Arc::ptr_eq(
            &plan.snapshot,
            &state.plans.lock().unwrap()[&old_id].snapshot
        ));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn usage_storage_failure_never_reports_a_published_analysis_or_export_as_failed() {
        let (root, state, path, signature) = state();
        Memory::open(&state.root).unwrap();
        let database = state.root.join("pronunciation.sqlite3");
        rusqlite::Connection::open(&database)
            .unwrap()
            .execute_batch(
                "CREATE TRIGGER reject_usage BEFORE INSERT ON pronunciation_usage BEGIN SELECT RAISE(FAIL, 'usage unavailable'); END;",
            )
            .unwrap();

        let analysis = convert_batch(
            state.clone(),
            vec![path.clone()],
            false,
            None,
            None,
            None,
            Some(ExportTarget::Ustx),
            Some(PronunciationProfile::Automatic),
            None,
        )
        .unwrap()
        .remove(0);
        assert!(analysis.ok, "{:?}", analysis.msg);
        assert!(state.usage_persistence_failed.load(Ordering::Relaxed));
        let snapshot_id = analysis.pronunciation_snapshot_id.unwrap();
        assert!(state.plans.lock().unwrap().contains_key(&snapshot_id));

        let output = root.join("success.ustx").to_string_lossy().to_string();
        assert!(export_vocals(
            state.clone(),
            path.clone(),
            output.clone(),
            None,
            None,
            Some(ExportTarget::Ustx),
            Some(PronunciationProfile::Automatic),
            Some(snapshot_id.clone()),
        )
        .is_ok());
        assert!(Path::new(&output).is_file());
        assert!(state
            .export_plan(
                Some(&snapshot_id),
                &path,
                &signature,
                Work::new(Duration::from_secs(30)),
            )
            .is_ok());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn cached_engine_inputs_refuse_changed_ppq_and_overrides_and_hash_order_deterministically() {
        use crate::engine::convert::convert_midi_with_snapshot;
        let (root, state, path, _) = french_state();
        let approved = analysed(&state, &path);
        let bytes = std::fs::read(&path).unwrap();
        let mut midi = crate::parse_source_snapshot(&bytes, "xml").unwrap();
        midi.ticks_per_beat = 479;
        midi.time_base = crate::engine::midi::TimeBase::PulsesPerQuarter(479);
        let changed = convert_midi_with_snapshot(
            &midi,
            "english",
            None,
            ExportTarget::Ustx,
            PronunciationProfile::Automatic,
            Some(&approved),
        );
        assert!(!changed.ok);
        assert!(changed.svp.is_none());
        assert!(changed
            .source_warnings
            .iter()
            .any(|d| d.code == "PRONUNCIATION_SNAPSHOT_STALE"));
        let midi = crate::parse_source_snapshot(&bytes, "xml").unwrap();
        let changed = convert_midi_with_snapshot(
            &midi,
            "english",
            Some(&HashMap::from([(0, false)])),
            ExportTarget::Ustx,
            PronunciationProfile::Automatic,
            Some(&approved),
        );
        assert!(!changed.ok);
        assert!(changed
            .source_warnings
            .iter()
            .any(|d| d.code == "PRONUNCIATION_SNAPSHOT_STALE"));
        with_snapshot(approved.clone(), || {
            assert_eq!(
                super::super::observe_projection(&changed, ExportTarget::Ustx)
                    .unwrap_err()
                    .code,
                "PRONUNCIATION_SNAPSHOT_STALE"
            )
        });
        let mut left = HashMap::new();
        left.insert(0, true);
        left.insert(1, false);
        let mut right = HashMap::new();
        right.insert(1, false);
        right.insert(0, true);
        let draft = Snapshot::baseline(super::super::hash(&bytes), vec![]).unwrap();
        let a = convert_midi_with_snapshot(
            &midi,
            "english",
            Some(&left),
            ExportTarget::Ustx,
            PronunciationProfile::Automatic,
            Some(&draft),
        );
        let b = convert_midi_with_snapshot(
            &midi,
            "english",
            Some(&right),
            ExportTarget::Ustx,
            PronunciationProfile::Automatic,
            Some(&draft),
        );
        assert!(a.ok && b.ok);
        assert_eq!(a.engine_inputs, b.engine_inputs);
        let mut sealed = draft;
        sealed.sealed = true;
        sealed.analysis_outcome = Some(Arc::new(a));
        assert!(
            convert_midi_with_snapshot(
                &midi,
                "english",
                Some(&right),
                ExportTarget::Ustx,
                PronunciationProfile::Automatic,
                Some(&sealed)
            )
            .ok
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn retained_byte_budget_and_release_drop_the_outcome_and_observer_reference() {
        let (root, mut state, path, _) = french_state();
        let approved = analysed(&state, &path);
        assert!(approved.retained_bytes > 0);
        Arc::get_mut(&mut state).unwrap().retained_limit = approved.retained_bytes;
        let weak = Arc::downgrade(approved.analysis_outcome.as_ref().unwrap());
        let second = root.join("second.xml").to_string_lossy().into_owned();
        std::fs::copy(&path, &second).unwrap();
        let denied = convert_batch(
            state.clone(),
            vec![second.clone()],
            false,
            None,
            None,
            None,
            Some(ExportTarget::Ustx),
            Some(PronunciationProfile::Automatic),
            None,
        )
        .unwrap()
        .remove(0);
        assert!(!denied.ok);
        assert_eq!(denied.error.unwrap().code, "PRONUNCIATION_SNAPSHOT_LIMIT");
        assert!(super::super::OBSERVED_OUTCOME.with(|s| s.borrow().is_none()));
        let id = approved.id.clone();
        drop(approved);
        state.release(&[id]).unwrap();
        assert!(weak.upgrade().is_none());
        assert!(state.plans.lock().unwrap().is_empty());
        assert!(super::super::observed_projection().is_none());
        assert!(analysed(&state, &second).retained_bytes > 0);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn production_and_test_activation_share_every_profile_target_and_export_guard() {
        use crate::engine::lectura::{Failure, Label, LiaisonPredictor};
        struct Count(AtomicU64);
        impl LiaisonPredictor for Count {
            fn predict(&self, words: &[String]) -> Result<Vec<Label>, Failure> {
                self.0.fetch_add(1, Ordering::Relaxed);
                Ok(vec![Label::None; words.len()])
            }
        }
        let (root, mut state, path, _) = french_state();
        let predictor = Arc::new(Count(AtomicU64::new(0)));
        Arc::get_mut(&mut state).unwrap().test_liaison = Some(predictor.clone());
        for target in [ExportTarget::Svp, ExportTarget::Ustx] {
            for profile in [
                PronunciationProfile::Automatic,
                PronunciationProfile::FrenchMillefeuille,
                PronunciationProfile::Default,
                PronunciationProfile::EnglishArpabet,
                PronunciationProfile::SpanishDiffSinger,
                PronunciationProfile::PortugueseDiffSinger,
            ] {
                let before = predictor.0.load(Ordering::Relaxed);
                let analysis = convert_batch(
                    state.clone(),
                    vec![path.clone()],
                    false,
                    None,
                    None,
                    None,
                    Some(target),
                    Some(profile),
                    None,
                )
                .unwrap()
                .remove(0);
                assert!(analysis.ok, "{:?}", analysis.msg);
                let expected = target == ExportTarget::Ustx
                    && matches!(
                        profile,
                        PronunciationProfile::Automatic | PronunciationProfile::FrenchMillefeuille
                    );
                assert_eq!(
                    predictor.0.load(Ordering::Relaxed) - before,
                    u64::from(expected)
                );
                assert_eq!(
                    lectura_enabled(false, target, profile),
                    expected
                        || (target == ExportTarget::Ustx
                            && profile == PronunciationProfile::EnglishArpabet)
                );
                assert!(!lectura_enabled(true, target, profile));
                let directory = root.join(format!("{target:?}-{profile:?}"));
                std::fs::create_dir(&directory).unwrap();
                let after = predictor.0.load(Ordering::Relaxed);
                let export = convert_batch(
                    state.clone(),
                    vec![path.clone()],
                    true,
                    Some(directory.to_string_lossy().into_owned()),
                    None,
                    None,
                    Some(target),
                    Some(profile),
                    Some(HashMap::from([(
                        path.clone(),
                        analysis.pronunciation_snapshot_id.unwrap(),
                    )])),
                )
                .unwrap()
                .remove(0);
                assert!(export.ok, "{:?}", export.msg);
                assert_eq!(predictor.0.load(Ordering::Relaxed), after);
            }
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn unavailable_service_is_looked_up_once_per_batch_and_all_files_keep_local_fallback() {
        use crate::engine::lectura::{Failure, Label, LiaisonPredictor, LOOKUP_FAILED};
        struct Unavailable(AtomicU64);
        impl LiaisonPredictor for Unavailable {
            fn predict(&self, _: &[String]) -> Result<Vec<Label>, Failure> {
                self.0.fetch_add(1, Ordering::Relaxed);
                Err(Failure::Timeout)
            }
        }
        let (root, mut state, path, _) = french_state();
        let predictor = Arc::new(Unavailable(AtomicU64::new(0)));
        Arc::get_mut(&mut state).unwrap().test_liaison = Some(predictor.clone());
        let mut paths = vec![path.clone()];
        for index in 1..3 {
            let other = root
                .join(format!("source-{index}.xml"))
                .to_string_lossy()
                .into_owned();
            std::fs::copy(&path, &other).unwrap();
            paths.push(other);
        }
        let results = convert_batch(
            state.clone(),
            paths,
            false,
            None,
            None,
            None,
            Some(ExportTarget::Ustx),
            Some(PronunciationProfile::FrenchMillefeuille),
            None,
        )
        .unwrap();
        assert_eq!(predictor.0.load(Ordering::Relaxed), 1);
        for result in results {
            assert!(result.ok, "{:?}", result.msg);
            assert!(result
                .tracks
                .iter()
                .flat_map(|t| &t.warnings)
                .any(|d| d.code == LOOKUP_FAILED));
            let cached = state.plans.lock().unwrap()
                [result.pronunciation_snapshot_id.as_ref().unwrap()]
            .snapshot
            .analysis_outcome
            .clone()
            .unwrap();
            let bytes = crate::engine::target::serialize_to(
                ExportTarget::Ustx,
                cached.svp.as_ref().unwrap(),
            )
            .unwrap();
            assert!(String::from_utf8_lossy(&bytes).contains("yeux[fr/z fr/y fr/ee]"));
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn retry_accepts_french_word_groups_and_enchainement_before_bundle_export() {
        let (root, mut state, path, _) = state();
        let notes: String = ["bonne", "année", "notre", "ami", "premier", "ami"]
            .iter()
            .map(|word| format!("<note><pitch><step>C</step><octave>4</octave></pitch><duration>480</duration><lyric><text>{word}</text></lyric></note>"))
            .collect();
        let xml = std::fs::read_to_string(&path)
            .unwrap()
            .replace(
                "<note><pitch><step>C</step><octave>4</octave></pitch><duration>480</duration><lyric><text>hello</text></lyric></note>",
                &notes,
            );
        std::fs::write(&path, xml).unwrap();
        let response = r#"{"resultat":[{"mots":[
          {"forme":"bonne année","debut":0,"fin":11,"jonction":"espace"},
          {"forme":"notre","debut":12,"fin":17,"jonction":"enchainement","phone":"ignored"},
          {"forme":"ami","debut":18,"fin":21,"jonction":"espace"},
          {"forme":"premier","debut":22,"fin":29,"jonction":"liaison","phone":"pʁə.mje.ʁ‿"},
          {"forme":"ami","debut":30,"fin":33,"jonction":"espace"}
        ]}]}"#;
        let (origin, requests, worker) =
            crate::engine::lectura::tests::response_sequence_server(vec![
                response.replace("bonne année", "bonne annee"),
                response.to_owned(),
            ]);
        // Qualify liaison alignment independently of word readings.
        struct LiaisonOnly(crate::engine::lectura::Client);
        impl crate::engine::lectura::LiaisonPredictor for LiaisonOnly {
            fn clear_response_cache(&self) {
                self.0.clear_response_cache();
            }
            fn predict(
                &self,
                words: &[String],
            ) -> Result<Vec<crate::engine::lectura::Label>, crate::engine::lectura::Failure>
            {
                self.0.predict(words)
            }
        }
        Arc::get_mut(&mut state).unwrap().test_liaison = Some(Arc::new(LiaisonOnly(
            crate::engine::lectura::Client::loopback(&origin),
        )));
        let profile = PronunciationProfile::FrenchMillefeuille;
        let analyse = |retry, id: Option<String>| {
            convert_batch_mode(
                state.clone(),
                vec![path.clone()],
                false,
                None,
                None,
                None,
                Some(ExportTarget::Ustx),
                Some(profile),
                id.map(|id| HashMap::from([(path.clone(), id)])),
                retry,
            )
            .unwrap()
            .remove(0)
        };
        let first = analyse(false, None);
        assert!(first.ok, "{:?}", first.msg);
        assert_eq!(
            lookup_failure_warning(&first).map(|warning| warning.code.as_str()),
            Some(crate::engine::lectura::LOOKUP_FAILED),
        );
        let previous = first.pronunciation_snapshot_id.unwrap();
        let retried = analyse(true, Some(previous.clone()));
        assert!(retried.ok, "{:?}", retried.msg);
        assert!(lookup_failure_warning(&retried).is_none());
        let current = retried.pronunciation_snapshot_id.unwrap();
        assert_ne!(previous, current);
        worker.join().unwrap();
        assert_eq!(requests.iter().count(), 2);

        let result = export_bundle_service(
            state.clone(),
            path,
            root.join("recovered.versebundle")
                .to_string_lossy()
                .into_owned(),
            None,
            None,
            None,
            Some(ExportTarget::Ustx),
            Some(profile),
            Some(current),
            tauri::ipc::Channel::new(|_| Ok(())),
            Some(crate::bundle::tests::successful_renderer()),
        )
        .unwrap();
        let ustx = std::fs::read_to_string(result.project_path).unwrap();
        assert!(ustx.contains("ami[fr/r fr/ah fr/m fr/ih]"));
        assert!(!ustx.contains("ignored"));
        let history = Memory::open(&state.root).unwrap().usage_history().unwrap();
        // The liaison-only test wrapper has no usage observer.
        assert_eq!(history.iter().map(|day| day.lire_requests).sum::<u64>(), 0);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn lectura_analysis_is_reused_by_direct_batch_and_bundle_exports() {
        use crate::engine::lectura::{Failure, Label, LiaisonPredictor};
        struct Count(AtomicU64);
        impl LiaisonPredictor for Count {
            fn predict(&self, words: &[String]) -> Result<Vec<Label>, Failure> {
                assert_eq!(words, ["tes", "yeux"]);
                self.0.fetch_add(1, Ordering::Relaxed);
                Ok(vec![Label::None; words.len()])
            }
        }
        let (root, mut state, path, _) = state();
        let predictor = Arc::new(Count(AtomicU64::new(0)));
        Arc::get_mut(&mut state).unwrap().test_liaison = Some(predictor.clone());
        std::fs::write(&path, b"<score-partwise><part-list><score-part id=\"P1\"><part-name>Voice</part-name></score-part></part-list><part id=\"P1\"><measure number=\"1\"><attributes><divisions>480</divisions></attributes><note><pitch><step>C</step><octave>4</octave></pitch><duration>480</duration><lyric><text>tes</text></lyric></note><note><pitch><step>D</step><octave>4</octave></pitch><duration>480</duration><lyric><text>yeux</text></lyric></note></measure></part></score-partwise>").unwrap();
        for profile in [
            PronunciationProfile::Automatic,
            PronunciationProfile::FrenchMillefeuille,
        ] {
            let analysis = convert_batch(
                state.clone(),
                vec![path.clone()],
                false,
                None,
                None,
                None,
                Some(ExportTarget::Ustx),
                Some(profile),
                None,
            )
            .unwrap()
            .remove(0);
            assert!(analysis.ok, "{:?}", analysis.msg);
            let id = analysis.pronunciation_snapshot_id.unwrap();
            let approved = state.plans.lock().unwrap()[&id].snapshot.clone();
            let expected = crate::engine::target::serialize_to(
                ExportTarget::Ustx,
                approved
                    .analysis_outcome
                    .as_ref()
                    .unwrap()
                    .svp
                    .as_ref()
                    .unwrap(),
            )
            .unwrap();
            assert!(!String::from_utf8_lossy(&expected).contains("fr/z"));
            let calls = predictor.0.load(Ordering::Relaxed);
            let direct = root.join(format!("{profile:?}.ustx"));
            export_vocals(
                state.clone(),
                path.clone(),
                direct.to_string_lossy().into_owned(),
                None,
                None,
                Some(ExportTarget::Ustx),
                Some(profile),
                Some(id.clone()),
            )
            .unwrap();
            assert_eq!(std::fs::read(direct).unwrap(), expected);
            let out = root.join(format!("batch-{profile:?}"));
            std::fs::create_dir(&out).unwrap();
            let exported = convert_batch(
                state.clone(),
                vec![path.clone()],
                true,
                Some(out.to_string_lossy().into_owned()),
                None,
                None,
                Some(ExportTarget::Ustx),
                Some(profile),
                Some(HashMap::from([(path.clone(), id.clone())])),
            )
            .unwrap()
            .remove(0);
            assert!(exported.ok, "{:?}", exported.msg);
            assert_eq!(std::fs::read(exported.out.unwrap()).unwrap(), expected);
            let bundle = export_bundle_service(
                state.clone(),
                path.clone(),
                root.join(format!("bundle-{profile:?}.versebundle"))
                    .to_string_lossy()
                    .into_owned(),
                None,
                None,
                None,
                Some(ExportTarget::Ustx),
                Some(profile),
                Some(id),
                tauri::ipc::Channel::new(|_| Ok(())),
                Some(crate::bundle::tests::successful_renderer()),
            )
            .unwrap();
            let native: serde_yaml::Value =
                serde_yaml::from_slice(&std::fs::read(bundle.project_path).unwrap()).unwrap();
            let direct: serde_yaml::Value = serde_yaml::from_slice(&expected).unwrap();
            assert_eq!(native["voice_parts"], direct["voice_parts"]);
            assert_eq!(predictor.0.load(Ordering::Relaxed), calls);
        }
        assert_eq!(predictor.0.load(Ordering::Relaxed), 2);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    #[ignore = "requires VERSE_COMPLETE_SOURCE, VERSE_MUSESCORE_GATE and a new VERSE_COMPLETE_OUTPUT_DIR"]
    fn supplied_complete_export_uses_frozen_app_snapshot_through_native_audio() {
        let path = std::env::var("VERSE_COMPLETE_SOURCE").expect("required real score");
        let renderer = std::env::var("VERSE_MUSESCORE_GATE").expect("required native renderer");
        let root = PathBuf::from(
            std::env::var_os("VERSE_COMPLETE_OUTPUT_DIR").expect("required new receipt directory"),
        );
        std::fs::create_dir(&root).expect("receipt directory must not exist");
        let source_bytes = std::fs::read(&path).unwrap();
        let before_hash = super::super::hash(&source_bytes);
        assert_eq!(
            before_hash, "c688a0d62fd63c0157f2bc84266328da24355ee7b49d7291e930086f743f4b48",
            "pin the reported legacy score"
        );
        let state = Arc::new(AppState::new(root.join("memory")));
        for target in [ExportTarget::Ustx, ExportTarget::Svp] {
            let analysis = convert_batch(
                state.clone(),
                vec![path.clone()],
                false,
                None,
                None,
                None,
                Some(target),
                Some(PronunciationProfile::Automatic),
                None,
            )
            .unwrap()
            .remove(0);
            assert!(analysis.ok, "{:?}", analysis.msg);
            assert_eq!(analysis.n_parts, 6);
            let expected = super::super::observed_projection().unwrap().0;
            assert_eq!(expected.tracks.len(), 4);
            let expected_bytes = crate::engine::target::serialize_to(target, &expected).unwrap();
            let snapshot_id = analysis.pronunciation_snapshot_id.unwrap();
            let events = Arc::new(Mutex::new(Vec::<serde_json::Value>::new()));
            let sink = events.clone();
            let channel = tauri::ipc::Channel::new(move |body| {
                if let tauri::ipc::InvokeResponseBody::Json(json) = body {
                    sink.lock()
                        .unwrap()
                        .push(serde_json::from_str(&json).unwrap());
                }
                Ok(())
            });
            let destination = root.join(format!("Real-{}.versebundle", target.extension()));
            let started = std::time::Instant::now();
            let result = export_bundle_service(
                state.clone(),
                path.clone(),
                destination.to_string_lossy().into_owned(),
                None,
                None,
                Some(renderer.clone()),
                Some(target),
                Some(PronunciationProfile::Automatic),
                Some(snapshot_id),
                channel,
                None,
            )
            .unwrap();
            let elapsed = started.elapsed().as_secs_f64();
            assert_eq!(result.stem_count, 6);
            assert_eq!(std::fs::read(&result.source_path).unwrap(), source_bytes);
            assert_eq!(
                super::super::hash(&std::fs::read(&path).unwrap()),
                before_hash
            );
            let saved = std::fs::read(&result.project_path).unwrap();
            match target {
                ExportTarget::Ustx => {
                    let saved: serde_yaml::Value = serde_yaml::from_slice(&saved).unwrap();
                    let direct: serde_yaml::Value =
                        serde_yaml::from_slice(&expected_bytes).unwrap();
                    assert_eq!(saved["voice_parts"], direct["voice_parts"]);
                    assert_eq!(saved["tempos"], direct["tempos"]);
                    assert_eq!(saved["wave_parts"].as_sequence().unwrap().len(), 7);
                }
                ExportTarget::Svp => {
                    let saved: serde_json::Value = serde_json::from_slice(&saved).unwrap();
                    let direct: serde_json::Value =
                        serde_json::from_slice(&expected_bytes).unwrap();
                    assert_eq!(
                        &saved["tracks"].as_array().unwrap()[..expected.tracks.len()],
                        direct["tracks"].as_array().unwrap()
                    );
                    assert_eq!(saved["time"], direct["time"]);
                    assert_eq!(saved["tracks"].as_array().unwrap().len(), 11);
                }
            }
            if target == ExportTarget::Ustx {
                let memory = Memory::open(&state.root).unwrap();
                let references = memory.references().unwrap();
                assert_eq!(references.len(), 1);
                let reference = memory.reference(&references[0].id).unwrap();
                assert_eq!(reference.export_sha256, super::super::hash(&saved));
                assert!(!reference.words.is_empty());
            }
            let manifest: serde_json::Value =
                serde_json::from_slice(&std::fs::read(&result.manifest_path).unwrap()).unwrap();
            assert_eq!(manifest["audio"]["coverage"]["complete"], true);
            let events = events.lock().unwrap();
            assert_eq!(events.last().unwrap()["phase"], "finished");
            assert_eq!(events.last().unwrap()["completed"], 10);
            let receipt = serde_json::json!({"target":target.extension(),"sourceSha256":before_hash,"elapsedSeconds":elapsed,"pronunciationDeadlineSeconds":BUNDLE_PREPARATION_TIMEOUT.as_secs(),"completedAfterPronunciationDeadline":elapsed>BUNDLE_PREPARATION_TIMEOUT.as_secs_f64(),"aggregateRendererLimitSeconds":crate::renderer::DEFAULT_RENDER_TIMEOUT.as_secs(),"sourceParts":6,"vocalTracks":4,"projectedLyrics":analysis.placed,"stems":6,"completeSnapshotBoundExport":true,"vocalContentAndTempoPreserved":true,"sourceUnchanged":true,"events":*events,"bundle":destination});
            std::fs::write(
                root.join(format!("verification-{}.json", target.extension())),
                serde_json::to_vec_pretty(&receipt).unwrap(),
            )
            .unwrap();
            eprintln!("{receipt}");
        }
    }

    #[test]
    fn exports_refuse_missing_unknown_or_wrong_signature_snapshot_ids() {
        let (root, state, path, signature) = state();
        let operation = state.operation().unwrap();
        let snapshot = state
            .new_plan(
                &path,
                signature.clone(),
                Arc::new(super::super::memory::CorrectionSet::new(vec![]).unwrap()),
                operation.work.clone(),
            )
            .unwrap();
        for (id, requested_signature) in [
            (None, signature.as_str()),
            (Some("unknown-analysis"), signature.as_str()),
            (Some(snapshot.id.as_str()), "different-export-options"),
        ] {
            assert_eq!(
                state
                    .export_plan(id, &path, requested_signature, operation.work.clone())
                    .err()
                    .unwrap()
                    .code,
                "PRONUNCIATION_SNAPSHOT_STALE"
            );
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn cancelled_or_expired_direct_exports_create_no_output() {
        for target in [ExportTarget::Svp, ExportTarget::Ustx] {
            for cancelled in [true, false] {
                let (root, state, path, signature) = state();
                let approved = analysed(&state, &path);
                let operation = state.operation().unwrap();
                let mut snapshot = state
                    .export_plan(
                        Some(&approved.id),
                        &path,
                        &signature,
                        operation.work.clone(),
                    )
                    .unwrap();
                if cancelled {
                    state.cancel_running().unwrap();
                } else {
                    Arc::make_mut(&mut snapshot).work.deadline = std::time::Instant::now();
                }
                let output = root.join(format!("cancelled.{}", target.extension()));
                let error = with_snapshot(snapshot, || {
                    crate::export_svp(
                        path,
                        output.to_string_lossy().into_owned(),
                        None,
                        None,
                        Some(target),
                        Some(PronunciationProfile::Automatic),
                    )
                })
                .unwrap_err();
                assert_eq!(
                    error.code,
                    if cancelled {
                        "PRONUNCIATION_CANCELLED"
                    } else {
                        "PRONUNCIATION_DEADLINE"
                    }
                );
                assert!(!output.exists());
                assert!(Memory::open(&state.root)
                    .unwrap()
                    .references()
                    .unwrap()
                    .is_empty());
                drop(operation);
                std::fs::remove_dir_all(root).unwrap();
            }
        }
    }

    #[test]
    fn delayed_export_has_fresh_work_and_source_memory_changes_are_refused() {
        let (root, state, path, signature) = state();
        let operation = state.operation().unwrap();
        let snapshot = analysed(&state, &path);
        let id = snapshot.id.clone();
        let bytes = std::fs::read(&path).unwrap();
        let midi = crate::engine::musicxml::parse(&bytes).unwrap();
        let outcome = crate::engine::convert::convert_midi_with_snapshot(
            &midi,
            "english",
            None,
            ExportTarget::Ustx,
            PronunciationProfile::Automatic,
            None,
        );
        let original =
            crate::engine::target::serialize_to(ExportTarget::Ustx, outcome.svp.as_ref().unwrap())
                .unwrap();
        {
            let mut plans = state.plans.lock().unwrap();
            let snapshot = Arc::make_mut(&mut plans.get_mut(&id).unwrap().snapshot);
            snapshot.work.deadline = std::time::Instant::now() - Duration::from_secs(31);
            snapshot.expected_projection_sha256 = Some(hash(&original));
            snapshot.sealed = true;
        }
        let export_operation = state.operation().unwrap();
        let export = state
            .export_plan(Some(&id), &path, &signature, export_operation.work.clone())
            .unwrap();
        assert!(export.work.check().is_ok());
        with_snapshot(export.clone(), || {
            super::super::check_source(&bytes).unwrap();
            let result = crate::engine::convert::convert_midi_with_snapshot(
                &midi,
                "english",
                None,
                ExportTarget::Ustx,
                PronunciationProfile::Automatic,
                Some(&export),
            );
            super::super::observe_projection(&result, ExportTarget::Ustx).unwrap();
            let output = root.join("delayed.ustx");
            crate::export_svp(
                path.clone(),
                output.to_string_lossy().into_owned(),
                None,
                None,
                Some(ExportTarget::Ustx),
                Some(PronunciationProfile::Automatic),
            )
            .unwrap();
            assert!(output.is_file());
        });
        std::fs::write(&path, b"changed source").unwrap();
        assert_eq!(
            state
                .export_plan(Some(&id), &path, &signature, export_operation.work.clone())
                .err()
                .unwrap()
                .code,
            "PRONUNCIATION_SNAPSHOT_STALE"
        );
        std::fs::write(&path, &bytes).unwrap();
        let word = outcome.pronunciation_words[0].clone();
        let mut correction = Correction {
            id: String::new(),
            fingerprint: String::new(),
            word,
            before: super::super::source_map::Reading {
                authority: None,
                aliases: None,
                language: Some(super::super::Language::English),
                phonemizer: super::super::Language::English.native_name().into(),
                lexical_reading: Some("hello".into()),
                phones: None,
                alphabet: None,
            },
            after: super::super::source_map::Reading {
                authority: None,
                aliases: None,
                language: Some(super::super::Language::French),
                phonemizer: super::super::Language::French.native_name().into(),
                lexical_reading: Some("hello".into()),
                phones: None,
                alphabet: None,
            },
            dialect: None,
            accepted_variant: None,
            scope: Scope::CompatibleContext,
            target: "ustx".into(),
            profile: "automatic".into(),
            voice: None,
            provenance: super::super::memory::Provenance {
                source_sha256: hash(&bytes),
                export_sha256: hash(&original),
                corrected_sha256: hash(b"corrected"),
                confirmed_after_listening: true,
                symbol_validation: "unknown".into(),
                policy: super::super::POLICY.into(),
                observed_singer: None,
            },
        };
        correction.seal().unwrap();
        Memory::open(&state.root)
            .unwrap()
            .store(&[correction], true)
            .unwrap();
        assert_eq!(
            state
                .export_plan(Some(&id), &path, &signature, export_operation.work.clone())
                .err()
                .unwrap()
                .code,
            "PRONUNCIATION_SNAPSHOT_STALE"
        );
        drop(export_operation);
        drop(operation);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn cancel_command_reaches_the_registered_fresh_export_token() {
        let (root, state, path, signature) = state();
        let analysis = state.operation().unwrap();
        let snapshot = analysed(&state, &path);
        drop(analysis);
        let export_operation = state.operation().unwrap();
        let export = state
            .export_plan(
                Some(&snapshot.id),
                &path,
                &signature,
                export_operation.work.clone(),
            )
            .unwrap();
        let app = tauri::test::mock_app();
        app.manage(state.clone());
        pronunciation_cancel(app.state()).unwrap();
        assert_eq!(
            export.work.check().unwrap_err().code,
            "PRONUNCIATION_CANCELLED"
        );
        assert!(!snapshot.work.cancelled.load(Ordering::Relaxed));
        drop(export_operation);
        assert!(state.active.lock().unwrap().is_empty());
        drop(app);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn repeated_complete_analysis_reuses_quota_and_release_recovers() {
        let (root, state, path, signature) = state();
        let snapshot = analysed(&state, &path);
        for _ in 0..5 {
            assert_eq!(analysed(&state, &path).id, snapshot.id);
        }
        assert_eq!(state.plans.lock().unwrap().len(), 1);
        let original = state.plans.lock().unwrap()[&snapshot.id].snapshot.clone();
        let draft = state
            .new_plan(
                &path,
                signature.clone(),
                original.corrections.clone(),
                Work::new(Duration::from_secs(30)),
            )
            .unwrap();
        assert!(!draft.sealed);
        assert!(state
            .export_plan(
                Some(&original.id),
                &path,
                &signature,
                Work::new(Duration::from_secs(30))
            )
            .is_ok());
        {
            let mut plans = state.plans.lock().unwrap();
            let plan = plans[&snapshot.id].clone();
            for i in 0..127 {
                plans.insert(format!("prior-{i}"), plan.clone());
            }
        }
        assert!(Arc::ptr_eq(&original, &analysed(&state, &path)));
        assert_eq!(
            state
                .publish_plan(signature, (*draft).clone(), hash(b"different projection"))
                .err()
                .unwrap()
                .code,
            "PRONUNCIATION_SNAPSHOT_LIMIT"
        );
        let ids: Vec<_> = state.plans.lock().unwrap().keys().cloned().collect();
        state.release(&ids).unwrap();
        assert!(analysed(&state, &path).sealed);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn native_batch_keeps_successes_around_missing_and_stale_middle_files() {
        let (root, state, path, _) = state();
        let bytes = std::fs::read(&path).unwrap();
        let middle = root.join("middle.xml").to_string_lossy().to_string();
        let last = root.join("last.xml").to_string_lossy().to_string();
        std::fs::write(&last, &bytes).unwrap();
        let app = tauri::test::mock_app();
        app.manage(state.clone());
        let paths = vec![path.clone(), middle.clone(), last.clone()];
        let run = |write, ids, out| {
            tauri::async_runtime::block_on(pronunciation_convert_files(
                app.state(),
                paths.clone(),
                write,
                out,
                None,
                None,
                Some(ExportTarget::Ustx),
                Some(PronunciationProfile::Automatic),
                ids,
                None,
            ))
        };
        let result = run(false, None, None).unwrap();
        assert_eq!(
            result.iter().map(|r| r.ok).collect::<Vec<_>>(),
            vec![true, false, true]
        );
        std::fs::write(&middle, &bytes).unwrap();
        let analysed = run(false, None, None).unwrap();
        let ids = analysed
            .iter()
            .map(|r| (r.path.clone(), r.pronunciation_snapshot_id.clone().unwrap()))
            .collect();
        std::fs::write(&middle, b"changed source").unwrap();
        let out = root.join("outputs");
        std::fs::create_dir(&out).unwrap();
        let result = run(true, Some(ids), Some(out.to_string_lossy().into_owned())).unwrap();
        assert_eq!(
            result.iter().map(|r| r.ok).collect::<Vec<_>>(),
            vec![true, false, true]
        );
        assert_eq!(
            result[1].error.as_ref().unwrap().code,
            "PRONUNCIATION_SNAPSHOT_STALE"
        );
        assert!(Path::new(result[0].out.as_ref().unwrap()).is_file());
        assert!(Path::new(result[2].out.as_ref().unwrap()).is_file());
        assert!(!out.join("middle_LYRICS.ustx").exists());
        assert_eq!(
            Memory::open(&state.root)
                .unwrap()
                .references()
                .unwrap()
                .len(),
            2
        );
        drop(app);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn snapshot_bound_complete_export_retains_real_words_after_the_computation_deadline() {
        use crate::renderer::{
            AudioRenderer, RenderError, RenderLimits, RenderedAudio, RendererCapabilities,
        };
        struct WaitForExpiry(Arc<dyn AudioRenderer>);
        impl AudioRenderer for WaitForExpiry {
            fn capabilities(&self) -> &RendererCapabilities {
                self.0.capabilities()
            }
            fn convert_to_mscz(
                &self,
                input: &Path,
                output: &Path,
                limits: &RenderLimits,
            ) -> Result<Vec<u8>, RenderError> {
                self.0.convert_to_mscz(input, output, limits)
            }
            fn render(
                &self,
                input: &Path,
                output: &Path,
                limits: &RenderLimits,
            ) -> Result<RenderedAudio, RenderError> {
                let work = super::super::current_snapshot().unwrap().work.clone();
                std::thread::sleep(
                    work.deadline
                        .saturating_duration_since(std::time::Instant::now())
                        + Duration::from_millis(2),
                );
                assert_eq!(work.check().unwrap_err().code, "PRONUNCIATION_DEADLINE");
                self.0.render(input, output, limits)
            }
            fn render_part(
                &self,
                input: &Path,
                output: &Path,
                limits: &RenderLimits,
            ) -> Result<RenderedAudio, RenderError> {
                self.0.render_part(input, output, limits)
            }
        }
        let (root, state, path, _) = state();
        let approved = analysed(&state, &path);
        let expected = super::super::observed_projection().unwrap().0;
        assert!(!expected.tracks[0].notes.is_empty());
        let direct = crate::engine::target::serialize_to(ExportTarget::Ustx, &expected).unwrap();
        let result = export_bundle_service(
            state.clone(),
            path.clone(),
            root.join("long-audio.versebundle")
                .to_string_lossy()
                .into_owned(),
            None,
            None,
            None,
            Some(ExportTarget::Ustx),
            Some(PronunciationProfile::Automatic),
            Some(approved.id.clone()),
            tauri::ipc::Channel::new(|_| Ok(())),
            Some(Arc::new(WaitForExpiry(
                crate::bundle::tests::successful_renderer(),
            ))),
        )
        .unwrap();
        let saved = std::fs::read(&result.project_path).unwrap();
        let native: serde_yaml::Value = serde_yaml::from_slice(&saved).unwrap();
        let direct: serde_yaml::Value = serde_yaml::from_slice(&direct).unwrap();
        assert_eq!(native["voice_parts"], direct["voice_parts"]);
        let memory = Memory::open(&state.root).unwrap();
        let refs = memory.references().unwrap();
        assert_eq!(refs.len(), 1);
        let reference = memory.reference(&refs[0].id).unwrap();
        assert!(!reference.words.is_empty());
        assert_eq!(reference.export_sha256, super::super::hash(&saved));
        assert_eq!(
            reference.source_sha256,
            super::super::hash(&std::fs::read(&path).unwrap())
        );
        assert_eq!(reference.snapshot_id, approved.id);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn native_exports_retain_references_refuse_divergence_and_guard_listening() {
        let (root, mut state, path, _) = state();
        Arc::get_mut(&mut state).unwrap().test_renderer =
            Some(crate::bundle::tests::successful_renderer());
        let app = tauri::test::mock_app();
        app.manage(state.clone());
        let result = tauri::async_runtime::block_on(pronunciation_convert_files(
            app.state(),
            vec![path.clone()],
            false,
            None,
            None,
            None,
            Some(ExportTarget::Ustx),
            Some(PronunciationProfile::Automatic),
            None,
            None,
        ))
        .unwrap()
        .remove(0);
        let id = result.pronunciation_snapshot_id.unwrap();
        let direct = root.join("direct.ustx");
        let vocal = |target: PathBuf| {
            tauri::async_runtime::block_on(pronunciation_export_svp(
                app.state(),
                path.clone(),
                target.to_string_lossy().into_owned(),
                None,
                None,
                Some(ExportTarget::Ustx),
                Some(PronunciationProfile::Automatic),
                Some(id.clone()),
            ))
        };
        vocal(direct.clone()).unwrap();
        let refs = Memory::open(&state.root).unwrap().references().unwrap();
        assert_eq!(refs.len(), 1);
        let bundle = tauri::async_runtime::block_on(pronunciation_export_bundle(
            app.state(),
            path.clone(),
            root.join("bundle.versebundle")
                .to_string_lossy()
                .into_owned(),
            None,
            None,
            None,
            Some(ExportTarget::Ustx),
            Some(PronunciationProfile::Automatic),
            Some(id.clone()),
            tauri::ipc::Channel::new(|_| Ok(())),
        ))
        .unwrap();
        let memory = Memory::open(&state.root).unwrap();
        let references = memory.references().unwrap();
        assert_eq!(references.len(), 2);
        for reference in references {
            memory.reference(&reference.id).unwrap();
        }
        assert!(Path::new(&bundle.project_path).is_file());
        let corrected = root.join("corrected.ustx");
        let mut doc: serde_yaml::Value =
            serde_yaml::from_slice(&std::fs::read(&direct).unwrap()).unwrap();
        doc["voice_parts"][0]["notes"][0]["phoneme_overrides"] =
            serde_yaml::from_str("- index: 0\n  phoneme: bank-alias").unwrap();
        std::fs::write(&corrected, serde_yaml::to_string(&doc).unwrap()).unwrap();
        let review = tauri::async_runtime::block_on(pronunciation_compare(
            app.state(),
            refs[0].id.clone(),
            corrected.to_string_lossy().into_owned(),
        ))
        .unwrap();
        let selection = |listened| {
            vec![Confirmation {
                correction_id: review.proposals[0].id.clone(),
                scope: Scope::OccurrenceOnly,
                listened,
            }]
        };
        let confirm = |listened| {
            tauri::async_runtime::block_on(pronunciation_confirm(
                app.state(),
                refs[0].id.clone(),
                corrected.to_string_lossy().into_owned(),
                selection(listened),
            ))
        };
        assert_eq!(
            confirm(false).unwrap_err().code,
            "PRONUNCIATION_CONFIRMATION_REQUIRED"
        );
        assert!(Memory::open(&state.root)
            .unwrap()
            .snapshot()
            .unwrap()
            .is_empty());
        confirm(true).unwrap();
        assert_eq!(
            Memory::open(&state.root).unwrap().snapshot().unwrap().len(),
            1
        );
        // Reanalyse after confirmation, then corrupt only the approved projection proof.
        let fresh = analysed(&state, &path);
        {
            let mut plans = state.plans.lock().unwrap();
            Arc::make_mut(&mut plans.get_mut(&fresh.id).unwrap().snapshot)
                .expected_projection_sha256 = Some(hash(b"divergent projection"));
        }
        let refused = root.join("refused.ustx");
        let error = tauri::async_runtime::block_on(pronunciation_export_svp(
            app.state(),
            path.clone(),
            refused.to_string_lossy().into_owned(),
            None,
            None,
            Some(ExportTarget::Ustx),
            Some(PronunciationProfile::Automatic),
            Some(fresh.id.clone()),
        ))
        .unwrap_err();
        assert_eq!(error.code, "PRONUNCIATION_SNAPSHOT_STALE");
        assert!(!refused.exists());
        let refused_bundle = root.join("refused.versebundle");
        let error = tauri::async_runtime::block_on(pronunciation_export_bundle(
            app.state(),
            path.clone(),
            refused_bundle.to_string_lossy().into_owned(),
            None,
            None,
            None,
            Some(ExportTarget::Ustx),
            Some(PronunciationProfile::Automatic),
            Some(fresh.id.clone()),
            tauri::ipc::Channel::new(|_| Ok(())),
        ))
        .unwrap_err();
        assert_eq!(error.code, "PRONUNCIATION_SNAPSHOT_STALE");
        assert!(!refused_bundle.exists());
        drop(memory);
        drop(app);
        std::fs::remove_dir_all(root).unwrap();
    }
}
