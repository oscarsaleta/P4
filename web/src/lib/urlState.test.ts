import { describe, expect, it } from 'vitest';
import { darkPalette } from './theme';
import { defaultPalette, defaultProject, type Project } from './types';
import {
  MAX_DECODED_BYTES,
  URL_HASH_PREFIX,
  compactProjectDelta,
  decodeProjectFromHash,
  encodeProjectToHash,
} from './urlState';

describe('urlState', () => {
  it('round-trips smooth, parameterized, PL, and piecewise projects', async () => {
    const vdp: Project = {
      ...defaultProject(),
      name: 'Van der Pol (Limit Cycle)',
      vector_fields: [
        {
          xdot: 'y',
          ydot: 'mu*(1 - x^2)*y - x',
          gcf: '0',
          params: [{ label: 'mu', value: '0.35' }],
        },
      ],
      study: { ...defaultProject().study, p: 1, q: 2, weakness_level: 3 },
      colors: darkPalette(),
    };

    const hash = await encodeProjectToHash(vdp);
    expect(hash.startsWith(URL_HASH_PREFIX)).toBe(true);
    expect(hash.length).toBeLessThan(300);

    const decoded = await decodeProjectFromHash(hash);
    expect(decoded).not.toBeNull();
    expect(decoded!.name).toBe(vdp.name);
    expect(decoded!.vector_fields).toEqual(vdp.vector_fields);
    expect(decoded!.study.p).toBe(1);
    expect(decoded!.study.q).toBe(2);
    expect(decoded!.study.weakness_level).toBe(3);

    const pw: Project = {
      ...defaultProject(),
      name: 'Filippov Sliding',
      vector_fields: [
        { xdot: '1 - x', ydot: 'x^2 - 1', gcf: '0', params: [] },
        { xdot: '-1 - x', ydot: '1', gcf: '0', params: [] },
      ],
      separating_curves: [{ expr: 'y', num_points: 400 }],
      vf_regions: [
        { index: 0, signs: [1] },
        { index: 1, signs: [-1] },
      ],
    };
    const pwHash = await encodeProjectToHash(pw);
    const pwDecoded = await decodeProjectFromHash(pwHash);
    expect(pwDecoded).toEqual(pw);
  });

  it('supports uncompressed j1. fallback format', async () => {
    const proj = { ...defaultProject(), name: 'Fallback Test' };
    const hash = await encodeProjectToHash(proj, { disableCompression: true });
    expect(hash.startsWith('#p4=j1.')).toBe(true);
    const decoded = await decodeProjectFromHash(hash);
    expect(decoded?.name).toBe('Fallback Test');
  });

  it('rejects malformed, empty, unknown-prefix, and oversized hashes safely', async () => {
    expect(await decodeProjectFromHash('')).toBeNull();
    expect(await decodeProjectFromHash('#other=abc')).toBeNull();
    expect(await decodeProjectFromHash('#p4=')).toBeNull();
    expect(await decodeProjectFromHash('#p4=v9.abc')).toBeNull();
    expect(await decodeProjectFromHash('#p4=z1.!!!')).toBeNull();
    expect(await decodeProjectFromHash('#p4=j1.' + 'a'.repeat(MAX_DECODED_BYTES * 3))).toBeNull();

    // Missing vector_fields rejected
    const badJson = btoa(JSON.stringify({ vector_fields: [] }))
      .replace(/\+/g, '-')
      .replace(/\//g, '_')
      .replace(/=+$/g, '');
    expect(await decodeProjectFromHash(`#p4=j1.${badJson}`)).toBeNull();
  });

  it('strips default light/dark palettes and round-trips custom palettes', async () => {
    expect(compactProjectDelta({ ...defaultProject(), colors: defaultPalette() }).colors).toBeUndefined();
    expect(compactProjectDelta({ ...defaultProject(), colors: darkPalette() }).colors).toBeUndefined();

    const custom = { ...defaultProject(), colors: { ...defaultPalette(), orbit: '#123456' } };
    const hash = await encodeProjectToHash(custom);
    const decoded = await decodeProjectFromHash(hash);
    expect(decoded?.colors.orbit).toBe('#123456');
  });

  it('defaults study.precision to 15 and round-trips explicit overrides', async () => {
    const def = defaultProject();
    expect(def.study.precision).toBe(15);
    expect(compactProjectDelta(def).study).toBeUndefined();

    const overridden: Project = {
      ...def,
      study: { ...def.study, precision: 8 },
    };
    const hash = await encodeProjectToHash(overridden);
    const decoded = await decodeProjectFromHash(hash);
    expect(decoded?.study.precision).toBe(8);
  });
});
