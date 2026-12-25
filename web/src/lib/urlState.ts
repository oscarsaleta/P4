import { darkPalette, isPaletteEqual } from './theme';
import { defaultPalette, defaultProject, type Project } from './types';

export const URL_HASH_PREFIX = '#p4=';
export const MAX_DECODED_BYTES = 65_536;

type JsonObject = Record<string, unknown>;

function isPlainObject(v: unknown): v is JsonObject {
  return typeof v === 'object' && v !== null && !Array.isArray(v);
}

/**
 * Strip keys whose values deeply equal `base` so encoded URLs stay compact.
 */
function stripDefaults(value: unknown, base: unknown): unknown {
  if (isPlainObject(value) && isPlainObject(base)) {
    const out: JsonObject = {};
    for (const [k, v] of Object.entries(value)) {
      if (v === undefined) continue;
      if (!(k in base)) {
        out[k] = v;
        continue;
      }
      const diff = stripDefaults(v, base[k]);
      if (diff !== undefined) {
        out[k] = diff;
      }
    }
    return Object.keys(out).length > 0 ? out : undefined;
  }
  if (Array.isArray(value) && Array.isArray(base)) {
    if (value.length === base.length && JSON.stringify(value) === JSON.stringify(base)) {
      return undefined;
    }
    return value;
  }
  return Object.is(value, base) ? undefined : value;
}

function mergeDefaults<T>(base: T, patch: unknown): T {
  if (!isPlainObject(base) || !isPlainObject(patch)) {
    return (patch !== undefined ? patch : base) as T;
  }
  const out: JsonObject = { ...base };
  for (const [k, v] of Object.entries(patch)) {
    if (v === undefined) continue;
    if (k in base && isPlainObject(base[k]) && isPlainObject(v)) {
      out[k] = mergeDefaults(base[k], v);
    } else {
      out[k] = v;
    }
  }
  return out as T;
}

function bytesToBase64Url(bytes: Uint8Array): string {
  let binary = '';
  for (let i = 0; i < bytes.length; i += 1) {
    binary += String.fromCharCode(bytes[i]);
  }
  return btoa(binary).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/g, '');
}

function base64UrlToBytes(input: string): Uint8Array | null {
  if (!/^[A-Za-z0-9\-_]+$/.test(input)) return null;
  const padded = input.replace(/-/g, '+').replace(/_/g, '/');
  const mod = padded.length % 4;
  if (mod === 1) return null;
  const b64 = mod === 0 ? padded : padded + '='.repeat(4 - mod);
  try {
    const binary = atob(b64);
    const out = new Uint8Array(binary.length);
    for (let i = 0; i < binary.length; i += 1) {
      out[i] = binary.charCodeAt(i);
    }
    return out;
  } catch {
    return null;
  }
}

async function compressDeflateRaw(data: Uint8Array): Promise<Uint8Array | null> {
  if (typeof CompressionStream !== 'function') return null;
  try {
    const cs = new CompressionStream('deflate-raw');
    const writer = cs.writable.getWriter();
    const copy = new Uint8Array(data.byteLength);
    copy.set(data);
    // Write and read concurrently to avoid transform-stream backpressure deadlocks in browsers.
    const writePromise = writer.write(copy).then(() => writer.close());
    const readPromise = (async () => {
      const reader = cs.readable.getReader();
      const chunks: Uint8Array[] = [];
      let total = 0;
      for (;;) {
        const { value, done } = await reader.read();
        if (done) break;
        chunks.push(value);
        total += value.byteLength;
      }
      const out = new Uint8Array(total);
      let offset = 0;
      for (const c of chunks) {
        out.set(c, offset);
        offset += c.byteLength;
      }
      return out;
    })();
    const [, out] = await Promise.all([writePromise, readPromise]);
    return out;
  } catch {
    return null;
  }
}

async function decompressDeflateRaw(data: Uint8Array): Promise<Uint8Array | null> {
  if (typeof DecompressionStream !== 'function') return null;
  try {
    const ds = new DecompressionStream('deflate-raw');
    const writer = ds.writable.getWriter();
    const copy = new Uint8Array(data.byteLength);
    copy.set(data);
    // Write and read concurrently (cancelling writer if decoded output exceeds cap).
    const writePromise = writer
      .write(copy)
      .then(() => writer.close())
      .catch(() => undefined);
    const readPromise = (async () => {
      const reader = ds.readable.getReader();
      const chunks: Uint8Array[] = [];
      let total = 0;
      for (;;) {
        const { value, done } = await reader.read();
        if (done) break;
        total += value.byteLength;
        if (total > MAX_DECODED_BYTES) {
          await reader.cancel();
          return null;
        }
        chunks.push(value);
      }
      const out = new Uint8Array(total);
      let offset = 0;
      for (const c of chunks) {
        out.set(c, offset);
        offset += c.byteLength;
      }
      return out;
    })();
    const [, out] = await Promise.all([writePromise, readPromise]);
    return out;
  } catch {
    return null;
  }
}

/**
 * Strip default project fields (and unmodified light/dark default palettes) so shared
 * URLs stay compact and adapt cleanly to the recipient's color theme.
 */
export function compactProjectDelta(project: Project): JsonObject {
  const base = defaultProject();
  const normalized: Project = {
    ...project,
    colors:
      isPaletteEqual(project.colors, defaultPalette()) ||
      isPaletteEqual(project.colors, darkPalette())
        ? defaultPalette()
        : project.colors,
  };
  const delta = stripDefaults(normalized, base);
  return isPlainObject(delta) ? delta : {};
}

/**
 * Encode a `Project` into a shareable `#p4=...` URL fragment.
 * Uses `deflate-raw` compression (`z1.`) when available, falling back to UTF-8 base64url (`j1.`).
 */
export async function encodeProjectToHash(
  project: Project,
  options?: { disableCompression?: boolean },
): Promise<string> {
  const delta = compactProjectDelta(project);
  const json = JSON.stringify(delta);
  const bytes = new TextEncoder().encode(json);
  if (!options?.disableCompression) {
    const compressed = await compressDeflateRaw(bytes);
    if (compressed && compressed.byteLength < bytes.byteLength) {
      return `${URL_HASH_PREFIX}z1.${bytesToBase64Url(compressed)}`;
    }
  }
  return `${URL_HASH_PREFIX}j1.${bytesToBase64Url(bytes)}`;
}

/**
 * Decode a `#p4=...` URL fragment back into a full `Project`, returning `null`
 * safely on missing prefix, malformed payloads, or oversized input.
 */
export async function decodeProjectFromHash(hash: string): Promise<Project | null> {
  if (!hash || !hash.startsWith(URL_HASH_PREFIX)) return null;
  const payload = hash.slice(URL_HASH_PREFIX.length);
  if (payload.length === 0 || payload.length > MAX_DECODED_BYTES * 2) return null;

  let jsonBytes: Uint8Array | null = null;
  if (payload.startsWith('z1.')) {
    const compressed = base64UrlToBytes(payload.slice(3));
    if (!compressed) return null;
    jsonBytes = await decompressDeflateRaw(compressed);
  } else if (payload.startsWith('j1.')) {
    const raw = base64UrlToBytes(payload.slice(3));
    if (!raw || raw.byteLength > MAX_DECODED_BYTES) return null;
    jsonBytes = raw;
  } else {
    return null;
  }

  if (!jsonBytes || jsonBytes.byteLength > MAX_DECODED_BYTES) return null;
  try {
    const parsed: unknown = JSON.parse(new TextDecoder().decode(jsonBytes));
    if (!isPlainObject(parsed)) return null;
    const merged = mergeDefaults(defaultProject(), parsed);
    if (!Array.isArray(merged.vector_fields) || merged.vector_fields.length === 0) {
      return null;
    }
    if (
      !merged.vector_fields.every(
        (vf) =>
          isPlainObject(vf) &&
          typeof vf.xdot === 'string' &&
          typeof vf.ydot === 'string',
      )
    ) {
      return null;
    }
    return merged;
  } catch {
    return null;
  }
}
