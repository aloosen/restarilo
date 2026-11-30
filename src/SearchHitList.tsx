import type { SearchHit } from "./SearchOverlay";

type Props = {
  matches: SearchHit[];
  truncated: boolean;
  showSnapshotLabels: boolean;
  covered: boolean;
  searching: boolean;
  labelForSnapshot: (id: string) => string;
  onShowHit?: (hit: SearchHit) => void;
  onExportHit?: (hit: SearchHit) => void;
};

export function SearchHitList(p: Props) {
  return (
    <>
      {p.truncated && (
        <p className="search-status">Too many matches — refine your query</p>
      )}
      <ul className="search-hit-list">
        {p.matches.map((hit) => (
          <li key={`${hit.snapshot_id}\0${hit.path}`} className="search-hit">
            <div className="search-hit-main">
              <span className="search-hit-path" title={hit.path}>
                {hit.path}
              </span>
              {p.showSnapshotLabels && (
                <span className="search-hit-snap">
                  {p.labelForSnapshot(hit.snapshot_id)}
                </span>
              )}
            </div>
            <div className="search-hit-actions">
              <button
                type="button"
                disabled={!p.onShowHit || p.covered || p.searching}
                onClick={() => p.onShowHit?.(hit)}
              >
                Show
              </button>
              <button
                type="button"
                disabled={!p.onExportHit || p.covered || p.searching}
                onClick={() => p.onExportHit?.(hit)}
              >
                Export
              </button>
            </div>
          </li>
        ))}
      </ul>
    </>
  );
}
