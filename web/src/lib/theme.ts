import { defaultPalette, type ColorPalette } from './types';

export type ThemePreference = 'auto' | 'light' | 'dark';
export type ResolvedTheme = 'light' | 'dark';

export const THEME_STORAGE_KEY = 'p4-web-theme';
export const THEME_COLOR_LIGHT = '#f6f7f9';
export const THEME_COLOR_DARK = '#0f172a';

export function parseThemePreference(raw: string | null | undefined): ThemePreference {
  if (raw === 'light' || raw === 'dark') {
    return raw;
  }
  return 'auto';
}

export function nextThemePreference(current: ThemePreference): ThemePreference {
  if (current === 'auto') return 'dark';
  if (current === 'dark') return 'light';
  return 'auto';
}

export function loadThemePreference(storage?: Pick<Storage, 'getItem'>): ThemePreference {
  try {
    const store = storage ?? globalThis.localStorage;
    return parseThemePreference(store?.getItem(THEME_STORAGE_KEY));
  } catch {
    return 'auto';
  }
}

export function saveThemePreference(
  pref: ThemePreference,
  storage?: Pick<Storage, 'setItem' | 'removeItem'>,
): void {
  try {
    const store = storage ?? globalThis.localStorage;
    if (!store) return;
    if (pref === 'auto') {
      store.removeItem(THEME_STORAGE_KEY);
    } else {
      store.setItem(THEME_STORAGE_KEY, pref);
    }
  } catch {
    // ignore storage quota or privacy-mode errors
  }
}

export function resolveTheme(pref: ThemePreference, systemDark: boolean): ResolvedTheme {
  if (pref === 'auto') {
    return systemDark ? 'dark' : 'light';
  }
  return pref;
}

export function applyThemeToDocument(pref: ThemePreference, doc?: Document): void {
  const target = doc ?? globalThis.document;
  if (!target) return;

  const csMeta = target.querySelector('meta[name="color-scheme"]');
  if (csMeta) {
    csMeta.setAttribute('content', pref === 'auto' ? 'light dark' : pref);
  }

  const lightMeta = target.querySelector('meta[name="theme-color"][media="(prefers-color-scheme: light)"]');
  const darkMeta = target.querySelector('meta[name="theme-color"][media="(prefers-color-scheme: dark)"]');

  if (pref === 'auto') {
    lightMeta?.setAttribute('content', THEME_COLOR_LIGHT);
    darkMeta?.setAttribute('content', THEME_COLOR_DARK);
  } else {
    const color = pref === 'dark' ? THEME_COLOR_DARK : THEME_COLOR_LIGHT;
    lightMeta?.setAttribute('content', color);
    darkMeta?.setAttribute('content', color);
  }
}

/**
 * High-contrast dark plot palette matching `#0f172a` background and `#1e293b` legend surface.
 */
export function darkPalette(): ColorPalette {
  return {
    background: '#0f172a',
    foreground: '#e2e8f0',
    orbit: '#60a5fa',
    sep_stable: '#38bdf8',
    sep_unstable: '#f87171',
    sep_center_stable: '#22d3ee',
    sep_center_unstable: '#fb923c',
    gcf: '#a78bfa',
    separating_curve: '#2dd4bf',
    arbitrary_curve: '#c084fc',
    isocline: '#a3e635',
    limit_cycle_stable: '#4ade80',
    limit_cycle_unstable: '#f87171',
    saddle: '#f87171',
    node_stable: '#60a5fa',
    node_unstable: '#fb923c',
    focus_stable: '#2dd4bf',
    focus_unstable: '#fbbf24',
    center: '#a78bfa',
    semi_elementary: '#cbd5e1',
    non_elementary: '#fb7185',
    filippov_sliding: '#fbbf24',
    filippov_escaping: '#f472b6',
    pseudo_equilibrium: '#34d399',
    fold_point: '#fb923c',
  };
}

export function paletteForTheme(theme: ResolvedTheme): ColorPalette {
  return theme === 'dark' ? darkPalette() : defaultPalette();
}

export function isPaletteEqual(a: ColorPalette, b: ColorPalette): boolean {
  const keys = Object.keys(defaultPalette()) as (keyof ColorPalette)[];
  return keys.every((k) => (a[k] ?? '').toLowerCase() === (b[k] ?? '').toLowerCase());
}

/**
 * Adapt unmodified default palette colors when switching between light and dark themes,
 * while preserving any custom colors the user picked.
 */
export function adaptPaletteForTheme(
  current: ColorPalette,
  from: ResolvedTheme,
  to: ResolvedTheme,
): ColorPalette {
  if (from === to) {
    return { ...current };
  }
  const fromDefaults = paletteForTheme(from);
  const toDefaults = paletteForTheme(to);
  const next = { ...current };
  const keys = Object.keys(defaultPalette()) as (keyof ColorPalette)[];
  for (const k of keys) {
    const curVal = current[k];
    const fromVal = fromDefaults[k];
    const toVal = toDefaults[k];
    if (
      toVal !== undefined &&
      (curVal === undefined || (fromVal !== undefined && curVal.toLowerCase() === fromVal.toLowerCase()))
    ) {
      next[k] = toVal;
    }
  }
  return next;
}
