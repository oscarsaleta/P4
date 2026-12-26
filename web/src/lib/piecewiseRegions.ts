import type { Project } from './types';

/**
 * Parse a comma-separated region sign list into `-1`, `1` (and `0` when `allowZero` is true).
 * Returns `[]` for empty/whitespace-only strings instead of coercing to `[1]`.
 */
export function parseRegionSigns(raw: string, allowZero = false): number[] {
  const trimmed = raw.trim();
  if (trimmed === '') return [];
  const out: number[] = [];
  for (const part of trimmed.split(',')) {
    const tok = part.trim();
    if (tok === '') continue;
    if (allowZero && tok === '0') {
      out.push(0);
    } else if (tok.startsWith('-')) {
      out.push(-1);
    } else {
      out.push(1);
    }
  }
  return out;
}

/**
 * Append a default `+1` sign column to every `vf_regions` and `curve_regions` entry
 * after adding a new separating curve.
 */
export function syncOnAddCurve(
  project: Pick<Project, 'vf_regions' | 'curve_regions'>,
): void {
  for (const r of project.vf_regions) {
    r.signs.push(1);
  }
  for (const r of project.curve_regions) {
    r.signs.push(1);
  }
}

/**
 * Remove sign column `curveIndex` from `vf_regions` and `curve_regions`, drop any
 * `curve_regions` targeting the removed curve, and decrement higher curve indices.
 */
export function syncOnRemoveCurve(
  project: Pick<Project, 'vf_regions' | 'curve_regions'>,
  curveIndex: number,
): void {
  for (const r of project.vf_regions) {
    if (curveIndex >= 0 && curveIndex < r.signs.length) {
      r.signs.splice(curveIndex, 1);
    }
  }
  project.curve_regions = project.curve_regions
    .filter((r) => r.index !== curveIndex)
    .map((r) => {
      const signs = [...r.signs];
      if (curveIndex >= 0 && curveIndex < signs.length) {
        signs.splice(curveIndex, 1);
      }
      return {
        index: r.index > curveIndex ? r.index - 1 : r.index,
        signs,
      };
    });
}

/**
 * Remove any `vf_regions` entries targeting `vfIndex` and decrement higher VF indices.
 */
export function syncOnRemoveVf(
  project: Pick<Project, 'vf_regions'>,
  vfIndex: number,
): void {
  project.vf_regions = project.vf_regions
    .filter((r) => r.index !== vfIndex)
    .map((r) => ({
      index: r.index > vfIndex ? r.index - 1 : r.index,
      signs: [...r.signs],
    }));
}

/**
 * Clamp a vector-field index into `[0, max(0, vfCount - 1)]`, defaulting non-finite values to `0`.
 */
export function clampVfIndex(index: number, vfCount: number): number {
  const maxIdx = Math.max(0, vfCount - 1);
  if (!Number.isFinite(index)) return 0;
  return Math.max(0, Math.min(maxIdx, Math.trunc(index)));
}

/**
 * Adjust the selected vector-field index after removing entry `removed` (leaving `nextVfCount` VFs).
 */
export function adjustVfIndexOnRemove(
  current: number,
  removed: number,
  nextVfCount: number,
): number {
  const next = current > removed ? current - 1 : current;
  return clampVfIndex(next, nextVfCount);
}
