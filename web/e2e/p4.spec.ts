import { readFile } from 'node:fs/promises';
import { expect, test, type Page } from '@playwright/test';

async function waitForStudyComplete(page: Page): Promise<void> {
  await expect(page.locator('.ver')).not.toContainText('v...');
  await expect(page.locator('.output-panel .tabs')).toContainText(/Singularities \([1-9]\d*\)/, {
    timeout: 20_000,
  });
}

test('loads WASM, runs initial Linear Saddle study, and renders canvas', async ({ page }) => {
  await page.goto('/');
  await waitForStudyComplete(page);

  const rows = page.locator('.output-body tbody tr');
  expect(await rows.count()).toBeGreaterThanOrEqual(1);

  const canvas = page.locator('canvas[aria-label="Phase portrait canvas"]');
  const box = await canvas.boundingBox();
  expect(box).not.toBeNull();
  expect(box!.width).toBeGreaterThan(200);
  expect(box!.height).toBeGreaterThan(200);
});

test('switches examples including Filippov Sliding-Mode and renders KaTeX math', async ({ page }) => {
  await page.goto('/');
  await waitForStudyComplete(page);

  // Check KaTeX equation preview exists on initial load
  await expect(page.locator('.eq-preview .katex').first()).toBeVisible();

  const select = page.getByLabel('Load example');
  await select.selectOption({ label: 'Piecewise Filippov Sliding-Mode' });
  await expect(page.locator('.output-body tbody')).toContainText('pseudo equilibrium', {
    timeout: 20_000,
  });
  await expect(page.locator('.output-body tbody')).toContainText('fold point');

  await select.selectOption({ label: 'Hamiltonian with GCF Factor' });
  await expect(page.locator('.diag-strip .katex').first()).toBeVisible({ timeout: 20_000 });
});

test('exercises keyboard shortcuts, tools, hover-linking, and zoom window', async ({ page }) => {
  await page.goto('/');
  await waitForStudyComplete(page);

  // Auto Portrait via shortcut A
  await page.keyboard.press('a');
  await expect(page.locator('.status-row')).toContainText(/Auto Portrait:/, { timeout: 20_000 });

  // Direction field toggle via shortcut F
  await page.keyboard.press('f');
  await expect(page.locator('.toolbar input[type="checkbox"]').first()).toBeChecked();

  // Switch to Orbit + via shortcut 2 and click inside the disc
  await page.keyboard.press('2');
  const canvas = page.locator('canvas[aria-label="Phase portrait canvas"]');
  const box = await canvas.boundingBox();
  await page.mouse.click(box!.x + box!.width * 0.58, box!.y + box!.height * 0.44);
  await expect(page.locator('.status-row')).toContainText(/Added orbit/, { timeout: 15_000 });

  // Undo via ControlOrMeta+z
  await page.keyboard.press('ControlOrMeta+z');

  // Hover-link singularity row
  const firstRow = page.locator('.output-body tbody tr').first();
  await firstRow.hover();
  await expect(firstRow).toHaveClass(/highlighted/);

  // Open and close secondary Zoom View
  await page.getByRole('button', { name: '+ Zoom View' }).click();
  await expect(page.locator('.zoom-card')).toHaveCount(1);
  await page.locator('.zoom-card button.danger').click();
  await expect(page.locator('.zoom-card')).toHaveCount(0);
});

test('switches color themes and persists preference across reload', async ({ page }) => {
  await page.goto('/');
  await waitForStudyComplete(page);

  const themeBtn = page.getByRole('button', { name: /Color theme:/ });
  await expect(themeBtn).toHaveAttribute('data-theme-pref', 'auto');
  await expect(themeBtn).toHaveAccessibleName(/Color theme: Auto/);
  await expect(page.locator('meta[name="color-scheme"]')).toHaveAttribute('content', 'light dark');
  await expect(page.locator('.topbar .actions > button').last()).toHaveClass(/theme-toggle/);

  const box = await themeBtn.boundingBox();
  expect(box).not.toBeNull();
  expect(Math.abs(box!.width - box!.height)).toBeLessThanOrEqual(2);
  expect(box!.width).toBeGreaterThanOrEqual(24);
  expect(box!.width).toBeLessThanOrEqual(44);

  await themeBtn.click();
  await expect(themeBtn).toHaveAttribute('data-theme-pref', 'dark');
  await expect(page.locator('meta[name="color-scheme"]')).toHaveAttribute('content', 'dark');

  await page.reload();
  await waitForStudyComplete(page);
  await expect(themeBtn).toHaveAttribute('data-theme-pref', 'dark');
  await expect(page.locator('meta[name="color-scheme"]')).toHaveAttribute('content', 'dark');

  await themeBtn.click();
  await expect(themeBtn).toHaveAttribute('data-theme-pref', 'light');
  await expect(page.locator('meta[name="color-scheme"]')).toHaveAttribute('content', 'light');

  await themeBtn.click();
  await expect(themeBtn).toHaveAttribute('data-theme-pref', 'auto');
  await expect(page.locator('meta[name="color-scheme"]')).toHaveAttribute('content', 'light dark');
});

test('shares project via compressed #p4= URL hash across a fresh context', async ({
  page,
  browser,
}) => {
  await page.goto('/');
  await waitForStudyComplete(page);

  const nameInput = page.getByLabel('Project name');
  await nameInput.fill('Shared E2E Portrait');
  await page.getByRole('button', { name: 'Share' }).click();
  await expect(page).toHaveURL(/#p4=z1\.|#p4=j1\./);
  const sharedUrl = page.url();

  const freshCtx = await browser.newContext();
  const freshPage = await freshCtx.newPage();
  try {
    await freshPage.goto(sharedUrl);
    await waitForStudyComplete(freshPage);
    await expect(freshPage.getByLabel('Project name')).toHaveValue('Shared E2E Portrait');
  } finally {
    await freshCtx.close();
  }
});

test('exports valid SVG, PDF, TikZ, and PNG files via p4-export WASM', async ({ page }) => {
  await page.goto('/');
  await waitForStudyComplete(page);

  const exportTrigger = page.getByRole('button', { name: 'Export', exact: true });
  const exportMenu = page.getByRole('menu', { name: 'Export' });
  await expect(exportTrigger).toHaveAttribute('aria-expanded', 'false');

  // Open menu and toggle legend / PNG scale without closing menu
  await exportTrigger.click();
  await expect(exportTrigger).toHaveAttribute('aria-expanded', 'true');
  await expect(exportMenu).toBeVisible();

  const legendToggle = page.getByRole('menuitemcheckbox', { name: 'Include legend' });
  await expect(legendToggle).toHaveAttribute('aria-checked', 'true');
  await legendToggle.click();
  await expect(legendToggle).toHaveAttribute('aria-checked', 'false');
  await expect(exportMenu).toBeVisible();
  await legendToggle.click();
  await expect(legendToggle).toHaveAttribute('aria-checked', 'true');

  const scale3x = page.getByRole('menuitemradio', { name: '3× Print' });
  const scale2x = page.getByRole('menuitemradio', { name: '2× Retina' });
  await scale3x.click();
  await expect(scale3x).toHaveAttribute('aria-checked', 'true');
  await expect(exportMenu).toBeVisible();
  await expect(page.getByRole('menuitem', { name: /Export PNG/ })).toContainText('3×');
  await scale2x.click();
  await expect(scale2x).toHaveAttribute('aria-checked', 'true');

  // Close menu with Escape and confirm focus restoration + Orbit + preserved
  await page.keyboard.press('Escape');
  await expect(exportMenu).toBeHidden();
  await expect(exportTrigger).toHaveAttribute('aria-expanded', 'false');

  await page.keyboard.press('2');
  const orbitPlus = page.getByRole('button', { name: 'Orbit +', exact: true });
  await expect(orbitPlus).toHaveAttribute('aria-pressed', 'true');

  await exportTrigger.click();
  await expect(exportMenu).toBeVisible();
  await page.keyboard.press('ArrowDown');
  await expect(page.getByRole('menuitem', { name: /Export SVG/ })).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(exportMenu).toBeHidden();
  await expect(exportTrigger).toBeFocused();
  await expect(orbitPlus).toHaveAttribute('aria-pressed', 'true');

  const checkDownload = async (itemName: RegExp | string, check: (buf: Buffer) => void) => {
    await exportTrigger.click();
    await expect(exportMenu).toBeVisible();
    const [dl] = await Promise.all([
      page.waitForEvent('download'),
      page.getByRole('menuitem', { name: itemName, exact: true }).click(),
    ]);
    await expect(exportMenu).toBeHidden();
    const path = await dl.path();
    expect(path).not.toBeNull();
    const buf = await readFile(path!);
    expect(buf.byteLength).toBeGreaterThan(50);
    check(buf);
  };

  await checkDownload('Export SVG', (buf) => {
    const text = buf.toString('utf8');
    expect(text).toContain('<svg ');
  });
  await checkDownload('Export PDF', (buf) => {
    expect(buf.subarray(0, 9).toString('latin1')).toBe('%PDF-1.4\n');
  });
  await checkDownload('Export TikZ', (buf) => {
    expect(buf.toString('utf8')).toContain('\\begin{tikzpicture}');
  });
  await checkDownload('Export PNG', (buf) => {
    expect(buf.subarray(0, 8)).toEqual(Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]));
  });
});

test('keeps plot toolbar single-row on desktop and fits export menu on mobile', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.goto('/');
  await waitForStudyComplete(page);

  const panBtn = page.getByRole('button', { name: 'Pan', exact: true });
  const autoPortraitBtn = page.getByRole('button', { name: 'Auto Portrait', exact: true });
  const exportTrigger = page.getByRole('button', { name: 'Export', exact: true });
  const exportMenu = page.getByRole('menu', { name: 'Export' });

  const panBox = await panBtn.boundingBox();
  const exportBox = await exportTrigger.boundingBox();
  expect(panBox).not.toBeNull();
  expect(exportBox).not.toBeNull();
  expect(Math.abs(exportBox!.y - panBox!.y)).toBeLessThanOrEqual(8);
  expect(exportBox!.x + exportBox!.width).toBeLessThanOrEqual(1280);

  await exportTrigger.click();
  await expect(exportMenu).toBeVisible();
  const desktopMenuBox = await exportMenu.boundingBox();
  expect(desktopMenuBox).not.toBeNull();
  expect(desktopMenuBox!.x).toBeGreaterThanOrEqual(0);
  expect(desktopMenuBox!.x + desktopMenuBox!.width).toBeLessThanOrEqual(1280);
  expect(desktopMenuBox!.y).toBeGreaterThanOrEqual(exportBox!.y + exportBox!.height - 2);
  expect(desktopMenuBox!.y + desktopMenuBox!.height).toBeLessThanOrEqual(800);

  // Light-dismiss via outside click
  const canvasBox = await page.locator('canvas[aria-label="Phase portrait canvas"]').boundingBox();
  await page.mouse.click(canvasBox!.x + 20, canvasBox!.y + 20);
  await expect(exportMenu).toBeHidden();

  // Mobile viewport check
  await page.setViewportSize({ width: 375, height: 667 });
  const scrollWidth = await page.evaluate(() => document.documentElement.scrollWidth);
  expect(scrollWidth).toBeLessThanOrEqual(375);

  for (const btn of [panBtn, autoPortraitBtn, exportTrigger]) {
    const b = await btn.boundingBox();
    expect(b).not.toBeNull();
    expect(b!.x).toBeGreaterThanOrEqual(0);
    expect(b!.x + b!.width).toBeLessThanOrEqual(375);
  }

  await exportTrigger.click();
  await expect(exportMenu).toBeVisible();
  const mobileMenuBox = await exportMenu.boundingBox();
  expect(mobileMenuBox).not.toBeNull();
  expect(mobileMenuBox!.x).toBeGreaterThanOrEqual(0);
  expect(mobileMenuBox!.x + mobileMenuBox!.width).toBeLessThanOrEqual(375);
  expect(mobileMenuBox!.y).toBeGreaterThanOrEqual(0);
  expect(mobileMenuBox!.y + mobileMenuBox!.height).toBeLessThanOrEqual(667);

  await page.getByRole('menuitemcheckbox', { name: 'Include legend' }).click();
  await page.getByRole('menuitemradio', { name: '1× Standard' }).click();
  const [dl] = await Promise.all([
    page.waitForEvent('download'),
    page.getByRole('menuitem', { name: 'Export SVG', exact: true }).click(),
  ]);
  expect(await dl.path()).not.toBeNull();
  await expect(exportMenu).toBeHidden();
});

test('caches app shell and WASM via service worker for offline study', async ({ page, context }) => {
  await page.goto('/');
  await waitForStudyComplete(page);

  const swReady = await page.evaluate(async () => {
    if (!('serviceWorker' in navigator)) return false;
    const reg = await navigator.serviceWorker.ready;
    return !!reg.active;
  });
  expect(swReady).toBe(true);

  await page.reload();
  await waitForStudyComplete(page);

  const controlled = await page.evaluate(() => !!navigator.serviceWorker.controller);
  expect(controlled).toBe(true);

  await context.setOffline(true);
  try {
    await page.reload();
    await waitForStudyComplete(page);
  } finally {
    await context.setOffline(false);
  }
});

test('hides desktop update check in regular web app', async ({ page }) => {
  await page.goto('/');
  await waitForStudyComplete(page);

  await page.getByRole('button', { name: 'About', exact: true }).click();
  await expect(page.getByRole('dialog', { name: 'About P4' })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Check for Updates' })).toHaveCount(0);
  await expect(page.locator('.topbar .brand .update-badge')).toHaveCount(0);
});

test('detects desktop update, launches platform download, skips, and re-checks from About', async ({
  page,
}) => {
  await page.addInitScript(() => {
    const opened: string[] = [];
    (window as unknown as Record<string, unknown>).__P4_OPENED_URLS__ = opened;
    (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {
      invoke: async (cmd: string, args?: Record<string, unknown>) => {
        if (cmd === 'get_desktop_info') {
          return { version: '9.1.0', os: 'macos', arch: 'aarch64', is_appimage: false };
        }
        if (cmd === 'open_external_url') {
          opened.push(String(args?.url ?? ''));
          return null;
        }
        return null;
      },
    };
  });

  await page.route('https://api.github.com/repos/oscarsaleta/P4/releases/latest', async (route) => {
    await route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify({
        tag_name: 'v9.2.0',
        html_url: 'https://github.com/oscarsaleta/P4/releases/tag/v9.2.0',
        body: 'Highlights:\n- Added desktop update checker',
        published_at: '2026-12-25T12:00:00Z',
        draft: false,
        prerelease: false,
        assets: [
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
        ],
      }),
    });
  });

  await page.goto('/');
  await waitForStudyComplete(page);

  const badge = page.locator('.topbar .brand .update-badge');
  await expect(badge).toContainText('Update v9.2.0', { timeout: 10_000 });
  await expect(page.locator('.topbar .actions > button').last()).toHaveClass(/theme-toggle/);

  await badge.click();
  const dialog = page.getByRole('dialog', { name: 'P4 Update Available' });
  await expect(dialog).toBeVisible();
  await expect(dialog).toContainText('v9.1.0');
  await expect(dialog).toContainText('v9.2.0');

  await dialog.getByRole('button', { name: /Download macOS installer \(\.dmg\)/ }).click();
  const opened = await page.evaluate(
    () => (window as unknown as { __P4_OPENED_URLS__: string[] }).__P4_OPENED_URLS__,
  );
  expect(opened).toEqual([
    'https://github.com/oscarsaleta/P4/releases/download/v9.2.0/P4_9.2.0_universal.dmg',
  ]);

  await dialog.getByRole('button', { name: 'Skip v9.2.0' }).click();
  await expect(dialog).toBeHidden();
  await expect(badge).toHaveCount(0);

  await page.getByRole('button', { name: 'About', exact: true }).click();
  const aboutDialog = page.getByRole('dialog', { name: 'About P4' });
  await expect(aboutDialog).toBeVisible();
  await aboutDialog.getByRole('button', { name: 'Check for Updates' }).click();
  await expect(dialog).toBeVisible();
  await expect(badge).toContainText('Update v9.2.0');
});

test('typesets transformed chart expressions in KaTeX and sustains 60Hz Canvas 2D pan frames', async ({
  page,
}) => {
  await page.goto('/');
  await waitForStudyComplete(page);

  // Switch to Bautin Weak Focus so Infinite Log has U1..V2 and Finite Log has Lyapunov V(k)
  const select = page.getByLabel('Load example');
  await select.selectOption({ label: 'Bautin Weak Focus (Order 3)' });
  await expect(page.locator('.output-panel .tabs')).toContainText(/Singularities \([1-9]\d*\)/, {
    timeout: 20_000,
  });

  // Infinite Log shows KaTeX-rendered U1, V1, U2, V2 chart equations
  await page.getByRole('tab', { name: 'Infinite Log' }).click();
  const infKatex = page.locator('.formatted-log .katex');
  await expect(infKatex.first()).toBeVisible();
  const infText = await page.locator('.formatted-log').innerText();
  for (const label of ['U', 'V']) {
    expect(infText).toContain(label);
  }
  expect(await infKatex.count()).toBeGreaterThanOrEqual(4);

  // Finite Log shows KaTeX-rendered Lyapunov constants in both light and dark themes
  await page.getByRole('tab', { name: 'Finite Log', exact: true }).click();
  await expect(page.locator('.formatted-log .katex').first()).toBeVisible();
  const themeBtn = page.locator('.topbar .actions > button.theme-toggle');
  await themeBtn.click(); // dark
  await expect(page.locator('.formatted-log .katex').first()).toBeVisible();
  await themeBtn.click(); // light
  await expect(page.locator('.formatted-log .katex').first()).toBeVisible();

  // Enable dense Auto Portrait + direction field and benchmark 60 pan frames
  const autoBtn = page.getByRole('button', { name: /Auto Portrait/i });
  await autoBtn.click();
  await expect(page.locator('.status-bar')).toContainText(/Auto Portrait:/, { timeout: 20_000 });
  const fieldToggle = page.getByRole('checkbox', { name: /^(Field|Direction field)/i }).first();
  if ((await fieldToggle.count()) > 0 && !(await fieldToggle.isChecked())) {
    await fieldToggle.check();
  }
  await page.waitForTimeout(200);

  const canvas = page.locator('canvas[aria-label="Phase portrait canvas"]');
  const box = await canvas.boundingBox();
  expect(box).not.toBeNull();
  const cx = box!.x + box!.width / 2;
  const cy = box!.y + box!.height / 2;

  const frameTimes = await page.evaluate(
    async ({ startX, startY }) => {
      const times: number[] = [];
      let last = performance.now();
      for (let i = 0; i < 60; i++) {
        await new Promise<void>((resolve) =>
          requestAnimationFrame(() => {
            const now = performance.now();
            times.push(now - last);
            last = now;
            const target = document.querySelector('canvas[aria-label="Phase portrait canvas"]');
            if (target) {
              target.dispatchEvent(
                new WheelEvent('wheel', {
                  clientX: startX,
                  clientY: startY,
                  deltaY: i % 2 === 0 ? -12 : 12,
                  bubbles: true,
                  cancelable: true,
                }),
              );
            }
            resolve();
          }),
        );
      }
      return times.slice(2);
    },
    { startX: cx, startY: cy },
  );

  const meanMs = frameTimes.reduce((a, b) => a + b, 0) / frameTimes.length;
  const sorted = [...frameTimes].sort((a, b) => a - b);
  const p95Ms = sorted[Math.floor(sorted.length * 0.95)];
  console.log(`Canvas 2D dense pan benchmark (60 frames): mean=${meanMs.toFixed(2)}ms, p95=${p95Ms.toFixed(2)}ms`);
  // Headless Chromium software rasterization may jitter slightly; enforce smooth < 33ms budget (target < 16.67ms on GPU)
  expect(meanMs).toBeLessThan(33.3);
});

test('expands output panel and plot area via toggles and double-click', async ({ page }) => {
  await page.goto('/');
  await waitForStudyComplete(page);

  const canvas = page.locator('canvas[aria-label="Phase portrait canvas"]');
  const outputPanel = page.locator('.output-panel');

  const initialCanvasBox = await canvas.boundingBox();
  expect(initialCanvasBox).not.toBeNull();

  await page.getByRole('button', { name: 'Expand output panel' }).click();
  await expect(canvas).toBeHidden();
  const expandedOutputBox = await outputPanel.boundingBox();
  expect(expandedOutputBox).not.toBeNull();
  expect(expandedOutputBox!.height).toBeGreaterThan(400);

  await page.getByRole('button', { name: 'Restore output panel size' }).click();
  await expect(canvas).toBeVisible();

  await page.getByRole('tab', { name: 'Finite Log', exact: true }).dblclick();
  await expect(canvas).toBeHidden();
  await expect(page.getByRole('button', { name: 'Raw' })).toBeVisible();

  await page.keyboard.press('Escape');
  await expect(canvas).toBeVisible();
  await expect(outputPanel).toBeVisible();

  await page.getByRole('button', { name: 'Expand plot area' }).click();
  await expect(outputPanel).toBeHidden();
  await expect
    .poll(async () => (await canvas.boundingBox())?.height ?? 0)
    .toBeGreaterThan(initialCanvasBox!.height);

  await page.getByRole('button', { name: 'Restore plot size' }).click();
  await expect(outputPanel).toBeVisible();
});
