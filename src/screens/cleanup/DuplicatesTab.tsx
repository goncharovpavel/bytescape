import * as api from "../../api";
import { datesTooltip } from "../../components/FileDatesLine";
import { CopyIcon, FolderIcon } from "../../components/icons";
import { formatBytes, formatDate, timeAgo } from "../../format";
import { useFileDates } from "../../useFileDates";
import { totalSize, type ShownSet } from "./duplicates";
import { NothingHere, Working } from "./parts";

interface DuplicatesTabProps {
  scanId: string | undefined;
  /** null while files are being compared. */
  sets: ShownSet[] | null;
  onKeep: (setId: string, path: string) => void;
}

function folderOf(path: string, name: string): string {
  return path.slice(0, -name.length - 1) || path.slice(0, 1);
}

/** Read-only duplicate analysis: one file stays, the others are copies to review by hand. */
export function DuplicatesTab({ scanId, sets, onKeep }: DuplicatesTabProps) {
  const dates = useFileDates(scanId, (sets ?? []).flatMap((set) => set.files.map((file) => file.path)));

  if (!sets) return <Working text="Comparing files…" />;
  if (!sets.length) return <NothingHere title="No duplicates" text="No file over 1 MB is here twice." />;

  return (
    <div className="cleanup-list">
      {sets.map((set) => (
        <section key={set.id} className="duplicate-set">
          <div className="duplicate-set-head">
            <div className="cleanup-row-icon">
              <CopyIcon />
            </div>
            <div style={{ flex: 1, minWidth: 0 }}>
              <div className="cleanup-row-name">{set.files.find((file) => file.path === set.keptPath)?.name}</div>
              <div className="duplicate-set-sub">
                {set.files.length} files, {formatBytes(Math.max(...set.files.map((file) => file.size)))} each
              </div>
            </div>
            <div className="mono cleanup-row-size">{formatBytes(totalSize(set.copies))}</div>
          </div>
          {set.files.map((file) => {
            const stays = file.path === set.keptPath;
            const fileDates = dates.get(file.path);
            return (
              <div key={file.path} className="duplicate-file">
                <div className="duplicate-file-slot">
                  {stays ? <span className="duplicate-stays">Stays</span> : <span className="pill pill-muted">Copy</span>}
                </div>
                <div style={{ flex: 1, minWidth: 0 }}>
                  <div className="duplicate-file-name">{file.name}</div>
                  <div className="mono cleanup-row-path" title={file.path}>
                    {folderOf(file.path, file.name)}
                  </div>
                </div>
                {stays ? null : (
                  <button type="button" className="duplicate-keep-btn" onClick={() => onKeep(set.id, file.path)}>
                    Keep this one
                  </button>
                )}
                <div className="cleanup-row-dates" title={datesTooltip(fileDates)}>
                  {fileDates?.createdAt ? <div>Created {formatDate(fileDates.createdAt)}</div> : null}
                  {fileDates?.lastReadAt ? <div>Last read {timeAgo(fileDates.lastReadAt)}</div> : null}
                </div>
                <button type="button" className="icon-btn" title="Show in folder" onClick={() => void api.openInFolder(file.path)}>
                  <FolderIcon size={15} />
                </button>
              </div>
            );
          })}
        </section>
      ))}
    </div>
  );
}
