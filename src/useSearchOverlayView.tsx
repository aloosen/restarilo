import type { ReactNode, RefObject } from "react";
import {
  SearchOverlay,
  type SearchHit,
  type SearchMode,
} from "./SearchOverlay";
import { labelForSnapshot } from "./searchFind";
import type { SnapshotRow } from "./SnapshotList";

type Result = {
  shown: SearchHit[];
  truncated: boolean;
  partial: boolean;
  repoName: string;
  mode: SearchMode;
};

type IndexMeta = {
  phase: string | null;
  snapshotsDone: number;
  snapshotsTotal: number;
  entriesIndexed: number;
};

export function renderSearchOverlay(opts: {
  open: boolean;
  mode: SearchMode;
  query: string;
  covered: boolean;
  canSearch: boolean;
  input: RefObject<HTMLInputElement | null>;
  result: Result | undefined;
  repoName: string;
  snapshots: SnapshotRow[];
  indexMeta: IndexMeta;
  error: string | null;
  notice: string | null;
  searching: boolean;
  cancelled: boolean;
  canCancel: boolean;
  cancellation: {
    cancelling: boolean;
    cancelError?: string;
    cancel: () => void;
  };
  overwriteModal: ReactNode;
  onClose: () => void;
  onModeChange: (m: SearchMode) => void;
  onQueryChange: (q: string) => void;
  onSearch: () => void;
  onShowHit: (hit: SearchHit) => void;
  onExportHit: (hit: SearchHit) => void;
}) {
  const visible =
    opts.result?.repoName === opts.repoName ? opts.result : undefined;
  return (
    <>
      <SearchOverlay
        open={opts.open}
        mode={opts.mode}
        query={opts.query}
        covered={opts.covered}
        canSearch={opts.canSearch}
        input={opts.input}
        matches={visible?.shown ?? null}
        truncated={visible?.truncated ?? false}
        partial={visible?.partial ?? opts.searching}
        indexPhase={opts.indexMeta.phase}
        snapshotsDone={opts.indexMeta.snapshotsDone}
        snapshotsTotal={opts.indexMeta.snapshotsTotal}
        entriesIndexed={opts.indexMeta.entriesIndexed}
        showSnapshotLabels={visible?.mode === "all"}
        error={opts.error}
        notice={opts.notice}
        searching={opts.searching}
        cancelled={opts.cancelled}
        canCancel={opts.canCancel}
        {...opts.cancellation}
        labelForSnapshot={(id) => labelForSnapshot(id, opts.snapshots)}
        onClose={opts.onClose}
        onModeChange={opts.onModeChange}
        onQueryChange={opts.onQueryChange}
        onSearch={opts.onSearch}
        onShowHit={opts.onShowHit}
        onExportHit={opts.onExportHit}
      />
      {opts.overwriteModal}
    </>
  );
}
