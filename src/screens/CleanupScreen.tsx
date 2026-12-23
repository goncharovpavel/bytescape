import { useMemo, useState } from "react";
import { SearchIcon } from "../components/icons";
import { formatBytes } from "../format";
import type { CleanupSuggestion, DuplicateSet, ScanMeta } from "../types";
import { DuplicatesTab } from "./cleanup/DuplicatesTab";
import { shownSets, totalSize } from "./cleanup/duplicates";
import { NothingHere } from "./cleanup/parts";
import { SuggestedTab } from "./cleanup/SuggestedTab";

interface CleanupScreenProps {
  scan: ScanMeta | null;
  /** null while the scan is being looked through. */
  suggestions: CleanupSuggestion[] | null;
  /** null while files are being compared. */
  duplicates: DuplicateSet[] | null;
}

type Tab = "suggested" | "duplicates";

const ABOUT: Record<Tab, string> = {
  suggested: "Read Only: these are recommendations to review and remove yourself. Nothing is selected, moved or deleted by Bytescape.",
  duplicates: "Read Only: files with exactly the same contents. One of each would stay; Bytescape only shows them."
};

export function CleanupScreen({ scan, suggestions, duplicates }: CleanupScreenProps) {
  const [tab, setTab] = useState<Tab>("suggested");
  /** For each set, the file the user would keep. */
  const [chosen, setChosen] = useState<ReadonlyMap<string, string>>(new Map());

  const sets = useMemo(() => duplicates && shownSets(duplicates, chosen), [duplicates, chosen]);
  const sizes: Record<Tab, number | null> = {
    suggested: suggestions && suggestions.reduce((sum, item) => sum + item.size, 0),
    duplicates: sets && sets.reduce((sum, set) => sum + totalSize(set.copies), 0)
  };
  const tabButton = (name: Tab, label: string) => (
    <button type="button" role="tab" aria-selected={tab === name} className={`cleanup-tab ${tab === name ? "active" : ""}`} onClick={() => setTab(name)}>
      {label} <span>{sizes[name] === null ? "…" : formatBytes(sizes[name])}</span>
    </button>
  );

  return (
    <div className="cleanup-screen">
      <div className="cleanup-header">
        <div>
          <div className="cleanup-header-title-row">
            <div className="cleanup-header-icon">
              <SearchIcon size={17} />
            </div>
            <div className="cleanup-header-title">Cleanup recommendations</div>
          </div>
          <div className="cleanup-header-sub">{ABOUT[tab]}</div>
        </div>
        {scan ? (
          <div style={{ textAlign: "right", flex: "0 0 auto" }}>
            <div style={{ fontSize: 11, color: "var(--fg-3)" }}>Could free up to</div>
            <div style={{ fontSize: 26, fontWeight: 700, color: "var(--ok)" }}>{sizes[tab] === null ? "…" : formatBytes(sizes[tab])}</div>
          </div>
        ) : null}
      </div>

      {scan ? (
        <div className="cleanup-tabs" role="tablist">
          {tabButton("suggested", "Suggested")}
          {tabButton("duplicates", "Duplicates")}
        </div>
      ) : null}

      {!scan ? (
        <NothingHere icon={<SearchIcon size={26} />} title="No scan yet" text="Scan a folder in Analyze first. Then you see here what could be reviewed." />
      ) : tab === "suggested" ? (
        <SuggestedTab scanId={scan.id} suggestions={suggestions} />
      ) : (
        <DuplicatesTab
          scanId={scan.id}
          sets={sets}
          onKeep={(id, path) => setChosen((current) => new Map(current).set(id, path))}
        />
      )}
    </div>
  );
}
