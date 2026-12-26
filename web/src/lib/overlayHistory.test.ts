import { describe, expect, it } from 'vitest';
import {
  expandOrbitSeeds,
  removeLastUndoEntry,
  removeUndoEntriesByKind,
  type UndoKind,
} from './overlayHistory';

describe('overlayHistory helpers', () => {
  it('expands orbit modes 1-to-1 with emitted orbits', () => {
    expect(expandOrbitSeeds(1, 2, 'fwd')).toEqual([{ x: 1, y: 2, dir: 1 }]);
    expect(expandOrbitSeeds(1, 2, 'bwd')).toEqual([{ x: 1, y: 2, dir: -1 }]);
    expect(expandOrbitSeeds(1, 2, 'both')).toEqual([
      { x: 1, y: 2, dir: 1 },
      { x: 1, y: 2, dir: -1 },
    ]);
  });

  it('removes only the last matching undo entry', () => {
    const hist: UndoKind[] = ['orbit', 'curve', 'isocline', 'curve', 'orbit'];
    expect(removeLastUndoEntry(hist, 'curve')).toEqual([
      'orbit',
      'curve',
      'isocline',
      'orbit',
    ]);
    expect(removeLastUndoEntry(hist, 'limit_cycle')).toEqual(hist);
  });

  it('removes all entries of a kind (e.g. stale orbits on Auto Portrait)', () => {
    const hist: UndoKind[] = ['orbit', 'curve', 'orbit', 'limit_cycle', 'isocline'];
    expect(removeUndoEntriesByKind(hist, 'orbit')).toEqual([
      'curve',
      'limit_cycle',
      'isocline',
    ]);
  });
});
