import type { SearchMode } from "./SearchOverlay";
import { formatSearchElapsed } from "./SearchOverlay";

type Props = {
  mode: SearchMode;
  searching: boolean;
  cancelling: boolean;
  elapsedSec: number;
  partial?: boolean;
  indexPhase?: string | null;
  snapshotsDone?: number;
  snapshotsTotal?: number;
  entriesIndexed?: number;
};

export function SearchProgress(p: Props) {
  if (!p.searching) return null;
  let progressLabel = "Searching current snapshot…";
  if (p.mode === "all") progressLabel = "Searching all snapshots…";
  if (p.cancelling) progressLabel = "Cancelling search…";
  if (p.partial && p.indexPhase === "build") {
    progressLabel = "Building search index…";
  } else if (p.partial && p.indexPhase === "query") {
    progressLabel = "Searching (partial results)…";
  }
  return (
    <div className="search-progress" role="status">
      <span className="search-spinner" aria-hidden="true" />
      <div>
        <strong>{progressLabel}</strong>
        {!p.cancelling && (
          <p className="search-status">
            Running for {formatSearchElapsed(p.elapsedSec)}
            {p.snapshotsTotal != null && p.snapshotsTotal > 0
              ? ` — snapshots ${p.snapshotsDone ?? 0}/${p.snapshotsTotal}`
              : p.mode === "all"
                ? " — this can take a while on remote repositories."
                : "."}{" "}
            {p.entriesIndexed != null && p.entriesIndexed > 0
              ? `(${p.entriesIndexed} paths indexed) `
              : null}
            Cancel if it seems stuck.
          </p>
        )}
      </div>
    </div>
  );
}
