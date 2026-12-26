import { describe, expect, it } from 'vitest';
import {
  parseRegionSigns,
  syncOnAddCurve,
  syncOnRemoveCurve,
  syncOnRemoveVf,
} from './piecewiseRegions';

describe('piecewiseRegions helpers', () => {
  it('parses empty sign strings as [] and supports -1/0/1 when allowZero is enabled', () => {
    expect(parseRegionSigns('')).toEqual([]);
    expect(parseRegionSigns('   ,  ')).toEqual([]);
    expect(parseRegionSigns('-1, 1, -1')).toEqual([-1, 1, -1]);
    expect(parseRegionSigns('-1, 0, 1', false)).toEqual([-1, 1, 1]);
    expect(parseRegionSigns('-1, 0, 1', true)).toEqual([-1, 0, 1]);
  });

  it('appends default +1 sign column to vf_regions and curve_regions on add curve', () => {
    const proj = {
      vf_regions: [{ index: 0, signs: [-1] }],
      curve_regions: [{ index: 0, signs: [0] }],
    };
    syncOnAddCurve(proj);
    expect(proj.vf_regions[0].signs).toEqual([-1, 1]);
    expect(proj.curve_regions[0].signs).toEqual([0, 1]);
  });

  it('splices sign column and prunes/reindexes curve_regions on remove curve', () => {
    const proj = {
      vf_regions: [
        { index: 0, signs: [-1, 1, -1] },
        { index: 1, signs: [1, -1, 1] },
      ],
      curve_regions: [
        { index: 0, signs: [0, 1, -1] },
        { index: 1, signs: [-1, 0, 1] },
        { index: 2, signs: [1, -1, 0] },
      ],
    };
    syncOnRemoveCurve(proj, 1);
    expect(proj.vf_regions).toEqual([
      { index: 0, signs: [-1, -1] },
      { index: 1, signs: [1, 1] },
    ]);
    expect(proj.curve_regions).toEqual([
      { index: 0, signs: [0, -1] },
      { index: 1, signs: [1, 0] },
    ]);
  });

  it('prunes and reindexes vf_regions on remove VF', () => {
    const proj = {
      vf_regions: [
        { index: 0, signs: [-1] },
        { index: 1, signs: [1] },
        { index: 2, signs: [1] },
      ],
    };
    syncOnRemoveVf(proj, 1);
    expect(proj.vf_regions).toEqual([
      { index: 0, signs: [-1] },
      { index: 1, signs: [1] },
    ]);
  });
});
