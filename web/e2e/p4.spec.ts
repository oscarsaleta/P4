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
  await expect(page.locator('.status-row')).toContainText(/Auto Portrait/, { timeout: 20_000 });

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

  const checkDownload = async (buttonName: string, check: (buf: Buffer) => void) => {
    const [dl] = await Promise.all([
      page.waitForEvent('download'),
      page.getByRole('button', { name: buttonName, exact: true }).click(),
    ]);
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
  await checkDownload('PDF', (buf) => {
    expect(buf.subarray(0, 9).toString('latin1')).toBe('%PDF-1.4\n');
  });
  await checkDownload('TikZ', (buf) => {
    expect(buf.toString('utf8')).toContain('\\begin{tikzpicture}');
  });
  await checkDownload('Export PNG', (buf) => {
    expect(buf.subarray(0, 8)).toEqual(Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]));
  });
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
