import { UploadIcon } from "@radix-ui/react-icons";
import { MIDI_EXTENSIONS, SCORE_EXTENSIONS } from "@/lib/tauri";

const dotted = (extensions: readonly string[]) =>
  extensions.map((extension) => `.${extension}`).join(" · ");

export function Dropzone({
  onAdd,
  dragging,
  disabled,
}: {
  onAdd: () => void;
  dragging: boolean;
  disabled?: boolean;
}) {
  return (
    <button
      disabled={disabled}
      onClick={onAdd}
      className={
        "flex w-full shrink-0 items-center justify-center gap-3 rounded-xl border-2 border-dashed bg-card px-3 py-3 text-left transition-colors sm:px-5 sm:py-4 disabled:cursor-not-allowed disabled:opacity-50 " +
        (dragging
          ? "border-ring bg-accent"
          : "border-input hover:border-ring")
      }
    >
      <UploadIcon aria-hidden="true" className="size-5 shrink-0 text-muted-foreground" />
      <div>
        <div className="font-medium">Drop your files, or click to choose</div>
        {/* Split rather than listed flat: a score states which note owns a
            syllable and a MIDI file does not, and Verse never guesses the
            difference. The user chooses the source here, so this is where the
            difference is worth knowing. */}
        <div className="mt-1 flex flex-col gap-x-3 text-xs text-muted-foreground sm:flex-row sm:flex-wrap">
          <div>
            <span className="text-foreground">Scores</span>{" "}
            {dotted(SCORE_EXTENSIONS)}
          </div>
          <div>
            <span className="text-foreground">MIDI</span> {dotted(MIDI_EXTENSIONS)}
            {" — no verses, held syllables or part names"}
          </div>
        </div>
        <div className="text-xs text-muted-foreground">Multiple files supported. Prefer a score when available.</div>
      </div>
    </button>
  );
}
