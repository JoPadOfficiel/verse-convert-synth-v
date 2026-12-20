// Browser-only regression. React, the App, Settings, storage helpers and Tauri
// adapter are real; only native IPC/dialogs are substituted. No extra test deps.
import React, { act } from "react";
import { createRoot } from "react-dom/client";
import App from "../src/App";
import { ThemeProvider } from "../src/components/theme-provider";
import type { FileResult, ImportedCorrection, PronunciationMemory, PronunciationProfile, PronunciationServiceView } from "../src/lib/tauri";
import packageMetadata from "../package.json";
import "../src/index.css";

const profiles: PronunciationProfile[] = ["automatic", "frenchMillefeuille", "englishArpabet", "spanishDiffSinger", "portugueseDiffSinger", "default"];
const key = "verse.pronunciationProfile";
const runKey = "verse.pronunciationBrowserTest";
type TestResult = { name: string; passed: true };
type Progress = { index: number; restart: boolean; tests: TestResult[]; original: string | null };
let progress: Progress | null = JSON.parse(sessionStorage.getItem(runKey) ?? "null");
let mode: "accept" | "reject" | "pending" = "accept";
let finishPending: (() => void) | undefined;
let correctedDialogPath: string | null = "/test/choir-edited.ustx";
let comparisonMode: "accept" | "reject" | "pending" = "accept";
let finishComparison: (() => void) | undefined;
const callbacks = new Map<number, (event: unknown) => void>();
const listeners = new Map<number, { event: string; handler: number }>();
let listenerId = 0;
let delayListenerCompletion = false;
const pendingListenerCompletions: (() => void)[] = [];
let comparisonProposals: ImportedCorrection[] = [];
let savedCorrection: ImportedCorrection | undefined;
const correctionStatuses: Record<string, string> = {};
let cancelSaveDialog = false;
let saveDestination = "/test/export.ustx";
let chosenDirectory = "/test/folder-a";
let failNextMemoryRead = false;
let receivedCorrection: ImportedCorrection | undefined;
let statusMode: "accept" | "pending" = "accept";
let finishLecturaStatus: (() => void) | undefined;
const nativeVersion = "7.8.9-native-test";
let lookupFailure = false;
let retryReturnsClean = true;
let lecturaStatus: PronunciationServiceView = {
  lectura: {
    state: "available",
    version: "v1",
    validatedVersions: ["v1"],
    readUnit: "caracteres",
    maxCharactersPerRequest: 2000,
    dailyCharactersPerIp: 200000,
    reset: "chaque jour à minuit UTC",
    message: null,
    services: [
      { name: "lexique", state: "ouvert", unit: "requetes", maxPerRequest: 1, maxPerRequestUnit: null, dailyQuotaPerIp: 3000 },
      { name: "lire", state: "ouvert", unit: "caracteres", maxPerRequest: 2000, maxPerRequestUnit: null, dailyQuotaPerIp: 200000 },
      { name: "ecrire", state: "ouvert", unit: "caracteres", maxPerRequest: 2000, maxPerRequestUnit: null, dailyQuotaPerIp: 100000 },
      { name: "corriger", state: "ouvert", unit: "caracteres", maxPerRequest: 1000, maxPerRequestUnit: null, dailyQuotaPerIp: 20000 },
      { name: "traduction", state: "ouvert", unit: "caracteres", maxPerRequest: 2000, maxPerRequestUnit: null, dailyQuotaPerIp: 50000 },
      { name: "synthese", state: "ouvert", unit: "secondes", maxPerRequest: 300, maxPerRequestUnit: "caracteres", dailyQuotaPerIp: 300 },
      { name: "reconnaissance", state: "ouvert", unit: "secondes", maxPerRequest: 60, maxPerRequestUnit: null, dailyQuotaPerIp: 600 },
    ],
  },
  usageAvailable: true,
  usageWarning: null,
  usage: [{ utcDay: Math.floor(Date.now() / 86_400_000), statusRequests: 1, lireRequests: 2, lireCharacters: 14, sourcesAnalyzed: 2, retries: 0, exports: 0 }],
};
const advertisedLecturaServices = lecturaStatus.lectura.services;
let versionMode: "accept" | "reject" | "pending" = "accept";
const pendingVersions: { resolve: (version: string) => void; reject: (error: Error) => void }[] = [];
const calls: { command: string; payload: Record<string, unknown> }[] = [];
const root = createRoot(document.getElementById("root")!);
const results = document.getElementById("test-results")!;
const runButton = document.getElementById("run-tests") as HTMLButtonElement;

function check(ok: unknown, message: string): asserts ok {
  if (!ok) throw new Error(message);
}
function record(name: string) {
  progress!.tests.push({ name, passed: true });
  results.textContent = `${progress!.tests.length} checks passed. ${name}`;
}
function fixture(
  profile: unknown,
  path = "/test/song.mscz",
  liaisonFailed = lookupFailure,
  snapshot = `browser-frozen:${path}`,
): FileResult {
  const lookupWarnings = liaisonFailed && path.endsWith("limit.mscz")
    ? [{ code: "ENGLISH_READING_PHRASE_LIMIT", severity: "warning" as const, message: "Reading phrase exceeds the request limit.", sourceId: "note" }]
    : liaisonFailed && path.endsWith("word.mscz")
    ? [{ code: "FRENCH_READING_WORD_FALLBACK", severity: "warning" as const, message: "The local pronunciation was retained.", sourceId: "note:mscx:staff:2:measure:18:voice:0" }]
    : liaisonFailed
    ? path.endsWith("retry.mscz")
      ? [
          { code: "FRENCH_READING_WORD_FALLBACK", severity: "warning" as const, message: "Local reading retained.", sourceId: "word" },
          { code: "ENGLISH_READING_LOOKUP_FAILED", severity: "warning" as const, message: "Lectura returned HTTP 429; local English reading retained. Retry after 12 seconds.", sourceId: "note" },
          { code: "FRENCH_LIAISON_PHRASE_LIMIT", severity: "warning" as const, message: "Lectura French phrase exceeds v1 request limits; local pronunciation retained.", sourceId: "note" },
        ]
      : path.endsWith("fallback.mscz")
        ? [
            { code: "FRENCH_LIAISON_LOOKUP_FAILED", severity: "warning" as const, message: "Lectura returned HTTP 429; local French reading retained. Retry after 12 seconds.", sourceId: "note" },
            { code: "ENGLISH_READING_LOOKUP_FAILED", severity: "warning" as const, message: "Lectura returned HTTP 429; local English reading retained. Retry after 12 seconds.", sourceId: "note" },
            { code: "FRENCH_LIAISON_PHRASE_LIMIT", severity: "warning" as const, message: "Lectura French phrase exceeds v1 request limits; local pronunciation retained.", sourceId: "note" },
            { code: "ENGLISH_READING_PHRASE_LIMIT", severity: "warning" as const, message: "Lectura English phrase exceeds v1 request limits; local pronunciation retained.", sourceId: "note" },
          ]
        : profile === "englishArpabet"
          ? [{ code: "ENGLISH_READING_LOOKUP_FAILED", severity: "warning" as const, message: "Lectura returned HTTP 429; local English reading retained. Retry after 12 seconds.", sourceId: "note" }]
          : [{ code: "FRENCH_LIAISON_LOOKUP_FAILED", severity: "warning" as const, message: "Lectura returned HTTP 429; local French reading retained. Retry after 12 seconds.", sourceId: "note" }]
    : [];
  return {
    path,
    name: path === "/test/song.mscz" ? `Accepted ${profile}` : path.split("/").pop()!,
    ok: true, error: null, msg: null,
    nParts: 1, nVoices: 1, nTracks: 1, placed: 1, tracks: [],
    parts: [{ sourceId: "part", part: "Voice", staves: 1, voices: 1, trackIds: [0],
      vocalCandidateTrackIds: [0], sourceTrackIds: ["track"], notes: 1, placed: 1,
      sourceRole: "vocal", exportRepresentation: "vocalNotes", requiresVoiceAssignment: true,
      hasAudioStem: false, lyricStatus: { state: "sourceOwned", sourceTextCount: 1,
        projectedTextCount: 1, explicitEmptyCount: 0, continuationCount: 0, unsupportedCount: 0 },
      warnings: [
        { code: "TEST_VERDICT", severity: "info", message: `Verdict ${profile}`, sourceId: "note" },
        ...lookupWarnings,
      ] }],
    audioStatus: { state: "notRendered" }, requiresVoiceAssignment: true,
    bundleReady: true, warnings: [], out: null, pronunciationSnapshotId: snapshot,
  };
}

function fileCard(name: string): HTMLElement {
  const card = [...document.querySelectorAll<HTMLElement>("#root .rounded-lg.border.bg-card")]
    .find((element) => element.textContent?.includes(name));
  check(card, `Missing file card for ${name}`);
  return card;
}
async function clickInFile(name: string, label: string) {
  const card = fileCard(name);
  const element = [...card.querySelectorAll<HTMLButtonElement>("button")]
    .find((candidate) => candidate.textContent?.trim().startsWith(label));
  check(element, `Missing ${label} in ${name}`);
  check(!element.disabled, `Disabled ${label} in ${name}`);
  await act(async () => { element.click(); });
}

Object.assign(window, {
  IS_REACT_ACT_ENVIRONMENT: true,
  __TAURI_EVENT_PLUGIN_INTERNALS__: { unregisterListener() {} },
  __TAURI_INTERNALS__: {
    metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main" } },
    transformCallback: (() => { let id = 0; return (callback: (event: unknown) => void) => { callbacks.set(++id, callback); return id; }; })(),
    unregisterCallback(id: number) { callbacks.delete(id); },
    async invoke(command: string, payload: Record<string, unknown> = {}) {
      calls.push({ command, payload });
      switch (command) {
        case "plugin:app|version":
          if (versionMode === "reject") throw new Error("Injected native version rejection");
          if (versionMode === "pending") return new Promise<string>((resolve, reject) => { pendingVersions.push({ resolve, reject }); });
          return nativeVersion;
        case "pronunciation_memory": { if (failNextMemoryRead) { failNextMemoryRead = false; throw new Error("Injected memory refresh failure"); } const memory: PronunciationMemory = {
          baseline: "verse-lingua-lexical-context-v1", references: [{ id: "other-reference", exportSha256: "other-export-hash", sourceLabel: "Other score.mscz", exportLabel: "Other score.ustx", createdAtUnixSeconds: 1791190000 }, { id: "export-reference", exportSha256: "source-export-hash", sourceLabel: "Choir original.mscz", exportLabel: "Choir reviewed export.ustx", createdAtUnixSeconds: 1791190000 }],
          history: [{ status: correctionStatuses["imported-correction"] ?? "pending", correction: {
            id: "imported-correction", fingerprint: "fingerprint", scope: "compatible_context", voice: { singer: "Reviewed singer", inventory_sha256: "duration-and-acoustic-inventory", configuration_sha256: "voice-configuration" },
            word: { id: "word", key: "ciel", original: ["ciel"], members: ["word"], context: ["le", "ciel", "bleu"], context_target: 1, attacks: 1, manual: false, owner: { track: "track", part: "P1", staff: "1", voice: "2", occurrence: 3, segment: 1, lane: "lyrics", verse: 2 } },
            before: { language: "en", phonemizer: "DiffSinger English Phonemizer", lexical_reading: "ciel", phones: ["en/s", "en/iy", "en/l"], alphabet: "cmu39" },
            after: { language: "fr", phonemizer: "DiffSinger French Millefeuille Phonemizer", lexical_reading: "ciel", phones: ["fr/s", "fr/y", "fr/ae", "fr/l"], alphabet: "millefeuille" },
            provenance: { source_sha256: "source-hash", export_sha256: "export-hash", corrected_sha256: "corrected-hash", confirmed_after_listening: true, symbol_validation: "unknown", policy: "verse-pronunciation-v1", observed_singer: "Observed singer only" },
          } }],
        }; comparisonProposals = [{ ...memory.history[0].correction, id: "reviewed-correction", scope: "occurrence_only" }]; if (savedCorrection) memory.history.push({ status: "active", correction: savedCorrection }); if (receivedCorrection) memory.history.push({ status: "pending", correction: receivedCorrection }); return memory; }
        case "pronunciation_set_status": correctionStatuses[payload.id as string] = payload.status as string; return null;
        case "pronunciation_confirm": savedCorrection = { ...comparisonProposals[0], provenance: { ...comparisonProposals[0].provenance, confirmed_after_listening: true } }; return null;
        case "pronunciation_exchange": if (payload.import) { receivedCorrection = { ...comparisonProposals[0], id: "received-json-correction", word: { ...comparisonProposals[0].word, key: "azur", original: ["azur"], context: ["le", "ciel", "azur"], context_target: 2 }, provenance: { ...comparisonProposals[0].provenance, confirmed_after_listening: false } }; } return null;
        case "pronunciation_compare":
          if (comparisonMode === "reject") throw new Error("Injected comparison rejection");
          if (comparisonMode === "pending") await new Promise<void>((resolve) => { finishComparison = resolve; });
          return { reference_id: payload.referenceId, corrected_sha256: "edited-hash", proposals: comparisonProposals, diagnostics: [] };
        case "pronunciation_release_snapshots": return null;
        case "plugin:event|listen": {
          const id = ++listenerId;
          listeners.set(id, { event: payload.event as string, handler: payload.handler as number });
          if (delayListenerCompletion && payload.event === "tauri://drag-leave") await new Promise<void>((resolve) => { pendingListenerCompletions.push(resolve); });
          return id;
        }
        case "plugin:event|unlisten": listeners.delete(payload.eventId as number); return null;
        case "plugin:window|inner_size": return { width: 1000, height: 760 };
        case "plugin:window|scale_factor": return 1;
        case "renderer_status": return { state: "missing", configured: false, provider: null,
          version: null, fullScoreMix: false, message: "Browser test: native renderer is mocked." };
        case "pronunciation_lectura_status":
          if (statusMode === "pending") {
            return new Promise<PronunciationServiceView>((resolve) => {
              finishLecturaStatus = () => resolve(lecturaStatus);
            });
          }
          return lecturaStatus;
        case "pronunciation_usage_history": return {
          usage: lecturaStatus.usage,
          usageAvailable: lecturaStatus.usageAvailable,
          usageWarning: lecturaStatus.usageWarning,
        };
        case "pronunciation_set_lectura_version":
          if (payload.version !== "auto" && !lecturaStatus.lectura.validatedVersions.includes(String(payload.version))) {
            throw new Error("Unvalidated Lectura version");
          }
          return null;
        case "plugin:dialog|open": return (payload.options as { directory?: boolean }).directory ? chosenDirectory : (payload.options as { multiple: boolean }).multiple ? ["/test/song.mscz"] : correctedDialogPath;
        case "plugin:dialog|save": return cancelSaveDialog ? null : (payload.options as { defaultPath?: string }).defaultPath === "pronunciation-corrections.json" ? "/test/developer-corrections.json" : saveDestination;
        case "pronunciation_export_svp": return "/test/export.ustx";
        case "pronunciation_export_bundle": return {
          bundlePath: payload.target as string,
          projectPath: "/test/export.ustx",
          audioPath: "/test/audio.wav",
          audioPaths: ["/test/audio.wav"],
          stemCount: 1,
          sourcePath: payload.path as string,
          manifestPath: "/test/manifest.json",
          renderer: { provider: "MuseScore", version: "4", major: 4, executableSha256: "test", fullScoreMix: true, capabilities: [] },
          audioDurationSeconds: 1,
          audioSampleRate: 48000,
          audioChannels: 2,
          warnings: [],
        };
        case "pronunciation_retry_analysis": {
          const retried = fixture(payload.pronunciationProfile, payload.path as string, false, `browser-retry:${payload.path}`);
          if (retryReturnsClean) return retried;
          const error = {
            code: "FRENCH_LIAISON_LOOKUP_FAILED",
            message: "Lectura liaison response failed v1 alignment checks; local liaison rules retained.",
          };
          return {
            ...retried, ok: false, error, msg: error.message,
            pronunciationSnapshotId: payload.snapshotId,
          };
        }
        case "pronunciation_convert_files":
          if (mode === "reject") throw new Error("Injected reanalysis rejection");
          if (mode === "pending") await new Promise<void>((resolve) => { finishPending = resolve; });
          return ((payload.paths as string[] | undefined) ?? ["/test/song.mscz"])
            .map((path) => fixture(payload.pronunciationProfile, path, payload.useLectura !== false && lookupFailure));
        default: throw new Error(`Unexpected native command: ${command}`);
      }
    },
  },
});

async function mount() {
  await act(async () => { root.render(<React.StrictMode><ThemeProvider><App /></ThemeProvider></React.StrictMode>); });
}
function header() {
  const select = document.querySelector<HTMLSelectElement>('header select[aria-label="Pronunciation"]');
  check(select, "Pronunciation selector must be in the header");
  check(select.closest("header")!.querySelector('button[title="Theme"]'), "Theme must remain beside pronunciation");
  return select;
}
function button(text: string) {
  const found = [...document.querySelectorAll<HTMLButtonElement>("#root button")]
    .find((b) => b.textContent?.trim().startsWith(text) || b.title === text);
  check(found, `Missing button: ${text}`);
  return found;
}
async function click(text: string) {
  const element = button(text);
  check(!element.disabled, `Disabled button: ${text}`);
  await act(async () => { element.click(); });
}
async function clickAndFlush(text: string) {
  const element = button(text);
  check(!element.disabled, `Disabled button: ${text}`);
  await act(async () => {
    element.click();
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}
async function selectValue(select: HTMLSelectElement, value: string) {
  check(!select.disabled, `Disabled selector: ${select.id}`);
  await act(async () => {
    select.value = value;
    select.dispatchEvent(new Event("change", { bubbles: true }));
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}
async function drop(paths: string[]) {
  await act(async () => {
    for (const [id, listener] of [...listeners]) {
      if (listener.event === "tauri://drag-drop") callbacks.get(listener.handler)?.({ id, event: listener.event, payload: { paths, position: { x: 100, y: 100 } } });
    }
  });
}
async function choose(profile: PronunciationProfile, select = header()) {
  check(!select.disabled, "Profile control must be enabled before a change");
  await act(async () => { select.value = profile; select.dispatchEvent(new Event("change", { bubbles: true })); });
}
function last(command: string) {
  let call: (typeof calls)[number] | undefined;
  for (let index = calls.length - 1; index >= 0; index -= 1) {
    if (calls[index].command === command) {
      call = calls[index];
      break;
    }
  }
  check(call, `No ${command} command recorded`);
  return call.payload;
}
function stored(profile: PronunciationProfile) {
  check(localStorage.getItem(key) === profile, `Stored choice must be ${profile}`);
}
function versionFooter(message: string) {
  const footer = document.querySelector<HTMLElement>('footer[aria-label="Application version"]');
  check(footer?.textContent?.trim() === message, `Settings version must display ${message}`);
  check(footer.parentElement?.lastElementChild === footer, "Version footer must be the last Settings element");
  const previous = footer.previousElementSibling;
  check(previous && previous.textContent?.includes("A complete .versebundle"), "Version must follow the bundle explanation");
  const bounds = footer.getBoundingClientRect();
  check(bounds.width > 0 && bounds.height > 0 && bounds.top >= previous.getBoundingClientRect().bottom,
    "Version footer must render below the final Settings content");
  return footer;
}
async function synced(profile: PronunciationProfile) {
  if (profile === "automatic") versionMode = "pending";
  await click("Settings");
  const select = document.querySelector<HTMLSelectElement>("#pronunciation-profile")!;
  check(select?.value === profile && header().value === profile, "Header and Settings must agree");
  if (profile === "automatic") {
    versionFooter("Loading version…");
    check(!select.disabled, "Loading the version must leave Settings enabled");
    check(pendingVersions.length > 0, "Settings must request the native app version");
    versionMode = "accept";
    await act(async () => { for (const request of pendingVersions.splice(0)) request.resolve(nativeVersion); });
  }
  check(nativeVersion !== packageMetadata.version, "Native version fixture must differ from the web package version");
  versionFooter(`Verse version ${nativeVersion}`);
  check(calls.some((call) => call.command === "plugin:app|version"), "Version must come from the native app getter");
  await click("Back");
  if (profile === "automatic") {
    versionMode = "reject";
    await click("Settings");
    versionFooter("Version unavailable");
    const availableSelect = document.querySelector<HTMLSelectElement>("#pronunciation-profile")!;
    const renderer = document.querySelector<HTMLInputElement>("#renderer-path")!;
    check(!availableSelect.disabled && availableSelect.value === profile && !renderer.disabled,
      "Version rejection must preserve editable settings and the selected profile");
    check(!document.querySelector('[role="alert"]'), "Version rejection must stay in the footer");
    const theme = document.documentElement.classList.contains("light") ? "Dark" : "Light";
    await click(theme);
    check(document.documentElement.classList.contains(theme.toLowerCase()), "Appearance must remain usable after version rejection");
    await click("Back");

    versionMode = "pending";
    await click("Settings");
    const oldFooter = versionFooter("Loading version…");
    const staleRequests = pendingVersions.splice(0);
    check(staleRequests.length > 0, "Unmount regression needs an unresolved native version request");
    await click("Back");
    check(!oldFooter.isConnected, "Closing Settings must unmount the version footer");
    versionMode = "accept";
    await click("Settings");
    await act(async () => {
      for (let index = 0; index < staleRequests.length; index += 1) {
        if (index % 2 === 0) staleRequests[index].resolve("stale-native-version");
        else staleRequests[index].reject(new Error("Late native version rejection"));
      }
    });
    versionFooter(`Verse version ${nativeVersion}`);
    check(oldFooter.textContent?.trim() === "Loading version…", "Late native results must not update the unmounted footer");
    check(document.querySelector<HTMLSelectElement>("#pronunciation-profile")?.value === profile,
      "Late native results must preserve reopened Settings");
    await click("Back");
  }
}

function cleanupRun(original: string | null | undefined) {
  sessionStorage.removeItem(runKey);
  if (original !== undefined) {
    if (original === null) localStorage.removeItem(key);
    else localStorage.setItem(key, original);
  }
  progress = null;
  mode = "accept";
  statusMode = "accept";
  finishLecturaStatus = undefined;
  finishPending = undefined;
  versionMode = "accept";
  pendingVersions.length = 0;
  calls.length = 0;
  runButton.disabled = false;
}

async function run() {
  runButton.disabled = true;
  try {
    if (!progress) {
      calls.length = 0;
      mode = "accept";
      finishPending = undefined;
      progress = { index: 0, restart: false, tests: [], original: localStorage.getItem(key) };
      localStorage.removeItem(key);
      localStorage.removeItem("verse.lecturaVersion");
      statusMode = "pending";
      await act(async () => { root.render(null); });
      await mount();
      check(header().value === "automatic", "Fresh startup must select Automatic FR+EN+ES+PT+DE");
      check(header().selectedOptions[0].textContent?.includes("ES + PT + DE"), "Automatic must advertise all five languages");
      const startupStatus = calls.filter((call) => call.command === "pronunciation_lectura_status");
      check(startupStatus.length === 1, "Fresh startup must request Lectura status once");
      check(Object.keys(startupStatus[0].payload ?? {}).length === 0, "Lectura status must carry no lyrics, paths or source IDs");
      check([...document.querySelectorAll('[role="status"]')].some((node) =>
        node.textContent?.includes("Lectura: Checking status…")),
        "Startup must announce the Lectura status check");
      await choose("englishArpabet");
      check(document.querySelector('[aria-label="Lectura transfer disclosure"]')?.textContent?.includes("English phrases for pronunciation"),
        "The main export screen must disclose English phrase transfer before export");
      const importsBeforeStatus = calls.filter((call) => call.command === "pronunciation_convert_files").length;
      await drop(["/test/english-status-wait.mscz"]);
      check(calls.filter((call) => call.command === "pronunciation_convert_files").length === importsBeforeStatus,
        "English analysis must wait while the startup Lectura status check is pending");
      check(finishLecturaStatus, "English analysis must have a pending startup status request to await");
      statusMode = "accept";
      await act(async () => {
        finishLecturaStatus!();
        await new Promise((resolve) => setTimeout(resolve, 0));
      });
      check(last("pronunciation_convert_files").pronunciationProfile === "englishArpabet",
        "English analysis must continue after Lectura status resolves");
      await click("Clear");
      await choose("automatic");
      record("Startup status is lyric-free and English analysis waits for it");
      const readsBeforeSettings = calls.filter((call) => call.command === "pronunciation_usage_history").length;
      await click("Settings");
      const lecturaSelect = document.querySelector<HTMLSelectElement>("#lectura-version");
      check(lecturaSelect, "Settings must expose the Lectura version selector");
      check([...lecturaSelect.options].map((option) => option.value).join(",") === "auto,v1", "Only Automatic and validated v1 may be selected");
      check(document.getElementById("root")!.textContent!.includes("2,000 characters / request") &&
        document.getElementById("root")!.textContent!.includes("300 characters / request") &&
        document.getElementById("root")!.textContent!.includes("Recognition · open") &&
        document.getElementById("root")!.textContent!.includes("status 1 · lire 2 / 14 chars") &&
        document.getElementById("root")!.textContent!.includes("English phrases for pronunciation") &&
        document.getElementById("root")!.textContent!.includes("phonetic readings are used for pronunciation") &&
        document.getElementById("root")!.textContent!.includes("Remaining server quota is unknown") &&
        calls.filter((call) => call.command === "pronunciation_usage_history").length === readsBeforeSettings + 1 &&
        Object.keys(last("pronunciation_usage_history") ?? {}).length === 0,
        "Settings must show published limits and local counters via a lyric-free local read");
      lecturaStatus = { ...lecturaStatus, lectura: { ...lecturaStatus.lectura, state: "unvalidated", version: "v2", validatedVersions: [], services: [], message: "Contract not recognized" } };
      await clickAndFlush("Refresh status");
      check([...document.querySelector<HTMLSelectElement>("#lectura-version")!.options].map((option) => option.value).join(",") === "auto",
        "Unknown versions must stay out of the selector");
      lecturaStatus = { ...lecturaStatus, lectura: { ...lecturaStatus.lectura, state: "available", version: "v1", validatedVersions: ["v1"], services: advertisedLecturaServices, message: null } };
      await clickAndFlush("Refresh status");
      const refreshedLecturaSelect = document.querySelector<HTMLSelectElement>("#lectura-version")!;
      await selectValue(refreshedLecturaSelect, "v1");
      check(last("pronunciation_set_lectura_version").version === "v1", "Validated v1 choice must reach the backend");
      await selectValue(refreshedLecturaSelect, "auto");
      await click("Back");
      record("Refresh adds v1 only after validation and preserves local quota honesty");

      lookupFailure = true;
      await drop(["/test/retry.mscz", "/test/fallback.mscz"]);
      check(last("pronunciation_convert_files").pronunciationProfile === "automatic" &&
        last("pronunciation_convert_files").useLectura === false &&
        Object.keys(last("pronunciation_usage_history") ?? {}).length === 0,
        "Import must analyze locally, make no Lectura lookup and refresh usage locally");
      check(!fileCard("retry.mscz").textContent?.includes("Retry analysis") &&
        !fileCard("fallback.mscz").textContent?.includes("HTTP 429"),
        "Lectura failure must not appear before the user requests export");
      const statusBeforeFallback = calls.filter((call) => call.command === "pronunciation_lectura_status").length;
      const retriesBeforeFallback = calls.filter((call) => call.command === "pronunciation_retry_analysis").length;
      retryReturnsClean = false;
      await clickInFile("retry.mscz", "Complete project");
      check(fileCard("retry.mscz").textContent?.includes("Retry after 12 seconds") &&
        !calls.some((call) => call.command === "pronunciation_export_bundle"),
        "Complete project must run Lectura first and stop with the local fallback choice after lookup failure");
      await clickInFile("fallback.mscz", "Complete project");
      check(fileCard("fallback.mscz").textContent?.includes("FRENCH_LIAISON_LOOKUP_FAILED") === false,
        "UI must show the safe provider error without exposing diagnostic codes");
      check(fileCard("fallback.mscz").textContent?.includes("HTTP 429"), "Fallback row must display the safe service cause");
      check(fileCard("fallback.mscz").textContent?.includes("English phrases for pronunciation") &&
        fileCard("fallback.mscz").textContent?.includes("No audio or file metadata are sent") &&
        fileCard("fallback.mscz").textContent?.includes("provider retention is unknown"),
        "Convert anyway must show the English and French transfer disclosure before export");
      await clickInFile("retry.mscz", "Retry analysis");
      const failedCard = fileCard("retry.mscz");
      check(failedCard.querySelector('[role="status"]')?.textContent?.includes("Retry failed. Lectura liaison response failed v1 alignment checks") &&
        !failedCard.querySelector('[role="alert"]') &&
        !calls.some((call) => call.command === "pronunciation_export_bundle"),
        "A rejected retry shows its latest cause once without attempting complete export");
      retryReturnsClean = true;
      await clickInFile("retry.mscz", "Retry analysis");
      check(last("pronunciation_retry_analysis").snapshotId === "browser-frozen:/test/retry.mscz" &&
        last("pronunciation_retry_analysis").path === "/test/retry.mscz",
        "Retry analysis must target only the affected file and its old snapshot");
      check(!fileCard("retry.mscz").textContent?.includes("HTTP 429") &&
        fileCard("fallback.mscz").textContent?.includes("HTTP 429"),
        "Retry must replace only its own analysis and leave the other failed file unchanged");
      await clickAndFlush("Export all complete projects");
      const bundlesBeforeFallback = calls.filter((call) => call.command === "pronunciation_export_bundle");
      check(bundlesBeforeFallback.length === 1 &&
        bundlesBeforeFallback[0].payload.path === "/test/retry.mscz" &&
        bundlesBeforeFallback[0].payload.snapshotId === "browser-retry:/test/retry.mscz",
        "Export all must skip the pending lookup-failure and export only the ready retried snapshot");
      const beforeConvertAnyway = calls.filter((call) => call.command === "pronunciation_export_bundle").length;
      const dialogsBeforeConvertAnyway = calls.filter((call) => call.command === "plugin:dialog|save").length;
      await clickInFile("fallback.mscz", "Convert anyway");
      check(calls.filter((call) => call.command === "pronunciation_export_bundle").length === beforeConvertAnyway + 1 &&
        last("pronunciation_export_bundle").path === "/test/fallback.mscz" &&
        last("pronunciation_export_bundle").target === "/test/fallback.versebundle" &&
        calls.filter((call) => call.command === "plugin:dialog|save").length === dialogsBeforeConvertAnyway,
        "Convert anyway must immediately export the approved local fallback");
      await clickAndFlush("Export all complete projects");
      const bundleSnapshots = calls
        .filter((call) => call.command === "pronunciation_export_bundle")
        .map((call) => [call.payload.path, call.payload.snapshotId]);
      check(JSON.stringify(bundleSnapshots) === JSON.stringify([
        ["/test/retry.mscz", "browser-retry:/test/retry.mscz"],
        ["/test/fallback.mscz", "browser-frozen:/test/fallback.mscz"],
        ["/test/retry.mscz", "browser-retry:/test/retry.mscz"],
        ["/test/fallback.mscz", "browser-frozen:/test/fallback.mscz"],
      ]), "After Convert anyway, Export all must use only the retried and approved snapshots");
      await clickInFile("fallback.mscz", "Vocals only");
      check(last("pronunciation_export_svp").snapshotId === "browser-frozen:/test/fallback.mscz",
        "Convert anyway must export the approved sealed local snapshot");
      check(calls.filter((call) => call.command === "pronunciation_lectura_status").length === statusBeforeFallback &&
        calls.filter((call) => call.command === "pronunciation_retry_analysis").length === retriesBeforeFallback + 2,
        "Convert anyway and bundle export must make no additional Lectura calls");
      await clickInFile("retry.mscz", "Vocals only");
      check(last("pronunciation_export_svp").snapshotId === "browser-retry:/test/retry.mscz",
        "The retried file must export from its newly sealed snapshot");
      record("Retry and Convert anyway act on one file each and export without extra lookups");
      await click("Clear");
      await click("Settings");
      chosenDirectory = "/test/folder-a";
      await click("Choose");
      await click("Back");
      lookupFailure = false;
      await drop(["/test/folder-change.mscz"]);
      lookupFailure = true;
      await clickInFile("folder-change.mscz", "Complete project");
      await click("Settings");
      chosenDirectory = "/test/folder-b";
      await click("Choose");
      await click("Back");
      await clickInFile("folder-change.mscz", "Convert anyway");
      check(last("pronunciation_export_bundle").target === "/test/folder-b/folder-change.versebundle",
        "A blocked request must use the latest output folder");
      await click("Clear");
      await click("Settings");
      await click("Reset");
      await click("Back");
      lookupFailure = false;
      await drop(["/test/stale.mscz"]);
      lookupFailure = true;
      saveDestination = "/test/first.versebundle";
      await clickInFile("stale.mscz", "Complete project");
      await click("Clear");
      lookupFailure = false;
      await drop(["/test/stale.mscz"]);
      lookupFailure = true;
      saveDestination = "/test/second.versebundle";
      await clickInFile("stale.mscz", "Complete project");
      const beforeDirectApprovalDialogs = calls.filter((call) => call.command === "plugin:dialog|save").length;
      await clickInFile("stale.mscz", "Convert anyway");
      check(last("pronunciation_export_bundle").target === "/test/second.versebundle" &&
        calls.filter((call) => call.command === "plugin:dialog|save").length === beforeDirectApprovalDialogs,
        "A new export after Clear must retain its new destination");
      await click("Clear");
      saveDestination = "/test/export.ustx";
      lookupFailure = false;
      await drop(["/test/stale.mscz"]);
      lookupFailure = true;
      await clickAndFlush("Export all complete projects");
      const beforeBatchApprovalDialogs = calls.filter((call) => call.command === "plugin:dialog|save").length;
      await clickInFile("stale.mscz", "Convert anyway");
      check(last("pronunciation_export_bundle").target === "/test/stale.versebundle" &&
        calls.filter((call) => call.command === "plugin:dialog|save").length === beforeBatchApprovalDialogs,
        "Batch failure must retain its destination after Clear without reopening the save dialog");
      await click("Clear");
      lookupFailure = false;
      await drop(["/test/limit.mscz"]);
      check(last("pronunciation_convert_files").useLectura === false,
        "A size-limit lookup must not run while importing");
      check(!fileCard("limit.mscz").textContent?.includes("Retry analysis"), "A permanent limit cannot be retried");
      lookupFailure = true;
      await clickInFile("limit.mscz", "Complete project");
      check(fileCard("limit.mscz").textContent?.includes("request limit"),
        "Lectura size limits should appear only after export analysis starts");
      await clickInFile("limit.mscz", "Vocals only");
      check(last("pronunciation_export_svp").snapshotId === "browser-frozen:/test/limit.mscz",
        "A limit-only file exports its approved snapshot");
      await click("Clear");
      lookupFailure = false;
      await drop(["/test/word.mscz"]);
      lookupFailure = true;
      await clickInFile("word.mscz", "Vocals only");
      check(last("pronunciation_export_svp").snapshotId === "browser-frozen:/test/word.mscz",
        "A word-level fallback must export vocals immediately");
      check(!fileCard("word.mscz").textContent?.includes("Retry analysis") &&
        !fileCard("word.mscz").textContent?.includes("Convert anyway"),
        "A word-level fallback must not ask for a retry or approval");
      check(fileCard("word.mscz").textContent?.includes("1 word needs review. First reported at staff 2, measure 19."),
        "Word fallbacks show a deduplicated count and a readable location");
      for (const action of ["Complete project", "Export all complete projects"]) {
        await click("Clear");
        lookupFailure = false;
        await drop(["/test/word.mscz"]);
        lookupFailure = true;
        const before = calls.filter((c) => c.command === "pronunciation_export_bundle").length;
        if (action === "Complete project") await clickInFile("word.mscz", action);
        else await clickAndFlush(action);
        check(calls.filter((c) => c.command === "pronunciation_export_bundle").length === before + 1 &&
          last("pronunciation_export_bundle").snapshotId === "browser-frozen:/test/word.mscz",
          "A word fallback must allow immediate single and batch bundle export");
      }
      await click("Clear");
      lookupFailure = false;
      await drop(["/test/vocalsfail.mscz"]);
      lookupFailure = true;
      await clickInFile("vocalsfail.mscz", "Vocals only");
      const bundlesBeforeChoice = calls.filter((call) => call.command === "pronunciation_export_bundle").length;
      await clickInFile("vocalsfail.mscz", "Convert anyway");
      check(last("pronunciation_export_svp").snapshotId === "browser-frozen:/test/vocalsfail.mscz" &&
        calls.filter((call) => call.command === "pronunciation_export_bundle").length === bundlesBeforeChoice,
        "Convert anyway resumes the requested vocal export");
      await click("Clear");
      calls.length = 0;
      await choose("default");
      record("Fresh startup imports automatically in five-language mode");
    }
    const profile = profiles[progress.index];
    if (!progress.restart) {
      await choose(profile);
      stored(profile);
      check(!calls.some((c) => c.command === "pronunciation_convert_files"), "Empty selection must not analyse files");
      await synced(profile);
      record(`${profile}: empty choice and synchronized controls`);
      progress.restart = true;
      sessionStorage.setItem(runKey, JSON.stringify(progress));
      location.reload();
      return;
    }
    check(header().value === profile, "Fresh document must restore the visible profile");
    stored(profile);
    record(`${profile}: full page restart restores preference`);
    lookupFailure = profile === "englishArpabet";
    await click("Drop your files, or click to choose");
    check(last("pronunciation_convert_files").pronunciationProfile === profile &&
      last("pronunciation_convert_files").useLectura === false,
      "Next import must use the saved profile without querying Lectura");
    if (profile === "englishArpabet") {
      const cardName = "Accepted englishArpabet";
      await clickInFile(cardName, "Complete project");
      const card = fileCard(cardName);
      const cardText = card.textContent ?? "";
      check(cardText.includes("HTTP 429") && cardText.includes("English phrases for pronunciation") &&
        [...card.querySelectorAll("button")].some((candidate) => candidate.textContent?.trim() === "Retry analysis"),
        "English lookup failures must show safe context and a retry action");
      const statusBeforeEnglishExport = calls.filter((call) => call.command === "pronunciation_lectura_status").length;
      const retriesBeforeEnglishExport = calls.filter((call) => call.command === "pronunciation_retry_analysis").length;
      await clickInFile(cardName, "Convert anyway");
      await clickInFile(cardName, "Vocals only");
      check(last("pronunciation_export_svp").snapshotId === "browser-frozen:/test/song.mscz" &&
        calls.filter((call) => call.command === "pronunciation_lectura_status").length === statusBeforeEnglishExport &&
        calls.filter((call) => call.command === "pronunciation_retry_analysis").length === retriesBeforeEnglishExport,
        "Approved English fallback must export its sealed snapshot without a Lectura call");
      await clickInFile(cardName, "Retry analysis");
      check(last("pronunciation_retry_analysis").language === "english" &&
        last("pronunciation_retry_analysis").pronunciationProfile === "englishArpabet" &&
        last("pronunciation_retry_analysis").snapshotId === "browser-frozen:/test/song.mscz",
        "English retry must preserve its language, profile and prior snapshot identity");
    }
    lookupFailure = false;
    await click("Vocals only");
    check(last("pronunciation_export_svp").pronunciationProfile === profile, "Next export must use saved profile");
    record(`${profile}: post-restart import and export propagation`);

    const next = profiles[(progress.index + 1) % profiles.length];
    mode = "pending";
    await choose(next);
    stored(profile);
    check(header().disabled && header().value === profile, "Pending change must keep old visible choice and disable input");
    await click("Settings");
    const settings = document.querySelector<HTMLSelectElement>("#pronunciation-profile")!;
    check(settings.disabled && settings.value === profile, "Pending Settings selection must be disabled and unchanged");
    const count = calls.filter((c) => c.command === "pronunciation_convert_files").length;
    await act(async () => { settings.dispatchEvent(new Event("change", { bubbles: true })); });
    check(calls.filter((c) => c.command === "pronunciation_convert_files").length === count, "Busy callback cannot start another command");
    stored(profile);
    check(finishPending, "Pending native command must exist");
    mode = "accept";
    await act(async () => { finishPending!(); });
    check(header().value === next && settings.value === next, "Accepted loaded choice must synchronize");
    stored(next);
    record(`${profile}: pending/busy choice commits only after success`);

    mode = "reject";
    await choose(profile, settings);
    stored(next);
    check(header().value === next && settings.value === next, "Rejected choice must revert both controls");
    check(document.querySelector('[role="alert"]')?.textContent?.includes("Injected reanalysis rejection"), "Rejection must remain visible");
    await click("Back");
    await click(`Accepted ${next}`);
    check(document.getElementById("root")!.textContent!.includes(`Verdict ${next}`), "Rejection must preserve prior diagnostics");
    record(`${profile}: rejection preserves preference, results and diagnostics`);

    mode = "accept";
    await click("Synthesizer V");
    stored(next);
    check(last("pronunciation_convert_files").exportTarget === "svp", "SVP target must reach reanalysis");
    await click("Settings");
    const svpProfile = document.querySelector<HTMLSelectElement>("#pronunciation-profile")!;
    check(!svpProfile.disabled && svpProfile.value === next, "SVP must expose the target-neutral Automatic/Default choice");
    if (next === "automatic") {
      await choose("default", svpProfile);
      check(last("pronunciation_convert_files").exportTarget === "svp" && last("pronunciation_convert_files").pronunciationProfile === "default",
        "SVP Default selection must reanalyse as SVP");
      await choose("automatic", svpProfile);
      check(last("pronunciation_convert_files").exportTarget === "svp" && last("pronunciation_convert_files").pronunciationProfile === "automatic",
        "SVP Automatic FR+EN+ES+PT+DE selection must reanalyse as SVP");
      stored("automatic");
    }
    await click("Back");
    await click("OpenUtau");
    check(header().value === next, "Returning to USTX must restore the chosen profile");
    record(`${profile}: target roundtrip preserves the USTX preference`);

    await click("Clear");
    await act(async () => { root.render(null); });
    await mount();
    check(header().value === next, "Accepted loaded-file preference must survive a fresh App mount");
    stored(next);
    record(`${profile}: accepted loaded preference survives remount after clearing files`);
    progress.index += 1;
    progress.restart = false;
    if (progress.index < profiles.length) {
      calls.length = 0;
      await run();
      return;
    }
    const setItem = Storage.prototype.setItem;
    try {
      Storage.prototype.setItem = function(k, value) {
        if (k === key) throw new Error("Storage writes unavailable");
        return setItem.call(this, k, value);
      };
      const writeFailureProfile: PronunciationProfile =
        header().value === "englishArpabet" ? "frenchMillefeuille" : "englishArpabet";
      await choose(writeFailureProfile);
      check(header().value === writeFailureProfile, "Unavailable storage must leave current session usable");
      record("Storage write failure preserves current-session usability");
    } finally { Storage.prototype.setItem = setItem; }
    try {
      const themeButton = button("Theme");
      const before = themeButton.innerHTML;
      Storage.prototype.setItem = function(k, value) {
        if (k === "verse-theme") throw new Error("Theme storage writes unavailable");
        return setItem.call(this, k, value);
      };
      await click("Theme");
      check(themeButton.innerHTML !== before, "Theme must still change when its storage write fails");
      check(
        document.documentElement.classList.contains("light") ||
          document.documentElement.classList.contains("dark"),
        "Theme fallback must leave a rendered light/dark class",
      );
      record("Theme write failure preserves current-session theme changes");
    } finally { Storage.prototype.setItem = setItem; }
    const getItem = Storage.prototype.getItem;
    try {
      Storage.prototype.getItem = () => { throw new Error("Storage reads unavailable"); };
      await act(async () => { root.render(null); });
      await mount();
      check(header().value === "automatic", "Unavailable storage reads must fall back to Automatic");
      await choose("englishArpabet");
      check(header().value === "englishArpabet", "Storage read failure must not prevent session choices");
      record("Storage read failure preserves startup and current-session usability");
    } finally { Storage.prototype.getItem = getItem; }
    await click("Drop your files, or click to choose");
    await click("Corrections");
    const panel = document.querySelector('[aria-label="Pronunciation correction memory"]');
    check(panel, "Correction review must render after loading native memory");
    check(panel.textContent!.includes("Baseline: verse-lingua-lexical-context-v1."), "Correction memory must show the deterministic baseline without optional resources");
    check(!/\blaya\b|unavailable|qualified local.*evidence/i.test(panel.textContent!), "Correction memory must not expose rejected model availability");
    const referenceSelector = panel.querySelector<HTMLSelectElement>('select[aria-label="Original export reference"]');
    check(referenceSelector, "Named original references must be selectable");
    const steps = [...panel.querySelectorAll<HTMLElement>('ol[aria-label="Correction steps"] > li > h3')].map((heading) => heading.textContent?.trim());
    check(steps.length === 5 && steps.every((text, index) => text?.startsWith(`${index + 1}.`)), "Correction instructions must form five ordered steps");
    check(steps[0]?.includes(".ustx") && steps[4]?.includes(".json") && steps[4]?.includes("optional"), "Project loading and optional developer JSON must be distinct steps");
    check(panel.textContent!.includes("not the complete music project or its audio") && panel.textContent!.includes("the matching original .ustx exported by Verse"), "Developer handoff must explain the JSON scope and the original export needed for reproducibility");
    record("Five numbered steps distinguish the edited USTX from the optional developer JSON");
    check(button("Export JSON for the developer").disabled && panel.textContent!.includes("Save at least one correction in step 4"), "Pending imports alone must not enable a confirmed JSON export");
    check(!calls.some((call) => call.command === "pronunciation_exchange"), "Viewing numbered steps must never export or import JSON");
    record("Developer JSON export explains its prerequisite and excludes pending-only memory");
    const named = [...referenceSelector.options].find((option) => option.textContent?.includes("Choir original.mscz") && option.textContent.includes("Choir reviewed export.ustx"));
    check(named && named.value === "export-reference", "Source and export names must identify the correct immutable reference");
    const browseLabel = "Drop an edited .ustx file here, or click to browse";
    check(!button(browseLabel).disabled && button("Compare files").disabled, "An edited project must be loadable before choosing its original reference");
    const comparisonsBeforeLoad = calls.filter((call) => call.command === "pronunciation_compare").length;
    await click(browseLabel);
    check(panel.textContent!.includes("Selected project: /test/choir-edited.ustx"), "Browsing must visibly select the edited USTX file");
    check(button("Compare files").disabled && calls.filter((call) => call.command === "pronunciation_compare").length === comparisonsBeforeLoad,
      "File selection must neither compare without a reference nor write correction memory");
    check(!calls.some((call) => call.command === "pronunciation_confirm"), "Loading a file must not save corrections");
    record("Edited USTX browse works before reference selection without comparison or memory writes");
    correctedDialogPath = null;
    await click(browseLabel);
    check(panel.textContent!.includes("/test/choir-edited.ustx"), "Cancelling browse must preserve the selected project");
    record("Cancelling edited-project browse preserves selection");
    await act(async () => { referenceSelector.value = named.value; referenceSelector.dispatchEvent(new Event("change", { bubbles: true })); });
    check(referenceSelector.value === "export-reference" && !button("Compare files").disabled, "Choosing a named reference must enable comparison for that exact ID");
    record("Human-readable source/export labels select the correct immutable reference");
    await click("Compare files");
    check(last("pronunciation_compare").referenceId === "export-reference" && last("pronunciation_compare").correctedPath === "/test/choir-edited.ustx",
      "Comparison must use the selected reference and previously loaded file");
    const analysesBeforeDrop = calls.filter((call) => call.command === "pronunciation_convert_files").length;
    await drop(["/test/replaced.USTX"]);
    check(panel.textContent!.includes("Selected project: /test/replaced.USTX") && !panel.textContent!.includes("pronunciation changes available for review"),
      "Native drop must replace the file and clear its old comparison");
    check(calls.filter((call) => call.command === "pronunciation_convert_files").length === analysesBeforeDrop, "Correction-screen drops must never reach source conversion");
    record("Native USTX drop selects a file and clears stale review without source conversion");
    for (const paths of [["/test/source.mscz"], ["/test/one.ustx", "/test/two.ustx"], []]) {
      await drop(paths);
      check(panel.querySelector('[role="alert"]')?.textContent?.includes("Choose one edited OpenUtau .ustx project"), "Invalid drops must explain the required input");
      check(panel.textContent!.includes("Selected project: /test/replaced.USTX"), "Invalid drops must preserve the last valid file");
      check(calls.filter((call) => call.command === "pronunciation_convert_files").length === analysesBeforeDrop, "Invalid correction-screen drops must never trigger score conversion");
    }
    record("Invalid and multiple drops explain the error and preserve the selected USTX");
    comparisonMode = "pending";
    await click("Compare files");
    check(button(browseLabel).disabled && referenceSelector.disabled && finishComparison, "Pending comparison must disable both inputs");
    check(button("Corrections").disabled && header().disabled, "Header must not close or change the profile during correction operations");
    await drop(["/test/ignored.ustx"]);
    check(panel.textContent!.includes("Selected project: /test/replaced.USTX"), "Busy comparison must ignore replacement drops");
    comparisonMode = "accept";
    await act(async () => { finishComparison!(); });
    check(!button(browseLabel).disabled, "Comparison completion must restore file loading");
    await act(async () => { referenceSelector.value = "other-reference"; referenceSelector.dispatchEvent(new Event("change", { bubbles: true })); });
    check(!panel.textContent!.includes("pronunciation changes available for review"), "Changing the original reference must clear stale comparison");
    comparisonMode = "reject";
    await click("Compare files");
    check(panel.querySelector('[role="alert"]')?.textContent?.includes("Injected comparison rejection") && !button(browseLabel).disabled,
      "Failed comparisons must display the error and allow another file");
    comparisonMode = "accept";
    record("Busy and failed comparisons preserve inputs and reference changes clear stale review");
    const ordinaryProposals = comparisonProposals;
    comparisonProposals = [{ ...ordinaryProposals[0], before: { ...ordinaryProposals[0].before, aliases: [{ member: 0, index: 0, phone: "before-alias" }] }, after: { ...ordinaryProposals[0].before, phonemizer: "Changed phonemizer", aliases: [{ member: 0, index: 0, phone: "after-alias" }] } }];
    await click("Compare files");
    const changedMethod = [...panel.querySelectorAll<HTMLLabelElement>("label")].find((label) => label.textContent?.includes("Method before:"));
    check(changedMethod?.innerText.includes("Changed phonemizer") && changedMethod.innerText.includes("before-alias") && changedMethod.innerText.includes("after-alias"),
      "Method/alias-only corrections must show their changed values outside technical disclosures");
    comparisonProposals = ordinaryProposals;
    record("Method and alias changes remain visible when the word and phones are unchanged");
    const selectReviewedCorrection = async () => {
      const inputs = [...panel.querySelectorAll<HTMLInputElement>('input[type="checkbox"]')];
      const proposal = inputs.find((input) => input.closest("label")?.textContent?.includes("ciel"));
      const listening = inputs.find((input) => input.closest("label")?.textContent?.includes("I listened with the assigned voices"));
      check(proposal && listening && !proposal.checked && !listening.checked && button("Save confirmed corrections").disabled,
        "A new comparison must require fresh selection and listening confirmation");
      await act(async () => { proposal.click(); listening.click(); });
      check(!button("Save confirmed corrections").disabled, "Explicit selection and listening must enable saving");
    };
    await click("Compare files");
    await selectReviewedCorrection();
    await drop(["/test/final-edited.ustx"]);
    await click("Compare files");
    await selectReviewedCorrection();
    await act(async () => { referenceSelector.value = "export-reference"; referenceSelector.dispatchEvent(new Event("change", { bubbles: true })); });
    await click("Compare files");
    await selectReviewedCorrection();
    failNextMemoryRead = true;
    await click("Save confirmed corrections");
    const confirmation = last("pronunciation_confirm");
    check(confirmation.referenceId === "export-reference" && confirmation.correctedPath === "/test/final-edited.ustx" &&
      JSON.stringify(confirmation.selections) === JSON.stringify([{ correction_id: "reviewed-correction", scope: "occurrence_only", listened: true }]),
      "Confirmation must bind only freshly selected/listened corrections to the current inputs");
    record("Replacing file or reference resets selection and listening before exact confirmation");
    check(panel.querySelectorAll('ol > li')[3].querySelector('[role="status"]')?.textContent?.includes("Corrections saved to Verse memory") &&
      panel.querySelector('[role="alert"]')?.textContent?.includes("Refresh saved corrections"), "A durable save followed by refresh failure must keep local success feedback and offer a retry");
    await click("Refresh saved corrections");
    check(!button("Export JSON for the developer").disabled && !panel.querySelector('[role="alert"]'), "Refresh retry must restore saved memory without repeating confirmation");
    record("Durable confirmation survives a refresh error with local feedback and a safe retry");
    const exportsBeforeCancel = calls.filter((call) => call.command === "pronunciation_exchange").length;
    cancelSaveDialog = true;
    await click("Export JSON for the developer");
    cancelSaveDialog = false;
    check(calls.filter((call) => call.command === "pronunciation_exchange").length === exportsBeforeCancel && !panel.textContent!.includes("JSON saved:"), "Cancelling JSON export must not write a file or claim success");
    await click("Export JSON for the developer");
    check(last("pronunciation_exchange").import === false && last("pronunciation_exchange").path === "/test/developer-corrections.json",
      "Developer export must call the existing correction exchange command in export mode");
    check(calls.filter((call) => call.command === "pronunciation_exchange").length === exportsBeforeCancel + 1 && panel.textContent!.includes("JSON saved:"), "Export must report where the developer file was saved");
    record("Confirmed corrections enable developer export with explicit completion feedback");
    const jsonDisclosure = [...panel.querySelectorAll<HTMLDetailsElement>("details")].find((details) => details.querySelector("summary")?.textContent === "Have a corrections JSON from someone else?");
    check(jsonDisclosure && !jsonDisclosure.open, "JSON import must be secondary and collapsed initially");
    await act(async () => { jsonDisclosure.querySelector("summary")!.click(); });
    correctedDialogPath = "/test/received-corrections.json";
    failNextMemoryRead = true;
    await click("Import corrections JSON");
    check(last("pronunciation_exchange").import === true && last("pronunciation_exchange").path === "/test/received-corrections.json", "Secondary JSON import must use its own exchange command");
    check(panel.textContent!.includes("Selected project: /test/final-edited.ustx") && panel.textContent!.includes("JSON imported. Review the pending corrections"), "JSON import must preserve the musical project and explain listening confirmation");
    check(jsonDisclosure.querySelector('[role="status"]')?.textContent?.includes("JSON imported") && panel.querySelector('[role="alert"]')?.textContent?.includes("Refresh saved corrections"), "A durable JSON import must report success even when memory refresh fails");
    await click("Refresh saved corrections");
    const receivedRow = [...panel.querySelectorAll<HTMLLIElement>("ul > li")].find((row) => row.querySelector("strong")?.textContent === "azur");
    check(receivedRow?.textContent?.includes("pending") && [...receivedRow.querySelectorAll<HTMLButtonElement>("button")].find((b) => b.textContent === "Activate reviewed correction")?.disabled,
      "The newly imported JSON record must appear and remain pending until its own listening confirmation");
    record("Secondary JSON import is explained separately and preserves the selected USTX");
    const historyDetails = [...panel.querySelectorAll<HTMLDetailsElement>("ul > li > details")];
    await act(async () => { for (const details of historyDetails) details.querySelector("summary")!.click(); });
    check(historyDetails.every((details) => details.open && [...details.querySelectorAll("p")].some((p) => p.getClientRects().length > 0)), "Correction metadata must render visibly when its disclosure is opened");
    check(panel.textContent!.includes("en/s en/iy en/l") && panel.textContent!.includes("fr/s fr/y fr/ae fr/l"), "Before/after phone readings must be visible");
    check(panel.textContent!.includes("le [ciel] bleu") && panel.textContent!.includes("occurrence 3"), "Context and original occurrence must be reviewable");
    record("Imported correction exposes readings, phones, context and ownership");
    check(panel.textContent!.includes("Reviewed singer") && panel.textContent!.includes("duration-and-acoustic-inventory") && panel.textContent!.includes("voice-configuration"), "Singer constraints must be visible before confirmation");
    check(panel.textContent!.includes("Observed singer: Observed singer only") && panel.textContent!.includes("This identity does not qualify inventory or reuse"), "Observed singer identity must stay distinct from qualified voice constraints");
    check(panel.textContent!.includes("Unqualified phones remain excluded"), "Unknown phone validation cannot be promoted to automatic reuse");
    record("Imported correction exposes voice constraints and unknown symbol qualification");
    check(button("Activate reviewed correction").disabled, "Pending import requires explicit listening confirmation");
    check(!calls.some((c) => c.command === "pronunciation_set_status"), "Viewing/importing a record never activates it");
    record("Pending correction remains inactive without an explicit listening check");
    const listening = [...panel.querySelectorAll<HTMLInputElement>('input[type="checkbox"]')].find((input) => input.closest("label")?.textContent?.includes("I reviewed this word"));
    check(listening, "Imported records need their own listening confirmation");
    await act(async () => { listening.click(); });
    await click("Activate reviewed correction");
    check(last("pronunciation_set_status").confirmed === true && last("pronunciation_set_status").id === "imported-correction", "Only checked reviewed record can activate");
    const previousAnalyses = calls.filter((c) => c.command === "pronunciation_convert_files").length;
    await click("Reanalyse loaded songs");
    check(calls.filter((c) => c.command === "pronunciation_convert_files").length === previousAnalyses + 1, "Reviewed memory must be reanalysable with loaded source paths");
    check(calls.some((c) => c.command === "pronunciation_release_snapshots"), "Reanalysis must release retired snapshots to recover quota");
    record("Explicit imported-record listening confirmation reaches native activation");
    await click("Close");
    const analysesAfterClose = calls.filter((call) => call.command === "pronunciation_convert_files").length;
    await drop(["/test/song-after-close.mscz"]);
    const analysesAfterFreshDrop = calls.filter((call) => call.command === "pronunciation_convert_files").length;
    await drop(["/test/song-after-close.mscz"]);
    check(analysesAfterFreshDrop === analysesAfterClose + 1 &&
      calls.filter((call) => call.command === "pronunciation_convert_files").length === analysesAfterFreshDrop,
      "Closing corrections restores one source-drop handler and duplicate paths do not reanalyse");
    await act(async () => { root.render(null); });
    delayListenerCompletion = true;
    await mount();
    check(pendingListenerCompletions.length > 0, "Delayed listener regression must leave native registration unresolved");
    delayListenerCompletion = false;
    await click("Corrections");
    const analysesBeforeDelayedDrop = calls.filter((call) => call.command === "pronunciation_convert_files").length;
    await drop(["/test/source.mscz"]);
    check(calls.filter((call) => call.command === "pronunciation_convert_files").length === analysesBeforeDelayedDrop,
      "Retired App callbacks must ignore drops even before their native registration completes");
    await act(async () => { for (const resolve of pendingListenerCompletions.splice(0)) resolve(); });
    record("Source drops resume once after close and retired delayed listeners cannot convert");
    const result = { passed: true, tests: progress.tests, userAgent: navigator.userAgent,
      boundary: "Real browser, React StrictMode, App, Settings, storage and Tauri adapter; native IPC mocked", reloads: profiles.length };
    const response = await fetch("/__pronunciation-results", { method: "POST", body: JSON.stringify(result) });
    check(response.ok, "Could not persist browser test receipt");
    results.textContent = JSON.stringify(result, null, 2);
    cleanupRun(progress.original);
  } catch (error) {
    const original = progress?.original;
    const result = { passed: false, tests: progress?.tests ?? [], error: String(error), stack: error instanceof Error ? error.stack : null };
    results.textContent = JSON.stringify(result, null, 2);
    try {
      await fetch("/__pronunciation-results", { method: "POST", body: JSON.stringify(result) });
    } catch {
      // Reporting failure must not strand the test profile or disabled controls.
    } finally {
      cleanupRun(original);
    }
  }
}
await mount();
runButton.onclick = () => void run();
if (progress) void run();
