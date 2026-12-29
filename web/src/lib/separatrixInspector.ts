import type { ColorPalette, OrbitDto } from './types';

export function hasSeparatrixBranchesKind(kind: string): boolean {
  return kind === 'saddle' || kind === 'semi_elementary' || kind === 'non_elementary';
}

export function parseEpsilonInput(raw: string): number | null {
  const trimmed = raw.trim();
  if (trimmed === '') return null;
  const val = Number(trimmed);
  if (!Number.isFinite(val) || val <= 0) return null;
  return val;
}

export function formatEpsilonInput(eps: number): string {
  if (!Number.isFinite(eps) || eps <= 0) return '0.01';
  if (eps >= 1e-4 && eps < 1e4) {
    return Number(eps.toPrecision(6)).toString();
  }
  return eps.toExponential(4).replace(/\.?0+e/, 'e');
}

export function findSelectedSeparatrixIndex(
  separatrices: readonly OrbitDto[],
  singIndex: number | null,
  branchIndex: number | null,
): number | null {
  if (singIndex === null || branchIndex === null) return null;
  const idx = separatrices.findIndex(
    (s) => s.sing_index === singIndex && s.branch_index === branchIndex,
  );
  return idx >= 0 ? idx : null;
}

export function nextBranchIndex(current: number | null, count: number): number | null {
  if (count <= 0) return null;
  if (current === null || current < 0 || current >= count) return 0;
  return (current + 1) % count;
}

export function formatBranchKind(kind: string): string {
  switch (kind) {
    case 'stable':
      return 'stable';
    case 'unstable':
      return 'unstable';
    case 'center_stable':
      return 'center-stable';
    case 'center_unstable':
      return 'center-unstable';
    default:
      return kind.replace(/_/g, ' ');
  }
}

export function formatStopReason(reason: string | null): string {
  switch (reason) {
    case null:
    case '':
      return '—';
    case 'max_points':
      return 'max pts';
    case 'hit_infinity':
      return 'hit ∞';
    case 'hit_sliding':
      return 'sliding';
    case 'hit_escaping':
      return 'escaping';
    case 'hit_pseudo_equilibrium':
      return 'pseudo-eq.';
    case 'non_finite':
      return 'non-finite';
    default:
      return reason.replace(/_/g, ' ');
  }
}

export function branchSwatchColor(
  kind: string,
  palette: ColorPalette,
  isSelectedAndPlotted: boolean,
): string {
  if (isSelectedAndPlotted) {
    return palette.selected_sep ?? '#ca8a04';
  }
  switch (kind) {
    case 'center_stable':
      return palette.sep_center_stable;
    case 'center_unstable':
      return palette.sep_center_unstable;
    case 'unstable':
      return palette.sep_unstable;
    default:
      return palette.sep_stable;
  }
}
