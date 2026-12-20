import { useCallback, useEffect, useRef, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow, LogicalSize } from "@tauri-apps/api/window";
import {
  DesktopIcon,
  GearIcon,
  MoonIcon,
  SunIcon,
  TrashIcon,
} from "@radix-ui/react-icons";
import { Button } from "@/components/ui/button";
import { Dropzone } from "@/components/Dropzone";
import { LecturaStatusIndicator } from "@/components/LecturaStatus";
import { FileList, type FileOperationError } from "@/components/FileList";
import { Settings } from "@/components/Settings";
import { ImportedCorrectionsReview } from "@/components/ImportedCorrectionsReview";
import {
  chooseBundleTarget,
  batchBundlePaths,
  commandError,
  commandErrorMessage,
  cancelPronunciation,
  convertFiles,
  releaseAnalysisSnapshots,
  defaultBundlePath,
  exportBundle,
  exportVocalsWithDialog,
  lecturaExportIssue,
  getLecturaServiceStatus,
  getPronunciationUsage,
  getRendererStatus,
  isAudioUnavailableErrorCode,
  isLecturaLookupFailure,
  pickFiles,
  retryPronunciationAnalysis,
  setLecturaVersion,
  uniqueSupportedPaths,
  type ExportTarget,
  type FileResult,
  type PronunciationServiceView,
  type LecturaServiceStatus,
  type Language,
  type Overrides,
  type PronunciationProfile,
  type RendererStatus,
} from "@/lib/tauri";
import { applyTrackOverrides } from "@/lib/vocal-overrides";
import {
  storedLecturaVersion,
  storedPronunciationProfile,
  storeLecturaVersion,
  storePronunciationProfile,
  type LecturaVersionChoice,
} from "@/lib/pronunciation-preference";
import { useTheme } from "@/components/theme-provider";
import {
  failedExportProgress,
  queuedExportProgress,
  type FileExportProgress,
} from "@/lib/export-progress";

const RENDERER_PATH_KEY = "verse.rendererPath";

function storedRendererPath(): string | undefined {
  try {
    return localStorage.getItem(RENDERER_PATH_KEY) || undefined;
  } catch {
    return undefined;
  }
}

export default function App() {
  const [items, setItems] = useState<FileResult[]>([]);
  const itemsRef = useRef(items);
  itemsRef.current = items;
  const [showSettings, setShowSettings] = useState(false);
  const [showCorrections, setShowCorrections] = useState(false);
  const [correctionsBusy, setCorrectionsBusy] = useState(false);
  const [outDir, setOutDir] = useState<string | undefined>(undefined);
  const [rendererPath, setRendererPathState] = useState<string | undefined>(
    storedRendererPath,
  );
  const [rendererStatus, setRendererStatus] = useState<RendererStatus | null>(
    null,
  );
  const [lecturaService, setLecturaService] = useState<PronunciationServiceView | null>(null);
  const [lecturaRefreshing, setLecturaRefreshing] = useState(false);
  const lecturaStatusCheck = useRef<Promise<void> | null>(null);
  const [lecturaVersion, setLecturaVersionState] = useState<LecturaVersionChoice>(storedLecturaVersion);
  const [dragging, setDragging] = useState(false);
  const [busy, setBusy] = useState(false);
  const busyRef = useRef(false);
  // Kept as a fixed value only because the Tauri commands still accept the
  // parameter for protocol compatibility. Nothing reads it: it used to reach
  // `database.language` in the `.svp`, which Verse no longer fills because it has
  // never seen the voice database the user will assign. Lyrics never depended on
  // it, in any language.
  const language: Language = "english";
  const [pronunciationProfile, setPronunciationProfile] = useState<PronunciationProfile>(storedPronunciationProfile);
  const [exportTarget, setExportTarget] = useState<ExportTarget>("ustx");
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [overrides, setOverrides] = useState<Overrides>({});
  const [exportErrors, setExportErrors] = useState<Record<string, FileOperationError>>({});
  const [lecturaFallbackApprovals, setLecturaFallbackApprovals] = useState<Record<string, string>>({});
  const lecturaAnalysedSnapshots = useRef(new Map<string, string>());
  const pendingLecturaExports = useRef(new Map<string, { kind: "bundle" | "vocals"; target?: string; outDir?: string }>());
  const [exportProgress, setExportProgress] = useState<
    Record<string, FileExportProgress>
  >({});
  const [globalError, setGlobalError] = useState<string | null>(null);
  const { theme, setTheme } = useTheme();

  const beginBusy = useCallback(() => {
    if (busyRef.current) return false;
    busyRef.current = true;
    setBusy(true);
    return true;
  }, []);

  const endBusy = useCallback(() => {
    busyRef.current = false;
    setBusy(false);
  }, []);

  const refreshLectura = useCallback((): Promise<void> => {
    if (lecturaStatusCheck.current) return lecturaStatusCheck.current;
    setLecturaRefreshing(true);
    let pending: Promise<void>;
    pending = Promise.resolve().then(async () => {
      try {
        const service = await getLecturaServiceStatus();
        setLecturaService(service);
        let selectedVersion = storedLecturaVersion();
        if (!service.lectura.validatedVersions.includes(selectedVersion) && selectedVersion !== "auto") {
          selectedVersion = "auto";
        }
        try {
          await setLecturaVersion(selectedVersion);
        } catch {
          selectedVersion = "auto";
          await setLecturaVersion("auto").catch(() => {});
        }
        setLecturaVersionState(selectedVersion);
        storeLecturaVersion(selectedVersion);
      } catch (error) {
        const unavailable: LecturaServiceStatus = {
          state: "unavailable",
          version: null,
          validatedVersions: [],
          readUnit: null,
          maxCharactersPerRequest: null,
          dailyCharactersPerIp: null,
          reset: null,
          message: commandErrorMessage(error),
          services: [],
        };
        setLecturaService({ lectura: unavailable, usage: [], usageAvailable: false, usageWarning: "Local usage history is unavailable; analysis and exports remain available." });
        setLecturaVersionState("auto");
        storeLecturaVersion("auto");
        await setLecturaVersion("auto").catch(() => {});
      }
    }).finally(() => {
      if (lecturaStatusCheck.current === pending) lecturaStatusCheck.current = null;
      setLecturaRefreshing(false);
    });
    lecturaStatusCheck.current = pending;
    return pending;
  }, []);

  const pendingLecturaCheck = useCallback((
    target: ExportTarget,
    profile: PronunciationProfile,
  ) => {
    if (target === "ustx" && (profile === "automatic" || profile === "frenchMillefeuille" || profile === "englishArpabet")) {
      return lecturaStatusCheck.current;
    }
    return null;
  }, []);

  const refreshLocalUsage = useCallback(async () => {
    try {
      const usage = await getPronunciationUsage();
      setLecturaService((current) => current ? { ...current, ...usage } : current);
    } catch {
      setLecturaService((current) => current ? {
        ...current,
        usageAvailable: false,
        usageWarning: "Local usage history is unavailable; analysis and exports remain available.",
      } : current);
    }
  }, []);

  useEffect(() => {
    if (!showSettings) return;
    let lastUtcDay = new Date().toISOString().slice(0, 10);
    void refreshLocalUsage();
    let timer: number;
    const refreshIfUtcDayChanged = () => {
      if (document.visibilityState !== "visible") return;
      const currentDay = new Date().toISOString().slice(0, 10);
      if (currentDay !== lastUtcDay) {
        lastUtcDay = currentDay;
        void refreshLocalUsage();
      }
    };
    const scheduleMidnightRefresh = () => {
      const now = new Date();
      const nextMidnight = Date.UTC(
        now.getUTCFullYear(),
        now.getUTCMonth(),
        now.getUTCDate() + 1,
      );
      timer = window.setTimeout(() => {
        refreshIfUtcDayChanged();
        scheduleMidnightRefresh();
      }, Math.max(50, nextMidnight - Date.now()));
    };
    const onVisibilityChange = () => refreshIfUtcDayChanged();
    document.addEventListener("visibilitychange", onVisibilityChange);
    scheduleMidnightRefresh();
    return () => {
      window.clearTimeout(timer);
      document.removeEventListener("visibilitychange", onVisibilityChange);
    };
  }, [showSettings, refreshLocalUsage]);

  const lecturaStartupRequested = useRef(false);
  useEffect(() => {
    if (lecturaStartupRequested.current) return;
    lecturaStartupRequested.current = true;
    void refreshLectura();
  }, [refreshLectura]);

  async function chooseLecturaVersion(next: LecturaVersionChoice) {
    if (next !== "auto" && !lecturaService?.lectura.validatedVersions.includes(next)) return;
    const previous = lecturaVersion;
    setLecturaVersionState(next);
    storeLecturaVersion(next);
    try {
      await setLecturaVersion(next);
    } catch (error) {
      setLecturaVersionState(previous);
      storeLecturaVersion(previous);
      setGlobalError(commandErrorMessage(error));
    }
  }

  const setRendererPath = useCallback((path?: string) => {
    const normalized = path?.trim() || undefined;
    setRendererPathState(normalized);
    try {
      if (normalized) localStorage.setItem(RENDERER_PATH_KEY, normalized);
      else localStorage.removeItem(RENDERER_PATH_KEY);
    } catch {
      // Storage may be disabled; the setting still works for this session.
    }
  }, []);

  useEffect(() => {
    let current = true;
    setRendererStatus(null);
    const timer = setTimeout(() => {
      void getRendererStatus(rendererPath)
        .then((status) => {
          if (current) setRendererStatus(status);
        })
        .catch((error) => {
          if (current) {
            setRendererStatus({
              state: "missing",
              configured: Boolean(rendererPath),
              provider: null,
              version: null,
              fullScoreMix: false,
              message: commandErrorMessage(error),
            });
          }
        });
    }, 300);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [rendererPath]);

  const addPaths = useCallback(
    async (paths: string[]) => {
      const alreadyLoaded = new Set(itemsRef.current.map((item) => item.path));
      const supported = uniqueSupportedPaths(paths).filter((path) => !alreadyLoaded.has(path));
      if (!supported.length) return;
      if (!beginBusy()) return;
      setGlobalError(null);
      try {
        const pending = pendingLecturaCheck(exportTarget, pronunciationProfile);
        if (pending) await pending;
        const results = await convertFiles(
          supported,
          false,
          language,
          undefined,
          overrides,
          exportTarget,
          pronunciationProfile,
          false,
        );
        setItems((previous) => {
          const seen = new Set(previous.map((item) => item.path));
          return [
            ...previous,
            ...results.filter((result) => !seen.has(result.path)),
          ];
        });
      } catch (error) {
        setGlobalError(commandErrorMessage(error));
      } finally {
        void refreshLocalUsage();
        endBusy();
      }
    },
    [beginBusy, endBusy, exportTarget, pronunciationProfile, language, overrides, refreshLocalUsage, pendingLecturaCheck],
  );

  useEffect(() => {
    const window = getCurrentWindow();
    const fix = async () => {
      try {
        const size = await window.innerSize();
        const scaleFactor = await window.scaleFactor();
        if (size.width / scaleFactor < 700) {
          await window.setSize(new LogicalSize(920, 680));
          await window.center();
        }
      } catch {
        // Window APIs are unavailable in a browser-only preview.
      }
    };
    void fix();
    const timer = setTimeout(() => void fix(), 1200);
    return () => clearTimeout(timer);
  }, []);

  useEffect(() => {
    if (showCorrections) {
      setDragging(false);
      return;
    }
    let current = true;
    const unlisten = getCurrentWebview().onDragDropEvent((event) => {
      if (!current) return;
      const type = event.payload.type;
      if (type === "enter" || type === "over") setDragging(true);
      else if (type === "leave") setDragging(false);
      else if (type === "drop") {
        setDragging(false);
        void addPaths(event.payload.paths);
      }
    });
    void unlisten.catch((error) => { if (current) setGlobalError(commandErrorMessage(error)); });
    return () => {
      current = false;
      void unlisten.then((dispose) => dispose()).catch(() => {});
    };
  }, [addPaths, showCorrections]);

  async function onAdd() {
    try {
      await addPaths(await pickFiles());
    } catch (error) {
      setGlobalError(commandErrorMessage(error));
    }
  }

  // Re-analyses every loaded file, because the target is part of
  // the convertibility verdict: OpenUtau's fixed 480 ticks per quarter refuse
  // timing Synthesizer V accepts, so the diagnostics belong to the target that was
  // analysed. A rejected command leaves the selection unchanged. Returned
  // per-file failures are valid verdicts for the new target/profile and replace
  // the previous diagnostics along with successful results.
  async function changeTarget(nextTarget: ExportTarget, nextProfile = pronunciationProfile) {
    if (nextTarget === exportTarget && nextProfile === pronunciationProfile) return;
    if (!items.length) {
      // Still takes the guard: an addPaths analysis can be in flight with the
      // list still empty, and it captured the previous target. Switching outside
      // the guard would let its results install while the selector already reads
      // the other target, so the verdict on screen would belong to a format the
      // user is no longer exporting to.
      if (!beginBusy()) return;
      setExportTarget(nextTarget);
      setPronunciationProfile(nextProfile);
      storePronunciationProfile(nextProfile);
      endBusy();
      return;
    }
    if (!beginBusy()) return;
    setGlobalError(null);
    try {
      const pending = pendingLecturaCheck(nextTarget, nextProfile);
      if (pending) await pending;
      const results = await convertFiles(
        items.map((item) => item.path),
        false,
        language,
        undefined,
        overrides,
        nextTarget,
        nextProfile,
        false,
      );
      setExportTarget(nextTarget);
      setPronunciationProfile(nextProfile);
      storePronunciationProfile(nextProfile);
      setItems(results);
      // An export failure names the format it was written for, so a message from
      // the previous target would contradict the new selection. The results are
      // replaced wholesale here, so the paths they refer to are gone anyway.
      setExportErrors({});
      setExportProgress({});
      setLecturaFallbackApprovals({});
      setSelected(
        (previous) =>
          new Set(
            [...previous].filter((path) =>
              results.some((result) => result.path === path && result.ok),
            ),
          ),
      );
    } catch (error) {
      setGlobalError(commandErrorMessage(error));
    } finally {
      void refreshLocalUsage();
      endBusy();
    }
  }

  function needsLecturaChoice(item: FileResult): boolean {
    const issue = lecturaExportIssue(item);
    // A phrase rejected by the documented size limits already has a valid local
    // pronunciation. Only an actual service lookup failure needs an explicit choice.
    return Boolean(issue && isLecturaLookupFailure(issue.code)) &&
      (!item.pronunciationSnapshotId || lecturaFallbackApprovals[item.path] !== item.pronunciationSnapshotId);
  }

  function rememberLecturaAnalysis(item: FileResult) {
    if (item.ok && item.pronunciationSnapshotId) {
      lecturaAnalysedSnapshots.current.set(item.path, item.pronunciationSnapshotId);
    }
  }

  function hasLecturaAnalysis(item: FileResult): boolean {
    return Boolean(
      item.pronunciationSnapshotId &&
      lecturaAnalysedSnapshots.current.get(item.path) === item.pronunciationSnapshotId,
    );
  }

  function approveLocalFallback(item: FileResult) {
    if (!item.pronunciationSnapshotId) return;
    setLecturaFallbackApprovals((previous) => ({
      ...previous,
      [item.path]: item.pronunciationSnapshotId!,
    }));
    setExportErrors((previous) => {
      const next = { ...previous };
      delete next[item.path];
      return next;
    });
  }

  async function retryLiaisonAnalysis(item: FileResult) {
    if (!beginBusy()) return;
    setGlobalError(null);
    try {
      const pending = pendingLecturaCheck(exportTarget, pronunciationProfile);
      if (pending) await pending;
      const result = await retryPronunciationAnalysis(
        item,
        language,
        overrides[item.path],
        exportTarget,
        pronunciationProfile,
      );
      if (result.ok) {
        rememberLecturaAnalysis(result);
        setItems((previous) => previous.map((candidate) => candidate.path === item.path ? result : candidate));
        setLecturaFallbackApprovals((previous) => {
          const next = { ...previous };
          delete next[item.path];
          return next;
        });
        setExportErrors((previous) => {
          const next = { ...previous };
          delete next[item.path];
          return next;
        });
        setExportProgress((previous) => {
          const next = { ...previous };
          delete next[item.path];
          return next;
        });
      } else {
        const message = result.error?.message ?? result.msg ?? "Retry analysis failed; the prior snapshot is still available.";
        setExportErrors((previous) => ({
          ...previous,
          [item.path]: isLecturaLookupFailure(result.error?.code)
            ? { lecturaRetryMessage: message }
            : message,
        }));
      }
    } catch (error) {
      setExportErrors((previous) => ({ ...previous, [item.path]: commandErrorMessage(error) }));
    } finally {
      void refreshLocalUsage();
      endBusy();
    }
  }

  async function runBundleExport(item: FileResult, target: string) {
    setExportErrors((previous) => {
      const next = { ...previous };
      delete next[item.path];
      return next;
    });
    setExportProgress((previous) => ({
      ...previous,
      [item.path]: {
        phase: "preparing",
        completed: 0,
        total: 1,
        message: "Starting complete project export",
        stemId: null,
        stemName: null,
      },
    }));
    try {
      const result = await exportBundle(
        item,
        target,
        language,
        overrides[item.path],
        rendererPath,
        (progress) => {
          setExportProgress((previous) => ({
            ...previous,
            [item.path]: progress,
          }));
        },
        // The bundle carries the selected target's project, referencing the same
        // stems the other target would.
        exportTarget,
        pronunciationProfile,
      );
      setItems((previous) =>
        previous.map((candidate) =>
          candidate.path === item.path
            ? {
                ...candidate,
                out: result.bundlePath,
                audioStatus: {
                  state: "available",
                  path: result.audioPath,
                  durationSeconds: result.audioDurationSeconds,
                  sampleRate: result.audioSampleRate,
                  channels: result.audioChannels,
                  fullScoreMix: true,
                },
              }
            : candidate,
        ),
      );
    } catch (error) {
      const parsed = commandError(error);
      setExportProgress((previous) => ({
        ...previous,
        [item.path]: failedExportProgress(previous[item.path]),
      }));
      setExportErrors((previous) => ({
        ...previous,
        [item.path]: commandErrorMessage(parsed),
      }));
      if (isAudioUnavailableErrorCode(parsed.code)) {
        setItems((previous) =>
          previous.map((candidate) =>
            candidate.path === item.path
              ? {
                  ...candidate,
                  audioStatus: {
                    state: "unavailable",
                    code: parsed.code,
                    message: parsed.message,
                  },
                }
              : candidate,
          ),
        );
      }
    } finally {
      void refreshLocalUsage();
    }
  }

  async function exportOneBundle(item: FileResult, allowLocalFallback = false, savedTarget?: string) {
    if (!allowLocalFallback && needsLecturaChoice(item)) {
      const previous = pendingLecturaExports.current.get(item.path);
      if (previous?.kind !== "bundle" || previous.outDir !== outDir) {
        pendingLecturaExports.current.set(item.path, { kind: "bundle", outDir, target: outDir ? defaultBundlePath(item.path, outDir) : undefined });
      }
      setExportErrors((previous) => ({
        ...previous,
        [item.path]: "Resolve the pronunciation lookup warning before exporting this file.",
      }));
      return;
    }
    if (!beginBusy()) return;
    if (!allowLocalFallback) pendingLecturaExports.current.delete(item.path);
    setGlobalError(null);
    try {
      const target = savedTarget ?? (outDir
        ? defaultBundlePath(item.path, outDir)
        : await chooseBundleTarget(item.path));
      if (target) {
        let exportItem = item;
        if (!allowLocalFallback && !hasLecturaAnalysis(item)) {
          setExportProgress((previous) => ({
            ...previous,
            [item.path]: {
              phase: "preparing",
              completed: 0,
              total: 1,
              message: "Analyzing pronunciation before export",
              stemId: null,
              stemName: null,
            },
          }));
          const pending = pendingLecturaCheck(exportTarget, pronunciationProfile);
          if (pending) await pending;
          const [analysed] = await convertFiles(
            [item.path], false, language, undefined, overrides,
            exportTarget, pronunciationProfile, true,
          );
          if (!analysed?.ok) throw new Error("Source analysis failed before export");
          exportItem = analysed;
          rememberLecturaAnalysis(analysed);
          setItems((previous) => previous.map((candidate) =>
            candidate.path === item.path ? analysed : candidate,
          ));
          if (needsLecturaChoice(analysed)) {
            pendingLecturaExports.current.set(item.path, { kind: "bundle", target, outDir });
            setExportProgress((previous) => {
              const next = { ...previous };
              delete next[item.path];
              return next;
            });
            return;
          }
        }
        await runBundleExport(exportItem, target);
      }
    } catch (error) {
      setGlobalError(commandErrorMessage(error));
    } finally {
      endBusy();
    }
  }

  async function exportManyBundles(paths: string[]) {
    const bundlePaths = batchBundlePaths(paths, outDir);
    const unresolved = paths.filter((path) => {
      const item = items.find((candidate) => candidate.path === path);
      return item?.ok && needsLecturaChoice(item);
    });
    const exportablePaths = paths.filter((path) => !unresolved.includes(path));
    for (const path of unresolved) {
      pendingLecturaExports.current.set(path, { kind: "bundle", outDir, target: bundlePaths.get(path) ?? defaultBundlePath(path, outDir) });
    }
    if (!exportablePaths.length) {
      setGlobalError("Resolve the pronunciation lookup warning for each affected file before exporting.");
      return;
    }
    if (!beginBusy()) return;
    setGlobalError(unresolved.length
      ? "Files with unresolved pronunciation lookups were skipped. Resolve each affected file before exporting."
      : null);
    setExportProgress((previous) => {
      const next = { ...previous };
      for (const path of exportablePaths) {
        if (items.some((item) => item.path === path && item.ok)) {
          next[path] = queuedExportProgress();
        }
      }
      return next;
    });
    try {
      for (const path of exportablePaths) {
        const item = items.find((candidate) => candidate.path === path);
        if (!item?.ok) continue;
        let exportItem = item;
        if (!hasLecturaAnalysis(item)) {
          setExportProgress((previous) => ({
            ...previous,
            [path]: {
              phase: "preparing",
              completed: 0,
              total: 1,
              message: "Analyzing pronunciation before export",
              stemId: null,
              stemName: null,
            },
          }));
          const pending = pendingLecturaCheck(exportTarget, pronunciationProfile);
          if (pending) await pending;
          const [analysed] = await convertFiles(
            [path], false, language, undefined, overrides,
            exportTarget, pronunciationProfile, true,
          );
          if (!analysed?.ok) throw new Error(`Source analysis failed for ${item.name}`);
          exportItem = analysed;
          rememberLecturaAnalysis(analysed);
          setItems((previous) => previous.map((candidate) =>
            candidate.path === path ? analysed : candidate,
          ));
          if (needsLecturaChoice(analysed)) {
            unresolved.push(path);
            pendingLecturaExports.current.set(path, { kind: "bundle", outDir, target: bundlePaths.get(path) ?? defaultBundlePath(path, outDir) });
            setExportProgress((previous) => {
              const next = { ...previous };
              delete next[path];
              return next;
            });
            continue;
          }
        }
        await runBundleExport(
          exportItem,
          bundlePaths.get(path) ?? defaultBundlePath(path, outDir),
        );
      }
      if (unresolved.length) {
        setGlobalError("Files with unresolved pronunciation lookups were skipped. Resolve each affected file before exporting.");
      }
    } catch (error) {
      setGlobalError(commandErrorMessage(error));
    } finally {
      endBusy();
    }
  }

  async function reanalyseLoaded() {
    if (!items.length || !beginBusy()) return;
    setGlobalError(null);
    try {
      const pending = pendingLecturaCheck(exportTarget, pronunciationProfile);
      if (pending) await pending;
      const results = await convertFiles(items.map((item) => item.path), false, language, undefined, overrides, exportTarget, pronunciationProfile);
      results.forEach(rememberLecturaAnalysis);
      setItems(results);
      setExportErrors({});
      setExportProgress({});
      setLecturaFallbackApprovals({});
      setSelected((previous) => new Set([...previous].filter((path) => results.some((item) => item.path === path && item.ok))));
    } catch (error) {
      setGlobalError(commandErrorMessage(error));
      throw error;
    } finally { void refreshLocalUsage(); endBusy(); }
  }

  async function exportVocals(item: FileResult, allowLocalFallback = false) {
    if (!allowLocalFallback && needsLecturaChoice(item)) {
      pendingLecturaExports.current.set(item.path, { kind: "vocals" });
      setExportErrors((previous) => ({
        ...previous,
        [item.path]: "Resolve the pronunciation lookup warning before exporting this file.",
      }));
      return;
    }
    if (!beginBusy()) return;
    setGlobalError(null);
    try {
      let exportItem = item;
      if (!allowLocalFallback && !hasLecturaAnalysis(item)) {
        setExportProgress((previous) => ({
          ...previous,
          [item.path]: {
            phase: "preparing",
            completed: 0,
            total: 1,
            message: "Analyzing pronunciation before export",
            stemId: null,
            stemName: null,
          },
        }));
        const pending = pendingLecturaCheck(exportTarget, pronunciationProfile);
        if (pending) await pending;
        const [analysed] = await convertFiles(
          [item.path], false, language, undefined, overrides,
          exportTarget, pronunciationProfile, true,
        );
        if (!analysed?.ok) throw new Error("Source analysis failed before export");
        exportItem = analysed;
        rememberLecturaAnalysis(analysed);
        setItems((previous) => previous.map((candidate) =>
          candidate.path === item.path ? analysed : candidate,
        ));
        if (needsLecturaChoice(analysed)) {
          pendingLecturaExports.current.set(item.path, { kind: "vocals" });
          setExportProgress((previous) => {
            const next = { ...previous };
            delete next[item.path];
            return next;
          });
          return;
        }
      }
      const saved = await exportVocalsWithDialog(
        exportItem,
        language,
        overrides[item.path],
        exportTarget,
        pronunciationProfile,
      );
      if (saved) {
        setItems((previous) =>
          previous.map((candidate) =>
            candidate.path === item.path
              ? { ...candidate, out: saved }
              : candidate,
          ),
        );
      }
    } catch (error) {
      setExportErrors((previous) => ({
        ...previous,
        [item.path]: commandErrorMessage(error),
      }));
    } finally {
      void refreshLocalUsage();
      endBusy();
    }
  }

  async function toggleVocalExports(
    path: string,
    trackIds: readonly number[],
    enabled: boolean,
  ) {
    if (!beginBusy()) return;
    const previousOverrides = overrides;
    const next: Overrides = {
      ...overrides,
      [path]: applyTrackOverrides(overrides[path], trackIds, enabled),
    };
    setOverrides(next);
    setGlobalError(null);
    try {
      const pending = pendingLecturaCheck(exportTarget, pronunciationProfile);
      if (pending) await pending;
      const results = await convertFiles(
        [path],
        false,
        language,
        undefined,
        next,
        exportTarget,
        pronunciationProfile,
        false,
      );
      setItems((previous) =>
        previous.map(
          (item) => results.find((result) => result.path === item.path) ?? item,
        ),
      );
      setLecturaFallbackApprovals((previous) => {
        const next = { ...previous };
        delete next[path];
        return next;
      });
    } catch (error) {
      setOverrides(previousOverrides);
      setGlobalError(commandErrorMessage(error));
    } finally {
      void refreshLocalUsage();
      endBusy();
    }
  }

  function toggleSelect(path: string) {
    setSelected((previous) => {
      const next = new Set(previous);
      if (next.has(path)) next.delete(path);
      else next.add(path);
      return next;
    });
  }

  // `bundleReady` is the backend's own answer to "can a bundle be written for
  // this source", for the target that was analysed. The bundle carries that
  // target's project, so this list is the set of rows a bundle export can act on.
  const validItems = items.filter((item) => item.ok || item.bundleReady);
  const cycleTheme = () =>
    setTheme(
      theme === "dark" ? "light" : theme === "light" ? "system" : "dark",
    );
  const ThemeIcon =
    theme === "dark" ? MoonIcon : theme === "light" ? SunIcon : DesktopIcon;

  return (
    // The layout follows the window instead of sitting in a fixed 768px column:
    // enlarging the window used to leave the content centred at the same width.
    // The cap keeps long lines readable on a very wide screen, and the padding
    // tightens on a small one so nothing is cut off.
    <div className="mx-auto flex h-full w-full max-w-[min(100%,120rem)] flex-col gap-3 p-3 sm:gap-4 sm:p-5 lg:p-6">
      <header className="flex flex-col gap-2">
        <div className="flex min-w-0 items-center justify-between gap-2">
          <div className="min-w-0 flex-1">
            <h1 className="text-xl font-semibold tracking-tight sm:text-2xl">
              Verse
            </h1>
            <p className="truncate text-xs text-muted-foreground sm:text-sm">
              MIDI / score → Synthesizer V or OpenUtau vocals + audible reference
              mix
            </p>
          </div>
          <Button
            variant="ghost"
            size="icon"
            className="shrink-0"
            onClick={() => setShowSettings((shown) => !shown)}
            title="Settings"
          >
            <GearIcon />
          </Button>
        </div>
        <div className="flex flex-wrap items-center justify-end gap-2">
          {busy && (
            <Button variant="outline" onClick={() => void cancelPronunciation().catch((error) => setGlobalError(commandErrorMessage(error)))}>
              Cancel active operations
            </Button>
          )}
          <button
            type="button"
            className="rounded-md border px-2 py-1 hover:bg-accent"
            onClick={() => { setShowCorrections(false); setShowSettings(true); }}
            title="Open Lectura status and local usage in Settings"
          >
            <span className="sr-only">Open settings: </span>
            <LecturaStatusIndicator service={lecturaService} refreshing={lecturaRefreshing} />
          </button>
          <Button variant="outline" disabled={busy || correctionsBusy} onClick={() => setShowCorrections((shown) => !shown)}>Corrections</Button>
          <label className="flex items-center gap-2 text-xs text-muted-foreground">
            Pronunciation
            <select
              aria-label="Pronunciation"
              disabled={busy || correctionsBusy}
              value={pronunciationProfile}
              onChange={(event) => void changeTarget(exportTarget, event.target.value as PronunciationProfile)}
              className="max-w-48 rounded-md border bg-background px-2 py-1 text-foreground disabled:opacity-50"
            >
              <option value="automatic">Automatic FR + EN + ES + PT + DE</option>
              <option value="default">Default — no pronunciation fixes</option>
              <option value="frenchMillefeuille" disabled={exportTarget !== "ustx"}>
                French Millefeuille
              </option>
              <option value="englishArpabet" disabled={exportTarget !== "ustx"}>
                English ARPAbet
              </option>
              <option value="spanishDiffSinger" disabled={exportTarget !== "ustx"}>
                Spanish DiffSinger
              </option>
              <option value="portugueseDiffSinger" disabled={exportTarget !== "ustx"}>
                Portuguese DiffSinger
              </option>
              <option value="germanDiffSinger" disabled={exportTarget !== "ustx"}>
                German DiffSinger
              </option>
            </select>
            {exportTarget === "svp" && pronunciationProfile !== "automatic" && pronunciationProfile !== "default" && (
              <span>Default applies to Synthesizer V</span>
            )}
          </label>
          <Button
            variant="ghost"
            size="icon"
            onClick={cycleTheme}
            title="Theme"
          >
            <ThemeIcon />
          </Button>
        </div>
      </header>

      {showCorrections ? <ImportedCorrectionsReview onClose={() => setShowCorrections(false)} onReanalyse={reanalyseLoaded} onBusyChange={setCorrectionsBusy} hasLoadedSongs={items.length > 0} /> : showSettings ? (
        <Settings
          outDir={outDir}
          setOutDir={setOutDir}
          rendererPath={rendererPath}
          setRendererPath={setRendererPath}
          rendererStatus={rendererStatus}
          lecturaService={lecturaService}
          lecturaRefreshing={lecturaRefreshing}
          lecturaVersion={lecturaVersion}
          onLecturaVersionChange={(version) => void chooseLecturaVersion(version)}
          onLecturaRefresh={() => void refreshLectura()}
          exportTarget={exportTarget}
          pronunciationProfile={pronunciationProfile}
          onPronunciationChange={(profile) => void changeTarget(exportTarget, profile)}
          busy={busy}
          error={globalError}
          onClose={() => setShowSettings(false)}
        />
      ) : (
        <>
          <Dropzone onAdd={onAdd} dragging={dragging} disabled={busy} />
          {exportTarget === "ustx" && (pronunciationProfile === "automatic" || pronunciationProfile === "frenchMillefeuille" || pronunciationProfile === "englishArpabet") && (
            <p className="rounded-md border px-3 py-2 text-xs text-muted-foreground" role="note" aria-label="Lectura transfer disclosure">
              {pronunciationProfile === "automatic"
                ? "Automatic USTX may send short, complete source-owned French or English phrases for pronunciation and liaison. "
                : pronunciationProfile === "frenchMillefeuille"
                  ? "French Millefeuille may send short, complete source-owned French phrases for pronunciation and liaison. "
                  : "English ARPAbet may send short, complete source-owned English phrases for pronunciation. "}
              No audio or file metadata are sent; provider retention is unknown. Compatible
              phonetic readings are used for pronunciation. Successful
              phrase readings stay with analysis; failed lookups keep local readings.
              Exports never call Lectura.
            </p>
          )}
          <div className="flex flex-wrap items-center gap-2">
            <span className="text-sm text-muted-foreground">Export target</span>
            <div className="inline-flex overflow-hidden rounded-md border">
              <button
                disabled={busy}
                onClick={() => void changeTarget("ustx")}
                title="Write an OpenUtau .ustx project, in a vocal-only export and inside a complete bundle alike"
                className={
                  "px-3 py-1 text-sm disabled:opacity-50 " +
                  (exportTarget === "ustx"
                    ? "bg-primary text-primary-foreground"
                    : "hover:bg-accent")
                }
              >
                OpenUtau
              </button>
              <button
                disabled={busy}
                onClick={() => void changeTarget("svp")}
                title="Write a Synthesizer V .svp project, in a vocal-only export and inside a complete bundle alike"
                className={
                  "px-3 py-1 text-sm disabled:opacity-50 " +
                  (exportTarget === "svp"
                    ? "bg-primary text-primary-foreground"
                    : "hover:bg-accent")
                }
              >
                Synthesizer V
              </button>
            </div>
            <div className="flex-1" />
            {items.length > 0 && (
              <Button
                variant="ghost"
                size="sm"
                disabled={busy}
                onClick={() => { void releaseAnalysisSnapshots(items.map((item) => item.path)).catch((error) => setGlobalError(commandErrorMessage(error)));
                  setItems([]);
                  setSelected(new Set());
                  setOverrides({});
                  setExportErrors({});
                  setExportProgress({});
                  setLecturaFallbackApprovals({});
                  pendingLecturaExports.current.clear();
                  lecturaAnalysedSnapshots.current.clear();
                  setGlobalError(null);
                }}
              >
                <TrashIcon />
                Clear
              </Button>
            )}
            {selected.size > 0 && (
              <Button
                variant="secondary"
                disabled={busy}
                onClick={() => void exportManyBundles([...selected])}
              >
                Export selected complete projects ({selected.size})
              </Button>
            )}
            <Button
              disabled={!validItems.length || busy}
              onClick={() =>
                void exportManyBundles(validItems.map((item) => item.path))
              }
            >
              {busy ? "Working…" : "Export all complete projects"}
            </Button>
          </div>
          {globalError && (
            <div
              role="alert"
              className="rounded-md border border-destructive/40 bg-destructive/10 px-3 py-2 text-sm text-destructive"
            >
              {globalError}
            </div>
          )}
          <FileList
            items={items}
            busy={busy}
            exportErrors={exportErrors}
            exportProgress={exportProgress}
            exportTarget={exportTarget}
            approvedLecturaFallbacks={lecturaFallbackApprovals}
            onBundle={(item) => void exportOneBundle(item)}
            onVocals={(item) => void exportVocals(item)}
            onRetryLectura={(item) => void retryLiaisonAnalysis(item)}
            onConvertAnyway={(item) => {
              approveLocalFallback(item);
              const pending = pendingLecturaExports.current.get(item.path);
              pendingLecturaExports.current.delete(item.path);
              if (pending?.kind === "vocals") void exportVocals(item, true);
              else void exportOneBundle(item, true, pending?.outDir === outDir ? pending?.target : undefined);
            }}
            selected={selected}
            onToggleSelect={toggleSelect}
            onToggleVocal={toggleVocalExports}
          />
        </>
      )}
    </div>
  );
}
