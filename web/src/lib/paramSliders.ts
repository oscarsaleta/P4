export interface SliderBounds {
  min: number;
  max: number;
  step: number;
}

export type AnimationMode = 'bounce' | 'wrap';

/**
 * Parse a parameter value string into a finite decimal number, or `null`
 * if it is a symbolic expression (e.g. `sqrt(2)`, `Pi/4`) or empty.
 */
export function parseNumericParam(raw: string): number | null {
  const trimmed = raw.trim();
  if (trimmed === '') return null;
  // Reject non-numeric expressions containing identifiers or operators other than leading sign/exponent
  if (!/^[+-]?(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?$/.test(trimmed)) {
    return null;
  }
  const n = Number(trimmed);
  return Number.isFinite(n) ? n : null;
}

/**
 * Infer clean human-friendly slider bounds around an initial numeric parameter value.
 */
export function inferSliderBounds(value: number): SliderBounds {
  if (!Number.isFinite(value) || value === 0) {
    return { min: -2, max: 2, step: 0.05 };
  }
  const abs = Math.abs(value);
  const mag = 10 ** Math.floor(Math.log10(abs));
  const step = Number((mag / 10).toPrecision(1));
  const span = Math.max(mag * 5, abs * 2);
  const min = Number((value < 0 ? -span : -mag * 2).toPrecision(3));
  const max = Number((value > 0 ? span : mag * 2).toPrecision(3));
  return {
    min: Math.min(min, value - step * 10),
    max: Math.max(max, value + step * 10),
    step: step > 0 ? step : 0.01,
  };
}

/**
 * Reconcile a pinned bounds map against the current slider entries: keep existing
 * bounds unchanged, initialize newly discovered keys via `inferSliderBounds`, and
 * prune removed keys. Returns `current` itself when no keys were added or removed.
 */
export function reconcilePinnedBounds(
  current: Record<string, SliderBounds>,
  entries: ReadonlyArray<{ key: string; value: number }>,
): Record<string, SliderBounds> {
  const activeKeys = new Set(entries.map((e) => e.key));
  let changed = false;
  const next: Record<string, SliderBounds> = {};
  for (const key of Object.keys(current)) {
    if (activeKeys.has(key)) {
      next[key] = current[key];
    } else {
      changed = true;
    }
  }
  for (const entry of entries) {
    if (!(entry.key in next)) {
      next[entry.key] = inferSliderBounds(entry.value);
      changed = true;
    }
  }
  return changed ? next : current;
}

/**
 * Format a numeric parameter cleanly without IEEE-754 trailing noise
 * (e.g. `0.30000000000000004` -> `"0.3"`).
 */
export function formatParamValue(value: number, step: number): string {
  if (!Number.isFinite(value)) return '0';
  const safeStep = Number.isFinite(step) && step > 0 ? step : 0.01;
  const decimals = Math.max(0, Math.min(8, Math.ceil(-Math.log10(safeStep)) + 1));
  const fixed = value.toFixed(decimals);
  // Strip redundant trailing zeros after decimal point
  if (fixed.includes('.')) {
    return fixed.replace(/\.?0+$/, '') || '0';
  }
  return fixed;
}

/**
 * Advance an animated parameter by one step, bouncing or wrapping cleanly within `[min, max]`.
 */
export function stepAnimationValue(
  current: number,
  min: number,
  max: number,
  step: number,
  direction: 1 | -1,
  mode: AnimationMode,
): { next: number; direction: 1 | -1 } {
  const lo = Math.min(min, max);
  const hi = Math.max(min, max);
  if (!Number.isFinite(lo) || !Number.isFinite(hi) || hi - lo <= 0) {
    return { next: current, direction };
  }
  const s = Number.isFinite(step) && step > 0 ? Math.abs(step) : (hi - lo) / 40;
  let next = current + direction * s;
  let nextDir: 1 | -1 = direction;

  if (mode === 'bounce') {
    if (next >= hi) {
      next = hi;
      nextDir = -1;
    } else if (next <= lo) {
      next = lo;
      nextDir = 1;
    }
  } else {
    if (next > hi) {
      next = lo;
    } else if (next < lo) {
      next = hi;
    }
  }
  return { next, direction: nextDir };
}
