import { useEffect, useRef, useState, type RefObject } from "react";
import { SearchHitList } from "./SearchHitList";
import { SearchProgress } from "./SearchProgress";
import "./SearchOverlay.css";

export type SearchMode = "current" | "all";

export type SearchHit = {
  snapshot_id: string;
  path: string;
  name: string;
  is_dir: boolean;
};

type Props = {
  open: boolean;
  mode: SearchMode;
  query: string;
  covered: boolean;
  canSearch: boolean;
  input: RefObject<HTMLInputElement | null>;
  matches: SearchHit[] | null;
  truncated: boolean;
  partial?: boolean;
  indexPhase?: string | null;
  snapshotsDone?: number;
  snapshotsTotal?: number;
  entriesIndexed?: number;
  showSnapshotLabels: boolean;
  error: string | null;
  notice: string | null;
  searching: boolean;
  cancelled: boolean;
  canCancel: boolean;
  cancelling: boolean;
  cancelError?: string;
  cancel: () => void;
  labelForSnapshot: (id: string) => string;
  onClose: () => void;
  onModeChange: (mode: SearchMode) => void;
  onQueryChange: (query: string) => void;
  onSearch: () => void;
  onShowHit?: (hit: SearchHit) => void;
  onExportHit?: (hit: SearchHit) => void;
};

export function formatSearchElapsed(seconds: number): string {
  const m = Math.floor(seconds / 60);
  const s = seconds % 60;
  return `${m}:${s.toString().padStart(2, "0")}`;
}

export function SearchOverlay(p: Props) {
  const cancelButton = useRef<HTMLButtonElement>(null);
  const [elapsedSec, setElapsedSec] = useState(0);
  useEffect(() => {
    if (!p.open || p.covered) return;
    if (p.canCancel) cancelButton.current?.focus();
    else if (!p.searching) p.input.current?.focus();
  }, [p.open, p.canCancel, p.searching, p.covered, p.input]);
  useEffect(() => {
    if (!p.searching) {
      setElapsedSec(0);
      return;
    }
    const started = Date.now();
    setElapsedSec(0);
    const id = window.setInterval(() => {
      setElapsedSec(Math.floor((Date.now() - started) / 1000));
    }, 1000);
    return () => window.clearInterval(id);
  }, [p.searching]);
  if (!p.open) return null;

  const showHits = !!(p.matches && p.matches.length > 0);
  const showEmpty = !p.searching && p.matches && p.matches.length === 0;

  return (
    <div className="search-dimmer" role="presentation">
      <div
        className="search-panel"
        role="dialog"
        aria-modal="true"
        aria-labelledby="search-panel-title"
        inert={p.covered}
      >
        <div className="search-panel-head">
          <h2 id="search-panel-title">Search</h2>
          <button
            type="button"
            className="search-close"
            onClick={p.onClose}
            disabled={p.searching}
          >
            Close
          </button>
        </div>
        <div className="search-mode" role="group" aria-label="Search scope">
          <label>
            <input
              type="radio"
              name="search-mode"
              checked={p.mode === "current"}
              disabled={p.searching}
              onChange={() => p.onModeChange("current")}
            />{" "}
            Current snapshot
          </label>
          <label>
            <input
              type="radio"
              name="search-mode"
              checked={p.mode === "all"}
              disabled={p.searching}
              onChange={() => p.onModeChange("all")}
            />{" "}
            All snapshots
          </label>
        </div>
        <form
          className="search-row"
          onSubmit={(event) => {
            event.preventDefault();
            if (p.canSearch) p.onSearch();
          }}
        >
          <input
            ref={p.input}
            type="search"
            className="search-input"
            value={p.query}
            placeholder="File or path…"
            aria-label="File or path"
            disabled={p.searching}
            onChange={(e) => p.onQueryChange(e.target.value)}
          />
          {p.searching ? (
            <button
              type="button"
              className="search-close"
              ref={cancelButton}
              onClick={p.cancel}
              disabled={!p.canCancel || p.cancelling}
            >
              Cancel
            </button>
          ) : (
            <button type="submit" className="search-submit" disabled={!p.canSearch}>
              Search
            </button>
          )}
        </form>
        <SearchProgress
          mode={p.mode}
          searching={p.searching}
          cancelling={p.cancelling}
          elapsedSec={elapsedSec}
          partial={p.partial}
          indexPhase={p.indexPhase}
          snapshotsDone={p.snapshotsDone}
          snapshotsTotal={p.snapshotsTotal}
          entriesIndexed={p.entriesIndexed}
        />
        {p.searching && p.cancelError && (
          <p className="search-error" role="alert">
            {p.cancelError}
          </p>
        )}
        <div className="search-results" aria-live="polite" aria-busy={p.searching}>
          {p.cancelled && <p className="search-status">Search cancelled.</p>}
          {p.searching && p.partial && showHits && (
            <p className="search-status">Partial results while indexing…</p>
          )}
          {!p.searching && p.notice && (
            <p className="search-notice app-success">{p.notice}</p>
          )}
          {!p.searching && p.error && (
            <p className="search-error" role="alert">
              {p.error}
            </p>
          )}
          {showEmpty && <p className="search-status">No matches</p>}
          {showHits && (
            <SearchHitList
              matches={p.matches!}
              truncated={p.truncated}
              showSnapshotLabels={p.showSnapshotLabels}
              covered={p.covered}
              searching={p.searching}
              labelForSnapshot={p.labelForSnapshot}
              onShowHit={p.onShowHit}
              onExportHit={p.onExportHit}
            />
          )}
        </div>
      </div>
    </div>
  );
}
