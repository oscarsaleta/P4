export const RELEASES_API_URL = 'https://api.github.com/repos/oscarsaleta/P4/releases/latest';
export const RELEASES_PAGE_URL = 'https://github.com/oscarsaleta/P4/releases/latest';
export const REPO_URL = 'https://github.com/oscarsaleta/P4';
export const UPDATE_STATE_STORAGE_KEY = 'p4-desktop-update-state-v1';
export const AUTO_CHECK_INTERVAL_MS = 24 * 60 * 60 * 1000;
export const AUTO_CHECK_DELAY_MS = 1500;
const DEFAULT_FETCH_TIMEOUT_MS = 10_000;
const MAX_URL_LEN = 2048;

export interface DesktopInfo {
  version: string;
  os: string;
  arch: string;
  is_appimage: boolean;
}

export interface ReleaseAsset {
  name: string;
  browser_download_url: string;
  size?: number;
}

export interface GitHubRelease {
  tag_name?: string;
  html_url?: string;
  body?: string | null;
  published_at?: string | null;
  draft?: boolean;
  prerelease?: boolean;
  assets?: ReleaseAsset[];
}

export interface RecommendedDownload {
  label: string;
  fileName: string;
  url: string;
  sizeBytes: number;
  kind: 'dmg' | 'exe' | 'msi' | 'appimage' | 'deb';
}

export interface UpdateCheckResult {
  status: 'up_to_date' | 'update_available';
  currentVersion: string;
  latestVersion: string;
  releaseUrl: string;
  releaseNotes: string;
  publishedAt: string | null;
  primaryDownload: RecommendedDownload | null;
  alternateDownloads: RecommendedDownload[];
}

export interface UpdatePrefs {
  lastCheckedAt: number | null;
  dismissedVersion: string | null;
}

interface TauriInternals {
  invoke: (cmd: string, args?: Record<string, unknown>) => Promise<unknown>;
}

function getTauriInternals(): TauriInternals | undefined {
  if (typeof window === 'undefined') return undefined;
  return (window as unknown as { __TAURI_INTERNALS__?: TauriInternals }).__TAURI_INTERNALS__;
}

export function isDesktopApp(): boolean {
  return typeof getTauriInternals()?.invoke === 'function';
}

export async function getDesktopInfo(): Promise<DesktopInfo> {
  const tauri = getTauriInternals();
  if (!tauri?.invoke) {
    throw new Error('Desktop info is only available in the Tauri desktop app');
  }
  return (await tauri.invoke('get_desktop_info')) as DesktopInfo;
}

export function isAllowedP4Url(url: string): boolean {
  if (!url || url.length > MAX_URL_LEN) return false;
  if (url !== REPO_URL && !url.startsWith(`${REPO_URL}/`)) return false;
  if (url.includes('..')) return false;
  if (/[\s"'\\\u0000-\u001f\u007f]/.test(url)) return false;
  return true;
}

export async function openExternalUrl(url: string): Promise<void> {
  if (!isAllowedP4Url(url)) {
    throw new Error('Only links to the official P4 GitHub repository are allowed');
  }
  const tauri = getTauriInternals();
  if (tauri?.invoke) {
    await tauri.invoke('open_external_url', { url });
    return;
  }
  if (typeof window !== 'undefined' && typeof window.open === 'function') {
    window.open(url, '_blank', 'noopener,noreferrer');
  }
}

interface ParsedSemver {
  major: number;
  minor: number;
  patch: number;
  prerelease: string[];
}

const SEMVER_RE = /^(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?$/;
const NUMERIC_ID_RE = /^\d+$/;

export function parseSemver(raw: string): ParsedSemver | null {
  if (typeof raw !== 'string') return null;
  const trimmed = raw.trim().replace(/^[vV]/, '');
  const withoutBuild = trimmed.split('+', 1)[0];
  const match = SEMVER_RE.exec(withoutBuild);
  if (!match) return null;

  const major = Number(match[1]);
  const minor = Number(match[2]);
  const patch = Number(match[3]);
  if (!Number.isSafeInteger(major) || !Number.isSafeInteger(minor) || !Number.isSafeInteger(patch)) {
    return null;
  }

  return {
    major,
    minor,
    patch,
    prerelease: match[4] ? match[4].split('.') : [],
  };
}

function compareNumericId(a: string, b: string): number {
  const normA = a.replace(/^0+/, '') || '0';
  const normB = b.replace(/^0+/, '') || '0';
  if (normA.length !== normB.length) {
    return normA.length < normB.length ? -1 : 1;
  }
  return normA < normB ? -1 : normA > normB ? 1 : 0;
}

export function compareSemver(a: string, b: string): number | null {
  const pa = parseSemver(a);
  const pb = parseSemver(b);
  if (!pa || !pb) return null;

  if (pa.major !== pb.major) return pa.major < pb.major ? -1 : 1;
  if (pa.minor !== pb.minor) return pa.minor < pb.minor ? -1 : 1;
  if (pa.patch !== pb.patch) return pa.patch < pb.patch ? -1 : 1;

  const aPre = pa.prerelease;
  const bPre = pb.prerelease;
  if (aPre.length === 0 && bPre.length === 0) return 0;
  if (aPre.length === 0) return 1;
  if (bPre.length === 0) return -1;

  const len = Math.min(aPre.length, bPre.length);
  for (let i = 0; i < len; i += 1) {
    const idA = aPre[i];
    const idB = bPre[i];
    if (idA === idB) continue;
    const numA = NUMERIC_ID_RE.test(idA);
    const numB = NUMERIC_ID_RE.test(idB);
    if (numA && numB) return compareNumericId(idA, idB);
    if (numA) return -1;
    if (numB) return 1;
    return idA < idB ? -1 : 1;
  }

  if (aPre.length === bPre.length) return 0;
  return aPre.length < bPre.length ? -1 : 1;
}

export function isNewerVersion(currentVersion: string, candidateVersion: string): boolean {
  const cmp = compareSemver(candidateVersion, currentVersion);
  return cmp !== null && cmp > 0;
}

function isIgnoredAsset(asset: ReleaseAsset): boolean {
  const name = asset.name;
  const lower = name.toLowerCase();
  if (lower.startsWith('p4-cli-')) return true;
  if (name === 'SHA256SUMS.txt') return true;
  if (lower.endsWith('.sig') || lower.endsWith('.txt')) return true;
  return !isAllowedP4Url(asset.browser_download_url);
}

function archTokens(arch: string): string[] {
  const lower = arch.toLowerCase();
  if (lower === 'aarch64' || lower === 'arm64') return ['aarch64', 'arm64'];
  if (lower === 'x86_64' || lower === 'amd64' || lower === 'x64') {
    return ['x86_64', 'amd64', 'x64'];
  }
  return [lower];
}

function pickBestAsset(
  candidates: ReleaseAsset[],
  arch: string,
  preferUniversal = false,
): ReleaseAsset | null {
  if (candidates.length === 0) return null;
  if (preferUniversal) {
    const universal = candidates.find((a) => a.name.toLowerCase().includes('universal'));
    if (universal) return universal;
  }
  const tokens = archTokens(arch);
  const archMatch = candidates.find((a) => {
    const lower = a.name.toLowerCase();
    return tokens.some((tok) => lower.includes(tok));
  });
  return archMatch ?? candidates[0];
}

function toDownload(
  asset: ReleaseAsset,
  label: string,
  kind: RecommendedDownload['kind'],
): RecommendedDownload {
  return {
    label,
    fileName: asset.name,
    url: asset.browser_download_url,
    sizeBytes: typeof asset.size === 'number' && Number.isFinite(asset.size) && asset.size > 0 ? asset.size : 0,
    kind,
  };
}

export function selectDownloadsForPlatform(
  assets: ReleaseAsset[],
  desktopInfo: DesktopInfo,
): { primaryDownload: RecommendedDownload | null; alternateDownloads: RecommendedDownload[] } {
  const valid = assets.filter((a) => !isIgnoredAsset(a));
  const os = desktopInfo.os.toLowerCase();

  if (os === 'macos') {
    const dmgs = valid.filter((a) => a.name.toLowerCase().endsWith('.dmg'));
    const best = pickBestAsset(dmgs, desktopInfo.arch, true);
    if (!best) return { primaryDownload: null, alternateDownloads: [] };
    return {
      primaryDownload: toDownload(best, 'Download macOS installer (.dmg)', 'dmg'),
      alternateDownloads: [],
    };
  }

  if (os === 'windows') {
    const exes = valid.filter((a) => a.name.toLowerCase().endsWith('.exe'));
    const msis = valid.filter((a) => a.name.toLowerCase().endsWith('.msi'));
    const bestExe = pickBestAsset(exes, desktopInfo.arch);
    const bestMsi = pickBestAsset(msis, desktopInfo.arch);

    if (bestExe && bestMsi) {
      return {
        primaryDownload: toDownload(bestExe, 'Download Windows installer (.exe)', 'exe'),
        alternateDownloads: [toDownload(bestMsi, 'Windows MSI installer (.msi)', 'msi')],
      };
    }
    if (bestExe) {
      return {
        primaryDownload: toDownload(bestExe, 'Download Windows installer (.exe)', 'exe'),
        alternateDownloads: [],
      };
    }
    if (bestMsi) {
      return {
        primaryDownload: toDownload(bestMsi, 'Download Windows installer (.msi)', 'msi'),
        alternateDownloads: [],
      };
    }
    return { primaryDownload: null, alternateDownloads: [] };
  }

  if (os === 'linux') {
    const appimages = valid.filter((a) => a.name.toLowerCase().endsWith('.appimage'));
    const debs = valid.filter((a) => a.name.toLowerCase().endsWith('.deb'));
    const bestAppImage = pickBestAsset(appimages, desktopInfo.arch);
    const bestDeb = pickBestAsset(debs, desktopInfo.arch);

    if (desktopInfo.is_appimage) {
      if (bestAppImage && bestDeb) {
        return {
          primaryDownload: toDownload(bestAppImage, 'Download Linux AppImage (.AppImage)', 'appimage'),
          alternateDownloads: [toDownload(bestDeb, 'Debian / Ubuntu package (.deb)', 'deb')],
        };
      }
      if (bestAppImage) {
        return {
          primaryDownload: toDownload(bestAppImage, 'Download Linux AppImage (.AppImage)', 'appimage'),
          alternateDownloads: [],
        };
      }
      if (bestDeb) {
        return {
          primaryDownload: toDownload(bestDeb, 'Download Debian / Ubuntu package (.deb)', 'deb'),
          alternateDownloads: [],
        };
      }
    } else {
      if (bestDeb && bestAppImage) {
        return {
          primaryDownload: toDownload(bestDeb, 'Download Debian / Ubuntu package (.deb)', 'deb'),
          alternateDownloads: [toDownload(bestAppImage, 'Portable Linux AppImage (.AppImage)', 'appimage')],
        };
      }
      if (bestDeb) {
        return {
          primaryDownload: toDownload(bestDeb, 'Download Debian / Ubuntu package (.deb)', 'deb'),
          alternateDownloads: [],
        };
      }
      if (bestAppImage) {
        return {
          primaryDownload: toDownload(bestAppImage, 'Download Linux AppImage (.AppImage)', 'appimage'),
          alternateDownloads: [],
        };
      }
    }
    return { primaryDownload: null, alternateDownloads: [] };
  }

  return { primaryDownload: null, alternateDownloads: [] };
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return '';
  if (bytes < 1024) return `${Math.round(bytes)} B`;
  const kb = bytes / 1024;
  if (kb < 1024) return `${kb.toFixed(kb >= 100 ? 0 : 1)} KB`;
  const mb = kb / 1024;
  return `${mb.toFixed(mb >= 100 ? 0 : 1)} MB`;
}

export function installHintForPlatform(
  desktopInfo: DesktopInfo,
  primary: RecommendedDownload | null,
): string {
  const os = desktopInfo.os.toLowerCase();
  if (os === 'macos') {
    return 'Open the downloaded .dmg and drag P4 into Applications to replace the previous version.';
  }
  if (os === 'windows') {
    return 'Run the downloaded installer to upgrade P4 in place.';
  }
  if (os === 'linux') {
    if (primary?.kind === 'appimage' || desktopInfo.is_appimage) {
      return 'Mark the downloaded .AppImage as executable and replace your previous file.';
    }
    return 'Install the downloaded .deb package with your package manager (e.g. sudo dpkg -i <file>.deb).';
  }
  return 'Download the appropriate package for your operating system from the GitHub release page.';
}

export async function checkForDesktopUpdate(
  desktopInfo: DesktopInfo,
  options?: { fetchImpl?: typeof fetch; timeoutMs?: number },
): Promise<UpdateCheckResult> {
  const fetchFn = options?.fetchImpl ?? fetch;
  const timeoutMs = options?.timeoutMs ?? DEFAULT_FETCH_TIMEOUT_MS;

  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), timeoutMs);

  let response: Response;
  try {
    response = await fetchFn(RELEASES_API_URL, {
      headers: { Accept: 'application/vnd.github+json' },
      credentials: 'omit',
      signal: controller.signal,
    });
  } catch (err) {
    if (err instanceof Error && err.name === 'AbortError') {
      throw new Error('Update check timed out');
    }
    throw err instanceof Error ? err : new Error(String(err));
  } finally {
    clearTimeout(timer);
  }

  if (response.status === 403 || response.status === 429) {
    throw new Error('GitHub API rate limit reached — please try again later');
  }
  if (response.status === 404) {
    throw new Error('No published releases found');
  }
  if (!response.ok) {
    throw new Error(`Update check failed (HTTP ${response.status})`);
  }

  const release = (await response.json()) as GitHubRelease;
  const currentVersion = desktopInfo.version.trim().replace(/^[vV]/, '');

  if (release.draft || release.prerelease) {
    return {
      status: 'up_to_date',
      currentVersion,
      latestVersion: currentVersion,
      releaseUrl: RELEASES_PAGE_URL,
      releaseNotes: '',
      publishedAt: null,
      primaryDownload: null,
      alternateDownloads: [],
    };
  }

  const rawTag = release.tag_name ?? '';
  if (!parseSemver(rawTag)) {
    throw new Error(`Latest release has an invalid version tag: "${rawTag}"`);
  }
  const latestVersion = rawTag.trim().replace(/^[vV]/, '');
  const releaseUrl =
    typeof release.html_url === 'string' && isAllowedP4Url(release.html_url)
      ? release.html_url
      : RELEASES_PAGE_URL;
  const releaseNotes = typeof release.body === 'string' ? release.body.trim() : '';
  const publishedAt = typeof release.published_at === 'string' ? release.published_at : null;

  const newer = isNewerVersion(currentVersion, latestVersion);
  const { primaryDownload, alternateDownloads } = newer
    ? selectDownloadsForPlatform(Array.isArray(release.assets) ? release.assets : [], desktopInfo)
    : { primaryDownload: null, alternateDownloads: [] };

  return {
    status: newer ? 'update_available' : 'up_to_date',
    currentVersion,
    latestVersion,
    releaseUrl,
    releaseNotes,
    publishedAt,
    primaryDownload,
    alternateDownloads,
  };
}

export function loadUpdatePrefs(): UpdatePrefs {
  try {
    const raw = localStorage.getItem(UPDATE_STATE_STORAGE_KEY);
    if (!raw) return { lastCheckedAt: null, dismissedVersion: null };
    const parsed = JSON.parse(raw) as Partial<UpdatePrefs>;
    return {
      lastCheckedAt:
        typeof parsed.lastCheckedAt === 'number' && Number.isFinite(parsed.lastCheckedAt)
          ? parsed.lastCheckedAt
          : null,
      dismissedVersion: typeof parsed.dismissedVersion === 'string' ? parsed.dismissedVersion : null,
    };
  } catch {
    return { lastCheckedAt: null, dismissedVersion: null };
  }
}

export function saveUpdatePrefs(prefs: UpdatePrefs): void {
  try {
    localStorage.setItem(UPDATE_STATE_STORAGE_KEY, JSON.stringify(prefs));
  } catch {
    // ignore storage errors
  }
}

export function shouldAutoCheck(prefs: UpdatePrefs, nowMs: number = Date.now()): boolean {
  if (prefs.lastCheckedAt === null) return true;
  return nowMs - prefs.lastCheckedAt >= AUTO_CHECK_INTERVAL_MS;
}

export function markUpdateChecked(nowMs: number = Date.now()): UpdatePrefs {
  const current = loadUpdatePrefs();
  const next: UpdatePrefs = { ...current, lastCheckedAt: nowMs };
  saveUpdatePrefs(next);
  return next;
}

export function dismissVersion(version: string): UpdatePrefs {
  const current = loadUpdatePrefs();
  const next: UpdatePrefs = { ...current, dismissedVersion: version };
  saveUpdatePrefs(next);
  return next;
}
