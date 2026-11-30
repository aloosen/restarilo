import { useCallback, useEffect, useRef, useState } from "react";
import type { SearchHit, SearchMode } from "./SearchOverlay";
import type { SearchIndexProgressEvent } from "./searchIndexListen";
import type { SnapshotRow } from "./SnapshotList";
import { useOverwriteAsk } from "./useOverwriteAsk";
import { runSearchExportHit } from "./useSearchExportHit";
import { useSearchHotkey } from "./useSearchHotkey";
import { renderSearchOverlay } from "./useSearchOverlayView";
import { executeSearch } from "./useSearchRun";
import type { useActionCancel } from "./useActionCancel";

export function useSearchAppWire(opts: {
  enabled: boolean;
  repoName: string;
  snapshotId: string | null;
  snapshots: SnapshotRow[];
  actionBusy: boolean;
  overwriteOpen: boolean;
  uiBlocked?: boolean;
  cancellation: ReturnType<typeof useActionCancel>;
  onActionId: (id: string | null) => void;
  onBusyLabel: (label: string | null) => void;
  onOverwriteOpenChange?: (open: boolean) => void;
  onSuccess?: (message: string | null) => void;
  onError?: (message: string | null) => void;
  onShowHit?: (hit: SearchHit) => void;
}) {
  const { askOverwrite, modal: overwriteModal } = useOverwriteAsk();
  const [open, setOpen] = useState(false);
  const [mode, setMode] = useState<SearchMode>("current");
  const [query, setQuery] = useState("");
  const [result, setResult] = useState<{
    shown: SearchHit[];
    truncated: boolean;
    partial: boolean;
    repoName: string;
    mode: SearchMode;
  }>();
  const [indexMeta, setIndexMeta] = useState({
    phase: null as string | null,
    snapshotsDone: 0,
    snapshotsTotal: 0,
    entriesIndexed: 0,
  });
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [searching, setSearching] = useState(false);
  const [cancelled, setCancelled] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  const listenAlive = useRef(false);
  const onOpen = useCallback(() => {
    setOpen(true);
    input.current?.focus();
  }, []);
  const onCloseIdle = useCallback(() => setOpen(false), []);
  const uiBlocked = !!opts.uiBlocked;
  useSearchHotkey({
    enabled: opts.enabled,
    blocked: opts.actionBusy || opts.overwriteOpen || uiBlocked || searching,
    open,
    onOpen,
    onCloseIdle,
  });
  useEffect(() => {
    setResult(undefined);
    setError(null);
    setNotice(null);
    setCancelled(false);
  }, [opts.repoName]);

  const q = query.trim();
  const covered =
    opts.overwriteOpen || uiBlocked || (opts.actionBusy && !searching);
  const canSearch = opts.enabled && !covered && !searching && /[^/]/.test(q);

  function onIndexProgress(ev: SearchIndexProgressEvent) {
    if (!listenAlive.current) return;
    setIndexMeta({
      phase: ev.phase,
      snapshotsDone: ev.snapshotsDone,
      snapshotsTotal: ev.snapshotsTotal,
      entriesIndexed: ev.entriesIndexed,
    });
    if (ev.matches) {
      setResult({
        shown: ev.matches,
        truncated: ev.truncated,
        partial: ev.partial,
        repoName: opts.repoName,
        mode,
      });
    }
  }

  async function onSearch() {
    if (!canSearch) return;
    setSearching(true);
    setError(null);
    setNotice(null);
    setResult(undefined);
    setCancelled(false);
    setIndexMeta({ phase: null, snapshotsDone: 0, snapshotsTotal: 0, entriesIndexed: 0 });
    listenAlive.current = true;
    try {
      const out = await executeSearch({
        mode,
        query: q,
        repoName: opts.repoName,
        snapshotId: opts.snapshotId,
        snapshots: opts.snapshots,
        onActionId: opts.onActionId,
        onBusyLabel: opts.onBusyLabel,
        onIndexProgress,
        setError,
      });
      if (out.kind === "cancelled") setCancelled(true);
      else if (out.kind === "ok") {
        setResult({
          shown: out.matches,
          truncated: out.truncated,
          partial: out.partial,
          repoName: opts.repoName,
          mode,
        });
      }
    } finally {
      listenAlive.current = false;
      setSearching(false);
    }
  }

  function onExportHit(hit: SearchHit) {
    if (covered || searching || result?.repoName !== opts.repoName) return;
    runSearchExportHit({
      repoName: opts.repoName,
      hit,
      snapshots: opts.snapshots,
      askOverwrite,
      onActionId: opts.onActionId,
      onBusyLabel: opts.onBusyLabel,
      onOverwriteOpenChange: opts.onOverwriteOpenChange,
      setNotice,
      setError,
      onSuccess: opts.onSuccess,
      onError: opts.onError,
    });
  }

  const remapSnapshotId = useCallback((oldId: string, newId: string) => {
    if (oldId === newId) return;
    setResult((prev) =>
      prev
        ? {
            ...prev,
            shown: prev.shown.map((h) =>
              h.snapshot_id === oldId ? { ...h, snapshot_id: newId } : h,
            ),
          }
        : prev,
    );
  }, []);

  const overlay = renderSearchOverlay({
    open,
    mode,
    query,
    covered,
    canSearch,
    input,
    result,
    repoName: opts.repoName,
    snapshots: opts.snapshots,
    indexMeta,
    error,
    notice,
    searching,
    cancelled,
    canCancel: searching && opts.actionBusy,
    cancellation: opts.cancellation,
    overwriteModal,
    onClose: onCloseIdle,
    onModeChange: setMode,
    onQueryChange: setQuery,
    onSearch: () => void onSearch(),
    onShowHit: (hit) => {
      setOpen(false);
      opts.onShowHit?.(hit);
    },
    onExportHit,
  });

  return { overlay, open, searching, setOpen, remapSnapshotId };
}
