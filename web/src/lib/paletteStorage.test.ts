import { describe, expect, it, vi } from 'vitest';
import {
  USER_PALETTE_STORAGE_KEY,
  clearUserPalette,
  loadUserPalette,
  parsePaletteJson,
  saveUserPalette,
  serializePaletteJson,
} from './paletteStorage';
import { darkPalette } from './theme';
import { defaultPalette, defaultProject } from './types';

function makeMockStorage(initial: Record<string, string> = {}) {
  const data = new Map<string, string>(Object.entries(initial));
  return {
    getItem: vi.fn((key: string) => data.get(key) ?? null),
    setItem: vi.fn((key: string, value: string) => {
      data.set(key, value);
    }),
    removeItem: vi.fn((key: string) => {
      data.delete(key);
    }),
    data,
  };
}

describe('paletteStorage', () => {
  it('saves, loads, and clears user palette in storage', () => {
    const store = makeMockStorage();
    const fallback = defaultPalette();
    expect(loadUserPalette(fallback, store)).toBeNull();

    const custom = { ...defaultPalette(), orbit: '#123456', degenerate_inf: '#00ff88' };
    saveUserPalette(custom, store);
    expect(store.setItem).toHaveBeenCalledWith(
      USER_PALETTE_STORAGE_KEY,
      serializePaletteJson(custom),
    );
    expect(loadUserPalette(fallback, store)).toEqual(custom);

    clearUserPalette(store);
    expect(store.removeItem).toHaveBeenCalledWith(USER_PALETTE_STORAGE_KEY);
    expect(loadUserPalette(fallback, store)).toBeNull();
  });

  it('parses wrapped palette JSON, project JSON, and flat palette JSON', () => {
    const fallback = darkPalette();
    const wrapped = serializePaletteJson({ ...defaultPalette(), saddle: '#ABCDEF' });
    expect(parsePaletteJson(wrapped, fallback).saddle).toBe('#abcdef');

    const proj = { ...defaultProject(), colors: { ...defaultPalette(), orbit: '#224466' } };
    expect(parsePaletteJson(JSON.stringify(proj), fallback).orbit).toBe('#224466');

    const flat = JSON.stringify({ saddle_node: '#ff00ff', gcf: '#112233' });
    const parsedFlat = parsePaletteJson(flat, fallback);
    expect(parsedFlat.semi_elementary).toBe('#ff00ff');
    expect(parsedFlat.gcf).toBe('#112233');
    expect(parsedFlat.background).toBe(fallback.background);
  });

  it('rejects invalid JSON, bad hex colors, and objects with no recognized keys', () => {
    const fallback = defaultPalette();
    expect(() => parsePaletteJson('{not json', fallback)).toThrow(/not valid JSON/);
    expect(() => parsePaletteJson('[]', fallback)).toThrow(/must be an object/);
    expect(() => parsePaletteJson(JSON.stringify({ orbit: 'blue' }), fallback)).toThrow(
      /Invalid hex color/,
    );
    expect(() => parsePaletteJson(JSON.stringify({ saddle_node: '#123' }), fallback)).toThrow(
      /Invalid hex color/,
    );
    expect(() => parsePaletteJson(JSON.stringify({ unrelated: '#ffffff' }), fallback)).toThrow(
      /no recognized/,
    );
  });

  it('returns null safely if stored JSON is corrupted or storage throws', () => {
    const badStore = makeMockStorage({ [USER_PALETTE_STORAGE_KEY]: 'corrupt' });
    expect(loadUserPalette(defaultPalette(), badStore)).toBeNull();

    const throwing = {
      getItem: vi.fn(() => {
        throw new Error('blocked');
      }),
      setItem: vi.fn(() => {
        throw new Error('quota');
      }),
      removeItem: vi.fn(() => {
        throw new Error('blocked');
      }),
    };
    expect(loadUserPalette(defaultPalette(), throwing)).toBeNull();
    expect(() => saveUserPalette(defaultPalette(), throwing)).not.toThrow();
    expect(() => clearUserPalette(throwing)).not.toThrow();
  });
});
