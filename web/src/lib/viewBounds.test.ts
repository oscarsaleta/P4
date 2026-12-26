import { describe, expect, it } from 'vitest';
import { parseBoundInput, sanitizeViewSettings } from './viewBounds';
import type { ViewSettings } from './types';

describe('viewBounds helpers', () => {
  it('parses finite bound strings and rejects blank or non-finite input', () => {
    expect(parseBoundInput('3.5')).toBe(3.5);
    expect(parseBoundInput(' -2 ')).toBe(-2);
    expect(parseBoundInput('')).toBeNull();
    expect(parseBoundInput('   ')).toBeNull();
    expect(parseBoundInput('NaN')).toBeNull();
    expect(parseBoundInput('Infinity')).toBeNull();
    expect(parseBoundInput('abc')).toBeNull();
  });

  it('preserves valid view settings unchanged', () => {
    const v: ViewSettings = {
      kind: 'plane',
      projection: -1,
      x_min: -4,
      x_max: 4,
      y_min: -3,
      y_max: 3,
    };
    expect(sanitizeViewSettings(v)).toEqual(v);
  });

  it('falls back on non-finite bounds, clamps projection, and fixes inverted or equal bounds', () => {
    const bad: ViewSettings = {
      kind: 'plane',
      projection: 2,
      x_min: 5,
      x_max: -5,
      y_min: Number.NaN,
      y_max: Number.POSITIVE_INFINITY,
    };
    expect(sanitizeViewSettings(bad, { y_min: -2, y_max: 2 })).toEqual({
      kind: 'plane',
      projection: 0,
      x_min: -5,
      x_max: 5,
      y_min: -2,
      y_max: 2,
    });

    const deg: ViewSettings = {
      kind: 'plane',
      projection: 0,
      x_min: 3,
      x_max: 3,
      y_min: -1,
      y_max: -1,
    };
    expect(sanitizeViewSettings(deg)).toEqual({
      kind: 'plane',
      projection: 0,
      x_min: 3,
      x_max: 4,
      y_min: -1,
      y_max: 0,
    });
  });
});
