import { datesTooltip } from "../../components/FileDatesLine";
import { FileIcon } from "../../components/icons";
import { formatBytes, formatDate, timeAgo } from "../../format";
import type { CleanupSuggestion } from "../../types";
import { useFileDates } from "../../useFileDates";
import { NothingHere, Working } from "./parts";

interface SuggestedTabProps {
  scanId: string | undefined;
  /** null while the scan is being looked through. */
  suggestions: CleanupSuggestion[] | null;
}

/** Read-only recommendations: what could be removed by hand, and why. */
export function SuggestedTab({ scanId, suggestions: found }: SuggestedTabProps) {
  const suggestions = found ?? [];
  // A suggestion covering many files (old logs) has no single date.
  const dates = useFileDates(scanId, suggestions.filter((item) => item.paths.length === 1).map((item) => item.path));

  if (!found) return <Working text="Looking for what can go…" />;
  if (!suggestions.length) return <NothingHere title="All cleaned up" text="No more recommendations for this folder." />;
  return (
    <div className="cleanup-list">
      {suggestions.map((item) => {
        const itemDates = dates.get(item.path);
        return (
          <div key={item.id} className="cleanup-row">
            <div className="cleanup-row-icon">
              <FileIcon />
            </div>
            <div style={{ flex: 1, minWidth: 0 }}>
              <div className="cleanup-row-name">{item.name}</div>
              <div style={{ display: "flex", alignItems: "center", gap: 9, marginTop: 4 }}>
                <span className="mono cleanup-row-path" title={item.path}>{item.path}</span>
                <span className="reason-tag">{item.reason}</span>
                {item.safe ? <span className="pill pill-ok">Can be made again</span> : <span className="pill pill-muted">Review first</span>}
              </div>
            </div>
            <div className="cleanup-row-dates" title={datesTooltip(itemDates)}>
              {itemDates?.createdAt ? <div>Created {formatDate(itemDates.createdAt)}</div> : null}
              {itemDates?.lastReadAt ? <div>Last read {timeAgo(itemDates.lastReadAt)}</div> : null}
            </div>
            <div className="mono cleanup-row-size">{formatBytes(item.size)}</div>
          </div>
        );
      })}
    </div>
  );
}
