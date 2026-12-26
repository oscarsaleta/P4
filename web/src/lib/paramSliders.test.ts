import { describe, expect, it } from 'vitest';
import {
  formatParamValue,
  inferSliderBounds,
  parseNumericParam,
  reconcilePinnedBounds,
  stepAnimationValue,
} from './paramSliders';

describe('paramSliders helpers', () => {
  it('parses only plain finite numeric strings', () => {
    expect(parseNumericParam('0.2')).toBe(0.2);
    expect(parseNumericParam(' -1.5e-2 ')).toBe(-0.015);
    expect(parseNumericParam('42')).toBe(42);
    expect(parseNumericParam('')).toBeNull();
    expect(parseNumericParam('sqrt(2)')).toBeNull();
    expect(parseNumericParam('Pi/4')).toBeNull();
    expect(parseNumericParam('1/3')).toBeNull();
  });

  it('infers sensible slider bounds around zero, positive, negative, and tiny values', () => {
    const z = inferSliderBounds(0);
    expect(z.min).toBeLessThan(0);
    expect(z.max).toBeGreaterThan(0);
    expect(z.step).toBeGreaterThan(0);

    const p = inferSliderBounds(0.2);
    expect(p.min).toBeLessThan(0.2);
    expect(p.max).toBeGreaterThan(0.2);
    expect(p.step).toBeCloseTo(0.01, 6);

    const n = inferSliderBounds(-3.5);
    expect(n.min).toBeLessThan(-3.5);
    expect(n.max).toBeGreaterThan(-3.5);

    const tiny = inferSliderBounds(0.004);
    expect(tiny.step).toBeGreaterThan(0);
    expect(tiny.step).toBeLessThan(0.004);
  });

  it('formats values cleanly without floating-point noise', () => {
    expect(formatParamValue(0.1 + 0.2, 0.01)).toBe('0.3');
    expect(formatParamValue(2.0, 0.05)).toBe('2');
    expect(formatParamValue(-0.0, 0.01)).toBe('0');
    expect(formatParamValue(1.23456, 0.001)).toBe('1.2346');
  });

  it('steps animations with bounce and wrap modes', () => {
    expect(stepAnimationValue(0.95, 0, 1, 0.1, 1, 'bounce')).toEqual({
      next: 1,
      direction: -1,
    });
    expect(stepAnimationValue(0.05, 0, 1, 0.1, -1, 'bounce')).toEqual({
      next: 0,
      direction: 1,
    });
    expect(stepAnimationValue(0.95, 0, 1, 0.1, 1, 'wrap')).toEqual({
      next: 0,
      direction: 1,
    });
    expect(stepAnimationValue(0.05, 0, 1, 0.1, -1, 'wrap')).toEqual({
      next: 1,
      direction: -1,
    });
  });

  it('reconciles pinned bounds without drifting during repeated animation steps', () => {
    let pinned = reconcilePinnedBounds({}, [{ key: '0:0:mu', value: 0.2 }]);
    const initial = { ...pinned['0:0:mu'] };
    let val = 0.2;
    let dir: 1 | -1 = 1;
    for (let i = 0; i < 50; i++) {
      const step = stepAnimationValue(val, initial.min, initial.max, initial.step, dir, 'bounce');
      val = step.next;
      dir = step.direction;
      pinned = reconcilePinnedBounds(pinned, [{ key: '0:0:mu', value: val }]);
      expect(pinned['0:0:mu']).toEqual(initial);
    }

    // Manual override is preserved, new keys are added, removed keys are pruned.
    const manual = { ...pinned, '0:0:mu': { min: -5, max: 5, step: 0.25 } };
    const updated = reconcilePinnedBounds(manual, [
      { key: '0:0:mu', value: 3 },
      { key: '0:1:nu', value: 1 },
    ]);
    expect(updated['0:0:mu']).toEqual({ min: -5, max: 5, step: 0.25 });
    expect(updated['0:1:nu']).toBeDefined();

    const pruned = reconcilePinnedBounds(updated, [{ key: '0:1:nu', value: 1 }]);
    expect('0:0:mu' in pruned).toBe(false);
    expect(pruned['0:1:nu']).toEqual(updated['0:1:nu']);
  });
});
