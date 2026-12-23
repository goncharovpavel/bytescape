import { useCallback, useEffect, useMemo, useState } from "react";
import type { CleanupSuggestion, DuplicateSet, HiddenFolders as HiddenFoldersOfScan, LogEntry, ScanMeta, StartPlace } from "./types";
import * as api from "./api";
import { applyTheme, loadStoredTheme, storeTheme, systemTheme, type Mode, type Theme } from "./theme";
import { formatBytes } from "./format";
import { TitleBar } from "./components/TitleBar";
import { Sidebar, type Screen } from "./components/Sidebar";
import { AnalyzeScreen } from "./screens/AnalyzeScreen";
import { CleanupScreen } from "./screens/CleanupScreen";
import { ScansScreen } from "./screens/ScansScreen";
import { LogsScreen } from "./screens/LogsScreen";
import { FilesByTypeModal } from "./FilesByTypeModal";
import { HiddenFolders } from "./components/HiddenFolders";

/** Newest first. News can come in the wrong order: a scan that has ended stays so. */
function withScan(scans: ScanMeta[], scan: ScanMeta): ScanMeta[] {
  const known = scans.find((item) => item.id === scan.id);
  if (known?.finishedAt && !scan.finishedAt) return scans;
  return [scan, ...scans.filter((item) => item !== known)].sort((a, b) => b.startedAt - a.startedAt);
}

export function App() {
  const [theme, setTheme] = useState<Theme>(() => loadStoredTheme() ?? systemTheme());
  // Not remembered: everyone starts in the view that needs no explaining.
  const [mode, setMode] = useState<Mode>("simple");
  const [sbCollapsed, setSbCollapsed] = useState(false);
  const [screen, setScreen] = useState<Screen>("analyze");
  const [showTypes, setShowTypes] = useState(false);

  /** null until the disks have answered: a sleeping one takes seconds. */
  const [startPlaces, setStartPlaces] = useState<StartPlace[] | null>(null);
  const [scans, setScans] = useState<ScanMeta[]>([]);
  const [chosenScanId, setChosenScanId] = useState<string | null>(null);
  const currentScan = scans.find((scan) => scan.id === chosenScanId) ?? scans[0] ?? null;
  const [logs, setLogs] = useState<LogEntry[]>([]);
  // Shown on the Analyze screen until the next scan starts.
  const [error, setError] = useState<string | null>(null);

  /** null while the scan is being looked through. */
  const [suggestions, setSuggestions] = useState<CleanupSuggestion[] | null>(null);
  const [duplicates, setDuplicates] = useState<DuplicateSet[] | null>(null);

  useEffect(() => applyTheme(theme), [theme]);

  const toggleTheme = useCallback(() => {
    setTheme((current) => {
      const next: Theme = current === "dark" ? "light" : "dark";
      storeTheme(next);
      api.setTheme(next).catch(() => {});
      return next;
    });
  }, []);

  useEffect(() => {
    api
      .getStartPlaces()
      .then(setStartPlaces)
      .catch((error: Error) => {
        setStartPlaces([]);
        setError(error.message);
      });
    api
      .listScans()
      .then(setScans)
      .catch((error: Error) => setError(error.message));
  }, []);

  // Once a scan has ended, look through it. Duplicates come later: finding them
  // means reading files. Both are read-only.
  const settledScanId = currentScan && currentScan.status !== "running" ? currentScan.id : null;
  useEffect(() => {
    setSuggestions(null);
    setDuplicates(null);
    if (!settledScanId) return;
    let isCurrent = true;
    const unlessOutdated =
      <T,>(set: (found: T) => void) =>
      (found: T) => {
        if (isCurrent) set(found);
      };
    api
      .getCleanupSuggestions(settledScanId)
      .catch(() => [])
      .then(unlessOutdated(setSuggestions));
    api
      .getDuplicates(settledScanId)
      .catch(() => [])
      .then(unlessOutdated(setDuplicates));
    return () => {
      isCurrent = false;
    };
  }, [settledScanId]);

  useEffect(() => {
    return api.onEvent((event) => {
      if (event.type === "scan-update") {
        setScans((items) => withScan(items, event.scan));
      } else if (event.type === "scan-deleted") {
        setScans((items) => items.filter((item) => item.id !== event.scanId));
      } else {
        setLogs((items) => [...items.slice(-799), event]);
      }
    });
  }, []);

  const startScan = useCallback(
    async (rootPath: string, options: { maxDepth?: number; includeHidden?: boolean } = {}) => {
      const trimmed = rootPath.trim() || "~";
      setError(null);
      setLogs([]);
      let scan: ScanMeta;
      try {
        scan = await api.startScan({
          folder: trimmed,
          maxDepth: options.maxDepth ?? 20,
          includeHidden: options.includeHidden ?? true
        });
      } catch (caught) {
        setError((caught as Error).message);
        return null;
      }
      setChosenScanId(scan.id);
      setScans((items) => withScan(items, scan));
      return scan;
    },
    []
  );

  const cancelScan = useCallback(async () => {
    if (!currentScan || currentScan.status !== "running") return;
    try {
      await api.stopScan(currentScan.id);
    } catch (caught) {
      setError((caught as Error).message);
      throw caught;
    }
  }, [currentScan]);

  const loadScan = useCallback((scan: ScanMeta) => {
    setScreen("analyze");
    setChosenScanId(scan.id);
  }, []);

  const diskUsage = useMemo(() => {
    if (!currentScan) return null;
    return { used: currentScan.progress.bytesScanned };
  }, [currentScan]);

  const visibleSuggestions = suggestions;
  const reclaimTotal = useMemo(() => (visibleSuggestions ?? []).reduce((sum, item) => sum + item.size, 0), [visibleSuggestions]);
  const reclaimTotalLabel = formatBytes(reclaimTotal);

  // Asked again when the window comes back to the front: the settings may have changed.
  const [needsAccess, setNeedsAccess] = useState(false);
  useEffect(() => {
    const ask = () => void api.needsAccess().then(setNeedsAccess, () => {});
    ask();
    window.addEventListener("focus", ask);
    return () => window.removeEventListener("focus", ask);
  }, []);
  /** undefined until a finished scan tells. */
  const [hidden, setHidden] = useState<HiddenFoldersOfScan | null>();
  useEffect(() => {
    setHidden(undefined);
    if (settledScanId) void api.getHiddenFolders(settledScanId).then(setHidden, () => {});
  }, [settledScanId]);
  const hiddenFolders = hidden || (hidden === undefined && needsAccess) ? <HiddenFolders hidden={hidden ?? null} /> : null;

  return (
    <div className="app-shell">
      <TitleBar mode={mode} onSetMode={setMode} theme={theme} onToggleTheme={toggleTheme} />
      <div className="app-body">
        <Sidebar
          collapsed={sbCollapsed}
          onToggleCollapsed={() => setSbCollapsed((value) => !value)}
          screen={screen}
          onSetScreen={setScreen}
          reclaimTotalLabel={visibleSuggestions?.length ? reclaimTotalLabel : null}
          diskUsage={diskUsage}
        />
        <main className="app-main">
          {screen === "analyze" ? (
            <AnalyzeScreen
              key={currentScan?.id || "empty"}
              mode={mode}
              scan={currentScan}
              startPlaces={startPlaces}
              error={error}
              reclaimTotalLabel={reclaimTotalLabel}
              suggestCount={visibleSuggestions?.length ?? 0}
              onStartScan={startScan}
              onCancelScan={cancelScan}
              onGoCleanup={() => setScreen("cleanup")}
              onOpenTypes={() => setShowTypes(true)}
              hiddenFolders={hiddenFolders}
              hidden={hidden ?? null}
            />
          ) : screen === "cleanup" ? (
            <CleanupScreen
              scan={currentScan}
              key={currentScan?.id || "empty"}
              suggestions={visibleSuggestions}
              duplicates={duplicates}
            />
          ) : screen === "scans" ? (
            <ScansScreen scans={scans} onOpen={loadScan} onNewScan={() => setScreen("analyze")} />
          ) : (
            <LogsScreen logs={logs} scan={currentScan} />
          )}
        </main>
      </div>
      <FilesByTypeModal open={showTypes} scan={currentScan} onClose={() => setShowTypes(false)} />
    </div>
  );
}
