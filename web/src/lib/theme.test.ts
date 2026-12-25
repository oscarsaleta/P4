import { describe, expect, it, vi } from 'vitest';
import {
  THEME_COLOR_DARK,
  THEME_COLOR_LIGHT,
  THEME_STORAGE_KEY,
  adaptPaletteForTheme,
  applyThemeToDocument,
  darkPalette,
  isPaletteEqual,
  loadThemePreference,
  nextThemePreference,
  paletteForTheme,
  parseThemePreference,
  resolveTheme,
  saveThemePreference,
} from './theme';
import { defaultPalette } from './types';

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

function makeMockDocument() {
  const metas = new Map<string, Record<string, string>>([
    ['meta[name="color-scheme"]', { content: 'light dark' }],
    [
      'meta[name="theme-color"][media="(prefers-color-scheme: light)"]',
      { content: THEME_COLOR_LIGHT },
    ],
    [
      'meta[name="theme-color"][media="(prefers-color-scheme: dark)"]',
      { content: THEME_COLOR_DARK },
    ],
  ]);

  const doc = {
    querySelector: vi.fn((selector: string) => {
      const attrs = metas.get(selector);
      if (!attrs) return null;
      return {
        setAttribute: (name: string, value: string) => {
          attrs[name] = value;
        },
        getAttribute: (name: string) => attrs[name] ?? null,
      };
    }),
  } as unknown as Document;

  return { doc, metas };
}

describe('theme preference parsing and storage', () => {
  it('parses only explicit light and dark values, defaulting to auto', () => {
    expect(parseThemePreference('light')).toBe('light');
    expect(parseThemePreference('dark')).toBe('dark');
    expect(parseThemePreference('auto')).toBe('auto');
    expect(parseThemePreference(null)).toBe('auto');
    expect(parseThemePreference(undefined)).toBe('auto');
    expect(parseThemePreference('system')).toBe('auto');
    expect(parseThemePreference('DARK')).toBe('auto');
  });

  it('cycles theme preference auto -> dark -> light -> auto', () => {
    expect(nextThemePreference('auto')).toBe('dark');
    expect(nextThemePreference('dark')).toBe('light');
    expect(nextThemePreference('light')).toBe('auto');
  });

  it('loads and saves theme preference, removing key for auto', () => {
    const store = makeMockStorage();
    expect(loadThemePreference(store)).toBe('auto');

    saveThemePreference('dark', store);
    expect(store.setItem).toHaveBeenCalledWith(THEME_STORAGE_KEY, 'dark');
    expect(loadThemePreference(store)).toBe('dark');

    saveThemePreference('light', store);
    expect(store.setItem).toHaveBeenCalledWith(THEME_STORAGE_KEY, 'light');
    expect(loadThemePreference(store)).toBe('light');

    saveThemePreference('auto', store);
    expect(store.removeItem).toHaveBeenCalledWith(THEME_STORAGE_KEY);
    expect(store.data.has(THEME_STORAGE_KEY)).toBe(false);
    expect(loadThemePreference(store)).toBe('auto');
  });

  it('handles storage errors gracefully', () => {
    const throwingStore = {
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
    expect(loadThemePreference(throwingStore)).toBe('auto');
    expect(() => saveThemePreference('dark', throwingStore)).not.toThrow();
    expect(() => saveThemePreference('auto', throwingStore)).not.toThrow();
  });
});

describe('resolveTheme and applyThemeToDocument', () => {
  it('resolves all combinations of preference and systemDark', () => {
    expect(resolveTheme('auto', false)).toBe('light');
    expect(resolveTheme('auto', true)).toBe('dark');
    expect(resolveTheme('light', false)).toBe('light');
    expect(resolveTheme('light', true)).toBe('light');
    expect(resolveTheme('dark', false)).toBe('dark');
    expect(resolveTheme('dark', true)).toBe('dark');
  });

  it('updates color-scheme and theme-color meta tags', () => {
    const { doc, metas } = makeMockDocument();

    applyThemeToDocument('dark', doc);
    expect(metas.get('meta[name="color-scheme"]')?.content).toBe('dark');
    expect(
      metas.get('meta[name="theme-color"][media="(prefers-color-scheme: light)"]')?.content,
    ).toBe(THEME_COLOR_DARK);
    expect(
      metas.get('meta[name="theme-color"][media="(prefers-color-scheme: dark)"]')?.content,
    ).toBe(THEME_COLOR_DARK);

    applyThemeToDocument('light', doc);
    expect(metas.get('meta[name="color-scheme"]')?.content).toBe('light');
    expect(
      metas.get('meta[name="theme-color"][media="(prefers-color-scheme: light)"]')?.content,
    ).toBe(THEME_COLOR_LIGHT);
    expect(
      metas.get('meta[name="theme-color"][media="(prefers-color-scheme: dark)"]')?.content,
    ).toBe(THEME_COLOR_LIGHT);

    applyThemeToDocument('auto', doc);
    expect(metas.get('meta[name="color-scheme"]')?.content).toBe('light dark');
    expect(
      metas.get('meta[name="theme-color"][media="(prefers-color-scheme: light)"]')?.content,
    ).toBe(THEME_COLOR_LIGHT);
    expect(
      metas.get('meta[name="theme-color"][media="(prefers-color-scheme: dark)"]')?.content,
    ).toBe(THEME_COLOR_DARK);
  });
});

describe('palette helpers', () => {
  it('returns matching light and dark palettes', () => {
    const light = defaultPalette();
    const dark = darkPalette();
    expect(paletteForTheme('light')).toEqual(light);
    expect(paletteForTheme('dark')).toEqual(dark);
    expect(dark.background).toBe('#0f172a');
    expect(dark.foreground).toBe('#e2e8f0');
    expect(isPaletteEqual(light, { ...light, background: '#FFFFFF' })).toBe(true);
    expect(isPaletteEqual(light, dark)).toBe(false);
  });

  it('swaps unmodified defaults and preserves customized colors', () => {
    const light = defaultPalette();
    const dark = darkPalette();

    expect(adaptPaletteForTheme(light, 'light', 'dark')).toEqual(dark);
    expect(adaptPaletteForTheme(dark, 'dark', 'light')).toEqual(light);
    expect(adaptPaletteForTheme(light, 'light', 'light')).toEqual(light);

    const custom = { ...light, orbit: '#ff00ff', background: '#fefefe' };
    const toDark = adaptPaletteForTheme(custom, 'light', 'dark');
    expect(toDark.orbit).toBe('#ff00ff');
    expect(toDark.background).toBe('#fefefe');
    expect(toDark.foreground).toBe(dark.foreground);
    expect(toDark.saddle).toBe(dark.saddle);

    const backToLight = adaptPaletteForTheme(toDark, 'dark', 'light');
    expect(backToLight).toEqual(custom);
  });

  it('upgrades partial legacy dark preset keys cleanly when switching back to light', () => {
    const legacyDark = {
      ...defaultPalette(),
      background: '#0f172a',
      foreground: '#e2e8f0',
      semi_elementary: '#cbd5e1',
    };
    const toLight = adaptPaletteForTheme(legacyDark, 'dark', 'light');
    expect(toLight).toEqual(defaultPalette());
  });
});
