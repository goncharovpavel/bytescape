// @vitest-environment jsdom
// The whole window, clicked through, with a small stand-in for the Rust side.
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { act, cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { App } from "../src/App";
import type { AppEvent, CleanupSuggestion, DuplicateSet, ExtensionTotal, FileRecord, ScanMeta, ScanNode, StartPlace } from "../src/types";

const MB = 1024 * 1024;
const SCAN: ScanMeta = {
  id: "scan-1",
  status: "complete",
  rootPath: "/home/me",
  startedAt: Date.now() - 1000,
  finishedAt: Date.now(),
  maxDepth: 40,
  includeHidden: true,
  error: null,
  outOfSpace: false,
  progress: { entriesScanned: 5, dirsScanned: 1, filesScanned: 3, bytesScanned: 6 * MB, errors: 0 }
};

function node(path: string, size: number, kind: ScanNode["kind"] = "file"): ScanNode {
  return { path, name: path.split("/").pop() ?? path, kind, size, totalChildren: 1, errorCount: 0, isHidden: false, hiddenCount: 0, modifiedAt: 1 };
}
const TREE: Record<string, ScanNode[]> = {
  "/home/me": [node("/home/me/Movies", 5 * MB, "directory"), node("/home/me/report.pdf", MB)],
  "/home/me/Movies": [node("/home/me/Movies/holiday.mov", 5 * MB)]
};
const MOV: ExtensionTotal = { extension: "mov", category: "videos", categoryLabel: "Videos", count: 60, totalSize: 5 * MB };
const suggestion = (name: string, safe: boolean): CleanupSuggestion => {
  const path = `/home/me/${name}`;
  return { id: path, name, path, paths: [path], size: MB, reason: "why", category: "cache", safe };
};

const FILM: DuplicateSet = {
  files: ["Movies/film.mov", "Downloads/film (1).mov", "Desktop/film copy.mov"].map((name) => ({
    path: `/home/me/${name}`,
    name: name.split("/")[1] ?? "",
    size: 2 * MB
  }))
};
const PLAN: DuplicateSet = { files: ["plan.zip", "plan (2).zip"].map((name) => ({ path: `/home/me/${name}`, name, size: MB })) };

const HOME: StartPlace = { kind: "home", path: "/home/me", name: "Home folder", label: "", freeBytes: 200 * MB, totalBytes: 1000 * MB };
const disk = (letter: string, label: string, freeBytes: number): StartPlace => {
  return { kind: "disk", path: `${letter}:\\`, name: `${letter}:`, label, freeBytes, totalBytes: 1000 * MB };
};

type Answer = (args: Record<string, never>) => unknown;
let calls: Array<[string, Record<string, unknown>]> = [];
let answers: Record<string, Answer> = {};
const asked = (command: string) => calls.filter(([name]) => name === command).map(([, args]) => args);
const say = (event: AppEvent) => act(() => emit("bytescape", event));
const FORBIDDEN = [
  "trash",
  "undo_trash",
  "delete_scan",
  "storage",
  "set_storage",
  "set_keep_scans",
  "agent_message",
  "allow_agents",
  "stop_agents",
  "agents_may_trash",
  "let_agents_trash",
  "answer_trash",
  "confirm"
];
const noForbiddenCalls = () => {
  const made = calls.map(([name]) => name);
  expect(made.filter((name) => FORBIDDEN.includes(name))).toEqual([]);
};

function start(changes: Record<string, Answer> = {}) {
  answers = {
    start_places: () => [HOME],
    scans: () => [SCAN],
    start_scan: () => SCAN,
    stop_scan: () => null,
    folder: ({ path }) => ({ scan: SCAN, node: node(path, 6 * MB, "directory"), children: TREE[path] ?? [], errors: [] }),
    suggestions: () => [suggestion("cache", true), suggestion("old.zip", false)],
    duplicates: () => [FILM, PLAN],
    needs_access: () => false,
    hidden_folders: () => null,
    file_dates: ({ paths }) => (paths as string[]).map((path) => ({ path, createdAt: 1e12, lastReadAt: 1.1e12 })),
    ...changes
  };
  render(<App />);
  return userEvent.setup();
}

beforeEach(() => {
  calls = [];
  localStorage.clear();
  vi.stubGlobal("matchMedia", () => ({ matches: false }));
  vi.stubGlobal(
    "ResizeObserver",
    class {
      constructor(private readonly heard: ResizeObserverCallback) {}
      observe() {
        this.heard([{ contentRect: { width: 900, height: 600 } } as ResizeObserverEntry], this as unknown as ResizeObserver);
      }
      disconnect() {}
    }
  );
  mockIPC(
    (command, args) => {
      calls.push([command, args as Record<string, unknown>]);
      const answer = answers[command];
      if (!answer) throw new Error(`nobody answers ${command}`);
      return answer(args as Record<string, never>);
    },
    { shouldMockEvents: true }
  );
});
afterEach(async () => {
  cleanup();
  await new Promise((resolve) => setTimeout(resolve)); // the window stops listening
  clearMocks();
  vi.unstubAllGlobals();
});

const listed = () => [...document.querySelectorAll(".simple-list-row")].map((row) => row.textContent ?? "");

test("Read Only: analysis and recommendations stay, with no delete actions or AI", async () => {
  start();
  await screen.findAllByText("Movies");
  expect(screen.getAllByText("Read Only").length).toBeGreaterThan(0);
  expect(screen.queryByTitle("Ask AI")).toBeNull();
  expect(screen.queryByText(/Ask AI/)).toBeNull();
  expect(await screen.findByText(/Could free up 2\.00 MB/)).toBeTruthy();
  expect(screen.queryByText("Move to Trash")).toBeNull();
  expect(document.querySelector(".row-trash-btn")).toBeNull();
  expect(document.querySelector(".trash-toast")).toBeNull();
  noForbiddenCalls();
});

test("cleanup recommendations and duplicates are shown without any way to remove them", async () => {
  const user = start();
  await screen.findAllByText("Movies");
  await user.click(await screen.findByTitle("Cleanup"));
  expect(await screen.findByText("cache")).toBeTruthy();
  expect(screen.getByText("old.zip")).toBeTruthy();
  expect(screen.getByText(/Read Only: these are recommendations/)).toBeTruthy();
  expect(screen.queryByText("Move to Trash")).toBeNull();
  expect(document.querySelector(".trash-selected-btn")).toBeNull();
  expect(document.querySelector(".cleanup-toolbar")).toBeNull();
  expect(screen.queryAllByRole("checkbox")).toEqual([]);

  await user.click(screen.getByRole("tab", { name: /Duplicates/ }));
  expect(await screen.findByText("film (1).mov")).toBeTruthy();
  expect(screen.queryByText("Select all copies")).toBeNull();
  expect(screen.queryByText("Move to Trash")).toBeNull();
  expect(screen.queryAllByRole("checkbox")).toEqual([]);
  const staying = () =>
    [...document.querySelectorAll(".duplicate-file")]
      .filter((row) => row.querySelector(".duplicate-stays"))
      .map((row) => row.querySelector(".duplicate-file-name")?.textContent);
  expect(staying()).toEqual(["film.mov", "plan.zip"]);
  await user.click(screen.getAllByText("Keep this one")[0] as HTMLElement);
  expect(staying()).toEqual(["film (1).mov", "plan.zip"]);
  expect(screen.getByText(/Read Only: files with exactly/)).toBeTruthy();
  noForbiddenCalls();
});

test("the scans screen keeps no delete buttons and no storage or retention settings", async () => {
  const user = start();
  await user.click(await screen.findByText("Scans"));
  expect(await screen.findByText("This session")).toBeTruthy();
  expect(screen.getByText(/private temporary folder for this session/)).toBeTruthy();
  expect(screen.queryByText("Delete")).toBeNull();
  expect(screen.queryByText("Delete old scans")).toBeNull();
  expect(screen.queryByRole("combobox")).toBeNull();
  expect(screen.queryByText("Change…")).toBeNull();
  expect(screen.getByText("New scan")).toBeTruthy();
  noForbiddenCalls();
});

test("Advanced mode opens folders from the map and still shows paths", async () => {
  const user = start();
  await user.click(await screen.findByText("Advanced"));
  await user.click(await screen.findByTitle(/^Movies · 5\.00 MB · click to open/));
  expect(await screen.findByTitle(/^holiday\.mov/)).toBeTruthy();
  await waitFor(() => expect(document.querySelector(".detail-panel-stats")?.textContent).toContain("Created"));
  expect(screen.getByText("Reveal")).toBeTruthy();
  expect(screen.getByText("Copy path")).toBeTruthy();
  expect(document.querySelector(".row-trash-btn")).toBeNull();
  noForbiddenCalls();
});

test("files by type: a group opens, loads more, and the filter narrows it", async () => {
  const file = (index: number): FileRecord => {
    const name = `clip-${index}.mov`;
    return { path: `/${name}`, name, size: MB, modifiedAt: 1, category: "videos", extension: "mov" };
  };
  const user = start({
    file_types: () => ({
      all: { count: 63, totalSize: 6 * MB },
      categories: [{ category: "videos", label: "Videos", count: 60, totalSize: 5 * MB }],
      extensions: [MOV]
    }),
    files: ({ offset, limit }) => ({
      count: 60,
      totalSize: 5 * MB,
      files: Array.from({ length: Math.min(limit, 60 - offset) }, (_, index) => file(offset + index))
    })
  });
  await user.click(await screen.findByText("Break down by file type"));
  await user.click(await screen.findByText(".mov"));
  expect(await screen.findByText("clip-49.mov")).toBeTruthy();
  await user.click(screen.getByText(/Load more \(10 remaining\)/));
  expect(await screen.findByText("clip-59.mov")).toBeTruthy();
  expect(screen.queryByText(/Load more/)).toBeNull();
  expect(asked("files")[1]).toEqual({ scanId: "scan-1", filter: { extension: "mov", exact: true }, offset: 50, limit: 50 });
  await user.click(within(document.querySelector(".files-modal-chips") as HTMLElement).getByText("Videos"));
  await waitFor(() => expect(asked("file_types").at(-1)).toEqual({ scanId: "scan-1", filter: { category: "videos", extension: "" } }));
  noForbiddenCalls();
});

test("a folder that cannot be scanned says why, and the next try works", async () => {
  let isWrong = true;
  const user = start({
    scans: () => [],
    start_scan: () => {
      if (isWrong) throw { message: "Folder not found: /nowhere" };
      return SCAN;
    }
  });
  await user.click(await screen.findByText("Scan home folder"));
  expect(await screen.findByText("Folder not found: /nowhere")).toBeTruthy();
  isWrong = false;
  await user.click(screen.getByText("Scan home folder"));
  await waitFor(() => expect(listed()[0]).toContain("Movies"));
  expect(screen.queryByText(/Folder not found/)).toBeNull();
  expect(asked("start_scan")[0]).toEqual({ folder: "/home/me", maxDepth: 40, includeHidden: true });
});

test("not enough space for temporary scan data is shown as an error, with no storage setting offered", async () => {
  const user = start({
    scans: () => [],
    start_scan: () => {
      throw { message: "Not enough free space for temporary scan data in /tmp" };
    }
  });
  await user.click(await screen.findByText("Scan home folder"));
  expect(await screen.findByText("Not enough free space for temporary scan data in /tmp")).toBeTruthy();
  expect(screen.queryByText("Scan data location")).toBeNull();
  expect(screen.queryByText("Choose folder…")).toBeNull();
  noForbiddenCalls();
});

test("progress shows while scanning, and Stop asks the scan to end", async () => {
  const running: ScanMeta = { ...SCAN, status: "running", finishedAt: null };
  const user = start({ scans: () => [running] });
  expect(await screen.findByText("Scanning")).toBeTruthy();
  await say({ type: "scan-update", scan: { ...running, progress: { ...running.progress, entriesScanned: 1234 } } });
  expect(await screen.findByText(/1,234 files/)).toBeTruthy();
  await user.click(screen.getByText("Stop"));
  expect(asked("stop_scan")).toEqual([{ scanId: "scan-1" }]);
  expect(await screen.findByText("Stopping…")).toBeTruthy();
  await say({ type: "scan-update", scan: { ...SCAN, status: "cancelled" } });
  expect(await screen.findByText(/total/)).toBeTruthy();
});

test("on Windows every disk can be chosen, and a full one stands out", async () => {
  const user = start({ scans: () => [], start_places: () => [disk("C", "Windows", 50 * MB), disk("D", "", 600 * MB)] });
  expect(await screen.findByText("Scan C:")).toBeTruthy();
  const [c, d] = screen.getAllByRole("radio") as [HTMLElement, HTMLElement];
  expect(c.textContent).toBe("C: Windows50.0 MB free of 1000 MB");
  expect([c, d].map((card) => card.querySelector(".full") !== null)).toEqual([true, false]);
  await user.click(d);
  await user.click(screen.getByText("Scan D:"));
  expect(asked("start_scan")[0]?.folder).toBe("D:\\");
});

test("choosing another folder scans it right away, and closing the picker does nothing", async () => {
  let picked: string | null = null;
  const user = start({ scans: () => [], pick_folder: () => picked });
  await user.click(await screen.findByText("Choose another folder…"));
  await waitFor(() => expect(asked("pick_folder")).toHaveLength(1));
  expect(asked("start_scan")).toEqual([]);
  picked = "/work";
  await user.click(screen.getByText("Choose another folder…"));
  await waitFor(() => expect(asked("start_scan")[0]?.folder).toBe("/work"));
});

test("the log and the theme still work, and no AI hint is shown", async () => {
  const user = start();
  await screen.findAllByText("Movies");
  expect(screen.queryByText("Not sure what to delete?")).toBeNull();
  await say({ type: "log", scanId: "scan-1", at: Date.now(), level: "success", message: "finished /home/me" });
  await user.click(screen.getByText("Logs"));
  expect(await screen.findByText("finished /home/me")).toBeTruthy();
  await user.click(screen.getByText("Dark"));
  expect(asked("set_theme")).toEqual([{ theme: "dark" }]);
  expect(document.documentElement.dataset.theme).toBe("dark");
  noForbiddenCalls();
});

test("Cleanup without a scan says what to do, and does not wait for one", async () => {
  const user = start({ scans: () => [] });
  await screen.findByText("Scan home folder");
  await user.click(screen.getByTitle("Cleanup"));
  expect(await screen.findByText("No scan yet")).toBeTruthy();
  expect(screen.queryByText("Looking for what can go…")).toBeNull();
});

test("folders that macOS protects are named, shown where they are, and lead to the settings", async () => {
  const backups = "/home/me/Library/MobileSync";
  const hiddenNode = { ...node(backups, 0, "directory"), isHidden: true };
  const user = start({
    hidden_folders: () => ({ atLeastBytes: 108 * 1024 * MB, places: [{ name: "iPhone and iPad backups", path: backups }] }),
    folder: ({ path }) => ({
      scan: SCAN,
      node: node(path, 6 * MB, "directory"),
      children: path === "/home/me" ? [{ ...node("/home/me/Library", 5 * MB, "directory"), hiddenCount: 1 }] : [node(`${path}/Caches`, MB, "directory"), hiddenNode],
      errors: []
    }),
    open_item: () => null,
    open_privacy_settings: () => null
  });
  expect(await screen.findByText("At least 108 GB is missing here")).toBeTruthy();
  await user.click(screen.getByText("iPhone and iPad backups"));
  expect(asked("open_item")).toEqual([{ path: backups, action: "reveal" }]);

  // On the way there, and at the place itself: no size, and nothing to remove from here.
  const inside = await screen.findByText("1 hidden inside");
  expect(document.querySelector(".row-trash-btn")).toBeNull();
  await user.click(inside);
  const row = (await screen.findByText("Hidden by macOS")).closest("button")!;
  expect(within(row).getByText("MobileSync")).toBeTruthy();
  expect(within(row).getByText("iPhone and iPad backups")).toBeTruthy();
  await user.click(row);
  expect(asked("open_item")).toHaveLength(2);

  await user.click(screen.getByText("Allow access"));
  expect(asked("open_privacy_settings")).toHaveLength(1);
  expect(screen.getByText("Scan again.")).toBeTruthy();
});

test("missing access is said before the first scan and during it, and is gone once given", async () => {
  let needsAccess = true;
  const title = "Let Bytescape see everything";
  const user = start({ scans: () => [], needs_access: () => needsAccess, start_scan: () => ({ ...SCAN, status: "running" }), open_privacy_settings: () => null });
  expect(await screen.findByText(title)).toBeTruthy();
  await user.click(screen.getByText("Allow access"));
  expect(asked("open_privacy_settings")).toHaveLength(1);
  expect(screen.getByText("Start the scan.")).toBeTruthy();

  await user.click(screen.getByText("Scan home folder"));
  expect(await screen.findByText("Scanning")).toBeTruthy();
  expect(screen.getByText(title)).toBeTruthy();

  needsAccess = false;
  window.dispatchEvent(new Event("focus"));
  await waitFor(() => expect(screen.queryByText(title)).toBeNull());
});

test("a finished scan that misses nothing does not ask for access", async () => {
  start({ needs_access: () => true });
  expect(await screen.findByText("This folder")).toBeTruthy();
  await waitFor(() => expect(asked("hidden_folders")).toHaveLength(1));
  await waitFor(() => expect(screen.queryByText("Let Bytescape see everything")).toBeNull());
});
