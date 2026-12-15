import { useEffect, useState, type ReactNode } from "react";
import { getVersion } from "@tauri-apps/api/app";
import {
  ChevronLeftIcon,
  DesktopIcon,
  FileIcon,
  MoonIcon,
  ReloadIcon,
  SunIcon,
} from "@radix-ui/react-icons";
import { Button } from "@/components/ui/button";
import { Label } from "@/components/ui/label";
import { useTheme, type Theme } from "@/components/theme-provider";
import {
  pickDirectory,
  pickRenderer,
  type RendererStatus,
  type ExportTarget,
  type PronunciationServiceView,
  type LecturaServiceLimit,
  type PronunciationProfile,
} from "@/lib/tauri";
import type { LecturaVersionChoice } from "@/lib/pronunciation-preference";

const LECTURA_SERVICE_LABELS: Record<LecturaServiceLimit["name"], string> = {
  lexique: "Lexicon",
  lire: "Read",
  ecrire: "Write",
  corriger: "Correct",
  traduction: "Translate",
  synthese: "Synthesis",
  reconnaissance: "Recognition",
};
const lecturaUnitLabel = (unit: string) =>
  unit === "caracteres" ? "characters" : unit === "requetes" ? "requests" : unit === "secondes" ? "seconds" : unit;

export function Settings({
  outDir,
  setOutDir,
  rendererPath,
  setRendererPath,
  rendererStatus,
  lecturaService,
  lecturaRefreshing,
  lecturaVersion,
  onLecturaVersionChange,
  onLecturaRefresh,
  exportTarget,
  pronunciationProfile,
  onPronunciationChange,
  busy,
  error,
  onClose,
}: {
  outDir?: string;
  setOutDir: (directory?: string) => void;
  rendererPath?: string;
  setRendererPath: (path?: string) => void;
  rendererStatus: RendererStatus | null;
  lecturaService: PronunciationServiceView | null;
  lecturaRefreshing: boolean;
  lecturaVersion: LecturaVersionChoice;
  onLecturaVersionChange: (version: LecturaVersionChoice) => void;
  onLecturaRefresh: () => void;
  exportTarget: ExportTarget;
  pronunciationProfile: PronunciationProfile;
  onPronunciationChange: (profile: PronunciationProfile) => void;
  busy: boolean;
  error: string | null;
  onClose: () => void;
}) {
  const { theme, setTheme } = useTheme();
  const [versionMessage, setVersionMessage] = useState("Loading version…");

  useEffect(() => {
    let mounted = true;
    getVersion().then(
      (version) => {
        if (mounted) setVersionMessage(`Verse version ${version}`);
      },
      () => {
        if (mounted) setVersionMessage("Version unavailable");
      },
    );
    return () => { mounted = false; };
  }, []);

  const themes: { value: Theme; label: string; icon: ReactNode }[] = [
    { value: "system", label: "System", icon: <DesktopIcon /> },
    { value: "light", label: "Light", icon: <SunIcon /> },
    { value: "dark", label: "Dark", icon: <MoonIcon /> },
  ];

  const rendererMessage =
    rendererStatus === null
      ? "Checking MuseScore Studio…"
      : rendererStatus.state === "available"
        ? `${rendererStatus.provider ?? "MuseScore"} ready${rendererStatus.version ? ` · ${rendererStatus.version}` : ""}`
        : rendererStatus.message ??
          "MuseScore Studio 3.6.2 or 4 with score-parts support is required for complete bundles.";
  const lectura = lecturaService?.lectura;
  const lecturaStateMessage = !lectura
    ? "Checking Lectura service status…"
    : lectura.state === "available"
      ? `Available · ${lectura.version}`
      : lectura.state === "unvalidated"
        ? `Contract not validated · ${lectura.version ?? "unknown version"}`
        : "Unavailable · local pronunciation remains available";

  return (
    <div className="flex flex-col gap-6">
      <div className="flex items-center gap-2">
        <Button variant="ghost" size="icon" onClick={onClose} title="Back">
          <ChevronLeftIcon />
        </Button>
        <h2 className="text-lg font-semibold">Settings</h2>
      </div>

      <div className="flex flex-col gap-2">
        <Label htmlFor="pronunciation-profile">Pronunciation</Label>
        <select
          id="pronunciation-profile"
          value={pronunciationProfile}
          disabled={busy}
          onChange={(event) => onPronunciationChange(event.target.value as PronunciationProfile)}
          className="rounded-md border bg-background px-3 py-2 text-sm disabled:opacity-50"
        >
          <option value="automatic">Automatic French + English + Spanish + Portuguese + German</option>
          <option value="default">Default — no pronunciation fixes</option>
          <option value="frenchMillefeuille" disabled={exportTarget !== "ustx"}>
            French DiffSinger Millefeuille
          </option>
          <option value="englishArpabet" disabled={exportTarget !== "ustx"}>
            English DiffSinger ARPAbet
          </option>
          <option value="spanishDiffSinger" disabled={exportTarget !== "ustx"}>
            Spanish DiffSinger
          </option>
          <option value="portugueseDiffSinger" disabled={exportTarget !== "ustx"}>
            Portuguese DiffSinger (Portugal / Brazil)
          </option>
          <option value="germanDiffSinger" disabled={exportTarget !== "ustx"}>
            German DiffSinger
          </option>
        </select>
        {exportTarget === "svp" && pronunciationProfile !== "automatic" && pronunciationProfile !== "default" && (
          <p className="text-xs text-muted-foreground">Default applies to Synthesizer V; the selected OpenUtau profile is retained for later.</p>
        )}
        <p className="text-xs text-muted-foreground">
          {pronunciationProfile === "automatic"
            ? exportTarget === "ustx"
              ? "Automatic FR+EN+ES+PT+DE detects complete sung words in context, including songs in a single language. French uses Millefeuille, English uses ARPAbet, Spanish and Portuguese use their native DiffSinger phonemizers, and German uses OpenUtau's native DiffSinger German phonemizer without Verse-generated phone hints. German routing uses conservative local anchors and phrase context. Use OpenUtau 0.1.569 or newer and assign a compatible multilingual singer; Portuguese dialect depends on the singer and its pronunciation dictionary."
              : "Automatic FR+EN+ES+PT+DE runs fully offline and classifies complete sung words in context, including songs in a single language. German uses conservative local anchors and phrase context, with no German model or phone data added. Synthesizer V keeps Verse's existing lyric and phoneme serialization; no OpenUtau aliases or phonemizer metadata are injected."
            : pronunciationProfile === "germanDiffSinger"
              ? "German lyrics use OpenUtau's native DiffSinger German phonemizer without Verse-generated phone hints. Assign a compatible German singer after export."
            : pronunciationProfile === "spanishDiffSinger"
              ? "Spanish words use OpenUtau's native DiffSinger Spanish phonemizer. Assign a compatible Spanish DiffSinger singer after export; incomplete source words appear in diagnostics."
            : pronunciationProfile === "portugueseDiffSinger"
              ? "Portuguese lyrics from Portugal and Brazil use OpenUtau's native DiffSinger Portuguese phonemizer. Assign a compatible singer; regional pronunciation depends on its voicebank and dictionary, not automatic dialect detection."
            : pronunciationProfile === "englishArpabet"
            ? "English pronunciation for compatible DiffSinger banks, including UFR. Words or syllable layouts needing review appear in diagnostics."
            : pronunciationProfile === "frenchMillefeuille"
              ? "French pronunciation for compatible DiffSinger Millefeuille banks, including UFR. Words or syllable layouts needing review appear in diagnostics."
              : exportTarget === "ustx"
                ? "Default does not apply Verse's language routing or pronunciation preparation. Assigning a singer later in OpenUtau does not apply Verse's corrections."
                : "Default keeps Synthesizer V's existing lyric and phoneme serialization without automatic language routing."}
          {" "}Your choice is remembered even before importing a file; with files
          loaded, it is saved after reanalysis succeeds.
          {pronunciationProfile === "automatic" && (
            <> Language detection and pronunciation dictionaries use bundled local data;
            German routing uses local anchors and phrase context without a German model or phone table.</>
          )}
          {exportTarget === "ustx" && (pronunciationProfile === "automatic" || pronunciationProfile === "frenchMillefeuille" || pronunciationProfile === "englishArpabet") && (
            <>
              {pronunciationProfile === "automatic"
                ? "Automatic USTX may send short, complete source-owned French or English phrases for pronunciation and liaison. "
                : pronunciationProfile === "frenchMillefeuille"
                  ? "French Millefeuille may send short, complete source-owned French phrases for pronunciation and liaison. "
                  : "English ARPAbet may send short, complete source-owned English phrases for pronunciation. "}
              No audio or file metadata are sent; provider retention is unknown. Compatible
              phonetic readings are used for pronunciation. Successful
              phrase readings stay with this analysis; failed lookups keep local readings.
              Export never calls Lectura.
            </>
          )}
        </p>
        <section className="rounded-md border p-3" aria-label="Lectura pronunciation service">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <Label htmlFor="lectura-version">Lectura API version</Label>
            <Button
              variant="outline"
              size="sm"
              disabled={lecturaRefreshing}
              onClick={onLecturaRefresh}
            >
              <ReloadIcon aria-hidden="true" className={lecturaRefreshing ? "motion-safe:animate-spin" : undefined} />
              {lecturaRefreshing ? "Refreshing…" : "Refresh status"}
            </Button>
          </div>
          <select
            id="lectura-version"
            value={lecturaVersion}
            disabled={busy}
            onChange={(event) => onLecturaVersionChange(event.target.value as LecturaVersionChoice)}
            className="mt-2 w-full rounded-md border bg-background px-3 py-2 text-sm disabled:opacity-50"
          >
            <option value="auto">Automatic</option>
            {(lectura?.validatedVersions ?? []).map((version) => (
              <option key={version} value={version}>{version}</option>
            ))}
          </select>
          <p role="status" aria-live="polite" className={"mt-2 text-xs " + (lectura?.state === "available" ? "text-success" : "text-warning")}>
            {lecturaRefreshing ? "Checking Lectura service status…" : lecturaStateMessage}
          </p>
          {lectura?.message && <p className="mt-1 text-xs text-muted-foreground">{lectura.message}</p>}
          {lectura?.services.length ? (
            <div className="mt-2 border-t pt-2">
              <p className="mb-1 font-medium text-foreground">Published v1 limits · Verse uses Read only</p>
              <div className="space-y-1">
                {lectura.services.map((service) => (
                  <div key={service.name} className="grid grid-cols-[6rem_1fr] gap-2">
                    <span>{LECTURA_SERVICE_LABELS[service.name]} · {service.state === "ouvert" ? "open" : "closed"}</span>
                    <span className="text-right tabular-nums">
                      {service.maxPerRequest.toLocaleString()} {lecturaUnitLabel(service.maxPerRequestUnit ?? service.unit)} / request · {service.dailyQuotaPerIp.toLocaleString()} {lecturaUnitLabel(service.unit)} / IP / UTC day
                    </span>
                  </div>
                ))}
              </div>
              {lectura.reset && <p className="mt-1">{lectura.reset}</p>}
            </div>
          ) : lectura?.maxCharactersPerRequest != null && lectura.dailyCharactersPerIp != null ? (
            <p className="mt-1 text-xs text-muted-foreground">
              Published Read limit: {lectura.maxCharactersPerRequest.toLocaleString()} characters per request · {lectura.dailyCharactersPerIp.toLocaleString()} characters per IP each UTC day.
              {lectura.reset ? ` ${lectura.reset}.` : ""}
            </p>
          ) : null}
          <p className="mt-1 text-xs text-muted-foreground">
            Remaining server quota is unknown. Local counts cover this Verse installation only.
          </p>
          {lecturaService && !lecturaService.usageAvailable && lecturaService.usageWarning && (
            <p className="mt-1 text-xs text-warning" role="status">{lecturaService.usageWarning}</p>
          )}
          <div className="mt-3 border-t pt-2 text-xs">
            <p className="mb-1 font-medium text-foreground">Local usage · last 7 UTC days</p>
            <p className="mb-1 text-muted-foreground">
              Request totals may include failed sends that reached the request path; connection failures before a connection are excluded.
            </p>
            <div className="max-h-40 space-y-1 overflow-y-auto">
              {(lecturaService?.usage ?? []).map((day) => (
                <div key={day.utcDay} className="grid grid-cols-[5.5rem_1fr] gap-2">
                  <span>{new Date(day.utcDay * 86_400_000).toISOString().slice(0, 10)}</span>
                  <span className="text-right tabular-nums">
                    status {day.statusRequests} · lire {day.lireRequests} / {day.lireCharacters} chars · analyses {day.sourcesAnalyzed} · retries {day.retries} · exports {day.exports}
                  </span>
                </div>
              ))}
              {!lecturaService?.usage.length && <p>No local usage recorded.</p>}
            </div>
          </div>
        </section>
        <a className="text-xs underline" href="/licenses/french-community-dictionary.txt" target="_blank" rel="noreferrer">
          French community dictionary license
        </a>
        <a className="text-xs underline" href="/licenses/cmudict.txt" target="_blank" rel="noreferrer">
          CMU English dictionary license
        </a>
        <a className="text-xs underline" href="/licenses/spanish-community-dictionary.txt" target="_blank" rel="noreferrer">
          Spanish community dictionary license
        </a>
        <a className="text-xs underline" href="/licenses/portuguese-brazil-community-dictionary.txt" target="_blank" rel="noreferrer">
          Portuguese (Brazil) community dictionary license
        </a>
        <a className="text-xs underline" href="/licenses/portuguese-portugal-community-dictionary.txt" target="_blank" rel="noreferrer">
          Portuguese (Portugal) community dictionary license
        </a>
        <a className="text-xs underline" href="/licenses/mfa-pronunciation-dictionaries-cc-by-4.0.txt" target="_blank" rel="noreferrer">
          MFA Spanish and Portuguese pronunciation dictionaries license (CC BY 4.0)
        </a>
        <a className="text-xs underline" href="/licenses/mfa-pronunciation-attribution.txt" target="_blank" rel="noreferrer">
          MFA pronunciation dictionaries attribution and adaptation notice
        </a>
        {error && <p role="alert" className="text-sm text-destructive">{error}</p>}
      </div>

      <div className="flex flex-col gap-2">
        <Label>Appearance</Label>
        <div className="flex gap-2">
          {themes.map((option) => (
            <Button
              key={option.value}
              variant={theme === option.value ? "default" : "outline"}
              size="sm"
              onClick={() => setTheme(option.value)}
            >
              {option.icon}
              {option.label}
            </Button>
          ))}
        </div>
      </div>

      <div className="flex flex-col gap-2">
        <Label>Bundle output folder</Label>
        <div className="flex items-center gap-2">
          <div className="flex-1 truncate rounded-md border bg-muted px-3 py-2 text-sm text-muted-foreground">
            {outDir ?? "Next to each source file"}
          </div>
          <Button
            variant="outline"
            size="sm"
            onClick={async () => {
              const directory = await pickDirectory();
              if (directory) setOutDir(directory);
            }}
          >
            <FileIcon />
            Choose
          </Button>
          {outDir && (
            <Button
              variant="ghost"
              size="sm"
              onClick={() => setOutDir(undefined)}
            >
              Reset
            </Button>
          )}
        </div>
      </div>

      <div className="flex flex-col gap-2">
        <Label htmlFor="renderer-path">
          MuseScore Studio 3.6.2 / 4 renderer
        </Label>
        <div className="flex items-center gap-2">
          <input
            id="renderer-path"
            value={rendererPath ?? ""}
            onChange={(event) => setRendererPath(event.target.value)}
            placeholder="Auto-detect MuseScore Studio 3.6.2 or 4"
            className="min-w-0 flex-1 rounded-md border bg-background px-3 py-2 text-sm"
          />
          <Button
            variant="outline"
            size="sm"
            onClick={async () => {
              const path = await pickRenderer();
              if (path) setRendererPath(path);
            }}
          >
            <FileIcon />
            Choose
          </Button>
          {rendererPath && (
            <Button
              variant="ghost"
              size="sm"
              onClick={() => setRendererPath(undefined)}
            >
              Auto
            </Button>
          )}
        </div>
        <p
          className={
            "text-xs " +
            (rendererStatus?.state === "available"
              ? "text-success"
              : rendererStatus
                ? "text-warning"
                : "text-muted-foreground")
          }
        >
          {rendererMessage}
        </p>
        <p className="text-xs text-muted-foreground">
          MuseScore is not bundled with Verse. Complete bundle export is
          blocked when a compatible MuseScore 3.6.2 or 4 renderer cannot be
          detected and its score-parts capability validated; Verse never
          creates fake audio.
        </p>
      </div>

      <div className="rounded-md border bg-muted/40 p-3 text-xs text-muted-foreground">
        A complete <code>.versebundle</code> contains the byte-identical source,
        an auditable manifest, editable vocal notes, one real WAV stem per
        source Part and a muted WAV of the original full score. Assign a voice
        database in Synthesizer V to every vocal track. Vocal-reference stems
        start muted; accompaniment stems start active.
      </div>

      <footer aria-label="Application version" aria-live="polite" className="border-t pt-3 text-xs text-muted-foreground">
        {versionMessage}
      </footer>
    </div>
  );
}
