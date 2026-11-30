import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { SearchHit } from "./SearchOverlay";

export type SearchIndexProgressEvent = {
  actionId: string;
  repoName: string;
  scope: string;
  snapshotsDone: number;
  snapshotsTotal: number;
  entriesIndexed: number;
  partial: boolean;
  truncated: boolean;
  phase: string;
  matches?: SearchHit[];
};

export type SearchIndexListenHandlers = {
  actionId: string;
  onProgress: (ev: SearchIndexProgressEvent) => void;
};

/** Subscribe before invoke; drops events whose actionId ≠ in-flight search. */
export async function startSearchIndexListen(
  handlers: SearchIndexListenHandlers,
): Promise<UnlistenFn> {
  return listen<SearchIndexProgressEvent>("search-index-progress", (event) => {
    const payload = event.payload;
    if (!payload || payload.actionId !== handlers.actionId) return;
    handlers.onProgress(payload);
  });
}
