import type { ScanMeta } from "../types";
import { formatBytes } from "../format";
import { FolderIcon, PlusIcon } from "../components/icons";

interface ScansScreenProps {
  scans: ScanMeta[];
  onOpen: (scan: ScanMeta) => void;
  onNewScan: () => void;
}

const STATUS_LABELS: Record<ScanMeta["status"], string> = {
  running: "Scanning",
  complete: "Finished",
  cancelled: "Cancelled",
  failed: "Failed"
};

/** Scans live only in this session's temporary folder; nothing is kept on disk after quitting. */
export function ScansScreen({ scans, onOpen, onNewScan }: ScansScreenProps) {
  const latest = scans.slice(0, 1);

  return (
    <div className="scans-screen">
      <div className="scans-header">
        <div>
          <div className="screen-title">This session</div>
          <div className="screen-sub">
            Read Only: scan data is kept only in a private temporary folder for this session and is removed when you quit. Your
            files are never changed or deleted.
          </div>
        </div>
        <button type="button" className="btn-primary" onClick={onNewScan}>
          <PlusIcon /> New scan
        </button>
      </div>
      <div className="scans-list">
        {latest.map((scan) => (
          <div
            role="button"
            tabIndex={0}
            key={scan.id}
            className="scan-card"
            onClick={() => onOpen(scan)}
            onKeyDown={(event) => {
              if (event.key === "Enter" || event.key === " ") {
                event.preventDefault();
                onOpen(scan);
              }
            }}
          >
            <div className="scan-card-icon">
              <FolderIcon size={18} />
            </div>
            <div style={{ flex: 1, minWidth: 0 }}>
              <div className="mono scan-card-path">{scan.rootPath}</div>
              <div className="scan-card-meta">
                {STATUS_LABELS[scan.status]} · {scan.progress.entriesScanned.toLocaleString()} items
                {scan.progress.errors ? ` · ${scan.progress.errors} errors` : ""}
              </div>
            </div>
            <div style={{ textAlign: "right", flex: "0 0 auto" }}>
              <div style={{ fontSize: 17, fontWeight: 700 }}>{formatBytes(scan.progress.bytesScanned)}</div>
              <div style={{ fontSize: 12, color: "var(--fg-3)", marginTop: 2 }}>{new Date(scan.startedAt).toLocaleString()}</div>
            </div>
            <span className="btn-secondary scan-card-open">Open</span>
          </div>
        ))}
        {!scans.length ? <div className="scans-empty">No scans yet.</div> : null}
      </div>
    </div>
  );
}
