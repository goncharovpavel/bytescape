import type { DuplicateFile, DuplicateSet } from "../../types";

/** Files with the same contents: one stays, the others are copies to review. */
export interface ShownSet {
  /** The same whichever file stays. */
  id: string;
  files: DuplicateFile[];
  keptPath: string;
  copies: DuplicateFile[];
}

/** The oldest file stays, unless the user chose another. Read only: nothing is removed. */
export function shownSets(sets: DuplicateSet[], chosen: ReadonlyMap<string, string>): ShownSet[] {
  return sets.flatMap((set) => {
    const id = set.files[0]?.path ?? "";
    const files = set.files;
    const kept = files.find((file) => file.path === chosen.get(id)) ?? files[0];
    if (!kept || files.length < 2) return [];
    return [{ id, files, keptPath: kept.path, copies: files.filter((file) => file !== kept) }];
  });
}

export function totalSize(files: DuplicateFile[]): number {
  return files.reduce((sum, file) => sum + file.size, 0);
}
