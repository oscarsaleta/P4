export type UndoKind = 'orbit' | 'curve' | 'isocline' | 'limit_cycle';

export interface OrbitSeed {
  x: number;
  y: number;
  dir: 1 | -1;
}

/**
 * Expand an interactive orbit integration mode into one seed per emitted orbit
 * so `orbitSeeds`, `orbits`, and `'orbit'` undo entries stay strictly 1-to-1.
 */
export function expandOrbitSeeds(
  x: number,
  y: number,
  mode: 'fwd' | 'bwd' | 'both',
): OrbitSeed[] {
  if (mode === 'fwd') return [{ x, y, dir: 1 }];
  if (mode === 'bwd') return [{ x, y, dir: -1 }];
  return [
    { x, y, dir: 1 },
    { x, y, dir: -1 },
  ];
}

/**
 * Return a copy of `history` without the last occurrence of `kind`.
 */
export function removeLastUndoEntry(
  history: readonly UndoKind[],
  kind: UndoKind,
): UndoKind[] {
  const idx = history.lastIndexOf(kind);
  if (idx === -1) return [...history];
  return [...history.slice(0, idx), ...history.slice(idx + 1)];
}

/**
 * Return a copy of `history` with all entries matching `kind` removed.
 */
export function removeUndoEntriesByKind(
  history: readonly UndoKind[],
  kind: UndoKind,
): UndoKind[] {
  return history.filter((entry) => entry !== kind);
}
