import type { SearchHit, SearchMode } from "./SearchOverlay";
import { runFindSearch } from "./searchFind";
import type { SearchIndexProgressEvent } from "./searchIndexListen";
import type { SnapshotRow } from "./SnapshotList";

export async function executeSearch(opts: {
  mode: SearchMode;
  query: string;
  repoName: string;
  snapshotId: string | null;
  snapshots: SnapshotRow[];
  onActionId: (id: string | null) => void;
  onBusyLabel: (label: string | null) => void;
  onIndexProgress: (ev: SearchIndexProgressEvent) => void;
  setError: (m: string | null) => void;
}): Promise<
  | { kind: "ok"; matches: SearchHit[]; truncated: boolean; partial: boolean }
  | { kind: "cancelled" }
  | { kind: "abort" }
> {
  const snap = opts.mode === "current" ? opts.snapshotId : null;
  if (opts.mode === "current" && !snap) {
    opts.setError("No snapshot selected");
    return { kind: "abort" };
  }
  const snapshotIds =
    opts.mode === "current" && snap
      ? [snap]
      : opts.snapshots.map((s) => s.id);
  try {
    const final = await runFindSearch({
      repoName: opts.repoName,
      query: opts.query,
      snapshotId: snap,
      snapshotIds,
      hooks: {
        onActionId: opts.onActionId,
        onBusyLabel: opts.onBusyLabel,
        onIndexProgress: opts.onIndexProgress,
      },
    });
    return {
      kind: "ok",
      matches: final.matches,
      truncated: final.truncated,
      partial: final.partial,
    };
  } catch (e: unknown) {
    if (String(e).includes("CANCELLED:")) return { kind: "cancelled" };
    opts.setError(String(e));
    return { kind: "abort" };
  }
}
