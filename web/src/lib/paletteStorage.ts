import { normalizePalette } from './theme';
import { defaultPalette, type ColorPalette } from './types';

export const USER_PALETTE_STORAGE_KEY = 'p4-web-user-palette-v1';

const HEX_COLOR_RE = /^#[0-9a-fA-F]{6}$/;

export function serializePaletteJson(palette: ColorPalette): string {
  return JSON.stringify(
    {
      format_version: 1,
      kind: 'p4-palette',
      colors: normalizePalette(palette, defaultPalette()),
    },
    null,
    2,
  );
}

/**
 * Parse a standalone palette JSON file (`{ colors: { ... } }` or flat `{ ... }`)
 * or extract `colors` from a saved P4 project JSON file.
 */
export function parsePaletteJson(raw: string, fallback: ColorPalette): ColorPalette {
  let parsed: unknown;
  try {
    parsed = JSON.parse(raw);
  } catch {
    throw new Error('Palette file is not valid JSON.');
  }
  if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) {
    throw new Error('Palette JSON must be an object.');
  }
  const obj = parsed as Record<string, unknown>;
  const source =
    obj.colors && typeof obj.colors === 'object' && !Array.isArray(obj.colors)
      ? (obj.colors as Record<string, unknown>)
      : obj;

  const validKeys = new Set<string>(Object.keys(defaultPalette()));
  const patch: Partial<ColorPalette> = {};
  let recognized = 0;

  for (const [k, v] of Object.entries(source)) {
    if (k === 'saddle_node') {
      if (typeof v !== 'string' || !HEX_COLOR_RE.test(v)) {
        throw new Error(`Invalid hex color for "${k}": ${String(v)}`);
      }
      recognized += 1;
      if (source.semi_elementary === undefined) {
        patch.semi_elementary = v.toLowerCase();
      }
      continue;
    }
    if (!validKeys.has(k)) continue;
    if (typeof v !== 'string' || !HEX_COLOR_RE.test(v)) {
      throw new Error(`Invalid hex color for "${k}": ${String(v)}`);
    }
    recognized += 1;
    patch[k as keyof ColorPalette] = v.toLowerCase();
  }

  if (recognized === 0) {
    throw new Error('Palette JSON contains no recognized P4 color keys.');
  }
  return normalizePalette(patch, fallback);
}

export function loadUserPalette(
  fallback: ColorPalette,
  storage?: Pick<Storage, 'getItem'>,
): ColorPalette | null {
  try {
    const store = storage ?? globalThis.localStorage;
    const raw = store?.getItem(USER_PALETTE_STORAGE_KEY);
    if (!raw) return null;
    return parsePaletteJson(raw, fallback);
  } catch {
    return null;
  }
}

export function saveUserPalette(
  palette: ColorPalette,
  storage?: Pick<Storage, 'setItem'>,
): void {
  try {
    const store = storage ?? globalThis.localStorage;
    store?.setItem(USER_PALETTE_STORAGE_KEY, serializePaletteJson(palette));
  } catch {
    // ignore storage quota or privacy-mode errors
  }
}

export function clearUserPalette(storage?: Pick<Storage, 'removeItem'>): void {
  try {
    const store = storage ?? globalThis.localStorage;
    store?.removeItem(USER_PALETTE_STORAGE_KEY);
  } catch {
    // ignore storage errors
  }
}
