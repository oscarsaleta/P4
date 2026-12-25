import { beforeEach, describe, expect, it, vi } from 'vitest';
import {
  AUTO_CHECK_INTERVAL_MS,
  RELEASES_API_URL,
  RELEASES_PAGE_URL,
  checkForDesktopUpdate,
  compareSemver,
  dismissVersion,
  formatBytes,
  installHintForPlatform,
  isAllowedP4Url,
  isNewerVersion,
  loadUpdatePrefs,
  markUpdateChecked,
  parseSemver,
  selectDownloadsForPlatform,
  shouldAutoCheck,
  type DesktopInfo,
  type ReleaseAsset,
} from './updater';

const sampleAssets: ReleaseAsset[] = [
  {
    name: 'P4_9.2.0_universal.dmg',
    browser_download_url:
      'https://github.com/oscarsaleta/P4/releases/download/v9.2.0/P4_9.2.0_universal.dmg',
    size: 18_500_000,
  },
  {
    name: 'P4_9.2.0_x64-setup.exe',
    browser_download_url:
      'https://github.com/oscarsaleta/P4/releases/download/v9.2.0/P4_9.2.0_x64-setup.exe',
    size: 12_300_000,
  },
  {
    name: 'P4_9.2.0_x64_en-US.msi',
    browser_download_url:
      'https://github.com/oscarsaleta/P4/releases/download/v9.2.0/P4_9.2.0_x64_en-US.msi',
    size: 13_400_000,
  },
  {
    name: 'P4_9.2.0_amd64.AppImage',
    browser_download_url:
      'https://github.com/oscarsaleta/P4/releases/download/v9.2.0/P4_9.2.0_amd64.AppImage',
    size: 82_000_000,
  },
  {
    name: 'P4_9.2.0_amd64.deb',
    browser_download_url:
      'https://github.com/oscarsaleta/P4/releases/download/v9.2.0/P4_9.2.0_amd64.deb',
    size: 15_100_000,
  },
  {
    name: 'p4-cli-linux-x86_64.tar.gz',
    browser_download_url:
      'https://github.com/oscarsaleta/P4/releases/download/v9.2.0/p4-cli-linux-x86_64.tar.gz',
    size: 2_000_000,
  },
  {
    name: 'SHA256SUMS.txt',
    browser_download_url:
      'https://github.com/oscarsaleta/P4/releases/download/v9.2.0/SHA256SUMS.txt',
    size: 512,
  },
  {
    name: 'P4_9.2.0_universal.dmg.sig',
    browser_download_url:
      'https://github.com/oscarsaleta/P4/releases/download/v9.2.0/P4_9.2.0_universal.dmg.sig',
    size: 256,
  },
];

describe('semver parsing and comparison', () => {
  it('parses valid versions and rejects invalid ones', () => {
    expect(parseSemver('v9.1.0')).toEqual({ major: 9, minor: 1, patch: 0, prerelease: [] });
    expect(parseSemver('V9.2.3-beta.1+build.42')).toEqual({
      major: 9,
      minor: 2,
      patch: 3,
      prerelease: ['beta', '1'],
    });
    expect(parseSemver('9.1')).toBeNull();
    expect(parseSemver('not-a-version')).toBeNull();
    expect(parseSemver('')).toBeNull();
  });

  it('orders versions according to SemVer 2.0.0', () => {
    expect(compareSemver('9.1.0', '9.1.0')).toBe(0);
    expect(compareSemver('v9.2.0', '9.1.9')).toBe(1);
    expect(compareSemver('9.1.0', '9.1.1')).toBe(-1);
    expect(compareSemver('10.0.0', '9.99.99')).toBe(1);
    expect(compareSemver('9.2.0', '9.2.0-beta.1')).toBe(1);
    expect(compareSemver('9.2.0-alpha.1', '9.2.0-alpha.beta')).toBe(-1);
    expect(compareSemver('9.2.0-beta.2', '9.2.0-beta.10')).toBe(-1);
    expect(compareSemver('invalid', '9.1.0')).toBeNull();
  });

  it('reports newer versions accurately', () => {
    expect(isNewerVersion('9.1.0', 'v9.2.0')).toBe(true);
    expect(isNewerVersion('9.1.0', '9.1.0')).toBe(false);
    expect(isNewerVersion('9.2.0', '9.1.9')).toBe(false);
    expect(isNewerVersion('9.1.0', 'bad')).toBe(false);
  });
});

describe('URL allowlist validation', () => {
  it('accepts official P4 repository URLs and rejects untrusted URLs', () => {
    expect(isAllowedP4Url('https://github.com/oscarsaleta/P4')).toBe(true);
    expect(isAllowedP4Url('https://github.com/oscarsaleta/P4/releases/tag/v9.2.0')).toBe(true);
    expect(isAllowedP4Url('https://github.com/oscarsaleta/P4-evil/releases/latest')).toBe(false);
    expect(isAllowedP4Url('http://github.com/oscarsaleta/P4')).toBe(false);
    expect(isAllowedP4Url('https://example.com/P4.dmg')).toBe(false);
    expect(isAllowedP4Url('https://github.com/oscarsaleta/P4/../secret')).toBe(false);
    expect(isAllowedP4Url('https://github.com/oscarsaleta/P4/releases/latest with space')).toBe(false);
  });
});

describe('selectDownloadsForPlatform', () => {
  it('selects universal dmg on macOS', () => {
    const info: DesktopInfo = { version: '9.1.0', os: 'macos', arch: 'aarch64', is_appimage: false };
    const { primaryDownload, alternateDownloads } = selectDownloadsForPlatform(sampleAssets, info);
    expect(primaryDownload?.fileName).toBe('P4_9.2.0_universal.dmg');
    expect(primaryDownload?.kind).toBe('dmg');
    expect(alternateDownloads).toEqual([]);
  });

  it('selects exe primary and msi alternate on Windows, falling back to msi', () => {
    const info: DesktopInfo = { version: '9.1.0', os: 'windows', arch: 'x86_64', is_appimage: false };
    const both = selectDownloadsForPlatform(sampleAssets, info);
    expect(both.primaryDownload?.fileName).toBe('P4_9.2.0_x64-setup.exe');
    expect(both.alternateDownloads.map((a) => a.fileName)).toEqual(['P4_9.2.0_x64_en-US.msi']);

    const msiOnly = selectDownloadsForPlatform(
      sampleAssets.filter((a) => !a.name.endsWith('.exe')),
      info,
    );
    expect(msiOnly.primaryDownload?.fileName).toBe('P4_9.2.0_x64_en-US.msi');
    expect(msiOnly.alternateDownloads).toEqual([]);
  });

  it('prefers AppImage when running as AppImage and deb otherwise on Linux', () => {
    const appImageInfo: DesktopInfo = {
      version: '9.1.0',
      os: 'linux',
      arch: 'x86_64',
      is_appimage: true,
    };
    const appRes = selectDownloadsForPlatform(sampleAssets, appImageInfo);
    expect(appRes.primaryDownload?.kind).toBe('appimage');
    expect(appRes.alternateDownloads.map((a) => a.kind)).toEqual(['deb']);

    const debInfo: DesktopInfo = { ...appImageInfo, is_appimage: false };
    const debRes = selectDownloadsForPlatform(sampleAssets, debInfo);
    expect(debRes.primaryDownload?.kind).toBe('deb');
    expect(debRes.alternateDownloads.map((a) => a.kind)).toEqual(['appimage']);
  });

  it('ignores untrusted URLs, CLI archives, checksums, and signatures', () => {
    const untrusted: ReleaseAsset[] = [
      {
        name: 'P4_9.2.0_universal.dmg',
        browser_download_url: 'https://evil.example.com/P4_9.2.0_universal.dmg',
      },
      ...sampleAssets.filter((a) => a.name.startsWith('p4-cli-') || a.name.endsWith('.txt') || a.name.endsWith('.sig')),
    ];
    const info: DesktopInfo = { version: '9.1.0', os: 'macos', arch: 'aarch64', is_appimage: false };
    expect(selectDownloadsForPlatform(untrusted, info)).toEqual({
      primaryDownload: null,
      alternateDownloads: [],
    });
  });

  it('returns no downloads on unsupported OS', () => {
    const info: DesktopInfo = { version: '9.1.0', os: 'freebsd', arch: 'x86_64', is_appimage: false };
    expect(selectDownloadsForPlatform(sampleAssets, info)).toEqual({
      primaryDownload: null,
      alternateDownloads: [],
    });
  });
});

describe('formatBytes and installHintForPlatform', () => {
  it('formats sizes cleanly', () => {
    expect(formatBytes(0)).toBe('');
    expect(formatBytes(512)).toBe('512 B');
    expect(formatBytes(1536)).toBe('1.5 KB');
    expect(formatBytes(15 * 1024 * 1024)).toBe('15.0 MB');
  });

  it('returns OS-specific hints', () => {
    expect(
      installHintForPlatform(
        { version: '9.1.0', os: 'macos', arch: 'aarch64', is_appimage: false },
        null,
      ),
    ).toContain('.dmg');
    expect(
      installHintForPlatform(
        { version: '9.1.0', os: 'windows', arch: 'x86_64', is_appimage: false },
        null,
      ),
    ).toContain('installer');
    expect(
      installHintForPlatform(
        { version: '9.1.0', os: 'linux', arch: 'x86_64', is_appimage: true },
        null,
      ),
    ).toContain('.AppImage');
    expect(
      installHintForPlatform(
        { version: '9.1.0', os: 'linux', arch: 'x86_64', is_appimage: false },
        null,
      ),
    ).toContain('.deb');
  });
});

describe('checkForDesktopUpdate', () => {
  const macInfo: DesktopInfo = { version: '9.1.0', os: 'macos', arch: 'aarch64', is_appimage: false };

  it('detects a newer release and selects platform assets', async () => {
    const fetchImpl = vi.fn(async (input: RequestInfo | URL) => {
      expect(String(input)).toBe(RELEASES_API_URL);
      return new Response(
        JSON.stringify({
          tag_name: 'v9.2.0',
          html_url: 'https://github.com/oscarsaleta/P4/releases/tag/v9.2.0',
          body: 'Bug fixes and improvements.',
          published_at: '2026-12-25T10:00:00Z',
          draft: false,
          prerelease: false,
          assets: sampleAssets,
        }),
        { status: 200, headers: { 'Content-Type': 'application/json' } },
      );
    });

    const result = await checkForDesktopUpdate(macInfo, { fetchImpl });
    expect(result.status).toBe('update_available');
    expect(result.currentVersion).toBe('9.1.0');
    expect(result.latestVersion).toBe('9.2.0');
    expect(result.primaryDownload?.fileName).toBe('P4_9.2.0_universal.dmg');
    expect(result.releaseNotes).toBe('Bug fixes and improvements.');
  });

  it('falls back to RELEASES_PAGE_URL if html_url is untrusted', async () => {
    const fetchImpl = vi.fn(async () =>
      new Response(
        JSON.stringify({
          tag_name: 'v9.2.0',
          html_url: 'https://evil.example.com/release',
          assets: [],
        }),
        { status: 200 },
      ),
    );
    const result = await checkForDesktopUpdate(macInfo, { fetchImpl });
    expect(result.releaseUrl).toBe(RELEASES_PAGE_URL);
  });

  it('returns up_to_date for current version or draft/prerelease', async () => {
    const sameFetch = vi.fn(async () =>
      new Response(JSON.stringify({ tag_name: 'v9.1.0', assets: sampleAssets }), { status: 200 }),
    );
    expect((await checkForDesktopUpdate(macInfo, { fetchImpl: sameFetch })).status).toBe('up_to_date');

    const preFetch = vi.fn(async () =>
      new Response(JSON.stringify({ tag_name: 'v9.3.0-rc.1', prerelease: true }), { status: 200 }),
    );
    expect((await checkForDesktopUpdate(macInfo, { fetchImpl: preFetch })).status).toBe('up_to_date');
  });

  it('maps HTTP errors and timeouts clearly', async () => {
    const rateLimited = vi.fn(async () => new Response('', { status: 403 }));
    await expect(checkForDesktopUpdate(macInfo, { fetchImpl: rateLimited })).rejects.toThrow(/rate limit/i);

    const notFound = vi.fn(async () => new Response('', { status: 404 }));
    await expect(checkForDesktopUpdate(macInfo, { fetchImpl: notFound })).rejects.toThrow(/No published releases/);

    const serverErr = vi.fn(async () => new Response('', { status: 500 }));
    await expect(checkForDesktopUpdate(macInfo, { fetchImpl: serverErr })).rejects.toThrow(/HTTP 500/);

    const slowFetch = vi.fn(
      (_input: RequestInfo | URL, init?: RequestInit) =>
        new Promise<Response>((_resolve, reject) => {
          init?.signal?.addEventListener('abort', () => {
            const err = new Error('aborted');
            err.name = 'AbortError';
            reject(err);
          });
        }),
    );
    await expect(checkForDesktopUpdate(macInfo, { fetchImpl: slowFetch, timeoutMs: 10 })).rejects.toThrow(
      /timed out/i,
    );
  });
});

describe('update prefs persistence', () => {
  beforeEach(() => {
    const store = new Map<string, string>();
    vi.stubGlobal('localStorage', {
      getItem: (k: string) => store.get(k) ?? null,
      setItem: (k: string, v: string) => {
        store.set(k, v);
      },
      removeItem: (k: string) => {
        store.delete(k);
      },
      clear: () => store.clear(),
    });
  });

  it('throttles auto-checks by 24h and persists dismissed versions', () => {
    expect(loadUpdatePrefs()).toEqual({ lastCheckedAt: null, dismissedVersion: null });
    expect(shouldAutoCheck(loadUpdatePrefs(), 1000)).toBe(true);

    const checked = markUpdateChecked(1000);
    expect(shouldAutoCheck(checked, 1000 + AUTO_CHECK_INTERVAL_MS - 1)).toBe(false);
    expect(shouldAutoCheck(checked, 1000 + AUTO_CHECK_INTERVAL_MS)).toBe(true);

    const skipped = dismissVersion('9.2.0');
    expect(skipped.dismissedVersion).toBe('9.2.0');
    expect(loadUpdatePrefs().dismissedVersion).toBe('9.2.0');
  });
});
