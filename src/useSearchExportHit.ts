import type { SearchHit } from "./SearchOverlay";
import { exportSearchHit } from "./searchExport";
import { labelForSnapshot } from "./searchFind";
import type { SnapshotRow } from "./SnapshotList";
import type { useOverwriteAsk } from "./useOverwriteAsk";

export function runSearchExportHit(opts: {
  repoName: string;
  hit: SearchHit;
  snapshots: SnapshotRow[];
  askOverwrite: ReturnType<typeof useOverwriteAsk>["askOverwrite"];
  onActionId: (id: string | null) => void;
  onBusyLabel: (label: string | null) => void;
  onOverwriteOpenChange?: (open: boolean) => void;
  setNotice: (m: string | null) => void;
  setError: (m: string | null) => void;
  onSuccess?: (message: string | null) => void;
  onError?: (message: string | null) => void;
}) {
  void exportSearchHit({
    repoName: opts.repoName,
    hit: opts.hit,
    snapshotLabel: labelForSnapshot(opts.hit.snapshot_id, opts.snapshots),
    hooks: {
      onActionId: opts.onActionId,
      onBusyLabel: opts.onBusyLabel,
      onOverwriteOpenChange: opts.onOverwriteOpenChange,
      onSuccess: (message) => {
        opts.setNotice(message);
        opts.setError(null);
        opts.onSuccess?.(message);
      },
      onError: (message) => {
        opts.setNotice(null);
        opts.setError(message);
        opts.onError?.(message);
      },
    },
    askOverwrite: opts.askOverwrite,
  });
}
