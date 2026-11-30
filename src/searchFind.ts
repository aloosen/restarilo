import { invoke } from "@tauri-apps/api/core";
import { beginAction } from "./fileActionInvoke";
import { formatSnapshotOption } from "./formatSize";
import type { SnapshotRow } from "./SnapshotList";
import type { SearchHit } from "./SearchOverlay";
import {
  startSearchIndexListen,
  type SearchIndexProgressEvent,
} from "./searchIndexListen";

export const SEARCH_DISPLAY_CAP = 200;

export type FindPathsResult = {
  matches: SearchHit[];
  partial: boolean;
  truncated: boolean;
};

export function labelForSnapshot(
  id: string,
  snapshots: SnapshotRow[],
): string {
  const row = snapshots.find((s) => s.id === id);
  if (row) return formatSnapshotOption(row).text;
  return id.slice(0, 8);
}

export async function runFindSearch(opts: {
  repoName: string;
  query: string;
  snapshotId: string | null;
  snapshotIds: string[];
  hooks: {
    onSuccess?: (message: string | null) => void;
    onError?: (message: string | null) => void;
    onActionId?: (id: string | null) => void;
    onBusyLabel?: (label: string | null) => void;
    onIndexProgress?: (ev: SearchIndexProgressEvent) => void;
  };
}): Promise<FindPathsResult> {
  const id = await beginAction("search", opts.hooks);
  const unlisten = await startSearchIndexListen({
    actionId: id,
    onProgress: (ev) => opts.hooks.onIndexProgress?.(ev),
  });
  try {
    const result = await invoke<FindPathsResult>("find_paths", {
      repoName: opts.repoName,
      query: opts.query,
      snapshotId: opts.snapshotId,
      snapshotIds: opts.snapshotIds,
      actionId: id,
    });
    opts.hooks.onActionId?.(null);
    opts.hooks.onBusyLabel?.(null);
    return result;
  } catch (e: unknown) {
    const msg = String(e);
    opts.hooks.onActionId?.(null);
    opts.hooks.onBusyLabel?.(null);
    if (msg.includes("CANCELLED:")) {
      opts.hooks.onSuccess?.(null);
      opts.hooks.onError?.(null);
      throw e;
    }
    throw e;
  } finally {
    unlisten();
  }
}

export function capMatches(matches: SearchHit[]): {
  shown: SearchHit[];
  truncated: boolean;
} {
  if (matches.length > SEARCH_DISPLAY_CAP) {
    return {
      shown: matches.slice(0, SEARCH_DISPLAY_CAP),
      truncated: true,
    };
  }
  return { shown: matches, truncated: false };
}
