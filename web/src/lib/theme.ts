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
 * Previous v9.2.1 default palettes kept solely to detect and migrate unmodified
 * stored/imported projects to the High-Contrast P4 Classic palettes.
 */
export const LEGACY_V92_LIGHT_PALETTE: ColorPalette = {
  background: '#ffffff',
  foreground: '#111827',
  orbit: '#1d4ed8',
  sep_stable: '#2563eb',
  sep_unstable: '#dc2626',
  sep_center_stable: '#0891b2',
  sep_center_unstable: '#ea580c',
  gcf: '#7c3aed',
  separating_curve: '#0f766e',
  arbitrary_curve: '#9333ea',
  isocline: '#65a30d',
  limit_cycle_stable: '#15803d',
  limit_cycle_unstable: '#b91c1c',
  saddle: '#dc2626',
  node_stable: '#2563eb',
  node_unstable: '#ea580c',
  focus_stable: '#0d9488',
  focus_unstable: '#d97706',
  center: '#7c3aed',
  semi_elementary: '#0f172a',
  non_elementary: '#be123c',
  filippov_sliding: '#d97706',
  filippov_escaping: '#be185d',
  pseudo_equilibrium: '#059669',
  fold_point: '#ea580c',
};

export const LEGACY_V92_DARK_PALETTE: ColorPalette = {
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

/**
 * High-contrast P4 Classic dark plot palette matching `#0f172a` background.
 */
export function darkPalette(): ColorPalette {
  return {
    background: '#0f172a',
    foreground: '#f8fafc',
    orbit: '#facc15',
    sep_stable: '#3b82f6',
    sep_unstable: '#ef4444',
    sep_center_stable: '#22d3ee',
    sep_center_unstable: '#fb923c',
    selected_sep: '#fde047',
    gcf: '#4ade80',
    degenerate_inf: '#4ade80',
    separating_curve: '#2dd4bf',
    arbitrary_curve: '#22d3ee',
    isocline: '#f472b6',
    limit_cycle_stable: '#d946ef',
    limit_cycle_unstable: '#fb7185',
    saddle: '#22c55e',
    node_stable: '#60a5fa',
    node_unstable: '#f87171',
    focus_stable: '#38bdf8',
    focus_unstable: '#fb923c',
    weak_focus_unknown: '#f8fafc',
    center: '#22c55e',
    semi_elementary: '#e879f9',
    non_elementary: '#f8fafc',
    filippov_sliding: '#fbbf24',
    filippov_escaping: '#f472b6',
    pseudo_equilibrium: '#34d399',
    fold_point: '#fb923c',
  };
}

export function paletteForTheme(theme: ResolvedTheme): ColorPalette {
  return theme === 'dark' ? darkPalette() : defaultPalette();
}

export function normalizePalette(
  raw: (Partial<ColorPalette> & { saddle_node?: string }) | null | undefined,
  fallback: ColorPalette,
): ColorPalette {
  const out: ColorPalette = { ...fallback };
  if (!raw || typeof raw !== 'object') {
    return out;
  }
  const keys = Object.keys(defaultPalette()) as (keyof ColorPalette)[];
  for (const k of keys) {
    const val = raw[k];
    if (typeof val === 'string' && val.length > 0) {
      out[k] = val;
    }
  }
  if (raw.semi_elementary === undefined && typeof raw.saddle_node === 'string' && raw.saddle_node.length > 0) {
    out.semi_elementary = raw.saddle_node;
  }
  return out;
}

export function isPaletteEqual(a: ColorPalette, b: ColorPalette): boolean {
  const keys = Object.keys(defaultPalette()) as (keyof ColorPalette)[];
  return keys.every((k) => (a[k] ?? '').toLowerCase() === (b[k] ?? '').toLowerCase());
}

export function isLegacyDefaultPalette(
  p: (Partial<ColorPalette> & { saddle_node?: string }) | null | undefined,
): boolean {
  if (!p || typeof p !== 'object') return false;
  const light = defaultPalette();
  const dark = darkPalette();
  const matchesLegacy = (legacy: ColorPalette, currentDef: ColorPalette): boolean => {
    const legacyKeys = Object.keys(legacy) as (keyof ColorPalette)[];
    for (const k of legacyKeys) {
      const val = p[k];
      const expected = legacy[k];
      if (typeof val !== 'string' || typeof expected !== 'string') return false;
      if (val.toLowerCase() !== expected.toLowerCase()) return false;
    }
    for (const extra of ['selected_sep', 'weak_focus_unknown', 'degenerate_inf'] as const) {
      const v = p[extra];
      if (v !== undefined && v.toLowerCase() !== (currentDef[extra] ?? '').toLowerCase()) {
        return false;
      }
    }
    return true;
  };
  return (
    matchesLegacy(LEGACY_V92_LIGHT_PALETTE, light) ||
    matchesLegacy(LEGACY_V92_DARK_PALETTE, dark)
  );
}

export function isDefaultOrLegacyPalette(
  p: (Partial<ColorPalette> & { saddle_node?: string }) | null | undefined,
): boolean {
  if (!p || typeof p !== 'object') return false;
  if (isLegacyDefaultPalette(p)) return true;
  const normLight = normalizePalette(p, defaultPalette());
  if (isPaletteEqual(normLight, defaultPalette())) return true;
  const normDark = normalizePalette(p, darkPalette());
  return isPaletteEqual(normDark, darkPalette());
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
