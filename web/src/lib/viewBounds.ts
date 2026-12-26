import type { ViewSettings } from './types';

const DEFAULT_BOUNDS = {
  x_min: -5,
  x_max: 5,
  y_min: -5,
  y_max: 5,
};

/**
 * Parse a numeric bound input string, returning `null` for blank or non-finite values.
 */
export function parseBoundInput(raw: string): number | null {
  const trimmed = raw.trim();
  if (trimmed === '') return null;
  const num = Number(trimmed);
  return Number.isFinite(num) ? num : null;
}

/**
 * Sanitize `ViewSettings` so `projection` is finite and `<= 0` and bounds satisfy
 * `x_min < x_max` and `y_min < y_max` with all finite coordinates.
 */
export function sanitizeViewSettings(
  next: ViewSettings,
  fallback?: Partial<ViewSettings>,
): ViewSettings {
  const fbXMin = Number.isFinite(fallback?.x_min) ? (fallback!.x_min as number) : DEFAULT_BOUNDS.x_min;
  const fbXMax = Number.isFinite(fallback?.x_max) ? (fallback!.x_max as number) : DEFAULT_BOUNDS.x_max;
  const fbYMin = Number.isFinite(fallback?.y_min) ? (fallback!.y_min as number) : DEFAULT_BOUNDS.y_min;
  const fbYMax = Number.isFinite(fallback?.y_max) ? (fallback!.y_max as number) : DEFAULT_BOUNDS.y_max;

  const rawProj = next.projection;
  const projection = Number.isFinite(rawProj) && rawProj <= 0 ? rawProj : 0;

  let xMin = Number.isFinite(next.x_min) ? next.x_min : fbXMin;
  let xMax = Number.isFinite(next.x_max) ? next.x_max : fbXMax;
  let yMin = Number.isFinite(next.y_min) ? next.y_min : fbYMin;
  let yMax = Number.isFinite(next.y_max) ? next.y_max : fbYMax;

  if (xMin > xMax) {
    [xMin, xMax] = [xMax, xMin];
  } else if (xMin === xMax) {
    xMax = xMin + 1;
  }

  if (yMin > yMax) {
    [yMin, yMax] = [yMax, yMin];
  } else if (yMin === yMax) {
    yMax = yMin + 1;
  }

  return {
    kind: next.kind,
    projection,
    x_min: xMin,
    x_max: xMax,
    y_min: yMin,
    y_max: yMax,
  };
}
