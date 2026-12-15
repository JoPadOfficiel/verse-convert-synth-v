import type { PronunciationServiceView } from "@/lib/tauri";

export function lecturaStatusLabel(service: PronunciationServiceView | null, refreshing: boolean) {
  if (refreshing) return "Checking status…";
  if (!service) return "Status unknown";
  if (service.lectura.state === "available") return "Available";
  if (service.lectura.state === "unvalidated") return "Version not validated";
  return "Unavailable";
}

export function lecturaToday(service: PronunciationServiceView | null, now = Date.now()) {
  if (!service?.usageAvailable) return null;
  return service.usage.find((day) => day.utcDay === Math.floor(now / 86_400_000)) ?? {
    statusRequests: 0, lireRequests: 0, lireCharacters: 0, sourcesAnalyzed: 0, retries: 0, exports: 0,
  };
}

export function LecturaStatusIndicator({ service, refreshing }: {
  service: PronunciationServiceView | null;
  refreshing: boolean;
}) {
  const label = lecturaStatusLabel(service, refreshing);
  const today = lecturaToday(service);
  return (
    <span role="status" aria-live="polite" className="inline-flex items-center gap-2 text-xs">
      <span aria-hidden="true" className={refreshing
        ? "size-3 rounded-full border-2 border-current border-r-transparent motion-safe:animate-spin"
        : "size-2 rounded-full " + (service?.lectura.state === "available" ? "bg-success" : "bg-warning")} />
      <span>Lectura: {label}</span>
      <span className="text-muted-foreground">
        {today ? `Local today: ${today.lireRequests} reads · ${today.lireCharacters.toLocaleString()} chars` : "Local usage unavailable"}
      </span>
    </span>
  );
}
